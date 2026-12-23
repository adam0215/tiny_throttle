//! The lower boardwalk tracks the tidal ledge. Five switchbacks connect
//! it to the old suspension bridge and the viewing platform on the far lip.
use super::*;
use crate::world::Place;

const LOW: Vec3 = vec3(125.436, -22.484, 3.748);
const WEST: Vec3 = vec3(115.664, -12., 20.428);
const EAST: Vec3 = vec3(136.68, -12., 21.054);
const WIDTH: f32 = 1.53;
const RUN: f32 = 5.146;
const WALK: [Vec3; 11] = [
    vec3(85., 6.88, 1.804),
    vec3(91.784, 6.88, 1.925),
    vec3(92.602, -4.24, 2.036),
    vec3(94.255, -14.72, 2.17),
    vec3(95.93, -23.013, 2.879),
    vec3(101.386, -33.198, 3.838),
    vec3(105.124, -38.858, 4.237),
    vec3(113.922, -39.275, 4.852),
    vec3(120.382, -32.842, 4.308),
    vec3(125.436, -26.301, 3.937),
    LOW,
];

/// Dress only the ledge where a beam would run into the cliff. The
/// outboard edge and the water below the walkway remain undisturbed.
pub(super) fn cut(x: f32, y: f32, mut z: f32) -> f32 {
    if z > 0.85 && (85.0..132.).contains(&x) && (-46.0..14.).contains(&y) {
        let p = glam::vec2(x, y);
        for &[a, b] in WALK.array_windows::<2>() {
            let v = (b - a).truncate();
            let t = ((p - a.truncate()).dot(v) / v.length_squared()).clamp(0., 1.);
            let at = a.lerp(b, t);
            let d = p.distance_squared(at.truncate());
            if d < 33. {
                let cut = 1. - smooth((d.sqrt() - 1.98) / 3.76);
                z -= (z - at.z + 0.642).max(0.) * cut;
            }
        }
        let half = 2. * WIDTH;
        let side = ((y - LOW.y - RUN * 0.5).abs() - RUN * 0.5 - WIDTH)
            .max((x - LOW.x + half).abs() - half - WIDTH * 0.5);
        let tread = LOW.z + (LOW.x - x).max(0.) * ((WEST.z - LOW.z) / (WIDTH * 5.));
        z -= (z - tread + 0.377).max(0.) * (1. - smooth(side / 3.54));
    }
    if !(108.0..147.).contains(&x) || !(-25.0..-4.).contains(&y) {
        return z;
    }
    let lip = ((x - 126.313).abs() - 13.75).max((y + 12.).abs() - 3.15);
    let switchback = ((x - 116.7).abs() - 4.23).max((y + 16.).abs() - 2.69);
    let floor = WEST.z - 0.618 + 0.587 * smooth((x - 127.) / 8.);
    let cut = 1. - smooth(lip.min(switchback) / 4.81);
    z - (z - floor).max(0.) * cut
}

fn pier(s: &mut Scene, head: Vec3, width: f32) -> f32 {
    let bed = Place::Skaret.footing(head.x, head.y);
    Site::new(Vec3::ZERO, 0.).pile(
        s,
        head.with_z((bed - 0.614).min(head.z - 0.24)),
        head,
        width,
        TAR,
    );
    head.z - bed
}

fn offset(width: f32) -> f32 {
    width * 0.5 - 0.122
}

fn span(s: &mut Scene, a: Vec3, b: Vec3, width: f32, joints: [Vec3; 2]) {
    let run = b - a;
    let len = run.length();
    let angle = run.y.atan2(run.x);
    let q =
        Quat::from_rotation_z(angle) * Quat::from_rotation_y(-run.z.atan2(run.truncate().length()));
    let mid = (a + b) * 0.5;
    s.obb(
        mid - q * Vec3::Z * 0.14,
        vec3(len + 0.449, width, 0.28),
        q,
        DECK,
    );
    let site = Site::new(Vec3::ZERO, 0.);
    for side in [-1., 1.] {
        let dy = side * offset(width);
        s.batch.oriented(
            mid + q * vec3(0., dy, -0.36),
            vec3(len + 0.24, 0.151, 0.194),
            q,
            TAR,
        );
        let [left, right] = [a + joints[0] * side, b + joints[1] * side];
        for h in [0.485, 0.984] {
            let edge = Vec3::Z * h;
            site.pile(s, left + edge, right + edge, 0.061, ZINC);
        }
        for i in 0..4u16 {
            let at = left.lerp(right, 0.25 * f32::from(i));
            site.pile(s, at, at + Vec3::Z * 0.989, 0.084, ZINC);
            if i % 2 == 0 && mid.z < 6. {
                pier(s, at - Vec3::Z * 0.202, 0.231);
            }
        }
    }
}

