//! Shared unit meshes. Every instance stores three affine rows and a material.
use super::{
    foliage::{Habit, Spread},
    passes,
};
use bytemuck::{Pod, Zeroable};

use frottle_frame::{Bounds, Cluster, Frustum, Panel, Part};
use glam::{Mat4, Quat, Vec3};
use std::{cell::RefCell, collections::BTreeMap, ops::Range, sync::Arc};
pub(super) mod asset;
pub(super) mod contact;
mod distance;
pub(super) mod mooring;
mod optimize;
mod profiles;
pub(super) mod reflections;
#[path = "scene_packet.rs"]
pub(super) mod scene_packet;
#[cfg(feature = "native")]
mod subject;
pub(super) mod traffic;
pub(super) mod weather;
use wgpu::util::DeviceExt;

const VERTEX: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 6=> Float32x4];
const INSTANCE: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Unorm16x4, 7 => Uint32, 8 => Uint32
];

const INDEX: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![2 => Uint32];

pub(super) fn layouts(indexed: bool) -> [Option<wgpu::VertexBufferLayout<'static>>; 2] {
    [
        Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERTEX,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: if indexed {
                size_of::<u32>()
            } else {
                size_of::<Instance>()
            } as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: if indexed { &INDEX } else { &INSTANCE },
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
    // A finish and its weathering data fit in one 64-byte instance.
    // The alpha word is an integer finish or a distant card index.
    // Contacts and scene packets keep their original floating-point inputs.
    paint: [u16; 4],
    id: u32,
    stock: u32,
}

impl Instance {
    // The upper bits spare fully charted receivers a volume query at each
    // vertex and uncharted receivers a dependent texture read per pixel.
    // Keep a third path for partially charted shapes, including thin boards.
    // 24 bits for the light chart, five for a shared mooring, one for
    // a line fixed at its far end. The upper two remain exposure flags.
    const ID: u32 = 0x00ff_ffff;
    const CHARTS: u32 = 0x4000_0000;
    const VOLUME: u32 = 0x8000_0000;

    fn exposure(&self, level: f32) -> Exposure {
        // The Z row gives a conservative interval even for rotated masts.
        // Leave headroom around the 0.8 m film and 3.9 m caustic limits.
        let [a, b, c, z] = self.rows[2];
        let half = (a.abs() + b.abs() + c.abs()) * 0.5;
        if z - half > level + 4. || z + half < level - 0.9 {
            Dry
        } else if z - half > level + 0.9 && matches!(self.paint[3], 17 | 26) {
            // Weatherboards above the tide still catch light off the water.
            Caustics
        } else {
            Shore
        }
    }

    fn classify(&mut self, table: &[[u8; 24]]) {
        self.id &= !(Self::CHARTS | Self::VOLUME);
        if let Some(record) = table.get((self.id & Self::ID) as usize) {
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
            paint: (glam::Vec4::new(paint[0], paint[1], paint[2], paint[3] / 65535.)
                .clamp(glam::Vec4::ZERO, glam::Vec4::ONE)
                * 65535.)
                .round()
                .as_u16vec4()
                .to_array(),
            id,
            stock: 0,
        }
    }
}

mod surface;
use surface::Shape;
pub(super) use surface::{Batch, Stone, Surface};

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

const FINISHES: [(f32, Exposure, &str); 31] = [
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
    (0., Shore, "buoy_skin"),
    (3., Shore, "wet_steel"),
    (4., Shore, "wet_enamel"),
    (7., Shore, "fender"),
    (10., Shore, "wet_zinc"),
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
    parts: Vec<Part<u32>>,
    levels: [(Range<u32>, i32); 3],
    canopy_shadow: Option<Range<u32>>,
    factor: f32,
    card: bool,
}

impl Group {
    fn layer(&self) -> u32 {
        match self.pass {
            Pass::General | Pass::Surface(_) => passes::OPAQUE,
            Pass::Foliage | Pass::Sprigs => passes::FOLIAGE,
            Pass::Pane => passes::TRANSLUCENT,
        }
    }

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

/// The camera uploads one word per visible instance. Shadow and reflection
/// passes still fetch the static stream directly in their own draw order.
pub(super) fn transform_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Scene transforms"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(size_of::<Instance>() as u64),
            },
            count: None,
        }],
    })
}

