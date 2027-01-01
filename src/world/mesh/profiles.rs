//! Indexed unit profiles. Build once per level, share between all instances.
use super::{Shape, Vertex};
use glam::Vec3;
use std::ops::Range;

mod foliage;
mod sprigs;
mod stone;

// A secondary spray retires when the crown spans roughly 55 vertical pixels
// at a 1440-line output. The same factor travels with its UV layer.
pub(super) const SPRAY_RANGE: f32 = 13.;

// The same chord determines the silhouette and its screen-space error.
pub(super) const CYLINDER_SIDES: u16 = 8;
pub(super) const SPHERE_SIDES: u16 = 12;

pub(super) fn detail_range(diameter: f32, sides: u16) -> f32 {
    let sagitta = 0.5 * (1. - (std::f32::consts::PI / f32::from(sides)).cos());
    // At 1440p and a 90 degree vertical FOV, f = 720 px. The frustum
    // already scales all ranges with the actual focal length.
    diameter * sagitta * (720. / 0.48)
}

#[derive(Default)]
pub(super) struct Profiles {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
}

fn corner_id(corners: &[(Vec3, Vec3, u16)], p: Vec3, n: Vec3) -> u16 {
    corners
        .iter()
        .find(|&&(point, normal, _)| point == p && normal == n)
        .map(|&(_, _, id)| id)
        .unwrap_or_else(|| unreachable!("missing cube corner"))
}

impl Profiles {
    pub(super) fn profile(&mut self, shape: Shape, near: bool) -> Range<u32> {
        let start = self.index_count();
        let first = self.vertices.len();
        match shape {
            Shape::Block => self.block(near),
            Shape::Cylinder => self.cylinder(if near { 24 } else { CYLINDER_SIDES }),
            Shape::Hex => self.hex(near),
            Shape::Sphere => self.sphere(if near { 32 } else { SPHERE_SIDES }),
            Shape::Gable => self.gable(),
            Shape::Crown => self.crown(near),
            Shape::Stone(form) => self.stone(form, if near { 8 } else { 4 }),
            Shape::Bough => self.bough(near),
            Shape::Tuft | Shape::Reed { .. } => return start..start,
            Shape::Leaves(_) => self.leaves(near),
            Shape::Needles => self.needles(near),
            Shape::Imported(model, group) => {
                super::asset::append(self, model, group, near);
                return start..self.index_count();
            }
        }
        if !near {
            // Reserve negative w for the inspector. Only positive w deforms the profile.
            for vertex in self.vertices.iter_mut().skip(first) {
                vertex.bevel[3] = -vertex.bevel[3].max(1.);
            }
        }
        let vertices = self.vertices.split_at_mut(first).1;
        let indices = self.indices.split_at_mut(start as usize).1;
        if near && shape == Shape::Block {
            super::optimize::weighted(vertices, indices.as_chunks::<3>().0, first);
        }
        super::optimize::reorder(vertices, indices, first);
        start..self.index_count()
    }

