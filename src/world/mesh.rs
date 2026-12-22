//! Shared unit meshes. Every instance stores three affine rows and a material.
use bytemuck::{Pod, Zeroable};

use glam::{Mat4, Quat, Vec3};
use wgpu::util::DeviceExt;

const VERTEX: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
const INSTANCE: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4
];

pub(super) fn layouts() -> [Option<wgpu::VertexBufferLayout<'static>>; 2] {
    [
        Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERTEX,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Instance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &INSTANCE,
        }),
    ]
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
}

impl Vertex {
    fn new(position: Vec3, normal: Vec3) -> Self {
        Self {
            position: position.to_array(),
            normal: normal.to_array(),
        }
    }
}

fn cube() -> Vec<Vertex> {
    let mut vertices = Vec::new();
    for (u, v) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] {
        for sign in [-1., 1.] {
            let v = sign * v;
            let n = u.cross(v);
            for (x, y) in [
                (-1., -1.),
                (1., -1.),
                (1., 1.),
                (-1., -1.),
                (1., 1.),
                (-1., 1.),
            ] {
                vertices.push(Vertex::new((n + u * x + v * y) * 0.5, n));
            }
        }
    }
    vertices
}

fn cylinder() -> Vec<Vertex> {
    let mut vertices = Vec::new();
    let axis = |step: u16| {
        let (y, x) = (f32::from(step) * std::f32::consts::TAU / 16.).sin_cos();
        Vec3::new(x, y, 0.)
    };
    for step in 0..16 {
        let a = axis(step);
        let b = axis(step + 1);
        for (n, z) in [(a, -1.), (b, -1.), (b, 1.), (a, -1.), (b, 1.), (a, 1.)] {
            vertices.push(Vertex::new((n + Vec3::Z * z) * 0.5, n));
        }
        for (n, u, v) in [(Vec3::Z, a, b), (Vec3::NEG_Z, b, a)] {
            for p in [Vec3::ZERO, u, v] {
                vertices.push(Vertex::new((n + p) * 0.5, n));
            }
        }
    }
    vertices
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    rows: [[f32; 4]; 3],
    paint: [f32; 4],
}

impl Instance {
    fn new(center: Vec3, size: Vec3, rotation: Quat, paint: [f32; 4]) -> Self {
        let transform = Mat4::from_scale_rotation_translation(size, rotation, center).transpose();
        Self {
            rows: [
                transform.x_axis.to_array(),
                transform.y_axis.to_array(),
                transform.z_axis.to_array(),
            ],
            paint,
        }
    }
}

#[derive(Default)]
pub(super) struct Batch {
    buildings: Vec<Instance>,
    fixtures: Vec<Instance>,
}

impl Batch {
    pub(super) fn block(&mut self, center: Vec3, size: Vec3, paint: [f32; 4]) {
        self.buildings
            .push(Instance::new(center, size, Quat::IDENTITY, paint));
    }

    pub(super) fn cylinder(&mut self, center: Vec3, size: Vec3, rotation: Quat, paint: [f32; 4]) {
        self.fixtures
            .push(Instance::new(center, size, rotation, paint));
    }
}

mod airframe;
mod forms;
pub(super) mod model;
mod optics;
mod rotor;
pub use model::Model;

struct Primitives {
    vertices: wgpu::Buffer,
    instances: wgpu::Buffer,
    count: u32,
    copies: u32,
}

impl Primitives {
    fn upload(device: &wgpu::Device, vertices: &[Vertex], instances: &[Instance]) -> Self {
        let buffer = |contents| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Blueprint instance batch"),
                contents,
                usage: wgpu::BufferUsages::VERTEX,
            })
        };
        Self {
            vertices: buffer(bytemuck::cast_slice(vertices)),
            instances: buffer(bytemuck::cast_slice(instances)),

            count: u32::try_from(vertices.len()).unwrap_or_default(),
            copies: u32::try_from(instances.len()).unwrap_or_default(),
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.draw(0..self.count, 0..self.copies);
    }
}

pub(super) struct Geometry {
    boxes: Primitives,
    cylinders: Primitives,
}

impl Geometry {
    pub(super) fn upload(device: &wgpu::Device, batch: Batch) -> Self {
        Self {
            boxes: Primitives::upload(device, &cube(), &batch.buildings),
            cylinders: Primitives::upload(device, &cylinder(), &batch.fixtures),
        }
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.boxes.draw(pass);
        self.cylinders.draw(pass);
    }
}
