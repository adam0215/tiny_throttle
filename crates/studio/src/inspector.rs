//! CPU timing covers command encoding and submission. Frame intervals include
//! presentation pacing, and are collected only with continuous redraw enabled.
use crate::preview::{Bake, Placement, Preview, stock_mm};
use std::time::Duration;
use tiny_throttle::world::{BakeStats, Place, World};

#[derive(Default)]
struct Runtime {
    cache: bool,
    occlusion: bool,
    distance: bool,
    smoke: bool,
    packed_hdr: bool,
}

impl Runtime {
    fn read(get: impl Fn(&str) -> Option<std::ffi::OsString>) -> Result<Self, String> {
        let flag = |name, default| match get(name) {
            None => Ok(default),
            Some(v) if v == "0" => Ok(false),
            Some(v) if v == "1" => Ok(true),
            Some(v) => Err(format!("{name} expects 0 or 1, got {v:?}")),
        };
        Ok(Self {
            cache: flag("TT_CACHE", true)?,
            occlusion: flag("TT_OCCLUSION", true)?,
            distance: flag("TT_DISTANCE", true)?,
            smoke: flag("TT_SMOKE", false)?,
            packed_hdr: false,
        })
    }
}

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
    runtime: Runtime,
    applied: Placement,
    probes: Option<[[f32; 4]; 6]>,
    baked_sun: Option<[f32; 2]>,
    profiling: bool,
    frames: [f32; 30],
    count: usize,
    cpu: f32,
}

impl Inspector {
    pub(crate) fn isolate(&mut self) {
        frottle_workers::bake::Cache::disable_disk();
        self.runtime.cache = false;
    }

    pub(crate) fn from_env() -> Result<Self, String> {
        Ok(Self {
            runtime: Runtime::read(|key| std::env::var_os(key))?,
            ..Self::default()
        })
    }

    pub(crate) fn reloaded(&mut self, p: &Preview) {
        self.baked_sun = Some([p.settings.azimuth, p.settings.elevation]);
    }

    pub(crate) fn sync(
        &mut self,
        world: &mut World,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        dragging: bool,
        p: &mut Preview,
    ) {
        self.runtime.packed_hdr = device
            .features()
            .contains(wgpu::Features::RG11B10UFLOAT_RENDERABLE);
        world.set_prop_scale(p.diameter / stock_mm(p.drone));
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
        let changed = geometry || probes || world.place() != p.settings.place;
        self.readout.placing = changed && dragging;
        if !self.readout.placing && (changed || p.bake.is_some()) {
            let bake = p.bake.take().unwrap_or(Bake::Quick);
            world.update_scene(
                device,
                queue,
                p.placement.objects(),
                p.probes,
                bake == Bake::Final,
            );
            self.applied = p.placement;
            self.probes = Some(p.probes);
            self.readout.quality = Some(bake);
            *baked_sun = sun;
        }
        self.readout.stale = *baked_sun != sun;
        let course = world.course();
        self.readout.objects = course.boxes.len() + course.parts.len();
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
        let runtime = &self.runtime;
        let hdr = if runtime.packed_hdr {
            "rg11b10f"
        } else {
            "rgba16f"
        };
        let smoke = runtime.smoke && p.settings.place == Place::Skaret;
        state.push_str(&format!(
            r#","hdr":"{hdr}","cache":{},"occlusion":{},"distance":{},"smoke":{smoke}"#,
            runtime.cache, runtime.occlusion, runtime.distance
        ));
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
    fn process_settings_follow_the_world_and_stay_out_of_saved_scenes() -> Result<(), String> {
        let defaults = Runtime::read(|_| None)?;
        assert!(defaults.cache && defaults.occlusion && defaults.distance && !defaults.smoke);
        for key in ["TT_CACHE", "TT_OCCLUSION", "TT_DISTANCE", "TT_SMOKE"] {
            assert!(Runtime::read(|k| (k == key).then(|| "2".into())).is_err());
        }
        let stats = Inspector {
            runtime: Runtime::read(|key| Some(if key == "TT_SMOKE" { "1" } else { "0" }.into()))?,
            ..Inspector::default()
        };
        let mut p = Preview::default();
        p.command("world skaret")?;
        let report = stats.report(&p, 0);
        assert!(
            report.contains(r#""cache":false,"occlusion":false,"distance":false,"smoke":true"#)
        );
        assert!(!p.export().contains("smoke"));
        p.command("world koket")?;
        assert!(stats.report(&p, 0).contains(r#""smoke":false"#));
        Ok(())
    }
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
