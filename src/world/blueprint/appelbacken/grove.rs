//! Old rows follow the contour around a machine track. The mossy oaks on
//! the boundaries have open forks and stepped boughs for dives and reversals.
use super::*;

const OAK: Paint = [0.415, 0.437, 0.167, 22.];
const GOLD: Paint = [0.773, 0.488, 0.101, 22.];
const APPLE: Paint = [0.361, 0.459, 0.146, 22.];
const BIRCH: Paint = [0.86, 0.724, 0.264, 22.];
const FIR: Paint = [0.225, 0.317, 0.212, 22.];

pub(super) fn build(s: &mut Scene) {
    for (x, y, scale, hue) in [
        (-30., 10., 0.82, GOLD),
        (-13., 14., 0.79, OAK),
        (32., -12., 1.17, GOLD),
        (29., 17., 1.06, OAK),
        (-38., -25., 0.95, OAK),
        (-61., 10., 1.04, GOLD),
        (-115., -15., 1.13, OAK),
        (-148., 69., 1.25, GOLD),
        (17., -65., 1.23, OAK),
        (72., 19., 1.05, OAK),
        (-113., -134., 1.14, GOLD),
        (137., 13., 1.21, GOLD),
    ] {
        oak(s, earth(x, y), scale, hue);
    }
    // Separate planting and pruning seeds keep flight lanes independent
    // of changes to the number of limbs, leaves or ripe apples on a tree.
    let mut row = Seed(206);
    for (y, start, end, rise) in [
        (39.65, -126., -12., 1.41),
        (48.31, -116., 0., -0.96),
        (59.48, -132., -17., 1.07),
        (67.11, -122., -13., 3.78),
        (76.17, -114., -2., 1.76),
        (83.34, -128., -13., 3.62),
        (91.08, -105., -35., -0.57),
    ] {
        let mut x = start;
        while x < end {
            let bow = 0.846 * (x * 0.074_f32 + y * 0.03).sin();
            let at = y + bow + rise * (x - start) / (end - start) + row.range(-0.49, 0.49);
            if (x + 58. + (at * 0.119).sin() * 2.8).abs() > 3.65 && row.range(0., 1.) > 0.123 {
                let base = earth(x, at);
                let scale = row.range(0.783, 1.242);
                let fruit = x > -32. || (at < 68. && x < -85.) || row.range(0., 1.) > 0.91;
                apple(s, base, scale, fruit);
            }
            x += row.range(5.74, 7.89);
        }
    }
    for p in [
        FARMHOUSE.world(-23.1, -21.2),
        FARMHOUSE.world(-2.44, -33.2),
        vec2(-53., 26.),
        vec2(2., 38.),
        vec2(-82., -9.),
    ] {
        apple(s, earth(p.x, p.y), 1.15, true);
    }
    for (x, y, angle) in [
        (-54., 44., 0.476),
        (-52.79, 43.46, 1.04),
        (-17., 46., -0.113),
        (-49., 61., 0.714),
    ] {
        let p = earth(x, y);
        s.group(p, Vec3::ZERO, angle, |s| garden::basket(s, p));
    }
    windbreaks(s);
}

