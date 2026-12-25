//! A branch is an assembly of forks, shoots and individual folded leaves.
//! Three nested index ranges share one vertex buffer. Every plant of a
//! given growth habit and spread reuses the same family of profiles.
use super::{Profiles, Vec3, Vertex};
use crate::world::foliage::{Habit, Seed, Spread};
use glam::vec3;
use std::f32::consts::TAU;

/// A joint carries its bend weight. Interpolating both at each attachment
/// keeps a leaf on its moving twig and a twig on its parent bough.
#[derive(Clone, Copy)]
struct Node {
    p: Vec3,
    bend: f32,
}

impl Node {
    fn new(p: Vec3) -> Self {
        Self {
            p,
            bend: (p.length_squared() * 4.93).min(0.988),
        }
    }

    fn lerp(self, b: Self, t: f32) -> Self {
        Self {
            p: self.p.lerp(b.p, t),
            bend: self.bend + (b.bend - self.bend) * t,
        }
    }
}

/// A curved section of living wood. An offshoot grows from the actual
/// segment, including the parent's bend weight, even between two joints.
#[derive(Clone, Copy)]
struct Branch<const N: usize>([Node; N]);

impl<const N: usize> Branch<N> {
    fn grow(root: Node, base_axis: Vec3, tip: Vec3, tip_axis: Vec3) -> Self {
        let span = tip.distance(root.p);
        let heel = root.p + base_axis.normalize_or_zero() * (span * 0.417);
        let head = tip - tip_axis.normalize_or_zero() * (span * 0.353);
        Self(std::array::from_fn(|i| {
            if i == 0 {
                return root;
            }
            let t = i as f32 / (N - 1) as f32;
            let hinge = heel.lerp(head, t);
            let low = root.p.lerp(heel, t).lerp(hinge, t);
            let high = hinge.lerp(head.lerp(tip, t), t);
            Node::new(low.lerp(high, t))
        }))
    }

    fn at(&self, t: f32) -> (Node, Vec3) {
        let mut d = t.clamp(0., 1.) * (N - 1) as f32;
        for &[a, b] in self.0.array_windows() {
            if d <= 1. {
                return (a.lerp(b, d), (b.p - a.p).normalize());
            }
            d -= 1.;
        }
        unreachable!("branch spans at least one segment")
    }
}

struct Growth {
    habit: Habit,
    radius: f32,
    length: f32,
    width: f32,
    sag: f32,
    curl: f32,
    rng: Seed,
    sprays: Profiles,
    main: Profiles,
    fine: Profiles,
}

impl Profiles {
    pub(in crate::world::mesh) fn sprigs(&mut self, habit: Habit, spread: Spread) -> [u32; 2] {
        // More twigs instead of simply stretching the blades on a large
        // tree. The largest template still fits local 16-bit indices.
        let (arms, twigs, nodes, length) = match spread {
            Spread::Shoot => (9, 4, 10, 0.089),
            Spread::Small => (12, 7, 15, 0.051),
            Spread::Medium => (21, 8, 20, 0.032),
            Spread::Large => (26, 11, 24, 0.023),
            Spread::Stand => (32, 12, 24, 0.0197),
        };
        // Relative blade length and half-width, tip drop and arch of the
        // last fork. Birch shoots droop, a willow can hang almost vertically.
        let (scale, width, sag, curl) = match habit {
            Habit::Broadleaf => (1., 0.327, 0.061, 0.114),
            Habit::Apple => (1.014, 0.3178, 0.104, 0.244),
            Habit::Oak => (1.173, 0.268, 0.133, 0.138),
            Habit::Birch => (1., 0.364, 0.429, 0.036),
            Habit::Willow => (1.504, 0.113, 1.024, 0.018),
            Habit::Shrub => (1.061, 0.302, 0.139, 0.319),
            Habit::Pine => (1.446, 0.192, 0.023, 0.379),
            Habit::Spruce => (1.333, 0.171, 0.299, 0.024),
            Habit::Blossom => (1., 0.424, 0., 0.),
        };
        let mut growth = Growth {
            habit,
            radius: spread.radius(),
            length: length * scale,
            width,
            sag,
            curl,
            rng: Seed(0xa32a_d425 ^ u32::from(habit as u16).wrapping_mul(91_431)),
            sprays: Self::default(),
            main: Self::default(),
            fine: Self::default(),
        };
        if habit == Habit::Blossom {
            growth.blossom();
        } else {
            growth.framework(arms, twigs, nodes);
        }

        let Growth {
            sprays, main, fine, ..
        } = growth;
        *self = sprays;
        let outer = self.index_count();
        self.extend_growth(main);
        let shared = self.index_count();
        self.extend_growth(fine);
        [shared, outer]
    }

