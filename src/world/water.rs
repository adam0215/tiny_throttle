//! Reflected silhouettes, shallow-water transmission and wind ripples.
//! The mirror and cached deck shadows are independent of the active colour
//! target. A small rectangle in the shore atlas carries live disturbances.
use super::surfaces::unorm as channel;
use super::{
    Craft, Depth, Geometry, View,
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
        WaterField::MAX_SWELL_M
    );
    let spectrum = WaterField::BANDS.iter().chain(&WaterField::CHOP);
    for band in spectrum.clone() {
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
    writeln!(source, "); const SEA_SIDE={}u;", Lattice::SIDE)
        .unwrap_or_else(|_| unreachable!("writing into a string"));
    let [low, high] = WaterField::response_omega();
    let [x, y] = harbour::ORIGIN.to_array();
    writeln!(
        source,
        "const RETURN_RATE=vec2f({low:?},{high:?});
        const RETURN_STEP={:?}; const RETURN_LIMIT={:?};
        const BASIN_ORIGIN=vec2f({x:?},{y:?}); const BASIN_GRID={:?};
        const BASIN_SIZE=vec2i({},{}); const BREAKER_ROWS={}u;
        const BREAKER_REACH={:?}; const BREAK_DELAY={:?}; const SHEET_SAMPLES={}u;
        const POST_GAUGE={:?}; const BANK_GAUGE={:?};
        const CROWN_SECTIONS={}u; const CROWN_ROWS={}u; const SPRAY_COUNT={}u;",
        WaterField::RESPONSE_UNIT_M,
        WaterField::MAX_RETURN_M,
        harbour::PITCH,
        harbour::WIDTH,
        harbour::HEIGHT,
        runup::ROWS,
        runup::REACH,
        runup::DELAY,
        super::SAMPLES,
        runup::POST_GAUGE,
        runup::BANK_GAUGE,
        super::spray::SECTORS,
        super::spray::ROWS,
        super::spray::INSTANCES
    )
    .unwrap_or_else(|_| unreachable!("writing into a string"));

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
        for (i, wave) in spectrum.clone().enumerate() {
            if i == WaterField::BANDS.len() {
                source.push_str("if place_id()==1. || place_id()==3. {\n");
            }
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
        source.push_str("}\nreturn total; }\n");
    }
    source
}

pub(super) struct Water {
    pub image: TextureView,
    pub bed: TextureView,
    wake: std::cell::RefCell<wake::Wake>,
    samples: TextureView,
    depth: TextureView,
    indices: Buffer,
    sections: Buffer,
    pub(super) runup: Option<runup::Coast>,
    walls: crest::Walls,
    tiled: bool,
    scene: ReflectedScene,
    airframe: Mirror,
    relief: Option<Mirror>,
    quay: Option<ReflectedScene>,
    size: [u32; 2],
    settings: Settings,
    pub(super) coverage: visibility::Coverage,
}

/// One immutable course plus optional water and smoke for a run of pilot
/// ticks. The flight kernel receives only borrowed surface samples.
pub struct FlightScene<'a> {
    course: frottle_flight::Course<'a>,
    air: Option<&'a super::drift::Drift>,
    surface: Option<(std::cell::RefMut<'a, wake::Wake>, f32)>,
}

impl<'a> From<frottle_flight::Course<'a>> for FlightScene<'a> {
    fn from(course: frottle_flight::Course<'a>) -> Self {
        Self {
            course,
            air: None,
            surface: None,
        }
    }
}

impl<'a> From<&'a super::World> for FlightScene<'a> {
    fn from(world: &'a super::World) -> Self {
        let surface = world
            .maps
            .water
            .as_ref()
            .map(|w| (w.wake.borrow_mut(), w.settings.level));
        Self {
            course: world.course(),
            air: Some(&world.drift),
            surface,
        }
    }
}

impl<'a> FlightScene<'a> {
    pub fn course(&self) -> frottle_flight::Course<'a> {
        self.course
    }

    pub fn at(
        &mut self,
        quad: &frottle_flight::Quad,
        splash: Option<super::Splash>,
    ) -> frottle_flight::Course<'_> {
        let mut course = self.course;
        if let Some(air) = self.air {
            air.fly(quad);
        }
        if let Some((wake, level)) = &mut self.surface
            && let Some(field) = course.water
            && let Some((patch, boats)) = wake.contact(quad, splash, course, *level)
        {
            course.water = Some(field.with_wake(patch).with_moorings(boats));
        }
        course
    }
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

