//! Explicit captures only. Metal rows must be aligned even for arbitrary window widths.
pub fn target(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    [width, height]: [u32; 2],
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Rehearsal"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

pub fn rgba(
    instance: &wgpu::Instance,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &wgpu::Texture,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let width = target.width() * 4;
    let stride = width.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Capture"),
        size: u64::from(stride * target.height()),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: None,
            },
        },
        target.size(),
    );
    queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.try_send(res);
        });
    instance.poll_all(true);
    rx.try_recv()??;
    let bytes = readback.slice(..).get_mapped_range()?;
    let mut rgba = Vec::with_capacity((width * target.height()) as usize);
    for row in bytes.chunks_exact(stride as usize) {
        rgba.extend_from_slice(row.get(..width as usize).ok_or("short image row")?);
    }
    if target.format() == wgpu::TextureFormat::Bgra8UnormSrgb {
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
    }
    Ok(rgba)
}

/// Keep failures in the opt-in Metal comparisons recoverable in release builds.
pub fn verify(
    condition: bool,
    message: impl Into<Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    if !condition {
        return Err(message.into());
    }
    Ok(())
}

#[cfg(feature = "native")]
pub fn check_image(
    path: &str,
    width: u32,
    height: u32,
    data: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("TT_CHECK_IMAGES").as_deref() != Ok("0") {
        frottle_workers::write_capture(path, width, height, data)?;
    }
    Ok(())
}

pub fn gpu_test() -> Result<(), Box<dyn std::error::Error>> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let format = wgpu::TextureFormat::Bgra8UnormSrgb;
    let mut world = crate::world::World::new(&device, &queue, format, 320, 240);
    check_resize(&mut world, &instance, &device, &queue, format)
}

pub(crate) fn check_resize(
    world: &mut crate::world::World,
    instance: &wgpu::Instance,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::world::View;
    use glam::{Mat4, Vec3, camera::rh::view};
    for [width, height] in [[320, 240], [640, 360]] {
        world.resize(device, width, height);
        let output = target(device, format, [width, height]);
        let target = output.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        let eye = Vec3::new(-1.5, 0., 1.4);
        let camera = View {
            showcase: false,
            fpv: false,
            vp: View::projection(1.2, width as f32 / height as f32)
                * view::look_to_mat4(eye, Vec3::X, Vec3::Z),
            eye,
            body: Mat4::from_translation(Vec3::Z),
            time: 1.,
            rpm: [8500.; 4],
            drone: Default::default(),
            airflow: [0.; 3],
            wind: [0.; 2],
            phase: None,
            splash: None,
        };
        world.draw(queue, &mut encoder, &target, &camera);
        queue.submit([encoder.finish()]);
        let pixels = rgba(instance, device, queue, &output)?;
        verify(
            pixels.len() == (4 * width * height) as usize,
            "Unexpected readback dimensions",
        )?;
        let (low, high) = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .fold((u8::MAX, 0), |(min, max), &[_, g, _, _]| {
                (min.min(g), max.max(g))
            });
        verify(
            high.saturating_sub(low) > 32,
            "Blank offscreen image after resize",
        )?;
        eprintln!("MSAA {width} × {height} · green {low}–{high}");
    }
    Ok(())
}
