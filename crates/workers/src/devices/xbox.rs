use std::cell::Cell;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use kira::command::CommandWriter;
use rusb::{Direction, Error, TransferType};

use super::{Pad, Report, Shared};
use crate::Sticks;

const XBOX_ONE: (u16, u16) = (0x045e, 0x02dd);
const POWER_ON: [u8; 5] = [0x05, 0x20, 0x01, 0x01, 0x00];
const POLL: Duration = Duration::from_millis(12);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner([u8; 32]);

impl Owner {
    fn new(name: &str) -> Self {
        let mut bytes = [0; 32];
        let name = name.split_at(name.floor_char_boundary(bytes.len())).0;
        if let Some(prefix) = bytes.get_mut(..name.len()) {
            prefix.copy_from_slice(name.as_bytes());
        }
        Self(bytes)
    }

    #[must_use]
    pub fn name(&self) -> &str {
        std::str::from_utf8(&self.0)
            .unwrap_or_default()
            .trim_end_matches('\0')
    }
}

// Read only the input interface. A client on the device or headset alone
// doesn't prevent us from reading the sticks.
fn interface_owner(registry: &str) -> Option<Owner> {
    registry.split("+-o ").find_map(|node| {
        let property = |key: &str| {
            node.lines().find_map(|line| {
                let (field, value) = line.split_once(" = ")?;
                (field.split('"').nth(1)? == key).then(|| value.trim_matches('"'))
            })
        };
        if !node.starts_with("IOUSBHostInterface@")
            || property("bInterfaceNumber")? != "0"
            || property("idVendor")?.parse::<u16>().ok()? != XBOX_ONE.0
            || property("idProduct")?.parse::<u16>().ok()? != XBOX_ONE.1
        {
            return None;
        }
        let (_, name) = property("UsbExclusiveOwner")?.split_once(", ")?;
        (!name.is_empty()).then(|| Owner::new(name))
    })
}

fn current_owner() -> Option<Owner> {
    let output = std::process::Command::new("/usr/sbin/ioreg")
        .args(["-r", "-n", "Controller", "-d", "2", "-l", "-w0"])
        .output()
        .ok()?;
    interface_owner(std::str::from_utf8(&output.stdout).ok()?)
}

pub(super) fn run(shared: &Shared, reports: CommandWriter<Report>) {
    let mut input = Input {
        shared,
        reports,
        held: None,
    };
    let mut previous = None;
    while !shared.stop.load(Ordering::Acquire) {
        let Err(error) = read_usb(&mut input) else {
            break;
        };
        if input.held.is_some() {
            input.disconnect();
            previous = None;
        }
        if previous != Some(error) && error != Error::NoDevice {
            eprintln!("Xbox USB: {error}");
        }
        previous = Some(error);
        if matches!(error, Error::Access | Error::Busy) {
            // A failed macOS interface claim can leave a USB client behind.
            // Wait for the owner to release it before trying another claim.
            let mut last = None;
            while !shared.stop.load(Ordering::Acquire)
                && let Some(owner) = current_owner()
            {
                if last != Some(owner) {
                    eprintln!("Xbox controller in use by {}", owner.name());
                    input.reports.write(Report::Busy(owner));
                    last = Some(owner);
                }
                thread::park_timeout(Duration::from_secs(2));
            }
            if last.is_some() {
                input.reports.write(Report::Offline);
                continue;
            }
        }
        thread::park_timeout(Duration::from_millis(750));
    }
}

struct Input<'a> {
    shared: &'a Shared,
    reports: CommandWriter<Report>,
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
        self.reports.write(Report::Sample(report));
    }

    fn disconnect(&mut self) {
        self.held = None;
        self.shared.rumble.store(0, Ordering::Relaxed);
        self.reports.write(Report::Offline);
        self.shared.presses.store(0, Ordering::Relaxed);
        self.shared.disconnected.store(true, Ordering::Release);
    }
}

