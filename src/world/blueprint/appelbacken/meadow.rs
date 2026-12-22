//! Low landmarks delineate field boundaries from flight height. At ground
//! level they leave openings where existing farm tracks cross each boundary.
use super::*;

const RIPPLE: Paint = [0.18, 0.30, 0.29, 29.];
const LICHEN: Paint = [0.49, 0.49, 0.39, 21.];

pub(super) fn build(s: &mut Scene) {
    creek(s);
    bridge(s);
    for (a, b) in [
        ((-45., -35.), (-45., -5.)),
        ((-45., 5.), (-45., 30.)),
        ((-127., 34.), (-7., 34.)),
        ((5., 34.), (46., 34.)),
        ((-116., 96.), (-64., 96.)),
        ((-47., 96.), (18., 96.)),
        ((43., -46.), (43., -14.)),
        ((-149., 32.), (-149., 48.)),
        ((-149., 60.), (-149., 110.)),
    ] {
        paddock(s, vec2(a.0, a.1), vec2(b.0, b.1));
    }
    for (a, b) in [
        ((-125., -29.), (-55., -29.)),
        ((-53., -43.), (12., -43.)),
        ((49., -33.), (49., -6.)),
        ((48., 5.), (48., 26.)),
        ((-55., 21.), (-13., 21.)),
        ((128., -82.), (128., -18.)),
    ] {
        dry_stone(s, vec2(a.0, a.1), vec2(b.0, b.1));
    }
    let mut seed = Seed(1903);
    for (cx, cy, dx, dy) in [
        (-82., -9., 53., 22.),
        (196., -124., 92., 129.),
        (-268., 2., 73., 111.),
        (38., 96., 41., 60.),
        (-14., -57., 65., 16.),
    ] {
        for _ in 0..15 {
            let at = earth(
                cx + seed.range(-0.5, 0.5) * dx,
                cy + seed.range(-0.5, 0.5) * dy,
            );
            if dirt(at.truncate()) < 0.3 {
                bale(s, at, seed.range(-2., 2.));
            }
        }
    }
    // Three 35 m farm turbines on the distant ridge. Yaw and blade phase vary
    // slightly, so that the row remains readable from either side of the farm.
    for (x, y, angle, phase) in [
        (-327., -320., 0.7, 0.23),
        (-234., -377., 0.64, 1.4),
        (-102., -389., 0.72, 0.77),
    ] {
        turbine(s, earth(x, y), angle, phase);
    }
}

fn creek(s: &mut Scene) {
    // Each slab extends into the banks. This shares one horizontal datum
    // with collision, even where the centreline bends towards the bridge.
    for i in -64_i16..64 {
        let y = f32::from(i) * 8.;
        let a = vec2(stream(y), y);
        let b = vec2(stream(y + 8.), y + 8.);
        let mid = (a + b) * 0.5;
        let width = 8. + (b.x - a.x).abs();
        s.solid([mid.x, mid.y, WATER - 0.66], [width, 8., 1.32], RIPPLE);
    }
    let mut seed = Seed(237);
    for _ in 0..297 {
        let y = seed.range(-193., 219.);
        if y.abs() < 5. {
            continue;
        }
        let side = if seed.range(0., 1.) > 0.5 { 1. } else { -1. };
        let x = stream(y) + side * seed.range(3.2, 5.7);
        let rock = earth(x, y);
        let size = seed.range(0.35, 1.89);
        s.batch.crown(
            rock,
            vec3(size * 0.86, size, size * 0.8),
            tint(LICHEN, seed.range(0.68, 1.08)),
        );
        if size > 1.15 {
            s.collider(rock, vec3(size * 0.57, size * 0.73, size * 0.66));
        }
        if y.abs() < 48. {
            for j in -2_i16..=2 {
                let root = rock + vec3(0., 0.23 * f32::from(j), 0.);
                let h = seed.range(0.56, 1.05);
                s.batch.oriented(
                    root + Vec3::Z * h * 0.4,
                    vec3(0.042, 0.037, h),
                    Quat::from_rotation_y(seed.range(-0.26, 0.46)),
                    [0.59, 0.55, 0.27, 27.],
                );
            }
        }
    }
}

fn bridge(s: &mut Scene) {
    let p = vec3(stream(0.), 0., WATER + 2.59);
    s.solid((p - 0.129 * Vec3::Z).into(), [14.2, 4.65, 0.258], TIMBER);
    for sign in [-1., 1.] {
        let x = sign * 6.43;
        s.solid((p + vec3(x, 0., -1.03)).into(), [1.32, 5.31, 1.75], SHALE);
        s.obb(
            p + vec3(sign * 8.29, 0., -0.162),
            vec3(2.42, 4.66, 0.18),
            Quat::from_rotation_y(sign * 0.062),
            TIMBER,
        );
        for y in [-1.87, 1.87] {
            s.batch
                .block(p + vec3(x, y, -0.36), vec3(1.48, 0.71, 0.135), LICHEN);
        }
        let rail = p + Vec3::Y * sign * 2.2;
        s.solid(
            (rail + 1.176 * Vec3::Z).into(),
            [14.23, 0.14, 0.115],
            SILVER,
        );
        s.solid((rail - 0.293 * Vec3::Z).into(), [14.09, 0.23, 0.229], BARK);
        for i in -3_i16..=3 {
            let peg = rail + Vec3::X * (2.31 * f32::from(i));
            s.solid(
                (peg + Vec3::Z * 0.532).into(),
                [0.146, 0.147, 1.221],
                TIMBER,
            );
            if i != 3 {
                beam(
                    s,
                    peg + 0.13 * Vec3::Z,
                    peg + vec3(2.31, 0., 1.11),
                    0.087,
                    SILVER,
                );
                beam(
                    s,
                    peg + 1.11 * Vec3::Z,
                    peg + vec3(2.31, 0., 0.13),
                    0.082,
                    SILVER,
                );
            }
        }
    }
    for i in -31_i16..=31 {
        s.batch.block(
            p + Vec3::X * (f32::from(i) * 0.225),
            vec3(0.219, 4.62, 0.037),
            tint(SILVER, 0.83 + 0.037 * f32::from(i.rem_euclid(5))),
        );
    }
}

