//! Six first reflections and a shared diffuse room tail.
//! The ray distances arrive on the video clock. Crossfading adjacent reads
//! avoids clicks and pitch sweeps when a ray moves past a doorway.
use kira::Frame;
mod room;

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
    masks: [f32; Ambient::ALL.len()],
    motor_mask: f32,
    coverage: f32,
    span: f32,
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
    Fridge,
}

impl Ambient {
    pub(super) const ALL: [Self; 9] = [
        Self::Transformer,
        Self::Rigging,
        Self::Gull,
        Self::Thrush,
        Self::Lap,
        Self::Shore,
        Self::Stream,
        Self::Splash,
        Self::Fridge,
    ];
}

impl SoundField {
    pub fn enclosure(&self) -> f32 {
        self.coverage
    }

    /// Surveyed enclosure, mean wall-to-wall distance in metres and blockage of the direct path.
    pub fn room(&mut self, coverage: f32, span_m: f32, motor_mask: f32) {
        self.coverage = if coverage.is_finite() {
            coverage.clamp(0., 1.)
        } else {
            0.
        };
        self.span = if span_m.is_finite() {
            span_m.clamp(0., 80.)
        } else {
            0.
        };
        self.motor_mask = if motor_mask.is_finite() {
            motor_mask.clamp(0., 1.)
        } else {
            0.
        };
    }

    /// Several emitters of the same kind share one voice. Weight the lost
    /// treble by received power, so a hidden gull never muffles a nearer one.
    pub fn receive(&mut self, kind: Ambient, level: [f32; 2], mask: f32) {
        let [l, r] = level;
        if !l.is_finite() || !r.is_finite() || !mask.is_finite() {
            return;
        }
        let [a, b] = self.level(kind);
        let new = l * l + r * r;
        let weight = new / (a * a + b * b + new).max(f32::EPSILON);
        if let Some(value) = self.masks.get_mut(kind as usize) {
            *value += (mask.clamp(0., 1.) - *value) * weight;
        }
        self.set(kind, [a.hypot(l), b.hypot(r)]);
    }

