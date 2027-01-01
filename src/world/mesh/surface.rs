//! Authored primitives and their bounds, visibility and lighting proxies.
use super::{Habit, Instance, PANE, asset, profiles};
use crate::world::Place;
use frottle_frame::{Bounds, Panel, Part};
use glam::{Quat, Vec3};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub(in crate::world) enum Stone {
    Skerry,
    Plucked,
    Boulder,
    Rubble,
}

impl Stone {
    pub(in crate::world) const ALL: [Self; 4] =
        [Self::Skerry, Self::Plucked, Self::Boulder, Self::Rubble];
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub(super) enum Shape {
    Block,
    Cylinder,
    Sphere,
    Hex,
    Gable,
    Crown,
    Stone(Stone),
    Bough,
    Tuft,
    Reed { head: bool },
    Imported(u16, u16),
    // Keep coverage-tested geometry after solid objects for depth rejection.
    Leaves(Habit),
    Needles,
}

#[derive(Clone, Copy)]
pub(in crate::world) struct Surface {
    pub center: Vec3,
    pub size: Vec3,
    pub rotation: Quat,
    pub paint: [f32; 4],
    pub(super) shape: Shape,
}

#[derive(Default)]
pub(in crate::world) struct Batch {
    pub(super) surfaces: Vec<Surface>,
}

impl Batch {
    pub(in crate::world) fn add(&mut self, surface: Surface) {
        self.surfaces.push(surface);
    }

    pub(in crate::world) fn surfaces(&self) -> impl Iterator<Item = Surface> + '_ {
        self.surfaces.iter().copied()
    }

