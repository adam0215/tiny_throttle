//! Frozen eddies travel with the mean flow. Terrain and solid shelter are
//! queried at 62.5 Hz, then the wake relaxes at the 500 Hz integration rate.
use crate::Course;
use glam::{Quat, Vec2, Vec3};

/// Porous foliage affects wind only. The trunk and limbs remain solid fixtures.
#[derive(Clone, Copy, Debug)]
pub struct Canopy {
    center: Vec3,
    radius: f32,
    inverse: Quat,
    scale: Vec3,
    drag: f32,
}

impl Canopy {
    pub fn new(
        center_m: [f32; 3],
        size_m: [f32; 3],
        rotation_xyzw: [f32; 4],
        drag_per_m: f32,
    ) -> Option<Self> {
        let center = Vec3::from_array(center_m);
        let size = Vec3::from_array(size_m);
        let rotation = Quat::from_array(rotation_xyzw);
        if !center.is_finite()
            || !size.is_finite()
            || size.min_element() < 0.001
            || size.max_element() > 100.
            || !rotation.is_normalized()
            || !(0.001..=10.).contains(&drag_per_m)
        {
            return None;
        }
        Some(Self {
            center,
            radius: size.max_element() * 0.5,
            inverse: rotation.conjugate(),
            scale: 2. / size,
            drag: drag_per_m,
        })
    }

