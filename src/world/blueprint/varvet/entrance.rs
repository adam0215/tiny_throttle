//! Seaward face of the caisson. The service crossing is stopped midway
//! through a lift. Between the two leaves the full height of the cut is open.
use super::*;

const SPAN_X: f32 = 160.;
const OLD_GREEN: Paint = [0.185, 0.342, 0.279, 19.];
const TREATED: Paint = [0.246, 0.221, 0.173, 17.];

pub(super) fn build(s: &mut Scene) {
    for (side, angle) in [(-1., 0.93), (1., 0.496)] {
        let edge = vec3(SPAN_X, -33. + side * 12., 7.);
        bank(s, edge, side);
        leaf(s, edge, side, angle);
    }
    bridge_house(s, vec3(152.4, -49.7, 7.));
    white_marks(s);
}

// The sheet pile runs independently of the stone coping. Newer lengths
// overlap repairs to the original timber rubbing strakes.
fn bank(s: &mut Scene, edge: Vec3, side: f32) {
    let at = |x, y, z| vec3(x, edge.y - y * side, z);
    s.obb(
        at(141., 0.097, 3.21),
        vec3(54., 0.244, 6.52),
        Quat::IDENTITY,
        IRON,
    );
    s.solid(at(141., 0.082, 6.767).into(), [54., 1.05, 0.468], CEMENT);
    s.trim(at(141., 0.24, 0.65).into(), [54., 0.13, 1.31], TREATED);
    for j in 0..31_u16 {
        let n = f32::from(j);
        let x = 114.81 + 1.732 * n;
        let tint = weathered(RUST, 0.752 + 0.20 * (1.71 * n + side).cos());
        s.trim(at(x, 0.253, 3.29).into(), [0.79, 0.314, 6.52], tint);
    }
    for (x, height, tint) in [
        (118., 5.6, OAK),
        (122.1, 5.31, TREATED),
        (128.7, 5.96, OAK),
        (134., 5.7, TREATED),
        (142.4, 5.16, OAK),
        (150., 5.17, TREATED),
        (154.4, 5.8, OAK),
        (165.7, 5.41, TREATED),
    ] {
        let height = height + 0.15 * side;
        let two = matches!(x, 118. | 128.7 | 165.7);
        let center = at(x, 0.53, 6.32 - height * 0.5);
        let width = if two { 1.24 } else { 0.552 };
        s.solid(center.into(), [width, 0.502, height], tint);
        for dz in [0.352, 1.122, height - 0.64] {
            let at = center + Vec3::Z * (height * 0.5 - dz);
            s.batch.block(at, vec3(width + 0.081, 0.625, 0.136), IRON);
            wire(s, at, at - Vec3::Y * side * 0.386, 0.091, ZINC);
        }
        if two {
            for dx in [-0.46, 0.46] {
                let base = at(x + dx, -1.23, 7.);
                pipe(s, base, base + Vec3::Z * 0.721, 0.526, IRON);
                column(s, base + Vec3::Z * 0.71, 0.349, 0.142, YELLOW);
            }
        }
    }
    // Chafing rails take the impact of an incoming ship.
    for sign in [-1., 1.] {
        let p = edge + vec3(sign * 2.49, -0.503 * side, -4.07);
        s.solid(p.into(), [1.13, 1.2, 5.85], SLIP);
        for dx in [-0.381, 0., 0.381] {
            s.trim(
                (p + vec3(dx, -side * 0.696, 0.279)).into(),
                [0.355, 0.413, 4.59],
                RUBBER,
            );
        }
    }
}

