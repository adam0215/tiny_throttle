//! Map USB, SDL and keyboard input to the same Mode 2 axes.
//! Expo, rate curves and hover shaping live in frottle-flight.

use frottle_flight::Input;
use frottle_workers::Pad;
use sdl3::keyboard::Keycode;
use serde::{Deserialize, Serialize};

pub(crate) const MENU: u16 = 1 << 2;
pub(crate) const VIEW: u16 = 1 << 3;
pub(crate) const A: u16 = 1 << 4;
pub(crate) const B: u16 = 1 << 5;
pub(crate) const X: u16 = 1 << 6;
pub(crate) const Y: u16 = 1 << 7;
pub(crate) const UP: u16 = 1 << 8;
pub(crate) const DOWN: u16 = 1 << 9;
pub(crate) const LEFT: u16 = 1 << 10;
pub(crate) const RIGHT: u16 = 1 << 11;
pub(crate) const REWIND: u16 = 1 << 12; // Xbox LB
const DPAD: u16 = UP | DOWN | LEFT | RIGHT;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Calibration {
    pub deadzone: f32,
    #[serde(rename = "precision", skip_serializing)]
    pub legacy_precision: Option<f32>,
    pub invert_pitch: bool,
    center: Option<[f32; 4]>,
}

impl Default for Calibration {
    fn default() -> Self {
        Self {
            deadzone: 0.07,
            legacy_precision: None,
            invert_pitch: false,
            center: None,
        }
    }
}

// Spend more of the thumbstick's short travel on small corrections.
// The cubic is tangent to the unshaped input at both edges. It adds
// neither smoothing delay nor a second dead zone.
pub(crate) fn shape_xbox(input: &mut Input, hover: f32, precision: f32) {
    let fine = |x: f32, window: f32| {
        let t = (1. - x.abs() / window).max(0.);
        x * (1. - precision * t * t)
    };
    input.axes = input.axes.map(|x| fine(x, 1.));
    let delta = input.throttle - hover;
    if delta.abs() < 0.18 {
        input.throttle = hover + fine(delta, 0.18);
    }
}

impl Calibration {
    pub(crate) fn center(&mut self, raw: [f32; 4]) -> bool {
        if raw.iter().all(|v| v.abs() <= 0.20) {
            self.center = Some(raw);
            true
        } else {
            false
        }
    }

    fn apply(&self, raw: [f32; 4], initial: [f32; 4]) -> [f32; 4] {
        let center = self.center.unwrap_or(initial);
        let zone = self.deadzone.clamp(0.0, 0.4);
        let mut axes = raw;
        for (axis, zero) in axes.iter_mut().zip(center) {
            if !axis.is_finite() || !zero.is_finite() {
                *axis = 0.0;
                continue;
            }
            let zero = zero.clamp(-0.2, 0.2);
            let delta = axis.clamp(-1.0, 1.0) - zero;
            // Keep both endpoints reachable after a center correction. A per-axis
            // deadzone lets pilots yaw without lifting the throttle.
            let fraction = (delta.abs() - zone) / (1.0 - delta.signum() * zero - zone);
            *axis = if fraction.is_finite() {
                delta.signum() * fraction.clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
        axes
    }
}

#[derive(Default)]
pub(crate) struct Controls {
    pub orbit: bool,
    button_keys: [bool; BUTTON_KEYS.len()],
    keys: u16,
    taps: u16,
    flight_keys: u16,
    throttle: f32,
    initial: Option<[f32; 4]>,
    navigation: Option<u16>,
    repeat: u16,
    until_repeat: f32,
}

#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Buttons {
    pub held: u16,
    pub pressed: u16,
    pub sticks: [f32; 4],
    pub input: Input,
    pub measured_throttle: f32,
}

impl Buttons {
    pub(crate) fn idle(self) -> bool {
        self.measured_throttle <= 0.02 && self.input.throttle <= 0.02
    }
}

const FLIGHT_KEYS: [Keycode; 10] = [
    Keycode::W,
    Keycode::S,
    Keycode::A,
    Keycode::D,
    Keycode::I,
    Keycode::K,
    Keycode::J,
    Keycode::L,
    Keycode::LShift,
    Keycode::RShift,
];

const BUTTON_KEYS: [(Keycode, u16); 12] = [
    (Keycode::Escape, MENU),
    (Keycode::V, VIEW),
    (Keycode::Return, A),
    (Keycode::Space, A),
    (Keycode::Backspace, B),
    (Keycode::X, X),
    (Keycode::Y, Y),
    (Keycode::R, REWIND),
    (Keycode::Up, UP),
    (Keycode::Down, DOWN),
    (Keycode::Left, LEFT),
    (Keycode::Right, RIGHT),
];

impl Controls {
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn key(&mut self, code: Keycode, down: bool) {
        if let Some(i) = FLIGHT_KEYS.iter().position(|k| *k == code) {
            if down {
                self.flight_keys |= 1 << i;
            } else {
                self.flight_keys &= !(1 << i);
            }
        }
        // A logical button can have more than one physical binding.
        let mut held = 0;
        for (key, (binding, bit)) in self.button_keys.iter_mut().zip(BUTTON_KEYS) {
            if code == binding {
                *key = down;
            }
            if *key {
                held |= bit;
            }
        }
        self.taps |= held & !self.keys;
        self.keys = held;
    }

