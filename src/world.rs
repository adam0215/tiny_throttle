//! Static geometry and sun visibility are uploaded once. Flight only updates the camera and craft.
pub mod bake_data;
mod settings;
pub use settings::{BakeStats, StudioSettings};
mod blueprint;
mod mesh;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use mesh::{Geometry, model::Craft};
use std::cell::Cell;
use std::f32::consts::TAU;
use wgpu::util::DeviceExt;

pub use mesh::Model;

pub struct View {
    pub showcase: bool,
    pub fpv: bool,
    pub vp: Mat4,
    pub eye: Vec3,
    pub body: Mat4,
    pub time: f32,
    pub rpm: [f32; 4],
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Uniforms {
    vp: [f32; 16],
    rays: [f32; 16],
    body: [f32; 16],
    light: [f32; 16],
    eye_showcase: [f32; 4],
    sun: [f32; 4],
    phase: [f32; 4],
    rpm: [f32; 4],
    prop: [f32; 4],
}

// Integrate only the elapsed simulation interval. Multiplying the latest RPM
// by time since launch would make every throttle change teleport the blades.
#[derive(Clone, Copy, Default)]
struct Rotors {
    time: f32,
    phase: [f32; 4],
}

impl Rotors {
    fn advance(mut self, time: f32, rpm: [f32; 4]) -> Self {
        let dt = (time - self.time).max(0.);
        for (phase, speed) in self.phase.iter_mut().zip(rpm) {
            *phase = (*phase + dt * speed * (TAU / 60.)) % TAU;
        }
        self.time = time;
        self
    }
}

const SAMPLES: u32 = 4;

pub struct World {
    obstacles: Vec<frottle_flight::Obstacle>,
    geometry: Geometry,
    swatch: Geometry,
    collisions: Geometry,
    placements: Vec<[f32; 6]>,
    settings: StudioSettings,
    stats: BakeStats,
    craft: Craft,
    aircraft: wgpu::RenderPipeline,
    aircraft_data: wgpu::BindGroup,
    key_shadow: wgpu::TextureView,
    cast: wgpu::RenderPipeline,
    needs_shadow: Cell<bool>,
    uniforms: wgpu::Buffer,
    depth: wgpu::TextureView,
    color: wgpu::TextureView,
    format: wgpu::TextureFormat,
    solid: wgpu::RenderPipeline,
    solid_data: wgpu::BindGroup,
    horizon: wgpu::RenderPipeline,
    horizon_data: wgpu::BindGroup,
    lighting: Uniforms,
    rotors: Cell<Rotors>,
}

impl World {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        let scene = blueprint::Scene::new();
        let collisions = Geometry::upload(device, scene.collision_batch());
        let mut sample = mesh::Batch::default();
        sample.sphere(Vec3::ZERO, Vec3::splat(1.2), [0.8; 4]);
        sample.block(Vec3::new(0., 0., -0.66), Vec3::new(2.6, 2.6, 0.1), [0.8; 4]);
        let swatch = Geometry::upload(device, sample);
        let geometry = Geometry::upload(device, scene.batch);
        let sun = StudioSettings::default().sun();
        let center = Vec3::new(12., 0., 8.);
        let light = glam::camera::rh::proj::directx::orthographic(-108., 108., -92., 92., 1., 410.)
            * glam::camera::rh::view::look_at_mat4(center + sun * 200., center, Vec3::Z);
        let lighting = Uniforms {
            sun: sun.extend(f32::from(format.has_srgb_suffix())).to_array(),
            light: light.to_cols_array(),
            prop: [
                1.,
                frottle_flight::Freestyle::PROP_RADIUS_M * 1000.,
                f32::from(frottle_flight::Freestyle::CELLS),
                f32::from(frottle_flight::Freestyle::CAPACITY_MAH),
            ],
            ..Uniforms::zeroed()
        };
        let uniforms = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Flight uniforms"),
            contents: bytemuck::bytes_of(&lighting),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Blueprint and aircraft"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("world/blueprint.wgsl"),
                    "\n",
                    include_str!("world/craft.wgsl")
                )
                .into(),
            ),
        });
        let shadows = bake(device, queue, &shader, &uniforms, &geometry);
        let filter = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Shadow PCF"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            min_filter: wgpu::FilterMode::Linear,
            mag_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let key_shadow = texture(
            device,
            1536,
            1536,
            wgpu::TextureFormat::Depth32Float,
            1,
            wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let cast = pipeline(device, &shader, "cast_key", None);
        let pass = |vertex, fragment| {
            let pipeline = pipeline(device, &shader, vertex, Some((fragment, format)));
            let entries = [
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadows),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&filter),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&key_shadow),
                },
            ];
            let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(vertex),
                layout: &pipeline.get_bind_group_layout(0),
                entries: if vertex == "craft" {
                    &entries
                } else {
                    &entries[..3]
                },
            });
            (pipeline, bindings)
        };
        let (aircraft, aircraft_data) = pass("craft", "finish");
        let (solid, solid_data) = pass("mesh", "paint");
        let (horizon, horizon_data) = pass("screen", "landscape");
        Self {
            obstacles: scene.obstacles,
            geometry,
            swatch,
            collisions,
            placements: Vec::new(),
            settings: StudioSettings::default(),
            stats: BakeStats::default(),
            craft: Craft::new(device, &Model::freestyle()),
            aircraft,
            aircraft_data,
            cast,
            key_shadow,
            needs_shadow: Cell::new(true),
            uniforms,
            lighting,
            rotors: Cell::default(),
            solid,
            solid_data,
            horizon,
            horizon_data,
            depth: frame_attachment(device, width, height, wgpu::TextureFormat::Depth32Float),
            color: frame_attachment(device, width, height, format),
            format,
        }
    }

    pub fn set_studio(&mut self, settings: StudioSettings) {
        self.settings = settings;
    }

    pub fn stats(&self) -> BakeStats {
        self.stats
    }

    pub fn place(&mut self, device: &wgpu::Device, _queue: &wgpu::Queue, placements: &[[f32; 6]]) {
        self.placements = placements.to_vec();
        let mut scene = blueprint::Scene::new();
        scene.place(placements);
        self.collisions = Geometry::upload(device, scene.collision_batch());
        self.geometry = Geometry::upload(device, scene.batch);
        self.obstacles = scene.obstacles;
    }

    pub fn bake(
        &mut self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        final_quality: bool,
    ) -> BakeStats {
        let mut scene = blueprint::Scene::new();
        scene.place(&self.placements);
        let quality = if final_quality {
            bake_data::Quality::Quality
        } else {
            bake_data::Quality::Quick
        };
        let data = bake_data::for_scene(&scene, self.settings.sun(), quality, true);
        self.stats = BakeStats {
            elapsed_ms: data.report.elapsed.as_secs_f32() * 1000.,
            hits: data.report.hits,
            stages: data.report.stages,
        };
        self.stats
    }

    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        self.depth = frame_attachment(device, width, height, wgpu::TextureFormat::Depth32Float);
        self.color = frame_attachment(device, width, height, self.format);
    }

    pub fn boxes(&self) -> &[frottle_flight::Obstacle] {
        &self.obstacles
    }

    /// Only model edits need a new batch. Scenery and its baked shadows stay fixed.
    pub fn set_model(&mut self, device: &wgpu::Device, model: &Model) {
        self.craft = Craft::new(device, model);
        self.needs_shadow.set(true);
    }

    pub fn set_prop_scale(&mut self, scale: f32) {
        self.lighting.prop[0] = scale;
    }

    pub fn draw(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        view: &View,
    ) {
        let rotors = self.rotors.get().advance(view.time, view.rpm);
        self.rotors.set(rotors);
        self.render(queue, encoder, target, view, rotors.phase, None);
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
        self.render(queue, encoder, target, view, [phase; 4], Some(viewport));
    }

    fn render(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        view: &View,
        phase: [f32; 4],
        viewport: Option<[f32; 2]>,
    ) {
        let studio = viewport.is_some() && view.showcase;
        let rays = if studio {
            Mat4::IDENTITY
        } else {
            (view.vp * Mat4::from_translation(view.eye)).inverse()
        };
        let uniforms = Uniforms {
            vp: view.vp.to_cols_array(),
            rays: rays.to_cols_array(),
            body: view.body.to_cols_array(),
            eye_showcase: view
                .eye
                .extend(if studio { 2. } else { f32::from(view.showcase) })
                .to_array(),
            phase,
            rpm: view.rpm,
            ..self.lighting
        };
        // The studio key light is fixed relative to the frame. Orbiting, changing
        // the diameter and advancing the rotors all reuse the same shadow map.
        if view.showcase && self.needs_shadow.replace(false) {
            let mut shadows = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Aircraft self-shadow"),
                depth_stencil_attachment: Some(attachment(&self.key_shadow, wgpu::StoreOp::Store)),
                ..Default::default()
            });
            shadows.set_pipeline(&self.cast);
            self.craft.draw(&mut shadows, false);
        }
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Blueprint"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.color,
                resolve_target: Some(target),
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(attachment(&self.depth, wgpu::StoreOp::Discard)),
            ..Default::default()
        });
        if let Some([width, height]) = viewport {
            pass.set_viewport(0., 0., width, height, 0., 1.);
        }
        if !view.showcase {
            pass.set_pipeline(&self.solid);
            pass.set_bind_group(0, &self.solid_data, &[]);
            if self.settings.mode == 1 {
                self.swatch.draw(&mut pass);
            } else if self.settings.debug == 7 {
                self.collisions.draw(&mut pass);
            } else {
                self.geometry.draw_visible(queue, &mut pass, view);
            }
        }
        // Infinite plane and sky only shade pixels left uncovered by the scene.
        pass.set_pipeline(&self.horizon);
        pass.set_bind_group(0, &self.horizon_data, &[]);
        pass.draw(0..3, 0..1);
        if self.settings.mode != 0 {
            return;
        }
        pass.set_pipeline(&self.aircraft);
        pass.set_bind_group(0, &self.aircraft_data, &[]);
        self.craft.draw(&mut pass, view.fpv && !view.showcase);
    }
}

