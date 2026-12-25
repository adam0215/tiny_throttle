//! A switch replaces all of the current location's data together. The GPU
//! only sees the result of the final command in a batch, including on load.
use super::{Angle, Bake, Camera, History, Placement, Preview, Subject, WORLD_CENTER, Workspace};
use glam::{Vec3, vec3};
use std::f32::consts::PI;
use tiny_throttle::world::{Place, StudioSettings};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Draft {
    pub(super) settings: StudioSettings,
    pub(super) probes: [[f32; 4]; 6],
    pub(super) probe: usize,
    pub(super) placement: Placement,
    pub(super) history: History,
    pub(super) camera: Camera,
    pub(super) launch: usize,
    pub(super) time: f32,
}

impl Draft {
    fn new(place: Place) -> Self {
        Self {
            settings: place.lighting(),
            probes: place.probes(),
            probe: 0,
            placement: Placement::default(),
            history: History::default(),
            camera: overview(place, Angle::ThreeQuarter),
            launch: 0,
            time: 0.,
        }
    }
}

pub(super) fn overview(place: Place, angle: Angle) -> Camera {
    let mut camera = Camera::preset(angle, Subject::World);
    let at = match place {
        Place::Blueprint => return camera,
        Place::Varvet => vec3(-37., 9., 10.),
        Place::Appelbacken => vec3(-4., -1., 28.),
        Place::Koket => vec3(-2.78, -2.72, 1.47),
        Place::Skaret => vec3(-15., 3., 3.),
    };
    camera.focus = at - WORLD_CENTER;
    if angle == Angle::ThreeQuarter {
        let (yaw, elevation) = match place {
            Place::Varvet => (-145_f32, 29_f32),
            Place::Appelbacken => (-151., 28.),
            Place::Koket => (-141., 3.),
            Place::Skaret => (-117., 19.),
            Place::Blueprint => unreachable!(),
        };
        camera.yaw = yaw.to_radians();
        camera.elevation = elevation.to_radians();
    }
    if place == Place::Koket {
        camera.free = true;
        camera.focus -= camera.direction() * super::DISTANCE;
    }
    camera
}

impl Preview {
    pub(super) fn snapshot(&self) -> Draft {
        Draft {
            settings: self.settings,
            probes: self.probes,
            probe: self.probe,
            placement: self.placement,
            history: self.history,
            camera: if self.subject() == Subject::World {
                self.camera
            } else {
                self.world
            },
            launch: self.launch,
            time: self.time,
        }
    }

    pub(crate) fn set_world(&mut self, place: Place) {
        if self.settings.place == place {
            return;
        }
        let current = self.snapshot();
        if let Some(slot) = self.drafts.get_mut(self.settings.place as usize) {
            *slot = Some(current);
        }
        let next = self
            .drafts
            .get_mut(place as usize)
            .and_then(Option::take)
            .unwrap_or_else(|| Draft::new(place));
        self.settings = next.settings;
        self.splash = None;
        self.probes = next.probes;
        self.probe = next.probe;
        self.placement = next.placement;
        self.history = next.history;
        self.world = next.camera;
        self.launch = next.launch;
        self.gallery_page = 0;
        self.time = next.time;
        if self.subject() == Subject::World {
            self.camera = self.world;
        }
        self.stop_tour();
        self.reference = None;
        self.showing_a = false;
        self.bake = Some(Bake::Quick);
    }

    pub(crate) fn next_world(&mut self) {
        let index = (self.settings.place as usize + 1) % Place::ALL.len();
        if let Some(&next) = Place::ALL.get(index) {
            self.set_world(next);
        }
    }

    pub(crate) fn shot(&mut self, shot: tiny_throttle::world::Shot) {
        let (_, eye, target, fov) = shot;
        let eye = Vec3::from_array(eye);
        let back = eye - Vec3::from_array(target);
        self.stop_tour();
        if self.subject() != Subject::World {
            self.switch(Workspace::World, self.sample);
        }
        self.camera.zoom = (0.52_f32).tan() / (fov * 0.5).tan();
        self.point(
            eye,
            back.y.atan2(back.x),
            back.z.atan2(back.truncate().length()),
        );
        self.splash = if shot.0 == "splash" {
            let site = tiny_throttle::world::TestSite::for_place(self.settings.place);
            tiny_throttle::world::Splash::rehearsal(shot, site.course())
        } else {
            None
        };
        self.time = self.splash.map_or(4., |hit| hit.preview_time());
    }

