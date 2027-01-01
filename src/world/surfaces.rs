//! Tileable material layers. Each lookup returns XY slope, micro-roughness and coverage.
//! Generate once on an asset thread, with per-layer, per-mip filtering before upload.
use frottle_workers::bake::Cache;
use glam::{UVec4, Vec2, Vec3, vec2, vec3};
use wgpu::{
    TextureDimension, TextureFormat,
    util::{DeviceExt, TextureDataOrder},
};

mod bark;
mod enamel;
mod foliage;
mod runoff;

// github.com/h3r2tic/tony-mc-mapface @ 0f249d366c9e960aa9828818786a6d5900fd85d9
const TONY: &[u8; 148 + 48 * 48 * 48 * 4] = include_bytes!("color/tony.dds");
const TONY_FORMAT: TextureFormat = TextureFormat::Rgb9e5Ufloat;

const RES: u32 = 256;
const LEVELS: u32 = 9;
const LATTICE: u32 = 14;
const PLATES: u32 = LATTICE + 1;
const LAYERS: u32 = PLATES + 1;
const BARK: u32 = 11;
const WAVES: u32 = 8;
const BYTES: usize = ((RES * RES * 4 - 1) / 3 * 4 * LAYERS) as usize;

pub(super) fn detail() -> (Vec<u8>, bool) {
    const SLOT: u32 = 500;
    const VERSION: u64 = 14;
    let cache = Cache::local();
    if let Some(data) = cache.as_ref().and_then(|c| c.read(SLOT, VERSION, BYTES)) {
        return (data, true);
    }
    let data = bake();
    if let Some(cache) = cache {
        let _ = cache.write(SLOT, VERSION, &data);
    }
    (data, false)
}

// Evaluate each material texel once. Keep integer sums between levels so even
// the 1x1 tail matches a single box filter of the original UNORM8 layer.
fn bake() -> Vec<u8> {
    let mut data = Vec::with_capacity(BYTES);
    let mut pixels = Vec::with_capacity((RES * RES) as usize);
    let mut reduced = Vec::with_capacity((RES * RES / 4) as usize);
    for layer in 0..LAYERS {
        if layer == WAVES {
            data.extend(super::water::waves());
            continue;
        }
        pixels.clear();
        let mut push = |p: [u8; 4]| {
            data.extend(p);
            pixels.push(UVec4::from_array(p.map(u32::from)));
        };
        if (5..LATTICE).contains(&layer) && layer != BARK {
            for p in foliage::mask(layer) {
                push(p);
            }
        } else {
            for y in 0..RES {
                for x in 0..RES {
                    push(texel(layer, x, y));
                }
            }
        }
        for level in 1..LEVELS {
            let size = (RES >> (level - 1)) as usize;
            let shift = level * 2;
            let half = 1 << (shift - 1);
            reduced.clear();
            for rows in pixels.chunks_exact(2 * size) {
                let (top, bottom) = rows.split_at(size);
                for ([a, b], [c, d]) in top.as_chunks::<2>().0.iter().zip(bottom.as_chunks::<2>().0)
                {
                    let sum = *a + *b + *c + *d;
                    reduced.push(sum);
                    data.extend(
                        sum.to_array()
                            .map(|n| u8::try_from((n + half) >> shift).unwrap_or(255)),
                    );
                }
            }
            std::mem::swap(&mut pixels, &mut reduced);
        }
    }
    data
}

fn noise(x: u32, y: u32) -> f32 {
    let mut n = (x % RES).wrapping_mul(0x1f1f1f1f) ^ (y % RES).wrapping_mul(0x753a17bd);
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
    f32::from(n.to_be_bytes()[0]) / 255. - 0.5
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "saturated UNORM8 material channels"
)]
pub(super) fn unorm(value: f32) -> u8 {
    (value.clamp(0., 1.) * 255.).round() as u8
}

// Match blueprint.wgsl::hash over the central 256 cells. Wrapping at
// +/-128 keeps negative world coordinates contiguous through the origin.
fn lattice(x: u32, y: u32) -> u8 {
    let signed = |v| (v as f32 + 128.).rem_euclid(256.) - 128.;
    let fract = |v: f32| v - v.floor();
    let mut a = vec3(signed(x), signed(y), signed(x)) * vec3(0.1031, 0.103, 0.0973);
    a -= a.floor();
    a += a.dot(vec3(a.y, a.z, a.x) + 33.33);
    unorm(fract((a.x + a.y) * a.z))
}