#[derive(Default)]
struct Visibility {
    camera: Option<(Frustum, u32)>,
    counts: Box<[[usize; 3]]>,
    ids: Box<[u32]>,
}

impl Visibility {
    fn new(groups: usize, instances: usize) -> Self {
        Self {
            camera: None,
            counts: vec![[0; 3]; groups].into_boxed_slice(),
            ids: vec![0; instances].into_boxed_slice(),
        }
    }

    fn load(&self, groups: &[Group]) -> [u64; 3] {
        let (mut draws, mut instances, mut triangles) = (0, 0, 0);
        for (group, &counts) in groups.iter().zip(&self.counts) {
            let passes = if group.pass == Pass::Pane { 2 } else { 1 };
            for ((indices, _), n) in group.levels.iter().zip(counts) {
                if n != 0 && !indices.is_empty() {
                    draws += passes;
                    instances += n as u64;
                    triangles += passes * n as u64 * u64::from((indices.end - indices.start) / 3);
                }
            }
        }
        [draws, instances, triangles]
    }

    fn collect(
        &mut self,
        groups: &[Group],
        mut frustum: Frustum,
        full_detail: bool,
        layers: u32,
    ) -> &[u32] {
        self.camera = Some((frustum, layers));
        let mut remaining = &mut self.ids[..];
        for (group, counts) in groups.iter().zip(&mut self.counts) {
            if layers & group.layer() == 0 {
                *counts = [0; 3];
                continue;
            }
            // Shoots have their own projected-size fade even at full detail.
            frustum.set_full_detail(full_detail && group.pass != Pass::Sprigs);
            *counts = frustum
                .collect_three(&group.parts, &group.clusters, remaining, group.factor)
                .unwrap_or_else(|_| unreachable!("one scratch slot per instance"));
            if group.card {
                let [near, cards, _] = *counts;
                remaining.copy_within(near..near + cards, 0);
                *counts = [0, cards, 0];
            }
            remaining = remaining.split_at_mut(counts.iter().sum()).1;
        }
        let free = remaining.len();
        self.ids.split_at(self.ids.len() - free).0
    }
}

/// Keep device objects on the host. A job only borrows immutable scene
/// data through the two shared slices and owns the camera's scratch.
pub(super) struct Selection {
    groups: Arc<[Group]>,
    panels: Arc<[Panel]>,
    scratch: Visibility,
    upload: usize,
}

impl Selection {
    pub(super) fn len(&self) -> usize {
        self.scratch.ids.len()
    }

    pub(super) fn collect(&mut self, camera: &mut Frustum, full_detail: bool, mask: u32) {
        camera.cover(&self.panels);
        let layers = mask & passes::GEOMETRY;
        // Wind, rotor and wave motion live in uniforms. An unchanged
        // camera can reuse the previous upload and its draw counts.
        if self.scratch.camera != Some((*camera, layers)) {
            self.upload = self
                .scratch
                .collect(&self.groups, *camera, full_detail, layers)
                .len();
        }
    }
}

pub(super) struct Geometry {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    all: wgpu::Buffer,
    transforms: Vec<Instance>,
    binding: wgpu::BindGroup,
    visible: wgpu::Buffer,
    groups: Arc<[Group]>,
    panels: Arc<[Panel]>,
    reflected_limits: BTreeMap<u32, (Bounds, f32)>,
    scratch: RefCell<Visibility>,
}

impl Geometry {
    /// Flight knows all batches up front. Studio can replace the whole scene
    /// without rebuilding the shader, so it needs every exposure from launch.
    pub(super) fn finishes(
        &self,
        general: &wgpu::RenderPipeline,
        live: bool,
        make: impl Fn(&'static str, &'static str) -> wgpu::RenderPipeline + Sync,
    ) -> Finishes {
        use rayon::prelude::*;

        let groups = &self.groups;
        let mut passes = FINISHES.map(|_| general.clone());
        let compile = |(i, slot): (usize, &mut wgpu::RenderPipeline)| {
            if (live || groups.iter().any(|g| g.pass == Pass::Surface(i)))
                && let Some(&(_, exposure, name)) = FINISHES.get(i)
            {
                let vertex = if exposure == Deck {
                    "level_mesh"
                } else {
                    "lit_mesh"
                };
                *slot = make(vertex, name);
            }
        };
        // Studio captures shader errors on the reloading thread. Flight can
        // compile independent pipelines concurrently in their final slots.
        if live {
            passes.iter_mut().enumerate().for_each(compile);
        } else {
            passes.par_iter_mut().enumerate().for_each(compile);
        }
        passes
    }