// Each two-metre section follows the centreline used to cut the river
// bed. The dense patch resolves the same waves as the ocean. Outside the
// 23 m displacement radius the entire section is a single flat quad.
// The two draws share end points. No fragment has to kill a dry sample.
const CROSS: u16 = 84;
const STEPS: u16 = 12;
const SECTIONS: u32 = 512;

pub(super) fn layout() -> VertexBufferLayout<'static> {
    const ATTR: [VertexAttribute; 1] = vertex_attr_array![0=>Float32x3];
    VertexBufferLayout {
        array_stride: 12,
        step_mode: VertexStepMode::Instance,
        attributes: &ATTR,
    }
}

fn channel_grid() -> Vec<u16> {
    let last = (CROSS + 1) * STEPS;
    let mut result = vec![0, CROSS, last + CROSS, 0, last + CROSS, last];
    for row in 0..STEPS {
        for col in 0..CROSS {
            let a = row * (CROSS + 1) + col;
            let b = a + CROSS + 1;
            result.extend([a, a + 1, b + 1, a, b + 1, b]);
        }
    }
    result
}

fn channel_sections(bank: fn(f32) -> f32) -> Vec<[f32; 3]> {
    (-256_i16..256)
        .map(|k| {
            let y = 2. * f32::from(k);
            [bank(y), bank(y + 2.), y]
        })
        .collect()
}

fn dense_sections(y: f32) -> std::ops::Range<u32> {
    let bounds = Vec2::new((y * 0.5 + 244.).floor(), (y * 0.5 + 268.).ceil())
        .clamp(Vec2::ZERO, Vec2::splat(512.))
        .as_uvec2();
    bounds.x..bounds.y
}