fn texel(layer: u32, x: u32, y: u32) -> [u8; 4] {
    let a = noise(x, y);
    let b = noise(x + 11, y + 17);
    let c = noise(x / 4, y / 4);
    let grain = noise(x / 64, y);
    let mut channels = [a, b, 0.5 + a * 0.55 + c * 0.22, 0.5 + b * 0.4];
    match layer {
        // Brushed stock, concrete aggregate, resin roller and a trim strip.
        1 => channels = [0.1 * a, grain, 0.5 + 0.58 * grain, 0.5 + grain * 0.32],
        2 => {
            channels = [
                0.68 * a + c * 0.29,
                b,
                0.52 + 0.5 * c,
                0.5 + c * 0.55 + b * 0.35,
            ]
        }
        3 => {
            let scrape = if y % 107 == 13 && (17..163).contains(&x) {
                0.4
            } else {
                0.
            };
            channels = [
                a * 0.48,
                b * 0.48 + scrape,
                0.5 + 0.4 * a + 0.16 * c + scrape,
                0.5 + 0.2 * b + scrape,
            ];
        }
        4 => channels = trim(x, y),
        BARK => return bark::texel(x, y),
        PLATES => return enamel::plate(x, y),
        LATTICE => {
            let [cloud, streak, crack] = runoff::weather(x, y);
            return [lattice(x, y), cloud, streak, crack];
        }
        _ => {}
    }
    let [nx, ny, r, l] = channels;
    [nx + 0.5, ny + 0.5, r, l].map(unorm)
}

// Layer 4: repeat along U, four 256×64 strips along V. Leave a neutral
// four-pixel gutter on each side so early mip levels cannot bleed.
fn trim(x: u32, y: u32) -> [f32; 4] {
    let p = vec2(x as f32 + 0.5, (y % 64) as f32 - 31.5);
    let material = |p: Vec2| {
        let neutral = vec3(0., 0.5, 1.);
        let fade = ((27. - p.y.abs()) * 0.5).clamp(0., 1.);
        neutral.lerp(profile(y / 64, p), fade)
    };
    // Sample the same height field on each side of the texel. Keep signed
    // gradients: shallow stamped recesses and raised rails catch opposite light.
    let slope = |axis| (material(p - axis).x - material(p + axis).x) * 0.5;
    let m = material(p);
    [slope(Vec2::X), slope(Vec2::Y), m.y, m.z]
}

/// Returns height in texels, roughness and albedo multiplier.
fn profile(strip: u32, p: Vec2) -> Vec3 {
    let repeat = |width: f32| p.x.rem_euclid(width) - width * 0.5;
    let line = |d: f32, radius: f32| (radius + 0.5 - d.abs()).clamp(0., 1.);
    let y = p.y.abs();
    match strip {
        0 => {
            // Folded sheet with a countersink, polished head and hex drive.
            let d = vec2(repeat(128.), p.y).abs();
            let r = d.length();
            let socket = d.x.max(d.dot(vec2(0.5, 0.866)));
            let head = line(r, 7.);
            let cut = line(r - 8., 1.15) + line(socket, 2.85);
            let lip = line(y - 21., 1.2);
            let groove = line(y - 17.5, 0.95);
            vec3(
                0.48 * head + 0.85 * lip - 0.78 * cut - 0.56 * groove,
                0.5 - 0.16 * head + 0.28 * cut + 0.15 * groove,
                1. - 0.74 * cut - 0.37 * groove - 0.08 * head,
            )
        }
        1 => {
            // Stamped louvers. The upper and lower lips have different depths.
            let x = repeat(32.) + p.y * 0.16;
            let d = vec2(x, (y - 12.).max(0.)).length();
            let opening = line(d, 4.);
            let rim = line(d - 6., 1.85);
            let lift = ((x + 8.) / 16.).clamp(0., 1.);
            vec3(
                rim * lift - 0.91 * opening,
                0.5 + 0.26 * opening - 0.17 * rim,
                1. - 0.82 * opening - rim * (0.25 - 0.2 * lift),
            )
        }
        2 => {
            // Interlocking aluminium covers. A rounded slot surrounds a latch.
            let x = repeat(256.).abs();
            let seam = line(x - 116., 1.);
            let recess = line(y - 24., 1.);
            let d = vec2(((x - 90.).abs() - 6.).max(0.), y).length();
            let slot = line(d, 4.);
            let bevel = line(d - 5., 1.);
            let bar = line(x - 90., 1.5) * line(y, 3.);
            vec3(
                0.62 * bevel + bar - 0.96 * slot - 0.75 * seam - 0.5 * recess,
                0.5 + 0.19 * (slot + seam) - 0.11 * bevel - 0.16 * bar,
                1. - 0.49 * seam - 0.37 * recess - 0.78 * slot + 0.55 * bar,
            )
        }
        _ => {
            // A recessed rubber gasket, flanked by overlapping weld beads.
            let gasket = line(y, 5.);
            let rail = line(y - 12., 3.5);
            let d = vec2(repeat(8.) * 0.65, y - 18.).length();
            let bead = (1. - d / 4.).max(0.);
            vec3(
                0.55 * rail + 1.33 * bead - 0.72 * gasket,
                0.5 + 0.25 * gasket - 0.18 * rail + 0.1 * bead,
                1. - 0.74 * gasket - 0.12 * rail - 0.21 * bead,
            )
        }
    }
}

