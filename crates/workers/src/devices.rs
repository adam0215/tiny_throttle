//! Single host thread, USB producer and audio consumer. Kira's command
//! channels exchange whole values through preallocated triple buffers.

mod audio;
mod xbox;
pub use xbox::Owner as ControllerOwner;

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use kira::command::{CommandReader, CommandWriter, command_writer_and_reader};

// Air loads are independent. Two moderate loads cannot combine to trigger a cue.
const FEEL_ONSET: f32 = 0.60;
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
    sound: RefCell<CommandWriter<audio::Mix>>,
    next_pulse: Cell<Option<Instant>>,
    workers: [Option<JoinHandle<()>>; 2],
}

impl Devices {
    #[must_use]
    pub fn start() -> Self {
        let shared = Arc::new(Shared::default());
        let (pad, reports) = command_writer_and_reader();
        let (sound, mix) = command_writer_and_reader();

        let usb = shared.clone();
        let output = shared.clone();
        let workers = [
            spawn("xbox", move || xbox::run(&usb, pad)),
            spawn("motors", move || audio::run(&output, mix)),
        ];
        Self {
            shared,
            reports: RefCell::new(reports),
            latest: Cell::new(Report::Offline),
            sound: RefCell::new(sound),
            next_pulse: Cell::new(None),
            workers,
        }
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
        match self.latest.get() {
            Report::Sample(pad) => Some(pad),
            Report::Offline | Report::Busy(_) => None,
        }
    }

    /// The app holding the USB interface, from the last pad poll.
    #[must_use]
    pub fn controller_owner(&self) -> Option<ControllerOwner> {
        match self.latest.get() {
            Report::Busy(owner) => Some(owner),
            Report::Offline | Report::Sample(_) => None,
        }
    }

    /// Consume rising edges since the last call, including taps shorter than a frame.
    #[must_use]
    pub fn presses(&self) -> u16 {
        self.shared.presses.swap(0, Ordering::Relaxed)
    }

    /// Stop both feedback paths even when no further frames will be submitted.
    pub fn silence(&self) {
        self.sound.borrow_mut().write(audio::Mix::default());
        self.rumble(0., [0.; 2], 0.);
    }

    /// Airflow is normalized [loaded wake, thrust braking]. Impacts take priority.
    pub fn rumble(&self, impact_mps: f32, airflow: [f32; 2], gain: f32) {
        if !matches!(self.latest.get(), Report::Sample(_)) {
            return;
        }
        if let Some([low, high]) =
            xbox::vibration(&self.next_pulse, Instant::now(), impact_mps, airflow, gain)
        {
            // The request bit distinguishes an explicit stop from an empty slot.
            let request = u32::from_le_bytes([low, high, 1, 0]);
            self.shared.rumble.store(request, Ordering::Relaxed);
        }
    }

    /// Motor order is front left, front right, rear left, rear right. Volumes are linear 0..1.
    pub fn sound(
        &self,
        rpm: [f32; 4],
        motor_volume: f32,
        wind_volume: f32,
        third_person: bool,
        airflow: [f32; 2],
    ) {
        self.sound.borrow_mut().write(audio::Mix::new(
            rpm,
            motor_volume,
            wind_volume,
            third_person,
            airflow,
        ));
    }

    #[must_use]
    pub fn audio_available(&self) -> bool {
        self.shared.audio_available.load(Ordering::Relaxed)
    }
}

fn spawn(name: &str, run: impl FnOnce() + Send + 'static) -> Option<JoinHandle<()>> {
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
        self.shared.stop.store(true, Ordering::Release);
        for worker in self.workers.iter().flatten() {
            worker.thread().unpark();
        }
        for worker in self.workers.iter_mut().filter_map(Option::take) {
            let _ = worker.join();
        }
    }
}
