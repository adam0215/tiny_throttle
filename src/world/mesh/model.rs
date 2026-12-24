//! Indexed aircraft meshes. The exporter builds them once in millimetres.
//! The FPV draw range starts at the front propellers.
use bytemuck::{Pod, Zeroable};
use frottle_flight::Drone;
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
    pub fn for_drone(drone: Drone) -> Self {
        match drone {
            Drone::Freestyle => Self::freestyle(),
            Drone::Whoop | Drone::Scout => Self::whoop(drone),
        }
    }

    /// Studio watches the whole model directory. Reload one coherent revision
    /// even if the user picks a different drone while the compiler runs.
    pub fn export_all() -> Vec<u8> {
        let mut bytes = Vec::new();
        for &drone in Drone::ALL {
            let data = Self::for_drone(drone).encode();
            bytes.extend(drone.id().as_bytes());
            bytes.extend(data.len().to_le_bytes());
            bytes.extend(data);
        }
        bytes
    }

    fn decode_all(mut data: &[u8]) -> Result<Vec<(Drone, Self)>, &'static str> {
        let invalid = "Studio models changed. Restart Studio.";
        let mut models = Vec::with_capacity(Drone::ALL.len());
        for &drone in Drone::ALL {
            let (len, rest) = data
                .strip_prefix(drone.id().as_bytes())
                .and_then(<[_]>::split_first_chunk)
                .ok_or(invalid)?;
            let (model, rest) = rest
                .split_at_checked(usize::from_le_bytes(*len))
                .ok_or(invalid)?;
            models.push((drone, Self::decode(model)?));
            data = rest;
        }
        if !data.is_empty() {
            return Err(invalid);
        }
        Ok(models)
    }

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

// Keep the default mesh directly available, with additional aircraft keyed
// by identity rather than relying on numeric enum layout or menu order.
pub(in crate::world) struct Fleet {
    stock: Craft,
    others: Vec<(Drone, Craft)>,
}

impl Fleet {
    pub(in crate::world) fn new(device: &wgpu::Device) -> Self {
        let upload = |drone| Craft::new(device, &Model::for_drone(drone));
        Self {
            stock: upload(Drone::default()),
            others: Drone::ALL
                .iter()
                .copied()
                .filter(|&drone| drone != Drone::default())
                .map(|drone| (drone, upload(drone)))
                .collect(),
        }
    }

    pub(in crate::world) fn get(&self, drone: Drone) -> &Craft {
        self.others
            .iter()
            .find(|(d, _)| *d == drone)
            .map_or(&self.stock, |(_, model)| model)
    }

    pub(in crate::world) fn reload(
        &mut self,
        device: &wgpu::Device,
        data: &[u8],
    ) -> Result<(), &'static str> {
        for (drone, model) in Model::decode_all(data)? {
            let slot = self
                .others
                .iter_mut()
                .find(|(d, _)| *d == drone)
                .map_or(&mut self.stock, |(_, model)| model);
            *slot = Craft::new(device, &model);
        }
        Ok(())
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
                label: Some("Aircraft"),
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
        self.draw_instances(pass, fpv, 1);
    }

    pub(in crate::world) fn draw_instances(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        fpv: bool,
        count: u32,
    ) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(if fpv { self.front } else { 0 }..self.count, 0, 0..count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec3, vec2};

    #[test]
    fn reload_requires_complete_matching_models() -> Result<(), &'static str> {
        let mut bytes = Model::export_all();
        let models = Model::decode_all(&bytes)?;
        assert!(models.iter().map(|(drone, _)| drone).eq(Drone::ALL));
        bytes.pop();
        assert!(Model::decode_all(&bytes).is_err());
        Ok(())
    }

    #[test]
    fn whoop_fits_its_guards_and_rests_on_the_pack_cage() -> Result<(), &'static str> {
        check_indoor_build(Drone::Whoop)?;
        check_indoor_build(Drone::Scout)
    }

    fn check_indoor_build(drone: Drone) -> Result<(), &'static str> {
        let model = Model::for_drone(drone);
        let motors = drone.motor_centres_m().map(|p| Vec3::from_array(p) * 1000.);
        let mut radii = [0_f32; 4];
        let mut bottom = 0_f32;
        let mut top = 0_f32;
        let mut extent = 0_f32;
        for vertex in &model.vertices {
            let p = Vec3::from(vertex.position);
            assert!(p.is_finite() && Vec3::from(vertex.normal).is_normalized());
            bottom = bottom.min(p.z);
            top = top.max(p.z);
            extent = extent.max(p.truncate().length());
            let [x, y, shaft] = vertex.rotor;
            if shaft == 0. {
                continue;
            }
            let (index, motor) = motors
                .iter()
                .enumerate()
                .find(|(_, m)| m.truncate() == vec2(x, y))
                .ok_or("Unknown rotor")?;
            assert_eq!(
                shaft,
                [1., -2., -3., 4.].get(index).copied().ok_or("Bad index")?
            );
            if vertex.finish[3] == -2. {
                let r = radii.get_mut(index).ok_or("Bad rotor")?;
                *r = r.max((p - *motor).truncate().length());
            }
        }
        assert!(radii.iter().all(|r| (r - 15.5).abs() < 0.001));
        assert!((extent - 49.75).abs() < 0.01, "extent {extent}");
        assert!((14. ..=15.).contains(&top), "canopy {top}");
        assert!(
            (bottom + drone.ground_height_m() * 1000.).abs() < 0.01,
            "base {bottom}"
        );
        let front = model
            .indices
            .get(model.front as usize..)
            .ok_or("Missing cockpit range")?;
        assert!(!front.is_empty());
        for i in front {
            let p = model.vertices.get(*i as usize).ok_or("Invalid vertex")?;
            assert!(p.position[0] > 0.);
        }
        println!(
            "{drone:?}: {} vertices, {} triangles, {} in FPV",
            model.vertices.len(),
            model.indices.len() / 3,
            front.len() / 3
        );
        Ok(())
    }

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
