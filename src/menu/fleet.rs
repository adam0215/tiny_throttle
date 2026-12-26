//! Runtime slots use the catalogue's dense enum. Saved profiles use durable
//! aircraft IDs, independent of both menu order and enum discriminants.
use super::{Drone, Tune};
use crate::camera::Camera;
use serde::{Deserialize, Serialize, Serializer};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Profile {
    pub rates: [f32; 3],
    pub center: [f32; 3],
    pub expo: [f32; 3],
    pub throttle_mid: f32,
    pub throttle_expo: f32,
    pub precision: f32,
    pub camera: Camera,
}

impl Profile {
    pub(super) fn new(drone: Drone) -> Self {
        let t = Tune::for_drone(drone);
        let camera = match drone {
            Drone::Freestyle => Camera::default(),
            Drone::Whoop | Drone::Scout => Camera {
                tilt: if drone == Drone::Scout { 3. } else { 8. },
                distance: 0.5,
                ..Camera::default()
            },
        };
        Self {
            rates: t.rates,
            center: t.center,
            expo: t.expo,
            throttle_mid: t.throttle_mid,
            throttle_expo: t.throttle_expo,
            precision: if drone == Drone::Scout { 0.50 } else { 0.35 },
            camera,
        }
    }

    pub(super) fn tune(&self, drone: Drone) -> Tune {
        Tune {
            rates: self.rates,
            center: self.center,
            expo: self.expo,
            throttle_mid: self.throttle_mid,
            throttle_expo: self.throttle_expo,
            ..Tune::for_drone(drone)
        }
    }
}

impl Default for Profile {
    fn default() -> Self {
        Self::new(Drone::default())
    }
}

type Slots = [Profile; Drone::ALL.len()];

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "Saved")]
pub(crate) struct Fleet {
    tuning_revision: u8,
    #[serde(serialize_with = "save_drone")]
    pub(super) drone: Drone,
    #[serde(serialize_with = "save_profiles")]
    profiles: Slots,
}

impl Default for Fleet {
    fn default() -> Self {
        let mut fleet = Self {
            tuning_revision: 1,
            drone: Drone::default(),
            profiles: [Profile::default(); Drone::ALL.len()],
        };
        for &drone in Drone::ALL {
            *fleet.get_mut(drone) = Profile::new(drone);
        }
        fleet
    }
}

#[expect(
    clippy::indexing_slicing,
    reason = "Drone is dense and has one slot per variant"
)]
impl Fleet {
    pub(super) fn current(&self) -> &Profile {
        &self.profiles[self.drone as usize]
    }

    pub(super) fn get_mut(&mut self, drone: Drone) -> &mut Profile {
        &mut self.profiles[drone as usize]
    }
}

fn save_drone<S: Serializer>(drone: &Drone, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(drone.id())
}

fn save_profiles<S: Serializer>(slots: &Slots, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_map(
        Drone::ALL
            .iter()
            .filter_map(|&d| slots.get(d as usize).map(|p| (d.id(), p))),
    )
}

#[derive(Deserialize)]
struct Saved {
    #[serde(default)]
    tuning_revision: u8,
    #[serde(default)]
    drone: String,
    profiles: Option<BTreeMap<String, Profile>>,
    #[serde(flatten)]
    legacy: Profile,
}

