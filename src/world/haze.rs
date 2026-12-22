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
    pass: RenderPipeline,
    group: BindGroup,
}

impl Haze {
    pub(super) fn new(info: &Capture<'_>, uniform: &Buffer) -> Self {
        let d = info.device;
        let format = TextureFormat::Rgba16Float;
        let light = texture(d, 384, 216, format, 1, TextureUsages::TEXTURE_BINDING);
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
        Self { light, pass, group }
    }

    pub(super) fn render(&self, encoder: &mut CommandEncoder) {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Window light and airborne dust"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &self.light,
                resolve_target: None,
                depth_slice: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
            })],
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
        let dt = view.time - self.last_time;
        let moved = view.eye.distance_squared(self.last);
        let cut = !self.valid || place != self.place || !(0.0..0.35).contains(&dt) || moved > 100.;
        // A probe fan measures overhead cover. Pace the queries by movement
        // and time, independently of the monitor's refresh rate.
        if cut || (moved > 0.015 && (view.time - self.sampled > 0.045 || moved > 0.81)) {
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
