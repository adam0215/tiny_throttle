//! Input, limits, labels and slider ranges share one item definition.
mod fleet;

use crate::{
    camera::Camera,
    controls::{self, Calibration},
    world::{Place, TimeOfDay},
};
use fleet::{Fleet, Profile};
use frottle_flight::{Drone, Tune};
use frottle_overlay::{Layout, Panel, Row};
use frottle_workers::recording::Status;
use serde::{Deserialize, Serialize};

type Spawn = Option<([f32; 3], f32)>;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    #[serde(flatten)]
    pub fleet: Fleet,
    #[serde(default)]
    pub world_revision: u8,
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

// Preserve positions from shorter save files.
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
        Self {
            fleet: Fleet::default(),
            world_revision: 1,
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
    pub(crate) fn drone(&self) -> Drone {
        self.fleet.drone
    }

    pub(crate) fn choose(&mut self, drone: Drone) {
        self.fleet.drone = drone;
    }

    pub(crate) fn profile(&self) -> &Profile {
        self.fleet.current()
    }

    pub(crate) fn profile_mut(&mut self) -> &mut Profile {
        self.fleet.get_mut(self.drone())
    }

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
        self.start = place.valid_start(start);
    }

    pub(crate) fn mean_wind(&self) -> [f32; 3] {
        if self.place() == Place::Koket {
            [0.; 3]
        } else {
            self.outside_wind()
        }
    }

    /// Compass bearing of the source. Map north is +Y and east is +X.
    pub(crate) fn outside_wind(&self) -> [f32; 3] {
        let (east, north) = self.wind_from_deg.to_radians().sin_cos();
        [-east * self.wind_mps, -north * self.wind_mps, 0.]
    }

    pub(crate) fn tune(&self) -> Tune {
        self.profile().tune(self.drone())
    }

    fn validate_page(&mut self, page: Page, defaults: &mut Self) {
        for item in page.items(self) {
            if let Adjust(control) = item {
                let slider = control.bind(self);
                if !slider.value.is_finite() {
                    *slider.value = *control.bind(defaults).value;
                }
                slider.change(0.);
            }
        }
    }

    pub(crate) fn validate(&mut self) {
        // Slot four used to hold a different map. Never reuse its coordinates.
        if self.world_revision == 0 {
            self.world_revision = 1;
            if let Some(slot) = self.saved_starts.get_mut(Place::Koket as usize) {
                *slot = None;
            }
            if self.place() == Place::Koket {
                self.spawn = None;
                self.start = 0;
            }
        }
        let mut defaults = Self::default();
        for page in [Page::Input, Page::Display, Page::Weather] {
            self.validate_page(page, &mut defaults);
        }
        let selected = self.drone();
        let legacy_precision = self.calibration.legacy_precision.take();
        for &drone in Drone::ALL {
            self.choose(drone);
            defaults.choose(drone);
            if let Some(precision) = legacy_precision {
                self.profile_mut().precision = precision;
            }
            for page in [Page::Rates, Page::Throttle, Page::Camera] {
                self.validate_page(page, &mut defaults);
            }
        }
        self.choose(selected);
        self.location = self.place() as u8;
        self.start = self.place().valid_start(self.start);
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
    Depart(u8),
    Saved,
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

    fn items(self, s: &Settings) -> &'static [Item] {
        use Axis::{Pitch, Roll, Yaw};
        match self {
            Self::Home => &[
                Play,
                Open(Self::Worlds),
                Open(Self::Drones),
                Open(Self::Weather),
                Open(Self::Settings),
                Open(Self::Help),
                Quit,
            ],
            Self::Drones => {
                #[expect(
                    clippy::indexing_slicing,
                    reason = "The compiler checks both bounds while evaluating FLEET"
                )]
                const FLEET: [Item; Drone::ALL.len() + 1] = {
                    let mut items = [Back; Drone::ALL.len() + 1];
                    let mut i = 0;
                    while i < Drone::ALL.len() {
                        items[i] = Aircraft(Drone::ALL[i]);
                        i += 1;
                    }
                    items
                };
                &FLEET
            }
            Self::Parameters => &[
                Open(Self::Throttle),
                Open(Self::Rates),
                Open(Self::Camera),
                Open(Self::ResetDrone),
                Back,
            ],
            Self::Worlds => &[
                Open(Self::Launch(Place::Varvet)),
                Open(Self::Launch(Place::Appelbacken)),
                Open(Self::Launch(Place::Skaret)),
                Open(Self::Launch(Place::Koket)),
                Open(Self::Launch(Place::Blueprint)),
                Back,
            ],
            Self::Launch(place) => match (place, s.saved(place)) {
                (Place::Appelbacken, Some(_)) => &[
                    Depart(0),
                    Depart(1),
                    Depart(2),
                    Depart(3),
                    Depart(4),
                    Saved,
                    Back,
                ],
                (Place::Appelbacken, None) => {
                    &[Depart(0), Depart(1), Depart(2), Depart(3), Depart(4), Back]
                }
                (_, Some(_)) => &[Depart(0), Depart(1), Depart(2), Saved, Back],
                (_, None) => &[Depart(0), Depart(1), Depart(2), Back],
            },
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
        }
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
    fn row(self, mut s: Settings, started: bool, status: Status) -> Row {
        if let Adjust(control) = self {
            return control.bind(&mut s).row();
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
        mut s: Settings,
        started: bool,
        status: Status,
    ) -> (&'static str, &'static str) {
        match self {
            Adjust(control) => (control.bind(&mut s).name, ""),
            Toggle(switch) => {
                let drone = s.drone();
                let (name, toggle) = switch.bind(&mut s, drone);
                (name, if *toggle { "On" } else { "Off" })
            }
            Aircraft(drone) => (drone.name(), if drone == s.drone() { "✓" } else { "" }),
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
        if let Page::Launch(place) = self.page {
            s.location = place as u8;
        }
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
            | Depart(_)
            | Saved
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
            | Note(_, _) => (item.labels(s, started, self.recording).0, None),
        }
    }

    fn current(&self, s: &Settings) -> Item {
        self.page
            .items(s)
            .get(self.selected)
            .copied()
            .unwrap_or(Back)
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
        if matches!(self.page.items(s).get(row), Some(Note(..))) {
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
        let items = self.page.items(&s).get(rows.clone()).unwrap_or_default();
        if let Page::Launch(p) = self.page {
            s.location = p as u8;
        }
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
            rows: items
                .iter()
                .map(|i| i.row(s, started, self.recording))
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
                    .iter()
                    .position(|v| matches!(v, Open(p) if *p == self.page))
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
mod tests {
    use super::*;
    use controls::{A, B, DOWN, LEFT, RIGHT, UP};

    #[test]
    fn developer_is_hidden_and_direction_repeat_cannot_trigger_capture() {
        let mut menu = Menu::default();
        let mut s = Settings::default();
        assert!(
            !menu
                .panel(s, false)
                .rows
                .iter()
                .any(|row| row.name == "Developer")
        );
        for page in [Page::Home, Page::Settings, Page::Input, Page::Display] {
            assert!(
                !page
                    .items(&s)
                    .iter()
                    .any(|item| matches!(item, Record | Microphone | Toggle(Switch::Debug)))
            );
        }
        for key in [LEFT, LEFT, RIGHT] {
            assert!(matches!(menu.handle(key, &mut s, None), Action::Stay));
        }
        assert!(menu.page == Page::Developer);
        assert!(matches!(
            menu.handle(A, &mut s, None),
            Action::ToggleRecording
        ));
        menu.handle(DOWN, &mut s, None);
        assert!(matches!(menu.handle(A, &mut s, None), Action::ToggleMic));
        menu.handle(DOWN, &mut s, None);
        menu.handle(RIGHT, &mut s, None);
        assert!(s.debug);
        menu.handle(B, &mut s, None);
        assert!(menu.page == Page::Home);
        assert_eq!(menu.selected, 0);
    }

    #[test]
    fn daylight_uses_the_same_range_for_pointer_keys_and_saved_settings()
    -> Result<(), serde::de::value::Error> {
        let saved = serde::de::value::MapDeserializer::new([("wind", 0.21_f32)].into_iter());
        let mut settings = Settings::deserialize(saved)?;
        assert_eq!(settings.time(), TimeOfDay::AFTERNOON);
        let mut menu = Menu::default();
        for key in [DOWN, DOWN, DOWN, A, RIGHT] {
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
        for key in [DOWN, DOWN, DOWN, A, DOWN, RIGHT, DOWN, LEFT] {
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
    fn migrating_the_room_forgets_only_its_obsolete_coordinates() {
        let old = Some(([25., 0., 12.], 0.3));
        let mut settings = Settings {
            location: Place::Koket as u8,
            start: 2,
            world_revision: 0,
            spawn: old,
            saved_starts: [old; Place::ALL.len()],
            ..Settings::default()
        };
        settings.validate();
        assert_eq!(settings.start, 0);
        assert_eq!(settings.saved(Place::Koket), None);
        assert_eq!(settings.saved(Place::Skaret), old);
        let shelf = Some(([0., 0., 0.45], 0.));
        settings.save_position(shelf);
        settings.validate();
        assert_eq!(settings.saved(Place::Koket), shelf);
    }

    #[test]
    fn orchard_starts_reach_both_ends_of_the_valley() {
        let mut settings = Settings::default();
        let mut menu = Menu {
            page: Page::Launch(Place::Appelbacken),
            ..Menu::default()
        };
        let labels = ["Barn", "Orchard", "Circuit", "Woodland", "Mill bridge"];
        for (index, label) in (0u8..).zip(labels) {
            menu.selected = usize::from(index);
            let rows = menu.panel(settings, false).rows;
            assert_eq!(rows.get(menu.selected).map(|row| row.name), Some(label));
            assert!(matches!(
                menu.handle(A, &mut settings, None),
                Action::Depart
            ));
            settings.validate();
            assert_eq!(settings.start, index);
            assert_eq!(settings.place(), Place::Appelbacken);
        }
        settings.launch(Place::Varvet, 4);
        assert!(usize::from(settings.start) < Place::Varvet.starts().len());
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
        let [roll, pitch, yaw] = settings.profile().rates;
        for key in [DOWN, DOWN, A, RIGHT, A, DOWN, A, DOWN, RIGHT] {
            menu.handle(key, &mut settings, None);
        }
        assert_eq!(settings.tune().rates, [roll, pitch + 25., yaw]);
        let row = menu
            .current(&settings)
            .row(settings, true, Status::default());
        assert_eq!(row.name, "Pitch");
        assert_eq!(row.value, format!("{:.0}°/s", pitch + 25.));
        for _ in 0..60 {
            menu.handle(LEFT, &mut settings, None);
        }
        assert_eq!(settings.tune().rates, [roll, 300., yaw]);
        assert_eq!(
            menu.current(&settings)
                .row(settings, true, Status::default())
                .progress,
            Some(0.)
        );
    }

    #[test]
    fn tuning_is_available_on_each_row_and_reset_is_scoped_to_one_aircraft() {
        let mut settings = Settings::default();
        let mut menu = Menu::default();
        settings.calibration.deadzone = 0.13;
        settings.profile_mut().camera.tilt = 38.;
        let outdoor = *settings.profile();
        for key in [DOWN, DOWN, A, DOWN] {
            menu.handle(key, &mut settings, None);
        }
        assert_eq!(menu.preview(&settings), Some(Drone::Whoop));
        assert!(settings.profile() == &outdoor);
        assert!(matches!(
            menu.handle(A, &mut settings, None),
            Action::SelectDrone
        ));
        for key in [RIGHT, A, A, LEFT, DOWN, LEFT, DOWN, RIGHT] {
            menu.handle(key, &mut settings, None);
            assert_eq!(menu.preview(&settings), Some(Drone::Whoop));
        }
        assert!(matches!(menu.current(&settings), Adjust(Precision)));
        assert!((settings.tune().throttle_mid - 0.43).abs() < 1e-5);
        assert!((settings.tune().throttle_expo - 0.79).abs() < 1e-5);
        assert!((settings.profile().precision - 0.4).abs() < 1e-5);
        for key in [B, DOWN, A, LEFT, B, DOWN, A, DOWN, RIGHT, B] {
            menu.handle(key, &mut settings, None);
        }
        assert_eq!(settings.profile().camera.tilt, 9.);
        assert_eq!(
            settings.tune().rates[0],
            Tune::for_drone(Drone::Whoop).rates[0] - 25.
        );
        let adjusted = *settings.profile();

        for key in [DOWN, A, A] {
            menu.handle(key, &mut settings, None);
        }
        assert!(settings.profile() == &adjusted);
        for key in [A, DOWN, A] {
            menu.handle(key, &mut settings, None);
        }
        assert!(settings.profile() == &Profile::new(Drone::Whoop));
        assert_eq!(settings.calibration.deadzone, 0.13);
        for key in [B, LEFT, UP, A] {
            menu.handle(key, &mut settings, None);
        }
        assert!(settings.profile() == &outdoor);
        assert_eq!(settings.calibration.deadzone, 0.13);
    }

    #[test]
    fn parameters_never_select_the_aircraft_under_edit() {
        let mut menu = Menu::default();
        let mut s = Settings::default();
        let original = *s.profile();
        for key in [DOWN, DOWN, A, DOWN, RIGHT] {
            menu.handle(key, &mut s, None);
        }
        let picker = menu.panel(s, false);
        assert_eq!(picker.rows.len(), Drone::ALL.len() + 1);
        assert!(matches!(
            picker.layout,
            Layout::Picker {
                parameters: true,
                ..
            }
        ));
        assert_eq!(picker.rows.first().map(|r| r.value.as_str()), Some("✓"));
        for key in [A, DOWN, A, RIGHT, B, DOWN, A, A, B, B] {
            assert!(matches!(menu.handle(key, &mut s, None), Action::Stay));
            assert_eq!(menu.preview(&s), Some(Drone::Whoop));
            assert_eq!(s.drone(), Drone::Freestyle);
            assert!(s.profile() == &original);
        }
        assert!(menu.page == Page::Drones);
        assert_eq!(menu.selected, 1);
        assert_eq!(menu.tuning, Some(Drone::Whoop));
        menu.handle(LEFT, &mut s, None);
        assert!(matches!(menu.handle(A, &mut s, None), Action::SelectDrone));
        assert_eq!(
            s.profile().rates[0],
            Tune::for_drone(Drone::Whoop).rates[0] + 25.
        );
        assert!(s.profile().camera.chase);
    }

    #[test]
    fn clicking_the_square_and_dragging_edits_only_that_rows_profile() {
        let mut menu = Menu {
            page: Page::Drones,
            ..Menu::default()
        };
        let mut s = Settings::default();
        let original = s.tune().throttle_mid;
        let (drag, click) = menu.press(&s, [251., 245.]);
        assert!(!drag && click == A);
        menu.handle(click, &mut s, None);
        assert_eq!(menu.panel(s, false).title, Drone::Scout.name());
        menu.handle(A, &mut s, None);
        assert!(menu.press(&s, [186., 133.]).0);
        menu.drag(&mut s, 171.);
        assert_eq!(s.tune().throttle_mid, original);
        assert_eq!(
            s.fleet.get_mut(Drone::Scout).throttle_mid,
            Tune::MID_RANGE.0
        );
        for key in [B, B] {
            menu.handle(key, &mut s, None);
        }
        let (_, click) = menu.press(&s, [94., 245.]);
        assert!(matches!(
            menu.handle(click, &mut s, None),
            Action::SelectDrone
        ));
        assert_eq!(s.drone(), Drone::Scout);
    }

    #[test]
    fn restore_opens_on_back_and_requires_explicit_confirmation() {
        let mut menu = Menu::default();
        let mut changed = Settings {
            spawn: Some(([5., 4., 1.], 0.3)),
            hud: false,
            motors: 0.,
            ..Settings::default()
        };
        changed.profile_mut().expo = [0.2; 3];
        let mut settings = changed;
        for key in [DOWN, DOWN, DOWN, DOWN, A, UP, UP, A, A] {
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
        for key in [DOWN, DOWN, DOWN, DOWN, A, DOWN, A, UP, UP] {
            menu.handle(key, &mut settings, None);
        }
        assert_eq!(
            menu.current(&settings)
                .row(settings, true, Status::default())
                .name,
            "Ambience"
        );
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
        let mut settings = Settings::default();
        settings.profile_mut().rates = [1., f32::NAN, 9999.];
        settings.profile_mut().camera.tilt = 90.;
        settings.validate();
        let [_, pitch, _] = Tune::default().rates;
        assert_eq!(settings.profile().rates, [300., pitch, 1500.]);
        assert_eq!(settings.profile().camera.tilt, 65.);
        quick_camera(&mut settings, UP);
        assert_eq!(settings.profile().camera.tilt, 65.);
        quick_camera(&mut settings, DOWN);
        assert_eq!(settings.profile().camera.tilt, 64.);
    }
}
