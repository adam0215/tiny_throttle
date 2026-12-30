mod guides;
mod input;
mod inspector;
mod layer;
mod panel;
mod preview;
mod rehearsal;

use frottle_workers::studio::{self, Action, SceneJob};
use input::Input;
use layer::Layer;
use preview::HELP;
use rehearsal::Mode;
use std::time::Instant;
use tiny_throttle::world::World;

type Error = Box<dyn std::error::Error>;

fn main() -> Result<(), Error> {
    let command = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
    match command.as_str() {
        "" => run(Mode::Live)?,
        "--panels" => panel::capture_all("target")?,
        "--window-test" => run(Mode::Test)?,
        "--window-test reload" => run(Mode::Reload)?,
        "render" | "proof" => rehearsal::render(&command)?,
        s if s.starts_with("render ") || s.starts_with("proof ") => rehearsal::render(s)?,
        "-h" | "--help" | "help" => println!("{HELP}"),
        _ => println!("{}", studio::send(&command)?),
    }
    Ok(())
}

fn run(mode: Mode) -> Result<(), Error> {
    let mut stats = inspector::Inspector::from_env()?;
    let testing = mode != Mode::Live;
    if testing {
        stats.isolate();
    }
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let mut builder = video.window("Frottle Studio", 1180, 720);
    builder.high_pixel_density().position_centered().resizable();
    if testing {
        builder.hidden();
        let flags = builder.flags() | sdl3::video::WindowFlags::NOT_FOCUSABLE;
        builder.set_window_flags(u32::try_from(flags.bits())?);
    }
    let mut window = builder.build()?;
    window.set_minimum_size(840, 640)?;
    let mut events = sdl.event_pump()?;
    let instance = wgpu::Instance::default();
    let mut surface = tiny_throttle::surface(&instance, &window)?;
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        compatible_surface: Some(&surface),
        ..Default::default()
    }))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: tiny_throttle::world::optional_features(&adapter),
        ..Default::default()
    }))?;
    let (w, h) = window.size_in_pixels();
    let mut config = surface
        .get_default_config(&adapter, w, h)
        .ok_or("Unsupported Metal surface")?;
    config.format = wgpu::TextureFormat::Bgra8UnormSrgb;
    config.desired_maximum_frame_latency = 1;
    surface.configure(&device, &config);
    let mut world = World::new(&device, &queue, config.format, w, h);
    let mut layer = Layer::new(&device, config.format);
    let validate = |script: &str| preview::Preview::default().command(script);
    let shaders = tiny_throttle::world::SHADERS;
    let studio = if testing {
        studio::rehearse(shaders, validate, move |client| {
            rehearsal::check(client, mode)
        })?
    } else {
        studio::start(shaders, validate)?
    };
    let mut trial = rehearsal::Trial::default();
    let mut input = Input::default();
    let mut revision = 0;
    let mut dirty = true;
    let mut previous = Instant::now();

    loop {
        let now = Instant::now();
        let elapsed = now - previous;
        dirty |= input.panel.preview.playing;
        input.panel.preview.advance(elapsed.as_secs_f32());
        previous = now;
        let old = input.panel;
        if let Some(notice) = studio.files.notice() {
            input.panel.notice = Some(notice);
        }
        if !testing {
            for event in events.poll_iter() {
                dirty |= matches!(event, sdl3::event::Event::Window { .. });
                if !input.event_at(event, window.size(), world.course()) {
                    return Ok(());
                }
                if let Some(job) = input.file.take() {
                    studio.files.submit(job, None);
                }
            }
            if window.has_input_focus() {
                input.travel(elapsed.as_secs_f32());
            }
        }
        let mut capture = None;
        let mut reply_after_sync = None;
        if let Ok(request) = studio.requests.try_recv() {
            let p = &mut input.panel.preview;
            let response = match request.action {
                Action::EndTrial(result) => {
                    result?;
                    println!("Studio · 4 workspaces · 5 worlds · shader recovery · private socket");
                    return Ok(());
                }
                Action::Command(cmd) if cmd == "quit" => {
                    let _ = request.reply.send(Ok("Closed".into()));
                    return Ok(());
                }
                Action::Command(cmd) if cmd == "capture" => {
                    capture = Some(request.reply.clone());
                    None
                }
                Action::Command(cmd) if cmd == "get" || cmd == "export" => {
                    let text = if cmd == "get" {
                        stats.report(p, revision)
                    } else {
                        p.export()
                    };
                    let _ = request.reply.send(Ok(text));
                    None
                }
                Action::Command(cmd) if cmd == "save" || cmd == "load" => {
                    let job = if cmd == "save" {
                        SceneJob::Save(p.export())
                    } else {
                        SceneJob::Load
                    };
                    studio.files.submit(job, Some(request.reply.clone()));
                    None
                }
                Action::Command(cmd) => {
                    let result = p.command(&cmd);
                    if result.is_ok() {
                        input.release();
                    }
                    Some(result)
                }
                Action::Scenery(data) => Some(
                    world
                        .stage_scenery(&data)
                        .map(|()| {
                            p.bake = Some(stats.readout.quality.unwrap_or(preview::Bake::Quick));
                            revision += 1;
                            dirty = true;
                        })
                        .map_err(String::from),
                ),
                Action::Shader(source) => {
                    let result = world.reload_shader(&device, &queue, &source);
                    stats.readout.shader_error = result.is_err();
                    if result.is_ok() {
                        dirty = true;
                        revision += 1;
                        stats.reloaded(p);
                    }
                    Some(result)
                }
                Action::Model(data) => Some(
                    world
                        .reload_models(&device, &queue, &data)
                        .map(|()| {
                            revision += 1;
                            dirty = true;
                        })
                        .map_err(String::from),
                ),
            };
            if let Some(result) = response {
                reply_after_sync = Some((request.reply, result));
            }
        }
        stats.sync(
            &mut world,
            &device,
            &queue,
            input.placing() && reply_after_sync.is_none() && capture.is_none(),
            &mut input.panel.preview,
        );
        input.panel.readout = stats.readout;
        let p = input.panel.preview;
        if let Some((reply, result)) = reply_after_sync {
            let _ = reply.send(result.map(|()| stats.report(&p, revision)));
        }
        dirty |= input.panel != old
            || p.profile
            || (p.rpm > 0. && p.subject() == preview::Subject::Model);
        let (width, height) = window.size_in_pixels();
        if width == 0 || height == 0 || (!dirty && capture.is_none()) {
            sdl3::timer::delay(24);
            continue;
        }
        if (width, height) != (config.width, config.height) {
            config.width = width;
            config.height = height;
            surface.configure(&device, &config);
            world.resize(&device, width, height);
        }
        let points = window.size().0.max(1);
        let panel_pixels = (panel::WIDTH_PX * width + points / 2) / points;
        let visible = width.saturating_sub(panel_pixels);
        let panel_width = panel_pixels as f32;
        let viewport = [visible as f32, height as f32];
        layer.update(&queue, input.panel, viewport, panel_width)?;
        let view = p.prepare_view(&world, viewport);
        let draw = |texture: &wgpu::Texture| {
            let target = texture.create_view(&Default::default());
            let mut encoder = device.create_command_encoder(&Default::default());
            world.preview(&queue, &mut encoder, &target, &view, p.phase, viewport);
            layer.draw(&mut encoder, &target, panel_width);
            queue.submit([encoder.finish()]);
        };

        if let Some(reply) = capture {
            let image = tiny_throttle::readback::target(&device, config.format, [width, height]);
            draw(&image);
            let result = tiny_throttle::readback::rgba(&instance, &device, &queue, &image)
                .and_then(|pixels| {
                    if testing {
                        trial.compare(pixels, width, visible)?;
                        return Ok("Matched".into());
                    }
                    let path = "target/studio.png";
                    frottle_workers::write_capture(path, width, height, &pixels)?;
                    Ok(path.into())
                });
            let _ = reply.send(result.map_err(|e| e.to_string()));
            continue;
        }
        if testing {
            // A hidden Metal surface can be occluded indefinitely.
            let image = tiny_throttle::readback::target(&device, config.format, [width, height]);
            draw(&image);
            dirty = false;
            continue;
        }
        use wgpu::CurrentSurfaceTexture as Current;
        match surface.get_current_texture() {
            Current::Success(frame) | Current::Suboptimal(frame) => {
                let start = Instant::now();
                draw(&frame.texture);
                if p.profile && old.preview.profile {
                    stats.frame(elapsed, start.elapsed());
                }
                queue.present(frame);
                dirty = false;
            }
            Current::Lost | Current::Outdated => {
                surface = tiny_throttle::surface(&instance, &window)?;
                surface.configure(&device, &config);
            }
            Current::Occluded | Current::Timeout => sdl3::timer::delay(50),
            Current::Validation => return Err("Metal surface validation failed".into()),
        }
    }
}
