//! Saved pilot preferences, migration and validation against the menu ranges.
use super::{
    Drone,
    Item::Adjust,
    Page, Place, Tune,
    fleet::{Fleet, Profile},
};
use crate::{controls::Calibration, world::TimeOfDay};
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

    pub(super) fn saved(&self, place: Place) -> Spawn {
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

    // Older files stored only the active spawn. Preserve that position
    // before leaving a world, choosing a named pad or falling back to one.
    fn release_spawn(&mut self) {
        if let Some(position) = self.spawn.take()
            && let Some(slot) = self.saved_starts.get_mut(usize::from(self.location))
        {
            *slot = Some(position);
        }
    }

    /// Keep the saved slot available for a smaller aircraft or a lower wave.
    pub(crate) fn reject_obstructed_spawn(&mut self, course: frottle_flight::Course<'_>) -> bool {
        if let Some((position, yaw)) = self.spawn
            && !course.can_launch(self.drone(), position, yaw)
        {
            self.release_spawn();
            return true;
        }
        false
    }

    pub(crate) fn launch(&mut self, place: Place, start: u8) {
        self.release_spawn();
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
