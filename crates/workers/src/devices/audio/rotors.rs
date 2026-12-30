//! Pressure changes follow the rate at which eddies reach the aircraft.
//! Interpolate between pressure knots in seconds, independent of sample rate.
//! No unfiltered random samples are mixed into either channel.
use super::Mix;
use kira::Frame;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// The oscillator already wraps to one turn. Fold it onto [-π/2, π/2]
// and evaluate cos(x) and sin(x)/x at the same x². Each polynomial
// interpolates its function at five Chebyshev nodes on [0, (π/2)²].
fn shaft_sin_cos(phase: f32) -> (f32, f32) {
    let half = PI - phase;
    let x = half.abs() - FRAC_PI_2;
    let t = x * x;
    let cos = 2.315_241_7e-5_f32
        .mul_add(t, -0.001_385_362_9)
        .mul_add(t, 0.041_663_572)
        .mul_add(t, -0.499_999_05)
        .mul_add(t, 0.999_999_94);
    let sinc = 2.605_107_7e-6_f32
        .mul_add(t, -0.000_198_090_17)
        .mul_add(t, 0.008_333_05)
        .mul_add(t, -0.166_666_58)
        .mul_add(t, 1.);
    (cos.copysign(half), x * sinc)
}

#[derive(Default)]
struct Drift {
    at: f32,
    start: f32,
    end: f32,
}

impl Drift {
    fn sample(&mut self, step: f32, seed: &mut u32) -> f32 {
        self.at += step.min(1.);
        if self.at >= 1. {
            self.at -= 1.;
            self.start = self.end;
            *seed ^= *seed << 13;
            *seed ^= *seed >> 17;
            *seed ^= *seed << 5;
            self.end = f32::from_bits(0x3f80_0000 | (*seed >> 9)) * 2. - 3.;
        }
        let t = self.at * self.at * (3. - 2. * self.at);
        self.start + t * (self.end - self.start)
    }
}

#[derive(Default)]
struct Pressure {
    front: Drift,
    side: Drift,
    low: f32,
    low_side: f32,
}

impl Pressure {
    fn sample(&mut self, rate: f32, dt: f32, seed: &mut u32) -> Frame {
        // Most pressure is common to both ears. The shorter eddies at the
        // sides are less correlated. Remove slow drift before applying gain.
        let delta = rate * dt;
        let front = self.front.sample(delta, seed);
        let side = self.side.sample(delta * 1.31, seed);
        let cut = (TAU * 0.19 * delta).min(1.);
        self.low += cut * (front - self.low);
        self.low_side += cut * (side - self.low_side);
        let mid = front - self.low;
        let width = 0.37 * (side - self.low_side);
        Frame::new(mid + width, mid - width)
    }
}

#[derive(Default)]
struct Blade {
    flutter: Drift,
    passage: Drift,
}

#[derive(Default)]
pub(super) struct Rotors {
    blades: [Blade; 4],
    envelope: Drift,
    wake: Pressure,
    slip: Pressure,
}

