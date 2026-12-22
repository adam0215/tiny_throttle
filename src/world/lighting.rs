use super::{Geometry, StudioSettings, Uniforms, bake_data, environment, extent};
use glam::Vec3;
use wgpu::{
    util::{DeviceExt, TextureDataOrder},
    *,
};

impl Uniforms {
    pub(super) fn set_sun(&mut self, settings: StudioSettings) {
        let sun = settings.sun();
        let center = Vec3::new(12., 0., 8.);
        let light = glam::camera::rh::proj::directx::orthographic(-108., 108., -92., 92., 1., 410.)
            * glam::camera::rh::view::look_at_mat4(center + sun * 200., center, Vec3::Z);
        let light = if settings.place == super::Place::Blueprint {
            light
        } else {
            let span = match settings.place {
                super::Place::Appelbacken => 380.,
                super::Place::Skaret => 208.,
                super::Place::Varvet => 245.,
                super::Place::Blueprint => 108.,
            };
            let focus = Vec3::new(0., 0., 18.);
            glam::camera::rh::proj::directx::orthographic(
                -span,
                span,
                -span * 0.58,
                span * 0.58,
                1.,
                2.8 * span,
            ) * glam::camera::rh::view::look_at_mat4(focus + sun * (1.4 * span), focus, Vec3::Z)
        };
        if let Some(s) = settings.place.water() {
            self.water = [
                s.level,
                if s.channel.is_some() { 2. } else { 1. },
                s.wind,
                s.wet_deck.unwrap_or(-100.),
            ];
            self.scatter = Vec3::from_array(s.body)
                .extend(f32::from(s.channel.is_some()))
                .to_array();
        } else {
            self.water = [0.; 4];
            self.scatter = [0.; 4];
        }
        let (dust, extent) = settings.place.airborne();
        self.dust = dust;
        self.volume = Vec3::from_array(extent).extend(0.).to_array();
        self.light = light.to_cols_array();
        self.sun = sun.extend(self.sun[3]).to_array();
        self.skylight = super::sky::field(settings.place, sun);
    }

    pub(super) fn tune(&mut self, s: StudioSettings) {
        let warmth = ((6500. - s.temperature) / 4000.).clamp(-0.5, 1.);
        self.key = [
            1. - 0.33 * (-warmth).max(0.),
            1. - 0.37 * warmth.abs(),
            1. - 0.78 * warmth.max(0.),
            s.exposure,
        ];
        self.air = [s.fog, s.indirect, s.softness, s.tone as f32];
        self.switches = [s.mode, s.debug, s.reflection, u32::from(s.stochastic)];
        self.finish = Vec3::from_array(s.tint).extend(s.roughness).to_array();
        self.texture = [s.metallic, s.normal, s.scale, s.wear];
        self.selected = [s.material, 0, 0, 0];
    }
}

pub(super) fn layout(device: &Device) -> BindGroupLayout {
    use TextureViewDimension as View;
    let entries = (0..=21)
        .map(|binding| {
            let depth = matches!(binding, 1 | 3 | 13 | 19);
            let ty = match binding {
                0 | 18 | 21 => BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                2 => BindingType::Sampler(SamplerBindingType::Comparison),
                4 | 9 => BindingType::Sampler(SamplerBindingType::Filtering),
                _ => BindingType::Texture {
                    sample_type: if depth {
                        TextureSampleType::Depth
                    } else {
                        TextureSampleType::Float { filterable: true }
                    },
                    view_dimension: match binding {
                        5 | 6 | 12 | 16 => View::D3,
                        8 | 20 => View::D2Array,
                        10 => View::CubeArray,
                        11 => View::Cube,
                        _ => View::D2,
                    },
                    multisampled: false,
                },
            };
            BindGroupLayoutEntry {
                binding,
                ty,
                visibility: if matches!(binding, 0 | 7 | 4) {
                    ShaderStages::VERTEX_FRAGMENT
                } else {
                    ShaderStages::FRAGMENT
                },
                count: None,
            }
        })
        .collect::<Vec<_>>();
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("Precision Lab"),
        entries: &entries,
    })
}

pub(super) struct Maps {
    pub layout: BindGroupLayout,
    pub uniform: Buffer,
    pub key: TextureView,
    pub silhouette: TextureView,
    pub tiles: TextureView,
    pub swatch_data: Option<BindGroup>,
    pub scans: Option<TextureView>,
    pub decals: TextureView,
    pub material: [TextureView; 2],
    pub sky: Option<([u32; 8], TextureView)>,
    pub scene: Geometry,
    pub terrain: super::terrain::Terrain,
    pub haze: Option<super::haze::Haze>,
    pub water: Option<super::water::Water>,
    pub land: Option<super::land::Land>,
    pub shader: ShaderModule,
}

