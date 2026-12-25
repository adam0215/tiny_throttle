//! All window and Metal work runs on the macOS main thread.
mod pacing;

use crate::{
    Error,
    controls::Controls,
    hud::Hud,
    menu::Settings,
    metrics::Metrics,
    session::Session,
    world::{StudioSettings, View, Workshop, World},
};
use frottle_workers::{Devices, Store, bake};
use sdl3::{
    event::{Event, WindowEvent},
    keyboard::Keycode,
    mouse::MouseButton,
};
use std::time::{Duration, Instant};
use tiny_throttle::surface;

pub(super) struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    pub hud: Hud,
    pub metrics: Metrics,
    pub workshop: Option<Workshop>,
    pub workshop_time: f32,
    size: [u32; 2],
}

impl Renderer {
    pub(super) fn new(
        adapter: &wgpu::Adapter,
        format: wgpu::TextureFormat,
        size: [u32; 2],
    ) -> Result<Self, Error> {
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                required_features: tiny_throttle::world::optional_features(adapter),
                ..Default::default()
            }))?;
        let hud = Hud::new(&device, &queue, format)?;
        Ok(Self {
            device,
            queue,
            format,
            hud,
            metrics: Metrics::default(),
            workshop: None,
            workshop_time: 0.,
            size,
        })
    }

    fn prepare(&self, lighting: StudioSettings) -> bake::Preparation<World> {
        let device = self.device.clone();
        let queue = self.queue.clone();
        let format = self.format;
        let [w, h] = self.size;
        bake::prepare(move || World::flight(&device, &queue, format, w, h, lighting))
    }

    pub(super) fn prepare_workshop(&self) -> bake::Preparation<Workshop> {
        let device = self.device.clone();
        let queue = self.queue.clone();
        let format = self.format;
        bake::prepare(move || Workshop::new(&device, &queue, format))
    }

    pub(super) fn offscreen(
        adapter: &wgpu::Adapter,
        format: wgpu::TextureFormat,
        size: [u32; 2],
        lighting: StudioSettings,
    ) -> Result<(Self, World), Error> {
        let renderer = Self::new(adapter, format, size)?;
        let world = renderer.prepare(lighting).finish();
        Ok((renderer, world))
    }

    pub(super) fn depart(&mut self, settings: Settings) -> Result<bake::Preparation<World>, Error> {
        let place = settings.place();
        self.hud.menu(
            &self.queue,
            frottle_overlay::Panel {
                title: place.name(),
                ..Default::default()
            },
        )?;
        Ok(self.prepare(place.lighting().at_time(settings.time())))
    }

    pub(super) fn loading(
        &mut self,
        target: &wgpu::TextureView,
        elapsed: Duration,
        session: &Session,
    ) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.hud.loading(
            &self.queue,
            &mut encoder,
            target,
            self.size,
            elapsed.as_secs_f32(),
            session.recording.status(),
        );
        self.queue.submit([encoder.finish()]);
    }

    pub(super) fn draw_view<'a>(
        &self,
        world: &World,
        encoder: &'a mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        view: &View,
    ) -> Option<wgpu::RenderPass<'a>> {
        world.draw_flight(&self.queue, encoder, target, view, |maps| {
            self.submit_maps(maps)
        })
    }

    pub(super) fn submit_maps(&self, encoder: &mut wgpu::CommandEncoder) {
        let next = self.device.create_command_encoder(&Default::default());
        let maps = std::mem::replace(encoder, next);
        self.queue.submit([maps.finish()]);
    }

    pub(super) fn render(
        &mut self,
        world: &World,
        session: &mut Session,
        target: &wgpu::TextureView,
        dt: Duration,
    ) {
        let [w, h] = self.size;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        if let Some(workshop) = &mut self.workshop
            && let Some(drone) = session
                .menu
                .as_ref()
                .and_then(|m| m.preview(&session.settings))
        {
            let (camera, mut pass) = workshop.draw(
                world,
                &self.queue,
                &mut encoder,
                target,
                (drone, drone == session.settings.drone()),
                self.workshop_time,
            );
            session.note(self.size, || crate::notes::Scene::Bench(camera));
            self.hud
                .draw_on(&self.queue, &mut pass, session, &self.metrics, self.size);
        } else {
            let view = session.view(w as f32 / h as f32, world.course(), dt.as_secs_f32());
            session.note(self.size, || crate::notes::Scene::flight(&view));
            if let Some(mut pass) = self.draw_view(world, &mut encoder, target, &view) {
                self.hud
                    .draw_on(&self.queue, &mut pass, session, &self.metrics, self.size);
            }
        }
        self.queue.submit([encoder.finish()]);
    }
}

