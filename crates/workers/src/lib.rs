//! Blocking device reads, asset preparation and audio setup belong here.
//! Publish the latest complete sample instead of queueing obsolete control input.

pub mod assets;
#[cfg(any(feature = "lighting", feature = "studio", test))]
mod atomic_file;
#[cfg(feature = "lighting")]
pub mod bake;
#[cfg(feature = "lighting")]
mod frame;
#[cfg(feature = "lighting")]
pub use frame::FrameWorker;
#[cfg(feature = "native")]
mod devices;
#[cfg(feature = "native")]
pub use devices::{
    Ambient, AudioMix, AudioReport, ContactSound, ControllerOwner, Devices, Finish, Pad, Playback,
    Reflection, SoundField, check_output, write_audio, write_audio_stream,
};

use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Default)]
pub struct Sticks(AtomicU64);

impl Sticks {
    /// USB worker only. Xbox One 045e:02dd reports pack LX, LY, RX, RY at byte 10.
    /// Ignore short packets and unrelated GIP messages without disturbing the last sample.
    #[must_use]
    pub fn publish_xbox(&self, packet: &[u8]) -> bool {
        let [0x20, _, _, length, ..] = packet else {
            return false;
        };
        if *length < 14 || packet.len() < usize::from(*length) + 4 {
            return false;
        }
        let Some(bytes) = packet.get(10..18).and_then(|bytes| bytes.try_into().ok()) else {
            return false;
        };

        // This single word is the entire payload. No other memory is published.
        self.0.store(u64::from_le_bytes(bytes), Ordering::Relaxed);
        true
    }

    /// Raw axes only. Connection status and arming are separate from stick position.
    #[must_use]
    pub fn latest(&self) -> [i16; 4] {
        let [a, b, c, d, e, f, g, h] = self.0.load(Ordering::Relaxed).to_le_bytes();
        [[a, b], [c, d], [e, f], [g, h]].map(i16::from_le_bytes)
    }
}

/// Startup probe for the optional native stack. No USB or audio device is opened.
#[cfg(feature = "native")]
pub fn probe_native() -> Result<(u16, u16, u16), &'static str> {
    let asset = gltf::Gltf::from_slice(br#"{"asset":{"version":"2.0"}}"#)
        .map_err(|_| "glTF initialization failed")?;
    if asset.meshes().count() != 0 || !rapier3d::prelude::RigidBodySet::new().is_empty() {
        return Err("expected an empty scene");
    }
    if kira::Frame::from_mono(0.) != kira::Frame::ZERO {
        return Err("expected silent stereo output");
    }
    let usb = rusb::version();
    Ok((usb.major(), usb.minor(), usb.micro()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(feature = "native", feature = "studio"))]
    #[test]
    fn incomplete_capture_leaves_the_previous_image_intact()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("frottle-png-{}", std::process::id()));
        let path = root.join("afternoon/harbour.png");
        let name = path.to_str().ok_or("invalid temporary path")?;
        write_capture(name, 1, 1, &[64, 128, 32, 255])?;
        let first = std::fs::read(&path)?;
        assert!(write_capture(name, 1, 1, &[0; 3]).is_err());
        let next = std::fs::read(&path)?;
        std::fs::remove_dir_all(root)?;
        assert_eq!(next, first);
        Ok(())
    }

    #[test]
    fn reads_latest_whole_report_and_ignores_truncation() {
        let sticks = Sticks::default();
        assert!(sticks.publish_xbox(&[32, 0, 0, 14, 0, 0, 0, 0, 0, 0, 1, 0, 2, 0, 3, 0, 4, 0]));
        let packet = [
            32, 0, 1, 14, 0, 0, 0, 0, 0, 0, 0, 128, 255, 127, 255, 255, 0, 0,
        ];
        assert!(sticks.publish_xbox(&packet));
        assert!(!sticks.publish_xbox(&[3; 18]));
        assert!(!sticks.publish_xbox(&[32, 0, 1, 14]));
        assert_eq!(sticks.latest(), [i16::MIN, i16::MAX, -1, 0]);
    }
}

#[cfg(feature = "native")]
mod timings;
#[cfg(feature = "native")]
pub use timings::FrameTimings;

#[cfg(feature = "native")]
mod storage;
#[cfg(feature = "native")]
pub use storage::{Store, hud_font, read_flight_track, write_flight_report, write_samples};

#[cfg(feature = "studio")]
pub mod studio;

/// Publish a complete offline report or raw texture export in one rename.
#[cfg(feature = "lighting")]
pub fn write_report(path: impl AsRef<std::path::Path>, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    crate::atomic_file::replace(path, |file| file.write_all(data))
}

#[cfg(any(feature = "studio", feature = "native"))]
pub fn write_capture(
    name: &str,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    let path = std::path::Path::new(name);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    atomic_file::replace(path, |file| {
        let mut png = png::Encoder::new(file, width, height);
        png.set_color(png::ColorType::Rgba);
        png.set_compression(png::Compression::Fastest);
        let mut writer = png.write_header()?;
        writer.write_image_data(rgba)?;
        writer.finish()?;
        Ok(())
    })?;
    Ok(())
}

/// Offscreen rehearsals may stream raw RGBA frames to a video encoder.
#[cfg(feature = "native")]
pub fn write_frame(rgba: &[u8]) -> std::io::Result<()> {
    use std::io::{IsTerminal, Write};
    let mut stream = std::io::stdout().lock();
    if stream.is_terminal() {
        return Err(std::io::Error::other(
            "Pipe raw RGBA frames to a video encoder",
        ));
    }
    stream.write_all(rgba)
}

#[cfg(feature = "native")]
pub mod recording;
