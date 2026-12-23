//! An orchard on a moraine ridge. Cart tracks converge on the threshing barn,
//! descend to a mill stream and pass the remains of a village kart circuit.
use super::{Paint, Quat, RUBBER, Scene, Vec3, ZINC};
use glam::{Vec2, vec2, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

mod barn;
mod circuit;
mod garden;
mod grove;
mod meadow;
mod press;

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

// Farm buildings were erected at different times around the compacted
// approach. Store the survey once for geometry, footpaths and test routes.
#[derive(Clone, Copy)]
struct Plot {
    pivot: Vec2,
    origin: Vec2,
    yaw: f32,
}

const THRESHING: Plot = Plot {
    pivot: vec2(12., 0.),
    origin: vec2(12., 0.27),
    yaw: 0.0815,
};
const FARMHOUSE: Plot = Plot {
    pivot: vec2(-9., -24.),
    origin: vec2(-11., -25.84),
    yaw: -0.294,
};
const GARAGE: Plot = Plot {
    pivot: vec2(15., -25.),
    origin: vec2(18., -26.65),
    yaw: 0.411,
};

impl Plot {
    fn build(self, s: &mut Scene, f: impl FnOnce(&mut Scene)) {
        s.group(
            self.pivot.extend(YARD),
            (self.origin - self.pivot).extend(0.),
            self.yaw,
            f,
        );
    }

    fn local(self, p: Vec2) -> Vec2 {
        self.pivot + Vec2::from_angle(-self.yaw).rotate(p - self.origin)
    }

    fn world(self, x: f32, y: f32) -> Vec2 {
        self.origin + Vec2::from_angle(self.yaw).rotate(vec2(x, y) - self.pivot)
    }
}

pub(super) const STARTS: [[f32; 3]; 3] = [
    [-24., 0., YARD],
    [-132., 54., RIDGE],
    [-62., -90., PADDOCK + circuit::PAVING],
];

pub(super) const PROBES: [[f32; 4]; 6] = [
    [-14., 0., YARD + 1.8, 1.],
    [12., 0., YARD + 2.4, 1.],
    [12., 0., YARD + 7.3, 1.],
    [-8.97, -19.14, YARD + 1.51, 1.],
    [-82., 54., 35., 1.],
    [96., 0., WATER + 1., 1.],
];

pub(super) fn build(s: &mut Scene) {
    THRESHING.build(s, barn::build);
    garden::build(s);
    press::build(s);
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
    let bend = (y * 0.051).sin() * 6.218 + (y * 0.028).sin() * 7.821 + (y * 0.189).sin() * 1.882;
    96. + bend * smooth((y.abs() - 6.) / 24.)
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
    z = mix(z, YARD, pad(p, vec2(-2., -6.), vec2(40., 38.), 50.));
    z = mix(z, PADDOCK, pad(p, vec2(-74., -167.), vec2(136., 87.), 36.));

    let d = (x - stream(y)).abs();
    let erosion = smooth((y.abs() - 3.) / 12.)
        * (0.573 * (y * 0.134 + x * 0.122).cos() + 0.349 * (x * 0.84 - y * 0.396).sin());
    let bed = WATER - 0.872 + 3.331 * smooth((d - 1.42 + erosion) / 5.28);
    let reach = mix(54., 13., smooth((-y - 24.) / 54.));
    mix(bed, z, smooth((d - 9.) / reach))
}

fn dirt(p: Vec2) -> f32 {
    if p.x < -165. || p.x > 184. || p.y < -102. || p.y > 103. {
        return 0.;
    }
    let shoulders =
        (p.x * 0.723 + p.y * 0.41).sin() * 0.177 + (p.y * 1.173 - p.x * 0.312).cos() * 0.137;
    let ruts = |distance: f32| {
        let tyre = (distance.abs() - 0.934).abs();
        1. - smooth((tyre - 0.241) / (1.472 + 0.67 * shoulders))
    };
    let lane = |from: f32, to: f32, x: f32| smooth((x - from) / 6.) * smooth((to - x) / 9.);
    let crossing = (p.x * 0.043).sin() * 2.97 * smooth(((p.x - 96.).abs() - 7.) / 22.);
    let track = ruts(p.y - crossing + shoulders) * lane(-109., 172., p.x);
    let drive_x = -31. + (p.y * 0.069).sin() * 4.9;
    let drive = ruts(p.x - drive_x + shoulders) * lane(-99., 6., p.y);
    let orchard = ruts(p.y - 54. + 0.86 * (p.x * 0.096).sin() + shoulders) * lane(-144., 2., p.x);
    let north = ruts(p.x + 58. + (p.y * 0.119).sin() * 2.8) * lane(-5., 97., p.y);
    let road = track.max(drive).max(0.845 * orchard).max(0.753 * north);
    if p.x.abs() > 44. || p.y.abs() > 46. {
        return road;
    }
    let yard = pad(
        THRESHING.local(p),
        vec2(-3., -0.78),
        vec2(9., 5.),
        5.2 + shoulders,
    );
    let q = FARMHOUSE.local(p);
    let path = (1. - smooth(((q.x + 9.).abs() + shoulders - 0.54) / 1.5)) * lane(-20., -0.93, q.y);
    let service = GARAGE.local(p);
    let turn = pad(service, vec2(15., -18.), vec2(5., 5.23), 4.1 + shoulders);
    let exit = ruts(service.x - 17.76 + shoulders + 0.34 * (service.y * 0.49).sin())
        * lane(-44., -21., service.y);
    let pass = ruts(p.y + 14. + 0.311 * (p.x - 4.)) * lane(-9., 15., p.x);
    yard.max(turn).max(road).max(path).max(pass).max(exit)
}

pub(super) fn biome(x: f32, y: f32) -> [f32; 4] {
    let p = vec2(x, y);
    let rolls = (x * 0.042 + y * 0.023).cos();
    let variation = rolls * 0.47 + (y * 0.07 - x * 0.11).sin() * 0.33;
    // Swaths bend and change width as the tractor follows the ridge. Short
    // patches and dry heads remain in distinct clumps between mowing passes.
    let mowing = (y * 0.87 + x * 0.144 + rolls * 1.711 + variation).cos();
    let bur = (x * 0.29 - y * 0.351 + mowing).cos() + (y * 0.271 + x * 0.488).sin();
    let dry = smooth(0.29 + variation * 0.923 + 0.233 * bur);
    let orchard = pad(p, vec2(-68., 66.), vec2(62., 26.), 12.);
    let field = pad(p, vec2(216., -90.), vec2(72., 125.), 6.).max(pad(
        p,
        vec2(-276., 58.),
        vec2(64., 146.),
        8.,
    ));
    let stubble = vec3(0.69, 0.535, 0.265) + Vec3::splat(0.055 * (x * 0.89).cos());
    let turf = vec3(0.441, 0.486, 0.222)
        + vec3(0.054, 0.048, 0.026) * variation
        + vec3(0.122, 0.042, 0.039) * dry
        + vec3(-0.069, -0.048, -0.037) * orchard
        + Vec3::splat(0.023 * mowing);
    let bank = 1. - smooth(((x - stream(y)).abs() - 3.) / 3.);
    let worn = dirt(p).max(bank);
    let gravel = vec3(0.595, 0.50, 0.395) + Vec3::splat(variation * 0.055);
    let rgb = turf.lerp(stubble, field).lerp(gravel, worn);
    let mown = pad(p, vec2(-74., -167.), vec2(136., 87.), 10.);
    let garden = pad(
        FARMHOUSE.local(p),
        vec2(-10., -24.),
        vec2(13.71, 12.41),
        2.72,
    );
    let growth = (1. - 0.105 * orchard)
        * (1. - 0.381 * garden)
        * (1. - field * 0.43)
        * (1. - mown * 0.627)
        * (0.979 - 0.117 * dry + 0.104 * bur + 0.098 * mowing);
    rgb.extend(((1. - worn) * growth).clamp(0., 1.)).to_array()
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
    s.bough(
        (a + b) * 0.5,
        vec3(diameter, diameter, dir.length() + diameter * 0.176),
        Quat::from_rotation_arc(Vec3::Z, dir.normalize()),
        paint,
    );
}

fn rod(s: &mut Scene, a: Vec3, b: Vec3, diameter: f32, paint: Paint) {
    let dir = b - a;
    s.batch.cylinder(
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
        let veranda = |x| FARMHOUSE.world(x, -17.7).extend(25.87).to_array();
        clear(veranda(-28.), veranda(6.));
        let bay = |y| GARAGE.world(17.2, y).extend(25.49).to_array();
        clear(bay(-13.1), bay(-35.9));
        let bench = |y| GARAGE.world(12., y).extend(24.85).to_array();
        assert!(course.clearance(bench(-23.), bench(-31.), 0.22) < 0.74);
        let counter = |x, y| press::STALL.world(x, y).extend(25.73).to_array();
        clear(counter(-2.87, 0.1), counter(2.87, 0.1));
        clear(counter(0., -3.), counter(0., 0.25));
        assert!(course.clearance(counter(0., 0.25), counter(0., 1.8), 0.22) < 0.56);
        clear([96., -9., 11.1], [96., 9., 11.1]);
        clear([-120., -90., 19.12], [15., -90., 19.12]);
        clear([-15., -108., 19.46], [-15., -96., 19.46]);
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