    /// Partition an already optimised box. A vertex that slides down the
    /// fillet still has nominal Z = 0.5 but a negative vertical bevel.
    pub(super) fn select_deck(&mut self, top: bool) {
        self.indices = self
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|triangle| {
                top == triangle.iter().all(|&i| {
                    self.vertices
                        .get(usize::from(i))
                        .is_some_and(|v| v.position[2] == 0.5 && v.bevel[2] == 0.)
                })
            })
            .flatten()
            .copied()
            .collect();
    }

    pub(super) fn index_count(&self) -> u32 {
        u32::try_from(self.indices.len())
            .unwrap_or_else(|_| unreachable!("unit mesh exceeds 32-bit index count"))
    }

    fn vertex(&mut self, v: Vertex) -> u16 {
        let i = u16::try_from(self.vertices.len())
            .unwrap_or_else(|_| unreachable!("unit mesh exceeds 16-bit vertex limit"));
        self.vertices.push(v);
        i
    }

    fn quad(&mut self, a: u16, b: u16, c: u16, d: u16) {
        self.indices.extend([a, b, c, a, c, d]);
    }

    // Each face owns four vertices. Rounded profiles share its boundary
    // with an intermediate ring on each edge and a pole on each corner.
    fn block(&mut self, bevel: bool) {
        let mut corners = Vec::with_capacity(48);
        for (u, v) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] {
            for sign in [-1., 1.] {
                let v = v * sign;
                let n = u.cross(v);
                let [a, b, c, d] = [n - u - v, n + u - v, n + u + v, n - u + v].map(|corner| {
                    let mut vertex = Vertex::new(corner * 0.5, n);
                    if bevel {
                        vertex.bevel = (n - corner).extend(1.).to_array();
                    } else {
                        // Each proxy quad owns all four vertices. Encode
                        // the chart plane in eighths of the unused bevel
                        // flag before profile() applies the LOD sign.
                        let face = n.abs().dot(Vec3::new(0., 2., 4.)) + f32::from(sign > 0.);
                        vertex.bevel[3] = 1.125 + face * 0.125;
                    }
                    let index = self.vertex(vertex);
                    corners.push((corner, n, index));
                    index
                });
                self.quad(a, b, c, d);
            }
        }
        if !bevel {
            return;
        }
        // A shared 45-degree sample on each fillet gives a true rounded
        // silhouette. The spherical octants reuse every boundary vertex.
        for (u, v) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] {
            for sx in [-1., 1.] {
                for sy in [-1., 1.] {
                    let a = u * sx;
                    let b = v * sy;
                    let tangent = a.cross(b);
                    let lo = a + b - tangent;
                    let hi = a + b + tangent;
                    for p in [lo, hi] {
                        let n = (a + b).normalize();
                        let mut v = Vertex::new(p * 0.5, n);
                        v.bevel = (n - p).extend(1.).to_array();
                        corners.push((p, a + b, self.vertex(v)));
                    }
                    let id = |p, n| corner_id(&corners, p, n);
                    self.quad(id(lo, a), id(lo, a + b), id(hi, a + b), id(hi, a));
                    self.quad(id(lo, a + b), id(lo, b), id(hi, b), id(hi, a + b));
                }
            }
        }
        for sx in [-1., 1.] {
            for sy in [-1., 1.] {
                for sz in [-1., 1.] {
                    let p = Vec3::new(sx, sy, sz);
                    let (x, y, z) = (Vec3::X * sx, Vec3::Y * sy, Vec3::Z * sz);
                    let mut v = Vertex::new(p * 0.5, p.normalize());
                    v.bevel = (p.normalize() - p).extend(1.).to_array();
                    let pole = self.vertex(v);
                    let loop_ids =
                        [x, x + y, y, y + z, z, z + x].map(|n| corner_id(&corners, p, n));
                    for (&a, &b) in loop_ids.iter().zip(loop_ids.iter().cycle().skip(1)) {
                        self.indices.extend(if sx * sy * sz > 0. {
                            [pole, a, b]
                        } else {
                            [pole, b, a]
                        });
                    }
                }
            }
        }
    }

    fn hex(&mut self, near: bool) {
        let top = self.vertex(Vertex::new(Vec3::Z * 0.5, Vec3::Z));
        let base = self.vertex(Vertex::new(Vec3::NEG_Z * 0.5, Vec3::NEG_Z));
        for i in 0..6 {
            let a = Self::circle(i, 6) * 0.5;
            let b = Self::circle((i + 1) % 6, 6) * 0.5;
            let normal = (a + b).normalize();
            let low = Vec3::NEG_Z * 0.5;
            let crest = Vec3::Z * if near { 0.31 } else { 0.5 };
            let [u, v, w, x] = [a + low, b + low, b + crest, a + crest]
                .map(|p| self.vertex(Vertex::new(p, normal)));
            self.quad(u, v, w, x);
            let mut radius = 1.;
            if near {
                radius = 0.82;
                let bevel = (normal + Vec3::Z).normalize();
                let [u, v, w, x] = [a + crest, b + crest, b * radius - low, a * radius - low]
                    .map(|p| self.vertex(Vertex::new(p, bevel)));
                self.quad(u, v, w, x);
            }
            let [c, d] = [a, b].map(|r| self.vertex(Vertex::new(r * radius - low, Vec3::Z)));
            let [e, f] = [a, b].map(|r| self.vertex(Vertex::new(r + low, Vec3::NEG_Z)));
            self.indices.extend([top, c, d, base, f, e]);
        }
    }

    fn circle(i: u16, count: u16) -> Vec3 {
        let angle = f32::from(i) * std::f32::consts::TAU / f32::from(count);
        let (y, x) = angle.sin_cos();
        Vec3::new(x, y, 0.)
    }

    fn cylinder(&mut self, count: u16) {
        let top = self.vertex(Vertex::new(Vec3::Z * 0.5, Vec3::Z));
        let base = self.vertex(Vertex::new(Vec3::NEG_Z * 0.5, Vec3::NEG_Z));
        let mut ring = Vec::new();
        for i in 0..count {
            let axis = Self::circle(i, count);
            let low = (axis - Vec3::Z) * 0.5;
            let high = (axis + Vec3::Z) * 0.5;
            ring.push([
                self.vertex(Vertex::new(low, axis)),
                self.vertex(Vertex::new(high, axis)),
                self.vertex(Vertex::new(low, Vec3::NEG_Z)),
                self.vertex(Vertex::new(high, Vec3::Z)),
            ]);
        }
        for (&[a, b, c, d], &[e, f, g, h]) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            self.quad(a, e, f, b);
            self.indices.extend([top, d, h, base, g, c]);
        }
    }

    fn gable(&mut self) {
        let roof = Vec3::Z * 0.5;
        let left = Vec3::Y * 0.5 - roof;
        let right = -Vec3::Y * 0.5 - roof;
        let far = Vec3::X * 0.5;
        for (u, v) in [(right, left), (left, roof), (roof, right)] {
            let n = (v - u).cross(Vec3::X).normalize();
            let [a, b, c, d] =
                [u - far, v - far, v + far, u + far].map(|p| self.vertex(Vertex::new(p, n)));
            self.quad(a, b, c, d);
        }
        for sign in [1., -1.] {
            let [a, b, c] = [
                right * Vec3::new(1., sign, 1.),
                left * Vec3::new(1., sign, 1.),
                roof,
            ]
            .map(|p| self.vertex(Vertex::new(p + far * sign, Vec3::X * sign)));
            self.indices.extend([a, b, c]);
        }
    }

    pub(super) fn card(&mut self, tile: f32) {
        for (u, v) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
            let mut vertex = Vertex::new(Vec3::new(u - 0.5, v - 0.5, 0.), Vec3::Z);
            vertex.bevel = [u, v, tile, -3.];
            self.vertex(vertex);
        }
        self.quad(0, 1, 2, 3);
    }

    pub(super) fn low_round(&mut self, sphere: bool) {
        if sphere {
            self.sphere(6);
        } else {
            self.cylinder(5);
        }
        for vertex in &mut self.vertices {
            vertex.bevel[3] = -1.;
        }
    }

    fn crown(&mut self, near: bool) {
        let first = self.vertices.len();
        self.sphere(if near { 16 } else { 8 });
        for v in self.vertices.iter_mut().skip(first) {
            let n = Vec3::from_array(v.normal);
            let d = (n.x * 22. + n.y * 15. + n.z * 6.).sin() * (n.y * 13. + n.z * 18.).cos();
            v.position = (n * (0.446 + 0.054 * d)).into();
            v.normal = (n + Vec3::new(d, 0., 0.3) * 0.3).normalize().into();
        }
    }

    fn sphere(&mut self, count: u16) {
        let mut previous: Vec<u16> = Vec::new();
        let bottom = self.vertex(Vertex::new(Vec3::NEG_Z * 0.5, Vec3::NEG_Z));
        let top = self.vertex(Vertex::new(Vec3::Z * 0.5, Vec3::Z));
        for row in 1..count / 2 {
            let (z, r) = (std::f32::consts::TAU * f32::from(row) / f32::from(count)
                - std::f32::consts::FRAC_PI_2)
                .sin_cos();
            let ring: Vec<_> = (0..count)
                .map(|i| {
                    let n = Self::circle(i, count) * r + Vec3::Z * z;
                    self.vertex(Vertex::new(n * 0.5, n))
                })
                .collect();
            for ((&a, &b), (&c, &d)) in previous
                .iter()
                .zip(previous.iter().cycle().skip(1))
                .zip(ring.iter().zip(ring.iter().cycle().skip(1)))
            {
                self.quad(a, b, d, c);
            }
            if row == 1 || row + 1 == count / 2 {
                for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                    self.indices.extend(if row == 1 {
                        [bottom, b, a]
                    } else {
                        [top, a, b]
                    });
                }
            }
            previous = ring;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proxy_quads_encode_a_single_unambiguous_chart_face() {
        let mut mesh = Profiles::default();
        mesh.profile(Shape::Block, false);
        let mut seen = [0; 6];
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|index| {
                let Some(v) = mesh.vertices.get(usize::from(index)) else {
                    unreachable!()
                };
                let Some(face) = [-1.125, -1.25, -1.375, -1.5, -1.625, -1.75]
                    .iter()
                    .position(|code| v.bevel[3] == *code)
                else {
                    unreachable!("invalid chart code")
                };
                let axis = face / 2;
                let side = if face % 2 == 0 { -0.5 } else { 0.5 };
                assert_eq!(v.position.get(axis), Some(&side));
                assert_eq!(v.normal.get(axis), Some(&(side * 2.)));
                face
            });
            assert_eq!([a, b], [c, c]);
            if let Some(count) = seen.get_mut(c) {
                *count += 1;
            }
        }
        assert_eq!(seen, [2; 6]);
    }

    #[test]
    fn all_profiles_have_outward_non_degenerate_triangles() {
        let mut mesh = Profiles::default();
        for shape in [
            Shape::Block,
            Shape::Cylinder,
            Shape::Sphere,
            Shape::Hex,
            Shape::Gable,
            Shape::Crown,
            Shape::Stone(crate::world::mesh::Stone::Skerry),
            Shape::Stone(crate::world::mesh::Stone::Plucked),
            Shape::Stone(crate::world::mesh::Stone::Boulder),
            Shape::Stone(crate::world::mesh::Stone::Rubble),
            Shape::Bough,
            Shape::Leaves(crate::world::foliage::Habit::Broadleaf),
            Shape::Needles,
        ] {
            for near in [true, false] {
                let base = mesh.vertices.len();
                let range = mesh.profile(shape, near);
                let indices = mesh.indices.split_at(range.start as usize).1;
                let (faces, rest) = indices.as_chunks::<3>();
                assert!(rest.is_empty() && !faces.is_empty());
                let mut next = base;
                for face in faces {
                    let [a, b, c] = face.map(|id| {
                        let index = usize::from(id);
                        assert!((base..=next).contains(&index), "first-use order");
                        next += usize::from(index == next);
                        let Some(v) = mesh.vertices.get(index) else {
                            unreachable!()
                        };
                        let normal = Vec3::from_array(v.normal);
                        assert!(normal.is_normalized());
                        if shape != Shape::Needles {
                            assert!(normal.dot(Vec3::from_array(v.position)) > 0.);
                        }
                        assert_eq!(v.bevel[3] < 0., !near);
                        assert_eq!(
                            v.bevel[3] < -1. && v.bevel[3] > -2.,
                            !near && shape == Shape::Block
                        );
                        let point = Vec3::from_array(v.position);
                        assert!(point.abs().max_element() <= 0.50001);
                        if v.bevel[3].abs() >= 2. {
                            point
                        } else {
                            point + Vec3::from_array([v.bevel[0], v.bevel[1], v.bevel[2]]) * 0.03
                        }
                    });
                    let area = (b - a).cross(c - a);
                    if shape == Shape::Needles {
                        // Each whorl has its own centre, so test its cap
                        // winding relative to the axis of the trunk.
                        let pole = face.iter().find_map(|&id| {
                            let v = mesh.vertices.get(usize::from(id))?;
                            (v.position[0] == 0. && v.position[1] == 0.).then_some(v.normal[2])
                        });
                        assert!(pole.is_some_and(|n| n * area.z > 0.));
                    } else {
                        assert!(area.dot(a) > 0.);
                    }
                }
                assert_eq!(next, mesh.vertices.len(), "unused profile vertices");
            }
        }
    }
}
