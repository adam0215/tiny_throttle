//! The two generations of storage have different footprints. Containers
//! line up with the crane tracks, loose stock follows the truck approach.
use super::*;
use crate::world::mesh::asset;

pub(super) fn build(s: &mut Scene) {
    stacks(s);
    reels(s);
    corridor(s);
    trucks(s);
}

struct Freight {
    center: Vec3,
    size: Vec3,
    rotation: Quat,
    paint: Paint,
}

// Keep the yard numbers stable regardless of culling and draw order.
// The same placement list identifies a container during a voice note.
fn freight() -> impl Iterator<Item = (u16, Freight)> {
    let rows = [
        (-155., -62., 2_u16, 0.194, false),
        (-172., -62., 1, -0.721, true),
        (-158., -42., 3, 0.073, false),
        (-144., -41.7, 2, 0.077, false),
        (-131., -40.99, 1, 0.129, false),
        (-166., -36.1, 1, -0.387, true),
        (-137., -27., 2, -0.021, false),
        (-149.4, -26.63, 2, -0.02, false),
        (-153., -18., 1, -0.157, true),
        (-119., -18., 1, 0.355, true),
        (123., -56., 2, 0.096, false),
        (136., -56., 1, 0.028, true),
        (150., -69., 2, 0.176, false),
        (141., -62., 2, -0.039, false),
        (125., -63., 1, 0.366, false),
        (-85.4, 5.84, 1, 0.041, false),
        (-72.48, 6.09, 2, 0.037, false),
        (-74., 10.1, 1, -0.266, true),
        (-65., 39., 2, 0.044, false),
        (-50.5, 39., 1, -0.293, false),
        (95., 7.68, 1, 0.166, true),
        (95., 12., 2, 0.067, false),
        (108., 12., 1, -0.138, false),
        (87., 27., 2, -0.471, false),
        (75., 32., 1, 0.665, true),
        (-130., 111., 2, 0.545, false),
        (-92., 111., 2, -0.195, false),
        (-78., 111., 1, 0.334, true),
        (-84., 118., 1, -0.356, true),
        (-14., 107., 1, 0.272, true),
        (55., 114., 1, 0.012, false),
        (68., 114., 2, 0.014, false),
        (71., 118., 2, -0.062, false),
    ];
    (11..).zip(rows.into_iter().flat_map(|(x, y, height, yaw, short)| {
        let length = if short { 6.058 } else { 12.19 };
        let size = vec3(length, 2.441, 2.596);
        (0..height).map(move |tier| {
            let t = f32::from(tier);
            let phase = (x * 0.57 + y * 1.07 + t * 7.68_f32).rem_euclid(6.);
            let paint = match phase {
                a if a < 1. => SEA_GREEN,
                a if a < 2. => OXIDE,
                a if a < 3. => [0.125, 0.278, 0.443, 19.],
                a if a < 4. => [0.498, 0.181, 0.114, 19.],
                a if a < 5. => [0.691, 0.68, 0.569, 19.],
                _ => [0.407, 0.459, 0.346, 19.],
            };
            let at = vec3(x, y, 7. + (t + 0.5) * size.z);
            let flip = if phase.sin() < -0.328 { PI } else { 0. };
            let q = Quat::from_rotation_z(yaw + flip);
            Freight {
                center: at,
                size,
                rotation: q,
                paint,
            }
        })
    }))
}

#[cfg(any(feature = "native", test))]
impl Scene {
    pub(in crate::world) fn freight_at(&self, p: Vec3) -> Option<u16> {
        if self.place != crate::world::Place::Varvet {
            return None;
        }
        freight().find_map(|(number, cargo)| {
            let local = cargo.rotation.conjugate() * (p - cargo.center);
            let edge = (local.abs() - cargo.size * 0.5).max_element();
            (-0.097..=0.024).contains(&edge).then_some(number)
        })
    }
}

fn stacks(s: &mut Scene) {
    for (number, cargo) in freight() {
        let Freight {
            center,
            size,
            rotation,
            paint,
        } = cargo;
        asset::variant(s, asset::CONTAINER_ID, center, size, rotation, Some(paint));
        for side in [-1., 1.] {
            // Match the pressed sign in art/container.py after the compiler
            // has centred the model. The short form scales along X only.
            let face = center + rotation * vec3(0.403 * size.x, side * 1.215, 0.657);
            let right = rotation * Vec3::X * -side;
            for (shift, n) in [(-0.122, number / 10), (0.122, number % 10)] {
                stencil(s, face + right * shift, rotation, right, n);
            }
        }
    }
}

