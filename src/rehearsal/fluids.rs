//! Skäret, fixed 60 Hz takes. The close passes use the full renderer. Only
//! the drops run flight dynamics. Keep the HUD lap separate.
use super::{Error, Place, locations::camera};
use crate::camera::{Camera, Pose, Rig};
use frottle_flight::{Body, Input, Quad, Tune};
use glam::{Mat4, Quat, Vec3, vec3};
use tiny_throttle::world::{FlightScene, Splash, View, World};

fn hover() -> f32 {
    let model = frottle_flight::Drone::Freestyle;
    (0.25 * model.mass_kg() * frottle_flight::GRAVITY / model.static_thrust_n(1.)).sqrt()
}

fn shot(eye: Vec3, aim: Vec3, fov: f32, time: f32) -> View {
    let mut view = camera(("water", eye.into(), aim.into(), fov), time);
    view.wind = [1.57, 0.84];
    view.body = Mat4::from_translation(vec3(0., 0., -50.));
    view
}

fn harbour(t: f32) -> View {
    if t < 3.8 {
        shot(
            vec3(-59. + t * 0.52, -9. + 0.19 * t, 0.21),
            vec3(-38., -5., 1.61),
            0.73,
            t + 4.,
        )
    } else if t < 7.4 {
        let s = t - 3.8;
        shot(
            vec3(-48. + s * 0.64, -0.51, 0.57),
            vec3(-43. + s * 0.53, -1.23, 0.06),
            0.72,
            t + 4.,
        )
    } else {
        let s = t - 7.4;
        shot(
            vec3(-34.69 + 0.46 * s, -14.38, 1.12 + 0.21 * s),
            vec3(-31.23, -9.59, 0.32),
            0.66,
            t + 4.,
        )
    }
}

fn breakers(t: f32) -> View {
    if t < 3.75 {
        let s = t - 1.8;
        shot(
            vec3(-61.35 - 0.51 * s, -21.96, 1.08 + 0.09 * s),
            vec3(-64.59, -18.48, -0.16),
            0.76,
            t + 3.2,
        )
    } else if t < 7.6 {
        let s = t - 5.7;
        shot(
            vec3(-53.13 + 0.48 * s, -25.72, 0.46),
            vec3(-52., -23., 0.38),
            0.68,
            t + 3.2,
        )
    } else {
        let s = t - 9.3;
        shot(
            vec3(59.68 + 0.61 * s, -36.11, 0.58 + 0.07 * s),
            vec3(53.08, -31.93, 0.19),
            0.72,
            t + 3.2,
        )
    }
}

fn chimney(source: Vec3, t: f32, active: bool) -> View {
    let mut scene = shot(
        source + vec3(1.19, -3.76, 2.11),
        source + vec3(0.57, 0., 1.15),
        0.704,
        t,
    );
    if active {
        let x = (t - 6.1) * 1.32;
        let p = source
            + vec3(
                x,
                0.16 * (1.7 * x - 0.75).cos(),
                1.46 + 0.075 * (t * 2.7).sin(),
            );
        scene.body = Mat4::from_translation(p) * Mat4::from_rotation_y(0.115);
        scene.rpm = [1.035 * hover(); 4];
    }
    scene
}

const MARK: Vec3 = vec3(-52., -23., 0.);

fn crossing(t: f32) -> View {
    shot(
        MARK + vec3(-0.15, -3.08, 0.78),
        MARK + vec3(0., -0.78, 0.066),
        0.68,
        t,
    )
}

// Centre post under the first shed, including the rotation about its sill.
const PILE: Vec3 = vec3(-50.382, -5.428, 0.);

// Ordinary wind and swell, with neither wave paddles nor rotor wash.
// Track the wet seam from low enough to see the returning front in relief.
fn waterline(t: f32) -> View {
    if t < 5.5 {
        let s = t - 2.75;
        shot(
            PILE + vec3(0.82 - 0.156 * s, -1.03 - 0.082 * s, 0.235 - 0.026 * s),
            PILE + vec3(-0.09, -0.07, 0.063),
            0.58,
            t + 3.2,
        )
    } else {
        let s = t - 8.25;
        shot(
            vec3(-61.27 - 0.32 * s, -20.48, 0.42 - 0.071 * s),
            vec3(-62.67 - 0.10 * s, -18.49, 0.044),
            0.5,
            t + 3.2,
        )
    }
}

