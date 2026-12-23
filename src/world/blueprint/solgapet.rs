//! Solgapet. A spring cuts across an old dune field. The fractured cap rock
//! survives as arches above the wash and as tall fins around its perimeter.
use super::planting::{Seed, mix, smooth, tint};
use super::{Paint, Place, Quat, Scene, Vec3};
use glam::{vec2, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

use crate::world::mesh::asset;

mod grove;

pub(super) const STARTS: [[f32; 3]; 3] = [[-75., 0., 4.], [-30., -19., 5.5], [-66., 53., 24.]];

pub(super) const PROBES: [[f32; 4]; 6] = [
    [-49., 0., 10., 1.],
    [-14., 0., 7., 1.],
    [16., 0., 7., 1.],
    [39., -3., 9., 1.],
    [0., -48., 10., 1.],
    [-8., 53., 27., 1.],
];

pub(super) const SHOTS: &[crate::world::Shot] = &[
    ("arch", [-77., -2., 6.1], [-44., 0., 12.], 0.96),
    ("reveal", [-45., 1., 8.], [6., 0., 10.], 0.89),
    ("oasis", [-19., -1., 5.1], [20., 1., 8.], 0.97),
    ("spring", [-28., -19., 7.], [6., -12., 9.], 1.),
    ("siphon", [7., -4., 5.3], [16., -7.5, 6.1], 0.83),
    ("collector", [0., 4., 19.], [16., 8., 17.], 0.86),
    ("deck", [10., -1., 10.1], [16., 2., 10.9], 1.06),
    ("canopy", [-31., -13., 28.], [13., 1., 9.], 0.97),
    ("pass", [-61., 53., 27.], [-12., 53., 30.], 0.83),
    ("return", [43., 0., 6.], [-31., 0., 9.], 1.04),
    ("basin", [-110., -98., 96.], [4., 4., 12.], 0.91),
    ("splash", [0.85, 0.45, 4.21], [4., 0., 3.65], 0.63),
];

// The central channel runs east, with a second, shorter lobe to the north.
fn pool(x: f32, y: f32) -> f32 {
    let meander = (x * 0.127).sin() * 2.4
        + (x * 0.299).cos()
        + 0.67 * (x * 0.59 + y * 0.16).sin()
        + 0.46 * (x * 0.72 - y * 0.25).cos();
    let main = vec2((x - 14.) / 39., (y - meander) / 11.).length();
    main.min(vec2((x - 3.) / 12., (y - 10.) / 17.).length())
}

fn green(x: f32, y: f32) -> f32 {
    let r = vec2((x - 11.) / 62., y / 40.).length();
    smooth((1.03 - r) * 3.7 + 0.23 * (x * 0.41 + y * 0.23).sin())
}

pub(super) fn biome(x: f32, y: f32) -> Paint {
    let mottling = (x * 0.28 + (y * 0.27).cos()).sin() * (y * 0.32 - x * 0.07).cos();
    let sand = vec3(0.94, 0.65, 0.395) + vec3(0.04, 0.07, 0.06) * mottling;
    let turf = vec3(0.33, 0.483, 0.207) + vec3(0.09, 0.077, 0.035) * mottling;
    let g = green(x, y) * smooth((pool(x, y) - 0.89) * 5.);
    sand.lerp(turf, g).extend(g * 0.76).into()
}

// Position, half-widths and crest height in metres. Leave notches between
// the fins for dives, in particular north of the pass and behind the spring.
const FINS: &[[f32; 5]] = &[
    [-46., 19., 7., 8., 28.],
    [-52., 23., 6., 6., 39.],
    [-57., 26., 9., 7., 29.],
    [-61., -22., 10., 8., 23.],
    [-38., -36., 10., 11., 33.],
    [-47., -21., 11., 7., 29.],
    [-72., 77., 12., 9., 71.],
    [-49., 72., 12., 9., 43.],
    [32., 52., 8., 11., 40.],
    [45., 68., 11., 27., 62.],
    [62., 32., 12., 12., 51.],
    [71., 13., 7., 7., 24.],
    [60., -27., 11., 14., 41.],
    [53., -43., 21., 11., 26.],
    [103., -25., 14., 16., 45.],
    [113., 16., 9., 10., 74.],
    [100., 29., 11., 14., 49.],
    [138., -11., 15., 22., 42.],
    [-49., 27., 15., 20., 34.],
    [-55., -30., 20., 20., 26.],
    [-78., 32., 24., 13., 16.],
    [-91., -29., 25., 14., 17.],
    [-30., 82., 59., 22., 57.],
    [-12., 35., 13., 15., 32.],
    [-10., 70., 12., 10., 48.],
    [35., 70., 17., 30., 54.],
    [58., 41., 20., 20., 45.],
    [69., 21., 17., 13., 30.],
    [73., -23., 20., 17., 38.],
    [43., -52., 25., 20., 49.],
    [25., -46., 15., 14., 26.],
    [-22., -56., 17., 28., 34.],
    [114., -44., 22., 61., 55.],
    [132., 21., 27., 27., 65.],
    [94., 77., 12., 20., 58.],
    [102., 83., 20., 40., 41.],
    [-154., 52., 33., 52., 62.],
    [-124., -82., 51., 30., 46.],
    [-7., -139., 71., 36., 60.],
    [85., -114., 41., 25., 32.],
];

pub(super) fn ground(x: f32, y: f32) -> f32 {
    let swell = (0.083 * x + 0.059 * y + 0.43 * (y * 0.132).sin()).sin();
    let curl = (0.122 * y - 0.043 * x + swell).cos();
    let dune = 4.0 + 2.7 * swell + 1.8 * curl + 0.44 * (0.39 * y - 0.18 * x + 2. * curl).sin();
    let high = smooth((y - 18.) / 30.) * smooth((60. - x) / 41.) * smooth((x + 120.) / 45.);
    let mut z = 4.6 + dune.max(0.) + 17. * high;
    let u = x + 2.1 * curl + 0.7 * (0.69 * y + swell).cos();
    let v = y + 2.4 * swell + 0.83 * (0.56 * x + curl).sin();
    for &[cx, cy, w, d, h] in FINS {
        let a = (u - cx).abs();
        let b = (v - cy).abs();
        if a >= w || b >= d {
            continue;
        }
        let r = ((a / w).powi(3) + (b / d).powi(3)).cbrt();
        let t = 1. - r;
        let cliff =
            0.28 * smooth(t * 3.) + 0.64 * smooth((t - 0.31) * 8.) + 0.08 * smooth((t - 0.5) * 5.);
        let top = h + 1.8 * swell + 1.5 * curl + 0.12 * (x - cx) - 0.075 * (y - cy);
        let level = mix(5., top, cliff);
        let bed = ((level + x * 0.06 - y * 0.09) * 0.22).fract();
        z = z.max(level + 2.6 * (smooth((bed - 0.24) * 2.) - bed));
    }
    let valley = green(x, y);
    z = mix(z, 5.5 + 0.84 * swell + 0.38 * curl, valley);
    let wash = smooth((13. - y.abs()) / 11.) * smooth((108. - x.abs()) / 22.);
    z = mix(z, 4., wash);
    for [cx, cy, cz] in STARTS.into_iter().skip(1) {
        let extent = if cy > 0. { 94. } else { 82. };
        let path = vec2((cx - x).max(x - cx - extent).max(0.), (y - cy).abs());
        let undulation = smooth((x - cx - 12.) / 10.) * (swell + 0.69 * curl);
        let cz = cz + undulation;
        z = mix(z, cz, smooth((10. - path.length()) / 8.));
    }
    // A lower saddle below the transverse arch leaves a winding dry exit.
    let saddle = smooth((12. - x.abs()) / 9.) * smooth((y + 85.) / 12.) * smooth((-y - 8.) / 12.);
    z = mix(z, 7.5 + 1.6 * curl + 0.8 * swell, saddle);
    mix(z, 0.75 + 0.41 * curl, smooth((1.05 - pool(x, y)) * 3.8))
}

fn root(x: f32, y: f32) -> Vec3 {
    vec3(x, y, Place::Solgapet.footing(x, y))
}

const OCHRE: Paint = [0.845, 0.413, 0.226, 21.];

fn stone(s: &mut Scene, a: Vec3, b: Vec3, diameter: f32, color: Paint) {
    let axis = b - a;
    let q = Quat::from_rotation_arc(Vec3::Z, axis.normalize());
    let center = (a + b) * 0.5;
    let size = vec3(diameter, diameter, axis.length());
    s.fixture(center, size, q, true);
    s.batch.outcrop(center, size, q, color);
}

// The mesh compiler centres each model on its bounds. Restore the survey
// datums from the generators before turning the span across the wash.
fn arch(s: &mut Scene, origin: Vec3, yaw: f32, scale: f32) {
    let q = Quat::from_rotation_z(yaw);
    let at = origin + q * vec3(-0.451, -1.002, 7.424) * scale;
    let size = Vec3::from_array(asset::SUNARCH.pack.size) * scale;
    asset::place(s, asset::SUNARCH_ID, at, size, q);
}

pub(super) fn build(s: &mut Scene) {
    arch(s, vec3(-49., 0., 4.), 0., 1.);
    arch(s, vec3(68., 0., 4.), 2.88, 0.72);
    arch(s, vec3(-10., 53., 24.), 3.26, 0.69);
    arch(s, vec3(0., -48., 7.), FRAC_PI_2, 0.85);
    scree(s);
    grove::build(s);
    asset::on_base(
        s,
        asset::PUMPHOUSE_ID,
        vec3(15.598, 0.501, 0.),
        Vec3::ONE,
        Quat::IDENTITY,
    );
}

// Talus accumulates in fans at the foot of the scarps. Keep the larger
// pieces high in each fan, with chips trailing down into the wash.
fn scree(s: &mut Scene) {
    for (x, y, width) in [
        (-86., -14., 6.),
        (-71., 10., 5.),
        (-63., -7.5, 2.4),
        (-55., 6.4, 2.9),
        (-53., -7., 3.8),
        (-44., 8., 3.2),
        (-39., -11., 3.1),
        (-44., -24., 5.6),
        (-76., 62., 4.7),
        (-53., 47., 2.8),
        (-33., 61., 4.),
        (-16., 47., 3.1),
        (9., 59., 3.9),
        (27., 44., 5.4),
        (42., 30., 4.6),
        (59., 17., 5.),
        (68., -12., 4.6),
        (84., -20., 6.),
        (61., -33., 5.2),
        (32., -34., 4.),
        (16., -46., 5.),
        (-14., -55., 6.),
        (-22., -36., 4.),
        (103., 4., 5.),
        (-35., -14., 1.9),
        (35., -12., 1.4),
        (49., 8., 2.3),
        (-16., 9., 1.7),
    ] {
        let center = vec2(x, y);
        let mut seed = Seed(x.to_bits() ^ y.to_bits().rotate_left(11));
        for _ in 0..21 {
            let a = seed.range(0., TAU);
            let f = seed.range(0., 1.);
            let [x, y] = (center + vec2(a.cos() * 1.5, a.sin()) * width * f).to_array();
            if y.abs() < 3.
                || (y - 53.).abs() < 3.
                || (y + 19.).abs() < 3.
                || x.abs() < 3.
                || pool(x, y) < 0.93
            {
                continue;
            }
            let at = root(x, y);
            let w = 0.11 + width * seed.range(0.13, 0.93) * (1. - f).powi(2);
            let axis = vec3(seed.range(-0.74, 0.62), seed.range(-0.41, 0.43), 1.);
            stone(
                s,
                at - axis * w * 0.61,
                at + axis * w * seed.range(0.12, 0.47),
                w,
                tint(OCHRE, seed.range(0.76, 1.16)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::blueprint::Site;

    #[test]
    fn both_levels_of_the_station_and_the_four_rock_windows_are_open() {
        let scene = Scene::at(Place::Solgapet);
        let site = Site::build(&scene);
        let course = site.course(&scene.obstacles);
        for &(name, eye, _, _) in SHOTS {
            assert!(
                course.height(eye) > 0.1 && course.clearance(eye, eye, 0.12) == 1.,
                "{name} camera at {eye:?}"
            );
        }
        for (start, end) in [
            ([-80., 0., 5.6], [83., 0., 5.6]),
            ([7., 0., 11.], [26., 0., 11.]),
            ([-65., 53., 28.], [25., 53., 28.]),
            ([-30., -19., 7.], [48., -19., 7.]),
            ([0., -73., 14.], [0., -20., 14.]),
        ] {
            // The imported triangles at both detail levels must leave the
            // station and arches as open as their physical contact shapes.
            for surface in scene.batch.surfaces().filter(|s| s.is_imported()) {
                assert!(
                    !surface.blocks_line(start.into(), end.into(), 0.17),
                    "mesh across {start:?} to {end:?}"
                );
            }
            for (a, b) in [(start, end), (end, start)] {
                let t = course.clearance(a, b, 0.32);
                assert_eq!(
                    t,
                    1.,
                    "{a:?} to {b:?} hits {:?}",
                    Vec3::from_array(a).lerp(b.into(), t)
                );
            }
        }
        for (a, b) in [
            ([-49., 0., 7.], [-49., 0., 23.]),
            ([-49., 0., 7.], [-49., 17., 7.]),
            ([-12., 0., 10.8], [-12., 7., 10.8]),
            ([16., 0., 6.], [16., 0., 10.]),
            ([16., 0., 11.], [16., 0., 15.]),
        ] {
            assert!(course.clearance(a, b, 0.14) < 1., "missed {a:?} to {b:?}");
        }
    }
}