    fn extend_growth(&mut self, fine: Profiles) {
        let base = u16::try_from(self.vertices.len())
            .unwrap_or_else(|_| unreachable!("bounded shoot count"));
        self.vertices.extend(fine.vertices);
        self.indices.extend(fine.indices.into_iter().map(|i| {
            i.checked_add(base)
                .unwrap_or_else(|| unreachable!("bounded blade count"))
        }));
    }

    /// The attachment point and blade offset occupy the position and
    /// normal slots. A 24-bit RGB normal fits exactly in a float. The
    /// remaining component carries surface class, phase and bend weight.
    fn bud(&mut self, root: Node, delta: Vec3, n: Vec3, uv: [f32; 2], kind: f32) -> u16 {
        let [x, y, z] = ((n.normalize() + 1.) * 127.5).round().as_uvec3().to_array();
        let tag = kind.trunc() + ((kind.fract() * 256.).floor() + root.bend) / 256.;
        self.vertex(Vertex {
            position: root.p.into(),
            normal: delta.into(),
            bevel: [uv[0], uv[1], (x | (y << 8) | (z << 16)) as f32, tag],
        })
    }

    // Parallel transport keeps the grain and taper continuous through a
    // fork, including on nearly vertical leaders and hanging willow ends.
    fn stem<const SIDES: usize>(&mut self, joints: &[Node], radius: f32, taper: f32) {
        let mut previous: Option<[u16; SIDES]> = None;
        let mut basis = Vec3::ZERO;
        for (i, &joint) in joints.iter().enumerate() {
            let prev = joints.get(i.wrapping_sub(1)).copied().unwrap_or(joint);
            let next = joints.get(i + 1).copied().unwrap_or(joint);
            let axis = (next.p - prev.p).normalize();
            basis = basis
                .reject_from_normalized(axis)
                .try_normalize()
                .unwrap_or_else(|| axis.any_orthonormal_vector());
            let across = axis.cross(basis);
            let t = i as f32 / (joints.len() - 1) as f32;
            let size = radius * (taper + (1. - taper) * (1. - t) * (1. - 0.181 * t));
            let ring = std::array::from_fn(|j| {
                let (s, c) = (TAU * j as f32 / SIDES as f32).sin_cos();
                let n = basis * c + across * s;
                self.bud(
                    joint,
                    n * size,
                    n + axis * 0.136,
                    [0.311 * c + 0.236 * s + joint.p.x, t + joint.p.z],
                    0.,
                )
            });
            if let Some(last) = previous {
                let edge = last.into_iter().zip(ring);
                for ((a, b), (c, d)) in edge.clone().zip(edge.cycle().skip(1)) {
                    self.quad(a, c, d, b);
                }
            }
            previous = Some(ring);
        }
    }

    fn blade(&mut self, root: Node, along: Vec3, side: Vec3, shoulder: f32, kind: f32) {
        // The midrib arches up. Two differently inclined margins meet it,
        // catching the light separately as the camera passes underneath.
        let n = along.cross(side).normalize();
        let radius = side.length();
        let forward = along.normalize();
        let bias = kind.fract() - 0.5;
        let mut point = |u: f32, v: f32, lift: f32| {
            let normal = n + forward * (0.784 * v - 0.36) - side * (0.549 * u / radius);
            let roll = lift + bias * (0.31 * u - 0.941 * v * v);
            let d = along * v + side * (u + bias * 0.28 * v * v) + n * (roll * radius);
            self.bud(root, d, normal, [u, v], kind)
        };
        let base = point(0., 0., 0.);
        let mid = point(0., 0.496, 0.193);
        let tip = point(0., 1., -0.39);
        // The narrow blades share their two margins with the midrib.
        // Both sides still rise from the crease, even when seen from below.
        if kind >= 16. {
            let a = point(-1.688, shoulder + 0.152, 0.677);
            let b = point(1.678, shoulder + 0.134, 0.559);
            self.indices
                .extend([base, mid, b, b, mid, tip, tip, mid, a, a, mid, base]);
            return;
        }
        let left = point(-1.207, shoulder, 0.648);
        let right = point(1.207, shoulder + 0.028, 0.539);
        let lobe = point(-0.969, 0.742, 0.214);
        let edge = point(0.988, 0.734, 0.278);
        self.indices.extend([
            base, mid, right, right, mid, edge, edge, mid, tip, tip, mid, lobe, lobe, mid, left,
            left, mid, base,
        ]);
    }

