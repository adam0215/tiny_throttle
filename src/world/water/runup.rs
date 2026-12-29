//! Cut the mean waterline once. Each short span carries the two directions
//! in which a wave can move: out into the basin and up the actual bank.
//! A rendered cross section may fold back over itself near the crest.
use super::{
    EXCURSION, Settings, Site, View,
    crest::{Droplet, Jet, REACH as SPRAY_REACH, SPRAY_SPEED, can_shed, crest_age, noise},
};
use bytemuck::{Pod, Zeroable};
use frottle_flight::{Fixture, HeightField, WaterField, WaveGauge};
use frottle_frame::{Bounds, Frustum};
use glam::{Quat, Vec2, Vec3};
use std::cell::RefCell;
use std::ops::Range;
use wgpu::{util::DeviceExt, *};

pub(super) const LIFT: f32 = 0.18;
pub(super) const ROWS: u16 = 14;
pub(super) const REACH: f32 = 9.5;
pub(super) const BANK_GAUGE: f32 = 0.34;
pub(super) const POST_GAUGE: f32 = 0.081;
pub(super) const DELAY: f32 = 0.081;
const TILE: f32 = 3.;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Station {
    point: [f32; 2],
    normal: [f32; 2],
    // Horizontal movement per metre of elevation. Zero on a plumb post.
    climb: [f32; 2],
    radius: f32,
    strength: f32,
}

type Span = [Station; 2];

pub(in crate::world) fn layout() -> VertexBufferLayout<'static> {
    const ATTR: [VertexAttribute; 4] = vertex_attr_array![
        0=>Float32x4, 1=>Float32x4, 2=>Float32x4, 3=>Float32x4
    ];
    VertexBufferLayout {
        array_stride: size_of::<Span>() as u64,
        step_mode: VertexStepMode::Instance,
        attributes: &ATTR,
    }
}

// Use the same lower-left to upper-right diagonal as HeightField::sample.
// Always approach an edge from the wet side, even in the neighbouring
// triangle. Adjacent spans then share bit-identical end points.
fn cut([a, b, c]: [Vec3; 3]) -> Option<[Vec2; 2]> {
    let edge = |(a, b): (Vec3, Vec3)| {
        let (wet, dry) = if a.z < b.z { (a, b) } else { (b, a) };
        (wet.z < 0. && dry.z >= 0.).then(|| {
            if dry.z == 0. {
                dry.truncate()
            } else {
                wet.lerp(dry, -wet.z / (dry.z - wet.z)).truncate()
            }
        })
    };
    let mut hits = [(a, b), (b, c), (c, a)].into_iter().filter_map(edge);
    let start = hits.next()?;
    let end = hits.next()?;
    (start != end).then_some([start, end])
}

fn bank(field: HeightField<'_>, point: Vec2) -> Station {
    // Smooth only the direction at a seam. The foot stays on the triangle.
    let z = |p: Vec2| field.sample(p.x, p.y).0;
    let dx = Vec2::X * 0.115;
    let dy = Vec2::Y * 0.115;
    let down = Vec2::new(z(point - dx) - z(point + dx), z(point - dy) - z(point + dy)) / 0.23;
    let normal = down.normalize_or_zero();
    let grade = down.length();
    Station {
        point: point.into(),
        normal: normal.into(),
        climb: (-normal / grade.max(0.52)).into(),
        radius: 0.,
        strength: ((grade - 0.17) / 0.48).clamp(0., 1.),
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Positive pitch, finite line lengths bounded by the site"
)]
fn subdivide(length: f32, pitch: f32, at: impl Fn(f32) -> Station, out: &mut Vec<Span>) {
    let steps = (length / pitch).ceil() as u32;
    let mut a = at(0.);
    for i in 1..=steps {
        let b = at(i as f32 / steps as f32);
        if a.strength + b.strength > 0. {
            out.push([a, b]);
        }
        a = b;
    }
}

