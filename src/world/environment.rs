//! Rasterize static surroundings at load time. Each local capture keeps all its
//! roughness levels in one cube array so ordinary pixels need one IBL lookup.
use super::{
    Depth, Geometry, Uniforms,
    bake_data::{LIMIT, Reflections},
    extent, pipeline, texture,
};
use glam::{Mat4, Vec3, camera::lh};
use wgpu::{util::DeviceExt, *};

pub(super) const CENTERS: [[f32; 4]; 6] = [
    [11., 0., 3., 1.],
    [12., 23., 2., 1.],
    [-12., -27., 2., 1.],
    [38., -46., 2., 1.],
    [40., -22., 9., 1.],
    [49., 0., 2., 1.],
];

fn cube(device: &Device, label: &str, size: u32, layers: u32, levels: u32) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: extent([size, size, layers * 6]),
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba16Float,
        usage: TextureUsages::TEXTURE_BINDING
            | TextureUsages::RENDER_ATTACHMENT
            | if levels > 1 {
                TextureUsages::STORAGE_BINDING
            } else {
                TextureUsages::empty()
            },
        mip_level_count: levels,
        sample_count: 1,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn face(tex: &Texture, index: u32, level: u32) -> TextureView {
    tex.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2),
        base_array_layer: index,
        array_layer_count: Some(1),
        base_mip_level: level,
        mip_level_count: Some(1),
        ..Default::default()
    })
}

pub(super) fn color(view: &TextureView) -> Option<RenderPassColorAttachment<'_>> {
    Some(RenderPassColorAttachment {
        view,
        resolve_target: None,
        depth_slice: None,
        ops: Operations {
            load: LoadOp::Clear(Color::BLACK),
            store: StoreOp::Store,
        },
    })
}

pub(super) fn group(
    device: &Device,
    p: &RenderPipeline,
    resources: &[(u32, BindingResource<'_>)],
) -> BindGroup {
    let entries = resources
        .iter()
        .map(|(binding, resource)| BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect::<Vec<_>>();
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("Capture resources"),
        layout: &p.get_bind_group_layout(0),
        entries: &entries,
    })
}

fn projection(face: u32, eye: Vec3) -> (Mat4, Mat4) {
    let (front, up) = match face {
        0 => (Vec3::X, Vec3::Y),
        1 => (Vec3::NEG_X, Vec3::Y),
        2 => (Vec3::Y, Vec3::NEG_Z),
        3 => (Vec3::NEG_Y, Vec3::Z),
        4 => (Vec3::Z, Vec3::Y),
        _ => (Vec3::NEG_Z, Vec3::Y),
    };
    let vp = lh::proj::directx::perspective_infinite_reverse(std::f32::consts::FRAC_PI_2, 1., 0.08)
        * lh::view::look_to_mat4(Vec3::ZERO, front, up);
    (vp * Mat4::from_translation(-eye), vp.inverse())
}

pub(super) struct Capture<'a> {
    pub device: &'a Device,
    pub queue: &'a Queue,
    pub shader: &'a ShaderModule,
    pub geometry: &'a Geometry,
    pub terrain: &'a super::terrain::Terrain,
    pub land: Option<&'a super::land::Land>,
    pub lights: Uniforms,
    pub atlas: &'a TextureView,
    pub sampler: &'a Sampler,
    pub comparison: &'a Sampler,
    pub quality: bool,
}

