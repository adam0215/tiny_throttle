//! Input, limits, labels and slider ranges share one item definition.
mod fleet;
mod settings;

use crate::{controls, world::Place};
use fleet::Profile;
use frottle_flight::{Drone, Tune};
use frottle_overlay::{Layout, Panel, Row};
use frottle_workers::recording::Status;
pub(crate) use settings::Settings;

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) enum Page {
    #[default]
    Home,
    Worlds,
    Drones,
    Parameters,
    Throttle,
    ResetDrone,
    Launch(Place),
    Settings,
    Rates,
    Camera,
    Input,
    Display,
    Weather,
    Developer,
    Help,
    Reset,
}

#[derive(Clone, Copy)]
enum Item {
    Play,
    Aircraft(Drone),
    Depart(Place, u8),
    Saved(Place),
    Open(Page),
    Quit,
    Defaults,
    ResetProfile,
    ResetSpawn,
    Calibrate,
    Record,
    Microphone,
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
    Precision,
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

const WORLDS: &[Item] = &[
    Open(Page::Launch(Place::Varvet)),
    Open(Page::Launch(Place::Appelbacken)),
    Open(Page::Launch(Place::Skaret)),
    Open(Page::Launch(Place::Koket)),
    Open(Page::Launch(Place::Blueprint)),
    Back,
];

impl Page {
    pub(crate) fn in_workshop(self) -> bool {
        matches!(
            self,
            Self::Drones
                | Self::Parameters
                | Self::Throttle
                | Self::Rates
                | Self::Camera
                | Self::ResetDrone
        )
    }

    fn items(self, s: &Settings) -> impl ExactSizeIterator<Item = Item> + use<> {
        use Axis::{Pitch, Roll, Yaw};
        let fixed: &'static [Item] = match self {
            Self::Drones | Self::Launch(_) => &[],
            Self::Home => &[
                Play,
                Open(Self::Worlds),
                Open(Self::Drones),
                Open(Self::Weather),
                Open(Self::Settings),
                Open(Self::Help),
                Quit,
            ],
            Self::Parameters => &[
                Open(Self::Throttle),
                Open(Self::Rates),
                Open(Self::Camera),
                Open(Self::ResetDrone),
                Back,
            ],
            Self::Worlds => WORLDS,
            Self::Settings => &[
                Open(Self::Input),
                Open(Self::Display),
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
            Self::Throttle => &[
                Adjust(ThrottleMid),
                Adjust(ThrottleExpo),
                Adjust(Precision),
                Back,
            ],
            Self::Input => &[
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
                Adjust(Motor),
                Adjust(Wind),
                Adjust(Ambience),
                Back,
            ],
            Self::Developer => &[Record, Microphone, Toggle(Debug), Back],
            Self::Help => &[
                Note("Throttle / Yaw", "LS     /     W S A D"),
                Note("Pitch / Roll", "RS     /     I K J L"),
                Note("Camera", "Y"),
                Note("Tilt / Arm length", "D-pad   /   Arrows"),
                Note("Toggle HUD", "View   V"),
                Note("Respawn", "X"),
                Note("Rewind", "Hold LB   /   R"),
                Note("Save spawn", "Hold A   /   Space"),
                Note("Pause", "Menu   Esc"),
                Note("Fullscreen", "F"),
                Back,
            ],
            Self::Reset => &[Back, Defaults],
            Self::ResetDrone => &[Back, ResetProfile],
        };

        // Catalogue pages end in Back, with an optional saved pad before it.
        let count = if let Self::Launch(p) = self {
            p.launch_names().len() + usize::from(s.saved(p).is_some()) + 1
        } else if self == Self::Drones {
            Drone::ALL.len() + 1
        } else {
            fixed.len()
        };
        (0..count).map(move |i| {
            if let Self::Launch(p) = self {
                if i + 1 == count {
                    Back
                } else if i == p.launch_names().len() {
                    Saved(p)
                } else {
                    Depart(
                        p,
                        u8::try_from(i).unwrap_or_else(|_| unreachable!("pad index")),
                    )
                }
            } else if self == Self::Drones {
                Drone::ALL.get(i).copied().map_or(Back, Aircraft)
            } else {
                fixed.get(i).copied().unwrap_or(Back)
            }
        })
    }

