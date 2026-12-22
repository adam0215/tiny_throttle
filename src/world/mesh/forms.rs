//! A surface is a stack of closed cross-sections, wound counterclockwise
//! when looking down its axis. Split rings where a machined edge changes normal.
use super::model::{Model, Point};
use glam::{Quat, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

pub(super) type Finish = [f32; 4];

#[derive(Default)]
pub(super) struct Builder {
    pub mesh: Model,
    pub rotor: [f32; 3],
}

impl Builder {
    fn index(&self) -> u32 {
        u32::try_from(self.mesh.vertices.len()).unwrap_or_default()
    }

    fn vertex(&mut self, p: Vec3, n: Vec3, finish: Finish) {
        self.mesh.vertices.push(Point {
            position: p.into(),
            normal: n.into(),
            finish,
            rotor: self.rotor,
        });
    }

    pub(super) fn loft(
        &mut self,
        sides: u16,
        spans: u16,
        paint: Finish,
        mut sample: impl FnMut(u16, u16) -> (Vec3, Vec3),
    ) {
        let stride = u32::from(sides);
        for j in 0..=spans {
            let start = self.index();
            for i in 0..sides {
                let (p, n) = sample(i, j);
                self.vertex(p, n, paint);
                if j > 0 {
                    let a = start + u32::from(i);
                    let b = start + u32::from((i + 1) % sides);
                    self.mesh
                        .indices
                        .extend([a - stride, b - stride, a, a, b - stride, b]);
                }
            }
        }
    }

    // Extrude a rounded outline with bevels on both faces.
    pub(super) fn slab(&mut self, p: Vec3, q: Quat, size: Vec3, r: f32, paint: Finish) {
        let half = size * 0.5;
        let radius = r.min(half.x.min(half.y));
        let bevel = (radius * 0.42).min(half.z * 0.65).min(0.65);
        let steps = if radius > 1.5 { 5 } else { 2 };
        let sides = 4 * (steps + 1);
        let rim = |i: u16| {
            let quadrant = i / (steps + 1);
            let theta =
                (f32::from(quadrant) + f32::from(i % (steps + 1)) / f32::from(steps)) * FRAC_PI_2;
            let n = vec3(theta.cos(), theta.sin(), 0.);
            let center = vec3(
                if quadrant == 0 || quadrant == 3 {
                    1.
                } else {
                    -1.
                },
                if quadrant < 2 { 1. } else { -1. },
                0.,
            ) * (half - Vec3::splat(radius));
            (center + n * radius, n)
        };
        self.loft(sides, 3, paint, |i, j| {
            let (pos, n) = rim(i);
            let side = if j < 2 { -1. } else { 1. };
            let edge = j == 0 || j == 3;
            let d = if edge { pos - n * bevel } else { pos };
            let z = side * if edge { half.z } else { half.z - bevel };
            let normal = if edge {
                (n + Vec3::Z * side).normalize()
            } else {
                n
            };
            (p + q * (d + Vec3::Z * z), q * normal)
        });
        for sign in [-1., 1.] {
            self.cap(
                sides,
                p + q * Vec3::Z * half.z * sign,
                q,
                sign,
                paint,
                |i| {
                    let (v, n) = rim(i);
                    v - n * bevel
                },
            );
        }
    }

    fn cap(
        &mut self,
        sides: u16,
        p: Vec3,
        q: Quat,
        sign: f32,
        paint: Finish,
        rim: impl Fn(u16) -> Vec3,
    ) {
        let center = self.index();
        let normal = q * Vec3::Z * sign;
        self.vertex(p, normal, paint);
        for i in 0..sides {
            self.vertex(p + q * rim(i), normal, paint);
            let a = center + 1 + u32::from(i);
            let b = center + 1 + u32::from((i + 1) % sides);
            self.mesh.indices.extend(if sign > 0. {
                [center, a, b]
            } else {
                [center, b, a]
            });
        }
    }

    pub(super) fn disc(&mut self, p: Vec3, q: Quat, r: f32, h: f32, paint: Finish) {
        self.turn(p, q, r, h, if r < 2. { 12 } else { 36 }, paint);
    }

    pub(super) fn turn(&mut self, p: Vec3, q: Quat, r: f32, h: f32, sides: u16, paint: Finish) {
        let bevel = (r * 0.13).min(h * 0.3).min(0.46);
        self.loft(sides, 3, paint, |i, j| {
            let up = Vec3::Z * if j < 2 { -1. } else { 1. };
            let n = radial(i, sides);
            let (v, n) = if j == 0 || j == 3 {
                (n * (r - bevel) + up * h * 0.5, (n + up).normalize())
            } else {
                (n * r + up * (h * 0.5 - bevel), n)
            };
            (p + q * v, q * n)
        });
        for sign in [-1., 1.] {
            self.cap(
                sides,
                p + q * Vec3::Z * sign * h * 0.5,
                q,
                sign,
                paint,
                |i| radial(i, sides) * (r - bevel),
            );
        }
    }

    pub(super) fn ring(&mut self, p: Vec3, q: Quat, outer: f32, inner: f32, h: f32, paint: Finish) {
        let b = (h * 0.27).min(0.38).min((outer - inner) * 0.32);
        self.loft(40, 8, paint, |i, j| {
            let n = radial(i, 40);
            let z = h * 0.5;
            let (r, t, normal) = match j {
                0 | 8 => (outer, -z + b, n),
                1 => (outer, z - b, n),
                2 => (outer - b, z, Vec3::Z),
                3 => (inner + b, z, Vec3::Z),
                4 => (inner, z - b, -n),
                5 => (inner, -z + b, -n),
                6 => (inner + b, -z, -Vec3::Z),
                _ => (outer - b, -z, -Vec3::Z),
            };
            (p + q * (n * r + Vec3::Z * t), q * normal)
        });
    }

    pub(super) fn rod(&mut self, a: Vec3, b: Vec3, r: f32, paint: Finish) {
        let delta = b - a;
        self.disc(
            (a + b) * 0.5,
            Quat::from_rotation_arc(Vec3::Z, delta.normalize()),
            r,
            delta.length(),
            paint,
        );
    }

    pub(super) fn hose(&mut self, [a, b, c, d]: [Vec3; 4], radius: f32, paint: Finish) {
        let mut u = (b - a).normalize().any_orthonormal_vector();
        self.loft(10, 20, paint, |i, j| {
            let t = f32::from(j) / 20.;
            let l = a.lerp(b, t).lerp(b.lerp(c, t), t);
            let r = b.lerp(c, t).lerp(c.lerp(d, t), t);
            let axis = (r - l).normalize();
            let v = axis.cross(u).normalize();
            u = v.cross(axis);
            let f = radial(i, 10);
            let n = u * f.x + v * f.y;
            (l.lerp(r, t) + n * radius, n)
        });
    }
}
pub(super) fn radial(i: u16, sides: u16) -> Vec3 {
    let (s, c) = (TAU * f32::from(i) / f32::from(sides)).sin_cos();
    vec3(c, s, 0.)
}
