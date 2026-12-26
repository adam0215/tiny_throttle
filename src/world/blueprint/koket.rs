//! Köket. A Swedish family kitchen with a dining area and a walled garden.
//! +X looks from the oak table to the sink. Afternoon light enters from −Y.
use super::planting::{rod, tint};
use super::{Paint, Quat, Scene, Vec3};
use glam::vec3;
use std::f32::consts::FRAC_PI_2;

mod cabinets;
mod counter;
mod furniture;
mod garden;
mod room;

pub(super) const STARTS: [[f32; 3]; 3] = [
    [-2.84, -1.98, 0.],
    [-2.50, -0.15, 0.75],
    [0.61, 0.08, 0.925],
];

pub(super) const PROBES: [[f32; 4]; 6] = [
    [-2.64, -1.77, 1.27, 1.],
    [-2.37, 1.89, 1.54, 1.],
    [-0.32, 0.05, 0.46, 1.],
    [1.32, 1.82, 1.31, 1.],
    [2.67, -1.73, 1.68, 1.],
    [3.71, -0.43, 1.31, 1.],
];

pub(super) const SHOTS: &[crate::world::Shot] = &[
    ("kitchen", [-2.78, -2.72, 1.47], [1.52, 0.77, 1.18], 0.91),
    ("joinery", [-1.57, -2.24, 1.33], [1.51, 0.43, 1.117], 0.707),
    ("island", [0.05, -2.78, 1.44], [1.78, 1.32, 1.25], 0.94),
    ("sink", [3.50, -1.24, 1.38], [4.52, 0., 1.15], 0.90),
    ("table", [0.14, 1.86, 1.24], [-2.56, -0.34, 1.09], 0.98),
    ("buffet", [-1.23, -1.12, 1.364], [-3.61, 2.31, 1.193], 0.886),
    ("chairs", [-4.25, 0.09, 0.36], [-1.17, 0.09, 0.24], 1.03),
    ("shelf", [-0.71, -0.36, 0.768], [0.387, 0.195, 0.527], 0.84),
    ("garden", [1.19, -1.76, 1.46], [1.79, -4.13, 1.16], 0.96),
    ("coffee", [3.39, 2.095, 1.205], [3.531, 2.961, 1.086], 0.705),
    ("mixer", [4.12, -0.482, 1.19], [4.689, -0.022, 1.09], 0.924),
    ("glaze", [3.376, 2.545, 1.025], [3.367, 2.781, 0.964], 0.807),
    ("hob", [2.91, 1.936, 1.43], [2.037, 2.921, 1.09], 0.76),
    ("book", [-0.14, 0.102, 0.59], [0.351, 0.375, 0.435], 0.941),
    ("mug", [3.74, 2.528, 1.121], [3.456, 2.762, 1.008], 0.83),
    ("pot", [2.657, 2.422, 1.15], [2.109, 2.864, 1.024], 0.93),
    (
        "geranium",
        [-5.47, -8.67, 0.878],
        [-5.664, -9.451, 0.57],
        0.86,
    ),
    ("shelves", [3.06, -2.36, 1.45], [4.67, -1.89, 1.684], 0.97),
    (
        "detail",
        [2.47, -0.969, 0.995],
        [2.533, -0.357, 0.855],
        0.721,
    ),
    ("marble", [1.21, -0.31, 1.116], [1.328, -0.18, 0.929], 0.74),
    (
        "staves",
        [-1.72, -0.057, 0.933],
        [-1.942, -0.108, 0.75],
        0.71,
    ),
];

pub(super) fn ground(_: f32, _: f32) -> f32 {
    -0.26
}

pub(super) fn biome(x: f32, y: f32) -> Paint {
    let v = 0.025 * (x * 1.23 + y * 0.42).sin();
    let mown =
        (-9.8..-3.7).contains(&y) && x.abs() < 7.8 || (5.0..9.3).contains(&x) && y.abs() < 7.9;
    let path = x + 0.2 + 0.037 * ((y + 5.4) / 0.611).min(0.).powi(2);
    [
        0.41 + v,
        0.52 + v,
        0.24,
        if x.abs() > 15.
            || y.abs() > 15.
            || (x < 5.3 && y > -3.8)
            || (path.abs() < 0.71 && y < -3. && y > -11.5)
        {
            0.
        } else if mown {
            0.207 + v
        } else {
            0.69
        },
    ]
}

const OAK: Paint = [0.797, 0.652, 0.467, 17.];
const LINEN: Paint = [0.94, 0.91, 0.85, 26.];
const BRASS: Paint = [0.98, 0.79, 0.43, 5.];
const INK: Paint = [0.105, 0.126, 0.132, 0.];
const SAGE: Paint = [0.554, 0.585, 0.463, 26.];
const STONE: Paint = [0.918, 0.893, 0.834, 21.];
const BULB: Paint = [1., 0.836, 0.632, 16.];

fn disc(s: &mut Scene, p: Vec3, d: f32, h: f32, paint: Paint) {
    s.batch.cylinder(p, vec3(d, d, h), Quat::IDENTITY, paint);
}

/// A rail or leg with a real cylindrical contact along its entire length.
fn bar(s: &mut Scene, a: Vec3, b: Vec3, diameter: f32, paint: Paint) {
    let v = b - a;
    s.pillar(
        (a + b) * 0.5,
        vec3(diameter, diameter, v.length()),
        Quat::from_rotation_arc(Vec3::Z, v.normalize()),
        paint,
    );
}

pub(super) fn build(s: &mut Scene) {
    room::build(s);
    cabinets::build(s);
    counter::build(s);
    furniture::build(s);
    garden::build(s);
}

#[cfg(test)]
mod tests;
