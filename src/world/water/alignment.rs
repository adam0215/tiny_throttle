//! Reconstruct real shore samples on Metal. Use one R32 pixel per component
//! so neither colour conversion nor 8-bit encoding can hide a slope error.
use super::{group, pipeline, texture, upload, wake::Wake};
use crate::readback::verify;
use crate::world::{EMBEDDED, Place, TestSite, Uniforms, World, environment};
use crate::world::{
    View,
    drift::Jet,
    fluid::{DT, DX, Grid, N},
};
use bytemuck::Zeroable;
use glam::{Mat4, Vec2, Vec3, Vec4};
use wgpu::{util::DeviceExt, *};

const SIDE: u32 = 128;
const SAMPLE: &str = "
@fragment fn gauge(@builtin(position) pixel:vec4f) -> @location(0) f32 {
    let cell=vec2u(pixel.xy)/vec2u(8u,1u);
    let ij=cell%vec2u(128u);
    let component=u32(pixel.x)%8u;
    if cell.y==329u {
        let q=(vec2f(pixel.x,513.5)/1026.)-0.5;
        return textureSampleLevel(ground_light,linear_filter,traffic_uv(q),0.).x;
    }
    if cell.y>320u {
        if flight.wake.w==0. {return 0.;}
        let lane=cell.y-321u;
        let i=u32(pixel.x);
        let q=vec2f(f32(i%32u),f32(i/32u))+select(0.,0.5,lane>=4u);
        return foam_travel(q,f32((lane>>1u)&1u))[lane%2u];
    }
    if cell.y==320u {
        let i=u32(pixel.x);
        let q=3.*vec2f(f32(i%32u),f32(i/32u))+1.;
        return transient_mark(flight.wake.xy+q*0.0625);
    }
    if cell.y>=192u {
        let q=vec2f(cell)-vec2f(16.,208.)+select(0.,0.5,component>=4u);
        let sample=disturbance(flight.wake.xy+q*0.0625);
        return sample[component%4u];
    }
    var xy=(vec2f(ij*4u)-vec2f(255.6875,254.3125))*flight.water.y;
    if cell.y>=128u {xy=vec2f(ij)*vec2f(1.25,0.75)-vec2f(79.9375,38.0625);}
    let t=f32((ij.x*3u+ij.y*7u)%23u)*0.28125;
    if component<3u {return local_train(xy,t)[component];}
    // The second survey repeats the first 64 rows of node tests. Use
    // the spare channel to check the time derivative between the posts.
    if cell.y>=128u && component>=6u {
        let w=elevation(xy,t);
        if component==6u {return w.w;}
        let post=ij.x%2u==0u;
        let pressure=incident_load(w.z,w.w,w.x,0.63,post);
        return breaker_head(1.-exp2(-51.*pressure),1.,post);
    }
    let node=(vec2f(ij*4u)-256.)*flight.water.y;
    let field=shore_gain(node);
    let marks=water_marks(node,t,field);
    if component<6u {return marks[component-3u];}
    if component==6u {
        let footprint=vec2f(ij)*0.007;
        let waves=wave_packet(node,t,field,footprint,footprint.yx,mat3x2f());
        return length(waves[1].xyz-train(node,t,field));
    }
    // Compare the shortcut with the full expression across the wet front.
    let z=f32((ij.y*19u+ij.x*7u)%101u)*0.012-0.5;
    let wick=select(0.16,0.94,ij.x%2u==0u);
    let grain=f32(ij.y)*0.01-0.19;
    let contact=0.018+0.061*field.x+0.03*grain;
    let capillary=0.05+wick*(0.211+0.154*field.x)+0.117*grain;
    let wet=climbed_marks(marks);
    let high=max(max(wet.x+disturbance(node).z,transient_mark(node)),max(wet.y-0.011,wet.z-0.027));
    let full=1.-vec2f(smoothstep(contact,contact+0.044,z-high),smoothstep(0.018,capillary,z-high*0.49));
    return length(full-wet_front(node,z,t,field,wick,grain));
}";

