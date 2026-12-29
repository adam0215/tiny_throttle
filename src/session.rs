use crate::{
    camera::{Pose, Rig},
    controls::{self, Buttons},
    menu::{Action, Menu, Settings, quick_camera},
    world::{FlightScene, Splash, View},
};
use frottle_flight::{Clock, Course, Drone, Quad};
use frottle_workers::{AudioMix, SoundField};
use glam::{Vec3, Vec4};
use std::{f32::consts::TAU, time::Duration};
pub(crate) mod acoustics;
mod feedback;
mod rewind;

pub(crate) const RESPAWN_SECONDS: f32 = 3.;

pub(crate) struct Session {
    pub settings: Settings,
    pub recording: frottle_workers::recording::Recorder<crate::notes::Frame<&'static str>>,
    pub menu: Option<Menu>,
    pub started: bool,
    pub quad: Quad,
    pub crash: f32,
    pub save_hold: f32,
    pub notice: Option<(&'static str, f32)>,
    pub sticks: [f32; 4],
    feedback: feedback::Feedback,
    sound: SoundField,
    acoustics: acoustics::Acoustics,
    water_impact: f32,
    splash: Option<Splash>,
    pub dropped: Duration,
    pub height: f32,
    rewind: rewind::History,
    clock: Clock,
    previous: Pose,
    rig: Rig,
    filtered_airflow: [f32; 2],
    phase: Vec4,
    awaiting_idle: bool,
    saving: bool,
}

fn launch(s: Settings) -> ([f32; 3], f32) {
    s.spawn.unwrap_or((s.place().launch(s.start), 0.))
}

fn spawn(s: Settings) -> Quad {
    let (position, yaw) = launch(s);
    let mut quad = Quad::launch(s.drone(), position, yaw);
    quad.set_wind(s.mean_wind());
    quad
}

impl Session {
    pub(crate) fn new(mut settings: Settings) -> Self {
        settings.validate();
        let quad = spawn(settings);
        Self {
            settings,
            recording: Default::default(),
            menu: Some(Menu::default()),
            started: false,
            quad,
            rewind: rewind::History::new(),
            clock: Clock::default(),
            previous: Pose::from(&quad),
            rig: Rig::default(),
            filtered_airflow: [0.; 2],
            phase: Vec4::ZERO,
            crash: 0.,
            notice: None,
            save_hold: 0.,
            sticks: [0.; 4],
            feedback: feedback::Feedback::default(),
            sound: SoundField::default(),
            acoustics: acoustics::Acoustics::default(),
            water_impact: 0.,
            splash: None,
            dropped: Duration::ZERO,
            awaiting_idle: true,
            saving: false,
            height: 0.12,
        }
    }

    fn suspend_input(&mut self) {
        self.saving = false;
        self.save_hold = 0.;
        self.sound = SoundField::default();
        self.acoustics.invalidate();
        self.feedback.reset();
    }

    pub(crate) fn pause(&mut self, reason: Option<&'static str>) {
        self.rewind.active = false;
        self.suspend_input();
        if reason.is_some() {
            self.awaiting_idle = true;
        }
        if self.menu.is_none() || reason.is_some() {
            self.menu = Some(Menu {
                message: reason,
                ..Menu::default()
            });
        }
    }

    /// Keep a menu opened from the keyboard on its current page. A different
    /// input source must still prove that its throttle is at idle.
    pub(crate) fn controller_changed(&mut self, connected: bool) {
        self.awaiting_idle = true;
        if connected && let Some(menu) = &mut self.menu {
            if menu.message == Some("Controller disconnected") {
                menu.message = None;
            }
        } else {
            self.pause(Some(if connected {
                "Controller connected"
            } else {
                "Controller disconnected"
            }));
        }
    }

    pub(crate) fn lost_focus(&mut self) {
        self.pause(None);
        self.awaiting_idle = true;
    }

