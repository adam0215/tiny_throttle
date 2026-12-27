//! Offscreen only. Re-render each sampled pose in seven configurations, rotating
//! their order to avoid giving the same stage the coldest cache every time.
pub(super) mod stream;
pub(crate) mod water;

use super::{Error, FORMAT, HEIGHT, SAMPLES, STEP, WARMUP, WIDTH, fly, settings, target};
use crate::{hud::Hud, metrics::Metrics};
use std::time::Instant;
use tiny_throttle::world::{World, optional_features, passes};

// Keep the total draw count close to the usual benchmark and finish the
// last group even when the frame count is not a multiple of the stage count.
const STAGES: [Stage; 7] = [Clear, Geometry, Sky, Ground, Aircraft, Post, HudPass];
const ROWS: usize = SAMPLES.div_ceil(STAGES.len()) * STAGES.len();
type Ticks = [u64; 8];
const ROW_BYTES: usize = size_of::<Ticks>();
type Pair = [Sample; STAGES.len()];

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    #[default]
    Clear,
    Geometry,
    Sky,
    Ground,
    Aircraft,
    Post,
    HudPass,
}
use Stage::*;

impl Stage {
    fn world_mask(self) -> u8 {
        use passes::{FULL, GEOMETRY, OMIT_FLOOR, OMIT_POST, SCENERY};
        match self {
            Clear => OMIT_POST,
            Geometry => OMIT_POST | GEOMETRY,
            Sky => OMIT_POST | OMIT_FLOOR | SCENERY,
            Ground => OMIT_POST | SCENERY,
            Aircraft => OMIT_POST | FULL,
            Post | HudPass => FULL,
        }
    }

    /// Half-open timestamp ranges. HUD owns slots 4 and 5 even though
    /// compositing (6 and 7) executes first.
    fn queries(self) -> &'static [(u32, u32)] {
        match self {
            Clear | Geometry | Sky | Ground => &[(0, 2)],
            Aircraft => &[(0, 4)],
            Post => &[(0, 4), (6, 8)],
            HudPass => &[(0, 8)],
        }
    }
}

#[derive(Default, Copy, Clone)]
struct Sample {
    stage: Stage,
    wall: f64,
    encode: f64,
    submit: f64,
    scene: Option<f64>,
    shadow: Option<f64>,
    post_tail: Option<f64>,
    composite: Option<f64>,
    hud_tail: Option<f64>,
    gpu: Option<f64>,
}

impl Sample {
    fn record(&mut self, ticks: Ticks, period: f64) {
        let [
            scene_start,
            scene_end,
            shadow_start,
            shadow_end,
            hud_start,
            hud_end,
            post_start,
            post_end,
        ] = ticks;
        self.scene = milliseconds(scene_start, scene_end, period);
        if self.stage < Aircraft {
            return;
        }
        self.shadow = milliseconds(shadow_start, shadow_end, period);
        if self.stage < Post {
            return;
        }
        // Vertex work may overlap the preceding pass on Metal. Count only the
        // tail after the previous fragments when attributing incremental cost.
        self.composite = milliseconds(post_start, post_end, period);
        if self.composite.is_some() && self.scene.is_some() {
            self.post_tail = milliseconds(scene_end, post_end, period);
        }
        if self.stage == HudPass && milliseconds(hud_start, hud_end, period).is_some() {
            if self.composite.is_some() {
                self.hud_tail = milliseconds(post_end, hud_end, period);
            }
            if self.shadow.is_some() {
                self.gpu = milliseconds(shadow_start, hud_end, period);
            }
        }
    }
}

