//! Static geometry and sun visibility are uploaded once. Flight updates
//! the camera, craft, floating fixtures and local fluid disturbances.
pub mod bake_data;
mod bloom;
mod daylight;
pub use daylight::TimeOfDay;
mod decals;
mod draw;
pub use draw::passes;
mod drift;
mod fluid;
mod load;
mod pipelines;
mod resources;
use pipelines::{Depth, extent, frame_attachment, pipeline, texture};
#[cfg(feature = "native")]
pub use resources::inventory;
mod environment;
mod foliage;
mod haze;
mod land;
mod lighting;
mod meadow;
mod penumbra;
#[cfg(feature = "native")]
mod radio;
mod scans;
mod settings;
mod sky;
mod spray;
mod surfaces;
mod terrain;
mod water;
mod workshop;
pub use settings::{BakeStats, StudioSettings};
pub use workshop::{Camera as BenchCamera, Workshop};
mod blueprint;
mod mesh;

use bytemuck::{Pod, Zeroable};
use frottle_flight::Drone;
use glam::{Mat4, Vec3};
use mesh::{
    Geometry,
    model::{Craft, Fleet},
};
use std::cell::{Cell, RefCell};
use std::f32::consts::TAU;
use wgpu::util::DeviceExt;

pub use blueprint::{Place, editor, orchard_line};
/// Gallery label, eye and target in metres, vertical field of view in radians.
pub type Shot = (&'static str, [f32; 3], [f32; 3], f32);

pub use environment::probe_half_extents;
pub use mesh::Model;
pub use spray::Splash;
pub use water::FlightScene;
pub const PROBES: [[f32; 4]; 6] = environment::CENTERS;

macro_rules! shader_files {
    ($($name:literal),+) => {
        pub const SHADERS: &[&str] = &[$($name),+];
        const EMBEDDED: &str = concat!($(include_str!(concat!("world/", $name)), "\n"),+);
        #[cfg(feature = "native")]
        static SOURCES: &[(&str, &[u8])] = &[
            $((concat!("src/world/", $name), include_bytes!(concat!("world/", $name)))),+
        ];
    };
}
shader_files!(
    "blueprint.wgsl",
    "lighting.wgsl",
    "transport.wgsl",
    "atmosphere.wgsl",
    "environment.wgsl",
    "craft.wgsl",
    "bench_craft.wgsl",
    "materials.wgsl",
    "terrain.wgsl",
    "interior.wgsl",
    "bloom.wgsl",
    "penumbra.wgsl",
    "stock.wgsl",
    "paving.wgsl",
    "regional.wgsl",
    "airflow.wgsl",
    "foliage.wgsl",
    "meadow.wgsl",
    "spray.wgsl",
    "drift.wgsl",
    "water.wgsl",
    "runup.wgsl",
    "haze.wgsl",
    "decals.wgsl"
);

pub struct View {
    pub drone: Drone,
    pub showcase: bool,
    pub fpv: bool,
    pub vp: Mat4,
    pub eye: Vec3,
    pub body: Mat4,
    pub time: f32,
    pub rpm: [f32; 4],
    /// Measured shaft angles in radians. Speed-only camera tracks use the viewer clock.
    pub phase: Option<[f32; 4]>,
    pub airflow: [f32; 3],
    pub wind: [f32; 2],
    pub splash: Option<Splash>,
}

impl View {
    fn frustum(&self) -> frottle_frame::Frustum {
        frottle_frame::Frustum::new(self.vp.transpose().to_cols_array_2d(), self.eye.into())
    }

    /// Preserve millimetre-scale joints at the far end of the course while
    /// keeping the 7 mm near plane clear of the physical camera housing.
    pub fn projection(vertical_fov: f32, aspect: f32) -> Mat4 {
        glam::camera::rh::proj::directx::perspective_infinite_reverse(vertical_fov, aspect, 0.007)
    }
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Uniforms {
    vp: [f32; 16],
    rays: [f32; 16],
    body: [f32; 16],
    light: [f32; 16],
    shadow_scale: [f32; 4],
    receiver: [f32; 4],
    splash: [[f32; 4]; 4],
    rebound: [[f32; 4]; 2],
    eye_showcase: [f32; 4],
    sun: [f32; 4],
    phase: [f32; 4],
    rpm: [f32; 4],
    prop: [f32; 4],
    mirror: [f32; 4],
    key: [f32; 4],
    air: [f32; 4],
    switches: [u32; 4],
    finish: [f32; 4],
    texture: [f32; 4],
    selected: [u32; 4],
    probes: [[f32; 4]; 6],
    palette: [[f32; 4]; 26],
    lamps: [[f32; 4]; 2],
    effects: [f32; 4],
    location: [f32; 4],
    water: [f32; 4],
    scatter: [f32; 4],
    dust: [f32; 4],
    volume: [f32; 4],
    atmosphere: [f32; 4],
    skylight: [[f32; 4]; 4],
    wind: [f32; 4],
    ambient: [f32; 4],
    solar: [f32; 4],
    wake: [f32; 4],
    immersion: [f32; 4],
    discs: [[f32; 4]; 4],
    moorings: mesh::mooring::Poses,
    lattice: water::Lattice,
    traces: [[f32; 4]; 3],
}

// Integrate only the elapsed simulation interval. Multiplying the latest RPM
// by time since launch would make every throttle change teleport the blades.
#[derive(Clone, Copy, Default)]
struct Rotors {
    drone: Drone,
    time: f32,
    phase: [f32; 4],
    rpm: [f32; 4],
}

impl Rotors {
    fn advance(mut self, drone: Drone, time: f32, rpm: [f32; 4]) -> Self {
        if drone != self.drone || time == 0. {
            return Self {
                drone,
                time,
                rpm,
                phase: [0.; 4],
            };
        }
        let dt = time - self.time;
        if dt == 0. {
            return self;
        }
        // The later sample supplies the speed in both directions. Undoing
        // the interval then cancels the spin, even during acceleration.
        let speeds = if dt < 0. { self.rpm } else { rpm };
        for (phase, speed) in self.phase.iter_mut().zip(speeds) {
            *phase = (*phase + dt * speed * (TAU / 60.)).rem_euclid(TAU);
        }
        self.time = time;
        self.rpm = rpm;
        self
    }
}

const SAMPLES: u32 = 4;

pub fn optional_features(adapter: &wgpu::Adapter) -> wgpu::Features {
    (adapter.features() & (wgpu::Features::SHADER_F16 | wgpu::Features::TEXTURE_COMPRESSION_ASTC))
        | bloom::feature(adapter)
}

pub struct World {
    revisions: mesh::scene_packet::Revisions,
    profile_mask: u32,
    worker: Option<RefCell<frottle_workers::FrameWorker<draw::Selection>>>,
    detail_scale: f32,
    full_detail: bool,
    queries: Option<wgpu::QuerySet>,
    obstacles: Vec<frottle_flight::Obstacle>,
    site: blueprint::Site,
    maps: lighting::Maps,
    transport: lighting::Transport,
    scrubbing: bool,
    data: wgpu::BindGroup,
    cast_sun: wgpu::RenderPipeline,
    caster: wgpu::BindGroup,
    swatch: Option<Geometry>,
    collisions: Option<Geometry>,
    placements: Vec<editor::Object>,
    settings: StudioSettings,
    stats: BakeStats,
    quality: bake_data::Quality,
    fleet: Fleet,
    aircraft: [wgpu::RenderPipeline; 2],
    showcase: wgpu::RenderPipeline,
    showcase_data: wgpu::BindGroup,
    bench_aircraft: [wgpu::RenderPipeline; 2],
    cast: wgpu::RenderPipeline,
    key_caster: wgpu::BindGroup,
    key_drone: Cell<Option<Drone>>,
    depth: wgpu::TextureView,
    color: wgpu::TextureView,
    glow: bloom::Chain,
    format: wgpu::TextureFormat,
    dimensions: [u32; 2],
    solid: wgpu::RenderPipeline,
    finishes: Option<mesh::Finishes>,
    foliage: wgpu::RenderPipeline,
    sprigs: wgpu::RenderPipeline,
    panes: [wgpu::RenderPipeline; 2],
    horizon: wgpu::RenderPipeline,
    hills: wgpu::RenderPipeline,
    earth: wgpu::RenderPipeline,
    grass: wgpu::RenderPipeline,
    cover: Option<meadow::Meadow>,
    ocean: wgpu::RenderPipeline,
    runup: wgpu::RenderPipeline,
    spray: wgpu::RenderPipeline,
    drift: drift::Drift,
    lighting: Uniforms,
    rotors: Cell<Rotors>,
    eye: Cell<haze::Eye>,
}

impl World {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        Self::build(device, queue, format, [width, height], None, EMBEDDED, None)
    }

    /// Flight and reproducible rehearsals can fold out the unused inspection
    /// branches. The live editor keeps one shader with uniform-driven switches.
    pub fn flight(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        settings: StudioSettings,
    ) -> Self {
        Self::build(
            device,
            queue,
            format,
            [width, height],
            Some(settings),
            EMBEDDED,
            None,
        )
    }

    fn build(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        [width, height]: [u32; 2],
        fixed: Option<StudioSettings>,
        body: &str,
        previous: Option<&Self>,
    ) -> Self {
        let start = std::time::Instant::now();
        let settings = previous.map(|w| w.settings).or(fixed).unwrap_or_default();
        let quality = previous.map_or(bake_data::Quality::Quality, |w| w.quality);
        let placements = previous.map(|w| w.placements.clone()).unwrap_or_default();
        let revisions = previous.map(|w| w.revisions.clone()).unwrap_or_default();
        let source = revisions.clone();
        // These maps are independent of site geometry and light transport.
        // Overlap even a cold material bake with the per-site preparation.
        let materials = frottle_workers::bake::prepare(surfaces::detail);
        let assets = frottle_workers::bake::prepare(move || {
            let mut scene = source.scene(settings.place);
            scene.place(&placements);
            let data = load::Assets::prepare(scene, settings, quality, fixed.is_none());
            (data, placements)
        });
        let half = device.features().contains(wgpu::Features::SHADER_F16);
        let shader = Self::shader(device, fixed, body);
        let layout = lighting::layout(device);
        let shared = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Precision Lab"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let indexed = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Visible scene"),
            bind_group_layouts: &[Some(&layout), Some(&mesh::transform_layout(device))],
            ..Default::default()
        });
        let hdr = bloom::format(device);
        let pass = |v, f| pipeline(device, &shader, v, Some((f, hdr)), Some(&shared));
        let scene_pass = |v, f| pipeline(device, &shader, v, Some((f, hdr)), Some(&indexed));
        let aircraft = ["shell", "finish"].map(|entry| pass("craft", entry));
        let showcase = pipeline(device, &shader, "craft", Some(("showcase", hdr)), None);
        let bench_aircraft = ["bench_solid", "bench_finish"]
            .map(|entry| pipeline(device, &shader, "craft", Some((entry, hdr)), None));
        // The kitchen has no shore passes. Glass, panes, timber and bark
        // already leave the generic batch in mesh::family. Keep the live
        // material editor and the separate collision mesh on the full path.
        let furnishings = fixed.is_some_and(|s| {
            s.place == Place::Koket && s.mode != 1 && s.debug != 7 && s.roughness < 0.
        });
        let solid = scene_pass(
            "lit_mesh",
            if furnishings { "furnishings" } else { "paint" },
        );
        let foliage = scene_pass("branch", "foliage");
        let sprigs = scene_pass("sprig", "leaf");
        let panes = [
            scene_pass("pane_mesh", "inside_pane"),
            scene_pass("pane_mesh", "outside_pane"),
        ];
        let horizon = pass("screen", "landscape");
        let hills = pass("ridge", "peaks");
        let earth = pass("relief", "soil");
        let grass = pass("meadow", "grass");
        let ocean = pass("ocean", "sea_surface");
        let runup = pass("runup", "white_water");
        let spray = pass("eject", "spray");
        let floating = pass("drift", "airborne");
        let cast = pipeline(device, &shader, "cast_key", None, None);
        let cast_sun = pipeline(device, &shader, "cast_sun", None, None);
        let (data, placements) = assets.finish();
        let load::Assets {
            scene,
            mut site,
            baked,
            geometry,
            collisions,
            swatch,
            wear,
            seeds,
            patches,
        } = data;
        let cover = seeds.upload(device);
        let drift = drift::Drift::new(device, floating, &scene.batch, &site.fleet.tags, site.place);

        let collisions = collisions.map(|mesh| mesh.upload(device));
        let swatch = swatch.map(|mesh| mesh.upload(device));
        let decals = decals::upload(device, queue, &wear);
        let geometry = geometry.upload(device);
        let finishes = (fixed.is_none()
            || (settings.place != Place::Blueprint && settings.mode != 1 && settings.debug != 7))
            .then(|| geometry.finishes(&solid, fixed.is_none(), scene_pass));
        let mut lighting = Uniforms {
            sun: [0., 0., 1., f32::from(format.has_srgb_suffix())],
            probes: settings.place.probes(),
            location: [settings.place as u8 as f32, 0., 0., 0.],
            lamps: blueprint::LAMPS,
            palette: settings.palette(),
            prop: [1., 0., 0., 0.],
            ..Uniforms::zeroed()
        };
        if let Some(old) = previous {
            lighting.prop = old.lighting.prop;
            lighting.probes = old.lighting.probes;
        }
        lighting.set_sun(settings);
        lighting.tune(settings);
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Flight uniforms"),
            contents: bytemuck::bytes_of(&lighting),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let binding = [(0, uniform.as_entire_binding())];
        let caster = environment::group(device, &cast_sun, &binding);
        let key_caster = environment::group(device, &cast, &binding);
        let shadow = |size| {
            texture(
                device,
                size,
                size,
                wgpu::TextureFormat::Depth32Float,
                1,
                wgpu::TextureUsages::TEXTURE_BINDING,
            )
        };
        let (detail, hit) = materials.finish();
        let fleet = previous.map_or_else(|| Fleet::new(device, queue), |old| old.fleet.clone());
        let mut maps = lighting::Maps {
            airframes: fleet.reflections.clone(),
            water: None,
            haze: None,
            land: patches.map(|p| p.upload(device)),
            terrain: terrain::Terrain::new(device, lighting, settings.place),
            scans: (fixed.is_none() || settings.place != Place::Blueprint).then(|| {
                scans::upload(
                    device,
                    queue,
                    fixed.is_none() || settings.place == Place::Koket,
                )
            }),
            swatch_data: None,
            decals,
            tiles: environment::runway(device, queue, &shader, &uniform),
            layout,
            uniform,
            shader,
            key: shadow(1536),
            silhouette: shadow(256),
            scene: geometry,
            material: surfaces::maps(device, queue, &detail, fixed.map(|s| s.place)),
            sky: None,
        };
        let report = baked.report;
        // The studio key light is never sampled during flight. Its small
        // standalone layout leaves a texture slot for the body-space image.
        let filter = device.create_sampler(&wgpu::SamplerDescriptor {
            compare: Some(wgpu::CompareFunction::LessEqual),
            min_filter: wgpu::FilterMode::Linear,
            mag_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let showcase_data = environment::group(
            device,
            &showcase,
            &[
                (0, maps.uniform.as_entire_binding()),
                (2, wgpu::BindingResource::Sampler(&filter)),
                (27, wgpu::BindingResource::TextureView(&maps.key)),
            ],
        );
        let (data, transport) = maps.bind(device, queue, lighting, baked, &site);
        if fixed.is_some() {
            site.shore.uploaded();
        }
        let stats = BakeStats {
            elapsed_ms: start.elapsed().as_secs_f32() * 1000.,
            hits: report.hits + u32::from(hit),
            stages: report.stages + 1,
        };
        eprintln!(
            "{} {} · {hdr:?} · half RGB {half} · materials cached {hit} · GPU work submitted at {:.1} ms",
            settings.place.name(),
            report,
            stats.elapsed_ms
        );
        let glow = bloom::Chain::new(device, &maps, format, width, height);
        Self {
            revisions,
            glow,
            profile_mask: passes::FULL,
            worker: fixed
                .and_then(|_| frottle_workers::FrameWorker::start(draw::Selection::collect).ok())
                .map(RefCell::new),
            detail_scale: 1.,
            full_detail: false,
            queries: None,
            site,
            obstacles: scene.obstacles,
            maps,
            transport,
            scrubbing: false,
            data,
            swatch,
            collisions,
            placements,
            quality,
            settings,
            stats,
            fleet,
            aircraft,
            showcase,
            showcase_data,
            bench_aircraft,
            cast,
            key_caster,
            cast_sun,
            caster,
            key_drone: Cell::new(None),
            lighting,
            rotors: Cell::default(),
            eye: Cell::default(),
            solid,
            finishes,
            foliage,
            sprigs,
            panes,
            hills,
            earth,
            grass,
            cover,
            ocean,
            runup,
            spray,
            drift,
            horizon,
            depth: frame_attachment(device, width, height, wgpu::TextureFormat::Depth32Float),
            color: frame_attachment(device, width, height, hdr),
            format,
            dimensions: [width, height],
        }
    }

    /// Studio validates a replacement off the draw path. A rejected edit leaves
    /// both the active pipelines and all scene state intact.
    pub fn reload_shader(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        source: &str,
    ) -> Result<(), String> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let candidate = Self::shader(device, None, source);
        if let Some(error) = pollster::block_on(scope.pop()) {
            let info = pollster::block_on(candidate.get_compilation_info());
            return Err(format!("{error}\n{:#?}", info.messages));
        }
        drop(candidate);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let next = Self::build(
            device,
            queue,
            self.format,
            self.dimensions,
            None,
            source,
            Some(self),
        );
        if let Some(error) = pollster::block_on(scope.pop()) {
            return Err(error.to_string());
        }
        *self = next;
        Ok(())
    }

    /// Isolate the moving reflection without removing the aircraft or its shadow.
    pub const OMIT_AIRFRAME_REFLECTION: u32 = passes::OMIT_AIRFRAME_REFLECTION;

    /// Offline cameras can afford finer meshes beyond gameplay distances.
    pub fn set_detail_scale(&mut self, scale: f32) {
        self.detail_scale = scale.clamp(1., 3.);
    }

    /// Offline main view only. Keep the gameplay and reflection budgets separate.
    pub fn set_full_detail(&mut self, enabled: bool) {
        self.full_detail = enabled;
    }

    /// Place the paired wave-tank paddles in a six-metre test patch.
    /// Pass None to resume tracking the quad in ordinary flight.
    pub fn set_wave_tank(&mut self, centre: Option<glam::Vec2>) {
        if let Some(water) = &mut self.maps.water {
            water.set_paddles(centre.filter(|p| p.is_finite()));
        }
    }

    /// Start a smoke test at the mouth of an authored chimney.
    pub fn light_stove(&mut self) -> Option<Vec3> {
        self.drift.light_stove()
    }

    /// Reconstruct local smoke for a paused view without driving flight ticks.
    pub fn prepare_still(&self, view: &View) {
        self.drift.preroll(view);
    }

    /// Select [passes] for a profiler stage or a paired image comparison.
    pub fn set_profile_mask(&mut self, mask: u32) {
        self.profile_mask = mask;
    }

    /// Recompute the same camera pose when comparing selection paths.
    pub fn invalidate_visibility(&mut self) {
        self.maps.scene.invalidate_visibility();
    }

    /// Main camera scenery only. Query after submission in the offscreen profiler.
    pub fn scenery_load(&self) -> [u64; 3] {
        self.maps.scene.load()
    }
    pub fn set_profile_queries(&mut self, queries: Option<wgpu::QuerySet>) {
        self.queries = queries;
    }
    fn stamps(&self, start: u32) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.queries
            .as_ref()
            .map(|query_set| wgpu::RenderPassTimestampWrites {
                query_set,
                beginning_of_pass_write_index: Some(start),
                end_of_pass_write_index: Some(start + 1),
            })
    }

    pub fn set_studio(&mut self, settings: StudioSettings) {
        self.settings = settings;
        self.lighting.tune(settings);
    }

    pub fn time(&self) -> Option<TimeOfDay> {
        self.settings.time
    }

    /// Commit a local hour without reloading geometry, resetting flight or
    /// baking a new diffuse field for every position of the slider.
    pub fn set_time(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, time: TimeOfDay) {
        self.change_time(device, queue, time, false);
    }

    /// During a gesture use a single global shadow and sky reflection.
    /// Finish with set_time, even if the last preview has the same hour.
    pub fn preview_time(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, time: TimeOfDay) {
        self.change_time(device, queue, time, true);
    }

    fn change_time(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        time: TimeOfDay,
        scrub: bool,
    ) {
        if self.time() == Some(time) && (!self.scrubbing || scrub) {
            return;
        }
        let manual = self.time().is_none();
        self.settings.time = Some(time);
        self.lighting.tune(self.settings);
        if manual {
            self.update_scene(
                device,
                queue,
                &self.placements.clone(),
                self.lighting.probes,
                self.quality == bake_data::Quality::Quality,
            );
            return;
        }
        self.scrubbing = scrub;
        self.lighting.set_sun(self.settings);
        self.maps
            .terrain
            .refresh(device, self.lighting, self.settings.place);
        self.data = self.maps.relight(
            device,
            queue,
            self.lighting,
            &self.transport,
            &self.site,
            if scrub {
                lighting::Update::Scrub
            } else {
                lighting::Update::Commit
            },
        );
    }

    pub fn stats(&self) -> BakeStats {
        self.stats
    }

    /// One commit per Studio gesture or command batch, including a final
    /// bake requested in the same edit as geometry and probe changes.
    pub fn update_scene(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        placements: &[editor::Object],
        probes: [[f32; 4]; 6],
        final_quality: bool,
    ) -> BakeStats {
        let start = std::time::Instant::now();
        let mut scene = self.revisions.scene(self.settings.place);
        scene.place(placements);
        if probes
            .iter()
            .all(|p| p.iter().all(|x| x.is_finite()) && p[3] > 0.)
        {
            self.lighting.probes = probes;
        }
        let quality = if final_quality {
            bake_data::Quality::Quality
        } else {
            bake_data::Quality::Quick
        };
        let data = bake_data::for_settings(&scene, self.settings, quality);
        if self.revisions.dirty
            || self.placements != placements
            || self.site.place != self.settings.place
            || (self.site.place.water().is_some() && self.site.shore.atlas.is_empty())
        {
            self.revisions.dirty = false;
            self.site = blueprint::Site::build(&scene);
            self.cover = meadow::Seeds::bake(&self.site, &scene).upload(device);
            self.maps.land = land::Patches::bake(&self.site).map(|p| p.upload(device));
            self.lighting.location[0] = f32::from(self.settings.place as u8);
            self.placements = placements.to_vec();
            self.collisions = load::collisions(self.site.course(&scene.obstacles))
                .map(|mesh| mesh.upload(device));
            self.maps.decals = decals::atlas(device, queue, &scene);
            self.drift
                .replant(&scene.batch, &self.site.fleet.tags, self.site.place);
            self.maps.scene = Geometry::upload_tagged(
                device,
                scene.batch,
                Some(self.site.place),
                &self.site.fleet.tags,
            );
            self.obstacles = scene.obstacles;
        }
        self.quality = quality;
        self.scrubbing = false;
        self.maps
            .scene
            .classify_receivers(queue, data.chart_table(self.site.place));
        self.lighting.set_sun(self.settings);
        self.maps
            .terrain
            .refresh(device, self.lighting, self.settings.place);
        let report = data.report;
        (self.data, self.transport) =
            self.maps
                .bind(device, queue, self.lighting, data, &self.site);
        self.stats = BakeStats {
            elapsed_ms: start.elapsed().as_secs_f32() * 1000.,
            hits: report.hits,
            stages: report.stages,
        };
        self.stats
    }

    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        self.dimensions = [width, height];
        self.depth = frame_attachment(device, width, height, wgpu::TextureFormat::Depth32Float);
        self.color = frame_attachment(device, width, height, bloom::format(device));
        self.glow = bloom::Chain::new(device, &self.maps, self.format, width, height);
    }

    pub fn place(&self) -> Place {
        self.site.place
    }

    pub fn course(&self) -> frottle_flight::Course<'_> {
        self.site.course(&self.obstacles)
    }

    pub fn boxes(&self) -> &[frottle_flight::Obstacle] {
        &self.obstacles
    }

    /// Validate the complete Studio edit before replacing the previous models.
    pub fn reload_models(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        data: &[u8],
    ) -> Result<(), &'static str> {
        self.fleet.reload(device, queue, data)?;
        self.key_drone.set(None);
        Ok(())
    }

    pub fn set_prop_scale(&mut self, scale: f32) {
        self.lighting.prop[0] = scale;
    }

    fn craft(&self, drone: Drone) -> &Craft {
        self.fleet.get(drone)
    }

    fn prop(&self, drone: Drone) -> [f32; 4] {
        [
            self.lighting.prop[0],
            drone.prop_radius_m() * 1000.,
            f32::from(drone.cells()),
            f32::from(drone.capacity_mah()),
        ]
    }
}

