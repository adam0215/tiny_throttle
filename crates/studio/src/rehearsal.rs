//! Inspect freshly compiled shaders without taking over a live editor.
use crate::{Error, World, preview::Preview};

pub(super) fn render(args: &str) -> Result<(), Error> {
    let mut preview = Preview::default();
    match args.split_whitespace().collect::<Vec<_>>().as_slice() {
        ["render"] => {}
        ["render", yaw, angle, zoom] => {
            preview.command(&format!("orbit {yaw} {angle}"))?;
            preview.command(&format!("zoom {zoom}"))?;
        }
        _ => return Err("Usage: cargo studio render [YAW ELEVATION ZOOM]".into()),
    }
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let format = wgpu::TextureFormat::Bgra8UnormSrgb;
    let (width, height) = (1920, 1440);
    let world = World::new(&device, &queue, format, width, height);
    let image = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Studio proof"),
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
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let viewport = [width as f32, height as f32];
    let view = preview.camera.view(viewport, false);
    world.preview(
        &queue,
        &mut encoder,
        &image.create_view(&Default::default()),
        &view,
        preview.phase,
        viewport,
    );
    queue.submit([encoder.finish()]);
    let pixels = tiny_throttle::readback::rgba(&instance, &device, &queue, &image)?;
    let path = "target/model.png";
    frottle_workers::write_capture(path, width, height, &pixels)?;
    println!("{path}");
    Ok(())
}
