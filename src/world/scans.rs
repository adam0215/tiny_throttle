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
    let combined;
    let (layers, bytes) = if kitchen {
        combined = [coast, interior].concat();
        (LAYERS + 6, combined.as_slice())
    } else {
        (LAYERS, coast)
    };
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
            bytes,
        )
        .create_view(&Default::default())
}
