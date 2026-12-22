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
    let fork = vec3(seed.range(-0.51, 0.51), seed.range(-0.76, 0.76), 3.8);
    let trunk = point(fork);
    limb(s, point(Vec3::NEG_Z * 0.44), trunk, 1.1 * scale, BARK);
    for i in 0_i16..9 {
        let azimuth = f32::from(i) * TAU / 9. + seed.range(-0.08, 0.08);
        let outward = vec3(azimuth.cos(), azimuth.sin(), 0.);
        let across = outward.cross(Vec3::Z);
        let root = base + outward * scale * seed.range(1.33, 2.45);
        let exposed = earth(root.x, root.y) - Vec3::Z * 0.21;
        let buttress = point(0.21 * outward + Vec3::Z * seed.range(0.68, 1.72));
        limb(s, exposed, buttress, scale * seed.range(0.25, 0.38), BARK);
        let ridge = point(fork + outward * 0.446 - Vec3::Z * 0.09);
        beam(
            s,
            base + scale * outward * 0.482,
            ridge,
            0.127 * scale,
            tint(BARK, seed.range(0.83, 1.16)),
        );
        let radius = seed.range(4.5, 6.9);
        let rise = if i % 2 == 0 {
            seed.range(0.4, 1.71)
        } else {
            seed.range(2.36, 4.)
        };
        let elbow = point(fork + outward * radius * 0.51 + Vec3::Z * rise);
        let tip = elbow
            + scale
                * (outward * radius * 0.52
                    + Vec3::Z * seed.range(1.27, 3.03)
                    + across * seed.range(-1.04, 1.04));
        limb(s, trunk, elbow, 0.59 * scale, BARK);
        limb(s, elbow, tip, 0.311 * scale, BARK);
        for side in [-1., 1.] {
            let shoot = tip + scale * (side * 1.38 * across + Vec3::Z * seed.range(0.53, 2.13));
            limb(
                s,
                elbow.lerp(tip, 0.35),
                shoot,
                0.142 * scale,
                tint(BARK, 0.84),
            );
            let paint = if i % 3 == 0 { tint(hue, 1.11) } else { hue };
            cluster(s, shoot, 3.16 * scale, paint, &mut seed);
        }
        let top = point(fork + outward * 2.69 + Vec3::Z * seed.range(7., 9.52));
        limb(s, elbow, top, 0.227 * scale, BARK);
        cluster(s, top, 4.93 * scale, tint(hue, 1.13), &mut seed);
    }
    cluster(
        s,
        point(Vec3::Z * 13.41),
        5.34 * scale,
        tint(hue, 1.19),
        &mut seed,
    );
}