fn rock(site: &Site, terrain: HeightField<'_>, level: f32, out: &mut Vec<Span>) {
    const SIDE: usize = Site::GRID;
    let origin = (SIDE / 2) as f32;
    for (y, pair) in site.heights.windows(SIDE * 2).step_by(SIDE).enumerate() {
        let (lo, hi) = pair.split_at(SIDE);
        for (x, (bottom, top)) in lo.windows(2).zip(hi.windows(2)).enumerate() {
            let (&[a, b], &[c, d]) = (bottom, top) else {
                unreachable!()
            };
            if a.min(b).min(c).min(d) >= level || a.max(b).max(c).max(d) < level {
                continue;
            }
            let point = |i: usize, j: usize, z: f32| {
                ((Vec2::new(i as f32, j as f32) - origin) * site.pitch).extend(z - level)
            };
            let a = point(x, y, a);
            let b = point(x + 1, y, b);
            let c = point(x, y + 1, c);
            let d = point(x + 1, y + 1, d);
            for [start, end] in [[a, b, d], [a, d, c]].into_iter().filter_map(cut) {
                subdivide(
                    start.distance(end),
                    0.013,
                    |u| bank(terrain, start.lerp(end, u)),
                    out,
                );
            }
        }
    }
}

fn wall(f: &Fixture, terrain: HeightField<'_>, level: f32, out: &mut Vec<Span>) {
    let bounds = f.bounds();
    if f.mooring().is_some() || bounds.min[2] > level - 0.04 || bounds.max[2] < level + 0.09 {
        return;
    }
    let (p, size, rotation, round) = f.pose();
    let at = Vec3::from_array(p);
    let half = Vec3::from_array(size) * 0.5;
    let rotation = Quat::from_array(rotation);
    let axis = rotation * Vec3::Z;
    if axis.z.abs() < 0.7 || half.x.min(half.y) < 0.018 {
        return;
    }
    let climb = axis.truncate() / axis.z;
    let station = |q: Vec2, n: Vec2| {
        let face = at + rotation * q.extend(0.);
        let h = (level - face.z) / axis.z;
        let point = (face + axis * h).truncate();
        let normal = (rotation * n.extend(0.)).truncate().normalize_or_zero();
        let wet = h.abs() < half.z && terrain.sample(point.x, point.y).0 < level + 0.01;
        Station {
            point: point.into(),
            normal: normal.into(),
            climb: climb.into(),
            radius: if round { half.x } else { -1. },
            strength: if wet { 1. } else { 0. },
        }
    };
    if round {
        let tau = std::f32::consts::TAU;
        subdivide(
            half.x * tau,
            (half.x * 0.066).min(0.0105),
            |u| {
                let n = Vec2::from_angle(tau * u.fract());
                station(n * half.x, n)
            },
            out,
        );
    } else {
        for n in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
            let side = n.perp() * half.truncate();
            let centre = n * half.truncate();
            subdivide(
                2. * side.length(),
                0.015,
                |u| station(centre + side * (2. * u - 1.), n),
                out,
            );
            // Return waves fan out around a square corner. The two
            // straight walls alone would leave a dry quadrant between them.
            subdivide(
                std::f32::consts::FRAC_PI_2,
                0.14,
                |u| station(centre + side, n.lerp(n.perp(), u).normalize()),
                out,
            );
        }
    }
}

struct Patch {
    centre: Vec2,
    bounds: Bounds,
    spans: Range<u32>,
    sources: Range<usize>,
}

pub(in crate::world) struct Coast {
    spans: Buffer,
    indices: Buffer,
    patches: Vec<Patch>,
    sources: Vec<Station>,
    gauges: RefCell<Box<[WaveGauge]>>,
    level: f32,
}

// Patches are sorted by (x, y). Omit whole columns before reading bounds.
// Use the same subtraction as the exact distance test at tile boundaries.
fn strip(patches: &[Patch], x: f32, reach: f32) -> &[Patch] {
    let radius = reach + TILE;
    let first = patches.partition_point(|p| x - p.centre.x > radius);
    let last = patches.partition_point(|p| x - p.centre.x >= -radius);
    patches.get(first..last).unwrap_or_default()
}

