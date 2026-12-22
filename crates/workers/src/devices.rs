//! Single host thread, USB producer and audio consumer. Kira's command
//! channels exchange whole values through preallocated triple buffers.

mod audio;
mod xbox;

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use kira::command::{CommandReader, CommandWriter, command_writer_and_reader};

#[derive(Clone, Copy, Debug)]
pub struct Pad {
    /// LX, LY, RX, RY in -1..1 with positive Y up. No deadzone applied.
    pub axes: [f32; 4],
    /// GIP bits 2..15: Menu, View, A, B, X, Y, Up, Down, Left, Right, LB, RB, L3, R3.
    pub buttons: u16,
    /// Host time immediately after the USB read, not time of physical movement.
    pub sampled_at: Instant,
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
    reports: RefCell<CommandReader<Option<Pad>>>,
    latest: Cell<Option<Pad>>,
    sound: RefCell<CommandWriter<audio::Mix>>,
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
            latest: Cell::new(None),
            sound: RefCell::new(sound),
            workers,
        }
    }

    /// Retain the last report when idle. Always expose at least one disconnected
    /// frame for disarming, even if a reconnect happened during a pause.
    #[must_use]
    pub fn pad(&self) -> Option<Pad> {
        if self.shared.disconnected.swap(false, Ordering::Acquire) {
            self.latest.set(None);
            return None;
        }
        if let Some(report) = self.reports.borrow_mut().read() {
            self.latest.set(report);
        }
        self.latest.get()
    }

    /// Consume rising edges since the last call, including taps shorter than a frame.
    #[must_use]
    pub fn presses(&self) -> u16 {
        self.shared.presses.swap(0, Ordering::Relaxed)
    }

    /// Request a brief impact pulse, with normalized strength. Only the USB worker writes.
    pub fn rumble(&self, strength: f32) {
        if self.latest.get().is_some() && strength.is_finite() {
            self.shared
                .rumble
                .store(strength.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        }
    }

    /// Motor order is front left, front right, rear left, rear right. Volumes are linear 0..1.
    pub fn sound(
        &self,
        rpm: [f32; 4],
        speed_mps: f32,
        motor_volume: f32,
        wind_volume: f32,
        third_person: bool,
    ) {
        self.sound.borrow_mut().write(audio::Mix::new(
            rpm,
            speed_mps,
            motor_volume,
            wind_volume,
            third_person,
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
