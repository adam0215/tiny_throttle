//! Reuse all intermediate targets and bind groups until the viewport changes.
use super::{environment::group, lighting::Maps, pipeline, texture};
use wgpu::*;

const PACKED: TextureFormat = TextureFormat::Rg11b10Ufloat;
const RENDER: Features = Features::RG11B10UFLOAT_RENDERABLE;

// The scene and its halo contain non-negative radiance only. Coverage and
// source-alpha blending happen inside the multisampled pass. Neither needs
// a fourth channel in the resolved texture.
pub(super) fn feature(adapter: &Adapter) -> Features {
    if std::env::var("TT_HDR").as_deref() == Ok("16") || !adapter.features().contains(RENDER) {
        return Features::empty();
    }
    if supported(adapter.get_texture_format_features(PACKED)) {
        RENDER
    } else {
        Features::empty()
    }
}

fn supported(format: TextureFormatFeatures) -> bool {
    use TextureFormatFeatureFlags as Flags;
    format.allowed_usages.contains(
        TextureUsages::RENDER_ATTACHMENT
            | TextureUsages::TRANSIENT_ATTACHMENT
            | TextureUsages::TEXTURE_BINDING,
    ) && format.flags.contains(
        Flags::MULTISAMPLE_X4 | Flags::MULTISAMPLE_RESOLVE | Flags::FILTERABLE | Flags::BLENDABLE,
    )
}

pub(super) fn format(device: &Device) -> TextureFormat {
    if device.features().contains(RENDER) {
        PACKED
    } else {
        TextureFormat::Rgba16Float
    }
}

struct Stage {
    output: TextureView,
    input: BindGroup,
}
pub(super) struct Chain {
    pub scene: TextureView,
    bright: RenderPipeline,
    blur: RenderPipeline,
    gather: RenderPipeline,
    finish: RenderPipeline,
    stages: [Stage; 3],
    inputs: BindGroup,
}

impl Chain {
    pub(super) fn new(
        device: &Device,
        maps: &Maps,
        target: TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        use BindingResource::{Sampler as S, TextureView as T};
        let hdr = format(device);
        let make =
            |fragment, fmt| pipeline(device, &maps.shader, "reduce", Some((fragment, fmt)), None);
        let bright = make("extract", hdr);
        let blur = make("spread", hdr);
        let gather = make("gather", hdr);
        let finish = make("composite", target);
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
                hdr,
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
        let c = step(&gather, 8, &b.output);
        let [_, tony] = &maps.material;
        let inputs = group(
            device,
            &finish,
            &[
                (0, maps.uniform.as_entire_binding()),
                (4, S(&sampler)),
                (24, T(tony)),
                (22, T(&scene)),
                (23, T(&c.output)),
            ],
        );
        Self {
            scene,
            bright,
            blur,
            gather,
            finish,
            stages: [a, b, c],
            inputs,
        }
    }

    pub(super) fn encode<'a>(
        &self,
        encoder: &'a mut CommandEncoder,
        target: &TextureView,
        enabled: bool,
        stamps: Option<RenderPassTimestampWrites<'_>>,
    ) -> RenderPass<'a> {
        fn draw<'a>(
            encoder: &'a mut CommandEncoder,
            output: &TextureView,
            p: &RenderPipeline,
            input: &BindGroup,
            stamp: Option<RenderPassTimestampWrites<'_>>,
        ) -> RenderPass<'a> {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Linear highlight resolve"),
                color_attachments: &[super::environment::color(output)],
                timestamp_writes: stamp,
                ..Default::default()
            });
            pass.set_pipeline(p);
            pass.set_bind_group(0, input, &[]);
            pass.draw(0..3, 0..1);
            pass
        }

        if enabled {
            for (p, s) in [&self.bright, &self.blur, &self.gather]
                .into_iter()
                .zip(&self.stages)
            {
                draw(encoder, &s.output, p, &s.input, None);
            }
        }
        draw(encoder, target, &self.finish, &self.inputs, stamps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_radiance_requires_four_sample_resolve_and_filtered_blending() {
        use TextureFormatFeatureFlags as Flags;
        let caps = PACKED.guaranteed_format_features(RENDER);
        assert!(supported(caps));
        assert!(!supported(
            PACKED.guaranteed_format_features(Features::empty())
        ));
        for flag in [
            Flags::MULTISAMPLE_X4,
            Flags::MULTISAMPLE_RESOLVE,
            Flags::FILTERABLE,
            Flags::BLENDABLE,
        ] {
            let mut reduced = caps;
            reduced.flags.remove(flag);
            assert!(!supported(reduced));
        }
        for usage in [
            TextureUsages::TRANSIENT_ATTACHMENT,
            TextureUsages::RENDER_ATTACHMENT,
            TextureUsages::TEXTURE_BINDING,
        ] {
            let mut reduced = caps;
            reduced.allowed_usages.remove(usage);
            assert!(!supported(reduced));
        }
    }
}