fn piling(t: f32) -> View {
    if t < 4.65 {
        shot(
            PILE + vec3(-1.48, -1.35, 0.47),
            PILE + vec3(0.26, -0.07, 0.126),
            0.72,
            t,
        )
    } else {
        shot(
            PILE + vec3(0.87, -0.96, 0.22),
            PILE + vec3(-0.15, -0.05, 0.052),
            0.66,
            t,
        )
    }
}

const TENDER: Vec3 = vec3(-49.461, -12.254, 0.);

fn tender(t: f32) -> View {
    if t < 5. {
        shot(
            TENDER + vec3(-3.16, -0.97, 0.51),
            TENDER + vec3(0., -0.18, 0.24),
            0.84,
            t,
        )
    } else {
        shot(
            TENDER + vec3(-1.83, -2.61, 1.14),
            TENDER + vec3(-0.41, -0.73, 0.07),
            0.72,
            t,
        )
    }
}

fn rotors(t: f32) -> View {
    // A close controlled descent in open water, followed by a low
    // lateral pass and a climb. Keep the focus on the departing rings.
    let origin = MARK + vec3(-1.28, -2.36, 0.);
    let down = ((t - 0.92) / 3.42).clamp(0., 1.);
    let slide = ((t - 4.12) / 3.4).clamp(0., 1.);
    let rise = (t - 7.47).max(0.);
    let x = -0.28 + 0.32 * down + 0.39 * slide * slide;
    let z = 0.121 + 0.43 * (1. - down).powi(2) + 0.023 * (t * 3.43).cos() + 0.79 * rise * rise;
    let mut scene = shot(
        origin + vec3(-0.74 + t * 0.052, -1.32, 0.51),
        origin + vec3(0., 0.08, 0.092),
        0.61,
        t,
    );
    scene.body = Mat4::from_translation(origin + vec3(x, 0.11 * (1.72 * t).cos(), z))
        * Mat4::from_rotation_z(1.02 + 0.29 * t)
        * Mat4::from_rotation_y(0.05 * (2.31 * t).cos());
    let lift = if rise > 0. {
        1.09
    } else {
        1. - 0.015 * (t * 3.43).cos()
    };
    scene.rpm = [lift * hover(); 4];
    scene
}

fn buoy(t: f32) -> View {
    // Sweep past a buoy, linger near its windward waterline, then climb.
    // Leave the camera fixed to show the waves continuing without pressure.
    let mark = MARK;
    let mut scene = shot(
        mark + vec3(-0.74, -3.47, 1.81),
        mark + vec3(0., -0.45, 0.12),
        0.76,
        t,
    );
    let at = t - 5.;
    let rise = (t - 6.64).max(0.);
    let body = mark
        + vec3(
            (at * 0.68).min(0.13) + rise * 0.48,
            -0.83 + 0.12 * (at * 1.52).cos(),
            0.21 + 0.04 * (at * 2.7).sin() + 0.99 * rise * rise,
        );
    scene.body = Mat4::from_translation(body)
        * Mat4::from_rotation_z(0.14 * at)
        * Mat4::from_rotation_y(0.117);
    let climb = if rise > 0. { 1.10 } else { 1. };
    scene.rpm = [climb * hover(); 4];
    scene
}

pub(super) enum Experiment {
    Harbour,
    Breakers,
    Waterline,
    Buoy,
    Rotors,
    Crossing,
    Piling,
    Tender,
    Smoke(bool),
    Swell,
    Dive,
}

impl Experiment {
    pub(super) fn named(name: &str, place: Place) -> Option<Self> {
        if place != Place::Skaret {
            return None;
        }
        match name {
            "hamn" => Some(Self::Harbour),
            "branning" => Some(Self::Breakers),
            "strand" => Some(Self::Waterline),
            "boj" => Some(Self::Buoy),
            "rotor" => Some(Self::Rotors),
            "korssjo" => Some(Self::Crossing),
            "pale" => Some(Self::Piling),
            "dyning" => Some(Self::Tender),
            "smoke" | "still" => Some(Self::Smoke(name == "smoke")),
            "svall" => Some(Self::Swell),
            "dyk" => Some(Self::Dive),
            _ => None,
        }
    }