fn leaf(s: &mut Scene, edge: Vec3, side: f32, angle: f32) {
    let q = Quat::from_rotation_x(-side * angle);
    let pivot = edge + vec3(0., 0.389 * side, 0.024);
    let at = |x, along, above| pivot + q * vec3(x, -side * along, above);
    let steel = if side > 0. { OLD_GREEN } else { TEAL };
    s.obb(at(0., 6.15, 0.21), vec3(4.96, 12.33, 0.234), q, ROAD);
    for t in [-1., 1.] {
        let x = t * 2.527;
        let hub = pivot + Vec3::X * x;
        s.solid(
            (hub + vec3(0., 0.36 * side, -0.81)).into(),
            [1.84, 2.4, 1.69],
            CEMENT,
        );
        pipe(s, hub - Vec3::X * 0.89, hub + Vec3::X * 0.89, 1.23, IRON);
        wire(
            s,
            hub + Vec3::X * 0.89 * t,
            hub + Vec3::X * 1.014 * t,
            0.786,
            YELLOW,
        );
        wire(
            s,
            hub + Vec3::X * 1.014 * t,
            hub + Vec3::X * 1.148 * t,
            0.381,
            RUST,
        );
        s.obb(at(x, 6.11, -0.051), vec3(0.278, 12.32, 0.8), q, steel);
        for h in [-0.48, 0.34] {
            s.batch
                .oriented(at(x, 6.11, h), vec3(0.416, 12.37, 0.115), q, SEA_GREEN);
        }
        s.batch.oriented(
            at(t * 2.078, 6.12, 0.34),
            vec3(0.148, 12.23, 0.032),
            q,
            CREAM,
        );
        for h in [0.992, 1.571] {
            wire(s, at(x, 0., h), at(x, 12.15, h), 0.103, CREAM);
        }
        for j in 0..7_u16 {
            let a = 2.025 * f32::from(j);
            wire(s, at(x, a, 0.32), at(x, a, 1.59), 0.089, steel);
        }
        let ram = hub + vec3(0., -side * 2.343, -4.4);
        hydraulic(s, ram, at(x, 5.61, -0.536), side, t);
        for p in [at(x, 12.15, 1.62), hub + Vec3::Z * 1.25] {
            column(s, p, 0.134, 0.291, BEACON);
        }
    }
    for n in 0..=9_u16 {
        let along = f32::from(n) * 1.345;
        s.obb(at(0., along, -0.128), vec3(5., 0.143, 0.387), q, steel);
        if n < 9 {
            let t = if n % 2 == 0 { -1.0 } else { 1.0 };
            girder(
                s,
                at(2.35 * t, along, -0.42),
                at(-2.35 * t, along + 1.345, -0.42),
                0.126,
                steel,
            );
        }
    }
    let barrier = edge + Vec3::Y * (side * 3.1);
    let p = barrier + Vec3::X * 2.61;
    s.solid((p + Vec3::Z * 0.629).into(), [0.591, 0.61, 1.258], YELLOW);
    let axle = p + Vec3::Z * 1.14;
    wire(s, axle, axle - Vec3::X * 5.31, 0.188, CREAM);
    for i in 0..5_u16 {
        let a = axle - Vec3::X * (0.62 + 1.04 * f32::from(i));
        wire(s, a, a - Vec3::X * 0.461, 0.192, RED);
    }
    let lamp = p + vec3(0.11, side * 0.651, 0.);
    pipe(s, lamp, lamp + Vec3::Z * 2.84, 0.126, IRON);
    s.trim((lamp + Vec3::Z * 2.682).into(), [0.477, 0.358, 0.878], IRON);
    for (h, paint) in [(2.479, RUBBER), (2.87, BEACON)] {
        wire(
            s,
            lamp + Vec3::Z * h,
            lamp + vec3(0., side * 0.233, h),
            0.294,
            paint,
        );
    }
}

// Paired trunnions bolt to the concrete toes of the crossing. The bearing
// eyes carry the pins and leave clearance for each cylinder to pivot.
fn hydraulic(s: &mut Scene, heel: Vec3, tip: Vec3, bank: f32, outer: f32) {
    let up = (tip - heel).normalize();
    let axis = Vec3::X * outer;
    let wall = Vec3::Y * bank;
    let body = heel.lerp(tip, 0.541);
    s.solid((heel + wall * 0.989).into(), [1.71, 0.481, 1.633], SLIP);
    s.trim((heel + wall * 0.756).into(), [1.617, 0.131, 1.441], IRON);
    for sign in [-1., 1.] {
        let lug = heel + Vec3::X * (0.532 * sign);
        wire(s, lug - axis * 0.084, lug + axis * 0.084, 0.947, TEAL);
        s.solid((lug + wall * 0.382).into(), [0.169, 0.819, 0.938], TEAL);
        girder(
            s,
            lug - Vec3::Z * 0.221,
            lug + wall * 0.747 - Vec3::Z * 0.662,
            0.136,
            IRON,
        );
        for z in [-0.516, 0., 0.516] {
            let bolt = heel + wall * 0.692 + vec3(0.71 * sign, 0., z);
            wire(s, bolt, bolt - wall * 0.102, 0.133, ZINC);
        }
    }
    pipe(s, heel, body, 0.7, OXIDE);
    pipe(s, body, tip, 0.427, ZINC);
    for ring in [heel + up * 0.553, body - up * 0.237, body] {
        wire(s, ring - up * 0.061, ring + up * 0.064, 0.805, IRON);
        wire(s, ring + up * 0.067, ring + up * 0.089, 0.749, ZINC);
    }
    for p in [heel, tip] {
        wire(s, p - axis * 0.678, p + axis * 0.678, 0.497, IRON);
        wire(s, p + axis * 0.615, p + axis * 0.719, 0.644, RUST);
        wire(s, p + axis * 0.709, p + axis * 0.767, 0.375, ZINC);
        wire(s, p + axis * 0.759, p + axis * 0.828, 0.227, IRON);
    }
    for sign in [-1., 1.] {
        let inlet = heel + up * 0.804 + axis * (0.374 * sign);
        let outlet = body - up * 0.457 + axis * (0.374 * sign);
        wire(s, inlet, outlet, 0.059, ZINC);
        for port in [inlet, outlet] {
            wire(
                s,
                port - axis * (0.147 * sign),
                port + axis * (0.087 * sign),
                0.122,
                IRON,
            );
        }
        catenary(
            s,
            inlet,
            heel + wall * 0.897 + axis * (0.64 * sign),
            0.879,
            0.072,
            RUBBER,
        );
    }
}

