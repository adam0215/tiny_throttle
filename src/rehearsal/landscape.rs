//! Repeatable scenery stress passes. Keep these out of the standard
//! end-to-end flight budget, which also includes physics and instruments.
use super::profile::serial::Benchmark;
use super::{Error, HEIGHT, Renderer, SAMPLES, WARMUP, WIDTH, send_frame};
use crate::camera::{Camera, Pose, Rig};
use crate::host::FrameCommands;
use frottle_flight::{Course, Drone};
use glam::{Quat, Vec3};
use std::f32::consts::TAU;
use tiny_throttle::world::{Place, View, World, orchard_line};

type Path = fn(f32) -> Vec3;

fn line(name: &str) -> Option<(Place, Path)> {
    // Approach from the west like a pilot taking off on the quay.
    // The open container row frames the assembly hall as we exit.
    let route: Path = match name {
        "freight" => |t| {
            Vec3::new(
                -99.8 + 50. * t,
                1.37 + 0.94 * (TAU * t - 0.7).sin(),
                8.28 + 0.61 * (TAU * t).cos(),
            )
        },
        "reels" => |t| {
            Vec3::new(
                -85.8 + 16. * t,
                -6.57 + 0.91 * (TAU * t).cos(),
                8.1 + 0.44 * (TAU * t + 1.8).cos(),
            )
        },
        "tunnel" => |t| {
            Vec3::new(
                -154. + 54. * t,
                35. - 0.33 * (2. * TAU * t).sin(),
                8.275 + 0.421 * (TAU * t + 1.9).cos(),
            )
        },
        _ => return orchard_line(name).map(|path| (Place::Appelbacken, path)),
    };
    Some((Place::Varvet, route))
}

pub(super) struct Pass<'a> {
    name: &'a str,
    path: Path,
}

impl<'a> Pass<'a> {
    pub(super) fn named(name: &'a str, place: Place) -> Result<Self, Error> {
        let (world, path) = line(name).ok_or_else(|| format!("Unknown scenery pass {name}"))?;
        if world != place {
            return Err(format!("Set TT_WORLD={} for this pass", world.slug()).into());
        }
        Ok(Self { name, path })
    }

    pub(super) fn view(&self, rig: &mut Rig, course: Course<'_>, frame: usize) -> View {
        let t = frame as f32 / (WARMUP + SAMPLES) as f32;
        let dt = 1. / 70.;
        let path = self.path;
        // Smooth changes of slope across the heightfield's triangle edges.
        let position = (path(t - 0.012) + 2. * path(t) + path(t + 0.012)) * 0.25;
        let before = position - path(t - 0.041);
        let after = path(t + 0.041) - position;
        let forward = (before + after * 1.86).normalize();
        let (pan, fov) = match self.name {
            // Fly across the load face, keeping the near hardware in
            // view instead of looking down the length of an empty quay.
            "freight" => (0.77 + 0.38 * (TAU * t - 0.68).cos(), 78.),
            "reels" => (-1.29 + 0.79 * (t * std::f32::consts::PI).cos(), 75.),
            "underleaf" => (-0.12, 108.),
            "canopy" => (0.03, 103.),
            "upland" => (-0.13, 98.),
            "tunnel" => {
                let exit = ((t - 0.762) / 0.238).clamp(0., 1.);
                (-0.31 * exit * exit * (3. - 2. * exit), 91.)
            }
            _ => (0., 91.),
        };
        let yaw = forward.y.atan2(forward.x) + pan;
        let bend = before.truncate().angle_to(after.truncate());
        let chase = self.name == "willows";
        let camera = Camera {
            chase,
            tilt: 14.,
            boom: 8.,
            distance: 1.6,
            fov,
        };
        let pitch = match self.name {
            "upland" => 0.63 + 0.19 * (TAU * t).sin(),
            "harvest" => 0.13 - 0.52 * forward.z.asin(),
            "underleaf" => -0.48 - 0.36 * t,
            "canopy" => 0.16 - forward.z.asin(),
            _ => -forward.z.asin(),
        };
        let rotation = Quat::from_rotation_z(yaw)
            * Quat::from_rotation_y(pitch)
            * Quat::from_rotation_x((-1.12 * bend).clamp(-0.49, 0.49))
            * Quat::from_rotation_y(camera.tilt.to_radians());
        let pose = Pose { position, rotation };
        let aspect = WIDTH as f32 / HEIGHT as f32;
        let mut view = rig.view(camera, Drone::Freestyle, pose, course, aspect, dt);
        view.rpm = [18_500.; 4];
        view.wind = [1.71, -0.65];
        view.time = frame as f32 * dt;
        view
    }
}

