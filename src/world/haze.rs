//! View-aligned air light. One invocation integrates one direction and
//! stores its colour and transmittance at logarithmic distances. No depth
//! readback or temporal blending, including on a cut or rewind.
use super::{Place, View, environment::Capture, extent};
use glam::Vec3;
use std::cell::Cell;
use wgpu::*;

const SIZE: [u32; 3] = [240, 136, 20];

// All inputs to shaft_field that can change between relights. The sun
// matrix, shadow atlas and place live with Haze.
#[derive(Clone, Copy, PartialEq)]
struct Rays {
    inverse: [f32; 16],
    eye: [f32; 4],
    dust: [f32; 4],
    volume: [f32; 4],
    grid: [f32; 4],
    solar: [f32; 4],
    ambient: [f32; 4],
    key: [f32; 3],
    fog: f32,
}

impl From<&super::Uniforms> for Rays {
    fn from(frame: &super::Uniforms) -> Self {
        let [r, g, b, _] = frame.key;
        Self {
            inverse: frame.rays,
            eye: frame.eye_showcase,
            dust: frame.dust,
            volume: frame.volume,
            grid: frame.atmosphere,
            solar: frame.solar,
            ambient: frame.ambient,
            key: [r, g, b],
            fog: frame.air[0],
        }
    }
}

pub(super) struct Haze {
    pub light: TextureView,
    pass: ComputePipeline,
    group: BindGroup,
    last: Cell<Option<Rays>>,
}

impl Haze {
    pub(super) fn parameters(place: Place, [width, height]: [f32; 2]) -> [f32; 4] {
        let [scale, stops] = if place == Place::Koket {
            [4., 8.]
        } else {
            [1., 10.]
        };
        let [_, _, slices] = SIZE;
        [1. / width, 1. / height, scale, (slices - 1) as f32 / stops]
    }

    pub(super) fn new(info: &Capture<'_>, uniform: &Buffer) -> Self {
        let d = info.device;
        let light = d
            .create_texture(&TextureDescriptor {
                label: Some("Integrated air light"),
                size: extent(SIZE),
                dimension: TextureDimension::D3,
                format: TextureFormat::Rgba16Float,
                mip_level_count: 1,
                sample_count: 1,
                usage: TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        let pass = d.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("Light along the camera rays"),
            layout: None,
            module: info.shader,
            entry_point: Some("shaft_field"),
            compilation_options: Default::default(),
            cache: None,
        });
        let resources = [
            (0, uniform.as_entire_binding()),
            (1, BindingResource::TextureView(info.atlas)),
            (2, BindingResource::Sampler(info.comparison)),
            (28, BindingResource::TextureView(&light)),
        ];
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: Some("Atmosphere and shadow atlas"),
            layout: &pass.get_bind_group_layout(0),
            entries: &resources.map(|(binding, resource)| BindGroupEntry { binding, resource }),
        });
        Self {
            light,
            pass,
            group,
            last: Cell::new(None),
        }
    }

    pub(super) fn render(
        &self,
        encoder: &mut CommandEncoder,
        frame: &super::Uniforms,
    ) -> Option<impl FnOnce() + use<'_>> {
        let rays = Rays::from(frame);
        if self.last.get() == Some(rays) {
            return None;
        }
        // A new dispatch can overwrite the texture, but the host can
        // still discard its encoder. Only publish the rays after submit.
        self.last.set(None);

        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("Air, sunlight and dust"),
            ..Default::default()
        });
        pass.set_pipeline(&self.pass);
        pass.set_bind_group(0, &self.group, &[]);
        let [w, h, _] = SIZE;
        pass.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1);
        Some(move || self.last.set(Some(rays)))
    }
}

#[test]
fn air_rays_track_the_camera_and_lighting_independently_of_motion_and_exposure() {
    use bytemuck::Zeroable;

    let base = super::Uniforms::zeroed();
    let rays = Rays::from(&base);
    let changes = |edit: fn(&mut super::Uniforms)| {
        let mut frame = base;
        edit(&mut frame);
        assert!(Rays::from(&frame) != rays);
    };
    changes(|f| f.rays[13] = 1.);
    changes(|f| f.eye_showcase[0] = 1.);
    changes(|f| f.key[2] = 1.);
    changes(|f| f.air[0] = 1.);
    changes(|f| f.dust[0] = 1.);
    changes(|f| f.volume[3] = 1.);
    changes(|f| f.atmosphere[3] = 1.);
    changes(|f| f.ambient[0] = 1.);
    changes(|f| f.solar[3] = 1.);

    let mut flight = base;
    flight.body[12] = 3.;
    flight.rpm[0] = 6000.;
    flight.phase[0] = 0.3;
    flight.key[3] = 0.5;
    flight.location[1] = 22.;
    flight.wind[0] = 5.;
    assert!(Rays::from(&flight) == rays);
}