// Compare the actual live upload to the unquantised grid, including dry
// nodes, a margin outside the map, and half-texel interpolation in both axes.
fn reference(grid: &Grid, col: u32, row: u32) -> [f32; 8] {
    let Some((x, y)) = col.checked_sub(16).zip(row.checked_sub(16)) else {
        return [0.; 8];
    };
    let (x, y) = (x as usize, y as usize);
    if x >= N || y >= N {
        return [0.; 8];
    }
    let sample = |i: usize| {
        if grid.open.get(i) != Some(&true) {
            let Some([a, b]) = grid.bank(i).and_then(|pair| {
                let [lo, hi] = pair.map(|j| grid.cells.get(j));
                Some([lo?, hi?])
            }) else {
                return Vec4::ZERO;
            };
            return 0.5 * Vec4::new(0., 0., a.head + b.head, a.dye + b.dye);
        }
        let Some(c) = grid.cells.get(i) else {
            return Vec4::ZERO;
        };
        let h = |j| {
            grid.cells
                .get(j)
                .filter(|_| grid.open.get(j) == Some(&true))
                .map_or(c.head, |v: &crate::world::fluid::Cell| v.head)
        };
        Vec4::new(
            (h(i + 1) - h(i - 1)) / (2. * DX),
            (h(i + N) - h(i - N)) / (2. * DX),
            c.head,
            c.dye,
        )
    };
    let i = y * N + x;
    let a = sample(i);
    let b = if x + 1 < N && y + 1 < N {
        0.25 * (a + sample(i + 1) + sample(i + N) + sample(i + N + 1))
    } else {
        Vec4::ZERO
    };
    [a.x, a.y, a.z, a.w, b.x, b.y, b.z, b.w]
}

fn live_wake(scene: &TestSite, map: &TextureView, queue: &Queue, frame: &mut Uniforms) -> Wake {
    let mut wake = Wake::new(scene.site.fleet.outlines.clone());
    if scene.site.place != Place::Skaret {
        return wake;
    }
    wake.set_paddles(Some(Vec2::new(-52., -23.5625)));
    for tick in (0..=372).step_by(12) {
        let camera = View {
            drone: Default::default(),
            showcase: false,
            fpv: false,
            vp: Mat4::IDENTITY,
            eye: Vec3::Y,
            body: Mat4::IDENTITY,
            time: tick as f32 * DT,
            rpm: [0.; 4],
            airflow: [0.; 3],
            wind: [0.; 2],
            phase: None,
            splash: None,
        };
        frame.wake = wake.update(
            queue,
            map.texture(),
            &camera,
            Jet::default(),
            scene.course(),
            0.,
        );
    }
    wake
}

#[test]
#[ignore = "requires Metal"]
fn near_water_matches_flight_height_and_normal() -> Result<(), Box<dyn std::error::Error>> {
    check_alignment(None)
}

