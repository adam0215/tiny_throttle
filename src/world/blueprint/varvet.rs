//! Varvet. Quay level is seven metres above the harbour. The old hull
//! assembly shed and the dry dock share the same east–west slipway axis.
mod boatyard;
mod cranes;
mod district;
mod dock;
mod entrance;
mod hall;
mod quays;
mod skerries;

pub(super) use skerries::{biome, ground};

use super::{GLASS, Paint, Quat, RUBBER, Scene, Vec3, ZINC};
use glam::vec3;
use std::f32::consts::{PI, TAU};

pub(super) const STARTS: [[f32; 3]; 4] = [
    [-91., -4., 7.],
    [-34., 20., 7.],
    [-98., -33., 0.35],
    [-154., 35., 7.],
];

pub(super) const PROBES: [[f32; 4]; 6] = [
    [-77., -4., 10., 1.],
    [-29., 20., 12., 1.],
    [5., 18., 15., 1.],
    [43., 20., 10., 1.],
    [-24., -33., 8., 1.],
    [54., -53., 11., 1.],
];

// Swatches are sRGB. Keep cast iron darker than the weathered paint
// so cut-outs and the shadows along the riveted flanges read at speed.
const IRON: Paint = [0.20, 0.24, 0.25, 19.];
const RUST: Paint = [0.54, 0.255, 0.148, 19.];
const OXIDE: Paint = [0.68, 0.246, 0.119, 19.];
const BRICK: Paint = [0.645, 0.342, 0.245, 18.];
const LIGHT_BRICK: Paint = [0.79, 0.59, 0.36, 18.];
const CREAM: Paint = [0.86, 0.825, 0.702, 4.];
const SEA_GREEN: Paint = [0.145, 0.385, 0.361, 19.];
const TEAL: Paint = [0.156, 0.287, 0.307, 19.];
const CRANE: Paint = [0.95, 0.55, 0.097, 19.];
const YELLOW: Paint = [0.99, 0.695, 0.18, 4.];
const RED: Paint = [0.73, 0.193, 0.091, 4.];
const BEACON: Paint = [1., 0.15, 0.036, 2.];
const WARM: Paint = [1., 0.78, 0.466, 2.];
const CEMENT: Paint = [0.58, 0.565, 0.536, 6.];
const SLIP: Paint = [0.36, 0.361, 0.343, 6.];
const ROAD: Paint = [0.289, 0.295, 0.305, 20.];
const OAK: Paint = [0.478, 0.323, 0.215, 17.];
const ROOF: Paint = [0.302, 0.323, 0.349, 10.];
const MOSS: Paint = [0.36, 0.425, 0.21, 22.];
const PANE: Paint = [0.122, 0.306, 0.345, 29.];

pub(super) fn build(s: &mut Scene) {
    quays::build(s);
    boatyard::build(s);
    hall::build(s);
    dock::build(s);
    entrance::build(s);
    cranes::build(s);
    district::build(s);
    skerries::build(s);
    super::shore::ledges(
        s,
        &[
            (-53.0, -217.0, -47.0, -205.0, 823),
            (-26.0, -205.0, -27.0, -221.0, 481),
            (-80.0, -191.0, -67.0, -190.0, 552),
            (-58.0, -188.0, -82.0, -181.0, 19),
            (-224.0, -144.0, -216.0, -133.0, 95),
            (192.0, 173.0, 210.0, 177.0, 106),
            (-136.0, 168.0, -106.0, 169.0, 131),
            (223.0, -92.0, 235.0, -106.0, 42),
        ],
    );
    super::shore::shingle(
        s,
        glam::vec2(-77.00, -189.00),
        glam::vec2(3.83, 1.31),
        0.12,
        547,
    );
}

fn weathered([r, g, b, material]: Paint, scale: f32) -> Paint {
    [r * scale, g * scale, b * scale, material]
}

// Service lines hang between two fixed cleats. A parabola gives the cable
// a smooth belly and preserves the exact end points, including on slopes.
fn catenary(s: &mut Scene, a: Vec3, b: Vec3, sag: f32, gauge: f32, paint: Paint) {
    let segments = if sag < 0.24 {
        4u16
    } else if sag < 1.38 {
        7
    } else {
        11
    };
    let mut last = a;
    for i in 1..=segments {
        let u = f32::from(i) / f32::from(segments);
        let next = a.lerp(b, u) - Vec3::Z * (4. * sag * u * (1. - u));
        wire(s, last, next, gauge, paint);
        last = next;
    }
}

fn girder(s: &mut Scene, a: Vec3, b: Vec3, width: f32, paint: Paint) {
    let v = b - a;
    s.obb(
        (a + b) * 0.5,
        vec3(width, width, v.length()),
        Quat::from_rotation_arc(Vec3::Z, v.normalize()),
        paint,
    );
}

fn pipe(s: &mut Scene, a: Vec3, b: Vec3, diameter: f32, paint: Paint) {
    let v = b - a;
    s.pillar(
        (a + b) * 0.5,
        vec3(diameter, diameter, v.length()),
        Quat::from_rotation_arc(Vec3::Z, v.normalize()),
        paint,
    );
}

// Braids, cables, and trim below the frame clearance stay passable.
fn wire(s: &mut Scene, a: Vec3, b: Vec3, diameter: f32, paint: Paint) {
    let v = b - a;
    s.batch.cylinder(
        (a + b) * 0.5,
        vec3(diameter, diameter, v.length()),
        Quat::from_rotation_arc(Vec3::Z, v.normalize()),
        paint,
    );
}