    // Clip the upstream segment to the unit sphere in crown space.
    // The lee gradually recovers as the foliage recedes upwind.
    fn depth(&self, p: Vec3, ray: Vec3, limit: f32) -> f32 {
        let offset = self.center - p;
        let closest = ray * (offset.dot(ray) / ray.length_squared()).clamp(0., limit);
        if offset.distance_squared(closest) >= self.radius * self.radius {
            return 0.;
        }
        let o = (self.inverse * offset) * self.scale;
        let d = (self.inverse * ray) * self.scale;
        let a = d.length_squared();
        let b = o.dot(d);
        let disc = b * b - a * (o.length_squared() - 1.);
        if disc <= 0. {
            return 0.;
        }
        let half = Vec2::splat(disc).sqrt().x;
        let start = ((b - half) / a).max(0.);
        let end = ((b + half) / a).min(limit);
        self.drag * ray.length() * (end - start).max(0.) * (1. - 0.5 * (start + end))
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Wind {
    mean: Vec3,
    pub velocity: Vec3,
    target: f32,
    exposure: f32,
    tick: u8,
}

impl Wind {
    pub(super) fn set(&mut self, mean: [f32; 3]) {
        let v = Vec3::from_array(mean);
        let mean = if v.is_finite() {
            v.clamp(Vec3::splat(-40.), Vec3::splat(40.))
                .clamp_length_max(40.)
        } else {
            Vec3::ZERO
        };
        if self.mean != mean {
            *self = Self {
                mean,
                ..Self::default()
            };
        }
    }

    pub(super) fn relocated(self) -> Self {
        Self {
            mean: self.mean,
            ..Self::default()
        }
    }

    pub(super) fn sample(&mut self, p: Vec3, seconds: f32, course: Course<'_>) -> Vec3 {
        if self.mean == Vec3::ZERO {
            return Vec3::ZERO;
        }
        let speed = self.mean.length();
        let direction = self.mean.normalize_or_zero();
        let side = Vec3::Z.cross(direction).normalize_or_zero();
        if self.tick == 0 {
            self.target = shelter(p, direction, side, course);
            if self.exposure == 0. {
                self.exposure = self.target;
            }
        }
        self.tick = (self.tick + 1) % 8;
        self.exposure += (self.target - self.exposure) * 0.041;
        let dry = course.ground(p).unwrap_or((0., Vec3::Z));
        // Use the local water datum for shear over a creek or bay. Short
        // ripples should not introduce new high-frequency gusts.
        let (floor, n) = if let Some(level) = course.water.map(|w| w.level_m)
            && dry.0 < level
        {
            (level, Vec3::Z)
        } else {
            dry
        };
        let height = (p.z - floor).max(0.);
        // Smooth near-surface shear, calibrated to the entered speed at 10 m.
        let shear = (height + 0.48) / (height + 1.6) * (11.6 / 10.48);
        let at = p - self.mean * seconds;
        let along = at.dot(direction);
        let cross = at.dot(side);
        let slow = Vec2::from_angle(0.073 * along + 0.041 * cross - seconds * 0.39).y;
        let shear_eddy = Vec2::from_angle(0.221 * along - 0.18 * cross - seconds * 0.77).y;
        let gust = Vec2::from_angle(0.493 * cross + 0.327 * along + seconds * 1.14).y;
        let turbulence = 0.058 + 0.124 * (1. - self.exposure);
        let v = self.mean * (1. + 0.202 * slow + 0.083 * shear_eddy)
            + side * speed * (0.135 * shear_eddy + turbulence * gust)
            + Vec3::Z * speed * turbulence * (0.57 * shear_eddy - 0.44 * gust);
        let bend = (1. - height / 8.).max(0.) * v.dot(n);
        self.velocity = (v - n * bend) * (shear * self.exposure);
        self.velocity
    }
}

fn shelter(p: Vec3, direction: Vec3, side: Vec3, course: Course<'_>) -> f32 {
    // A narrow post can shade one ray. Broad walls and ridges shadow the
    // entire upstream fan. Waves alter the boundary layer, not the skyline.
    let solids = Course {
        water: None,
        ..course
    };
    let upstream = -direction * 16.;
    let span = side * 3.5;
    let rays = [upstream, upstream - span, upstream + span];
    let limits = rays.map(|ray| solids.clearance(p.into(), (p + ray).into(), 0.));
    // Reject distant crowns once for the whole fan before tracing chords.
    let center = p + upstream * 0.5;
    let radius = (upstream * 0.5 + span).length();
    let mut depth = [0.; 3];
    for c in course.canopies {
        let reach = radius + c.radius;
        if center.distance_squared(c.center) > reach * reach {
            continue;
        }
        for ((sum, ray), limit) in depth.iter_mut().zip(rays).zip(limits) {
            *sum += c.depth(p, ray, limit);
        }
    }

    // Rational approximation to exp(-depth), bounded for overlapping crowns.
    let t = Vec3::from_array(limits);
    let tau = Vec3::from_array(depth);
    let transmission = t * t * (3. - 2. * t) / (Vec3::ONE + tau + 0.5 * tau * tau);
    0.12 + 0.88 * transmission.dot(Vec3::new(0.5, 0.25, 0.25))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{HeightField, Input, Quad, Tune};

    #[test]
    fn porous_windbreak_rotates_and_never_blocks_the_pilot() -> Result<(), &'static str> {
        let crown = Canopy::new(
            [-4., 0., 10.],
            [1., 4., 4.],
            Quat::from_rotation_z(core::f32::consts::FRAC_PI_2).into(),
            0.25,
        )
        .ok_or("crown")?;
        let p = Vec3::Z * 10.;
        let ray = Vec3::NEG_X * 16.;
        assert!((crown.depth(p, ray, 1.) - 0.75).abs() < 1e-5);
        assert!(crown.depth(p + Vec3::X * 8., ray, 1.) < 0.3);
        assert_eq!(crown.depth(p, ray, 0.1), 0.);
        let course = Course {
            canopies: &[crown],
            ..Course::default()
        };
        assert_eq!(course.clearance(p.into(), (p + ray).into(), 0.1), 1.);
        assert_eq!(shelter(p, Vec3::NEG_X, Vec3::Y, course), 1.);
        Ok(())
    }

    #[test]
    fn ridge_shadows_lee_and_redirects_air_up_the_slope() -> Result<(), &'static str> {
        // A 5 m high ridge at x=0 spans the entire upstream fan at z=2.
        let heights = [0., 5., 0., 0., 5., 0., 0., 5., 0.];
        let ridge = Course {
            terrain: Some(HeightField::new(&heights, 3, 5.).ok_or("ridge")?),
            ..Course::default()
        };
        let lee = Vec3::new(5., 0., 2.);
        assert!(shelter(lee, Vec3::X, Vec3::Y, ridge) < 0.26);
        assert_eq!(shelter(lee, Vec3::NEG_X, Vec3::Y, ridge), 1.);
        let mut wind = Wind::default();
        wind.set([9., 0., 0.]);
        let uphill = wind.sample(Vec3::new(-3., 0., 2.2), 0., ridge);
        assert!(uphill.z > 0.5 && uphill.z < uphill.x);
        Ok(())
    }

    #[test]
    fn repeated_settings_preserve_gusts_and_the_clock_survives_respawn() {
        let mut a = Quad::new([0., 0., 40.], 0.);
        a.set_wind([9., 0., 0.]);
        let mut b = a;
        for _ in 0..400 {
            b.set_wind([9., 0., 0.]);
            for q in [&mut a, &mut b] {
                q.step(Input::default(), &Tune::default(), &[]);
            }
            assert_eq!(a.wind_mps(), b.wind_mps());
            assert_eq!(a.velocity_mps(), b.velocity_mps());
        }
        let time = a.elapsed_s();
        a.respawn([0., 0., 10.], 0.);
        a.step(Input::default(), &Tune::default(), &[]);
        let mut at = Wind::default();
        at.set([9., 0., 0.]);
        let v = at.sample(Vec3::Z * 10., time, Course::default());
        assert_eq!(a.wind_mps(), v.to_array());
        assert!(v.y.abs() > 0.05 && (v.x - 9.).abs() > 0.1);
        a.set_wind([f32::NAN, 0., 0.]);
        assert_eq!(a.wind_mps(), [0.; 3]);
    }
}
