//! Joined woodland along three ridge lines. The same signed edge describes
//! the last field pass, the rough verge, the young trees and the forest floor.
use super::*;
use crate::world::blueprint::planting::offshoot;
use crate::world::foliage::Habit;
use glam::{Vec4, vec4};

const SPRUCE: Paint = [0.163, 0.289, 0.193, 22.];
const PINE: Paint = [0.261, 0.357, 0.191, 22.];
const BIRCH: Paint = [0.753, 0.659, 0.178, 22.];
const ALDER: Paint = [0.295, 0.396, 0.124, 22.];
const ASPEN: Paint = [0.815, 0.414, 0.104, 22.];
const WHITE_BARK: Paint = [0.756, 0.721, 0.637, 17.];

mod margins;

// Quadratic falloff is scaled to metres near each boundary. Adjacent stands
// overlap, leaving bays on the field side and coves of open grass in the wood.
fn stand(at: Vec2, center: Vec2, radii: Vec2) -> f32 {
    let v = (at - center) / radii;
    (1. - v.length_squared()) * (0.5 * radii.min_element())
}

pub(super) fn ride(x: f32) -> f32 {
    // The ruts leave the orchard square to the two gateposts.
    54. - 5.2 * (x * 0.073).sin() * smooth((-x - 146.) / 29.)
}

fn bridleway(x: f32) -> f32 {
    let fork = smooth((-x - 151.) / 42.) * smooth((x + 271.) / 45.);
    ride(x) + fork * (23. + 4.7 * (0.117 * x).cos())
}

/// Rehearsal tracks follow the same surveyed bends as tree placement.
/// The parameter covers one pass, with extra room for camera look-ahead.
pub fn orchard_line(name: &str) -> Option<fn(f32) -> Vec3> {
    match name {
        "ride" => Some(|t| {
            let x = -139. - 128. * t;
            earth(x, ride(x)) + 1.68 * Vec3::Z
        }),
        "birches" => Some(|t| {
            let x = -143. - 124. * t;
            earth(x, bridleway(x)) + 1.83 * Vec3::Z
        }),
        "willows" => Some(|t| {
            let y = -53. + 98. * t;
            vec3(stream(y), y, WATER + 0.285 + 0.109 * (TAU * t).sin())
        }),
        "oats" => Some(|t| {
            let x = -63. - 72. * t;
            let y = 16. + 3.78 * (TAU * t).sin();
            earth(x, y) + Vec3::Z * (1.55 + 7.3 * smooth((t - 0.62) * 2.45))
        }),
        // Cross the wheel tracks on the western ridge at 24 m/s. Climb
        // above the shelter belt before looking back down the far slope.
        "harvest" => Some(|t| {
            let x = -266. - 36. * t + 5. * (TAU * t).sin();
            let y = -336. + 224. * t;
            let climb = smooth((t - 0.535) / 0.226);
            earth(x, y) + Vec3::Z * (1.49 + 21. * climb)
        }),
        "upland" => Some(|t| {
            vec3(
                -382. + 222. * t,
                -302. + 113. * t,
                80. - 7. * (TAU * t).sin(),
            )
        }),
        "canopy" => Some(|t| vec3(-2.1 + t * 7.2, 38.32, 28.72 + 0.13 * (TAU * t).sin())),
        "underleaf" => Some(|t| vec3(6.11 - 2.59 * t, 35.83 + 1.12 * t, 25.43 + 1.11 * t)),
        _ => None,
    }
}

// Measured from the edges of the two rides. A single clearance mask keeps
// the tree line, the outlying shelter belts and the hay bales in agreement.
pub(super) fn verge(p: Vec2) -> f32 {
    if p.x > -143. || !(27.0..106.).contains(&p.y) {
        return 64.;
    }
    let haul = (p.y - ride(p.x)).abs() - 6.;
    haul.min((p.y - bridleway(p.x)).abs() - 3.2)
}

pub(super) fn ruts(p: Vec2) -> f32 {
    if !(-287.0..-133.).contains(&p.x) || !(30.0..104.).contains(&p.y) {
        return 0.;
    }
    let track = (p.y - ride(p.x)).abs();
    let trail = (p.y - bridleway(p.x)).abs();
    let headland = smooth((-133. - p.x) * 0.081) * smooth((p.x + 287.) * 0.053);
    let wheels = 1. - smooth(((track - 1.12).abs() - 0.264) * 0.837);
    (0.694 * wheels).max(0.61 * (1. - smooth(trail * 0.593))) * headland
}

