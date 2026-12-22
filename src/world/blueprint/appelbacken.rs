//! An orchard on a moraine ridge. Cart tracks converge on the threshing barn,
//! descend to a mill stream and pass the remains of a village kart circuit.
use super::{GLASS, Paint, Quat, RUBBER, Scene, Vec3, ZINC};
use glam::{Vec2, vec2, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

mod barn;
mod circuit;
mod garden;
mod grove;
mod meadow;

const YARD: f32 = 24.;
const RIDGE: f32 = 39.;
const PADDOCK: f32 = 18.;
const WATER: f32 = 10.;
const FALU: Paint = [0.63, 0.18, 0.125, 26.];
const OXBLOOD: Paint = [0.38, 0.09, 0.065, 26.];
const LINSEED: Paint = [0.94, 0.89, 0.76, 26.];
const TIMBER: Paint = [0.46, 0.32, 0.21, 17.];
const SILVER: Paint = [0.52, 0.48, 0.39, 17.];
const SHALE: Paint = [0.35, 0.34, 0.31, 21.];
const TAR: Paint = [0.17, 0.155, 0.135, 19.];
const TERRACOTTA: Paint = [0.65, 0.31, 0.195, 23.];
const SAGE: Paint = [0.25, 0.355, 0.265, 26.];
const STRAW: Paint = [0.755, 0.595, 0.305, 27.];
const BARK: Paint = [0.275, 0.225, 0.17, 17.];

pub(super) const STARTS: [[f32; 3]; 3] = [
    [-24., 0., YARD],
    [-132., 54., RIDGE],
    [-62., -90., PADDOCK + circuit::PAVING],
];

pub(super) const PROBES: [[f32; 4]; 6] = [
    [-14., 0., YARD + 1.8, 1.],
    [12., 0., YARD + 2.4, 1.],
    [12., 0., YARD + 7.3, 1.],
    [-9., -17., YARD + 1.5, 1.],
    [-82., 54., 35., 1.],
    [96., 0., WATER + 1., 1.],
];

pub(super) fn build(s: &mut Scene) {
    barn::build(s);
    garden::build(s);
    circuit::build(s);
    meadow::build(s);
    grove::build(s);
}

fn smooth(t: f32) -> f32 {
    let v = t.clamp(0., 1.);
    v * v * (3. - 2. * v)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn pad(p: Vec2, center: Vec2, half: Vec2, skirt: f32) -> f32 {
    let d = ((p - center).abs() - half).max(Vec2::ZERO);
    1. - smooth(d.length() / skirt)
}

pub(super) fn stream(y: f32) -> f32 {
    let bend = (y * 0.048).sin() * 5. + (y * 0.026).sin() * 8.;
    96. + bend * smooth((y.abs() - 3.) / 30.)
}

// The same function supplies the render and collision meshes. Four terraces
// preserve flat launch spots while the orchard follows the slope between them.
pub(super) fn ground(x: f32, y: f32) -> f32 {
    let p = vec2(x, y);
    let wave = (x * 0.016 + y * 0.006).sin();
    let escarpment = 15. * (-x / 230.).clamp(0., 1.);
    let rolls = 4.7 * (y * 0.023 + x * 0.003).cos()
        + 2.4 * (y * 0.045 - x * 0.018).sin()
        + 1.3 * (y * 0.062 + x * 0.073).sin();
    let mut z = 22. + escarpment + rolls - wave * 10.;
    let orchard = mix(RIDGE, YARD, smooth((x + 124.) / 100.));
    z = mix(z, orchard, pad(p, vec2(-78., 64.), vec2(59., 22.), 32.));
    z = mix(z, RIDGE, pad(p, vec2(-132., 54.), vec2(8., 7.), 36.));
    z = mix(z, YARD, pad(p, vec2(-2., -6.), vec2(39., 34.), 50.));
    z = mix(z, PADDOCK, pad(p, vec2(-74., -167.), vec2(136., 87.), 36.));

    let d = (x - stream(y)).abs();
    let bed = WATER - 0.75 + 3.2 * smooth((d - 1.5) / 5.2);
    let reach = mix(54., 13., smooth((-y - 24.) / 54.));
    mix(bed, z, smooth((d - 9.) / reach))
}

fn dirt(p: Vec2) -> f32 {
    let yard = pad(p, vec2(-3., 0.), vec2(11., 6.), 5.);
    let lane = (p.y.abs() - 0.85).abs();
    let track = (1. - smooth((lane - 0.3) / 1.75))
        * smooth((p.x + 82.) / 25.)
        * (1. - smooth((p.x - 113.) / 60.));
    let drive = (1. - smooth(((p.x + 30.).abs() - 1.) / 2.5))
        * smooth((p.y + 104.) / 15.)
        * (1. - smooth(p.y / 10.));
    let path = (1. - smooth(((p.x + 9.).abs() - 0.6) / 1.5))
        * smooth((p.y + 21.) / 4.)
        * (1. - smooth(p.y + 5.));
    let turn = pad(p, vec2(13., -16.), vec2(7., 4.), 3.2);
    yard.max(track).max(drive).max(path).max(turn)
}

pub(super) fn biome(x: f32, y: f32) -> [f32; 4] {
    let p = vec2(x, y);
    let variation = (x * 0.042 + y * 0.023).cos() * 0.4 + (y * 0.07 - x * 0.11).sin() * 0.25;
    let mowing = (y * 1.047 + x * 0.12).cos();
    let orchard = pad(p, vec2(-68., 66.), vec2(62., 26.), 12.);
    let field = pad(p, vec2(216., -90.), vec2(72., 125.), 6.).max(pad(
        p,
        vec2(-276., 58.),
        vec2(64., 146.),
        8.,
    ));
    let stubble = vec3(0.69, 0.535, 0.265) + Vec3::splat(0.055 * (x * 0.89).cos());
    let turf = vec3(0.47, 0.50, 0.22)
        + vec3(0.092, 0.066, 0.03) * variation
        + vec3(-0.097, -0.035, -0.04) * orchard
        + Vec3::splat(0.018 * mowing);
    let bank = 1. - smooth(((x - stream(y)).abs() - 3.) / 3.);
    let worn = dirt(p).max(bank);
    let gravel = vec3(0.595, 0.50, 0.395) + Vec3::splat(variation * 0.055);
    let rgb = turf.lerp(stubble, field).lerp(gravel, worn);
    let mown = pad(p, vec2(-74., -167.), vec2(136., 87.), 10.);
    rgb.extend((1. - worn) * (1. - field * 0.6) * (1. - mown * 0.84))
        .to_array()
}

fn earth(x: f32, y: f32) -> Vec3 {
    vec3(x, y, ground(x, y))
}

fn beam(s: &mut Scene, a: Vec3, b: Vec3, w: f32, paint: Paint) {
    let dir = b - a;
    s.batch.oriented(
        (a + b) * 0.5,
        vec3(w, w, dir.length()),
        Quat::from_rotation_arc(Vec3::Z, dir.normalize()),
        paint,
    );
}

fn limb(s: &mut Scene, a: Vec3, b: Vec3, diameter: f32, paint: Paint) {
    let dir = b - a;
    s.pillar(
        (a + b) * 0.5,
        vec3(diameter, diameter, dir.length()),
        Quat::from_rotation_arc(Vec3::Z, dir.normalize()),
        paint,
    );
}

fn tint([r, g, b, material]: Paint, k: f32) -> Paint {
    [(r * k).min(1.), (g * k).min(1.), (b * k).min(1.), material]
}

// Each group has a private sequence. Editing a shrub can't move a flight line.
struct Seed(u32);

impl Seed {
    fn range(&mut self, min: f32, max: f32) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let unit = f32::from_bits(0x3f80_0000 | (self.0 >> 9)) - 1.;
        mix(min, max, unit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::blueprint::{Place, Site};

    #[test]
    fn yard_loft_veranda_and_creek_form_open_lines() {
        let scene = Scene::at(Place::Appelbacken);
        let site = Site::build(&scene);
        let course = site.course(&scene.obstacles);
        eprintln!(
            "{} surfaces, {} colliders",
            scene.batch.surfaces().count(),
            site.parts.len()
        );
        let clear = |a: [f32; 3], b: [f32; 3]| {
            assert_eq!(course.clearance(a, b, 0.22), 1., "{a:?} to {b:?}");
        };
        // Through the barn, over the loft, down the hatch, across the yard.
        clear([-28., 0., 25.], [40., 0., 25.]);
        clear([-15., 0., 30.5], [30., 0., 30.5]);
        clear([12., 0., 31.7], [12., 0., 24.9]);
        clear([12., -12., 25.], [12., 16., 25.]);
        clear([-28., -17.7, 25.87], [6., -17.7, 25.87]);
        clear([96., -9., 11.1], [96., 9., 11.1]);
        clear([-120., -90., 19.12], [15., -90., 19.12]);
        for x in -132_i16..0 {
            let at = |i| (earth(f32::from(i), 54.) + Vec3::Z * 1.65).to_array();
            clear(at(x), at(x + 1));
        }
        for [x, y, z] in STARTS {
            assert!(
                (course.height([x, y, z + 0.12]) - 0.12).abs() < 0.002,
                "{x} {y}"
            );
        }
        for [x, y, z, _] in PROBES {
            assert!(course.height([x, y, z]) > 0.25, "probe at {x} {y} {z}");
        }
    }

    #[test]
    fn road_and_trench_follow_the_floodplain() {
        let mut scene = Scene::default();
        circuit::build(&mut scene);
        for part in scene.batch.surfaces().filter(|p| p.paint[3] == 20.) {
            for y in [-0.5, 0.5] {
                for x in [-0.5, 0.5] {
                    let p = part.center + part.rotation * (part.size * vec3(x, y, 0.));
                    let z = ground(p.x, p.y);
                    assert!((z - PADDOCK).abs() < 0.06, "asphalt at {p:?} above {z}");
                }
            }
        }
        for y in -512_i16..=512 {
            let y = f32::from(y);
            assert!(ground(stream(y), y) < WATER);
            for edge in [-7., 7.] {
                assert!(ground(stream(y) + edge, y) > WATER);
            }
        }
    }
}