pub(crate) fn run() -> Result<(), Error> {
    let settings = settings()?;
    let name = std::env::args().nth(2);
    let fluid = name
        .as_deref()
        .and_then(|n| super::fluids::Experiment::named(n, settings.place));
    let route = name
        .as_deref()
        .filter(|_| fluid.is_none())
        .map(|name| super::landscape::Pass::named(name, settings.place))
        .transpose()?;
    let mut camera = crate::camera::Rig::default();
    let startup = Instant::now();
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let features =
        optional_features(&adapter) | (adapter.features() & wgpu::Features::TIMESTAMP_QUERY);
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: features,
        ..Default::default()
    }))?;
    let mut world = World::flight(&device, &queue, FORMAT, WIDTH, HEIGHT, settings);
    let mut fluid = fluid
        .map(|experiment| experiment.prepare(&mut world))
        .transpose()?;
    let mut hud = Hud::new(&device, &queue, FORMAT)?;
    let metrics = Metrics::default();
    let texture = target(&device);
    let target = texture.create_view(&Default::default());
    super::gpu_ready(&instance, &queue, startup);
    let mut session = super::flight_session(settings.place);

    let period = f64::from(queue.get_timestamp_period());
    let timers = (features.contains(wgpu::Features::TIMESTAMP_QUERY) && period > 0.)
        .then(|| Timers::new(&device, ROWS));
    if let Some(timers) = &timers {
        world.set_profile_queries(Some(timers.queries.clone()));
        hud.profile_queries = Some(timers.queries.clone());
    }

    let mut samples = Vec::with_capacity(ROWS);
    let mut load = Vec::with_capacity(ROWS / STAGES.len());
    for frame in 0..WARMUP + SAMPLES {
        fly(&mut session, frame, world.course())?;
        let view = if let Some(pass) = &mut fluid {
            pass.view(&world, frame)?
        } else if let Some(pass) = &route {
            pass.view(&mut camera, world.course(), frame)
        } else {
            session.view(
                WIDTH as f32 / HEIGHT as f32,
                world.course(),
                STEP.as_secs_f32(),
            )
        };
        let index = frame.saturating_sub(WARMUP);
        if !index.is_multiple_of(STAGES.len()) {
            continue;
        }

        let mut order = STAGES;
        order.rotate_left(index / STAGES.len() % STAGES.len());
        let stages: &[Stage] = if frame < WARMUP { &[HudPass] } else { &order };
        for &stage in stages {
            world.set_profile_mask(stage.world_mask());
            let start = Instant::now();
            let mut encoder = device.create_command_encoder(&Default::default());
            world.draw(&queue, &mut encoder, &target, &view);
            if stage == HudPass {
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
                timers.resolve(&mut encoder, stage, samples.len());
            }
            let commands = encoder.finish();
            let encoded = Instant::now();
            queue.submit([commands]);
            let submitted = Instant::now();
            instance.poll_all(true);
            if frame >= WARMUP {
                samples.push(Sample {
                    stage,
                    wall: start.elapsed().as_secs_f64() * 1000.,
                    encode: (encoded - start).as_secs_f64() * 1000.,
                    submit: (submitted - encoded).as_secs_f64() * 1000.,
                    ..Default::default()
                });
                if stage == HudPass {
                    load.push(world.scenery_load());
                }
            }
        }
    }

    if let Some(name) = name {
        println!("Scenery pass {name} · HUD sampled from the standard flight");
    }
    println!(
        "{} · {WIDTH}×{HEIGHT} · {} paired poses",
        adapter.get_info().name,
        samples.len() / STAGES.len()
    );
    if let Some(timers) = timers {
        for (sample, ticks) in samples.iter_mut().zip(timers.read(&instance)?) {
            sample.record(ticks, period);
        }
    } else {
        println!("No pass timestamp support. Showing serial wall time only.");
    }
    report(&mut samples);
    for (name, count) in [("draws", 0), ("instances", 1), ("triangles", 2)] {
        let mut values: Vec<_> = load
            .iter()
            .filter_map(|row| row.get(count))
            .copied()
            .collect();
        values.sort_unstable();
        if let Some(p95) = values.get(values.len().saturating_sub(1 + values.len() / 20)) {
            println!(
                "Main scenery {name:<12} mean {:>7}      p95 {p95:>7}",
                values.iter().sum::<u64>() / values.len() as u64
            );
        }
    }
    Ok(())
}

struct Timers {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    rows: wgpu::Buffer,
}

impl Timers {
    fn new(device: &wgpu::Device, rows: usize) -> Self {
        Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("Scene, silhouette, HUD, composite"),
                ty: wgpu::QueryType::Timestamp,
                count: 8,
            }),
            resolve: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Timestamp resolve"),
                size: ROW_BYTES as u64,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            rows: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Timestamp history"),
                size: (ROW_BYTES * rows) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
        }
    }

    fn resolve(&self, encoder: &mut wgpu::CommandEncoder, stage: Stage, row: usize) {
        // Resolve at the required aligned offset, then copy only the written
        // slots into their natural positions in the tightly packed readback.
        for &(start, end) in stage.queries() {
            encoder.resolve_query_set(&self.queries, start..end, &self.resolve, 0);
            encoder.copy_buffer_to_buffer(
                &self.resolve,
                0,
                &self.rows,
                (row * ROW_BYTES) as u64 + u64::from(start) * 8,
                u64::from(end - start) * 8,
            );
        }
    }

    fn read(&self, instance: &wgpu::Instance) -> Result<Vec<Ticks>, Error> {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.rows
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.try_send(result);
            });
        instance.poll_all(true);
        rx.try_recv()??;
        let bytes = self.rows.slice(..).get_mapped_range()?;
        Ok(bytes
            .as_chunks::<ROW_BYTES>()
            .0
            .iter()
            .map(|row| bytemuck::pod_read_unaligned(row))
            .collect())
    }
}

fn milliseconds(start: u64, end: u64, ns_per_tick: f64) -> Option<f64> {
    (start > 0 && end > start && end < u64::MAX).then(|| (end - start) as f64 * ns_per_tick / 1e6)
}

