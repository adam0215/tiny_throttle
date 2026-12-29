//! Serial laps measure through GPU completion. Only a requested trace enables
//! timestamp queries. Resolve them in the final submission and read once per run.
use super::{Error, FORMAT, Timers, World};
use crate::host::{FrameCommands, Renderer};
use crate::world::StudioSettings;
use frottle_workers::FrameTimings;
use std::fmt::Write;

pub(crate) struct Benchmark {
    clock: FrameTimings,
    trace: Option<Trace>,
}

struct Trace {
    adapter: wgpu::Adapter,
    timers: Timers,
    boundaries: Vec<[u64; 2]>,
}

impl Benchmark {
    pub(crate) fn open(
        adapter: &wgpu::Adapter,
        size: [u32; 2],
        lighting: StudioSettings,
        samples: usize,
    ) -> Result<(Renderer, World, Self), Error> {
        let clock = FrameTimings::new(samples);
        let trace = samples > 0 && clock.tracing();
        let features = if trace {
            adapter.features() & wgpu::Features::TIMESTAMP_QUERY
        } else {
            wgpu::Features::empty()
        };
        let renderer = Renderer::with_features(adapter, FORMAT, size, features)?;
        let mut world = renderer.prepare(lighting).finish();
        // Metal on Apple Silicon uses the same nanosecond time base for
        // presentation and pass boundaries. Never combine unrelated clocks.
        let trace =
            (!features.is_empty() && renderer.queue.get_timestamp_period() == 1.).then(|| {
                let timers = Timers::new(&renderer.device, samples);
                world.set_profile_queries(Some(timers.queries.clone()));
                Trace {
                    adapter: adapter.clone(),
                    timers,
                    boundaries: Vec::with_capacity(samples),
                }
            });
        Ok((renderer, world, Self { clock, trace }))
    }

    pub(crate) fn release(&mut self, frame: usize) {
        self.clock.release(frame);
    }

    pub(crate) fn submit(
        &mut self,
        instance: &wgpu::Instance,
        queue: &wgpu::Queue,
        mut commands: FrameCommands,
        measured: bool,
    ) -> Result<(), Error> {
        let trace = self.trace.as_mut().filter(|_| measured);
        if let Some(t) = &trace {
            // Maps may have been submitted during culling. In that case the
            // final buffer starts at the main scene, after the silhouette.
            let first = if commands.shadow_first { 2 } else { 0 };
            t.timers.resolve_ranges(
                &mut commands.encoder,
                &[(first, first + 1), (7, 8)],
                self.clock.count(),
            );
        }
        let buffer = commands.encoder.finish();
        let sent = trace.as_ref().map_or(0, |t| t.now());
        queue.submit([buffer]).ok_or("GPU submission failed")?;
        self.clock.finish(measured, || {
            instance.poll_all(true);
        })?;
        if let Some(t) = trace {
            t.boundaries.push([sent, t.now()]);
        }
        Ok(())
    }

    pub(crate) fn save(self, instance: &wgpu::Instance, stems: &[&str]) -> Result<usize, Error> {
        for stem in stems {
            self.clock.save(stem)?;
        }
        if self.clock.tracing() {
            let mut out = String::from("queue_ns,final_buffer_ns,completion_ns\n");
            if let Some(trace) = self.trace {
                let ticks = trace.timers.read(instance)?;
                for (row, [sent, seen]) in ticks.into_iter().zip(trace.boundaries) {
                    let [scene, _, shadow, _, _, _, _, last] = row;
                    let [wait, gpu, wake] = stages(sent, scene.max(shadow), last, seen);
                    writeln!(out, "{wait},{gpu},{wake}")?;
                }
            } else {
                for _ in 0..self.clock.count() {
                    out.push_str("0,0,0\n");
                }
            }
            for stem in stems {
                frottle_workers::write_flight_report(&format!("{stem}-gpu"), &out, None)?;
            }
        }
        Ok(self.clock.count())
    }
}

impl Trace {
    fn now(&self) -> u64 {
        self.adapter
            .get_presentation_timestamp()
            .0
            .try_into()
            .unwrap_or_default()
    }
}

fn stages(sent: u64, start: u64, end: u64, observed: u64) -> [u64; 3] {
    if sent == 0 || start < sent || end < start || observed < end {
        return [0; 3];
    }
    [start - sent, end - start, observed - end]
}

#[test]
fn trace_keeps_queue_execution_and_completion_separate() {
    assert_eq!(
        stages(5_000_000_000, 5_000_250_000, 5_009_750_000, 5_009_800_000),
        [250_000, 9_500_000, 50_000]
    );
    for [sent, start, end, seen] in [
        [2, 0, 0, 3],
        [0, 1, 2, 3],
        [2, 1, 3, 4],
        [1, 3, 2, 4],
        [1, 2, 4, 3],
    ] {
        assert_eq!(stages(sent, start, end, seen), [0; 3]);
    }
}
