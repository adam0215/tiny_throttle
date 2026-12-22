//! Continuous contact against the blueprint solids and the infinite ground.
use glam::{Quat, Vec3};

use crate::{Body, Course, Fixture, Freestyle};

#[derive(Clone, Copy, Debug)]
pub struct Obstacle {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

const SKIN_M: f32 = 0.0001;
const FRICTION: f32 = 0.24;
pub(super) const CRASH_MPS: f32 = 6.0;

/// Project the motor rectangle, prop discs and camera onto the world axes.
/// The camera increases the top clearance without lifting the landing gear.
fn extents(q: Quat) -> (Vec3, Vec3) {
    let forward = (q * Vec3::X).abs();
    let left = (q * Vec3::Y).abs();
    let up = (q * Vec3::Z).abs();
    let disc = (Vec3::ONE - up * up).max(Vec3::ZERO).sqrt();
    let base = forward * Freestyle::ARM_X_M
        + left * Freestyle::ARM_Y_M
        + disc * Freestyle::PROP_RADIUS_M
        + up * Freestyle::HEIGHT_TO_GROUND_M;
    let offset = q * Vec3::from_array(Freestyle::CAMERA_CENTER_M);
    let mount = q * Quat::from_rotation_y(-Freestyle::CAMERA_TILT_DEG.to_radians());
    let cube = ((mount * Vec3::X).abs() + left + (mount * Vec3::Z).abs())
        * (0.5 * Freestyle::CAMERA_SIDE_M);
    (base.max(cube - offset), base.max(cube + offset))
}

pub(super) fn height_over(position: Vec3, course: Course<'_>) -> f32 {
    let mut surface = course.land(position).0;
    for obstacle in course.boxes {
        let [left, near, _] = obstacle.min;
        let [right, far, top] = obstacle.max;
        if top > surface
            && top <= position.z
            && (left..=right).contains(&position.x)
            && (near..=far).contains(&position.y)
        {
            surface = top;
        }
    }
    let down = Vec3::NEG_Z * position.z.max(0.);
    course.nearby(position + down, position, |part| {
        if let Some(hit) = part.sweep(position, down, Vec3::ZERO, Vec3::ZERO) {
            surface = surface.max(position.z + down.z * hit.time);
        }
    });
    (position.z - surface).max(0.)
}

impl Fixture {
    // Intersect a finite elliptical cylinder in local space. The end caps
    // and the curved side contribute independent entry/exit intervals.
    fn sweep(&self, p: Vec3, delta: Vec3, below: Vec3, above: Vec3) -> Option<Hit> {
        let start = self.inverse * (p - self.origin);
        let travel = self.inverse * delta;
        let lo = -self.half - above;
        let hi = self.half + below;
        let mut hit = if self.round {
            let r = (hi - lo) * 0.5;
            let a = (start - (hi + lo) * 0.5) / r;
            let b = travel / r;
            let s = a.truncate();
            let d = b.truncate();
            let aa = d.length_squared();
            let bb = s.dot(d);
            let cc = s.length_squared() - 1.;
            let disc = bb * bb - aa * cc;
            if disc < 0. || (aa == 0. && cc > 0.) || (b.z == 0. && a.z.abs() > 1.) {
                return None;
            }
            let radial = |t: f32| {
                ((s + d * t).extend(0.) / r)
                    .try_normalize()
                    .unwrap_or(Vec3::X)
            };
            if cc < 0. && a.z.abs() < 1. {
                let depth = (1. - s.length()) * r.x.min(r.y);
                let cap = (1. - a.z.abs()) * r.z;
                Hit {
                    time: 0.,
                    normal: if cap < depth {
                        Vec3::Z * a.z.signum()
                    } else {
                        radial(0.)
                    },
                    depth: cap.min(depth),
                }
            } else {
                let root = Vec3::splat(disc).sqrt().x;
                let (side, back) = if aa == 0. {
                    (f32::NEG_INFINITY, f32::INFINITY)
                } else {
                    ((-bb - root) / aa, (-bb + root) / aa)
                };
                let (cap, end) = if b.z == 0. {
                    (f32::NEG_INFINITY, f32::INFINITY)
                } else {
                    ((-b.z.signum() - a.z) / b.z, (b.z.signum() - a.z) / b.z)
                };
                let t = side.max(cap);
                if !(0. ..=1.).contains(&t) || t > back.min(end) {
                    return None;
                }
                Hit {
                    time: t,
                    normal: if cap > side {
                        -b.z.signum() * Vec3::Z
                    } else {
                        radial(t)
                    },
                    depth: 0.,
                }
            }
        } else {
            Hit::sweep(start, travel, lo, hi)?
        };
        hit.normal = self.inverse.conjugate() * hit.normal;
        Some(hit)
    }
}

impl Course<'_> {
    pub fn height(self, at: [f32; 3]) -> f32 {
        height_over(at.into(), self)
    }

