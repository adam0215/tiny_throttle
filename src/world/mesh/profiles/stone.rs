//! A radial section through the intersection of several joint planes.
//! Both mesh levels and the collision columns sample this same solid.
use super::{Profiles, Vertex};
use crate::world::mesh::Stone;
use glam::{Vec3, vec3};

fn blend(a: f32, b: f32, width: f32) -> f32 {
    let edge = (width - (a - b).abs()).max(0.);
    a.max(b) + 0.25 * edge * edge / width
}

impl Stone {
    // All terms scale with |p|. Dividing a ray by this gauge therefore
    // puts it on the unit surface, including along shared cube edges.
    fn gauge(self, p: Vec3) -> f32 {
        let (rounding, dip, cut, roll) = match self {
            Self::Skerry => (0.37, 0.238, 0.54, 0.88),
            Self::Plucked => (0.157, -0.153, 0.76, 0.755),
            Self::Boulder => (0.42, 0.067, 0.52, 0.91),
            Self::Rubble => (0.19, -0.11, 0.60, 0.68),
        };
        let r = p.length();
        if r == 0. {
            return 0.;
        }
        let k = r * rounding;
        let mut d = blend(p.x.abs(), p.y.abs(), k);
        d = blend(d, p.z.abs(), k);
        // Sloping roof and two oblique cuts. A steeper, narrower fillet
        // survives on the lee side where the ice tore away a block.
        d = blend(d, p.z + dip * p.x - 0.092 * p.y, k * 0.69);
        d = blend(d, p.dot(vec3(-0.74, cut, 0.32)), k * 0.7);
        d = blend(d, p.dot(vec3(0.65, -0.46, 0.56)), k * 0.38);
        blend(d, roll * r, k * 0.55)
    }

    pub(in crate::world) fn gradient(self, p: Vec3) -> Vec3 {
        let diff = |axis: Vec3| self.gauge(p + axis) - self.gauge(p - axis);
        let h = 0.002;
        vec3(diff(Vec3::X * h), diff(Vec3::Y * h), diff(Vec3::Z * h))
    }

    fn vertex(self, ray: Vec3) -> Vertex {
        let p = ray * (0.5 / self.gauge(ray));
        Vertex::new(p, self.gradient(p).normalize())
    }

    /// Intersect a column through the rock in local half extents.
    pub(in crate::world) fn cap(self, x: f32, y: f32, sign: f32) -> f32 {
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..8 {
            let z = 0.5 * (lo + hi);
            if self.gauge(vec3(x, y, z * sign)) > 1. {
                hi = z;
            } else {
                lo = z;
            }
        }
        sign * lo
    }
}

impl Profiles {
    fn stone_point(&self, index: u16) -> Vec3 {
        let Some(v) = self.vertices.get(usize::from(index)) else {
            unreachable!("missing rock vertex")
        };
        Vec3::from_array(v.position)
    }

    pub(in crate::world::mesh) fn stone(&mut self, form: Stone, steps: u16) {
        // Concentrate samples at narrow fillets. The cubic fixes both ends
        // and the pole, so neighbouring faces still share every edge.
        let coord = |i| {
            let t = f32::from(i * 2) / f32::from(steps) - 1.;
            match form {
                Stone::Plucked | Stone::Rubble => t + t * (1. - t * t) * 0.125,
                Stone::Skerry | Stone::Boulder => t,
            }
        };
        for (u, v) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] {
            for sign in [-1., 1.] {
                let v = sign * v;
                let axis = u.cross(v);
                for y in 0..=steps {
                    for x in 0..=steps {
                        let ray = axis + u * coord(x) + v * coord(y);
                        let c = self.vertex(form.vertex(ray));
                        if x > 0 && y > 0 {
                            let a = c - steps - 2;
                            let (b, d) = (a + 1, c - 1);
                            // The outer chord keeps the lip of an oblique cut.
                            let [p, q, r, s] = [a, b, c, d].map(|i| self.stone_point(i));
                            if form.gauge(p + r) >= form.gauge(q + s) {
                                self.quad(a, b, c, d);
                            } else {
                                self.quad(b, c, d, a);
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chords_track_the_solid_at_every_detail_level() {
        for form in Stone::ALL {
            for (steps, limit) in [(8, 0.03), (4, 0.07), (2, 0.14)] {
                let mut mesh = Profiles::default();
                mesh.stone(form, steps);
                for face in mesh.indices.as_chunks::<3>().0 {
                    let [a, b, c] = face.map(|i| mesh.stone_point(i));
                    // Twice the edge midpoint is in the gauge's unit frame.
                    for mid in [a + b, b + c, c + a] {
                        let deficit = 1. - form.gauge(mid);
                        assert!(
                            (-0.00001..limit).contains(&deficit),
                            "{form:?} {steps} {deficit}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn each_ray_ends_on_the_same_solid_at_both_resolutions() {
        for form in Stone::ALL {
            for axis in [Vec3::X, Vec3::Y, Vec3::Z, Vec3::ONE, vec3(-1., 0.25, 0.75)] {
                let p = Vec3::from_array(form.vertex(axis).position);
                assert!((form.gauge(2. * p) - 1.).abs() < 1e-5);
                assert!(p.distance(Vec3::from_array(form.vertex(axis * 7.).position)) < 1e-5);
            }
            assert!(form.cap(0., 0., 1.) > 0.9);
            assert!(form.cap(0., 0., -1.) < -0.9);
            assert!(form.cap(-0.92, 0.92, 1.) == 0.);
        }
    }
}