    fn petal(&mut self, center: Node, n: Vec3, dir: Vec3, kind: f32) {
        let side = n.cross(dir);
        let mut point = |u: f32, v: f32| {
            let lift = v * v * (0.18 + kind.fract() * 0.29) + u * u * 0.47;
            let d = dir * v + side * u + n * (lift * dir.length());
            let normal = n - (dir * (0.41 * v) + side * (0.81 * u)) / dir.length();
            self.bud(center, d, normal, [u, v], kind)
        };
        let core = point(0., 0.502);
        let rim = [
            (0., 0.),
            (0.398, 0.407),
            (0.481, 0.724),
            (0.302, 0.956),
            (0.114, 1.),
            (0., 0.948),
            (-0.127, 0.99),
            (-0.329, 0.91),
            (-0.482, 0.681),
            (-0.377, 0.381),
        ]
        .map(|(u, v)| point(u, v));
        for (&a, &b) in rim.iter().zip(rim.iter().cycle().skip(1)) {
            self.indices.extend([core, a, b]);
        }
    }
}

impl Growth {
    // A window-box geranium carries an umbel of five-petalled flowers.
    // Retire whole florets before their surrounding cluster takes over.
    fn blossom(&mut self) {
        self.length = 0.116;
        let root = Node {
            p: Vec3::NEG_Z * 0.436,
            bend: 0.,
        };
        let hub = Node::new(Vec3::NEG_Z * 0.109);
        self.main.stem::<5>(&[root, hub], 0.017, 0.617);
        for j in 0..30u16 {
            let azimuth = f32::from(j) * 2.399_963 + self.rng.range(-0.177, 0.181);
            let z = f32::from(j) * 0.05 - 0.478;
            let side = vec3(azimuth.cos(), azimuth.sin(), 0.);
            let axis = side * (1. - z * z).sqrt() + Vec3::Z * z;
            let tip = Node::new(axis * self.rng.range(0.237, 0.334));
            let bow = Node::new(hub.p.lerp(tip.p, 0.575) - Vec3::Z * 0.061);
            let secondary = j % 3 == 2;
            let n = (axis + Vec3::Z * 0.363).normalize();
            if j % 3 == 1 {
                self.spray(tip.p * 0.742, n, 24, azimuth);
            }
            let phase = self.rng.range(0., 0.999);
            let tag = 1. + f32::from(self.habit as u16) + phase + if secondary { 16. } else { 0. };
            self.main.stem::<3>(&[hub, bow, tip], 0.0061, 0.478);
            let mesh = if secondary {
                &mut self.fine
            } else {
                &mut self.main
            };
            let tangent = n.any_orthonormal_vector();
            for i in 0..5u16 {
                let turn = phase * TAU + f32::from(i) * (TAU / 5.);
                let axis = tangent * turn.cos() + n.cross(tangent) * turn.sin();
                mesh.petal(tip, n, axis * self.rng.range(0.086, 0.119), tag);
            }
        }
    }