    pub(crate) fn world_row(place: Place) -> usize {
        WORLDS
            .iter()
            .copied()
            .position(|item| matches!(item, Open(Self::Launch(p)) if p == place))
            .unwrap_or_else(|| unreachable!("world missing from picker"))
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Home => "Tiny Throttle",
            Self::Worlds => "Worlds",
            Self::Drones => "Drones",
            Self::Parameters => "Tuning",
            Self::Throttle => "Throttle & sticks",
            Self::ResetDrone => "Reset tuning?",
            Self::Launch(p) => p.name(),
            Self::Settings => "Settings",
            Self::Rates => "Actual rates",
            Self::Camera => "Camera",
            Self::Input => "Controller",
            Self::Display => "Display & sound",
            Self::Weather => "Time of day",
            Self::Developer => "Developer",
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
        self.bind_for(s, s.drone())
    }

    fn bind_for(self, s: &mut Settings, drone: Drone) -> Slider<'_> {
        let profile = s.fleet.get_mut(drone);
        let c = &mut profile.camera;
        let (name, value, min, max, step, unit) = match self {
            Rate(i) => (
                i.pick(["Roll", "Pitch", "Yaw"]),
                i.pick(profile.rates.each_mut()),
                300.,
                1500.,
                25.,
                "°/s",
            ),
            Center(i) => (
                i.pick(["Roll center", "Pitch center", "Yaw center"]),
                i.pick(profile.center.each_mut()),
                10.,
                300.,
                5.,
                "°/s",
            ),
            Expo(i) => (
                i.pick(["Roll expo", "Pitch expo", "Yaw expo"]),
                i.pick(profile.expo.each_mut()),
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
                &mut profile.throttle_mid,
                Tune::MID_RANGE.0,
                Tune::MID_RANGE.1,
                0.01,
                "%",
            ),
            ThrottleExpo => (
                "Throttle expo",
                &mut profile.throttle_expo,
                Tune::EXPO_RANGE.0,
                Tune::EXPO_RANGE.1,
                0.01,
                "%",
            ),
            Precision => ("Xbox precision", &mut profile.precision, 0., 0.8, 0.05, "%"),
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
    fn bind(self, s: &mut Settings, drone: Drone) -> (&'static str, &mut bool) {
        match self {
            Chase => ("Chase camera", &mut s.fleet.get_mut(drone).camera.chase),
            Full => ("Fullscreen", &mut s.fullscreen),
            Hud => ("HUD", &mut s.hud),
            Sticks => ("Show sticks", &mut s.sticks),
            Debug => ("FPS overlay", &mut s.debug),
            Invert => ("Invert pitch", &mut s.calibration.invert_pitch),
        }
    }
}

impl Item {
    fn row(self, s: &mut Settings, started: bool, status: Status) -> Row {
        if let Adjust(control) = self {
            return control.bind(s).row();
        }
        let (name, value) = self.labels(s, started, status);
        Row {
            name,
            value: value.into(),
            progress: None,
        }
    }

    fn labels(
        self,
        s: &mut Settings,
        started: bool,
        status: Status,
    ) -> (&'static str, &'static str) {
        match self {
            Adjust(control) => (control.bind(s).name, ""),
            Toggle(switch) => {
                let drone = s.drone();
                let (name, toggle) = switch.bind(s, drone);
                (name, if *toggle { "On" } else { "Off" })
            }
            Aircraft(drone) => (drone.name(), if drone == s.drone() { "✓" } else { "" }),
            Saved(_) => ("Saved position", ""),
            Depart(place, i) => (
                place
                    .launch_names()
                    .get(usize::from(i))
                    .copied()
                    .unwrap_or_default(),
                "",
            ),
            Play => (if started { "Resume" } else { "Fly" }, ""),
            Quit => ("Quit", ""),
            Record => ("Debug recording", status.label()),
            Microphone => ("Microphone", status.microphone()),
            Open(Page::ResetDrone) => ("Reset tuning", ""),
            ResetProfile => ("Reset this drone", ""),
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
        }
    }
}

pub(crate) enum Action {
    Stay,
    Fly,
    SelectDrone,
    ToggleRecording,
    ToggleMic,
    Depart,
    Quit,
}

#[derive(Default)]
pub(crate) struct Menu {
    pub page: Page,
    pub selected: usize,
    pub recording: Status,
    // The focused parameter button owns the edit target until we return
    // to the name column. The flight selection lives in Settings alone.
    pub tuning: Option<Drone>,
    pub message: Option<&'static str>,
}

impl Menu {
    pub(crate) fn layout(&self, s: &Settings) -> Layout {
        match self.page {
            Page::Home => Layout::Home,
            Page::Drones => Layout::Picker {
                models: Drone::ALL.len().saturating_sub(self.rows(s).start),
                parameters: self.tuning.is_some(),
            },
            Page::Parameters | Page::ResetDrone => Layout::Picker {
                models: 0,
                parameters: false,
            },
            Page::Throttle | Page::Rates | Page::Camera => Layout::Tuning,
            Page::Worlds
            | Page::Launch(_)
            | Page::Settings
            | Page::Input
            | Page::Display
            | Page::Developer
            | Page::Weather
            | Page::Help
            | Page::Reset => Layout::Settings,
        }
    }