    pub(crate) fn speed(&self) -> f32 {
        Vec3::from(self.quad.velocity_mps()).length()
    }

    /// Frozen physics must not feed stale RPM or wake to the devices. On
    /// impact keep the contact pulse and motor spin-down, but stop airflow cues.
    pub(crate) fn airflow(&self) -> Option<[f32; 2]> {
        if self.menu.is_some() || self.awaiting_idle || self.rewinding() {
            return None;
        }
        Some(if self.quad.crashed() {
            [0.; 2]
        } else {
            self.filtered_airflow
        })
    }

    pub(crate) fn vibration(&self) -> Option<(f32, f32, [f32; 2])> {
        self.airflow()?;
        let feedback = &self.feedback;
        Some((feedback.touch, feedback.rub, feedback.flow))
    }

    pub(crate) fn audio_mix(&self) -> AudioMix {
        let s = self.settings;
        self.airflow().map_or_else(AudioMix::default, |flow| {
            AudioMix::new(
                self.quad.rpm(),
                s.motors,
                s.wind,
                s.profile().camera.chase,
                flow,
            )
            .with_prop_radius(self.quad.drone().prop_radius_m())
            .with_dynamics(
                if self.quad.crashed() {
                    0.
                } else {
                    self.quad.airspeed_mps()
                },
                self.quad.motor_load(),
            )
            .with_generation(self.feedback.generation)
            .with_contact(self.feedback.sound)
            .with_field(self.sound)
        })
    }

    fn respawn(&mut self, course: Course<'_>) {
        // Respawning preserves the simulation clock, including the wave phase.
        let obstructed = self
            .settings
            .reject_obstructed_spawn(course.at_time(self.quad.elapsed_s()));
        self.reset_position(obstructed);
    }

    fn reset_position(&mut self, obstructed: bool) {
        let (position, yaw) = launch(self.settings);
        self.quad.respawn(position, yaw);
        self.reset_controls();
        if obstructed {
            self.notice = Some(("Saved position obstructed", 1.5));
        }
    }

    fn reset_controls(&mut self) {
        self.sound = SoundField::default();
        self.acoustics = acoustics::Acoustics::default();
        self.water_impact = 0.;
        self.splash = None;
        self.previous = Pose::from(&self.quad);
        self.clock = Clock::default();
        self.rig = Rig::default();
        self.filtered_airflow = [0.; 2];
        self.phase = Vec4::ZERO;
        self.feedback.reset();
        self.height = self.quad.position_m()[2];
        self.crash = 0.;
        self.awaiting_idle = true;
        self.save_hold = 0.;
        self.saving = false;
        self.notice = None;
    }

    fn set_spawn(&mut self, course: Course<'_>) {
        let course = course.at_time(self.quad.elapsed_s());
        let pose = Pose::from(&self.quad);
        let mut p = pose.position;
        let drone = self.quad.drone();
        p.z = p.z.max(drone.ground_height_m());
        if !course.can_launch(drone, p.into(), pose.yaw()) {
            self.notice = Some(("Move clear of obstacles", 1.5));
        } else {
            self.settings.save_position(Some((p.into(), pose.yaw())));
            self.notice = Some(("Spawn saved", 1.5));
        }
    }