fn stencil(s: &mut Scene, p: Vec3, q: Quat, right: Vec3, digit: u16) {
    if digit == 1 {
        s.batch.oriented(p, vec3(0.046, 0.004, 0.29), q, RUBBER);
        s.batch
            .oriented(p - Vec3::Z * 0.142, vec3(0.14, 0.004, 0.038), q, RUBBER);
        let direction = (right + Vec3::Z).normalize();
        s.batch.oriented(
            p - right * 0.037 + Vec3::Z * 0.106,
            vec3(0.106, 0.004, 0.036),
            Quat::from_rotation_arc(right, direction) * q,
            RUBBER,
        );
        return;
    }
    let symbols = [63u8, 6, 91, 79, 102, 109, 125, 7, 127, 111];
    let Some(&bits) = symbols.get(usize::from(digit)) else {
        return;
    };
    for (bit, (x, z)) in (0..).zip([
        (0., 2.),
        (1., 1.),
        (1., -1.),
        (0., -2.),
        (-1., -1.),
        (-1., 1.),
        (0., 0.),
    ]) {
        if bits & (1 << bit) != 0 {
            let at = p + (right * x + Vec3::Z * z) * 0.073;
            let span = if x == 0. {
                vec3(0.13, 0.004, 0.035)
            } else {
                vec3(0.035, 0.004, 0.119)
            };
            s.batch.oriented(at, span, q, RUBBER);
        }
    }
}

#[test]
fn the_number_on_either_door_side_identifies_one_stack() {
    let scene = Scene {
        place: crate::world::Place::Varvet,
        ..Default::default()
    };
    for (number, cargo) in freight() {
        assert!(number < 100);
        for side in [-1., 1.] {
            let point =
                cargo.center + cargo.rotation * vec3(0.403 * cargo.size.x, side * 1.229, 0.657);
            assert_eq!(scene.freight_at(point), Some(number));
        }
    }
    assert_eq!(scene.freight_at(Vec3::ZERO), None);
}

fn corridor(s: &mut Scene) {
    for i in 0..3_u16 {
        let x = -117. - f32::from(i) * 12.19;
        let paint = match i {
            0 => OXIDE,
            1 => SEA_GREEN,
            _ => RUST,
        };
        let lining = weathered(CREAM, 0.81 + f32::from(i) * 0.064);
        // A partly unstuffed, end-opening container. No collision box
        // or other detail may close this 2.25 m through passage.
        s.solid([x, 35., 7.055], [12.19, 2.43, 0.109], OAK);
        s.solid([x, 35., 9.535], [12.19, 2.43, 0.109], lining);
        for k in -4i16..=4 {
            let seam = x + 1.31 * f32::from(k);
            s.trim([seam, 35., 9.48], [0.126, 2.28, 0.026], ZINC);
            s.trim([seam, 35., 7.11], [0.014, 2.25, 0.007], IRON);
        }
        for sign in [-1., 1.] {
            let y = 35. + 1.174 * sign;
            s.collider(vec3(x, y, 8.295), vec3(12.19, 0.092, 2.59));
            s.trim([x, y + sign * 0.023, 8.295], [12.19, 0.079, 2.59], lining);
            s.trim([x, y + sign * 0.062, 8.295], [12.19, 0.018, 2.59], paint);
            for k in -11..=11_i16 {
                s.trim(
                    [x + f32::from(k) * 0.51, 35. + 1.197 * sign, 8.295],
                    [0.173, 0.144, 2.51],
                    paint,
                );
            }
            // The threshold wraps around the aperture. Wood runners and
            // the tie-down strip are flush with the inside of the ribs.
            for k in -4i16..=4 {
                s.trim(
                    [x + 1.31 * f32::from(k), 35. + sign * 1.142, 7.242],
                    [1.299, 0.034, 0.183],
                    weathered(OAK, 0.865 + 0.117 * f32::from(k).cos()),
                );
            }
            s.trim(
                [x + 6.01, 35. + sign * 1.21, 8.295],
                [0.121, 0.17, 2.59],
                CRANE,
            );
            s.trim([x, 35. + sign * 0.724, 7.112], [12.18, 0.039, 0.015], IRON);
        }
    }
    doors(s);
}

