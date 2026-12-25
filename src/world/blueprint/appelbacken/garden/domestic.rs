//! The garden is in use. A bike rests against the roadside fence, a coffee
//! break was interrupted on the porch and sheets dry behind the woodshed.
use super::*;

const ENAMEL: Paint = [0.163, 0.324, 0.37, 26.];
const LINEN: Paint = [0.895, 0.852, 0.756, 24.];

pub(super) fn build(s: &mut Scene) {
    s.group(Vec3::ZERO, vec3(-12.72, -10.751, YARD), 0.047, bicycle);
    s.group(Vec3::ZERO, vec3(-15.27, -33.28, YARD), -0.108, laundry);
    post(s, vec3(-6.624, -10.72, YARD));
    porch(s, vec3(-6.55, -18.814, YARD + 0.444));
    barrel(s, vec3(-15.616, -19.001, YARD));
    tap(s, vec3(-16.1, -23.592, YARD + 0.764));
    for (x, y, scale) in [
        (-14.55, -19.031, 0.934),
        (-14.046, -19.145, 0.625),
        (-3.151, -18.903, 1.146),
    ] {
        let p = vec3(x, y, YARD);
        s.pillar(
            p + Vec3::Z * 0.254 * scale,
            vec3(0.522, 0.522, 0.501) * scale,
            Quat::IDENTITY,
            TERRACOTTA,
        );
        s.batch.cylinder(
            p + Vec3::Z * 0.451 * scale,
            vec3(0.582, 0.582, 0.092) * scale,
            Quat::IDENTITY,
            tint(TERRACOTTA, 1.182),
        );
        for n in 0..7i16 {
            let f = f32::from(n) * 2.399 + scale;
            let tip = p + vec3(
                f.cos() * 0.22,
                f.sin() * 0.231,
                0.733 + 0.132 * (f * 6.442).cos(),
            ) * scale;
            rod(s, p + Vec3::Z * 0.47 * scale, tip, 0.024, LEAF);
            s.batch.crown(
                tip,
                vec3(0.297, 0.254, 0.297) * scale,
                tint(LEAF, 1.1 + f.sin() * 0.187),
            );
            s.batch.crown(
                tip + Vec3::Z * 0.109 * scale,
                Vec3::splat(0.191 * scale),
                if n % 4 == 0 { LINEN } else { FALU },
            );
        }
    }
}

fn post(s: &mut Scene, p: Vec3) {
    let box_at = p + Vec3::Z * 1.252;
    s.solid((p + Vec3::Z * 0.628).into(), [0.128, 0.119, 1.286], SILVER);
    s.solid(box_at.into(), [0.445, 0.312, 0.571], ENAMEL);
    s.batch.oriented(
        box_at + vec3(0., 0.023, 0.288),
        vec3(0.467, 0.361, 0.041),
        Quat::from_rotation_x(-0.177),
        tint(ENAMEL, 1.176),
    );
    s.batch.block(
        box_at + vec3(0., 0.168, 0.162),
        vec3(0.349, 0.027, 0.051),
        TAR,
    );
    s.batch.block(
        box_at + vec3(0., 0.162, 0.071),
        vec3(0.171, 0.019, 0.067),
        LINSEED,
    );
    s.batch.block(
        box_at + vec3(-0.241, 0.052, 0.184),
        vec3(0.033, 0.023, 0.393),
        ZINC,
    );
    s.batch.block(
        box_at + vec3(-0.241, 0.123, 0.339),
        vec3(0.03, 0.155, 0.094),
        FALU,
    );
}

fn bicycle(s: &mut Scene) {
    // The thin bars and pedals stay permeable around the original contact.
    s.collider(vec3(0., 0., 0.543), vec3(1.792, 0.26, 1.082));
    asset::place(
        s,
        asset::CYKEL_ID,
        vec3(-0.01435, 0.0003, 0.53545),
        Vec3::from_array(asset::CYKEL.pack.size),
        Quat::IDENTITY,
    );
}

fn laundry(s: &mut Scene) {
    for x in [-4., 4.] {
        s.pillar(
            vec3(x, 0., 1.214),
            vec3(0.107, 0.107, 2.528),
            Quat::IDENTITY,
            SILVER,
        );
    }
    asset::place(
        s,
        asset::TVATT_ID,
        asset::WASH_LINE,
        Vec3::from_array(asset::TVATT.pack.size),
        Quat::IDENTITY,
    );
}

