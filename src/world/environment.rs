//! Rasterize static surroundings at load time. Each local capture keeps all its
//! roughness levels in one cube array so ordinary pixels need one IBL lookup.
use super::{Depth, Geometry, Uniforms, extent, pipeline, texture};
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
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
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

    pub(super) fn sky(&self) -> TextureView {
        let sky = cube(
            self.device,
            "Atmosphere",
            if self.quality { 768 } else { 384 },
            1,
            1,
        );
        let shader = self.pipeline("screen", "atmosphere");
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for side in 0..6 {
            let camera = self.camera(side, Vec3::ZERO);
            let bind = group(self.device, &shader, &[(0, camera.as_entire_binding())]);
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

    pub(super) fn probes(&self, sky: &TextureView) -> TextureView {
        let size = if self.quality { 128 } else { 64 };
        let count = u32::try_from(CENTERS.len()).unwrap_or_default();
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
        // The flight terrain shader writes linear HDR into the main pass.
        // Reuse it and its baked vertex colours before sky and roughness filtering.
        let hills = self.pipeline("ridge", "peaks");
        let background = self.pipeline("screen", "capture_background");
        let filter = self.pipeline("reduce", "prefilter");
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for (index, [x, y, z, _]) in (0u32..).zip(self.lights.probes) {
            for side in 0..6 {
                let camera = self.camera(side, Vec3::new(x, y, z));
                let mesh = group(
                    self.device,
                    &solid,
                    &[
                        (0, camera.as_entire_binding()),
                        (1, BindingResource::TextureView(self.atlas)),
                        (2, BindingResource::Sampler(self.comparison)),
                    ],
                );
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
                self.geometry.draw(&mut pass);
                pass.set_pipeline(&hills);
                pass.set_bind_group(0, &terrain, &[]);
                self.terrain.draw(&mut pass);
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
            let bind = group(
                self.device,
                &filter,
                &[
                    (4, BindingResource::Sampler(self.sampler)),
                    (10, BindingResource::TextureView(&source)),
                ],
            );
            for side in 0..count * 6 {
                let view = face(&probes, side, level);
                let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: Some("Prefilter roughness"),
                    color_attachments: &[color(&view)],
                    ..Default::default()
                });
                pass.set_pipeline(&filter);
                pass.set_bind_group(0, &bind, &[]);
                pass.draw(0..3, side..side + 1);
            }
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

// A bit per probe in each 8 m cluster. Kept in a separate immutable uniform
// because flight camera updates should never upload the spatial index.
pub(super) fn clusters(probes: [[f32; 4]; 6]) -> Vec<u32> {
    let mut keys = vec![0u32; 24 * 24 * 12 / 4];
    for (id, [x, y, z, scale]) in (0u32..).zip(probes) {
        let half = probe_half_extents(id as usize, scale);
        let center = Vec3::new(x, y, z);
        for (index, word) in keys.iter_mut().enumerate() {
            for lane in 0..4 {
                let k = index * 4 + lane;
                let cell = Vec3::new((k % 24) as f32, (k / 24 % 24) as f32, (k / 576) as f32) * 8.
                    + Vec3::new(-76., -92., 4.);
                if (center - cell).abs().cmple(half + 4.).all() {
                    *word |= 1 << (id + 8 * u32::try_from(lane).unwrap_or_default());
                }
            }
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_and_resizing_one_probe_changes_only_its_bit() {
        let mut probes = CENTERS;
        let original = clusters(probes);
        probes[1] = [62., 38., 2., 2.];
        let edited = clusters(probes);
        assert!(original != edited);
        for (a, b) in original.into_iter().zip(edited) {
            assert_eq!((a ^ b) & !0x02020202, 0);
        }
    }
}
