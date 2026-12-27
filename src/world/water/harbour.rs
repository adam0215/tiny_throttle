//! Scattering from the actual waterline. Solve only the difference between
//! open water and a reflecting basin. Two frequencies fit in one RGBA texel,
//! so the cost during flight is independent of the number of walls and posts.
use super::{Site, channel};
use frottle_flight::{HeightField, WaterCell, WaterField};
use glam::{Quat, Vec2, Vec3, Vec4};

pub(super) const WIDTH: usize = super::super::mesh::contact::SIZE;
pub(super) const HEIGHT: usize = 320;
pub(super) const ORIGIN: Vec2 = Vec2::new(-85.5, -39.);
pub(super) const PITCH: f32 = 1. / 6.;
const COUNT: usize = WIDTH * HEIGHT;

#[derive(Default)]
pub(in crate::world) struct Harbour {
    pub(super) echoes: Vec<[u8; 4]>,
    pub(super) boundary: Vec<[u8; 4]>,
}

impl Harbour {
    pub(in crate::world) fn apply<'a>(&'a self, open: WaterField<'a>) -> WaterField<'a> {
        if self.echoes.is_empty() {
            return open;
        }
        open.with_scattering(&self.echoes, WIDTH, ORIGIN.into(), PITCH)
            .unwrap_or_else(|| unreachable!("rectangular wave field"))
    }

    pub(super) fn build(site: &Site, cells: &[WaterCell]) -> Self {
        if site.place != crate::world::Place::Skaret {
            return Self::default();
        }
        let terrain = HeightField::new(&site.heights, Site::GRID, site.pitch)
            .unwrap_or_else(|| unreachable!("surveyed terrain"));
        let mut distance = (0..COUNT)
            .map(|i| {
                let p = position(i);
                let z = terrain.sample(p.x, p.y).0;
                if z >= 0. { 0. } else { 4. }
            })
            .collect::<Vec<_>>();
        stamp(&mut distance, site);
        let driver = radiation(&mut distance, site, cells);
        distances(&mut distance);
        let wave = |i| incident(position(i), cells, site.pitch, 0.);
        let echoes = solve(&distance, |i, j| wave(i) - wave(j) + driver.force(j));
        let boundary = distance
            .iter()
            .zip(&echoes)
            .enumerate()
            .map(|(i, (&d, phasor))| {
                let at = |j| distance.get(j).copied().unwrap_or(d);
                let n = Vec2::new(
                    at(i + 1) - at(i.wrapping_sub(1)),
                    at(i + WIDTH) - at(i.wrapping_sub(WIDTH)),
                )
                .normalize_or_zero();
                let [a, b, c, e] = phasor.map(|v| f32::from(v) - 128.);
                // Envelope of the two reflected bands. Use it to distinguish
                // an exposed face from a quiet lee at the same shore distance.
                let exposure = (a.hypot(b) + c.hypot(e)) * WaterField::RESPONSE_UNIT_M;
                [
                    channel(0.5 + 0.5 * n.x),
                    channel(0.5 + 0.5 * n.y),
                    channel(d * 0.25),
                    channel(exposure / 0.019),
                ]
            })
            .collect();

        Self { echoes, boundary }
    }
}

fn position(i: usize) -> Vec2 {
    ORIGIN + Vec2::new((i % WIDTH) as f32, (i / WIDTH) as f32) * PITCH
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Clipped to the finite harbour grid"
)]
fn stamp(distance: &mut [f32], site: &Site) {
    for f in &site.parts {
        if f.mooring()
            .and_then(|i| site.fleet.outlines.get(usize::from(i)))
            .is_some_and(|o| o.valid())
        {
            continue;
        }
        let bounds = f.bounds();
        if bounds.min[2] > 0.04 || bounds.max[2] < -0.035 {
            continue;
        }
        let grid = |p: [f32; 3]| (Vec3::from_array(p).truncate() - ORIGIN) / PITCH;
        let lo = (grid(bounds.min) - 1.).max(Vec2::ZERO);
        let hi = (grid(bounds.max) + 1.).min(Vec2::new(WIDTH as f32 - 1., HEIGHT as f32 - 1.));
        if !lo.cmple(hi).all() {
            continue;
        }
        let (p, size, rotation, round) = f.pose();
        let inverse = Quat::from_array(rotation).conjugate();
        let half = Vec3::from_array(size) * 0.5;
        let center = Vec3::from_array(p);
        for y in lo.y as usize..=hi.y as usize {
            for x in lo.x as usize..=hi.x as usize {
                let i = y * WIDTH + x;
                let local = inverse * (position(i).extend(0.) - center);
                let d = if round {
                    local.truncate().length() - half.x
                } else {
                    (local.abs() - half).truncate().max_element()
                };
                if local.z.abs() < half.z + 0.04
                    && let Some(cell) = distance.get_mut(i)
                {
                    // A half-covered post must still interrupt flux.
                    *cell = cell.min(d - 0.032);
                }
            }
        }
    }
}

