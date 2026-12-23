//! Geometry runs on the control clock. The audio thread only receives six
//! delay paths and eight stereo gains, even alongside a busy marina.
mod water;
use crate::world::{Place, View};
use frottle_flight::Course;
use frottle_workers::{Ambient, Reflection, SoundField};
use glam::Vec3;

#[derive(Clone, Copy)]
struct Ear {
    at: Vec3,
    left: Vec3,
    ahead: Vec3,
    quad: Vec3,
    time: f32,
}

impl From<&View> for Ear {
    fn from(view: &View) -> Self {
        // Remove projection scale from the horizontal and depth rows. This
        // tracks bank, camera tilt and a shortened chase boom equally.
        let rows = view.vp.transpose();
        Self {
            at: view.eye,
            left: -rows.x_axis.truncate().normalize_or_zero(),
            ahead: rows.w_axis.truncate().normalize_or_zero(),
            quad: view.body.w_axis.truncate(),
            time: view.time,
        }
    }
}

impl Ear {
    fn pan(self, p: Vec3, level: f32) -> [f32; 2] {
        let dir = (p - self.at).normalize_or_zero();
        let pan = self.left.dot(dir) * 0.43;
        let level = level * (1. - 0.27 * (-self.ahead.dot(dir)).max(0.));
        [0.5 + pan, 0.5 - pan].map(|v| level * v.sqrt())
    }

    fn visibility(self, p: Vec3, course: Course<'_>) -> f32 {
        // Stop just before the emitter. A sound attached to a surface
        // should be audible from its exposed side.
        let end = p + (self.at - p).clamp_length_max(0.075);
        if course.clearance(self.at.into(), end.into(), 0.) < 1. {
            0.11
        } else {
            1.
        }
    }

    fn reflect(self, axis: Vec3, course: Course<'_>) -> Reflection {
        const LIMIT: f32 = 25.;
        const SPEED_MPS: f32 = 343.;
        let ray = axis * LIMIT;
        let hit = course.clearance(self.quad.into(), (self.quad + ray).into(), 0.);
        if hit <= 0. || hit >= 1. {
            return Reflection::default();
        }
        let p = self.quad + ray * hit;
        let length = LIMIT * hit + self.at.distance(p);
        let direct = self.at.distance(self.quad);
        // A chase camera may be round a corner from a wall lit by the motors.
        let exposed = if direct > 0.2 {
            self.visibility(p, course)
        } else {
            1.
        };
        let behind = (-self.ahead.dot((p - self.at).normalize_or_zero())).max(0.);
        let level = 0.049 * exposed * (1. - hit * hit) / (1. + length * 0.057);
        Reflection {
            delay_s: ((length - direct) / SPEED_MPS).max(0.0002),
            gain: self.pan(p, level),
            cutoff_hz: (6900. - 4990. * behind) / (1. + length * 0.029),
        }
    }

    fn place(
        self,
        field: &mut SoundField,
        course: Course<'_>,
        kind: Ambient,
        p: Vec3,
        energy: f32,
    ) {
        if energy <= 0.002 {
            return;
        }
        let [l, r] = self.pan(p, energy * self.visibility(p, course));
        let [left, right] = field.level(kind);
        field.set(kind, [left.hypot(l), right.hypot(r)]);
    }
}

/// Smooth near-field attenuation with a finite, quiet boundary.
fn distance_gain(dist: f32, range: f32) -> f32 {
    let t = (dist / range).clamp(0., 1.);
    (1. - t * t).powi(2) / (1. + 4. * t * t)
}

#[derive(Default)]
pub(crate) struct Acoustics {
    previous: Option<Ear>,
    field: SoundField,
    water: water::Crest,
}

impl Acoustics {
    pub(super) fn invalidate(&mut self) {
        self.previous = None;
    }

