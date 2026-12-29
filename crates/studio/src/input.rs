use crate::{
    panel::{Control, HEIGHT, Panel, WIDTH},
    preview::{Angle, Preview, Subject, Workspace},
};
use frottle_flight::Course;
use sdl3::{
    event::{Event, WindowEvent},
    keyboard::{Keycode, Scancode},
    mouse::MouseButton,
};

enum Drag {
    Orbit,
    Pan,
    Slider { control: Control, remembered: bool },
}

#[derive(Default)]
pub(crate) struct Input {
    pub panel: Panel,
    pub file: Option<frottle_workers::studio::SceneJob>,
    drag: Option<Drag>,
    motion: [bool; 7],
}

impl Input {
    pub(crate) fn release(&mut self) {
        self.motion.fill(false);
        self.drag = None;
        self.panel.hover = None;
        self.panel.notice = None;
    }

    pub(crate) fn placing(&self) -> bool {
        (self.panel.preview.workspace == Workspace::World || self.panel.preview.editing_probes)
            && matches!(self.drag, Some(Drag::Slider { .. }))
    }

    fn adjust(p: &mut Preview, control: Control, x: f32, mut remembered: bool) -> Drag {
        let before = (!remembered && p.workspace == Workspace::World).then_some(p.placement);
        let _ = control.apply(p, x);
        if let Some(previous) = before
            && previous != p.placement
        {
            p.history.remember(&previous);
            remembered = true;
        }
        Drag::Slider {
            control,
            remembered,
        }
    }

    pub(crate) fn travel(&mut self, dt: f32) {
        let p = &mut self.panel.preview;
        if p.camera.free && p.subject() == Subject::World && self.motion.iter().any(|&v| v) {
            p.stop_tour();
            let [w, s, a, d, q, e, shift] = self.motion.map(f32::from);
            let step = dt.min(0.06) * if shift > 0. { 32. } else { 9. };
            p.camera
                .move_local((d - a) * step, (w - s) * step, (e - q) * step);
        }
    }

    fn movement_key(&mut self, code: Scancode, down: bool) {
        use Scancode::*;
        // SDL's full keyboard snapshot allocates. Track only these seven switches.
        for (held, key) in self.motion.iter_mut().zip([W, S, A, D, Q, E, LShift]) {
            if key == code {
                *held = down;
            }
        }
    }