fn read_usb(pad: &mut Input<'_>) -> rusb::Result<()> {
    let shared = pad.shared;
    let device = rusb::devices()?
        .iter()
        .find(|dev| {
            dev.device_descriptor()
                .is_ok_and(|d| (d.vendor_id(), d.product_id()) == XBOX_ONE)
        })
        .ok_or(Error::NoDevice)?
        .open()?;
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
        let [low, high, requested, _] = shared.rumble.swap(0, Ordering::Relaxed).to_le_bytes();
        if requested != 0 {
            // Unsupported feedback must never disconnect a working controller.
            let _ = device.write_interrupt(output, &pulse([low, high], sequence), POLL);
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
        axes: sticks.latest().map(super::axis),
        buttons: u16::from_le_bytes([*low, *high]),
        sampled_at,
    })
}

/// Keep continuous feedback below 25 USB writes per second. Impacts bypass
/// the limiter and own a full pulse so airflow cannot erase a contact.
pub(super) fn vibration(
    next: &Cell<Option<Instant>>,
    now: Instant,
    impact_mps: f32,
    friction: f32,
    [wash, brake]: [f32; 2],
    gain: f32,
) -> Option<[u8; 2]> {
    if !gain.is_finite() || gain <= 0. {
        return next.take().map(|_| [0; 2]);
    }
    let power = |value: f32| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "GIP amplitude fits 0..=100"
        )]
        let scaled = (value.clamp(0., 1.) * gain.min(1.) * 100.).round() as u8;
        scaled
    };
    if impact_mps >= 0.22 {
        let hit = power(0.20 + 0.80 * (impact_mps / 6.).sqrt());
        next.set(Some(now + Duration::from_millis(80)));
        return Some([hit, hit / 2]);
    }
    if next.get().is_some_and(|deadline| now < deadline) {
        return None;
    }
    // Braking loads the heavier grip motor. Wake loads the faster one.
    let [wash, brake] = [wash, brake].map(|level| super::feedback(level, super::FEEL_ONSET));
    let rub = super::feedback(friction, 0.06);
    let low = power(0.49 * brake + 0.09 * wash + 0.16 * rub);
    let high = power(0.51 * wash + 0.07 * brake + 0.37 * rub);
    if low == 0 && high == 0 {
        return None;
    }
    next.set(Some(now + Duration::from_millis(40)));
    Some([low, high])
}

