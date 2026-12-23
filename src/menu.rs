//! Input, limits, labels and slider ranges share one item definition.
use crate::world::{Place, TimeOfDay};
use crate::{
    camera::Camera,
    controls::{self, Calibration},
};
use frottle_flight::Tune;
type Spawn = Option<([f32; 3], f32)>;
use frottle_overlay::{Panel, Row};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    pub rates: [f32; 3],
    pub center: [f32; 3],
    pub expo: [f32; 3],
    pub throttle_mid: f32,
    pub throttle_expo: f32,
    pub camera: Camera,
    pub hud: bool,
    pub sticks: bool,
    pub debug: bool,
    pub fullscreen: bool,
    pub motors: f32,
    // Keep the original audio volume key in saved settings.
    pub wind: f32,
    pub hour: f32,
    pub wind_mps: f32,
    pub wind_from_deg: f32,
    pub ambience: f32,
    pub rumble: f32,
    pub calibration: Calibration,
    pub spawn: Spawn,
    pub location: u8,
    pub start: u8,
    #[serde(deserialize_with = "load_starts")]
    pub saved_starts: [Spawn; Place::ALL.len()],
}

// World IDs are append-only. Preserve positions from shorter save files.
fn load_starts<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<[Spawn; Place::ALL.len()], D::Error> {
    let mut starts = [None; Place::ALL.len()];
    for (slot, saved) in starts.iter_mut().zip(Vec::<Spawn>::deserialize(d)?) {
        *slot = saved;
    }
    Ok(starts)
}

impl Default for Settings {
    fn default() -> Self {
        let t = Tune::default();
        Self {
            rates: t.rates,
            center: t.center,
            expo: t.expo,
            throttle_mid: t.throttle_mid,
            throttle_expo: t.throttle_expo,
            camera: Camera::default(),
            hud: true,
            sticks: true,
            debug: false,
            fullscreen: false,
            motors: 0.38,
            wind: 0.24,
            hour: TimeOfDay::AFTERNOON.hour(),
            wind_mps: 0.,
            wind_from_deg: 180.,
            ambience: 0.25,
            rumble: 0.5,
            calibration: Calibration::default(),
            spawn: None,
            location: 0,
            start: 0,
            saved_starts: [None; Place::ALL.len()],
        }
    }
}

impl Settings {
    pub(crate) fn time(&self) -> TimeOfDay {
        TimeOfDay::new(self.hour).unwrap_or(TimeOfDay::AFTERNOON)
    }

    pub(crate) fn place(&self) -> Place {
        Place::from_id(self.location)
    }

    fn saved(&self, place: Place) -> Spawn {
        if place == self.place() && self.spawn.is_some() {
            return self.spawn;
        }
        self.saved_starts.get(place as usize).copied().flatten()
    }

    pub(crate) fn save_position(&mut self, spawn: Spawn) {
        self.spawn = spawn;
        if let Some(slot) = self.saved_starts.get_mut(usize::from(self.location)) {
            *slot = spawn;
        }
    }

    pub(crate) fn launch(&mut self, place: Place, start: u8) {
        // Older settings only recorded the active spawn. Preserve it when
        // the pilot flies from a named pad, including in the same world.
        if self.spawn.is_some() {
            self.save_position(self.spawn);
        }
        self.spawn = self.saved(place);
        self.location = place as u8;
        self.start = start.min(2);
    }

    /// Compass bearing of the source. Map north is +Y and east is +X.
    pub(crate) fn mean_wind(self) -> [f32; 3] {
        let (east, north) = self.wind_from_deg.to_radians().sin_cos();
        [-east * self.wind_mps, -north * self.wind_mps, 0.]
    }

    pub(crate) fn tune(self) -> Tune {
        Tune {
            rates: self.rates,
            center: self.center,
            expo: self.expo,
            throttle_mid: self.throttle_mid,
            throttle_expo: self.throttle_expo,
            ..Tune::default()
        }
    }