impl Rotors {
    pub(super) fn sample(
        &mut self,
        mix: &Mix,
        phases: &mut [f32; 4],
        seed: &mut u32,
        dt: f32,
    ) -> Frame {
        // Keep the pressure generators in blade order for the shared seed.
        // The four independent tones below can then run in SIMD lanes.
        let mut sources = [[0.; 5]; 4];
        for ((((phase, hz), load), drift), source) in phases
            .iter_mut()
            .zip(mix.shaft_hz)
            .zip(mix.load)
            .zip(&mut self.blades)
            .zip(&mut sources)
        {
            // The fastest shaft turns at 2 kHz. Output starts at 8 kHz.
            *phase += TAU * hz * dt;
            if *phase >= TAU {
                *phase -= TAU;
            }
            let flutter = drift.flutter.sample(dt * (22. + 0.26 * hz), seed);
            // Each blade meets slightly different inflow. Interpolate one
            // pressure value per passage to broaden the blade tone in
            // proportion to RPM. The shaft phase remains continuous.
            let pressure = drift.passage.sample(dt * 3. * hz, seed);
            *source = [*phase, hz, load, flutter, pressure];
        }
        let [a, b, c, d] = sources.map(|[phase, hz, load, flutter, pressure]| {
            // Load colours each blade passage without retuning its shaft.
            // Generate the overtones by recurrence from a single sin/cos pair.
            let (s, c) = shaft_sin_cos(phase);
            let blade = s * (3. - 4. * s * s);
            let blade_cos = c * (4. * c * c - 3.);
            let harmonic = 2. * blade * blade_cos;
            let edge = blade * (3. - 4. * blade * blade);
            let passage = 0.49 * blade
                + harmonic * (0.088 + 0.052 * load)
                + edge * (0.022 + 0.025 * load) * (1. - 20. * hz * dt).max(0.);
            let tone = 0.295 * s
                + passage * (1. + 0.068 * c + 0.114 * flutter)
                + 0.057 * blade_cos * flutter
                + pressure * (0.12 + load * 0.070) * (blade_cos + 0.41 * harmonic + 0.25 * c);
            let amplitude = (hz * mix.tip_scale / 540.).min(1.).sqrt() * (0.94 + 0.16 * load);
            amplitude * tone
        });
        // Sum the panned rotors in the original order.
        let left = a + 0.36 * b + 0.85 * c + 0.40 * d;
        let right = 0.36 * a + b + 0.40 * c + 0.85 * d;
        let dry = Frame::new(left, right) * mix.motor_gain;
        if mix.wash_gain + mix.brake_gain + mix.rush_gain == 0. {
            return dry;
        }
        let speed = mix.shaft_hz.into_iter().sum::<f32>() * 0.25;
        let burst = self.envelope.sample(dt * (9. + 0.014 * speed), seed);
        // Recirculating wash buffets in the low register. Airbraking adds a
        // shorter, faster pressure front whose rate follows relative airspeed.
        let wake = self.wake.sample(124. + speed * 0.43, dt, seed);
        let slip = self.slip.sample(453. + 13. * mix.airspeed, dt, seed);
        let body = mix.wash_gain + 0.57 * mix.brake_gain + mix.rush_gain;
        let edge = 0.15 * mix.wash_gain + mix.brake_gain + 0.48 * mix.rush_gain;
        dry + (wake * body + slip * edge) * (0.74 + 0.26 * burst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_wrap_covers_the_fastest_shafts_at_the_lowest_device_rate() {
        let mix = Mix::new([120_000., 125_000., 51_765., 0.], 1., 0., false, [0.; 2]);
        let mut rotors = Rotors::default();
        let mut phases = [TAU.next_down(), 1.7, 4.1, 5.2];
        let mut expected = phases;
        let mut seed = 41;
        let dt = 1. / 8_000.;
        for _ in 0..4096 {
            for (p, hz) in expected.iter_mut().zip(mix.shaft_hz) {
                *p = (*p + TAU * hz * dt) % TAU;
            }
            rotors.sample(&mix, &mut phases, &mut seed, dt);
            assert_eq!(phases, expected);
        }
    }

    #[test]
    fn shaft_and_blade_tones_track_the_whole_turn() {
        for i in 0..=u16::MAX {
            let phase = TAU * (f32::from(i) / f32::from(u16::MAX));
            let (s, c) = shaft_sin_cos(phase);
            let (sin, cos) = phase.sin_cos();
            assert!((s - sin).abs().max((c - cos).abs()) < 4e-7);
            let blade = s * (3. - 4. * s * s);
            let blade_cos = c * (4. * c * c - 3.);
            let angle = f64::from(phase);
            for (multiple, tone) in [
                (3., blade),
                (6., 2. * blade * blade_cos),
                (9., blade * (3. - 4. * blade * blade)),
            ] {
                assert!((f64::from(tone) - (multiple * angle).sin()).abs() < 0.00002);
            }
        }
    }

    #[test]
    fn load_changes_the_overtone_balance_at_fixed_rpm() {
        let response = |load| {
            let mix = Mix::new([12_000., 0., 0., 0.], 1., 0., false, [0.; 2])
                .with_dynamics(0., [load, 0., 0., 0.]);
            let mut rotors = Rotors::default();
            let mut phases = [0.; 4];
            let mut seed = 37;
            let mut bins = [[0_f32; 2]; 3];
            for i in 0..9600_u16 {
                let x = rotors
                    .sample(&mix, &mut phases, &mut seed, 1. / 48_000.)
                    .left;
                // 600 Hz is three passages per turn. Its first overtone
                // should strengthen even after removing the gain increase.
                for (pair, hz) in bins.iter_mut().zip([600., 1200., 605.]) {
                    let (s, c) = (TAU * hz * f32::from(i) / 48_000.).sin_cos();
                    pair[0] += s * x;
                    pair[1] += c * x;
                }
            }
            let [blade, harmonic, adjacent] = bins.map(|[s, c]| s.hypot(c));
            assert!(blade > 10. * adjacent);
            harmonic / blade
        };
        assert!(response(1.) > 1.25 * response(0.));
    }
}
