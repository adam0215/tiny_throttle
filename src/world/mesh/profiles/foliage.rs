//! A closed, shaded heart with an open fringe. Silhouettes, gaps, sun and
//! reflected profiles come from the same geometry, including at grazing angles.
//! The tips shared by both resolutions keep the outline stable on a fast pass.
use super::{Profiles, SPRAY_RANGE, Vec3, Vertex};
use glam::vec3;
use std::f32::consts::TAU;

fn shoot(i: u16, count: u16) -> Vec3 {
    let z = (f32::from(i) + 0.5) * 2. / f32::from(count) - 1.;
    let (sin, cos) = (2.399_963 * f32::from(i)).sin_cos();
    let radius = (1. - z * z).sqrt();
    vec3(cos * radius, sin * radius, z)
}

impl Profiles {
    /// The depth-only atlas cannot sample per-pixel coverage. Keep the
    /// broadleaf sprays and primary spruce whorls. Sunlight reaches the
    /// ground through the remaining gaps from any view.
    pub(in crate::world::mesh) fn canopy_shadow(
        &mut self,
        full: &(std::ops::Range<u32>, i32),
    ) -> std::ops::Range<u32> {
        let (range, base) = full;
        let base = usize::try_from(*base).unwrap_or_else(|_| unreachable!("positive base vertex"));
        let start = self.index_count();
        let triangles = self
            .indices
            .get(range.start as usize..range.end as usize)
            .unwrap_or_else(|| unreachable!("uploaded profile"))
            .as_chunks::<3>()
            .0;
        let mut depth = Vec::with_capacity(triangles.len() * 3);
        for triangle in triangles {
            let layer = self
                .vertices
                .get(base + usize::from(triangle[0]))
                .unwrap_or_else(|| unreachable!("local foliage index"))
                .bevel[2];
            if layer > 0. && layer != spray(6., true) {
                depth.extend(*triangle);
            }
        }
        self.indices.extend(depth);
        start..self.index_count()
    }

