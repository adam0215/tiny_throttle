//! Three storeys above the spring. The big forks and stilt roots are fixed.
//! Seeded recruits fill in their shade without closing the pilot corridors.
use super::*;

const BARK: Paint = [0.365, 0.216, 0.147, 17.];
const JADE: Paint = [0.097, 0.441, 0.261, 22.];
const LIME: Paint = [0.49, 0.69, 0.166, 22.];
const CORAL: Paint = [0.98, 0.228, 0.097, 22.];

fn radial(angle: f32) -> Vec3 {
    vec2(angle.cos(), angle.sin()).extend(0.)
}

fn fan(s: &mut Scene, tip: Vec3, span: f32, paint: Paint) {
    s.batch.palm(tip, vec3(span, span, span * 0.52), paint);
}

fn banyan(s: &mut Scene, at: Vec3, h: f32, seed: &mut Seed) {
    let twist = seed.range(0., TAU);
    let ankle = at + Vec3::Z * h * 0.26;
    let fork = at + (radial(twist) * 0.073 + Vec3::Z * 0.56) * h;
    s.limb(at - Vec3::Z * 0.5, ankle, h * 0.152, BARK);
    s.limb(ankle, fork, h * 0.115, BARK);
    for i in 0..6u16 {
        let a = twist + f32::from(i) * 2.399963;
        let dir = radial(a);
        let toe = at + dir * h * seed.range(0.13, 0.21);
        let knee = toe.lerp(ankle, 0.38) + Vec3::Z * h * 0.045;
        s.limb(ankle, knee, h * 0.06, BARK);
        s.limb(knee, root(toe.x, toe.y) - Vec3::Z * 0.3, h * 0.044, BARK);
        let reach = dir * seed.range(0.12, 0.32);
        let joint = fork + (reach * 0.77 + Vec3::Z * seed.range(0.07, 0.22)) * h;
        let tip = fork + (reach + Vec3::Z * seed.range(0.25, 0.45)) * h;
        s.limb(fork, joint, h * 0.064, BARK);
        s.limb(joint, tip, h * 0.043, BARK);
        let c = tint(JADE, seed.range(0.77, 1.31));
        s.batch.crown(tip, vec3(0.52, 0.48, 0.29) * h, c);
        fan(
            s,
            tip + Vec3::Z * h * 0.067,
            0.47 * h,
            tint(LIME, seed.range(0.61, 1.)),
        );
        if i % 2 == 0 {
            let from = joint.lerp(tip, 0.73);
            let end = from - Vec3::Z * h * seed.range(0.17, 0.37);
            s.limb(from, end, 0.088, [0.19, 0.30, 0.122, 17.]);
            for j in 1..5u16 {
                let p = from.lerp(end, f32::from(j) * 0.19);
                s.batch.crown(p, vec3(0.73, 0.59, 1.15), c);
            }
        }
    }
}

pub(super) fn build(s: &mut Scene) {
    let mut trees = Seed(1823);
    for (x, y, h) in [
        (-30., 9., 14.),
        (-26., -8., 16.),
        (-17., 14., 21.),
        (-12., -12., 19.),
        (-7., 29., 16.),
        (8., -24., 21.),
        (11., 31., 23.),
        (22., 20., 16.),
        (31., -13., 18.),
        (43., 14., 23.),
        (51., -10., 17.),
        (56., 8., 12.),
    ] {
        banyan(s, root(x, y), h, &mut trees);
    }

    inlet(s);
    understory(s);
    banks(s);
}

fn inlet(s: &mut Scene) {
    // A fallen leader lodged in a living fork, with a curtain of aerial
    // roots on the sheltered end. Keep the low channel open for a roll.
    let bend = vec3(-15., -6., 11.);
    let elbow = vec3(-14.3, -1.7, 12.27);
    let joint = vec3(-11.8, 4.7, 13.4);
    let fork = vec3(-12.2, 5.9, 10.8);
    let trunk = root(-13.1, 9.3);
    for (a, b, w) in [
        (root(-15., -10.) - Vec3::Z, bend, 1.81),
        (bend, elbow, 1.36),
        (elbow, joint, 1.02),
        (trunk - Vec3::Z, fork, 1.24),
        (fork, joint, 1.11),
        (joint, vec3(-12., 5.6, 16.9), 0.66),
        (fork, vec3(-9., 5.7, 14.), 0.86),
        (bend, vec3(-17., -7., 14.8), 0.81),
        (elbow, vec3(-15.2, 1.4, 11.8), 0.41),
    ] {
        s.limb(a, b, w, BARK);
    }
    let mut vines = Seed(8412);
    for (a, b) in [(bend, elbow), (elbow, joint), (fork, joint)] {
        for _ in 0..10 {
            let at = a.lerp(b, vines.range(0., 1.));
            let color = if vines.range(0., 1.) > 0.84 {
                CORAL
            } else {
                LIME
            };
            fan(
                s,
                at + Vec3::Z * 0.36,
                vines.range(1.09, 3.8),
                tint(color, vines.range(0.61, 1.)),
            );
            if at.y.abs() > 2.2 {
                let fall = vines.range(0.71, 4.7);
                let end = at + vec3(vines.range(-0.49, 0.44), 0., -fall);
                s.limb(at, end, 0.062, [0.25, 0.31, 0.114, 17.]);
                for i in [0.21, 0.48, 0.63, 0.87] {
                    let p = at.lerp(end, i);
                    fan(s, p, vines.range(0.3, 1.02), tint(JADE, 1.39));
                }
            }
        }
    }
}

