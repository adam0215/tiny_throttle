//! A hardware-independent smoke test until the window host is ready.
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
compile_error!("Tiny Throttle targets Apple Silicon Macs.");

use std::time::Duration;
use tt_frame::{Bounds, Instance, InstanceId};

fn main() -> Result<(), &'static str> {
    let ticks = tt_flight::Clock::default().advance(Duration::from_secs(1) / 60);
    let sticks = tt_workers::Sticks::default();
    let menu = tt_overlay::Overlay::default();

    let bounds = Bounds::new([-1.; 3], [1.; 3]).ok_or("invalid bounds")?;
    let scene = [Instance {
        id: InstanceId(1),
        bounds,
    }];
    let mut buffer = [InstanceId::default(); 1];
    let ids = tt_frame::visible(bounds, &scene, &mut buffer).map_err(|_| "frame overflow")?;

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
        let usb = tt_workers::probe_native()?;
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
