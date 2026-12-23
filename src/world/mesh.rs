//! Shared unit meshes. Every instance stores three affine rows and a material.
use bytemuck::{Pod, Zeroable};

use frottle_frame::{Bounds, Cluster, Frustum, Panel, Part};
use glam::{Mat4, Quat, Vec3};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    ops::Range,
};
pub(super) mod asset;
pub(super) mod contact;
mod optimize;
mod profiles;
pub(super) mod reflections;
#[path = "scene_packet.rs"]
pub(super) mod scene_packet;
use wgpu::util::DeviceExt;

const VERTEX: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 6=> Float32x4];
const INSTANCE: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 7 => Uint32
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
    bevel: [f32; 4],
}

impl Vertex {
    fn new(position: Vec3, normal: Vec3) -> Self {
        Self {
            position: position.to_array(),
            normal: normal.to_array(),
            bevel: [0.; 4],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    rows: [[f32; 4]; 3],
    paint: [f32; 4],
    id: u32,
}

impl Instance {
    // The upper bits spare fully charted receivers a volume query at each
    // vertex and uncharted receivers a dependent texture read per pixel.
    // Keep a third path for partially charted shapes, including thin boards.
    const ID: u32 = 0x3fff_ffff;
    const CHARTS: u32 = 0x4000_0000;
    const VOLUME: u32 = 0x8000_0000;

    fn classify(&mut self, table: &[[u8; 24]]) {
        self.id &= Self::ID;
        if let Some(record) = table.get(self.id as usize) {
            let count = record
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|&&v| v != [0; 4])
                .count();
            self.id |= match count {
                0 => Self::VOLUME,
                6 => Self::CHARTS,
                _ => 0,
            };
        }
    }

    fn new(center: Vec3, size: Vec3, rotation: Quat, paint: [f32; 4], id: u32) -> Self {
        let transform = Mat4::from_scale_rotation_translation(size, rotation, center).transpose();
        Self {
            rows: [
                transform.x_axis.to_array(),
                transform.y_axis.to_array(),
                transform.z_axis.to_array(),
            ],
            paint,
            id,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Shape {
    Block,
    Cylinder,
    Sphere,
    Hex,
    Gable,
    Crown,
    Bough,
    Tuft,
    Outcrop,
    Imported(u16, u16),
    // Keep coverage-tested geometry after solid objects for depth rejection.
    Leaves,
    Needles,
    Palm,
}

#[derive(Clone, Copy)]
pub(super) struct Surface {
    pub center: Vec3,
    pub size: Vec3,
    pub rotation: Quat,
    pub paint: [f32; 4],
    pub cylinder: bool,
    shape: Shape,
}

#[derive(Default)]
pub(super) struct Batch {
    surfaces: Vec<Surface>,
}

impl Batch {
    pub(super) fn add(&mut self, surface: Surface) {
        self.surfaces.push(surface);
    }

    pub(super) fn surfaces(&self) -> impl Iterator<Item = Surface> + '_ {
        self.surfaces.iter().copied()
    }

    pub(super) fn canopies(&self) -> impl Iterator<Item = frottle_flight::Canopy> + '_ {
        self.surfaces().filter_map(|s| {
            let density = match s.shape {
                Shape::Leaves => 0.18,
                Shape::Palm => 0.12,
                Shape::Needles => 0.26,
                Shape::Block
                | Shape::Outcrop
                | Shape::Cylinder
                | Shape::Sphere
                | Shape::Hex
                | Shape::Gable
                | Shape::Crown
                | Shape::Bough
                | Shape::Tuft
                | Shape::Imported(..) => return None,
            };
            frottle_flight::Canopy::new(s.center.into(), s.size.into(), s.rotation.into(), density)
        })
    }

    pub(super) fn block(&mut self, center: Vec3, size: Vec3, paint: [f32; 4]) {
        self.oriented(center, size, Quat::IDENTITY, paint);
    }

    pub(super) fn oriented(&mut self, center: Vec3, size: Vec3, rotation: Quat, paint: [f32; 4]) {
        self.add(Surface {
            center,
            size,
            rotation,
            paint,
            cylinder: false,
            shape: Shape::Block,
        });
    }

    pub(super) fn cylinder(&mut self, center: Vec3, size: Vec3, rotation: Quat, paint: [f32; 4]) {
        self.add(Surface {
            center,
            size,
            rotation,
            paint,
            cylinder: true,
            shape: Shape::Cylinder,
        });
    }

    pub(super) fn hex(&mut self, center: Vec3, size: Vec3, rotation: Quat, paint: [f32; 4]) {
        self.add(Surface {
            center,
            size,
            rotation,
            paint,
            cylinder: true,
            shape: Shape::Hex,
        });
    }

    pub(super) fn gable(&mut self, center: Vec3, size: Vec3, rotation: Quat, paint: [f32; 4]) {
        self.add(Surface {
            center,
            size,
            rotation,
            paint,
            cylinder: false,
            shape: Shape::Gable,
        });
    }

    pub(super) fn crown(&mut self, center: Vec3, size: Vec3, paint: [f32; 4]) {
        let shape = if paint[3] == 22. {
            Shape::Leaves
        } else {
            Shape::Crown
        };
        self.clump(shape, center, size, paint);
    }

    pub(super) fn outcrop(&mut self, center: Vec3, size: Vec3, rotation: Quat, paint: [f32; 4]) {
        self.add(Surface {
            center,
            size,
            rotation,
            paint,
            cylinder: true,
            shape: Shape::Outcrop,
        });
    }

    pub(super) fn palm(&mut self, center: Vec3, size: Vec3, paint: [f32; 4]) {
        self.clump(Shape::Palm, center, size, paint);
    }

    pub(super) fn conifer(&mut self, center: Vec3, size: Vec3, paint: [f32; 4]) {
        self.clump(Shape::Needles, center, size, paint);
    }

    pub(super) fn bough(&mut self, center: Vec3, size: Vec3, rotation: Quat, paint: [f32; 4]) {
        let twist = Quat::from_rotation_z(center.dot(Vec3::new(0.792, -0.371, 0.563)));
        self.add(Surface {
            center,
            size,
            rotation: rotation * twist,
            paint,
            cylinder: true,
            shape: Shape::Bough,
        });
    }

    /// An authored tuft for a gap in masonry or a bank above the heightfield.
    /// Keep a normal centre transform for Studio. The meadow pass anchors
    /// the sprig at the centre of its bottom face.
    pub(super) fn tuft(&mut self, center: Vec3, size: Vec3, rotation: Quat, paint: [f32; 4]) {
        self.add(Surface {
            center,
            size,
            rotation,
            paint,
            cylinder: false,
            shape: Shape::Tuft,
        });
    }

    fn clump(&mut self, shape: Shape, center: Vec3, size: Vec3, paint: [f32; 4]) {
        // Break up silhouettes without requiring one mesh per tree.
        let mut rotation = Quat::from_rotation_z(center.x * 0.671 + center.y * 1.711 + center.z);
        if matches!(shape, Shape::Leaves | Shape::Needles) {
            let bend = if shape == Shape::Leaves { 0.498 } else { 0.087 };
            let lean = bend * (center.y * 0.713 + center.x * 1.879).sin();
            rotation *= Quat::from_rotation_x(lean);
        }
        self.add(Surface {
            center,
            size,
            rotation,
            paint,
            cylinder: true,
            shape,
        });
    }

    pub(super) fn sphere(&mut self, center: Vec3, size: Vec3, paint: [f32; 4]) {
        self.add(Surface {
            center,
            size,
            rotation: Quat::IDENTITY,
            paint,
            cylinder: false,
            shape: Shape::Sphere,
        });
    }
}

mod airframe;
mod forms;
pub(super) mod model;
mod optics;
mod rotor;
pub use model::Model;

impl Surface {
    #[cfg(test)]
    pub(super) fn is_imported(self) -> bool {
        matches!(self.shape, Shape::Imported(..))
    }

    pub(super) fn is_tuft(self) -> bool {
        self.shape == Shape::Tuft
    }

    /// Imported groups can combine the sill, canopy and door into one
    /// material. Check each triangle's expanded bounds on both sides of
    /// an LOD cut before declaring an entire passage obstructed.
    #[cfg(test)]
    pub(super) fn blocks_line(self, start: Vec3, end: Vec3, pad: f32) -> bool {
        let local = |v: Vec3| (self.rotation.conjugate() * (v - self.center)).to_array();
        let (a, b) = (local(start), local(end));
        let crosses = |lo: Vec3, hi: Vec3| {
            Bounds::new((lo - pad).into(), (hi + pad).into())
                .is_none_or(|bounds| bounds.entry(a, b).is_some())
        };
        if !crosses(-self.size * 0.5, self.size * 0.5) {
            return false;
        }
        let Shape::Imported(model, group) = self.shape else {
            return true;
        };
        let Some(part) = asset::part(model, group) else {
            return true;
        };
        let scale = self.size / Vec3::from_array(part.size);
        let center = Vec3::from_array(part.center);
        [&part.near, &part.far].into_iter().any(|mesh| {
            mesh.triangles.iter().any(|triangle| {
                let mut lo = Vec3::splat(f32::INFINITY);
                let mut hi = Vec3::splat(f32::NEG_INFINITY);
                for &index in triangle {
                    let Some(v) = mesh.vertices.get(usize::from(index)) else {
                        return true;
                    };
                    let p = (Vec3::from_array(v.point) - center) * scale;
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
                crosses(lo, hi)
            })
        })
    }

    // Inscribe a rectangle in the middle of solid beams, walls and roofs.
    // Imported models, gables and collision proxies can have open passages.
    fn panel(self) -> Option<Panel> {
        let thin = self.size.min_element();
        if self.shape != Shape::Block || self.paint[3] == PANE || thin < 0.045 {
            return None;
        }
        let [a, b] = if thin == self.size.x {
            [Vec3::Y, Vec3::Z]
        } else if thin == self.size.y {
            [Vec3::X, Vec3::Z]
        } else {
            [Vec3::X, Vec3::Y]
        };
        // More than twice the largest fillet in edge_width, even on a door jamb.
        let half = self.size * 0.5 - Vec3::splat(0.05);
        let (u, v) = (half.dot(a), half.dot(b));
        if u.min(v) < 1. || u * v < 3. {
            return None;
        }
        Panel::new(
            self.center.to_array(),
            (self.rotation * (a * u)).to_array(),
            (self.rotation * (b * v)).to_array(),
        )
    }

    fn part(self, id: u32) -> Part<Instance> {
        let payload = Instance::new(self.center, self.size, self.rotation, self.paint, id);
        let half = Vec3::from_array(
            payload
                .rows
                .map(|[a, b, c, _]| (a.abs() + b.abs() + c.abs()) * 0.5),
        );
        let bounds = Bounds::new(
            (self.center - half).to_array(),
            (self.center + half).to_array(),
        )
        .unwrap_or_else(|| unreachable!("finite authored geometry"));
        let [mut x, mut y, mut z] = self.size.to_array();
        if x > y {
            std::mem::swap(&mut x, &mut y);
        }
        if y > z {
            std::mem::swap(&mut y, &mut z);
        }
        // Two subpixel dimensions can retire together. Keep long,
        // narrow silhouettes by sorting on the middle dimension, not thickness.
        let width = x.max(y);
        let detail_m = match self.shape {
            Shape::Block => (self.size.min_element() * 0.16).min(0.018) * 880.,
            Shape::Cylinder => {
                profiles::detail_range(self.size.x.max(self.size.y), profiles::CYLINDER_SIDES)
            }
            Shape::Outcrop => width * 19.,
            Shape::Palm => width * 7.,
            Shape::Bough => width * 48.,
            Shape::Hex => width * 125.,
            Shape::Sphere => profiles::detail_range(z, profiles::SPHERE_SIDES),
            Shape::Gable | Shape::Tuft => 0.,
            Shape::Imported(..) => (width * 9.5).clamp(19., 64.),
            Shape::Crown => (width * 23.).clamp(12., 100.),
            Shape::Leaves | Shape::Needles => width * profiles::SPRAY_RANGE,
        };
        // Keep rails, guy wires and pilings at their original range. Compact
        // parts can retire when two dimensions cover less than a pixel.
        let range = if z > 7. * width { 1120. } else { 815. };
        Part {
            bounds,
            detail_m,
            limit_m: (width * range).clamp(12., 800.),
            payload,
        }
    }
}

// Ten bits per axis at metre resolution cover the largest flight area. Clamping
// distant editor objects affects sorting efficiency only, never visibility.
fn spatial_key(instance: &Instance) -> u32 {
    fn spread(x: u32) -> u32 {
        let v = (x | (x << 16)) & 0x0300_00ff;
        let v = (v | (v << 8)) & 0x0300_f00f;
        let v = (v | (v << 4)) & 0x030c_30c3;
        (v | (v << 2)) & 0x0924_9249
    }
    let p = Vec3::from_array(instance.rows.map(|[_, _, _, v]| v));
    let [x, y, z] = (p + 512.)
        .clamp(Vec3::ZERO, Vec3::splat(1023.))
        .as_uvec3()
        .to_array();
    spread(x) | (spread(y) << 1) | (spread(z) << 2)
}

// Keep the dominant finishes together. Each uses the same WGSL function
// with a constant material ID, allowing Metal to remove irrelevant scans,
// derivative paths and reflection lobes. Retain one path for all rarer tags.
pub(super) const FINISHES: [(f32, &str); 10] = [
    (6., "cement"),
    (17., "timber"),
    (18., "brick"),
    (19., "oxidised"),
    (20., "paving"),
    (21., "granite"),
    (23., "tiles"),
    (26., "cladding"),
    (15., "glazing"),
    (28., "setts"),
];
pub(super) type Finishes = [wgpu::RenderPipeline; FINISHES.len()];
pub(super) const PANE: f32 = 29.;

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Pass {
    General,
    Surface(usize),
    Foliage,
    Pane,
}

fn family(s: Surface) -> Pass {
    if s.paint[3] == PANE {
        return Pass::Pane;
    }
    if matches!(s.shape, Shape::Leaves | Shape::Needles | Shape::Palm) {
        return Pass::Foliage;
    }
    FINISHES
        .iter()
        .position(|&(tag, _)| tag == s.paint[3])
        .map_or(Pass::General, Pass::Surface)
}

struct Group {
    pass: Pass,
    clusters: Vec<Cluster>,
    parts: Vec<Part<Instance>>,
    levels: [(Range<u32>, i32); 2],
    visible: Cell<[usize; 2]>,
}

impl Group {
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, offset: &mut u32, counts: [usize; 2]) {
        for ((indices, base_vertex), count) in self.levels.iter().zip(counts) {
            if count != 0 {
                let end = *offset
                    + u32::try_from(count)
                        .unwrap_or_else(|_| unreachable!("bounded instance buffer"));
                pass.draw_indexed(indices.clone(), *base_vertex, *offset..end);
                *offset = end;
            }
        }
    }
}

pub(super) struct Geometry {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    all: wgpu::Buffer,
    visible: wgpu::Buffer,
    groups: Vec<Group>,
    panels: Vec<Panel>,
    scratch: RefCell<Box<[Instance]>>,
}

impl Geometry {
    /// Recompute when a Studio bake changes quality even without new meshes.
    /// Only the visible stream needs this hint. Captures use their own light.
    pub(super) fn classify_receivers(&mut self, table: &[[u8; 24]]) {
        for group in &mut self.groups {
            for part in &mut group.parts {
                part.payload.classify(table);
            }
        }
    }

    pub(super) fn load(&self) -> [u64; 3] {
        let (mut draws, mut instances, mut triangles) = (0, 0, 0);
        for group in &self.groups {
            let passes = if group.pass == Pass::Pane { 2 } else { 1 };
            for ((indices, _), n) in group.levels.iter().zip(group.visible.get()) {
                if n != 0 {
                    draws += passes;
                    instances += n as u64;
                    triangles += passes * n as u64 * u64::from((indices.end - indices.start) / 3);
                }
            }
        }
        [draws, instances, triangles]
    }

    pub(super) fn upload(device: &wgpu::Device, batch: Batch) -> Self {
        // A single pass preserves authored IDs for lighting while grouping
        // repeated assets by mesh. Base vertices keep indices local to each
        // profile, independent of how many models a level contains.
        let mut instances = BTreeMap::<_, Vec<_>>::new();
        let panels = if std::env::var_os("TT_OCCLUSION").as_deref() == Some("0".as_ref()) {
            Vec::new()
        } else {
            batch.surfaces().filter_map(Surface::panel).collect()
        };
        for (s, id) in batch.surfaces().zip(0_u32..) {
            if s.is_tuft() {
                continue;
            }
            instances
                .entry((family(s), s.shape))
                .or_default()
                .push(s.part(id));
        }
        let mut profiles = profiles::Profiles::default();
        let mut offsets = BTreeMap::new();
        let groups: Vec<_> = instances
            .into_iter()
            .map(|((pass, shape), mut parts)| {
                let levels = offsets
                    .entry(shape)
                    .or_insert_with(|| {
                        [true, false].map(|near| {
                            let mut local = profiles::Profiles::default();
                            local.profile(shape, near);
                            let base = i32::try_from(profiles.vertices.len())
                                .unwrap_or_else(|_| unreachable!("vertex buffer capacity"));
                            let first = profiles.index_count();
                            profiles.vertices.extend(local.vertices);
                            profiles.indices.extend(local.indices);
                            (first..profiles.index_count(), base)
                        })
                    })
                    .clone();
                parts.sort_unstable_by_key(|item| spatial_key(&item.payload));
                let clusters = Cluster::build(&parts).collect();
                Group {
                    pass,
                    clusters,
                    parts,
                    levels,
                    visible: Cell::new([0; 2]),
                }
            })
            .collect();
        let mut scratch: Box<[_]> = groups
            .iter()
            .flat_map(|group| group.parts.iter().map(|p| p.payload))
            .collect();
        if scratch.is_empty() {
            scratch = Box::new([Instance::zeroed()]);
        }
        let buffer = |contents, usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Precision Lab instances"),
                contents,
                usage,
            })
        };
        let all = buffer(bytemuck::cast_slice(&scratch), wgpu::BufferUsages::VERTEX);
        let visible = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Visible Precision Lab instances"),
            size: all.size(),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            vertices: buffer(
                bytemuck::cast_slice(&profiles.vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                bytemuck::cast_slice(&profiles.indices),
                wgpu::BufferUsages::INDEX,
            ),
            groups,
            panels,
            all,
            visible,
            scratch: RefCell::new(scratch),
        }
    }

    fn bind(&self, pass: &mut wgpu::RenderPass<'_>, instances: &wgpu::Buffer) {
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, instances.slice(..));
    }

    pub(super) fn cover(&self, frustum: &mut Frustum) {
        frustum.cover(&self.panels);
    }

    pub(super) fn draw_visible(
        &self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        frustum: &Frustum,
        foliage: &wgpu::RenderPipeline,
        finishes: Option<&Finishes>,
    ) -> Option<(usize, u32)> {
        let mut scratch = self.scratch.borrow_mut();
        let mut remaining = &mut scratch[..];
        for group in &self.groups {
            let count = frustum
                .collect_clustered(&group.parts, &group.clusters, remaining)
                .unwrap_or_else(|_| unreachable!("one scratch slot per instance"));
            let [near, far] = count;
            remaining = std::mem::take(&mut remaining).split_at_mut(near + far).1;
            group.visible.set(count);
        }
        let free = remaining.len();
        let used = scratch.len() - free;
        if used == 0 {
            return None;
        }
        queue.write_buffer(
            &self.visible,
            0,
            bytemuck::cast_slice(scratch.split_at(used).0),
        );
        self.bind(pass, &self.visible);
        let mut offset = 0;
        let mut active = Pass::General;
        for (index, group) in self.groups.iter().enumerate() {
            let counts = group.visible.get();
            if counts == [0, 0] {
                continue;
            }
            if group.pass != active {
                match group.pass {
                    Pass::General => unreachable!("generic surfaces draw first"),
                    Pass::Surface(i) => {
                        if let Some(p) = finishes.and_then(|list| list.get(i)) {
                            pass.set_pipeline(p);
                        }
                    }
                    Pass::Foliage => pass.set_pipeline(foliage),
                    Pass::Pane => return Some((index, offset)),
                }
                active = group.pass;
            }
            group.draw(pass, &mut offset, counts);
        }
        None
    }

    // The transparent tail shares the same visibility result and upload.
    // A convex cabin needs just two winding orders, even during a roll.
    pub(super) fn draw_panes(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        (first, start): (usize, u32),
        panes: &[wgpu::RenderPipeline; 2],
    ) {
        self.bind(pass, &self.visible);
        for pipeline in panes {
            pass.set_pipeline(pipeline);
            let mut offset = start;
            for group in self.groups.iter().skip(first) {
                group.draw(pass, &mut offset, group.visible.get());
            }
        }
    }

    /// The static shadow bake always sees the full resolution profiles.
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.draw_all(pass, false);
    }

    /// Omnidirectional captures see all static instances with coarse profiles.
    pub(super) fn draw_coarse(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.draw_all(pass, true);
    }

    fn draw_all(&self, pass: &mut wgpu::RenderPass<'_>, coarse: bool) {
        if self.groups.is_empty() {
            return;
        }
        self.bind(pass, &self.all);
        let mut offset = 0;
        for group in &self.groups {
            let counts = if coarse {
                [0, group.parts.len()]
            } else {
                [group.parts.len(), 0]
            };
            group.draw(pass, &mut offset, counts);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::camera::rh::view;

    #[test]
    fn receiver_classification_tracks_rebakes_and_partial_chart_coverage() {
        let mut part = Instance::new(Vec3::ZERO, Vec3::ONE, Quat::IDENTITY, [0.; 4], 13);
        let mut table = [[0; 24]; 14];
        part.classify(&table);
        assert_eq!(part.id, 13 | Instance::VOLUME);
        for descriptor in table[13].as_chunks_mut::<4>().0 {
            descriptor.copy_from_slice(&0x0200_0000_u32.to_le_bytes());
        }
        part.classify(&table);
        assert_eq!(part.id, 13 | Instance::CHARTS);
        table[13][7] = 0;
        part.classify(&table);
        assert_eq!(part.id, 13);
    }

    #[test]
    fn a_long_rail_keeps_its_outline_without_subpixel_rounding() {
        let mut batch = Batch::default();
        batch.cylinder(
            Vec3::ZERO,
            Vec3::new(0.1, 0.1, 10.),
            Quat::IDENTITY,
            [0.; 4],
        );
        batch.sphere(Vec3::ZERO, Vec3::splat(1.), [0.; 4]);
        let [rail, globe] = batch
            .surfaces()
            .map(|s| s.part(0))
            .collect::<Vec<_>>()
            .try_into()
            .ok()
            .unwrap_or_else(|| unreachable!());
        assert!(rail.limit_m > 110.);
        // Project the mid-chord error of the actual far profiles at 1440p.
        // A 10 cm round rail spans about 13 pixels when it switches to an octagon.
        assert!((5.5..6.).contains(&rail.detail_m));
        for (r, distance, sides) in [
            (0.05, rail.detail_m, profiles::CYLINDER_SIDES),
            (0.5, globe.detail_m, profiles::SPHERE_SIDES),
        ] {
            let half_chord = r * (std::f32::consts::PI / f32::from(sides)).sin();
            let error = r - (r * r - half_chord * half_chord).sqrt();
            assert!((0.45..0.5).contains(&(720. * error / distance)));
        }
    }

    #[test]
    fn a_full_height_display_window_cannot_hide_its_contents() {
        let mut batch = Batch::default();
        let size = Vec3::new(0.06, 6., 3.);
        batch.block(Vec3::ZERO, size, [0.12, 0.21, 0.31, PANE]);
        batch.block(Vec3::Z * 4., size, [0.32, 0.41, 0.19, 17.]);
        let [glass, wall] = batch
            .surfaces()
            .collect::<Vec<_>>()
            .try_into()
            .ok()
            .unwrap_or_else(|| unreachable!());
        assert!(family(glass) == Pass::Pane && glass.panel().is_none());
        assert!(family(wall) != Pass::Pane && wall.panel().is_some());
        assert!(family(glass) > Pass::Foliage);
    }

    #[test]
    fn only_opaque_panels_occlude_the_authored_sight_lines() {
        for place in crate::world::Place::ALL {
            let scene = crate::world::blueprint::Scene::at(place);
            let panels: Vec<_> = scene.batch.surfaces().filter_map(Surface::panel).collect();
            let mut parts: Vec<_> = scene
                .batch
                .surfaces()
                .zip(0_u32..)
                .map(|(s, id)| s.part(id))
                .collect();
            parts.sort_unstable_by_key(|item| spatial_key(&item.payload));
            let clusters: Vec<_> = Cluster::build(&parts).collect();
            let mut storage = vec![Instance::zeroed(); parts.len()];
            let mut compacted = storage.clone();
            let mut submitted = 0;
            let mut skipped = 0;
            for &(shot, from, to, fov) in place.shots() {
                let eye = Vec3::from_array(from);
                let direction = (Vec3::from_array(to) - eye).normalize();
                let vp = crate::world::View::projection(fov, 16. / 9.)
                    * view::look_to_mat4(eye, direction, Vec3::Z);
                let mut f = Frustum::new(vp.transpose().to_cols_array_2d(), from);
                let [a, b] = f.collect(&parts, &mut storage).unwrap_or_default();
                let alloc = allocation_counter::measure(|| f.cover(&panels));
                assert_eq!(alloc.count_total, 0);
                let [c, d] = f.collect(&parts, &mut storage).unwrap_or_default();
                assert!(a + b >= c + d && c + d > 0);
                let grouped = f.collect_clustered(&parts, &clusters, &mut compacted);
                assert_eq!(grouped, Ok([c, d]), "{place:?} {shot}");
                assert!(
                    storage
                        .iter()
                        .zip(&compacted)
                        .take(c + d)
                        .all(|(p, q)| p.id == q.id),
                    "{place:?} {shot}"
                );
                submitted += a + b;
                skipped += a + b - c - d;
            }
            eprintln!(
                "{place:?} {} panels, {skipped} of {submitted} hidden",
                panels.len()
            );
            if place == crate::world::Place::Solgapet {
                // Neither the open collector nor the rocks have solid planar faces.
                assert!(panels.is_empty());
                assert_eq!(skipped, 0);
            } else if place != crate::world::Place::Blueprint {
                assert!(skipped > 0);
            }
        }
    }
    #[test]
    fn launch_culls_offscreen_parts_and_compacts_both_levels_without_allocating() {
        let scene = crate::world::blueprint::Scene::new();
        let mut parts: Vec<_> = scene
            .batch
            .surfaces()
            .zip(0_u32..)
            .map(|(s, id)| s.part(id))
            .collect();
        parts.sort_unstable_by_key(|item| spatial_key(&item.payload));
        let clusters: Vec<_> = Cluster::build(&parts).collect();
        let mut storage = vec![Instance::zeroed(); parts.len()];
        let eye = Vec3::new(0., 0., 1.5);
        let vp = crate::world::View::projection(1.35, 16. / 9.)
            * view::look_to_mat4(eye, Vec3::X, Vec3::Z);
        let mut counts = [0; 2];
        let allocations = allocation_counter::measure(|| {
            let f = Frustum::new(vp.transpose().to_cols_array_2d(), eye.to_array());
            counts = f
                .collect_clustered(&parts, &clusters, &mut storage)
                .unwrap_or_default();
        });
        let [near, far] = counts;
        eprintln!(
            "{} profiles, {near} detailed, {far} simplified",
            parts.len()
        );
        assert_eq!(allocations.count_total, 0);
        let mut brute = storage.clone();
        for i in 0..8u16 {
            let turn = Mat4::from_rotation_z(f32::from(i) * std::f32::consts::FRAC_PI_4);
            let f = Frustum::new((vp * turn).transpose().to_cols_array_2d(), eye.to_array());
            let check = f.collect(&parts, &mut brute);
            assert_eq!(f.collect_clustered(&parts, &clusters, &mut storage), check);
            let [a, b] = check.unwrap_or_default();
            assert!(
                storage
                    .iter()
                    .zip(&brute)
                    .take(a + b)
                    .all(|(p, q)| p.id == q.id)
            );
        }
        assert!(near > 0 && far > 0 && near + far < parts.len());
    }
}