    fn framework(&mut self, arms: u16, twigs: u16, nodes: u16) {
        let spruce = self.habit == Habit::Spruce;
        let bottom = if spruce {
            -0.411
        } else if self.habit == Habit::Shrub {
            -0.393
        } else {
            0.
        };
        let root = Node {
            p: Vec3::Z * bottom,
            bend: 0.,
        };
        let top = if spruce {
            Vec3::Z * 0.433
        } else {
            vec3(0.034, -0.029, 0.158)
        };
        let trunk = Branch::<6>::grow(root, Vec3::Z, top, vec3(-0.175, 0.119, 1.));
        self.main.stem::<6>(&trunk.0, 0.0167, 0.341);

        // A crooked central leader gives rise to a few large laterals.
        // Leave the lower half of an apple spur open underneath.
        let scaffolds: [Branch<6>; 5] = std::array::from_fn(|i| {
            if spruce {
                return trunk;
            }
            let t = (i as f32 + self.rng.range(0.056, 0.846)) * 0.186;
            let turn = i as f32 * 2.399_963 + self.rng.range(-0.333, 0.399);
            let side = vec3(turn.cos(), turn.sin(), 0.);
            let tangent = side.cross(Vec3::Z);
            let (origin, dir) = trunk.at(t);
            let aim = side * self.rng.range(0.119, 0.158) + Vec3::Z * (t * 0.162 - 0.059);
            let lift = self.rng.range(0.13, 0.411) + self.curl - self.sag * 0.172;
            let heel = dir * 0.487 + side + tangent * self.rng.range(-0.773, 0.617);
            let branch = Branch::grow(origin, heel, aim, side + Vec3::Z * lift);
            self.main.stem::<5>(&branch.0, 0.00862, 0.381);
            branch
        });
        for i in 0..arms {
            let t = (f32::from(i) + 0.5) / f32::from(arms);
            let turn = f32::from(i) * 2.399_963 + self.rng.range(-0.297, 0.283);
            let radial = vec3(turn.cos(), turn.sin(), 0.);
            if spruce {
                let (base, tangent) = trunk.at(0.057 + 0.912 * t);
                self.arm(
                    base,
                    tangent,
                    radial,
                    0.411 * (1. - 0.851 * t),
                    twigs,
                    nodes,
                );
            } else {
                let z = 1.821 * t - 0.855;
                let axis = radial * (1. - z * z).sqrt() + Vec3::Z * z;
                let guide = scaffolds
                    .iter()
                    .max_by(|a, b| {
                        let score = |branch: &Branch<6>| branch.at(1.).0.p.dot(axis);
                        score(a).total_cmp(&score(b))
                    })
                    .unwrap_or_else(|| unreachable!("five scaffold branches"));
                let at = (f32::from(i % 5) + self.rng.range(0.15, 0.894)) * 0.157 + 0.168;
                let (base, tangent) = guide.at(at);
                let reach = self.rng.range(0.309, 0.423);
                self.arm(base, tangent, axis, reach, twigs, nodes);
            }
        }
    }

    fn arm(&mut self, base: Node, tangent: Vec3, axis: Vec3, reach: f32, twigs: u16, nodes: u16) {
        let spruce = self.habit == Habit::Spruce;
        let heel = if spruce { base.p } else { Vec3::ZERO };
        let side = axis.cross(Vec3::Z).normalize();
        let lift = axis.cross(side);
        let cant = self.rng.range(-0.293, 0.278);
        let tip = heel + (axis + side * cant) * (reach * self.rng.range(0.629, 0.836));
        let aim = (tip - base.p).normalize();
        let pitch = Vec3::Z * (self.curl - self.sag * 0.456);
        let arm = Branch::<7>::grow(base, aim * 0.643 + tangent, tip, axis + pitch - side * cant);
        self.main.stem::<5>(&arm.0, 0.00431, 0.298);
        let phase = self.rng.range(0., TAU);
        let groups = twigs.div_ceil(3);
        for j in 0..groups {
            let t = (f32::from(j) + self.rng.range(0.241, 0.924)) / f32::from(groups);
            let (start, dir) = arm.at(0.235 + 0.76 * t);
            let turn = phase + f32::from(j) * 2.61 + self.rng.range(-0.373, 0.332);
            let spread = if spruce {
                reach * 0.425
            } else {
                self.rng.range(0.107, 0.174)
            };
            let out = side * turn.cos() + lift * turn.sin();
            let cluster = heel + axis * (reach * (0.627 + 0.413 * t)) + out * (spread * 0.764);
            let end = (cluster + pitch * spread * 0.471).clamp_length_max(0.418);
            let lobe = Branch::<5>::grow(start, dir + out * 0.613, end, axis + out * 0.789 + pitch);
            self.main.stem::<4>(&lobe.0, 0.00247, 0.279);

            let count = twigs / groups + u16::from(j < twigs % groups);
            let mut center = Vec3::ZERO;
            let mut direction = Vec3::ZERO;
            let phase = self.rng.range(0., TAU);
            for k in 0..count {
                let t = (f32::from(k) + self.rng.range(0.199, 0.873)) / f32::from(count);
                let (origin, dir) = lobe.at(0.191 + t * 0.807);
                let angle = phase + f32::from(k) * 2.464 + self.rng.range(-0.371, 0.374);
                let lateral = side * angle.cos() + lift * angle.sin();
                let next = axis * (0.244 + 0.306 * t) + out * 0.316 + lateral * 0.824;
                let weight = Vec3::Z * (self.curl - self.sag * 0.919);
                let span = self.rng.range(0.582, 1.168) * spread;
                let aim = origin.p + (next.normalize() + weight * 0.648) * span;
                let tip = aim.clamp_length_max(0.509 - self.length * 0.947);
                let root = dir + next * 0.596;
                let head = next + lateral * 0.253 + weight;
                let twig = Branch::<4>::grow(origin, root, tip, head);
                self.main.stem::<3>(&twig.0, 0.00133, 0.179);
                self.shoot(&twig, nodes);
                center += twig.at(0.63).0.p;
                direction += tip - origin.p;
            }
            let center = center / f32::from(count);
            let normal = (direction.normalize_or_zero() + out * 0.558).normalize();
            self.spray(center, normal, count * nodes, turn + TAU);
        }
    }

