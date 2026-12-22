//! One mono send from the four rotors to six independent first reflections.
//! The ray distances arrive on the video clock. Crossfading adjacent reads
//! avoids clicks and pitch sweeps when a ray moves past a doorway.
use kira::Frame;

const TAPS: usize = 6;
const SAMPLES: usize = 1 << 14;

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Reflection {
    /// Excess path over the direct sound, in seconds.
    pub delay_s: f32,
    pub gain: [f32; 2],
    pub cutoff_hz: f32,
}

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct SoundField {
    pub reflections: [Reflection; TAPS],
    levels: [[f32; 2]; Ambient::ALL.len()],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ambient {
    Transformer,
    Rigging,
    Gull,
    Thrush,
    Lap,
    Shore,
    Stream,
    Splash,
}

impl Ambient {
    pub(super) const ALL: [Self; 8] = [
        Self::Transformer,
        Self::Rigging,
        Self::Gull,
        Self::Thrush,
        Self::Lap,
        Self::Shore,
        Self::Stream,
        Self::Splash,
    ];
}

impl SoundField {
    pub fn set(&mut self, kind: Ambient, level: [f32; 2]) {
        if let Some(slot) = self.levels.get_mut(kind as usize) {
            *slot = level.map(|v| if v.is_finite() { v.clamp(0., 1.) } else { 0. });
        }
    }

    pub fn level(&self, kind: Ambient) -> [f32; 2] {
        self.levels.get(kind as usize).copied().unwrap_or_default()
    }

    pub(super) fn audible(&self) -> bool {
        self.levels.iter().flatten().any(|&v| v > 0.)
    }
}

#[derive(Clone, Copy)]
struct Tap {
    old: usize,
    new: usize,
    fade: f32,
    current: Frame,
    target: Frame,
    tone: f32,
    filter: f32,
}

impl Default for Tap {
    fn default() -> Self {
        Self {
            old: 1,
            new: 1,
            fade: 1.,
            current: Frame::ZERO,
            target: Frame::ZERO,
            tone: 0.,
            filter: 1.,
        }
    }
}

impl Tap {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "A finite, clamped sample delay fits the fixed ring"
    )]
    fn set(&mut self, path: Reflection, dt: f32) {
        let [left, right] = path.gain;
        if !path.delay_s.is_finite()
            || !(0. ..=0.16).contains(&path.delay_s)
            || !path.cutoff_hz.is_finite()
            || !left.is_finite()
            || !right.is_finite()
            || left.max(right) <= 0.
        {
            self.target = Frame::ZERO;
            return;
        }
        let delay = (path.delay_s / dt).round().clamp(1., (SAMPLES - 1) as f32) as usize;
        if delay != self.new {
            self.old = if self.current == Frame::ZERO {
                delay
            } else {
                self.new
            };
            self.new = delay;
            self.fade = 0.;
        }
        // Six paths cannot add more than 24% to either motor channel.
        let [l, r] = path.gain.map(|g| g.clamp(0., 0.04));
        self.target = Frame::new(l, r);
        let omega = std::f32::consts::TAU * path.cutoff_hz.clamp(180., 8500.) * dt;
        self.filter = omega / (1. + omega);
    }

    fn sample(&mut self, line: &Delay, ramp: f32, fade: f32) -> Frame {
        if self.target == Frame::ZERO && self.current == Frame::ZERO {
            return Frame::ZERO;
        }
        self.current += (self.target - self.current) * ramp;
        if self.target == Frame::ZERO && self.current.left.max(self.current.right) < 1e-6 {
            *self = Self::default();
            return Frame::ZERO;
        }
        let echo = line.read(self.new);
        let sample = if self.fade < 1. {
            self.fade = (self.fade + fade).min(1.);
            echo + (line.read(self.old) - echo) * (1. - self.fade)
        } else {
            echo
        };
        self.tone += (sample - self.tone) * self.filter;
        self.current * self.tone
    }
}

struct Delay {
    samples: [f32; SAMPLES],
    cursor: usize,
    valid: usize,
}
impl Delay {
    fn read(&self, age: usize) -> f32 {
        if age > self.valid {
            return 0.;
        }
        self.samples
            .get(self.cursor.wrapping_sub(age) & (SAMPLES - 1))
            .copied()
            .unwrap_or_default()
    }
    fn push(&mut self, sample: f32) {
        if let Some(slot) = self.samples.get_mut(self.cursor & (SAMPLES - 1)) {
            *slot = sample;
        }
        self.cursor = self.cursor.wrapping_add(1);
        self.valid = (self.valid + 1).min(SAMPLES);
    }
}

pub(super) struct Returns {
    line: Delay,
    paths: [Tap; TAPS],
    ramp: f32,
    fade: f32,
}
impl Default for Returns {
    fn default() -> Self {
        Self {
            line: Delay {
                samples: [0.; SAMPLES],
                cursor: 0,
                valid: 0,
            },
            paths: [Tap::default(); TAPS],
            ramp: 0.,
            fade: 0.,
        }
    }
}

impl Returns {
    pub(super) fn reset(&mut self) {
        // Stale samples can never leak back after a pause or a map transition.
        self.line.valid = 0;
        self.paths = [Tap::default(); TAPS];
    }

    pub(super) fn set(&mut self, field: &SoundField, dt: f32) {
        self.ramp = (dt / 0.018).min(1.);
        self.fade = (dt / 0.006).min(1.);
        for (tap, &path) in self.paths.iter_mut().zip(&field.reflections) {
            tap.set(path, dt);
        }
    }

    pub(super) fn reflect(&mut self, dry: Frame) -> Frame {
        let mut wet = Frame::ZERO;
        for tap in &mut self.paths {
            wet += tap.sample(&self.line, self.ramp, self.fade);
        }
        self.line.push(0.5 * (dry.left + dry.right));
        wet
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn echo_follows_excess_distance_and_pause_forgets_the_old_room() {
        for rate in [44_100, 48_000, 96_000] {
            let mut field = SoundField::default();
            field.reflections[0] = Reflection {
                delay_s: 0.01,
                gain: [0.038, 0.008],
                cutoff_hz: 3500.,
            };
            let mut echoes = Returns::default();
            echoes.set(&field, 1. / rate as f32);
            let delay = rate / 100;
            let tick = Frame::new(1., 1.);
            assert_eq!(echoes.reflect(tick), Frame::ZERO);
            for _ in 1..delay {
                assert_eq!(echoes.reflect(Frame::ZERO), Frame::ZERO);
            }
            let reflection = echoes.reflect(tick);
            assert!(reflection.left > 4. * reflection.right && reflection.right > 0.);
            echoes.reset();
            echoes.set(&field, 1. / rate as f32);
            for _ in 0..=delay {
                assert_eq!(echoes.reflect(Frame::ZERO), Frame::ZERO);
            }
        }
    }
}
