use crate::world::View;
use frottle_flight::{Obstacle, Quad};
use frottle_frame::Bounds;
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
    extended: Option<f32>,
}

impl Rig {
    pub(crate) fn view(
        &mut self,
        camera: Camera,
        pose: Pose,
        obstacles: &[Obstacle],
        aspect: f32,
        dt: f32,
    ) -> View {
        let center = pose.position;
        let (eye, aim, horizontal) = if camera.chase {
            let aim = pose.rotation * Quat::from_rotation_y(camera.boom.to_radians());
            let back = aim * Vec3::NEG_X;
            let limit = clearance(center, back, camera.distance, obstacles);
            let previous = self.extended.unwrap_or(limit).min(limit);
            let length = limit + (previous - limit) * (-9. * dt).exp();
            self.extended = Some(length);
            (center + back * length, aim, 82_f32)
        } else {
            self.extended = None;
            let mount = Vec3::from(crate::world::Model::FPV_MOUNT_M);
            (
                center + pose.rotation * mount,
                pose.rotation * Quat::from_rotation_y(-camera.tilt.to_radians()),
                camera.fov,
            )
        };
        let vfov = 2. * ((horizontal.to_radians() * 0.5).tan() / aspect).atan();
        let vp = glam::camera::rh::proj::directx::perspective(vfov, aspect, 0.007, 1200.)
            * glam::camera::rh::view::look_to_mat4(eye, aim * Vec3::X, aim * Vec3::Z);
        View {
            showcase: false,
            fpv: !camera.chase,
            vp,
            eye,
            body: Mat4::from_rotation_translation(pose.rotation, center),
            time: 0.,
            rpm: [0.; 4],
        }
    }
}

fn clearance(center: Vec3, back: Vec3, distance: f32, obstacles: &[Obstacle]) -> f32 {
    let end = center + back * distance;
    let mut limit = distance;
    if end.z < 0.018 {
        limit = (center.z - 0.018) / (-back.z);
    }
    for b in obstacles {
        let Some(bounds) = Bounds::new(b.min.map(|x| x - 0.018), b.max.map(|x| x + 0.018)) else {
            continue;
        };
        if let Some(t) = bounds.entry(center.into(), end.into()) {
            limit = limit.min(distance * t);
        }
    }
    limit.max(0.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boom_stops_at_wall_and_retracts_above_ground() {
        let wall = Obstacle {
            min: [-1., -1., 0.],
            max: [-0.5, 1., 2.],
        };
        assert!((clearance(Vec3::Z, Vec3::NEG_X, 2., &[wall]) - 0.482).abs() < 0.001);
        assert!(clearance(Vec3::Z, Vec3::NEG_Z, 2., &[]) < 1.);
    }

    #[test]
    fn chase_centres_an_inverted_quad() {
        let pose = Pose {
            position: Vec3::Z * 5.,
            rotation: Quat::from_rotation_x(std::f32::consts::PI),
        };
        let c = Camera {
            chase: true,
            ..Camera::default()
        };
        let v = Rig::default().view(c, pose, &[], 1.6, 0.);
        assert!(v.eye.z < 5.);
        assert!(v.vp.project_point3(pose.position).truncate().length() < 0.001);
        assert!((v.eye.distance(pose.position) - c.distance).abs() < 0.001);
    }
}
