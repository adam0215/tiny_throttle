//! The tools, lights and aircraft stay still during the crane move.
//! Only the camera moves. All aircraft share the same bench and cast shadows
//! into the same three maps, including while the menu focus is moving.
use super::{Craft, Depth, Uniforms, World, bloom, environment, mesh::props, pipeline};
use frottle_flight::Drone;
use glam::{Mat4, Vec3, vec3};
use wgpu::{
    util::{DeviceExt, TextureDataOrder},
    *,
};

mod crane;
pub use crane::Camera;
use crane::Crane;

struct Shadow {
    pipeline: RenderPipeline,
    tools: BindGroup,
    aircraft: Vec<BindGroup>,
    map: TextureView,
}

// World-space positions are shared by the lens, the meshes and the
// three worktop projections. Coordinates follow the builder's millimetres.
fn stand(drone: Drone) -> Vec3 {
    let (x, y) = match drone {
        Drone::Freestyle => (0., 0.),
        Drone::Whoop => (226., -32.),
        Drone::Scout => (374., 42.),
    };
    vec3(x, y, props::PAD_MM + drone.ground_height_m() * 1000.) * 0.001
}

struct Parked {
    drone: Drone,
    uniform: Buffer,
    data: [BindGroup; 2],
}

impl Parked {
    fn new(
        device: &Device,
        world: &World,
        encoder: &mut CommandEncoder,
        sampler: &Sampler,
        drone: Drone,
    ) -> Self {
        let pose = Uniforms {
            body: Mat4::from_translation(stand(drone)).to_cols_array(),
            eye_showcase: [0., 0., 0., 3.],
            prop: world.prop(drone),
            ..world.lighting
        };
        let uniform = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Parked aircraft"),
            contents: bytemuck::bytes_of(&pose),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        });
        let key = super::texture(
            device,
            1536,
            1536,
            TextureFormat::Depth32Float,
            1,
            TextureUsages::TEXTURE_BINDING,
        );
        let caster = environment::group(device, &world.cast, &[(0, uniform.as_entire_binding())]);
        let data = world.bench_aircraft.each_ref().map(|pipeline| {
            environment::group(
                device,
                pipeline,
                &[
                    (0, uniform.as_entire_binding()),
                    (2, BindingResource::Sampler(sampler)),
                    (27, BindingResource::TextureView(&key)),
                ],
            )
        });
        // The four projections depend on the aircraft and its stand only.
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Parked aircraft self-shadow"),
            depth_stencil_attachment: Some(Depth::Shadow.attachment(&key)),
            ..Default::default()
        });
        pass.set_pipeline(&world.cast);
        pass.set_bind_group(0, &caster, &[]);
        world.craft(drone).draw_instances(&mut pass, 0..4);
        Self {
            drone,
            uniform,
            data,
        }
    }
}

struct Exhibition {
    aircraft: Vec<Parked>,
    pipeline: [RenderPipeline; 2],
}

struct Focus {
    scene: TextureView,
    depth: TextureView,
    depth_samples: TextureView,
    soft: TextureView,
    prefilter: BindGroup,
    group: BindGroup,
}

pub struct Workshop {
    device: Device,
    room: Craft,
    tools: Craft,
    micro: Craft,
    camera: Buffer,
    crane: Crane,
    shadows: [Shadow; 3],
    motes: RenderPipeline,
    filter: Sampler,
    bench: RenderPipeline,
    data: BindGroup,
    imprint: RenderPipeline,
    projections: BindGroup,
    table_light: TextureView,
    exhibition: Option<Exhibition>,
    prefilter: RenderPipeline,
    lens_filter: Sampler,
    lens: RenderPipeline,
    source: Option<Focus>,
}

impl Workshop {
    pub const DURATION: f32 = 2.25;

    /// The focal plane needs sampleable depth only while the menu is open.
    pub fn release(&mut self) {
        self.source = None;
    }

