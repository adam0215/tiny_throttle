//! Keep the camera and clock fixed. Isolate rotor loading and the travelling wind field.
use super::{Error, FORMAT, HEIGHT, Mat4, Place, Renderer, Vec3, WIDTH, locations, target};

fn changes<'a>(a: &'a [u8], b: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    a.as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .enumerate()
        .filter_map(|(i, (l, r))| (l != r).then_some(i))
}

#[test]
#[ignore = "requires Metal"]
fn rotor_wake_tracks_the_receiver_and_stops_out_of_reach() -> Result<(), Error> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    for (place, name) in [(Place::Appelbacken, "grass"), (Place::Skaret, "splash")] {
        let (r, mut world) =
            Renderer::offscreen(&adapter, FORMAT, [WIDTH, HEIGHT], place.lighting())?;
        // Omit both the airframe and its shadow pass to isolate the receiver.
        world.set_profile_mask(3);
        let texture = target(&r.device);
        let view = texture.create_view(&Default::default());
        let shot = *place
            .shots()
            .iter()
            .find(|shot| shot.0 == name)
            .ok_or("missing view")?;
        let mut point = Vec3::from_array(shot.2);
        if place == Place::Appelbacken {
            point = Vec3::new(-125.4, 57.1, 0.);
            let terrain = world.course().terrain.ok_or("missing meadow")?;
            point.z = terrain.sample(point.x, point.y).0;
        }
        // Frame the entire footprint plus unperturbed ground on both sides.
        // The named splash view is otherwise so tight that the footprint fills it.
        let eye = point + Vec3::new(-2.2, -1.6, 3.5);
        let scene = (name, eye.to_array(), point.to_array(), 0.91);
        let view_at = |height, rpm, attitude, wind| -> Result<Vec<u8>, Error> {
            let mut camera = locations::camera(scene, 4.);
            camera.body = Mat4::from_translation(point + Vec3::Z * height) * attitude;
            camera.rpm = [rpm; 4];
            camera.wind = wind;
            let mut encoder = r.device.create_command_encoder(&Default::default());
            world.draw(&r.queue, &mut encoder, &view, &camera);
            r.queue.submit([encoder.finish()]);
            tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &texture)
        };
        let render = |height, rpm| view_at(height, rpm, Mat4::IDENTITY, [0.; 2]);
        let changed = |a: &[u8], b: &[u8]| changes(a, b).count();
        let idle = render(0.35, 0.)?;
        let wake = render(0.35, 24_000.)?;
        let pixels = changed(&idle, &wake);
        eprintln!("{} · {pixels} pixels responding to downwash", place.name());
        assert!((20..(WIDTH * HEIGHT / 3) as usize).contains(&pixels));
        assert_eq!(changed(&wake, &render(0.35, 24_000.)?), 0);
        assert_eq!(changed(&idle, &render(0.35, 0.)?), 0);
        assert_eq!(changed(&render(2., 0.)?, &render(2., 24_000.)?), 0);

        if place == Place::Appelbacken {
            let gust = |speed| view_at(0.35, 0., Mat4::IDENTITY, [speed, 0.]);
            let east = gust(7.)?;
            let west = gust(-7.)?;
            assert!(changed(&east, &idle) > 500);
            assert!(changed(&east, &west) > 500);
            assert_eq!(changed(&east, &gust(7.)?), 0);
        }

        // Roll about the sightline's horizontal projection. The thrust tilts
        // right under a positive roll, so the wake must move to screen left.
        if place == Place::Skaret {
            let axis = (point - eye).with_z(0.).normalize();
            let centroid = |roll| -> Result<f32, Error> {
                let tilt = Mat4::from_axis_angle(axis, roll);
                let image = view_at(0.35, 24_000., tilt, [0.; 2])?;
                let mut sum = 0_u64;
                let mut count = 0_u32;
                for i in changes(&idle, &image) {
                    sum += (i % WIDTH as usize) as u64;
                    count += 1;
                }
                Ok(sum as f32 / count.max(1) as f32)
            };
            let left = centroid(0.73)?;
            let right = centroid(-0.73)?;
            assert!(left > 0. && right - left > WIDTH as f32 * 0.04);
        }
    }
    Ok(())
}
