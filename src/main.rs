#[cfg(feature = "native")]
mod hud;
#[cfg(feature = "native")]
type Error = Box<dyn std::error::Error>;
#[cfg(feature = "native")]
mod camera;
#[cfg(feature = "native")]
mod controls;
#[cfg(feature = "native")]
mod menu;
#[cfg(feature = "native")]
mod metrics;
#[cfg(feature = "native")]
mod notes;
#[cfg(feature = "native")]
mod session;
#[cfg(feature = "native")]
use tiny_throttle::world;

#[cfg(all(
    feature = "native",
    not(all(target_os = "macos", target_arch = "aarch64"))
))]
compile_error!(
    "The native game requires an Apple Silicon Mac. Use cargo lab check for headless development."
);

use frottle_frame::{Bounds, Instance, InstanceId};
use std::time::Duration;

#[cfg(feature = "native")]
mod host;
#[cfg(feature = "native")]
mod rehearsal;

#[cfg(feature = "native")]
const HELP: &str = "Tiny Throttle

Run tiny_throttle without arguments to fly. Set TT_WORLD to blueprint,
varvet, appelbacken, skaret or koket to select a rehearsal location.
TT_PREVIEW=1 renders smaller stills. TT_GALLERY_DIR sets the gallery folder.

  --smoke                        Check flight, input and visibility
  --check-assets                 Validate embedded resources and print SHA-256 hashes
  --gpu-test                     Compile the shaders and verify MSAA after resizing
  --window-test                  Fly 180 frames with temporary settings
  --audio-test [SECONDS]         Measure the audio queue with silent output
  --check-views [all|reflection|wake|maps|daylight|hud|switch|alignment|lab] [WORLD]
  --check-views maps WORLD SHOT
  --gallery [SHOT,...]            Render named cameras
  --stability [SHOT]             Check subpixel shifts, yaw and roll
  --sequence [TRACK]             Render a camera track
  --capture [motion [DRONE]|sticks|wake|reflection|PASS]
  --workshop [motion|bench|replay]
  --review FOLDER SECONDS
  --trailer WIDTH DETAIL [radio|-] [full]
  --listen [SHOT|whoop|airflow|doorway|contacts|trailer]
  --bake [quick|final] [AZIMUTH ELEVATION]
  --bench [PASS]                 Measure complete frames, including the GPU
  --profile [PASS]               Time cumulative passes
  --profile-water SHOT";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(feature = "native")]
    match std::env::args().nth(1).as_deref() {
        Some("-h" | "--help") => {
            println!("{HELP}");
            return Ok(());
        }
        Some("--smoke") => {}
        Some("--check-assets") => return world::inventory()?.print().map_err(Into::into),
        Some("--listen") => return rehearsal::listen::run(),
        Some("--audio-test") => return rehearsal::audio_test(),
        Some("--check-views") => return rehearsal::checks::run(),
        Some("--gallery") => return rehearsal::locations::gallery(),
        Some("--stability") => return rehearsal::stability::run(),
        Some("--sequence") => return rehearsal::stability::sequence::run(),
        Some("--trailer") => return video(rehearsal::trailer::run()),
        Some("--review") => return rehearsal::review::run(),
        Some("--workshop") => return video(rehearsal::workshop::run()),
        Some("--capture") => return video(rehearsal::run(false)),
        Some("--bake") => return rehearsal::prewarm(),
        Some("--bench") => return rehearsal::run(true),
        Some("--profile") => return rehearsal::profile::run(),
        Some("--profile-water") => return rehearsal::profile::water::run(),
        Some("--gpu-test") => return tiny_throttle::readback::gpu_test(),
        Some("--window-test") => return host::play(true),
        None => return host::play(false),
        Some(arg) => {
            return Err(format!("Unknown command {arg:?}. Run tiny_throttle --help.").into());
        }
    }
    smoke().map_err(Into::into)
}

/// An encoder may request just the first few frames and close its input.
#[cfg(feature = "native")]
fn video(result: Result<(), Error>) -> Result<(), Error> {
    match result {
        Err(e)
            if e.downcast_ref::<std::io::Error>()
                .is_some_and(|io| io.kind() == std::io::ErrorKind::BrokenPipe) =>
        {
            Ok(())
        }
        other => other,
    }
}

#[cfg(feature = "native")]
#[test]
fn an_encoder_can_stop_early_but_output_errors_still_fail() {
    use std::io::{Error, ErrorKind};
    assert!(video(Err(Error::from(ErrorKind::BrokenPipe).into())).is_ok());
    assert!(video(Err(Error::from(ErrorKind::WriteZero).into())).is_err());
    assert!(video(Err("invalid camera".into())).is_err());
}

fn smoke() -> Result<(), &'static str> {
    let ticks = frottle_flight::Clock::default().advance(Duration::from_secs(1) / 60);
    let sticks = frottle_workers::Sticks::default();
    let menu = frottle_overlay::Overlay::default();

    let bounds = Bounds::new([-1.; 3], [1.; 3]).ok_or("invalid bounds")?;
    let scene = [Instance {
        id: InstanceId(1),
        bounds,
    }];
    let mut buffer = [InstanceId::default(); 1];
    let ids = frottle_frame::visible(bounds, &scene, &mut buffer).map_err(|_| "frame overflow")?;

    println!(
        "Tiny Throttle · synthetic frame · {} steps · {} visible · menu {} · sticks {:?}",
        ticks.count(),
        ids.len(),
        menu.draw(|| "on").unwrap_or("off"),
        sticks.latest()
    );

    #[cfg(feature = "native")]
    {
        const {
            assert!(
                wgpu::Instance::enabled_backend_features().bits() == wgpu::Backends::METAL.bits()
            )
        };
        let usb = frottle_workers::probe_native()?;
        println!(
            "SDL {} · wgpu Metal · libusb {}.{}.{}",
            sdl3::version::version(),
            usb.0,
            usb.1,
            usb.2
        );
    }
    Ok(())
}
