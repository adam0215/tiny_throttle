//! CPU timing covers command encoding and submission. Frame intervals include
//! presentation pacing, and are collected only with continuous redraw enabled.
use crate::preview::{Bake, Preview, STOCK_MM};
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
    pub samples: usize,
}

#[derive(Default)]
pub(crate) struct Inspector {
    pub readout: Readout,
    frames: [f32; 30],
    count: usize,
    cpu: f32,
}

impl Inspector {
    pub(crate) fn sync(
        &mut self,
        world: &mut World,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        old: &Preview,
        p: &mut Preview,
    ) {
        world.set_prop_scale(p.diameter / STOCK_MM);
        world.set_studio(p.gpu());
        if old.placement != p.placement {
            world.place(device, queue, p.placement.boxes());
            self.readout.stale = true;
        }
        let previous = old.settings;
        if previous.azimuth != p.settings.azimuth || previous.elevation != p.settings.elevation {
            self.readout.stale = true;
        }
        if let Some(bake) = p.bake.take() {
            world.bake(device, queue, bake == Bake::Final);
            self.readout.quality = Some(bake);
            self.readout.stale = false;
        }
        self.readout.objects = world.boxes().len();
        self.readout.bake = world.stats();
        if old.profile != p.profile {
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
        state.push_str(&format!(r#","colliders":{},"bake":"{quality}","stale":{},"bake_ms":{},"cache_hits":{},"stages":{},"samples":{},"fps":{},"p95_ms":{},"cpu_ms":{},"budget_ms":14.286}}"#,r.objects,r.stale,b.elapsed_ms,b.hits,b.stages,r.samples,r.fps,r.frame_p95,r.cpu_ms));
        state
    }
}