    /// Camera boom sweep, also useful for acoustic visibility. Step the
    /// short ground ray more finely than a single heightfield triangle.
    pub fn clearance(self, from: [f32; 3], to: [f32; 3], radius: f32) -> f32 {
        let p = Vec3::from_array(from);
        let q = Vec3::from_array(to);
        let delta = q - p;
        let pad = Vec3::splat(radius);
        let mut t = 1_f32;
        for b in self.boxes {
            if let Some(hit) = Hit::sweep(
                p,
                delta,
                Vec3::from_array(b.min) - pad,
                Vec3::from_array(b.max) + pad,
            ) {
                t = t.min(hit.time);
            }
        }
        self.nearby(p.min(q) - pad, p.max(q) + pad, |part| {
            if let Some(hit) = part.sweep(p, delta, pad, pad) {
                t = t.min(hit.time);
            }
        });
        let mut previous = p.z - self.land(p).0 - radius;
        let n = if self.terrain.is_some() { 20u16 } else { 1u16 };
        for i in 1..=n {
            let x = f32::from(i) / f32::from(n);
            let point = p + x * delta;
            let gap = point.z - self.land(point).0 - radius;
            if gap < 0. {
                let frac = ((-gap) / (previous - gap).max(0.00001)).clamp(0., 1.);
                t = t.min(x - frac / f32::from(n));
                break;
            }
            previous = gap;
        }
        t
    }
}

struct Hit {
    time: f32,
    normal: Vec3,
    depth: f32,
}

impl Hit {
    fn ground(start: Vec3, delta: Vec3, q: Quat, course: Course<'_>) -> Option<Self> {
        let end = start + delta;
        let (height, n) = course.land(end);
        let align = Quat::from_rotation_arc(n, Vec3::Z);
        let support = extents(align * q).0.z;
        let remaining = (end.z - height) * n.z - support;
        if remaining >= 0. {
            return None;
        }
        let gap = remaining - delta.dot(n);
        Some(Self {
            time: if gap > 0. {
                gap / (gap - remaining)
            } else {
                0.
            },
            normal: n,
            depth: (-gap).max(0.),
        })
    }

    /// Intersect all slab times. A turn can put a rotor inside the expanded
    /// box at the beginning of a sweep. Push out on the shortest axis then.
    fn sweep(start: Vec3, delta: Vec3, min: Vec3, max: Vec3) -> Option<Self> {
        let mut enter = f32::NEG_INFINITY;
        let mut exit = 1_f32;
        let mut face = Vec3::ZERO;
        let mut depth = f32::INFINITY;
        let mut outward = Vec3::ZERO;
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            let lo = axis.dot(min - start);
            let hi = axis.dot(max - start);
            let speed = axis.dot(delta);
            if -lo < depth {
                depth = -lo;
                outward = -axis;
            }
            if hi < depth {
                depth = hi;
                outward = axis;
            }
            if speed == 0. {
                if lo > 0. || hi < 0. {
                    return None;
                }
                continue;
            }

            let a = lo / speed;
            let b = hi / speed;
            if a.min(b) > enter {
                enter = a.min(b);
                face = axis * -speed.signum();
            }
            exit = exit.min(a.max(b));
            if enter > exit {
                return None;
            }
        }