impl Coast {
    pub(super) fn new(device: &Device, site: &Site, settings: Settings) -> Option<Self> {
        if !site.place.sea() {
            return None;
        }
        let level = settings.level;
        let terrain = HeightField::new(&site.heights, Site::GRID, site.pitch)?;
        let mut spans = Vec::new();
        rock(site, terrain, level, &mut spans);
        for f in &site.parts {
            wall(f, terrain, level, &mut spans);
        }
        if spans.is_empty() {
            return None;
        }
        let tile = |[a, _]: &Span| {
            (Vec2::from_array(a.point) / TILE)
                .floor()
                .as_ivec2()
                .to_array()
        };
        spans.sort_unstable_by_key(tile);
        let mut patches = Vec::new();
        let mut sources = Vec::new();
        let mut first = 0;
        for group in spans.chunk_by(|a, b| tile(a) == tile(b)) {
            let centre = (glam::IVec2::from_array(tile(group.first()?)).as_vec2() + 0.5) * TILE;
            let extent = TILE * 0.5 + 1.25;
            let low = (centre - extent).extend(level - EXCURSION);
            let high = (centre + extent).extend(level + EXCURSION + LIFT);
            let end = first + u32::try_from(group.len()).ok()?;
            let start = sources.len();
            sources.extend(
                group
                    .iter()
                    .step_by(3)
                    .filter_map(|&[a, b]| (a.strength > 0.52 && a.point != b.point).then_some(a)),
            );
            patches.push(Patch {
                centre,
                bounds: Bounds::new(low.into(), high.into())?,
                spans: first..end,
                sources: start..sources.len(),
            });
            first = end;
        }
        let indices: Vec<_> = (0..ROWS - 1)
            .flat_map(|i| {
                let v = 2 * i;
                [v, v + 1, v + 2, v + 2, v + 1, v + 3]
            })
            .collect();
        let buffer = |label, contents: &[u8], usage| {
            device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        Some(Self {
            spans: buffer(
                "Wet contours",
                bytemuck::cast_slice(&spans),
                BufferUsages::VERTEX,
            ),
            indices: buffer(
                "Wave cross section",
                bytemuck::cast_slice(&indices),
                BufferUsages::INDEX,
            ),
            patches,
            gauges: RefCell::new(
                vec![WaveGauge::default(); sources.len().min(1024)].into_boxed_slice(),
            ),
            sources,
            level,
        })
    }

    pub(super) fn spray(&self, field: WaterField<'_>, view: &View, emit: &mut impl FnMut(Droplet)) {
        let eye = view.eye;
        let z = eye.z - self.level;
        if z.abs() > SPRAY_REACH {
            return;
        }
        let mut gauges = self.gauges.borrow_mut();
        let slots = gauges.len();
        if slots == 0 {
            return;
        }
        let camera = view.frustum();
        for patch in self.visible(eye, &camera, SPRAY_REACH) {
            if let Some(sources) = self.sources.get(patch.sources.clone()) {
                for (i, source) in patch.sources.clone().zip(sources) {
                    let gauge = gauges
                        .get_mut(i % slots)
                        .unwrap_or_else(|| unreachable!("nonempty bank gauges"));
                    if let Some(jet) = source.breaker(gauge, field, self.level, eye, view.time) {
                        jet.draw(view.time, emit);
                    }
                }
            }
        }
    }

    fn visible(&self, eye: Vec3, camera: &Frustum, reach: f32) -> impl Iterator<Item = &Patch> {
        let z = eye.z - self.level;
        strip(&self.patches, eye.x, reach)
            .iter()
            .filter(move |patch| {
                (eye.truncate() - patch.centre).extend(z).length_squared() <= (reach + TILE).powi(2)
                    && camera.intersects(patch.bounds)
            })
    }

    pub(in crate::world) fn draw(
        &self,
        pass: &mut RenderPass<'_>,
        pipeline: &RenderPipeline,
        eye: Vec3,
        camera: &Frustum,
    ) {
        let z = eye.z - self.level;
        if z.abs() > REACH {
            return;
        }
        let mut bound = false;
        let mut run = 0..0;
        let count = u32::from(ROWS - 1) * 6;
        for patch in self.visible(eye, camera, REACH) {
            if !bound {
                pass.set_pipeline(pipeline);
                pass.set_vertex_buffer(0, self.spans.slice(..));
                pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint16);
                bound = true;
            }
            if patch.spans.start != run.end {
                if !run.is_empty() {
                    pass.draw_indexed(0..count, 0, run);
                }
                run = patch.spans.clone();
            } else {
                run.end = patch.spans.end;
            }
        }
        if !run.is_empty() {
            pass.draw_indexed(0..count, 0, run);
        }
    }
}

