//! Pair three draws of the exact same sea state and camera. Each mode
//! occupies every slot twice per cycle, with both orders of the other modes.
use super::super::{
    Error, FORMAT, HEIGHT, Renderer, SAMPLES, STEP, WARMUP, WIDTH, gpu_ready, locations, target,
};
use crate::world::{Place, StudioSettings, View};
use glam::Mat4;
use std::time::Instant;

const ORDER: [[usize; 3]; 6] = [
    [0, 1, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
    [0, 2, 1],
    [1, 0, 2],
];

pub(crate) fn run() -> Result<(), Error> {
    let settings = locations::environment()?;
    let place = settings.place;
    if place == Place::Blueprint || settings.reflection == 0 || settings.debug != 0 {
        return Err("Choose a water location with reflections on and debug off".into());
    }
    let mut args = std::env::args().skip(2);
    let name = args.next().ok_or("Specify a gallery shot")?;
    if args.next().is_some() {
        return Err("Use --profile-water SHOT".into());
    }
    let shot = locations::shot(place, &name)?;
    let startup = Instant::now();
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (r, mut world) = Renderer::offscreen(&adapter, FORMAT, [WIDTH, HEIGHT], settings)?;
    let image = target(&r.device);
    let output = image.create_view(&Default::default());
    let projection = View::projection(shot.3, WIDTH as f32 / HEIGHT as f32);
    let inverse = projection.inverse();
    let mut samples: [Vec<u64>; 3] = std::array::from_fn(|_| Vec::with_capacity(SAMPLES));
    gpu_ready(&instance, &r.queue, startup);

    for (frame, order) in ORDER.into_iter().cycle().take(WARMUP + SAMPLES).enumerate() {
        let time = frame as f32 * STEP.as_secs_f32();
        let mut view = locations::camera(shot, 4. + time);
        let bank = Mat4::from_rotation_z(0.12 * (time * 2.7).sin());
        view.vp = projection * bank * inverse * view.vp;
        for mode in order {
            let trace = samples.get_mut(mode).ok_or("Unknown water mode")?;
            world.set_studio(StudioSettings {
                water_quality: u32::try_from(mode)?,
                ..settings
            });
            let start = Instant::now();
            let mut encoder = r.device.create_command_encoder(&Default::default());
            world.draw(&r.queue, &mut encoder, &output, &view);
            r.queue.submit([encoder.finish()]);
            instance.poll_all(true);
            if frame >= WARMUP {
                trace.push(u64::try_from(start.elapsed().as_nanos())?);
            }
        }
    }

    for (mode, frames) in ["flat", "optics", "planar"].into_iter().zip(samples) {
        if frames.len() != SAMPLES {
            return Err("Incomplete paired water profile".into());
        }
        let path = format!("target/{}-{name}-{mode}.json", place.slug());
        frottle_workers::write_samples(&path, &frames)?;
        let mut ms: Vec<_> = frames.iter().map(|&n| n as f64 / 1e6).collect();
        let (mean, p95) = super::summary(&mut ms).ok_or("Empty water profile")?;
        println!("{path}  {SAMPLES} scenery draws  mean {mean:.3} ms  p95 {p95:.3} ms");
    }
    Ok(())
}