fn pulse([low, high]: [u8; 2], sequence: u8) -> [u8; 13] {
    // Xbox GIP wired rumble. Grip motors only, finite duration, no repeats.
    [0x09, 0, sequence, 9, 0, 0x0f, 0, 0, low, high, 8, 0, 0]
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
    fn identifies_only_the_owner_of_the_xbox_input_interface() {
        let registry = r#"
        +-o Controller@01000000
            "UsbExclusiveOwner" = "pid 1, Unrelated"
          +-o IOUSBHostInterface@0
              "idProduct" = 733
              "UsbExclusiveOwner" = "pid 42, Example Browser"
              "bInterfaceNumber" = 0
              "idVendor" = 1118
          +-o IOUSBHostInterface@1
              "UsbExclusiveOwner" = "pid 2, Audio"
        "#;
        let owner = interface_owner(registry);
        assert_eq!(owner.as_ref().map(Owner::name), Some("Example Browser"));
        assert_eq!(interface_owner(&registry.replace("733", "734")), None);
        assert_eq!(interface_owner(&registry.replace("1118", "1119")), None);
        assert_eq!(
            interface_owner(&registry.replace("pid 42, Example Browser", "")),
            None
        );
    }

    #[test]
    fn short_taps_survive_a_frame_but_not_disconnect() -> Result<(), &'static str> {
        let shared = Arc::new(Shared::default());
        let (reports, reader) = command_writer_and_reader();
        let host = Devices {
            shared: shared.clone(),
            reports: reader.into(),
            latest: Report::Offline.into(),
            gamepads: Default::default(),
            next_pulse: Cell::default(),
            sound: command_writer_and_reader().0.into(),
            usb: None,
            speaker: None,
        };
        let mut input = Input {
            shared: &shared,
            reports,
            held: None,
        };
        let now = Instant::now();
        input
            .reports
            .write(Report::Busy(Owner::new("Example Browser")));
        assert!(host.pad().is_none());
        assert_eq!(
            host.controller_owner().as_ref().map(Owner::name),
            Some("Example Browser")
        );
        assert_eq!(host.presses(), 0);
        input.reports.write(Report::Offline);
        assert!(host.pad().is_none());
        assert_eq!(host.controller_owner(), None);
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

        // LB is bit 4 of the high button byte. A long hold has one edge.
        let mut bumper = packet(0);
        bumper[5] = 0x10;
        input.publish(&bumper, now);
        assert_eq!(host.presses(), 1 << 12);
        input.publish(&bumper, now);
        assert_eq!(host.pad().map(|p| p.buttons), Some(1 << 12));
        assert_eq!(host.presses(), 0);

        input.publish(&packet(0x40), now);
        input.disconnect();
        input.publish(&packet(0x10), now);
        assert!(host.pad().is_none());
        assert_eq!(host.pad().map(|p| p.buttons), Some(0x10));
        assert_eq!(host.presses(), 0);
        assert_eq!(shared.rumble.load(Ordering::Relaxed), 0);
        host.rumble(0., 0., [1., 0.], 0.5);
        assert!(shared.rumble.load(Ordering::Relaxed) != 0);
        host.silence();
        assert_eq!(
            shared.rumble.load(Ordering::Relaxed).to_le_bytes(),
            [0, 0, 1, 0]
        );
        assert_eq!(
            pulse([100, 50], 5),
            [9, 0, 5, 9, 0, 15, 0, 0, 100, 50, 8, 0, 0]
        );
        Ok(())
    }

    #[test]
    fn wake_braking_and_contact_drive_distinct_finite_pulses() {
        let start = Instant::now();
        let next = Cell::default();
        let sample = |ms, hit, flow, gain| {
            vibration(
                &next,
                start + Duration::from_millis(ms),
                hit,
                0.,
                flow,
                gain,
            )
        };
        assert_eq!(sample(0, 0., [0., 0.], 1.), None);
        let wash = sample(0, 0., [1., 0.], 1.);
        assert!(matches!(wash, Some([low, high]) if low < high));
        assert_eq!(sample(20, 0., [0., 1.], 1.), None);
        let brake = sample(40, 0., [0., 1.], 1.);
        assert!(matches!(brake, Some([low, high]) if low > high));
        assert_eq!(sample(43, 9., [1., 1.], 0.5), Some([50, 25]));
        assert_eq!(sample(110, 0., [1., 1.], 1.), None);
        assert_eq!(sample(111, 6., [1., 1.], 0.), Some([0; 2]));
        assert_eq!(sample(150, 6., [1., 1.], 0.), None);
        assert_eq!(sample(200, 0., [0.25, 0.], 0.5), None);
        assert!(matches!(
            sample(240, 0., [0.6; 2], 0.5),
            Some([6..=10, 6..=10])
        ));
        // Strong loads are felt before they become audible.
        assert!(matches!(
            sample(280, 0., [0.8, 0.], 0.5),
            Some([_, 17..=22])
        ));
        assert!(matches!(
            sample(320, 0., [0., 0.8], 0.5),
            Some([17..=22, _])
        ));
        assert!(matches!(
            sample(360, 0., [1.; 2], 0.5),
            Some([26..=30, 26..=30])
        ));
        assert_eq!(sample(410, 0.06, [0.; 2], 0.5), None);
        assert!(matches!(
            sample(420, 0.35, [0.; 2], 0.5),
            Some([18..=22, _])
        ));
        assert!(
            matches!(vibration(&next,start+Duration::from_millis(510),0.,0.74,[0.;2],0.5),Some([low,high]) if high > low && low>0)
        );
    }
}