    pub(crate) fn validate(&mut self) {
        for page in [
            Page::Rates,
            Page::Camera,
            Page::Input,
            Page::Display,
            Page::Weather,
        ] {
            for item in page.items(self) {
                if let Adjust(control) = item {
                    let slider = control.bind(self);
                    if !slider.value.is_finite() {
                        *slider.value = *control.bind(&mut Self::default()).value;
                    }
                    slider.change(0.);
                }
            }
        }
        self.location = self.place() as u8;
        self.start = self.start.min(2);
        for spawn in self.saved_starts.iter_mut().chain([&mut self.spawn]) {
            if spawn.is_some_and(|(p, y)| {
                !y.is_finite() || p.iter().any(|v| !v.is_finite() || v.abs() > 100_000.)
            }) {
                *spawn = None;
            }
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) enum Page {
    #[default]
    Home,
    Worlds,
    Launch(Place),
    Settings,
    Rates,
    Camera,
    Input,
    Display,
    Weather,
    Help,
    Reset,
}

#[derive(Clone, Copy)]
enum Item {
    Play,
    Depart(u8),
    Saved,
    Open(Page),
    Quit,
    Defaults,
    ResetSpawn,
    Calibrate,
    Back,
    Note(&'static str, &'static str),
    Adjust(Parameter),
    Toggle(Switch),
}

#[derive(Clone, Copy)]
enum Parameter {
    Rate(Axis),
    Center(Axis),
    Expo(Axis),
    Tilt,
    Boom,
    Length,
    Fov,
    Motor,
    Hour,
    WindSpeed,
    WindFrom,
    Wind,
    Ambience,
    Rumble,
    Zone,
    ThrottleMid,
    ThrottleExpo,
}

#[derive(Clone, Copy)]
enum Switch {
    Chase,
    Full,
    Hud,
    Sticks,
    Debug,
    Invert,
}

#[derive(Clone, Copy)]
enum Axis {
    Roll,
    Pitch,
    Yaw,
}

impl Axis {
    fn pick<T>(self, [roll, pitch, yaw]: [T; 3]) -> T {
        match self {
            Self::Roll => roll,
            Self::Pitch => pitch,
            Self::Yaw => yaw,
        }
    }
}

use Item::*;
use Parameter::*;
use Switch::*;

impl Page {
    fn items(self, s: &Settings) -> &'static [Item] {
        use Axis::{Pitch, Roll, Yaw};
        match self {
            Self::Home => &[
                Play,
                Open(Self::Worlds),
                Open(Self::Settings),
                Open(Self::Help),
                Quit,
            ],
            Self::Worlds => &[
                Open(Self::Launch(Place::Varvet)),
                Open(Self::Launch(Place::Appelbacken)),
                Open(Self::Launch(Place::Skaret)),
                Open(Self::Launch(Place::Solgapet)),
                Open(Self::Launch(Place::Blueprint)),
                Back,
            ],
            Self::Launch(place) if s.saved(place).is_some() => {
                &[Depart(0), Depart(1), Depart(2), Saved, Back]
            }
            Self::Launch(_) => &[Depart(0), Depart(1), Depart(2), Back],
            Self::Settings => &[
                Open(Self::Rates),
                Open(Self::Camera),
                Open(Self::Input),
                Open(Self::Display),
                Open(Self::Weather),
                Open(Self::Reset),
                Back,
            ],
            Self::Rates => &[
                Adjust(Rate(Roll)),
                Adjust(Rate(Pitch)),
                Adjust(Rate(Yaw)),
                Adjust(Center(Roll)),
                Adjust(Center(Pitch)),
                Adjust(Center(Yaw)),
                Adjust(Expo(Roll)),
                Adjust(Expo(Pitch)),
                Adjust(Expo(Yaw)),
                Back,
            ],
            Self::Camera => &[
                Toggle(Chase),
                Adjust(Tilt),
                Adjust(Fov),
                Adjust(Boom),
                Adjust(Length),
                Back,
            ],
            Self::Input => &[
                Adjust(ThrottleMid),
                Adjust(ThrottleExpo),
                Adjust(Zone),
                Toggle(Invert),
                Adjust(Rumble),
                Calibrate,
                ResetSpawn,
                Back,
            ],
            Self::Weather => &[Adjust(Hour), Adjust(WindSpeed), Adjust(WindFrom), Back],
            Self::Display => &[
                Toggle(Full),
                Toggle(Hud),
                Toggle(Sticks),
                Toggle(Debug),
                Adjust(Motor),
                Adjust(Wind),
                Adjust(Ambience),
                Back,
            ],
            Self::Help => &[
                Note("Throttle / Yaw", "LS     /     W S A D"),
                Note("Pitch / Roll", "RS     /     I K J L"),
                Note("Camera", "Y"),
                Note("Tilt / Arm length", "D-pad   /   Arrows"),
                Note("Toggle HUD", "View   V"),
                Note("Respawn", "X"),
                Note("Save spawn", "Hold A   /   Space"),
                Note("Pause", "Menu   Esc"),
                Note("Fullscreen", "F"),
                Back,
            ],
            Self::Reset => &[Back, Defaults],
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Home => "Tiny Throttle",
            Self::Worlds => "Worlds",
            Self::Launch(p) => p.name(),
            Self::Settings => "Settings",
            Self::Rates => "Actual rates",
            Self::Camera => "Camera",
            Self::Input => "Controller",
            Self::Display => "Display & sound",
            Self::Weather => "Time & wind",
            Self::Help => "Controls",
            Self::Reset => "Restore defaults?",
        }
    }
}

struct Slider<'a> {
    name: &'static str,
    value: &'a mut f32,
    min: f32,
    max: f32,
    step: f32,
    unit: &'static str,
}

