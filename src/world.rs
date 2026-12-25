//! Static geometry and sun visibility are uploaded once. Flight only updates the camera and craft.
pub mod bake_data;
mod bloom;
mod daylight;
pub use daylight::TimeOfDay;
mod decals;
mod drift;
mod environment;
mod foliage;
mod haze;
mod land;
mod lighting;
mod meadow;
mod penumbra;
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
use std::cell::Cell;
use std::f32::consts::TAU;
use wgpu::util::DeviceExt;

pub use blueprint::{Place, editor, orchard_line};
/// Gallery label, eye and target in metres, vertical field of view in radians.
pub type Shot = (&'static str, [f32; 3], [f32; 3], f32);

pub use environment::probe_half_extents;
pub use mesh::Model;
pub use spray::Splash;
pub const PROBES: [[f32; 4]; 6] = environment::CENTERS;

macro_rules! shader_files {
    ($($name:literal),+) => {
        pub const SHADERS: &[&str] = &[$($name),+];
        const EMBEDDED: &str = concat!($(include_str!(concat!("world/", $name)), "\n"),+);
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
    "regional.wgsl",
    "airflow.wgsl",
    "foliage.wgsl",
    "meadow.wgsl",
    "spray.wgsl",
    "drift.wgsl",
    "water.wgsl",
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
    splash: [[f32; 4]; 3],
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
    profile_mask: u8,
    queries: Option<wgpu::QuerySet>,
    obstacles: Vec<frottle_flight::Obstacle>,
    site: blueprint::Site,
    maps: lighting::Maps,
    transport: lighting::Transport,
    scrubbing: bool,
    data: wgpu::BindGroup,
    cast_sun: wgpu::RenderPipeline,
    caster: wgpu::BindGroup,
    swatch: Geometry,
    collisions: Geometry,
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

    fn shader(
        device: &wgpu::Device,
        fixed: Option<StudioSettings>,
        body: &str,
    ) -> wgpu::ShaderModule {
        let half = device.features().contains(wgpu::Features::SHADER_F16);
        let settings = fixed.unwrap_or_default();
        let precision = if half {
            "enable f16; alias LightRgb = vec3<f16>;"
        } else {
            "alias LightRgb = vec3f;"
        };
        // A fixed finish ID lets Metal fold zero metalness into the BRDF.
        // Derive the mask from the same palette as the live inspector.
        let mut metals = 0u32;
        for (i, [_, metal, ..]) in settings.palette().into_iter().enumerate() {
            if metal != 0. {
                metals |= 1 << i;
            }
        }
        let water = settings.place.water();
        let variant = format!(
            "const LIVE = {};
             const PLACE = {}.;
             const CLIP_CHANNEL = {};
             const WET_DECK = {};
             const WATER_MODE = {}.;
             const FLOOR_MAP = {};
             const UNIT_SOFTNESS = {};
             const MIRROR_APERTURE = {};
             const METALS = {metals}u;
             const PRESET = vec4u({}u, {}u, {}u, {}u);
             const TONE = {}.;",
            fixed.is_none(),
            settings.place as u8,
            fixed.is_none() || water.is_some() && !settings.place.sea(),
            water.is_some_and(|s| s.wet_deck.is_some()),
            settings.water_quality,
            settings.place.receiver()[3] > 0.,
            fixed.is_some() && settings.softness == 1.,
            water::APERTURE,
            settings.mode,
            settings.debug,
            settings.reflection,
            u32::from(settings.stochastic),
            settings.tone
        );
        let source = [precision, &variant, &water::spectrum(), body].join("\n");
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Precision Lab"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        })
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
        let assets = frottle_workers::bake::prepare(move || {
            let mut scene = source.scene(settings.place);
            scene.place(&placements);
            let baked = bake_data::for_settings(&scene, settings, quality);
            let wear = decals::bake(&scene);
            let site = blueprint::Site::build(&scene);
            let seeds = meadow::Seeds::bake(&site, &scene);
            let patches = land::Patches::bake(&site);
            (
                scene,
                baked,
                surfaces::detail(),
                wear,
                placements,
                site,
                seeds,
                patches,
            )
        });
        let half = device.features().contains(wgpu::Features::SHADER_F16);
        let shader = Self::shader(device, fixed, body);
        let layout = lighting::layout(device);
        let shared = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Precision Lab"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let hdr = bloom::format(device);
        let pass = |v, f| pipeline(device, &shader, v, Some((f, hdr)), Some(&shared));
        let aircraft = ["shell", "finish"].map(|entry| pass("craft", entry));
        let showcase = pipeline(device, &shader, "craft", Some(("showcase", hdr)), None);
        let bench_aircraft = ["bench_solid", "bench_finish"]
            .map(|entry| pipeline(device, &shader, "craft", Some((entry, hdr)), None));
        let solid = pass("lit_mesh", "paint");
        let foliage = pass("branch", "foliage");
        let sprigs = pass("sprig", "leaf");
        let panes = [pass("mesh", "inside_pane"), pass("mesh", "outside_pane")];
        let horizon = pass("screen", "landscape");
        let hills = pass("ridge", "peaks");
        let earth = pass("relief", "soil");
        let grass = pass("meadow", "grass");
        let ocean = pass("ocean", "sea_surface");
        let spray = pass("eject", "spray");
        let floating = pass("drift", "airborne");
        let cast = pipeline(device, &shader, "cast_key", None, None);
        let cast_sun = pipeline(device, &shader, "cast_sun", None, None);
        let (scene, baked, (detail, hit), wear, placements, site, seeds, patches) = assets.finish();
        let cover = seeds.upload(device);
        let drift = drift::Drift::new(device, floating, &scene.batch);

        let collisions = Geometry::upload(device, scene.collision_batch(), None);
        let mut sample = mesh::Batch::default();
        sample.sphere(Vec3::ZERO, Vec3::splat(1.2), [0.8; 4]);
        sample.block(Vec3::new(0., 0., -0.66), Vec3::new(2.6, 2.6, 0.1), [0.8; 4]);
        let swatch = Geometry::upload(device, sample, None);
        let decals = decals::upload(device, queue, &wear);
        let geometry = Geometry::upload(device, scene.batch, Some(site.place));
        let finishes = (fixed.is_none() || settings.place != Place::Blueprint)
            .then(|| geometry.finishes(&solid, fixed.is_none(), pass));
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
            material: surfaces::maps(device, queue, &detail),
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
            profile_mask: 7,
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
    pub const OMIT_AIRFRAME_REFLECTION: u8 = 8;

    pub fn set_profile_mask(&mut self, mask: u8) {
        self.profile_mask = mask;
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
        {
            self.revisions.dirty = false;
            self.site = blueprint::Site::build(&scene);
            self.cover = meadow::Seeds::bake(&self.site, &scene).upload(device);
            self.maps.land = land::Patches::bake(&self.site).map(|p| p.upload(device));
            self.lighting.location[0] = f32::from(self.settings.place as u8);
            self.placements = placements.to_vec();
            self.collisions = Geometry::upload(device, scene.collision_batch(), None);
            self.maps.decals = decals::atlas(device, queue, &scene);
            self.drift.replant(&scene.batch);
            self.maps.scene = Geometry::upload(device, scene.batch, Some(self.site.place));
            self.obstacles = scene.obstacles;
        }
        self.quality = quality;
        self.scrubbing = false;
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

    // The Studio key light is fixed relative to the frame. Orbiting, changing
    // the diameter and advancing the rotors all reuse the same shadow map.
    fn cast_key(&self, encoder: &mut wgpu::CommandEncoder, drone: Drone) {
        let key = Some(drone);
        if self.key_drone.replace(key) == key {
            return;
        }
        let mut shadows = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Aircraft self-shadow"),
            depth_stencil_attachment: Some(Depth::Shadow.attachment(&self.maps.key)),
            ..Default::default()
        });
        shadows.set_pipeline(&self.cast);
        shadows.set_bind_group(0, &self.key_caster, &[]);
        self.craft(drone).draw(&mut shadows);
    }

    pub fn draw(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        view: &View,
    ) {
        drop(self.draw_frame(queue, encoder, target, view));
    }

    /// Leave the final colour pass open so the host can draw HUD sprites
    /// before Metal stores the tile. The scene-only profiler omits this pass.
    pub fn draw_frame<'a>(
        &self,
        queue: &wgpu::Queue,
        encoder: &'a mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        view: &View,
    ) -> Option<wgpu::RenderPass<'a>> {
        self.render(queue, encoder, target, view, None, |_| {})
    }

    /// The host can start the GPU on the maps while the CPU collects the
    /// visible instances. Both command buffers use this same camera pose.
    pub fn draw_flight<'a>(
        &self,
        queue: &wgpu::Queue,
        encoder: &'a mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        view: &View,
        submit_maps: impl FnOnce(&mut wgpu::CommandEncoder),
    ) -> Option<wgpu::RenderPass<'a>> {
        self.render(queue, encoder, target, view, None, submit_maps)
    }

    /// The inspector owns the rotor angle and reserves part of the window for Rune.
    pub fn preview(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        view: &View,
        phase: f32,
        viewport: [f32; 2],
    ) {
        drop(self.render(
            queue,
            encoder,
            target,
            view,
            Some((phase, viewport)),
            |_| {},
        ));
    }

    fn render<'a>(
        &self,
        queue: &wgpu::Queue,
        encoder: &'a mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        view: &View,
        preview: Option<(f32, [f32; 2])>,
        submit_maps: impl FnOnce(&mut wgpu::CommandEncoder),
    ) -> Option<wgpu::RenderPass<'a>> {
        let (phase, viewport) = if let Some((angle, size)) = preview {
            ([angle; 4], Some(size))
        } else {
            let rotors = self.rotors.get().advance(view.drone, view.time, view.rpm);
            self.rotors.set(rotors);
            (rotors.phase, None)
        };
        let studio = viewport.is_some() && view.showcase;
        let rays = if studio {
            Mat4::IDENTITY
        } else {
            (view.vp * Mat4::from_translation(view.eye)).inverse()
        };
        let mut eye = self.eye.get();
        let cover = eye.adapt(view, self.site.place, self.course());
        self.eye.set(eye);
        let mut key = self.lighting.key;
        key[3] *= 1. + 0.77 * cover;
        let mut frustum = view.frustum();
        let (dust, extent) = self.site.place.airborne_at(view.eye);
        let [x, y, z, density] = dust;
        let centre = Vec3::new(x, y, z);
        let half = Vec3::from_array(extent);
        let mut volume = half.extend(0.).to_array();
        let delta = (view.eye - centre).abs() - half;
        volume[3] = (1. - delta.max_element().max(0.) / 42.).clamp(0., 1.);
        // The dust has finite extent. Skip the shadow walk in clear air
        // while keeping the open sky's height-dependent extinction.
        if view.showcase
            || self.settings.debug != 0
            || self.settings.mode == 1
            || self.profile_mask & 1 == 0
            || density == 0.
            || frottle_frame::Bounds::new((centre - half).into(), (centre + half).into())
                .is_some_and(|bounds| !frustum.intersects(bounds))
        {
            volume[3] = 0.;
        }
        let water_weight = self
            .maps
            .water
            .as_ref()
            .map_or(-1., |w| w.coverage.weight(view, rays));
        let [[arm_x, arm_y, _], ..] = view.drone.motor_centres_m();
        let craft = self.craft(view.drone);
        let reflect_aircraft = !view.showcase
            && self.settings.mode == 0
            && self.settings.reflection != 0
            && self.profile_mask & (4 | Self::OMIT_AIRFRAME_REFLECTION) == 4;
        let jet = drift::Jet::from_view(view);
        let frame = viewport.unwrap_or_else(|| self.dimensions.map(|d| d as f32));
        let uniforms = Uniforms {
            key,
            dust,
            volume,
            atmosphere: haze::Haze::parameters(self.site.place, frame),
            vp: view.vp.to_cols_array(),
            rays: rays.to_cols_array(),
            body: view.body.to_cols_array(),
            eye_showcase: view
                .eye
                .extend(if studio { 2. } else { f32::from(view.showcase) })
                .to_array(),
            phase,
            location: [
                self.lighting.location[0],
                view.time,
                self.settings.water_quality as f32,
                water_weight,
            ],
            effects: [
                self.settings.bloom,
                f32::from(self.profile_mask & 16 != 0),
                arm_x,
                arm_y,
            ],
            prop: self.prop(view.drone),
            mirror: craft.mirror(reflect_aircraft),
            rpm: view.rpm,
            wind: jet.uniform(view.wind),
            splash: view
                .splash
                .map_or([[0.; 4]; 3], |hit| hit.parameters(view.time)),
            ..self.lighting
        };
        if view.showcase {
            self.cast_key(encoder, view.drone);
        }
        queue.write_buffer(&self.maps.uniform, 0, bytemuck::bytes_of(&uniforms));
        if !view.showcase && self.settings.mode == 0 && self.profile_mask & 4 != 0 {
            let mut shadows = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Airframe silhouette"),
                timestamp_writes: self.stamps(2),
                depth_stencil_attachment: Some(Depth::Shadow.attachment(&self.maps.silhouette)),
                ..Default::default()
            });
            shadows.set_pipeline(&self.cast_sun);
            shadows.set_bind_group(0, &self.caster, &[]);
            craft.draw_silhouette(&mut shadows, 0);
        }
        if !view.showcase
            && self.settings.mode != 1
            && self.profile_mask & 3 != 0
            && let Some(haze) = &self.maps.haze
        {
            haze.render(encoder);
        }
        let scenery = !view.showcase && self.settings.mode != 1 && self.settings.debug == 0;
        if scenery
            && self.profile_mask & 2 != 0
            && self.settings.reflection != 0
            && self.settings.water_quality >= 2
            && let Some(water) = &self.maps.water
        {
            water.reflect(
                encoder,
                &self.maps.scene,
                self.maps.land.as_ref(),
                view,
                water_weight,
                reflect_aircraft.then_some(craft),
            );
        }

        // Hundreds of visible batches can keep Metal idle while the CPU
        // encodes the main pass. The maps already have all their inputs.
        if matches!(
            self.site.place,
            Place::Skaret | Place::Varvet | Place::Koket
        ) && scenery
            && self.profile_mask == 7
        {
            submit_maps(encoder);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Opaque scene"),
            timestamp_writes: self.stamps(0),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.color,
                resolve_target: Some(&self.glow.scene),
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(Depth::Camera.attachment(&self.depth)),
            ..Default::default()
        });
        if let Some([width, height]) = viewport {
            pass.set_viewport(0., 0., width, height, 0., 1.);
        }
        // Geometry, ground and vegetation share one conservative visibility
        // mask. A profiling pass without walls must also omit their coverage.
        let mut foliage_or_glass = None;
        if !view.showcase && self.profile_mask & 1 != 0 {
            pass.set_pipeline(&self.solid);
            pass.set_bind_group(0, &self.data, &[]);
            if self.settings.mode == 1 {
                if let Some(data) = &self.maps.swatch_data {
                    pass.set_bind_group(0, data, &[]);
                }
                self.swatch.draw(&mut pass);
            } else if self.settings.debug == 7 {
                self.collisions.draw(&mut pass);
            } else {
                self.maps.scene.cover(&mut frustum);
                foliage_or_glass = self.maps.scene.draw_opaque(
                    queue,
                    &mut pass,
                    &frustum,
                    self.finishes
                        .as_ref()
                        .filter(|_| self.settings.place != Place::Blueprint),
                );
            }
        }

        // Finish the opaque scenery before foliage starts using alpha to
        // coverage. Metal can then reject hidden samples across the tile.
        if scenery && self.profile_mask & 2 != 0 {
            if let Some(land) = &self.maps.land {
                pass.set_pipeline(&self.earth);
                pass.set_bind_group(0, &self.data, &[]);
                land.draw(&mut pass, &frustum);
            }
            if water_weight >= 0.
                && let Some(water) = &self.maps.water
            {
                pass.set_pipeline(&self.ocean);
                pass.set_bind_group(0, &self.data, &[]);
                water.ocean(&mut pass, view.eye);
            }
        }
        let glass = foliage_or_glass.and_then(|tail| {
            self.maps
                .scene
                .draw_foliage(&mut pass, tail, &self.foliage, &self.sprigs)
        });
        if self.profile_mask & 2 != 0 {
            if scenery {
                if let Some(cover) = &self.cover {
                    pass.set_pipeline(&self.grass);
                    pass.set_bind_group(0, &self.data, &[]);
                    cover.draw(&mut pass, &frustum);
                }
                pass.set_pipeline(&self.hills);
                pass.set_bind_group(0, &self.data, &[]);
                self.maps.terrain.draw(&mut pass);
            }
            pass.set_pipeline(&self.horizon);
            pass.set_bind_group(0, &self.data, &[]);
            pass.draw(0..3, 0..1);
        }
        if self.settings.mode == 0 && self.profile_mask & 4 != 0 {
            if view.showcase {
                pass.set_pipeline(&self.showcase);
                pass.set_bind_group(0, &self.showcase_data, &[]);
                craft.draw(&mut pass);
            } else {
                pass.set_bind_group(0, &self.data, &[]);
                craft.draw_flight(&mut pass, &self.aircraft, view.fpv);
            }
        }
        if scenery && uniforms.splash[1][3] > 0. && uniforms.splash[0][3] < 0.93 {
            pass.set_pipeline(&self.spray);
            pass.set_bind_group(0, &self.data, &[]);
            pass.draw(0..6, 0..96);
        }
        const OMIT_DRIFT: u8 = 64;
        if scenery && self.profile_mask & (1 | OMIT_DRIFT) == 1 {
            self.drift.draw(
                &mut pass,
                queue,
                &self.data,
                view,
                jet,
                (self.site.place, self.course()),
            );
        }
        if let Some(range) = glass {
            pass.set_bind_group(0, &self.data, &[]);
            self.maps.scene.draw_panes(&mut pass, range, &self.panes);
        }
        drop(pass);
        if self.profile_mask & 32 != 0 {
            return None;
        }
        let enabled = !view.showcase && self.settings.debug == 0 && self.settings.bloom > 0.;
        let stamps = if self.profile_mask == 7 {
            self.stamps(6)
        } else {
            None
        };
        Some(self.glow.encode(encoder, target, enabled, stamps))
    }
}

