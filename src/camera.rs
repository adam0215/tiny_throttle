use crate::world::View;
use frottle_flight::{Course, Drone, Quad};
use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Camera {
    pub chase: bool,
    pub tilt: f32,
    pub boom: f32,
    pub distance: f32,
    pub fov: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            chase: false,
            tilt: 25.,
            boom: 18.,
            distance: 1.6,
            fov: 110.,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Pose {
    pub position: Vec3,
    pub rotation: Quat,
}

impl From<&Quad> for Pose {
    fn from(q: &Quad) -> Self {
        Self {
            position: q.position_m().into(),
            rotation: Quat::from_array(q.orientation_xyzw()),
        }
    }
}

impl Pose {
    pub(crate) fn blend(self, next: Self, alpha: f32) -> Self {
        Self {
            position: self.position.lerp(next.position, alpha),
            rotation: self.rotation.slerp(next.rotation, alpha),
        }
    }

    pub(crate) fn yaw(self) -> f32 {
        let f = self.rotation * Vec3::X;
        f.y.atan2(f.x)
    }
}

#[derive(Default)]
pub(crate) struct Rig {
    chase: Option<Follow>,
}

struct Follow {
    yaw: f32,
    previous: Vec3,
    lag: Vec3,
    length: f32,
}

impl Follow {
    fn advance(&mut self, pose: Pose, camera: Camera, course: Course<'_>, dt: f32) -> (Vec3, Quat) {
        if dt > 0. {
            // A vertical nose has no azimuth. Hold the last reliable heading
            // over the top of a loop, and return by the shortest arc.
            let nose = pose.rotation * Vec3::X;
            let upright = (pose.rotation * Vec3::Z).z;
            let authority = (upright * 2.).clamp(0., 1.);
            let (sin, cos) = self.yaw.sin_cos();
            let heading = Vec3::new(cos, sin, 0.);
            let delta = heading.cross(nose).z.atan2(heading.dot(nose));
            let turn = delta * (1. - (-10. * authority * dt).exp());
            self.yaw += turn.clamp(-5. * dt, 5. * dt);
            if self.yaw.abs() > std::f32::consts::PI {
                self.yaw -= std::f32::consts::TAU.copysign(self.yaw);
            }

            // Exact first-order response to a constant velocity over this
            // frame. Limit travel in screen space, even with a short boom.
            let decay = (-14. * dt).exp();
            let movement = pose.position - self.previous;
            self.lag = self.lag * decay + movement * ((1. - decay) / (14. * dt));
        }
        self.previous = pose.position;

        let aim = Quat::from_rotation_z(self.yaw) * Quat::from_rotation_y(camera.boom.to_radians());
        let drift = self.lag * Vec3::new(0.23, 0.23, 0.14);
        let bound = 0.127 * camera.distance;
        let offset = drift * (bound / (bound * bound + drift.length_squared()).sqrt());
        let arm = aim * Vec3::NEG_X * camera.distance - offset;
        let back = arm.normalize();
        let limit = clearance(pose.position, back, arm.length(), course);
        // A wall shortens the *actual* line of sight immediately. Only
        // ease the return out of cover, never the sweep into it.
        self.length = limit + (self.length.min(limit) - limit) * (-9. * dt).exp();
        (pose.position + back * self.length, aim)
    }
}

impl Rig {
    pub(crate) fn view(
        &mut self,
        camera: Camera,
        drone: Drone,
        pose: Pose,
        obstacles: Course<'_>,
        aspect: f32,
        dt: f32,
    ) -> View {
        let center = pose.position;
        let (eye, aim, horizontal) = if camera.chase {
            let follow = self.chase.get_or_insert_with(|| Follow {
                yaw: pose.yaw(),
                previous: center,
                lag: Vec3::ZERO,
                length: camera.distance,
            });
            let (eye, aim) = follow.advance(pose, camera, obstacles, dt);
            (eye, aim, 82_f32)
        } else {
            self.chase = None;
            let mount = Vec3::from(drone.fpv_mount_m());
            (
                center + pose.rotation * mount,
                pose.rotation * Quat::from_rotation_y(-camera.tilt.to_radians()),
                camera.fov,
            )
        };
        let vfov = 2. * ((horizontal.to_radians() * 0.5).tan() / aspect).atan();
        let vp = View::projection(vfov, aspect)
            * glam::camera::rh::view::look_to_mat4(eye, aim * Vec3::X, aim * Vec3::Z);
        View {
            drone,
            showcase: false,
            fpv: !camera.chase,
            vp,
            eye,
            body: Mat4::from_rotation_translation(pose.rotation, center),
            time: 0.,
            rpm: [0.; 4],
            wind: [0.; 2],
            airflow: [0.; 3],
            phase: None,
            splash: None,
        }
    }
}

fn clearance(center: Vec3, back: Vec3, distance: f32, obstacles: Course<'_>) -> f32 {
    distance * obstacles.clearance(center.into(), (center + back * distance).into(), 0.018)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boom_stops_at_wall_and_retracts_above_ground() {
        let wall = frottle_flight::Obstacle {
            min: [-1., -1., 0.],
            max: [-0.5, 1., 2.],
        };
        assert!((clearance(Vec3::Z, Vec3::NEG_X, 2., Course::flat(&[wall])) - 0.482).abs() < 0.001);
        assert!(clearance(Vec3::Z, Vec3::NEG_Z, 2., Course::default()) < 1.);
    }

    #[test]
    fn rolling_through_inverted_keeps_the_horizon_above_the_aircraft() {
        let pose = Pose {
            position: Vec3::Z * 5.,
            rotation: Quat::from_rotation_x(std::f32::consts::PI),
        };
        let c = Camera {
            chase: true,
            ..Camera::default()
        };
        let v = Rig::default().view(c, Drone::default(), pose, Course::default(), 1.6, 0.);
        assert!(v.eye.z > 5.);
        assert!(v.vp.project_point3(pose.position + Vec3::Z).y > 0.);
        assert!(v.vp.project_point3(pose.position).truncate().length() < 0.001);
        assert!((v.eye.distance(pose.position) - c.distance).abs() < 0.001);
    }

    fn chase(rig: &mut Rig, position: Vec3, rotation: Quat, dt: f32) -> View {
        rig.view(
            Camera {
                chase: true,
                ..Camera::default()
            },
            Drone::default(),
            Pose { position, rotation },
            Course::default(),
            1.6,
            dt,
        )
    }

    #[test]
    fn loop_never_flips_the_follow_camera() {
        let mut rig = Rig::default();
        let p = Vec3::Z * 8.;
        for i in 0..=120_i16 {
            let pitch = Quat::from_rotation_y(f32::from(i).to_radians() * 3.);
            let v = chase(&mut rig, p, pitch, 1. / 60.);
            assert!(v.eye.z > p.z && v.eye.x < -1.4 && v.eye.y.abs() < 0.001);
        }
    }

    #[test]
    fn boom_trails_a_turn_then_settles_without_drifting_on_pause() {
        let mut rig = Rig::default();
        let p = Vec3::Z * 8.;
        chase(&mut rig, p, Quat::IDENTITY, 0.);
        let yaw = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let turned = chase(&mut rig, p, yaw, 1. / 60.);
        assert!(turned.eye.x < -1.4 && turned.eye.y < 0.);
        let paused = chase(&mut rig, p, yaw, 0.);
        assert!(turned.eye.distance(paused.eye) < 0.00001);
        for _ in 0..100 {
            chase(&mut rig, p, yaw, 1. / 60.);
        }
        let after = chase(&mut rig, p, yaw, 1. / 60.);
        assert!(after.eye.x.abs() < 0.001 && after.eye.y < -1.4);
    }

    #[test]
    fn sideways_slip_is_bounded_and_independent_of_refresh_rate() {
        let slide = |hz: i16| {
            let mut rig = Rig::default();
            let step = 1. / f32::from(hz);
            let mut v = chase(&mut rig, Vec3::Z * 12., Quat::IDENTITY, 0.);
            for i in 1..=hz {
                let p = Vec3::new(0., 26. * f32::from(i) * step, 12.);
                v = chase(&mut rig, p, Quat::IDENTITY, step);
                assert!(v.vp.project_point3(p).truncate().length() < 0.19);
            }
            assert!(v.eye.y < 25.94);
            v.eye
        };
        assert!(slide(30).distance(slide(144)) < 0.001);
    }

    #[test]
    fn yaw_wrap_takes_the_short_arc_and_wall_clearance_is_immediate() {
        let mut rig = Rig::default();
        let position = Vec3::Z * 5.;
        let yaw = |degrees: f32| Quat::from_rotation_z(degrees.to_radians());
        chase(&mut rig, position, yaw(179.), 0.);
        let turn = chase(&mut rig, position, yaw(-179.), 1. / 60.);
        assert!(turn.eye.x > 1.4 && turn.eye.y.abs() < 0.03);
        let wall = frottle_flight::Obstacle {
            min: [0.5, -1., 4.],
            max: [1., 1., 6.],
        };
        let clipped = rig.view(
            Camera {
                chase: true,
                ..Camera::default()
            },
            Drone::default(),
            Pose {
                position,
                rotation: yaw(-179.),
            },
            Course::flat(&[wall]),
            1.6,
            1. / 60.,
        );
        assert!((clipped.eye.x - 0.482).abs() < 0.001);
        let next = chase(&mut rig, position, yaw(-179.), 1. / 60.);
        assert!((0.5..0.75).contains(&next.eye.x));
    }

    #[test]
    fn switching_to_fpv_drops_all_follow_motion_and_keeps_mount_and_roll() {
        let mut rig = Rig::default();
        let position = Vec3::Z * 2.;
        chase(&mut rig, position, Quat::IDENTITY, 0.);
        let rotation = Quat::from_rotation_z(1.7) * Quat::from_rotation_x(2.4);
        let drone = Drone::Whoop;
        let v = rig.view(
            Camera::default(),
            drone,
            Pose { position, rotation },
            Course::default(),
            1.6,
            1. / 60.,
        );
        assert!(v.fpv && rig.chase.is_none());
        assert_eq!(
            v.eye,
            position + rotation * Vec3::from_array(drone.fpv_mount_m())
        );
        assert!(
            v.vp.project_point3(v.eye + rotation * (Vec3::X + Vec3::Z))
                .y
                > 0.
        );
        let returning = chase(&mut rig, position, rotation, 0.);
        assert!(returning.eye.y < -1.4);
    }
}
