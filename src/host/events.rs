//! SDL window state persists between frames. Pointer actions last one poll.
use crate::{controls::Controls, hud::Hud, session::Session};
use frottle_workers::Devices;
use sdl3::{
    event::{Event, WindowEvent},
    keyboard::Keycode,
    mouse::MouseButton,
};

#[derive(Default)]
pub(super) struct Pointer {
    pub click: u16,
    pub slider_x: Option<f32>,
}

pub(super) struct WindowState {
    pub controls: Controls,
    pub fullscreen: bool,
    pub focused: bool,
    pub baseline: bool,
    pub dragging: bool,
    pub dirty: bool,
}

impl WindowState {
    pub(super) fn new() -> Self {
        Self {
            controls: Controls::default(),
            fullscreen: false,
            focused: true,
            baseline: true,
            dragging: false,
            dirty: true,
        }
    }

    pub(super) fn reset_controls(&mut self) {
        self.controls.reset();
        self.dragging = false;
        self.baseline = true;
    }

    /// A close request ends the loop before another drawable is acquired.
    pub(super) fn poll(
        &mut self,
        events: impl Iterator<Item = Event>,
        window: &sdl3::video::Window,
        session: &mut Session,
        devices: &Devices,
        pointer_enabled: bool,
    ) -> Option<Pointer> {
        let mut pointer = Pointer::default();
        for event in events {
            devices.event(&event);
            #[expect(
                clippy::wildcard_enum_match_arm,
                reason = "Ignore unrelated SDL event families such as touch, pen and file drop"
            )]
            match event {
                Event::Quit { .. }
                | Event::Window {
                    win_event: WindowEvent::CloseRequested,
                    ..
                } => return None,
                Event::Window {
                    win_event: WindowEvent::FocusLost | WindowEvent::Minimized,
                    ..
                } => {
                    self.focused = false;
                    pointer = Pointer::default();
                    self.reset_controls();
                    session.lost_focus();
                    devices.silence();
                    self.dirty = true;
                }
                Event::Window {
                    win_event: WindowEvent::FocusGained,
                    ..
                } => {
                    self.focused = true;
                    self.dirty = true;
                }
                Event::Window {
                    win_event: mode @ (WindowEvent::LeaveFullscreen | WindowEvent::EnterFullscreen),
                    ..
                } => {
                    self.fullscreen = matches!(mode, WindowEvent::EnterFullscreen);
                    session.settings.fullscreen = self.fullscreen;
                    self.dirty = true;
                }
                Event::Window { .. } => self.dirty = true,
                Event::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    x,
                    y,
                    ..
                } if self.focused && pointer_enabled => {
                    if let Some(menu) = &mut session.menu {
                        let point = Hud::pointer(window.size(), x, y);
                        (self.dragging, pointer.click) = menu.press(&session.settings, point);
                        pointer.slider_x = self.dragging.then_some(point[0]);
                        self.dirty = true;
                    }
                }
                Event::MouseMotion { x, y, .. } if self.dragging => {
                    pointer.slider_x = Some(Hud::pointer(window.size(), x, y)[0]);
                    self.dirty = true;
                }
                Event::MouseButtonUp {
                    mouse_btn: MouseButton::Left,
                    x,
                    y,
                    ..
                } if self.dragging => {
                    self.dragging = false;
                    pointer.slider_x = Some(Hud::pointer(window.size(), x, y)[0]);
                    self.dirty = true;
                }
                Event::KeyDown {
                    keycode: Some(k),
                    repeat: false,
                    ..
                } if self.focused => {
                    if k == Keycode::M && session.recording.active() {
                        session.recording.toggle_mic();
                        self.dirty = true;
                    } else if k == Keycode::F {
                        session.settings.fullscreen = !session.settings.fullscreen;
                        self.dirty = true;
                    } else {
                        self.controls.key(k, true);
                    }
                }
                Event::KeyUp {
                    keycode: Some(k), ..
                } => self.controls.key(k, false),
                _ => {}
            }
        }
        Some(pointer)
    }
}
