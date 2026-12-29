//! Survey the flight geometry at the listener. Only a fixed set of first
//! arrivals, room statistics and voice gains crosses to the audio clock.
mod water;
use crate::world::{Place, View};
use frottle_flight::{ContactMaterial, Course};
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

    fn blocked(self, p: Vec3, course: Course<'_>) -> bool {
        // Stop just before the emitter so its own mounting surface does not
        // obstruct a transformer, a rigging wire or a point on a wave.
        let end = p + (self.at - p).clamp_length_max(0.075);
        course.clearance(self.at.into(), end.into(), 0.) < 1.
    }

    fn obstruction(self, p: Vec3, course: Course<'_>) -> f32 {
        if !self.blocked(p, course) {
            return 0.;
        }
        // A post or an edge of an open door should not silence a whole
        // source. Test two nearby paths only when the direct path is lost.
        let ray = p - self.at;
        let tangent = ray.cross(Vec3::Z).try_normalize().unwrap_or(Vec3::X);
        let offset = tangent * (0.094 * ray.length()).min(0.58);
        let mut mask = 1.;
        for side in [-offset, offset] {
            let ear = Self {
                at: self.at + side,
                ..self
            };
            if !ear.blocked(p + side, course) {
                mask -= 0.327;
            }
        }
        mask
    }

    fn reflect(self, p: Vec3, distance: f32, return_gain: f32, course: Course<'_>) -> Reflection {
        const SPEED_MPS: f32 = 343.;
        let length = distance + self.at.distance(p);
        let direct = self.at.distance(self.quad);
        let excess = (length - direct).max(0.);
        if excess >= SPEED_MPS * 0.154 {
            return Reflection::default();
        }
        // A chase camera may be round a corner from a wall lit by the motors.
        let exposed = if direct > 0.2 && self.blocked(p, course) {
            0.11
        } else {
            1.
        };
        let behind = (-self.ahead.dot((p - self.at).normalize_or_zero())).max(0.);
        let fade = 1. - (excess / (SPEED_MPS * 0.154)).powi(2);
        let level = 0.146 * return_gain * exposed * fade / (1. + length * 0.036);
        Reflection {
            delay_s: (excess / SPEED_MPS).max(0.0002),
            gain: self.pan(p, level),
            cutoff_hz: (6900. - 4990. * behind) / (1. + length * 0.029),
        }
    }

    fn survey(self, field: &mut SoundField, course: Course<'_>, motors: bool) {
        const REACH: f32 = 48.;
        // An ambience capture has no aircraft. Excite the local impulse
        // response at the microphone rather than the gallery's body matrix.
        let source = if motors {
            self
        } else {
            Self {
                quad: self.at,
                ..self
            }
        };
        let origin = source.quad;
        let axes = [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::Z,
            Vec3::NEG_Z,
        ];
        let mut count = 0_f32;
        let mut total = 0.;
        let mut sides = 0_f32;
        let mut covered = 0.;
        let mut absorption = 0.;
        for (tap, axis) in field.reflections.iter_mut().zip(axes) {
            let ray = axis * REACH;
            let (hit, material) = course.acoustic_ray(origin.into(), (origin + ray).into());
            if hit <= 0. || hit >= 1. {
                continue;
            }
            count += 1.;
            total += hit * REACH;
            if axis.z == 0. {
                sides += 0.25;
            } else if axis.z > 0. {
                covered += 0.2;
            }
            let gain = match material {
                ContactMaterial::Metal | ContactMaterial::Glass => 1.1,
                ContactMaterial::Hard => 1.,
                ContactMaterial::Wood => 0.73,
                ContactMaterial::Soft => 0.28,
            };
            absorption += (1_f32 - gain).max(0.);
            *tap = source.reflect(origin + ray * hit, hit * REACH, gain, course);
        }
        // Aligned doors and open skylights can let all five axial rays
        // escape. Sample the roof independently, then fill missing lateral
        // information with oblique paths through the upper wall panels.
        for x in [-1., 1.] {
            for y in [-1., 1.] {
                let ray = Vec3::new(0.39 * x, 0.44 * y, 0.81) * REACH;
                let (t, _) = course.acoustic_ray(self.at.into(), (self.at + ray).into());
                if t > 0. && t < 1. {
                    covered += 0.2;
                }
            }
        }
        if covered > 0. && sides < 0.75 {
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    let ray = Vec3::new(0.62 * x, 0.72 * y, 0.31) * REACH;
                    let (t, _) = course.acoustic_ray(origin.into(), (origin + ray).into());
                    if t > 0. && t < 1. {
                        sides += 0.16;
                        count += 1.;
                        total += t * ray.length();
                    }
                }
            }
        }
        let hardness = 1. - absorption / count.max(1.);
        let span = if count > 0. { 2. * total / count } else { 0. };
        let direct = if motors && self.quad.distance_squared(self.at) > 0.04 {
            self.obstruction(self.quad, course)
        } else {
            0.
        };
        field.room(
            covered * (0.21 + 0.79 * (sides / 0.64).min(1.)) * hardness,
            span,
            direct,
        );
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
        let mask = self.obstruction(p, course);
        let received = self.pan(p, energy * (1. - 0.89 * mask));
        field.receive(kind, received, mask);
    }
}