    /// Recompute after a Studio rebake, even if the geometry hasn't changed.
    pub(super) fn classify_receivers(&mut self, queue: &wgpu::Queue, table: &[[u8; 24]]) {
        for instance in &mut self.transforms {
            instance.classify(table);
        }
        queue.write_buffer(&self.all, 0, bytemuck::cast_slice(&self.transforms));
    }

    pub(super) fn floating_poses(
        &self,
        sea: Option<frottle_flight::WaterField<'_>>,
        time: f32,
    ) -> mooring::Poses {
        let mut poses = [[[0.; 4]; 2]; mooring::CAPACITY];
        if let Some(sea) = sea {
            for (dst, boat) in poses.iter_mut().skip(1).zip(sea.moorings()) {
                let ([x, y, z], [dx, dy]) = boat.plane(sea, time);
                *dst = [[x, y, z, 1.], [dx, dy, 0., 0.]];
            }
        }
        poses
    }

    pub(super) fn load(&self) -> [u64; 3] {
        self.scratch.borrow().load(&self.groups)
    }

    #[cfg(feature = "native")]
    pub(super) fn upload(device: &wgpu::Device, batch: Batch, place: Option<super::Place>) -> Self {
        Self::upload_tagged(device, batch, place, &[])
    }

    pub(super) fn upload_tagged(
        device: &wgpu::Device,
        batch: Batch,
        place: Option<super::Place>,
        tags: &[u32],
    ) -> Self {
        Prepared::new(&batch, place, tags).upload(device)
    }
}

/// All topology, distances and visibility bounds are independent of Metal.
/// Build them alongside the light maps, before creating any GPU resources.
pub(super) struct Prepared {
    profiles: profiles::Profiles,
    groups: Arc<[Group]>,
    panels: Arc<[Panel]>,
    transforms: Vec<Instance>,
    reflected_limits: BTreeMap<u32, (Bounds, f32)>,
}

impl Prepared {
    pub(super) fn new(batch: &Batch, place: Option<super::Place>, tags: &[u32]) -> Self {
        let water = place.and_then(super::Place::water);
        // A single pass preserves authored IDs for lighting while grouping
        // repeated assets by mesh. Base vertices keep indices local to each
        // profile, independent of how many models a level contains.
        let mut instances = BTreeMap::<_, Vec<_>>::new();
        let panels = if place.is_none()
            || std::env::var_os("TT_OCCLUSION").as_deref() == Some("0".as_ref())
        {
            Vec::new()
        } else {
            batch.surfaces().filter_map(|s| s.panel(place)).collect()
        };
        let roofs = weather::Roofs::over(batch, place);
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
            let tag = tags.get(id as usize).copied().unwrap_or_default();
            let mut part = s.part(id | tag);
            part.payload.stock = roofs.finish(s, place);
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
                    .push(Part { ..part });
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
        let mut transforms = Vec::new();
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
                let parts = parts
                    .into_iter()
                    .map(|part| {
                        let index = u32::try_from(transforms.len())
                            .unwrap_or_else(|_| unreachable!("bounded scene buffer"));
                        transforms.push(part.payload);
                        Part {
                            bounds: part.bounds,
                            detail_m: part.detail_m,
                            limit_m: part.limit_m,
                            payload: index,
                        }
                    })
                    .collect();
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
                }
            })
            .collect();
        Self {
            profiles,
            groups: groups.into(),
            panels: panels.into(),
            transforms,
            reflected_limits,
        }
    }

    pub(super) fn classify_receivers(&mut self, table: &[[u8; 24]]) {
        for instance in &mut self.transforms {
            instance.classify(table);
        }
    }

    pub(super) fn upload(self, device: &wgpu::Device) -> Geometry {
        let Self {
            profiles,
            groups,
            panels,
            mut transforms,
            reflected_limits,
        } = self;
        let scratch = Visibility::new(groups.len(), transforms.len());
        // Even a scene without colliders has a valid inspection binding.
        if transforms.is_empty() {
            transforms.push(Instance::zeroed());
        }
        let buffer = |contents, usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Precision Lab instances"),
                contents,
                usage,
            })
        };
        let all = buffer(
            bytemuck::cast_slice(&transforms),
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        );
        let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Scene transforms"),
            layout: &transform_layout(device),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: all.as_entire_binding(),
            }],
        });
        let visible = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Visible Precision Lab instances"),
            size: (transforms.len() * size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Geometry {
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
            transforms,
            binding,
            scratch: RefCell::new(scratch),
        }
    }
}

