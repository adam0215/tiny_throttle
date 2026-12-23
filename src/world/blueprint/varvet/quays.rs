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
        wall(s, x);
        if j % 3 == 0 {
            ladder(s, x + 6.);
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
    skerries(s);
}

fn wall(s: &mut Scene, x: f32) {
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
    for dx in [-7.5, -1.7, 1.7] {
        s.trim([x + dx, -75.67, 3.68], [0.52, 0.39, 5.78], OAK);
        for z in [1.73, 6.17] {
            s.trim([x + dx, -75.67, z], [0.54, 0.49, 0.21], IRON);
        }
    }
    s.solid([x, -75.91, 3.77], [2., 0.72, 3.67], RUBBER);
    for dx in [-0.71, 0., 0.71] {
        s.trim([x + dx, -76.29, 3.77], [0.37, 0.23, 3.53], RUBBER);
    }
    for sign in [-1., 1.] {
        wire(
            s,
            vec3(x + sign * 1.74, -75.89, 6.14),
            vec3(x + sign * 0.71, -76.19, 5.04),
            0.082,
            ZINC,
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

fn skerries(s: &mut Scene) {
    let rock = [0.478, 0.412, 0.401, 21.];
    for (x, y, r, h) in [
        (-229., -135., 46., 5.),
        (-181., -251., 66., 14.),
        (-109., -244., 36., 7.),
        (-20., -302., 74., 10.),
        (107., -237., 30., 4.),
        (144., -253., 57., 13.),
        (244., -84., 53., 8.),
        (270., 23., 31., 6.),
        (182., 154., 74., 14.),
        (74., 186., 64., 10.),
        (-14., 195., 85., 25.),
        (-121., 174., 61., 13.),
        (-193., 155., 39., 7.),
    ] {
        for i in 0..13_u16 {
            let u = f32::from(i);
            let dir = u * 2.4 + x;
            let radius = r * 0.051 * u;
            let p = vec3(x + dir.sin() * radius, y + dir.cos() * radius * 0.81, 0.);
            let height = h * (1. - u * 0.056);
            let width = r * (1.12 - u * 0.041);
            s.batch
                .sphere(p, vec3(width, width * 0.764, height * 2.), rock);
            s.collider(
                p + Vec3::Z * height * 0.38,
                vec3(width * 0.59, width * 0.429, height * 0.76),
            );
            if i < 6 && h > 9. {
                for j in 0..4_u16 {
                    let t = f32::from(j) + u;
                    let root = p + vec3((t * 3.).sin() * 5., (t * 9.).cos() * 5., height - 1.6);
                    let crown = vec3(3.43, 3.69, 5.16 + (t * 3.).sin());
                    column(s, root + Vec3::Z * 2., 0.19, 4., OAK);
                    s.batch
                        .crown(root + Vec3::Z * 5.3, crown, [0.164, 0.253, 0.204, 22.]);
                }
            }
        }
    }
}