fn oak(s: &mut Scene, base: Vec3, scale: f32, hue: Paint) {
    let mut seed = Seed(base.x.to_bits().rotate_left(13) ^ base.y.to_bits());
    let point = |p| base + scale * p;
    let heading = seed.range(0., TAU);
    let direction = |a: f32| vec3(a.cos(), a.sin(), 0.);
    let wind = direction(heading);
    let fork = point(wind * seed.range(-0.541, 0.263) + Vec3::Z * seed.range(3.21, 4.24));
    let leader = fork + scale * (wind * seed.range(0.624, 1.385) + Vec3::Z * 2.613);
    let high = leader + scale * (direction(heading + 1.175) * 1.464 + Vec3::Z * 3.294);
    let knee = base.lerp(fork, 0.477);
    s.limb(point(Vec3::NEG_Z * 0.294), fork, 1.647 * scale, BARK);
    s.limb(fork, leader, 0.883 * scale, tint(BARK, 0.95));
    s.limb(leader, high, 0.534 * scale, tint(BARK, 1.13));

    for i in 0..7u16 {
        let out = direction(heading + f32::from(i) * 2.399 + seed.range(-0.14, 0.188));
        let p = base + out * scale * seed.range(0.981, 1.854);
        let exposed = earth(p.x, p.y) - Vec3::Z * 0.075;
        let buttress = base.lerp(knee, seed.range(0.334, 0.653)) + out * 0.379 * scale;
        let thickness = scale * seed.range(0.469, 0.683);
        let bark = tint(BARK, seed.range(0.812, 1.047));
        // A broad root flares against the trunk, then bends along the turf.
        let side = out.cross(Vec3::Z);
        let bend = (heading + f32::from(i) * 1.974).sin();
        let knee = base.lerp(p, 0.581) + side * scale * bend * 0.126;
        let shoulder = earth(knee.x, knee.y) + Vec3::Z * thickness * 0.053;
        s.limb(buttress, shoulder, thickness, bark);
        s.limb(shoulder, exposed, thickness * 0.657, bark);
        if i % 2 == 0 {
            let toe = p + (out * 0.314 + side * 0.521) * scale;
            s.limb(
                shoulder,
                earth(toe.x, toe.y) - Vec3::Z * 0.083,
                thickness * 0.412,
                bark,
            );
        }
    }

    // Stagger the forks up the leader. Broken older limbs and the youngest
    // shoots near the top give each tree a different centre of gravity.
    for i in 0..11u16 {
        let t = f32::from(i) * 0.1;
        let axis = direction(heading + f32::from(i) * 2.399 + seed.range(-0.27, 0.28));
        let side = axis.cross(Vec3::Z);
        let root = if i < 5 {
            knee.lerp(fork, 0.427 + 1.31 * t)
        } else if i < 9 {
            fork.lerp(leader, (t - 0.412) * 2.457)
        } else {
            leader.lerp(high, 0.329 + (t - 0.901) * 4.68)
        };
        let length = seed.range(4.946, 7.982) * (1. - 0.562 * t * t);
        let elbow = root
            + scale
                * (axis * length * 0.392
                    + side * seed.range(-0.541, 0.434)
                    + Vec3::Z * seed.range(0.622, 2.327));
        let reach = elbow
            + scale
                * (axis * length * 0.317
                    + side * seed.range(-0.86, 0.988)
                    + Vec3::Z * seed.range(-0.285, 1.812));
        let thickness = scale * seed.range(0.431, 0.641) * (1. - 0.346 * t);
        let bark = tint(BARK, seed.range(0.842, 1.141));
        s.limb(root, elbow, thickness, bark);
        s.limb(elbow, reach, thickness * 0.661, bark);
        let bud = reach + scale * (axis * length * 0.293 + Vec3::Z * seed.range(0.684, 2.005));
        s.limb(reach, bud, thickness * 0.372, bark);
        let bloom = tint(hue, seed.range(0.81, 1.1));
        cluster(s, bud, scale * seed.range(3.152, 4.53), bloom, &mut seed);
        for sign in [-1., 1.] {
            let shoot = elbow
                + scale
                    * (side * sign * seed.range(1.054, 2.48)
                        + axis * seed.range(0.933, 2.553)
                        + Vec3::Z * seed.range(1.49, 4.193));
            let woody = elbow.lerp(reach, seed.range(0.1, 0.65));
            if seed.range(0., 1.) < 0.12 {
                s.limb(
                    woody,
                    woody.lerp(shoot, 0.39),
                    thickness * 0.385,
                    tint(SILVER, 0.8),
                );
                continue;
            }
            s.limb(woody, shoot, thickness * 0.316, bark);
            let sprout = shoot
                + scale
                    * (side * sign * seed.range(0.457, 1.176)
                        + Vec3::Z * seed.range(-0.216, 1.197));
            rod(s, shoot, sprout, 0.057 * scale, bark);
            s.batch.crown(
                sprout,
                vec3(3.43, 2.748, 2.96) * scale,
                tint(bloom, seed.range(0.906, 1.082)),
            );
            s.batch.crown(
                shoot,
                vec3(2.952, 3.349, 2.318) * scale,
                tint(bloom, seed.range(0.817, 1.024)),
            );
        }
    }
    for i in 0..4u16 {
        let crown = high
            + scale
                * (direction(heading + f32::from(i) * 1.6) * seed.range(1.07, 2.822)
                    + Vec3::Z * seed.range(1.671, 3.55));
        s.limb(high, crown, 0.244 * scale, BARK);
        cluster(
            s,
            crown,
            scale * seed.range(3.97, 5.51),
            tint(hue, 1.084),
            &mut seed,
        );
    }
}

