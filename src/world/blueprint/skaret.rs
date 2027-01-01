//! Bohuslän. +X follows the quay, +Y climbs inland. Datum is mean sea level.
//! Hulls, decking and the tide line all use the same zero.
use super::planting::{smooth, tint};
use super::{GLASS, Paint, Quat, Scene, Vec3, ZINC};
use glam::vec3;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

mod buildings;
mod foreshore;
mod harbour;
mod village;

pub(super) const STARTS: [[f32; 3]; 3] = [[-65., 0., 1.4], [-76., 6.8, 1.8], [-9., 25., 2.22]];

pub(super) const PROBES: [[f32; 4]; 6] = [
    [-61., -1., 3., 1.],
    [-38., 0., 0.75, 1.],
    [-5., 8., 4., 1.],
    [36., -8., 3.5, 1.],
    [5., 27., 5., 1.],
    [92., -13., 3., 1.],
];

pub(super) fn ground(x: f32, y: f32) -> f32 {
    foreshore::elevation(x, y)
}

pub(super) fn biome(x: f32, y: f32) -> Paint {
    foreshore::biome(x, y)
}

// Sand pockets on gently sloping shelves near mean sea level. Fines
// collect higher in channels fed by runoff. Retain the turf density.
pub(super) fn beach(z: f32, up: f32, runoff: f32, grass: f32) -> f32 {
    let shelf = smooth((z + 0.86) / 0.74) * smooth((0.71 + 0.34 * runoff - z) / 0.38);
    let gentle = smooth((up - 0.83) / 0.15);
    shelf * gentle * (1. - smooth(grass * 2.))
}

pub(super) fn build(s: &mut Scene) {
    harbour::build(s);
    village::build(s);
    foreshore::build(s);
    super::shore::ledges(
        s,
        &[
            (-101.0, -97.0, -89.0, -96.0, 3109),
            (-89.0, -97.0, -70.0, -100.0, 118),
            (-66.0, -99.0, -82.0, -88.0, 173),
            (-106.0, -22.0, -100.0, -33.0, 291),
            (-123.0, -83.0, -111.0, -75.0, 681),
            (-40.0, -173.0, -29.0, -163.0, 145),
            (22.0, -165.0, 45.0, -162.0, 699),
            (135.0, -50.0, 154.0, -52.0, 946),
            (99.0, -120.0, 127.0, -124.0, 732),
            (139.0, -37.0, 145.0, -47.0, 953),
            (99.0, -24.0, 98.0, -2.0, 915),
        ],
    );
    super::shore::shingle(
        s,
        glam::vec2(-73.82, -10.65),
        glam::vec2(2.52, 0.96),
        0.23,
        752,
    );
    super::shore::shingle(
        s,
        glam::vec2(-83.62, -31.35),
        glam::vec2(1.87, 0.72),
        -0.25,
        811,
    );
}

const RED: Paint = [0.61, 0.165, 0.115, 26.];
const OXIDE: Paint = [0.47, 0.12, 0.095, 26.];
const OCHRE: Paint = [0.87, 0.61, 0.29, 26.];
const LIME: Paint = [0.89, 0.845, 0.735, 26.];
const BLUE: Paint = [0.41, 0.61, 0.69, 26.];
const PINE: Paint = [0.13, 0.31, 0.28, 26.];
const SAGE: Paint = [0.56, 0.65, 0.55, 26.];
const SNOW: Paint = [0.93, 0.925, 0.87, 26.];
const CHALK: Paint = [0.82, 0.8, 0.72, 24.];
const WOOD: Paint = [0.54, 0.446, 0.345, 17.];
const TAR: Paint = [0.24, 0.188, 0.154, 17.];
const DECK: Paint = [0.58, 0.534, 0.45, 17.];
const SLATE: Paint = [0.18, 0.206, 0.23, 3.];
const IRON: Paint = [0.245, 0.252, 0.265, 19.];
const ROOF: Paint = [0.68, 0.291, 0.172, 23.];
const CLAY: Paint = [0.525, 0.214, 0.133, 23.];
const GRANITE: Paint = [0.55, 0.49, 0.44, 21.];
const LAMP: Paint = [1., 0.81, 0.51, 2.];
const CABLE: Paint = [0.15, 0.147, 0.139, 7.];
const BUOY: Paint = [0.99, 0.275, 0.066, 0.];

/// Construction frame. Local +X follows the ridge, local -X faces the street.
/// Use a full collision proxy for the envelope and individual rails and posts
/// wherever a pilot can pass between them.
#[derive(Clone, Copy)]
struct Site {
    origin: Vec3,
    yaw: Quat,
}