    fn spray(&mut self, center: Vec3, axis: Vec3, nodes: u16, turn: f32) {
        let phase = (turn / TAU).fract();
        let kind = 33. + f32::from(self.habit as u16) + phase * 0.999;
        let area = self.width * f32::from(nodes);
        let extent = match self.habit {
            Habit::Willow | Habit::Pine => 0.548,
            Habit::Birch => 0.483,
            Habit::Apple
            | Habit::Broadleaf
            | Habit::Oak
            | Habit::Shrub
            | Habit::Spruce
            | Habit::Blossom => 0.502,
        };
        // A denser shoot overlaps its neighbours more in projection.
        let overlap = 1. + f32::from(nodes.saturating_sub(35)) * 0.0021;
        let radius = self.length * area.sqrt() * extent * overlap;
        let across = axis.any_orthonormal_vector();
        let side = across * turn.cos() + axis.cross(across) * turn.sin();
        let center = Node::new(center);
        for (tangent, sign) in [(side, -1.), (axis.cross(side), 1.)] {
            let normal = axis.cross(tangent);
            let width = tangent * radius;
            let stem = (axis + normal * (sign * 0.362)) * (radius * 1.157);
            let mut point = |x: f32, y: f32| {
                let along = y * 2. - 1.;
                let warp = normal * (radius * (x * along * 0.277 + 0.228 * sign));
                let delta = stem * along + width * (x * (1. - 0.193 * y)) + warp;
                let p = (center.p + delta).clamp_length_max(0.537);
                let n = normal + tangent * (x * 0.438) + axis * (0.193 * along);
                self.sprays.bud(center, p - center.p, n, [x, y], kind)
            };
            let (a, b, c, d) = (point(-1., 0.), point(1., 0.), point(1., 1.), point(-1., 1.));
            self.sprays.quad(a, b, c, d);
        }
    }