fn acquire(
    surface: &mut wgpu::Surface<'static>,
    instance: &wgpu::Instance,
    window: &sdl3::video::Window,
    device: &wgpu::Device,
    config: &wgpu::SurfaceConfiguration,
) -> Result<Option<wgpu::SurfaceTexture>, Error> {
    use wgpu::CurrentSurfaceTexture as Current;
    let output = match surface.get_current_texture() {
        Current::Success(frame) | Current::Suboptimal(frame) => frame,
        Current::Lost | Current::Outdated => {
            *surface = self::surface(instance, window)?;
            surface.configure(device, config);
            return Ok(None);
        }
        Current::Occluded | Current::Timeout => {
            sdl3::timer::delay(16);
            return Ok(None);
        }
        Current::Validation => return Err("Metal surface validation failed".into()),
    };
    Ok(Some(output))
}

pub(super) fn play(test: bool) -> Result<(), Error> {
    let destination = if test {
        crate::rehearsal::locations::selected()?
    } else {
        Default::default()
    };
    let grounded = test && std::env::var_os("TT_GROUNDED").as_deref() == Some("1".as_ref());
    // Claim a free controller while the window and Metal pipelines start up.
    let devices = Devices::start();
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let mut window = video
        .window("Tiny Throttle", 1280, 720)
        .high_pixel_density()
        .position_centered()
        .resizable()
        .build()?;
    window.set_minimum_size(800, 500)?;
    let mut events = sdl.event_pump()?;
    let instance = wgpu::Instance::default();
    let mut surface = surface(&instance, &window)?;
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        compatible_surface: Some(&surface),
        ..Default::default()
    }))?;
    let (w, h) = window.size_in_pixels();
    let mut config = surface
        .get_default_config(&adapter, w, h)
        .ok_or("Unsupported Metal surface")?;
    config.format = surface
        .get_capabilities(&adapter)
        .formats
        .into_iter()
        .find(|f| f.has_srgb_suffix())
        .ok_or("Missing sRGB surface")?;
    // Give the compositor a spare drawable. With only two drawables a late
    // release can cost a complete refresh even when the GPU finishes early.
    let low_latency = std::env::var_os("TT_LOW_LATENCY").as_deref() == Some("1".as_ref());
    config.desired_maximum_frame_latency = if low_latency { 1 } else { 2 };
    let (mut store, settings) = if test {
        (None, Settings::default())
    } else {
        let (store, settings) = Store::open()?;
        (Some(store), settings)
    };
    let mut session = Session::new(settings);
    let mut renderer = Renderer::new(&adapter, config.format, [w, h])?;
    surface.configure(&renderer.device, &config);
    let mut active = None;
    let mut loading = Some(renderer.depart(session.settings)?);
    let mut workshop = (!test).then(|| renderer.prepare_workshop());
    if !test {
        renderer.hud.workshop_labels(settings)?;
    }
    let mut entered = None;
    let mut controls = Controls::default();
    let mut fullscreen = false;
    let mut connected = false;
    let mut controller_owner = None;
    let mut focused = true;
    let mut dirty = true;
    let mut dragging = false;
    let mut clock_edit = None;
    let mut resumed = false;
    let mut previous = Instant::now();
    let mut start = previous;
    let mut last_input = previous;
    let mut rendered = 0_u64;
    let mut intervals = [Duration::ZERO; 120];
    let mut pacing = pacing::Pacing::default();
    let adaptive = std::env::var_os("TT_PACING").as_deref() != Some("0".as_ref());

    'game: loop {
        // Between frames, before reading events or sampling either device.
        // No drawable is held and the previous submission can keep running.
        if focused && loading.is_none() && (session.menu.is_none() || entered.is_some()) {
            let delay = pacing.remaining_ms(previous.elapsed());
            if delay > 0 {
                sdl3::timer::delay(delay);
            }
        }
        let old = session.settings;
        let mut click = 0;
        let mut slider_x = None;
        for event in events.poll_iter() {
            #[expect(
                clippy::wildcard_enum_match_arm,
                reason = "Ignore unrelated SDL event families such as touch, pen and file drop"
            )]
            match event {
                Event::Quit { .. }
                | Event::Window {
                    win_event: WindowEvent::CloseRequested,
                    ..
                } => break 'game,
                Event::Window {
                    win_event: WindowEvent::FocusLost | WindowEvent::Minimized,
                    ..
                } => {
                    focused = false;
                    dragging = false;
                    slider_x = None;
                    click = 0;
                    controls.reset();
                    session.pause(None);
                    devices.silence();
                    dirty = true;
                }
                Event::Window {
                    win_event: WindowEvent::FocusGained,
                    ..
                } => {
                    focused = true;
                    dirty = true;
                }
                Event::Window {
                    win_event: WindowEvent::LeaveFullscreen,
                    ..
                } => {
                    fullscreen = false;
                    session.settings.fullscreen = false;
                    dirty = true;
                }
                Event::Window {
                    win_event: WindowEvent::EnterFullscreen,
                    ..
                } => {
                    fullscreen = true;
                    session.settings.fullscreen = true;
                    dirty = true;
                }
                Event::Window { .. } => dirty = true,
                Event::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    x,
                    y,
                    ..
                } if focused && loading.is_none() && !test => {
                    if let Some(menu) = &mut session.menu {
                        let point = Hud::pointer(window.size(), x, y);
                        (dragging, click) = menu.press(&session.settings, point);
                        slider_x = dragging.then_some(point[0]);
                        dirty = true;
                    }
                }
                Event::MouseMotion { x, y, .. } if dragging => {
                    slider_x = Some(Hud::pointer(window.size(), x, y)[0]);
                    dirty = true;
                }
                Event::MouseButtonUp {
                    mouse_btn: MouseButton::Left,
                    x,
                    y,
                    ..
                } if dragging => {
                    dragging = false;
                    slider_x = Some(Hud::pointer(window.size(), x, y)[0]);
                    dirty = true;
                }
                Event::KeyDown {
                    keycode: Some(k),
                    repeat: false,
                    ..
                } if focused => {
                    if k == Keycode::M && session.recording.active() {
                        session.recording.toggle_mic();
                        dirty = true;
                    } else if k == Keycode::F {
                        session.settings.fullscreen = !session.settings.fullscreen;
                        dirty = true;
                    } else {
                        controls.key(k, true);
                    }
                }
                Event::KeyUp {
                    keycode: Some(k), ..
                } => controls.key(k, false),
                _ => {}
            }
        }
        session.recording.poll();
        // The title is rasterized once. Animate only three small sprites.
        // Keep pumping Cocoa events. Never integrate time spent loading.
        if let Some(task) = loading.take() {
            if !task.ready() || workshop.as_ref().is_some_and(|job| !job.ready()) {
                loading = Some(task);
                if focused
                    && (dirty || previous.elapsed() >= Duration::from_millis(66))
                    && let Some(output) =
                        acquire(&mut surface, &instance, &window, &renderer.device, &config)?
                {
                    renderer.loading(
                        &output.texture.create_view(&Default::default()),
                        start.elapsed(),
                        &session,
                    );
                    renderer.queue.present(output);
                    dirty = false;
                    previous = Instant::now();
                }
                sdl3::timer::delay(6);
                continue;
            }
            let world = task.finish();
            if let Some(job) = workshop.take() {
                let mut bench = job.finish();
                bench.prepare(&world, &renderer.queue);
                renderer.workshop = Some(bench);
            }
            active = Some(world);
            renderer.metrics = Metrics::default();
            pacing = pacing::Pacing::default();
            controls.reset();
            previous = Instant::now();
            start = previous;
            last_input = previous;
            dirty = true;
            let _ = devices.presses();
        }
        let world = active.as_mut().ok_or("World failed to load")?;
        let pad = devices.pad();
        let owner = devices.controller_owner();
        if controller_owner != owner {
            controller_owner = owner;
            dirty = true;
        }
        let mut presses = devices.presses();
        if connected != pad.is_some() {
            connected = pad.is_some();
            controls.reset();
            presses = 0;
            if !test && (!connected || session.menu.is_none()) {
                devices.silence();
                session.pause(Some(if connected {
                    "Controller connected"
                } else {
                    "Controller disconnected"
                }));
            } else if let Some(menu) = &mut session.menu
                && menu.message == Some("Controller disconnected")
            {
                menu.message = None;
            }
            dirty = true;
        }
        if let Some(db) = &mut store {
            db.flush();
        }
        if let Some(menu) = &mut session.menu {
            let status = session.recording.status();
            if menu.recording != status {
                menu.recording = status;
                dirty = true;
            }
        }
        let paused = session.menu.is_some();
        controls.orbit = session
            .menu
            .as_ref()
            .is_some_and(|m| m.page == crate::menu::Page::Drones);
        let now = Instant::now();
        let mut buttons = controls.sample(
            pad,
            presses,
            &session.settings.calibration,
            (now - last_input).as_secs_f32(),
            paused && focused,
        );
        last_input = now;
        if !focused {
            buttons = Default::default();
        }
        if test {
            if start.elapsed() > Duration::from_secs(8) {
                return Err("Window test timed out".into());
            }
            if rendered >= 180 {
                break;
            }
            buttons = crate::rehearsal::window_input(
                rendered,
                grounded,
                destination,
                session.menu.as_ref(),
            );
        }
        buttons.pressed |= click;
        if buttons.pressed != 0 {
            dragging = false;
        }
        let due = clock_edit.is_some_and(|at: Instant| now >= at);
        let moving = entered.is_some() && focused;
        let redraw_menu = dirty || buttons.pressed != 0 || due;
        if paused && !redraw_menu && !moving {
            // No frame is in progress. Sleep only in the paused event loop.
            sdl3::timer::delay(if focused { 8 } else { 50 });
            continue;
        }
        let (width, height) = window.size_in_pixels();
        if width == 0 || height == 0 {
            sdl3::timer::delay(50);
            continue;
        }
        if [width, height] != renderer.size {
            config.width = width;
            config.height = height;
            surface.configure(&renderer.device, &config);
            world.resize(&renderer.device, width, height);
            renderer.size = [width, height];
            pacing = pacing::Pacing::default();
        }
        let requested = Instant::now();
        let Some(output) = acquire(&mut surface, &instance, &window, &renderer.device, &config)?
        else {
            continue;
        };
        let acquired = requested.elapsed();
        // Surface acquisition can wait for vsync. Sample the freshest USB
        // report afterwards so motion never pays an extra display interval.
        let pad = if connected && !paused && focused && !test {
            if let Some(latest) = devices.pad() {
                let fresh = controls.sample(
                    Some(latest),
                    devices.presses(),
                    &session.settings.calibration,
                    0.,
                    false,
                );
                buttons = crate::controls::Buttons {
                    pressed: fresh.pressed | buttons.pressed,
                    ..fresh
                };
                Some(latest)
            } else {
                connected = false;
                controls.reset();
                session.pause(Some("Controller disconnected"));
                buttons = Default::default();
                None
            }
        } else {
            pad
        };
        let now = Instant::now();
        let interval = now.duration_since(previous);
        previous = now;
        if adaptive && (!paused || moving) && !resumed {
            pacing.observe(interval, acquired);
        }
        if test
            && rendered >= 60
            && let Some(slot) = intervals.get_mut(usize::try_from(rendered - 60)?)
        {
            *slot = interval;
        }
        let dt = if paused || resumed {
            Duration::ZERO
        } else if test {
            crate::rehearsal::WINDOW_STEP
        } else {
            interval
        };
        let measure = (!paused || moving) && session.settings.debug;
        if measure {
            renderer.metrics.begin(
                if moving { interval } else { dt },
                pad.map(|p| p.sampled_at),
            );
        }
        if let (Some(x), Some(menu)) = (slider_x, &session.menu) {
            menu.drag(&mut session.settings, x);
        }
        if pad.is_some() && !paused && !test {
            let s = &session.settings;
            crate::controls::shape_xbox(
                &mut buttons.input,
                s.profile().throttle_mid,
                s.profile().precision,
            );
        }
        if !session.update(dt, buttons, pad.map(|p| p.axes), world.course()) {
            break;
        }
        if measure {
            renderer.metrics.simulated(now.elapsed(), session.dropped);
        }
        let s = session.settings;
        if old != s
            && let Some(db) = &mut store
        {
            db.update(s);
        }
        if s.place() != world.place() {
            session.note(renderer.size, || crate::notes::Scene::Loading);
            devices.silence();
            // Release the old map before allocating the new light fields.
            active = None;
            clock_edit = None;
            loading = Some(renderer.depart(s)?);
            start = Instant::now();
            renderer.loading(
                &output.texture.create_view(&Default::default()),
                Duration::ZERO,
                &session,
            );
            renderer.queue.present(output);
            previous = start;
            dirty = false;
            continue;
        }
        // Never charge the simulation for GPU work from the paused menu.
        resumed = false;
        if old.hour != s.hour {
            if session.menu.is_some() {
                world.preview_time(&renderer.device, &renderer.queue, s.time());
            }
            clock_edit = Some(Instant::now() + Duration::from_millis(160));
        }
        if clock_edit.is_some_and(|at| now >= at || session.menu.is_none()) {
            world.set_time(&renderer.device, &renderer.queue, s.time());
            resumed = session.menu.is_none();
            clock_edit = None;
        }
        let feedback = session.vibration();
        if let Some((touch, friction, airflow)) = feedback {
            devices.rumble(touch, friction, airflow, s.rumble);
        } else {
            devices.silence();
        }
        // This camera uses wall time. Neither physics nor Rune needs to tick
        // during the move. Other menu pages sleep until the next input.
        let bench = session.menu.as_ref().is_some_and(|m| m.page.in_workshop());
        if bench != entered.is_some() {
            // Start a fresh window so bench timing never includes a flight or a pause.
            renderer.metrics = Metrics::default();
            pacing = pacing::Pacing::default();
        }
        if bench {
            renderer.workshop_time = now
                .duration_since(*entered.get_or_insert(now))
                .as_secs_f32();
            if let Some(workshop) = &mut renderer.workshop {
                workshop.look(if controls.orbit {
                    buttons.sticks[2]
                } else {
                    0.
                });
            }
        } else if entered.take().is_some()
            && let Some(workshop) = &mut renderer.workshop
        {
            workshop.release();
        }
        if let Some(menu) = &session.menu
            && (redraw_menu || !paused)
        {
            let mut panel = menu.panel(s, session.started);
            if panel.layout == frottle_overlay::Layout::Home {
                panel.playtime = store.as_ref().map(Store::playtime);
                if let Some(owner) = controller_owner {
                    panel.message = Some(format!("Controller in use by {}", owner.name()));
                }
            }
            renderer.hud.menu(&renderer.queue, panel)?;
        }
        renderer.render(
            world,
            &mut session,
            &output.texture.create_view(&Default::default()),
            dt,
        );
        // The listener follows the actual camera, including a retracted boom.
        if feedback.is_some() {
            devices.sound(session.audio_mix());
        }
        if measure && bench == moving {
            renderer.metrics.submitted(&renderer.queue);
        }
        renderer.queue.present(output);
        rendered += 1;
        dirty = false;
        if fullscreen != s.fullscreen {
            window.set_fullscreen(s.fullscreen)?;
            fullscreen = s.fullscreen;
            dirty = true;
        }
    }
    if test {
        let world = active.as_ref().ok_or("Window test ended during loading")?;
        let audio = devices.audio_available();
        intervals.sort_unstable();
        let mean = intervals.iter().sum::<Duration>() / 120;
        println!(
            "{} · Window {w}x{h} · submission interval mean {mean:?} · p95 {:?}",
            world.place().name(),
            intervals[113]
        );
        println!(
            "{rendered} window frames · Xbox {connected} · audio {audio} · altitude {:.2} m",
            session.height
        );
        if rendered != 180
            || world.place() != destination
            || session.quad.crashed()
            || !session.settings.profile().camera.chase
            || (!grounded && session.height < 1.)
        {
            return Err("Window test did not complete the scripted flight".into());
        }
    }
    if let Some(db) = store {
        db.finish();
    }
    Ok(())
}