impl Site {
    fn new(origin: Vec3, yaw: f32) -> Self {
        Self {
            origin,
            yaw: Quat::from_rotation_z(yaw),
        }
    }

    fn at(self, point: Vec3) -> Vec3 {
        self.origin + self.yaw * point
    }

    fn shifted(self, point: Vec3, turn: f32) -> Self {
        Self {
            origin: self.at(point),
            yaw: self.yaw * Quat::from_rotation_z(turn),
        }
    }

    fn box_at(self, s: &mut Scene, center: Vec3, size: Vec3, paint: Paint) {
        s.obb(self.at(center), size, self.yaw, paint);
    }

    fn trim(self, s: &mut Scene, center: Vec3, size: Vec3, paint: Paint) {
        s.batch.oriented(self.at(center), size, self.yaw, paint);
    }

    /// The compiler recentres imported bounds. Shift the lower centre back
    /// onto the construction datum printed by the coastal model exporter.
    fn model(self, s: &mut Scene, id: usize, base_offset: Vec3) {
        crate::world::mesh::asset::on_base(s, id, self.at(base_offset), Vec3::ONE, self.yaw);
    }

    fn bench(self, s: &mut Scene) {
        self.model(
            s,
            crate::world::mesh::asset::BANK_ID,
            vec3(0., 0.016_189, 0.),
        );
    }

    fn rod(self, s: &mut Scene, a: Vec3, b: Vec3, width: f32, paint: Paint) {
        let v = b - a;
        s.batch.cylinder(
            self.at((a + b) * 0.5),
            vec3(width, width, v.length()),
            self.yaw * Quat::from_rotation_arc(Vec3::Z, v.normalize()),
            paint,
        );
    }

    fn pile(self, s: &mut Scene, a: Vec3, b: Vec3, width: f32, paint: Paint) {
        let v = b - a;
        s.pillar(
            self.at((a + b) * 0.5),
            vec3(width, width, v.length()),
            self.yaw * Quat::from_rotation_arc(Vec3::Z, v.normalize()),
            paint,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::blueprint::{Place, Site as Terrain};

    #[test]
    fn chandlers_display_holds_the_floats_but_leaves_the_lane_clear() {
        let scene = Scene::at(Place::Skaret);
        let terrain = Terrain::build(&scene);
        let course = terrain.course(&scene.obstacles);
        for z in [2.46, 2.71] {
            assert!(
                course.clearance([1.73, 23., z], [1.73, 22.28, z], 0.03) < 1.,
                "height {z}"
            );
        }
        assert_eq!(
            course.clearance([-1., 23.2, 2.6], [4., 23.2, 2.6], 0.18),
            1.
        );
    }

    #[test]
    fn sea_passages_and_inspection_views_stay_clear_of_rock() -> Result<(), &'static str> {
        let scene = Scene::at(Place::Skaret);
        let terrain = Terrain::build(&scene);
        let course = terrain.course(&scene.obstacles);
        let bed = course.terrain.ok_or("missing terrain")?;
        for &(name, [x, y, z], _, _) in Place::Skaret.shots() {
            let gap = z - bed.sample(x, y).0;
            assert!(gap > 0.09, "{name} camera has {gap} m of clearance");
        }
        // A second shelf below the lighthouse leaves a deep mooring
        // under the sloop, its bow and stern clear of the exposed rock.
        let sloop = Site::new(vec3(110., -81., 0.), -0.66);
        for x in [-5.4, 0., 5.4] {
            for y in [-1.64, 1.64] {
                let p = sloop.at(vec3(x, y, 0.));
                assert!(bed.sample(p.x, p.y).0 < -1.32, "shoal under sloop at {p:?}");
            }
        }
        assert!(bed.sample(74., -134.).0 < -1., "buoy stranded");
        // A low line between the two headlands and a route to the keeper's
        // island from the southern tip of the footbridge.
        for (start, end) in [
            ([128., -40., 1.24], [128., 20., 1.24]),
            ([129., -39., 1.24], [101., -81., 1.24]),
        ] {
            assert_eq!(
                course.clearance(start, end, 0.183),
                1.,
                "blocked {start:?} to {end:?}"
            );
        }
        Ok(())
    }

    #[test]
    fn cottage_foundations_reach_rock_and_floorboards_clear_the_hill() -> Result<(), &'static str> {
        let scene = Scene::at(Place::Skaret);
        let terrain = Terrain::build(&scene);
        let course = terrain.course(&scene.obstacles);
        let bed = course.terrain.ok_or("missing terrain")?;
        let mut count = 0;
        for part in scene.batch.surfaces().filter(|part| {
            !part.uses_round_proxy()
                && part.paint == GRANITE
                && (7.0..11.).contains(&part.size.x)
                && part.size.y > 6.
        }) {
            count += 1;
            for i in -5i16..=5 {
                let u = 0.1 * f32::from(i);
                for d in [-0.5, 0.5] {
                    for (x, y) in [(d, u), (u, d)] {
                        let point = part.center + part.rotation * (vec3(x, y, -0.5) * part.size);
                        let h = bed.sample(point.x, point.y).0 - point.z;
                        assert!(
                            h > 0.1 && h < part.size.z - 0.1,
                            "footing at {point:?} enters rock by {h} m of {} m",
                            part.size.z
                        );
                    }
                }
            }
        }
        assert_eq!(count, 27);
        Ok(())
    }