impl Slider<'_> {
    fn change(self, delta: f32) {
        *self.value = (*self.value + self.step * delta).clamp(self.min, self.max);
    }

    fn row(self) -> Row {
        let v = *self.value;
        let value = match self.unit {
            "%" => format!("{:.0}%", 100. * v),
            "" => format!("{v:.2}"),
            "m/s" if v == 0. => "Off".into(),
            "m/s" => format!("{v:.1} m/s"),
            "hour" => {
                let minutes = (v * 60.).round();
                format!("{:02.0}:{:02.0}", (minutes / 60.).floor(), minutes % 60.)
            }
            "bearing" => {
                let compass = match (v / 45.).round() {
                    1. => "NE",
                    2. => "E",
                    3. => "SE",
                    4. => "S",
                    5. => "SW",
                    6. => "W",
                    7. => "NW",
                    _ => "N",
                };
                format!("{v:.0}° {compass}")
            }
            "m" => format!("{v:.1} m"),
            unit => format!("{v:.0}{unit}"),
        };
        Row {
            name: self.name,
            value,
            progress: Some((v - self.min) / (self.max - self.min)),
        }
    }
}

impl Parameter {
    fn bind(self, s: &mut Settings) -> Slider<'_> {
        let c = &mut s.camera;
        let (name, value, min, max, step, unit) = match self {
            Rate(i) => (
                i.pick(["Roll", "Pitch", "Yaw"]),
                i.pick(s.rates.each_mut()),
                300.,
                1500.,
                25.,
                "°/s",
            ),
            Center(i) => (
                i.pick(["Roll center", "Pitch center", "Yaw center"]),
                i.pick(s.center.each_mut()),
                10.,
                300.,
                5.,
                "°/s",
            ),
            Expo(i) => (
                i.pick(["Roll expo", "Pitch expo", "Yaw expo"]),
                i.pick(s.expo.each_mut()),
                0.,
                1.,
                0.01,
                "",
            ),
            Tilt => ("FPV tilt", &mut c.tilt, 0., 65., 1., "°"),
            Boom => ("Arm angle", &mut c.boom, 0., 80., 1., "°"),
            Length => ("Arm length", &mut c.distance, 0.5, 5., 0.1, "m"),
            Fov => ("Horizontal FOV", &mut c.fov, 80., 140., 1., "°"),
            Motor => ("Motors", &mut s.motors, 0., 1., 0.05, "%"),
            Hour => ("Time of day", &mut s.hour, 0., 24., 0.25, "hour"),
            WindSpeed => ("Wind speed", &mut s.wind_mps, 0., 15., 0.5, "m/s"),
            WindFrom => ("Wind from", &mut s.wind_from_deg, 0., 360., 15., "bearing"),
            Wind => ("Airflow", &mut s.wind, 0., 1., 0.05, "%"),
            Ambience => ("Ambience", &mut s.ambience, 0., 1., 0.05, "%"),
            Rumble => ("Vibration", &mut s.rumble, 0., 1., 0.05, "%"),
            ThrottleMid => (
                "Throttle mid",
                &mut s.throttle_mid,
                Tune::MID_RANGE.0,
                Tune::MID_RANGE.1,
                0.01,
                "%",
            ),
            ThrottleExpo => (
                "Throttle expo",
                &mut s.throttle_expo,
                Tune::EXPO_RANGE.0,
                Tune::EXPO_RANGE.1,
                0.01,
                "%",
            ),
            Zone => ("Dead zone", &mut s.calibration.deadzone, 0., 0.4, 0.01, "%"),
        };
        Slider {
            name,
            value,
            min,
            max,
            step,
            unit,
        }
    }
}