fn understory(s: &mut Scene) {
    // Independent seeds let a thicket move without relocating its neighbours.
    for (x, y, spread, count) in [
        (-33., 7., 6., 21),
        (-29., -9., 5., 29),
        (-19., -15., 8., 52),
        (-21., 11., 7., 44),
        (-12., 22., 10., 53),
        (-9., -31., 7., 25),
        (3., -15., 9., 51),
        (7., 26., 9., 68),
        (21., 31., 6., 39),
        (23., -19., 11., 72),
        (35., -9., 9., 55),
        (33., 14., 8., 57),
        (48., -9., 8., 62),
        (50., 14., 8., 63),
        (57., 6., 5., 38),
    ] {
        let center = vec2(x, y);
        let mut seed = Seed(x.to_bits().rotate_left(13) ^ y.to_bits());
        for _ in 0..count {
            let d = radial(seed.range(0., TAU)).truncate();
            let [x, y] = (center + d * spread * seed.range(0.13, 1.)).to_array();
            if y.abs() < 3.8
                || (y + 19.).abs() < 3.4
                || x.abs() < 3.
                || pool(x, y) < 0.98
                || green(x, y) < seed.range(0.08, 0.86)
                || (x - 16.).abs() < 6. && y.abs() < 14.
            {
                continue;
            }
            let base = root(x, y);
            if base.z > 10. || (root(x + 0.65, y).z - base.z).abs() > 1.1 {
                continue;
            }
            let dir = radial(seed.range(0., TAU));
            let color = match seed.0 % 7 {
                0 | 1 => LIME,
                2 => [0.14, 0.54, 0.41, 22.],
                _ => JADE,
            };
            let foliage = tint(color, seed.range(0.79, 1.18));
            if seed.range(0., 1.) < 0.26 {
                let h = seed.range(3.6, 14.7);
                let joint = base + (dir * 0.056 + Vec3::Z * 0.58) * h;
                let tip = base + (dir * 0.157 + Vec3::Z) * h;
                s.limb(base - Vec3::Z * 0.31, joint, h * 0.041, BARK);
                s.limb(joint, tip, h * 0.029, BARK);
                let side = radial(seed.range(0., TAU));
                let scar = tip.lerp(joint, 0.08);
                for j in 0..5u16 {
                    let stem = scar.lerp(tip, f32::from(j) * 0.18);
                    s.batch.crown(
                        stem + radial(f32::from(j) * 2.4) * 0.014 * h,
                        vec3(0.051, 0.037, 0.068) * h,
                        [0.48, 0.36, 0.14, 22.],
                    );
                }
                fan(s, tip, 0.71 * h, foliage);
                if seed.0 % 3 == 1 {
                    let offshoot = tip + side * h * 0.17 - Vec3::Z * h * 0.14;
                    s.limb(joint, offshoot, h * 0.019, BARK);
                    fan(s, offshoot, 0.49 * h, tint(JADE, 1.15));
                }
                fan(s, tip + Vec3::Z * h * 0.049, 0.42 * h, tint(LIME, 0.86));
            } else {
                let w = seed.range(0.84, 4.2);
                let heart = base + Vec3::Z * w * 0.12;
                fan(s, heart, w, foliage);
                if seed.0 % 5 == 1 {
                    fan(s, heart + Vec3::Z * w * 0.12, w * 0.51, CORAL);
                }
            }
        }
    }
}

// Salt-tolerant rosettes at the dry edge and dark groups of waterside
// foliage in the coves. Clumps taper downslope toward the wet sand.
fn banks(s: &mut Scene) {
    let mut seed = Seed(167);
    for (x, y, w, wet) in [
        (-72., -5., 1.4, false),
        (-63., 4.7, 1.7, false),
        (-56., -4.3, 0.9, false),
        (-53., 5.3, 2.2, false),
        (-44., -4.4, 1.3, false),
        (-38., 6.2, 1.9, false),
        (-36., -6., 0.87, false),
        (-45., 48., 1.94, false),
        (-26., 57.3, 1.09, false),
        (-21., 3.4, 1.6, true),
        (-18., -6.1, 2.1, true),
        (-9., -10., 1.9, true),
        (-6., 8.4, 2.2, true),
        (18., -10.4, 1.45, true),
        (25., 9.2, 1.64, true),
        (37., -10.7, 2.32, true),
        (40., 9.6, 1.3, true),
        (50., -5.3, 1.65, true),
    ] {
        let pigment = if wet {
            JADE
        } else {
            [0.404, 0.479, 0.322, 22.]
        };
        for j in 0..14 {
            let a = radial(seed.range(0., TAU)) * seed.range(0., 2.8);
            let base = root(x + a.x, y + a.y * 0.58);
            if base.z < 3.51 {
                continue;
            }
            let span = w * seed.range(0.37, 1.35);
            let heart = base + Vec3::Z * span * 0.104;
            s.batch.palm(
                heart,
                vec3(span, span, span * 0.89),
                tint(pigment, seed.range(0.88, 1.43)),
            );
            if j % 4 == 0 {
                let bloom = heart + Vec3::Z * span * 0.31;
                super::super::planting::rod(s, heart, bloom, 0.022, pigment);
                fan(s, bloom, span * 0.35, CORAL);
                fan(
                    s,
                    bloom + Vec3::Z * 0.072,
                    span * 0.22,
                    [0.97, 0.64, 0.092, 22.],
                );
            }
        }
    }
}
