use std::convert::Infallible;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use kira::command::CommandReader;
use kira::info::Info;
use kira::sound::{Sound, SoundData};
use kira::{AudioManager, DefaultBackend, Frame};

use super::Shared;
mod contact;
pub use contact::{ContactSound, Finish};
mod foley;
mod proof;
mod rotors;
mod samples;
mod space;
mod voices;
pub use proof::{AudioReport, write_audio, write_audio_stream};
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
    tip_scale: f32,
    motor_gain: f32,
    load: [f32; 4],
    air_gain: f32,
    airspeed: f32,
    rush_gain: f32,
    wash_gain: f32,
    brake_gain: f32,
    ambience: f32,
    field: SoundField,
    contact: ContactSound,
    generation: u32,
}

fn limit(v: f32, max: f32) -> f32 {
    if v.is_finite() { v.clamp(0., max) } else { 0. }
}

impl Mix {
    /// Scale tip speed relative to the five-inch reference. Smaller disks
    /// sustain higher shaft speeds at lower levels. Compress the gain range
    /// so a light frame brushing a surface remains audible over its motors.
    #[must_use]
    pub fn with_prop_radius(mut self, radius_m: f32) -> Self {
        self.tip_scale = limit(radius_m / 0.0635, 1.);
        self.motor_gain *= self.tip_scale.sqrt().sqrt();
        self
    }

    /// Actual airspeed, not ground speed. Ordinary passes remain quiet.
    #[must_use]
    pub fn with_dynamics(mut self, airspeed_mps: f32, motor_load: [f32; 4]) -> Self {
        self.load = motor_load.map(|v| limit(v, 1.));
        self.airspeed = limit(airspeed_mps, 90.);
        let fast = super::feedback(self.airspeed / 53., 32. / 53.);
        self.rush_gain = self.air_gain * 0.014 * fast;
        self
    }

    fn silent(&self) -> bool {
        self.motor_gain + self.rush_gain + self.wash_gain + self.brake_gain + self.ambience == 0.
    }

    /// Change on a discontinuity such as a respawn. A one-frame mute can
    /// be superseded before the latest-value audio channel is consumed.
    #[must_use]
    pub fn with_generation(mut self, generation: u32) -> Self {
        self.generation = generation;
        self
    }

    #[must_use]
    pub fn with_contact(mut self, sound: ContactSound) -> Self {
        self.contact = sound;
        self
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
        let [wash, brake] = [wash, brake].map(|level| super::feedback(level, super::SOUND_ONSET));
        let scale = limit(wind, 1.) * if chase { 0.46 } else { 1. };
        Self {
            // The ninth harmonic reaches 18 kHz at 120,000 RPM. Leave
            // headroom below Nyquist even on a 44.1 kHz device.
            shaft_hz: rpm.map(|v| limit(v, 120_000.) / 60.),
            tip_scale: 1.,
            motor_gain: limit(motors, 1.0) * if chase { 0.13 } else { 0.20 },
            air_gain: scale,
            wash_gain: 0.040 * wash * scale,
            brake_gain: 0.042 * brake * scale,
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
    contact: contact::Contact,
    rotors: rotors::Rotors,
    reflections: space::Returns,
    voices: voices::Voices,
    playing: bool,
    gate: f32,
    last: Frame,
    splice: f32,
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
            contact: contact::Contact::default(),
            rotors: rotors::Rotors::default(),
            reflections: space::Returns::default(),
            voices: voices::Voices::default(),
            playing: false,
            gate: 0.,
            last: Frame::ZERO,
            splice: 0.,
        }
    }

    fn reset(&mut self) {
        self.reflections.reset();
        self.voices.reset();
        self.contact = contact::Contact::default();
        self.rotors = rotors::Rotors::default();
        self.current = Mix::default();
        self.playing = false;
        self.gate = 0.;
    }