pub fn check_alignment(only: Option<Place>) -> Result<(), Box<dyn std::error::Error>> {
    let instance = Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let shader = World::shader(&device, None, &format!("{EMBEDDED}\n{SAMPLE}"));
    let format = TextureFormat::R32Float;
    let program = pipeline(&device, &shader, "reduce", Some(("gauge", format)), None);
    let pixels = texture(
        &device,
        SIDE * 8,
        SIDE + 64 + SIDE + 10,
        format,
        1,
        TextureUsages::COPY_SRC,
    );
    let mut worst = 0_f32;
    for place in Place::ALL
        .into_iter()
        .filter(|p| p.has_water() && only.is_none_or(|place| place == *p))
    {
        let scene = TestSite::for_place(place);
        let water = scene.course().water.ok_or("missing water")?;
        let mut frame = Uniforms::zeroed();
        frame.set_sun(place.lighting());
        frame.location[0] = f32::from(place as u8);
        let side = crate::world::mesh::contact::SIZE;
        // Exercise the normalized lookup with the same page count as
        // flight, including the traffic page in the harbour and the orchard.
        let traffic = matches!(place, Place::Varvet | Place::Appelbacken);
        let mut pages = vec![0; (1 + usize::from(traffic)) * side * side * 4];
        if traffic {
            // A one-row stripe detects both overwritten data and a stale UV scale.
            let row = side + side / 2;
            pages
                .get_mut(row * side * 4..(row + 1) * side * 4)
                .ok_or("traffic row")?
                .fill(255);
        }
        let field = upload(&device, &queue, &scene.site.shore, &pages);
        let wake = live_wake(&scene, &field, &queue, &mut frame);
        let sampler = device.create_sampler(&SamplerDescriptor {
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        let view = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Wave survey"),
            usage: BufferUsages::UNIFORM,
            contents: bytemuck::bytes_of(&frame),
        });
        let bindings = group(
            &device,
            &program,
            &[
                (0, view.as_entire_binding()),
                (4, BindingResource::Sampler(&sampler)),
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
        let count = SIDE as usize * 8 * 4;
        let (data, stripe) = data.split_at(data.len() - count);
        if traffic {
            verify(
                stripe
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|v| f32::from_ne_bytes(*v) > 0.999),
                "Moving hull mask no longer covers its receiver",
            )?;
        }
        let (data, samples) = data.split_at(data.len() - count * 9);
        let (marks, travel) = samples.split_at(count);
        let mut travel_error = 0_f32;
        let mut excursion = 0_f32;
        for (lane, line) in travel.chunks_exact(count).enumerate() {
            let map = wake.foam_offsets().get((lane / 2) % 2).ok_or("flow map")?;
            for (i, bytes) in line.as_chunks::<4>().0.iter().enumerate() {
                let x = usize::from(i % 32 < 31 && lane >= 4);
                let y = usize::from(i / 32 < 31 && lane >= 4) * 32;
                let sample = |j| -> Result<f32, &'static str> {
                    let p: &Vec2 = map.get(j).ok_or("field")?;
                    Ok(if lane.is_multiple_of(2) { p.x } else { p.y })
                };
                let expected =
                    0.25 * (sample(i)? + sample(i + x)? + sample(i + y)? + sample(i + x + y)?);
                let error = (f32::from_ne_bytes(*bytes) - expected).abs();
                verify(error.is_finite(), "Non-finite travelling wave error")?;
                excursion = excursion.max(expected.abs());
                travel_error = travel_error.max(error);
            }
        }
        if place == Place::Skaret {
            eprintln!("peak foam travel {excursion} m, max interpolation error {travel_error} m");
            verify(excursion > 0.002, "Missing coastal excursion")?;
        }
        verify(
            travel_error < 0.00015,
            format!("Travelling wave differs from flight by {travel_error}"),
        )?;
        let mut wet = 0;
        let mut film_error = 0_f32;
        verify(
            marks.len() == 4 * wake.marks().len(),
            "Wet surface mask has the wrong length",
        )?;
        for (bytes, &height) in marks.as_chunks::<4>().0.iter().zip(wake.marks()) {
            let actual = f32::from_ne_bytes(*bytes);
            let error = (actual - height).abs();
            verify(error.is_finite(), "Non-finite film depth")?;
            film_error = film_error.max(error);
            wet += usize::from(height > -0.25);
        }
        if place == Place::Skaret {
            eprintln!("{wet} retained marks, max elevation error {film_error} m");
            verify(wet > 0, "No wet cells under the wake")?;
        }
        verify(
            film_error < 0.0011,
            format!("Water film error {film_error} exceeds tolerance"),
        )?;
        let mut peak = [0_f32; 8];
        let mut transient = [0_f32; 8];
        let mut signal = 0_f32;
        for (index, record) in (0u32..).zip(data.as_chunks::<32>().0) {
            let col = index % SIDE;
            let row = index / SIDE % SIDE;
            if index / SIDE >= SIDE + 64 {
                let expect = reference(wake.survey(), col, index / SIDE - SIDE - 64);
                for (bytes, (value, limit)) in record
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(expect.into_iter().zip(&mut transient))
                {
                    let actual = f32::from_ne_bytes(*bytes);
                    verify(actual.is_finite(), "Non-finite water height or normal")?;
                    *limit = limit.max((actual - value).abs());
                    signal = signal.max(value.abs());
                }
                continue;
            }
            // Keep the full world survey and concentrate another 8,192
            // non-node probes in the densely sampled archipelago.
            let (x, y) = if index / SIDE >= SIDE {
                (col as f32 * 1.25 - 79.9375, row as f32 * 0.75 - 38.0625)
            } else {
                (
                    ((col * 4) as f32 - 255.6875) * frame.water[1],
                    ((row * 4) as f32 - 254.3125) * frame.water[1],
                )
            };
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
                if index / SIDE >= SIDE {
                    expected.rise_mps
                } else {
                    0.
                },
                if index / SIDE >= SIDE {
                    let post = col.is_multiple_of(2);
                    let force = super::runup::incident_load(
                        expected.height_m - frame.water[0],
                        expected.rise_mps,
                        expected.slope[0],
                        0.63,
                        post,
                    );
                    super::runup::breaker_head(1. - (-51. * force).exp2(), post)
                } else {
                    0.
                },
            ];
            for ((bytes, reference), limit) in
                record.as_chunks::<4>().0.iter().zip(values).zip(&mut peak)
            {
                let error = (f32::from_ne_bytes(*bytes) - reference).abs();
                verify(error.is_finite(), "Non-finite wake error")?;
                *limit = limit.max(error);
                worst = worst.max(error);
            }
        }
        if place == Place::Skaret {
            eprintln!("wake dx,dy,height,air at nodes and cell centres {transient:?}");
            verify(signal > 0.02, "Missing wake signal")?;
        }
        for (error, limit) in transient
            .into_iter()
            .zip([0.003, 0.003, 0.00035, 0.003].into_iter().cycle())
        {
            verify(
                error < limit,
                format!("Wake error {error} exceeds tolerance {limit}"),
            )?;
        }
        eprintln!("{place:?} maximum errors dx, dy, height, marks, crest/rise, film/lift {peak:?}");
    }
    verify(
        worst < 0.00015,
        format!("Maximum water error {worst} exceeds tolerance"),
    )?;
    Ok(())
}
