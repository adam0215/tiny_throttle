//! A closed, shaded heart with an open fringe. Silhouettes, gaps, sun and
//! reflected profiles come from the same geometry, including at grazing angles.
//! The tips shared by both resolutions keep the outline stable on a fast pass.
use super::{Profiles, Vec3, Vertex};
use glam::vec3;
use std::f32::consts::TAU;

fn shoot(i: u16, count: u16) -> Vec3 {
    let z = (f32::from(i) + 0.5) * 2. / f32::from(count) - 1.;
    let (sin, cos) = (2.399_963 * f32::from(i)).sin_cos();
    let radius = (1. - z * z).sqrt();
    vec3(cos * radius, sin * radius, z)
}

impl Profiles {
    /// Interrupted fluting and irregular rings catch a narrow rim light.
    /// Both ends keep their axis so adjoining branches meet across LODs.
    pub(super) fn bough(&mut self, near: bool) {
        let (sides, rings) = if near { (12u16, 5u16) } else { (6, 2) };
        let mut previous = Vec::new();
        for index in 0..=rings {
            let t = f32::from(index) / f32::from(rings);
            let bow = 4. * t * (1. - t);
            let center = vec3(0.046 * bow, 0.032 * (t * TAU).sin(), t - 0.5);
            let mut ring = Vec::new();
            for i in 0..sides {
                let u = TAU * f32::from(i) / f32::from(sides) + t * 0.117;
                let axis = vec3(u.cos(), u.sin(), 0.);
                let furrow = (u * 5. + t * 2.67).sin();
                let radius = 0.471 - 0.219 * t + 0.028 * furrow;
                let normal = axis + Vec3::Z * 0.127 + axis.cross(Vec3::Z) * (furrow * 0.263);
                ring.push(self.vertex(Vertex::new(center + axis * radius, normal.normalize())));
            }
            if index == 0 || index == rings {
                let dir = Vec3::Z * (t * 2. - 1.);
                let cap = self.vertex(Vertex::new(center, dir));
                for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                    self.indices
                        .extend(if index == 0 { [cap, b, a] } else { [cap, a, b] });
                }
            }
            for ((&a, &b), (&c, &d)) in previous
                .iter()
                .zip(previous.iter().cycle().skip(1))
                .zip(ring.iter().zip(ring.iter().cycle().skip(1)))
            {
                self.quad(a, b, d, c);
            }
            previous = ring;
        }
    }

    // Use the vertex occlusion channel shared with imported assets. Light
    // reaches the terminal buds more easily than the interior of a crown.
    fn leaflet(&mut self, p: Vec3, n: Vec3, exposure: f32, uv_layer: Vec3) -> u16 {
        let mut v = Vertex::new(p, n.normalize());
        v.bevel = uv_layer.extend(2. + exposure).to_array();
        self.vertex(v)
    }

    fn outward(&mut self, a: u16, b: u16, c: u16) {
        let [p, q, r] = [a, b, c].map(|i| {
            let Some(v) = self.vertices.get(usize::from(i)) else {
                unreachable!()
            };
            Vec3::from_array(v.position)
        });
        if (q - p).cross(r - p).dot(p) < 0. {
            self.indices.extend([a, c, b]);
        } else {
            self.indices.extend([a, b, c]);
        }
    }

    pub(super) fn leaves(&mut self, near: bool) {
        let first = self.vertices.len();
        self.sphere(6);
        for vertex in self.vertices.iter_mut().skip(first) {
            let v = Vec3::from_array(vertex.normal);
            let folds = (v.x * 17. + v.y * 23. + v.z * 16.).cos();
            let radius = if near { 0.249 } else { 0.285 };
            vertex.position = (v * (radius + 0.067 * folds)).into();
            vertex.bevel[3] = if near { 2.744 } else { 2.846 };
        }

        // Two interlaced spirals. Omit the interior shoots in the reduced
        // profile, widening the remaining leaves to retain projected area.
        for i in 0..48u16 {
            if !near && i % 3 != 0 {
                continue;
            }
            let seed = f32::from(i);
            let axis = shoot(i, 48);
            let (sin, cos) = (seed * 7.526).sin_cos();
            let tangent = axis.any_orthonormal_vector();
            let along = tangent * sin + axis.cross(tangent) * cos;
            let across = axis.cross(along);
            let lobe = (axis.dot(vec3(5.11, 2.4, -3.87))).cos();
            let reach = 0.372 + 0.047 * lobe + 0.032 * cos;
            let stem = axis * 0.194 - along * 0.117;
            let drift = along * (0.157 + 0.043 * seed.cos());
            let end = axis * reach + drift;
            let mid = axis * (reach - 0.055) + drift * 0.137;
            let spread = across * if near { 0.181 + 0.026 * sin } else { 0.229 };
            let normal = axis - along * 0.44 + Vec3::Z * 0.17;
            let light = 1. + 0.137 * (seed * 32.741).sin();
            let anchor = self.leaflet(stem, axis, 0.657, vec3(0.5, 0., 5.));
            let left = self.leaflet(
                mid - spread,
                normal - across * 0.57,
                light * 0.91,
                vec3(0., 0.5, 5.),
            );
            let right = self.leaflet(
                mid + spread,
                normal + across * 0.51,
                light,
                vec3(1., 0.5, 5.),
            );
            let tip = self.leaflet(end, axis + along * 0.52, light * 1.122, vec3(0.5, 1., 5.));
            self.outward(anchor, left, tip);
            self.outward(anchor, tip, right);
        }
    }

    pub(super) fn needles(&mut self, near: bool) {
        // Each whorl has its own pitch and off-centre points of growth. Deep
        // overlapping skirts keep the understorey dark from below.
        for tier in 0..6u16 {
            let t = f32::from(tier) / 6.;
            let base = -0.423 + t * 0.909;
            let apex = (base + 0.343 - 0.136 * t).min(0.5);
            let radius = 0.425 * (1. - t * 0.871);
            let phase = t * 9.378;
            let count: u16 = if near { 18 } else { 6 };
            let tip = self.leaflet(Vec3::Z * apex, Vec3::Z, 1.05, vec3(0.5, 0., 6.));
            let base_vertex = self.leaflet(Vec3::Z * base, Vec3::NEG_Z, 0.59, vec3(0.5, 0., 6.));
            let mut skirt = Vec::new();
            for i in 0..count {
                let yaw = phase + TAU * f32::from(i) / f32::from(count);
                let axis = vec3(yaw.cos(), yaw.sin(), 0.);
                let wave = (yaw * 21.174).sin();
                let stub = near && i % 3 != 0;
                let span = radius * (if stub { 0.57 } else { 0.958 } + 0.137 * wave);
                let height = base + (if stub { 0.058 } else { -0.026 } + wave * 0.044) * (1. - t);
                let p = axis * span + Vec3::Z * height;
                let n = axis + Vec3::Z * (0.313 + 0.355 * wave);
                skirt.push(self.leaflet(
                    p,
                    n,
                    if stub { 0.781 } else { 1.07 + wave * 0.12 },
                    vec3(f32::from(i % 2), 1., 6.),
                ));
            }
            for (&a, &b) in skirt.iter().zip(skirt.iter().cycle().skip(1)) {
                self.indices.extend([tip, a, b, base_vertex, b, a]);
            }
        }
    }
}
