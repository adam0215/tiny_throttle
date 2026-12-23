//! A single impact can emit a crown and a dispersing ripple. Reconstruct both
//! from a fixed-step contact so pause, slow captures and replay agree.
use frottle_flight::{Course, GRAVITY, Input, Quad, Tune, WaterField};
use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splash {
    origin: Vec3,
    normal: Vec3,
    motion: Vec3,
    speed: f32,
    start: f32,
}

impl Splash {
    /// Studio and the offscreen gallery reproduce a drop over a surveyed
    /// patch of water. The same swept contact decides when the spray starts.
    pub fn rehearsal(shot: super::Shot, course: Course<'_>) -> Option<Self> {
        let ("splash", _, [x, y, z], _) = shot else {
            return None;
        };
        let mut quad = Quad::new([x, y, z + 1.159], 0.);
        let tune = Tune::default();
        for _ in 0..340 {
            quad.step_in(Input::default(), &tune, course);
            if quad.crashed() {
                return Self::from_contact(&quad, course.water?);
            }
        }
        None
    }

    pub fn preview_time(self) -> f32 {
        self.start + 0.118
    }

    pub fn strike(self, previous: f32, now: f32) -> Option<(Vec3, f32)> {
        (previous < self.start && self.start <= now).then_some((self.origin, self.speed))
    }

    pub fn from_contact(quad: &Quad, water: WaterField<'_>) -> Option<Self> {
        let speed = quad.water_impact_mps();
        // Sliding past a piling or barely touching a crest cannot eject a
        // visible sheet. Tangential speed only biases an existing splash.
        if speed < 0.65 {
            return None;
        }
        let start = quad.elapsed_s();
        let [x, y, _] = quad.position_m();
        let sample = water.sample(x, y, start);
        let normal = (-Vec2::from_array(sample.slope)).extend(1.).normalize();
        let flow = Vec3::from_array(sample.velocity_mps);
        let relative = Vec3::from_array(quad.velocity_mps()) - flow;
        let tangent = relative - normal * relative.dot(normal);
        Some(Self {
            origin: Vec3::new(x, y, sample.height_m),
            normal,
            motion: flow + (tangent * 0.17).clamp_length_max(1.7),
            speed,
            start,
        })
    }

    pub(super) fn parameters(self, time: f32) -> [[f32; 4]; 3] {
        let age = time - self.start;
        if !(0.0..1.35).contains(&age) {
            return [[0.; 4]; 3];
        }
        [
            self.origin.extend(age).to_array(),
            self.normal.extend((self.speed * 0.39).min(3.9)).to_array(),
            self.motion.extend(GRAVITY).to_array(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Place;

    #[test]
    fn only_a_real_contact_emits_and_the_disturbance_expires() -> Result<(), &'static str> {
        for place in Place::ALL {
            let site = crate::world::TestSite::for_place(place);
            let mut events = place
                .shots()
                .iter()
                .filter_map(|&shot| Splash::rehearsal(shot, site.course()));
            if place == Place::Blueprint {
                assert!(events.next().is_none());
                continue;
            }
            let hit = events.next().ok_or("drop missed the water")?;
            assert!(events.next().is_none());
            assert!((0.3..0.66).contains(&hit.start));
            assert!(hit.normal.is_normalized());
            assert!(hit.strike(0., hit.start).is_some());
            assert!(hit.strike(hit.start, hit.preview_time()).is_none());
            assert_eq!(hit.parameters(hit.start - 0.001), [[0.; 4]; 3]);
            let [origin, ejection, _] = hit.parameters(hit.preview_time());
            assert!((origin[3] - 0.118).abs() < 1e-5);
            assert!((0.5..2.2).contains(&ejection[3]));
            assert_eq!(hit.parameters(hit.start + 1.4), [[0.; 4]; 3]);
        }
        Ok(())
    }
}