// Timber watch room above the oil pump. The balcony looks down both banks.
fn bridge_house(s: &mut Scene, p: Vec3) {
    let wall = [0.61, 0.195, 0.143, 26.];
    let room = p + Vec3::Z * 2.71;
    s.solid((p + Vec3::Z * 1.287).into(), [4.18, 3.54, 2.574], BRICK);
    s.solid(room.into(), [5.46, 5.091, 0.285], CEMENT);
    s.solid((room + Vec3::Z * 0.674).into(), [4.47, 3.45, 1.072], wall);
    s.solid((room + Vec3::Z * 3.013).into(), [4.78, 3.73, 0.305], wall);
    let top = room + Vec3::Z * 3.276;
    s.obb(
        top,
        vec3(5.347, 4.497, 0.183),
        Quat::from_rotation_x(-0.087),
        ROOF,
    );
    for side in [-1., 1.] {
        mullions(
            s,
            room + vec3(0., side * 1.72, 2.04),
            4.47,
            1.66,
            true,
            5,
            CREAM,
        );
        mullions(
            s,
            room + vec3(side * 2.235, 0., 2.04),
            3.45,
            1.66,
            false,
            3,
            CREAM,
        );
        handrail(
            s,
            room + vec3(side * 2.57, -2.36, 0.14),
            room + vec3(side * 2.57, 2.36, 0.14),
            4,
            CREAM,
        );
    }
    handrail(
        s,
        room + vec3(-2.57, 2.36, 0.14),
        room + vec3(2.57, 2.36, 0.14),
        4,
        CREAM,
    );
    let mast = top + vec3(-1.26, -0.71, 0.);
    wire(s, mast, mast + Vec3::Z * 3.76, 0.075, IRON);
    for z in [2.4, 3.35] {
        let t = mast + Vec3::Z * z;
        wire(s, t - Vec3::X * 0.783, t + Vec3::X * 0.783, 0.065, ZINC);
    }
    catenary(
        s,
        mast + Vec3::Z * 2.41,
        room + vec3(-2.44, -1.09, 0.14),
        1.81,
        0.041,
        RUBBER,
    );
    s.trim((p + vec3(0., 1.81, 1.11)).into(), [1.14, 0.161, 2.22], TEAL);
    s.trim(
        (p + vec3(0., 1.888, 1.659)).into(),
        [0.76, 0.091, 0.61],
        GLASS,
    );
    for x in [-0.42, 0.42] {
        let a = p + vec3(x, -2.511, 0.);
        wire(s, a, a + Vec3::Z * 3.76, 0.083, YELLOW);
    }
    for i in 0..10_u16 {
        let a = p + vec3(0., -2.511, 0.23 + 0.29 * f32::from(i));
        wire(s, a - Vec3::X * 0.422, a + Vec3::X * 0.422, 0.053, YELLOW);
    }
}

fn white_marks(s: &mut Scene) {
    // Replaceable tide board, alternating 10 cm bars and solid metre bands.
    for (x, sign) in [(138.6, -1.), (122.9, 1.)] {
        let at = vec3(x, -33. + sign * 11.53, 0.);
        s.trim((at + Vec3::Z * 2.781).into(), [0.49, 0.189, 5.87], CREAM);
        for i in 0..28_u16 {
            let h = f32::from(i) * 0.2;
            let long = i % 5 == 0;
            let mark = if long { 0.471 } else { 0.222 };
            s.trim(
                (at + vec3((mark - 0.47) * 0.5, -sign * 0.095, h)).into(),
                [mark, 0.024, 0.1],
                if long { RED } else { IRON },
            );
        }
    }
}
