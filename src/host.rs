//! All window and Metal work runs on the macOS main thread.
mod events;
mod pacing;

use crate::{
    Error,
    hud::Hud,
    menu::Settings,
    metrics::Metrics,
    session::Session,
    world::{StudioSettings, View, Workshop, World},
};
use frottle_workers::{Devices, Store, bake};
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

pub(super) struct FrameCommands {
    pub encoder: wgpu::CommandEncoder,
    /// False when the silhouette already went to the queue with the maps.
    pub shadow_first: bool,
}

impl Renderer {
    pub(super) fn new(
        adapter: &wgpu::Adapter,
        format: wgpu::TextureFormat,
        size: [u32; 2],
    ) -> Result<Self, Error> {
        Self::with_features(adapter, format, size, wgpu::Features::empty())
    }

    pub(super) fn with_features(
        adapter: &wgpu::Adapter,
        format: wgpu::TextureFormat,
        size: [u32; 2],
        extra: wgpu::Features,
    ) -> Result<Self, Error> {
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                required_features: tiny_throttle::world::optional_features(adapter) | extra,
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

    pub(super) fn prepare(&self, lighting: StudioSettings) -> bake::Preparation<World> {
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
    ) -> (Option<wgpu::RenderPass<'a>>, bool) {
        let mut shadow_first = !view.showcase;
        let pass = world.draw_flight(&self.queue, encoder, target, view, |maps| {
            shadow_first = false;
            self.submit_maps(maps)
        });
        (pass, shadow_first)
    }

    pub(super) fn submit_maps(
        &self,
        encoder: &mut wgpu::CommandEncoder,
    ) -> Option<wgpu::SubmissionIndex> {
        let next = self.device.create_command_encoder(&Default::default());
        let maps = std::mem::replace(encoder, next);
        self.queue.submit([maps.finish()])
    }

    pub(super) fn render(
        &mut self,
        world: &World,
        session: &mut Session,
        target: &wgpu::TextureView,
        dt: Duration,
    ) {
        let commands = self.encode(world, session, target, dt);
        self.queue.submit([commands.encoder.finish()]);
    }

    pub(super) fn encode(
        &mut self,
        world: &World,
        session: &mut Session,
        target: &wgpu::TextureView,
        dt: Duration,
    ) -> FrameCommands {
        let [w, h] = self.size;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mut shadow_first = false;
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
            let view = session.view(w as f32 / h as f32, world, dt.as_secs_f32());
            session.note(self.size, || crate::notes::Scene::flight(&view));
            let (pass, shadow) = self.draw_view(world, &mut encoder, target, &view);
            shadow_first = shadow;
            if let Some(mut pass) = pass {
                self.hud
                    .draw_on(&self.queue, &mut pass, session, &self.metrics, self.size);
            }
        }
        FrameCommands {
            encoder,
            shadow_first,
        }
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
    let scripted = |name| test && std::env::var(name).as_deref() == Ok("1");
    let grounded = scripted("TT_GROUNDED");
    let fpv = scripted("TT_AUDIO_FPV");
    let picker = scripted("TT_PICKER");
    let monitor = scripted("TT_AUDIO_CHECK");
    // Claim a free controller while the window and Metal pipelines start up.
    let sdl = sdl3::init()?;
    let devices = Devices::with_monitor(monitor);
    devices.listen_for_gamepads(&sdl);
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
        let mut s = Settings {
            debug: true,
            fullscreen: scripted("TT_WINDOW_FULLSCREEN"),
            ..Default::default()
        };
        if fpv {
            s.motors = 0.33;
            s.hour = 6.25;
        }
        (None, s)
    } else {
        let (store, settings) = Store::open()?;
        (Some(store), settings)
    };
    let mut renderer = Renderer::new(&adapter, config.format, [w, h])?;
    surface.configure(&renderer.device, &config);
    let mut active = None;
    let mut loading = Some(renderer.depart(settings)?);
    let mut workshop = (!test || picker).then(|| renderer.prepare_workshop());
    // Drop the input gate before waiting for any pending world loads on error.
    let mut session = Session::new(settings);
    if scripted("TT_RECORD") {
        session
            .recording
            .start_in("target/recordings-test".into())?;
    }
    if !test || picker {
        renderer.hud.workshop_labels(settings)?;
    }
    let mut entered = None;
    let mut state = events::WindowState::new();
    let mut connected = false;
    let mut controller_owner = None;
    let mut save_failed = false;
    let mut play_minutes = 0;
    let mut clock_edit = None;
    let mut resumed = false;
    let mut previous = Instant::now();
    let mut start = previous;
    let mut last_input = previous;
    let mut rendered = 0_u64;
    let mut preview = if picker {
        0
    } else {
        crate::rehearsal::PICKER_FRAMES
    };
    let mut intervals = [Duration::ZERO; 120];
    let mut pacing = pacing::Pacing::default();
    let adaptive = std::env::var_os("TT_PACING").as_deref() != Some("0".as_ref());

