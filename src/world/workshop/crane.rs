//! A single continuous camera track above the ESD mat. The focus runs
//! between physical airframes and the dolly follows their actual radii.
use super::{Drone, Workshop, stand};
use crate::world::View;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4, camera::rh::view, vec3};

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Camera {
    pub vp: [f32; 16],
    pub eye: [f32; 4],
    frame: [f32; 4],
    animation: [f32; 4],
    open: [f32; 16],
    close: [f32; 16],
}

#[derive(Default)]
pub(super) struct Crane {
    pan: Pan,
    confirmed: Option<f32>,
    checked: bool,
    last_time: Option<f32>,
    pub orbit: f32,
    yaw: f32,
}

// XYZ is the point of focus in metres. W is the radius framed by the
// lens. Interpolate both together so a small quad fills the same picture.
#[derive(Clone, Copy, Default)]
struct Pan {
    from: Vec4,
    velocity: Vec4,
    target: Drone,
    elapsed: f32,
}

const SWEEP: f32 = 0.44;
const EXPOSURE: f32 = 1. / 48.;

impl Pan {
    fn parked(target: Drone) -> Self {
        Self {
            target,
            elapsed: SWEEP,
            ..Self::default()
        }
    }

    fn sample(self, dt: f32) -> (Vec4, Vec4) {
        let t = ((self.elapsed + dt) / SWEEP).clamp(0., 1.);
        let end = stand(self.target).extend(self.target.radius_m());
        if t >= 1. {
            return (end, Vec4::ZERO);
        }
        let d = end - self.from;
        let u = 1. - t;
        // A fast middle with zero acceleration at either stop. Pull back
        // just enough for the anchors between the two quads to stay visible.
        let glide = t * t * t * (10. - t * (15. - 6. * t));
        let arc = Vec4::W * (0.13 * d.truncate().length());
        let pose = self.from
            + d * glide
            + arc * (16. * t * t * u * u)
            + self.velocity * (SWEEP * t * u * u * u);
        let speed = (d * (30. * t * t * u * u) + arc * (32. * t * u * (1. - 2. * t))) / SWEEP
            + self.velocity * (u * u * (1. - 4. * t));
        (pose, speed)
    }

    fn advance(&mut self, dt: f32, request: Drone) {
        self.elapsed = (self.elapsed + dt).min(SWEEP);
        if request != self.target {
            // A reversal or a second tap starts here, with exactly the
            // momentum of the current move. No queued visits or hard cuts.
            let (from, velocity) = self.sample(0.);
            *self = Self {
                from,
                velocity,
                target: request,
                elapsed: 0.,
            };
        }
    }
}

fn ease(t: f32) -> f32 {
    let v = t.clamp(0., 1.);
    v * v * (3. - 2. * v)
}