        if depth > 0. {
            return Some(Self {
                time: 0.,
                normal: outward,
                depth,
            });
        }
        (enter >= 0.).then_some(Self {
            time: enter,
            normal: face,
            depth: 0.,
        })
    }
}

/// Resolve the earliest face, then sweep the remaining tangent displacement.
/// Three independent face normals can stop motion at a corner.
pub(super) fn resolve_course(body: &mut Body, start: Vec3, course: Course<'_>) -> f32 {
    let (below, above) = extents(body.orientation);
    let mut delta = body.position - start;
    let mut position = start;
    let mut impact = 0_f32;
    for _ in 0..3 {
        let end = position + delta;
        let low = position.min(end) - below;
        let high = position.max(end) + above;
        let mut first = Hit::ground(position, delta, body.orientation, course);
        course.nearby(low, high, |part| {
            let (under, over) = extents(part.inverse * body.orientation);
            if let Some(hit) = part.sweep(position, delta, under, over)
                && first.as_ref().is_none_or(|old| hit.time < old.time)
            {
                first = Some(hit);
            }
        });
        for obstacle in course.boxes {
            let min = Vec3::from_array(obstacle.min);
            let max = Vec3::from_array(obstacle.max);
            if min.cmpgt(high).any() || max.cmplt(low).any() {
                continue;
            }
            if let Some(hit) = Hit::sweep(position, delta, min - above, max + below)
                && first.as_ref().is_none_or(|old| hit.time < old.time)
            {
                first = Some(hit);
            }
        }

        let Some(hit) = first else {
            position = end;
            break;
        };
        let n = hit.normal;
        let incoming = (-body.velocity.dot(n)).max(0.);
        impact = impact.max(incoming);

        position += delta * hit.time + n * (hit.depth + SKIN_M);
        body.velocity += n * incoming;
        let friction = (FRICTION * incoming / body.velocity.length().max(1e-5)).min(1.);
        body.velocity *= 1. - friction;
        delta = (delta - n * delta.dot(n).min(0.)) * ((1. - hit.time) * (1. - friction));
    }
    body.position = position;
    impact
}

#[cfg(test)]
mod tests {
    use super::*;

    const WALL: Obstacle = Obstacle {
        min: [0., -5., 0.],
        max: [0.002, 5., 30.],
    };

    #[test]
    fn camera_touches_first_when_flipped() {
        let (below, above) = extents(Quat::IDENTITY);
        assert_eq!(below.z, Freestyle::HEIGHT_TO_GROUND_M);
        assert!((above.z - 0.07225).abs() < 1e-6);
        let (inverted, _) = extents(Quat::from_rotation_x(core::f32::consts::PI));
        assert!((inverted.z - above.z).abs() < 1e-6);
    }

    #[test]
    fn fast_dive_grazes_wall_and_keeps_downward_speed() {
        let start = Vec3::new(-0.046, 0., 20.);
        let mut body = Body {
            position: start + Vec3::new(0.002, 0., -0.08),
            velocity: Vec3::new(1., 0., -40.),
            orientation: Quat::from_rotation_y(-core::f32::consts::FRAC_PI_2),
        };
        assert_eq!(resolve_course(&mut body, start, Course::flat(&[WALL])), 1.);
        assert!(body.velocity.z < -39.7);
        assert!(body.position.x <= -Freestyle::HEIGHT_TO_GROUND_M);
    }

    #[test]
    fn fast_crossing_cannot_tunnel_through_a_thin_surface() {
        let start = Vec3::new(-0.3, 0., 20.);
        let mut body = Body {
            position: Vec3::new(0.3, 0., 20.),
            velocity: Vec3::new(300., 0., 0.),
            orientation: Quat::IDENTITY,
        };
        assert_eq!(
            resolve_course(&mut body, start, Course::flat(&[WALL])),
            300.
        );
        assert!(body.position.x < 0.);
        assert_eq!(body.velocity.x, 0.);
    }
}