pub(super) fn edge(p: Vec2) -> f32 {
    let Vec2 { x, y } = p;
    // Keep the circuit, the apple rows, launch lanes and the homestead clear.
    if (-213.0..69.).contains(&x) && (-257.0..-78.).contains(&y)
        || (-152.0..31.).contains(&x) && (-45.0..99.).contains(&y)
    {
        return -24.;
    }
    let u = x + 7.61 * (0.047 * y + 0.021 * x).sin() + 2.71 * (0.147 * y - 0.089 * x).cos();
    let v = y + 6.43 * (0.042 * x - 0.026 * y).cos() + 2.67 * (0.163 * x + 0.078 * y).sin();
    let at = vec2(u, v);
    let mut d = -24_f32;
    if x < -122. {
        d = d
            .max(stand(at, vec2(-191., 39.), vec2(23., 101.)))
            .max(stand(at, vec2(-172., 45.), vec2(18., 49.)))
            .max(stand(at, vec2(-223., 67.), vec2(43., 28.)))
            .max(stand(at, vec2(-254., 37.), vec2(17., 30.)))
            .max(stand(at, vec2(-228., 126.), vec2(54., 37.)))
            .max(stand(at, vec2(-247., -92.), vec2(24., 78.)))
            .max(stand(at, vec2(-304., -157.), vec2(64., 25.)))
            .max(stand(at, vec2(-367., 103.), vec2(32., 149.)));
        // A timber haul road is the natural extension of the orchard run.
        d = d.min(verge(p));
    }
    if y > 87. {
        d = d
            .max(stand(at, vec2(-105., 129.), vec2(68., 17.)))
            .max(stand(at, vec2(34., 165.), vec2(28., 78.)))
            .max(stand(at, vec2(-31., 208.), vec2(51., 29.)))
            .max(stand(at, vec2(-144., 249.), vec2(87., 22.)));
    }
    if x > 26. {
        d = d
            .max(stand(at, vec2(63., 75.), vec2(11., 52.)))
            .max(stand(at, vec2(143., -53.), vec2(14., 42.)))
            .max(stand(at, vec2(208., 13.), vec2(41., 12.)))
            .max(stand(at, vec2(237., -82.), vec2(21., 45.)))
            .max(stand(at, vec2(159., 169.), vec2(25., 49.)))
            .max(stand(at, vec2(172., 86.), vec2(49., 18.)))
            .max(stand(at, vec2(247., 122.), vec2(33., 61.)))
            .max(stand(at, vec2(307., -49.), vec2(52., 32.)))
            .max(stand(at, vec2(334., 53.), vec2(20., 101.)))
            .max(stand(at, vec2(228., -236.), vec2(94., 28.)));
    }
    if y < -40. {
        d = d
            .max(stand(at, vec2(-102., -61.), vec2(38., 11.)))
            .max(stand(at, vec2(-157., -63.), vec2(23., 18.)))
            .max(stand(at, vec2(57., -57.), vec2(12., 17.)))
            .max(stand(at, vec2(-68., -308.), vec2(139., 24.)))
            .max(stand(at, vec2(-233., -245.), vec2(18., 63.)));
    }
    if (65.0..128.).contains(&x) {
        d = d.min((x - stream(y)).abs() - 9.);
    }
    d
}

pub(super) fn floor(p: Vec2, crop: Vec4, variation: f32, bur: f32) -> (Vec4, f32) {
    let d = edge(p);
    if d < -8. {
        return (crop, 0.);
    }
    let litter = vec4(0.36, 0.323, 0.171, 0.492) + vec4(0.084, 0.06, 0.027, 0.227) * variation;
    let fern = vec4(0.295, 0.389, 0.139, 0.988) + vec4(0.071, 0.048, 0.029, 0.026) * bur;
    let deep = smooth((d + 0.6 - 1.75 * bur) * 0.086);
    let verge = smooth((d + 7.8 + bur) * 0.169);
    (crop.lerp(fern.lerp(litter, deep), verge), deep * verge)
}

