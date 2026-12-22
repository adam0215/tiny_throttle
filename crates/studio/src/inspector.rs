//! CPU timing covers command encoding and submission. Frame intervals include
//! presentation pacing, and are collected only with continuous redraw enabled.
use crate::preview::{Bake, Placement, Preview, STOCK_MM};
use std::time::Duration;
use tiny_throttle::world::{BakeStats, World};

#[derive(Default, Clone, Copy, PartialEq)]
pub(crate) struct Readout {
    pub fps: f32,
    pub frame_p95: f32,
    pub cpu_ms: f32,
    pub objects: usize,
    pub bake: BakeStats,
    pub quality: Option<Bake>,
    pub stale: bool,
    pub placing: bool,
    pub shader_error: bool,
    pub samples: usize,
}

#[derive(Default)]
pub(crate) struct Inspector {
    pub readout: Readout,
    applied: Placement,
    probes: Option<[[f32; 4]; 6]>,
    baked_sun: Option<[f32; 2]>,
    profiling: bool,
    frames: [f32; 30],
    count: usize,
    cpu: f32,
}

impl Inspector {
    pub(crate) fn reloaded(&mut self, p: &Preview) {
        self.baked_sun = Some([p.settings.azimuth, p.settings.elevation]);
        self.readout.quality = Some(Bake::Quick);
    }

    pub(crate) fn sync(
        &mut self,
        world: &mut World,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        dragging: bool,
        p: &mut Preview,
    ) {
        world.set_prop_scale(p.diameter / STOCK_MM);
        world.set_studio(p.gpu());
        let sun = [p.settings.azimuth, p.settings.elevation];
        let baked_sun = self.baked_sun.get_or_insert_with(|| {
            let s = tiny_throttle::world::StudioSettings::default();
            [s.azimuth, s.elevation]
        });
        // A placement rebuilds collision data and triggers its own quick bake.
        // During drag, update the ruler, then bake once on release.
        let geometry = self.applied.objects() != p.placement.objects();
        let probes = self.probes.unwrap_or(tiny_throttle::world::PROBES) != p.probes;
        let changed = geometry || probes;
        self.readout.placing = changed && dragging;
        if changed && !dragging {
            if geometry {
                world.place(device, queue, p.placement.objects());
            }
            if probes {
                world.set_probes(device, queue, p.probes);
                self.probes = Some(p.probes);
            }
            self.applied = p.placement;
            self.readout.quality = Some(Bake::Quick);
            *baked_sun = sun;
            if p.bake == Some(Bake::Quick) {
                p.bake = None;
            }
        }
        if let Some(bake) = p.bake.take() {
            world.bake(device, queue, bake == Bake::Final);
            self.readout.quality = Some(bake);
            *baked_sun = sun;
        }
        self.readout.stale = *baked_sun != sun;
        self.readout.objects = world.boxes().len();
        self.readout.bake = world.stats();
        if self.profiling != p.profile {
            self.profiling = p.profile;
            self.count = 0;
            self.cpu = 0.;
            self.readout.samples = 0;
        }
    }

    pub(crate) fn frame(&mut self, dt: Duration, cpu: Duration) {
        if let Some(slot) = self.frames.get_mut(self.count) {
            *slot = dt.as_secs_f32() * 1000.;
            self.cpu += cpu.as_secs_f32() * 1000.;
            self.count += 1;
        }
        if self.count == self.frames.len() {
            let n = self.count as f32;
            self.frames.sort_unstable_by(f32::total_cmp);
            self.readout.frame_p95 = self.frames[28];
            self.readout.fps = 1000. * n / self.frames.iter().sum::<f32>().max(0.001);
            self.readout.cpu_ms = self.cpu / n;
            self.readout.samples = self.readout.samples.saturating_add(self.count);
            self.count = 0;
            self.cpu = 0.;
        }
    }

    pub(crate) fn report(&self, p: &Preview, revision: u64) -> String {
        let mut state = p.state(revision);
        state.pop();
        let r = self.readout;
        let b = r.bake;
        let quality = match r.quality {
            Some(Bake::Quick) => "quick",
            Some(Bake::Final) => "final",
            None => "startup",
        };
        state.push_str(&format!(r#","shader_error":{},"colliders":{},"bake":"{quality}","stale":{},"bake_ms":{},"cache_hits":{},"stages":{},"samples":{},"fps":{},"p95_ms":{},"cpu_ms":{},"budget_ms":14.286}}"#,r.shader_error,r.objects,r.stale,b.elapsed_ms,b.hits,b.stages,r.samples,r.fps,r.frame_p95,r.cpu_ms));
        state
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profiler_reports_presentation_intervals_separately_from_submit_time() {
        let mut stats = Inspector::default();
        for i in 0..30 {
            stats.frame(
                Duration::from_millis(if i < 28 { 10 } else { 40 }),
                Duration::from_millis(2),
            );
        }
        let r = stats.readout;
        assert_eq!(r.frame_p95, 40.);
        assert!((r.fps - 83.3333).abs() < 0.001);
        assert_eq!(r.cpu_ms, 2.);
    }
}