impl Crane {
    pub(super) fn frame(
        &mut self,
        (request, checked): (Drone, bool),
        aspect: f32,
        seconds: f32,
    ) -> Camera {
        let dt = self.last_time.map_or(0., |time| seconds - time);
        if self.last_time.is_none() || seconds == 0. || dt < 0. {
            *self = Self {
                pan: Pan::parked(request),
                checked,
                ..Self::default()
            };
        }
        self.last_time = Some(seconds);
        if request != self.pan.target {
            self.confirmed = None;
        } else if checked && !self.checked {
            self.confirmed = Some(seconds);
        }
        self.checked = checked;
        self.pan.advance(dt.max(0.), request);
        let pan = self.pan;
        let pulse = self.confirmed.map_or(0., |start| {
            let age = seconds - start;
            ease(age / 0.09) * (1. - ease((age - 0.09) / 0.6))
        });
        let travel = ease(seconds / Workshop::DURATION);
        let mix = |start: f32, end: f32| start + (end - start) * travel;
        let idle = seconds - Workshop::DURATION;
        self.yaw += (22. * self.orbit - self.yaw) * (1. - (-6.5 * dt.clamp(0., 0.1)).exp());
        let sweep = (std::f32::consts::PI * travel).sin();
        let yaw = self.yaw + 12. * (idle * 0.39).sin();
        let pitch = mix(9., 29. + 7. * (idle * 0.44 - 0.38).sin()) - 4. * sweep;
        let (sp, cp) = pitch.to_radians().sin_cos();
        let dolly = 3.58 + 0.15 * (idle * 0.51).sin() - 0.046 * pulse;

        // An off-axis lens preserves circular ducts at the right of a wide
        // window. Leave room for the list without tilting the image plane.
        let narrow = ((1.38 - aspect) / 0.6).clamp(0., 1.);
        let x = 0.635 + 0.06 * narrow;
        let y = 0.53 + 0.19 * ((1. - aspect) * 2.5).clamp(0., 1.);
        let shift = Mat4::from_translation(vec3(2. * x - 1., 1. - 2. * y, 0.));
        let half_height = mix(0.405, 0.288).max((0.536 + 0.04 * narrow) / aspect);
        let lens = shift * View::projection(2. * half_height.atan(), aspect);

        // Arc around the near edge of the mat as we follow the line of
        // aircraft. Every exposure sample projects the same fixed scene.
        let take = |dt: f32| {
            let (pose, _) = pan.sample(dt);
            let center = vec3(0., 0., 0.18).lerp(pose.truncate(), travel);
            let radius = pose.w.max(0.035);
            let azimuth = (-54. + 54. * pose.x + yaw).clamp(-86., -12.);
            let angle = mix(-94., azimuth) - 5. * sweep;
            let (sy, cy) = angle.to_radians().sin_cos();
            let direction = vec3(cy * cp, sy * cp, sp);
            let distance = mix(2.15_f32.ln(), (radius * dolly).ln()).exp();
            let eye = center + direction * distance;
            let vp = lens * view::look_to_mat4(eye, -direction, Vec3::Z);
            (vp, eye, distance)
        };
        let (vp, eye, distance) = take(0.);
        let moving = pan.elapsed < SWEEP;
        let [open, close] = if moving {
            let inverse = vp.inverse();
            [-0.5 * EXPOSURE, 0.5 * EXPOSURE].map(|dt| take(dt).0 * inverse)
        } else {
            [Mat4::IDENTITY; 2]
        };
        Camera {
            vp: vp.to_cols_array(),
            eye: eye.extend(1.).into(),
            frame: [x, y, half_height * aspect, travel],
            animation: [seconds, f32::from(moving), distance, pulse],
            open: open.to_cols_array(),
            close: close.to_cols_array(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approach_and_idle_arc_leave_the_list_clear() {
        for &drone in Drone::ALL {
            for aspect in [0.75, 1., 1.25, 1.6, 16. / 9., 2.4] {
                let mut crane = Crane::default();
                let mut last = None;
                for i in 0..200u16 {
                    let t = f32::from(i) * 0.12;
                    let camera = crane.frame((drone, true), aspect, t);
                    assert_ne!(last, Some(camera.vp));
                    last = Some(camera.vp);
                    if t < Workshop::DURATION {
                        continue;
                    }
                    let projection = Mat4::from_cols_array(&camera.vp);
                    for i in 0..64u16 {
                        let (sin, cos) = (std::f32::consts::TAU * f32::from(i) / 64.).sin_cos();
                        let p = stand(drone) + vec3(cos, sin, 0.) * drone.radius_m();
                        let clip = projection.project_point3(p);
                        assert!(
                            (-0.31..0.99).contains(&clip.x) && clip.y.abs() < 0.98,
                            "{drone:?} {aspect}, t={t} {clip}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn all_aircraft_share_one_pad_without_overlapping() {
        for (i, &a) in Drone::ALL.iter().enumerate() {
            let p = stand(a);
            let r = a.radius_m();
            assert!((p.x - 0.095).abs() + r < 0.365 && p.y.abs() + r < 0.185);
            assert!((p.z - a.ground_height_m() - 0.003).abs() < 1e-6);
            for &b in Drone::ALL.iter().skip(i + 1) {
                assert!(p.truncate().distance(stand(b).truncate()) > r + b.radius_m());
            }
        }
    }

    #[test]
    fn small_frames_fill_the_same_width() {
        let span = |d: Drone| {
            let cam = Crane::default().frame((d, false), 1.6, 3.5);
            let vp = Mat4::from_cols_array(&cam.vp);
            let center = stand(d);
            let eye = Vec4::from_array(cam.eye).truncate();
            let tip = Vec3::Z.cross(eye - center).normalize() * d.radius_m();
            let width = vp.project_point3(center + tip).x - vp.project_point3(center - tip).x;
            (width, eye.distance(center))
        };
        let (width, distance) = span(Drone::Freestyle);
        for d in [Drone::Whoop, Drone::Scout] {
            let (w, r) = span(d);
            assert!(r < distance / 3.);
            assert!((w - width).abs() < 0.0001);
        }
    }

    #[test]
    fn the_grid_stays_in_frame_and_continuous_across_the_whip() {
        let marker = vec3(0.167, 0.005, 0.003);
        for &from in Drone::ALL {
            for &to in Drone::ALL {
                if from == to {
                    continue;
                }
                let mut rig = Crane::default();
                rig.frame((from, false), 1.6, 0.);
                rig.frame((to, false), 1.6, 3.);
                let mut previous: Option<Vec3> = None;
                let mut longest = 0_f32;
                for frame in 0..=440u16 {
                    let t = 3. + f32::from(frame) * 0.001;
                    let cam = rig.frame((to, false), 1.6, t);
                    let vp = Mat4::from_cols_array(&cam.vp);
                    let p = vp.project_point3(marker);
                    if let Some(q) = previous {
                        assert!(
                            p.distance(q) < 0.064,
                            "{from:?} to {to:?} at {t}: {p} vs {q}"
                        );
                    }
                    previous = Some(p);
                    let mid =
                        vp.inverse()
                            .project_point3(vec3(0.27, -0.06, 0.007 / cam.animation[2]));
                    assert!((mid.x - 0.095).abs() < 0.365 && mid.y.abs() < 0.185);
                    let open = Mat4::from_cols_array(&cam.open).project_point3(p);
                    let close = Mat4::from_cols_array(&cam.close).project_point3(p);
                    longest = longest.max(open.distance(close));
                }
                assert!(longest > 0.045, "{from:?} to {to:?}: {longest}");
            }
        }
    }

    #[test]
    fn redirecting_to_any_row_preserves_position_and_velocity() {
        let mut pan = Pan::parked(Drone::Freestyle);
        for drone in [Drone::Scout, Drone::Whoop, Drone::Freestyle, Drone::Scout] {
            pan.advance(SWEEP * 0.47, pan.target);
            let before = pan.sample(0.);
            pan.advance(0., drone);
            assert_eq!(pan.sample(0.), before);
        }
        pan.advance(SWEEP, Drone::Scout);
        assert_eq!(
            pan.sample(0.),
            (
                stand(Drone::Scout).extend(Drone::Scout.radius_m()),
                Vec4::ZERO
            )
        );
    }
}