impl Geometry {
    fn bind(&self, pass: &mut wgpu::RenderPass<'_>, instances: &wgpu::Buffer) {
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, instances.slice(..));
    }

    pub(super) fn invalidate_visibility(&mut self) {
        self.scratch.get_mut().camera = None;
    }

    pub(super) fn selection(&self) -> Selection {
        Selection {
            groups: self.groups.clone(),
            panels: self.panels.clone(),
            scratch: self.scratch.take(),
            upload: 0,
        }
    }

    pub(super) fn upload_visible(&self, queue: &wgpu::Queue, selected: Selection) {
        if selected.upload != 0 {
            let ids = selected.scratch.ids.split_at(selected.upload).0;
            queue.write_buffer(&self.visible, 0, bytemuck::cast_slice(ids));
        }
        self.scratch.replace(selected.scratch);
    }

    fn bind_visible(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.bind(pass, &self.visible);
        pass.set_bind_group(1, &self.binding, &[]);
    }

    pub(super) fn draw_opaque(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        finishes: Option<&Finishes>,
    ) -> Option<(usize, u32)> {
        self.bind_visible(pass);
        let visible = self.scratch.borrow();
        let mut offset = 0;
        let mut active = Pass::General;
        for (index, (group, &counts)) in self.groups.iter().zip(&visible.counts).enumerate() {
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
        let visible = self.scratch.borrow();
        for (index, (group, &counts)) in self
            .groups
            .iter()
            .zip(&visible.counts)
            .enumerate()
            .skip(first)
        {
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
                    self.bind_visible(pass);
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
        self.bind_visible(pass);
        let visible = self.scratch.borrow();
        for pipeline in panes {
            pass.set_pipeline(pipeline);
            let mut offset = start;
            for (group, &counts) in self.groups.iter().zip(&visible.counts).skip(first) {
                group.draw(pass, &mut offset, counts);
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
        for group in self.groups.iter() {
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
    #[ignore = "CPU visibility profile, run with --release --test-threads=1"]
    fn visibility_cost() -> Result<(), &'static str> {
        use crate::world::{
            Place, View,
            blueprint::{Scene, Site},
        };
        use std::{hint::black_box, time::Instant};

        for place in Place::ALL {
            let scene = Scene::at(place);
            let site = Site::build(&scene);
            let pieces = Prepared::new(&scene.batch, Some(place), &site.fleet.tags);
            let mut selected = Selection {
                scratch: Visibility::new(pieces.groups.len(), pieces.transforms.len()),
                groups: pieces.groups,
                panels: pieces.panels,
                upload: 0,
            };
            let mut select = |mut camera| {
                selected.collect(&mut camera, false, passes::GEOMETRY);
                selected.scratch.load(&selected.groups)
            };
            let views: Vec<_> = place
                .shots()
                .iter()
                .map(|&(_, eye, target, fov)| {
                    let vp = View::projection(fov, 16. / 9.)
                        * view::look_at_mat4(eye.into(), target.into(), Vec3::Z);
                    let camera = Frustum::new(vp.transpose().to_cols_array_2d(), eye);
                    (camera, select(camera))
                })
                .collect();
            let mut ns = Vec::with_capacity(48 * views.len());
            for _ in 0..48 {
                for &(camera, expected) in &views {
                    let start = Instant::now();
                    let load = black_box(select(camera));
                    ns.push(start.elapsed().as_nanos());
                    assert_eq!(load, expected);
                }
            }
            ns.sort_unstable();
            let p95 = ns.iter().rev().nth(ns.len() / 20).ok_or("no cameras")?;
            let mean = ns.iter().sum::<u128>() / ns.len() as u128;
            eprintln!(
                "{place:?} · {} cameras · {} frames · mean {mean} ns · p95 {p95} ns",
                views.len(),
                ns.len()
            );
        }
        Ok(())
    }

    #[test]
    fn prepare_contact_geometry_only_for_real_colliders() -> Result<(), &'static str> {
        use crate::world::load::collisions;
        use frottle_flight::{Course, Obstacle};

        assert!(collisions(Course::default()).is_none());
        let boxes = [Obstacle {
            min: [-1.; 3],
            max: [1.; 3],
        }];
        let mut mesh = collisions(Course::flat(&boxes)).ok_or("missing contact box")?;
        assert!(mesh.panels.is_empty());
        assert_eq!(mesh.transforms.len(), 1);
        assert_eq!(
            mesh.groups
                .iter()
                .flat_map(|g| &g.parts)
                .next()
                .map(|p| p.payload),
            Some(0)
        );
        mesh.classify_receivers(&[[1; 24]]);
        assert_eq!(
            mesh.transforms.first().map(|t| t.id),
            Some(Instance::CHARTS)
        );
        mesh.classify_receivers(&[[0; 24]]);
        assert_eq!(
            mesh.transforms.first().map(|t| t.id),
            Some(Instance::VOLUME)
        );
        Ok(())
    }

    #[test]
    fn camera_ids_preserve_draw_offsets_through_empty_groups_and_distant_cards() {
        let group = |first: u32, pass, card| {
            let parts: Vec<_> = [2., 4., -1., 8., 14.]
                .into_iter()
                .zip(first..)
                .map(|(x, payload)| Part {
                    bounds: Bounds::around([x, 0., 0.], 0.1).unwrap_or_else(|| unreachable!()),
                    detail_m: 3.,
                    limit_m: 10.,
                    payload,
                })
                .collect();
            Group {
                pass,
                clusters: Cluster::build(&parts).collect(),
                parts,
                levels: Default::default(),
                canopy_shadow: None,
                factor: if card { 0. } else { 2. },
                card,
            }
        };
        let groups = [
            group(0, Pass::General, false),
            group(5, Pass::Foliage, true),
            group(10, Pass::Sprigs, false),
        ];
        let mut visible = Visibility {
            camera: None,
            counts: Box::new([[0; 3]; 3]),
            ids: Box::new([0; 15]),
        };
        let vp = crate::world::View::projection(1.35, 16. / 9.)
            * view::look_to_mat4(Vec3::ZERO, Vec3::X, Vec3::Z);
        let mut f = Frustum::new(vp.transpose().to_cols_array_2d(), [0.; 3]);
        let allocations = allocation_counter::measure(|| {
            assert_eq!(
                visible.collect(&groups, f, false, passes::GEOMETRY),
                &[0, 1, 3, 8, 6, 10, 11, 13]
            );
            assert_eq!(&*visible.counts, &[[1, 1, 1], [0, 2, 0], [1, 1, 1]]);
            assert_eq!(
                visible.collect(&groups, f, false, passes::OPAQUE),
                &[0, 1, 3]
            );
            assert_eq!(&*visible.counts, &[[1, 1, 1], [0; 3], [0; 3]]);
            assert_eq!(
                visible.collect(&groups, f, false, passes::FOLIAGE),
                &[8, 6, 10, 11, 13]
            );
            assert!(
                visible
                    .collect(&groups, f, false, passes::TRANSLUCENT)
                    .is_empty()
            );
            assert_eq!(&*visible.counts, &[[0; 3]; 3]);
            f.set_full_detail(true);
            assert_eq!(
                visible.collect(&groups, f, true, passes::GEOMETRY),
                &[0, 1, 3, 4, 10, 11, 13]
            );
            assert_eq!(&*visible.counts, &[[4, 0, 0], [0; 3], [1, 1, 1]]);
        });
        assert_eq!(allocations.count_total, 0);
    }

    #[test]
    fn distant_cards_retain_their_full_atlas_index() {
        // The foliage pass reads Unorm16 and recovers the first view of
        // each building. A normalised byte could silently alias these.
        for tile in [450., 462., 474., 486., 498.] {
            let paint = [1., 1., 1., tile];
            let card = Instance::new(Vec3::ZERO, Vec3::ONE, Quat::IDENTITY, paint, 0);
            let alpha = f32::from(card.paint[3]) / 65535.;
            assert_eq!((alpha * 65535.).round(), tile);
        }
    }

    #[test]
    fn one_cache_line_per_instance_keeps_every_authored_finish() {
        use crate::world::{Place, blueprint::Scene};
        assert_eq!(size_of::<Instance>(), 64);
        assert_eq!(std::mem::offset_of!(Instance, paint), 48);
        assert_eq!(std::mem::offset_of!(Instance, id), 56);
        assert_eq!(std::mem::offset_of!(Instance, stock), 60);
        assert_eq!(layouts(true)[1].as_ref().map(|l| l.array_stride), Some(4));
        assert_eq!(layouts(false)[1].as_ref().map(|l| l.array_stride), Some(64));
        for place in Place::ALL {
            let scene = Scene::at(place);
            for s in scene.batch.surfaces() {
                let packed = s.part(0).payload.paint;
                let [r, g, b, tag] = packed.map(|v| f32::from(v) / 65535.);
                assert_eq!((tag * 65535.).round(), s.paint[3]);
                for (after, before) in [r, g, b].into_iter().zip(s.paint) {
                    assert!(
                        (before - after).abs() < 0.000008,
                        "{place:?}, {:?}, {before} became {after}",
                        s.shape
                    );
                }
            }
        }
    }

    #[test]
    fn kitchen_glass_and_bark_skip_the_generic_interior_pass() {
        use crate::world::{Place, blueprint::Scene};

        let scene = Scene::at(Place::Koket);
        for part in scene.batch.surfaces() {
            if family(part, Dry) == Pass::General {
                assert!(
                    !matches!(part.paint[3], 15. | 17. | PANE),
                    "finish {} on {:?} needs its own pass",
                    part.paint[3],
                    part.shape,
                );
            }
        }
    }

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
        assert!(family(glass, Dry) == Pass::Pane && glass.panel(None).is_none());
        assert!(family(wall, Dry) != Pass::Pane && wall.panel(None).is_some());
        assert!(family(glass, Dry) > Pass::Foliage);
    }

    #[test]
    fn small_kitchen_panels_hide_only_what_the_solid_core_covers() -> Result<(), &'static str> {
        use crate::world::{Place, View};
        let kitchen = Some(Place::Koket);
        let mut batch = Batch::default();
        let size = Vec3::new(0.038, 0.64, 0.72);
        batch.block(Vec3::X, size, [0.31, 0.4, 0.25, 26.]);
        let door = batch.surfaces().next().ok_or("missing door")?;
        assert!(door.panel(Some(Place::Varvet)).is_none());
        let panel = door.panel(kitchen).ok_or("no cabinet panel")?;
        let glass = Surface {
            paint: [0.5, 0.5, 0.5, PANE],
            ..door
        };
        assert!(glass.panel(kitchen).is_none());

        let vp = View::projection(1., 16. / 9.) * view::look_to_mat4(Vec3::ZERO, Vec3::X, Vec3::Z);
        let mut eye = Frustum::new(vp.transpose().to_cols_array_2d(), [0.; 3]);
        let target = |x, y| Bounds::new([x, y, -0.01], [x + 0.02, y + 0.02, 0.01]);
        let hidden = target(2., 0.).ok_or("missing bounds")?;
        assert!(eye.intersects(hidden));
        eye.cover(&[panel]);
        assert!(!eye.intersects(hidden));
        assert!(eye.intersects(target(0.9, 0.).ok_or("in front")?));
        assert!(eye.intersects(target(2., 0.55).ok_or("near the bevel")?));
        Ok(())
    }

    #[test]
    fn only_opaque_panels_occlude_the_authored_sight_lines() {
        for place in crate::world::Place::ALL {
            let scene = crate::world::blueprint::Scene::at(place);
            let panels: Vec<_> = scene
                .batch
                .surfaces()
                .filter_map(|s| s.panel(Some(place)))
                .collect();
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
                assert!(
                    a + b >= c + d && c + d > 0,
                    "{place:?} {shot} – {a}+{b} before cover, {c}+{d} after"
                );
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