    pub fn look(&mut self, orbit: f32) {
        self.crane.orbit = orbit.clamp(-1., 1.);
    }

    pub fn new(device: &Device, queue: &Queue, format: TextureFormat) -> Self {
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Hobby workshop"),
            source: ShaderSource::Wgsl(super::resources::BENCH_SHADER.into()),
        });
        let camera = device.create_buffer(&BufferDescriptor {
            label: Some("Crane"),
            size: size_of::<Camera>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let cast = pipeline(device, &shader, "cast_key", None, None);
        let shadows = [0., 1., 2.].map(|index| {
            let at = |origin: Vec3| {
                let pose = (origin * 1000.).extend(index).to_array();
                let projector = device.create_buffer_init(&util::BufferInitDescriptor {
                    label: Some("Bench projection"),
                    contents: bytemuck::bytes_of(&pose),
                    usage: BufferUsages::UNIFORM,
                });
                environment::group(device, &cast, &[(8, projector.as_entire_binding())])
            };
            let map = super::texture(
                device,
                2048,
                1024,
                TextureFormat::Depth32Float,
                1,
                TextureUsages::TEXTURE_BINDING,
            );
            Shadow {
                pipeline: cast.clone(),
                tools: at(Vec3::ZERO),
                aircraft: Drone::ALL.iter().map(|&d| at(stand(d))).collect(),
                map,
            }
        });
        let filter = device.create_sampler(&SamplerDescriptor {
            compare: Some(CompareFunction::LessEqual),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let (size, storage, bytes): (u32, _, &[u8]) = if device
            .features()
            .contains(Features::TEXTURE_COMPRESSION_ASTC)
        {
            (
                2048,
                TextureFormat::Astc {
                    block: AstcBlock::B8x8,
                    channel: AstcChannel::Unorm,
                },
                super::resources::bench(),
            )
        } else {
            (
                128,
                TextureFormat::Rgba8Unorm,
                super::resources::bench_rgba(),
            )
        };
        let materials = device
            .create_texture_with_data(
                queue,
                &TextureDescriptor {
                    label: Some("Workshop backdrop, mat, timber and label atlas"),
                    size: super::extent([size, size, 5]),
                    mip_level_count: size.ilog2() + 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: storage,
                    usage: TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                },
                TextureDataOrder::LayerMajor,
                bytes,
            )
            .create_view(&Default::default());
        let grain = device.create_sampler(&SamplerDescriptor {
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            ..Default::default()
        });
        let entry = |binding, ty| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let image = |sample_type| BindingType::Texture {
            sample_type,
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        };
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Workshop bindings"),
            entries: &[
                entry(
                    0,
                    BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(1, image(TextureSampleType::Depth)),
                entry(2, BindingType::Sampler(SamplerBindingType::Comparison)),
                entry(
                    3,
                    BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                entry(4, BindingType::Sampler(SamplerBindingType::Filtering)),
                entry(10, image(TextureSampleType::Float { filterable: true })),
                entry(9, image(TextureSampleType::Depth)),
            ],
        });
        let shared = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Workshop"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let bench = pipeline(
            device,
            &shader,
            "craft",
            Some(("surface", bloom::format(device))),
            Some(&shared),
        );
        let motes = pipeline(
            device,
            &shader,
            "eject",
            Some(("dust", bloom::format(device))),
            Some(&shared),
        );
        let [lamp, contact, sun] = &shadows;
        let table_light = super::texture(
            device,
            2048,
            1024,
            TextureFormat::Rgba8Unorm,
            1,
            TextureUsages::TEXTURE_BINDING,
        );
        let imprint = pipeline(
            device,
            &shader,
            "reduce",
            Some(("imprint", TextureFormat::Rgba8Unorm)),
            None,
        );
        let projections = environment::group(
            device,
            &imprint,
            &[
                (1, BindingResource::TextureView(&lamp.map)),
                (2, BindingResource::Sampler(&filter)),
                (6, BindingResource::TextureView(&contact.map)),
                (9, BindingResource::TextureView(&sun.map)),
            ],
        );
        let data = environment::group(
            device,
            &bench,
            &[
                (0, camera.as_entire_binding()),
                (1, BindingResource::TextureView(&lamp.map)),
                (2, BindingResource::Sampler(&filter)),
                (3, BindingResource::TextureView(&materials)),
                (4, BindingResource::Sampler(&grain)),
                (10, BindingResource::TextureView(&table_light)),
                (9, BindingResource::TextureView(&sun.map)),
            ],
        );
        let lens_filter = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let prefilter = pipeline(
            device,
            &shader,
            "reduce",
            Some(("prefilter", bloom::format(device))),
            None,
        );
        let lens = pipeline(device, &shader, "reduce", Some(("focus", format)), None);

        Self {
            device: device.clone(),
            room: Craft::new(device, &props::garage()),
            tools: Craft::new(device, &props::tools()),
            micro: Craft::new(device, &props::micro()),
            camera,
            crane: Crane::default(),
            shadows,
            motes,
            filter,
            bench,
            data,
            imprint,
            projections,
            table_light,
            exhibition: None,
            prefilter,
            lens_filter,
            lens,
            source: None,
        }
    }

    /// Queue the static work during world loading. Retain the pipeline with
    /// its inferred bind group layout when the pilot moves to another world.
    pub fn prepare(&mut self, world: &World, queue: &Queue) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.bake(world, &mut encoder);
        queue.submit([encoder.finish()]);
    }

    fn bake(&mut self, world: &World, encoder: &mut CommandEncoder) {
        self.exhibition.get_or_insert_with(|| {
            for shadow in &self.shadows {
                let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: Some("Workbench shadows"),
                    depth_stencil_attachment: Some(Depth::Shadow.attachment(&shadow.map)),
                    ..Default::default()
                });
                pass.set_pipeline(&shadow.pipeline);
                pass.set_bind_group(0, &shadow.tools, &[]);
                self.tools.draw(&mut pass);
                self.micro.draw(&mut pass);
                for (group, &drone) in shadow.aircraft.iter().zip(Drone::ALL) {
                    pass.set_bind_group(0, group, &[]);
                    world.craft(drone).draw(&mut pass);
                }
            }
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Workbench contact and area lights"),
                color_attachments: &[environment::color(&self.table_light)],
                ..Default::default()
            });
            pass.set_pipeline(&self.imprint);
            pass.set_bind_group(0, &self.projections, &[]);
            pass.draw(0..3, 0..1);
            drop(pass);
            let aircraft = Drone::ALL
                .iter()
                .map(|&drone| Parked::new(&self.device, world, encoder, &self.filter, drone))
                .collect();
            Exhibition {
                aircraft,
                pipeline: world.bench_aircraft.clone(),
            }
        });
    }

    pub fn draw<'a>(
        &mut self,
        world: &World,
        queue: &Queue,
        encoder: &'a mut CommandEncoder,
        target: &TextureView,
        requested: (Drone, bool),
        elapsed: f32,
    ) -> (Camera, RenderPass<'a>) {
        let [w, h] = world.dimensions;
        let camera = self.crane.frame(requested, w as f32 / h as f32, elapsed);
        let pass = self.draw_at(world, queue, encoder, target, camera);
        (camera, pass)
    }

    /// Replay uses the recorded exposure endpoints, including interrupted pans.
    pub fn draw_at<'a>(
        &mut self,
        world: &World,
        queue: &Queue,
        encoder: &'a mut CommandEncoder,
        target: &TextureView,
        camera: Camera,
    ) -> RenderPass<'a> {
        let [w, h] = world.dimensions;
        queue.write_buffer(&self.camera, 0, bytemuck::bytes_of(&camera));
        self.bake(world, encoder);
        let tabletop = |pass: &mut RenderPass<'_>| {
            self.tools.draw(pass);
            self.micro.draw(pass);
        };

        // A resize or world switch replaces the resolved camera texture.
        let scene = &world.glow.scene;
        if self
            .source
            .as_ref()
            .is_some_and(|source| &source.scene != scene)
        {
            self.source = None;
        }
        let source = self.source.get_or_insert_with(|| {
            let depth = super::texture(
                &self.device,
                w,
                h,
                TextureFormat::R16Float,
                1,
                TextureUsages::TEXTURE_BINDING,
            );
            let depth_samples =
                super::frame_attachment(&self.device, w, h, TextureFormat::R16Float);
            let soft = super::texture(
                &self.device,
                w.div_ceil(3),
                h.div_ceil(3),
                bloom::format(&self.device),
                1,
                TextureUsages::TEXTURE_BINDING,
            );
            let prefilter = environment::group(
                &self.device,
                &self.prefilter,
                &[
                    (5, BindingResource::TextureView(scene)),
                    (11, BindingResource::Sampler(&self.lens_filter)),
                ],
            );
            let group = environment::group(
                &self.device,
                &self.lens,
                &[
                    (0, self.camera.as_entire_binding()),
                    (5, BindingResource::TextureView(scene)),
                    (7, BindingResource::TextureView(&depth)),
                    (11, BindingResource::Sampler(&self.lens_filter)),
                    (12, BindingResource::TextureView(&soft)),
                ],
            );
            Focus {
                soft,
                prefilter,
                scene: scene.clone(),
                depth,
                depth_samples,
                group,
            }
        });
        let resolve = |view, target| {
            Some(RenderPassColorAttachment {
                view,
                resolve_target: Some(target),
                depth_slice: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Discard,
                },
            })
        };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Workshop"),
            timestamp_writes: world.stamps(0),
            color_attachments: &[
                resolve(&world.color, &world.glow.scene),
                resolve(&source.depth_samples, &source.depth),
            ],
            depth_stencil_attachment: Some(Depth::Camera.attachment(&world.depth)),
            ..Default::default()
        });
        if let Some(exhibition) = &self.exhibition {
            let [solid, glass] = &exhibition.pipeline;
            pass.set_pipeline(solid);
            let [x, y, z, _] = camera.eye;
            for parked in &exhibition.aircraft {
                let uniforms = Uniforms {
                    vp: camera.vp,
                    body: Mat4::from_translation(stand(parked.drone)).to_cols_array(),
                    eye_showcase: [x, y, z, 3.],
                    prop: world.prop(parked.drone),
                    ..world.lighting
                };
                queue.write_buffer(&parked.uniform, 0, bytemuck::bytes_of(&uniforms));
                pass.set_bind_group(0, &parked.data[0], &[]);
                world.craft(parked.drone).draw_parked(&mut pass, false);
            }
            pass.set_pipeline(&self.bench);
            pass.set_bind_group(0, &self.data, &[]);
            tabletop(&mut pass);
            self.room.draw(&mut pass);
            pass.set_pipeline(glass);
            for parked in &exhibition.aircraft {
                pass.set_bind_group(0, &parked.data[1], &[]);
                world.craft(parked.drone).draw_parked(&mut pass, true);
            }
        }
        pass.set_pipeline(&self.motes);
        pass.set_bind_group(0, &self.data, &[]);
        pass.draw(0..6, 0..2100);
        drop(pass);

        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Workshop iris prefilter"),
            color_attachments: &[environment::color(&source.soft)],
            ..Default::default()
        });
        pass.set_pipeline(&self.prefilter);
        pass.set_bind_group(0, &source.prefilter, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);

        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Workshop lens"),
            timestamp_writes: world.stamps(6),
            color_attachments: &[environment::color(target)],
            ..Default::default()
        });
        pass.set_pipeline(&self.lens);
        pass.set_bind_group(0, &source.group, &[]);
        pass.draw(0..3, 0..1);
        pass
    }
}