pub(super) fn maps(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    data: &[u8],
) -> [wgpu::TextureView; 2] {
    let upload = |label, size, format, dim, mips, bytes: &[u8]| {
        device
            .create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor {
                    label: Some(label),
                    size,
                    mip_level_count: mips,
                    sample_count: 1,
                    dimension: dim,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                },
                TextureDataOrder::LayerMajor,
                bytes,
            )
            .create_view(&Default::default())
    };
    [
        upload(
            "Material microstructure",
            super::extent([RES, RES, LAYERS]),
            TextureFormat::Rgba8Unorm,
            TextureDimension::D2,
            LEVELS,
            data,
        ),
        upload(
            "Tony McMapface",
            super::extent([48, 48, 48]),
            TONY_FORMAT,
            TextureDimension::D3,
            1,
            TONY.split_at(148).1,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::{LEVELS, RES};

    #[test]
    fn trim_strips_have_clean_gutters_and_independent_surface_response() {
        let neutral = [128, 128, 128, 255];
        for strip in 0..4 {
            let y = strip * 64;
            for row in [0, 3, 60, 63] {
                assert!((0..RES).all(|x| super::texel(4, x, y + row) == neutral));
            }
            let mut min = [255; 4];
            let mut max = [0; 4];
            for row in y..y + 64 {
                for x in 0..RES {
                    for ((a, b), c) in min.iter_mut().zip(&mut max).zip(super::texel(4, x, row)) {
                        *a = c.min(*a);
                        *b = c.max(*b);
                    }
                }
            }
            assert!(
                max.into_iter().zip(min).all(|(a, b)| a - b > 24),
                "strip {strip}"
            );
        }
    }

    #[test]
    fn mip_chain_matches_a_single_box_filter_of_the_base_layer() {
        let start = std::time::Instant::now();
        let bytes = super::bake();
        eprintln!(
            "Cold microstructure bake {:?}, {} bytes",
            start.elapsed(),
            bytes.len()
        );
        assert_eq!(bytes.len(), super::BYTES);
        let mut pixels = bytes.as_chunks::<4>().0;
        for layer in 0..super::LAYERS {
            if layer == super::WAVES {
                let (waves, rest) = pixels.split_at(super::BYTES / (super::LAYERS as usize * 4));
                assert_eq!(
                    bytemuck::cast_slice::<_, u8>(waves),
                    crate::world::water::waves()
                );
                pixels = rest;
                continue;
            }
            let (base, rest) = pixels.split_at((RES * RES) as usize);
            pixels = rest;
            for lod in 1..LEVELS {
                let width = (RES >> lod) as usize;
                let side = 1 << lod;
                let (mip, rest) = pixels.split_at(width * width);
                pixels = rest;
                // Include one interior footprint and one on the repeat seam.
                for i in [width / 2, width - 1] {
                    let mut sum = [0_u32; 4];
                    for row in base
                        .as_chunks::<{ RES as usize }>()
                        .0
                        .iter()
                        .skip(i * side)
                        .take(side)
                    {
                        for sample in row.iter().skip(i * side).take(side) {
                            for (a, &b) in sum.iter_mut().zip(sample) {
                                *a += u32::from(b);
                            }
                        }
                    }
                    let count = 1 << (2 * lod);
                    let expected = sum.map(|n| (n + count / 2) / count);
                    assert_eq!(
                        mip.get(i * width + i).map(|p| p.map(u32::from)),
                        Some(expected)
                    );
                }
            }
        }
        assert!(pixels.is_empty());
    }

    #[test]
    fn lut_matches_dx10_shared_exponent_header() {
        let header = super::TONY;
        assert_eq!(header.get(84..88), Some(b"DX10".as_slice()));
        // DXGI_FORMAT_R9G9B9E5_SHAREDEXP
        assert_eq!(header.get(128..132), Some(67u32.to_le_bytes().as_slice()));
        assert_eq!(super::TONY_FORMAT, super::TextureFormat::Rgb9e5Ufloat);
    }

    /// The offline ASTC experiment consumes exactly the bytes passed to Metal.
    #[test]
    #[ignore = "scripts/check-astc supplies the external encoder"]
    fn export_astc_input() -> std::io::Result<()> {
        let output = super::Cache::at("target/astc-test".into());
        let (data, _) = super::detail();
        assert_eq!(data.len(), super::BYTES);
        output.write(0, 1, &data)
    }

    #[test]
    fn layer_major_mips_fit_cache_slot() {
        assert_eq!(
            ((0..super::LEVELS)
                .map(|lod| (super::RES >> lod).pow(2))
                .sum::<u32>()
                * 4
                * super::LAYERS) as usize,
            super::BYTES
        );
    }
}
