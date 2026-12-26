//! An orchard on a moraine ridge. Cart tracks converge on the threshing barn,
//! descend to a mill stream and pass the remains of a village kart circuit.
use super::planting::{BARK, Seed, mix, rod, smooth, tint};
use super::{Paint, Quat, RUBBER, Scene, Vec3, ZINC};
use glam::{Vec2, vec2, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

mod barn;
mod circuit;
mod fields;
pub(super) use fields::tracks;
mod garden;
mod grove;
mod meadow;
mod press;
mod woodland;
pub use woodland::orchard_line;

const YARD: f32 = 24.;
const RIDGE: f32 = 39.;
const PADDOCK: f32 = 18.;
const WATER: f32 = 10.;
const GLADE: [f32; 3] = [-266., 56., 36.45];
const BRIDGE: [f32; 3] = [96., 0., WATER + 2.59];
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

pub(super) const STARTS: [[f32; 3]; 5] = [
    [-24., 0., YARD],
    [-132., 54., RIDGE],
    [-62., -90., PADDOCK + circuit::PAVING],
    GLADE,
    [BRIDGE[0] - 5., BRIDGE[1], BRIDGE[2]],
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
    woodland::build(s);
    fields::standing(s);
}

fn pad(p: Vec2, center: Vec2, half: Vec2, skirt: f32) -> f32 {
    let d = ((p - center).abs() - half).max(Vec2::ZERO);
    1. - smooth(d.length() / skirt)
}

pub(in crate::world) fn stream(y: f32) -> f32 {
    let bend = (y * 0.051).sin() * 6.218 + (y * 0.028).sin() * 7.821 + (y * 0.189).sin() * 1.882;
    96. + bend * smooth((y.abs() - 6.) / 24.)
}

// The same function supplies the render and collision meshes. The terraces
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
    let [gx, gy, level] = GLADE;
    z = mix(z, level, pad(p, vec2(gx, gy), vec2(2., 2.), 7.));

    let d = (x - stream(y)).abs();
    let erosion = smooth((y.abs() - 3.) / 12.)
        * (0.573 * (y * 0.134 + x * 0.122).cos() + 0.349 * (x * 0.84 - y * 0.396).sin());
    let bed = WATER - 0.872 + 3.331 * smooth((d - 1.42 + erosion) / 5.28);
    let reach = mix(54., 13., smooth((-y - 24.) / 54.));
    mix(bed, z, smooth((d - 9.) / reach))
}

fn swath(p: Vec2) -> (f32, f32) {
    let rolls = (p.x * 0.042 + p.y * 0.023).cos();
    (rolls, rolls * 0.47 + (p.y * 0.07 - p.x * 0.11).sin() * 0.33)
}

fn lane(from: f32, to: f32, x: f32) -> f32 {
    smooth((x - from) / 6.) * smooth((to - x) / 9.)
}

fn lanes(p: Vec2, shoulders: f32) -> [(f32, f32, f32); 4] {
    let crossing = (p.x * 0.043).sin() * 2.97 * smooth(((p.x - 96.).abs() - 7.) / 22.);
    let drive_x = -31. + (p.y * 0.069).sin() * 4.9;
    [
        (p.y - crossing + shoulders, lane(-109., 172., p.x), 1.),
        (p.x - drive_x + shoulders, lane(-99., 6., p.y), 1.),
        (
            p.y - 54. + 0.86 * (p.x * 0.096).sin() + shoulders,
            lane(-144., 2., p.x),
            0.845,
        ),
        (
            p.x + 58. + (p.y * 0.119).sin() * 2.8,
            lane(-5., 97., p.y),
            0.753,
        ),
    ]
}

fn shoulders(p: Vec2) -> f32 {
    (p.x * 0.723 + p.y * 0.41).sin() * 0.177 + (p.y * 1.173 - p.x * 0.312).cos() * 0.137
}

const HALF_AXLE: f32 = 0.934;

fn near_lane(p: Vec2, margin: f32) -> bool {
    p.y.abs() < 5. + margin
        || (p.x + 31.).abs() < 7. + margin
        || (p.y - 54.).abs() < 3. + margin
        || (p.x + 58.).abs() < 4.5 + margin
}

// Suppress shoots that would grow through puddles. Keep the centre strip
// and the same sixteen occupancy bits as meadow::occupancy.
pub(in crate::world) fn wheel_clearance(at: Vec2, pitch: f32, mut bits: u32) -> u32 {
    if !near_lane(at + pitch * 0.5, pitch * 0.5) {
        return bits;
    }
    for i in 0..16u32 {
        if bits & (1 << i) == 0 {
            continue;
        }
        let p = at + (vec2((i & 3) as f32, (i >> 2) as f32) + 0.5) * (pitch * 0.25);
        if lanes(p, shoulders(p))
            .into_iter()
            .any(|(d, w, _)| w > 0.15 && (d.abs() - HALF_AXLE).abs() < 0.176 + 0.085 * pitch)
        {
            bits &= !(1 << i);
        }
    }
    bits
}

