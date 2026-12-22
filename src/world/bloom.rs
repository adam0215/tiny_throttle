//! Reuse all intermediate targets and bind groups until the viewport changes.
use super::{environment::group, lighting::Maps, pipeline, texture};
use wgpu::*;

pub(super) const HDR: TextureFormat = TextureFormat::Rgba16Float;

struct Stage {
    output: TextureView,
    input: BindGroup,
}
pub(super) struct Chain {
    pub scene: TextureView,
    bright: RenderPipeline,
    blur: RenderPipeline,
    finish: RenderPipeline,
    stages: [Stage; 3],
    inputs: BindGroup,
}

impl Chain {
    pub(super) fn new(
        device: &Device,
        maps: &Maps,
        format: TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        use BindingResource::{Sampler as S, TextureView as T};
        let make =
            |fragment, fmt| pipeline(device, &maps.shader, "reduce", Some((fragment, fmt)), None);
        let bright = make("extract", HDR);
        let blur = make("spread", HDR);
        let finish = make("composite", format);
        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let image = |ratio| {
            texture(
                device,
                width.div_ceil(ratio),
                height.div_ceil(ratio),
                HDR,
                1,
                TextureUsages::TEXTURE_BINDING,
            )
        };
        let scene = image(1);
        let step = |p, ratio, src: &TextureView| Stage {
            output: image(ratio),
            input: group(device, p, &[(4, S(&sampler)), (22, T(src))]),
        };
        let a = step(&bright, 4, &scene);
        let b = step(&blur, 8, &a.output);
        let c = step(&blur, 16, &b.output);
        let [_, tony] = &maps.material;
        let inputs = group(
            device,
            &finish,
            &[
                (0, maps.uniform.as_entire_binding()),
                (4, S(&sampler)),
                (12, T(tony)),
                (22, T(&scene)),
                (23, T(&b.output)),
                (24, T(&c.output)),
            ],
        );
        Self {
            scene,
            bright,
            blur,
            finish,
            stages: [a, b, c],
            inputs,
        }
    }

    pub(super) fn encode(
        &self,
        encoder: &mut CommandEncoder,
        target: &TextureView,
        enabled: bool,
        stamps: Option<RenderPassTimestampWrites<'_>>,
    ) {
        let mut draw = |output: &TextureView, p: &RenderPipeline, input: &BindGroup, stamp| {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Linear highlight resolve"),
                color_attachments: &[super::environment::color(output)],
                timestamp_writes: stamp,
                ..Default::default()
            });
            pass.set_pipeline(p);
            pass.set_bind_group(0, input, &[]);
            pass.draw(0..3, 0..1);
        };
        if enabled {
            for (p, s) in [&self.bright, &self.blur, &self.blur]
                .into_iter()
                .zip(&self.stages)
            {
                draw(&s.output, p, &s.input, None);
            }
        }
        draw(target, &self.finish, &self.inputs, stamps);
    }
}