// Send the shore page and the cached pages straight to their own rows.
// Avoid assembling another 8–12 MiB host copy during a scene change.
fn upload(device: &Device, queue: &Queue, shore: &Shore, footprints: &[u8]) -> TextureView {
    const SIDE: usize = super::mesh::contact::SIZE;
    const PAGE: usize = SIDE * SIDE * 4;
    debug_assert_eq!(shore.atlas.len(), PAGE);
    debug_assert!(footprints.len() == PAGE || footprints.len() == 2 * PAGE);
    let width = u32::try_from(SIDE).unwrap_or_else(|_| unreachable!("ground width"));
    // The wake starts at row 2052 in every water world. Traffic, when
    // present, occupies the last square page below the water fields.
    let (contacts, traffic) = footprints.split_at(PAGE);
    let mut surface = vec![0; 128 * SIDE * 4];
    foam::write(&mut surface);
    let drops = bytemuck::cast_slice(&super::spray::LAUNCH);
    if let Some(target) = surface.get_mut(256 * 4..256 * 4 + drops.len()) {
        target.copy_from_slice(drops);
    }
    let pages = [
        shore.atlas.as_slice(),
        contacts,
        &surface,
        bytemuck::cast_slice(&shore.harbour.echoes),
        bytemuck::cast_slice(&shore.harbour.boundary),
        traffic,
    ];
    let rows = |page: &[u8]| {
        u32::try_from(page.len() / (SIDE * 4)).unwrap_or_else(|_| unreachable!("ground rows"))
    };
    let atlas = device.create_texture(&TextureDescriptor {
        label: Some("Shore, contact and traffic"),
        size: extent([width, pages.map(rows).into_iter().sum(), 1]),
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mut y = 0;
    for page in pages.into_iter().filter(|page| !page.is_empty()) {
        let height = rows(page);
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
        y += height;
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

#[cfg(any(test, feature = "native"))]
pub(super) mod alignment;
mod buoyancy;
mod crest;
mod film;
mod foam;
mod harbour;
mod lattice;
pub(super) mod runup;
mod shore;
mod tank;
mod visibility;
mod wake;
pub(super) use crest::Droplet;
pub(super) use lattice::Lattice;
pub(super) use shore::Shore;
pub(super) use visibility::EXCURSION;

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
        let tiled = site.place == super::Place::Skaret;
        let (cells, rows) = if let Some(bank) = settings.channel {
            (channel_grid(), channel_sections(bank))
        } else if tiled {
            (Lattice::indices(), vec![[0.; 3]])
        } else {
            (grid(), vec![[0.; 3]])
        };
        let sections = info.device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Fixed channel centreline"),
            contents: bytemuck::cast_slice(&rows),
            usage: BufferUsages::VERTEX,
        });
        let indices = info.device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Water surface indices"),
            contents: bytemuck::cast_slice(&cells),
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
        // Thin rails cross several reflection texels in a single turn.
        // Resolve colour and coverage together, retaining only the resolved
        // image after Metal finishes the tile.
        let samples =
            super::frame_attachment(info.device, width, total, TextureFormat::Rgba16Float);
        let depth = super::frame_attachment(info.device, width, total, TextureFormat::Depth32Float);
        let bed = upload(info.device, info.queue, &site.shore, footprints);
        let clipped = |name| Mirror::new(info, uniform, name, "reflection_radiance");
        let build = |vertex, height| ReflectedScene {
            silhouettes: Silhouettes::new(info.device, info.geometry, height),
            dry: Mirror::new(info, uniform, vertex, "dry_reflection"),
            crossing: clipped(vertex),
        };
        Some(Self {
            image,
            samples,
            depth,
            indices,
            sections,
            runup: runup::Coast::new(info.device, site, settings),
            walls: crest::Walls::new(&site.shore.harbour.boundary),
            tiled,
            bed,
            wake: std::cell::RefCell::new(wake::Wake::new(site.fleet.outlines.clone())),
            size: [width, height],
            settings,
            coverage: visibility::Coverage::build(site, settings),
            scene: build("mirror_model", settings.level),
            airframe: Mirror::new(info, uniform, "mirror_airframe", "aircraft_light"),
            relief: info.land.map(|_| clipped("relief_mirror")),
            quay: settings.wet_deck.map(|z| build("mirror_quay", z)),
        })
    }

    pub(super) fn set_paddles(&mut self, centre: Option<Vec2>) {
        self.wake.get_mut().set_paddles(centre);
    }

    pub(super) fn disturb(
        &self,
        queue: &Queue,
        view: &View,
        jet: super::drift::Jet,
        course: frottle_flight::Course<'_>,
        frame: &mut super::Uniforms,
    ) {
        let mut wake = self.wake.borrow_mut();
        let tile = wake.update(
            queue,
            self.bed.texture(),
            view,
            jet,
            course,
            self.settings.level,
        );
        if tile[3] > 0. {
            wake.correct(&mut frame.moorings, view.time);
        }
        if view.eye.z < self.settings.level + EXCURSION
            && let Some(field) = course.water
        {
            frame.immersion = wake.immersion(field, view);
        }
        frame.wake = tile;
        frame.rebound = wake.surface.rebound.parameters(view.time);
    }

    pub(super) fn drift(&self) -> [f32; 2] {
        self.settings.drift
    }

    pub(super) fn trail(&self, view: &View, release: impl FnMut(u32, Vec3, f32)) {
        self.wake.borrow().trail(view, release);
    }

    pub(super) fn relight(&mut self, info: &Capture<'_>, uniform: &Buffer) {
        let update = |mirror: &mut Mirror| {
            mirror.group = Mirror::bindings(info, uniform, &mirror.pipeline);
        };
        for scene in std::iter::once(&mut self.scene).chain(&mut self.quay) {
            update(&mut scene.dry);
            update(&mut scene.crossing);
        }
        update(&mut self.airframe);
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
        craft: Option<&Craft>,
    ) {
        let deck_visible = self.settings.wet_deck.is_some_and(|z| eye.eye.z > z);
        if weight <= 0. && !deck_visible {
            return;
        }
        let [w, h] = self.size;
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Reflected shoreline and quay"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &self.samples,
                resolve_target: Some(&self.image),
                depth_slice: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::TRANSPARENT),
                    store: StoreOp::Discard,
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
        let aircraft = |pass: &mut RenderPass<'_>, camera: &View, level, plane| {
            if let Some(craft) = craft {
                let pixels = reflected_diameter(camera, level, h);
                if pixels < 2. {
                    return;
                }
                self.airframe.set(pass);
                if pixels > 128. {
                    craft.draw_instances(pass, plane..plane + 1);
                } else {
                    craft.draw_silhouette(pass, plane);
                }
            }
        };
        if weight > 0. {
            let camera = reflected(self.settings.level);
            pass.set_viewport(0., 0., w as f32, h as f32, 0., 1.);
            self.scene.draw(&mut pass, geometry, &camera);
            if let (Some(r), Some(land)) = (&self.relief, land) {
                r.set(&mut pass);
                land.mirror(&mut pass, &camera, &self.settings);
            }
            aircraft(&mut pass, &camera, self.settings.level, 0);
        }
        if let (Some(deck), Some(z)) = (&self.quay, self.settings.wet_deck)
            && eye.eye.z > z
        {
            pass.set_viewport(0., h as f32, w as f32, h as f32, 0., 1.);
            let camera = reflected(z);
            deck.draw(&mut pass, geometry, &camera);
            aircraft(&mut pass, &camera, z, 1);
        }
    }

    pub(super) fn ocean(
        &self,
        pass: &mut RenderPass<'_>,
        eye: Vec3,
        camera: &frottle_frame::Frustum,
        lattice: &Lattice,
    ) {
        pass.set_vertex_buffer(0, self.sections.slice(..));
        pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint16);
        if self.settings.channel.is_some() {
            let dense = dense_sections(eye.y);
            if dense.start > 0 {
                pass.draw_indexed(0..6, 0, 0..dense.start);
            }
            if dense.end < SECTIONS {
                pass.draw_indexed(0..6, 0, dense.end..SECTIONS);
            }
            if !dense.is_empty() {
                pass.draw_indexed(6..6 + 6 * u32::from(CROSS) * u32::from(STEPS), 0, dense);
            }
        } else if self.tiled {
            lattice.visible(camera, self.settings.level, |run| {
                pass.draw_indexed(run, 0, 0..1)
            });
        } else {
            pass.draw_indexed(0..EDGE * EDGE * 6, 0, 0..1);
        }
    }
}

