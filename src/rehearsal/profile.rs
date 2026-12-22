//! Offscreen only. Re-render each sampled pose in five configurations, rotating
//! their order to avoid giving the same stage the coldest cache every time.
use super::{
    Error, FORMAT, HEIGHT, SAMPLES, STEP, Session, Settings, WARMUP, WIDTH, fly, settings, target,
};
use crate::{hud::Hud, metrics::Metrics};
use std::time::Instant;
use tiny_throttle::world::{World, optional_features};

// Cumulative: clear/resolve, opaque scene, horizon, aircraft with shadow, HUD.
const STAGES: [u8; 5] = [0, 1, 3, 7, 15];
const ROW_BYTES: usize = size_of::<[u64; 6]>();

#[derive(Default, Copy, Clone)]
struct Sample {
    mask: u8,
    wall: f64,
    scene: Option<f64>,
    shadow: Option<f64>,
    hud_tail: Option<f64>,
    gpu: Option<f64>,
}

impl Sample {
    fn record(&mut self, ticks: [u64; 6], period: f64) {
        let [
            scene_start,
            scene_end,
            shadow_start,
            shadow_end,
            hud_start,
            hud_end,
        ] = ticks;
        self.scene = milliseconds(scene_start, scene_end, period);
        self.shadow = milliseconds(shadow_start, shadow_end, period);
        // Metal timestamps span the first vertex to the last fragment. HUD
        // vertices can overlap most of the world pass. Measure the extra time
        // from the last world fragment through the last HUD fragment instead.
        if milliseconds(hud_start, hud_end, period).is_some() {
            self.hud_tail = milliseconds(scene_end, hud_end, period);
            self.gpu = milliseconds(shadow_start, hud_end, period);
        }
    }
}

pub(crate) fn run() -> Result<(), Error> {
    let settings = settings()?;
    let startup = Instant::now();
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let features =
        optional_features(&adapter) | (adapter.features() & wgpu::Features::TIMESTAMP_QUERY);
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: features,
        ..Default::default()
    }))?;
    let mut world = World::new(&device, &queue, FORMAT, WIDTH, HEIGHT);
    world.set_studio(settings);
    let mut hud = Hud::new(&device, &queue, FORMAT)?;
    let metrics = Metrics::default();
    let texture = target(&device);
    let target = texture.create_view(&Default::default());
    super::gpu_ready(&instance, &queue, startup);
    let mut session = Session::new(Settings::default());

    let period = f64::from(queue.get_timestamp_period());
    let timers = (features.contains(wgpu::Features::TIMESTAMP_QUERY) && period > 0.)
        .then(|| Timers::new(&device));
    if let Some(timers) = &timers {
        world.set_profile_queries(Some(timers.queries.clone()));
        hud.profile_queries = Some(timers.queries.clone());
    }

    let mut samples = Vec::with_capacity(SAMPLES);
    for frame in 0..WARMUP + SAMPLES {
        fly(&mut session, frame, world.boxes())?;
        let view = session.view(
            WIDTH as f32 / HEIGHT as f32,
            world.boxes(),
            STEP.as_secs_f32(),
        );
        let index = frame.saturating_sub(WARMUP);
        if !index.is_multiple_of(STAGES.len()) {
            continue;
        }

        let mut order = STAGES;
        order.rotate_left(index / STAGES.len() % STAGES.len());
        let masks: &[u8] = if frame < WARMUP { &[15] } else { &order };
        for &mask in masks {
            world.set_profile_mask(mask & 7);
            let start = Instant::now();
            let mut encoder = device.create_command_encoder(&Default::default());
            world.draw(&queue, &mut encoder, &target, &view);
            if mask & 8 != 0 {
                hud.draw(
                    &queue,
                    &mut encoder,
                    &target,
                    &session,
                    &metrics,
                    [WIDTH, HEIGHT],
                );
            }
            if frame >= WARMUP
                && let Some(timers) = &timers
            {
                timers.resolve(&mut encoder, mask, samples.len());
            }
            queue.submit([encoder.finish()]);
            instance.poll_all(true);
            if frame >= WARMUP {
                samples.push(Sample {
                    mask,
                    wall: start.elapsed().as_secs_f64() * 1000.,
                    ..Default::default()
                });
            }
        }
    }

    println!(
        "{} · {WIDTH}×{HEIGHT} · {} paired poses",
        adapter.get_info().name,
        samples.len() / STAGES.len()
    );
    if let Some(timers) = timers {
        timers.read(&instance, period, &mut samples)?;
    } else {
        println!("No pass timestamp support. Showing serial wall time only.");
    }
    report(&mut samples);
    Ok(())
}

struct Timers {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    rows: wgpu::Buffer,
}

