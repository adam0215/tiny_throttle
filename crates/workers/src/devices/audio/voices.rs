//! Fixed voice count. The host supplies spatial gains and surface energy,
//! while these procedural voices run on the audio clock at the device rate.
use super::{Ambient, SoundField};
use kira::Frame;
use std::f32::consts::{PI, TAU};

fn oscillator(phase: &mut f32, hz: f32, dt: f32) -> f32 {
    *phase += TAU * hz * dt;
    if *phase >= TAU {
        *phase -= TAU;
    }
    phase.sin()
}

#[derive(Clone, Copy)]
struct Voice {
    kind: Ambient,
    level: Frame,
    target: Frame,
    phase: f32,
    age: f32,
    variation: f32,
    low: f32,
    high: f32,
    band: f32,
    muffled: f32,
    mask: f32,
    obstruction: f32,
    pole: f32,
    seed: u32,
}

impl Voice {
    fn new(kind: Ambient) -> Self {
        let age = match kind {
            Ambient::Rigging => -0.75,
            Ambient::Gull => -1.32,
            Ambient::Thrush => -0.46,
            Ambient::Transformer
            | Ambient::Fridge
            | Ambient::Lap
            | Ambient::Shore
            | Ambient::Stream
            | Ambient::Splash => 0.,
        };
        Self {
            kind,
            level: Frame::ZERO,
            target: Frame::ZERO,
            phase: 0.,
            age,
            variation: 0.31,
            low: 0.,
            high: 0.,
            band: 0.,
            muffled: 0.,
            mask: 0.,
            obstruction: 0.,
            pole: 0.,
            seed: 0x9e3779b9_u32.wrapping_mul(1 + kind as u32),
        }
    }

    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        f32::from_bits(0x3f80_0000 | (self.seed >> 9)) - 1.
    }

    fn set(&mut self, field: &SoundField, dt: f32) {
        // The broad spectra of running water have lower RMS than the tonal
        // sounds at equal peak gain. Leave headroom for a simultaneous impact.
        let gain = match self.kind {
            Ambient::Transformer => 0.033,
            Ambient::Fridge => 0.016,
            Ambient::Rigging => 0.038,
            Ambient::Gull => 0.023,
            Ambient::Thrush => 0.026,
            Ambient::Lap => 0.16,
            Ambient::Shore => 0.21,
            Ambient::Stream => 0.112,
            Ambient::Splash => 0.195,
        };
        let [l, r] = field.level(self.kind);
        self.target = Frame::new(l, r) * gain;
        self.obstruction = field.obstruction(self.kind);
        self.pole = 1. - (-dt * TAU * 824.).exp();
    }

    fn next_call(&mut self, gap: f32, variation: f32) {
        self.variation = self.random();
        self.age = -(gap + self.random() * variation);
        self.phase = 0.;
    }

    fn call(&mut self, dt: f32) -> f32 {
        let t = self.age;
        if t < 0. {
            return 0.;
        }
        let v = self.variation;
        let (hz, envelope) = match self.kind {
            Ambient::Rigging => {
                // Two running halyards striking the same hollow spar.
                if t >= 1.15 {
                    self.next_call(4., 8.);
                    return 0.;
                }
                let pitch = 1. + v * 0.07;
                let ring = |time: f32| {
                    if time < 0. {
                        return 0.;
                    }
                    let a = TAU * pitch * time;
                    let env = (time * 550.).min(1.) * (-8.4 * time).exp();
                    env * (0.49 * (893. * a).sin()
                        + 0.26 * (1463. * a).sin()
                        + 0.18 * (2543. * a).sin())
                };
                return ring(t) + 0.4 * ring(t - 0.123 - v * 0.098);
            }
            Ambient::Gull => {
                if t >= 1.47 {
                    self.next_call(9., 12.);
                    return 0.;
                }
                let (u, level) = if t < 0.93 {
                    (t / 0.93, 1.)
                } else {
                    ((t - 1.11) / 0.36, 0.59)
                };
                if u < 0. {
                    return 0.;
                }
                let arch = (PI * u).sin();
                let pitch = 744. + 419. * arch - 194. * u + 85. * v + 22. * (36. * u).sin();
                (pitch, level * arch * (0.91 + 0.09 * (64. * t).sin()))
            }
            Ambient::Thrush => {
                if t >= 0.99 {
                    self.next_call(4.5, 8.);
                    return 0.;
                }
                let syllable = t / 0.26;
                let u = syllable.fract() / 0.76;
                if u > 1. {
                    return 0.;
                }
                let pitch = 2280.
                    + 710. * v
                    + 525. * (syllable.floor() * 1.91).sin()
                    + 712. * u
                    + 356. * (5.4 * u).sin();
                (pitch, (PI * u).sin().powi(2))
            }
            Ambient::Transformer
            | Ambient::Fridge
            | Ambient::Lap
            | Ambient::Shore
            | Ambient::Stream
            | Ambient::Splash => unreachable!(),
        };
        let note = oscillator(&mut self.phase, hz, dt);
        let overtone = note * (3. - 4. * note * note);
        envelope * (0.8 * note + 0.2 * overtone)
    }

    // Two corners remove DC and the white edge of the excitation.
    fn band_noise(&mut self, dt: f32, lo: f32, hi: f32) -> f32 {
        let n = self.random() * 2. - 1.;
        let upper = dt * TAU * hi;
        let rolloff = upper / (1. + upper);
        self.high += (n - self.high) * rolloff;
        self.low += (self.high - self.low) * (dt * TAU * lo).min(1.);
        self.band += (self.high - self.low - self.band) * rolloff;
        1.42 * self.band
    }

    fn water(&mut self, dt: f32) -> f32 {
        let (lo, hi) = match self.kind {
            Ambient::Lap => (86., 670.),
            Ambient::Shore => (128., 1980.),
            Ambient::Stream => (271., 3360.),
            Ambient::Splash => (62., 6120.),
            Ambient::Transformer
            | Ambient::Fridge
            | Ambient::Rigging
            | Ambient::Gull
            | Ambient::Thrush => {
                unreachable!()
            }
        };
        let foam = self.band_noise(dt, lo, hi);
        if self.kind == Ambient::Shore || self.kind == Ambient::Splash {
            return foam;
        }
        // Individual rising bubbles are audible beside a hull or a running
        // stream. Random gaps break the cadence without an audio sample loop.
        if self.age > 0.042 {
            self.next_call(
                0.005,
                if self.kind == Ambient::Lap {
                    0.227
                } else {
                    0.067
                },
            );
        }
        if self.age < 0. {
            return foam;
        }
        let u = self.age / 0.042;
        let base = if self.kind == Ambient::Lap {
            285.
        } else {
            715.
        };
        let tone = oscillator(
            &mut self.phase,
            base * (0.63 + 1.23 * self.variation + 0.45 * u),
            dt,
        );
        foam + 0.18 * tone * (u * 11.).min(1.) * (1. - u).powi(2)
    }

    fn sample(&mut self, dt: f32, ramp: f32) -> Frame {
        if self.target == Frame::ZERO && self.level == Frame::ZERO {
            return Frame::ZERO;
        }
        self.level += (self.target - self.level) * ramp;
        if self.target == Frame::ZERO && self.level.left.max(self.level.right) < 1e-6 {
            self.level = Frame::ZERO;
            return Frame::ZERO;
        }
        self.age += dt;
        let signal = match self.kind {
            Ambient::Transformer => {
                // Full-wave magnetostriction on a 50 Hz supply.
                let a = oscillator(&mut self.phase, 100., dt);
                0.58 * a + 0.25 * (2. * self.phase).sin() + 0.17 * a * (3. - 4. * a * a)
            }
            Ambient::Fridge => {
                // Compressor vibration in the plinth and the softer flow
                // through the grille, with slight flutter under load.
                let fan = self.band_noise(dt, 75., 760.);
                let a = oscillator(&mut self.phase, 48.8 + fan, dt);
                0.27 * a + 0.32 * (2. * self.phase).sin() + 0.11 * a * (3. - 4. * a * a) + fan
            }
            Ambient::Rigging | Ambient::Gull | Ambient::Thrush => self.call(dt),
            Ambient::Lap | Ambient::Shore | Ambient::Stream | Ambient::Splash => self.water(dt),
        };
        self.muffled += (signal - self.muffled) * self.pole;
        self.mask += (self.obstruction - self.mask) * ramp;
        self.level * (signal + self.mask * (self.muffled - signal))
    }
}

