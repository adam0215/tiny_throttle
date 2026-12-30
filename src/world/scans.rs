//! Two layers per finish. All mips and normal variance are baked offline.
use super::resources;
use wgpu::{
    util::{DeviceExt, TextureDataOrder},
    *,
};

const LAYERS: u32 = 24;

pub(super) fn upload(device: &Device, queue: &Queue, kitchen: bool) -> TextureView {
    let (size, format, coast, interior): (u32, _, &[u8], &[u8]) = if device
        .features()
        .contains(Features::TEXTURE_COMPRESSION_ASTC)
    {
        (
            1024,
            TextureFormat::Astc {
                block: AstcBlock::B8x8,
                channel: AstcChannel::Unorm,
            },
            resources::coast(),
            resources::interior(),
        )
    } else {
        (
            64,
            TextureFormat::Rgba8Unorm,
            resources::coast_rgba(),
            resources::interior_rgba(),
        )
    };
    // Keep base indices stable across Studio scene changes. Outdoor flights
    // never transfer the three additional material pairs.
    // Two ASTC atlas layers on Apple Silicon. On uncompressed adapters
    // use 2x2 groups of half-size tiles, still below 256 array layers.
    let (extra, distance): (u32, &[u8]) = if size == 1024 {
        (2, resources::distance())
    } else {
        (128, resources::distance_rgba())
    };
    let layers = LAYERS + if kitchen { 6 } else { 0 } + extra;
    let bytes = [coast, if kitchen { interior } else { &[] }, distance].concat();
    device
        .create_texture_with_data(
            queue,
            &TextureDescriptor {
                label: Some("Surface scans"),
                size: super::extent([size, size, layers]),
                dimension: TextureDimension::D2,
                format,
                mip_level_count: size.ilog2() + 1,
                sample_count: 1,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            TextureDataOrder::LayerMajor,
            &bytes,
        )
        .create_view(&Default::default())
}
