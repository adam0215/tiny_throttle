//! Low landmarks delineate field boundaries from flight height. At ground
//! level they leave openings where existing farm tracks cross each boundary.
use super::*;

const LICHEN: Paint = [0.49, 0.49, 0.39, 21.];

pub(super) fn build(s: &mut Scene) {
    creek(s);
    bridge(s);
    for (a, b) in [
        ((-47.81, -36.), (-44.12, -5.2)),
        ((-43.77, 5.), (-44.68, 31.7)),
        ((-128., 30.97), (-7., 34.)),
        ((5., 34.), (46., 37.18)),
        ((-116., 101.), (-64., 96.)),
        ((-47., 95.48), (18., 93.37)),
        ((43., -46.), (46.17, -14.)),
        ((-152., 32.), (-149., 48.)),
        ((-149., 60.), (-153., 110.)),
    ] {
        paddock(s, vec2(a.0, a.1), vec2(b.0, b.1));
    }
    for (a, b) in [
        ((-125., -32.73), (-55., -28.42)),
        ((-53., -46.6), (12., -42.37)),
        ((49.4, -33.), (51.51, -6.)),
        ((51.91, 5.), (48., 26.)),
        ((-55., 21.), (-13., 25.56)),
        ((134., -82.), (129., -18.)),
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

// Match the two triangular faces under a root. On a bank the analytic
// height can differ materially from the rendered chord between two samples.
fn bank(x: f32, y: f32) -> Vec3 {
    let p = vec2(x, y);
    let at = (p * 0.5).floor() * 2.;
    let uv = (p - at) * 0.5;
    let a = ground(at.x, at.y);
    let b = ground(at.x + 2., at.y);
    let c = ground(at.x, at.y + 2.);
    let d = ground(at.x + 2., at.y + 2.);
    let slope = if uv.x >= uv.y {
        vec2(b - a, d - b)
    } else {
        vec2(d - c, c - a)
    };
    p.extend(a + slope.dot(uv))
}

fn creek(s: &mut Scene) {
    let mut seed = Seed(237);
    for side in [-1., 1.] {
        let mut y = -184.;
        while y < 192. {
            y += seed.range(0.39, 1.694);
            if y.abs() < 4.25 {
                continue;
            }
            let x = stream(y) + side * seed.range(2.654, 6.192);
            let foot = bank(x, y);
            let cluster = (y * 0.437 + side * 2.).sin();
            if cluster > -0.624 {
                let w = seed.range(0.214, 1.623);
                let outcrop = vec3(w * seed.range(0.72, 1.16), w, w * seed.range(0.451, 0.819));
                s.batch
                    .crown(foot, outcrop, tint(LICHEN, seed.range(0.627, 1.131)));
                if w > 0.71 {
                    s.collider(foot, outcrop * vec3(0.691, 0.774, 0.693));
                }
            }
            if cluster < 0.24 && y.abs() < 108. {
                let h = seed.range(0.618, 1.556);
                s.batch.crown(
                    foot + Vec3::Z * h * 0.276,
                    vec3(h * 1.196, h * 1.63, h),
                    [0.315, 0.368, 0.117, 22.],
                );
            }
            if y.abs() > 84. {
                continue;
            }
            for _ in 0..5 {
                let x = stream(y) + side * seed.range(2.227, 4.914);
                let p = bank(x, y + seed.range(-0.541, 0.629));
                if p.z < WATER - 0.18 {
                    continue;
                }
                let h = seed.range(0.346, 0.837);
                let lean = Quat::from_rotation_y(side * seed.range(-0.284, 0.042));
                s.batch.tuft(
                    p + lean * Vec3::Z * h * 0.5,
                    vec3(0.623, 0.511, h),
                    lean,
                    tint([0.457, 0.449, 0.165, 27.], seed.range(0.829, 1.262)),
                );
                if p.z < WATER + 0.464 && seed.range(0., 1.) > 0.442 {
                    let head = p + lean * Vec3::Z * (h + 0.243);
                    rod(s, p, head, 0.019, [0.409, 0.431, 0.131, 27.]);
                    s.batch.cylinder(
                        head,
                        vec3(0.041, 0.041, 0.205),
                        lean,
                        [0.348, 0.196, 0.131, 17.],
                    );
                }
            }
        }
    }

    // One bank has been coppiced. Leave the opposite bank open for a low
    // entry under the bridge and an upward turn into the oak forks.
    for y in [-31.6, -21.58, -9.6, 17.4, 28.28, 30.77, 51.48] {
        let sign = if y > 0. { 1. } else { -1. };
        let base = bank(stream(y) + sign * 5.973, y);
        for j in -2..=2i16 {
            let shoot = base
                + vec3(
                    seed.range(-1.298, 1.037),
                    f32::from(j) * 0.794,
                    seed.range(2.032, 4.417),
                );
            limb(
                s,
                base - Vec3::Z * 0.29,
                shoot,
                seed.range(0.124, 0.271),
                BARK,
            );
            s.batch.crown(
                shoot,
                vec3(2.231, 2.528, 3.376),
                tint([0.428, 0.453, 0.169, 22.], seed.range(0.65, 1.136)),
            );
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

// Follow the local ridge between survey marks. A buckled section changes
// both the visible rail and its physical contact normal.
fn boundary(a: Vec2, b: Vec2, d: f32) -> Vec3 {
    let v = (b - a).normalize();
    let fade = smooth(d.min(a.distance(b) - d) * 0.277);
    let at = a + v * d;
    let bend =
        (at.x * 0.166 + at.y * 0.234).sin() * 0.691 + (at.y * 0.317 - at.x * 0.279).cos() * 0.415;
    let p = at + v.perp() * bend * fade;
    bank(p.x, p.y)
}

fn paddock(s: &mut Scene, a: Vec2, b: Vec2) {
    let mut last = boundary(a, b, 0.);
    let mut seed = Seed(a.x.to_bits().rotate_left(11) ^ b.y.to_bits());
    let mut d: f32 = 0.;
    let length = a.distance(b);
    let mut last_height = 1.103;
    loop {
        let at = boundary(a, b, d);
        let height = seed.range(1.014, 1.173);
        let lean = Quat::from_rotation_x(seed.range(-0.066, 0.071));
        let grain = tint(SILVER, seed.range(0.82, 1.08));
        s.obb(
            at + Vec3::Z * (height * 0.54),
            vec3(0.126, 0.127, height + 0.298),
            lean,
            grain,
        );
        if d > 0. {
            let brace = d < 3.64 || d == length;
            for (f, g) in [(0.427, 0.427), (1., 1.), (0.427, 1.)] {
                if f != g && !brace {
                    continue;
                }
                let from = last + Vec3::Z * (f * last_height);
                let to = at + Vec3::Z * (g * height);
                let q = Quat::from_rotation_arc(Vec3::X, (to - from).normalize());
                s.obb(
                    (from + to) * 0.5,
                    vec3(from.distance(to), 0.079, 0.118),
                    q,
                    grain,
                );
            }
        }
        if d == length {
            break;
        }
        last = at;
        last_height = height;
        d += seed.range(2.62, 3.54);
        if length - d < 1.5 {
            d = length;
        }
    }
}

fn dry_stone(s: &mut Scene, a: Vec2, b: Vec2) {
    let mut seed = Seed(a.y.to_bits().rotate_left(13) ^ b.x.to_bits());
    let mut d = 0.;
    let len = a.distance(b);
    while d < len {
        let mut next = d + seed.range(0.994, 1.508);
        if len - next < 0.585 {
            next = len;
        }
        let from = boundary(a, b, d);
        let to = boundary(a, b, next);
        let at = (from + to) * 0.5;
        let q = Quat::from_rotation_arc(Vec3::X, (to - from).normalize());
        let span = from.distance(to);
        let h = seed.range(0.59, 0.816);
        s.obb(
            at + Vec3::Z * 0.218,
            vec3(span + 0.008, seed.range(0.488, 0.583), h),
            q,
            tint(SHALE, seed.range(0.73, 1.08)),
        );
        let stones = if span < 1.149 { 2_i16 } else { 3 };
        let unit = span / f32::from(stones);
        for i in 0..stones {
            let x = (f32::from(i) + 0.5) * unit - span * 0.5;
            let block = at + q * vec3(x, seed.range(-0.085, 0.085), h - 0.085);
            let rot = q
                * Quat::from_rotation_y(seed.range(-0.23, 0.23))
                * Quat::from_rotation_z(seed.range(-0.36, 0.36));
            s.obb(
                block,
                vec3(
                    unit + 0.055,
                    seed.range(0.42, 0.61),
                    seed.range(0.246, 0.421),
                ),
                rot,
                tint(LICHEN, seed.range(0.74, 1.13)),
            );
        }
        d = next;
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