    pub(crate) fn focus(&self, mut s: Settings, started: bool) -> (&'static str, Option<f32>) {
        let drone = self.tuning.unwrap_or(s.drone());
        let item = self.current(&s);
        match item {
            Adjust(control) => {
                let slider = control.bind_for(&mut s, drone);
                (slider.name, Some(*slider.value))
            }
            Toggle(switch) => {
                let (name, value) = switch.bind(&mut s, drone);
                (name, Some(f32::from(*value)))
            }
            Play
            | Depart(..)
            | Saved(_)
            | Open(_)
            | Quit
            | Defaults
            | ResetProfile
            | ResetSpawn
            | Calibrate
            | Back
            | Aircraft(_)
            | Record
            | Microphone
            | Note(_, _) => (item.labels(&mut s, started, self.recording).0, None),
        }
    }

    fn current(&self, s: &Settings) -> Item {
        self.page.items(s).nth(self.selected).unwrap_or(Back)
    }

    pub(crate) fn preview(&self, s: &Settings) -> Option<Drone> {
        self.page.in_workshop().then(|| {
            if let Aircraft(drone) = self.current(s) {
                drone
            } else {
                self.tuning.unwrap_or(s.drone())
            }
        })
    }

    // Only the visible slice is painted and hit-tested. Keyboard and gamepad
    // wrap across the entire catalogue, irrespective of how many aircraft ship.
    fn rows(&self, s: &Settings) -> std::ops::Range<usize> {
        let n = self.page.items(s).len();
        if self.page != Page::Drones || n <= 10 {
            return 0..n;
        }
        let start = self.selected.saturating_sub(8).min(n - 10);
        start..start + 10
    }

    /// Select on press, then keep the selected slider even outside its row.
    pub(crate) fn press(&mut self, s: &Settings, point: [f32; 2]) -> (bool, u16) {
        let rows = self.rows(s);
        let Some(row) = Panel::hit(self.layout(s), rows.len(), point) else {
            return (false, 0);
        };
        if self.page == Page::Drones {
            self.tuning = Drone::ALL
                .get(rows.start + row)
                .copied()
                .filter(|_| Panel::parameters(self.layout(s), row, point[0]));
        }
        let row = rows.start + row;
        if matches!(self.page.items(s).nth(row), Some(Note(..))) {
            return (false, 0);
        }
        self.selected = row;
        self.message = None;
        if matches!(self.current(s), Adjust(_)) {
            return (
                (-0.05..=1.05).contains(&Panel::slider(self.layout(s), point[0])),
                0,
            );
        }
        (false, controls::A)
    }

    pub(crate) fn drag(&self, s: &mut Settings, x: f32) {
        if let Adjust(control) = self.current(s) {
            let position = Panel::slider(self.layout(s), x).clamp(0., 1.);
            let slider = control.bind_for(s, self.tuning.unwrap_or(s.drone()));
            let steps = position * (slider.max - slider.min) / slider.step;
            *slider.value =
                (slider.min + steps.round() * slider.step).clamp(slider.min, slider.max);
        }
    }