fn distances(field: &mut [f32]) {
    for reverse in [false, true] {
        let step = if reverse { 1_isize } else { -1 };
        let row = step * WIDTH.cast_signed();
        for j in WIDTH + 1..COUNT - WIDTH - 1 {
            let i = if reverse { COUNT - 1 - j } else { j };
            if i % WIDTH == 0 || (i + 1).is_multiple_of(WIDTH) {
                continue;
            }
            let mut d = 4_f32;
            for k in [step, row, row + step, row - step] {
                if let Some(&v) = field.get(i.wrapping_add_signed(k)) {
                    let diag = k != step && k != row;
                    d = d.min(
                        v.max(0.)
                            + if diag {
                                PITCH * std::f32::consts::SQRT_2
                            } else {
                                PITCH
                            },
                    );
                }
            }
            if let Some(cell) = field.get_mut(i) {
                *cell = cell.min(d);
            }
        }
    }
}

// Use the same warped incident phase as flight. A boat kills the local
// fetch, but the wave arriving at its side still carries offshore momentum.
fn incident(p: Vec2, cells: &[WaterCell], pitch: f32, lag: f32) -> Vec4 {
    let uv = (p / pitch + 256.).clamp(Vec2::ZERO, Vec2::splat(512.));
    let ij = uv.as_uvec2().min(glam::UVec2::splat(511));
    let k = ij.x as usize + ij.y as usize * Site::GRID;
    let [u, v] = (uv - ij.as_vec2()).to_array();
    let [a, b, c, d] = [k, k + 1, k + Site::GRID, k + Site::GRID + 1].map(|i| {
        let cell = cells.get(i).copied().unwrap_or_default();
        Vec2::new(cell.amplitude, cell.phase_m)
    });
    let field = a.lerp(b, u).lerp(c.lerp(d, u), v);
    let q = p + Vec2::from_array(
        WaterField::REFRACTION.map(|(axis, scale)| scale * p.dot(axis.into()).sin()),
    );
    let [a, b] = WaterField::RESPONSE_BANDS.map(|wave| {
        let k = wave.radians_per_m;
        let phase =
            k * (q.dot(wave.direction.into()) + field.y) + (9.81 * k).sqrt() * (lag - wave.delay_s);
        let (s, c) = phase.sin_cos();
        Vec2::new(s, -c) * wave.amplitude_m
    });
    Vec4::new(a.x, b.x, a.y, b.y) * (0.24 + 0.42 * field.x)
}

// The pressure of a constrained hull is the first response to the
// unscattered train. Reradiate it once, then let the final six stations
// sample the combined result. No feedback loop in the frame update.
#[derive(Default)]
struct Hull {
    centre: Vec2,
    rise: Vec4,
    slope: [Vec4; 2],
    area: f32,
    faces: f32,
}

struct Radiation {
    owner: Vec<u8>,
    hulls: Vec<Hull>,
}

impl Radiation {
    fn force(&self, i: usize) -> Vec4 {
        let Some(hull) = self
            .owner
            .get(i)
            .and_then(|&id| self.hulls.get(usize::from(id)))
        else {
            return Vec4::ZERO;
        };
        let d = position(i) - hull.centre;
        let lift = hull.rise + d.x * hull.slope[0] + d.y * hull.slope[1];
        // Volume flux -area * dz/dt distributed over the exposed faces.
        // Another derivative gives +area * ω² * z in the wave equation.
        // C² is supplied by the integrator. Half escapes under the keel.
        let [a, b] = WaterField::RESPONSE_BANDS.map(|wave| (wave.radians_per_m * PITCH).powi(2));
        Vec4::new(a, b, a, b) * lift * (0.5 * hull.area / hull.faces.max(1.))
    }
}