    // Consume UI edges before stepping. A resume frame never inherits paused time.
    pub(crate) fn update<'a>(
        &mut self,
        dt: Duration,
        buttons: Buttons,
        raw: Option<[f32; 4]>,
        scene: impl Into<FlightScene<'a>>,
    ) -> bool {
        use controls::{A, DOWN, LEFT, MENU, RIGHT, UP, VIEW, X, Y};
        let mut scene = scene.into();
        let course = scene.course();
        let key = buttons.pressed;
        self.feedback.touch = 0.;
        self.water_impact = 0.;
        self.dropped = Duration::ZERO;
        if let Some(menu) = &mut self.menu {
            match menu.handle(key, &mut self.settings, raw) {
                Action::Depart => {
                    self.rewind.clear();
                    self.quad = spawn(self.settings);
                    self.reset_controls();
                    self.menu = None;
                    self.started = true;
                    self.height = 0.12;
                }
                Action::SelectDrone => {
                    let s = &mut self.settings;
                    if self.quad.drone() != s.drone() {
                        s.reject_obstructed_spawn(course.at_time(0.));
                        self.quad = spawn(*s);
                        self.rewind.clear();
                        self.reset_controls();
                    }
                }
                Action::Fly => {
                    self.quad.set_wind(self.settings.mean_wind());
                    self.menu = None;
                    self.started = true;
                }
                Action::ToggleRecording => self.recording.toggle(),
                Action::ToggleMic => self.recording.toggle_mic(),
                Action::Quit => return false,
                Action::Stay => {}
            }
            if let Some(menu) = &mut self.menu {
                menu.recording = self.recording.status();
            }
            return true;
        }
        if key & MENU != 0 {
            self.pause(None);
            return true;
        }
        if key & X != 0 {
            self.rewind.clear();
            self.respawn(course);
        }
        let elapsed = dt.as_secs_f32().min(0.1);
        self.sticks = buttons.sticks;
        self.notice = self
            .notice
            .and_then(|(text, t)| (t > elapsed).then_some((text, t - elapsed)));
        if key & VIEW != 0 {
            self.settings.hud = !self.settings.hud;
        }
        if key & Y != 0 {
            self.settings.profile_mut().camera.chase = !self.settings.profile().camera.chase;
        }
        if key & (Y | UP | DOWN) != 0
            || (self.settings.profile().camera.chase && key & (LEFT | RIGHT) != 0)
        {
            quick_camera(&mut self.settings, key);
            self.notice = Some(("Camera", 1.5));
        }
        if self.rewind_flight(dt, buttons, course) {
            return true;
        }
        if key & A != 0 {
            self.saving = true;
        }
        if buttons.held & A == 0 || self.quad.crashed() {
            self.saving = false;
            self.save_hold = 0.;
        }
        if self.saving {
            self.save_hold += elapsed;
            if self.save_hold >= 1. {
                self.set_spawn(course);
                self.saving = false;
                self.save_hold = 0.;
            }
        }
        if self.crash > 0. {
            self.crash -= elapsed;
            if self.crash <= 0. {
                self.respawn(course);
            }
        }
        if self.awaiting_idle {
            if !buttons.idle() {
                self.notice = Some(("THROTTLE LOCK", 0.15));
                return true;
            }
            // A cross-world launch receives the destination course only
            // after loading. Retain the slot for smaller frames if it no
            // longer fits the active aircraft.
            if self.quad.elapsed_s() == 0.
                && self.settings.reject_obstructed_spawn(course.at_time(0.))
            {
                self.reset_position(true);
            }
            self.awaiting_idle = false;
        }
        let tune = self.settings.tune();
        let steps = self.clock.advance(dt);
        self.dropped = steps.dropped;
        for step in steps {
            self.rewind
                .record(&self.quad, self.previous, self.filtered_airflow, self.phase);
            self.previous = Pose::from(&self.quad);
            let course = scene.at(&self.quad, self.splash);
            let before = Vec4::from(self.quad.rpm());
            self.quad.step_in(buttons.input, &tune, course);

            // Integrate the mean shaft speed over this tick, independently of
            // which frames reach the display. Each rotor keeps its own angle.
            let after = Vec4::from(self.quad.rpm());
            self.phase += (before + after) * (TAU * step.as_secs_f32() / 120.);
            self.phase -= (self.phase / TAU).floor() * TAU;

            // Wind audio follows sustained load on the physics clock. Release
            // immediately when the props unload, even between display frames.
            let attack = step.as_secs_f32() / 0.060;
            for (level, load) in self.filtered_airflow.iter_mut().zip(self.quad.airflow()) {
                *level = (*level + attack * (load - *level)).min(load);
            }
            self.feedback.step(&self.quad);
            self.water_impact = self.water_impact.max(self.quad.water_impact_mps());
            // Capture the first energetic strike, even if a solid contact
            // cut the motors earlier. Do not retrigger while bobbing.
            if self.splash.is_none()
                && self.quad.water_impact_mps() > 0.
                && let Some(water) = course.water
            {
                self.splash = Splash::from_contact(&self.quad, water);
            }
            if self.crash == 0. && self.quad.crashed() {
                self.crash = RESPAWN_SECONDS;
            }
        }
        self.height = scene
            .at(&self.quad, self.splash)
            .at_time(self.quad.elapsed_s())
            .height(self.quad.position_m());
        true
    }

