//! Reflected silhouettes, shallow-water transmission and wind ripples.
//! The mirror and cached deck shadows are independent of the active colour
//! target. All buffers and mip chains are immutable during flight.
use super::surfaces::unorm as channel;
use super::{
    Depth, Geometry, View,
    blueprint::Site,
    environment::{Capture, group},
    extent,
    land::Land,
    mesh::reflections::Silhouettes,
    pipeline, texture,
};
use glam::{Mat4, Vec2, Vec3};
use wgpu::{util::DeviceExt, *};

#[derive(Clone, Copy)]
pub(super) struct Settings {
    pub level: f32,
    pub wind: f32,
    pub drift: [f32; 2],
    pub wet_deck: Option<f32>,
    pub channel: Option<fn(f32) -> f32>,
    pub body: [f32; 3],
}

// Extend the mirror frustum to cover distorted edge samples on a bank.
// The same aperture is applied by reflect_geometry and planar_light.
pub(super) const APERTURE: f32 = 0.88;
const EDGE: u32 = 144;
const RIPPLE: u32 = 256;

/// Specialize the fixed set of gravity waves once per shader build. No
/// per-frame uploads or separate table of physical constants in WGSL.
pub(super) fn spectrum() -> String {
    use frottle_flight::WaterField;
    use std::fmt::Write;
    let [[ax, ay, a], [bx, by, b]] = WaterField::REFRACTION.map(|([x, y], m)| [x, y, m]);
    let mut source = format!(
        "const WARP_X=vec2f({ax:?},{ay:?}); const WARP_Y=vec2f({bx:?},{by:?});
         const WARP_SIZE=vec2f({a:?},{b:?}); const MAX_RISE={:?}; const BANDS=array(",
        WaterField::MAX_RISE_M
    );
    for band in WaterField::BANDS {
        let [x, y] = band.direction;
        let k = band.radians_per_m;
        let speed = (9.81 * k).sqrt();
        write!(
            source,
            "GravityWave(vec2f({x:?},{y:?}),{k:?},{speed:?},{:?},{:?},{}),",
            band.amplitude_m, band.delay_s, band.echo
        )
        .unwrap_or_else(|_| unreachable!("writing into a string"));
    }
    source.push_str(");\n");

    // Constant indices let Metal fold each direction, echo flag and speed.
    // Keep both sums in flight order even when the spectrum changes.
    for (name, site, term, vector) in [
        ("wave_sum", "WaveSite", "wave_term", "mat2x4f"),
        ("height_sum", "TideSite", "height_term", "vec3f"),
    ] {
        writeln!(
            source,
            "fn {name}(site:{site})->{vector}{{ var total:{vector};"
        )
        .unwrap_or_else(|_| unreachable!("writing into a string"));
        for (i, wave) in WaterField::BANDS.iter().enumerate() {
            if site == "TideSite" {
                let speed = (9.81 * wave.radians_per_m).sqrt();
                let [(s1, c1), (s2, c2)] = [0.42, 1.11].map(|dt| (speed * dt).sin_cos());
                writeln!(
                    source,
                    "total+={term}(BANDS[{i}],site,vec4f({c1:?},{c2:?},{s1:?},{s2:?}));"
                )
            } else {
                writeln!(source, "total+={term}(BANDS[{i}],site);")
            }
            .unwrap_or_else(|_| unreachable!("writing into a string"));
        }
        source.push_str("return total; }\n");
    }
    source
}

pub(super) struct Water {
    pub image: TextureView,
    pub bed: TextureView,
    depth: TextureView,
    indices: Buffer,
    scene: ReflectedScene,
    relief: Option<Mirror>,
    quay: Option<ReflectedScene>,
    size: [u32; 2],
    settings: Settings,
    pub(super) coverage: visibility::Coverage,
}
struct ReflectedScene {
    silhouettes: Silhouettes,
    dry: Mirror,
    crossing: Mirror,
}

impl ReflectedScene {
    fn draw(&self, pass: &mut RenderPass<'_>, geometry: &Geometry, camera: &View) {
        self.silhouettes
            .draw(pass, geometry, camera, |pass, crossing| {
                if crossing { &self.crossing } else { &self.dry }.set(pass);
            });
    }
}
struct Mirror {
    pipeline: RenderPipeline,
    group: BindGroup,
}

impl Mirror {
    fn new(info: &Capture<'_>, uniform: &Buffer, vertex: &str, fragment: &str) -> Self {
        let p = pipeline(
            info.device,
            info.shader,
            vertex,
            Some((fragment, TextureFormat::Rgba16Float)),
            None,
        );
        let bindings = Self::bindings(info, uniform, &p);
        Self {
            pipeline: p,
            group: bindings,
        }
    }

    fn bindings(info: &Capture<'_>, uniform: &Buffer, pipeline: &RenderPipeline) -> BindGroup {
        group(
            info.device,
            pipeline,
            &[
                (0, uniform.as_entire_binding()),
                (1, BindingResource::TextureView(info.atlas)),
                (2, BindingResource::Sampler(info.comparison)),
            ],
        )
    }

    fn set(&self, pass: &mut RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
    }
}

fn grid() -> Vec<u16> {
    let mut result = Vec::with_capacity((EDGE * EDGE * 6) as usize);
    let stride = EDGE + 1;
    for row in 0..EDGE {
        for col in 0..EDGE {
            let a = row * stride + col;
            let b = a + stride;
            for i in [a, a + 1, b + 1, a, b + 1, b] {
                result.push(u16::try_from(i).unwrap_or_else(|_| unreachable!("145 squared fits")));
            }
        }
    }
    result
}

// Send the shore page and the cached pages straight to their own rows.
// Avoid assembling another 8–12 MiB host copy during a scene change.
fn upload(device: &Device, queue: &Queue, shore: &[u8], footprints: &[u8]) -> TextureView {
    const SIDE: usize = super::mesh::contact::SIZE;
    const PAGE: usize = SIDE * SIDE * 4;
    debug_assert_eq!(shore.len(), PAGE);
    debug_assert!(footprints.len() == PAGE || footprints.len() == 2 * PAGE);
    let width = u32::try_from(SIDE).unwrap_or_else(|_| unreachable!("ground width"));
    let rows = u32::try_from(footprints.len() / (SIDE * 4))
        .unwrap_or_else(|_| unreachable!("ground pages"));
    let atlas = device.create_texture(&TextureDescriptor {
        label: Some("Shore, contact and traffic"),
        size: extent([width, width + rows, 1]),
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (y, height, page) in [(0, width, shore), (width, rows, footprints)] {
        let mut dest = atlas.as_image_copy();
        dest.origin.y = y;
        queue.write_texture(
            dest,
            page,
            TexelCopyBufferLayout {
                bytes_per_row: Some(width * 4),
                ..Default::default()
            },
            extent([width, height, 1]),
        );
    }
    atlas.create_view(&Default::default())
}

// An integer spectrum makes the two moving ripple layers tile exactly.
// Pack slope and curvature separately, keeping unresolved slope energy
// available for specular widening at the lower mip levels.
pub(super) fn waves() -> Vec<u8> {
    let mut f = vec![[0_f32; 3]; (RIPPLE * RIPPLE) as usize];
    let angle = std::f32::consts::TAU / RIPPLE as f32;
    for (j, (x, y)) in [
        (2, 3),
        (6, -3),
        (1, 8),
        (10, 7),
        (9, -14),
        (-6, 21),
        (11, 27),
        (22, -19),
        (32, 11),
        (27, 40),
        (-29, 46),
        (48, 57),
        (76, -43),
        (19, 87),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = Vec2::new(x as f32, y as f32).normalize();
        let weight = 0.105 / (1. + j as f32 * 0.058);
        let phases: Vec<_> = (0..RIPPLE)
            .map(|k| (k as f32 * angle * x as f32 + j as f32 * 1.918).sin_cos())
            .collect();
        for (row, data) in f
            .as_chunks_mut::<{ RIPPLE as usize }>()
            .0
            .iter_mut()
            .enumerate()
        {
            let (s, c) = (angle * row as f32 * y as f32).sin_cos();
            for ([u, v, k], &(a, b)) in data.iter_mut().zip(&phases) {
                let slope = weight * (b * c - a * s);
                *u += dir.x * slope;
                *v += dir.y * slope;
                *k += (a * c + b * s) * weight;
            }
        }
    }
    let mut result = Vec::new();
    let mut layer: Vec<_> = f
        .into_iter()
        .map(|[x, y, z]| [x, y, z, x * x + y * y])
        .collect();
    for size in (0..=RIPPLE.ilog2()).rev() {
        for &[x, y, z, e] in &layer {
            result.extend([
                channel(0.5 + x),
                channel(0.5 + y),
                channel(0.5 + z),
                channel((e - x * x - y * y) * 9.),
            ]);
        }
        let edge = 1_usize << size;
        let mut next = Vec::with_capacity(layer.len() / 4);
        for rows in layer.chunks_exact(2 * edge) {
            let (top, bottom) = rows.split_at(edge);
            for (a, b) in top.as_chunks::<2>().0.iter().zip(bottom.as_chunks::<2>().0) {
                let mut texel = [0_f32; 4];
                for v in a.iter().chain(b) {
                    for (dst, src) in texel.iter_mut().zip(v) {
                        *dst += 0.25 * src;
                    }
                }
                next.push(texel);
            }
        }
        layer = next;
    }
    result
}

#[cfg(test)]
mod alignment;
mod shore;
mod visibility;
pub(super) use shore::Shore;

impl Water {
    pub(super) fn new(
        info: &Capture<'_>,
        uniform: &Buffer,
        site: &Site,
        footprints: &[u8],
    ) -> Option<Self> {
        let settings = site.place.water()?;
        let (width, height) = if !site.place.sea() {
            (576, 324)
        } else {
            (960, 540)
        };
        let total = if settings.wet_deck.is_some() {
            2 * height
        } else {
            height
        };
        let indices = info.device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Ocean ring indices"),
            contents: bytemuck::cast_slice(&grid()),
            usage: BufferUsages::INDEX,
        });
        let image = texture(
            info.device,
            width,
            total,
            TextureFormat::Rgba16Float,
            1,
            TextureUsages::TEXTURE_BINDING,
        );
        let depth = texture(
            info.device,
            width,
            total,
            TextureFormat::Depth32Float,
            1,
            TextureUsages::TRANSIENT_ATTACHMENT,
        );
        let bed = upload(info.device, info.queue, &site.shore.atlas, footprints);
        let clipped = |name| Mirror::new(info, uniform, name, "reflection_radiance");
        let build = |vertex, height| ReflectedScene {
            silhouettes: Silhouettes::new(info.device, info.geometry, height),
            dry: Mirror::new(info, uniform, vertex, "dry_reflection"),
            crossing: clipped(vertex),
        };
        Some(Self {
            image,
            depth,
            indices,
            bed,
            size: [width, height],
            settings,
            coverage: visibility::Coverage::build(site, settings),
            scene: build("mirror_model", settings.level),
            relief: info.land.map(|_| clipped("relief_mirror")),
            quay: settings.wet_deck.map(|z| build("mirror_quay", z)),
        })
    }

    pub(super) fn relight(&mut self, info: &Capture<'_>, uniform: &Buffer) {
        let update = |mirror: &mut Mirror| {
            mirror.group = Mirror::bindings(info, uniform, &mirror.pipeline);
        };
        for scene in std::iter::once(&mut self.scene).chain(&mut self.quay) {
            update(&mut scene.dry);
            update(&mut scene.crossing);
        }
        if let Some(ground) = &mut self.relief {
            update(ground);
        }
    }

    pub(super) fn reflect(
        &self,
        encoder: &mut CommandEncoder,
        geometry: &Geometry,
        land: Option<&Land>,
        eye: &View,
        weight: f32,
    ) {
        let deck_visible = self.settings.wet_deck.is_some_and(|z| eye.eye.z > z);
        if weight <= 0. && !deck_visible {
            return;
        }
        let [w, h] = self.size;
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Reflected shoreline and quay"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &self.image,
                resolve_target: None,
                depth_slice: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::TRANSPARENT),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(Depth::Camera.attachment(&self.depth)),
            ..Default::default()
        });
        let reflected = |height: f32| {
            let flip = Mat4::from_translation(Vec3::Z * (2. * height))
                * Mat4::from_scale(Vec3::new(1., 1., -1.));
            View {
                eye: flip.transform_point3(eye.eye),
                vp: Mat4::from_scale(Vec3::new(APERTURE, APERTURE, 1.)) * eye.vp * flip,
                ..*eye
            }
        };
        if weight > 0. {
            let camera = reflected(self.settings.level);
            pass.set_viewport(0., 0., w as f32, h as f32, 0., 1.);
            self.scene.draw(&mut pass, geometry, &camera);
            if let (Some(r), Some(land)) = (&self.relief, land) {
                r.set(&mut pass);
                land.mirror(&mut pass, &camera);
            }
        }
        if let (Some(deck), Some(z)) = (&self.quay, self.settings.wet_deck)
            && eye.eye.z > z
        {
            pass.set_viewport(0., h as f32, w as f32, h as f32, 0., 1.);
            deck.draw(&mut pass, geometry, &reflected(z));
        }
    }

    pub(super) fn ocean(&self, pass: &mut RenderPass<'_>) {
        pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint16);
        pass.draw_indexed(0..EDGE * EDGE * 6, 0, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slope_mips_retain_energy_and_damp_distant_glints() {
        let bytes = waves();
        let pixels: u32 = (0..=RIPPLE.ilog2()).map(|i| (RIPPLE >> i).pow(2)).sum();
        assert_eq!(bytes.len(), pixels as usize * 4);
        let Some([x, y, _, variance]) = bytes.last_chunk::<4>() else {
            unreachable!()
        };
        assert!(x.abs_diff(128) <= 1 && y.abs_diff(128) <= 1 && *variance > 25);
    }

    #[test]
    fn ocean_indices_stay_inside_shared_grid() {
        let data = grid();
        assert_eq!(data.len(), (EDGE * EDGE * 6) as usize);
        assert!(data.iter().all(|i| u32::from(*i) < (EDGE + 1).pow(2)));
    }
}