// Keep these two scalars in step with the pressure and lift of the sheet.
// The Metal gauge also compares them between the nodes of the shore map.
pub(super) fn incident_load(h: f32, rise: f32, approach: f32, incidence: f32, post: bool) -> f32 {
    let drive = (h + 0.046 * rise + 0.038 * approach).max(0.)
        + 0.128 * rise.max(0.)
        + 0.044 * approach.max(0.);
    drive * (0.52 + 0.48 * incidence) * if post { 1.21 } else { 1.95 }
}

pub(super) fn breaker_head(pulse: f32, post: bool) -> f32 {
    let lift = if post { 0.073 } else { 0.151 };
    0.17 * (1. - (-9.24 * lift * pulse).exp2())
}

impl Station {
    // Sample the launch, not the current wave. Rewinding thus restores
    // the same drops without a second history or a readback from Metal.
    fn breaker(
        &self,
        probe: &mut WaveGauge,
        field: WaterField<'_>,
        level: f32,
        eye: Vec3,
        now: f32,
    ) -> Option<Jet> {
        let point = Vec2::from_array(self.point);
        if point.extend(level).distance_squared(eye) > SPRAY_REACH * SPRAY_REACH {
            return None;
        }
        let salt = point.x.to_bits().rotate_left(17) ^ point.y.to_bits();
        let seed = salt.wrapping_mul(0x85eb_ca6b);
        let period = 0.33 + 0.26 * noise(seed.rotate_left(11));
        let age = crest_age(now + period * noise(seed), period);
        if age >= 0.25 {
            return None;
        }
        let time = now - age;
        let post = self.radius > 0.;
        let out = Vec2::from_array(self.normal);
        let gauge = point + out * if post { POST_GAUGE } else { BANK_GAUGE };
        let [primary, ..] = WaterField::BANDS;
        let incoming = Vec2::from_array(primary.direction);
        let k = ((0.88 - out.dot(incoming)) / 1.88).clamp(0., 1.);
        let incidence = k * k * (3. - 2. * k);
        let delay = (self.radius * 1.35).clamp(0., 0.32) * (1. - incidence);
        let wave = probe.incident(field, gauge.x, gauge.y, time - delay - DELAY);
        let rise = wave.rise_mps;
        if wave.depth_m <= 0. || rise < 0.018 {
            return None;
        }
        let approach = Vec2::from_array(wave.slope).dot(out);
        let force = incident_load(wave.height_m - level, rise, approach, incidence, post);
        if force < 0.008 + 0.019 * noise(seed.rotate_left(8)) {
            return None;
        }
        let pulse = 1. - (-51. * force).exp2();
        let speed = (0.45 + 0.46 * pulse + 1.9 * rise).min(SPRAY_SPEED);
        if !can_shed(now - time, speed) {
            return None;
        }
        let head = breaker_head(pulse, post) * self.strength;
        // The gauge is offshore. Use it to place the foot along the
        // slope, then measure the actual surface below the falling bead.
        let distance = if post { 0.022 } else { 0.036 };
        let mut at =
            point + Vec2::from_array(self.climb) * (wave.height_m - level + head) + out * distance;
        if post {
            at += (incoming - incoming.dot(out) * out) * (2.1 * head * 0.124);
        }
        let height = field.height_depth(at.x, at.y, time).0 + head * 0.94;
        let turn = noise(seed.rotate_right(11)) - 0.5;
        let throw = out * (0.13 + 0.42 * pulse) + out.perp() * (turn * 0.91);
        Some(Jet {
            at: at.extend(height),
            velocity: throw.extend(speed),
            time,
            seed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Place, TestSite};

    #[test]
    fn a_shore_strip_keeps_both_columns_at_the_exact_reach() -> Result<(), &'static str> {
        let bounds = Bounds::new([-1.; 3], [1.; 3]).ok_or("bounds")?;
        let columns = [-12., -10.5, -10.5, 0., 10.5, 10.5, 12.];
        let patches = columns.map(|x| Patch {
            centre: Vec2::new(x, 0.),
            bounds,
            spans: 0..1,
            sources: 0..1,
        });
        for x in [-120., -1.5, 0., 1.5, 120.] {
            for reach in [SPRAY_REACH, REACH] {
                let expected = columns
                    .iter()
                    .copied()
                    .filter(|v| (x - v).abs() <= reach + TILE);
                assert!(
                    strip(&patches, x, reach)
                        .iter()
                        .map(|p| p.centre.x)
                        .eq(expected)
                );
            }
        }
        Ok(())
    }

    #[test]
    fn a_rising_front_runs_higher_than_its_return_and_drains_to_zero() {
        let lift = |rise, incidence, post| {
            let load = incident_load(0.007, rise, 0., incidence, post);
            breaker_head(1. - (-51. * load).exp2(), post)
        };
        let post = lift(0.1, 1., true);
        let rock = lift(0.1, 1., false);
        assert!(post > lift(0.1, 0., true));
        assert!(post > lift(-0.1, 1., true));
        assert!(rock > post && rock < LIFT);
        assert_eq!(incident_load(0., -0.1, -0.03, 1., false), 0.);
        assert_eq!(breaker_head(0., true), 0.);
        assert!(breaker_head(1., false) < LIFT);
    }

    #[test]
    fn neighbouring_wet_triangles_meet_on_the_same_diagonal() -> Result<(), &'static str> {
        let a = Vec3::new(0., 0., -0.5);
        let b = Vec3::new(1., 0., 0.25);
        let c = Vec3::new(0., 1., -0.25);
        let d = Vec3::new(1., 1., 0.5);
        let [start, mid] = cut([a, b, d]).ok_or("wet lower triangle")?;
        let [shared, end] = cut([a, d, c]).ok_or("wet upper triangle")?;
        assert_eq!(mid, shared);
        assert_eq!(mid, Vec2::splat(0.5));
        assert!(start.abs_diff_eq(Vec2::new(2. / 3., 0.), 1e-6));
        assert!(end.abs_diff_eq(Vec2::new(1. / 3., 1.), 1e-6));
        assert_eq!(cut([a, b.with_z(0.), c]), None);
        assert_eq!(cut([a, c, d.with_z(-0.2)]), None);
        Ok(())
    }

