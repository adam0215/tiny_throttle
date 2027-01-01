//! Two slipway aprons enclose the dry dock. Split the ground at the
//! perimeter of the pit so pilots can follow the keel down to the blocks.
use super::*;

pub(super) fn build(s: &mut Scene) {
    for (a, b, c, d, material) in [
        (-184., 168., -75., -52., CEMENT),
        (-184., -106., -52., -14., ROAD),
        // The channel outside the dry dock must remain open to the sea.
        (114., 168., -52., -45., CEMENT),
        (114., 168., -21., -14., CEMENT),
        (-184., 168., -14., 0., ROAD),
        (-184., 168., 0., 41., CEMENT),
        (-184., 168., 41., 145., ROAD),
    ] {
        s.solid(
            [(a + b) * 0.5, (c + d) * 0.5, 3.5],
            [b - a, d - c, 7.],
            material,
        );
    }
    s.solid([4., -33., 0.175], [220., 38., 0.35], SLIP);
    for j in -9..=8_i16 {
        let x = f32::from(j) * 19.;
        wall(s, x, j);
        if j % 3 == 0 {
            ladder(s, x + 6.);
            rescue(s, x + 4.65);
        }
        if matches!(j, -7 | -5 | -3 | -2 | 2 | 5 | 7) {
            scupper(s, x - 4.7);
        }
        let p = vec3(x, -73.72, 7.);
        bollard(s, p);
        if j % 2 == 0 {
            bollard(s, p + Vec3::X * 4.);
        }
    }
    lane(s);
    jetty(s);
    tug(s);
}

fn wall(s: &mut Scene, x: f32, berth: i16) {
    // Steel sheet piling. The oxidized belt just above the waterline
    // wraps the wooden rub strips at the front of the coping.
    s.trim([x, -75.12, 3.25], [19., 0.29, 6.5], RUST);
    s.trim([x, -75.25, 0.72], [19., 0.26, 1.44], SLIP);
    for j in -5..=5_i16 {
        let dx = f32::from(j) * 1.726;
        let salt = 0.5 + 0.5 * (dx * 6.33 + x * 8.199).sin();
        let finish = weathered(IRON, 0.894 + 0.263 * salt);
        s.trim([x + dx, -75.32, 3.25], [0.83, 0.49, 6.5], finish);
        // Sheet piling rolls inward on both edges. Follow the projected
        // width of the tie-back instead of capping it with a flat face.
        for sign in [-1., 1.] {
            s.batch.oriented(
                vec3(x + dx + sign * 0.523, -75.388, 3.239),
                vec3(0.431, 0.074, 6.472),
                Quat::from_rotation_z(sign * 0.953),
                weathered(finish, 0.742),
            );
        }
        let h = 0.941 + salt * 0.653;
        s.trim(
            [x + dx, -75.569, h * 0.5],
            [0.817, 0.021, h],
            weathered([0.213, 0.251, 0.176, 19.], 1. - salt * 0.164),
        );
    }
    s.trim([x, -75.18, 6.75], [19., 1.24, 0.52], SLIP);
    if berth % 2 == 0 || berth == -3 {
        berth_lamp(s, x - 2.86, berth % 4 == 0);
    }
    if matches!(berth, -7 | -3 | -2 | 4) {
        gauge(s, x + 3.36);
    }
    for dx in [-7.5, -1.7, 1.7] {
        s.trim([x + dx, -75.67, 3.68], [0.52, 0.39, 5.78], OAK);
        for z in [1.73, 6.17] {
            s.trim([x + dx, -75.67, z], [0.54, 0.49, 0.21], IRON);
        }
    }
    // Alternate laminated ship fenders with the older bolted oak shoes.
    // Offset the lower edge on the tug berths to follow the smaller hull.
    let oak = matches!(berth, -8 | -7 | -4 | -2 | 1 | 2 | 6 | 7);
    let z = if matches!(berth, -3 | -2) { 3.06 } else { 3.77 };
    s.solid([x, -75.91, z], [2., 0.72, 3.67], RUBBER);
    if oak {
        for i in -2..=2i16 {
            let dx = f32::from(i) * 0.392;
            let grain = (x + 5.3 * dx).cos();
            s.trim(
                [x + dx, -76.33, z + grain * 0.042],
                [0.372, 0.196, 3.508 + grain * 0.136],
                weathered(OAK, 0.822 + grain * 0.15),
            );
        }
        for h in [z - 1.32, z + 1.32] {
            s.trim([x, -76.459, h], [1.971, 0.095, 0.184], RUST);
            for dx in [-0.771, 0.771] {
                s.batch.hex(
                    vec3(x + dx, -76.515, h),
                    vec3(0.127, 0.127, 0.072),
                    Quat::from_rotation_x(PI * 0.5),
                    IRON,
                );
            }
        }
    } else {
        for dx in [-0.71, 0., 0.71] {
            s.trim([x + dx, -76.29, z], [0.37, 0.23, 3.53], RUBBER);
        }
        for sign in [-1., 1.] {
            s.trim([x, -76.282, z + sign * 1.733], [1.91, 0.14, 0.111], IRON);
        }
    }
    for sign in [-1., 1.] {
        let shoe = vec3(x + sign * 1.74, -75.89, 6.14);
        s.batch.block(shoe, vec3(0.273, 0.109, 0.342), RUST);
        wire(
            s,
            shoe,
            vec3(x + sign * 0.71, -76.19, z + 1.268),
            0.082,
            ZINC,
        );
    }
}

