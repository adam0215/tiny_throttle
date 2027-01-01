//! Metres, Z up. Every solid comes from the same extents as its collision proxy.
//! Trim is surface decoration only. Keep the centre line clear for the first takeoff.
#[cfg(feature = "native")]
mod ambience;
pub(super) mod appelbacken;
mod architecture;
mod geology;
mod koket;
#[path = "places.rs"]
mod places;
mod planting;
mod shore;
mod skaret;
mod varvet;
pub use appelbacken::orchard_line;
pub use places::Place;
pub(super) use places::Site;
mod fixtures;
mod library;
use library::MODULES;
#[path = "editor.rs"]
pub mod editor;
#[cfg(feature = "native")]
pub(super) mod inspection;
mod structure;
use super::mesh::Batch;
use frottle_flight::Obstacle;
use glam::{Quat, Vec3};

type Paint = [f32; 4];

const ENAMEL: Paint = [0.26, 0.53, 0.84, 0.];
const STEEL: Paint = [0.18, 0.32, 0.54, 3.];
const WHITE: Paint = [0.91, 0.93, 0.96, 4.];
const ALUMINIUM: Paint = [0.78, 0.81, 0.85, 5.];
const CONCRETE: Paint = [0.68, 0.71, 0.74, 6.];
const RUBBER: Paint = [0.11, 0.15, 0.19, 7.];
const ZINC: Paint = [0.63, 0.67, 0.70, 10.];
const GLASS: Paint = [0.095, 0.22, 0.31, 15.];
const SIGNAL: Paint = [1., 0.45, 0.13, 1.];
pub(super) const LAMPS: [[f32; 4]; 2] = [[3., 6., 9., 12.], [16., 20., 24., 28.]];
const LIGHT: Paint = [0.67, 1., 1., 2.];

#[derive(Default)]
pub(super) struct Scene {
    pub place: Place,
    pub fixtures: Vec<frottle_flight::Fixture>,
    pub obstacles: Vec<Obstacle>,
    pub batch: Batch,
}

impl Scene {
    pub(super) fn new() -> Self {
        let mut scene = Self::default();
        for (x, y, w, h) in [
            (12., 0., 8., 5.5),
            (28., 0., 5., 4.),
            (44., 0., 3.5, 3.),
            (60., 0., 3.5, 3.),
            (-18., 0., 7., 6.),
            (-32., -4., 5., 5.),
            (-46., -10., 5., 5.),
        ] {
            scene.gate(x, y, w, h);
        }
        // Split tower and offset slabs for power loops, alley dives and roof gaps.
        for (x, y, h, n) in [
            (35., -22., 36., 1.),
            (45., -22., 27., 2.),
            (62., 18., 21., 3.),
            (-41., 26., 29., 4.),
        ] {
            scene.tower(x, y, h, n);
        }
        // Exposed structural frames form two intersecting multilevel flight lines.
        for (x, y, levels) in [(12., 23., 3u16), (-12., -27., 2), (38., -46., 4)] {
            scene.deck(x, y, levels);
        }
        // Uneven low features for orbit practice and clear speed cues near the pad.
        for (x, y, d) in [
            (5., -7., 2.8),
            (9., -10., 4.),
            (3., 9., 1.5),
            (25., 10., 3.),
            (31., 15., 6.),
            (51., 12., 4.),
            (-7., -9., 2.),
            (-13., 14., 5.),
            (-19., 23., 3.5),
            (-15., 34., 2.5),
            (-26., -26., 4.),
            (2., -50., 6.),
            (59., -14., 2.),
            (73., 3., 5.),
            (44., 36., 3.),
            (50., 42., 7.),
        ] {
            scene.practice_block(x, y, d);
        }
        for y in [-12., -15.] {
            scene.rail(y);
        }
        scene.runway_lights();
        scene.ground_inlays();
        scene
    }

    pub(super) fn collision_batch(course: frottle_flight::Course<'_>) -> (Batch, Vec<u32>) {
        let mut batch = Batch::default();
        for b in course.boxes {
            let min = Vec3::from_array(b.min);
            let max = Vec3::from_array(b.max);
            batch.block((min + max) * 0.5, max - min, SIGNAL);
        }
        for fixture in course.parts {
            let (at, size, rotation, round) = fixture.pose();
            if round {
                batch.cylinder(at.into(), size.into(), Quat::from_array(rotation), SIGNAL);
            } else {
                batch.oriented(at.into(), size.into(), Quat::from_array(rotation), SIGNAL);
            }
        }
        let tags = if course.water.is_some_and(|sea| !sea.moorings().is_empty()) {
            course
                .parts
                .iter()
                .map(|part| {
                    part.mooring()
                        .map_or(0, |i| super::mesh::mooring::key(usize::from(i)))
                })
                .collect()
        } else {
            Vec::new()
        };
        (batch, tags)
    }

