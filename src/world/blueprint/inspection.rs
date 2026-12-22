//! Reproducible, HUD-free art checks. Render through the same pipeline as flight.
use crate::world::{View, World};
use glam::{
    Mat4, Vec3,
    camera::rh::{proj::directx, view},
};

#[test]
#[ignore = "requires Metal and writes reference frames in target/"]
fn capture_lab() -> Result<(), Box<dyn std::error::Error>> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let (width, height) = (1600, 900);
    let world = World::new(&device, &queue, format, width, height);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Precision Lab inspection"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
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
            vp: directx::perspective(vfov, 16. / 9., 0.007, 1200.)
                * view::look_at_mat4(eye, aim.into(), Vec3::Z),
            body: Mat4::from_translation(eye - Vec3::X),
            time: 0.,
            rpm: [0.; 4],
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        world.draw(&queue, &mut encoder, &target, &camera);
        queue.submit([encoder.finish()]);
        let image = crate::readback::rgba(&instance, &device, &queue, &texture)?;
        frottle_workers::write_capture(&format!("target/lab-{name}.png"), width, height, &image)?;
    }
    Ok(())
}