pub(super) fn build(s: &mut Scene) {
    // Stratified sampling holds planting density while correlated gaps
    // opening through the middle of a stand create short weaving routes.
    let mut seed = Seed(0xa912_4357);
    for j in -59_i16..=54 {
        for i in -67_i16..=62 {
            let y = f32::from(j) * 5.95 + seed.range(-2.41, 2.41);
            let x = f32::from(i) * 6.46 + seed.range(-2.69, 2.69) + (y * 0.243).sin() * 1.97;
            let p = vec2(x, y);
            let d = edge(p);
            if d < -6. || verge(p) < -0.5 || dirt(p) > 0.205 {
                continue;
            }
            let mut rng = Seed(x.to_bits().rotate_left(11) ^ y.to_bits());
            let age =
                smooth(0.55 + (x * 0.092 - y * 0.071).cos() * 0.43 + rng.range(-0.174, 0.196));
            let wet = (y * 0.049 + x * 0.079).cos();
            let interior = smooth((d + 2.) * 0.097);
            let root = earth(x, y);
            if d > 0. && (d > 2.3 || rng.range(0., 1.) < 0.66) {
                let height =
                    (7.4 + age * 10.74) * (0.7 + 0.42 * interior) * rng.range(0.823, 1.119);
                let shade = rng.range(0., 1.) + 0.19 * wet;
                let kind = if shade < 0.39 * interior {
                    SPRUCE
                } else if shade < 0.591 * interior {
                    PINE
                } else if shade < 0.59 {
                    BIRCH
                } else if shade < 0.878 {
                    ALDER
                } else {
                    ASPEN
                };
                tree(s, root, height, kind, &mut rng);
            }
            let chance = if d < 2. { 0.72 } else { 0.22 };
            if rng.range(0., 1.) < chance {
                scrub(s, root, age, wet, &mut rng);
            }
        }
    }
    margins::build(s);
}

fn tree(s: &mut Scene, foot: Vec3, h: f32, hue: Paint, rng: &mut Seed) {
    let bend = vec3(rng.range(-0.079, 0.067), rng.range(-0.087, 0.07), 0.852);
    let top = foot + bend * h;
    let bark = if hue == BIRCH {
        WHITE_BARK
    } else if hue == PINE {
        [0.47, 0.264, 0.135, 17.]
    } else {
        BARK
    };
    let width = if hue == BIRCH { 0.021 } else { 0.029 };
    s.limb(foot - Vec3::Z * 0.341, top, (h * width).min(0.475), bark);
    let foliage = tint(hue, rng.range(0.772, 1.166));
    if hue == SPRUCE {
        let w = h * rng.range(0.337, 0.56);
        s.batch.conifer(
            foot.lerp(top, 0.684),
            vec3(w, w * 0.942, h * 0.893),
            foliage,
        );
        return;
    }
    let habit = if hue == BIRCH {
        Habit::Birch
    } else if hue == PINE {
        Habit::Pine
    } else {
        Habit::Broadleaf
    };
    let wind = Vec2::from_angle(rng.range(0., TAU)).extend(0.);
    let (broad, tall, start) = if hue == PINE {
        (0.501, 0.255, 0.783)
    } else if hue == BIRCH {
        (0.341, 0.543, 0.535)
    } else {
        (0.622, 0.492, 0.57)
    };
    let width = broad * h;
    let mass = vec3(width, width * rng.range(0.769, 1.045), h * tall);
    let fork = foot.lerp(top, start);
    s.batch.foliage(
        habit,
        fork + wind * (0.143 * width),
        mass,
        tint(foliage, 0.884),
    );
    s.batch.foliage(
        habit,
        top - wind * (0.151 * width),
        mass * vec3(0.79, 0.925, 0.871),
        foliage,
    );
    if hue == PINE || (h > 11. && foot.truncate().length_squared() < 31_000.) {
        let branch = fork + wind * (width * 0.46) + Vec3::Z * h * 0.165;
        s.limb(fork, branch, h * 0.013, bark);
        s.batch
            .foliage(habit, branch, mass * 0.581, tint(foliage, 1.117));
    }
}

