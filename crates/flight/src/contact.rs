//! Continuous contact against the blueprint solids and the infinite ground.
use glam::{Quat, Vec3};

use crate::{Body, ContactMaterial, Course, Fixture, Freestyle, STEP, WaterField};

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
    let [(gap, _)] = supports([position], course, f32::INFINITY, 0., |_, _, _| {});
    gap
}

/// Vertical gaps and world normals under a group of sample points. Trace
/// through the same box and oriented-fixture index once for all four motors.
/// A zero normal means there was no surface inside the requested column.
pub(super) fn supports<const N: usize>(
    points: [Vec3; N],
    course: Course<'_>,
    reach: f32,
    lateral: f32,
    mut inspect: impl FnMut(Vec3, Vec3, Option<&Fixture>),
) -> [(f32, Vec3); N] {
    let mut low = Vec3::splat(f32::INFINITY);
    let mut high = Vec3::splat(f32::NEG_INFINITY);
    let mut hits = points.map(|p| {
        let (z, normal) = if let Some(field) = course.water
            && p.z - reach > field.level_m + WaterField::MAX_RISE_M
        {
            course.ground(p).unwrap_or((field.level_m, Vec3::Z))
        } else {
            course.land(p)
        };
        let gap = (p.z - z).max(0.);
        low = low.min(p - Vec3::Z * gap.min(reach));
        high = high.max(p);
        if gap <= reach {
            (gap, normal)
        } else {
            (reach, Vec3::ZERO)
        }
    });
    // Wall and ceiling interference shares the ground support traversal.
    // The upward and lateral extension is zero for pure altitude queries.
    let pad = Vec3::splat(lateral);
    let extent = Vec3::new(pad.x, pad.y, 0.);
    let mut below = |min: Vec3, max: Vec3, part: Option<&Fixture>| {
        if lateral > 0. && min.cmple(high + pad).all() && max.cmpge(low - extent).all() {
            inspect(min, max, part);
        }
        if min.cmpgt(high).any() || max.cmplt(low).any() {
            return;
        }
        for (&p, (gap, normal)) in points.iter().zip(&mut hits) {
            if p.x < min.x
                || p.x > max.x
                || p.y < min.y
                || p.y > max.y
                || p.z < min.z
                || p.z - *gap > max.z
            {
                continue;
            }
            if let Some(fixture) = part {
                if let Some(hit) = fixture.sweep(
                    p,
                    Vec3::NEG_Z * *gap,
                    Vec3::ZERO,
                    Vec3::ZERO,
                    Boundary::Closed,
                ) {
                    *gap *= hit.time;
                    *normal = hit.normal;
                }
            } else if max.z <= p.z {
                *gap = p.z - max.z;
                *normal = Vec3::Z;
            }
        }
    };
    for obstacle in course.boxes {
        below(obstacle.min.into(), obstacle.max.into(), None);
    }
    course.nearby(low - extent, high + pad, |part| {
        below(part.min, part.max, Some(part))
    });
    hits
}

/// Height and visibility rays touch the rim. A vehicle needs an interval
/// inside the solid, so sliding along a shared face cannot catch a seam.
#[derive(Clone, Copy)]
enum Boundary {
    Closed,
    Interior,
}

impl Boundary {
    fn overlaps(self, depth: f32) -> bool {
        match self {
            Self::Closed => depth >= 0.,
            Self::Interior => depth > 0.,
        }
    }
}

impl Fixture {
    // Intersect a finite elliptical cylinder in local space. The end caps
    // and the curved side contribute independent entry/exit intervals.
    fn sweep(
        &self,
        p: Vec3,
        delta: Vec3,
        below: Vec3,
        above: Vec3,
        boundary: Boundary,
    ) -> Option<Hit> {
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
            if (aa == 0. && !boundary.overlaps(-cc))
                || (b.z == 0. && !boundary.overlaps(1. - a.z.abs()))
            {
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
                let (side, back) = if aa == 0. {
                    (f32::NEG_INFINITY, f32::INFINITY)
                } else if cc == 0. {
                    let other = -2. * bb / aa;
                    (other.min(0.), other.max(0.))
                } else {
                    // Measure the chord at closest approach. A discriminant
                    // from two squared ranges loses millimetres on long rays.
                    let middle = -bb / aa;
                    let chord = 1. - (s + d * middle).length_squared();
                    if !boundary.overlaps(chord) {
                        return None;
                    }
                    let half = Vec3::splat(chord / aa).sqrt().x;
                    (middle - half, middle + half)
                };
                let (cap, end) = if b.z == 0. {
                    (f32::NEG_INFINITY, f32::INFINITY)
                } else {
                    ((-b.z.signum() - a.z) / b.z, (b.z.signum() - a.z) / b.z)
                };
                let t = side.max(cap);
                if !(0. ..=1.).contains(&t) || !boundary.overlaps(back.min(end) - t) {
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
            Hit::sweep(start, travel, lo, hi, boundary)?
        };
        hit.normal = self.inverse.conjugate() * hit.normal;
        Some(hit)
    }
}

impl Course<'_> {
    pub fn height(self, at: [f32; 3]) -> f32 {
        height_over(at.into(), self)
    }