    #[test]
    fn keep_the_lines_clear_of_both_collider_and_trim() -> Result<(), &'static str> {
        let scene = Scene::at(Place::Skaret);
        let terrain = Terrain::build(&scene);
        let course = terrain.course(&scene.obstacles);
        for [x, y, z] in STARTS {
            let at = [x, y, z + 0.12];
            let h = course.height(at);
            assert!(
                (h - 0.12).abs() < 0.005,
                "{at:?} launches {h} m above surface"
            );
            assert_eq!(course.clearance(at, [x, y, z + 1.6], 0.08), 1.);
        }
        let count = scene.batch.surfaces().count();
        eprintln!(
            "Skäret has {count} surfaces and {} fixtures",
            terrain.parts.len()
        );
        let pad = 0.183;
        for (start, end) in [
            ([-81.35, -29.72, 0.563], [-77.95, -34.136, 0.563]),
            ([-62., 0., 0.74], [77., 0., 0.74]),
            ([-76., 6.8, 2.788], [80., 6.8, 2.788]),
            ([-75., 25., 3.2], [71., 25., 3.2]),
            ([5., -16., 3.64], [5., 28., 3.64]),
            ([-2.2, 22.341, 3.258], [2.351, 22.341, 3.258]),
            ([128., -42., 5.], [128., 21., 5.]),
        ] {
            for part in scene.batch.surfaces() {
                assert!(
                    !part.blocks_line(start.into(), end.into(), pad),
                    "{start:?} → {end:?} obstructed at {:?} by {:?}",
                    part.center,
                    part.size
                );
            }
            assert_eq!(
                course.clearance(start, end, pad),
                1.,
                "blocked {start:?} → {end:?}"
            );
        }
        Ok(())
    }

    #[test]
    fn both_cabins_and_the_diving_stage_have_flyable_apertures() {
        let scene = Scene::at(Place::Skaret);
        let terrain = Terrain::build(&scene);
        let course = terrain.course(&scene.obstacles);

        // Each passage has a nearby solid reference. A missing model must
        // fail the same check as an accidental hull across an open doorway.
        for (start, end, solid) in [
            ([-82., 0., 2.55], [-66., 0., 2.55], [0., 1.43, 0.]),
            ([86.43, -33., 2.98], [86.43, -21., 2.98], [1.68, 0., 0.]),
            ([79.57, -34., 3.11], [79.57, -28.43, 3.11], [0., 0., 1.02]),
        ] {
            let shifted = |p: [f32; 3]| (Vec3::from_array(p) + Vec3::from_array(solid)).to_array();
            assert_eq!(
                course.clearance(start, end, 0.183),
                1.,
                "closed passage at {start:?}"
            );
            assert!(
                course.clearance(shifted(start), shifted(end), 0.183) < 1.,
                "missing frame at {start:?}"
            );
        }
    }

    #[test]
    fn propulsion_clearance_changes_at_the_shed_and_the_water() {
        let scene = Scene::at(Place::Skaret);
        let terrain = Terrain::build(&scene);
        let course = terrain.course(&scene.obstacles);
        let water = course.height([-49., 0., 0.713]);
        let deck = course.height([-48.9, -4.82, 1.992]);
        let surface = course.water.map_or(0., |w| w.sample(-49., 0., 0.).height_m);
        assert!((water - (0.713 - surface)).abs() < 0.003);
        assert!((deck - 0.192).abs() < 0.003);
        assert!(course.clearance([-49., 0., 0.5], [-49., 0., 2.8], 0.18) < 0.5);
        assert!(course.clearance([-54., 0., 0.5], [-54., 0., 2.8], 0.18) > 0.99);
    }
}