    loop {
        // Between frames, before reading events or sampling either device.
        // No drawable is held and the previous submission can keep running.
        if state.focused && loading.is_none() && (session.menu.is_none() || entered.is_some()) {
            let delay = pacing.remaining_ms(previous.elapsed());
            if delay > 0 {
                sdl3::timer::delay(delay);
            }
        }
        let old = session.settings;
        let Some(pointer) = state.poll(
            events.poll_iter(),
            &window,
            &mut session,
            &devices,
            loading.is_none() && !test,
        ) else {
            break;
        };
        session.recording.poll();
        // The title is rasterized once. Animate only three small sprites.
        // Keep pumping Cocoa events. Never integrate time spent loading.
        if let Some(task) = loading.take() {
            if !task.ready() || workshop.as_ref().is_some_and(|job| !job.ready()) {
                loading = Some(task);
                if state.focused
                    && (state.dirty || previous.elapsed() >= Duration::from_millis(66))
                    && let Some(output) =
                        acquire(&mut surface, &instance, &window, &renderer.device, &config)?
                {
                    renderer.loading(
                        &output.texture.create_view(&Default::default()),
                        start.elapsed(),
                        &session,
                    );
                    renderer.queue.present(output);
                    state.dirty = false;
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
            state.reset_controls();
            previous = Instant::now();
            start = previous;
            last_input = previous;
            state.dirty = true;
            let _ = devices.presses();
        }
        let world = active.as_mut().ok_or("World failed to load")?;
        let pad = devices.pad();
        let owner = devices.controller_owner();
        if controller_owner != owner {
            controller_owner = owner;
            state.dirty = true;
        }
        let mut presses = devices.presses();
        if connected != pad.is_some() {
            connected = pad.is_some();
            state.reset_controls();
            presses = 0;
            if !test {
                devices.silence();
                session.controller_changed(connected);
            }
            state.dirty = true;
        }
        if let Some(db) = &mut store {
            db.flush();
            let failed = db.save_failed();
            if failed != save_failed {
                const WARNING: &str = "Could not save settings";
                if let Some(menu) = &mut session.menu {
                    if failed {
                        menu.message = Some(WARNING);
                    } else if menu.message == Some(WARNING) {
                        menu.message = None;
                    }
                } else if failed {
                    session.notice = Some((WARNING, 2.));
                }
                save_failed = failed;
                state.dirty = true;
            }
            if session
                .menu
                .as_ref()
                .is_some_and(|m| m.page == crate::menu::Page::Home)
            {
                let minutes = db.playtime().as_secs() / 60;
                state.dirty |= minutes != play_minutes;
                play_minutes = minutes;
            }
        }
        if let Some(menu) = &mut session.menu {
            let status = session.recording.status();
            if menu.recording != status {
                menu.recording = status;
                state.dirty = true;
            }
        }
        let paused = session.menu.is_some();
        state.controls.orbit = session
            .menu
            .as_ref()
            .is_some_and(|m| m.page == crate::menu::Page::Drones);
        let now = Instant::now();
        let mut buttons = if state.focused && !test {
            if std::mem::take(&mut state.baseline) {
                presses = 0;
            }
            state.controls.sample(
                pad,
                presses,
                &session.settings.calibration,
                (now - last_input).as_secs_f32(),
                paused,
            )
        } else {
            Default::default()
        };
        last_input = now;
        if test {
            if rendered >= 180 {
                break;
            }
            if start.elapsed() > Duration::from_secs(12) {
                return Err(format!(
                    "Window test timed out after {rendered}/180 frames in {}",
                    world.place().name()
                )
                .into());
            }
            if preview < crate::rehearsal::PICKER_FRAMES {
                buttons = crate::rehearsal::picker_input(preview);
            } else {
                buttons = crate::rehearsal::window_input(
                    rendered,
                    grounded,
                    destination,
                    session.menu.as_ref(),
                );
                if fpv && rendered == 38 {
                    buttons.pressed = 0;
                }
            }
        }
        buttons.pressed |= pointer.click;
        if buttons.pressed != 0 {
            state.dragging = false;
        }
        let due = clock_edit.is_some_and(|at: Instant| now >= at);
        let moving = entered.is_some() && state.focused;
        let redraw_menu = state.dirty || buttons.pressed != 0 || due;
        if paused && !redraw_menu && !moving && !test {
            // No frame is in progress. Sleep only in the paused event loop.
            sdl3::timer::delay(if state.focused { 8 } else { 50 });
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
        let pad = if connected && !paused && state.focused && !test {
            if let Some(latest) = devices.pad() {
                let fresh = state.controls.sample(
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
                state.reset_controls();
                devices.silence();
                session.controller_changed(false);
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
        if let (Some(x), Some(menu)) = (pointer.slider_x, &session.menu) {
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
        if !session.update(dt, buttons, pad.map(|p| p.axes), &*world) {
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
            state.dirty = false;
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
        if !test {
            if let Some((touch, friction, airflow)) = feedback {
                devices.rumble(touch, friction, airflow, s.rumble);
            } else {
                devices.silence();
            }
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
                workshop.look(if state.controls.orbit {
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
        if test || feedback.is_some() {
            devices.sound(session.audio_mix());
        }
        if measure && bench == moving {
            renderer.metrics.submitted(&renderer.queue);
        }
        renderer.queue.present(output);
        if preview < crate::rehearsal::PICKER_FRAMES {
            preview += 1;
        } else {
            rendered += 1;
        }
        state.dirty = false;
        if state.fullscreen != s.fullscreen {
            window.set_fullscreen(s.fullscreen)?;
            state.fullscreen = s.fullscreen;
            state.dirty = true;
        }
    }
    session.recording.stop();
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
            "{rendered} window frames · controller {connected} · audio {audio} · altitude {:.2} m",
            session.height
        );
        if rendered != 180
            || world.place() != destination
            || session.quad.crashed()
            || session.settings.profile().camera.chase == fpv
            || (!grounded && session.height < 1.)
        {
            return Err("Window test did not complete the scripted flight".into());
        }
        let report = devices.finish();
        session.recording.finish();
        if session.recording.status() == frottle_workers::recording::Status::Failed {
            return Err("Window test recording failed".into());
        }
        println!(
            "Output · {} frames · {} shortfalls · {} driver overloads · {} device faults",
            report.frames, report.shortfalls, report.overloads, report.faults
        );
        if monitor {
            println!(
                "Device buffer · {} active · {} changed · {} callbacks · longest {} ns",
                report.active, report.changed, report.callbacks, report.longest_ns
            );
            report.check()?;
        }
    }
    if let Some(db) = store {
        db.finish()?;
    }
    Ok(())
}
