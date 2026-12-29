//! Single host thread, USB producer and audio consumer. Kira's command
//! channels exchange whole values through preallocated triple buffers.

mod audio;
pub(crate) use audio::SAMPLES;
mod gamepads;
pub use audio::{
    Ambient, AudioReport, ContactSound, Finish, Mix as AudioMix, Playback, Reflection, SoundField,
    check_output, write_audio, write_audio_stream,
};
mod xbox;
pub use xbox::Owner as ControllerOwner;

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use kira::command::{CommandReader, CommandWriter, command_writer_and_reader};

// Air loads are independent. Two moderate loads cannot combine to trigger a cue.
const FEEL_ONSET: f32 = 0.38;
const SOUND_ONSET: f32 = 0.85;

fn feedback(level: f32, onset: f32) -> f32 {
    if !level.is_finite() {
        return 0.;
    }
    let x = ((level - onset) / (1. - onset)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

#[derive(Clone, Copy, Debug)]
pub struct Pad {
    /// LX, LY, RX, RY in -1..1 with positive Y up. No deadzone applied.
    pub axes: [f32; 4],
    /// GIP bits 2..15: Menu, View, A, B, X, Y, Up, Down, Left, Right, LB, RB, L3, R3.
    pub buttons: u16,
    /// Host time immediately after the USB read, not time of physical movement.
    pub sampled_at: Instant,
}

fn axis(n: i16) -> f32 {
    f32::from(n) / if n < 0 { 32768. } else { 32767. }
}

#[derive(Clone, Copy)]
enum Report {
    Offline,
    Busy(ControllerOwner),
    Sample(Pad),
}

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    audio_available: AtomicBool,
    disconnected: AtomicBool,
    presses: AtomicU16,
    rumble: AtomicU32,
}

pub struct Devices {
    shared: Arc<Shared>,
    reports: RefCell<CommandReader<Report>>,
    latest: Cell<Report>,
    gamepads: RefCell<gamepads::Gamepads>,
    sound: RefCell<CommandWriter<audio::Mix>>,
    next_pulse: Cell<Option<Instant>>,
    usb: Option<JoinHandle<()>>,
    speaker: Option<JoinHandle<Playback>>,
}

impl Devices {
    #[must_use]
    pub fn start() -> Self {
        Self::with_monitor(false)
    }

    #[must_use]
    pub fn with_monitor(monitor: bool) -> Self {
        let shared = Arc::new(Shared::default());
        let (pad, reports) = command_writer_and_reader();
        let (sound, mix) = command_writer_and_reader();

        let usb = shared.clone();
        let output = shared.clone();
        let usb = spawn("xbox", move || xbox::run(&usb, pad));
        let speaker = spawn("motors", move || audio::run(&output, mix, monitor));
        Self {
            shared,
            reports: RefCell::new(reports),
            latest: Cell::new(Report::Offline),
            gamepads: RefCell::default(),
            sound: RefCell::new(sound),
            next_pulse: Cell::new(None),
            usb,
            speaker,
        }
    }

    pub fn listen_for_gamepads(&self, sdl: &sdl3::Sdl) {
        self.gamepads.borrow_mut().listen(sdl);
    }

    pub fn event(&self, event: &sdl3::event::Event) {
        self.gamepads.borrow_mut().event(event);
    }

    /// Retain the last report when idle. Always expose at least one disconnected
    /// frame for disarming, even if a reconnect happened during a pause.
    #[must_use]
    pub fn pad(&self) -> Option<Pad> {
        if self.shared.disconnected.swap(false, Ordering::Acquire) {
            self.latest.set(Report::Offline);
            self.next_pulse.set(None);
            return None;
        }
        if let Some(report) = self.reports.borrow_mut().read() {
            self.latest.set(report);
        }
        let mut gamepads = self.gamepads.borrow_mut();
        match self.latest.get() {
            Report::Sample(pad) => {
                if gamepads.suspend() {
                    // The USB reader has taken over from SDL. Disarm before
                    // accepting held sticks or taps from the new source.
                    self.next_pulse.set(None);
                    return None;
                }
                Some(pad)
            }
            Report::Offline | Report::Busy(_) => {
                let pad = gamepads.poll();
                if pad.is_none() {
                    self.next_pulse.set(None);
                }
                pad
            }
        }
    }

    /// The app holding the USB interface, from the last pad poll.
    #[must_use]
    pub fn controller_owner(&self) -> Option<ControllerOwner> {
        match self.latest.get() {
            Report::Busy(owner) if !self.gamepads.borrow().active() => Some(owner),
            Report::Offline | Report::Busy(_) | Report::Sample(_) => None,
        }
    }

    /// Consume rising edges since the last call, including taps shorter than a frame.
    #[must_use]
    pub fn presses(&self) -> u16 {
        let usb = self.shared.presses.swap(0, Ordering::Relaxed);
        let mut gamepads = self.gamepads.borrow_mut();
        if gamepads.active() {
            gamepads.presses()
        } else {
            usb
        }
    }

    /// Stop both feedback paths even when no further frames will be submitted.
    pub fn silence(&self) {
        self.sound.borrow_mut().write(audio::Mix::default());
        self.rumble(0., 0., [0.; 2], 0.);
    }

    /// Airflow is normalized [loaded wake, thrust braking]. Impacts take priority.
    pub fn rumble(&self, impact_mps: f32, friction: f32, airflow: [f32; 2], gain: f32) {
        let wired = matches!(self.latest.get(), Report::Sample(_));
        if !wired && !self.gamepads.borrow().active() {
            return;
        }
        if let Some([low, high]) = xbox::vibration(
            &self.next_pulse,
            Instant::now(),
            impact_mps,
            friction,
            airflow,
            gain,
        ) {
            if wired {
                // The request bit distinguishes an explicit stop from an empty slot.
                let request = u32::from_le_bytes([low, high, 1, 0]);
                self.shared.rumble.store(request, Ordering::Relaxed);
            } else {
                self.gamepads.borrow_mut().rumble([low, high]);
            }
        }
    }

    pub fn sound(&self, mix: AudioMix) {
        self.sound.borrow_mut().write(mix);
    }

    #[must_use]
    pub fn audio_available(&self) -> bool {
        self.shared.audio_available.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn finish(mut self) -> Playback {
        self.shutdown()
    }

    fn shutdown(&mut self) -> Playback {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(worker) = &self.usb {
            worker.thread().unpark();
        }
        if let Some(worker) = &self.speaker {
            worker.thread().unpark();
        }
        if let Some(worker) = self.usb.take() {
            let _ = worker.join();
        }
        self.speaker
            .take()
            .and_then(|job| job.join().ok())
            .unwrap_or_default()
    }
}

fn spawn<T: Send + 'static>(
    name: &str,
    run: impl FnOnce() -> T + Send + 'static,
) -> Option<JoinHandle<T>> {
    thread::Builder::new()
        .name(name.into())
        .spawn(run)
        .inspect_err(|error| eprintln!("{name} worker unavailable: {error}"))
        .ok()
}

impl Drop for Devices {
    fn drop(&mut self) {
        // Shutdown only, after leaving the frame loop. Release the claimed interface
        // before another simulator instance can try to open it.
        self.shutdown();
    }
}