impl From<Saved> for Fleet {
    fn from(saved: Saved) -> Self {
        let mut fleet = Self {
            drone: Drone::from_id(&saved.drone).unwrap_or_default(),
            ..Self::default()
        };
        if let Some(profiles) = saved.profiles {
            for (id, mut profile) in profiles {
                if let Some(drone) = Drone::from_id(&id) {
                    if saved.tuning_revision == 0 && drone == Drone::Whoop {
                        // Only the original sport preset gets the new top end.
                        // Keep any hand-tuned axis and all camera adjustments.
                        let new = Profile::new(drone);
                        if profile.rates == [850., 850., 650.] {
                            profile.rates = new.rates;
                        }
                        if profile.expo == [0.83, 0.83, 0.75] {
                            profile.expo = new.expo;
                        }
                    }
                    *fleet.get_mut(drone) = profile;
                }
            }
            return fleet;
        }

        // Old saves had a single curve. Retain the pilot's changes, but
        // upgrade untouched values to the selected aircraft's new defaults.
        let old = saved.legacy;
        let mut defaults = Profile::default();
        if fleet.drone == Drone::Whoop {
            defaults.camera.tilt = 14.;
            defaults.camera.distance = 0.5;
        }
        let profile = fleet.get_mut(fleet.drone);
        let migrate = |value, before, after| if value == before { after } else { value };
        let axes = |values: [f32; 3], before: [f32; 3], mut after: [f32; 3]| {
            for ((target, value), default) in after.iter_mut().zip(values).zip(before) {
                *target = migrate(value, default, *target);
            }
            after
        };

        profile.rates = axes(old.rates, defaults.rates, profile.rates);
        profile.center = axes(old.center, defaults.center, profile.center);
        profile.expo = axes(old.expo, defaults.expo, profile.expo);
        profile.throttle_mid = migrate(
            old.throttle_mid,
            defaults.throttle_mid,
            profile.throttle_mid,
        );
        profile.throttle_expo = migrate(
            old.throttle_expo,
            defaults.throttle_expo,
            profile.throttle_expo,
        );
        profile.camera = Camera {
            tilt: migrate(old.camera.tilt, defaults.camera.tilt, profile.camera.tilt),
            distance: migrate(
                old.camera.distance,
                defaults.camera.distance,
                profile.camera.distance,
            ),
            ..old.camera
        };
        // The global curves originally belonged to the five-inch quad.
        if fleet.drone != Drone::Freestyle {
            *fleet.get_mut(Drone::Freestyle) = Profile {
                camera: Camera::default(),
                ..old
            };
        }
        fleet
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Settings;
    use frottle_workers::Store;

    #[test]
    fn migrate_one_global_curve_and_round_trip_distinct_profiles() -> Result<(), crate::Error> {
        #[derive(Default, Deserialize, Serialize)]
        struct LegacyPad {
            precision: f32,
            deadzone: f32,
        }

        #[derive(Default, Deserialize, Serialize)]
        struct Legacy {
            drone: String,
            camera: Camera,
            center: [f32; 3],
            expo: [f32; 3],
            throttle_mid: f32,
            throttle_expo: f32,
            calibration: LegacyPad,
        }

        let dir = std::env::temp_dir();
        let db = dir.join(format!("tt-profile-{}.sqlite", std::process::id()));
        let (mut store, _) = Store::<Legacy>::open_at(db.clone())?;
        store.update(Legacy {
            drone: Drone::Whoop.id().into(),
            camera: Camera {
                tilt: 14.,
                distance: 0.5,
                ..Camera::default()
            },
            center: [120., 120., 100.],
            expo: [0.45, 0.65, 0.40],
            throttle_mid: 0.30,
            throttle_expo: 0.25,
            calibration: LegacyPad {
                precision: 0.55,
                deadzone: 0.12,
            },
        });
        store.finish()?;

        let (mut store, mut pilot) = Store::<Settings>::open_at(db.clone())?;
        pilot.validate();
        let mut indoor = Profile::new(Drone::Whoop);
        indoor.precision = 0.55;
        indoor.expo[1] = 0.65;
        assert_eq!(pilot.drone(), Drone::Whoop);
        assert!(pilot.profile() == &indoor);
        assert_eq!(pilot.calibration.deadzone, 0.12);

        pilot.profile_mut().throttle_expo = 0.63;
        pilot.profile_mut().precision = 0.7;
        pilot.choose(Drone::Freestyle);
        assert_eq!(pilot.profile().expo, [0.45, 0.65, 0.40]);
        assert_eq!(pilot.profile().camera.distance, 1.6);
        pilot.profile_mut().camera.tilt = 34.;
        pilot.profile_mut().rates = [650., 650., 450.];
        store.update(pilot);
        store.finish()?;

        let (store, mut loaded) = Store::<Settings>::open_at(db.clone())?;
        store.finish()?;
        std::fs::remove_file(db)?;
        loaded.validate();
        assert!(pilot == loaded);
        loaded.choose(Drone::Whoop);
        assert_eq!(loaded.profile().camera.tilt, 8.);
        assert_eq!(loaded.profile().precision, 0.7);
        assert_eq!(loaded.tune().throttle_expo, 0.63);
        assert_eq!(loaded.calibration.deadzone, 0.12);
        Ok(())
    }

    #[test]
    fn the_sport_update_only_upgrades_the_original_defaults_once() {
        let mut old = Profile::new(Drone::Whoop);
        old.rates = [850., 850., 650.];
        old.expo = [0.83, 0.83, 0.75];
        old.camera.tilt = 12.;
        let load = |tuning_revision, profile| {
            Fleet::from(Saved {
                tuning_revision,
                drone: Drone::Whoop.id().into(),
                profiles: Some(BTreeMap::from([(Drone::Whoop.id().into(), profile)])),
                legacy: Profile::default(),
            })
        };
        let current = load(0, old);
        let defaults = Profile::new(Drone::Whoop);
        assert_eq!(current.current().rates, defaults.rates);
        assert_eq!(current.current().expo, defaults.expo);
        assert_eq!(current.current().camera.tilt, 12.);
        assert!(load(1, old).current() == &old);
        old.rates[0] = 540.;
        old.expo[1] = 0.53;
        assert!(load(0, old).current() == &old);
    }

    #[test]
    fn saved_ids_ignore_order_and_missing_models_use_their_own_defaults() {
        let custom = Profile {
            throttle_expo: 0.42,
            ..Profile::default()
        };
        let saved = Saved {
            tuning_revision: 1,
            drone: "retired".into(),
            profiles: Some(BTreeMap::from([
                ("retired".into(), Profile::default()),
                (Drone::Freestyle.id().into(), custom),
            ])),
            legacy: Profile::default(),
        };
        let mut fleet = Fleet::from(saved);
        assert_eq!(fleet.drone, Drone::default());
        assert!(fleet.current() == &custom);
        fleet.drone = Drone::Whoop;
        assert!(fleet.current() == &Profile::new(Drone::Whoop));
    }
}
