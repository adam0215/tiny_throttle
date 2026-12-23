//! A single photographed hemisphere supplies the cubemap, reflections and
//! first-band diffuse irradiance. The original 4K HDR never ships with the game.
use super::Place;
use glam::{Vec3, Vec4};
use std::f32::consts::{FRAC_2_PI, TAU};
use wgpu::{
    util::{DeviceExt, TextureDataOrder},
    *,
};

/// The exposure control runs after resolve. Editing it or moving a local
/// reflection volume leaves the sky and horizon radiance cacheable.
pub(super) type Key = (Place, [u32; 10]);
pub(super) fn key(place: Place, lights: &super::Uniforms) -> Key {
    let [x, y, z, _] = lights.sun;
    let [r, g, b, _] = lights.key;
    let [sx, sy, sz, night] = lights.solar;
    (
        place,
        [x, y, z, r, g, b, sx, sy, sz, night].map(f32::to_bits),
    )
}

const BLOCKS: usize = 1_048_576 + 262_144 + 65_536 + 16_384;
const WIDTH: usize = 512;
const HEIGHT: usize = 128;
type File = [u8; 8 + BLOCKS + WIDTH * HEIGHT * 4];

struct Panorama {
    altitude: f32,
    blocks: &'static [u8],
    small: &'static [u8],
}

fn panorama(place: Place) -> Option<Panorama> {
    let source: &File = match place {
        Place::Blueprint => return None,
        Place::Varvet => include_bytes!("skies/industrial_sunset.sky"),
        Place::Appelbacken => include_bytes!("skies/evening_road_01.sky"),
        Place::Skaret | Place::Solgapet => include_bytes!("skies/kloppenheim_06.sky"),
    };
    let (meta, data) = source.split_at(8);
    let [b'F', b'S', b'K', b'2', a, b, c, d] = *meta else {
        unreachable!("invalid sky header")
    };
    let (blocks, small) = data.split_at(BLOCKS);
    Some(Panorama {
        altitude: f32::from_le_bytes([a, b, c, d]),
        blocks,
        small,
    })
}