fn porch(s: &mut Scene, p: Vec3) {
    s.solid((p + Vec3::Z * 0.716).into(), [1.16, 0.653, 0.073], SILVER);
    for side in [-1., 1.] {
        for y in [-0.241, 0.257] {
            beam(
                s,
                p + vec3(side * 0.536, y, 0.017),
                p + vec3(-side * 0.442, y, 0.71),
                0.041,
                LINSEED,
            );
        }
        let offset = vec3(side * 0.98, 0.11, 0.);
        s.group(Vec3::ZERO, p + offset, -0.937 * side, chair);
    }
    let pot = p + vec3(-0.143, -0.092, 0.761);
    for (h, d, l, paint) in [
        (0.136, 0.141, 0.274, ENAMEL),
        (0.259, 0.156, 0.023, TAR),
        (0.297, 0.075, 0.045, RUBBER),
    ] {
        s.batch
            .cylinder(pot + Vec3::Z * h, vec3(d, d, l), Quat::IDENTITY, paint);
    }
    rod(
        s,
        pot + vec3(-0.061, 0., 0.105),
        pot + vec3(-0.158, 0., 0.234),
        0.038,
        ENAMEL,
    );
    for d in [vec3(0.232, 0.087, 0.), vec3(-0.342, 0.199, 0.)] {
        s.batch.cylinder(
            p + d + Vec3::Z * 0.802,
            vec3(0.096, 0.096, 0.103),
            Quat::IDENTITY,
            LINEN,
        );
        s.batch.cylinder(
            p + d + Vec3::Z * 0.857,
            vec3(0.076, 0.076, 0.008),
            Quat::IDENTITY,
            BARK,
        );
    }
}

fn chair(s: &mut Scene) {
    s.collider(Vec3::Z * 0.44, vec3(0.517, 0.559, 0.889));
    for sign in [-1., 1.] {
        let foot = Vec3::X * 0.212 * sign;
        beam(
            s,
            foot + Vec3::Y * 0.262,
            foot + vec3(0., -0.317, 0.889),
            0.041,
            LINSEED,
        );
        beam(
            s,
            foot - Vec3::Y * 0.259,
            foot + vec3(0., 0.19, 0.453),
            0.043,
            LINSEED,
        );
    }
    for i in -2..=2i16 {
        s.batch.block(
            vec3(0., f32::from(i) * 0.091, 0.456),
            vec3(0.51, 0.084, 0.033),
            LINSEED,
        );
    }
    for h in [0.791, 0.882] {
        s.batch
            .block(vec3(0., -0.288, h), vec3(0.511, 0.037, 0.069), LINSEED);
    }
}

fn barrel(s: &mut Scene, p: Vec3) {
    s.pillar(
        p + Vec3::Z * 0.476,
        vec3(0.729, 0.729, 0.938),
        Quat::IDENTITY,
        TIMBER,
    );
    for z in [0.127, 0.739, 0.926] {
        s.batch.cylinder(
            p + Vec3::Z * z,
            vec3(0.744, 0.744, 0.064),
            Quat::IDENTITY,
            IRON,
        );
    }
    s.batch.cylinder(
        p + Vec3::Z * 0.962,
        vec3(0.67, 0.67, 0.012),
        Quat::IDENTITY,
        [0.106, 0.136, 0.139, 15.],
    );
}

fn tap(s: &mut Scene, p: Vec3) {
    rod(s, p, p - Vec3::X * 0.21, 0.038, ZINC);
    rod(
        s,
        p - Vec3::X * 0.19,
        p - Vec3::X * 0.19 + Vec3::Z * 0.117,
        0.023,
        ZINC,
    );
    s.batch.cylinder(
        p + vec3(-0.191, 0., 0.121),
        vec3(0.101, 0.101, 0.023),
        Quat::IDENTITY,
        FALU,
    );
    let center = p + vec3(-0.191, 0.287, -0.311);
    let hose = [0.166, 0.292, 0.121, 4.];
    for i in 0..54i16 {
        let at = |j: i16| {
            let a = f32::from(j) * TAU / 18.;
            center + vec3(f32::from(j) * 0.00169, 0.28 * a.cos(), 0.319 * a.sin())
        };
        rod(s, at(i), at(i + 1), 0.037, hose);
    }
    rod(s, p - Vec3::X * 0.19, center - Vec3::Y * 0.28, 0.036, hose);
    rod(
        s,
        center - Vec3::Y * 0.28,
        center + Vec3::Y * 0.28,
        0.038,
        ZINC,
    );
}