// Low, hooded lights on the seaward face of the coping. Keep the beam
// clear of the bollards and the two warps serving the tug.
fn berth_lamp(s: &mut Scene, x: f32, white: bool) {
    let head = vec3(x, -76.196, 6.193);
    let root = vec3(x, -75.72, 6.57);
    s.trim(root.into(), [0.324, 0.232, 0.489], RUST);
    wire(s, root, head + Vec3::Z * 0.286, 0.088, IRON);
    wire(s, head + Vec3::Z * 0.31, head, 0.12, IRON);
    s.trim(head.into(), [0.936, 0.557, 0.136], TEAL);
    let glow = if white { [0.788, 0.883, 1., 16.] } else { WARM };
    s.trim((head - Vec3::Z * 0.13).into(), [0.797, 0.464, 0.132], glow);
    for dx in [-0.417, -0.216, 0., 0.216, 0.417] {
        s.trim(
            (head + vec3(dx, 0., -0.15)).into(),
            [0.029, 0.499, 0.146],
            IRON,
        );
    }
}

fn gauge(s: &mut Scene, x: f32) {
    s.trim([x, -75.642, 1.09], [0.356, 0.214, 2.947], IRON);
    s.trim([x, -75.756, 1.12], [0.269, 0.066, 2.753], CREAM);
    for i in 0..12_u16 {
        let z = 0.087 + f32::from(i) * 0.2;
        let dx = if i % 5 == 0 { 0. } else { -0.064 };
        s.trim([x + dx, -75.795, z], [0.27 + 2. * dx, 0.021, 0.099], RED);
    }
}

// A cast storm outlet with a hinged, slightly open tidal flap. The grating
// above sits on the apron, behind the overhanging concrete coping.
fn scupper(s: &mut Scene, x: f32) {
    let at = vec3(x, -75.745, 2.19);
    let out = Vec3::NEG_Y;
    wire(s, at - out * 0.613, at, 0.802, IRON);
    wire(s, at - out * 0.054, at + out * 0.045, 1.028, RUST);
    wire(s, at, at + out * 0.058, 0.673, RUBBER);
    let hinge = at + vec3(0., -0.162, 0.387);
    wire(
        s,
        hinge - Vec3::X * 0.414,
        hinge + Vec3::X * 0.414,
        0.105,
        ZINC,
    );
    for sign in [-1., 1.] {
        s.batch.block(
            hinge + vec3(sign * 0.283, 0.082, 0.),
            vec3(0.091, 0.219, 0.18),
            IRON,
        );
    }
    let angle = -0.46 - 0.28 * x.sin();
    let flap = Quat::from_rotation_x(angle);
    let center = hinge - flap * Vec3::Z * 0.374;
    s.batch.cylinder(
        center,
        vec3(0.787, 0.787, 0.08),
        flap * Quat::from_rotation_x(PI * 0.5),
        weathered(TEAL, 0.781),
    );
    s.batch.oriented(
        center + flap * out * 0.046,
        vec3(0.097, 0.074, 0.698),
        flap,
        IRON,
    );
    s.drain(vec3(x, -73.067, 7.003));
}

// A lifebuoy on a galvanised fork beside each escape ladder. The opening
// is real, including when approaching at a grazing angle along the wall.
fn rescue(s: &mut Scene, x: f32) {
    let centre = vec3(x, -75.514, 8.19);
    let post = centre + Vec3::Y * 0.234;
    pipe(
        s,
        post - Vec3::Z * 1.19,
        post - Vec3::Z * 0.328,
        0.088,
        ZINC,
    );
    for side in [-1., 1.] {
        let bar = centre + vec3(side * 0.246, 0., -0.281);
        wire(s, post - Vec3::Z * 0.477, bar + Vec3::Y * 0.095, 0.05, IRON);
        wire(s, bar + Vec3::Y * 0.116, bar - Vec3::Y * 0.099, 0.05, IRON);
    }
    let next = TAU / 16.;
    for i in 0..16u16 {
        let turn = Quat::from_rotation_y((f32::from(i) + 0.5) * next);
        let color = if i % 4 == 0 {
            CREAM
        } else {
            [0.97, 0.261, 0.054, 4.]
        };
        s.batch.oriented(
            centre + turn * Vec3::Z * 0.356,
            vec3(0.171, 0.102, 0.114),
            turn,
            color,
        );
    }
}