    pub(crate) fn listen(
        &mut self,
        view: &View,
        course: Course<'_>,
        place: Place,
        motors: bool,
        ambience: f32,
        water_impact_mps: f32,
    ) -> SoundField {
        let ear = Ear::from(view);
        // Fast motion or a contact can wake the survey early. A stationary
        // vehicle needs only 30 samples per second to follow wave energy.
        if water_impact_mps <= 0.
            && self.previous.is_some_and(|p| {
                (0. ..1. / 30.).contains(&(ear.time - p.time))
                    && p.at.distance_squared(ear.at) < 0.64
                    && p.left.dot(ear.left) > 0.935
                    && p.ahead.dot(ear.ahead) > 0.935
            })
        {
            return self.field;
        }
        self.previous = Some(ear);
        let course = course.at_time(ear.time);
        let mut field = SoundField::default();
        if motors {
            field.reflections = [
                Vec3::X,
                Vec3::NEG_X,
                Vec3::Y,
                Vec3::NEG_Y,
                Vec3::Z,
                Vec3::NEG_Z,
            ]
            .map(|axis| ear.reflect(axis, course));
        }
        if ambience > 0. {
            for &(kind, p, radius) in place.soundscape() {
                let at = Vec3::from_array(p);
                let d2 = ear.at.distance_squared(at);
                if d2 < radius * radius {
                    ear.place(
                        &mut field,
                        course,
                        kind,
                        at,
                        ambience * distance_gain(d2.sqrt(), radius),
                    );
                }
            }
            self.water
                .listen(&mut field, ear, course, ambience, water_impact_mps);
        }
        self.field = field;
        field
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frottle_flight::Obstacle;
    use glam::Mat4;

    fn view(eye: Vec3, forward: Vec3) -> View {
        View {
            eye,
            body: Mat4::from_translation(eye),
            showcase: false,
            fpv: true,
            vp: View::projection(1., 16. / 9.)
                * glam::camera::rh::view::look_to_mat4(eye, forward, Vec3::Z),
            time: 0.,
            rpm: [15_000.; 4],
            splash: None,
        }
    }

    #[test]
    fn early_returns_follow_the_room_and_the_listener_orientation() {
        let walls = [
            Obstacle {
                min: [-6., -5., 0.],
                max: [-5., 5., 4.],
            },
            Obstacle {
                min: [-5., 3., 0.],
                max: [5., 3.2, 4.],
            },
            Obstacle {
                min: [-5., -5., 4.],
                max: [5., 5., 4.1],
            },
        ];
        let sample = |course, forward| {
            Acoustics::default()
                .listen(
                    &view(Vec3::Z, forward),
                    course,
                    Place::Blueprint,
                    true,
                    0.,
                    0.,
                )
                .reflections
        };
        let outdoors = sample(Course::default(), Vec3::X);
        assert_eq!(outdoors.iter().filter(|e| e.delay_s > 0.).count(), 1);
        let room = sample(Course::flat(&walls), Vec3::X);
        let turned = sample(Course::flat(&walls), Vec3::NEG_X);
        let [_, back, left, _, roof, _] = room;
        let [_, front, right, _, _, _] = turned;
        assert!((roof.delay_s - 6. / 343.).abs() < 1e-6);
        assert!((back.delay_s - 10. / 343.).abs() < 1e-6);
        assert!(back.cutoff_hz < front.cutoff_hz * 0.4);
        assert!(left.gain[0] > 3. * left.gain[1]);
        assert!(right.gain[1] > 3. * right.gain[0]);
    }

    #[test]
    fn source_is_occluded_until_the_listener_clears_the_wall() {
        let wall = Obstacle {
            min: [-1., 2., 0.],
            max: [1., 2.2, 4.],
        };
        let point = Vec3::new(0., 4., 1.);
        let receive = |p| {
            let mut field = SoundField::default();
            let ear = Ear::from(&view(p, Vec3::X));
            ear.place(
                &mut field,
                Course::flat(&[wall]),
                Ambient::Rigging,
                point,
                0.8,
            );
            field.level(Ambient::Rigging)
        };
        let [behind, _] = receive(Vec3::Z);
        let [audible, right] = receive(Vec3::Z + Vec3::X * 2.7);
        assert!(behind > 0. && audible > 5. * behind && audible > right);
        assert!(distance_gain(5., 30.) > distance_gain(11., 30.));
        assert_eq!(distance_gain(31., 30.), 0.);
    }
}
