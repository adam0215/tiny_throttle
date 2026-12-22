use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use kira::command::CommandWriter;
use rusb::{Direction, Error, TransferType};

use super::{Pad, Shared};
use crate::Sticks;

const XBOX_ONE: (u16, u16) = (0x045e, 0x02dd);
const POWER_ON: [u8; 5] = [0x05, 0x20, 0x01, 0x01, 0x00];
const POLL: Duration = Duration::from_millis(12);

pub(super) fn run(shared: &Shared, reports: CommandWriter<Option<Pad>>) {
    let mut input = Input {
        shared,
        reports,
        held: None,
    };
    while !shared.stop.load(Ordering::Acquire) {
        let result = read_usb(&mut input);
        if input.held.is_some() {
            input.disconnect();
            if let Err(error) = result {
                eprintln!("Xbox USB disconnected: {error}");
            }
        }
        thread::park_timeout(Duration::from_millis(750));
    }
}

struct Input<'a> {
    shared: &'a Shared,
    reports: CommandWriter<Option<Pad>>,
    held: Option<u16>,
}

impl Input<'_> {
    fn publish(&mut self, packet: &[u8], now: Instant) {
        let Some(report) = decode(packet, now) else {
            return;
        };
        // Held controls on startup or reconnect are a baseline, never a new press.
        if let Some(held) = self.held.replace(report.buttons) {
            self.shared
                .presses
                .fetch_or(report.buttons & !held, Ordering::Relaxed);
        }
        self.reports.write(Some(report));
    }

    fn disconnect(&mut self) {
        self.held = None;
        self.reports.write(None);
        self.shared.presses.store(0, Ordering::Relaxed);
        self.shared.disconnected.store(true, Ordering::Release);
    }
}

fn read_usb(pad: &mut Input<'_>) -> rusb::Result<()> {
    let shared = pad.shared;
    let device = rusb::open_device_with_vid_pid(XBOX_ONE.0, XBOX_ONE.1).ok_or(Error::NoDevice)?;
    let config = device.device().config_descriptor(0)?;
    if device.active_configuration()? != config.number() {
        device.set_active_configuration(config.number())?;
    }

    let interface = config
        .interfaces()
        .flat_map(|i| i.descriptors())
        .find(|i| i.interface_number() == 0 && i.sub_class_code() == 0x47)
        .ok_or(Error::NotFound)?;
    let endpoint = |direction| {
        interface
            .endpoint_descriptors()
            .find(|e| e.transfer_type() == TransferType::Interrupt && e.direction() == direction)
            .map(|e| e.address())
            .ok_or(Error::NotFound)
    };
    let input = endpoint(Direction::In)?;
    let output = endpoint(Direction::Out)?;
    device.claim_interface(interface.interface_number())?;
    device.write_interrupt(output, &POWER_ON, Duration::from_millis(250))?;

    shared.rumble.store(0, Ordering::Relaxed);
    let mut packet = [0; 64];
    let mut sequence = 2_u8;
    while !shared.stop.load(Ordering::Acquire) {
        match device.read_interrupt(input, &mut packet, POLL) {
            Ok(len) => pad.publish(packet.get(..len).ok_or(Error::Overflow)?, Instant::now()),
            Err(Error::Timeout | Error::Interrupted) => {}
            Err(error) => return Err(error),
        }
        let strength = f32::from_bits(shared.rumble.swap(0, Ordering::Relaxed));
        if strength > 0.0 {
            // Unsupported feedback must never disconnect a working controller.
            let _ = device.write_interrupt(output, &pulse(strength, sequence), POLL);
            sequence = sequence.wrapping_add(1).max(1);
        }
    }
    Ok(())
}

fn decode(packet: &[u8], sampled_at: Instant) -> Option<Pad> {
    let [_, _, _, _, low, high, ..] = packet else {
        return None;
    };
    let sticks = Sticks::default();
    sticks.publish_xbox(packet).then(|| Pad {
        axes: sticks
            .latest()
            .map(|n| f32::from(n) / if n < 0 { 32768.0 } else { 32767.0 }),
        buttons: u16::from_le_bytes([*low, *high]),
        sampled_at,
    })
}

fn pulse(strength: f32, sequence: u8) -> [u8; 13] {
    // Xbox GIP wired rumble. Grip motors only, finite duration, no repeats.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "GIP amplitude fits 0..=100"
    )]
    let power = (strength.clamp(0.0, 1.0) * 100.0).round() as u8;
    [
        0x09,
        0,
        sequence,
        9,
        0,
        0x0f,
        0,
        0,
        power,
        power / 2,
        8,
        0,
        0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Devices;
    use kira::command::command_writer_and_reader;
    use std::sync::Arc;

    fn packet(buttons: u16) -> [u8; 18] {
        let [lo, hi] = buttons.to_le_bytes();
        [
            32, 0, 0, 14, lo, hi, 0, 0, 0, 0, 0, 128, 255, 127, 0, 0, 0, 64,
        ]
    }

    #[test]
    fn short_taps_survive_a_frame_but_not_disconnect() -> Result<(), &'static str> {
        let shared = Arc::new(Shared::default());
        let (reports, reader) = command_writer_and_reader();
        let host = Devices {
            shared: shared.clone(),
            reports: reader.into(),
            latest: None.into(),
            sound: command_writer_and_reader().0.into(),
            workers: [None, None],
        };
        let mut input = Input {
            shared: &shared,
            reports,
            held: None,
        };
        let now = Instant::now();
        input.publish(&packet(0), now);
        input.publish(&packet(0x410), now);
        input.publish(&packet(0), now);
        input.publish(&[32, 0, 0, 14, 255, 255], now);
        let sample = host.pad().ok_or("missing latest report")?;
        assert_eq!(sample.buttons, 0);
        assert_eq!(sample.sampled_at, now);
        let [x, y, rx, ry] = sample.axes;
        assert_eq!([x, y, rx], [-1.0, 1.0, 0.0]);
        assert!((ry - 0.5).abs() < 0.0001);
        assert_eq!(host.presses(), 0x410);
        assert_eq!(host.presses(), 0);

        input.publish(&packet(0x40), now);
        input.disconnect();
        input.publish(&packet(0x10), now);
        assert!(host.pad().is_none());
        assert_eq!(host.pad().map(|p| p.buttons), Some(0x10));
        assert_eq!(host.presses(), 0);
        assert_eq!(shared.rumble.load(Ordering::Relaxed), 0);
        assert_eq!(pulse(2.0, 5), [9, 0, 5, 9, 0, 15, 0, 0, 100, 50, 8, 0, 0]);
        Ok(())
    }
}