fn bale(s: &mut Scene, foot: Vec3, angle: f32) {
    let q = Quat::from_rotation_z(angle) * Quat::from_rotation_x(FRAC_PI_2);
    let at = foot + Vec3::Z * 0.675;
    s.pillar(at, vec3(1.45, 1.45, 1.31), q, STRAW);
    for side in [-1., 1.] {
        s.batch.cylinder(
            at + q * Vec3::Z * side * 0.338,
            vec3(1.463, 1.463, 0.023),
            q,
            SILVER,
        );
    }
    for (d, depth, shade) in [
        (1.26, 1.319, 0.93),
        (1.19, 1.326, 1.),
        (0.83, 1.332, 0.88),
        (0.75, 1.34, 1.),
        (0.26, 1.351, 0.79),
    ] {
        s.batch
            .cylinder(at, vec3(d, d, depth), q, tint(STRAW, shade));
    }
}

fn paddock(s: &mut Scene, a: Vec2, b: Vec2) {
    let mut last = earth(a.x, a.y);
    let mut d: f32 = 0.;
    let length = a.distance(b);
    loop {
        let p = a.lerp(b, d / length);
        let at = earth(p.x, p.y);
        s.solid((at + Vec3::Z * 0.622).into(), [0.13, 0.13, 1.419], SILVER);
        if d > 0. {
            for h in [0.47, 1.13] {
                let mid = (last + at) * 0.5 + Vec3::Z * h;
                let q = Quat::from_rotation_arc(Vec3::X, (at - last).normalize());
                s.obb(mid, vec3(at.distance(last), 0.076, 0.13), q, SILVER);
            }
        }
        if d == length {
            break;
        }
        last = at;
        d = (d + 3.).min(length);
    }
}

fn dry_stone(s: &mut Scene, a: Vec2, b: Vec2) {
    let mut seed = Seed(198);
    let mut d = 0.;
    let v = (b - a).normalize();
    let len = a.distance(b);
    while d < len {
        let l = (len - d).min(1.17);
        let p = a + v * (d + 0.5 * l);
        let at = earth(p.x, p.y);
        let q = Quat::from_rotation_z(v.to_angle());
        let h = seed.range(0.64, 0.82);
        s.obb(
            at + Vec3::Z * 0.218,
            vec3(l, 0.486, h),
            q,
            tint(SHALE, seed.range(0.73, 1.08)),
        );
        for i in 0_i16..3 {
            let x = f32::from(i - 1) * 0.336;
            let y = seed.range(-0.085, 0.085);
            let block = at + q * vec3(x, y, h - 0.087);
            s.batch.oriented(
                block,
                vec3(0.46, 0.6, 0.348),
                q * Quat::from_rotation_y(seed.range(-0.31, 0.31))
                    * Quat::from_rotation_z(seed.range(-0.36, 0.36)),
                tint(LICHEN, seed.range(0.74, 1.13)),
            );
        }
        d += l;
    }
}

fn turbine(s: &mut Scene, foot: Vec3, angle: f32, phase: f32) {
    let tower = [0.865, 0.861, 0.799, 4.];
    let q = Quat::from_rotation_z(angle);
    let hub = foot + Vec3::Z * 32.;
    s.pillar(
        foot + Vec3::Z * 15.64,
        vec3(1.47, 1.47, 32.89),
        Quat::IDENTITY,
        tower,
    );
    s.pillar(
        foot + Vec3::Z * 4.3,
        vec3(1.87, 1.87, 10.36),
        Quat::IDENTITY,
        tower,
    );
    s.obb(hub, vec3(5.15, 2.25, 2.15), q, tower);
    let cap = hub + q * Vec3::X * 3.;
    s.batch.sphere(cap, vec3(2.09, 2.03, 2.03), tower);
    for i in 0_i16..3 {
        let blade = q * Quat::from_rotation_x(phase + f32::from(i) * TAU / 3.);
        for (height, chord, offset) in [(3.1, 0.82, 0.), (8.55, 0.68, 0.11), (14., 0.48, 0.24)] {
            s.obb(
                cap + blade * vec3(0., offset, height),
                vec3(0.204, chord, 5.57),
                blade,
                tower,
            );
        }
    }
}