/// Smooth near-field attenuation with a finite, quiet boundary.
fn distance_gain(dist: f32, range: f32) -> f32 {
    let t = (dist / range).clamp(0., 1.);
    (1. - t * t).powi(2) / (1. + 4. * t * t)
}

#[derive(Default)]
pub(crate) struct Acoustics {
    previous: Option<(Ear, Place, bool, f32)>,
    field: SoundField,
    water: water::Crest,
}

impl Acoustics {
    pub(super) fn invalidate(&mut self) {
        self.previous = None;
        // A new flight through a rewound time must not revive the old splash.
        self.water = water::Crest::default();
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
            && self.previous.is_some_and(|(p, location, active, level)| {
                location == place
                    && active == motors
                    && level == ambience
                    && (0. ..1. / 30.).contains(&(ear.time - p.time))
                    && p.at.distance_squared(ear.at) < 0.64
                    && p.quad.distance_squared(ear.quad) < 0.64
                    && p.left.dot(ear.left) > 0.935
                    && p.ahead.dot(ear.ahead) > 0.935
            })
        {
            return self.field;
        }
        self.previous = Some((ear, place, motors, ambience));
        let course = course.at_time(ear.time);
        let mut field = SoundField::default();
        if motors || ambience > 0. {
            ear.survey(&mut field, course, motors);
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
            drone: Default::default(),
            airflow: [0.; 3],
            wind: [0.; 2],
            phase: None,
            splash: None,
        }
    }

    #[test]
    fn plate_shop_surrounds_the_listener_but_the_open_quay_does_not() {
        let site = crate::world::TestSite::for_place(Place::Varvet);
        let sample = |at: [f32; 3]| {
            let mut field = SoundField::default();
            Ear::from(&view(at.into(), Vec3::NEG_X)).survey(&mut field, site.course(), true);
            field.enclosure()
        };
        for point in [[-29., 20., 11.], [-21.39, 27.14, 11.49], [-32., 15., 9.]] {
            let room = sample(point);
            assert!(room > 0.7, "{point:?} {room}");
        }
        assert!(sample([-56., 18., 7.68]) < 0.3);
        assert!(sample([-88., -9., 12.]) < 0.1);
    }

