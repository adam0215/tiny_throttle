//! Keep synthesis off the device callback. A pull wakes the producer, which
//! reads the latest complete mix and fills just enough for the next period.
mod output;
mod queue;

use super::{Mix, Shared, Synth};
use kira::{
    Frame,
    command::{CommandReader, command_writer_and_reader},
};
use output::Output;
use queue::Buffering;
use std::io;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

const BLOCK: usize = 256;
const POLL: Duration = Duration::from_millis(25);

// Core Audio schedules its own callback. The separate producer also has a
// deadline, but only while mixing, never during device setup or reconnect.
#[cfg(target_os = "macos")]
struct Deadline(Option<audio_thread_priority::RtPriorityHandle>);

#[cfg(target_os = "macos")]
impl Deadline {
    fn for_output(out: &Output) -> Self {
        Self(
            audio_thread_priority::promote_current_thread_to_real_time(out.period(), out.rate).ok(),
        )
    }
}

#[cfg(target_os = "macos")]
impl Drop for Deadline {
    fn drop(&mut self) {
        if let Some(handle) = self.0.take() {
            let _ = audio_thread_priority::demote_current_thread_from_real_time(handle);
        }
    }
}

#[derive(Default, Debug)]
pub struct Playback {
    pub frames: u64,
    pub shortfalls: u64,
    pub overloads: u64,
    pub faults: u64,
    pub connected: bool,
    pub callbacks: u64,
    pub active: u64,
    pub changed: u64,
    pub longest_ns: u64,
}

impl Playback {
    pub fn check(&self) -> io::Result<()> {
        if self.connected
            && self.faults == 0
            && self.shortfalls == 0
            && self.active != 0
            && self.changed == 0
        {
            Ok(())
        } else {
            Err(io::Error::other(
                "Flight audio did not reach the output buffer intact",
            ))
        }
    }
}

struct Player {
    output: Output,
    queue: Buffering,
    last_check: Instant,
    callbacks: u64,
}

impl Player {
    fn open(monitor: bool) -> io::Result<Self> {
        let output = Output::open(monitor)?;
        Ok(Self {
            output,
            queue: Buffering::default(),
            last_check: Instant::now(),
            callbacks: 0,
        })
    }

    fn ready(&mut self, synth: &mut Synth) -> io::Result<bool> {
        let out = &self.output;
        if out.failed() {
            return Err(io::Error::other("Lost audio output"));
        }
        if self.last_check.elapsed() >= Duration::from_secs(1) {
            let count = out.callbacks();
            if count == self.callbacks {
                return Err(io::Error::other("No output callbacks for one second"));
            }
            self.last_check = Instant::now();
            self.callbacks = count;
        }
        let queued = out.queued();
        if self
            .queue
            .refresh(out.rate, out.period(), out.shortfalls(), queued)
        {
            synth.resume();
        }
        Ok(queued < self.queue.target())
    }

    fn push(&mut self, block: &[Frame; BLOCK]) -> io::Result<()> {
        self.output.send(block)?;
        self.queue.pushed();
        Ok(())
    }

    fn pump(&mut self, synth: &mut Synth, shared: &Shared) -> io::Result<()> {
        let mut block = [Frame::ZERO; BLOCK];
        let dt = 1. / self.output.rate as f32;
        #[cfg(target_os = "macos")]
        let _deadline = Deadline::for_output(&self.output);
        while !shared.stop.load(Ordering::Acquire) {
            if self.ready(synth)? {
                synth.render(&mut block, dt);
                self.push(&block)?;
            } else {
                thread::park_timeout(POLL);
            }
        }
        Ok(())
    }
}

