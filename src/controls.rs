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
const DPAD: u16 = UP | DOWN | LEFT | RIGHT;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Calibration {
    pub deadzone: f32,
    pub invert_pitch: bool,
    center: Option<[f32; 4]>,
}

impl Default for Calibration {
    fn default() -> Self {
        Self {
            deadzone: 0.07,
            invert_pitch: false,
            center: None,
        }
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
            let delta = axis.clamp(-1.0, 1.0) - zero.clamp(-0.2, 0.2);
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

const BUTTON_KEYS: [(Keycode, u16); 11] = [
    (Keycode::Escape, MENU),
    (Keycode::V, VIEW),
    (Keycode::Return, A),
    (Keycode::Space, A),
    (Keycode::Backspace, B),
    (Keycode::X, X),
    (Keycode::Y, Y),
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
        if let Some((_, bit)) = BUTTON_KEYS.iter().find(|(k, _)| *k == code) {
            if down {
                self.taps |= bit & !self.keys;
                self.keys |= bit;
            } else {
                self.keys &= !bit;
            }
        }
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

        if menu && pad.is_some() {
            let previous = self.navigation;
            self.navigation = stick_direction(sticks, previous);
            if (held | pressed) & DPAD == 0
                && let Some(direction) = self.navigation
            {
                held |= direction;
                if previous != self.navigation {
                    pressed |= direction;
                }
            }
        } else if self.navigation.is_some_and(|d| d != 0)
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

    fn pad(axes: [f32; 4]) -> Option<Pad> {
        Some(Pad {
            axes,
            buttons: 0,
            sampled_at: Instant::now(),
        })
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
