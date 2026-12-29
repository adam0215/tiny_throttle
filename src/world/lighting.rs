use super::{Geometry, StudioSettings, Uniforms, bake_data, environment, extent};
use glam::Vec3;
use wgpu::{
    util::{DeviceExt, TextureDataOrder},
    *,
};

fn regional_sun(span: f32) -> (Vec3, f32, f32, f32, f32) {
    (
        Vec3::new(0., 0., 18.),
        span,
        span * 0.58,
        span * 1.4,
        span * 2.8,
    )
}

impl Uniforms {
    pub(super) fn set_sun(&mut self, settings: StudioSettings) {
        let sky = settings.daylight();
        let sun = sky.direction;
        self.receiver = settings.place.receiver();
        let (focus, width, height, distance, far) = match settings.place {
            super::Place::Blueprint => (Vec3::new(12., 0., 8.), 108., 92., 200., 410.),
            super::Place::Varvet => regional_sun(245.),
            super::Place::Appelbacken => regional_sun(380.),
            super::Place::Skaret => regional_sun(208.),
            super::Place::Koket => (Vec3::new(0., 0., 1.5), 8., 7., 24., 48.),
        };
        let light =
            glam::camera::rh::proj::directx::orthographic(-width, width, -height, height, 1., far)
                * glam::camera::rh::view::look_at_mat4(focus + sun * distance, focus, Vec3::Z);
        // Keep the solar disc circular in metres, including in cropped tiles.
        self.shadow_scale = [0.5 / width, 0.5 / height, far - 1., 0.];
        if let Some(s) = settings.place.water() {
            self.water = [
                s.level,
                settings.place.pitch(),
                s.wind,
                s.wet_deck.unwrap_or(-100.),
            ];
            self.scatter = Vec3::from_array(s.body)
                .extend(f32::from(!settings.place.sea()))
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
        self.skylight = super::sky::field(settings.place, sky.solar.with_z(sky.solar.z.abs()));
    }

    pub(super) fn tune(&mut self, s: StudioSettings) {
        let light = s.daylight();
        self.key = light.direct.extend(s.exposure).to_array();
        self.ambient = light.ambient.extend(light.lamps).to_array();
        self.solar = light.solar.extend(light.night).to_array();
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
        .chain([26])
        .map(|binding| {
            let depth = matches!(binding, 1 | 13 | 19);
            let ty = match binding {
                0 | 18 | 21 => BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                26 => BindingType::Buffer {
                    ty: BufferBindingType::Storage { read_only: true },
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
                        3 | 5 | 6 | 15 | 16 => View::D3,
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
                // Spray samples the sun atlas and sky once per vertex before blending.
                visibility: if matches!(binding, 0..=2 | 4..=7 | 11 | 15..=17 | 20 | 26) {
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
    pub airframes: TextureView,
    pub uniform: Buffer,
    pub key: TextureView,
    pub silhouette: TextureView,
    pub tiles: TextureView,
    pub swatch_data: Option<BindGroup>,
    pub scans: Option<TextureView>,
    pub decals: TextureView,
    pub material: [TextureView; 2],
    pub sky: Option<((super::sky::Key, bool), TextureView)>,
    pub scene: Geometry,
    pub terrain: super::terrain::Terrain,
    pub haze: Option<super::haze::Haze>,
    pub water: Option<super::water::Water>,
    pub land: Option<super::land::Land>,
    pub shader: ShaderModule,
}

// Only the direction-dependent maps change when the pilot moves the clock.
pub(super) struct Transport {
    gi: TextureView,
    bent: TextureView,
    bricks: TextureView,
    charts: TextureView,
    addresses: Buffer,
    clusters: Buffer,
    floor: Option<TextureView>,
    reflections: bake_data::Reflections,
    shadow_interest: Vec<glam::Vec4>,
    high: bool,
}

pub(super) enum Update<'a> {
    Scene(&'a [u8]),
    Scrub,
    Commit,
}

impl Maps {
    pub(super) fn bind(
        &mut self,
        device: &Device,
        queue: &Queue,
        lights: Uniforms,
        data: bake_data::Bake,
        site: &super::blueprint::Site,
    ) -> (BindGroup, Transport) {
        self.scene
            .classify_receivers(queue, data.chart_table(site.place));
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
        let floor = site.place.water().is_none().then(|| {
            upload(
                "Floor bounce",
                [data.floor_size, data.floor_size, 1],
                TextureDimension::D2,
                &data.floor,
            )
        });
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
        let addresses = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Surface charts and local electric light"),
            usage: BufferUsages::STORAGE,
            contents: bytemuck::cast_slice(&data.addresses),
        });
        let clusters = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Reflection cluster masks"),
            usage: BufferUsages::UNIFORM,
            contents: bytemuck::cast_slice(&environment::clusters(
                lights.probes,
                &data.reflections,
            )),
        });
        let transport = Transport {
            clusters,
            gi,
            bent,
            bricks,
            charts,
            addresses,
            floor,
            reflections: data.reflections,
            shadow_interest: data.shadow_interest,
            high: data.report.quality == bake_data::Quality::Quality,
        };
        let group = self.relight(
            device,
            queue,
            lights,
            &transport,
            site,
            Update::Scene(&data.footprints),
        );
        (group, transport)
    }

    pub(super) fn relight(
        &mut self,
        device: &Device,
        queue: &Queue,
        lights: Uniforms,
        data: &Transport,
        site: &super::blueprint::Site,
        update: Update<'_>,
    ) -> BindGroup {
        let scrub = matches!(update, Update::Scrub);
        let high = data.high && !scrub;
        let interest = if scrub {
            &[][..]
        } else {
            &data.shadow_interest
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&lights));
        let (shadows, detail) = super::penumbra::bake(device, queue, self, lights, interest, high);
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
        let signature = (super::sky::key(site.place, &lights), high);
        if self.sky.as_ref().is_some_and(|(key, _)| *key != signature) {
            self.sky = None;
        }
        let (_, sky) = self
            .sky
            .get_or_insert_with(|| (signature, capture.sky(site.place)));
        self.haze = (lights.dust[3] > 0.).then(|| super::haze::Haze::new(&capture, &self.uniform));
        if let Update::Scene(contacts) = update {
            self.water = super::water::Water::new(&capture, &self.uniform, site, contacts);
        } else if let Some(water) = &mut self.water {
            water.relight(&capture, &self.uniform);
        }
        let floor_sun = if lights.receiver[3] > 0. {
            capture.floor(&self.uniform, &detail)
        } else {
            // Unused binding. Alias an existing image rather than allocating
            // a receiver on locations without a large level surface.
            self.tiles.clone()
        };
        // The training floor and the mirrored water planes are exclusive.
        let plane_light = self
            .water
            .as_ref()
            .map_or(&self.tiles, |water| &water.image);
        let Transport {
            gi,
            bent,
            bricks,
            charts,
            addresses,
            ..
        } = data;
        // The moving slider needs the sky, real shadow direction and planar
        // water. Use that same sky as probe zero until the gesture settles.
        let (probes, clusters) = if scrub {
            let dome = sky.texture().create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::CubeArray),
                ..Default::default()
            });
            let empty = device.create_buffer(&BufferDescriptor {
                label: Some("No local probes during clock edits"),
                usage: BufferUsages::UNIFORM,
                size: data.clusters.size(),
                mapped_at_creation: false,
            });
            (dome, empty)
        } else {
            (
                capture.probes(sky, &data.reflections, gi, bent, bricks, addresses),
                data.clusters.clone(),
            )
        };
        let floor = self
            .water
            .as_ref()
            .map(|water| &water.bed)
            .or(data.floor.as_ref())
            .unwrap_or(&self.tiles);
        let [surface, _] = &self.material;
        use BindingResource::{Sampler as S, TextureView as T};
        let resources = [
            self.uniform.as_entire_binding(),
            T(&shadows),
            S(&pcf),
            T(&self.airframes),
            S(&linear),
            T(gi),
            T(bent),
            T(floor),
            T(surface),
            S(&tiled),
            T(&probes),
            T(sky),
            T(plane_light),
            T(&self.silhouette),
            T(&floor_sun),
            T(self.haze.as_ref().map_or(gi, |volume| &volume.light)),
            T(bricks),
            T(charts),
            clusters.as_entire_binding(),
            T(&detail.atlas),
            T(&self.decals),
            detail.table.as_entire_binding(),
            addresses.as_entire_binding(),
        ];
        let mut entries = (0..=21)
            .chain([26])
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