fn radiation(distance: &mut [f32], site: &Site, cells: &[WaterCell]) -> Radiation {
    let mut owner = vec![u8::MAX; COUNT];
    let mut hulls = Vec::new();
    for ((id, plane), line) in (0u8..)
        .zip(&site.fleet.planes)
        .zip(site.fleet.outlines.iter())
    {
        let fit =
            |axis: Vec4| plane.fit(|p, lag| incident(p.into(), cells, site.pitch, lag).dot(axis));
        let samples = [Vec4::X, Vec4::Y, Vec4::Z, Vec4::W].map(fit);
        let [x, y, _] = samples[0].0;
        let mut hull = Hull {
            centre: Vec2::new(x, y),
            rise: samples.map(|([_, _, value], _)| value).into(),
            slope: [
                samples.map(|(_, [dx, _])| dx).into(),
                samples.map(|(_, [_, dy])| dy).into(),
            ],
            ..Default::default()
        };
        line.stamp(ORIGIN, PITCH, [WIDTH, HEIGHT], 0.015, |i| {
            if let Some(cell) = distance.get_mut(i)
                && *cell > 0.
                && let Some(slot) = owner.get_mut(i)
            {
                *slot = id;
                *cell = 0.;
                hull.area += 1.;
            }
        });
        hulls.push(hull);
    }
    for (i, &id) in owner.iter().enumerate() {
        let Some(hull) = hulls.get_mut(usize::from(id)) else {
            continue;
        };
        if i % WIDTH == 0 || (i + 1).is_multiple_of(WIDTH) {
            continue;
        }
        for j in [i - 1, i + 1, i.wrapping_sub(WIDTH), i + WIDTH] {
            if distance.get(j).is_some_and(|d| *d > 0.) {
                hull.faces += 1.;
            }
        }
    }
    Radiation { owner, hulls }
}

struct Face {
    index: usize,
    count: f32,
    force: Vec4,
}

// Five-point wave stencil. Zero the flux of the *total* wave at a solid
// face by subtracting the incoming difference. A second wall then reflects
// the scattered wave too. Run each band at its own phase speed, c=ω/k,
// but the same Courant number. Time zero is the final sample.
#[expect(
    clippy::indexing_slicing,
    reason = "Fixed rectangular stencil, one untouched ghost cell on each side"
)]
fn solve(distance: &[f32], source: impl Fn(usize, usize) -> Vec4) -> Vec<[u8; 4]> {
    const C: f32 = 0.59;
    const LOSS: f32 = 0.925;
    const STEPS: i16 = 88;
    assert_eq!(distance.len(), COUNT);
    let mut faces = Vec::new();
    let mut weights = vec![0.; COUNT];
    for i in WIDTH + 1..COUNT - WIDTH - 1 {
        let (x, y) = (i % WIDTH, i / WIDTH);
        let rim = x.min(WIDTH - 1 - x).min(y.min(HEIGHT - 1 - y));
        if distance[i] <= 0. || rim == 0 {
            continue;
        }
        let sponge = (1. - rim as f32 / 16.).max(0.);
        weights[i] = 1. - 0.18 * sponge * sponge;
        let mut force = Vec4::ZERO;
        let mut count = 0.;
        for j in [i - 1, i + 1, i - WIDTH, i + WIDTH] {
            if distance[j] <= 0. {
                force += source(i, j);
                count += 1.;
            }
        }
        if count > 0. {
            faces.push(Face {
                index: i,
                count,
                force,
            });
        }
    }
    let angle = Vec2::from_array(WaterField::RESPONSE_BANDS.map(|b| C * PITCH * b.radians_per_m));
    let mut now = vec![Vec2::ZERO; COUNT];
    let mut old = now.clone();
    for remaining in (1..=STEPS).rev() {
        for i in WIDTH..COUNT - WIDTH {
            let lap = now[i - 1] + now[i + 1] + now[i - WIDTH] + now[i + WIDTH] - 4. * now[i];
            old[i] = (now[i] + LOSS * (now[i] - old[i]) + C * C * lap) * weights[i];
        }
        let t = -f32::from(remaining) * angle;
        let (sx, cx) = t.x.sin_cos();
        let (sy, cy) = t.y.sin_cos();
        let ramp = (f32::from(STEPS - remaining) / 16.).min(1.);
        for face in &faces {
            let i = face.index;
            let [a, b, c, d] = face.force.to_array();
            let drive = Vec2::new(a * cx + c * sx, b * cy + d * sy);
            old[i] += C * C * weights[i] * (face.count * now[i] + ramp * drive);
        }
        std::mem::swap(&mut now, &mut old);
    }
    let (sx, cx) = angle.x.sin_cos();
    let (sy, cy) = angle.y.sin_cos();
    let encode = |v: f32| channel((128. + v / WaterField::RESPONSE_UNIT_M) / 255.);
    let mut response = vec![[128; 4]; COUNT];
    for i in WIDTH + 1..COUNT - WIDTH - 1 {
        if i % WIDTH == 0 || (i + 1).is_multiple_of(WIDTH) {
            continue;
        }
        // Extend one sample inside the wall so bilinear interpolation
        // does not turn a reflecting face into a zero-height beach.
        let mut a = now[i];
        let mut prev = old[i];
        if distance[i] <= 0. {
            let mut n = 0_f32;
            for j in [i - 1, i + 1, i - WIDTH, i + WIDTH] {
                if distance[j] > 0. {
                    a += now[j];
                    prev += old[j];
                    n += 1.;
                }
            }
            a /= n.max(1.);
            prev /= n.max(1.);
        }
        let b = (a * Vec2::new(cx, cy) - prev) / Vec2::new(sx, sy);
        // Preserve the phase of a steep return. Compress only the top
        // 3 mm of each radial amplitude before packing the signed bytes.
        let magnitude = (a * a + b * b).sqrt();
        let knee = Vec2::splat(0.01275);
        let excess = (magnitude - knee).max(Vec2::ZERO);
        let ratio = (knee + 0.003 * excess / (excess + 0.003)) / magnitude.max(knee);
        let a = a * ratio;
        let b = b * ratio;
        response[i] = [a.x, b.x, a.y, b.y].map(encode);
    }
    response
}

