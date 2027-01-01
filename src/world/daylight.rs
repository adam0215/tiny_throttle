//! Local solar time. The authored afternoon composition fixes the rotation
//! and inclination of each world's orbit. No wall clock or simulation time.
use super::StudioSettings;
use glam::{Vec3, vec3};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TimeOfDay(f32);

impl TimeOfDay {
    pub const AFTERNOON: Self = Self(15.5);

    pub fn new(hour: f32) -> Option<Self> {
        (0.0..=24.)
            .contains(&hour)
            .then_some(Self(if hour == 24. { 0. } else { hour }))
    }

    pub const fn hour(self) -> f32 {
        self.0
    }
}

pub(super) struct Daylight {
    pub direction: Vec3,
    pub direct: Vec3,
    pub ambient: Vec3,
    pub solar: Vec3,
    pub night: f32,
    pub lamps: f32,
}

fn smooth(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn orbit(hour: f32, peak: f32) -> Vec3 {
    let (west, noon) = ((hour - 12.) * (TAU / 24.)).sin_cos();
    vec3(noon * (1. - peak * peak).sqrt(), -west, peak * noon)
}

impl StudioSettings {
    // The plate shop keeps its task lights on in daylight. Use the same
    // separate field for a manual Studio sun and the flight clock, so a
    // change of sun angle never adds a second copy of the lamp spill.
    pub(super) fn separate_lights(self) -> bool {
        self.time.is_some() || self.place == super::Place::Varvet
    }

    pub fn at_time(mut self, time: TimeOfDay) -> Self {
        self.time = Some(time);
        self
    }

    /// Unit vector toward the current shadow-casting body, in world space.
    pub fn light_direction(self) -> Vec3 {
        self.daylight().direction
    }

    pub(super) fn daylight(self) -> Daylight {
        let warmth = ((6500. - self.temperature) / 4000.).clamp(-0.5, 1.);
        let key = vec3(
            1. - 0.33 * (-warmth).max(0.),
            1. - 0.37 * warmth.abs(),
            1. - 0.78 * warmth.max(0.),
        );
        let authored = self.sun();
        let Some(time) = self.time else {
            // Studio's explicit azimuth and elevation remain independent of the clock.
            return Daylight {
                direction: authored,
                direct: key,
                ambient: Vec3::ONE,
                solar: authored,
                night: 0.,
                lamps: if self.separate_lights() { 0. } else { -1. },
            };
        };

        let reference = TimeOfDay::AFTERNOON.hour();
        let peak = (authored.z / orbit(reference, 1.).z).min(0.99);
        let anchor = orbit(reference, peak);
        let north = self.azimuth.to_radians() - anchor.y.atan2(anchor.x);
        let rotate = |v, angle| glam::Quat::from_rotation_z(angle) * v;
        let solar = if time == TimeOfDay::AFTERNOON {
            authored
        } else {
            rotate(orbit(time.hour(), peak), north)
        };
        let altitude = solar.z.clamp(-1., 1.).asin().to_degrees();
        let night = 1. - smooth(-12., 0., altitude);
        let lamps = 1. - smooth(-4., 5., altitude);
        let daylight = smooth(-4., 13., altitude);
        let ambient = vec3(0.32, 0.36, 0.44)
            .lerp(Vec3::ONE, daylight)
            .lerp(vec3(0.063, 0.103, 0.176), night);
        let (source, direct) = if altitude >= 0. {
            let noon = smooth(authored.z, peak, solar.z);
            let white = key.lerp(vec3(1., 0.97, 0.92), noon);
            let colour = vec3(1., 0.32, 0.095).lerp(white, smooth(0., 13., altitude));
            (solar, colour * smooth(0., 7., altitude))
        } else {
            // One shadow atlas. Exchange sources at zero direct flux so the
            // shadow cannot sweep backwards through the scene at dusk.
            let moon = rotate(orbit(time.hour() + 12., 0.57), north + 0.49);
            (moon, vec3(0.077, 0.119, 0.192) * smooth(0., 9., -altitude))
        };
        let direction = source.with_z(source.z.max(0.002)).normalize();
        Daylight {
            direction,
            direct,
            ambient,
            solar,
            night,
            lamps,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Place;

    #[test]
    fn the_yard_work_lights_match_the_afternoon_with_a_manual_sun() {
        let s = Place::Varvet.lighting();
        let flight = s.at_time(TimeOfDay::AFTERNOON);
        assert!(s.separate_lights() && flight.separate_lights());
        assert_eq!(s.daylight().lamps, flight.daylight().lamps);
        assert_eq!(s.daylight().ambient, flight.daylight().ambient);
        let manual = StudioSettings {
            azimuth: 32.,
            elevation: 5.,
            ..s
        };
        assert_eq!(manual.daylight().direction, manual.sun());
        assert_eq!(manual.daylight().lamps, 0.);
        assert!(!Place::Skaret.lighting().separate_lights());
    }

    #[test]
    fn orbit_and_twilight_are_continuous_across_midnight_and_both_horizons() {
        assert!(TimeOfDay::new(f32::NAN).is_none());
        assert!(TimeOfDay::new(-1.).is_none());
        assert!(TimeOfDay::new(25.).is_none());
        assert_eq!(TimeOfDay::new(24.), TimeOfDay::new(0.));
        for place in Place::ALL {
            let s = place.lighting();
            let at = |hour| s.at_time(TimeOfDay(hour)).daylight();
            let afternoon = s.at_time(TimeOfDay::AFTERNOON).daylight();
            assert!(afternoon.direction.abs_diff_eq(s.sun(), 1.0e-6));
            assert_eq!(afternoon.direct, s.daylight().direct);
            assert_eq!(afternoon.ambient, Vec3::ONE);
            assert_eq!(at(12.).lamps, 0.);
            assert_eq!(at(0.).lamps, 1.);
            assert!(at(0.).direct.z > at(0.).direct.x && at(0.).direct.x > 0.);
            assert!(at(12.).solar.z > afternoon.solar.z);
            assert!(at(8.).direction.dot(at(16.).direction) < 0.);
            for hour in [6., 18.] {
                assert!((0.2..0.8).contains(&at(hour).lamps));
                assert!(at(hour).direct.length() < 0.001);
                assert!(at(hour - 0.001).ambient.distance(at(hour + 0.001).ambient) < 0.025);
            }
            for step in 0..96_u16 {
                let d = at(f32::from(step) / 4.);
                assert!(d.direction.is_normalized() && d.direction.z > 0.);
                assert!(d.direct.is_finite() && d.ambient.is_finite());
            }
        }
    }
}
