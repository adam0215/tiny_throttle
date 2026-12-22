//! Tileable material layers. Each lookup returns XY slope, micro-roughness and coverage.
//! Generate once on an asset thread, with per-layer, per-mip filtering before upload.
use frottle_workers::bake::Cache;
use wgpu::{
    TextureDimension, TextureFormat,
    util::{DeviceExt, TextureDataOrder},
};

// github.com/h3r2tic/tony-mc-mapface @ 0f249d366c9e960aa9828818786a6d5900fd85d9
const TONY: &[u8; 148 + 48 * 48 * 48 * 4] = include_bytes!("color/tony.dds");
const TONY_FORMAT: TextureFormat = TextureFormat::Rgb9e5Ufloat;

const RES: u32 = 256;
const LEVELS: u32 = 9;
const LAYERS: u32 = 5;
const BYTES: usize = 349_524 * LAYERS as usize;

pub(super) fn detail() -> (Vec<u8>, bool) {
    const SLOT: u32 = 500;
    const VERSION: u64 = 3;
    let cache = Cache::local();
    if let Some(data) = cache.as_ref().and_then(|c| c.read(SLOT, VERSION, BYTES)) {
        return (data, true);
    }
    let mut data = Vec::with_capacity(BYTES);
    for layer in 0..LAYERS {
        let mut size = RES;
        for _ in 0..LEVELS {
            let footprint = RES / size;
            for y in 0..size {
                for x in 0..size {
                    let mut sum = [0_u32; 4];
                    for j in 0..footprint {
                        for i in 0..footprint {
                            let p = texel(layer, x * footprint + i, y * footprint + j);
                            for (a, b) in sum.iter_mut().zip(p) {
                                *a += u32::from(b);
                            }
                        }
                    }
                    let area = footprint * footprint;
                    data.extend(sum.map(|a| u8::try_from((a + area / 2) / area).unwrap_or(255)));
                }
            }
            size /= 2;
        }
    }
    if let Some(cache) = cache {
        let _ = cache.write(SLOT, VERSION, &data);
    }
    (data, false)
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
fn texel(layer: u32, x: u32, y: u32) -> [u8; 4] {
    let a = noise(x, y);
    let b = noise(x + 11, y + 17);
    let c = noise(x / 4, y / 4);
    let (u, v) = (x as f32 / 256., y as f32 / 256.);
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
        4 => {
            let d = glam::Vec2::new(u - 0.5, v - 0.5);
            let r = d.length();
            let groove = (1. - (r - 0.105).abs() * 72.).max(0.);
            let slot = (1. - (v - 0.045).abs() * 60.).max(0.);
            let bevel = d.normalize_or_zero() * groove * 0.49;
            channels = [
                bevel.x,
                bevel.y + slot * 0.3,
                0.47 + groove * 0.35,
                1. - 0.79 * groove - 0.52 * slot,
            ];
        }
        _ => {}
    }
    let [nx, ny, r, l] = channels;
    [nx + 0.5, ny + 0.5, r, l].map(|v| (v.clamp(0., 1.) * 255.).round() as u8)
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