pub(super) struct Voices {
    sounds: [Voice; Ambient::ALL.len()],
    ramp: f32,
}

impl Default for Voices {
    fn default() -> Self {
        Self {
            sounds: Ambient::ALL.map(Voice::new),
            ramp: 0.,
        }
    }
}

impl Voices {
    pub(super) fn set(&mut self, field: &SoundField, dt: f32) {
        self.ramp = (dt / 0.023).min(1.);
        for sound in &mut self.sounds {
            sound.set(field, dt);
        }
    }

    pub(super) fn reset(&mut self) {
        for sound in &mut self.sounds {
            sound.level = Frame::ZERO;
            sound.mask = 0.;
            sound.muffled = 0.;
            sound.band = 0.;
            sound.low = 0.;
            sound.high = 0.;
        }
    }

    pub(super) fn sample(&mut self, dt: f32) -> Frame {
        let mut wet = Frame::ZERO;
        for sound in &mut self.sounds {
            wet += sound.sample(dt, self.ramp);
        }
        // Soft ceiling on the environmental bus only. Motor dynamics and
        // the existing prop-wash thresholds are independent of this limiter.
        let peak = wet.left.abs().max(wet.right.abs());
        wet * (1. + (peak / 0.079).powi(2)).sqrt().recip()
    }
}