pub(super) struct Take<'a> {
    pub instance: &'a wgpu::Instance,
    pub renderer: &'a Renderer,
    pub world: &'a World,
    pub target: &'a wgpu::Texture,
    pub video: bool,
    pub runs: usize,
}

impl Take<'_> {
    pub(super) fn fly(&self, pass: Pass<'_>, bench: Benchmark) -> Result<(), Error> {
        let mut rig = Rig::default();
        self.render(pass.name, bench, |frame| {
            if frame == 0 {
                rig = Rig::default();
            }
            Ok(pass.view(&mut rig, self.world.course(), frame))
        })
    }

    pub(super) fn render(
        &self,
        name: &str,
        mut bench: Benchmark,
        mut camera_at: impl FnMut(usize) -> Result<View, Error>,
    ) -> Result<(), Error> {
        let Self {
            instance,
            renderer,
            world,
            target,
            video,
            runs,
        } = *self;
        let view = target.create_view(&Default::default());
        for _ in 0..runs {
            for frame in 0..WARMUP + SAMPLES {
                if !video {
                    bench.release(frame);
                }
                let camera = camera_at(frame)?;
                let mut encoder = renderer.device.create_command_encoder(&Default::default());
                let shadow_first = {
                    let (pass, shadow) = renderer.draw_view(world, &mut encoder, &view, &camera);
                    drop(pass);
                    shadow
                };
                if video {
                    renderer.queue.submit([encoder.finish()]);
                    send_frame(instance, renderer, target)?;
                    continue;
                }
                let commands = FrameCommands {
                    encoder,
                    shadow_first,
                };
                bench.submit(instance, &renderer.queue, commands, frame >= WARMUP)?;
            }
        }
        if !video {
            let path = format!("target/{}-{}-frames", world.place().slug(), name);
            let count = bench.save(instance, &[&path])?;
            println!(
                "{count} scenery frames at {WIDTH}x{HEIGHT}, serial GPU completion. Run cargo lab budget {path}.json"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_throttle::world::TestSite;

    #[test]
    fn misspelling_a_pass_cannot_silently_run_the_standard_lap() {
        assert!(Pass::named("havrest", Place::Appelbacken).is_err());
        assert!(Pass::named("harvest", Place::Varvet).is_err());
        assert!(Pass::named("harvest", Place::Appelbacken).is_ok());
    }

    #[test]
    fn scenic_passes_fit_the_aircraft_and_camera_through_the_gaps() -> Result<(), Error> {
        for (world, names) in [
            (Place::Varvet, &["freight", "reels", "tunnel"][..]),
            (
                Place::Appelbacken,
                &[
                    "birches",
                    "ride",
                    "oats",
                    "willows",
                    "harvest",
                    "upland",
                    "canopy",
                    "underleaf",
                ][..],
            ),
        ] {
            let site = TestSite::for_place(world);
            for &name in names {
                let pass = Pass::named(name, world)?;
                let mut rig = Rig::default();
                let mut from = (pass.path)(0.);
                let course = site.course();
                for frame in 0..WARMUP + SAMPLES {
                    let view = pass.view(&mut rig, course, frame);
                    let to = view.body.w_axis.truncate();
                    if name == "willows" {
                        // This pass checks the aircraft and its mirror image
                        // together all the way through the bend at the bridge.
                        let reflected = to.with_z(2. * 10. - to.z);
                        let hit = view.vp.project_point3(reflected);
                        assert!(hit.z > 0. && hit.y.abs() < 0.90, "{frame} {hit:?}");
                    }
                    assert_eq!(
                        course.clearance(from.into(), to.into(), 0.14),
                        1.,
                        "{name} {frame} {to:?}"
                    );
                    assert_eq!(
                        course.clearance(to.into(), view.eye.into(), 0.018),
                        1.,
                        "{name} {frame}"
                    );
                    from = to;
                }
            }
        }
        Ok(())
    }
}
