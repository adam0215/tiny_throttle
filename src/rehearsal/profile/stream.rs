//! Measure the interval between consecutive GPU finishes with at most two
//! frames outstanding. A serial wait after every frame prevents that overlap.
use super::{Stage, Ticks, Timers};
use crate::{
    Error,
    host::Renderer,
    rehearsal::{
        FORMAT, HEIGHT, SAMPLES, STEP, WARMUP, WIDTH, flight_session, fluids, fly, gpu_ready,
        target,
    },
};
use std::{
    collections::VecDeque,
    fmt::Write,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tiny_throttle::world::{StudioSettings, World};

const LAP: usize = WARMUP + SAMPLES;

#[derive(Default)]
struct Frame {
    release: Duration,
    through_submit: Duration,
    observed: Duration,
}

// A queue callback marks a single render target as reusable. Draining
// the whole device here would serialize the two targets on every pair.
fn retire(
    instance: &wgpu::Instance,
    frames: &mut [Frame],
    pending: &mut VecDeque<(usize, &AtomicBool)>,
    epoch: Instant,
) -> Result<(), Error> {
    let (row, done) = pending.pop_front().ok_or("Missing submission")?;
    frottle_workers::FrameTimings::until_complete(|| {
        instance.poll_all(false);
        done.load(Ordering::Acquire)
    })?;
    frames.get_mut(row).ok_or("Missing frame")?.observed = epoch.elapsed();
    Ok(())
}

pub(in crate::rehearsal) fn run(
    settings: StudioSettings,
    name: &str,
    fluid: Option<fluids::Experiment>,
    runs: usize,
) -> Result<(), Error> {
    let startup = Instant::now();
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let mut renderer = Renderer::with_features(
        &adapter,
        FORMAT,
        [WIDTH, HEIGHT],
        wgpu::Features::TIMESTAMP_QUERY,
    )?;
    let period = f64::from(renderer.queue.get_timestamp_period());
    if !period.is_finite() || period <= 0. {
        return Err("Missing GPU timestamp period".into());
    }
    let mut world = World::flight(
        &renderer.device,
        &renderer.queue,
        FORMAT,
        WIDTH,
        HEIGHT,
        settings,
    );
    let mut fluid = fluid
        .map(|experiment| experiment.prepare(&mut world))
        .transpose()?;
    let timers = Timers::new(&renderer.device, runs * LAP);
    world.set_profile_queries(Some(timers.queries.clone()));
    let views = [(); 2].map(|()| {
        (
            target(&renderer.device).create_view(&Default::default()),
            Arc::new(AtomicBool::new(false)),
        )
    });
    let mut frames = Vec::with_capacity(runs * LAP);
    gpu_ready(&instance, &renderer.queue, startup);

    let epoch = Instant::now();
    let mut pending = VecDeque::with_capacity(views.len());
    for lap in 0..runs {
        let mut session = flight_session(settings.place);
        for (frame, (view, done)) in views.iter().cycle().take(LAP).enumerate() {
            let row = lap * LAP + frame;
            if pending.len() == views.len() {
                retire(&instance, &mut frames, &mut pending, epoch)?;
            }

            let release = epoch.elapsed();
            if let Some(pass) = &mut fluid {
                let camera = pass.view(&world, frame)?;
                let mut encoder = renderer.device.create_command_encoder(&Default::default());
                drop(renderer.draw_view(&world, &mut encoder, view, &camera));
                renderer.queue.submit([encoder.finish()]);
            } else {
                fly(&mut session, frame, &world)?;
                renderer.render(&world, &mut session, view, STEP);
            }

            // Flight draws its instruments in the composite pass. Resolve
            // the same final stamp for both modes before reusing the slots.
            let mut encoder = renderer.device.create_command_encoder(&Default::default());
            timers.resolve(&mut encoder, Stage::Post, row);
            renderer
                .queue
                .submit([encoder.finish()])
                .ok_or("GPU submission failed")?;
            done.store(false, Ordering::Relaxed);
            let signal = Arc::clone(done);
            renderer
                .queue
                .on_submitted_work_done(move || signal.store(true, Ordering::Release));
            frames.push(Frame {
                release,
                through_submit: epoch.elapsed() - release,
                ..Frame::default()
            });
            pending.push_back((row, done.as_ref()));
        }
        while !pending.is_empty() {
            retire(&instance, &mut frames, &mut pending, epoch)?;
        }
    }

    let ticks = timers.read(&instance)?;
    let stem = format!("target/{}-{name}-stream", settings.place.slug());
    let (intervals, trace) = measurements(&ticks, &frames, period)?;
    frottle_workers::write_samples(&format!("{stem}.json"), &intervals)?;
    frottle_workers::write_flight_report(&stem, &trace, None)?;
    println!(
        "{} GPU finish intervals at {WIDTH}x{HEIGHT}, two targets. {period} ns/tick.",
        intervals.len()
    );
    Ok(())
}

fn measurements(
    ticks: &[Ticks],
    frames: &[Frame],
    period: f64,
) -> Result<(Vec<u64>, String), Error> {
    if ticks.len() != frames.len() || !ticks.len().is_multiple_of(LAP) {
        return Err("Incomplete timing lap".into());
    }
    let elapsed = |from: u64, to: u64| -> Result<u64, Error> {
        if from == 0 || to <= from || to == u64::MAX {
            return Err(format!("Invalid GPU stamps {from} -> {to}").into());
        }
        let delta = Duration::try_from_secs_f64((to - from) as f64 * period * 1e-9)?;
        Ok(u64::try_from(delta.as_nanos())?)
    };
    let mut intervals = Vec::with_capacity(ticks.len() / LAP * SAMPLES);
    let mut trace = String::from("interval_ns,gpu_ns,release_ns,through_submit_ns,observed_ns\n");
    for (row, (pair, frame)) in ticks.windows(2).zip(frames.iter().skip(1)).enumerate() {
        if (row + 1) % LAP < WARMUP {
            continue;
        }
        let [before, now] = pair else {
            return Err("Missing timestamp pair".into());
        };
        let interval = elapsed(before[7], now[7])?;
        let gpu = elapsed(now[2], now[7])?;
        let release = frame.release.as_nanos();
        let through_submit = frame.through_submit.as_nanos();
        let observed = frame.observed.as_nanos();
        if observed < release + through_submit {
            return Err("Missing GPU completion".into());
        }
        intervals.push(interval);
        writeln!(
            trace,
            "{interval},{gpu},{release},{through_submit},{observed}"
        )?;
    }
    Ok((intervals, trace))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn use_every_finish_including_the_first_after_each_warmup() -> Result<(), Error> {
        // Reset the synthetic clock once per lap. A sample at the boundary
        // or a dropped first interval would change the count or the values.
        let mut ticks = Vec::new();
        let mut frames = Vec::new();
        for _ in 0..2 {
            let mut end = 50;
            for i in 0..LAP {
                end += if i == WARMUP { 70 } else { 40 };
                ticks.push([0, 0, end - 32, 0, 0, 0, 0, end]);
                frames.push(Frame {
                    observed: Duration::from_nanos(end),
                    ..Frame::default()
                });
            }
        }
        let (values, trace) = measurements(&ticks, &frames, 2.5)?;
        assert_eq!(values.len(), 2 * SAMPLES);
        assert_eq!(trace.lines().count(), 1 + 2 * SAMPLES);
        for (i, value) in values.iter().enumerate() {
            assert_eq!(*value, if i % SAMPLES == 0 { 175 } else { 100 });
        }
        if let Some(last) = ticks.last_mut() {
            last[7] = 0;
        }
        assert!(measurements(&ticks, &frames, 2.5).is_err());
        Ok(())
    }
}