impl Switch {
    fn bind(self, s: &mut Settings) -> (&'static str, &mut bool) {
        match self {
            Chase => ("Chase camera", &mut s.camera.chase),
            Full => ("Fullscreen", &mut s.fullscreen),
            Hud => ("HUD", &mut s.hud),
            Sticks => ("Show sticks", &mut s.sticks),
            Debug => ("Diagnostics", &mut s.debug),
            Invert => ("Invert pitch", &mut s.calibration.invert_pitch),
        }
    }
}

impl Item {
    fn row(self, mut s: Settings, started: bool) -> Row {
        let (name, value) = match self {
            Adjust(control) => return control.bind(&mut s).row(),
            Toggle(switch) => {
                let (name, toggle) = switch.bind(&mut s);
                (name, if *toggle { "On" } else { "Off" })
            }
            Saved => ("Saved position", ""),
            Depart(i) => (
                s.place()
                    .launch_names()
                    .get(usize::from(i))
                    .copied()
                    .unwrap_or_default(),
                "",
            ),
            Play => (if started { "Resume" } else { "Fly" }, ""),
            Quit => ("Quit", ""),
            Open(Page::Reset) => ("Restore defaults", ""),
            Open(p) => (p.title(), ""),
            Back => ("Back", ""),
            Defaults => ("Reset everything", ""),
            ResetSpawn => (
                "Reset spawn",
                if s.saved(s.place()).is_some() {
                    "Custom"
                } else {
                    "Origin"
                },
            ),
            Calibrate => ("Center sticks", ""),
            Note(a, b) => (a, b),
        };
        Row {
            name,
            value: value.into(),
            progress: None,
        }
    }
}

pub(crate) enum Action {
    Stay,
    Fly,
    Depart,
    Quit,
}

#[derive(Default)]
pub(crate) struct Menu {
    pub page: Page,
    pub selected: usize,
    pub message: Option<&'static str>,
}

impl Menu {
    fn current(&self, s: &Settings) -> Item {
        self.page
            .items(s)
            .get(self.selected)
            .copied()
            .unwrap_or(Back)
    }