    fn pick(
        p: &mut Preview,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        place: bool,
        course: Course<'_>,
    ) {
        let v = p.view([width, height]);
        let near = (v.vp * glam::Mat4::from_translation(v.eye))
            .inverse()
            .project_point3(glam::Vec3::new(
                2. * x / width - 1.,
                1. - 2. * y / height,
                0.5,
            ));
        let ray = near.normalize_or_zero();
        if !place {
            let nearest = p
                .placement
                .objects()
                .iter()
                .enumerate()
                .filter_map(|(i, obj)| obj.hit(v.eye, ray).map(|distance| (i, distance)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((index, _)) = nearest {
                let _ = p.placement.select(index);
            }
            return;
        }
        if ray.z >= -0.001 || v.eye.z <= 0. {
            return;
        }
        // A short sequence of swept rays handles the terrain height field
        // and existing structures without tunnelling through the foreground.
        let mut start = v.eye;
        for _ in 0..64 {
            let end = start + ray * 16.;
            let hit = course.clearance(start.into(), end.into(), 0.);
            if hit < 1. {
                let mut ground = start.lerp(end, hit);
                ground.z = ground.z.max(0.);
                let bound = crate::preview::horizontal_limit(p.settings.place);
                if ground.is_finite()
                    && ground.truncate().abs().max_element() <= bound
                    && (0. ..=90.).contains(&ground.z)
                {
                    let _ = p.add_at(ground);
                }
                return;
            }
            if end.z < 0. {
                return;
            }
            start = end;
        }
    }

    #[cfg(test)]
    fn event(&mut self, event: Event, size: (u32, u32)) -> bool {
        self.event_at(event, size, Course::default())
    }

    pub(crate) fn event_at(
        &mut self,
        event: Event,
        (w, h): (u32, u32),
        course: Course<'_>,
    ) -> bool {
        let left = w as f32 - WIDTH;
        let top = (h as f32 - HEIGHT) * 0.5;
        if let Event::KeyDown {
            scancode: Some(code),
            ..
        }
        | Event::KeyUp {
            scancode: Some(code),
            ..
        } = &event
        {
            self.movement_key(*code, matches!(event, Event::KeyDown { .. }));
        }
        let hover =
            if let Event::MouseButtonDown { x, y, .. } | Event::MouseMotion { x, y, .. } = &event {
                self.panel.hit(*x - left, *y - top)
            } else {
                None
            };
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
                self.release();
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
                self.drag = None;
                self.panel.notice = None;
                if x < left {
                    p.stop_tour();
                    if clicks == 2 {
                        p.preset(Angle::ThreeQuarter);
                    } else {
                        if p.workspace == Workspace::World {
                            Self::pick(p, x, y, left, h as f32, false, course);
                        } else if p.workspace == Workspace::Lighting && p.editing_probes {
                            crate::guides::pick(p, [left, h as f32], glam::Vec2::new(x, y));
                        }
                        self.drag = Some(Drag::Orbit);
                    }
                } else if let Some(control) = hover {
                    if matches!(control, Control::Adjust(_)) {
                        self.drag = Some(Self::adjust(p, control, x - left, false));
                    } else {
                        self.file = control.apply(p, x - left);
                    }
                }
            }
            Event::MouseButtonDown {
                mouse_btn: MouseButton::Right,
                x,
                y,
                ..
            } if x < left && p.workspace == Workspace::World => {
                Self::pick(p, x, y, left, h as f32, true, course)
            }
            Event::MouseButtonDown {
                mouse_btn: MouseButton::Middle,
                x,
                ..
            } if x < left => {
                p.stop_tour();
                self.drag = Some(Drag::Pan)
            }
            Event::MouseButtonUp { .. } => self.drag = None,
            Event::MouseMotion { x, xrel, yrel, .. } => {
                self.panel.hover = hover;
                match self.drag {
                    Some(Drag::Orbit) => p.camera.orbit(xrel, yrel),
                    Some(Drag::Pan) => {
                        let speed = match p.subject() {
                            Subject::Model => 0.0005,
                            Subject::Swatch => 0.003,
                            Subject::World => 0.065,
                        };
                        p.camera.move_local(-xrel * speed, 0., yrel * speed);
                    }
                    Some(Drag::Slider {
                        control,
                        remembered,
                    }) => {
                        self.drag = Some(Self::adjust(p, control, x - left, remembered));
                    }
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
            } => {
                if matches!(k, Keycode::Backspace | Keycode::Tab)
                    || (k == Keycode::M && p.subject() == Subject::World)
                {
                    self.drag = None;
                    self.panel.hover = None;
                }
                match k {
                    Keycode::F if p.subject() == Subject::World => {
                        self.file = Control::Fly.apply(p, 0.);
                    }
                    Keycode::M if p.subject() == Subject::World => p.next_world(),
                    Keycode::L if p.subject() == Subject::World => {
                        self.file = Control::Launch.apply(p, 0.);
                    }
                    Keycode::T if p.subject() == Subject::World => p.play(!p.playing),
                    Keycode::P => p.profile = !p.profile,
                    Keycode::Tab => p.compare(),
                    Keycode::R | Keycode::_1 => p.preset(Angle::ThreeQuarter),
                    Keycode::_2 => p.preset(Angle::Front),
                    Keycode::_3 => p.preset(Angle::Side),
                    Keycode::_4 => p.preset(Angle::Top),
                    Keycode::B => p.blueprint = !p.blueprint,
                    Keycode::Backspace => p.reset(),
                    _ => (),
                }
            }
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
    fn a_stationary_thumb_leaves_undo_alone_until_the_drag_moves() -> Result<(), String> {
        let mut input = Input::default();
        let size = (1180, 720);
        input
            .panel
            .preview
            .command("workspace world; place Gate 0 0")?;
        let before = input.panel.preview;
        // The middle of the X slider is zero in every location.
        input.event(down(1012., 284.), size);
        assert_eq!(input.panel.preview.placement, before.placement);
        assert_eq!(input.panel.preview.history, before.history);
        input.event(motion(1080.), size);
        input.event(motion(1100.), size);
        assert_ne!(input.panel.preview.placement, before.placement);
        input.panel.preview.command("undo")?;
        assert_eq!(input.panel.preview.placement, before.placement);
        assert_eq!(input.panel.preview.history, before.history);
        Ok(())
    }

    #[test]
    fn panel_save_captures_the_clicked_draft_and_load_requests_the_file() -> Result<(), String> {
        use frottle_workers::studio::SceneJob;
        let mut input = Input::default();
        let size = (1180, 720);
        input
            .panel
            .preview
            .command("world varvet; place Gate 3 2")?;
        let saved = input.panel.preview.export();
        input.event(down(1012., 608.), size);
        input.panel.preview.command("world koket")?;
        let Some(SceneJob::Save(text)) = input.file.take() else {
            return Err("Missing save request".into());
        };
        assert_eq!(text, saved);
        Preview::default().command(&text)?;
        input.event(down(1112., 608.), size);
        assert!(matches!(input.file, Some(SceneJob::Load)));
        Ok(())
    }

    #[test]
    fn pinch_zoom_and_double_click_change_only_the_camera() {
        let mut input = Input::default();
        let size = (1180, 720);
        input.event(down(1020., 307.), size);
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
        input.event(down(810., 450.), size);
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
        input.event(down(1012., 370.), size);
        assert_eq!(input.panel.preview.rpm, 180.);
        input.event(motion(800.), size);
        assert_eq!(input.panel.preview.rpm, 0.);
        assert_eq!(input.panel.preview.camera, camera);
        input.event(down(1110., 562.), size);
        assert_eq!(input.panel.preview, Preview::default());
    }

    #[test]
    fn ground_pick_places_a_visible_block_and_undo_removes_it() {
        let mut input = Input::default();
        let size = (1180, 720);
        input.event(down(1030., 120.), size);
        assert_eq!(input.panel.preview.workspace, Workspace::World);
        let mut click = down(422., 360.);
        if let Event::MouseButtonDown { mouse_btn, .. } = &mut click {
            *mouse_btn = MouseButton::Right;
        }
        input.event(click, size);
        assert_eq!(input.panel.preview.placement.objects().len(), 1);
        input.event(down(1100., 205.), size);
        assert!(input.panel.preview.placement.objects().is_empty());
    }

    #[test]
    fn click_selects_projected_probe() -> Result<(), String> {
        let mut input = Input::default();
        let p = &mut input.panel.preview;
        p.command("workspace lighting; probes on; probe 3")?;
        let size = [1180. - WIDTH, 720.];
        let [x, y, z, _] = p.probes[0];
        let ndc = p.view(size).vp.project_point3(glam::Vec3::new(x, y, z));
        input.event(
            down((1. + ndc.x) * size[0] * 0.5, (1. - ndc.y) * size[1] * 0.5),
            (1180, 720),
        );
        assert_eq!(input.panel.preview.probe, 0);
        Ok(())
    }

    #[test]
    fn click_selects_nearest_rotated_module() -> Result<(), String> {
        let mut input = Input::default();
        input
            .panel
            .preview
            .command("fly 0 0 3 0 0; place Gate 3 0 3 1 6 6 45; place Deck 28 0")?;
        assert_eq!(input.panel.preview.placement.selected, 1);
        input.event(down(422., 360.), (1180, 720));
        assert_eq!(input.panel.preview.placement.selected, 0);
        Ok(())
    }

    #[test]
    fn free_flight_moves_with_elapsed_time_and_releases_keys_on_focus_loss() -> Result<(), String> {
        let mut input = Input::default();
        input.panel.preview.command("fly 0 0 2 0 0")?;
        input.movement_key(Scancode::W, true);
        input.travel(0.05);
        let eye = input.panel.preview.view([1024., 720.]).eye;
        assert!(eye.abs_diff_eq(glam::Vec3::new(0.45, 0., 2.), 1e-4));
        input.event(
            Event::Window {
                timestamp: 0,
                window_id: 1,
                win_event: WindowEvent::FocusLost,
            },
            (1180, 720),
        );
        input.travel(0.05);
        assert_eq!(input.panel.preview.view([1024., 720.]).eye, eye);
        Ok(())
    }
}
