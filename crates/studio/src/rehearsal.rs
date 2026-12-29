//! Inspect freshly compiled shaders without taking over a live editor.
use crate::{Error, World, preview::Preview};
use frottle_workers::studio::Client;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Live,
    Test,
    Reload,
}

#[derive(Default)]
pub(super) struct Trial {
    reference: Option<Vec<u8>>,
}

impl Trial {
    pub(super) fn compare(
        &mut self,
        pixels: Vec<u8>,
        width: u32,
        viewport: u32,
    ) -> Result<(), Error> {
        if viewport == 0 || viewport > width {
            return Err("Missing Studio viewport".into());
        }
        let stride = width as usize * 4;
        let scene = viewport as usize * 4;
        let Some(reference) = &self.reference else {
            if !pixels.chunks_exact(stride).any(|line| {
                let mut row = line.split_at(scene).0.as_chunks::<4>().0.iter();
                let first = row.next();
                row.any(|pixel| Some(pixel) != first)
            }) {
                return Err("Empty Studio preview".into());
            }
            self.reference = Some(pixels);
            return Ok(());
        };
        // The panel reports the rejected shader. Compare the actual scene.
        if pixels.len() != reference.len()
            || !pixels
                .chunks_exact(stride)
                .zip(reference.chunks_exact(stride))
                .all(|(a, b)| a.split_at(scene).0 == b.split_at(scene).0)
        {
            return Err("Studio preview changed during shader recovery".into());
        }
        Ok(())
    }
}

pub(super) fn check(client: &Client, mode: Mode) -> Result<(), String> {
    let check = |command: &str, field: &str| {
        let state = client.send(command)?;
        if !state.contains(field) {
            return Err(format!("Unexpected response for {command}: {state}"));
        }
        Ok(())
    };
    check("drone whoop; orbit -45 34; zoom 1.12", r#""model":"whoop""#)?;
    check(
        "workspace material; material steel; set wear 0.6",
        r#""subject":"swatch""#,
    )?;
    check(
        "world blueprint; place Gate 5 4 3 0.8 9 6 -23; focus; debug collision",
        r#""kind":"Gate""#,
    )?;
    let setup = client.send("export")?;
    if client.send("clear; world missing").is_ok() || client.send("export")? != setup {
        return Err("A rejected edit changed the scene".into());
    }
    check(
        "workspace lighting; probes on; probe 3 6 8 4 1.4",
        r#""probe":3"#,
    )?;
    check("capture", "Matched")?;
    if client.malformed_shader().is_ok() {
        return Err("Accepted a malformed shader".into());
    }
    check("get", r#""shader_error":true"#)?;
    check("capture", "Matched")?;
    check("shaders", r#""shader_error":false"#)?;
    check("capture", "Matched")?;
    if mode == Mode::Reload {
        check("reload", r#""model":"whoop""#)?;
        check("scenery", r#""kind":"Gate""#)?;
    }
    for place in tiny_throttle::world::Place::ALL {
        let slug = place.slug();
        check(
            &format!("world {slug}; launch 1; tour 3.5"),
            &format!(r#""world":"{slug}""#),
        )?;
        let stove = place == tiny_throttle::world::Place::Skaret
            && std::env::var("TT_SMOKE").as_deref() == Ok("1");
        check("get", &format!(r#""smoke":{stove}"#))?;
    }
    check(&setup, r#""kind":"Gate""#)?;
    for (name, field) in [("TT_DISTANCE", "distance"), ("TT_OCCLUSION", "occlusion")] {
        let enabled = std::env::var(name).as_deref() != Ok("0");
        check("get", &format!(r#""{field}":{enabled}"#))?;
    }
    if std::env::var("TT_HDR").as_deref() == Ok("16") {
        check("get", r#""hdr":"rgba16f""#)?;
    }
    check("get", r#""cache":false"#)?;
    Ok(())
}

pub(super) fn render(args: &str) -> Result<(), Error> {
    let mut stats = crate::inspector::Inspector::from_env()?;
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
    stats.sync(&mut world, &device, &queue, false, &mut preview);
    let image = tiny_throttle::readback::target(&device, format, [width, height]);
    let mut encoder = device.create_command_encoder(&Default::default());
    let panel_width = if inspector {
        crate::panel::WIDTH * 1.5
    } else {
        0.
    };
    let viewport = [width as f32 - panel_width, height as f32];
    let view = preview.prepare_view(&world, viewport);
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
                notice: None,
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
    let image = tiny_throttle::readback::target(&device, format, [320, 192]);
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