fn ladder(s: &mut Scene, x: f32) {
    for dx in [-0.36, 0.36] {
        let foot = vec3(x + dx, -76.12, 0.4);
        wire(s, foot, foot + Vec3::Z * 7.52, 0.091, YELLOW);
        wire(
            s,
            foot + Vec3::Z * 7.52,
            foot + vec3(0., 1.52, 7.52),
            0.091,
            YELLOW,
        );
        wire(
            s,
            foot + vec3(0., 1.52, 7.52),
            foot + vec3(0., 1.52, 6.6),
            0.091,
            YELLOW,
        );
    }
    for j in 0..=20_u16 {
        let p = vec3(x, -76.12, 0.53 + f32::from(j) * 0.32);
        wire(s, p - Vec3::X * 0.36, p + Vec3::X * 0.36, 0.057, YELLOW);
    }
}

fn bollard(s: &mut Scene, p: Vec3) {
    s.batch
        .block(p + Vec3::Z * 0.07, vec3(1.47, 1.04, 0.14), IRON);
    for sign in [-1., 1.] {
        let center = p + Vec3::X * sign * 0.37;
        pipe(
            s,
            center + Vec3::Z * 0.14,
            center + Vec3::Z * 0.77,
            0.43,
            IRON,
        );
        column(s, center + Vec3::Z * 0.77, 0.307, 0.112, CRANE);
        column(s, center + Vec3::Z * 0.237, 0.281, 0.134, RUST);
        column(s, center + Vec3::Z * 0.408, 0.219, 0.124, ZINC);
        for dy in [-0.38, 0.38] {
            column(s, center + vec3(sign * 0.246, dy, 0.153), 0.07, 0.066, ZINC);
        }
    }
}

fn lane(s: &mut Scene) {
    for y in [-12.19, -1.66, 44., 55.1] {
        s.trim([-7., y, 7.002], [304., 0.144, 0.005], CREAM);
    }
    for i in -28..=25_i16 {
        let x = f32::from(i) * 5.5;
        for y in [-6.9, 49.5] {
            let age = 0.5 + 0.5 * (x * 9.137 + y * 2.983).cos();
            let tint = weathered(CREAM, 0.806 + 0.194 * age);
            if age > 0.842 {
                s.trim([x - 0.761, y, 7.002], [0.614, 0.143, 0.005], tint);
                s.trim([x + 0.719, y, 7.002], [0.701, 0.147, 0.005], tint);
                s.batch.oriented(
                    vec3(x - 0.113, y, 7.004),
                    vec3(0.767, 0.616, 0.008),
                    Quat::from_rotation_z(0.168 + x.sin() * 0.147),
                    weathered(ROAD, 0.756),
                );
            } else {
                s.trim([x, y, 7.002], [2.12, 0.146, 0.005], tint);
            }
        }
        if i % 2 == 0 {
            s.drain(vec3(x, -12.63, 7.003));
        }
    }
    for x in [-111., -49., 66., 125.] {
        for y in [-4.6, -9.1] {
            s.trim([x, y, 7.003], [1.92, 0.19, 0.006], CREAM);
            for sign in [-1., 1.] {
                let d = if y < -6. { -1. } else { 1. };
                s.batch.oriented(
                    vec3(x + d * 0.61, y + sign * 0.21, 7.004),
                    vec3(0.9, 0.192, 0.008),
                    Quat::from_rotation_z(-sign * d * 0.55),
                    CREAM,
                );
            }
        }
        for y in [-10.91, -3.07] {
            for dx in [-1.4, 1.4] {
                s.trim([x + dx, y, 7.003], [0.19, 1.41, 0.005], CREAM);
            }
        }
    }
    for x in [-139., -103., -70., -46., 62., 89., 120., 151.] {
        let foot = vec3(x, 0.96, 7.);
        let head = foot + vec3(0., -2.95, 9.12);
        pipe(s, foot, foot + Vec3::Z * 8.6, 0.169, ZINC);
        column(s, foot + Vec3::Z * 0.63, 0.214, 1.26, IRON);
        for dz in [1.32, 5.91, 8.48] {
            column(s, foot + Vec3::Z * dz, 0.118, 0.096, IRON);
        }
        s.batch.block(
            foot + vec3(0., -0.199, 0.684),
            vec3(0.211, 0.098, 0.491),
            ZINC,
        );
        let neck = foot + vec3(0., -0.46, 8.867);
        wire(s, foot + Vec3::Z * 8.55, neck, 0.147, ZINC);
        wire(s, neck, head, 0.131, ZINC);
        wire(
            s,
            foot + Vec3::Z * 7.884,
            foot + vec3(0., -1.312, 8.951),
            0.079,
            IRON,
        );
        // Cast aluminium hoods have a short finned driver at the heel.
        s.batch.block(head, vec3(0.559, 0.84, 0.164), IRON);
        for side in [-1., 1.] {
            column(s, head + Vec3::Y * side * 0.421, 0.283, 0.166, IRON);
            s.batch.oriented(
                head + vec3(side * 0.175, 0., 0.079),
                vec3(0.212, 0.831, 0.128),
                Quat::from_rotation_y(side * 0.473),
                ZINC,
            );
        }
        for j in -2..=2_i16 {
            s.batch.block(
                head + vec3(0., 0.233 + f32::from(j) * 0.112, 0.141),
                vec3(0.261, 0.062, 0.101),
                IRON,
            );
        }
        let light = if x == 89. { SLIP } else { WARM };
        s.batch
            .sphere(head - Vec3::Z * 0.083, vec3(0.479, 1.176, 0.168), light);
    }
    for (x, y) in [
        (-94., -8.8),
        (-82., -2.3),
        (-78., -10.2),
        (-58., -2.2),
        (-46., -7.),
        (8., -10.3),
        (62., -7.),
    ] {
        let p = vec3(x, y, 7.006);
        column(s, p, 0.417, 0.013, IRON);
        column(s, p + Vec3::Z * 0.008, 0.373, 0.011, SLIP);
        for i in -3..=3_i16 {
            s.batch.block(
                p + vec3(f32::from(i) * 0.08, 0., 0.017),
                vec3(0.031, 0.41, 0.009),
                IRON,
            );
        }
    }
}

