//! Rasterize Rune only when a visible value or highlight changes.
use crate::panel::{self, HEIGHT, Panel, WIDTH};
use rune::{Env, Runtime};

pub(crate) struct Layer {
    runtime: Runtime<Panel>,
    guides: crate::guides::Guides,
    last: Option<Panel>,
    texture: wgpu::Texture,
    pipeline: wgpu::RenderPipeline,
    bindings: wgpu::BindGroup,
}

impl Layer {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let runtime = Runtime::new(
            Panel::default(),
            panel::layout,
            (WIDTH, HEIGHT),
            Env::new(true, 2.),
        );
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Rune inspector"),
            size: wgpu::Extent3d {
                width: panel::WIDTH_PX * 2,
                height: panel::HEIGHT_PX * 2,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("layer.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Inspector"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("screen"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("paint"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Rune"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        Self {
            runtime,
            guides: crate::guides::Guides::new(device, format, &shader),
            last: None,
            texture,
            pipeline,
            bindings,
        }
    }

    pub(crate) fn update(
        &mut self,
        queue: &wgpu::Queue,
        panel: Panel,
        viewport: [f32; 2],
        panel_width: f32,
    ) -> Result<(), String> {
        self.guides
            .update(queue, &panel.preview, viewport, panel_width / WIDTH);
        // An orbit, zoom or spinning propeller does not change the panel text.
        if self.last.is_some_and(|last| last.same_layout(panel)) {
            return Ok(());
        }
        self.runtime.update(move |state, tx| {
            tx.instant();
            *state = panel;
        });
        self.runtime.frame(0.);
        self.runtime
            .capture_subtree_pixels("inspector")?
            .with_rgba(|w, h, bytes| {
                queue.write_texture(
                    self.texture.as_image_copy(),
                    bytes,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(w * 4),
                        rows_per_image: None,
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
            });
        self.last = Some(panel);
        Ok(())
    }

    pub(crate) fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        width: f32,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Studio panel"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        let size = target.texture().size();
        pass.set_viewport(
            0.,
            0.,
            size.width as f32 - width,
            size.height as f32,
            0.,
            1.,
        );
        self.guides.draw(&mut pass);
        pass.set_viewport(
            size.width as f32 - width,
            0.,
            width,
            size.height as f32,
            0.,
            1.,
        );
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bindings, &[]);
        pass.draw(0..3, 0..1);
    }
}