    pub(super) fn prepare(self, world: &mut World) -> Result<Pass, Error> {
        match self {
            Self::Crossing => world.set_wave_tank(Some((MARK - 0.5625 * Vec3::Y).truncate())),
            Self::Piling => world.set_wave_tank(Some(PILE.truncate())),
            Self::Tender => world.set_wave_tank(Some(TENDER.truncate())),
            Self::Harbour
            | Self::Breakers
            | Self::Waterline
            | Self::Buoy
            | Self::Rotors
            | Self::Smoke(_)
            | Self::Dive
            | Self::Swell => {}
        }
        let source = if matches!(self, Self::Smoke(_)) {
            world.light_stove().ok_or("Missing chimney")?
        } else {
            Vec3::ZERO
        };
        Ok(Pass {
            experiment: self,
            source,
            quad: launch(),
            splash: None,
            tune: Tune::default(),
        })
    }
}

const ORIGIN: Vec3 = vec3(-59., -9., 0.);
fn launch() -> Quad {
    Quad::new((ORIGIN + 1.159 * Vec3::Z).into(), 0.28)
}

pub(super) struct Pass {
    experiment: Experiment,
    source: Vec3,
    quad: Quad,
    splash: Option<Splash>,
    tune: Tune,
}

impl Pass {
    pub(super) fn view(&mut self, world: &World, frame: usize) -> Result<View, Error> {
        let t = frame as f32 / 60.;
        match self.experiment {
            Experiment::Harbour => return Ok(harbour(t)),
            Experiment::Breakers => return Ok(breakers(t)),
            Experiment::Waterline => return Ok(waterline(t)),
            Experiment::Buoy => return Ok(buoy(t)),
            Experiment::Rotors => return Ok(rotors(t)),
            Experiment::Crossing => return Ok(crossing(t)),
            Experiment::Tender => return Ok(tender(t)),
            Experiment::Piling => return Ok(piling(t)),
            Experiment::Smoke(active) => return Ok(chimney(self.source, t, active)),
            Experiment::Dive => return self.dive(FlightScene::from(world), frame),
            Experiment::Swell => {}
        }
        let origin = ORIGIN;
        if frame == 0 {
            self.quad = launch();
            self.splash = None;
        }
        if t < 3. {
            return Ok(shot(
                vec3(-34.28 + 0.38 * t, -13.21, 0.54),
                vec3(-31.21, -10.07, 0.14),
                0.66,
                t + 2.,
            ));
        }
        if t < 7.5 {
            let at = t - 3.;
            let mut view = shot(
                origin + vec3(-1.41, -1.98, 0.84),
                origin + Vec3::Z * 0.094,
                0.63,
                t + 2.,
            );
            let body = origin
                + vec3(
                    (at - 2.2) * 0.68,
                    0.13 * (at * 2.).sin(),
                    0.22 + 0.047 * (at * 2.7).cos(),
                );
            view.body = Mat4::from_translation(body)
                * Mat4::from_rotation_y(0.12)
                * Mat4::from_rotation_z(0.28);
            view.rpm = [hover(); 4];
            return Ok(view);
        }

        // Recreate a vertical drop. The sweep determines the impact instant,
        // tangent and impulse. Hold the clock on the same sea after the cut.
        let age = t - 7.5;
        self.advance(&mut FlightScene::from(world), age, |_| Input::default())?;
        let view = shot(
            origin + vec3(-1.26, -1.52, 0.81),
            origin + Vec3::Z * (0.14 + 0.26 * (1. - age * 2.).max(0.)),
            0.68,
            self.quad.elapsed_s(),
        );
        Ok(self.pose(view))
    }

    fn advance(
        &mut self,
        scene: &mut FlightScene<'_>,
        target: f32,
        sticks: fn(f32) -> Input,
    ) -> Result<(), Error> {
        let quad = &mut self.quad;
        while quad.elapsed_s() < target {
            let course = scene.at(quad, self.splash);
            quad.step_in(sticks(quad.elapsed_s()), &self.tune, course);
            if self.splash.is_none() && quad.water_impact_mps() > 0. {
                self.splash = Splash::from_contact(quad, course.water.ok_or("no water")?);
            }
        }
        scene.at(quad, self.splash);
        Ok(())
    }