    #[test]
    fn kitchen_returns_are_short_and_the_garden_is_behind_glass() {
        let site = crate::world::TestSite::for_place(Place::Koket);
        let v = view(Vec3::new(2.8, -1.76, 1.46), Vec3::NEG_Y);
        let (hit, surface) = site.course().acoustic_ray(v.eye.into(), [1.8, -6.8, 2.4]);
        assert!(hit < 1. && surface == ContactMaterial::Glass);
        let sample = |course, volume| {
            Acoustics::default().listen(&v, course, Place::Koket, true, volume, 0.)
        };
        let room = sample(site.course(), 1.);
        // Even a full double traversal of the longest axis (9.6 m)
        // returns before 57 ms. Apertures must not leak garden paths.
        assert!(room.enclosure() > 0.65, "{room:?}");
        for tap in room.reflections {
            assert!((0.0001..0.057).contains(&tap.delay_s), "{tap:?}");
        }
        let birds = |f: SoundField| {
            let [l, r] = f.level(Ambient::Thrush);
            l.hypot(r)
        };
        assert!(birds(room) > 0.005);
        assert!(birds(room) < 0.25 * birds(sample(Course::default(), 1.)));
        let muted = sample(site.course(), 0.);
        assert_eq!(muted.reflections, room.reflections);
        assert_eq!(muted.level(Ambient::Fridge), [0.; 2]);
        assert_eq!(birds(muted), 0.);
    }

    #[test]
    fn an_abandoned_impact_does_not_sound_after_rewinding() {
        use frottle_flight::{WaterCell, WaterField};
        let cells = [WaterCell {
            depth_m: 2.,
            ..WaterCell::default()
        }; 4];
        let course = Course {
            water: WaterField::new(&cells, 2, 40., 0.),
            ..Course::default()
        };
        let mut v = view(Vec3::Z, Vec3::X);
        let mut ear = Acoustics::default();
        let splash = |ear: &mut Acoustics, v: &View, impact| {
            ear.listen(v, course, Place::Skaret, true, 1., impact)
                .level(Ambient::Splash)
        };
        v.time = 3.;
        assert_ne!(splash(&mut ear, &v, 7.), [0.; 2]);
        ear.invalidate();
        v.time = 2.8;
        assert_eq!(splash(&mut ear, &v, 0.), [0.; 2]);
        v.time = 3.1;
        assert_eq!(splash(&mut ear, &v, 0.), [0.; 2]);
    }

    #[test]
    fn a_gallery_listener_measures_the_room_without_a_quad_in_it() {
        let walls = [
            Obstacle {
                min: [-3., -2., 0.],
                max: [-2., 2., 4.],
            },
            Obstacle {
                min: [2., -2., 0.],
                max: [3., 2., 4.],
            },
            Obstacle {
                min: [-2., -3., 0.],
                max: [2., -2., 4.],
            },
            Obstacle {
                min: [-2., 2., 0.],
                max: [2., 3., 4.],
            },
            Obstacle {
                min: [-2., -2., 4.],
                max: [2., 2., 5.],
            },
        ];
        let mut v = view(Vec3::Z * 2., Vec3::X);
        v.body = Mat4::from_translation(Vec3::new(105., 0., 8.));
        let ear = Ear::from(&v);
        let mut actual = SoundField::default();
        ear.survey(&mut actual, Course::flat(&walls), false);
        assert!(
            actual
                .reflections
                .iter()
                .all(|r| (r.delay_s - 4. / 343.).abs() < 1e-6)
        );
        let mut expected = SoundField::default();
        expected.room(1., 4., 0.);
        expected.reflections = actual.reflections;
        assert_eq!(actual, expected);

        // The same space without a ceiling has the same wall distances,
        // but the four upward diagonals all escape through the opening.
        let (open, _) = walls.split_at(4);
        let mut actual = SoundField::default();
        ear.survey(&mut actual, Course::flat(open), false);
        assert_eq!(actual.reflections[4], Reflection::default());
        expected.reflections[4] = Reflection::default();
        expected.room(0., 4., 0.);
        assert_eq!(actual, expected);
    }

    #[test]
    fn a_thin_post_blocks_less_sound_than_a_complete_wall() {
        let ear = Ear::from(&view(Vec3::Z, Vec3::X));
        let at = Vec3::new(4., 0., 1.);
        let mask = |radius: f32| {
            let panel = Obstacle {
                min: [2., -radius, 0.],
                max: [2.05, radius, 2.],
            };
            ear.obstruction(at, Course::flat(&[panel]))
        };
        assert!(mask(0.073) < 0.5);
        assert_eq!(mask(1.), 1.);
        assert_eq!(ear.obstruction(at, Course::default()), 0.);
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