pub(in crate::devices) fn run(
    shared: &Shared,
    changes: CommandReader<Mix>,
    monitor: bool,
) -> Playback {
    let mut synth = Synth::new(changes);
    let mut report = Playback::default();
    while !shared.stop.load(Ordering::Acquire) {
        if let Ok(mut player) = Player::open(monitor) {
            shared.audio_available.store(true, Ordering::Release);
            report.connected = player.pump(&mut synth, shared).is_ok();
            player.output.finish(&mut report);
            shared.audio_available.store(false, Ordering::Release);
            if report.connected {
                return report;
            }
        }
        report.faults += 1;
        synth.reset();
        synth.resume();
        synth.target = Mix::default();
        // Drain stale settings while disconnected. Shutdown can unpark us
        // immediately, even during the two-second reconnect delay.
        for _ in 0..40 {
            if shared.stop.load(Ordering::Acquire) {
                return report;
            }
            let _ = synth.changes.read();
            thread::park_timeout(Duration::from_millis(50));
        }
    }
    report
}

/// Run the game synthesizer at the device rate but send only silence.
pub fn check_output(seconds: u64, stall_ms: u64) -> io::Result<()> {
    if !(1..=600).contains(&seconds) || stall_ms > 1000 {
        return Err(io::Error::other(
            "Use --audio-test [1..600] and TT_AUDIO_STALL_MS=0..1000",
        ));
    }
    let (mut change, reader) = command_writer_and_reader();
    let mut synth = Synth::new(reader);
    let mix = Mix::new([18000.; 4], 0.9, 0.7, false, [0.11, 0.05]);
    let mut block = [Frame::ZERO; BLOCK];
    let mut player = Player::open(false)?;
    let dt = 1. / player.output.rate as f32;
    let mut low = player.output.queued();
    let mut peak = 0_f32;
    let mut longest = Duration::ZERO;
    let mut render = Duration::ZERO;
    #[cfg(target_os = "macos")]
    let deadline = Deadline::for_output(&player.output);
    let start = Instant::now();
    let mut last = start;
    let mut next = start + Duration::from_millis(500);
    while start.elapsed() < Duration::from_secs(seconds) {
        let now = Instant::now();
        longest = longest.max(now - last);
        last = now;
        low = low.min(player.output.queued());
        if player.ready(&mut synth)? {
            change.write(mix);
            synth.render(&mut block, dt);
            render = render.max(now.elapsed());
            for frame in &block {
                peak = peak.max(frame.left.abs()).max(frame.right.abs());
            }
            player.push(&[Frame::ZERO; BLOCK])?;
        } else if stall_ms > 0 && now >= next {
            next = now + Duration::from_millis(500);
            thread::sleep(Duration::from_millis(stall_ms));
        } else {
            thread::park_timeout(POLL);
        }
    }
    #[cfg(target_os = "macos")]
    {
        let scheduled = deadline.0.is_some();
        drop(deadline);
        eprintln!("Real-time producer {scheduled}");
    }
    let mut report = Playback::default();
    let rate = player.output.rate;
    let period = player.output.period();
    let target = player.queue.target();
    player.output.finish(&mut report);
    eprintln!(
        "Output {rate} Hz · period {period} · target {target} frames · {seconds} s · {} frames · {} shortfalls · {} driver overloads",
        report.frames, report.shortfalls, report.overloads
    );
    eprintln!(
        "Minimum queue {low} frames · longest interval {longest:?} · longest mix {render:?} · peak {peak}"
    );
    if report.shortfalls != 0 || report.frames == 0 || peak <= 0. || !peak.is_finite() {
        return Err(io::Error::other("Audio continuity check failed"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "opens the default output and sends only silence"]
    fn silent_output_delivers_whole_periods() -> io::Result<()> {
        check_output(10, 0)
    }

    #[test]
    fn resume_retains_motor_phase_and_fades_the_current_sound_back_in() {
        let (mut change, reader) = command_writer_and_reader();
        let mut synth = Synth::new(reader);
        let mut block = [Frame::ZERO; BLOCK];
        change.write(Mix::new([18_000.; 4], 1., 0., false, [0.; 2]));
        for _ in 0..5 {
            synth.render(&mut block, 1. / 48_000.);
        }
        let phase = synth.phase;
        synth.resume();
        assert_eq!(synth.phase, phase);
        synth.render(&mut block, 1. / 48_000.);
        let [first, ..] = block;
        assert!(first.left.abs() < 0.003 && first.right.abs() < 0.003);
        assert!(block.iter().any(|f| f.left.abs() > 0.01));
    }
}