pub(super) fn upload(device: &Device, queue: &Queue, place: Place) -> TextureView {
    let (width, height, levels, format, bytes): (u32, u32, u32, _, &[u8]) = match panorama(place) {
        Some(p)
            if device
                .features()
                .contains(Features::TEXTURE_COMPRESSION_ASTC) =>
        {
            (
                4096,
                1024,
                4,
                TextureFormat::Astc {
                    block: AstcBlock::B8x8,
                    channel: AstcChannel::Unorm,
                },
                p.blocks,
            )
        }
        Some(p) => (512, 128, 1, TextureFormat::Rgba8Unorm, p.small),
        None => (1, 1, 1, TextureFormat::Rgba8Unorm, &[0; 4]),
    };
    device
        .create_texture_with_data(
            queue,
            &TextureDescriptor {
                label: Some("Logarithmic sky radiance"),
                size: super::extent([width, height, 1]),
                dimension: TextureDimension::D2,
                format,
                mip_level_count: levels,
                sample_count: 1,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            TextureDataOrder::LayerMajor,
            bytes,
        )
        .create_view(&Default::default())
}

// Fit two monotonically increasing quadratics through the horizon, the
// measured solar centre and the zenith. Their tangents match at the sun.
// The opposite hemisphere stays fixed. See solar_chart in atmosphere.wgsl.
fn chart(z: f32, front: f32, solar: f32, source: f32, slope: f32) -> f32 {
    let d = z - solar;
    let (reach, span) = if d < 0. {
        (source, solar)
    } else {
        (1. - source, 1. - solar)
    };
    let warped = source + d * (slope + (reach / span - slope) * d.abs() / span);
    z + (warped - z) * front.max(0.).powi(2)
}

impl Panorama {
    fn sample(&self, x: usize, z: f32) -> Vec3 {
        let v = (1. - z.clamp(0., 1.).asin() * FRAC_2_PI) * HEIGHT as f32 - 0.5;
        let y = glam::Vec2::splat(v.max(0.)).as_uvec2().x as usize;
        let read = |row: usize| {
            let at = x + row.min(HEIGHT - 1) * WIDTH;
            let [r, g, b, _] = self
                .small
                .as_chunks::<4>()
                .0
                .get(at)
                .copied()
                .unwrap_or_default();
            Vec3::from_array([r, g, b].map(|c| ((f32::from(c) * (6. / 255.)).exp2() - 1.) / 7.))
        };
        read(y).lerp(read(y + 1), v.max(0.).fract())
    }
}

/// Three RGB coefficient rows dotted with (1,n.x,n.y,n.z), then the
/// orientation of the source at bake time. Linear irradiance divided by pi.
pub(super) fn field(place: Place, sun: Vec3) -> [[f32; 4]; 4] {
    let base = [
        Vec4::new(0.2975, 0., 0., 0.2325),
        Vec4::new(0.4095, 0., 0., 0.2705),
        Vec4::new(0.5800, 0., 0., 0.3200),
        Vec4::ZERO,
    ];
    let Some(p) = panorama(place) else {
        return base.map(Into::into);
    };
    let axis = sun.truncate().normalize_or_zero();
    let altitude = sun.z.clamp(0.001, 0.999999);
    let ratio = (p.altitude / altitude).min((1. - p.altitude) / (1. - altitude));
    let slope = ratio * (2. - ratio);

    // Equal solid-angle cells on the upper hemisphere. Only the direct
    // disc is excluded. Its energy already enters through the shadow atlas.
    const ROWS: u16 = 28;
    const STRIDE: usize = 4;
    let mut sum = [Vec4::ZERO; 3];
    for x in (STRIDE / 2..WIDTH).step_by(STRIDE) {
        let phi = (0.5 - (x as f32 + 0.5) / WIDTH as f32) * TAU;
        let (left, front) = phi.sin_cos();
        let xy = axis * front + axis.perp() * left;
        for i in 0..ROWS {
            let z = (f32::from(i) + 0.5) / f32::from(ROWS);
            let dir = xy * (1. - z * z).sqrt();
            let src = chart(z, front, altitude, p.altitude, slope);
            let sky = p.sample(x, src).min(Vec3::splat(3.));
            let basis = Vec4::new(0.5, dir.x, dir.y, z);
            for (row, energy) in sum.iter_mut().zip(sky.to_array()) {
                *row += basis * energy;
            }
        }
    }

    // Cosine convolution multiplies the constant and directional moments by
    // 1/(4 pi) and 1/(2 pi). A low, diffuse ground return fills the lower half.
    let samples = (WIDTH / STRIDE) as f32 * f32::from(ROWS);
    let mut light = base;
    let ground = Vec3::new(0.091, 0.128, 0.16);
    for ((out, row), below) in light.iter_mut().zip(sum).zip(ground.to_array()) {
        let sh = row / samples + Vec4::new(0.5, 0., 0., -0.5) * below;
        *out = out.lerp(sh, 0.73);
    }
    light[3] = Vec4::new(axis.x, axis.y, p.altitude, slope);
    light.map(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_place_or_incident_light_replaces_the_backdrop() {
        use bytemuck::Zeroable;
        let mut settings = Place::Varvet.lighting();
        let mut lighting = super::super::Uniforms::zeroed();
        lighting.set_sun(settings);
        lighting.tune(settings);
        let baseline = key(settings.place, &lighting);
        settings.exposure *= 1.3;
        settings.fog = 0.82;
        lighting.tune(settings);
        lighting.probes = Place::Skaret.probes();
        assert_eq!(baseline, key(settings.place, &lighting));
        assert_ne!(baseline, key(Place::Skaret, &lighting));
        settings.azimuth += 8.;
        lighting.set_sun(settings);
        assert_ne!(baseline, key(settings.place, &lighting));
        settings.azimuth -= 8.;
        settings.temperature += 200.;
        lighting.set_sun(settings);
        lighting.tune(settings);
        assert_ne!(baseline, key(settings.place, &lighting));
    }

    #[test]
    fn horizon_and_zenith_are_anchored_as_the_solar_elevation_changes() {
        for place in Place::ALL {
            let Some(photo) = panorama(place) else {
                continue;
            };
            assert!((0.05..0.25).contains(&photo.altitude));
            let source = photo.sample(WIDTH / 2, photo.altitude);
            assert!(source.max_element() > 3.);
            for elevation in [2., 7., 16., 25., 45., 67., 84., 89.9] {
                let mut settings = place.lighting();
                settings.elevation = elevation;
                let sun = settings.sun();
                let [_, _, _, [_, _, z, slope]] = field(place, sun);
                let at = |v| chart(v, 1., sun.z, z, slope);
                assert!(at(0.).abs() < 1e-5 && (at(1.) - 1.).abs() < 1e-5);
                assert!((at(sun.z) - z).abs() < 1e-6);
                let mut previous = 0.;
                for i in 1..=256u16 {
                    let mapped = at(f32::from(i) / 256.);
                    assert!(mapped >= previous && mapped <= 1.00001);
                    previous = mapped;
                }
            }
        }
    }

    #[test]
    fn irradiance_turns_with_the_sky_and_blueprint_keeps_its_gradient() {
        for place in Place::ALL {
            let sun = place.lighting().sun();
            let [r, g, b, _] = field(place, sun);
            let [a, c, d, _] = field(place, Vec3::new(-sun.x, -sun.y, sun.z));
            for (first, opposite) in [r, g, b].into_iter().zip([a, c, d]) {
                let [base, x, y, z] = first;
                assert!((0.3..1.4).contains(&(base + z)));
                assert!((base - z) > 0.);
                assert!(Vec4::from_array(opposite).abs_diff_eq(Vec4::new(base, -x, -y, z), 1e-5));
                if place == Place::Blueprint {
                    assert_eq!([x, y], [0., 0.]);
                } else {
                    assert!(x.hypot(y) > 0.001);
                }
            }
        }
    }
}
