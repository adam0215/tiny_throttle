//! Sample the same moving surface that lifts the camera and trips contact.
//! Only the strongest patch on each side of the listener can contribute
//! to each layer, regardless of the total length of coastline.
use super::{Ambient, Course, Ear, SoundField, Vec3, distance_gain};
use frottle_flight::WaterSample;
use glam::Vec2;

#[derive(Default, Clone, Copy)]
struct Patch {
    at: Vec3,
    power: f32,
}

impl Patch {
    fn offer(&mut self, at: Vec3, power: f32) {
        if power > self.power {
            *self = Self { at, power };
        }
    }
}

#[derive(Default)]
struct Side {
    laps: Patch,
    swash: Patch,
    stream: Patch,
}

fn threshold(value: f32, low: f32, high: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Side {
    fn sample(&mut self, wave: WaterSample, at: Vec3, distance: f32, peak: &mut Patch) {
        let near = distance_gain(distance, 16.);
        let flow = Vec2::from_array(wave.current_mps).length();
        let running = threshold(flow, 0.18, 0.65);
        let wet = threshold(wave.depth_m, 0., 0.12);
        // Advection sustains stream noise even on a sheltered stretch with
        // small waves. Wind drift and the orbital wave velocity do not.
        self.stream
            .offer(at, near * running * wet * (0.39 + 0.29 * wave.breaking));
        if wave.shore_m >= 2.4 || wave.amplitude <= 0. {
            return;
        }

        let edge = 1. - threshold(wave.shore_m, 0., 2.4);
        let shallow = 1. - threshold(wave.depth_m, 0.12, 1.52);
        let rise = wave.rise_mps.max(0.);
        let vertical = wave.velocity_mps[2].abs();
        let wash = (0.85 * wave.breaking + edge * (1.9 * vertical + 0.08 * wave.amplitude)).min(1.);
        let surge = wet * (1. - running * 0.85);
        let strength = near * surge;
        // Pilings, sea walls and hulls meet deep water abruptly. On the beach
        // a crest instead spreads into a broader hiss at the shallow margin.
        self.laps.offer(at, strength * (1. - shallow) * wash);
        self.swash
            .offer(at, strength * shallow * (wash + edge * rise));
        let energy = 0.55 * wave.breaking + edge * rise * 2.85;
        // A crest breaks at the same energy regardless of listener height.
        // Apply acoustic falloff once, while playing out the burst.
        if distance < 12. {
            peak.offer(at, surge * energy);
        }
    }
}

#[derive(Default)]
pub(super) struct Crest {
    burst: Patch,
    start: f32,
    ready: f32,
    spent: bool,
    impact: bool,
}

impl Crest {
    fn strike(&mut self, now: f32, peak: Patch, quad: Vec3, impact: f32) {
        if peak.power < 0.24 {
            self.spent = false;
        }
        if impact >= 1.2 && !self.impact {
            self.start = now;
            self.ready = now + 1.6;
            self.burst = Patch {
                at: quad,
                power: 0.31 + 0.69 * threshold(impact, 1.2, 9.),
            };
        } else if peak.power > 0.38 && !self.spent && now >= self.ready {
            self.start = now;
            self.ready = now + 1.6;
            self.spent = true;
            self.burst = Patch {
                at: peak.at,
                power: 0.24 + 0.49 * threshold(peak.power, 0.38, 0.62),
            };
        }
        self.impact = impact >= 1.2;
    }

    pub(super) fn listen(
        &mut self,
        field: &mut SoundField,
        ear: Ear,
        course: Course<'_>,
        volume: f32,
        impact: f32,
    ) {
        let Some(water) = course.water else {
            return;
        };
        let center = ear.at.truncate().round();
        let local = water.sample(center.x, center.y, ear.time);
        if (ear.at.z - local.height_m).abs() > 16. && impact <= 0. {
            return;
        }
        let mut sides = [Side::default(), Side::default()];
        let mut peak = Patch::default();
        let mut consider = |xy: Vec2, sample: WaterSample| {
            if sample.depth_m <= 0. {
                return;
            }
            let point = xy.extend(sample.height_m + 0.071);
            let dir = point - ear.at;
            let [left, right] = &mut sides;
            let side = if dir.dot(ear.left) > 0. { left } else { right };
            side.sample(sample, point, dir.length(), &mut peak);
        };
        // Anchor probes to whole metres, so a moving listener approaches a
        // crest instead of dragging a patch of white noise along the water.
        consider(center, local);
        for r in [1., 3., 7., 11.] {
            for d in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                for p in [center + r * d, center + r * (d + d.perp())] {
                    consider(p, water.sample(p.x, p.y, ear.time));
                }
            }
        }
        for side in sides {
            for (kind, patch) in [
                (Ambient::Lap, side.laps),
                (Ambient::Shore, side.swash),
                (Ambient::Stream, side.stream),
            ] {
                ear.place(field, course, kind, patch.at, volume * patch.power);
            }
        }
        // The breaker's energy drives acoustic pressure. Convert the winning
        // patch to linear amplitude once, before pressure-domain hysteresis.
        peak.power = peak.power.sqrt();
        self.strike(ear.time, peak, ear.quad, impact);
        let age = (ear.time - self.start) / 0.48;
        if self.burst.power > 0. && (0. ..1.).contains(&age) {
            let gain = distance_gain(ear.at.distance(self.burst.at), 16.);
            ear.place(
                field,
                course,
                Ambient::Splash,
                self.burst.at,
                volume * gain * self.burst.power * (1. - age).powi(2),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frottle_flight::{WaterCell, WaterField};

    fn listen(depth_m: f32, shore_m: f32, amplitude: f32, flow: f32) -> SoundField {
        let data = [WaterCell {
            depth_m,
            amplitude,
            current_mps: [0., -flow],
            shore_m,
            ..Default::default()
        }; 4];
        let course = Course {
            water: WaterField::new(&data, 2, 40., 0.),
            ..Default::default()
        };
        let ear = Ear {
            at: Vec3::Z,
            quad: Vec3::Z,
            left: Vec3::Y,
            ahead: Vec3::X,
            time: 0.471,
        };
        let mut field = SoundField::default();
        Crest::default().listen(&mut field, ear, course, 1., 0.);
        field
    }

    #[test]
    fn stored_depth_fetch_and_current_drive_distinct_layers() {
        assert_eq!(listen(-1., 0., 1., 0.65), SoundField::default());
        assert_eq!(listen(4., 12., 1., 0.02), SoundField::default());
        assert_eq!(listen(4., 0.35, 0., 0.02), SoundField::default());
        let deep = listen(4., 0.35, 0.9, 0.06);
        let lee = listen(4., 0.35, 0.08, 0.06);
        let thin = listen(0.28, 0.35, 0.9, 0.06);
        let river = listen(0.61, 1., 0., 0.57);
        assert!(deep.level(Ambient::Lap)[0] > 5. * lee.level(Ambient::Lap)[0]);
        assert_eq!(deep.level(Ambient::Shore), [0.; 2]);
        assert!(thin.level(Ambient::Shore)[0] > thin.level(Ambient::Lap)[0]);
        assert!(river.level(Ambient::Stream)[0] > 0.);
        assert_eq!(deep.level(Ambient::Stream), [0.; 2]);
    }

    #[test]
    fn reflected_crests_stay_quiet_in_the_lee() {
        let bursts = |amplitude| {
            let cells = [WaterCell {
                amplitude,
                depth_m: 5.,
                reflected: 0.39,
                shore_m: 0.8,
                ..Default::default()
            }; 4];
            let course = Course {
                water: WaterField::new(&cells, 2, 40., 0.),
                ..Default::default()
            };
            let mut crest = Crest::default();
            let mut count = 0;
            for frame in 0..100 {
                let mut field = SoundField::default();
                let listener = Ear {
                    at: Vec3::Z,
                    quad: Vec3::Z,
                    left: Vec3::Y,
                    ahead: Vec3::X,
                    time: frame as f32 * 0.05,
                };
                crest.listen(&mut field, listener, course, 1., 0.);
                count += usize::from(field.level(Ambient::Splash) != [0.; 2]);
            }
            count
        };
        assert_eq!(bursts(0.08), 0);
        assert!((1..=30).contains(&bursts(0.39)));
    }

    #[test]
    fn only_a_new_energetic_crest_or_impact_can_start_a_splash() {
        let mut state = Crest::default();
        let peak = |power| Patch { at: Vec3::Y, power };
        state.strike(0., peak(0.38), Vec3::X, 0.7);
        assert_eq!(state.burst.power, 0.);
        state.strike(0.1, peak(0.66), Vec3::X, 0.);
        assert_eq!(state.start, 0.1);
        state.strike(0.5, peak(0.), Vec3::X, 0.);
        state.strike(1.2, peak(0.72), Vec3::X, 0.);
        assert_eq!(state.start, 0.1);
        state.strike(1.9, peak(0.66), Vec3::X, 0.);
        state.strike(5., peak(0.66), Vec3::X, 0.);
        assert_eq!(state.start, 1.9);
        state.strike(5.1, peak(0.66), Vec3::X, 7.8);
        state.strike(5.2, peak(0.66), Vec3::X, 7.8);
        assert_eq!(state.start, 5.1);
        assert_eq!(state.burst.at, Vec3::X);
    }
}
