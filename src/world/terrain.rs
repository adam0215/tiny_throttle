//! Distant static scenery. Outdoor locations continue across the actual
//! elevation grid into coastal rock or inland fields. The original course
//! keeps its mountain backdrop for visual regression tests.
mod backdrop;
mod region;
mod training;
use super::{Place, Uniforms};
use glam::Vec4;
use wgpu::{util::DeviceExt, *};

pub(super) struct Terrain {
    buffer: Buffer,
    indices: Option<Buffer>,
    count: u32,
    coarse: u32,
    sky: super::sky::Key,
}

pub(super) fn layout() -> VertexBufferLayout<'static> {
    const ATTRIBUTES: [VertexAttribute; 3] =
        vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2];
    VertexBufferLayout {
        array_stride: 32,
        step_mode: VertexStepMode::Vertex,
        attributes: &ATTRIBUTES,
    }
}

impl Terrain {
    pub(super) fn new(device: &Device, lights: Uniforms, place: Place) -> Self {
        let vertex = |vertices: &[[f32; 8]]| {
            device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Horizon radiance"),
                contents: bytemuck::cast_slice(vertices),
                usage: BufferUsages::VERTEX,
            })
        };
        // The enclosed garden supplies the entire view from the kitchen.
        // Skip the kilometre-scale coastal mesh in both flight and captures.
        if place == Place::Koket {
            return Self {
                buffer: vertex(&[]),
                indices: None,
                count: 0,
                coarse: 0,
                sky: super::sky::key(place, &lights),
            };
        }
        if place == Place::Blueprint {
            let sun = Vec4::from_array(lights.sun).truncate();
            let key = Vec4::from_array(lights.key).truncate();
            let vertices = training::facets(sun, key, Vec4::from_array(lights.ambient).truncate());
            let count = u32::try_from(vertices.len()).unwrap_or_default();
            return Self {
                buffer: vertex(&vertices),
                indices: None,
                count,
                coarse: count,
                sky: super::sky::key(place, &lights),
            };
        }
        let mesh = backdrop::Mesh::new(place, lights);
        let indices = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Coast and forest triangles"),
            contents: bytemuck::cast_slice(&mesh.indices),
            usage: BufferUsages::INDEX,
        });
        Self {
            buffer: vertex(&mesh.vertices),
            indices: Some(indices),
            count: u32::try_from(mesh.indices.len()).unwrap_or_default(),
            coarse: mesh.ground,
            sky: super::sky::key(place, &lights),
        }
    }

    pub(super) fn refresh(&mut self, device: &Device, lights: Uniforms, place: Place) {
        if self.sky != super::sky::key(place, &lights) {
            *self = Self::new(device, lights, place);
        }
    }

    fn emit(&self, pass: &mut RenderPass<'_>, count: u32) {
        if count == 0 {
            return;
        }
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        if let Some(indices) = &self.indices {
            pass.set_index_buffer(indices.slice(..), IndexFormat::Uint32);
            pass.draw_indexed(0..count, 0, 0..1);
        } else {
            pass.draw(0..count, 0..1);
        }
    }

    pub(super) fn draw(&self, pass: &mut RenderPass<'_>) {
        self.emit(pass, self.count);
    }

    /// Probe texels span clusters of trees. Their aggregate colour and
    /// height are in the terrain mesh already, so skip individual crowns.
    pub(super) fn probe(&self, pass: &mut RenderPass<'_>) {
        self.emit(pass, self.coarse);
    }
}
