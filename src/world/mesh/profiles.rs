//! Indexed unit profiles. Build once per level, share between all instances.
use super::{Shape, Vertex};
use glam::Vec3;
use std::ops::Range;

#[derive(Default)]
pub(super) struct Profiles {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
}

impl Profiles {
    pub(super) fn profile(&mut self, shape: Shape, near: bool) -> Range<u32> {
        let start = self.index_count();
        let first = self.vertices.len();
        match shape {
            Shape::Block => self.block(near),
            Shape::Cylinder => self.cylinder(if near { 20 } else { 8 }),
            Shape::Sphere => self.sphere(if near { 56 } else { 16 }),
        }
        if !near {
            // Reserve negative w for the inspector. Only positive w deforms the profile.
            for vertex in self.vertices.iter_mut().skip(first) {
                vertex.bevel[3] = -1.;
            }
        }
        start..self.index_count()
    }

    fn index_count(&self) -> u32 {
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

    // Each face owns four vertices. Bevel triangles reuse those same vertices,
    // preserving flat faces and interpolating normals only across the chamfer.
    fn block(&mut self, bevel: bool) {
        let mut corners = Vec::with_capacity(24);
        for (u, v) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] {
            for sign in [-1., 1.] {
                let v = v * sign;
                let n = u.cross(v);
                let [a, b, c, d] = [n - u - v, n + u - v, n + u + v, n - u + v].map(|corner| {
                    let mut vertex = Vertex::new(corner * 0.5, n);
                    if bevel {
                        vertex.bevel = (n - corner).extend(1.).to_array();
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
        let id = |corner: Vec3, n: Vec3| {
            corners
                .iter()
                .find(|&&(p, f, _)| p == corner && f == n)
                .map(|&(_, _, i)| i)
                .unwrap_or_else(|| unreachable!("missing cube corner"))
        };
        for (u, v) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] {
            for sx in [-1., 1.] {
                for sy in [-1., 1.] {
                    let a = u * sx;
                    let b = v * sy;
                    let tangent = a.cross(b);
                    let lo = a + b - tangent;
                    let hi = a + b + tangent;
                    self.quad(id(lo, a), id(lo, b), id(hi, b), id(hi, a));
                }
            }
        }
        for sx in [-1., 1.] {
            for sy in [-1., 1.] {
                for sz in [-1., 1.] {
                    let p = Vec3::new(sx, sy, sz);
                    let x = id(p, Vec3::X * sx);
                    let y = id(p, Vec3::Y * sy);
                    let z = id(p, Vec3::Z * sz);
                    self.indices.extend(if sx * sy * sz > 0. {
                        [x, y, z]
                    } else {
                        [x, z, y]
                    });
                }
            }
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
    fn all_profiles_have_outward_non_degenerate_triangles() {
        for shape in [Shape::Block, Shape::Cylinder, Shape::Sphere] {
            for near in [true, false] {
                let mut mesh = Profiles::default();
                mesh.profile(shape, near);
                let (faces, rest) = mesh.indices.as_chunks::<3>();
                assert!(rest.is_empty() && !faces.is_empty());
                for face in faces {
                    let [a, b, c] = face.map(|id| {
                        let Some(v) = mesh.vertices.get(usize::from(id)) else {
                            unreachable!()
                        };
                        Vec3::from_array(v.position)
                            + Vec3::from_array([v.bevel[0], v.bevel[1], v.bevel[2]]) * 0.03
                    });
                    assert!((b - a).cross(c - a).dot(a) > 0.);
                }
            }
        }
    }
}