impl Timers {
    fn new(device: &wgpu::Device) -> Self {
        Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("Scene, silhouette, HUD"),
                ty: wgpu::QueryType::Timestamp,
                count: 6,
            }),
            resolve: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Timestamp resolve"),
                size: ROW_BYTES as u64,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            rows: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Timestamp history"),
                size: (ROW_BYTES * SAMPLES) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
        }
    }

    fn resolve(&self, encoder: &mut wgpu::CommandEncoder, mask: u8, row: usize) {
        // Never resolve timestamps from omitted passes. The resolve offset must
        // be aligned, so use a single scratch row and pack the readback buffer.
        let count = match mask {
            15 => 6,
            7 => 4,
            _ => 2,
        };
        encoder.resolve_query_set(&self.queries, 0..count, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(
            &self.resolve,
            0,
            &self.rows,
            (row * ROW_BYTES) as u64,
            8 * u64::from(count),
        );
    }

    fn read(
        &self,
        instance: &wgpu::Instance,
        period: f64,
        samples: &mut [Sample],
    ) -> Result<(), Error> {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.rows
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.try_send(result);
            });
        instance.poll_all(true);
        rx.try_recv()??;
        let bytes = self.rows.slice(..).get_mapped_range()?;
        for (sample, row) in samples.iter_mut().zip(bytes.as_chunks::<ROW_BYTES>().0) {
            sample.record(bytemuck::pod_read_unaligned(row), period);
        }
        Ok(())
    }
}

fn milliseconds(start: u64, end: u64, ns_per_tick: f64) -> Option<f64> {
    (start > 0 && end > start && end < u64::MAX).then(|| (end - start) as f64 * ns_per_tick / 1e6)
}

fn report(samples: &mut [Sample]) {
    let groups = samples.as_chunks_mut::<5>().0;
    for group in &mut *groups {
        group.sort_unstable_by_key(|s| s.mask);
    }
    println!(
        "Signed differences between paired draws. Passes may overlap. Wall includes encode, submit and wait."
    );
    let show = |label: &str, value: fn(&[Sample; 5]) -> Option<f64>| {
        let mut times: Vec<_> = groups.iter().filter_map(value).collect();
        if let Some((mean, p95)) = summary(&mut times) {
            println!(
                "{label:<26} mean {mean:>7.3} ms   p95 {p95:>7.3} ms   n={}",
                times.len()
            );
        }
    };
    show("Wall full", |[.., f]| Some(f.wall));
    show("Wall clear", |[a, ..]| Some(a.wall));
    show("Wall + geometry", |[a, b, ..]| Some(b.wall - a.wall));
    show("Wall + ground and sky", |[_, b, c, ..]| {
        Some(c.wall - b.wall)
    });
    show("Wall + aircraft and shadow", |[_, _, c, d, _]| {
        Some(d.wall - c.wall)
    });
    show("Wall + HUD", |[.., d, f]| Some(f.wall - d.wall));
    show("GPU full", |[.., f]| f.gpu);
    show("GPU main pass", |[.., f]| f.scene);
    show("GPU clear", |[a, ..]| a.scene);
    show("GPU + geometry", |[a, b, ..]| Some(b.scene? - a.scene?));
    show("GPU + ground and sky", |[_, b, c, ..]| {
        Some(c.scene? - b.scene?)
    });
    show("GPU + aircraft", |[_, _, c, d, _]| {
        Some(d.scene? - c.scene?)
    });
    show("GPU shadow pass", |[.., f]| f.shadow);
    show("GPU HUD after world", |[.., f]| f.hud_tail);
}

fn summary(values: &mut [f64]) -> Option<(f64, f64)> {
    values.sort_unstable_by(f64::total_cmp);
    let rank = values.len() - values.len() / 20;
    let p95 = *values.get(rank.checked_sub(1)?)?;
    Some((values.iter().sum::<f64>() / values.len() as f64, p95))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_passes_do_not_charge_world_fragments_to_the_hud() {
        let mut sample = Sample::default();
        sample.record([2, 10, 1, 3, 4, 11], 1e6);
        assert_eq!(sample.scene, Some(8.));
        assert_eq!(sample.shadow, Some(2.));
        assert_eq!(sample.hud_tail, Some(1.));
        assert_eq!(sample.gpu, Some(10.));
    }

    #[test]
    fn ignore_missing_or_reversed_timestamps() {
        assert_eq!(milliseconds(1_000, 501_000, 2.), Some(1.));
        assert_eq!(milliseconds(0, 0, 2.), None);
        assert_eq!(milliseconds(500, 300, 1.), None);
        assert_eq!(milliseconds(1, u64::MAX, 1.), None);
    }

    #[test]
    fn signed_marginal_costs_and_nearest_rank_p95() {
        let mut times: Vec<_> = (-10..10).rev().map(f64::from).collect();
        assert_eq!(summary(&mut times), Some((-0.5, 8.)));
        assert_eq!(summary(&mut []), None);
    }
}