    pub(super) fn obstruction(&self, kind: Ambient) -> f32 {
        self.masks.get(kind as usize).copied().unwrap_or_default()
    }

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
        let [l, r] = path.gain.map(|g| g.clamp(0., 0.15));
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
    room: room::Room,
    mask: f32,
    target: f32,
    direct: Frame,
    filter: f32,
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
            room: room::Room::default(),
            mask: 0.,
            target: 0.,
            direct: Frame::ZERO,
            filter: 0.,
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
        self.room.clear();
        self.direct = Frame::ZERO;
        self.mask = 0.;
        self.target = 0.;
    }

    pub(super) fn set(&mut self, field: &SoundField, dt: f32) {
        self.ramp = (dt / 0.018).min(1.);
        self.fade = (dt / 0.006).min(1.);
        self.filter = 1. - (-dt * std::f32::consts::TAU * 970.).exp();
        self.target = field.motor_mask;
        self.room.set(field.coverage, field.span, dt);
        for (tap, &path) in self.paths.iter_mut().zip(&field.reflections) {
            tap.set(path, dt);
        }
    }

    fn reflect(&mut self, dry: Frame) -> Frame {
        let mut wet = Frame::ZERO;
        for tap in &mut self.paths {
            wet += tap.sample(&self.line, self.ramp, self.fade);
        }
        self.line.push(0.5 * (dry.left + dry.right));
        wet
    }

    pub(super) fn render(&mut self, dry: Frame, ambient: Frame) -> Frame {
        self.mask += (self.target - self.mask) * self.ramp;
        self.direct += (dry - self.direct) * self.filter;
        let aircraft = dry + (self.direct * 0.26 - dry) * self.mask;
        // Ambient voices have already travelled to the receiver. Feed a
        // quieter copy into local early returns to preserve their bearing.
        let early = self.reflect(dry + ambient * 0.39);
        let send = aircraft + early + ambient;
        let late = self.room.sample(0.5 * (send.left + send.right));
        let signal = send + late;
        let peak = signal.left.abs().max(signal.right.abs());
        // Preserve the dry mix through the ordinary flight range. Above
        // the knee the same gain on both channels preserves image position.
        if peak > 0.88 {
            let over = peak - 0.88;
            signal * ((0.88 + over / (1. + over / 0.116)) / peak)
        } else {
            signal
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ambient_tail_is_stereo_causal_damped_and_forgotten_on_pause() {
        for rate in [44_100, 48_000, 96_000] {
            let dt = 1. / rate as f32;
            let mut field = SoundField::default();
            let mut room = Returns::default();
            field.room(0.92, 23., 0.);
            room.set(&field, dt);
            for _ in 0..rate / 4 {
                room.render(Frame::ZERO, Frame::ZERO);
            }
            let impulse = Frame::new(0.5, 0.5);
            assert_eq!(room.render(Frame::ZERO, impulse), impulse);
            let mut early = 0.;
            let mut late = 0.;
            let mut side = 0.;
            for i in 1..rate {
                let f = room.render(Frame::ZERO, Frame::ZERO);
                if i < rate * 17 / 1000 {
                    assert_eq!(f, Frame::ZERO);
                }
                let power = f.left * f.left + f.right * f.right;
                if i < rate / 4 {
                    early += power;
                } else if i > rate / 2 {
                    late += power;
                }
                side += (f.left - f.right).powi(2);
            }
            eprintln!("{rate} Hz tail · first quarter {early:.8}, second half {late:.10}");
            // The late field in this large room must remain measurable
            // beyond half a second, while losing at least 16 dB.
            assert!(early > 0.001 && (0.003..0.025).contains(&(late / early)));
            assert!(side > early * 0.15);
            room.render(impulse, Frame::ZERO);
            room.reset();
            room.set(&field, dt);
            for _ in 0..rate / 8 {
                assert_eq!(room.render(Frame::ZERO, Frame::ZERO), Frame::ZERO);
            }
        }
    }

    #[test]
    fn through_a_door_the_hall_rings_out_without_exciting_a_new_tail_outside() {
        let mut room = Returns::default();
        let mut hall = SoundField::default();
        hall.room(1., 40., 0.);
        room.set(&hall, 1. / 48000.);
        for _ in 0..12000 {
            room.render(Frame::ZERO, Frame::ZERO);
        }
        let impulse = Frame::new(0.5, 0.5);
        room.render(impulse, Frame::ZERO);
        room.set(&SoundField::default(), 1. / 48000.);
        let mut energy = 0.;
        for i in 0..192000 {
            let frame = room.render(Frame::ZERO, Frame::ZERO);
            if (14400..24000).contains(&i) {
                energy += frame.left.powi(2) + frame.right.powi(2);
            }
        }
        assert!(energy > 0.0001);
        assert_eq!(room.render(impulse, Frame::ZERO), impulse);
        for _ in 0..12000 {
            assert_eq!(room.render(Frame::ZERO, Frame::ZERO), Frame::ZERO);
        }
    }

    #[test]
    fn a_wall_absorbs_treble_and_the_dry_path_returns_when_it_clears() {
        let mut field = SoundField::default();
        field.room(0., 0., 1.);
        field.receive(Ambient::Gull, [0.09, 0.09], 1.);
        field.receive(Ambient::Gull, [0.63, 0.63], 0.);
        assert!((field.obstruction(Ambient::Gull) - 0.02).abs() < 1e-5);
        let mut room = Returns::default();
        room.set(&field, 1. / 48_000.);
        let pulse = Frame::new(0.6, 0.6);
        let mut filtered = Frame::ZERO;
        for _ in 0..7200 {
            filtered = room.render(pulse, Frame::ZERO);
        }
        let bass = filtered.left;
        for _ in 0..512 {
            room.render(pulse * -1., Frame::ZERO);
            filtered = room.render(pulse, Frame::ZERO);
        }
        assert!(bass > 0.14 && filtered.left.abs() < bass * 0.1);
        field.room(0., 0., 0.);
        room.set(&field, 1. / 48_000.);
        for _ in 0..7200 {
            filtered = room.render(pulse, Frame::ZERO);
        }
        assert!((filtered.left - pulse.left).abs() < 0.001);
    }

    #[test]
    fn hot_wet_and_dry_signals_share_stereo_headroom() {
        let mut room = Returns::default();
        let mut field = SoundField::default();
        field.room(1., 31., 0.);
        field.reflections.fill(Reflection {
            delay_s: 0.009,
            gain: [0.07, 0.07],
            cutoff_hz: 6400.,
        });
        room.set(&field, 1. / 48_000.);
        for i in 0..48_000 {
            let v = (i as f32 * 0.067).cos();
            let out = room.render(Frame::new(1.13 * v, -v), Frame::new(0.069, 0.071));
            assert!(out.left.abs().max(out.right.abs()) < 1.);
        }
    }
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
