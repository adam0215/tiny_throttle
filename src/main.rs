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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(feature = "native")]
    match std::env::args().nth(1).as_deref() {
        Some("--smoke") => {}
        Some("--listen") => return rehearsal::listen::run(),
        Some("--audio-test") => return rehearsal::audio_test(),
        Some("--check-views") => return rehearsal::maps::run(),
        Some("--gallery") => return rehearsal::locations::gallery(),
        Some("--stability") => return rehearsal::stability::run(),
        Some("--sequence") => return rehearsal::stability::sequence::run(),
        Some("--trailer") => return rehearsal::trailer::run(),
        Some("--review") => return rehearsal::review::run(),
        Some("--workshop") => return rehearsal::workshop::run(),
        Some("--capture") => return rehearsal::run(false),
        Some("--bake") => return rehearsal::prewarm(),
        Some("--bench") => return rehearsal::run(true),
        Some("--profile") => return rehearsal::profile::run(),
        Some("--profile-water") => return rehearsal::profile::water::run(),
        Some("--window-test") => return host::play(true),
        None => return host::play(false),
        Some(_) => {
            return Err("Use --smoke, --window-test, --check-views maps [WORLD [CAMERA]], --gallery [SHOT], --stability [SHOT], --sequence [TRACK], --listen [SHOT|whoop|airflow|doorway|contacts|trailer], --trailer WIDTH DETAIL [radio|-] [full], --capture [motion [DRONE]|sticks|wake|reflection|PASS], --workshop [motion|bench|replay], --review FOLDER SECONDS, --bake [quick|final] [AZIMUTH ELEVATION], --profile [PASS], --profile-water SHOT or --bench [PASS]".into());
        }
    }
    smoke().map_err(Into::into)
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
