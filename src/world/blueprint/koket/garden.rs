//! A short flight of steps leads from the dining area to a kitchen garden.
//! Keep flowers below the window heads and the apple canopies high enough
//! for late sun to reach the table. The glass itself closes the course.
use super::{
    super::planting::{Seed, apple},
    *,
};
use crate::world::foliage::Habit;

const LEAF: Paint = [0.287, 0.437, 0.178, 22.];
const RED: Paint = [0.615, 0.207, 0.141, 26.];
const FLAG: Paint = [0.694, 0.677, 0.609, 6.];

fn grass(x: f32, y: f32) -> Vec3 {
    vec3(x, y, ground(x, y))
}

pub(super) fn build(s: &mut Scene) {
    for (x, y, scale) in [
        (1.8, -6.8, 1.08),
        (-4.39, -8.84, 1.17),
        (8.44, -2.31, 1.23),
        (8.68, 1.84, 1.16),
        (5.88, 8.19, 1.34),
    ] {
        apple(s, grass(x, y), scale, true, grass);
    }

    let mut seed = Seed(4_873);
    // Continue the hedge past the sightline from the sink. Looking along
    // the glass from the hob reveals the north side of the garden too.
    for (origin, dir, count) in [
        (grass(-11., -12.82), Vec3::X, 22i16),
        (grass(13.89, -12.82), Vec3::Y, 21),
        (grass(-11.82, 2.), -Vec3::Y, 13),
        (grass(13.89, 11.63), -Vec3::X, 9),
        (grass(4.21, 11.63), -Vec3::Y, 4),
        (grass(-11.82, 2.), Vec3::X, 3),
    ] {
        let outward = dir.cross(Vec3::Z);
        for i in 0..count {
            let at = origin + dir * (1.17 * f32::from(i)) + outward * seed.range(-0.2, 0.4);
            let h = seed.range(2.06, 3.04);
            let tint = tint(LEAF, seed.range(0.82, 1.17));
            s.batch.foliage(
                Habit::Shrub,
                at + Vec3::Z * h * 0.4,
                vec3(2.17, 2.01, h),
                tint,
            );
            if i % 2 == 0 {
                let height = seed.range(5.5, 9.6);
                let foot = at + outward * seed.range(2.6, 5.2);
                let spread = seed.range(3.21, 5.75);
                s.batch.foliage(
                    Habit::Shrub,
                    foot + Vec3::Z * height * 0.33,
                    vec3(5.88, 5.43, height * 0.7),
                    [0.26, 0.388, 0.187, 22.],
                );
                s.batch.conifer(
                    foot + dir * seed.range(-1.24, 1.88) + Vec3::Z * height * 0.45,
                    vec3(spread, spread, height),
                    [0.208, 0.364, 0.224, 22.],
                );
            }
        }
    }

    // The path to the herb beds bends around a tree, under an old hedge.
    for i in 0..10i16 {
        let t = f32::from(i);
        let x = -0.2 - 0.037 * t * t;
        let y = -5.4 - 0.611 * t;
        s.batch.oriented(
            grass(x, y) + Vec3::Z * 0.022,
            vec3(0.873, 0.53, 0.087),
            Quat::from_rotation_z(-0.082 * t + seed.range(-0.051, 0.057)),
            tint(FLAG, seed.range(0.87, 1.)),
        );
    }
    for i in 0..13i16 {
        let p = vec3(-0.2, -3.48 - 0.122 * f32::from(i), -0.077);
        s.batch
            .block(p, vec3(2.4, 0.117, 0.065), tint(OAK, seed.range(0.78, 1.)));
    }
    s.trim([-0.2, -4.23, -0.175], [2.37, 1.564, 0.161], SAGE);
    s.trim([-0.2, -5.117, -0.189], [2.42, 0.24, 0.122], OAK);
    for x in [-2.64, 2.73] {
        bed(s, grass(x, -4.33), &mut seed);
    }
    for y in [-1.77, 1.63] {
        s.group(Vec3::ZERO, grass(5.78, y), FRAC_PI_2, |s| {
            bed(s, Vec3::ZERO, &mut seed)
        });
    }
    s.group(Vec3::ZERO, grass(-4.76, -10.78), 0.17, summerhouse);
    s.group(Vec3::ZERO, grass(10.49, 5.95), 2.39, summerhouse);
    s.group(Vec3::ZERO, grass(4.93, -10.4), -0.16, fence);
    s.group(Vec3::ZERO, grass(8.43, -8.29), FRAC_PI_2, fence);
    s.group(Vec3::ZERO, grass(9.46, 0.12), FRAC_PI_2, fence);
    s.group(Vec3::ZERO, grass(7.37, 8.03), -0.06, fence);
    border(s, grass(5.58, 4.19), Vec3::X, &mut seed);
    border(s, grass(4.4, -9.87), Vec3::X, &mut seed);
    border(s, grass(9., -2.46), Vec3::Y, &mut seed);
}