    /// Camera boom sweep, also useful for acoustic visibility.
    pub fn clearance(self, from: [f32; 3], to: [f32; 3], radius: f32) -> f32 {
        self.trace(from, to, radius, false).0
    }

    /// Ignore fixtures enclosing the microphone, which otherwise mask all
    /// further reflections when a gallery camera overlaps a detail.
    pub fn acoustic_ray(self, from: [f32; 3], to: [f32; 3]) -> (f32, ContactMaterial) {
        self.trace(from, to, 0., true)
    }

    fn trace(
        self,
        from: [f32; 3],
        to: [f32; 3],
        radius: f32,
        acoustic: bool,
    ) -> (f32, ContactMaterial) {
        let mut material = ContactMaterial::Hard;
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
                Boundary::Closed,
            ) && (!acoustic || hit.time > 0.)
            {
                t = t.min(hit.time);
            }
        }
        self.nearby(p.min(q) - pad, p.max(q) + pad, |part| {
            if let Some(hit) = part.sweep(p, delta, pad, pad, Boundary::Closed)
                && hit.time < t
                && (!acoustic || hit.time > 0.)
            {
                t = hit.time;
                material = part.material;
            }
        });
        let p = p - Vec3::Z * radius;
        if let Some(terrain) = self.terrain {
            let ground = terrain.clearance(p, delta, t);
            if ground < t {
                material = ContactMaterial::Soft;
                t = ground;
            }
        }
        if let Some(water) = self.water {
            let surface = water.clearance(p, delta, t);
            return (
                surface,
                if surface < t {
                    ContactMaterial::Hard
                } else {
                    material
                },
            );
        }
        if self.sea || self.terrain.is_none() {
            if p.z < 0. {
                return (0., ContactMaterial::Hard);
            }
            if p.z + t * delta.z < 0. {
                return (-p.z / delta.z, ContactMaterial::Hard);
            }
        }
        (t, material)
    }
}

struct Hit {
    time: f32,
    normal: Vec3,
    depth: f32,
}