    pub(crate) fn sample(
        &mut self,
        pad: Option<Pad>,
        presses: u16,
        calibration: &Calibration,
        dt: f32,
        menu: bool,
    ) -> Buttons {
        let dt = dt.clamp(0.0, 0.1);
        let mut held = self.keys;
        let mut pressed = std::mem::take(&mut self.taps);
        let mut sticks = if let Some(pad) = pad {
            self.throttle = 0.0;
            held |= pad.buttons;
            pressed |= presses;
            // Learn only once per connection, never track slow intentional motion.
            let initial = self.initial.get_or_insert_with(|| {
                if pad.axes.iter().all(|v| v.abs() <= 0.13) {
                    pad.axes
                } else {
                    [0.0; 4]
                }
            });
            calibration.apply(pad.axes, *initial)
        } else {
            self.initial = None;
            self.keyboard(dt)
        };

        // Arming needs the pilot's actual throttle even when we suppress a menu gesture.
        let [_, measured_throttle, ..] = sticks;
        if menu && pad.is_some() {
            let previous = self.navigation;
            let [lx, ly, ..] = sticks;
            let navigation = if self.orbit { [lx, ly, 0., 0.] } else { sticks };
            self.navigation = stick_direction(navigation, previous);
            if (held | pressed) & DPAD == 0
                && let Some(direction) = self.navigation
            {
                held |= direction;
                if previous != self.navigation {
                    pressed |= direction;
                }
            }
        } else if self.navigation.is_some()
            && pad.is_some()
            && sticks.iter().any(|v| v.abs() > RELEASE)
        {
            // A held menu gesture must never turn into throttle or roll on resume.
            sticks = [0.; 4];
        } else {
            self.navigation = None;
        }

        let direction = held & DPAD;
        if direction != self.repeat || pressed & DPAD != 0 {
            self.repeat = direction;
            self.until_repeat = 0.36;
        } else if direction != 0 {
            self.until_repeat -= dt;
            if self.until_repeat <= 0.0 {
                pressed |= direction;
                self.until_repeat += 0.085;
            }
        }

        let [lx, ly, rx, ry] = sticks;
        let input = Input {
            throttle: ly.max(0.0),
            axes: [rx, if calibration.invert_pitch { -ry } else { ry }, -lx],
        };
        Buttons {
            held,
            pressed,
            sticks,
            input,
            measured_throttle,
        }
    }

