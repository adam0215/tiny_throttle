//! Two overlapping transients and one continuously driven friction layer.
//! The contact solver owns start, level and release, even on a long slide.
use super::{
    ContactSound, Finish,
    samples::{self, Clip},
};

#[derive(Default)]
struct Strike {
    clip: Clip,
    position: f32,
    pitch: f32,
    level: f32,
    snap_gain: f32,
}

impl Strike {
    fn new(contact: ContactSound, speed: f32) -> Self {
        let alternate = contact.strike.is_multiple_of(2);
        let choose = |[a, b]: [Clip; 2]| if alternate { b } else { a };
        let (clip, level, pitch) = match contact.finish {
            Finish::Hard => (choose(samples::HARD), 2.45, 1.14),
            Finish::Wood => (choose(samples::WOOD), 2.24, 1.08),
            Finish::Soft => (choose(samples::SOFT), 1.63, 1.03),
            Finish::Metal if speed >= 4. => (samples::SHEET, 1.85, 0.87),
            Finish::Metal => (choose(samples::ALLOY), 2.15, 0.94),
            Finish::Glass => (choose(samples::ALLOY), 1.7, 1.28),
        };
        let variation = (contact.strike.wrapping_mul(2654435761) >> 24) as f32 / 255.;
        Self {
            clip,
            position: 0.,
            pitch: pitch * (0.945 + 0.11 * variation),
            level: level * (speed / 7.).sqrt().min(1.25),
            snap_gain: ((speed - 5.) / 5.).clamp(0., 1.),
        }
    }

    fn sample(&mut self, dt: f32) -> f32 {
        if self.level == 0. {
            return 0.;
        }
        let mut cursor = self.position * 0.91;
        let mut v = self.clip.read(&mut self.position, self.pitch, dt, false) * self.level;
        // A short plastic snap underneath the surface impact on hard hits.
        if self.snap_gain > 0. {
            v += samples::CRACK.read(&mut cursor, 0., dt, false) * self.snap_gain;
        }
        if self.position >= self.clip.length() {
            self.level = 0.;
        }
        v
    }
}

#[derive(Default)]
pub(super) struct Foley {
    hits: [Strike; 2],
    position: f32,
    finish: Finish,
    change: f32,
    previous: f32,
    slide: f32,
}

impl Foley {
    pub(super) fn strike(&mut self, contact: ContactSound, speed: f32) {
        self.hits.swap(0, 1);
        let [new, _] = &mut self.hits;
        *new = Strike::new(contact, speed);
    }

    pub(super) fn sample(&mut self, finish: Finish, slip: f32, dt: f32) -> f32 {
        let [current, old] = &mut self.hits;
        // Let the previous hit decay under a harder follow-up.
        if old.level > 0. {
            old.level *= 1. - (dt / 0.018).min(1.);
            old.snap_gain *= 1. - (dt / 0.018).min(1.);
        }
        let hit = current.sample(dt) + old.sample(dt);
        if finish != self.finish || slip < 0.001 {
            self.previous = self.slide;
            self.change = 1.;
            self.finish = finish;
        }
        let (clip, pitch, gain) = match finish {
            Finish::Hard => (samples::CEMENT, 0.65, 0.79),
            Finish::Glass => (samples::CEMENT, 0.94, 0.58),
            Finish::Metal => (samples::RAIL, 0.84, 1.05),
            Finish::Wood => (samples::PLANK, 1.12, 1.26),
            Finish::Soft => (samples::PLANK, 0.56, 0.52),
        };
        if slip < 0.001 {
            self.slide = 0.;
            return hit;
        }
        if self.position >= clip.length() {
            self.position = 0.;
        }
        let pitch = pitch * (0.61 + 0.66 * slip);
        let grain = clip.read(&mut self.position, pitch, dt, true) * gain * slip;
        self.change = (self.change - dt / 0.003).max(0.);
        self.slide = grain + self.change * (self.previous - grain);
        hit + self.slide
    }
}
