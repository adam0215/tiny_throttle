//! Metal shader specialization, pass layouts and depth conventions.
use super::{SAMPLES, StudioSettings, World, drift, land, meadow, mesh, surfaces, terrain, water};

impl World {
    pub(super) fn shader(
        device: &wgpu::Device,
        fixed: Option<StudioSettings>,
        body: &str,
    ) -> wgpu::ShaderModule {
        let half = device.features().contains(wgpu::Features::SHADER_F16);
        let source = Self::shader_source(fixed, half, body);
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Precision Lab"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        })
    }

    pub(super) fn shader_source(fixed: Option<StudioSettings>, half: bool, body: &str) -> String {
        let settings = fixed.unwrap_or_default();
        let precision = if half {
            "enable f16; alias LightRgb = vec3<f16>;"
        } else {
            "alias LightRgb = vec3f;"
        };
        // A fixed finish ID lets Metal fold zero metalness into the BRDF.
        // Derive the mask from the same palette as the live inspector.
        let mut metals = 0u32;
        for (i, [_, metal, ..]) in settings.palette().into_iter().enumerate() {
            if metal != 0. {
                metals |= 1 << i;
            }
        }
        let water = settings.place.water();
        let variant = format!(
            "const LIVE = {};
             const PLACE = {}.;
             const CLIP_CHANNEL = {};
             const WET_DECK = {};
             const WATER_MODE = {}.;
             const FLOOR_MAP = {};
             const UNIT_SOFTNESS = {};
             const MIRROR_APERTURE = {};
             const METALS = {metals}u;
             const PRESET = vec4u({}u, {}u, {}u, {}u);
             const TONE = {}.;",
            fixed.is_none(),
            settings.place as u8,
            fixed.is_none() || water.is_some() && !settings.place.sea(),
            water.is_some_and(|s| s.wet_deck.is_some()),
            settings.water_quality,
            settings.place.receiver()[3] > 0.,
            fixed.is_some() && settings.softness == 1.,
            water::APERTURE,
            settings.mode,
            settings.debug,
            settings.reflection,
            u32::from(settings.stochastic),
            settings.tone
        );
        [
            precision,
            &variant,
            &water::spectrum(),
            &mesh::traffic::projections(),
            mesh::weather::TREATMENTS,
            surfaces::SHADER_LAYERS,
            body,
        ]
        .join("\n")
    }
}

// Multisample color and depth live only for this pass on tile-based GPUs.
// Only the linear resolve is needed by bloom and tone mapping.
pub(super) fn frame_attachment(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    texture(
        device,
        width,
        height,
        format,
        SAMPLES,
        wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
    )
}

pub(super) fn extent([width, height, depth_or_array_layers]: [u32; 3]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers,
    }
}

pub(super) fn texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    sample_count: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("Blueprint attachment"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
}

// Reverse depth for perspective views. Orthographic shadow maps retain
// conventional depth to match comparison sampling and positive bias.
pub(super) enum Depth {
    Camera,
    Shadow,
}

impl Depth {
    pub(super) fn attachment(
        self,
        view: &wgpu::TextureView,
    ) -> wgpu::RenderPassDepthStencilAttachment<'_> {
        let (clear, store) = match self {
            Self::Camera => (0., wgpu::StoreOp::Discard),
            Self::Shadow => (1., wgpu::StoreOp::Store),
        };
        wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear),
                store,
            }),
            stencil_ops: None,
        }
    }

    fn comparison(self) -> wgpu::CompareFunction {
        match self {
            Self::Camera => wgpu::CompareFunction::GreaterEqual,
            Self::Shadow => wgpu::CompareFunction::LessEqual,
        }
    }
}

pub(super) fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    vertex: &str,
    fragment: Option<(&str, wgpu::TextureFormat)>,
    layout: Option<&wgpu::PipelineLayout>,
) -> wgpu::RenderPipeline {
    let depth = if fragment.is_none() {
        Depth::Shadow
    } else {
        Depth::Camera
    };
    let screen = matches!(vertex, "screen" | "reduce");
    let capture = fragment.is_some() && layout.is_none() && vertex != "craft";
    let mirror = matches!(
        vertex,
        "mirror_model" | "mirror_airframe" | "mirror_quay" | "relief_mirror"
    );
    let indexed = matches!(
        vertex,
        "lit_mesh" | "level_mesh" | "branch" | "sprig" | "pane_mesh"
    );
    let buffers = mesh::layouts(indexed);
    let aircraft = matches!(vertex, "craft" | "cast_key" | "cast_sun");
    let inside = matches!(fragment, Some(("inside_pane", _)));
    let spray = matches!(vertex, "eject" | "drift");
    let pane = inside || matches!(fragment, Some(("outside_pane", _)));
    let parts = [Some(mesh::model::layout())];
    let hills = [Some(terrain::layout())];
    let earth = [Some(land::layout())];
    let vegetation = [Some(meadow::layout())];
    let water = [Some(water::layout())];
    let shore = [Some(water::runup::layout())];
    let floating = [Some(drift::layout())];
    let color = fragment.map(|(_, format)| wgpu::ColorTargetState {
        format,
        blend: (aircraft && !matches!(fragment, Some(("surface" | "bench_solid" | "shell", _)))
            || pane
            || spray)
            .then_some(wgpu::BlendState::ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    });
    let single = [color.clone()];
    // The lens needs one reverse depth per pixel. Resolve a half float while
    // the MSAA depth attachment is still on tile, then discard all samples.
    let with_depth = [
        color,
        Some(wgpu::ColorTargetState {
            format: wgpu::TextureFormat::R16Float,
            blend: None,
            write_mask: if spray {
                wgpu::ColorWrites::empty()
            } else {
                wgpu::ColorWrites::RED
            },
        }),
    ];
    let targets: &[_] = if matches!(
        fragment,
        Some(("surface" | "bench_solid" | "bench_finish" | "dust", _))
    ) {
        &with_depth
    } else {
        &single
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(vertex),
        layout,
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers: match vertex {
                "drift" => &floating,
                "ocean" => &water,
                "runup" => &shore,
                "screen" | "reduce" | "eject" => &[],
                "relief" | "hill_shadow" | "relief_mirror" => &earth,
                "ridge" => &hills,
                "meadow" => &vegetation,
                "mirror_airframe" => &parts,
                _ if aircraft => &parts,
                _ => &buffers,
            },
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: (!matches!(vertex, "ridge" | "meadow" | "sprig" | "ocean" | "runup")
                && !spray)
                .then_some(if inside || capture && !screen {
                    wgpu::Face::Front
                } else {
                    wgpu::Face::Back
                }),
            ..Default::default()
        },
        // A reduction always covers the entire target at a single depth.
        depth_stencil: (vertex != "reduce" && !matches!(fragment, Some(("atmosphere", _))))
            .then_some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(!screen && !pane && !spray),
                depth_compare: Some(depth.comparison()),
                bias: if fragment.is_none() {
                    wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 1.6,
                        clamp: 0.,
                    }
                } else {
                    Default::default()
                },
                stencil: Default::default(),
            }),
        multisample: wgpu::MultisampleState {
            alpha_to_coverage_enabled: matches!(vertex, "branch" | "sprig" | "meadow" | "ridge")
                && !capture,
            count: if fragment.is_some() && (!capture || mirror) {
                SAMPLES
            } else {
                1
            },
            ..Default::default()
        },
        fragment: fragment.map(|(entry, _)| wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}