    pub(in crate::world) fn canopies(&self) -> impl Iterator<Item = frottle_flight::Canopy> + '_ {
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
                | Shape::Stone(_)
                | Shape::Bough
                | Shape::Tuft
                | Shape::Reed { .. }
                | Shape::Imported(..) => return None,
            };
            frottle_flight::Canopy::new(s.center.into(), s.size.into(), s.rotation.into(), density)
        })
    }

    fn primitive(
        &mut self,
        shape: Shape,
        center: Vec3,
        size: Vec3,
        rotation: Quat,
        paint: [f32; 4],
    ) {
        self.add(Surface {
            center,
            size,
            rotation,
            paint,
            shape,
        });
    }

    pub(in crate::world) fn block(&mut self, center: Vec3, size: Vec3, paint: [f32; 4]) {
        self.oriented(center, size, Quat::IDENTITY, paint);
    }

    pub(in crate::world) fn oriented(
        &mut self,
        center: Vec3,
        size: Vec3,
        rotation: Quat,
        paint: [f32; 4],
    ) {
        self.primitive(Shape::Block, center, size, rotation, paint);
    }

    pub(in crate::world) fn cylinder(
        &mut self,
        center: Vec3,
        size: Vec3,
        rotation: Quat,
        paint: [f32; 4],
    ) {
        self.primitive(Shape::Cylinder, center, size, rotation, paint);
    }

    pub(in crate::world) fn hex(
        &mut self,
        center: Vec3,
        size: Vec3,
        rotation: Quat,
        paint: [f32; 4],
    ) {
        self.primitive(Shape::Hex, center, size, rotation, paint);
    }

    pub(in crate::world) fn gable(
        &mut self,
        center: Vec3,
        size: Vec3,
        rotation: Quat,
        paint: [f32; 4],
    ) {
        self.primitive(Shape::Gable, center, size, rotation, paint);
    }

    pub(in crate::world) fn stone(
        &mut self,
        form: Stone,
        center: Vec3,
        size: Vec3,
        rotation: Quat,
        paint: [f32; 4],
    ) {
        self.primitive(Shape::Stone(form), center, size, rotation, paint);
    }

    pub(in crate::world) fn crown(&mut self, center: Vec3, size: Vec3, paint: [f32; 4]) {
        let shape = if paint[3] == 22. {
            Shape::Leaves(Habit::Broadleaf)
        } else {
            Shape::Crown
        };
        self.clump(shape, center, size, paint);
    }

    pub(in crate::world) fn foliage(
        &mut self,
        habit: Habit,
        center: Vec3,
        size: Vec3,
        paint: [f32; 4],
    ) {
        self.clump(Shape::Leaves(habit), center, size, paint);
    }

    pub(in crate::world) fn conifer(&mut self, center: Vec3, size: Vec3, paint: [f32; 4]) {
        self.clump(Shape::Needles, center, size, paint);
    }

    pub(in crate::world) fn bough(
        &mut self,
        center: Vec3,
        size: Vec3,
        rotation: Quat,
        paint: [f32; 4],
    ) {
        let twist = Quat::from_rotation_z(center.dot(Vec3::new(0.792, -0.371, 0.563)));
        self.primitive(Shape::Bough, center, size, rotation * twist, paint);
    }

    /// An authored tuft for a gap in masonry or a bank above the heightfield.
    /// Keep a normal centre transform for Studio. The meadow pass anchors
    /// the sprig at the centre of its bottom face.
    pub(in crate::world) fn tuft(
        &mut self,
        center: Vec3,
        size: Vec3,
        rotation: Quat,
        paint: [f32; 4],
    ) {
        self.primitive(Shape::Tuft, center, size, rotation, paint);
    }

    pub(in crate::world) fn reed(&mut self, root: Vec3, axis: Vec3, paint: [f32; 4], head: bool) {
        self.add(Surface {
            center: root + axis * 0.5,
            size: Vec3::new(0.623, 0.511, axis.length()),
            rotation: Quat::from_rotation_arc(Vec3::Z, axis.normalize()),
            paint,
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
        self.primitive(shape, center, size, rotation, paint);
    }

    pub(in crate::world) fn sphere(&mut self, center: Vec3, size: Vec3, paint: [f32; 4]) {
        self.ellipsoid(center, size, Quat::IDENTITY, paint);
    }

    pub(in crate::world) fn ellipsoid(
        &mut self,
        center: Vec3,
        size: Vec3,
        rotation: Quat,
        paint: [f32; 4],
    ) {
        self.primitive(Shape::Sphere, center, size, rotation, paint);
    }
}

impl Surface {
    // These profiles use a rounded contact proxy and sample the light
    // volume instead of projecting a six-face chart. Studio uses the same
    // classification when decoding a saved scene.
    pub(in crate::world) fn uses_round_proxy(self) -> bool {
        matches!(
            self.shape,
            Shape::Cylinder
                | Shape::Crown
                | Shape::Stone(_)
                | Shape::Leaves(_)
                | Shape::Needles
                | Shape::Bough
                | Shape::Hex
                | Shape::Imported(..)
        )
    }

    pub(in crate::world) fn imported(self) -> Option<(u16, u16)> {
        let Shape::Imported(model, group) = self.shape else {
            return None;
        };
        Some((model, group))
    }

    /// A ship's fenders and chains can share a single draw with its hull.
    /// Count geometry lost at coarse LOD when ranking sun-atlas receivers.
    pub(in crate::world) fn fine_triangles(self) -> usize {
        let Some((model, group)) = self.imported() else {
            return 0;
        };
        asset::part(model, group).map_or(0, |part| {
            part.near
                .triangles()
                .len()
                .saturating_sub(part.far.triangles().len())
        })
    }

    pub(in crate::world) fn is_tuft(self) -> bool {
        matches!(self.shape, Shape::Tuft | Shape::Reed { .. })
    }

    pub(in crate::world) fn reed_head(self) -> Option<bool> {
        let Shape::Reed { head } = self.shape else {
            return None;
        };
        Some(head)
    }

    pub(super) fn is_foliage(self) -> bool {
        matches!(self.shape, Shape::Leaves(_) | Shape::Needles)
    }

    pub(super) fn deck(self, place: Place) -> bool {
        if self.shape != Shape::Block || self.rotation != Quat::IDENTITY {
            return false;
        }
        let top = self.center.z + self.size.z * 0.5;
        let level = |z: f32| (top - z).abs() < 0.001;
        match (place, self.paint[3]) {
            (Place::Koket, 17.) => self.size.x >= 9. && self.size.y > 5. && level(0.),
            (Place::Skaret, 17.) => {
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

    pub(in crate::world) fn is_broadleaf(self) -> bool {
        matches!(self.shape, Shape::Leaves(_))
    }

    /// One attachment per boat, in the same frame and scale as the mast's
    /// collision cylinder. Only the light cloth moves with the wind.
    pub(in crate::world) fn masthead(self) -> Option<Vec3> {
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
    pub(in crate::world) fn blocks_line(self, start: Vec3, end: Vec3, pad: f32) -> bool {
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
                mesh.triangles().any(|triangle| {
                    let mut lo = Vec3::splat(f32::INFINITY);
                    let mut hi = Vec3::splat(f32::NEG_INFINITY);
                    for index in triangle {
                        let Some(v) = mesh.vertex(index) else {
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
    pub(super) fn panel(self, place: Option<Place>) -> Option<Panel> {
        // Near a kitchen worktop, a cabinet or a short wall below a window
        // can fill the view. Keep the larger outdoor cutoffs for the towns
        // and fields, where thousands of small panels would compete.
        let (thickness, width, area) = if place == Some(Place::Koket) {
            (0.032, 0.17, 0.06)
        } else {
            (0.045, 1., 3.)
        };
        let thin = self.size.min_element();
        if self.shape != Shape::Block || self.paint[3] == PANE || thin < thickness {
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
        if u.min(v) < width || u * v < area {
            return None;
        }
        Panel::new(
            self.center.to_array(),
            (self.rotation * (a * u)).to_array(),
            (self.rotation * (b * v)).to_array(),
        )
    }

    pub(super) fn part(self, id: u32) -> Part<Instance> {
        let payload = Instance::new(self.center, self.size, self.rotation, self.paint, id);
        let half = Vec3::from_array(
            payload
                .rows
                .map(|[a, b, c, _]| (a.abs() + b.abs() + c.abs()) * 0.5),
        );
        let half = if id & !Instance::ID != 0 {
            half + super::mooring::SWEEP_M
        } else {
            half
        };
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
            Shape::Stone(_) => (width * 24.).clamp(9., 126.),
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