// Multisample color and depth live only for this pass on tile-based GPUs.
// Only the linear resolve is needed by bloom and tone mapping.
fn frame_attachment(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    texture(
        device,
        width,
        height,
        format,
        SAMPLES,
        wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
    )
}

fn extent([width, height, depth_or_array_layers]: [u32; 3]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers,
    }
}

fn texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    sample_count: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("Blueprint attachment"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
}

// Reverse depth for perspective views. Orthographic shadow maps retain
// conventional depth to match comparison sampling and positive bias.
enum Depth {
    Camera,
    Shadow,
}

impl Depth {
    fn attachment(self, view: &wgpu::TextureView) -> wgpu::RenderPassDepthStencilAttachment<'_> {
        let (clear, store) = match self {
            Self::Camera => (0., wgpu::StoreOp::Discard),
            Self::Shadow => (1., wgpu::StoreOp::Store),
        };
        wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear),
                store,
            }),
            stencil_ops: None,
        }
    }

    fn comparison(self) -> wgpu::CompareFunction {
        match self {
            Self::Camera => wgpu::CompareFunction::GreaterEqual,
            Self::Shadow => wgpu::CompareFunction::LessEqual,
        }
    }
}

fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    vertex: &str,
    fragment: Option<(&str, wgpu::TextureFormat)>,
    layout: Option<&wgpu::PipelineLayout>,
) -> wgpu::RenderPipeline {
    let depth = if fragment.is_none() {
        Depth::Shadow
    } else {
        Depth::Camera
    };
    let screen = matches!(vertex, "screen" | "reduce");
    let capture = fragment.is_some() && layout.is_none() && vertex != "craft";
    let mirror = matches!(
        vertex,
        "mirror_model" | "mirror_airframe" | "mirror_quay" | "relief_mirror"
    );
    let buffers = mesh::layouts();
    let aircraft = matches!(vertex, "craft" | "cast_key" | "cast_sun");
    let inside = matches!(fragment, Some(("inside_pane", _)));
    let spray = matches!(vertex, "eject" | "drift");
    let pane = inside || matches!(fragment, Some(("outside_pane", _)));
    let parts = [Some(mesh::model::layout())];
    let hills = [Some(terrain::layout())];
    let earth = [Some(land::layout())];
    let vegetation = [Some(meadow::layout())];
    let water = [Some(water::layout())];
    let floating = [Some(drift::layout())];
    let color = fragment.map(|(_, format)| wgpu::ColorTargetState {
        format,
        blend: (aircraft && !matches!(fragment, Some(("surface" | "bench_solid" | "shell", _)))
            || pane
            || spray)
            .then_some(wgpu::BlendState::ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    });
    let single = [color.clone()];
    // The lens needs one reverse depth per pixel. Resolve a half float while
    // the MSAA depth attachment is still on tile, then discard all samples.
    let with_depth = [
        color,
        Some(wgpu::ColorTargetState {
            format: wgpu::TextureFormat::R16Float,
            blend: None,
            write_mask: if spray {
                wgpu::ColorWrites::empty()
            } else {
                wgpu::ColorWrites::RED
            },
        }),
    ];
    let targets: &[_] = if matches!(
        fragment,
        Some(("surface" | "bench_solid" | "bench_finish" | "dust", _))
    ) {
        &with_depth
    } else {
        &single
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(vertex),
        layout,
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers: if vertex == "drift" {
                &floating
            } else if vertex == "ocean" {
                &water
            } else if screen || spray {
                &[]
            } else if matches!(vertex, "relief" | "hill_shadow" | "relief_mirror") {
                &earth
            } else if vertex == "ridge" {
                &hills
            } else if vertex == "meadow" {
                &vegetation
            } else if aircraft || vertex == "mirror_airframe" {
                &parts
            } else {
                &buffers
            },
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: (!matches!(vertex, "ridge" | "meadow" | "sprig") && !spray).then_some(
                if inside || capture && !screen {
                    wgpu::Face::Front
                } else {
                    wgpu::Face::Back
                },
            ),
            ..Default::default()
        },
        // A reduction always covers the entire target at a single depth.
        depth_stencil: (vertex != "reduce" && !matches!(fragment, Some(("atmosphere", _))))
            .then_some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(!screen && !pane && !spray),
                depth_compare: Some(depth.comparison()),
                bias: if fragment.is_none() {
                    wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 1.6,
                        clamp: 0.,
                    }
                } else {
                    Default::default()
                },
                stencil: Default::default(),
            }),
        multisample: wgpu::MultisampleState {
            alpha_to_coverage_enabled: matches!(vertex, "branch" | "sprig" | "meadow" | "ridge")
                && !capture,
            count: if fragment.is_some() && (!capture || mirror) {
                SAMPLES
            } else {
                1
            },
            ..Default::default()
        },
        fragment: fragment.map(|(entry, _)| wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets,
        }),
        multiview_mask: None,
        cache: None,
    })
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
    let output = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Blueprint smoke test"),
        size: wgpu::Extent3d {
            width: 640,
            height: 360,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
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