    #[test]
    fn a_sloped_bank_keeps_a_rising_film_against_the_stone() -> Result<(), &'static str> {
        // z = x + 0.5y. Rising 10 cm moves the waterline 8 cm in x and
        // 4 cm in y, independently of the diagonal shared by these faces.
        let field = HeightField::new(&[-0.75, 0.25, -0.25, 0.75], 2, 1.).ok_or("bank")?;
        let face = bank(field, Vec2::ZERO);
        let p = Vec2::from_array(face.climb) * 0.1;
        assert!(p.abs_diff_eq(Vec2::new(0.08, 0.04), 1e-6));
        assert!((field.sample(p.x, p.y).0 - 0.1).abs() < 1e-6);
        assert!(p.dot(Vec2::from_array(face.normal)) < 0.);
        Ok(())
    }

    #[test]
    fn the_cut_wraps_a_raking_post_and_leaves_a_dry_beam_alone() -> Result<(), &'static str> {
        let sea = HeightField::new(&[-2.; 4], 2, 1.).ok_or("sea")?;
        let q = Quat::from_rotation_y(0.41);
        let f = Fixture::new([0.; 3], [0.24, 0.24, 2.], q.into(), true).ok_or("post")?;
        let mut spans = Vec::new();
        wall(&f, sea, 0., &mut spans);
        let [first, .., last] = spans.as_slice() else {
            return Err("unresolved post");
        };
        let [first, _] = first;
        let [_, last] = last;
        assert_eq!(first.point, last.point);
        for [a, b] in &spans {
            let at = Vec2::from_array(a.point);
            assert!(at.distance(Vec2::from_array(b.point)) < 0.022);
            for z in [-0.06, 0., 0.12] {
                let p = at + z * Vec2::from_array(a.climb);
                let local = q.conjugate() * p.extend(z);
                assert!((local.truncate().length() - 0.12).abs() < 1e-6);
            }
        }
        let bridge = Fixture::new([0., 0., 1.], [1., 0.2, 0.3], Quat::IDENTITY.into(), false)
            .ok_or("beam")?;
        spans.clear();
        wall(&bridge, sea, 0., &mut spans);
        assert!(spans.is_empty());
        Ok(())
    }

    #[test]
    fn a_square_pile_has_a_continuous_returning_front() -> Result<(), &'static str> {
        let sea = HeightField::new(&[-2.; 4], 2, 1.).ok_or("sea")?;
        let pile =
            Fixture::new([0.; 3], [0.26, 0.19, 1.], Quat::IDENTITY.into(), false).ok_or("pile")?;
        let mut spans = Vec::new();
        wall(&pile, sea, 0., &mut spans);
        assert!(!spans.is_empty());
        let front = |s: Station| Vec2::from_array(s.point) + Vec2::from_array(s.normal) * 0.25;
        for (&[a, b], &[c, _]) in spans.iter().zip(spans.iter().cycle().skip(1)) {
            assert!(front(a).distance(front(b)) < 0.045);
            assert!(front(b).abs_diff_eq(front(c), 1e-6));
        }
        Ok(())
    }

    #[test]
    fn spray_starts_on_a_rising_edge_and_rewinds_without_history() -> Result<(), &'static str> {
        use frottle_flight::{GRAVITY, WaterCell};

        let still = [WaterCell {
            depth_m: 2.,
            ..WaterCell::default()
        }; 4];
        let sea = still.map(|c| WaterCell { amplitude: 1., ..c });
        let flat = WaterField::new(&still, 2, 1., 0.).ok_or("still water")?;
        let waves = WaterField::new(&sea, 2, 1., 0.)
            .ok_or("sea")?
            .with_chop(true);
        let face = Station {
            point: [-0.08, -0.06],
            normal: [-0.8, -0.6],
            climb: [0.; 2],
            radius: 0.1,
            strength: 1.,
        };
        let eye = Vec3::Z;
        let mut probe = WaveGauge::default();
        let mut count = 0;
        let allocations = allocation_counter::measure(|| {
            for frame in 0..1200 {
                let now = frame as f32 / 60.;
                assert!(face.breaker(&mut probe, flat, 0., eye, now).is_none());
                assert!(face.breaker(&mut probe, waves, 0., eye * 9., now).is_none());
                if let Some(jet) = face.breaker(&mut probe, waves, 0., eye, now) {
                    let at = Vec2::from_array(face.point) + 0.081 * Vec2::from_array(face.normal);
                    let strike = waves.sample(at.x, at.y, jet.time - 0.081);
                    let base = waves.sample(jet.at.x, jet.at.y, jet.time);
                    assert!(strike.rise_mps > 0. && jet.at.z > base.height_m);
                    assert!(jet.velocity.dot(Vec3::new(-0.8, -0.6, 0.)) > 0.);
                    let _ = face.breaker(&mut probe, waves, 0., eye, now + 5.);
                    assert!(face.breaker(&mut probe, waves, 0., eye, now) == Some(jet));
                    jet.draw(now, &mut |drop| {
                        let initial = drop.velocity.z + GRAVITY * drop.age;
                        let lift = drop.age * (initial - 0.5 * GRAVITY * drop.age);
                        assert!((drop.point.z - jet.at.z - lift).abs() < 1e-6);
                        count += 1;
                    });
                }
            }
        });
        assert_eq!(allocations.count_total, 0);
        assert!(count > 0);
        Ok(())
    }

    #[test]
    fn the_pier_pile_and_the_exposed_skerry_both_have_wet_edges() -> Result<(), &'static str> {
        let scene = TestSite::for_place(Place::Skaret);
        let terrain = scene.course().terrain.ok_or("seabed")?;
        let mut spans = Vec::new();
        rock(&scene.site, terrain, 0., &mut spans);
        let rock = Vec2::new(-62., -18.5);
        assert!(
            spans
                .iter()
                .any(|[a, _]| rock.distance(Vec2::from_array(a.point)) < 0.15 && a.strength > 0.5)
        );
        for [a, b] in &spans {
            assert!(Vec2::from_array(a.point).distance(Vec2::from_array(b.point)) < 0.035);
            for [x, y] in [a.point, b.point] {
                assert!(
                    terrain.sample(x, y).0.abs() < 0.001,
                    "off shore at ({x}, {y})"
                );
            }
        }
        spans.clear();
        for f in &scene.site.parts {
            wall(f, terrain, 0., &mut spans);
        }
        let post = Vec2::new(-50.382, -5.428);
        let count = spans
            .iter()
            .filter(|[a, _]| post.distance(Vec2::from_array(a.point)) < 0.16 && a.radius > 0.)
            .count();
        assert!(count >= 32, "{count} spans around the pile");
        Ok(())
    }
}