    /// Interrupted fluting and irregular rings catch a narrow rim light.
    /// Both ends keep their axis so adjoining branches meet across LODs.
    pub(super) fn bough(&mut self, near: bool) {
        let (sides, rings) = if near { (16u16, 7u16) } else { (8, 2) };
        self.wood(sides, rings);
    }
    pub(in crate::world::mesh) fn twig(&mut self) {
        self.wood(5, 1);
        for vertex in &mut self.vertices {
            vertex.bevel[3] *= -1.;
        }
    }
    fn wood(&mut self, sides: u16, rings: u16) {
        let mut previous = Vec::new();
        for index in 0..=rings {
            let t = f32::from(index) / f32::from(rings);
            let bow = 4. * t * (1. - t);
            let center = vec3(0.064 * bow, 0.036 * (t * TAU).sin(), t - 0.5);
            let mut ring = Vec::new();
            // The final point shares its position and normal with the first
            // but carries the full wrap so anisotropic filtering sees a
            // continuous gradient across the bark seam.
            for i in 0..=sides {
                let u = TAU * f32::from(i % sides) / f32::from(sides) + t * 0.224;
                let axis = vec3(u.cos(), u.sin(), 0.);
                let furrow = (u * 5. + t * 2.67).sin();
                let grain = (u * 3. - t * 1.611).sin();
                let flare = 0.029 * (1. - t).powi(5);
                let radius = 0.427 - 0.153 * t + flare + 0.021 * furrow + 0.018 * grain;
                let normal = axis
                    + Vec3::Z * (0.157 + 2.7 * flare)
                    + axis.cross(Vec3::Z) * (furrow * 0.135 + grain * 0.061);
                let shade = 1.032 + furrow * 0.053 + grain * 0.081;
                let uv = vec3(f32::from(i) / f32::from(sides), t, 11.);
                ring.push(self.leaflet(center + axis * radius, normal, shade, uv));
            }
            if index == 0 || index == rings {
                let dir = Vec3::Z * (t * 2. - 1.);
                let cap = self.leaflet(center, dir, 0.804, vec3(0.5, t, 11.));
                for &[a, b] in ring.array_windows() {
                    self.indices
                        .extend(if index == 0 { [cap, b, a] } else { [cap, a, b] });
                }
            }
            for (&[a, b], &[c, d]) in previous.array_windows().zip(ring.array_windows()) {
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
            vertex.position = (v * (0.251 + 0.067 * folds)).into();
            vertex.bevel[3] = 2.797;
        }

        // Keep all 16 primary sprays in both profiles. Alternating the
        // secondary shoots between their neighbours preserves gaps and
        // about 40% projected coverage at the handoff from real shoots.
        for i in 0..48u16 {
            let secondary = i % 3 != 0;
            let layer = spray(5., secondary);
            if secondary && (!near || i % 2 == 0) {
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
            let spread = across
                * if secondary {
                    0.137 + 0.021 * sin
                } else {
                    0.219
                };
            let normal = axis - along * 0.44 + Vec3::Z * 0.17;
            let light = 1. + 0.137 * (seed * 32.741).sin();
            let anchor = self.leaflet(stem, axis, 0.657, vec3(0.5, 0., layer));
            let left = self.leaflet(
                mid - spread,
                normal - across * 0.57,
                light * 0.91,
                vec3(0., 0.5, layer),
            );
            let right = self.leaflet(
                mid + spread,
                normal + across * 0.51,
                light,
                vec3(1., 0.5, layer),
            );
            let tip = self.leaflet(
                end,
                axis + along * 0.52,
                light * 1.122,
                vec3(0.5, 1., layer),
            );
            self.outward(anchor, left, tip);
            self.outward(anchor, tip, right);
        }
    }

    pub(super) fn needles(&mut self, near: bool) {
        // Keep six uneven primary whorls. Shorter, offset second-growth
        // branches fill in the gaps only when they can be resolved.
        for tier in 0..6u16 {
            let t = f32::from(tier) / 6.;
            self.whorl(t, false);
            if near && matches!(tier, 1 | 3) {
                self.whorl(t + 0.091, true);
            }
        }
    }

    fn whorl(&mut self, t: f32, secondary: bool) {
        let layer = spray(6., secondary);
        let base = -0.417 + t * 0.913;
        let apex = (base + 0.335 - 0.13 * t).min(0.5);
        let radius = (if secondary { 0.397 } else { 0.427 }) * (1. - t * 0.871);
        let phase = t * 9.378;
        let tip = self.leaflet(Vec3::Z * apex, Vec3::Z, 1.05, vec3(0.5, 0., layer));
        let base_vertex = self.leaflet(
            Vec3::Z * (base + 0.013),
            Vec3::NEG_Z,
            0.49,
            vec3(0.5, 0., layer),
        );
        let skirt = [0_u16, 1, 2, 3, 4, 5].map(|i| {
            let yaw = phase + TAU * f32::from(i) / 6.;
            let axis = vec3(yaw.cos(), yaw.sin(), 0.);
            let wave = (yaw * 21.174).sin();
            let span = radius * (0.953 + 0.184 * wave);
            let height = base + (-0.027 + wave * 0.052) * (1. - t);
            let p = axis * span + Vec3::Z * height;
            let n = axis + Vec3::Z * (0.313 + 0.355 * wave);
            self.leaflet(p, n, 1.07 + wave * 0.12, vec3(f32::from(i % 2), 1., layer))
        });
        for (&a, &b) in skirt.iter().zip(skirt.iter().cycle().skip(1)) {
            self.indices.extend([tip, a, b, base_vertex, b, a]);
        }
    }
}

// The low three bits index the texture. A positive quotient marks geometry
// present in the detailed profile only, with the transition distance in widths.
fn spray(layer: f32, secondary: bool) -> f32 {
    layer + if secondary { 8. * SPRAY_RANGE } else { 0. }
}

#[cfg(test)]
mod tests {
    use super::super::Shape;
    use super::*;

    #[test]
    fn full_resolution_sun_keeps_the_same_branches_from_every_eye() {
        for (shape, faces) in [
            (Shape::Leaves(crate::world::foliage::Habit::Broadleaf), 64),
            (Shape::Needles, 72),
        ] {
            let mut profile = Profiles::default();
            let full = profile.profile(shape, true);
            let shadow = profile.canopy_shadow(&(full.clone(), 0));
            assert_eq!(shadow.start, full.end);
            assert_eq!(shadow.len(), faces * 3);
            let atlas = profile.indices.iter().skip(shadow.start as usize);
            for &index in atlas {
                assert!(
                    profile
                        .vertices
                        .get(usize::from(index))
                        .is_some_and(|v| v.bevel[2] > 0.)
                );
            }
        }
    }

    // Vertex fetch optimisation can reorder the streams. Compare the actual
    // triangles left on screen after the secondary sprays have faded.
    fn silhouette(shape: Shape, near: bool) -> Vec<[[u32; 10]; 3]> {
        let mut mesh = Profiles::default();
        mesh.profile(shape, near);
        let mut retained = Vec::new();
        for indices in mesh.indices.as_chunks::<3>().0 {
            let face = indices.map(|i| {
                let Some(v) = mesh.vertices.get(usize::from(i)) else {
                    unreachable!()
                };
                *v
            });
            let class = face.map(|v| v.bevel[2] >= 8.);
            assert!(class == [false; 3] || class == [true; 3]);
            if class[0] {
                assert!(near);
                continue;
            }
            let mut bits = face.map(|mut v| {
                v.bevel[3] = v.bevel[3].abs();
                bytemuck::cast::<Vertex, [u32; 10]>(v)
            });
            // Preserve winding while rotating to a canonical first vertex.
            let start = if bits[1] < bits[0] && bits[1] < bits[2] {
                1
            } else if bits[2] < bits[0] {
                2
            } else {
                0
            };
            bits.rotate_left(start);
            retained.push(bits);
        }
        retained.sort_unstable();
        retained
    }

    #[test]
    fn profile_change_preserves_every_silhouette_triangle_and_coverage_sample() {
        for shape in [
            Shape::Leaves(crate::world::foliage::Habit::Broadleaf),
            Shape::Needles,
        ] {
            let distant = silhouette(shape, false);
            assert!(distant.len() >= 48);
            assert_eq!(silhouette(shape, true), distant);
        }
    }
}