fn cluster(s: &mut Scene, p: Vec3, width: f32, hue: Paint, seed: &mut Seed) {
    let outer = width * vec3(1., 0.87, 0.764);
    s.batch.crown(p, outer, tint(hue, 0.82));
    // Keep an inner obstruction for the woody crown but allow light brush
    // through the fringe, where individual leaf positions are approximate.
    s.collider(p, outer * 0.395);
    for i in 0_i16..4 {
        let a = TAU * f32::from(i) * 0.25 + seed.range(-0.452, 0.413);
        let offset = vec3(a.cos() * 0.33, a.sin() * 0.32, seed.range(-0.18, 0.274));
        let color = tint(hue, seed.range(0.81, 1.14) + offset.z * 0.35);
        s.batch
            .crown(p + offset * width, outer * seed.range(0.45, 0.82), color);
    }
}

fn apple(s: &mut Scene, base: Vec3, scale: f32, fruit: bool) {
    let mut seed = Seed(base.x.to_bits().rotate_left(9) ^ base.y.to_bits());
    let fork = base
        + vec3(
            seed.range(-0.327, 0.253),
            seed.range(-0.239, 0.242),
            seed.range(0.98, 1.54),
        ) * scale;
    let flare = vec3(seed.range(-0.08, 0.106), seed.range(-0.083, 0.081), 0.);
    s.limb(
        base - Vec3::Z * 0.176,
        fork + Vec3::Z * 0.052,
        0.266 * scale,
        BARK,
    );
    let rotation = seed.range(0., TAU);
    // A row shares pruning age, but the end trees get more sun and spread.
    // Propagate the same habit to limbs and their attached clusters.
    let age = (base.y * 0.531 + base.x * 0.035).sin();
    let spread = 1. + 0.274 * age;
    let rise = 1. - 0.208 * age;
    let rust = smooth((base.x * 0.166 - base.y * 0.212).cos() * 1.33 - 0.55);
    let tint_tree = tint(
        [
            APPLE[0] + 0.258 * rust,
            APPLE[1] - 0.037 * rust,
            APPLE[2],
            22.,
        ],
        seed.range(0.876, 1.153),
    );
    let limbs = match seed.0 % 4 {
        0 => 4,
        1 => 6,
        _ => 5u16,
    };
    for i in 0..limbs {
        let r = f32::from(i) * (TAU / f32::from(limbs)) + rotation + seed.range(-0.19, 0.27);
        let axis = vec3(r.cos(), r.sin(), 0.) * spread;
        let across = axis.cross(Vec3::Z);
        let junction = base.lerp(fork, 0.867 + 0.131 * (r * 2.713).sin());
        let bent = junction
            + scale * (axis * seed.range(0.462, 0.938) + Vec3::Z * seed.range(0.231, 0.82));
        let top = bent
            + scale
                * (axis * seed.range(0.378, 0.832)
                    + across * seed.range(-0.48, 0.44)
                    + Vec3::Z * (rise * seed.range(0.528, 1.546)));
        s.limb(junction, bent, 0.14 * scale, BARK);
        s.limb(bent, top, 0.088 * scale, tint(BARK, 0.92));
        let size = scale
            * vec3(
                seed.range(1.71, 2.49) * spread,
                seed.range(1.732, 2.455) * spread,
                seed.range(1.42, 2.21) * rise,
            );
        s.batch
            .crown(top, size, tint(tint_tree, seed.range(0.91, 1.112)));
        let spur = top
            + scale
                * (axis * seed.range(0.481, 0.744)
                    + across * seed.range(-0.471, 0.53)
                    + Vec3::Z * seed.range(-0.443, 0.68));
        rod(
            s,
            bent.lerp(top, 0.464),
            spur,
            0.049 * scale,
            tint(BARK, 1.15),
        );
        s.batch.crown(
            spur,
            size * seed.range(0.466, 0.713),
            tint(tint_tree, seed.range(0.91, 1.22)),
        );
        if fruit {
            let shade = tint(BARK, seed.range(0.89, 1.27));
            let outward = base + flare + axis * scale * seed.range(0.299, 0.617);
            let root = earth(outward.x, outward.y) - Vec3::Z * 0.089;
            s.limb(base.lerp(fork, 0.113), root, 0.149 * scale, shade);
            if seed.range(0., 1.) > 0.24 {
                let limb = spur - Vec3::Z * 0.394 * scale;
                rod(s, spur, limb, 0.024, BARK);
                for j in -1..=1i16 {
                    let twig = limb
                        + scale
                            * (across * f32::from(j) * 0.168 + axis * seed.range(-0.077, 0.068)
                                - Vec3::Z * seed.range(0.047, 0.203));
                    rod(s, limb, twig, 0.011, BARK);
                    apple_at(s, twig, false, &mut seed);
                }
            }
            if seed.range(0., 1.) > 0.45 {
                let p = base + axis * seed.range(0.61, 1.991);
                apple_at(s, earth(p.x, p.y), true, &mut seed);
            }
        }
    }
    let center = fork + Vec3::Z * 2.137 * scale;
    // The central leader carries the top tuft. Contact follows the wood
    // so the gaps between shoots stay flyable below and inside the crown.
    let bend = fork.lerp(center, 0.487) + flare * (1.36 * scale);
    s.limb(fork, bend, 0.129 * scale, BARK);
    s.limb(bend, center, 0.081 * scale, tint(BARK, 1.09));
    s.batch.crown(
        center,
        vec3(2.61, 2.72, 1.92) * scale,
        tint(tint_tree, 1.096),
    );
}