impl Capture<'_> {
    fn pipeline(&self, vertex: &str, fragment: &str) -> RenderPipeline {
        pipeline(
            self.device,
            self.shader,
            vertex,
            Some((fragment, TextureFormat::Rgba16Float)),
            None,
        )
    }

    fn camera(&self, side: u32, eye: Vec3) -> Buffer {
        let (vp, rays) = projection(side, eye);
        self.device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Probe camera"),
            usage: BufferUsages::UNIFORM,
            contents: bytemuck::bytes_of(&Uniforms {
                vp: vp.to_cols_array(),
                rays: rays.to_cols_array(),
                eye_showcase: eye.extend(0.).to_array(),
                ..self.lights
            }),
        })
    }

    pub(super) fn floor(&self, uniform: &Buffer, detail: &super::penumbra::Detail) -> TextureView {
        let size = if self.quality { 3072 } else { 1536 };
        resolve(
            self.device,
            self.queue,
            self.shader,
            "resolve_floor",
            [size, size],
            TextureFormat::R8Unorm,
            &[
                (0, uniform.as_entire_binding()),
                (1, BindingResource::TextureView(self.atlas)),
                (2, BindingResource::Sampler(self.comparison)),
                (19, BindingResource::TextureView(&detail.atlas)),
                (21, detail.table.as_entire_binding()),
            ],
        )
    }

    pub(super) fn sky(&self, place: super::Place) -> TextureView {
        let sky = cube(
            self.device,
            "Atmosphere",
            if self.quality { 768 } else { 384 },
            1,
            1,
        );
        let source = super::sky::upload(self.device, self.queue, place);
        let sample = self.device.create_sampler(&SamplerDescriptor {
            label: Some("Sky longitude and latitude"),
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::ClampToEdge,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        let shader = self.pipeline("screen", "atmosphere");
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for side in 0..6 {
            let camera = self.camera(side, Vec3::ZERO);
            let bind = group(
                self.device,
                &shader,
                &[
                    (0, camera.as_entire_binding()),
                    (9, BindingResource::Sampler(&sample)),
                    (25, BindingResource::TextureView(&source)),
                ],
            );
            let view = face(&sky, side, 0);
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Bake sky"),
                color_attachments: &[color(&view)],
                ..Default::default()
            });
            pass.set_pipeline(&shader);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        sky.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::Cube),
            ..Default::default()
        })
    }

    pub(super) fn probes(
        &self,
        sky: &TextureView,
        plan: &Reflections,
        gi: &TextureView,
        bent: &TextureView,
        bricks: &TextureView,
        addresses: &Buffer,
    ) -> TextureView {
        let size = if self.quality { 128 } else { 64 };
        let count = u32::try_from(CENTERS.len() + plan.auto.len()).unwrap_or_default();
        let levels = 7;
        let probes = cube(self.device, "Specular radiance", size, count, levels);
        let depth = texture(
            self.device,
            size,
            size,
            TextureFormat::Depth32Float,
            1,
            TextureUsages::TRANSIENT_ATTACHMENT,
        );
        let solid = self.pipeline("mesh", "capture_surface");
        let land = self
            .land
            .map(|patches| (patches, self.pipeline("relief", "capture_ground")));
        // The flight terrain shader writes linear HDR into the main pass.
        // Reuse it and its baked vertex colours before sky and roughness filtering.
        let hills = self.pipeline("ridge", "capture_peaks");
        let background = self.pipeline("screen", "capture_background");
        let filter = self
            .device
            .create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some("Probe roughness"),
                layout: None,
                module: self.shader,
                entry_point: Some("prefilter"),
                compilation_options: Default::default(),
                cache: None,
            });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for (index, (position, _)) in (0u32..).zip(plan.list(self.lights.probes)) {
            for side in 0..6 {
                let camera = self.camera(side, position);
                let diffuse = |pipeline: &RenderPipeline| {
                    group(
                        self.device,
                        pipeline,
                        &[
                            (0, camera.as_entire_binding()),
                            (1, BindingResource::TextureView(self.atlas)),
                            (2, BindingResource::Sampler(self.comparison)),
                            (4, BindingResource::Sampler(self.sampler)),
                            (5, BindingResource::TextureView(gi)),
                            (6, BindingResource::TextureView(bent)),
                            (16, BindingResource::TextureView(bricks)),
                            (26, addresses.as_entire_binding()),
                        ],
                    )
                };
                let mesh = diffuse(&solid);
                let terrain = group(self.device, &hills, &[(0, camera.as_entire_binding())]);
                let horizon = group(
                    self.device,
                    &background,
                    &[
                        (0, camera.as_entire_binding()),
                        (4, BindingResource::Sampler(self.sampler)),
                        (11, BindingResource::TextureView(sky)),
                    ],
                );
                let view = face(&probes, index * 6 + side, 0);
                let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: Some("Local reflection"),
                    color_attachments: &[color(&view)],
                    depth_stencil_attachment: Some(Depth::Camera.attachment(&depth)),
                    ..Default::default()
                });
                pass.set_pipeline(&solid);
                pass.set_bind_group(0, &mesh, &[]);
                if plan.place == crate::world::Place::Blueprint && self.quality {
                    self.geometry.draw(&mut pass);
                } else {
                    // A 128px cube face cannot resolve distant fillets or
                    // individual leaves. Keep the same instance silhouettes.
                    self.geometry.draw_coarse(&mut pass);
                }
                if let Some((patches, earth)) = &land {
                    let local_view = super::View {
                        vp: projection(side, position).0,
                        eye: position,
                        body: Mat4::IDENTITY,
                        showcase: false,
                        fpv: false,
                        time: 0.,
                        rpm: [0.; 4],
                        drone: Default::default(),
                        airflow: [0.; 3],
                        wind: [0.; 2],
                        phase: None,
                        splash: None,
                    };
                    let ground = diffuse(earth);
                    pass.set_pipeline(earth);
                    pass.set_bind_group(0, &ground, &[]);
                    patches.draw(&mut pass, &local_view.frustum());
                }
                pass.set_pipeline(&hills);
                pass.set_bind_group(0, &terrain, &[]);
                self.terrain.probe(&mut pass);
                pass.set_pipeline(&background);
                pass.set_bind_group(0, &horizon, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        for level in 1..levels {
            let source = probes.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::CubeArray),
                base_mip_level: level - 1,
                mip_level_count: Some(1),
                ..Default::default()
            });
            // Dispatch every face together. Hundreds of tiny render
            // encoders otherwise put the Metal command pool under pressure
            // during loading and again when the driver recycles the pool.
            let output = probes.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2Array),
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            });
            let resources = [
                (4, BindingResource::Sampler(self.sampler)),
                (10, BindingResource::TextureView(&source)),
                (29, BindingResource::TextureView(&output)),
            ];
            let bind = self.device.create_bind_group(&BindGroupDescriptor {
                label: Some("Adjacent reflection levels"),
                layout: &filter.get_bind_group_layout(0),
                entries: &resources.map(|(binding, resource)| BindGroupEntry { binding, resource }),
            });
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
                label: Some("Prefilter roughness"),
                ..Default::default()
            });
            pass.set_pipeline(&filter);
            pass.set_bind_group(0, &bind, &[]);
            let groups = (size >> level).div_ceil(8);
            pass.dispatch_workgroups(groups, groups, count * 6);
        }
        self.queue.submit([encoder.finish()]);
        probes.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::CubeArray),
            ..Default::default()
        })
    }
}