fn rail(s: &mut Scene, a: Vec3, b: Vec3) {
    let site = Site::new(Vec3::ZERO, 0.);
    for p in [a, b] {
        site.pile(s, p - Vec3::Z * 0.132, p + Vec3::Z * 1.024, 0.072, ZINC);
    }
    for z in [0.512, 1.008] {
        site.pile(s, a + Vec3::Z * z, b + Vec3::Z * z, 0.053, ZINC);
    }
}

fn landing(s: &mut Scene, mid: Vec3, width: f32, depth: f32) {
    s.solid((mid - Vec3::Z * 0.111).into(), [width, depth, 0.222], DECK);
    for side in [-1., 1.] {
        let beam = mid + Vec3::Y * (0.5 * depth - 0.13) * side - Vec3::Z * 0.283;
        s.solid(beam.into(), [width, 0.186, 0.18], TAR);
        let half = 0.5 * width - 0.141;
        let left = beam - Vec3::X * half;
        let right = beam + Vec3::X * half;
        let clear = pier(s, left, 0.228).min(pier(s, right, 0.228));
        if clear > 1.29 {
            // Diagonal stays transfer the outward loads into each pair
            // of piles. Keep the low flight line beneath the first flight.
            let brace = Site::new(beam, 0.);
            let drop = (clear - 0.31).min(2.732).min(width * 1.14);
            for sign in [-1., 1.] {
                let top = vec3(half * sign, 0.093 * sign, -0.196);
                let toe = vec3(-top.x, top.y, -drop);
                brace.pile(s, top, toe, 0.119, TAR);
                for anchor in [top, toe] {
                    let bolt = Vec3::Y * 0.097;
                    brace.rod(s, anchor - bolt, anchor + bolt, 0.065, ZINC);
                }
            }
        }
    }
}

fn stairs(s: &mut Scene) {
    let rise = (WEST.z - LOW.z) / 5.;
    let pitch = rise.atan2(RUN);
    for leg in 0..5u16 {
        let sign = if leg % 2 == 0 { 1. } else { -1. };
        let low = LOW
            + vec3(
                -WIDTH * f32::from(leg),
                0.5 * (1. - sign) * RUN,
                rise * f32::from(leg),
            );
        let high = low + vec3(0., sign * RUN, rise);
        for i in 0..18u16 {
            let at = low.lerp(high, (f32::from(i) + 0.5) / 18.);
            s.solid(
                at.into(),
                [WIDTH - 0.026, RUN / 18. + 0.021, rise / 18. + 0.006],
                DECK,
            );
        }
        let q = Quat::from_rotation_x(sign * pitch);
        for side in [-1., 1.] {
            let dx = Vec3::X * (0.5 * WIDTH - 0.092) * side;
            s.obb(
                (low + high) * 0.5 + dx - Vec3::Z * 0.146,
                vec3(0.137, RUN.hypot(rise) + 0.19, 0.196),
                q,
                TAR,
            );
            rail(s, low + dx, high + dx);
            for t in [1. / 3., 2. / 3.] {
                let foot = low.lerp(high, t) + dx;
                Site::new(foot, 0.).pile(s, -0.134 * Vec3::Z, Vec3::Z * 1.024, 0.072, ZINC);
            }
        }
        if leg == 4 {
            continue;
        }
        let mid = high + vec3(-WIDTH * 0.5, sign * WIDTH * 0.5, 0.);
        landing(s, mid, 2. * WIDTH, WIDTH);
        let edge = mid + Vec3::Y * sign * (0.5 * WIDTH - 0.091);
        let dx = Vec3::X * (WIDTH - 0.092);
        rail(s, edge - dx, edge + dx);
        for side in [-1., 1.] {
            let p = edge + dx * side;
            rail(s, p, p - Vec3::Y * sign * (WIDTH - 0.091));
        }
    }
    // The top landing turns west before joining the bridge. Leave both
    // entrances open, even at the handrail level.
    let x = LOW.x - 4. * WIDTH;
    let y = LOW.y + RUN;
    let west = WEST.x - 1.621;
    let east = x + WIDTH * 0.5;
    let mid = vec3((east + west) * 0.5, y + 0.5 * WIDTH, WEST.z);
    landing(s, mid, east - west, WIDTH);
    let a = vec3(west + 0.101, y + 0.079, WEST.z);
    let b = vec3(east - 0.101, y + 0.079, WEST.z);
    rail(s, a, b - Vec3::X * WIDTH);
    let offset = Vec3::Y * (WIDTH - 0.158);
    rail(s, b, b + offset);
    rail(s, b + offset, a + offset + WIDTH * Vec3::X);
    let end = vec3(WEST.x, -12., WEST.z);
    let start = vec3(west, y + WIDTH, WEST.z);
    let corner = vec3(west, -10.709, WEST.z);
    let mid = (start + vec3(end.x, corner.y, end.z)) * 0.5;
    landing(s, mid, end.x - west, corner.y - start.y);
    rail(s, a, corner + Vec3::X * 0.101);
    rail(s, corner, end + Vec3::Y * 1.291);
    rail(s, start.with_x(end.x), end - Vec3::Y * 1.291);
}

