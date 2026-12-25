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
            viewport,
            panel_width,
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

#[test]
#[ignore = "Uses a Metal device to reload the live WGSL pipeline"]
fn failed_shader_edit_preserves_pixels_and_accepts_repair() -> Result<(), Error> {
    use tiny_throttle::world::{SHADERS, optional_features};
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: optional_features(&adapter),
        ..Default::default()
    }))?;
    let format = wgpu::TextureFormat::Bgra8UnormSrgb;
    let mut world = World::new(&device, &queue, format, 320, 192);
    let mut p = Preview::default();
    p.command("world skaret; shot quay; place Gate -56 6 4.8; probe 3 6 8 4 1.4")?;
    let mut inspector = crate::inspector::Inspector::default();
    inspector.sync(&mut world, &device, &queue, false, &mut p);
    let count = world.course().parts.len();
    let image = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Shader reload regression"),
        size: wgpu::Extent3d {
            width: 320,
            height: 192,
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
    let view = p.view([320., 192.]);
    let pixels = |world: &World| {
        let mut encoder = device.create_command_encoder(&Default::default());
        let viewport = [320., 192.];
        world.preview(
            &queue,
            &mut encoder,
            &image.create_view(&Default::default()),
            &view,
            0.,
            viewport,
        );
        queue.submit([encoder.finish()]);
        tiny_throttle::readback::rgba(&instance, &device, &queue, &image)
    };
    let before = pixels(&world)?;
    assert!(world.stage_scenery(&[]).is_err());
    assert!(pixels(&world)? == before);
    world.stage_scenery(&World::export_scenery())?;
    p.bake = Some(crate::preview::Bake::Quick);
    inspector.sync(&mut world, &device, &queue, false, &mut p);
    assert!(pixels(&world)? == before);
    let source =
        frottle_workers::studio::shader_source(std::path::Path::new("../../src/world"), SHADERS)?;
    let broken = format!("{source}\n@fragment fn incomplete(");
    assert!(world.reload_shader(&device, &queue, &broken).is_err());
    assert!(pixels(&world)? == before);
    world.reload_shader(&device, &queue, &source)?;
    assert_eq!(world.place(), tiny_throttle::world::Place::Skaret);
    assert_eq!(world.course().parts.len(), count);
    assert!(pixels(&world)? == before);
    Ok(())
}

#[test]
#[ignore = "Uses a Metal device to upload all environments"]
fn world_switch_replaces_colliders_and_keeps_all_tours_clear() -> Result<(), Error> {
    use tiny_throttle::world::{Place, optional_features};
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: optional_features(&adapter),
        ..Default::default()
    }))?;
    let mut world = World::new(
        &device,
        &queue,
        wgpu::TextureFormat::Bgra8UnormSrgb,
        320,
        192,
    );
    let mut preview = Preview::default();
    let mut inspector = crate::inspector::Inspector::default();
    for place in Place::ALL {
        preview.command(&format!("world {}", place.slug()))?;
        inspector.sync(&mut world, &device, &queue, false, &mut preview);
        assert_eq!(world.place(), place);
        assert_eq!(preview.probes, place.probes());
        let course = world.course();
        assert_eq!(
            inspector.readout.objects,
            course.boxes.len() + course.parts.len()
        );
        for i in 0..place.starts().len() {
            preview.go_to_start(i)?;
            let mut last = preview.view([320., 192.]).eye;
            for step in 1..=144_u16 {
                preview.seek(f32::from(step) / 12.);
                let now = preview.view([320., 192.]).eye;
                assert_eq!(
                    course.clearance(last.into(), now.into(), 0.09),
                    1.,
                    "{place:?} launch {i} ran into geometry from {last:?} to {now:?}"
                );
                last = now;
            }
        }
    }
    Ok(())
}
