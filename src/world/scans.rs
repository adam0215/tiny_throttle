//! Two layers per finish. All mips and normal variance are baked offline.
use wgpu::{
    util::{DeviceExt, TextureDataOrder},
    *,
};

const LAYERS: u32 = 24;
const BLOCKS: &[u8; 8_389_632] = include_bytes!("scans/coast.blocks");
const FALLBACK: &[u8; 524_256] = include_bytes!("scans/coast.rgba");
const INTERIOR_BLOCKS: &[u8; 2_097_408] = include_bytes!("scans/interior.blocks");
const INTERIOR_FALLBACK: &[u8; 131_064] = include_bytes!("scans/interior.rgba");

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
            BLOCKS,
            INTERIOR_BLOCKS,
        )
    } else {
        (64, TextureFormat::Rgba8Unorm, FALLBACK, INTERIOR_FALLBACK)
    };
    // Keep base indices stable across Studio scene changes. Outdoor flights
    // never transfer the three additional material pairs.
    // Two ASTC atlas layers on Apple Silicon. On uncompressed adapters
    // use 2x2 groups of half-size tiles, still below 256 array layers.
    let (extra, distance): (u32, &[u8]) = if size == 1024 {
        let pages: &[u8; 699_136] = include_bytes!("scans/distance.blocks");
        (2, pages)
    } else {
        let pages: &[u8; 2_796_032] = include_bytes!("scans/distance.rgba");
        (128, pages)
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