fn crossing(s: &mut Scene) {
    span(s, WEST, EAST, 2.61, [Vec3::Y * offset(2.61); 2]);
    let run = Site::new(Vec3::ZERO, 0.);
    for y in [-13.202, -10.798] {
        for x in [119., 134.88] {
            let foot = vec3(x, y, ground(x, y) - 0.81);
            let top = vec3(x, y, 25.745);
            run.pile(s, foot, top, 0.283, SLATE);
            run.pile(s, foot, foot + Vec3::Z * 1.181, 0.585, GRANITE);
            run.rod(s, top, top + Vec3::Z * 0.127, 0.349, ZINC);
        }
        let apex = |i: u16| {
            let u = f32::from(i) / 16.;
            vec3(119. + 15.88 * u, y, 22.386 + 3.312 * (2. * u - 1.).powi(2))
        };
        for i in 0..16u16 {
            let p = apex(i);
            let t = (p.x - WEST.x) / (EAST.x - WEST.x);
            run.rod(s, p, apex(i + 1), 0.086, SLATE);
            run.rod(s, p, p.with_z(WEST.lerp(EAST, t).z - 0.071), 0.043, IRON);
        }
        run.pile(s, apex(0), WEST.with_y(y), 0.081, IRON);
        run.pile(s, apex(16), EAST.with_y(y), 0.081, IRON);
    }
    for x in [119., 134.88] {
        run.pile(
            s,
            vec3(x, -13.391, 25.215),
            vec3(x, -10.609, 25.215),
            0.209,
            SLATE,
        );
    }
    let platform = EAST + Vec3::X * 1.727;
    landing(s, platform, 3.454, 4.217);
    for side in [-1., 1.] {
        let at = platform + Vec3::Y * side * 1.989;
        rail(s, at - Vec3::X * 1.588, at + Vec3::X * 1.587);
    }
    rail(
        s,
        EAST + vec3(3.314, -1.989, 0.),
        EAST + vec3(3.314, 1.989, 0.),
    );
}

pub(super) fn build(s: &mut Scene) {
    // Intersect adjoining rail lines at each bend. A square-ended rail
    // cuts across the previous deck when the route rounds the headland.
    let width = |i: usize| if i + 3 >= WALK.len() { WIDTH } else { 2.43 };
    let mut previous = Vec3::Y * offset(width(0));
    for (i, &[a, b]) in WALK.array_windows::<2>().enumerate() {
        let normal = Vec3::Z.cross(b - a).normalize();
        let next = WALK
            .get(i + 2)
            .map_or(Vec3::NEG_X, |&c| Vec3::Z.cross(c - b).normalize());
        let joint = (normal + next) * (offset(width(i + 1)) / (1. + normal.dot(next)));
        span(s, a, b, width(i), [previous, joint]);
        if normal.dot(next) < 0.51 {
            // A square landing closes the outside corner at the sharp bend.
            landing(s, b, width(i), width(i));
        }
        previous = joint;
    }
    stairs(s);
    crossing(s);
}

#[test]
fn trace_the_promenade_above_the_deck_and_between_the_rails() {
    use crate::world::blueprint::Site as Terrain;
    let scene = Scene::at(Place::Skaret);
    let terrain = Terrain::build(&scene);
    let course = terrain.course(&scene.obstacles);
    let clear = |a: Vec3, b: Vec3| {
        let lift = Vec3::Z * 0.65;
        assert_eq!(
            course.clearance((a + lift).into(), (b + lift).into(), 0.18),
            1.,
            "blocked coastal footpath {a:?} to {b:?}"
        );
    };
    for &[a, b] in WALK.array_windows::<2>() {
        clear(a, b);
    }
    let mut at = LOW;
    for leg in 0..5 {
        let side = if leg % 2 == 0 { 1. } else { -1. };
        let top = at + vec3(0., side * RUN, (WEST.z - LOW.z) / 5.);
        clear(at, top);
        at = top - Vec3::X * WIDTH;
    }
    clear(WEST, EAST);
}