    /// Select on press, then keep the selected slider even outside its row.
    pub(crate) fn press(&mut self, s: &Settings, point: [f32; 2]) -> (bool, u16) {
        let Some(row) = Panel::hit(self.page == Page::Home, self.page.items(s).len(), point) else {
            return (false, 0);
        };
        if matches!(self.page.items(s).get(row), Some(Note(..))) {
            return (false, 0);
        }
        self.selected = row;
        self.message = None;
        if matches!(self.current(s), Adjust(_)) {
            return ((-0.05..=1.05).contains(&Panel::slider(point[0])), 0);
        }
        (false, controls::A)
    }

    pub(crate) fn drag(&self, s: &mut Settings, x: f32) {
        if let Adjust(control) = self.current(s) {
            let slider = control.bind(s);
            let steps = Panel::slider(x).clamp(0., 1.) * (slider.max - slider.min) / slider.step;
            *slider.value =
                (slider.min + steps.round() * slider.step).clamp(slider.min, slider.max);
        }
    }

    pub(crate) fn panel(&self, mut s: Settings, started: bool) -> Panel {
        let items = self.page.items(&s);
        if let Page::Launch(p) = self.page {
            s.location = p as u8;
        }
        Panel {
            title: if started && self.page == Page::Home {
                "Paused"
            } else {
                self.page.title()
            },
            home: self.page == Page::Home,
            playtime: None,
            message: self.message.map(String::from),
            rows: items.iter().map(|i| i.row(s, started)).collect(),
            selected: self.selected,
        }
    }

    pub(crate) fn handle(&mut self, key: u16, s: &mut Settings, raw: Option<[f32; 4]>) -> Action {
        use controls::{A, B, DOWN, LEFT, MENU, RIGHT, UP};
        let n = self.page.items(s).len();
        if key == 0 {
            return Action::Stay;
        }
        self.message = None;
        if key & MENU != 0 {
            return Action::Fly;
        }
        if self.page == Page::Help && key & (A | B) == 0 {
            return Action::Stay;
        }
        if key & UP != 0 {
            self.selected = (self.selected + n - 1) % n;
        }
        if key & DOWN != 0 {
            self.selected = (self.selected + 1) % n;
        }
        let item = self.current(s);
        if key & B != 0 || (key & A != 0 && matches!(item, Back)) {
            if self.page == Page::Home {
                return Action::Fly;
            }
            let parent = match self.page {
                Page::Home | Page::Worlds | Page::Settings | Page::Help => Page::Home,
                Page::Launch(_) => Page::Worlds,
                Page::Rates
                | Page::Camera
                | Page::Display
                | Page::Input
                | Page::Weather
                | Page::Reset => Page::Settings,
            };
            self.selected = parent
                .items(s)
                .iter()
                .position(|v| matches!(v, Open(p) if *p == self.page))
                .unwrap_or_default();
            self.page = parent;
            return Action::Stay;
        }

        let confirm = key & A != 0;
        let adjust = key & (LEFT | RIGHT) != 0 && matches!(item, Adjust(_) | Toggle(_));
        if !confirm && !adjust {
            return Action::Stay;
        }
        match item {
            Adjust(control) => control.bind(s).change(direction(key, RIGHT, LEFT)),
            Toggle(switch) => {
                let (_, value) = switch.bind(s);
                *value = if confirm { !*value } else { key & RIGHT != 0 };
            }
            Play => return Action::Fly,
            Saved => {
                if let Page::Launch(place) = self.page {
                    s.launch(place, 0);
                    return Action::Depart;
                }
            }
            Depart(index) => {
                if let Page::Launch(place) = self.page {
                    s.launch(place, index);
                    s.spawn = None;
                    return Action::Depart;
                }
            }
            Quit => return Action::Quit,
            Open(p) => {
                self.page = p;
                self.selected = if p == Page::Help {
                    p.items(s).len() - 1
                } else {
                    0
                };
            }
            Defaults => {
                *s = Settings {
                    location: s.location,
                    ..Settings::default()
                };
                *self = Self::default();
                self.message = Some("Default settings restored.");
            }
            Calibrate => {
                self.message = Some(match raw {
                    Some(v) if s.calibration.center(v) => "Centers saved.",
                    Some(_) => "Release both sticks, then try again.",
                    None => "Connect an Xbox One controller via USB first.",
                })
            }
            ResetSpawn => {
                s.save_position(None);
                self.message = Some("Launch pad restored. Press X to respawn.");
            }
            Back | Note(..) => {}
        }
        Action::Stay
    }
}