fn report(samples: &mut [Sample]) {
    let groups = samples.as_chunks_mut::<{ STAGES.len() }>().0;
    for group in &mut *groups {
        group.sort_unstable_by_key(|s| s.stage);
    }
    println!(
        "Signed differences between paired draws. Passes may overlap. Wall includes encode, submit and wait."
    );
    let show = |label: &str, value: fn(&Pair) -> Option<f64>| {
        let mut times: Vec<_> = groups.iter().filter_map(value).collect();
        if let Some((mean, p95)) = summary(&mut times) {
            println!(
                "{label:<26} mean {mean:>7.3} ms   p95 {p95:>7.3} ms   n={}",
                times.len()
            );
        }
    };
    show("Wall full", |[.., f]| Some(f.wall));
    show("CPU encode", |[.., f]| Some(f.encode));
    show("CPU clear", |[a, ..]| Some(a.encode));
    show("CPU + geometry", |[a, b, ..]| Some(b.encode - a.encode));
    show("CPU + sky, land and water", |[_, b, c, ..]| {
        Some(c.encode - b.encode)
    });
    show("CPU + aircraft and shadow", |[.., d, e, _, _]| {
        Some(e.encode - d.encode)
    });
    show("CPU + post and HUD", |[.., e, _, g]| {
        Some(g.encode - e.encode)
    });
    show("CPU submit", |[.., f]| Some(f.submit));
    show("Wait for completion", |[.., f]| {
        Some(f.wall - f.submit - f.encode)
    });
    show("Wall clear", |[a, ..]| Some(a.wall));
    show("Wall + geometry", |[a, b, ..]| Some(b.wall - a.wall));
    show("Wall + sky and hills", |[_, b, c, ..]| {
        Some(c.wall - b.wall)
    });
    show("Wall + ground", |[_, _, c, d, ..]| Some(d.wall - c.wall));
    show("Wall + aircraft and shadow", |[.., d, e, _, _]| {
        Some(e.wall - d.wall)
    });
    show("Wall + bloom and post", |[.., e, f, _]| {
        Some(f.wall - e.wall)
    });
    show("Wall + HUD", |[.., f, g]| Some(g.wall - f.wall));
    show("GPU full", |[.., f]| f.gpu);
    show("GPU main pass", |[.., f]| f.scene);
    show("GPU clear", |[a, ..]| a.scene);
    show("GPU + geometry", |[a, b, ..]| Some(b.scene? - a.scene?));
    show("GPU + sky and hills", |[_, b, c, ..]| {
        Some(c.scene? - b.scene?)
    });
    show("GPU + ground", |[_, _, c, d, ..]| Some(d.scene? - c.scene?));
    show("GPU + aircraft", |[.., d, e, _, _]| {
        Some(e.scene? - d.scene?)
    });
    show("GPU shadow pass", |[.., f]| f.shadow);
    show("GPU bloom and post tail", |[.., f]| f.post_tail);
    show("GPU composite pass", |[.., f]| f.composite);
    show("GPU HUD after post", |[.., f]| f.hud_tail);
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
        let mut sample = Sample {
            stage: HudPass,
            ..Default::default()
        };
        sample.record([2, 10, 1, 3, 4, 16, 8, 15], 1e6);
        assert_eq!(sample.scene, Some(8.));
        assert_eq!(sample.shadow, Some(2.));
        assert_eq!(sample.hud_tail, Some(1.));
        assert_eq!(sample.composite, Some(7.));
        assert_eq!(sample.post_tail, Some(5.));
        assert_eq!(sample.gpu, Some(15.));
    }

    #[test]
    fn only_resolve_timestamps_written_by_each_mask() {
        for stage in STAGES {
            let mask = stage.world_mask();
            let requested: Vec<_> = stage.queries().iter().flat_map(|&(a, b)| a..b).collect();
            let mut written = vec![0, 1];
            if mask & passes::AIRCRAFT != 0 {
                written.extend([2, 3]);
            }
            if stage == HudPass {
                written.extend([4, 5]);
            }
            if mask == passes::FULL {
                written.extend([6, 7]);
            }
            assert_eq!(requested, written, "{stage:?}");
        }
        assert_eq!(Sky.world_mask() ^ Ground.world_mask(), passes::OMIT_FLOOR);
        assert_eq!(Post.world_mask() ^ Aircraft.world_mask(), passes::OMIT_POST);
        assert_eq!(
            ROWS,
            (0..SAMPLES).step_by(STAGES.len()).count() * STAGES.len()
        );
    }

    #[test]
    fn omitted_stages_cannot_reuse_previous_pass_timings() {
        let mut sample = Sample {
            stage: Post,
            ..Default::default()
        };
        sample.record([2, 10, 1, 3, 4, 16, 8, 15], 1e6);
        assert_eq!(sample.post_tail, Some(5.));
        assert_eq!(sample.hud_tail, None);
        assert_eq!(sample.gpu, None);
        let mut sample = Sample {
            stage: Sky,
            ..Default::default()
        };
        sample.record([2, 10, 1, 3, 4, 16, 8, 15], 1e6);
        assert_eq!(sample.shadow, None);
        assert_eq!(sample.composite, None);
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