fn apple_at(s: &mut Scene, p: Vec3, fallen: bool, seed: &mut Seed) {
    let paint = if seed.range(0., 1.) < 0.281 {
        [0.882, 0.653, 0.164, 4.]
    } else {
        [0.738, 0.163, 0.068, 4.]
    };
    let size = seed.range(0.071, 0.105);
    let height = size * 0.958;
    let offset = if fallen { 0.437 } else { -0.427 };
    s.batch.sphere(
        p + Vec3::Z * height * offset,
        vec3(size, size, height),
        tint(paint, seed.range(0.858, 1.173)),
    );
}

fn windbreaks(s: &mut Scene) {
    let mut seed = Seed(0x720c);
    // Stagger the skyline and leave a wide passage between successive copses.
    for (x, y, length, angle, count) in [
        (-235., 104., 228., 1.64, 51),
        (-285., -152., 185., 1.27, 45),
        (44., 168., 129., 1.87, 36),
        (-189., 236., 162., -0.29, 42),
        (249., 130., 141., 0.62, 42),
        (318., -279., 216., 0.13, 51),
        (-49., -302., 129., 0.24, 34),
        (-41., 285., 162., 0.8, 41),
        (152., -33., 75., 1.43, 24),
        (-80., -63., 73., -0.29, 17),
        (11., -212., 57., 0.24, 11),
        (56., -44., 54., 1.42, 11),
        (-123., 130., 71., 0.09, 14),
        (74., 103., 111., 1.46, 21),
        (330., 60., 390., 1.63, 85),
        (-361., 36., 369., 1.69, 76),
        (0., 405., 639., 0.1, 142),
        (-117., -427., 565., 0.11, 116),
    ] {
        let along = Vec2::from_angle(angle);
        let across = along.perp();
        for i in 0_i16..count {
            let t = (f32::from(i) + seed.range(-0.39, 0.39)) / f32::from(count) - 0.5;
            let run = length * t;
            let shelter = 0.5 + 0.5 * (run * 0.088 + x * 0.037).cos();
            let wander = (run * 0.042 + y).sin() * 7.72 + (run * 0.091 + x).cos() * 2.63;
            let drift = if length < 80. { 0.17 } else { 1. };
            let gap = (0.117 * run).sin() * 3.17 * drift;
            let width = seed.range(-7.3, 7.3) * (0.673 + shelter * 0.81);
            let p = vec2(x, y) + along * (run + gap) + across * (width + drift * wander);
            if (p.x - stream(p.y)).abs() < 7. {
                continue;
            }
            let age = 0.697 + 0.281 * (p.x * 0.096 + p.y * 0.187).cos();
            let size = seed.range(8.8, 15.1) * (0.508 + 0.86 * age) * (0.67 + 0.47 * shelter);
            let foot = earth(p.x, p.y);
            let tip = foot + vec3(seed.range(-0.9, 0.9), seed.range(-0.79, 0.79), size * 0.86);
            let mix = 0.338 * (p.x * 0.08 + p.y * 0.046).sin() + seed.range(0., 1.);
            let color = if mix < 0.206 {
                BIRCH
            } else if mix > 0.836 {
                GOLD
            } else {
                FIR
            };
            let trunk = if color == BIRCH { SILVER } else { BARK };
            s.limb(foot - Vec3::Z * 0.33, tip, size * 0.033, trunk);
            if color == FIR {
                let center = foot.lerp(tip, 0.662 + 0.117 * shelter);
                let width = size * seed.range(0.263, 0.591);
                let crown = vec3(width, width * 0.947, size * (0.919 - 0.294 * shelter));
                s.batch
                    .conifer(center, crown, tint(FIR, seed.range(0.82, 1.26)));
                continue;
            }
            let wind = Vec2::from_angle(seed.range(0., TAU)).extend(0.);
            let spread = size * seed.range(0.061, 0.137);
            for (height, diameter, shift) in [
                (0.529, 0.562, 1.),
                (0.753, 0.463, -0.626),
                (0.922, 0.344, 0.324),
            ] {
                let center = foot.lerp(tip, height) + wind * spread * shift;
                let width = diameter
                    * size
                    * seed.range(0.806, 1.175)
                    * if color == BIRCH { 0.771 } else { 1.213 };
                let crown = vec3(
                    width,
                    width * seed.range(0.726, 1.047),
                    size * seed.range(0.451, 0.621),
                );
                let hue = tint(color, seed.range(0.431, 0.683) + height * 0.671);
                s.batch.crown(center, crown, hue);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::blueprint::Site;

    #[test]
    fn apple_crown_has_a_solid_leader_and_passable_leaf_fringe() -> Result<(), &'static str> {
        let mut scene = Scene::default();
        apple(&mut scene, earth(-53., 26.), 1., true);
        let site = Site::build(&scene);
        let course = site.course(&scene.obstacles);
        let crown = scene
            .batch
            .surfaces()
            .find(|s| s.paint[3] == 22. && s.size.x == 2.61)
            .ok_or("missing central apple crown")?;
        let gap = |y| {
            let at = |x| (crown.center + vec3(x, y, -0.19)).to_array();
            course.clearance(at(-0.49), at(0.49), 0.159)
        };
        assert_eq!(gap(1.05), 1., "tip of the crown is soft");
        assert!(
            (0.2..0.39).contains(&gap(0.)),
            "central branch at {}",
            gap(0.)
        );
        Ok(())
    }

    #[test]
    fn windfalls_nestle_into_sloping_turf() {
        let mut scene = Scene::default();
        for n in -19_i16..=-1 {
            apple(&mut scene, earth(f32::from(n) * 6.37, 39.43), 1., true);
        }
        let mut count = 0;
        for apple in scene.batch.surfaces().filter(|s| s.paint[3] == 4.) {
            let p = apple.center;
            let lift = p.z - earth(p.x, p.y).z;
            if lift < 0.24 {
                let depth = apple.size.z * 0.5 - lift;
                assert!((0.0..0.011).contains(&depth), "at {p:?}, depth {depth}");
                count += 1;
            }
        }
        assert!(count > 20);
    }
}
