//! Indexed aircraft meshes. The exporter builds them once in millimetres.
//! The FPV draw range starts at the front propellers.
use bytemuck::{Pod, Zeroable};

use wgpu::util::DeviceExt;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Point {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub finish: [f32; 4],
    pub rotor: [f32; 3],
}

const ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x3
];

pub(in crate::world) fn layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: size_of::<Point>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTRIBUTES,
    }
}

#[derive(Default)]
pub struct Model {
    pub(super) vertices: Vec<Point>,
    pub(super) indices: Vec<u32>,
    pub(super) front: u32,
}

impl Model {
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = b"FRO2".to_vec();
        bytes.extend(self.front.to_le_bytes());
        bytes.extend(self.vertices.len().to_le_bytes());
        bytes.extend_from_slice(bytemuck::cast_slice(&self.vertices));
        bytes.extend_from_slice(bytemuck::cast_slice(&self.indices));
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let invalid = "Invalid Studio model";
        let data = bytes.strip_prefix(b"FRO2").ok_or(invalid)?;
        let (front, data) = data.split_first_chunk().ok_or(invalid)?;
        let front = u32::from_le_bytes(*front);
        let (count, data) = data.split_first_chunk().ok_or(invalid)?;
        let count = usize::from_le_bytes(*count);
        let size = count.checked_mul(size_of::<Point>()).ok_or(invalid)?;
        let (points, faces) = data.split_at_checked(size).ok_or(invalid)?;
        if data.len() > 32 * 1024 * 1024
            || faces.is_empty()
            || !faces.len().is_multiple_of(12)
            || !front.is_multiple_of(3)
            || front as usize > faces.len() / 4
            || points
                .as_chunks::<4>()
                .0
                .iter()
                .any(|b| !f32::from_le_bytes(*b).is_finite())
        {
            return Err(invalid);
        }
        let indices: Vec<_> = faces
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .collect();
        if indices.iter().any(|i| *i as usize >= count) {
            return Err(invalid);
        }
        let vertices = points
            .as_chunks::<{ size_of::<Point>() }>()
            .0
            .iter()
            .map(|v| bytemuck::pod_read_unaligned(v))
            .collect();
        Ok(Self {
            vertices,
            indices,
            front,
        })
    }
}

pub(in crate::world) struct Craft {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    front: u32,
    count: u32,
}

impl Craft {
    pub(in crate::world) fn new(device: &wgpu::Device, model: &Model) -> Self {
        let upload = |usage, contents| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Freestyle"),
                contents,
                usage,
            })
        };
        Self {
            vertices: upload(
                wgpu::BufferUsages::VERTEX,
                bytemuck::cast_slice(&model.vertices),
            ),
            indices: upload(
                wgpu::BufferUsages::INDEX,
                bytemuck::cast_slice(&model.indices),
            ),
            front: model.front,
            count: u32::try_from(model.indices.len()).unwrap_or_default(),
        }
    }

    pub(in crate::world) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, fpv: bool) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(if fpv { self.front } else { 0 }..self.count, 0, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    #[test]
    fn live_mesh_has_a_valid_front_range_and_rejects_bad_indices() -> Result<(), &'static str> {
        let model = Model::freestyle();
        let mut data = model.encode();
        assert_eq!(Model::decode(&data)?.encode(), data);
        assert!(model.front > 0 && (model.front as usize) < model.indices.len());
        assert!(
            model
                .vertices
                .iter()
                .all(|p| (Vec3::from(p.normal).length() - 1.).abs() < 0.002)
        );
        println!(
            "{} vertices, {} triangles, {} in FPV",
            model.vertices.len(),
            model.indices.len() / 3,
            (model.indices.len() - model.front as usize) / 3
        );
        let visible = model
            .indices
            .get(model.front as usize..)
            .ok_or("missing FPV range")?;
        for i in visible {
            let p = model.vertices.get(*i as usize).ok_or("invalid index")?;
            let [x, y, _] = p.rotor;
            assert!(x > 0. && matches!(p.finish[3], 3. | 7.));
            let radius = Vec3::from(p.position).truncate().distance(glam::vec2(x, y));
            assert!(
                radius <= frottle_flight::Freestyle::PROP_RADIUS_M * 1000. + 0.05,
                "{radius}"
            );
        }
        data.pop();
        assert!(Model::decode(&data).is_err());
        data.push(255);
        assert!(Model::decode(&data).is_err());
        Ok(())
    }
}
