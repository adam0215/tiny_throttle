//! A moored hull is constrained in surge, sway and yaw. Fit its waterplane
//! from the same clock and surface as the quad. The short-wave response,
//! when present, is a caller-owned sample at a known instant.
use crate::{Fixture, WaterField};
use glam::{Quat, Vec2, Vec3};

#[derive(Clone, Copy)]
pub struct Mooring {
    pivot: Vec3,
    along: Vec2,
    across: Vec2,
    lag_s: f32,
    max_slope: f32,
    response: Response,
}

#[derive(Clone, Copy, Default)]
struct Response {
    time_s: f32,
    plane: Vec3,
    velocity: Vec3,
}

impl Mooring {
    pub const MAX_HEAVE_M: f32 = 0.046;

    pub fn pivot_m(self) -> [f32; 3] {
        self.pivot.into()
    }

    /// The two slopes and heave in metres of the local response, plus
    /// their rates. The long train is sampled independently of this plane.
    #[must_use]
    pub fn responding(mut self, time_s: f32, plane: [f32; 3], rate: [f32; 3]) -> Self {
        let plane = Vec3::from_array(plane);
        let velocity = Vec3::from_array(rate);
        if time_s.is_finite() && plane.is_finite() && velocity.is_finite() {
            self.response = Response {
                time_s,
                plane,
                velocity,
            };
        }
        self
    }

    /// Half distances between the bow/stern and port/starboard stations
    /// in world coordinates. Lag and angular limits model hull inertia.
    pub fn new(
        pivot: [f32; 3],
        along: [f32; 2],
        across: [f32; 2],
        lag_s: f32,
        max_slope: f32,
    ) -> Option<Self> {
        let pivot = Vec3::from_array(pivot);
        let along = Vec2::from_array(along);
        let across = Vec2::from_array(across);
        (pivot.is_finite()
            && (0.01..=100.).contains(&along.length())
            && (0.01..=100.).contains(&across.length())
            && along.normalize().dot(across.normalize()).abs() < 0.001
            && (0.0..=2.).contains(&lag_s)
            && (0.0..=0.25).contains(&max_slope))
        .then_some(Self {
            pivot,
            along,
            across,
            lag_s,
            max_slope,
            response: Response::default(),
        })
    }

    /// The middle stations carry twice the weight of the narrower ends.
    /// Opposing pairs cancel a uniform rise when computing pitch and roll.
    pub fn plane(self, sea: WaterField<'_>, time: f32) -> ([f32; 3], [f32; 2]) {
        // The six stations can be inside the hull, where a local solver
        // has no water. Its response is measured on the wet perimeter.
        let sea = sea.background();
        let base = self.fit(|[x, y], lag| sea.sample(x, y, time - lag).height_m - sea.level_m);
        self.correct(base, time)
    }

    pub fn correct(
        self,
        (mut pivot, tilt): ([f32; 3], [f32; 2]),
        time: f32,
    ) -> ([f32; 3], [f32; 2]) {
        let dt = time - self.response.time_s;
        if !(-0.003..=crate::Ripple::PERIOD_S + 0.003).contains(&dt) {
            return (pivot, tilt);
        }
        let motion = self.response.plane + dt * self.response.velocity;
        pivot[2] += motion.z.clamp(-Self::MAX_HEAVE_M, Self::MAX_HEAVE_M);
        let gradient = Vec2::from_array(tilt) + motion.truncate();
        (pivot, gradient.clamp_length_max(self.max_slope).into())
    }

    /// Fit a displacement relative to the still surface. The harbour can
    /// apply the identical stations and lag to each harmonic at load time.
    pub fn fit(self, displacement: impl Fn([f32; 2], f32) -> f32) -> ([f32; 3], [f32; 2]) {
        let sample = |p: Vec2| displacement(p.into(), self.lag_s);
        let [aft, mid, bow] = [-1., 0., 1.].map(|s| {
            let at = self.pivot.truncate() + s * self.along;
            Vec2::new(sample(at - self.across), sample(at + self.across))
        });
        let sides = aft + 2. * mid + bow;
        let height = sides.element_sum() * 0.125;
        let pitch = (bow - aft).element_sum() * 0.25;
        let roll = (sides.y - sides.x) * 0.125;
        let gradient = self.along * (pitch / self.along.length_squared())
            + self.across * (roll / self.across.length_squared());
        let tilt = gradient.clamp_length_max(self.max_slope);
        (self.pivot.with_z(self.pivot.z + height).into(), tilt.into())
    }

    /// Allow for heave and arc length even at the tip of a tall mast.
    /// The tilt angle atan(slope) is never larger than the slope itself.
    pub fn excursion_m(self, arm_m: f32) -> f32 {
        WaterField::MAX_RISE_M + Self::MAX_HEAVE_M + arm_m * self.max_slope
    }