fn column(s: &mut Scene, center: Vec3, radius: f32, height: f32, paint: Paint) {
    s.batch.cylinder(
        center,
        vec3(2. * radius, 2. * radius, height),
        Quat::IDENTITY,
        paint,
    );
}

fn handrail(s: &mut Scene, start: Vec3, end: Vec3, n: u16, paint: Paint) {
    let top = Vec3::Z * 1.05;
    let mid = top * 0.5;
    pipe(s, start + top, end + top, 0.067, paint);
    wire(s, start + mid, end + mid, 0.043, paint);
    for j in 0..=n {
        let p = start.lerp(end, f32::from(j) / f32::from(n));
        wire(s, p, p + top, 0.062, paint);
    }
}

fn mullions(s: &mut Scene, at: Vec3, w: f32, h: f32, along_x: bool, bars: u16, paint: Paint) {
    window(s, at, [w, h], along_x, bars, paint, GLASS);
}

fn window(
    s: &mut Scene,
    at: Vec3,
    [w, h]: [f32; 2],
    along_x: bool,
    bars: u16,
    paint: Paint,
    pane: Paint,
) {
    let axis = if along_x { Vec3::X } else { Vec3::Y };
    let extent = |a, b, c| {
        if along_x {
            vec3(a, b, c)
        } else {
            vec3(b, a, c)
        }
    };
    s.solid(
        at.into(),
        extent(w, if pane == PANE { 0.018 } else { 0.12 }, h).into(),
        pane,
    );
    for i in 0..=bars {
        let t = f32::from(i) / f32::from(bars) - 0.5;
        s.batch
            .block(at + axis * (t * w), extent(0.083, 0.21, h), paint);
    }
    for t in [-0.5, 0., 0.5] {
        s.batch
            .block(at + Vec3::Z * (t * h), extent(w + 0.12, 0.23, 0.09), paint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frottle_flight::Course;
    use frottle_frame::Bounds;

    #[test]
    fn the_repair_bay_is_open_beside_the_glass_and_above_the_tools() {
        let mut scene = Scene::default();
        build(&mut scene);
        let course = Course {
            boxes: &scene.obstacles,
            parts: &scene.fixtures,
            ..Course::default()
        };
        let berth = |x, y, z| {
            (boatyard::ORIGIN + Quat::from_rotation_z(boatyard::YAW) * vec3(x, y, z)).to_array()
        };
        let window = |x| course.clearance(berth(x, -4.6, 5.61), berth(x, -8.57, 5.61), 0.14);
        assert_eq!(window(29.), 1.);
        assert!((0.52..0.64).contains(&window(23.)));
        let winch = |z| course.clearance(berth(39.1, -4.83, z), berth(42.7, -4.83, z), 0.14);
        assert_eq!(winch(3.92), 1.);
        assert!((0.29..0.48).contains(&winch(2.74)));
        let welder = |z| course.clearance([-26.64, 4.2, z], [-30.59, 4.2, z], 0.14);
        assert_eq!(welder(9.26), 1.);
        assert!((0.3..0.6).contains(&welder(7.53)));
        let bench = |z| course.clearance([-9.56, 4., z], [-9.56, 0.81, z], 0.14);
        assert_eq!(bench(8.93), 1.);
        assert!((0.55..0.74).contains(&bench(7.87)));
    }

    #[test]
    fn through_lines_are_clear_with_half_a_metre_of_margin() -> Result<(), &'static str> {
        let mut scene = Scene::default();
        build(&mut scene);
        let launch_lane = |x, y, z| {
            (boatyard::ORIGIN + Quat::from_rotation_z(boatyard::YAW) * vec3(x, y, z)).to_array()
        };
        let routes = [
            ([-91., -4., 8.], [118., -4., 8.]),
            ([-58., 20., 9.], [86., 20., 9.]),
            ([38., -5., 12.], [38., 47., 12.]),
            ([14., 27., 12.], [14., 27., 43.]),
            ([-93., -33., 6.], [106., -33., 6.]),
            ([-134., -149., 3.], [-134., -79., 3.]),
            ([-151., 35., 8.3], [-107., 35., 8.3]),
            district::RAIL.lane(35.),
            district::FOUNDRY.lane(28.),
            // Follow the launch into the repair berth or skim below the wharf.
            (launch_lane(4., 0., 3.17), launch_lane(54., 0., 3.17)),
            (launch_lane(11., 5.84, 0.73), launch_lane(46., 5.84, 0.73)),
            (launch_lane(8., -5.84, 0.73), launch_lane(51., -5.84, 0.73)),
            // Clearance below both bascule leaves and between their tips.
            ([116., -33., 1.1], [215., -33., 1.1]),
            ([160., -33., 0.8], [160., -33., 34.]),
        ];
        for part in scene.batch.surfaces() {
            assert!(part.center.is_finite() && part.rotation.is_normalized());
            assert!(part.size.is_finite() && part.size.min_element() > 0.);
            let half = part.size * 0.5 + Vec3::splat(0.5);
            let bounds = Bounds::new((-half).into(), half.into()).ok_or("invalid part")?;
            let local = |p: Vec3| (part.rotation.conjugate() * (p - part.center)).to_array();
            for (a, b) in routes {
                assert!(
                    bounds.entry(local(a.into()), local(b.into())).is_none(),
                    "route {a:?} to {b:?} blocked by {} at {}",
                    part.size,
                    part.center
                );
            }
        }
        let count = scene.batch.surfaces().count();
        eprintln!(
            "Varvet has {count} surfaces, {} solid shapes",
            scene.fixtures.len() + scene.obstacles.len()
        );
        assert!(count < 25000);
        Ok(())
    }
}
