//! Beyond the physical heightfield a low-frequency continuation carries
//! the landscape out to the horizon. All distances and noise scales are metres.
use super::{Place, Uniforms};
use glam::{Vec2, Vec3, Vec4, vec2, vec3};

pub(super) fn hash(mut v: u32) -> f32 {
    v ^= v >> 16;
    v = v.wrapping_mul(0x7feb_352d);
    v ^= v >> 15;
    v = v.wrapping_mul(0x846c_a68b);
    f32::from_bits(0x3f80_0000 | (v >> 9)) - 1.
}

fn smooth(t: f32) -> f32 {
    let v = t.clamp(0., 1.);
    v * v * (3. - 2. * v)
}

fn noise(p: Vec2) -> f32 {
    let floor = p.floor();
    let [x, y] = (p - floor).to_array().map(smooth);
    let [i, j] = floor.as_ivec2().to_array().map(i32::cast_unsigned);
    let row = |k: u32| {
        let v = k.wrapping_mul(8191).wrapping_add(i);
        (1. - x) * hash(v) + x * hash(v.wrapping_add(1))
    };
    (1. - y) * row(j) + y * row(j.wrapping_add(1))
}

pub(super) struct Region {
    pub(super) place: Place,
    pub(super) rim: f32,
    pub(super) sun: Vec3,
    pub(super) key: Vec3,
    pub(super) diffuse: [Vec4; 3],
    tint: Vec3,
    offset: Vec2,
}

pub(super) struct Soil {
    pub(super) altitude: f32,
    pub(super) wood: f32,
    pub(super) relief: f32,
}

impl Region {
    pub(super) fn new(place: Place, lighting: Uniforms) -> Self {
        let [red, green, blue, _] = lighting.skylight;
        let offset = match place {
            Place::Varvet => vec2(417.3, -928.7),
            Place::Skaret => vec2(-639.8, 267.9),
            Place::Appelbacken | Place::Blueprint | Place::Solgapet => Vec2::ZERO,
        };
        Self {
            place,
            rim: 256. * place.pitch(),
            sun: Vec4::from_array(lighting.sun).truncate(),
            key: Vec4::from_array(lighting.key).truncate(),
            diffuse: [red, green, blue].map(Vec4::from_array),
            tint: Vec4::from_array(lighting.ambient).truncate(),
            offset,
        }
    }

    pub(super) fn sample(&self, p: Vec2) -> Soil {
        let edge = (p.abs().max_element() - self.rim).max(0.);
        let q = p + self.offset;
        // The glacial striations and elongated skerries share a strike.
        let axis = vec2(0.866, -0.5);
        let bed = vec2(q.dot(axis) * 0.63, q.dot(axis.perp()));
        let grain = 2. * noise(bed / 43.) - 1.;
        let ledge = 2. * noise((bed + grain * 14.) / 103.) - 1.;
        let folds = 2. * noise((bed + ledge * 34.) / 305.) - 1.;
        let hill = 2. * noise((q + folds * 90.) / 562.) - 1.;
        let far = smooth((edge - 185.) / 975.);
        let tree_line = noise(q / 84.) + 0.35 * ledge + 0.16 * grain;

        if self.place == Place::Solgapet {
            let ridge = 0.53 + 0.46 * folds + 0.23 * hill + 0.14 * ledge + 0.06 * grain;
            let cap = smooth((ridge - 0.52) * 7.);
            let height = 12. + (105. + far * 240.) * (0.57 * cap + 0.63 * ridge.max(0.));
            let skirt = smooth(edge / 116.);
            let altitude = if skirt == 1. {
                height
            } else {
                (1. - skirt) * self.place.ground(p.x, p.y) + skirt * height
            };
            return Soil {
                altitude,
                wood: 0.,
                relief: grain,
            };
        }

        if self.place == Place::Appelbacken {
            let outer = 42. + 13. * folds + 6. * ledge + 2.7 * grain + (15. + 42. * far) * hill;
            let outer = 8. + 0.5 * ((outer - 8.) + ((outer - 8.).powi(2) + 16.).sqrt());
            let mix = smooth(edge / 167.);
            // Match every two-metre sample around the farm perimeter.
            let z = if mix == 1. {
                outer
            } else {
                self.place.ground(p.x, p.y) * (1. - mix) + outer * mix
            };
            let wood = smooth(edge / 70.) * smooth((tree_line - 0.18 + 0.25 * far) / 0.49);
            return Soil {
                altitude: z + wood * 11.,
                wood,
                relief: grain,
            };
        }

        // Open water faces southeast. The coast closes into lower woodland
        // inland, with detached slabs between the village and the mainland.
        let range = p.length().max(1.);
        let sea = (p.x * 0.68 - p.y * 0.73) / range;
        let open = smooth((sea - 0.62) / 0.33);
        let mainland = smooth((p.y / range - 0.12) * 1.6);
        let shoals = 14.5 * folds + 9.3 * ledge + 4.4 * grain;
        let shore = 9.4 * mainland - 6. - open * 8.6;
        let coast = shoals + shore + hill * 6. + far * (45. * hill + 22. * mainland - 17. * open);
        let relief = smooth(edge / 29.);
        let rock = -5. + (coast + 5.).max(0.) * relief;
        let wood = smooth((rock - 3.1) / 16.) * smooth((tree_line + mainland * 0.42 - 0.21) / 0.7);
        Soil {
            altitude: rock + wood * 8.,
            wood,
            relief: grain,
        }
    }

    pub(super) fn ambient(&self, normal: Vec3) -> Vec3 {
        let basis = Vec4::new(1., normal.x, normal.y, normal.z);
        self.tint * Vec3::from_array(self.diffuse.map(|channel| channel.dot(basis).max(0.025)))
    }

    pub(super) fn light(&self, p: Vec2, soil: &Soil) -> Vec3 {
        let step = Vec2::splat(3.1);
        let slope = |d: Vec2| self.sample(p - d).altitude - self.sample(p + d).altitude;
        let normal = vec3(slope(step * Vec2::X), slope(step * Vec2::Y), step.x * 2.).normalize();
        let cloud = 0.73 + 0.27 * noise((p + self.offset) / 187.);
        let direct = self.key * (1.72 * normal.dot(self.sun).max(0.) * cloud);
        let base = if self.place == Place::Solgapet {
            let rock = vec3(0.53, 0.154, 0.083);
            rock.lerp(vec3(0.84, 0.39, 0.151), smooth((normal.z - 0.65) * 3.))
                * (0.91 + 0.09 * soil.relief)
        } else if self.place == Place::Appelbacken {
            let [r, g, b, _] = self.place.biome(p.x, p.y);
            let near = vec3(r, g, b);
            let far = vec3(0.143, 0.154, 0.053) * (1. + soil.relief * 0.27);
            near.powf(2.2)
                .lerp(far, smooth((p.abs().max_element() - self.rim) / 54.))
        } else {
            let heath =
                smooth((normal.z + 0.1 * soil.relief - 0.87) / 0.11) * smooth(soil.altitude / 6.);
            let rock = vec3(0.195, 0.159, 0.144) * (1. + soil.relief * 0.16);
            rock.lerp(vec3(0.104, 0.116, 0.043), heath)
                * (0.58 + 0.42 * smooth((soil.altitude + 0.33) / 2.8))
        };
        let spruce = vec3(0.022, 0.049, 0.031) * (1. + soil.relief * 0.36);
        base.lerp(spruce, soil.wood) * (self.ambient(normal) + direct)
    }
}
