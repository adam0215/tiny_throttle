//! Reproducible, HUD-free art checks. Render through the same pipeline as flight.
use crate::world::{StudioSettings, View, World};
use glam::{Mat4, Vec3, camera::rh::view};

#[cfg_attr(
    test,
    test,
    ignore = "requires Metal and writes reference frames in target/"
)]
pub fn capture_lab() -> Result<(), Box<dyn std::error::Error>> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let (width, height) = (1600, 900);
    let mut world = World::new(&device, &queue, format, width, height);
    crate::readback::check_resize(&mut world, &instance, &device, &queue, format)?;
    world.resize(&device, width, height);
    let texture = crate::readback::target(&device, format, [width, height]);
    let target = texture.create_view(&Default::default());
    for (name, position, aim, vfov) in [
        ("launch", [1., 0.6, 1.35], [13., 0., 2.8], 1.08),
        ("detail", [10.95, 3.54, 0.87], [12., 4.18, 0.83], 1.12),
        ("structure", [0., 14., 2.7], [15., 22., 5.2], 1.16),
        ("roofs", [-4., -7., 22.], [27., -3., 6.], 1.05),
    ] {
        let eye = Vec3::from_array(position);
        let camera = View {
            eye,
            showcase: false,
            fpv: true,
            vp: View::projection(vfov, 16. / 9.) * view::look_at_mat4(eye, aim.into(), Vec3::Z),
            body: Mat4::from_translation(eye - Vec3::X),
            time: 0.,
            rpm: [0.; 4],
            drone: Default::default(),
            airflow: [0.; 3],
            wind: [0.; 2],
            phase: None,
            splash: None,
        };
        let render = |world: &World| {
            let mut encoder = device.create_command_encoder(&Default::default());
            world.draw(&queue, &mut encoder, &target, &camera);
            queue.submit([encoder.finish()]);
            crate::readback::rgba(&instance, &device, &queue, &texture)
        };
        let image = render(&world)?;
        if name == "launch" {
            let defaults = StudioSettings::default();
            world.set_studio(StudioSettings {
                stochastic: !defaults.stochastic,
                ..defaults
            });
            let alternate = render(&world)?;
            let peak = image
                .iter()
                .zip(alternate)
                .map(|(a, b)| a.abs_diff(b))
                .max()
                .unwrap_or_default();
            crate::readback::verify(
                (1..=12).contains(&peak),
                format!("runway light A/B peak {peak}/255"),
            )?;
            world.set_studio(defaults);
            crate::readback::verify(
                render(&world)? == image,
                "The original runway light did not return",
            )?;
            eprintln!("Blueprint · runway light difference {peak}/255 · restored all bytes");
        }
        crate::readback::check_image(&format!("target/lab-{name}.png"), width, height, &image)?;
    }
    let night = crate::world::TimeOfDay::new(0.).ok_or("invalid hour")?;
    let accepted = world.set_studio(StudioSettings::default().at_time(night));
    crate::readback::verify(
        !accepted && world.time().is_none(),
        "A manual bake accepted clock-only settings",
    )
}