// Exercise the exact concatenation and specialisations sent to wgpu.
// This also runs without an adapter on machines that cannot boot Metal.
#[cfg(any(test, feature = "native"))]
#[cfg_attr(test, test)]
fn material_shaders_validate_for_flight_and_studio() -> Result<(), String> {
    use wgpu::naga::{
        front::wgsl,
        valid::{Capabilities, ValidationFlags, Validator},
    };
    let presets = Place::ALL
        .into_iter()
        .map(|p| Some(p.lighting()))
        .chain([None]);
    for fixed in presets {
        for half in [false, true] {
            let source = World::shader_source(fixed, half, EMBEDDED);
            let module = wgsl::parse_str(&source).map_err(|e| e.emit_to_string(&source))?;
            let mut validator = Validator::new(ValidationFlags::all(), Capabilities::all());
            validator
                .validate(&module)
                .map_err(|e| e.emit_to_string(&source))?;
            // Ensure new members agree with the host layout even if they
            // have been optimised away from some entry points.
            let size = module.types.iter().find_map(|(_, ty)| {
                if ty.name.as_deref() == Some("Flight")
                    && let wgpu::naga::TypeInner::Struct { span, .. } = ty.inner
                {
                    Some(span as usize)
                } else {
                    None
                }
            });
            if size != Some(size_of::<Uniforms>()) {
                return Err("Flight shader and host uniform sizes differ".into());
            }
            let packed = module.types.iter().find_map(|(_, ty)| {
                if ty.name.as_deref() == Some("Transform")
                    && let wgpu::naga::TypeInner::Struct { span, members } = &ty.inner
                {
                    Some((*span, members.iter().map(|m| m.offset).collect::<Vec<_>>()))
                } else {
                    None
                }
            });
            if packed != Some((64, vec![0, 16, 32, 48, 56, 60])) {
                return Err("Transform layout differs between host and shader".into());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
#[ignore = "requires a Metal device"]
fn render_offscreen() -> Result<(), Box<dyn std::error::Error>> {
    use glam::camera::rh::view;
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let format = wgpu::TextureFormat::Bgra8UnormSrgb;
    let mut world = World::new(&device, &queue, format, 320, 240);
    world.resize(&device, 640, 360);
    let output = crate::readback::target(&device, format, [640, 360]);
    let target = output.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let eye = Vec3::new(-1.5, 0., 1.4);
    let camera = View {
        showcase: false,
        fpv: false,
        vp: View::projection(1.2, 640. / 360.) * view::look_to_mat4(eye, Vec3::X, Vec3::Z),
        eye,
        body: Mat4::from_translation(Vec3::Z),
        time: 1.,
        rpm: [8500.; 4],
        drone: Default::default(),
        airflow: [0.; 3],
        wind: [0.; 2],
        phase: None,
        splash: None,
    };
    world.draw(&queue, &mut encoder, &target, &camera);
    queue.submit([encoder.finish()]);
    Ok(())
}

#[cfg(test)]
#[test]
fn accelerating_rotors_pause_and_rewind_with_the_flight_clock() {
    let drone = Drone::Freestyle;
    let start = Rotors::default().advance(drone, 10., [0.; 4]);
    let tick = start.advance(drone, 10.25, [60., 120., 180., 240.]);
    let paused = tick.advance(drone, 10.25, [9600.; 4]);
    assert_eq!(paused.phase, tick.phase);
    let back = paused.advance(drone, 10., [0.; 4]);
    assert!(back.phase.iter().all(|phase| phase.sin().abs() < 1e-5));
    assert_eq!(tick.advance(Drone::Whoop, 10.25, [0.; 4]).phase, [0.; 4]);
    let [a, b, c, d] = tick.phase;
    for (phase, turns) in [(a, 0.25), (b, 0.5), (c, 0.75), (d, 1.)] {
        assert!((phase - turns * TAU).sin().abs() < 1e-5);
    }
}

pub fn test_obstacles() -> Vec<frottle_flight::Obstacle> {
    blueprint::Scene::new().obstacles
}

#[cfg(test)]
#[test]
fn reverse_depth_keeps_camera_clearance_and_resolves_distant_trim() {
    let vp = View::projection(1.2, 16. / 9.);
    let depth = |distance: f32| vp.project_point3(Vec3::NEG_Z * distance).z;
    assert!((depth(0.007) - 1.).abs() < 1e-6);
    assert!(depth(0.001) > 1.);
    assert!(depth(80.) > depth(80.001));
    assert!(depth(1200.) > 0.);
    let ray = vp.inverse().project_point3(Vec3::new(0., 0., 0.5));
    assert!(ray.normalize().abs_diff_eq(Vec3::NEG_Z, 1e-6));
}

/// CPU-only map snapshot for deterministic flight tests without a Metal device.
pub struct TestSite {
    boxes: Vec<frottle_flight::Obstacle>,
    site: blueprint::Site,
}
impl TestSite {
    pub fn for_place(place: Place) -> Self {
        let scene = blueprint::Scene::at(place);
        let site = blueprint::Site::build(&scene);
        Self {
            boxes: scene.obstacles,
            site,
        }
    }
    pub fn course(&self) -> frottle_flight::Course<'_> {
        self.site.course(&self.boxes)
    }
}