fn direction(key: u16, positive: u16, negative: u16) -> f32 {
    f32::from(key & positive != 0) - f32::from(key & negative != 0)
}

pub(crate) fn quick_camera(s: &mut Settings, key: u16) {
    use controls::{DOWN, LEFT, RIGHT, UP};
    let axis = if s.camera.chase { Boom } else { Tilt };
    axis.bind(s).change(direction(key, UP, DOWN));
    if s.camera.chase {
        Length.bind(s).change(direction(key, RIGHT, LEFT));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use controls::{A, B, DOWN, LEFT, RIGHT, UP};

    #[test]
    fn daylight_uses_the_same_range_for_pointer_keys_and_saved_settings()
    -> Result<(), serde::de::value::Error> {
        let saved = serde::de::value::MapDeserializer::new([("wind", 0.21_f32)].into_iter());
        let mut settings = Settings::deserialize(saved)?;
        assert_eq!(settings.time(), TimeOfDay::AFTERNOON);
        let mut menu = Menu::default();
        for key in [DOWN, DOWN, A, UP, UP, UP, A, RIGHT] {
            menu.handle(key, &mut settings, None);
        }
        assert_eq!(settings.hour, 15.75);
        assert_eq!(Hour.bind(&mut settings).row().value, "15:45");
        menu.handle(DOWN, &mut settings, None);
        let point = crate::hud::Hud::pointer((1280, 720), 70.4 + 322., 40. + 141.);
        assert_eq!(menu.press(&settings, point), (true, 0));
        menu.drag(&mut settings, point[0]);
        assert_eq!(settings.hour, 12.);
        menu.drag(&mut settings, -20.);
        assert_eq!(Hour.bind(&mut settings).row().value, "00:00");
        menu.drag(&mut settings, 999.);
        assert_eq!(Hour.bind(&mut settings).row().value, "24:00");
        menu.handle(LEFT, &mut settings, None);
        assert_eq!(settings.hour, 23.75);
        for place in Place::ALL {
            settings.launch(place, 0);
            assert_eq!(settings.time().hour(), 23.75);
        }
        settings.hour = f32::NAN;
        settings.validate();
        assert_eq!(settings.hour, TimeOfDay::AFTERNOON.hour());
        assert_eq!(settings.wind, 0.21);
        Ok(())
    }

    #[test]
    fn old_air_volume_and_wind_controls_are_independent() -> Result<(), serde::de::value::Error> {
        let saved = serde::de::value::MapDeserializer::new([("wind", 0.17_f32)].into_iter());
        let mut settings = Settings::deserialize(saved)?;
        assert_eq!(settings.mean_wind(), [0.; 3]);
        let mut menu = Menu::default();
        for key in [DOWN, DOWN, A, UP, UP, UP, A, DOWN, RIGHT, DOWN, LEFT] {
            menu.handle(key, &mut settings, None);
        }
        assert_eq!(settings.wind, 0.17);
        assert_eq!(settings.wind_mps, 0.5);
        assert_eq!(settings.wind_from_deg, 165.);
        settings.wind_from_deg = 270.;
        let [east, north, _] = settings.mean_wind();
        assert!((east - 0.5).abs() < 0.0001 && north.abs() < 0.0001);
        settings.wind_mps = f32::NAN;
        settings.validate();
        assert_eq!(settings.wind_mps, 0.);
        Ok(())
    }

    #[test]
    fn named_launch_keeps_saved_start_in_its_own_world() {
        let custom = Some(([-17., 11., 6.], -0.225));
        let mut settings = Settings {
            spawn: custom,
            ..Settings::default()
        };
        let mut menu = Menu {
            page: Page::Launch(Place::Blueprint),
            ..Menu::default()
        };
        assert!(matches!(
            menu.handle(A, &mut settings, None),
            Action::Depart
        ));
        assert!(settings.spawn.is_none());
        settings.launch(Place::Skaret, 1);
        assert!(settings.spawn.is_none());
        let rows = menu.panel(settings, true).rows;
        assert_eq!(rows.get(3).map(|row| row.name), Some("Saved position"));
        menu.selected = 3;
        assert!(matches!(
            menu.handle(A, &mut settings, None),
            Action::Depart
        ));
        assert_eq!(settings.spawn, custom);
        assert_eq!(settings.place(), Place::Blueprint);
        menu.page = Page::Launch(Place::Skaret);
        assert_eq!(menu.panel(settings, true).rows.len(), 4);
    }

    #[test]
    fn pitch_slider_updates_the_flight_tune_and_display_together() {
        let mut menu = Menu::default();
        let mut settings = Settings::default();
        let [roll, pitch, yaw] = settings.rates;
        for key in [DOWN, DOWN, A, A, DOWN, RIGHT] {
            menu.handle(key, &mut settings, None);
        }
        assert_eq!(settings.tune().rates, [roll, pitch + 25., yaw]);
        let row = menu.current(&settings).row(settings, true);
        assert_eq!(row.name, "Pitch");
        assert_eq!(row.value, format!("{:.0}°/s", pitch + 25.));
        for _ in 0..60 {
            menu.handle(LEFT, &mut settings, None);
        }
        assert_eq!(settings.tune().rates, [roll, 300., yaw]);
        assert_eq!(
            menu.current(&settings).row(settings, true).progress,
            Some(0.)
        );
    }

    #[test]
    fn restore_opens_on_back_and_requires_explicit_confirmation() {
        let mut menu = Menu::default();
        let changed = Settings {
            spawn: Some(([5., 4., 1.], 0.3)),
            hud: false,
            motors: 0.,
            expo: [0.2; 3],
            ..Settings::default()
        };
        let mut settings = changed;
        for key in [DOWN, DOWN, A, UP, UP, A, A] {
            menu.handle(key, &mut settings, None);
        }
        assert!(settings == changed);
        assert!(matches!(menu.current(&settings), Open(Page::Reset)));
        for key in [A, B, A, DOWN, A] {
            menu.handle(key, &mut settings, None);
        }
        assert!(settings == Settings::default());
        assert!(matches!(menu.current(&settings), Play));
    }

    #[test]
    fn ambience_can_be_muted_without_changing_air_or_rotor_levels() {
        let mut settings = Settings::default();
        let mut menu = Menu::default();
        for key in [DOWN, DOWN, A, DOWN, DOWN, DOWN, A, UP, UP] {
            menu.handle(key, &mut settings, None);
        }
        assert_eq!(menu.current(&settings).row(settings, true).name, "Ambience");
        for _ in 0..22 {
            menu.handle(LEFT, &mut settings, None);
        }
        assert!(
            settings
                == Settings {
                    ambience: 0.,
                    ..Settings::default()
                }
        );
        settings.ambience = f32::NAN;
        settings.validate();
        assert_eq!(settings.ambience, Settings::default().ambience);
    }

    #[test]
    fn loaded_values_and_camera_shortcuts_obey_the_same_limits() {
        let mut settings = Settings {
            rates: [1., f32::NAN, 9999.],
            ..Settings::default()
        };
        settings.camera.tilt = 90.;
        settings.validate();
        let [_, pitch, _] = Tune::default().rates;
        assert_eq!(settings.rates, [300., pitch, 1500.]);
        assert_eq!(settings.camera.tilt, 65.);
        quick_camera(&mut settings, UP);
        assert_eq!(settings.camera.tilt, 65.);
        quick_camera(&mut settings, DOWN);
        assert_eq!(settings.camera.tilt, 64.);
    }
}