// White panicles catch the window light above the dark hedge.
fn border(s: &mut Scene, start: Vec3, along: Vec3, seed: &mut Seed) {
    for i in 0..7_i16 {
        let base = start + along * (f32::from(i) * 0.58);
        let h = seed.range(0.65, 1.15);
        let tint = tint(LEAF, seed.range(0.66, 0.91));
        s.batch.foliage(
            Habit::Shrub,
            base + Vec3::Z * h * 0.48,
            vec3(0.95, 0.94, h),
            tint,
        );
        for _ in 0..4 {
            let tip = base
                + vec3(
                    seed.range(-0.35, 0.35),
                    seed.range(-0.27, 0.27),
                    h * seed.range(0.78, 1.04),
                );
            let d = seed.range(0.11, 0.23);
            s.batch.foliage(
                Habit::Blossom,
                tip,
                vec3(d, d, d * 1.16),
                [0.937, 0.903, 0.718, 22.],
            );
        }
    }
}

fn bed(s: &mut Scene, p: Vec3, seed: &mut Seed) {
    s.batch
        .block(p + Vec3::Z * 0.134, vec3(2.19, 0.76, 0.27), tint(OAK, 0.72));
    s.batch.block(
        p + Vec3::Z * 0.27,
        vec3(2.108, 0.68, 0.056),
        [0.29, 0.212, 0.141, 7.],
    );
    for i in -3i16..=3 {
        let stem = p + vec3(f32::from(i) * 0.299, seed.range(-0.15, 0.15), 0.416);
        let hue = seed.range(0.91, 1.31);
        let h = seed.range(0.25, 0.61);
        s.batch
            .foliage(Habit::Shrub, stem, vec3(0.55, 0.54, h), tint(LEAF, hue));
        let petals = if i % 3 == 0 {
            [0.959, 0.861, 0.652, 22.]
        } else {
            [0.94, 0.415, 0.32, 22.]
        };
        s.batch.foliage(
            Habit::Blossom,
            stem + Vec3::Z * h * 0.43,
            vec3(0.215, 0.221, 0.191),
            petals,
        );
    }
}

fn fence(s: &mut Scene) {
    for z in [0.293, 0.85] {
        s.trim([0., -0.051, z], [7., 0.07, 0.086], tint(LINEN, 0.85));
    }
    for i in -20i16..=20 {
        let x = f32::from(i) * 0.175;
        let post = i % 10 == 0;
        let (w, h, d) = if post {
            (0.108, 1.19, 0.115)
        } else {
            (0.093, 0.912, 0.021)
        };
        s.trim([x, 0., 0.09 + 0.5 * h], [w, d, h], LINEN);
        if post {
            s.trim([x, 0., h + 0.09], [0.137, 0.137, 0.033], LINEN);
        }
    }
}