#[test]
fn air_grid_resolves_the_pilot_and_the_far_shore() {
    let [_, _, z] = SIZE;
    for (place, near, far) in [(Place::Koket, 0.10, 48.), (Place::Varvet, 0.55, 800.)] {
        let [dx, dy, scale, rate] = Haze::parameters(place, [2560., 1440.]);
        assert_eq!([dx * 2560., dy * 1440.], [1., 1.]);
        let distance = |k: u32| ((k as f32 / rate).exp2() - 1.) / scale;
        assert!(distance(1) < near && distance(z - 1) > far);
        for i in 0..z {
            let slice = (1. + distance(i) * scale).log2() * rate;
            assert!((slice - i as f32).abs() < 0.0001);
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Eye {
    sampled_eye: Vec3,
    last_eye: Vec3,
    last_time: f32,
    sampled: f32,
    target: f32,
    coverage: f32,
    valid: bool,
    place: Place,
}

impl Eye {
    pub(super) fn adapt(
        &mut self,
        view: &View,
        place: Place,
        course: frottle_flight::Course<'_>,
    ) -> f32 {
        if view.showcase || place == Place::Blueprint {
            return 0.;
        }
        // A short rewind is continuous motion through the same doorway.
        let dt = (view.time - self.last_time).abs();
        let moved = view.eye.distance_squared(self.sampled_eye);
        // At a fixed time the exposure cannot ease towards a new target.
        // Treat a change of position as a cut. Reprojection at the same
        // eye (including roll and subpixel shifts) still reuses the sample.
        let cut = !self.valid
            || place != self.place
            || !(0.0..0.35).contains(&dt)
            || moved > 100.
            || (dt == 0. && view.eye.distance_squared(self.last_eye) > 0.015);
        // A probe fan measures overhead cover. Pace the queries by movement
        // and time, independently of the monitor's refresh rate.
        if cut || (moved > 0.015 && ((view.time - self.sampled).abs() > 0.045 || moved > 0.81)) {
            let p = view.eye;
            let mut covered = 0.;
            for side in [Vec3::ZERO, Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y] {
                let end = p + Vec3::Z * 31. + side * 14.;
                let hit = course.clearance(p.into(), end.into(), 0.012);
                covered += (1. - hit).min(0.52) / 0.52;
            }
            self.sampled = view.time;
            self.sampled_eye = p;
            self.target = covered * 0.2;
        }
        let rate = if self.target > self.coverage {
            3.8
        } else {
            7.1
        };
        if cut {
            self.coverage = self.target;
        } else {
            self.coverage += (self.target - self.coverage) * (1. - (-dt * rate).exp());
        }
        self.valid = true;
        self.last_eye = view.eye;
        self.last_time = view.time;
        self.place = place;
        self.coverage
    }
}

#[test]
fn rewind_adapts_smoothly_at_doorways_but_cuts_on_large_jumps() {
    let roof = [frottle_flight::Obstacle {
        min: [-0.35, -1., 1.1],
        max: [1., 1., 1.2],
    }];
    let course = frottle_flight::Course::flat(&roof);
    let mut eye = Eye::default();
    let mut view = View {
        eye: Vec3::new(-0.5, 0., 1.),
        time: 2.,
        drone: Default::default(),
        body: glam::Mat4::IDENTITY,
        vp: glam::Mat4::IDENTITY,
        fpv: true,
        showcase: false,
        rpm: [0.; 4],
        wind: [0.; 2],
        airflow: [0.; 3],
        phase: None,
        splash: None,
    };
    assert_eq!(eye.adapt(&view, Place::Varvet, course), 0.);
    // The camera has moved past the jamb since the last cover sample,
    // but less than one sampling interval has passed. A second rendering
    // of this frame (for instance with a shifted projection) is not a cut.
    let mut held = eye;
    view.time += 0.016;
    view.eye.x = -0.2;
    let first = held.adapt(&view, Place::Varvet, course);
    assert_eq!(first, 0.);
    assert_eq!(held.adapt(&view, Place::Varvet, course), first);

    view.time = 1.95;
    // At 3.8 / s, the first 50 ms close 17.3% of the gap to full cover.
    assert!((0.17..0.18).contains(&eye.adapt(&view, Place::Varvet, course)));
    view.time = 0.5;
    assert_eq!(eye.adapt(&view, Place::Varvet, course), 1.);

    // Every named material shot uses the same timestamp. A gallery cut
    // under a nearby eave must match opening the shot on its own.
    view.eye.x = -0.5;
    let fresh = Eye::default().adapt(&view, Place::Varvet, course);
    assert_eq!(fresh, 0.);
    assert_eq!(eye.adapt(&view, Place::Varvet, course), fresh);
}