// The scene resolves directly into the drawable. Multisample color and depth
// live only for this pass on tile-based GPUs. Only the baked shadow map persists.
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

fn attachment(
    view: &wgpu::TextureView,
    store: wgpu::StoreOp,
) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations {
            load: wgpu::LoadOp::Clear(1.),
            store,
        }),
        stencil_ops: None,
    }
}

fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    vertex: &str,
    fragment: Option<(&str, wgpu::TextureFormat)>,
) -> wgpu::RenderPipeline {
    let screen = vertex == "screen";
    let buffers = mesh::layouts();
    let aircraft = matches!(vertex, "craft" | "cast_key");
    let parts = [Some(mesh::model::layout())];
    let targets = [fragment.map(|(_, format)| wgpu::ColorTargetState {
        format,
        blend: aircraft.then_some(wgpu::BlendState::ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(vertex),
        layout: None,
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers: if screen {
                &[]
            } else if aircraft {
                &parts
            } else {
                &buffers
            },
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(!screen),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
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
            count: if fragment.is_some() { SAMPLES } else { 1 },
            ..Default::default()
        },
        fragment: fragment.map(|(entry, _)| wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn bake(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    shader: &wgpu::ShaderModule,
    uniforms: &wgpu::Buffer,
    geometry: &Geometry,
) -> wgpu::TextureView {
    let size = device.limits().max_texture_dimension_2d.min(3072);
    let shadow = texture(
        device,
        size,
        size,
        wgpu::TextureFormat::Depth32Float,
        1,
        wgpu::TextureUsages::TEXTURE_BINDING,
    );
    let pipeline = pipeline(device, shader, "shadow", None);
    let data = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Bake shadows"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniforms.as_entire_binding(),
        }],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Bake shadows"),
            depth_stencil_attachment: Some(attachment(&shadow, wgpu::StoreOp::Store)),
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &data, &[]);
        geometry.draw(&mut pass);
    }
    queue.submit([encoder.finish()]);
    shadow
}

#[cfg(test)]
#[test]
#[ignore = "requires a Metal device"]
fn render_offscreen() -> Result<(), Box<dyn std::error::Error>> {
    use glam::camera::rh::{proj::directx, view};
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
        vp: directx::perspective(1.2, 640. / 360., 0.007, 1200.)
            * view::look_to_mat4(eye, Vec3::X, Vec3::Z),
        eye,
        body: Mat4::from_translation(Vec3::Z),
        time: 1.,
        rpm: [8500.; 4],
    };
    world.draw(&queue, &mut encoder, &target, &camera);
    queue.submit([encoder.finish()]);
    Ok(())
}

#[cfg(test)]
#[test]
fn accelerating_rotors_do_not_move_while_paused() {
    let start = Rotors::default().advance(10., [0.; 4]);
    let tick = start.advance(10.25, [60., 120., 180., 240.]);
    let paused = tick.advance(10.25, [9600.; 4]);
    assert_eq!(paused.phase, tick.phase);
    let [a, b, c, d] = tick.phase;
    for (phase, turns) in [(a, 0.25), (b, 0.5), (c, 0.75), (d, 1.)] {
        assert!((phase - turns * TAU).sin().abs() < 1e-5);
    }
}

pub fn test_obstacles() -> Vec<frottle_flight::Obstacle> {
    blueprint::Scene::new().obstacles
}