impl Hit {
    fn ground(
        start: Vec3,
        delta: Vec3,
        q: Quat,
        course: Course<'_>,
        low: Vec3,
        high: Vec3,
    ) -> Option<Self> {
        let end = start + delta;
        let (height, n) = course.ground(end)?;
        let align = Quat::from_rotation_arc(n, Vec3::Z);
        let support = extents(align * q).0.z;
        let remaining = (end.z - height) * n.z - support;
        if remaining >= 0.
            || (low.z >= height && course.terrain.is_some_and(|field| field.below(low, high)))
        {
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
    fn sweep(start: Vec3, delta: Vec3, min: Vec3, max: Vec3, boundary: Boundary) -> Option<Self> {
        let mut enter = f32::NEG_INFINITY;
        let mut exit = f32::INFINITY;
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
                if !boundary.overlaps((-lo).min(hi)) {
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
            if enter > 1. || !boundary.overlaps(exit - enter) {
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

/// Speeds immediately before friction, resolved against the solid face.
#[derive(Clone, Copy, Default, Debug)]
pub struct SurfaceContact {
    pub normal_mps: f32,
    pub slide_mps: f32,
    pub material: ContactMaterial,
}

#[derive(Default)]
pub(super) struct Contacts {
    pub solid: SurfaceContact,
    pub impact: f32,
    pub water: Option<f32>,
}

/// Evaluate in space and time, including a stationary aircraft hit by a
/// rising crest. Test the actual prop and camera support along the normal.
/// A point on a wave can move past mean level in either direction.
fn water_hit(
    course: Course<'_>,
    start: Vec3,
    delta: Vec3,
    q: Quat,
    remaining: f32,
) -> Option<(Hit, Vec3)> {
    let level = if let Some(field) = course.water {
        field.level_m
    } else if course.sea {
        0.
    } else {
        return None;
    };
    // At most 77 mm of swell plus the projected five-inch airframe.
    if start.z.min(start.z + delta.z) > level + 0.35 {
        return None;
    }
    let inspect = |t: f32| {
        let p = start + delta * t;
        let dt = STEP.as_secs_f32() * (1. - remaining * (1. - t));
        let wave = course.surface(p, dt)?;
        if course.ground(p).is_some_and(|(z, _)| z >= wave.height_m) {
            return None;
        }
        let normal = wave.normal();
        let support = extents(Quat::from_rotation_arc(normal, Vec3::Z) * q).0.z;
        let depth = support - (p.z - wave.height_m) * normal.z;
        (depth >= 0.).then_some((
            Hit {
                time: t,
                normal,
                depth,
            },
            Vec3::from_array(wave.velocity_mps),
        ))
    };
    if let Some(hit) = inspect(0.) {
        return Some(hit);
    }
    // 12.5 cm maximum spacing resolves the shortest 1.53 m wavelength. Typical
    // 500 Hz steps need a midpoint and endpoint. Refine only on entry.
    let count = WaterField::intervals(delta).max(2);
    let mut lo = 0.;
    for i in 1..=count {
        let mut hi = i as f32 / count as f32;
        if let Some(mut contact) = inspect(hi) {
            for _ in 0..8 {
                let mid = 0.5 * (lo + hi);
                if let Some(hit) = inspect(mid) {
                    contact = hit;
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            return Some(contact);
        }
        lo = hi;
    }
    None
}

/// Resolve the earliest face, then sweep the remaining tangent displacement.
/// Three independent face normals can stop motion at a corner.
pub(super) fn resolve_course(body: &mut Body, start: Vec3, course: Course<'_>) -> Contacts {
    let (below, above) = extents(body.orientation);
    let mut delta = body.position - start;
    let mut position = start;
    let mut contacts = Contacts::default();
    let mut remaining = 1.;
    for _ in 0..3 {
        let end = position + delta;
        let low = position.min(end) - below;
        let high = position.max(end) + above;
        let mut material = if course.terrain.is_some() {
            ContactMaterial::Soft
        } else {
            ContactMaterial::Hard
        };
        let mut first = Hit::ground(position, delta, body.orientation, course, low, high);
        course.nearby(low, high, |part| {
            let (under, over) = extents(part.inverse * body.orientation);
            if let Some(hit) = part.sweep(position, delta, under, over, Boundary::Interior)
                && first.as_ref().is_none_or(|old| hit.time < old.time)
            {
                material = part.material;
                first = Some(hit);
            }
        });
        for obstacle in course.boxes {
            let min = Vec3::from_array(obstacle.min);
            let max = Vec3::from_array(obstacle.max);
            if min.cmpgt(high).any() || max.cmplt(low).any() {
                continue;
            }
            if let Some(hit) = Hit::sweep(
                position,
                delta,
                min - above,
                max + below,
                Boundary::Interior,
            ) && first.as_ref().is_none_or(|old| hit.time < old.time)
            {
                material = ContactMaterial::Hard;
                first = Some(hit);
            }
        }

        let mut water_velocity = None;
        if let Some((hit, velocity)) =
            water_hit(course, position, delta, body.orientation, remaining)
            && first.as_ref().is_none_or(|old| hit.time <= old.time)
        {
            first = Some(hit);
            water_velocity = Some(velocity);
        }
        let Some(hit) = first else {
            position = end;
            break;
        };
        let n = hit.normal;
        let carrier = water_velocity.unwrap_or(Vec3::ZERO);
        let incoming = (carrier - body.velocity).dot(n).max(0.);
        contacts.impact = contacts.impact.max(incoming);
        remaining *= 1. - hit.time;

        position += delta * hit.time + n * (hit.depth + SKIN_M);
        body.velocity += n * incoming;
        if water_velocity.is_some() {
            contacts.water = Some(contacts.water.unwrap_or(0.).max(incoming));
            let relative = body.velocity - carrier;
            let dt = remaining * STEP.as_secs_f32();
            // Quadratic drag bleeds tangential speed relative to the flow.
            body.velocity = carrier + relative / (1. + dt * relative.length() * 1.8);
            delta = body.velocity * dt;
            continue;
        }
        let slide_mps = body.velocity.length();
        if incoming > contacts.solid.normal_mps {
            contacts.solid = SurfaceContact {
                normal_mps: incoming,
                slide_mps,
                material,
            };
        }
        let friction = (FRICTION * incoming / slide_mps.max(1e-5)).min(1.);
        body.velocity *= 1. - friction;
        delta = (delta - n * delta.dot(n).min(0.)) * ((1. - hit.time) * (1. - friction));
    }
    body.position = position;
    contacts
}

#[cfg(test)]
mod tests {
    use super::*;

    const WALL: Obstacle = Obstacle {
        min: [0., -5., 0.],
        max: [0.002, 5., 30.],
    };

    #[test]
    fn crest_between_two_clear_endpoints_counts_as_an_entry() -> Result<(), &'static str> {
        let cells = [crate::WaterCell {
            depth_m: 1.,
            amplitude: 1.,
            ..Default::default()
        }; 4];
        let field = crate::WaterField::new(&cells, 2, 1., 0.).ok_or("wave")?;
        let course = Course {
            water: Some(field),
            ..Course::default()
        };
        let start = Vec3::new(-8.6, 0., 0.087);
        let travel = Vec3::X * 1.7;
        for p in [start, start + travel] {
            assert!(water_hit(course, p, Vec3::ZERO, Quat::IDENTITY, 1.).is_none());
        }
        let (hit, _) =
            water_hit(course, start, travel, Quat::IDENTITY, 1.).ok_or("missed crest")?;
        assert!((0.1..0.5).contains(&hit.time));
        Ok(())
    }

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
        assert_eq!(
            resolve_course(&mut body, start, Course::flat(&[WALL])).impact,
            1.
        );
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
            resolve_course(&mut body, start, Course::flat(&[WALL])).impact,
            300.
        );
        assert!(body.position.x < 0.);
        assert_eq!(body.velocity.x, 0.);
    }

    #[test]
    fn a_pass_parallel_to_the_side_must_not_catch_the_end_cap() -> Result<(), &'static str> {
        let travel = Vec3::NEG_Z * 0.08;
        let sweep = |course: Course<'_>, x| {
            let start = Vec3::new(x, 0., 9.051);
            let mut body = Body {
                position: start + travel,
                velocity: travel / STEP.as_secs_f32(),
                orientation: Quat::IDENTITY,
            };
            resolve_course(&mut body, start, course).impact
        };
        for round in [false, true] {
            let part = Fixture::new(
                [0., 0., 8.],
                [0.223, 0.223, 2.],
                Quat::IDENTITY.into(),
                round,
            )
            .ok_or("column")?;
            let roof = Course {
                parts: &[part],
                ..Course::default()
            };
            for course in [roof, Course::flat(&[part.bounds()])] {
                assert_eq!(sweep(course, 0.25), 0.);
                assert!(sweep(course, 0.249) > 39.);
                // A vertical inspection ray still measures height on the rim.
                assert_eq!(course.height([0.1115, 0., 10.]), 1.);
            }
        }
        Ok(())
    }

    #[test]
    fn a_long_raycast_resolves_both_sides_of_a_thin_pile() -> Result<(), &'static str> {
        let pole = Fixture::new([0., 0., 2.], [0.1, 0.1, 2.], Quat::IDENTITY.into(), true)
            .ok_or("pile")?;
        let course = Course {
            parts: &[pole],
            ..Course::default()
        };
        let ray = |offset: f32| {
            let d = core::f32::consts::FRAC_1_SQRT_2 * offset;
            course.clearance([-64. - d, -64. + d, 2.], [64. - d, 64. + d, 2.], 0.)
        };
        // Tangent plus 2 mm. At 30 mm the half chord is 40 mm.
        assert_eq!(ray(0.052), 1.);
        let half_chord = (0.5 - ray(0.03)) * 128. * core::f32::consts::SQRT_2;
        assert!((half_chord - 0.04).abs() < 0.00005, "{half_chord}");
        Ok(())
    }
}