    pub(crate) fn view<'a>(
        &mut self,
        aspect: f32,
        scene: impl Into<FlightScene<'a>>,
        dt: f32,
    ) -> View {
        let mut scene = scene.into();
        let obstacles = scene.at(&self.quad, self.splash);
        let pose = self
            .previous
            .blend(Pose::from(&self.quad), self.clock.alpha());
        let camera = self.settings.profile().camera;
        let preview = self
            .menu
            .as_ref()
            .is_some_and(|m| m.page == crate::menu::Page::Weather);
        if !self.started && !preview {
            let lens = crate::camera::Camera {
                tilt: 0.,
                fov: 51.,
                ..Default::default()
            };
            let drone = self.quad.drone();
            let scale = drone.radius_m() / Drone::Freestyle.radius_m();
            let center = Vec3::new(0., -0.14, 1.369);
            let eye = Vec3::new(-0.74, 0., 1.4) + Vec3::from(Drone::Freestyle.fpv_mount_m());
            let overview = Pose {
                position: center + (eye - center) * scale - Vec3::from(drone.fpv_mount_m()),
                rotation: glam::Quat::IDENTITY,
            };
            let mut view = self.rig.view(lens, drone, overview, obstacles, aspect, 0.);
            let angle = glam::Quat::from_rotation_z(2.42)
                * glam::Quat::from_rotation_y(0.65)
                * glam::Quat::from_rotation_x(0.04);
            view.body = glam::Mat4::from_rotation_translation(angle, center);
            view.showcase = true;
            view.phase = Some([0.; 4]);
            return view;
        }
        // The visual pose interpolates between the same two simulation
        // instants as the rendered water and the camera boom sweep.
        let time = (self.quad.elapsed_s()
            - (1. - self.clock.alpha()) * frottle_flight::STEP.as_secs_f32())
        .max(0.);
        let mut view = self.rig.view(
            camera,
            self.quad.drone(),
            pose,
            obstacles.at_time(time),
            aspect,
            if self.menu.is_some() { 0. } else { dt },
        );
        view.rpm = self.quad.rpm();
        view.phase = Some(self.phase.to_array());
        let [east, north, _] = self.settings.outside_wind();
        view.airflow = self.quad.wind_mps();
        view.wind = [east, north];
        view.splash = self.splash;
        view.time = time;
        if self.airflow().is_some() {
            self.sound = self.acoustics.listen(
                &view,
                obstacles,
                self.settings.place(),
                self.settings.motors > 0.,
                self.settings.ambience,
                self.water_impact,
            );
        }
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use controls::{A, MENU, UP, X, Y};
    use frottle_flight::Obstacle;
    fn key(s: &mut Session, k: u16) {
        s.update(
            Duration::from_millis(16),
            Buttons {
                pressed: k,
                held: k,
                ..Buttons::default()
            },
            None,
            Course::default(),
        );
    }

    #[test]
    fn wind_reaches_the_aircraft_and_foliage_and_can_be_disabled_on_resume() {
        let mut s = Session::new(Settings {
            spawn: Some(([0., 0., 30.], 0.)),
            wind_mps: 5.,
            wind_from_deg: 180.,
            wind: 0.,
            ..Settings::default()
        });
        key(&mut s, A);
        key(&mut s, 0);
        assert!(s.quad.wind_mps()[1] > 2.);
        assert_eq!(s.view(1., Course::default(), 0.016).wind[1], 5.);
        key(&mut s, X);
        assert!(s.quad.wind_mps()[1] > 2.);
        key(&mut s, MENU);
        s.settings.wind_mps = 0.;
        key(&mut s, A);
        key(&mut s, 0);
        assert_eq!(s.quad.wind_mps(), [0.; 3]);
        assert_eq!(s.view(1., Course::default(), 0.016).wind, [0.; 2]);
    }

    #[test]
    fn select_all_worlds_and_return_to_saved_blueprint() {
        use controls::DOWN;
        let mut s = Session::new(Settings {
            spawn: Some(([5., 6., 3.], 0.)),
            ..Settings::default()
        });
        for place in [
            crate::world::Place::Varvet,
            crate::world::Place::Appelbacken,
            crate::world::Place::Skaret,
            crate::world::Place::Koket,
        ] {
            key(&mut s, DOWN);
            key(&mut s, A);
            for _ in 1..place as u8 {
                key(&mut s, DOWN);
            }
            for item in [A, DOWN, A] {
                key(&mut s, item);
            }
            assert!(s.menu.is_none());
            assert_eq!(s.settings.place(), place);
            assert_eq!(s.quad.position_m(), place.launch(1));
            key(&mut s, MENU);
        }
        s.settings.launch(crate::world::Place::Blueprint, 0);
        assert_eq!(spawn(s.settings).position_m(), [5., 6., 3.]);
    }

    #[test]
    fn preview_never_replaces_a_flight_and_confirmation_rearms_the_selected_frame() {
        use controls::{B, DOWN};
        let mut s = Session::new(Settings::default());
        for k in [A, 0, MENU, DOWN, DOWN, A, DOWN] {
            key(&mut s, k);
        }
        let elapsed = s.quad.elapsed_s();
        let preview = |s: &Session| s.menu.as_ref().and_then(|m| m.preview(&s.settings));
        assert_eq!(preview(&s), Some(Drone::Whoop));
        assert_eq!(s.quad.drone(), Drone::Freestyle);
        key(&mut s, B);
        assert!(preview(&s).is_none());
        assert_eq!(s.settings.drone(), Drone::Freestyle);
        key(&mut s, A);
        assert_eq!(preview(&s), Some(Drone::Freestyle));
        key(&mut s, A);
        assert_eq!(s.quad.elapsed_s(), elapsed);
        key(&mut s, DOWN);
        key(&mut s, A);
        assert_eq!(s.quad.drone(), Drone::Whoop);
        assert!(s.awaiting_idle);
        assert_eq!(s.quad.elapsed_s(), 0.);
        let Some(m) = &s.menu else { unreachable!() };
        let panel = m.panel(s.settings, true);
        let mut checked = panel.rows.iter().filter(|row| row.value == "✓");
        assert_eq!(checked.next().map(|r| r.name), Some(Drone::Whoop.name()));
        assert!(checked.next().is_none());
        key(&mut s, MENU);
        let view = s.view(1.6, Course::default(), 0.);
        assert_eq!(view.drone, Drone::Whoop);
        let mount = Vec3::from_array(Drone::Whoop.fpv_mount_m());
        assert!(
            view.eye
                .abs_diff_eq(Vec3::from_array(s.quad.position_m()) + mount, 1e-6)
        );
        let next = Session::new(s.settings);
        assert_eq!(next.quad.drone(), Drone::Whoop);
    }

    #[test]
    fn micro_spawn_does_not_trap_the_larger_aircraft() {
        let wall = Obstacle {
            min: [2.07, -1., 0.],
            max: [2.5, 1., 2.],
        };
        let walls = [wall];
        let course = Course::flat(&walls);
        let point = [2., 0., 0.6];
        assert!(course.can_launch(Drone::Whoop, point, 0.));
        let mut settings = Settings::default();
        for legacy in [true, false] {
            if legacy {
                settings.spawn = Some((point, 0.));
            } else {
                settings.save_position(Some((point, 0.)));
            }
            let mut s = Session::new(settings);
            key(&mut s, A);
            s.update(Duration::ZERO, Buttons::default(), None, course);
            assert_eq!(s.quad.position_m(), s.settings.place().launch(0));
            assert!(s.settings.spawn.is_none());
            assert_eq!(s.settings.saved_starts.first(), Some(&Some((point, 0.))));
        }
    }

    #[test]
    fn respawn_rechecks_a_saved_pad_as_the_wave_rises() {
        use frottle_flight::{WaterCell, WaterField};

        let cells = [WaterCell {
            amplitude: 1.,
            depth_m: 0.75,
            ..Default::default()
        }; 4];
        let course = Course {
            water: WaterField::new(&cells, 2, 1., 10.),
            ..Course::default()
        };
        // Same rising wave as the two-tick water contact replay in flight.
        let point = [5.85, 0., 10.080_06];
        let mut s = Session::new(Settings::default());
        key(&mut s, A);
        key(&mut s, 0);
        let drone = s.quad.drone();
        assert!(course.can_launch(drone, point, 0.));
        assert!(
            !course
                .at_time(s.quad.elapsed_s())
                .can_launch(drone, point, 0.)
        );
        s.settings.save_position(Some((point, 0.)));
        s.update(
            Duration::ZERO,
            Buttons {
                pressed: X,
                ..Default::default()
            },
            None,
            course,
        );
        assert_eq!(s.quad.position_m(), s.settings.place().launch(0));
        assert_eq!(s.settings.saved_starts.first(), Some(&Some((point, 0.))));
    }

    #[test]
    fn water_entry_survives_substeps_and_disconnect_clears_the_field() {
        use crate::world::{Place, TestSite};
        use frottle_workers::Ambient;
        let site = TestSite::for_place(Place::Skaret);
        let mut session = Session::new(Settings {
            location: Place::Skaret as u8,
            spawn: Some(([-59., -9., 2.8], 0.)),
            ..Settings::default()
        });
        key(&mut session, A);
        for _ in 0..130 {
            session.update(
                Duration::from_millis(16),
                Buttons::default(),
                None,
                site.course(),
            );
            session.view(16. / 9., site.course(), 0.016);
            if session.water_impact > 1.2 {
                break;
            }
        }
        assert!(session.water_impact > 1.2);
        let hit = session.splash;
        assert!(hit.is_some());
        assert_ne!(session.sound.level(Ambient::Splash), [0.; 2]);
        session.pause(Some("Controller disconnected"));
        assert_eq!(session.view(16. / 9., site.course(), 0.016).splash, hit);
        assert_eq!(session.sound, SoundField::default());
        assert!(session.airflow().is_none());
        session.respawn(site.course());
        assert!(session.splash.is_none());
    }

    #[test]
    fn pause_preserves_motion_and_cameras_are_independent() {
        let mut s = Session::new(Settings::default());
        key(&mut s, A);
        key(&mut s, UP);
        key(&mut s, Y);
        key(&mut s, UP);
        assert_eq!(s.settings.profile().camera.tilt, 26.);
        assert_eq!(s.settings.profile().camera.boom, 19.);
        key(&mut s, MENU);
        let z = s.quad.position_m();
        s.update(
            Duration::from_secs(60),
            Buttons::default(),
            None,
            Course::default(),
        );
        key(&mut s, A);
        assert_eq!(z, s.quad.position_m());
        key(&mut s, 0);
        assert_ne!(z, s.quad.position_m());
    }

    #[test]
    fn crash_timer_can_be_skipped_and_freezes_in_menu() {
        let mut s = Session::new(Settings {
            spawn: Some(([0., 0., 8.], 0.)),
            ..Settings::default()
        });
        key(&mut s, A);
        for _ in 0..110 {
            key(&mut s, 0);
        }
        let t = s.crash;
        assert!(t > 2.);
        key(&mut s, MENU);
        for _ in 0..200 {
            key(&mut s, 0);
        }
        assert_eq!(s.crash, t);
        key(&mut s, A);
        let before = s.feedback.generation;
        key(&mut s, X);
        assert_ne!(before, s.feedback.generation);
        assert!(!s.quad.crashed());
        assert!(s.height > 7.);
        for _ in 0..280 {
            key(&mut s, 0);
        }
        assert!(!s.quad.crashed());
        assert!(s.height > 6.);
    }

    #[test]
    fn hold_saves_a_level_spawn_only_when_clear() {
        let mut s = Session::new(Settings::default());
        key(&mut s, A);
        let hold = Buttons {
            held: A,
            ..Default::default()
        };
        for _ in 0..80 {
            s.update(Duration::from_millis(16), hold, None, Course::default());
        }
        assert!(s.settings.spawn.is_none(), "Resume must not start a hold");
        s.quad = Quad::new([2., 3., 1.], 0.5);
        let obstacle = Obstacle {
            min: [1., 2., 0.],
            max: [3., 4., 2.],
        };
        s.set_spawn(Course::flat(&[obstacle]));
        assert!(s.settings.spawn.is_none());
        key(&mut s, A);
        for _ in 0..70 {
            s.update(Duration::from_millis(16), hold, None, Course::default());
        }
        let ([x, y, _], yaw) = s.settings.spawn.unwrap_or_default();
        assert_eq!([x, y], [2., 3.]);
        assert!((yaw - 0.5).abs() < 0.001);
        assert_eq!(spawn(s.settings).velocity_mps(), [0.; 3]);
    }

    #[test]
    fn focus_loss_and_a_new_pad_in_the_pause_menu_require_idle() {
        for plug_in in [true, false] {
            let mut s = Session::new(Settings::default());
            key(&mut s, A);
            key(&mut s, 0);
            assert!(!s.awaiting_idle);
            if plug_in {
                key(&mut s, MENU);
                s.controller_changed(true);
            } else {
                s.lost_focus();
            }
            key(&mut s, MENU);
            assert!(s.menu.is_none());
            assert!(s.awaiting_idle);
            assert!(s.airflow().is_none());
        }
    }

    #[test]
    fn a_masked_menu_gesture_cannot_unlock_the_throttle_after_reconnect() {
        let mut s = Session::new(Settings::default());
        key(&mut s, A);
        key(&mut s, 0);
        s.pause(Some("Controller disconnected"));
        let before = s.quad.elapsed_s();
        let mut input = controls::Controls::default();
        let cal = s.settings.calibration;
        let mut sample = |lift, press, menu| {
            let pad = frottle_workers::Pad {
                axes: [0., lift, 0., 0.],
                buttons: 0,
                sampled_at: std::time::Instant::now(),
            };
            input.sample(Some(pad), press, &cal, 0.01, menu)
        };
        sample(0., 0, true);
        let resume = sample(0.81, MENU, true);
        assert_ne!(resume.pressed & UP, 0);
        s.update(Duration::ZERO, resume, None, Course::default());
        assert!(s.menu.is_none());

        let masked = sample(0.81, 0, false);
        assert_eq!(masked.input.throttle, 0.);
        let partial = sample(0.27, 0, false);
        assert!(partial.input.throttle > 0.2);
        let dt = Duration::from_millis(10);
        for buttons in [masked, partial] {
            s.update(dt, buttons, None, Course::default());
            assert!(s.awaiting_idle);
            assert_eq!(s.quad.elapsed_s(), before);
        }
        s.update(dt, sample(0., 0, false), None, Course::default());
        assert!(!s.awaiting_idle);
        assert!((s.quad.elapsed_s() - before - 0.010).abs() < 1e-6);
    }

    #[test]
    fn disconnect_requires_idle_before_rearming() {
        let mut s = Session::new(Settings::default());
        key(&mut s, A);
        key(&mut s, 0);
        s.pause(Some("Controller disconnected"));
        key(&mut s, A);
        let mut throttle = Buttons::default();
        throttle.input.throttle = 1.;
        s.update(Duration::from_millis(16), throttle, None, Course::default());
        assert_eq!(s.quad.rpm(), [0.; 4]);
        key(&mut s, 0);
        s.update(Duration::from_millis(16), throttle, None, Course::default());
        assert!(s.quad.rpm().iter().all(|v| *v > 0.));
    }

    #[test]
    fn a_light_landing_pulses_once_then_only_sliding_feeds_the_grips() -> Result<(), &'static str> {
        use frottle_flight::{Body, ContactMaterial, Fixture};
        let rail = Fixture::new(
            [0., 0., 1.],
            [40., 10., 2.],
            glam::Quat::IDENTITY.into(),
            false,
        )
        .ok_or("rail")?
        .with_material(ContactMaterial::Metal);
        let course = Course {
            parts: &[rail],
            ..Course::default()
        };
        for speed in [0., 6.] {
            let mut s = Session::new(Settings::default());
            key(&mut s, A);
            s.quad = Quad::from_body(Body::new([0., 0., 2.052], [speed, 0., -0.42]).ok_or("body")?);
            let mut pulses = 0;
            let mut slide = 0_f32;
            for _ in 0..24 {
                s.update(Duration::from_millis(16), Buttons::default(), None, course);
                let (hit, rub, _) = s.vibration().ok_or("waiting")?;
                if hit >= 0.22 {
                    pulses += 1;
                    assert!(hit < 1.);
                    assert!(s.feedback.sound.finish == frottle_workers::Finish::Metal);
                }
                slide = slide.max(rub);
            }
            assert_eq!(pulses, 1);
            assert_eq!(s.feedback.sound.strike, 1);
            assert_eq!(slide > 0.4, speed > 0.);
            s.pause(None);
            assert!(s.vibration().is_none());
            assert_eq!(s.feedback.sound.normal_mps, 0.);
            assert_eq!(s.feedback.sound.friction, 0.);
        }
        Ok(())
    }

    #[test]
    fn loaded_descent_feedback_stops_when_paused_or_waiting_for_idle() -> Result<(), &'static str> {
        let mut s = Session::new(Settings::default());
        let body = frottle_flight::Body::new([0., 0., 20.], [0., 0., -8.]).ok_or("body")?;
        s.quad = Quad::from_body(body);
        key(&mut s, A);
        key(&mut s, 0);
        assert_eq!(
            s.airflow(),
            Some([0.; 2]),
            "a fall alone does not load the props"
        );
        let mut powered = Buttons::default();
        powered.input.throttle = 0.30;
        for _ in 0..3 {
            s.update(Duration::from_millis(16), powered, None, Course::default());
        }
        assert!(s.quad.airflow()[0] > 0.8);
        let (_, _, flow) = s.vibration().ok_or("missing vibration")?;
        assert!(flow[0] > 0.65);
        assert!(s.airflow().ok_or("missing feedback")?[0] < 0.6);
        for _ in 3..30 {
            s.update(Duration::from_millis(16), powered, None, Course::default());
        }
        let [wake, brake] = s.airflow().ok_or("missing feedback")?;
        assert!(wake > 0.8 && brake > 0.1);
        key(&mut s, MENU);
        assert!(s.airflow().is_none());
        assert!(s.vibration().is_none());
        key(&mut s, A);
        assert_eq!(s.airflow(), Some([wake, brake]));
        s.pause(Some("Controller disconnected"));
        key(&mut s, A);
        s.update(Duration::from_millis(16), powered, None, Course::default());
        assert!(s.airflow().is_none());
        Ok(())
    }
}