fn cluster(s: &mut Scene, p: Vec3, width: f32, hue: Paint, seed: &mut Seed) {
    let outer = width * vec3(1., 0.87, 0.764);
    s.batch.crown(p, outer, tint(hue, 0.82));
    // Keep an inner obstruction for the woody crown but allow light brush
    // through the fringe, where individual leaf positions are approximate.
    s.collider(p, outer * 0.395);
    for i in 0_i16..5 {
        let a = TAU * f32::from(i) * 0.2 + seed.range(-0.43, 0.43);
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
    let knee =
        base.lerp(fork, 0.52) + vec3(seed.range(-0.08, 0.106), seed.range(-0.083, 0.081), 0.);
    limb(
        s,
        base - Vec3::Z * 0.16,
        knee + Vec3::Z * 0.061,
        0.266 * scale,
        BARK,
    );
    limb(
        s,
        knee,
        fork + Vec3::Z * 0.044,
        0.207 * scale,
        tint(BARK, 1.14),
    );
    let rotation = seed.range(0., TAU);
    let tint_tree = tint(APPLE, seed.range(0.876, 1.153));
    let limbs = match seed.0 % 4 {
        0 => 4,
        1 => 6,
        _ => 5u16,
    };
    for i in 0..limbs {
        let r = f32::from(i) * (TAU / f32::from(limbs)) + rotation + seed.range(-0.19, 0.27);
        let axis = vec3(r.cos(), r.sin(), 0.);
        let across = axis.cross(Vec3::Z);
        let bent =
            fork + scale * (axis * seed.range(0.462, 0.938) + Vec3::Z * seed.range(0.231, 0.82));
        let top = bent
            + scale
                * (axis * seed.range(0.378, 0.832)
                    + across * seed.range(-0.48, 0.44)
                    + Vec3::Z * seed.range(0.528, 1.546));
        limb(s, fork, bent, 0.14 * scale, BARK);
        limb(s, bent, top, 0.088 * scale, tint(BARK, 0.92));
        let size = scale
            * vec3(
                seed.range(1.71, 2.49),
                seed.range(1.732, 2.455),
                seed.range(1.42, 2.21),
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
            let outward = base + axis * scale * seed.range(0.331, 0.686);
            let root = earth(outward.x, outward.y) - Vec3::Z * 0.089;
            rod(s, base.lerp(knee, 0.443), root, 0.127 * scale, shade);
            if seed.range(0., 1.) > 0.24 {
                let limb = spur - Vec3::Z * 0.394 * scale;
                rod(s, spur, limb, 0.024, BARK);
                for j in -1..=1i16 {
                    let twig = limb
                        + scale
                            * (across * f32::from(j) * 0.168 + axis * seed.range(-0.077, 0.068)
                                - Vec3::Z * seed.range(0.047, 0.203));
                    rod(s, limb, twig, 0.011, BARK);
                    apple_at(s, twig - Vec3::Z * 0.033, &mut seed);
                }
            }
            if seed.range(0., 1.) > 0.45 {
                let p = base + axis * seed.range(0.61, 1.991);
                apple_at(s, earth(p.x, p.y) + Vec3::Z * 0.039, &mut seed);
            }
        }
    }
    let center = fork + Vec3::Z * 2.137 * scale;
    s.batch.crown(
        center,
        vec3(2.61, 2.72, 1.92) * scale,
        tint(tint_tree, 1.096),
    );
    s.collider(
        center - Vec3::Z * 0.5 * scale,
        vec3(2.58, 2.46, 1.92) * scale,
    );
}

fn apple_at(s: &mut Scene, p: Vec3, seed: &mut Seed) {
    let paint = if seed.range(0., 1.) < 0.281 {
        [0.882, 0.653, 0.164, 4.]
    } else {
        [0.738, 0.163, 0.068, 4.]
    };
    let size = seed.range(0.071, 0.105);
    s.batch.sphere(
        p,
        vec3(size, size, size * 0.958),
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
            let p = vec2(x, y) + along * (length * t) + across * seed.range(-8., 8.);
            if (p.x - stream(p.y)).abs() < 7. {
                continue;
            }
            let size = seed.range(8., 19.);
            let foot = earth(p.x, p.y);
            let tip = foot + vec3(seed.range(-0.9, 0.9), seed.range(-0.79, 0.79), size * 0.86);
            let color = if i % 5 == 0 {
                BIRCH
            } else if i % 7 == 0 {
                GOLD
            } else {
                FIR
            };
            let trunk = if color == BIRCH { SILVER } else { BARK };
            limb(s, foot - Vec3::Z * 0.33, tip, size * 0.033, trunk);
            if color == FIR {
                let center = foot.lerp(tip, 0.662);
                let width = size * seed.range(0.332, 0.502);
                let crown = vec3(width, width * 0.947, size * 0.872);
                s.batch
                    .conifer(center, crown, tint(FIR, seed.range(0.82, 1.26)));
                continue;
            }
            for (height, diameter) in [(0.51, 0.56), (0.695, 0.491), (0.854, 0.35)] {
                let center = foot.lerp(tip, height);
                let width = diameter * size * seed.range(0.85, 1.085);
                let crown = vec3(width, width * 0.942, size * 0.535);
                let hue = tint(color, 0.54 + height * 0.69);
                s.batch.crown(center, crown, hue);
            }
        }
    }
}