    pub(crate) fn panel(&self, mut s: Settings, started: bool) -> Panel {
        let rows = self.rows(&s);
        if self.page != Page::Drones
            && let Some(drone) = self.tuning
        {
            s.choose(drone);
        }
        Panel {
            title: if started && self.page == Page::Home {
                "Paused"
            } else if self.page == Page::Parameters {
                s.drone().name()
            } else {
                self.page.title()
            },
            layout: self.layout(&s),
            playtime: None,
            message: self.message.map(String::from),
            rows: self
                .page
                .items(&s)
                .skip(rows.start)
                .take(rows.len())
                .map(|i| i.row(&mut s, started, self.recording))
                .collect(),
            selected: self.selected.saturating_sub(rows.start),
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
        if self.page == Page::Home && key == LEFT {
            self.page = Page::Developer;
            self.selected = 0;
            return Action::Stay;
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
        if self.page == Page::Drones {
            self.tuning = if let Aircraft(d) = item
                && key & LEFT == 0
                && (key & RIGHT != 0 || self.tuning.is_some())
            {
                Some(d)
            } else {
                None
            };
        }
        let drone = self.tuning.unwrap_or(s.drone());
        let drone_row = |d| {
            Drone::ALL
                .iter()
                .position(|&item| item == d)
                .unwrap_or_default()
        };
        if key & B != 0 || (key & A != 0 && matches!(item, Back)) {
            if self.page == Page::Home {
                return Action::Fly;
            }
            let parent = match self.page {
                Page::Home
                | Page::Worlds
                | Page::Drones
                | Page::Settings
                | Page::Help
                | Page::Weather
                | Page::Developer => Page::Home,
                Page::Launch(_) => Page::Worlds,
                Page::Parameters => Page::Drones,
                Page::Rates | Page::Camera | Page::Throttle | Page::ResetDrone => Page::Parameters,
                Page::Display | Page::Input | Page::Reset => Page::Settings,
            };
            if parent == Page::Home {
                self.tuning = None;
            }
            self.selected = if parent == Page::Drones {
                drone_row(drone)
            } else {
                parent
                    .items(s)
                    .position(|v| matches!(v, Open(p) if p == self.page))
                    .unwrap_or_default()
            };
            self.page = parent;
            return Action::Stay;
        }

        let confirm = key & A != 0;
        let adjust = key & (LEFT | RIGHT) != 0 && matches!(item, Adjust(_) | Toggle(_));
        if !confirm && !adjust {
            return Action::Stay;
        }
        match item {
            Adjust(control) => control
                .bind_for(s, drone)
                .change(direction(key, RIGHT, LEFT)),
            Toggle(switch) => {
                let (_, value) = switch.bind(s, drone);
                *value = if confirm { !*value } else { key & RIGHT != 0 };
            }
            Play => return Action::Fly,
            Aircraft(drone) => {
                if self.tuning.is_some() {
                    self.page = Page::Parameters;
                    self.selected = 0;
                } else if drone != s.drone() {
                    s.choose(drone);
                    return Action::SelectDrone;
                }
            }
            Saved(place) => {
                s.launch(place, 0);
                return Action::Depart;
            }
            Depart(place, index) => {
                s.launch(place, index);
                s.spawn = None;
                return Action::Depart;
            }
            Quit => return Action::Quit,
            Record => return Action::ToggleRecording,
            Microphone => return Action::ToggleMic,
            Open(p) => {
                self.page = p;
                self.selected = if p == Page::Help {
                    p.items(s).len() - 1
                } else if p == Page::Drones {
                    drone_row(s.drone())
                } else {
                    0
                };
            }
            ResetProfile => {
                *s.fleet.get_mut(drone) = Profile::new(drone);
                self.page = Page::Parameters;
                self.selected = 0;
            }
            Defaults => {
                *s = Settings {
                    location: s.location,
                    ..Settings::default()
                };
                *self = Self::default();
                self.message = Some("Default settings restored.");
                return Action::SelectDrone;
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
    let axis = if s.profile().camera.chase { Boom } else { Tilt };
    axis.bind(s).change(direction(key, UP, DOWN));
    if s.profile().camera.chase {
        Length.bind(s).change(direction(key, RIGHT, LEFT));
    }
}

#[cfg(test)]
mod tests;
