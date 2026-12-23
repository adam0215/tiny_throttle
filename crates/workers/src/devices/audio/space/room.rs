//! Four scattering paths make the late field. Keep propagation times fixed
//! while flying through a doorway. Only send, absorption and decay change.
use kira::Frame;

const CAPACITY: usize = 4096;

struct Path {
    samples: [f32; CAPACITY],
    cursor: usize,
    valid: usize,
    length: usize,
    low: f32,
    decay: f32,
    target: f32,
}

impl Default for Path {
    fn default() -> Self {
        Self {
            samples: [0.; CAPACITY],
            cursor: 0,
            valid: 0,
            length: 1,
            low: 0.,
            decay: 0.,
            target: 0.,
        }
    }
}

impl Path {
    fn clear(&mut self) {
        self.valid = 0;
        self.low = 0.;
        self.decay = 0.;
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The device clock selects a bounded tap in a fixed delay line"
    )]
    fn configure(&mut self, seconds: f32, dt: f32, rt60: f32) {
        let n = (seconds / dt).round().clamp(1., (CAPACITY - 1) as f32) as usize;
        if self.length != n {
            self.clear();
            self.length = n;
        }
        // Each line loses 60 dB after rt60 seconds at low frequencies.
        self.target = (-6.907755 * dt * n as f32 / rt60).exp().min(0.97);
    }

    fn read(&mut self, pole: f32) -> f32 {
        let sample = if self.valid >= self.length {
            self.samples.get(self.cursor).copied().unwrap_or_default()
        } else {
            0.
        };
        self.low += pole * (sample - self.low);
        self.low
    }

    fn write(&mut self, input: f32, feedback: f32, attack: f32, release: f32) {
        let ramp = if self.target < self.decay {
            release
        } else {
            attack
        };
        self.decay += ramp * (self.target - self.decay);
        if let Some(slot) = self.samples.get_mut(self.cursor) {
            *slot = input + self.decay * feedback;
        }
        self.valid = (self.valid + 1).min(self.length);
        self.cursor += 1;
        if self.cursor >= self.length {
            self.cursor = 0;
        }
    }
}

#[derive(Default)]
pub(super) struct Room {
    paths: [Path; 4],
    gain: f32,
    target: f32,
    ramp: f32,
    pole: f32,
    release: f32,
    tail: f32,
}

impl Room {
    pub(super) fn clear(&mut self) {
        for path in &mut self.paths {
            path.clear();
        }
        self.gain = 0.;
        self.tail = 0.;
        self.target = 0.;
    }

    pub(super) fn set(&mut self, coverage: f32, span: f32, dt: f32) {
        // Fade excitation at the doorway. Previously reflected sound
        // keeps travelling with the hall's absorption after we leave.
        let scale = (span / 30.).min(1.);
        self.target = coverage * (0.11 + 0.24 * scale);
        self.ramp = (dt / 0.034).min(1.);
        if coverage == 0. {
            return;
        }
        let rt60 = 0.18 + coverage * (0.26 + 2.19 * scale);
        self.release = (dt / 0.65).min(1.);
        self.pole = 1. - (-dt * std::f32::consts::TAU * (4900. + scale * 2600.)).exp();
        // Unequal, prime lengths at 48 kHz. At a different sample rate
        // change the number of samples rather than the size of the room.
        for (path, n) in self.paths.iter_mut().zip([859., 1151., 1429., 1879.]) {
            path.configure(n / 48_000., dt, rt60);
        }
    }

    pub(super) fn sample(&mut self, input: f32) -> Frame {
        if self.target > 0. {
            self.tail = 1.;
        } else if self.tail == 0. {
            return Frame::ZERO;
        } else {
            self.tail -= self.tail * self.release;
            if self.tail < 0.004 {
                self.clear();
                return Frame::ZERO;
            }
        }
        self.gain += (self.target - self.gain) * self.ramp;
        let [a, b, c, d] = &mut self.paths;
        let l = a.read(self.pole);
        let r = b.read(self.pole);
        let u = c.read(self.pole);
        let v = d.read(self.pole);
        // Orthogonal Householder scattering. Together with a feedback
        // coefficient below one per path the tail always loses energy.
        let sum = 0.5 * (l + r + u + v);
        let send = 0.5 * input * self.gain;
        a.write(send, sum - l, self.ramp, self.release);
        b.write(-send, sum - r, self.ramp, self.release);
        c.write(send, sum - u, self.ramp, self.release);
        d.write(send, sum - v, self.ramp, self.release);
        Frame::new(l + u - r - v, l + r + v - u) * 0.5
    }
}
