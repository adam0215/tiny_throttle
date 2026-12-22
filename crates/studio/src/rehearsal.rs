//! Inspect freshly compiled shaders without taking over a live editor.
use crate::{Error, World, preview::Preview};

pub(super) fn render(args: &str) -> Result<(), Error> {
    let mut preview = Preview::default();
    let (kind, script) = args.split_once(' ').unwrap_or((args, ""));
    let inspector = kind == "proof";
    match script.split_whitespace().collect::<Vec<_>>().as_slice() {
        [] => {}
        ["load"] => preview.command(&frottle_workers::studio::saved_scene()?)?,
        [yaw, angle, zoom] if yaw.parse::<f32>().is_ok() => {
            preview.command(&format!("orbit {yaw} {angle}; zoom {zoom}"))?;
        }
        _ => preview.command(script)?,
    }
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: tiny_throttle::world::optional_features(&adapter),
        ..Default::default()
    }))?;
    let format = wgpu::TextureFormat::Bgra8UnormSrgb;
    let (width, height) = if inspector {
        (1770, 1080)
    } else {
        (1920, 1440)
    };
    let mut world = World::new(&device, &queue, format, width, height);
    let mut stats = crate::inspector::Inspector::default();
    stats.sync(&mut world, &device, &queue, false, &mut preview);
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
    let panel_width = if inspector {
        crate::panel::WIDTH * 1.5
    } else {
        0.
    };
    let viewport = [width as f32 - panel_width, height as f32];
    let view = preview.view(viewport);
    world.preview(
        &queue,
        &mut encoder,
        &image.create_view(&Default::default()),
        &view,
        preview.phase,
        viewport,
    );
    if inspector {
        let mut layer = crate::Layer::new(&device, format);
        layer.update(
            &queue,
            crate::panel::Panel {
                preview,
                hover: None,
                readout: stats.readout,
            },
        )?;
        layer.draw(
            &mut encoder,
            &image.create_view(&Default::default()),
            panel_width,
        );
    }
    queue.submit([encoder.finish()]);
    let pixels = tiny_throttle::readback::rgba(&instance, &device, &queue, &image)?;
    let path = if inspector {
        "target/studio-proof.png"
    } else {
        "target/model.png"
    };
    frottle_workers::write_capture(path, width, height, &pixels)?;
    println!("{path}");
    if inspector {
        println!("{}", stats.report(&preview, 0));
    }
    Ok(())
}
