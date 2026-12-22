use crate::{
    panel::{Control, HEIGHT, Panel, WIDTH},
    preview::{Angle, Preview},
};
use sdl3::{
    event::{Event, WindowEvent},
    keyboard::Keycode,
    mouse::MouseButton,
};

enum Drag {
    Orbit,
    Slider(Control),
}

#[derive(Default)]
pub(crate) struct Input {
    pub panel: Panel,
    drag: Option<Drag>,
}

impl Input {
    pub(crate) fn event(&mut self, event: Event, (w, h): (u32, u32)) -> bool {
        let left = w as f32 - WIDTH;
        let top = (h as f32 - HEIGHT) * 0.5;
        let p = &mut self.panel.preview;
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "Only Studio's pointer and keyboard events matter"
        )]
        match event {
            Event::Quit { .. }
            | Event::Window {
                win_event: WindowEvent::CloseRequested,
                ..
            }
            | Event::KeyDown {
                keycode: Some(Keycode::Escape),
                ..
            } => return false,
            Event::Window {
                win_event: WindowEvent::FocusLost,
                ..
            } => {
                self.drag = None;
                self.panel.hover = None;
            }
            Event::Window {
                win_event: WindowEvent::MouseLeave,
                ..
            } => self.panel.hover = None,
            Event::MouseButtonDown {
                mouse_btn: MouseButton::Left,
                x,
                y,
                clicks,
                ..
            } => {
                if x < left {
                    if clicks == 2 {
                        p.camera = Angle::ThreeQuarter.into();
                    } else {
                        self.drag = Some(Drag::Orbit);
                    }
                } else if let Some(control) = Control::hit(x - left, y - top) {
                    control.apply(p, x - left);
                    if matches!(control, Control::Speed | Control::Diameter) {
                        self.drag = Some(Drag::Slider(control));
                    }
                }
            }
            Event::MouseButtonUp {
                mouse_btn: MouseButton::Left,
                ..
            } => self.drag = None,
            Event::MouseMotion {
                x, y, xrel, yrel, ..
            } => {
                self.panel.hover = Control::hit(x - left, y - top);
                match self.drag {
                    Some(Drag::Orbit) => p.camera.orbit(xrel, yrel),
                    Some(Drag::Slider(control)) => control.apply(p, x - left),
                    None => (),
                }
            }
            Event::MouseWheel { y, mouse_x, .. } if mouse_x < left => {
                p.camera.zoom((y * 0.095).exp())
            }
            Event::PinchUpdate { scale, .. } => p.camera.zoom(scale),
            Event::KeyDown {
                keycode: Some(k),
                repeat: false,
                ..
            } => match k {
                Keycode::R | Keycode::_1 => p.camera = Angle::ThreeQuarter.into(),
                Keycode::_2 => p.camera = Angle::Front.into(),
                Keycode::_3 => p.camera = Angle::Side.into(),
                Keycode::_4 => p.camera = Angle::Top.into(),
                Keycode::B => p.blueprint = !p.blueprint,
                Keycode::Backspace => *p = Preview::default(),
                _ => (),
            },
            _ => (),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdl3::mouse::MouseState;

    fn down(x: f32, y: f32) -> Event {
        Event::MouseButtonDown {
            timestamp: 0,
            window_id: 1,
            which: 0,
            mouse_btn: MouseButton::Left,
            clicks: 1,
            x,
            y,
        }
    }

    fn motion(x: f32) -> Event {
        Event::MouseMotion {
            timestamp: 0,
            window_id: 1,
            which: 0,
            mousestate: MouseState::from_sdl_state(1),
            x,
            y: 450.,
            xrel: -30.,
            yrel: 20.,
        }
    }

    #[test]
    fn pinch_zoom_and_double_click_change_only_the_camera() {
        let mut input = Input::default();
        let size = (1180, 720);
        input.event(down(1020., 360.), size);
        assert!(input.panel.preview.blueprint);
        let before = input.panel.preview;
        input.event(
            Event::PinchUpdate {
                timestamp: 0,
                window_id: 1,
                scale: 1.6,
            },
            size,
        );
        assert_ne!(input.panel.preview.camera, before.camera);
        let mut reset = down(320., 250.);
        if let Event::MouseButtonDown { clicks, .. } = &mut reset {
            *clicks = 2;
        }
        input.event(reset, size);
        assert_eq!(input.panel.preview, before);
    }

    #[test]
    fn orbit_and_slider_keep_their_drag_target_across_the_boundary() {
        let mut input = Input::default();
        let size = (1180, 720);
        input.event(down(900., 450.), size);
        input.event(motion(1080.), size);
        assert_eq!(input.panel.preview.camera.preset, None);
        assert_eq!(input.panel.preview.rpm, 0.);
        let camera = input.panel.preview.camera;
        input.event(
            Event::MouseButtonUp {
                timestamp: 0,
                window_id: 1,
                which: 0,
                mouse_btn: MouseButton::Left,
                clicks: 1,
                x: 1080.,
                y: 450.,
            },
            size,
        );
        input.event(down(1060., 450.), size);
        assert_eq!(input.panel.preview.rpm, 180.);
        input.event(motion(800.), size);
        assert_eq!(input.panel.preview.rpm, 0.);
        assert_eq!(input.panel.preview.camera, camera);
        input.event(down(1000., 580.), size);
        assert_eq!(input.panel.preview, Preview::default());
    }
}