    pub(crate) fn launch_title(&self) -> &'static str {
        self.settings
            .place
            .launch_names()
            .get(self.launch)
            .copied()
            .unwrap_or("Start")
    }

    pub(crate) fn go_to_start(&mut self, index: usize) -> Result<(), String> {
        let count = self.settings.place.starts().len();
        if index >= count {
            return Err(format!("Expected a launch point from 1 to {count}"));
        }
        if self.subject() != Subject::World {
            self.switch(Workspace::World, self.sample);
        }
        self.stop_tour();
        self.launch = index;
        self.camera.zoom = 1.;
        self.seek(0.);
        Ok(())
    }

    pub(crate) fn stop_tour(&mut self) {
        self.playing = false;
    }

    pub(crate) fn play(&mut self, run: bool) {
        if run {
            if self.subject() != Subject::World {
                self.switch(Workspace::World, self.sample);
            }
            if self.time >= LENGTH {
                self.time = 0.;
            }
            self.seek(self.time);
        }
        self.playing = run;
    }

    /// The same open lanes used in the map regression sweeps. Use seconds,
    /// not frame count, for reproducible material and lighting comparisons.
    pub(crate) fn seek(&mut self, seconds: f32) {
        self.splash = None;
        if self.subject() != Subject::World {
            self.switch(Workspace::World, self.sample);
        }
        self.time = seconds.clamp(0., LENGTH);
        let t = self.time / LENGTH;
        let eye = route(self.settings.place, self.launch, t);
        let ahead = route(self.settings.place, self.launch, t + 0.018) - eye;
        let elevation = -ahead.z.atan2(ahead.truncate().length());
        self.point(eye, PI + ahead.y.atan2(ahead.x), elevation);
    }

    pub(crate) fn add_at(&mut self, ground: Vec3) -> Result<(), String> {
        self.placement.add(&mut self.history, ground.x, ground.y)?;
        if let Some(obj) = self.placement.selected_mut() {
            obj.bounds[2] += ground.z;
        }
        Ok(())
    }

    pub(crate) fn add_near_view(&mut self) {
        let offset = self.placement.objects().len() as f32;
        let [x, y, z] = self
            .settings
            .place
            .starts()
            .get(self.launch)
            .copied()
            .unwrap_or_default();
        let anchor = vec3(x, y, z);
        let mut point = anchor + vec3(4. + 4. * (offset % 8.), 4. + 4. * (offset / 8.).floor(), 0.);
        if self.settings.place != Place::Blueprint {
            point.z += self.settings.place.ground(point.x, point.y).max(0.)
                - self.settings.place.ground(x, y).max(0.);
        }
        let _ = self.add_at(point);
    }
}

pub(super) const LENGTH: f32 = 12.;

fn route(place: Place, launch: usize, progress: f32) -> Vec3 {
    if place == Place::Appelbacken
        && launch == 3
        && let Some(path) = tiny_throttle::world::orchard_line("ride")
    {
        return path(1. - progress);
    }
    let start = place.starts().get(launch).copied().unwrap_or_default();
    let [x, y, z] = start;
    let stops: &[f32] = match place {
        Place::Blueprint => &[64., 26., 30.],
        Place::Varvet => &[117., 86., 106., -102.],
        Place::Appelbacken => &[40., -1., 14., x, 107.],
        Place::Koket => &[3.5, 3.42, 3.4],
        Place::Skaret => &[76., 80., 71.],
    };
    let end = stops.get(launch).copied().unwrap_or(x);
    let at = x + (end - x) * progress;
    let alt = match (place, launch) {
        (Place::Blueprint, 1) => {
            let t = ((at + 16.) / 15.).clamp(0., 1.);
            4.6 - 2.6 * t * t * (3. - 2. * t)
        }
        (Place::Appelbacken, 1) => place.ground(at, y) + 1.65,
        (Place::Koket, _) => 1.40,
        (Place::Skaret, 0) => {
            let t = ((at + 62.75) / 9.5).clamp(0., 1.);
            2.43 - (2.43 - 0.74) * t * t * (3. - 2. * t)
        }
        (Place::Varvet, 2) => 6.,
        _ => z + 1.04,
    };
    vec3(at, y, alt)
}
