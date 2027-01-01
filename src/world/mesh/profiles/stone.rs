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
    pub(in crate::world::mesh) fn stone(&mut self, form: Stone, steps: u16) {
        let coord = |i| f32::from(i * 2) / f32::from(steps) - 1.;
        for (u, v) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] {
            for sign in [-1., 1.] {
                let v = sign * v;
                let axis = u.cross(v);
                for y in 0..=steps {
                    for x in 0..=steps {
                        let ray = axis + u * coord(x) + v * coord(y);
                        let d = self.vertex(form.vertex(ray));
                        if x > 0 && y > 0 {
                            let a = d - steps - 2;
                            self.quad(a, a + 1, d, d - 1);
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