    fn pose(&self, mut view: View) -> View {
        let quad = &self.quad;
        view.time = quad.elapsed_s();
        view.body = Mat4::from_rotation_translation(
            Quat::from_array(quad.orientation_xyzw()),
            quad.position_m().into(),
        );
        view.rpm = quad.rpm();
        view.airflow = quad.wind_mps();
        view.splash = self.splash;
        view
    }

    // Repeat one approach from the quay, a low tracking camera and the
    // real FPV mount. Only the cameras and pilot input are scripted.
    fn dive(&mut self, mut scene: FlightScene<'_>, frame: usize) -> Result<View, Error> {
        let angle = frame / 220;
        let frame = frame % 220;
        if frame == 0 {
            let from = MARK + vec3(-4.81, -0.91, 2.71);
            let body = Body::new(from.into(), [3.32, 0., 0.]).ok_or("invalid drop")?;
            self.quad = Quad::from_body(body);
            self.quad.set_wind([1.57, 0.84, 0.]);
            self.splash = None;
        }
        self.advance(&mut scene, frame as f32 / 60., |time| Input {
            throttle: 0.21,
            axes: if (0.72..1.26).contains(&time) {
                [0.038, 0.056, 0.]
            } else {
                [0.; 3]
            },
        })?;
        let quad = &self.quad;
        let at = Vec3::from_array(quad.position_m());
        let h = at.z.max(0.).hypot(0.26) - 0.26;
        let focus = at.with_z(h + 0.158);
        let time = quad.elapsed_s();
        let view = if angle == 2 {
            let mut fpv = Rig::default().view(
                Camera::default(),
                quad.drone(),
                Pose::from(quad),
                scene.course(),
                16. / 9.,
                0.,
            );
            fpv.wind = [1.57, 0.84];
            fpv
        } else if angle == 1 {
            shot(
                focus + vec3(-0.74, -1.32, 0.41),
                focus - Vec3::X * 0.094,
                0.605,
                time,
            )
        } else {
            shot(
                focus + vec3(1.82, -3.27, 1.54),
                focus + vec3(0.29, 0.48, 0.),
                0.68,
                time,
            )
        };
        Ok(self.pose(view))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frottle_flight::{Course, WaterCell, WaterField};

    #[test]
    fn three_cameras_share_the_same_entry_and_the_actual_fpv_mount() -> Result<(), Error> {
        let cells = [WaterCell {
            depth_m: 4.,
            ..WaterCell::default()
        }; 4];
        let course = Course {
            water: WaterField::new(&cells, 2, 1., 0.),
            ..Default::default()
        };
        let mut pass = Pass {
            experiment: Experiment::Dive,
            source: Vec3::ZERO,
            quad: launch(),
            splash: None,
            tune: Tune::default(),
        };
        let mut trace = Vec::new();
        let mut entry = None;
        let mut wet = None;
        for frame in 0..660 {
            let view = pass.dive(course.into(), frame)?;
            let sample = (view.time, view.body, view.rpm, view.splash);
            if frame < 220 {
                trace.push(sample);
                if view.splash.is_some() && entry.is_none() {
                    entry = Some(frame);
                }
            } else {
                assert_eq!(trace.get(frame % 220), Some(&sample));
            }
            assert_eq!(view.fpv, frame >= 440);
            if view.fpv {
                let expected = view.body.transform_point3(view.drone.fpv_mount_m().into());
                assert!(expected.distance(view.eye) < 0.00001);
                if view.eye.z < 0. && wet.is_none() {
                    wet = Some(frame - 440);
                }
            } else {
                assert!(view.eye.z > 0.3);
            }
        }
        let hit = entry.ok_or("no entry")?;
        let lens = wet.ok_or("dry lens")?;
        assert!((72..101).contains(&hit) && (hit + 1..hit + 35).contains(&lens));
        assert!(pass.quad.position_m()[2] < -0.75);
        assert!(pass.quad.water_drag_ns()[0] > 0.22);
        eprintln!(
            "Inclined entry {hit}/60 s, lens {lens}/60 s, transferred {:?} N·s",
            pass.quad.water_drag_ns()
        );
        Ok(())
    }
}