    fn render(&mut self, out: &mut [Frame], dt: f32) {
        if let Some(update) = self.changes.read() {
            if !update.silent() && update.generation != self.current.generation {
                // Clear the old room and loops before starting the new scene.
                // Keep just the last output sample for a short de-click ramp.
                self.splice = f32::from(self.playing);
                self.reset();
                self.current.generation = update.generation;
            }
            self.target = update;
            self.since_update = 0.0;
            if update.motor_gain > 0. {
                self.current.tip_scale = update.tip_scale;
                self.contact.set(update.contact, dt);
            } else {
                self.contact.set(ContactSound::default(), dt);
            }
            self.reflections.set(&update.field, dt);
            self.voices.set(&update.field, dt);
        }
        // A brief ramp on pause avoids discontinuities and reaches silence within 50 ms.
        let ramp = if self.target.silent() { 0.003 } else { 0.008 };
        let mut slew = (dt / ramp).min(1.);
        for frame in out {
            self.since_update += dt;
            // Silence on a suspended window, even if the host stops submitting frames.
            if self.since_update > 0.25 && !self.target.silent() {
                self.target = Mix::default();
                slew = (dt / 0.003).min(1.);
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
            smooth(&mut self.current.rush_gain, self.target.rush_gain);
            smooth(&mut self.current.airspeed, self.target.airspeed);
            smooth(&mut self.current.ambience, self.target.ambience);
            if self.current.silent() {
                if self.playing {
                    self.reset();
                    self.last = Frame::ZERO;
                    self.splice = 0.;
                }
                *frame = Frame::ZERO;
                continue;
            }
            self.playing = true;
            // Fade the complete room return too, including delayed reflections.
            smooth(&mut self.gate, f32::from(!self.target.silent()));
            for (now, target) in self
                .current
                .shaft_hz
                .iter_mut()
                .zip(self.target.shaft_hz)
                .chain(self.current.load.iter_mut().zip(self.target.load))
            {
                smooth(now, target);
            }
            let dry = self
                .rotors
                .sample(&self.current, &mut self.phase, &mut self.noise, dt);
            let contact = self.contact.sample(dt) * self.current.motor_gain;
            let dry = dry + Frame::new(contact, contact);
            let ambient = if self.current.ambience > 0. {
                self.voices.sample(dt) * self.current.ambience
            } else {
                Frame::ZERO
            };
            *frame = self.reflections.render(dry, ambient) * self.gate;
            if self.splice > 0. {
                *frame += self.last * self.splice;
                self.splice = (self.splice - dt / 0.002).max(0.);
            } else {
                self.last = *frame;
            }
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
    fn small_props_retain_pitch_and_dynamics_above_sixty_thousand_rpm() {
        for rate in [44_100, 48_000, 96_000] {
            let dt = 1. / rate as f32;
            let power = |rpm, radius| {
                let (mut updates, reader) = command_writer_and_reader();
                let mut synth = Synth::new(reader);
                let mix = Mix::new([rpm, 0., 0., 0.], 1., 0., false, [0.; 2]);
                updates.write(mix.with_prop_radius(radius));
                let mut block = [Frame::ZERO; 960];
                let frames = block.split_at_mut(rate / 100).0;
                let mut energy = 0.;
                let mut previous = 0.;
                let mut cycles = 0_u16;
                for i in 0..20 {
                    synth.render(frames, dt);
                    if i >= 10 {
                        for sample in frames.iter() {
                            energy += sample.left * sample.left;
                            cycles += u16::from(previous < 0. && sample.left >= 0.);
                            previous = sample.left;
                        }
                    }
                }
                assert!(
                    (f32::from(cycles) - rpm / 200.).abs() <= 1.,
                    "{rpm} rpm gave {cycles} cycles"
                );
                energy
            };
            let hover = power(32_000., 0.0155);
            let climb = power(72_000., 0.0155);
            assert!(hover > 0. && climb > 2. * hover);
            assert!(climb < power(32_000., 0.0635) * 0.4);
        }
    }

    #[test]
    fn respawn_interrupts_a_crash_even_if_the_mute_command_was_overwritten() {
        let (mut updates, reader) = command_writer_and_reader();
        let mut synth = Synth::new(reader);
        let mut block = [Frame::ZERO; 480];
        let quiet = Mix::new([0.; 4], 0.38, 0., false, [0.; 2]);
        let mut hall = SoundField::default();
        hall.room(1., 38., 0.);
        let crash = quiet.with_field(hall).with_contact(ContactSound {
            finish: Finish::Metal,
            strike: 1,
            normal_mps: 8.,
            friction: 0.8,
        });
        for _ in 0..10 {
            updates.write(crash);
            synth.render(&mut block, DT);
        }
        assert!(block.iter().any(|f| f.left.abs() > 0.001));
        let end = synth.last;
        updates.write(Mix::default());
        updates.write(quiet.with_generation(1));
        synth.render(&mut block, DT);
        let [first, ..] = block;
        assert_eq!(first, end);
        assert!(block.iter().skip(100).all(|s| *s == Frame::ZERO));
        for _ in 0..20 {
            synth.render(&mut block, DT);
            assert!(block.iter().all(|s| *s == Frame::ZERO));
        }
    }

    #[test]
    fn friction_releases_on_liftoff_and_pause_clears_the_recorded_layers() {
        for rate in [44100., 48000., 96000.] {
            let (mut updates, reader) = command_writer_and_reader();
            let mut synth = Synth::new(reader);
            let mut block = [Frame::ZERO; 512];
            let base = Mix::new([0.; 4], 0.38, 0., false, [0.; 2]);
            let skid = base.with_contact(ContactSound {
                finish: Finish::Wood,
                friction: 0.8,
                ..ContactSound::default()
            });
            for _ in 0..20 {
                updates.write(skid);
                synth.render(&mut block, 1. / rate);
            }
            assert!(block.iter().any(|f| f.left.abs() > 0.001));
            updates.write(base);
            for _ in 0..22 {
                synth.render(&mut block, 1. / rate);
            }
            assert!(block.iter().all(|s| s.left.abs() < 0.0002));
            updates.write(skid);
            synth.render(&mut block, 1. / rate);
            updates.write(Mix::default());
            for _ in 0..10 {
                synth.render(&mut block, 1. / rate);
            }
            assert!(block.iter().all(|s| *s == Frame::ZERO));
            updates.write(base);
            synth.render(&mut block, 1. / rate);
            assert!(block.iter().all(|s| *s == Frame::ZERO));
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
    fn fast_air_only_rises_above_the_threshold_and_respects_mute() {
        let air = |wind: f32, speed| {
            Mix::new([12_000.; 4], 0., wind, false, [0.; 2]).with_dynamics(speed, [f32::NAN; 4])
        };
        for speed in [f32::NAN, -5., 0., 32.] {
            assert!(air(1., speed).silent());
        }
        assert!(air(0., 80.).silent());
        assert!(air(1., 40.).rush_gain > 0.);
        assert!(air(1., 40.).rush_gain < air(1., 60.).rush_gain);
        assert_eq!(air(1., 40.).load, [0.; 4]);
    }

    #[test]
    fn pressure_is_stereo_and_smooth_at_device_sample_rates() {
        for rate in [44_100., 48_000., 96_000.] {
            for flow in [[1., 0.], [0., 1.]] {
                let (mut updates, reader) = command_writer_and_reader();
                let mut synth = Synth::new(reader);
                updates
                    .write(Mix::new([22_000.; 4], 0., 1., false, flow).with_dynamics(28., [1.; 4]));
                let mut out = [Frame::ZERO; 8192];
                synth.render(&mut out, 1. / rate);
                let mut energy = 0.;
                let mut width = 0.;
                let mut changes = 0.;
                let mut last = 0.;
                for frame in out {
                    energy += frame.left * frame.left;
                    width += (frame.left - frame.right).powi(2);
                    changes += (frame.left - last).powi(2);
                    last = frame.left;
                }
                // Compare the derivative with the pressure itself. A return
                // of the old broadband hiss fails even at a quieter gain.
                assert!(energy > 0.01 && (0.05..1.2).contains(&(width / energy)));
                assert!(changes / energy < 0.006 * (44_100.0_f32 / rate).powi(2));
            }
        }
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