    fn shoot(&mut self, twig: &Branch<4>, nodes: u16) {
        let mut turn = self.rng.range(0., TAU);
        let step = match self.habit {
            Habit::Pine | Habit::Spruce => 2.399_963,
            Habit::Apple | Habit::Oak => 2.772,
            Habit::Broadleaf | Habit::Birch | Habit::Willow | Habit::Shrub | Habit::Blossom => {
                3.072
            }
        };
        let shoulder = match self.habit {
            Habit::Birch => 0.281,
            Habit::Oak | Habit::Willow => 0.375,
            Habit::Apple
            | Habit::Broadleaf
            | Habit::Shrub
            | Habit::Spruce
            | Habit::Pine
            | Habit::Blossom => 0.34,
        };
        let mut u = twig.at(0.).1.any_orthonormal_vector();
        for node in 0..nodes {
            let t = (f32::from(node) + self.rng.range(0.1, 0.89)) / f32::from(nodes);
            let (root, axis) = twig.at(0.109 + t * 0.891);
            u = u
                .reject_from_normalized(axis)
                .try_normalize()
                .unwrap_or_else(|| axis.any_orthonormal_vector());
            let v = axis.cross(u);
            turn += step + self.rng.range(-0.344, 0.331);
            let radial = u * turn.cos() + v * turn.sin();
            let lateral = axis.cross(radial);
            let length = self.length * self.rng.range(0.747, 1.259) * (1. - 0.079 * t);
            // Reserve space for the projected area of two shed siblings.
            let length = length.min((self.radius - root.p.length()) * 0.615);
            let growth = self.rng.range(0.17, 0.613) + t * 0.517;
            let dir = (radial + axis * growth - Vec3::Z * self.sag).normalize();
            let twist = self.rng.range(-0.631, 0.632);
            let side = (lateral + dir.cross(lateral) * twist)
                .reject_from_normalized(dir)
                .normalize();
            let primary = node % 3 == 0;
            let kind = 1.
                + f32::from(self.habit as u16)
                + self.rng.range(0., 0.999)
                + if primary { 0. } else { 16. };
            let mesh = if primary {
                &mut self.main
            } else {
                &mut self.fine
            };
            mesh.blade(
                root,
                dir * length,
                side * (length * self.width),
                shoulder,
                kind,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flower_heads_thin_by_whole_florets() {
        let mut mesh = Profiles::default();
        mesh.sprigs(Habit::Blossom, Spread::Shoot);
        let mut heads = std::collections::BTreeMap::new();
        for v in &mesh.vertices {
            if v.normal == [0.; 3] && (1.0..32.).contains(&v.bevel[3]) {
                let key = (v.position.map(f32::to_bits), v.bevel[3].to_bits());
                *heads.entry(key).or_insert(0_u16) += 1;
            }
        }
        assert_eq!(heads.len(), 30);
        assert!(heads.values().all(|count| *count == 5));
    }

    #[test]
    fn nested_levels_keep_their_roots_and_fit_the_culling_ellipsoid() {
        for habit in Habit::ALL {
            for span in [0.5, 1.5, 3., 5., 9.] {
                let mut mesh = Profiles::default();
                let spread = Spread::for_span(span);
                let [mid, far] = mesh.sprigs(habit, spread);
                assert!(far > 0 && far < mid && mid < mesh.index_count());
                assert!(mesh.vertices.len() <= usize::from(u16::MAX));
                for (vertex, i) in mesh.vertices.iter().zip(0_u16..) {
                    let tag = vertex.bevel[3];
                    let scale = if (1.0..16.).contains(&tag) { 1.49 } else { 1. };
                    let at =
                        Vec3::from_array(vertex.position) + Vec3::from_array(vertex.normal) * scale;
                    assert!(
                        at.length() <= spread.radius(),
                        "{habit:?} {spread:?} {i} {at:?}"
                    );
                }
                for (&index, i) in mesh.indices.iter().zip(0_u32..) {
                    let vertex = mesh.vertices.get(usize::from(index));
                    assert!(vertex.is_some_and(|v| {
                        let code = v.bevel[3];
                        if i < far {
                            (32.0..48.).contains(&code)
                        } else if i < mid {
                            code < 16.
                        } else {
                            (16.0..32.).contains(&code)
                        }
                    }));
                }
            }
        }
    }

    #[test]
    fn gusts_keep_petioles_on_the_bending_shoot() -> Result<(), &'static str> {
        let mut mesh = Profiles::default();
        mesh.sprigs(Habit::Apple, Spread::Small);
        let joint = |v: &Vertex| Node {
            p: Vec3::from_array(v.position),
            bend: (v.bevel[3] * 256.).fract(),
        };
        let mut stems = Vec::new();
        for &[a, _, b] in mesh.indices.as_chunks::<3>().0 {
            let at = |i| mesh.vertices.get(usize::from(i)).ok_or("missing vertex");
            let (a, b) = (at(a)?, at(b)?);
            if a.bevel[3] < 1. && a.position != b.position {
                stems.push((joint(a), joint(b)));
            }
        }
        let mut count = 0;
        for v in &mesh.vertices {
            if v.normal != [0.; 3] || !(1.0..32.).contains(&v.bevel[3]) {
                continue;
            }
            let root = joint(v);
            assert!(stems.iter().any(|&(a, b)| {
                let d = b.p - a.p;
                let t = (root.p - a.p).dot(d) / d.length_squared();
                let anchor = a.lerp(b, t.clamp(0., 1.));
                root.p.distance(anchor.p) < 0.00001 && (root.bend - anchor.bend).abs() < 0.001
            }));
            count += 1;
        }
        assert!(count > 650);
        Ok(())
    }
}