#[cfg(test)]
#[expect(
    clippy::indexing_slicing,
    reason = "Probe points within the fixed harbour domain"
)]
mod tests {
    use super::*;
    use crate::world::{Place, blueprint::Scene};

    #[test]
    fn one_fixed_wall_returns_one_band_only_and_leaves_the_far_side_quiet() {
        let mut basin = vec![4.; COUNT];
        let wall = WIDTH / 2;
        for row in basin.as_chunks_mut::<WIDTH>().0 {
            row[wall] = 0.;
        }
        let field = solve(&basin, |wet, _| {
            if wet % WIDTH < wall {
                Vec4::X * 0.002
            } else {
                Vec4::ZERO
            }
        });
        let mm = |x: usize| {
            let [a, b, _, _] = field[HEIGHT / 2 * WIDTH + x];
            (f32::from(a) - 128.).hypot(f32::from(b) - 128.) * WaterField::RESPONSE_UNIT_M * 1000.
        };
        eprintln!(
            "single wall return in mm {:.2} at face, {:.2} at 2 m, {:.2} behind",
            mm(wall - 1),
            mm(wall - 13),
            mm(wall + 1)
        );
        assert!(mm(wall - 1) > mm(wall - 13) && mm(wall - 13) > 0.25);
        assert_eq!(mm(wall + 1), 0.);
        for row in field.as_chunks::<WIDTH>().0 {
            assert_eq!(row[0], [128; 4]);
            assert_eq!(row[WIDTH - 1], [128; 4]);
            assert!(row.iter().all(|v| v[2..] == [128; 2]));
            assert!(row[wall + 1..].iter().all(|v| *v == [128; 4]));
        }
    }

    #[test]
    fn moving_boats_radiate_into_a_bounded_harbour() {
        let scene = Scene::at(Place::Skaret);
        let site = Site::build(&scene);
        let mut distance = vec![4.; COUNT];
        let driver = radiation(&mut distance, &site, &site.shore.cells);
        let moving = driver.hulls.iter().filter(|h| h.faces > 0.).count();
        let response = solve(&distance, |_, solid| driver.force(solid));
        let excited = response
            .iter()
            .zip(&distance)
            .filter(|(p, d)| **d > 0. && **p != [128; 4])
            .count();
        let actual = &site.shore.harbour.echoes;
        let clipped = actual
            .iter()
            .filter(|p| p.iter().any(|&v| v == 0 || v == 255))
            .count();
        let peak = actual
            .iter()
            .map(|p| {
                let [a, b, c, d] = p.map(|v| f32::from(v) - 128.);
                (a.hypot(b) + c.hypot(d)) * WaterField::RESPONSE_UNIT_M
            })
            .fold(0., f32::max);
        eprintln!(
            "{moving} waterlines in basin, hull radiation reaches {excited} open cells, peak bound {:.2} mm, {clipped} clipped cells of {COUNT}",
            1000. * peak
        );
        assert!(moving >= 10 && excited > 300);
        assert!(peak > 0.004 && peak < WaterField::MAX_RETURN_M);
        assert_eq!(clipped, 0);
    }
}
