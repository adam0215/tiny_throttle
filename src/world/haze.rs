//! Low resolution light integrals along view rays. Four distance intervals
//! retain nearby occlusion without a depth resolve or a previous frame.
use super::{
    Place, View,
    environment::{Capture, group},
    pipeline, texture,
};
use glam::Vec3;
use wgpu::*;

pub(super) struct Haze {
    pub light: TextureView,
    integrate: Pass,
    smooth: Option<(TextureView, Pass)>,
}

struct Pass {
    pass: RenderPipeline,
    group: BindGroup,
}

impl Haze {
    pub(super) fn new(info: &Capture<'_>, uniform: &Buffer, place: Place) -> Self {
        let d = info.device;
        let format = TextureFormat::Rgba16Float;
        let target = || texture(d, 384, 216, format, 1, TextureUsages::TEXTURE_BINDING);
        let light = target();
        let smooth = (place == Place::Varvet).then(|| {
            let source = target();
            let pass = pipeline(
                d,
                info.shader,
                "reduce",
                Some(("shaft_filter", format)),
                None,
            );
            let group = group(
                d,
                &pass,
                &[
                    (4, BindingResource::Sampler(info.sampler)),
                    (22, BindingResource::TextureView(&source)),
                ],
            );
            (source, Pass { pass, group })
        });
        let pass = pipeline(
            d,
            info.shader,
            "reduce",
            Some(("shaft_field", format)),
            None,
        );
        let group = group(
            d,
            &pass,
            &[
                (0, uniform.as_entire_binding()),
                (1, BindingResource::TextureView(info.atlas)),
                (2, BindingResource::Sampler(info.comparison)),
            ],
        );
        Self {
            light,
            integrate: Pass { pass, group },
            smooth,
        }
    }

    pub(super) fn render(&self, encoder: &mut CommandEncoder) {
        if let Some((source, smooth)) = &self.smooth {
            self.integrate.draw(encoder, source);
            smooth.draw(encoder, &self.light);
        } else {
            self.integrate.draw(encoder, &self.light);
        }
    }
}

impl Pass {
    fn draw(&self, encoder: &mut CommandEncoder, output: &TextureView) {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Window light and airborne dust"),
            color_attachments: &[super::environment::color(output)],
            ..Default::default()
        });
        pass.set_pipeline(&self.pass);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Eye {
    last: Vec3,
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
        let moved = view.eye.distance_squared(self.last);
        let cut = !self.valid || place != self.place || !(0.0..0.35).contains(&dt) || moved > 100.;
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
            self.last = p;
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
        splash: None,
    };
    assert_eq!(eye.adapt(&view, Place::Varvet, course), 0.);
    view.time -= 0.05;
    view.eye.x = -0.2;
    // At 3.8 / s, the first 50 ms close 17.3% of the gap to full cover.
    assert!((0.17..0.18).contains(&eye.adapt(&view, Place::Varvet, course)));
    view.time = 0.5;
    assert_eq!(eye.adapt(&view, Place::Varvet, course), 1.);
}