    fn keyboard(&mut self, dt: f32) -> [f32; 4] {
        let [w, s, a, d, i, k, j, l, shift, right_shift] =
            std::array::from_fn(|bit| f32::from(self.flight_keys & (1 << bit) != 0));
        self.throttle = if shift + right_shift > 0.0 {
            0.0
        } else {
            (self.throttle + (w - s) * dt * 0.65).clamp(0.0, 1.0)
        };
        [
            (d - a) * 0.56,
            self.throttle,
            (l - j) * 0.56,
            (i - k) * 0.56,
        ]
    }
}

const RELEASE: f32 = 0.28;

// None waits for neutral after a pause. Some(0) is armed. Once pressed,
// latch the dominant axis until release so diagonals cannot skip rows.
fn stick_direction([lx, ly, rx, ry]: [f32; 4], previous: Option<u16>) -> Option<u16> {
    let stronger = |a: f32, b: f32| if a.abs() >= b.abs() { a } else { b };
    let x = stronger(lx, rx);
    let y = stronger(ly, ry);
    let deflection = x.abs().max(y.abs());
    if deflection <= RELEASE {
        return Some(0);
    }
    if previous != Some(0) || deflection < 0.58 {
        return previous;
    }
    Some(if x.abs() > y.abs() {
        if x > 0. { RIGHT } else { LEFT }
    } else if y > 0. {
        UP
    } else {
        DOWN
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn releasing_one_confirm_key_keeps_the_other_held() {
        let mut controls = Controls::default();
        let sample = |c: &mut Controls| c.sample(None, 0, &Calibration::default(), 0., false);
        for (first, second) in [
            (Keycode::Return, Keycode::Space),
            (Keycode::Space, Keycode::Return),
        ] {
            controls.key(first, true);
            assert_eq!(sample(&mut controls).pressed, A);
            controls.key(second, true);
            controls.key(first, false);
            let buttons = sample(&mut controls);
            assert_eq!((buttons.pressed, buttons.held), (0, A));
            controls.key(second, false);
            assert_eq!(sample(&mut controls).held, 0);
        }
    }

    fn pad(axes: [f32; 4]) -> Option<Pad> {
        Some(Pad {
            axes,
            buttons: 0,
            sampled_at: Instant::now(),
        })
    }

    #[test]
    fn invalid_axes_are_neutral_and_center_correction_keeps_both_endpoints() {
        let cal = Calibration::default();
        let axes = cal.apply([f32::INFINITY, f32::NAN, 1., -1.], [0., 0., -0.75, 0.75]);
        assert_eq!(axes, [0., 0., 1., -1.]);
        assert_eq!(cal.apply([1.; 4], [f32::INFINITY; 4]), [0.; 4]);
    }

    #[test]
    fn indoor_sticks_give_room_for_a_correction_either_side_of_hover() {
        use crate::menu::Settings;
        use frottle_flight::Drone;

        let mut settings = Settings::default();
        settings.choose(Drone::Whoop);
        let cal = settings.calibration;
        let tune = settings.tune();
        let mut controls = Controls::default();
        controls.sample(pad([0.; 4]), 0, &cal, 0., false);
        let mut lift = |y| {
            let mut input = controls
                .sample(pad([0., y, 0.25, 0.]), 0, &cal, 0., false)
                .input;
            shape_xbox(&mut input, tune.throttle_mid, settings.profile().precision);
            (
                tune.collective(input.throttle) / tune.collective(tune.throttle_mid),
                tune.target_dps(input.axes)[0],
            )
        };
        let (low, roll) = lift(0.39);
        let (mid, _) = lift(0.48);
        let (high, _) = lift(0.57);
        let (full, _) = lift(1.);
        eprintln!(
            "static lift / weight at 39, 48, 57, 100%: {low:.3} {mid:.3} {high:.3} {full:.3}, roll at 25%: {roll:.2} deg/s"
        );
        assert!((0.88..1.).contains(&low));
        assert!((mid - 1.).abs() < 0.005);
        assert!(high > 1. && high < 1.12);
        assert!(full > 6. && lift(0.).0 == 0.);
        assert!((5.0..14.).contains(&roll));
    }

    #[test]
    fn a_quarter_stick_tap_leaves_room_to_level_in_the_kitchen() {
        use crate::{
            menu::Settings,
            world::{Place, TestSite},
        };
        use frottle_flight::{Drone, Quad};
        let room = TestSite::for_place(Place::Koket);
        let run = |drone| {
            let mut s = Settings::default();
            s.choose(drone);
            let tune = s.tune();
            let mut controls = Controls::default();
            controls.sample(pad([0.; 4]), 0, &s.calibration, 0., false);
            let zone = s.calibration.deadzone;
            let hover = zone + (1. - zone) * tune.throttle_mid;
            let start = [-2.84, -1.98, 1.65];
            let mut quad = Quad::launch(drone, start, 0.);
            // Hold the same raw Xbox pitch for half a second, then centre
            // for a full second. Acro holds attitude after the input ends.
            for (ticks, pitch) in [(250, 0.25), (500, 0.)] {
                let mut input = controls
                    .sample(pad([0., hover, 0., pitch]), 0, &s.calibration, 0., false)
                    .input;
                shape_xbox(&mut input, tune.throttle_mid, s.profile().precision);
                for _ in 0..ticks {
                    quad.step_in(input, &tune, room.course());
                }
                assert!(!quad.crashed());
            }
            let travel = quad.position_m()[0] - start[0];
            let speed = quad.velocity_mps()[0] * 3.6;
            eprintln!(
                "{drone:?} after 0.5 s at 25% and 1 s centred: {travel:.3} m, {speed:.2} km/h"
            );
            (travel, speed)
        };
        let (scout, speed) = run(Drone::Scout);
        let (sport, fast) = run(Drone::Whoop);
        // A 2.6° tilt produces roughly 0.45 m/s² before drag. Check the
        // actual lateral response, including the thrust and gyro transients.
        assert!((0.15..0.45).contains(&scout) && (0.7..2.).contains(&speed));
        assert!(scout < 0.7 * sport && speed < 0.7 * fast);
    }

    #[test]
    fn a_small_xbox_lift_and_correction_stay_clear_of_the_kitchen_ceiling() {
        use crate::{
            menu::Settings,
            world::{Place, TestSite},
        };
        use frottle_flight::{Drone, Quad};
        let room = TestSite::for_place(Place::Koket);
        for (drone, lift, brake, hover) in [
            (Drone::Whoop, 0.57, 0.36, 0.48),
            (Drone::Scout, 0.58, 0.38, 0.49),
        ] {
            let mut settings = Settings::default();
            settings.choose(drone);
            let tune = settings.tune();
            let mut controls = Controls::default();
            let mut sample = |travel| {
                let mut input = controls
                    .sample(
                        pad([0., travel, 0., 0.]),
                        0,
                        &settings.calibration,
                        0.,
                        false,
                    )
                    .input;
                shape_xbox(&mut input, tune.throttle_mid, settings.profile().precision);
                input
            };
            let idle = sample(0.);
            for pad in 0..3 {
                let start = Place::Koket.launch(pad);
                let mut quad = Quad::launch(drone, start, 0.);
                // A named launch begins 12 cm above its surface. Let the
                // aircraft settle on its actual skids before measuring lift.
                for _ in 0..300 {
                    quad.step_in(idle, &tune, room.course());
                }
                let rest = quad.position_m()[2];
                for (ticks, travel) in [(300, lift), (300, brake), (400, hover)] {
                    let input = sample(travel);
                    for _ in 0..ticks {
                        quad.step_in(input, &tune, room.course());
                    }
                    let rise = quad.position_m()[2] - rest;
                    let climb = quad.velocity_mps()[2];
                    eprintln!(
                        "{drone:?} pad {pad} travel={travel:.2} rise={rise:.3} m climb={climb:.3} m/s"
                    );
                    assert!(!quad.crashed() && (0.08..0.8).contains(&rise));
                    if travel == hover {
                        assert!(climb.abs() < 0.12);
                    }
                }
            }
        }
    }

    #[test]
    fn xbox_precision_preserves_cut_hover_and_full_sticks_without_steps() {
        for amount in [0., 0.35, 0.8] {
            for mid in [0.20, 0.30, 0.50] {
                let shape = |v: f32| {
                    let mut input = Input {
                        throttle: v,
                        axes: [v, -v, 0.],
                    };
                    shape_xbox(&mut input, mid, amount);
                    input
                };
                assert_eq!(shape(0.).throttle, 0.);
                assert_eq!(shape(mid).throttle, mid);
                assert_eq!(shape(1.).throttle, 1.);
                assert_eq!(shape(1.).axes, [1., -1., 0.]);
                let mut prev = shape(0.);
                for i in 1_u16..=1000 {
                    let x = f32::from(i) / 1000.;
                    let next = shape(x);
                    let [roll, pitch, yaw] = next.axes;
                    assert!(next.throttle > prev.throttle && roll > prev.axes[0]);
                    assert_eq!([pitch, yaw], [-roll, 0.]);
                    if amount == 0. {
                        assert!((next.throttle - x).abs() < 1e-6);
                        assert_eq!(roll, x);
                    }
                    prev = next;
                }
                let near = shape(mid + 0.001).throttle;
                assert!(((near - mid) * 1000. - (1. - amount)).abs() < 0.01);
            }
        }
    }

    #[test]
    fn neutral_drift_and_full_travel_survive_calibration() {
        let mut c = Controls::default();
        let mut cal = Calibration::default();
        let neutral = [-0.07, 0.04, 0.08, -0.035];
        let first = c.sample(pad(neutral), 0, &cal, 0.01, false);
        assert_eq!(first.sticks, [0.0; 4]);
        let yaw = c.sample(pad([1.0, 0.06, 0.08, -0.035]), 0, &cal, 0.01, false);
        assert_eq!(yaw.input.throttle, 0.0);
        assert_eq!(yaw.input.axes, [0.0, 0.0, -1.0]);

        assert!(cal.center(neutral));
        assert!(!cal.center([1.0; 4]));
        assert!(!cal.center([f32::NAN; 4]));
        let full = c.sample(pad([-1.0, 1.0, 1.0, 1.0]), 0, &cal, 0.01, false);
        assert_eq!(full.input.throttle, 1.0);
        assert_eq!(full.input.axes, [1.0; 3]);
        cal.invert_pitch = true;
        let low = c.sample(pad([0.0, -1.0, -1.0, 1.0]), 0, &cal, 0.01, false);
        let [roll, pitch, _] = low.input.axes;
        assert_eq!([low.input.throttle, roll, pitch], [0.0, -1.0, -1.0]);
    }

    #[test]
    fn never_treat_a_raised_throttle_as_neutral_on_connection() {
        let value = Controls::default().sample(
            pad([0.0, 0.45, 0.0, 0.0]),
            0,
            &Calibration::default(),
            0.01,
            false,
        );
        assert!(value.input.throttle > 0.40);
    }

    #[test]
    fn keyboard_throttle_holds_until_cut_and_reset_releases_held_keys() {
        let mut c = Controls::default();
        let cal = Calibration::default();
        c.key(Keycode::W, true);
        let raised = c.sample(None, 0, &cal, 0.08, false).input.throttle;
        assert!(raised > 0.0);
        c.key(Keycode::W, false);
        assert_eq!(c.sample(None, 0, &cal, 0.08, false).input.throttle, raised);
        c.key(Keycode::LShift, true);
        assert_eq!(c.sample(None, 0, &cal, 0.08, false).input.throttle, 0.0);
        c.key(Keycode::I, true);
        c.key(Keycode::Escape, true);
        c.reset();
        let idle = c.sample(None, 0, &cal, 0.08, false);
        assert_eq!(idle.held | idle.pressed, 0);
        assert_eq!(idle.sticks, [0.0; 4]);
    }

    #[test]
    fn rewind_is_held_with_r_or_the_left_bumper() {
        let calibration = Calibration::default();
        let mut controls = Controls::default();
        let lb = 0x1000;
        controls.key(Keycode::R, true);
        let held = controls.sample(None, 0, &calibration, 0.016, false);
        assert_eq!((held.pressed, held.held), (lb, lb));
        controls.key(Keycode::R, false);
        let pad = pad([0.; 4]).map(|mut p| {
            p.buttons = lb;
            p
        });
        let held = controls.sample(pad, lb, &calibration, 0.016, false);
        assert_eq!((held.pressed, held.held), (lb, lb));
        let held = controls.sample(pad, 0, &calibration, 0.016, false);
        assert_eq!((held.pressed, held.held), (0, lb));
        assert_eq!(controls.sample(None, 0, &calibration, 0.016, false).held, 0);
    }

    #[test]
    fn short_taps_survive_and_only_dpad_repeats() {
        let mut c = Controls::default();
        let cal = Calibration::default();
        c.key(Keycode::Escape, true);
        c.key(Keycode::Escape, false);
        c.key(Keycode::X, true);
        c.key(Keycode::Left, true);
        let first = c.sample(None, 0, &cal, 0.01, false);
        assert_eq!(first.held, X | LEFT);
        assert_eq!(first.pressed, MENU | X | LEFT);
        for _ in 0..3 {
            assert_eq!(c.sample(None, 0, &cal, 0.1, false).pressed, 0);
        }
        assert_eq!(c.sample(None, 0, &cal, 0.1, false).pressed, LEFT);
    }

    #[test]
    fn orbit_and_parameters_use_independent_sticks_and_resume_at_neutral() {
        let mut controls = Controls {
            orbit: true,
            ..Default::default()
        };
        let cal = Calibration::default();
        controls.sample(pad([0.; 4]), 0, &cal, 0.01, true);
        let look = pad([0., 0., 1., 0.]);
        let camera = controls.sample(look, 0, &cal, 0.01, true);
        assert_eq!(camera.pressed, 0);
        assert_eq!(camera.sticks[2], 1.);
        assert_eq!(
            controls
                .sample(pad([1., 0., -1., 0.]), 0, &cal, 0.01, true)
                .pressed,
            RIGHT
        );
        controls.sample(look, 0, &cal, 0.01, true);
        controls.orbit = false;
        assert_eq!(
            controls.sample(look, 0, &cal, 0.01, false).input.axes,
            [0.; 3]
        );
    }

    #[test]
    fn sticks_require_neutral_then_navigate_and_repeat_only_in_menus() {
        let mut controls = Controls::default();
        let mut sample =
            |axes, menu| controls.sample(pad(axes), 0, &Calibration::default(), 0.1, menu);
        let up = [0., 0.9, 0., 0.];
        assert_eq!(sample(up, true).pressed, 0);
        sample([0.; 4], true);
        assert_eq!(sample(up, true).pressed, UP);
        for _ in 0..3 {
            assert_eq!(sample([0.3, 0.46, 0., 0.], true).pressed, 0);
        }
        assert_eq!(sample(up, true).pressed, UP);
        sample([0.; 4], true);
        let right = [0., 0., 1., 0.3];
        assert_eq!(sample(right, true).pressed, RIGHT);
        let resumed = sample(right, false);
        assert_eq!(resumed.input.axes, [0.; 3]);
        assert_eq!(resumed.pressed, 0);
        sample([0.; 4], false);
        let flying = sample(right, false);
        assert_eq!(flying.pressed, 0);
        assert_eq!(flying.input.axes[0], 1.);
    }
}