    fn solid(&mut self, at: [f32; 3], size: [f32; 3], color: Paint) {
        self.collider(at.into(), size.into());
        self.trim(at, size, color);
    }

    fn collider(&mut self, center: Vec3, size: Vec3) {
        let half = size * 0.5;
        self.obstacles.push(Obstacle {
            min: (center - half).to_array(),
            max: (center + half).to_array(),
        });
    }

    fn runway_lights(&mut self) {
        for x in LAMPS.into_iter().flatten() {
            for y in [-1.4, 1.4] {
                // Both the surround and the lens sit within 4 mm of the ground.
                for (diameter, height, paint) in [
                    (0.25, 0.001, RUBBER),
                    (0.216, 0.002, ALUMINIUM),
                    (0.178, 0.003, GLASS),
                    (0.137, 0.004, LIGHT),
                ] {
                    self.batch.cylinder(
                        Vec3::new(x, y, height * 0.5),
                        Vec3::new(diameter, diameter, height),
                        Quat::IDENTITY,
                        paint,
                    );
                }
            }
        }
    }

    fn trim(&mut self, at: [f32; 3], size: [f32; 3], color: Paint) {
        self.batch.block(at.into(), size.into(), color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collision_inspection_preserves_the_angle_and_shape_of_every_fixture() {
        let mut scene = Scene::default();
        let q = Quat::from_rotation_y(0.39);
        let beam = Vec3::new(0.4, 0.4, 6.);
        scene.obb(Vec3::X, beam, q, WHITE);
        scene.pillar(Vec3::Y, beam, q, WHITE);
        let (debug, _) = Scene::collision_batch(frottle_flight::Course {
            parts: &scene.fixtures,
            ..Default::default()
        });
        let mut surfaces = debug.surfaces();
        for (center, round) in [(Vec3::X, false), (Vec3::Y, true)] {
            let Some(s) = surfaces.next() else {
                unreachable!()
            };
            assert_eq!(s.center, center);
            assert_eq!(s.rotation, q);
            assert_eq!(s.uses_round_proxy(), round);
            assert_eq!(s.size, beam);
        }
        assert!(surfaces.next().is_none());
    }

    #[test]
    fn recessed_lights_create_no_collision_surfaces() {
        let mut scene = Scene::default();
        scene.runway_lights();
        assert!(scene.obstacles.is_empty());
    }

    #[test]
    fn visual_details_keep_the_straight_and_power_loop_gaps_open() -> Result<(), &'static str> {
        let scene = Scene::new();
        // Sweep across all rendered profiles too. This catches trim accidentally
        // placed through an opening, even when the collision mesh stayed intact.
        for part in scene.batch.surfaces() {
            let half = part.size * 0.5;
            let bounds = frottle_frame::Bounds::new((-half).into(), half.into())
                .ok_or("invalid primitive dimensions")?;
            let local = |p: Vec3| (part.rotation.conjugate() * (p - part.center)).to_array();
            for (a, b) in [
                ([0., 0., 1.5], [64., 0., 1.5]),
                ([7.5, 12., 2.], [7.5, 34., 2.]),
                ([16.5, 12., 6.5], [16.5, 34., 6.5]),
                ([40., -22., 42.], [40., -22., 0.2]),
            ] {
                assert!(
                    bounds.entry(local(a.into()), local(b.into())).is_none(),
                    "blocked by {:?}",
                    part.center
                );
            }
        }
        Ok(())
    }

    #[test]
    fn level_starts_with_an_unobstructed_three_metre_lane() {
        let scene = Scene::new();
        assert_eq!(scene.obstacles.len(), 74);
        for obstacle in scene.obstacles {
            let min = Vec3::from_array(obstacle.min);
            let max = Vec3::from_array(obstacle.max);
            assert!(min.cmplt(max).all() && min.z >= -0.0001);
            assert!(max.x < 0. || min.x > 64. || min.y >= 1.5 || max.y <= -1.5 || min.z >= 3.);
        }
    }
}