impl Maps {
    pub(super) fn bind(
        &mut self,
        device: &Device,
        queue: &Queue,
        lights: Uniforms,
        data: &bake_data::Bake,
        site: &super::blueprint::Site,
    ) -> BindGroup {
        let high = data.report.quality == bake_data::Quality::Quality;
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&lights));
        let shadows = super::bake(
            device,
            queue,
            &self.shader,
            &self.uniform,
            &self.scene,
            self.land.as_ref(),
            high,
        );
        let detail = super::penumbra::bake(
            device,
            queue,
            &self.shader,
            &self.scene,
            lights,
            &data.shadow_interest,
            high,
        );
        let sampler = |label, compare: Option<CompareFunction>, address, anisotropy_clamp| {
            device.create_sampler(&SamplerDescriptor {
                label: Some(label),
                compare,
                address_mode_u: address,
                address_mode_v: address,
                min_filter: FilterMode::Linear,
                mag_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                anisotropy_clamp,
                ..Default::default()
            })
        };
        let pcf = sampler(
            "Sun penumbra",
            Some(CompareFunction::LessEqual),
            AddressMode::ClampToEdge,
            1,
        );
        let linear = sampler("Radiance", None, AddressMode::ClampToEdge, 1);
        let tiled = sampler("Detail", None, AddressMode::Repeat, 4);
        let capture = environment::Capture {
            device,
            queue,
            shader: &self.shader,
            geometry: &self.scene,
            terrain: &self.terrain,
            land: self.land.as_ref(),
            lights,
            atlas: &shadows,
            sampler: &linear,
            comparison: &pcf,
            quality: high,
        };
        let [x, y, z, _] = lights.sun;
        let [r, g, b, _] = lights.key;
        let signature = [x, y, z, r, g, b, f32::from(high), lights.location[0]].map(f32::to_bits);
        if self.sky.as_ref().is_some_and(|(key, _)| *key != signature) {
            self.sky = None;
        }
        let (_, sky) = self
            .sky
            .get_or_insert_with(|| (signature, capture.sky(site.place)));
        self.haze = (lights.dust[3] > 0.).then(|| super::haze::Haze::new(&capture, &self.uniform));
        self.water = super::water::Water::new(&capture, &self.uniform, site);
        let floor_sun = self.water.as_ref().map_or_else(
            || capture.floor(&self.uniform, &detail),
            |water| water.image.clone(),
        );
        let upload = |label, dims, dimension, bytes: &[u8]| {
            device
                .create_texture_with_data(
                    queue,
                    &TextureDescriptor {
                        label: Some(label),
                        size: extent(dims),
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension,
                        format: TextureFormat::Rgba8Unorm,
                        usage: TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                        texture_binding_view_dimension: None,
                    },
                    TextureDataOrder::LayerMajor,
                    bytes,
                )
                .create_view(&Default::default())
        };
        let gi = upload(
            "Irradiance",
            data.dims,
            TextureDimension::D3,
            &data.irradiance,
        );
        let bent = upload(
            "Bent normals",
            data.dims,
            TextureDimension::D3,
            &data.direction,
        );
        let probes = capture.probes(sky, &data.reflections, &gi, &bent);
        let floor = self.water.as_ref().map_or_else(
            || {
                upload(
                    "Floor bounce",
                    [data.floor_size, data.floor_size, 1],
                    TextureDimension::D2,
                    &data.floor,
                )
            },
            |water| water.bed.clone(),
        );
        let bricks = upload(
            "Adaptive bricks",
            data.brick_dims,
            TextureDimension::D3,
            &data.bricks,
        );
        let charts = upload(
            "Directional charts",
            [data.chart_size, data.chart_height, 1],
            TextureDimension::D2,
            &data.charts,
        );
        let [surface, tony] = &self.material;
        use BindingResource::{Sampler as S, TextureView as T};
        let clusters = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Reflection cluster masks"),
            usage: BufferUsages::UNIFORM,
            contents: bytemuck::cast_slice(&environment::clusters(
                lights.probes,
                &data.reflections,
            )),
        });
        let resources = [
            self.uniform.as_entire_binding(),
            T(&shadows),
            S(&pcf),
            T(&self.key),
            S(&linear),
            T(&gi),
            T(&bent),
            T(&floor),
            T(surface),
            S(&tiled),
            T(&probes),
            T(sky),
            T(tony),
            T(&self.silhouette),
            T(&floor_sun),
            T(self
                .haze
                .as_ref()
                .map_or(&self.tiles, |volume| &volume.light)),
            T(&bricks),
            T(&charts),
            clusters.as_entire_binding(),
            T(&detail.atlas),
            T(&self.decals),
            detail.table.as_entire_binding(),
        ];
        let mut entries = (0..)
            .zip(resources)
            .map(|(binding, resource)| BindGroupEntry { binding, resource })
            .collect::<Vec<_>>();
        let bind = |entries: &[BindGroupEntry<'_>]| {
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("Scene and lighting"),
                layout: &self.layout,
                entries,
            })
        };
        // The lab needs its floor decal. Other scenes use that texture slot
        // for the material library, keeping the count at 16 on base M1.
        self.swatch_data = None;
        if let Some(scans) = &self.scans {
            if lights.location[0] == 0. {
                let lab = bind(&entries);
                if let Some(slot) = entries.get_mut(20) {
                    slot.resource = T(scans);
                }
                self.swatch_data = Some(bind(&entries));
                return lab;
            }
            if let Some(slot) = entries.get_mut(20) {
                slot.resource = T(scans);
            }
        }
        bind(&entries)
    }
}
