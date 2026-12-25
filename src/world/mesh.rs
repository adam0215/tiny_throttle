//! Shared unit meshes. Every instance stores three affine rows and a material.
use super::foliage::{Habit, Spread};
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
mod distance;
mod optimize;
mod profiles;
pub(super) mod reflections;
#[path = "scene_packet.rs"]
pub(super) mod scene_packet;
#[cfg(feature = "native")]
mod subject;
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

    fn exposure(&self, level: f32) -> Exposure {
        // The Z row gives a conservative interval even for rotated masts.
        // Leave headroom around the 0.8 m film and 3.9 m caustic limits.
        let [a, b, c, z] = self.rows[2];
        let half = (a.abs() + b.abs() + c.abs()) * 0.5;
        if z - half > level + 4. || z + half < level - 0.9 {
            Dry
        } else if z - half > level + 0.9 && matches!(self.paint[3], 17. | 26.) {
            // Weatherboards above the tide still catch light off the water.
            Caustics
        } else {
            Shore
        }
    }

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
    Reed { head: bool },
    Imported(u16, u16),
    // Keep coverage-tested geometry after solid objects for depth rejection.
    Leaves(Habit),
    Needles,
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
                Shape::Leaves(_) => 0.18,
                Shape::Needles => 0.26,
                Shape::Block
                | Shape::Cylinder
                | Shape::Sphere
                | Shape::Hex
                | Shape::Gable
                | Shape::Crown
                | Shape::Bough
                | Shape::Tuft
                | Shape::Reed { .. }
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
            Shape::Leaves(Habit::Broadleaf)
        } else {
            Shape::Crown
        };
        self.clump(shape, center, size, paint);
    }

    pub(super) fn foliage(&mut self, habit: Habit, center: Vec3, size: Vec3, paint: [f32; 4]) {
        self.clump(Shape::Leaves(habit), center, size, paint);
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

    pub(super) fn reed(&mut self, root: Vec3, axis: Vec3, paint: [f32; 4], head: bool) {
        self.add(Surface {
            center: root + axis * 0.5,
            size: Vec3::new(0.623, 0.511, axis.length()),
            rotation: Quat::from_rotation_arc(Vec3::Z, axis.normalize()),
            paint,
            cylinder: false,
            shape: Shape::Reed { head },
        });
    }

    fn clump(&mut self, shape: Shape, center: Vec3, size: Vec3, paint: [f32; 4]) {
        // Break up silhouettes without requiring one mesh per tree.
        let mut rotation = Quat::from_rotation_z(center.x * 0.671 + center.y * 1.711 + center.z);
        if matches!(shape, Shape::Leaves(_) | Shape::Needles) {
            let bend = if matches!(shape, Shape::Leaves(_)) {
                0.498
            } else {
                0.087
            };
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
        self.ellipsoid(center, size, Quat::IDENTITY, paint);
    }

    pub(super) fn ellipsoid(&mut self, center: Vec3, size: Vec3, rotation: Quat, paint: [f32; 4]) {
        self.add(Surface {
            center,
            size,
            rotation,
            paint,
            cylinder: false,
            shape: Shape::Sphere,
        });
    }
}

mod airframe;
mod airframe_volume;
mod forms;
pub(super) mod model;
mod optics;
#[path = "workshop/props.rs"]
pub(super) mod props;
mod rotor;
mod silhouette;
mod whoop;
pub use model::Model;

impl Surface {
    pub(super) fn imported(self) -> Option<(u16, u16)> {
        let Shape::Imported(model, group) = self.shape else {
            return None;
        };
        Some((model, group))
    }

    pub(super) fn is_tuft(self) -> bool {
        matches!(self.shape, Shape::Tuft | Shape::Reed { .. })
    }

    pub(super) fn reed_head(self) -> Option<bool> {
        let Shape::Reed { head } = self.shape else {
            return None;
        };
        Some(head)
    }

    fn is_foliage(self) -> bool {
        matches!(self.shape, Shape::Leaves(_) | Shape::Needles)
    }

    fn deck(self, place: super::Place) -> bool {
        if self.shape != Shape::Block || self.rotation != Quat::IDENTITY {
            return false;
        }
        let top = self.center.z + self.size.z * 0.5;
        let level = |z: f32| (top - z).abs() < 0.001;
        match (place, self.paint[3]) {
            (super::Place::Koket, 17.) => self.size.x >= 9. && self.size.y > 5. && level(0.),
            (super::Place::Skaret, 17.) => {
                // Only the main promenade fits the six strips in lighting.wgsl.
                // Leave a bilinear filtering margin on both sides of each row.
                let [_, y, z, width] = place.receiver();
                let edge = (self.center.y - y).abs() + self.size.y * 0.5;
                self.size.x >= width && edge < width / 12. - 0.1 && level(z)
            }
            (_, 6. | 20.) => {
                self.size.x.min(self.size.y) > 5.
                    && place.water().and_then(|w| w.wet_deck).is_some_and(level)
            }
            _ => false,
        }
    }

    pub(super) fn is_broadleaf(self) -> bool {
        matches!(self.shape, Shape::Leaves(_))
    }

    /// One attachment per boat, in the same frame and scale as the mast's
    /// collision cylinder. Only the light cloth moves with the wind.
    pub(super) fn masthead(self) -> Option<Vec3> {
        let Shape::Imported(model, 0) = self.shape else {
            return None;
        };
        if usize::from(model) != asset::SEGLARE_ID {
            return None;
        }
        let hull = asset::part(model, 0)?;
        let mast = asset::SEGLARE
            .pack
            .proxies
            .iter()
            .filter(|p| p.round && p.axes[2][2] > 0.99)
            .max_by(|a, b| a.size[2].total_cmp(&b.size[2]))?;
        let tip = Vec3::from_array(mast.center) + Vec3::Z * (mast.size[2] * 0.5 - 0.17);
        let scale = self.size / Vec3::from_array(hull.size);
        Some(self.center + self.rotation * (scale * (tip - Vec3::from_array(hull.center))))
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
        let third = asset::CATALOG
            .get(usize::from(model))
            .and_then(|entry| entry.distance.get(usize::from(group)))
            .and_then(Option::as_ref);
        [&part.near, &part.far]
            .into_iter()
            .chain(third)
            .any(|mesh| {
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
            Shape::Block => {
                // Match edge_width in blueprint.wgsl. A steel rail has a 4 mm
                // rolled lip even when its body is as wide as a concrete beam.
                // At the switch the largest change in silhouette (the diagonal
                // of a rounded corner) is (sqrt(3) - 1) * 720 / 880 < 0.60 px.
                let thickness = x.min(y);
                let radius = match self.paint[3] {
                    3. | 5. | 10. => (thickness * 0.16).min(0.004),
                    7. | 16. => (thickness * 0.30).min(0.022),
                    6. => (thickness * 0.16).min(0.022),
                    _ => (thickness * 0.16).min(0.012),
                };
                radius * 880.
            }
            Shape::Cylinder => {
                profiles::detail_range(self.size.x.max(self.size.y), profiles::CYLINDER_SIDES)
            }
            Shape::Bough => width * 48.,
            Shape::Hex => width * 125.,
            Shape::Sphere => profiles::detail_range(z, profiles::SPHERE_SIDES),
            Shape::Gable | Shape::Tuft | Shape::Reed { .. } => 0.,
            Shape::Imported(model, group) => asset::detail_range(model, group, self.size, width),
            Shape::Crown => (width * 23.).clamp(12., 100.),
            Shape::Leaves(_) | Shape::Needles => width * profiles::SPRAY_RANGE,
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

// Specialise common finishes by tag and exposure. Dry faces never need the
// wave train or the reflected caustic. The top of a level apron has a known
// normal and can use the resolved floor shadow regardless of its foundation.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Exposure {
    Dry,
    Caustics,
    Shore,
    Deck,
}

use Exposure::{Caustics, Deck, Dry, Shore};

const FINISHES: [(f32, Exposure, &str); 26] = [
    (6., Dry, "cement"),
    (17., Dry, "timber"),
    (18., Dry, "brick"),
    (19., Dry, "oxidised"),
    (20., Dry, "paving"),
    (21., Dry, "granite"),
    (23., Dry, "tiles"),
    (26., Dry, "cladding"),
    (15., Dry, "glazing"),
    (28., Dry, "setts"),
    (3., Dry, "bare_steel"),
    (4., Dry, "enamel"),
    (10., Dry, "zinc"),
    (7., Dry, "rubber"),
    (17., Caustics, "beam"),
    (26., Caustics, "weatherboard"),
    (6., Shore, "quay"),
    (17., Shore, "pier"),
    (19., Shore, "ironwork"),
    (20., Shore, "apron"),
    (21., Shore, "shore_granite"),
    (26., Shore, "boathouse"),
    (28., Shore, "landing"),
    (6., Deck, "level_cement"),
    (20., Deck, "level_paving"),
    (17., Deck, "level_timber"),
];

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Faces {
    All,
    Top,
    Sides,
    Card,
    Sprigs(Spread),
}

pub(super) type Finishes = [wgpu::RenderPipeline; FINISHES.len()];
pub(super) const PANE: f32 = 29.;

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Pass {
    General,
    Surface(usize),
    Foliage,
    Sprigs,
    Pane,
}

enum StaticView {
    Probe,
    Coarse,
    Sun,
}

fn family(s: Surface, exposure: Exposure) -> Pass {
    if s.paint[3] == PANE {
        return Pass::Pane;
    }
    if s.is_foliage() {
        return Pass::Foliage;
    }
    FINISHES
        .iter()
        .position(|&(tag, layer, _)| tag == s.paint[3] && layer == exposure)
        .map_or(Pass::General, Pass::Surface)
}

struct Group {
    pass: Pass,
    clusters: Vec<Cluster>,
    parts: Vec<Part<Instance>>,
    levels: [(Range<u32>, i32); 3],
    canopy_shadow: Option<Range<u32>>,
    factor: f32,
    card: bool,
    visible: Cell<[usize; 3]>,
}

impl Group {
    fn camera_only(&self) -> bool {
        self.card || self.pass == Pass::Sprigs
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, offset: &mut u32, counts: [usize; 3]) {
        for ((indices, base_vertex), count) in self.levels.iter().zip(counts) {
            if count != 0 {
                let end = *offset
                    + u32::try_from(count)
                        .unwrap_or_else(|_| unreachable!("bounded instance buffer"));
                if !indices.is_empty() {
                    pass.draw_indexed(indices.clone(), *base_vertex, *offset..end);
                }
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
    reflected_limits: BTreeMap<u32, (Bounds, f32)>,
    scratch: RefCell<Box<[Instance]>>,
}

impl Geometry {
    /// Flight knows all batches up front. Studio can replace the whole scene
    /// without rebuilding the shader, so it needs every exposure from launch.
    pub(super) fn finishes(
        &self,
        general: &wgpu::RenderPipeline,
        live: bool,
        make: impl Fn(&'static str, &'static str) -> wgpu::RenderPipeline,
    ) -> Finishes {
        std::array::from_fn(|i| {
            if (live || self.groups.iter().any(|g| g.pass == Pass::Surface(i)))
                && let Some(&(_, exposure, name)) = FINISHES.get(i)
            {
                let vertex = if exposure == Deck {
                    "level_mesh"
                } else {
                    "lit_mesh"
                };
                make(vertex, name)
            } else {
                general.clone()
            }
        })
    }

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
                if n != 0 && !indices.is_empty() {
                    draws += passes;
                    instances += n as u64;
                    triangles += passes * n as u64 * u64::from((indices.end - indices.start) / 3);
                }
            }
        }
        [draws, instances, triangles]
    }

    pub(super) fn upload(device: &wgpu::Device, batch: Batch, place: Option<super::Place>) -> Self {
        let water = place.and_then(super::Place::water);
        // A single pass preserves authored IDs for lighting while grouping
        // repeated assets by mesh. Base vertices keep indices local to each
        // profile, independent of how many models a level contains.
        let mut instances = BTreeMap::<_, Vec<_>>::new();
        let panels = if std::env::var_os("TT_OCCLUSION").as_deref() == Some("0".as_ref()) {
            Vec::new()
        } else {
            batch.surfaces().filter_map(Surface::panel).collect()
        };
        // The short sight lines in Köket saved under 0.4% of triangles
        // while adding two or three draws in both reference views.
        let regional = place
            .is_some_and(|p| !matches!(p, super::Place::Blueprint | super::Place::Koket))
            && std::env::var_os("TT_DISTANCE").as_deref() != Some("0".as_ref());
        let mut building = None;
        let mut reflected_limits = BTreeMap::new();
        for (s, id) in batch.surfaces().zip(0_u32..) {
            if s.is_tuft() {
                continue;
            }
            let mut part = s.part(id);
            if regional && let Shape::Imported(model, group) = s.shape {
                if group == 0 {
                    building = None;
                    if let Some((count, card)) = batch
                        .surfaces
                        .get(id as usize..)
                        .and_then(distance::building)
                    {
                        building = Some((id as usize + count, card.bounds, card.detail_m));
                        instances
                            .entry((Pass::Foliage, Shape::Imported(model, 0), Faces::Card))
                            .or_default()
                            .push(card);
                    }
                }
                // A shared bound makes all swatches and their card change as
                // one even if the nearest wall is much closer than the roof.
                if let Some((end, bounds, cut)) = building
                    && (id as usize) < end
                {
                    reflected_limits.insert(id, (part.bounds, part.limit_m));
                    part.bounds = bounds;
                    part.limit_m = cut;
                }
            }
            let layer = water.map_or(Dry, |w| part.payload.exposure(w.level));
            // Both pieces retain the original ID, chart, bounds and LOD.
            // Their disjoint index lists also work in captures and shadows.
            let faces = if place.is_some_and(|site| s.deck(site)) {
                instances
                    .entry((family(s, Deck), s.shape, Faces::Top))
                    .or_default()
                    .push(s.part(id));
                Faces::Sides
            } else {
                Faces::All
            };
            // Species diverge only at leaf range. The silhouette, probe,
            // flight contacts and shadow all keep the authored crown.
            let mut shape = s.shape;
            if s.is_foliage() {
                let width = part.detail_m / profiles::SPRAY_RANGE;
                let spread = Spread::for_span(width);
                let [detail_m, limit_m] = Spread::ranges(width);
                // Project the enclosing ellipsoid, then allow for sway.
                // Rotating a box around a tall tree pulls the topmost
                // branches into leaf detail several metres too early.
                let half = Vec3::from_array(
                    part.payload
                        .rows
                        .map(|[x, y, z, _]| Vec3::new(x, y, z).length() * spread.radius() + 0.067),
                );
                let bounds =
                    Bounds::new((s.center - half).to_array(), (s.center + half).to_array())
                        .unwrap_or_else(|| unreachable!("finite foliage"));
                instances
                    .entry((Pass::Sprigs, shape, Faces::Sprigs(spread)))
                    .or_default()
                    .push(Part {
                        bounds,
                        detail_m,
                        limit_m,
                        payload: part.payload,
                    });
                if s.is_broadleaf() {
                    shape = Shape::Leaves(Habit::Broadleaf);
                }
            }
            instances
                .entry((family(s, layer), shape, faces))
                .or_default()
                .push(part);
        }
        let mut profiles = profiles::Profiles::default();
        let mut offsets = BTreeMap::new();
        let groups: Vec<_> = instances
            .into_iter()
            .map(|((pass, shape, faces), mut parts)| {
                let (levels, mut factor) = offsets
                    .entry((shape, faces))
                    .or_insert_with(|| {
                        let mut store = |local: profiles::Profiles| {
                            let base = i32::try_from(profiles.vertices.len())
                                .unwrap_or_else(|_| unreachable!("vertex buffer capacity"));
                            let first = profiles.index_count();
                            profiles.vertices.extend(local.vertices);
                            profiles.indices.extend(local.indices);
                            (first..profiles.index_count(), base)
                        };
                        if faces == Faces::Card {
                            let mut local = profiles::Profiles::default();
                            local.card(450.);
                            return ([(0..0, 0), store(local), (0..0, 0)], 0.);
                        }
                        if let Faces::Sprigs(spread) = faces {
                            let habit = if let Shape::Leaves(habit) = shape {
                                habit
                            } else {
                                Habit::Spruce
                            };
                            let mut local = profiles::Profiles::default();
                            let [shared, sprays] = local.sprigs(habit, spread);
                            let (full, base) = store(local);
                            let prefix = full.start..(full.start + shared);
                            let outer = full.start..(full.start + sprays);
                            return (
                                [(full, base), (prefix, base), (outer, base)],
                                Spread::SUBSET,
                            );
                        }
                        let [near, mid] = [true, false].map(|near| {
                            let mut local = profiles::Profiles::default();
                            local.profile(shape, near);
                            if faces != Faces::All {
                                local.select_deck(faces == Faces::Top);
                            }
                            store(local)
                        });
                        let mut local = profiles::Profiles::default();
                        let factor = if regional {
                            distance::third(shape, &mut local)
                        } else {
                            0.
                        };
                        let far = if factor > 0. {
                            store(local)
                        } else {
                            mid.clone()
                        };
                        ([near, mid, far], factor)
                    })
                    .clone();
                if let Shape::Imported(model, group) = shape
                    && factor > 0.
                    && let Some(part) = asset::part(model, group)
                    && let Some(model) = asset::CATALOG.get(usize::from(model))
                {
                    // A reduced cell spans at most 1.25 px across the full
                    // object, even for the longest uncapped crane sections.
                    let edge = Vec3::from_array(model.pack.size).max_element();
                    for entry in &parts {
                        let [x, y, z] = entry.payload.rows.map(glam::Vec4::from_array);
                        let m = glam::Mat3::from_cols(x.truncate(), y.truncate(), z.truncate())
                            .transpose();
                        let size =
                            Vec3::new(m.x_axis.length(), m.y_axis.length(), m.z_axis.length());
                        let scale = (size / Vec3::from_array(part.size)).max_element();
                        factor = factor.max(36. * edge * scale / entry.detail_m);
                    }
                }
                // Never split transparent winding passes or create a third
                // draw for a handful of bolts in a repeated material. The
                // decision must stay independent of the current frustum.
                if pass == Pass::Pane
                    || (parts.len() > 1
                        && matches!(shape, Shape::Imported(..))
                        && levels[1].0.len().saturating_sub(levels[2].0.len()) < 3 * 256)
                {
                    factor = 0.;
                }
                parts.sort_unstable_by_key(|item| spatial_key(&item.payload));
                let clusters = Cluster::build(&parts).collect();
                let canopy_shadow = (pass == Pass::Foliage && faces == Faces::All)
                    .then(|| profiles.canopy_shadow(&levels[0]));
                Group {
                    pass,
                    clusters,
                    parts,
                    levels,
                    canopy_shadow,
                    factor,
                    card: faces == Faces::Card,
                    visible: Cell::new([0; 3]),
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
            reflected_limits,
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

    pub(super) fn draw_opaque(
        &self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        frustum: &Frustum,
        finishes: Option<&Finishes>,
    ) -> Option<(usize, u32)> {
        let mut scratch = self.scratch.borrow_mut();
        let mut remaining = &mut scratch[..];
        for group in &self.groups {
            let mut count = frustum
                .collect_three(&group.parts, &group.clusters, remaining, group.factor)
                .unwrap_or_else(|_| unreachable!("one scratch slot per instance"));
            if group.card {
                let [near, cards, _] = count;
                remaining.copy_within(near..near + cards, 0);
                count = [0, cards, 0];
            }
            remaining = std::mem::take(&mut remaining)
                .split_at_mut(count.iter().sum())
                .1;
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
            if counts == [0, 0, 0] {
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
                    Pass::Foliage | Pass::Sprigs | Pass::Pane => return Some((index, offset)),
                }
                active = group.pass;
            }
            group.draw(pass, &mut offset, counts);
        }
        None
    }

    // The opaque prefix and both tails share one visibility result and
    // upload. The ground and water can bind their own meshes in between.
    pub(super) fn draw_foliage(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        (first, mut offset): (usize, u32),
        foliage: &wgpu::RenderPipeline,
        sprigs: &wgpu::RenderPipeline,
    ) -> Option<(usize, u32)> {
        let mut active = None;
        for (index, group) in self.groups.iter().enumerate().skip(first) {
            let counts = group.visible.get();
            if counts == [0, 0, 0] {
                continue;
            }
            if active != Some(group.pass) {
                let pipeline = match group.pass {
                    Pass::Foliage => foliage,
                    Pass::Sprigs => sprigs,
                    Pass::Pane => return Some((index, offset)),
                    Pass::General | Pass::Surface(_) => unreachable!("opaque prefix already drawn"),
                };
                if active.is_none() {
                    self.bind(pass, &self.visible);
                }
                pass.set_pipeline(pipeline);
                active = Some(group.pass);
            }
            group.draw(pass, &mut offset, counts);
        }
        None
    }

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

    /// Full resolution static reflection probe.
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.draw_all(pass, StaticView::Probe);
    }

    /// Omnidirectional captures see all static instances with coarse profiles.
    pub(super) fn draw_coarse(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.draw_all(pass, StaticView::Coarse);
    }

    pub(super) fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.draw_all(pass, StaticView::Sun);
    }

    fn draw_all(&self, pass: &mut wgpu::RenderPass<'_>, view: StaticView) {
        if self.groups.is_empty() {
            return;
        }
        self.bind(pass, &self.all);
        let mut offset = 0;
        for group in &self.groups {
            let [(near, base), (mid, reduced), _] = &group.levels;
            let (indices, base) = match view {
                StaticView::Probe => (near, base),
                StaticView::Coarse => (mid, reduced),
                StaticView::Sun => (group.canopy_shadow.as_ref().unwrap_or(near), base),
            };
            let end = offset + u32::try_from(group.parts.len()).unwrap_or_else(|_| unreachable!());
            if !group.camera_only() && !indices.is_empty() {
                pass.draw_indexed(indices.clone(), *base, offset..end);
            }
            offset = end;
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
    fn a_level_deck_keeps_every_triangle_once_in_both_profiles() {
        use crate::world::Place;
        let mut batch = Batch::default();
        let height = 7.;
        let size = Vec3::new(352., 14., height);
        let road = [0.29, 0.30, 0.31, 20.];
        let center = Vec3::Z * (height * 0.5);
        batch.block(center, size, road);
        batch.oriented(center, size, Quat::from_rotation_x(0.01), road);
        let mut slabs = batch.surfaces();
        assert!(slabs.next().is_some_and(|s| s.deck(Place::Varvet)));
        assert!(slabs.next().is_some_and(|s| !s.deck(Place::Varvet)));

        let kitchen = crate::world::blueprint::Scene::at(Place::Koket);
        let mut parquet = kitchen.batch.surfaces().filter(|s| s.deck(Place::Koket));
        assert!(parquet.next().is_some_and(|s| s.paint[3] == 17.));
        assert_eq!(parquet.count(), 0);

        let village = crate::world::blueprint::Scene::at(Place::Skaret);
        let mut walk = village.batch.surfaces().filter(|s| s.deck(Place::Skaret));
        assert!(walk.next().is_some_and(|s| s.size.x == 172.));
        assert_eq!(walk.count(), 0);

        for near in [true, false] {
            let mut profiles = profiles::Profiles::default();
            profiles.profile(Shape::Block, near);
            let mut all = profiles.indices.as_chunks::<3>().0.to_vec();
            profiles.select_deck(true);
            assert_eq!(profiles.indices.len(), 6);
            let mut partition = profiles.indices.as_chunks::<3>().0.to_vec();
            let mut sides = profiles::Profiles::default();
            sides.profile(Shape::Block, near);
            sides.select_deck(false);
            partition.extend_from_slice(sides.indices.as_chunks::<3>().0);
            partition.sort_unstable();
            all.sort_unstable();
            assert_eq!(partition, all);
        }
    }

    #[test]
    fn sloping_boards_keep_their_wet_end_at_either_water_level() {
        for level in [0., 10.] {
            let at = Vec3::Z * (level + 5.);
            let size = Vec3::new(8., 0.6, 0.12);
            let wood = [0.4, 0.3, 0.2, 17.];
            let flat = Instance::new(at, size, Quat::IDENTITY, wood, 0);
            let low = at - Vec3::Z * 2.;
            let wall = Instance::new(low, size, Quat::IDENTITY, wood, 0);
            let ramp = Instance::new(low, size, Quat::from_rotation_y(0.7), wood, 0);
            assert_eq!(flat.exposure(level), Dry);
            assert_eq!(wall.exposure(level), Caustics);
            assert_eq!(ramp.exposure(level), Shore);
        }
    }

    #[test]
    fn distant_blocks_use_the_radius_of_their_actual_finish() {
        let mut batch = Batch::default();
        for tag in [3., 4., 6., 7.] {
            batch.block(Vec3::ZERO, Vec3::new(0.1, 4., 0.4), [0., 0., 0., tag]);
        }
        for (part, radius) in batch.surfaces().zip([0.004, 0.012, 0.016, 0.022]) {
            let distance = part.part(0).detail_m;
            let change = (3_f32.sqrt() - 1.) * radius * 720. / distance;
            assert!((0.59..0.60).contains(&change));
        }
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
        assert!(family(glass, Dry) == Pass::Pane && glass.panel().is_none());
        assert!(family(wall, Dry) != Pass::Pane && wall.panel().is_some());
        assert!(family(glass, Dry) > Pass::Foliage);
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
                // The in-place three-way partition may reorder opaque draws,
                // but must neither lose visible IDs nor admit hidden ones.
                let mut bands = Ok([0; 3]);
                let alloc = allocation_counter::measure(|| {
                    bands = f.collect_three(&parts, &clusters, &mut compacted, 2.);
                });
                assert_eq!(alloc.count_total, 0);
                let [close, mid, far] = bands.unwrap_or_else(|_| unreachable!());
                assert_eq!((close, mid + far), (c, d));
                let near_ids = |p: &Instance| p.id;
                assert!(
                    storage
                        .iter()
                        .take(c)
                        .map(near_ids)
                        .eq(compacted.iter().take(c).map(near_ids))
                );
                let ordered = |items: &[Instance]| {
                    let mut keys: Vec<_> = items.iter().skip(c).take(d).map(near_ids).collect();
                    keys.sort_unstable();
                    keys
                };
                assert_eq!(ordered(&storage), ordered(&compacted), "{place:?} {shot}");
                submitted += a + b;
                skipped += a + b - c - d;
            }
            eprintln!(
                "{place:?} {} panels, {skipped} of {submitted} hidden",
                panels.len()
            );
            if place != crate::world::Place::Blueprint {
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
