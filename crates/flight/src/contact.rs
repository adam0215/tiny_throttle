//! Continuous contact against the blueprint solids and the infinite ground.
use glam::{Quat, Vec3};

use crate::{Body, ContactMaterial, Course, Drone, Fixture, STEP, drone::Profile};

#[derive(Clone, Copy, Debug)]
pub struct Obstacle {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

const SKIN_M: f32 = 0.0001;
const FRICTION: f32 = 0.24;

/// Project the four rotor rims and motor feet, then extend the support
/// independently on each side for the battery and camera. Keep the signs
/// of the offsets so a low pack costs no clearance above an upright craft.
fn extents(flight: &Profile, q: Quat) -> (Vec3, Vec3) {
    let forward = (q * Vec3::X).abs();
    let left = (q * Vec3::Y).abs();
    let up = q * Vec3::Z;
    let disc = (Vec3::ONE - up * up).max(Vec3::ZERO).sqrt();
    let arms = forward * flight.arm_x_m + left * flight.arm_y_m;
    let rim = arms + disc * flight.rim_m;
    let [bottom, top] = flight.rim_z_m;
    let [radius, foot] = flight.motor_foot_m;
    let hub = arms + disc * radius;
    let mut below = (rim - (up * bottom).min(up * top)).max(hub - up * foot);
    let mut above = (rim + (up * bottom).max(up * top)).max(hub + up * foot);
    for part in flight.payload {
        let offset = q * part.centre_m;
        let half = part.half_m;
        let span = if part.tilt_deg == 0. {
            forward * half.x + left * half.y + up.abs() * half.z
        } else {
            let mount = q * Quat::from_rotation_y(-part.tilt_deg.to_radians());
            (mount * Vec3::X).abs() * half.x + left * half.y + (mount * Vec3::Z).abs() * half.z
        };
        below = below.max(span - offset);
        above = above.max(span + offset);
    }
    (below, above)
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
            && p.z - reach > field.crest()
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
    /// Validate a saved level start with the actual flight envelope, including
    /// the camera, prop guards and pack. Allow 2 mm of settling into the floor.
    pub fn can_launch(self, drone: Drone, position: [f32; 3], yaw: f32) -> bool {
        let start = Vec3::from_array(position);
        if !start.is_finite() || !yaw.is_finite() {
            return false;
        }
        let flight = drone.profile();
        let q = Quat::from_rotation_z(yaw);
        let envelope = extents(flight, q);
        let mut lift = 0_f32;
        // Inspect every face. A floor correction must not mask a smaller
        // overlap with the wall, or lift the camera through a low ceiling.
        for _ in 0..2 {
            let at = start + Vec3::Z * lift;
            if water_hit(flight, self, at, Vec3::ZERO, q, 1.).is_some() {
                return false;
            }
            let mut rise = 0_f32;
            solid_hits(
                flight,
                self,
                q,
                envelope,
                (at, Vec3::ZERO),
                0.,
                |hit, _, _| {
                    if hit.normal.z < core::f32::consts::FRAC_1_SQRT_2 {
                        rise = f32::INFINITY;
                    } else {
                        rise = rise.max((hit.depth + SKIN_M) / hit.normal.z);
                    }
                },
            );
            if rise == 0. {
                return true;
            }
            if rise > 0.002 + SKIN_M + 1e-6 {
                return false;
            }
            lift = rise;
        }
        false
    }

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
        flight: &Profile,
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
        let support = extents(flight, align * q).0.z;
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
    pub drag_ns: Vec3,
}

/// Evaluate in space and time, including a stationary aircraft hit by a
/// rising crest. Test the actual prop and camera support along the normal.
/// A point on a wave can move past mean level in either direction.
fn water_hit(
    flight: &Profile,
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
    // Swell, harbour return and wake plus the projected airframe.
    if start.z.min(start.z + delta.z) > level + 0.35 + crate::Ripple::LIMIT_M {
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
        let support = extents(flight, Quat::from_rotation_arc(normal, Vec3::Z) * q)
            .0
            .z;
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
    let count = course.water.map_or(2, |f| f.intervals(delta).max(2));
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

fn solid_hits(
    flight: &Profile,
    course: Course<'_>,
    q: Quat,
    (below, above): (Vec3, Vec3),
    (position, delta): (Vec3, Vec3),
    remaining: f32,
    mut visit: impl FnMut(Hit, ContactMaterial, Vec3),
) {
    let end = position + delta;
    let low = position.min(end) - below;
    let high = position.max(end) + above;
    if let Some(hit) = Hit::ground(flight, position, delta, q, course, low, high) {
        let material = if course.terrain.is_some() {
            ContactMaterial::Soft
        } else {
            ContactMaterial::Hard
        };
        visit(hit, material, Vec3::ZERO);
    }
    // A broad-phase buoyancy envelope includes both ends of a tick.
    // Sweep in the local carrier frame. Across 2 ms the angular motion of
    // the small landing footprint is approximated by its centre velocity.
    let dt = STEP.as_secs_f32();
    let mut last = None;
    course.nearby(low, high, |part| {
        let carrier = if remaining > 0.
            && let Some(slot) = part.mooring
            && let Some(sea) = course.water
            && let Some(hull) = sea.moorings.get(usize::from(slot))
        {
            match last {
                Some((id, v)) if id == slot => v,
                _ => {
                    let v = hull.velocity(sea, position);
                    last = Some((slot, v));
                    v
                }
            }
        } else {
            Vec3::ZERO
        };
        let (under, over) = extents(flight, part.inverse * q);
        let from = position - carrier * (dt * (1. - remaining));
        let travel = delta - carrier * (dt * remaining);
        if let Some(hit) = part.sweep(from, travel, under, over, Boundary::Interior) {
            visit(hit, part.material, carrier);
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
        ) {
            visit(hit, ContactMaterial::Hard, Vec3::ZERO);
        }
    }
}

// The entry sweep handles the initial slam. After that, a flooded frame
// can pass through the free surface. The pressure force includes the mass
// of the water accelerated by the frame, then submerged drag and buoyancy.
// The volume and effective areas are estimates for an unsealed aircraft.
fn immerse(
    flight: &Profile,
    body: &mut Body,
    start: Vec3,
    before: Vec3,
    course: Course<'_>,
) -> Vec3 {
    let Some(wave) = course.surface(start, 0.) else {
        return Vec3::ZERO;
    };
    let n = wave.normal();
    let local = Quat::from_rotation_arc(n, Vec3::Z) * body.orientation;
    let (below, above) = extents(flight, local);
    let depth = below.z - (start.z - wave.height_m) * n.z;
    // Bridge the 0.1 mm sweep clearance on the first step after entry.
    let attached = (1. + depth / 0.002).clamp(0., 1.);
    if attached == 0. {
        return Vec3::ZERO;
    }
    let fraction = (depth / (below.z + above.z)).clamp(0., 1.);
    let added = attached * (1.12 - 0.49 * fraction);
    let dt = STEP.as_secs_f32();
    let relative = body.velocity - Vec3::from_array(wave.velocity_mps);
    let normal = relative.dot(n);
    let tangent = relative - normal * n;

    // The displaced volume at full immersion balances 63% of the weight.
    // Approximate Cd * A broadside as 24% of the rotor bounding rectangle.
    let span = 4. * (flight.arm_x_m + flight.rim_m) * (flight.arm_y_m + flight.rim_m);
    let broadside = 0.24 * span * 500. / flight.mass_kg;
    let lift = 0.63 * fraction * crate::GRAVITY * n.z * dt;
    let approach = normal + (lift - added * (body.velocity - before).dot(n)) / (1. + added);
    let k = broadside * (0.18 * attached + 0.82 * fraction) / (1. + added);
    let plunge = approach / (1. + k * approach.abs() * dt);
    let drag = 1.8 * attached + 0.14 * fraction * broadside;
    let slip = tangent / (1. + drag * tangent.length() * dt);
    let change = (plunge - normal) * n + (slip - tangent);
    body.velocity += change;
    body.position += change * (0.5 * dt);
    (tangent - slip) * flight.mass_kg
}

/// Resolve the earliest face, then sweep the remaining tangent displacement.
/// Three independent face normals can stop motion at a corner.
pub(super) fn resolve_course(
    flight: &Profile,
    body: &mut Body,
    start: Vec3,
    course: Course<'_>,
    flooded: Option<Vec3>,
) -> Contacts {
    let drag_ns = flooded.map_or(Vec3::ZERO, |before| {
        immerse(flight, body, start, before, course)
    });
    let envelope = extents(flight, body.orientation);
    let mut delta = body.position - start;
    let mut position = start;
    let mut contacts = Contacts {
        drag_ns,
        ..Contacts::default()
    };
    let mut remaining = 1.;
    for _ in 0..3 {
        let end = position + delta;
        let mut material = ContactMaterial::Hard;
        let mut carrier = Vec3::ZERO;
        let mut first: Option<Hit> = None;
        solid_hits(
            flight,
            course,
            body.orientation,
            envelope,
            (position, delta),
            remaining,
            |hit, surface, velocity| {
                if first.as_ref().is_none_or(|old| hit.time < old.time) {
                    material = surface;
                    carrier = velocity;
                    first = Some(hit);
                }
            },
        );

        let mut wet = false;
        if flooded.is_none()
            && let Some((hit, velocity)) =
                water_hit(flight, course, position, delta, body.orientation, remaining)
            && first.as_ref().is_none_or(|old| hit.time <= old.time)
        {
            first = Some(hit);
            carrier = velocity;
            wet = true;
        }
        let Some(hit) = first else {
            position = end;
            break;
        };
        let n = hit.normal;
        let travel = carrier * (remaining * STEP.as_secs_f32());
        let incoming = (carrier - body.velocity).dot(n).max(0.);
        contacts.impact = contacts.impact.max(incoming);
        remaining *= 1. - hit.time;

        position += delta * hit.time + n * (hit.depth + SKIN_M);
        body.velocity += n * incoming;
        if wet {
            contacts.water = Some(contacts.water.unwrap_or(0.).max(incoming));
            let relative = body.velocity - carrier;
            let dt = remaining * STEP.as_secs_f32();
            // Quadratic drag bleeds tangential speed relative to the flow.
            let before = body.velocity;
            body.velocity = carrier + relative / (1. + dt * relative.length() * 1.8);
            contacts.drag_ns += (before - body.velocity) * flight.mass_kg;
            delta = body.velocity * dt;
            continue;
        }
        let relative = body.velocity - carrier;
        let slide_mps = relative.length();
        if incoming > contacts.solid.normal_mps {
            contacts.solid = SurfaceContact {
                normal_mps: incoming,
                slide_mps,
                material,
            };
        }
        let friction = (FRICTION * incoming / slide_mps.max(1e-5)).min(1.);
        body.velocity = carrier + relative * (1. - friction);
        let slip = delta - travel;
        delta = travel * (1. - hit.time)
            + (slip - n * slip.dot(n).min(0.)) * ((1. - hit.time) * (1. - friction));
    }
    body.position = position;
    contacts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Freestyle;
    const FIVE: &Profile = Drone::Freestyle.profile();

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
            assert!(water_hit(FIVE, course, p, Vec3::ZERO, Quat::IDENTITY, 1.).is_none());
        }
        let (hit, _) =
            water_hit(FIVE, course, start, travel, Quat::IDENTITY, 1.).ok_or("missed crest")?;
        assert!((0.1..0.5).contains(&hit.time));
        Ok(())
    }

    #[test]
    fn launch_depends_on_camera_height_ducts_heading_and_footing() -> Result<(), &'static str> {
        let shelf = Fixture::new([0., 0., 0.14], [1., 1., 0.06], Quat::IDENTITY.into(), false)
            .ok_or("shelf")?;
        let under = Course {
            parts: &[shelf],
            ..Course::default()
        };
        assert!(under.can_launch(Drone::Whoop, [0., 0., 0.045], 0.));
        assert!(!under.can_launch(Drone::Freestyle, [0., 0., 0.045], 0.));
        assert!(under.can_launch(Drone::Whoop, [0., 0., 0.184], 0.));
        assert!(!under.can_launch(Drone::Whoop, [0., 0., 0.183], 0.));
        let low_ceiling = Obstacle {
            min: [-1., -1., 0.0305],
            max: [1., 1., 1.],
        };
        let narrow = Course::flat(core::slice::from_ref(&low_ceiling));
        assert!(!narrow.can_launch(Drone::Whoop, [0., 0., 0.015], 0.));
        let near = Course::flat(&[WALL]);
        let p = [-0.041, 0., 1.];
        assert!(near.can_launch(Drone::Whoop, p, 0.));
        assert!(!near.can_launch(Drone::Whoop, p, core::f32::consts::FRAC_PI_4));
        assert!(!near.can_launch(Drone::Whoop, [-0.04, 0., 1.], 0.));
        assert!(near.can_launch(Drone::Whoop, [-0.041, 0., 0.015], 0.));
        assert!(!near.can_launch(Drone::Whoop, [-0.04, 0., 0.015], 0.));
        assert!(!near.can_launch(Drone::Freestyle, p, 0.));
        assert!(!near.can_launch(Drone::Whoop, p, f32::NAN));
        assert!(!near.can_launch(Drone::Whoop, [f32::INFINITY; 3], 0.));
        let sea = Course {
            sea: true,
            ..Course::default()
        };
        assert!(!sea.can_launch(Drone::Whoop, [0., 0., 0.015], 0.));
        assert!(sea.can_launch(Drone::Whoop, [0., 0., 0.017], 0.));
        Ok(())
    }

    #[test]
    fn camera_touches_first_when_flipped() {
        let (below, above) = extents(FIVE, Quat::IDENTITY);
        assert_eq!(below.z, Freestyle::HEIGHT_TO_GROUND_M);
        assert!((above.z - 0.07225).abs() < 1e-6);
        let (inverted, _) = extents(FIVE, Quat::from_rotation_x(core::f32::consts::PI));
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
            resolve_course(FIVE, &mut body, start, Course::flat(&[WALL]), None).impact,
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
            resolve_course(FIVE, &mut body, start, Course::flat(&[WALL]), None).impact,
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
            resolve_course(FIVE, &mut body, start, course, None).impact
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
