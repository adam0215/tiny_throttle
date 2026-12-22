//! Draw only in the inspector. Use the same projected centres for picking
//! and drawing, including while a slider drag defers the lighting bake.
use crate::preview::{Preview, Workspace};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use wgpu::*;

pub(crate) struct Guides {
    pipeline: RenderPipeline,
    vertices: Buffer,
    count: u32,
}

fn markers(p: &Preview, size: [f32; 2]) -> [Vec4; 6] {
    let vp = p.view(size).vp;
    p.probes.map(|[x, y, z, _]| vp * Vec4::new(x, y, z, 1.))
}

pub(crate) fn pick(p: &mut Preview, size: [f32; 2], cursor: Vec2) {
    let nearest = markers(p, size)
        .into_iter()
        .enumerate()
        .filter(|(_, clip)| clip.w > 0.007)
        .map(|(i, clip)| {
            let uv = clip.truncate().truncate() / clip.w * Vec2::new(0.5, -0.5) + 0.5;
            (i, cursor.distance(uv * Vec2::from_array(size)))
        })
        .filter(|(_, dist)| *dist <= 12.)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((id, _)) = nearest {
        p.probe = id;
    }
}

impl Guides {
    pub(crate) fn new(device: &Device, format: TextureFormat, shader: &ShaderModule) -> Self {
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Editor selection"),
            layout: None,
            vertex: VertexState {
                module: shader,
                entry_point: Some("guide"),
                compilation_options: Default::default(),
                buffers: &[Some(VertexBufferLayout {
                    array_stride: 20,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &vertex_attr_array![0=>Float32x4,1=>Float32],
                })],
            },
            primitive: PrimitiveState {
                topology: PrimitiveTopology::LineList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: shader,
                entry_point: Some("highlight"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let vertices = device.create_buffer(&BufferDescriptor {
            label: Some("Selection and probe handles"),
            size: 72 * 20,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            vertices,
            count: 0,
        }
    }

    pub(crate) fn update(&mut self, queue: &Queue, p: &Preview, size: [f32; 2], scale: f32) {
        self.count = 0;
        let vp = p.view(size).vp;
        // Twelve edges and four lines per handle. Clip in hardware so boxes
        // crossing the camera plane also work when flying through a probe.
        let mut data = [[0u8; 4]; 72 * 5];
        let mut words = data.as_chunks_mut::<5>().0.iter_mut();
        let mut line = |a: Vec4, b: Vec4, accent: f32| {
            for at in [a, b] {
                if let Some(dst) = words.next() {
                    dst.copy_from_slice(&[at.x, at.y, at.z, at.w, accent].map(f32::to_ne_bytes));
                    self.count += 1;
                }
            }
        };
        let transform = match p.workspace {
            Workspace::Lighting if p.editing_probes => {
                for (id, center) in markers(p, size).into_iter().enumerate() {
                    let chosen = id == p.probe;
                    let r = if chosen { 10. } else { 7. };
                    let delta = 2. * scale * r * center.w / Vec2::from_array(size);
                    let x = Vec4::X * delta.x;
                    let y = Vec4::Y * delta.y;
                    for (a, b) in [(x, y), (y, -x), (-x, -y), (-y, x)] {
                        line(center + a, center + b, if chosen { 1. } else { 0. });
                    }
                }
                let Some(&[x, y, z, scale]) = p.probes.get(p.probe) else {
                    return;
                };
                let half = tiny_throttle::world::probe_half_extents(p.probe, scale);
                Mat4::from_scale_rotation_translation(half, Quat::IDENTITY, Vec3::new(x, y, z))
            }
            Workspace::World => {
                let Some(obj) = p.placement.objects().get(p.placement.selected) else {
                    return;
                };
                let [x, y, z, w, d, h] = obj.bounds;
                Mat4::from_scale_rotation_translation(
                    Vec3::new(w, d, h) * 0.5,
                    Quat::from_rotation_z(obj.yaw.to_radians()),
                    Vec3::new(x, y, z),
                )
            }
            Workspace::Model | Workspace::Material | Workspace::Lighting => return,
        };
        let clip = vp * transform;
        for (x, y, z) in [
            (Vec3::X, Vec3::Y, Vec3::Z),
            (Vec3::Y, Vec3::Z, Vec3::X),
            (Vec3::Z, Vec3::X, Vec3::Y),
        ] {
            for edge in [x + y, x - y, -x + y, -x - y] {
                line(
                    clip * (edge - z).extend(1.),
                    clip * (edge + z).extend(1.),
                    0.55,
                );
            }
        }
        queue.write_buffer(&self.vertices, 0, data.as_flattened());
    }

    pub(crate) fn draw(&self, pass: &mut RenderPass<'_>) {
        if self.count > 0 {
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.draw(0..self.count, 0..1);
        }
    }
}