// Cross-braced timber landing. Leave both centre lanes open below the deck.
fn jetty(s: &mut Scene) {
    s.solid([-134., -105., 6.719], [10., 60., 0.562], OAK);
    s.solid([-134., -140., 6.719], [45., 10., 0.562], OAK);
    for sign in [-1., 1.] {
        let x = -134. + 4.48 * sign;
        s.solid([x, -105., 6.06], [0.47, 60., 0.76], IRON);
        for i in 0..9_u16 {
            let at = vec3(x, -78. - 7. * f32::from(i), 0.);
            pipe(s, at, at + Vec3::Z * 5.96, 0.68, OAK);
            for z in [1.32, 5.31] {
                column(s, at + Vec3::Z * z, 0.39, 0.21, IRON);
            }
            if i == 8 {
                continue;
            }
            girder(s, at + Vec3::Z * 1.44, at + vec3(0., -7., 5.42), 0.22, TEAL);
            girder(s, at + vec3(0., -7., 1.44), at + Vec3::Z * 5.42, 0.22, TEAL);
        }
        for y in [-144., -136.] {
            s.solid([-134., y, 6.06], [45., 0.47, 0.76], IRON);
            for dx in [4.1, 12., 20.] {
                let at = vec3(-134. + dx * sign, y, 0.);
                pipe(s, at, at + Vec3::Z * 5.96, 0.76, OAK);
                bollard(s, at + Vec3::Z * 7.);
            }
        }
    }
    for x in [-155.7, -112.3] {
        handrail(s, vec3(x, -144.75, 7.), vec3(x, -135.25, 7.), 6, RED);
        column(s, vec3(x, -140., 8.09), 0.113, 2.18, CREAM);
        column(s, vec3(x, -140., 9.26), 0.192, 0.21, BEACON);
    }
}

// Workboat's authoring origin is the waterline. The pack, like all
// imported scenery, is centred on its bounds. Mooring lines end on the
// existing pair of quay bitts so the hull sits clear of the fenders.
fn tug(s: &mut Scene) {
    use crate::world::mesh::asset;
    let size = Vec3::from_array(asset::TUGBOAT.pack.size);
    let at = vec3(-45., -81.8, 0.);
    let yaw = Quat::from_rotation_z(-0.109);
    // Account for the rubber roller projecting beyond the fair bow.
    let center = at + yaw * vec3(0.193841, 0., size.z * 0.5 - 1.78);
    asset::place(s, asset::TUGBOAT_ID, center, size, yaw);
    for (x, rail, bollard, h, sag) in [
        (-8.205, 3.113, -57.37, 2.297, 0.87),
        (5.876, 2.684, -37.63, 2.301, 0.523),
    ] {
        let start = at + yaw * vec3(x, 1.953, h);
        let edge = at + yaw * vec3(x, rail, h + 0.288);
        let end = vec3(bollard, -73.72, 7.56);
        wire(s, start, edge, 0.093, OAK);
        catenary(s, edge, end, sag, 0.092, OAK);
    }
}
