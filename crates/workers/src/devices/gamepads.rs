//! SDL owns these handles on the event thread. Button events retain taps
//! between frames, while polling supplies one complete set of held controls.
use super::Pad;
use sdl3::{
    GamepadSubsystem,
    event::Event,
    gamepad::{Axis, Button, Gamepad},
    joystick::JoystickId,
};
use std::{collections::VecDeque, time::Instant};

// Xbox GIP bits 2..15. Guide and nonstandard paddles have no flight binding.
const BUTTONS: [Button; 14] = [
    Button::Start,
    Button::Back,
    Button::South,
    Button::East,
    Button::West,
    Button::North,
    Button::DPadUp,
    Button::DPadDown,
    Button::DPadLeft,
    Button::DPadRight,
    Button::LeftShoulder,
    Button::RightShoulder,
    Button::LeftStick,
    Button::RightStick,
];

fn bits(mut down: impl FnMut(Button) -> bool) -> u16 {
    BUTTONS.into_iter().zip(2..).fold(0, |held, (button, bit)| {
        held | (u16::from(down(button)) << bit)
    })
}

fn axes([lx, ly, rx, ry]: [i16; 4]) -> [f32; 4] {
    let [x, y, roll, pitch] = [lx, ly, rx, ry].map(super::axis);
    [x, -y, roll, -pitch]
}

#[derive(Default)]
struct Slots {
    waiting: VecDeque<JoystickId>,
    active: Option<JoystickId>,
    held: Option<u16>,
    taps: u16,
    unplugged: bool,
}

impl Slots {
    fn add(&mut self, id: JoystickId) {
        if self.active != Some(id) && !self.waiting.contains(&id) {
            self.waiting.push_back(id);
        }
    }

    fn remove(&mut self, id: JoystickId) {
        if self.active == Some(id) {
            self.unplugged = true;
            self.active = None;
            self.held = None;
            self.taps = 0;
        } else {
            self.waiting.retain(|&other| other != id);
        }
    }

    fn press(&mut self, id: JoystickId, button: Button) {
        if self.active == Some(id) && self.held.is_some() {
            self.taps |= bits(|b| b == button);
        }
    }

    fn sample(&mut self, buttons: u16) {
        if let Some(previous) = self.held.replace(buttons) {
            self.taps |= buttons & !previous;
        }
    }
}

#[derive(Default)]
pub(super) struct Gamepads {
    subsystem: Option<GamepadSubsystem>,
    pad: Option<Gamepad>,
    slots: Slots,
}

impl Gamepads {
    pub(super) fn listen(&mut self, sdl: &sdl3::Sdl) {
        match sdl.gamepad() {
            Ok(subsystem) => {
                for id in subsystem.gamepads().unwrap_or_default() {
                    self.slots.add(id);
                }
                self.subsystem = Some(subsystem);
            }
            Err(error) => eprintln!("SDL gamepads unavailable: {error}"),
        }
    }

    pub(super) fn event(&mut self, event: &Event) {
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "Only hotplug events and taps between polls change the gamepad state"
        )]
        match *event {
            Event::GamepadAdded { which, .. } => self.slots.add(which),
            Event::GamepadRemoved { which, .. } => {
                self.slots.remove(which);
                if self.slots.active.is_none() {
                    self.pad = None;
                }
            }
            Event::GamepadButtonDown { which, button, .. } => self.slots.press(which, button),
            _ => {}
        }
    }

    pub(super) fn active(&self) -> bool {
        self.slots.held.is_some()
    }

    pub(super) fn presses(&mut self) -> u16 {
        std::mem::take(&mut self.slots.taps)
    }

    pub(super) fn suspend(&mut self) -> bool {
        let active = self.active();
        if active {
            self.rumble([0, 0]);
        }
        self.slots.held = None;
        self.slots.taps = 0;
        std::mem::take(&mut self.slots.unplugged) || active
    }

    pub(super) fn poll(&mut self) -> Option<Pad> {
        if let Some(id) = self.slots.active
            && self.pad.as_ref().is_none_or(|pad| !pad.connected())
        {
            self.slots.remove(id);
            self.pad = None;
        }
        // Expose an offline frame before selecting a waiting replacement.
        if std::mem::take(&mut self.slots.unplugged) {
            return None;
        }
        while self.pad.is_none() {
            let id = self.slots.waiting.pop_front()?;
            if let Ok(pad) = self.subsystem.as_ref()?.open(id) {
                self.pad = Some(pad);
                self.slots.active = Some(id);
            }
        }
        let pad = self.pad.as_ref()?;
        let axes =
            axes([Axis::LeftX, Axis::LeftY, Axis::RightX, Axis::RightY].map(|a| pad.axis(a)));
        let buttons = bits(|b| pad.button(b));
        self.slots.sample(buttons);
        Some(Pad {
            axes,
            buttons,
            sampled_at: Instant::now(),
        })
    }

    pub(super) fn rumble(&mut self, force: [u8; 2]) {
        if let Some(pad) = &mut self.pad {
            let [low, high] =
                force.map(|v| u16::try_from(u32::from(v) * 65535 / 100).unwrap_or(u16::MAX));
            let _ = pad.set_rumble(low, high, 80);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sdl_sticks_and_buttons_match_usb() {
        assert_eq!(
            axes([i16::MIN, i16::MIN, i16::MAX, i16::MAX]),
            [-1., 1., 1., -1.]
        );
        assert_eq!(bits(|_| true), 0xfffc);
        for (button, mask) in [
            (Button::Start, 4),
            (Button::Back, 8),
            (Button::South, 16),
            (Button::North, 128),
            (Button::DPadLeft, 1024),
            (Button::LeftShoulder, 4096),
            (Button::RightStick, 32768),
        ] {
            assert_eq!(bits(|b| b == button), mask);
        }
    }

    #[test]
    fn standby_taps_and_held_buttons_do_not_transfer() {
        let [a, b, c, d] = [41, 42, 43, 44].map(JoystickId::new);
        let mut pads = Gamepads::default();
        pads.slots.active = Some(a);
        for id in [a, b, b, c, d] {
            pads.slots.add(id);
        }
        pads.slots.press(a, Button::Start);
        pads.slots.sample(4);
        pads.slots.press(b, Button::North);
        assert_eq!(pads.presses(), 0);
        pads.slots.press(a, Button::LeftShoulder);
        pads.slots.sample(0);
        assert_eq!(pads.presses(), 4096);
        pads.slots.sample(16);
        pads.slots.remove(c);
        pads.slots.remove(a);
        assert!(pads.poll().is_none());
        assert_eq!(pads.presses(), 0);
        assert_eq!(pads.slots.waiting, [b, d]);
        pads.slots.active = Some(b);
        pads.slots.sample(4);
        assert_eq!(pads.presses(), 0);
        assert!(pads.suspend());
        assert!(!pads.suspend());
    }
}
