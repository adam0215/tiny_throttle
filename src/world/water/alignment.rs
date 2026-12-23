//! Reconstruct real shore samples on Metal. Use one R32 pixel per component
//! so neither colour conversion nor 8-bit encoding can hide a slope error.
use super::{group, pipeline, texture, upload};
use crate::world::{EMBEDDED, Place, TestSite, Uniforms, World, environment};
use bytemuck::Zeroable;
use wgpu::{util::DeviceExt, *};

const SIDE: u32 = 128;
const SAMPLE: &str = "
@fragment fn gauge(@builtin(position) pixel:vec4f) -> @location(0) f32 {
    let ij=vec2u(pixel.xy)/vec2u(6u,1u);
    let component=u32(pixel.x)%6u;
    let xy=(vec2f(ij*4u)-vec2f(255.6875,254.3125))*flight.water.y;
    let t=f32((ij.x*3u+ij.y*7u)%23u)*0.28125;
    if component<3u {return local_train(xy,t)[component];}
    let node=(vec2f(ij*4u)-256.)*flight.water.y;
    let field=textureLoad(ground_light,vec2i(ij*4u)+vec2i(513,0),0);
    return water_marks(node,t,field)[component-3u];
}";

#[test]
#[ignore = "requires Metal"]
fn near_water_matches_flight_height_and_normal() -> Result<(), Box<dyn std::error::Error>> {
    let instance = Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let shader = World::shader(&device, None, &format!("{EMBEDDED}\n{SAMPLE}"));
    let format = TextureFormat::R32Float;
    let program = pipeline(&device, &shader, "reduce", Some(("gauge", format)), None);
    let pixels = texture(&device, SIDE * 6, SIDE, format, 1, TextureUsages::COPY_SRC);
    let mut worst = 0_f32;
    for place in [Place::Skaret, Place::Varvet, Place::Appelbacken] {
        let scene = TestSite::for_place(place);
        let water = scene.course().water.ok_or("missing water")?;
        let mut frame = Uniforms::zeroed();
        frame.set_sun(place.lighting());
        let view = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Wave survey"),
            usage: BufferUsages::UNIFORM,
            contents: bytemuck::bytes_of(&frame),
        });
        let side = crate::world::mesh::contact::SIZE;
        let mut atlas = scene.site.shore.atlas.clone();
        atlas.resize(2 * side * side * 4, 0);
        let field = upload(
            &device,
            &queue,
            "Water survey",
            u32::try_from(side)?,
            &atlas,
        );
        let bindings = group(
            &device,
            &program,
            &[
                (0, view.as_entire_binding()),
                (7, BindingResource::TextureView(&field)),
            ],
        );
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[environment::color(&pixels)],
                ..Default::default()
            });
            pass.set_pipeline(&program);
            pass.set_bind_group(0, &bindings, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
        let data = crate::readback::rgba(&instance, &device, &queue, pixels.texture())?;
        let mut peak = [0_f32; 6];
        for (index, record) in (0u32..).zip(data.as_chunks::<24>().0) {
            let col = index % SIDE;
            let row = index / SIDE;
            let x = ((col * 4) as f32 - 255.6875) * frame.water[1];
            let y = ((row * 4) as f32 - 254.3125) * frame.water[1];
            let t = ((col * 3 + row * 7) % 23) as f32 * 0.28125;
            let expected = water.sample(x, y, t);
            let marks = [t, t - 0.42, t - 1.11].map(|time| {
                let nx = ((col * 4) as f32 - 256.) * frame.water[1];
                let ny = ((row * 4) as f32 - 256.) * frame.water[1];
                water.sample(nx, ny, time).height_m - frame.water[0]
            });
            let values = [
                expected.slope[0],
                expected.slope[1],
                expected.height_m - frame.water[0],
                marks[0],
                marks[1],
                marks[2],
            ];
            for ((bytes, reference), limit) in
                record.as_chunks::<4>().0.iter().zip(values).zip(&mut peak)
            {
                let error = (f32::from_ne_bytes(*bytes) - reference).abs();
                assert!(error.is_finite());
                *limit = limit.max(error);
                worst = worst.max(error);
            }
        }
        eprintln!("{place:?} maximum errors dx, dy, height, water marks {peak:?}");
    }
    assert!(worst < 0.00015);
    Ok(())
}
