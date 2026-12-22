//! Two layers per finish. All mips and normal variance are baked offline.
use wgpu::{
    util::{DeviceExt, TextureDataOrder},
    *,
};

const LAYERS: u32 = 24;
const BLOCKS: &[u8; 8_389_632] = include_bytes!("scans/coast.blocks");
const FALLBACK: &[u8; 524_256] = include_bytes!("scans/coast.rgba");

pub(super) fn upload(device: &Device, queue: &Queue) -> TextureView {
    let (size, format, bytes): (u32, _, &[u8]) = if device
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
        )
    } else {
        (64, TextureFormat::Rgba8Unorm, FALLBACK)
    };
    device
        .create_texture_with_data(
            queue,
            &TextureDescriptor {
                label: Some("Surface scans"),
                size: super::extent([size, size, LAYERS]),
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