fn doors(s: &mut Scene) {
    for (x, sign) in [(-147.472, -1.), (-110.902, 1.)] {
        let root = vec3(x, 35., 7.);
        // The gasket and keeper are visible from either approach, even
        // when the sun is low enough to put the door recess in shadow.
        s.trim([x, 35., 7.057], [0.112, 2.44, 0.114], weathered(IRON, 1.41));
        s.trim([x, 35., 9.532], [0.113, 2.45, 0.121], IRON);
        // The folded returns cover the ends of the adhesive stripes.
        // Their full projected height must fit inside the 121 mm web.
        for offset in [-0.046, 0.046] {
            s.trim(
                [x + sign * 0.064, 35., 9.532 + offset],
                [0.019, 2.45, 0.029],
                IRON,
            );
        }
        for k in -6i16..=6 {
            s.batch.oriented(
                vec3(x + sign * 0.06, 35. + 0.164 * f32::from(k), 9.532),
                vec3(0.007, 0.064, 0.097),
                Quat::from_rotation_x(0.61 * sign),
                YELLOW,
            );
        }
        for side in [-1., 1.] {
            let pivot = root + Vec3::Y * side * 1.166;
            let turn = side * sign * if sign < 0. && side > 0. { 1.26 } else { 2.182 };
            s.group(pivot, Vec3::ZERO, turn, |s| {
                door_leaf(s, pivot + vec3(0., -side * 0.555, 1.279), sign, side);
            });
        }
    }
}

fn door_leaf(s: &mut Scene, p: Vec3, sign: f32, side: f32) {
    s.solid(p.into(), [0.084, 1.11, 2.528], OXIDE);
    let inside = Vec3::NEG_X * sign;
    let steel = [0.294, 0.434, 0.398, 19.];
    let skin = p + inside * 0.05;
    s.batch.block(skin, vec3(0.019, 1.02, 2.372), steel);
    // Narrow folds run the full height of the leaf behind the riveted
    // keeper straps. Light grazes the two bends from opposite directions.
    for k in -2i16..=2 {
        let ridge = skin + Vec3::Y * 0.184 * f32::from(k);
        s.batch
            .block(ridge + inside * 0.034, vec3(0.023, 0.075, 2.19), steel);
        for hand in [-1., 1.] {
            s.batch.oriented(
                ridge + inside * 0.024 + Vec3::Y * 0.051 * hand,
                vec3(0.007, 0.052, 2.19),
                Quat::from_rotation_z(-0.783 * sign * hand),
                steel,
            );
        }
    }
    for z in [-1.093, -0.544, 0.532, 1.082] {
        let hinge = p + vec3(0., side * 0.531, z);
        s.batch.block(hinge, vec3(0.156, 0.122, 0.122), ZINC);
        let strap = p + inside * 0.095 + Vec3::Z * z;
        s.batch.block(strap, vec3(0.017, 1.024, 0.068), IRON);
        for y in [-0.392, 0., 0.392] {
            let bolt = strap + inside * 0.012 + Vec3::Y * y;
            s.batch.block(bolt, vec3(0.013, 0.026, 0.026), ZINC);
        }
    }
    let catch = p + vec3(-sign * 0.092, -side * 0.405, -0.336);
    s.batch.block(catch, vec3(0.048, 0.104, 0.417), IRON);
    s.batch.block(catch, vec3(0.127, 0.054, 0.256), CRANE);
    for dy in [-0.237, 0.237] {
        let lock = p + vec3(sign * 0.078, dy, 0.);
        wire(
            s,
            lock - Vec3::Z * 1.193,
            lock + Vec3::Z * 1.193,
            0.043,
            ZINC,
        );
        for z in [-1.184, -0.584, 0.328, 1.191] {
            s.batch
                .block(lock + Vec3::Z * z, vec3(0.113, 0.089, 0.048), IRON);
        }
    }
}

#[test]
fn diagonal_tape_stays_within_the_door_lintel() {
    let mut scene = Scene::default();
    doors(&mut scene);
    for sign in [-1., 1.] {
        let marks = scene
            .batch
            .surfaces()
            .filter(|s| s.paint == YELLOW && (s.center.x + 129.) * sign > 0.);
        let mut count = 0;
        for mark in marks {
            let vertical = mark.rotation.conjugate() * Vec3::Z;
            let half = vertical.abs().dot(mark.size) * 0.5;
            assert!((mark.center.z - 9.532).abs() + half <= 0.0605);
            count += 1;
        }
        assert!(count > 0);
    }
}