// Sun and camera edits both reuse the same 6.25 cm runway tiles.
pub(super) fn runway(
    device: &Device,
    queue: &Queue,
    shader: &ShaderModule,
    uniform: &Buffer,
) -> TextureView {
    resolve(
        device,
        queue,
        shader,
        "tile_lights",
        [512, 144],
        TextureFormat::Rgba16Float,
        &[(0, uniform.as_entire_binding())],
    )
}

fn resolve(
    device: &Device,
    queue: &Queue,
    shader: &ShaderModule,
    fragment: &str,
    [width, height]: [u32; 2],
    format: TextureFormat,
    entries: &[(u32, BindingResource<'_>)],
) -> TextureView {
    let output = texture(
        device,
        width,
        height,
        format,
        1,
        TextureUsages::TEXTURE_BINDING,
    );
    let pipeline = pipeline(device, shader, "reduce", Some((fragment, format)), None);
    let bind = group(device, &pipeline, entries);
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some(fragment),
            color_attachments: &[color(&output)],
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
    }
    queue.submit([encoder.finish()]);
    output
}

pub fn probe_half_extents(id: usize, scale: f32) -> Vec3 {
    let half = match id {
        0 | 5 => Vec3::new(19., 11., 10.),
        4 => Vec3::new(2., 6., 12.),
        _ => Vec3::new(10., 6., 2.25),
    };
    half * scale
}

// An axis-aligned probe covers an interval on each of three axes. Their
// intersection gives finer candidate lists than a 24×24×12 grid while
// still fitting together with the projection boxes in a 16 KiB uniform.
const SLICES: usize = 1024;

pub(super) fn clusters(probes: [[f32; 4]; 6], plan: &Reflections) -> Vec<u32> {
    let mut keys = vec![0u32; LIMIT * 8 + SLICES * 3];
    let (header, cells) = keys.split_at_mut(LIMIT * 8);
    let extent = plan.volume.extent();
    let origin = plan.volume.origin;
    // Include a second field height above the authored volume for the
    // high parts of buildings. See radiance() in environment.wgsl.
    let scale = Vec3::new(1., 1., 0.5) * SLICES as f32 / extent;
    let slice = |p: Vec3| {
        ((p - origin) * scale)
            .clamp(Vec3::ZERO, Vec3::splat((SLICES - 1) as f32))
            .as_uvec3()
            .to_array()
    };
    for ((id, (center, half)), record) in plan
        .list(probes)
        .enumerate()
        .zip(header.as_chunks_mut::<8>().0)
    {
        let [x, y, z] = center.to_array();
        let [u, v, w] = half.to_array();
        *record = [x, y, z, 1., u, v, w, 0.].map(f32::to_bits);
        let lo = slice(center - half);
        let hi = slice(center + half);
        let axes = cells.as_chunks_mut::<SLICES>().0;
        for ((row, a), b) in axes.iter_mut().zip(lo).zip(hi) {
            for word in row.get_mut(a as usize..=b as usize).unwrap_or_default() {
                *word |= 1 << id;
            }
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Place, blueprint::Scene};

    #[test]
    fn no_box_loses_a_reflection_near_its_corners() {
        for place in Place::ALL {
            let plan = Reflections::plan(place, &[]);
            let probes = place.probes();
            let data = clusters(probes, &plan);
            for (id, (center, half)) in plan.list(probes).enumerate() {
                for corner in 0..8 {
                    let sign = |mask| if corner & mask == 0 { -0.999 } else { 0.999 };
                    let p = center + half * Vec3::new(sign(1), sign(2), sign(4));
                    // Same normalised coordinates as field_uv and radiance.
                    let unit = (p - plan.volume.origin) / plan.volume.extent();
                    let uvw = unit.with_z(unit.z * 0.5);
                    let cell = (uvw * 1024.).clamp(Vec3::ZERO, Vec3::splat(1023.));
                    for (axis, k) in cell.as_uvec3().to_array().into_iter().enumerate() {
                        let at = LIMIT * 8 + axis * SLICES + k as usize;
                        let mask = data.get(at).copied().unwrap_or_default();
                        assert_ne!(mask & (1 << id), 0, "{place:?} probe {id} at {p:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn indoor_probes_reach_the_upper_cabinets() {
        let place = Place::Koket;
        let plan = Reflections::plan(place, &[]);
        let mut probes = place.probes();
        probes[0] = [0., 0., 1.5, 1.];
        let data = clusters(probes, &plan);
        // A 2.8 m high cabinet in an 8 m room uses (0.5, 0.5, 2.8/16).
        let keys = [512, SLICES + 512, SLICES * 2 + 179];
        for k in keys {
            assert_eq!(data.get(LIMIT * 8 + k).map(|w| w & 1), Some(1));
        }
    }

    #[test]
    fn moving_and_resizing_one_probe_changes_only_its_bit() {
        let mut probes = CENTERS;
        let scene = Scene::new();
        let surfaces = scene.batch.surfaces().collect::<Vec<_>>();
        let plan = Reflections::plan(Place::Blueprint, &surfaces);
        let original = clusters(probes, &plan);
        probes[1] = [62., 38., 2., 2.];
        let edited = clusters(probes, &plan);
        assert!(original != edited);
        for (a, b) in original.into_iter().zip(edited).skip(LIMIT * 8) {
            assert_eq!((a ^ b) & !2, 0);
        }
    }

    #[test]
    fn automatic_captures_fill_uncovered_reflective_neighbourhoods() {
        for place in [Place::Varvet, Place::Appelbacken, Place::Skaret] {
            let scene = Scene::at(place);
            let surfaces = scene.batch.surfaces().collect::<Vec<_>>();
            let plan = Reflections::plan(place, &surfaces);
            assert!(!plan.auto.is_empty());
            assert!(plan.auto.len() + CENTERS.len() <= LIMIT);
            let data = clusters(place.probes(), &plan);
            assert!(data.len() * 4 <= 16384);
            let mut active = 0;
            for k in data.into_iter().skip(LIMIT * 8) {
                active |= k;
            }
            assert_eq!(
                active.count_ones() as usize,
                plan.auto.len() + CENTERS.len()
            );
            assert_eq!(plan.auto, Reflections::plan(place, &surfaces).auto);
            for p in &plan.auto {
                assert!(p.z > place.ground(p.x, p.y));
            }
        }
    }
}
