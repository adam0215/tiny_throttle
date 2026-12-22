use std::convert::Infallible;
use std::f32::consts::TAU;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use kira::command::CommandReader;
use kira::info::Info;
use kira::sound::{Sound, SoundData};
use kira::{AudioManager, DefaultBackend, Frame};

use super::Shared;
mod proof;
mod space;
mod voices;
pub use proof::{AudioReport, write_audio};
pub use space::{Ambient, Reflection, SoundField};

pub(super) fn run(shared: &Shared, changes: CommandReader<Mix>) {
    while !shared.stop.load(Ordering::Acquire) {
        if let Ok(mut mixer) = AudioManager::<DefaultBackend>::new(Default::default()) {
            let synth = Synth::new(changes);
            if mixer.play(synth).is_ok() {
                shared.audio_available.store(true, Ordering::Relaxed);
                while !shared.stop.load(Ordering::Acquire) {
                    thread::park();
                }
            }
            return;
        }
        thread::park_timeout(Duration::from_secs(2));
    }
}

#[derive(Default, Clone, Copy)]
pub struct Mix {
    shaft_hz: [f32; 4],
    motor_gain: f32,
    wash_gain: f32,
    brake_gain: f32,
    ambience: f32,
    field: SoundField,
}

impl Mix {
    fn silent(&self) -> bool {
        self.motor_gain + self.wash_gain + self.brake_gain + self.ambience == 0.
    }

    #[must_use]
    pub fn with_field(mut self, field: SoundField) -> Self {
        self.ambience = f32::from(field.audible());
        self.field = field;
        self
    }

    /// Motor order is front left, front right, rear left, rear right. Volumes are linear 0..1.
    pub fn new(
        rpm: [f32; 4],
        motors: f32,
        wind: f32,
        chase: bool,
        [wash, brake]: [f32; 2],
    ) -> Self {
        let limit = |v: f32, max| {
            if v.is_finite() {
                v.clamp(0.0, max)
            } else {
                0.0
            }
        };
        let [wash, brake] = [wash, brake].map(|level| super::feedback(level, super::SOUND_ONSET));
        let scale = limit(wind, 1.) * if chase { 0.46 } else { 1. };
        Self {
            shaft_hz: rpm.map(|v| limit(v, 60_000.0) / 60.0),
            motor_gain: limit(motors, 1.0) * if chase { 0.13 } else { 0.20 },
            wash_gain: 0.18 * wash * scale,
            brake_gain: 0.085 * brake * scale,
            ..Self::default()
        }
    }
}

struct Synth {
    changes: CommandReader<Mix>,
    target: Mix,
    current: Mix,
    since_update: f32,
    phase: [f32; 4],
    noise: u32,
    wash: Frame,
    brake: Frame,
    reflections: space::Returns,
    voices: voices::Voices,
    playing: bool,
}

impl Synth {
    fn new(changes: CommandReader<Mix>) -> Self {
        Self {
            changes,
            target: Mix::default(),
            current: Mix::default(),
            since_update: 0.0,
            phase: [0.0, 1.7, 4.1, 5.2],
            noise: 0xcafe_babe,
            wash: Frame::ZERO,
            brake: Frame::ZERO,
            reflections: space::Returns::default(),
            voices: voices::Voices::default(),
            playing: false,
        }
    }

    fn noise(&mut self) -> f32 {
        // Xorshift, using the high bits as a uniform mantissa.
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        f32::from_bits(0x3f80_0000 | (self.noise >> 9)) * 2.0 - 3.0
    }

    fn render(&mut self, out: &mut [Frame], dt: f32) {
        if let Some(update) = self.changes.read() {
            self.target = update;
            self.since_update = 0.0;
            self.reflections.set(&update.field, dt);
            self.voices.set(&update.field, dt);
        }
        // A brief ramp on pause avoids discontinuities and reaches silence within 50 ms.
        let ramp = if self.target.silent() { 0.003 } else { 0.008 };
        let slew = (dt / ramp).min(1.0);
        let filter = |hz: f32| (dt * TAU * hz).min(1.0);
        let wash_filter = filter(170.);
        let brake_filter = filter(2200.);
        for frame in out {
            self.since_update += dt;
            // Silence on a suspended window, even if the host stops submitting frames.
            if self.since_update > 0.25 && !self.target.silent() {
                self.target = Mix::default();
            }
            let smooth = |now: &mut f32, target: f32| {
                *now += (target - *now) * slew;
                if *now < 1e-6 {
                    *now = 0.0;
                }
            };
            smooth(&mut self.current.motor_gain, self.target.motor_gain);
            smooth(&mut self.current.wash_gain, self.target.wash_gain);
            smooth(&mut self.current.brake_gain, self.target.brake_gain);
            smooth(&mut self.current.ambience, self.target.ambience);
            if self.current.silent() {
                if self.playing {
                    self.reflections.reset();
                    self.voices.reset();
                    self.playing = false;
                }
                *frame = Frame::ZERO;
                continue;
            }
            self.playing = true;
            let mut motors = Frame::ZERO;
            let pan = [(1.0, 0.36), (0.36, 1.0), (0.85, 0.40), (0.40, 0.85)];
            for (((phase, hz), target), (l, r)) in self
                .phase
                .iter_mut()
                .zip(&mut self.current.shaft_hz)
                .zip(self.target.shaft_hz)
                .zip(pan)
            {
                smooth(hz, target);
                *phase += TAU * *hz * dt;
                if *phase >= TAU {
                    *phase -= TAU;
                }
                // Three blades per revolution, plus the shaft tone and blade harmonic.
                let shaft = phase.sin();
                let blades = shaft * (3.0 - 4.0 * shaft * shaft);
                let tone = 0.32 * shaft + 0.53 * blades + 0.15 * (6.0 * *phase).sin();
                let amplitude = (*hz / 540.0).min(1.0).sqrt();
                motors += Frame::new(l, r) * (amplitude * tone);
            }
            *frame = (motors + self.reflections.reflect(motors)) * self.current.motor_gain;
            if self.current.ambience > 0. {
                *frame += self.voices.sample(dt) * self.current.ambience;
            }
            if self.current.wash_gain + self.current.brake_gain == 0. {
                continue;
            }
            let air = Frame::new(self.noise(), self.noise());
            self.wash += (air - self.wash) * wash_filter;
            self.brake += (air - self.brake) * brake_filter;
            *frame += self.wash * self.current.wash_gain + self.brake * self.current.brake_gain;
        }
    }
}