// Signed optical relief. Compacted soil lies below the original surface.
// Store the lateral offset from a wheel in metres and the signed strength
// (positive for east-west runs). The sign never depends on camera angle.
pub(in crate::world) fn wheel_imprint(p: Vec2, river: f32) -> (f32, Vec2) {
    let profile = |x: f32| {
        0.019 * (1. - smooth((x - 0.348).abs() / 0.191))
            - 0.048 * (1. - smooth((x - 0.072) / 0.206))
    };
    // Reject whole strips outside the maximum excursion of each lane
    // before evaluating the six bends and shoulder oscillations.
    let mut tread = Vec2::ZERO;
    if near_lane(p, 0.) {
        let mut h = 0_f32;
        let mut nearest = 0.67;
        for (i, (d, w, strength)) in lanes(p, shoulders(p)).into_iter().enumerate() {
            if w <= 0. {
                continue;
            }
            let offset = d - HALF_AXLE.copysign(d);
            let z = profile(offset.abs()) * w * strength;
            if z.abs() > h.abs() {
                h = z;
            }
            if offset.abs() < nearest {
                nearest = offset.abs();
                let direction = if i % 2 == 0 { 1. } else { -1. };
                tread = vec2(offset, direction * w * strength);
            }
        }
        if h != 0. {
            return (h, tread);
        }
    }
    (
        fields::tyres(p, river).map_or(0., |(d, gain)| profile(d) * gain),
        tread,
    )
}

fn dirt(p: Vec2) -> f32 {
    if p.x < -165. || p.x > 184. || p.y < -102. || p.y > 103. {
        return woodland::ruts(p);
    }
    let shoulders = shoulders(p);
    let ruts = |distance: f32| {
        let tyre = (distance.abs() - HALF_AXLE).abs();
        1. - smooth((tyre - 0.241) / (1.472 + 0.67 * shoulders))
    };
    let road = lanes(p, shoulders)
        .into_iter()
        .map(|(d, w, strength)| ruts(d) * w * strength)
        .fold(woodland::ruts(p), f32::max);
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
    planting(x, y).0
}

// Surface tint and cover, forest litter, then standing grain. The terrain
// and the instanced plants share the same boundaries at every distance.
pub(super) fn planting(x: f32, y: f32) -> ([f32; 4], f32, f32) {
    let p = vec2(x, y);
    let (rolls, variation) = swath(p);
    // Swaths bend and change width as the tractor follows the ridge. Short
    // patches and dry heads remain in distinct clumps between mowing passes.
    let mowing = (y * 0.87 + x * 0.144 + rolls * 1.711 + variation).cos();
    let bur = (x * 0.29 - y * 0.351 + mowing).cos() + (y * 0.271 + x * 0.488).sin();
    let dry = smooth(0.29 + variation * 0.923 + 0.233 * bur);
    let orchard = pad(p, vec2(-68., 66.), vec2(62., 26.), 12.);
    let turf = vec3(0.441, 0.486, 0.222)
        + vec3(0.054, 0.048, 0.026) * variation
        + vec3(0.122, 0.042, 0.039) * dry
        + vec3(-0.069, -0.048, -0.037) * orchard
        + Vec3::splat(0.023 * mowing);
    let river = stream(y);
    let bank = 1. - smooth(((x - river).abs() - 3.) / 3.);
    // Grass survives between the wheels on the orchard lane. Farther
    // downhill, traffic at the turn leaves a wider patch of bare earth.
    let lane = (y - 54. + 0.86 * (x * 0.096).sin()).abs();
    let strip = (1. - smooth(lane * 0.86)) * orchard * smooth((x + 58.).abs() * 0.143);
    let worn = (dirt(p) * (1. - strip * 0.597)).max(bank);
    let gravel = vec3(0.595, 0.50, 0.395) + Vec3::splat(variation * 0.055 - orchard * 0.061);
    let mown = pad(p, vec2(-74., -167.), vec2(136., 87.), 10.);
    let garden = pad(
        FARMHOUSE.local(p),
        vec2(-10., -24.),
        vec2(13.71, 12.41),
        2.72,
    );
    let growth = (1. - 0.105 * orchard)
        * (1. - 0.381 * garden)
        * (1. - mown * 0.627)
        * (0.979 - 0.117 * dry + 0.104 * bur + 0.098 * mowing);
    let (plot, grain) = fields::surface(p, river, turf.extend(growth.min(1.)), variation, bur);
    let (floor, litter) = woodland::floor(p, plot, variation, bur);
    let tint = floor
        .lerp(gravel.extend(0.), worn)
        .clamp(glam::Vec4::ZERO, glam::Vec4::ONE)
        .to_array();
    let ripe = grain * (1. - worn) * smooth((floor.x - floor.y) / 0.12);
    (tint, litter * (1. - worn), ripe)
}

fn earth(x: f32, y: f32) -> Vec3 {
    vec3(x, y, super::Place::Appelbacken.footing(x, y))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::blueprint::{Place, Site};

    #[test]
    fn wheel_prints_clear_the_same_planting_sites_in_both_directions() {
        // East along the barn and north towards the orchard. The bit
        // belongs to the centre of slot zero in a two-metre meadow bed.
        for (p, heading) in [(vec2(0., 0.8), 1.), (vec2(-58., 50.), -1.)] {
            let (h, wheel) = wheel_imprint(p, stream(p.y));
            assert!(h < -0.033 && wheel.x.abs() < 0.045, "{p} {h} {wheel}");
            assert!(wheel.y * heading > 0.7);
            assert_eq!(wheel_clearance(p - 0.25, 2., 1), 0);
        }
        let centre = Vec2::splat(-0.25);
        assert_eq!(wheel_clearance(centre, 2., 1), 1);
        assert_eq!(wheel_clearance(centre, 2., 0), 0);
        assert_eq!(wheel_clearance(vec2(34., 34.), 2., 0xf2ea), 0xf2ea);
    }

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