fn scrub(s: &mut Scene, foot: Vec3, age: f32, wet: f32, rng: &mut Seed) {
    let h = rng.range(0.57, 1.39) + age * 1.37;
    let hue = if wet > 0.38 {
        [0.541, 0.393, 0.112, 22.]
    } else {
        [0.323, 0.414, 0.116, 22.]
    };
    let offset = Vec2::from_angle(rng.range(0., TAU));
    let p = foot.truncate() + offset * h * 0.631;
    let bush = earth(p.x, p.y);
    s.batch.foliage(
        Habit::Shrub,
        bush + Vec3::Z * h * 0.202,
        vec3(1.63, 1.453, 1.) * h,
        tint(hue, 0.8),
    );
    let stem = bush + (offset * h * 0.22).extend(h * 0.683);
    offshoot(s, bush - Vec3::Z * 0.104, stem, 0.042, BARK);
    s.batch
        .foliage(Habit::Shrub, stem, vec3(1.112, 0.988, 0.849) * h, hue);
    if foot.truncate().length_squared() < 36_100. {
        let p = p + offset.perp() * 1.131;
        let root = earth(p.x, p.y) - Vec3::Z * 0.111;
        let height = rng.range(0.531, 1.031);
        s.batch.tuft(
            root + Vec3::Z * height * 0.5,
            vec3(0.766, 0.697, height),
            Quat::IDENTITY,
            [0.347, 0.467, 0.142, 27.],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Place, TestSite};

    #[test]
    fn both_woodland_lines_rejoin_and_the_birches_have_contacts() {
        let site = TestSite::for_place(Place::Appelbacken);
        let course = site.course();
        for lane in [ride, bridleway] {
            for step in -274_i16..-133 {
                let at = |i| {
                    let x = f32::from(i);
                    (earth(x, lane(x)) + 1.65 * Vec3::Z).to_array()
                };
                let (a, b) = (at(step), at(step + 1));
                assert_eq!(course.clearance(a, b, 0.56), 1., "{a:?} to {b:?}");
                assert_eq!(course.clearance(b, a, 0.56), 1., "{b:?} to {a:?}");
            }
        }
        let p = earth(-193., bridleway(-193.) + 3.8) + Vec3::Z;
        assert!(course.clearance((p - Vec3::Y).into(), (p + Vec3::Y).into(), 0.18) < 0.7);
    }

    #[test]
    fn willow_banks_leave_the_open_water_clear() {
        let site = TestSite::for_place(Place::Appelbacken);
        let course = site.course();
        for i in -99_i16..97 {
            let at = |i| {
                let y = f32::from(i);
                [stream(y), y, WATER + 0.92]
            };
            assert_eq!(course.clearance(at(i), at(i + 1), 0.32), 1., "{i}");
        }
    }

    #[test]
    fn ridge_has_a_tree_layer_and_continuous_open_ride() {
        let mut scene = Scene::default();
        build(&mut scene);
        let count = scene
            .batch
            .surfaces()
            .filter(|s| s.paint[3] == 22. && s.size.z > 3.)
            .count();
        let low = scene
            .batch
            .surfaces()
            .filter(|s| s.paint[3] == 22. && s.size.z < 1.7)
            .count();
        assert!(count > 1600 && low > 350, "{count} crowns, {low} bushes");
        for x in -336_i16..=-160 {
            let at = f32::from(x);
            assert!(edge(vec2(at, ride(at))) <= -5.99);
        }
        for y in -70_i16..=80 {
            let at = f32::from(y);
            assert!(edge(vec2(stream(at), at)) <= -8.99);
        }
    }

    #[test]
    fn standing_grain_stays_in_the_unharvested_rows() {
        let mut scene = Scene::default();
        fields::standing(&mut scene);
        let mut count = 0;
        for stem in scene.batch.surfaces() {
            let p = stem.center - stem.rotation * Vec3::Z * stem.size.z * 0.5;
            assert!(p.z <= earth(p.x, p.y).z);
            assert!(edge(p.truncate()) < -3.99);
            assert!(dirt(p.truncate()) < 0.229);
            count += 1;
        }
        assert!(count > 200);
        assert!(scene.fixtures.is_empty());
    }
}