fn summerhouse(s: &mut Scene) {
    let roof = [0.519, 0.245, 0.153, 19.];
    s.trim([0., 0., 1.02], [3.212, 2.55, 2.046], RED);
    s.trim([0., 0., 0.055], [3.217, 2.56, 0.127], tint(FLAG, 0.69));
    s.batch.gable(
        vec3(0., 0., 2.465),
        vec3(3.21, 2.55, 0.852),
        Quat::IDENTITY,
        RED,
    );
    for side in [-1., 1.] {
        s.batch.oriented(
            vec3(0., side * 0.752, 2.431),
            vec3(3.64, 1.844, 0.106),
            Quat::from_rotation_x(-side * 0.585),
            roof,
        );
        // Overlapping runs of red pantiles, a white verge at each gable.
        for i in -10..=10_i16 {
            let x = f32::from(i) * 0.17;
            rod(
                s,
                vec3(x, 0., 2.986),
                vec3(x, side * 1.525, 1.975),
                0.078,
                tint(roof, 1.15),
            );
        }
        for x in [-1.815, 1.815] {
            s.batch.oriented(
                vec3(x, side * 0.757, 2.405),
                vec3(0.053, 1.868, 0.161),
                Quat::from_rotation_x(-side * 0.585),
                LINEN,
            );
            s.trim(
                [side * 1.60, x.signum() * 1.219, 1.016],
                [0.081, 0.163, 2.042],
                LINEN,
            );
        }
        s.trim([side * 1.562, 1.291, 1.018], [0.132, 0.055, 2.055], LINEN);
        s.trim([0., side * 1.51, 1.932], [3.647, 0.04, 0.127], LINEN);
    }
    rod(
        s,
        vec3(-1.85, 0., 3.005),
        vec3(1.85, 0., 3.005),
        0.147,
        roof,
    );
    for i in -10i16..=10 {
        s.trim(
            [f32::from(i) * 0.15, 1.28, 1.022],
            [0.034, 0.041, 2.053],
            tint(RED, 0.88),
        );
    }
    s.trim([0.63, 1.306, 0.937], [0.89, 0.051, 1.9], SAGE);
    for x in [0.17, 1.09] {
        s.trim([x, 1.339, 0.963], [0.082, 0.04, 1.926], LINEN);
    }
    s.trim([0.63, 1.339, 1.909], [1.028, 0.047, 0.092], LINEN);
    for z in [0.44, 1.356] {
        s.trim([0.63, 1.339, z], [0.69, 0.026, 0.7], tint(SAGE, 0.79));
    }
    rod(
        s,
        vec3(0.36, 1.34, 0.91),
        vec3(0.36, 1.39, 0.91),
        0.048,
        BRASS,
    );
    rod(
        s,
        vec3(0.36, 1.39, 0.91),
        vec3(0.49, 1.39, 0.91),
        0.027,
        BRASS,
    );
    s.trim([0.63, 1.462, 0.03], [1.17, 0.42, 0.102], FLAG);
    s.trim([-0.698, 1.317, 1.22], [0.872, 0.053, 1.014], LINEN);
    s.trim(
        [-0.698, 1.35, 1.22],
        [0.704, 0.016, 0.848],
        [0.225, 0.323, 0.368, 15.],
    );
    s.trim([-0.698, 1.367, 1.22], [0.038, 0.024, 0.88], LINEN);
    for z in [1.081, 1.361] {
        s.trim([-0.698, 1.367, z], [0.75, 0.024, 0.041], LINEN);
    }
    s.trim([-0.698, 1.35, 0.702], [0.982, 0.119, 0.062], LINEN);
    s.trim([-0.698, 1.415, 0.608], [0.875, 0.185, 0.178], SAGE);
    for i in -3..=3_i16 {
        let p = vec3(-0.698 + f32::from(i) * 0.133, 1.433, 0.748);
        s.batch
            .foliage(Habit::Shrub, p, vec3(0.31, 0.34, 0.29), LEAF);
        let petal = [0.96, 0.32, 0.28, 22.];
        s.batch.foliage(
            Habit::Blossom,
            p + vec3(0.02, 0.033, 0.108),
            Vec3::splat(0.14),
            petal,
        );
    }
}

#[test]
fn the_garden_stays_outside_the_four_walls() {
    let mut garden = Scene::default();
    build(&mut garden);
    for tree in garden
        .batch
        .surfaces()
        .filter(|part| part.paint[3] == LEAF[3])
    {
        let reach = 0.5 * tree.size.truncate().max_element();
        let gap = tree.center.abs() - vec3(4.8, 3.25, 0.);
        assert!(
            gap.x.max(gap.y) > reach,
            "crown {:?}, radius {reach}",
            tree.center
        );
    }
}
