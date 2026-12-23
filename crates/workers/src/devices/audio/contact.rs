//! Contact excites a short broadband knock and three damped modes. Sliding
//! continuously excites the same material with irregular grains of friction.
use std::f32::consts::TAU;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Finish {
    #[default]
    Hard,
    Metal,
    Wood,
    Glass,
    Soft,
}

#[derive(Clone, Copy, Default)]
pub struct ContactSound {
    pub finish: Finish,
    /// The host holds each strike across several mixer updates.
    pub strike: u32,
    pub normal_mps: f32,
    pub friction: f32,
}

#[derive(Default)]
struct Mode {
    x: f32,
    y: f32,
    cos: f32,
    sin: f32,
    drive: f32,
}

impl Mode {
    fn tune(&mut self, hz: f32, seconds: f32, dt: f32) {
        let decay = (-dt / seconds).exp();
        let (sin, cos) = (TAU * hz * dt).sin_cos();
        self.cos = decay * cos;
        self.sin = decay * sin;
        self.drive = (1. - decay * decay).sqrt();
    }

    fn ring(&mut self, impulse: f32, grain: f32) -> f32 {
        let x = self.x + impulse + self.drive * grain;
        self.x = x * self.cos - self.y * self.sin;
        self.y = x * self.sin + self.y * self.cos;
        self.y
    }
}

#[derive(Default)]
pub(super) struct Contact {
    foley: super::foley::Foley,
    last: u32,
    tuned: Option<(Finish, f32)>,
    modes: [Mode; 3],
    sheet: [Mode; 3],
    ridge: f32,
    texture: f32,
    roughness: f32,
    runout: f32,
    kick: f32,
    knock: f32,
    grit: f32,
    low: f32,
    envelope: f32,
    target: f32,
    remaining: f32,
    seed: u32,
    brightness: f32,
}

impl Contact {
    pub(super) fn set(&mut self, contact: ContactSound, dt: f32) {
        self.target = super::limit(contact.friction, 1.);
        let hit = super::limit(contact.normal_mps, 24.);
        let strike = hit > 0. && self.last != contact.strike;
        if !strike && self.target == 0. {
            return;
        }
        let finish = contact.finish;
        if self.tuned != Some((finish, dt)) {
            let (pitch, decay, brightness) = match finish {
                Finish::Metal => ([143., 513., 2071.], [0.038, 0.121, 0.051], 1.),
                Finish::Glass => ([249., 1511., 3257.], [0.023, 0.081, 0.055], 0.83),
                Finish::Hard => ([155., 391., 1229.], [0.029, 0.021, 0.013], 0.69),
                Finish::Wood => ([118., 264., 586.], [0.041, 0.029, 0.019], 0.46),
                Finish::Soft => ([89., 175., 297.], [0.018, 0.012, 0.008], 0.19),
            };
            for ((mode, hz), seconds) in self.modes.iter_mut().zip(pitch).zip(decay) {
                mode.tune(hz, seconds, dt);
            }
            if finish == Finish::Metal {
                for (mode, (hz, seconds)) in
                    self.sheet
                        .iter_mut()
                        .zip([(321., 0.094), (854., 0.135), (1486., 0.073)])
                {
                    mode.tune(hz, seconds, dt);
                }
            } else {
                self.sheet = Default::default();
            }
            self.brightness = brightness;
            self.tuned = Some((finish, dt));
        }
        if strike {
            self.foley.strike(contact, hit);
            self.last = contact.strike;
            self.kick = (hit / 7.).sqrt().min(1.38);
            self.knock = self.kick;
            self.runout = self.kick;
        }
        self.remaining = 1.4;
    }

    pub(super) fn sample(&mut self, dt: f32) -> f32 {
        if self.remaining <= 0. {
            return 0.;
        }
        self.remaining -= dt;
        self.envelope += (self.target - self.envelope) * (dt / 0.006).min(1.);
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = f32::from_bits(0x3f80_0000 | (self.seed >> 9)) * 2. - 3.;
        // Band-limit roughness and let individual asperities stand out.
        self.low += (noise - self.low) * (dt * 1950.).min(1.);
        self.grit += (noise - self.grit) * (dt * (5300. + 16500. * self.brightness)).min(1.);
        let grain = (self.grit - self.low) * (0.65 + 3. * self.grit.abs());
        // Traverse irregular patches faster as slip increases. Decouple
        // their envelope from the fine, band-limited texture above.
        self.ridge -= dt * (19. + 152. * self.envelope.powi(2));
        if self.ridge <= 0. {
            self.ridge += 0.75 + noise.abs();
            self.roughness = 0.14 + noise.powi(4) * 1.65;
        }
        self.texture += (self.roughness - self.texture) * (dt * 630.).min(1.);
        let scrape = self.envelope * self.texture * grain;
        // A brief, irregular rattle as the frame unloads after impact.
        self.runout *= 1. - (dt / 0.042).min(1.);
        let rattle = self.runout * self.texture * grain;
        let kick = std::mem::take(&mut self.kick);
        let [body, mid, high] = &mut self.modes;
        let drive = scrape * 0.29 + rattle * 0.48;
        let mut ring = body.ring(kick, drive)
            + self.brightness * (0.47 * mid.ring(kick, drive) + 0.33 * high.ring(kick, drive));
        if matches!(self.tuned, Some((Finish::Metal, _))) {
            for mode in &mut self.sheet {
                ring += 0.39 * mode.ring(kick, drive);
            }
        }
        let attack = self.knock * (grain + 2. * self.low);
        self.knock *= 1. - (dt / 0.012).min(1.);
        let finish = self.tuned.map(|(finish, _)| finish).unwrap_or_default();
        let recording = self.foley.sample(finish, self.envelope, dt);
        recording + 0.49 * ring + 0.42 * attack + 0.33 * scrape + 0.37 * rattle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_strike_rings_longer_on_sheet_metal_and_never_retriggers() {
        for rate in [44100, 48000, 96000] {
            let render = |finish| {
                let mut voice = Contact::default();
                let dt = 1. / rate as f32;
                let mut tail = 0.;
                for i in 0..rate / 2 {
                    if i % 512 == 0 {
                        voice.set(
                            ContactSound {
                                finish,
                                strike: 1,
                                normal_mps: 6.,
                                friction: 0.,
                            },
                            dt,
                        );
                    }
                    let v = voice.sample(dt);
                    if i > rate / 5 {
                        tail += v * v;
                    }
                }
                tail / rate as f32
            };
            let metal = render(Finish::Metal);
            let wood = render(Finish::Wood);
            let hard = render(Finish::Hard);
            eprintln!("{rate} Hz tail metal {metal:.9} wood {wood:.9} hard {hard:.9}");
            assert!(metal > 0.0001 && metal > wood.max(hard) * 100.);
            assert!(wood < 5e-6 && hard < 5e-6);
        }
    }
}