impl SoundData for Synth {
    type Error = Infallible;
    type Handle = ();

    fn into_sound(self) -> Result<(Box<dyn Sound>, ()), Infallible> {
        Ok((Box::new(self), ()))
    }
}

impl Sound for Synth {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Kira samples have f32 precision"
        )]
        self.render(out, dt as f32);
    }

    fn finished(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kira::command::command_writer_and_reader;

    const DT: f32 = 1.0 / 48_000.0;

    #[test]
    fn individual_rotors_follow_shaft_rpm_and_pan_to_their_own_side() {
        for (index, rpm) in [6000.0, 12000.0, 18000.0, 24000.0].into_iter().enumerate() {
            let (mut updates, reader) = command_writer_and_reader();
            let mut synth = Synth::new(reader);
            let mut out = [Frame::ZERO; 4800];
            let values = std::array::from_fn(|i| if i == index { rpm } else { 0.0 });
            updates.write(Mix::new(values, 1.0, 0.0, false, [0.; 2]));
            synth.render(&mut out, DT);
            synth.render(&mut out, DT);

            let (mut left, mut right) = (0.0, 0.0);
            let mut cycles = 0u16;
            let mut previous = 0.0;
            for frame in out {
                left += frame.left.abs();
                right += frame.right.abs();
                cycles += u16::from(previous < 0.0 && frame.left >= 0.0);
                previous = frame.left;
            }
            assert_eq!(left > right, index.is_multiple_of(2));
            // Three blade passages per turn, over exactly 100 ms.
            assert!((f32::from(cycles) - rpm / 200.0).abs() <= 1.0);
        }
    }

    #[test]
    fn silent_start_headroom_and_fade_on_suspended_host() {
        let (mut updates, reader) = command_writer_and_reader();
        let mut synth = Synth::new(reader);
        let mut out = [Frame::ZERO; 480];
        synth.render(&mut out, DT);
        assert!(out.iter().all(|s| *s == Frame::ZERO));

        updates.write(Mix::new(
            [f32::NAN, 1e9, 28000.0, 15000.0],
            2.0,
            1.0,
            false,
            [1.; 2],
        ));
        for _ in 0..20 {
            synth.render(&mut out, DT);
            assert!(
                out.iter()
                    .all(|s| s.left.abs() < 1.0 && s.right.abs() < 1.0)
            );
            assert!(out.iter().any(|s| s.left != s.right));
        }
        for _ in 0..25 {
            synth.render(&mut out, DT);
        }
        assert!(out.iter().all(|s| *s == Frame::ZERO));
    }

    #[test]
    fn fast_flight_and_moderate_tricks_leave_the_motors_alone() {
        let air = |flow| Mix::new([12_000.; 4], 0., 1., false, flow);
        assert!(air([0.; 2]).silent());
        assert!(air([0.8; 2]).silent());
        for flow in [[0.92, 0.], [0., 0.92]] {
            let mix = air(flow);
            assert!(!mix.silent());
            assert!(mix.wash_gain + mix.brake_gain < 0.1);
        }
        let peak = air([1.; 2]);
        assert!(peak.wash_gain + peak.brake_gain < 0.3);
    }

    #[test]
    fn braking_has_more_high_frequency_energy_than_wake_and_both_follow_air_volume() {
        let render = |flow, wind| {
            let (mut updates, reader) = command_writer_and_reader();
            let mut synth = Synth::new(reader);
            let mut out = [Frame::ZERO; 2400];
            // Isolate each layer by muting the motors.
            updates.write(Mix::new([12_000.; 4], 0., wind, false, flow));
            synth.render(&mut out, DT);
            let (mut energy, mut changes, mut last) = (0., 0., 0.);
            for frame in out {
                energy += frame.left * frame.left;
                changes += (frame.left - last) * (frame.left - last);
                last = frame.left;
            }
            updates.write(Mix::default());
            for _ in 0..2 {
                synth.render(&mut out, DT);
            }
            assert!(out.iter().all(|s| *s == Frame::ZERO));
            (energy, changes)
        };
        let (wake, low) = render([1., 0.], 1.);
        let (brake, high) = render([0., 1.], 1.);
        assert!(wake > 0. && brake > 0.);
        assert!(high / brake > low / wake);
        assert_eq!(render([1., 1.], 0.), (0., 0.));
        assert_eq!(render([0., 0.], 1.), (0., 0.));
    }
}