    /// Attach before building the spatial index. Expand the broad phase
    /// by the maximum travel of the most distant corner.
    pub fn attach(self, mut part: Fixture, index: u8) -> Fixture {
        let arm = (part.origin - self.pivot).length() + part.half.length();
        let pad = self.excursion_m(arm);
        part.min -= Vec3::splat(pad);
        part.max += Vec3::splat(pad);
        part.mooring = Some(index);
        part
    }

    /// Velocity of the piece of deck under a contact. Take the difference
    /// in the hull's local frame to preserve sub-millimetre displacements
    /// even far from the world origin. This includes the angular limit.
    pub(crate) fn velocity(self, sea: WaterField<'_>, point: Vec3) -> Vec3 {
        let dt = crate::STEP.as_secs_f32();
        let (now, a) = self.frame(sea, sea.time);
        let (next, b) = self.frame(sea, sea.time + dt);
        let arm = point - now;
        let turned = (b * a.conjugate()) * arm;
        ((next - now) + (turned - arm)) / dt
    }

    fn frame(self, sea: WaterField<'_>, time: f32) -> (Vec3, Quat) {
        let (at, [x, y]) = self.plane(sea, time);
        // The normal always points up. This half-angle form also resolves
        // small tilts near level where a general rotation arc may snap to
        // identity, giving the deck a spurious velocity on the next tick.
        let n = Vec3::new(-x, -y, 1.).normalize();
        let rotation = Quat::from_xyzw(-n.y, n.x, 0., 1. + n.z).normalize();
        (Vec3::from_array(at), rotation)
    }

    pub(crate) fn pose(self, sea: WaterField<'_>) -> Pose {
        let (at, rotation) = self.frame(sea, sea.time);
        Pose {
            rotation,
            offset: at - rotation * self.pivot,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Pose {
    rotation: Quat,
    offset: Vec3,
}

impl Pose {
    pub(crate) fn apply(self, mut part: Fixture) -> Fixture {
        part.origin = self.rotation * part.origin + self.offset;
        part.inverse *= self.rotation.conjugate();
        part
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WaterCell;

    #[test]
    fn pitching_bow_and_stern_have_opposite_carrier_velocities() -> Result<(), &'static str> {
        let cells = [WaterCell::default(); 4];
        // The sine response is an odd ramp through zero at x=0. Its
        // time derivative at x=1 is 5 mm times the angular frequency.
        let response = core::array::from_fn::<_, 25, _>(|i| {
            let x = u8::try_from(i % 5).unwrap_or_default();
            [128, 48 + 40 * x, 128, 128]
        });
        let sea = WaterField::new(&cells, 2, 1., 0.)
            .and_then(|f| f.with_scattering(&response, 5, [-2.; 2], 1.))
            .ok_or("sea")?;
        let hull = Mooring::new([0.; 3], [1., 0.], [0., 0.4], 0., 0.05).ok_or("boat")?;
        let speed = 0.005 * (9.81_f32 * 1.31).sqrt();
        let bow = hull.velocity(sea, Vec3::X);
        let stern = hull.velocity(sea, -Vec3::X);
        let mast = hull.velocity(sea, 2. * Vec3::Z);
        assert!(bow.distance(Vec3::Z * speed) < 0.0001);
        assert!(stern.distance(-bow) < 0.0001);
        assert!(mast.distance(-Vec3::X * (2. * speed)) < 0.0002);
        Ok(())
    }

    #[test]
    fn stations_recover_an_inclined_plane_in_both_bearings() -> Result<(), &'static str> {
        let cells = [WaterCell::default(); 4];
        let water = WaterField::new(&cells, 2, 1., 0.).ok_or("sea")?;
        // At time zero the first cosine channel is the elevation. 16 and
        // -24 byte steps per metre correspond to 2 and -3 mm per metre.
        let response = core::array::from_fn::<_, 25, _>(|i| {
            let x = u8::try_from(i % 5).unwrap_or_default();
            let y = u8::try_from(i / 5).unwrap_or_default();
            [176 + x * 16 - y * 24, 128, 128, 128]
        });
        let water = water
            .with_scattering(&response, 5, [-2.; 2], 1.)
            .ok_or("plane")?;
        for yaw in [0., 0.58, 1.57] {
            let bow = Vec2::from_angle(yaw);
            let hull = Mooring::new([0.; 3], bow.into(), (bow.perp() * 0.43).into(), 0., 0.05)
                .ok_or("hull")?;
            let ([_, _, z], slope) = hull.plane(water, 0.);
            assert!((z - 0.004).abs() < 1e-6);
            assert!(
                Vec2::from_array(slope).distance(Vec2::new(0.002, -0.003)) < 1e-6,
                "{slope:?}"
            );
        }
        Ok(())
    }
}