// Most FPV frames have the aircraft directly below the mirror frustum.
// Test the *reflected* eye, with the same overscan as distorted wave taps.
fn reflected_diameter(camera: &View, level: f32, height: u32) -> f32 {
    let center = camera.body.w_axis.truncate();
    let radius = 1.12 * camera.drone.radius_m();
    if center.z + radius <= level + 0.015 {
        return 0.;
    }
    let scale = camera.vp.row(1).truncate().length();
    let pixels = height as f32 * scale * radius;
    let depth = camera.vp.row(3).dot(center.extend(1.));
    if depth >= pixels * 0.5 + radius
        || !frottle_frame::Bounds::around(center.into(), radius)
            .is_some_and(|bounds| camera.frustum().intersects(bounds))
    {
        return 0.;
    }
    // Measure against the near side of the bounding sphere. Use the full
    // model as soon as the shadow silhouette would span a reflection texel.
    pixels / (depth - radius).max(0.001)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reflected_aircraft_is_clipped_to_its_plane_and_projected_size() {
        use glam::camera::rh::view;

        let eye = Vec3::new(0., 0., -0.5);
        let vp = View::projection(1., 1.8) * view::look_to_mat4(eye, Vec3::X, Vec3::Z);
        let visible = |at, height| {
            let camera = View {
                body: Mat4::from_translation(at),
                eye,
                vp,
                fpv: true,
                showcase: false,
                time: 0.,
                rpm: [0.; 4],
                drone: Default::default(),
                airflow: [0.; 3],
                wind: [0.; 2],
                phase: None,
                splash: None,
            };
            reflected_diameter(&camera, 0., height) >= 2.
        };
        assert!(visible(Vec3::new(2., 0., 0.21), 512));
        assert!(!visible(Vec3::new(-2., 0., 0.21), 512));
        assert!(!visible(Vec3::new(2., 0., -0.31), 512));
        assert!(!visible(Vec3::new(130., 0., 0.21), 128));
    }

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
    fn stream_edges_bury_in_the_bank_and_every_displaced_wave_gets_dense_rows()
    -> Result<(), &'static str> {
        let place = crate::world::Place::Appelbacken;
        let water = place.water().ok_or("no water")?;
        let path = water.channel.ok_or("no channel")?;
        let rows = channel_sections(path);
        assert_eq!(rows.len(), SECTIONS as usize);
        let indices = channel_grid();
        assert_eq!(
            indices.len(),
            6 + 6 * usize::from(CROSS) * usize::from(STEPS)
        );
        assert!(indices.iter().all(|i| *i < (CROSS + 1) * (STEPS + 1)));
        for [start, end, y] in rows {
            for step in 0..=STEPS {
                let t = f32::from(step) / f32::from(STEPS);
                let center = start + (end - start) * t;
                let at = y + 2. * t;
                for x in [center - 7., center + 7.] {
                    let z = place.ground_triangle(x, at).0;
                    assert!(
                        z > water.level + frottle_flight::WaterField::MAX_RISE_M,
                        "channel stops in open water at {x}, {at}, {z}"
                    );
                }
            }
        }
        for k in -1120_i16..=1120 {
            let eye = f32::from(k) * 0.5;
            let visible = dense_sections(eye);
            assert!(visible.start <= visible.end && visible.end <= SECTIONS);
            for section in -256_i16..256 {
                let d = f32::from(section) * 2. + 1. - eye;
                if d.abs() < 24. {
                    assert!(visible.contains(&u32::from(section.abs_diff(-256))));
                }
            }
        }
        Ok(())
    }

    #[test]
    fn ocean_indices_stay_inside_shared_grid() {
        let data = grid();
        assert_eq!(data.len(), (EDGE * EDGE * 6) as usize);
        assert!(data.iter().all(|i| u32::from(*i) < (EDGE + 1).pow(2)));
    }
}