#[test]
fn open_freight_keeps_both_approaches_and_the_folded_walls() {
    use frottle_flight::Course;

    let mut scene = Scene::default();
    corridor(&mut scene);
    let course = Course {
        boxes: &scene.obstacles,
        parts: &scene.fixtures,
        ..Course::default()
    };
    for side in [-1., 1.] {
        let y = 35. + side * 0.62;
        let west = [-151., y, 7.42];
        let east = [-107., y, 9.155];
        assert_eq!(course.clearance(west, east, 0.14), 1.);
        assert_eq!(course.clearance(east, west, 0.14), 1.);

        // A 140 mm radius hits the wall of a 2.25 m aperture after
        // 985 mm. Allow the same 3 mm as the paint on the rib crown.
        let wall = course.clearance([-129., 35., 8.3], [-129., 35. + 2. * side, 8.3], 0.14);
        assert!((wall * 2. - 0.985).abs() < 0.004);
    }
}

fn trucks(s: &mut Scene) {
    for (x, y, yaw) in [
        (-53.92, 4.217, -0.695),
        (37.21, -62.08, 2.346),
        (62.71, 34.58, -1.773),
        (-33.51, 62.36, 0.346),
        (-19.51, 33.231, 0.121),
    ] {
        asset::on_base(
            s,
            asset::FORKLIFT_ID,
            vec3(x, y, 7.),
            Vec3::ONE,
            Quat::from_rotation_z(yaw),
        );
    }
}

fn reels(s: &mut Scene) {
    for (x, y, n, yaw) in [
        (-79., -10.14, 3_u16, 0.382),
        (-113., 24., 3, 0.768),
        (-81., 40., 1, -0.166),
        (27., -70., 4, 0.355),
        (152., -51., 2, -0.219),
        (90., 15.92, 2, 0.113),
        (-23., 28.19, 1, -0.54),
        (23.19, 5.79, 2, 0.29),
    ] {
        for j in 0..n {
            let i = f32::from(j);
            let phase = i * 3.79 + x * 0.528;
            let scale = 0.842 + 0.139 * phase.sin();
            let size = Vec3::from_array(asset::REEL.pack.size) * scale;
            let p = vec3(x + i * 2.183, y + 0.263 * phase.cos(), 7. + size.z * 0.5);
            let turn = if j % 2 == 0 { 0. } else { PI };
            let q = Quat::from_rotation_z(yaw + turn + 0.254 * (phase * 7.34).cos());
            let cable = if j == 1 {
                [0.51, 0.192, 0.117, 7.]
            } else {
                RUBBER
            };
            asset::variant(s, asset::REEL_ID, p, size, q, Some(cable));
            if x == -23. {
                let foot = p - Vec3::Z * size.z * 0.5;
                loose_end(s, foot, q, scale);
            }
        }
    }
}

// From the last winding to a capped terminal on the plate-shop floor.
// The service loop crosses itself once and lies short of the running rail.
fn loose_end(s: &mut Scene, foot: Vec3, q: Quat, scale: f32) {
    let at = |v: Vec3| foot + q * (v * scale);
    let mut start = vec3(-0.541, -0.33, 1.218);
    for (a, b, end) in [
        (
            vec3(-0.92, -0.361, 0.82),
            vec3(-1.145, -0.428, 0.045),
            vec3(-1.33, -0.822, 0.045),
        ),
        (
            vec3(-1.538, -1.271, 0.045),
            vec3(-1.542, -2.146, 0.045),
            vec3(-0.657, -2.14, 0.045),
        ),
        (
            vec3(-0.204, -2.135, 0.045),
            vec3(0.759, -1.463, 0.045),
            vec3(1.118, -2.139, 0.045),
        ),
        (
            vec3(1.531, -2.91, 0.045),
            vec3(0.204, -3.266, 0.045),
            vec3(0.317, -2.479, 0.045),
        ),
        (
            vec3(0.369, -2.091, 0.045),
            vec3(0.466, -1.845, 0.166),
            vec3(0.886, -1.71, 0.108),
        ),
        (
            vec3(1.307, -1.582, 0.042),
            vec3(1.909, -1.819, 0.045),
            vec3(2.424, -1.461, 0.072),
        ),
    ] {
        let mut last = at(start);
        for i in 1..=8_u16 {
            let t = f32::from(i) / 8.;
            let u = 1. - t;
            let next =
                at(u * u * u * start + 3. * u * u * t * a + 3. * u * t * t * b + t * t * t * end);
            wire(
                s,
                last.lerp(next, -0.058),
                last.lerp(next, 1.058),
                0.086 * scale,
                [0.196, 0.217, 0.231, 7.],
            );
            last = next;
        }
        start = end;
    }
    let tip = |t| at(start + vec3(0.818, 0.575, 0.) * t);
    wire(s, tip(-0.041), tip(0.253), 0.134, IRON);
    wire(s, tip(0.053), tip(0.116), 0.146, YELLOW);
    wire(s, tip(0.214), tip(0.346), 0.154, RED);
}
