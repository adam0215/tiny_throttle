//! A periodic patch of bubble walls and larger voids. The simulation owns
//! the amount of air. This tile only distributes it below the grid scale.
use super::{channel, harbour::WIDTH};
use crate::world::fluid::{
    Grid,
    material::{self, COUNT, Map},
};
use glam::Vec2;

fn hash(x: i32, y: i32, n: i32) -> Vec2 {
    let a = (x.rem_euclid(n) + n * y.rem_euclid(n)).cast_unsigned();
    let mut b = a.wrapping_mul(0x9e37_79b9);
    b = (b ^ (b >> 16)).wrapping_mul(0x85eb_ca6b);
    b ^= b >> 13;
    Vec2::new((b & 65535) as f32, (b >> 16) as f32) / 65536.
}

fn bubbles(p: Vec2, n: i32) -> Vec2 {
    let q = p * n as f32;
    let [x, y] = q.floor().as_ivec2().to_array();
    let mut a = 4_f32;
    let mut b = 4_f32;
    for v in y - 1..=y + 1 {
        for u in x - 1..=x + 1 {
            let at = Vec2::new(u as f32, v as f32) + hash(u, v, n);
            let d = q.distance_squared(at);
            b = b.min(a.max(d));
            a = a.min(d);
        }
    }
    let radius = a.sqrt();
    Vec2::new(radius, 1. - (b.sqrt() - radius) * 4.)
}

// The large windows form connected rafts. At the receding edge these
// break into individual caps. Bake their interiors and sun-facing rims
// at two radii into the unused part of the existing surface atlas.
fn caps(p: Vec2, n: i32) -> Vec2 {
    let q = p * n as f32;
    let [x, y] = q.floor().as_ivec2().to_array();
    let mut film = Vec2::ZERO;
    let pixel = n as f32 / 127.;
    for v in y - 1..=y + 1 {
        for u in x - 1..=x + 1 {
            let at = Vec2::new(u as f32, v as f32) + hash(u, v, n);
            let d = q - at;
            if d.length_squared() > 0.49 {
                continue;
            }
            let radius = 0.118 + 0.348 * hash(v + 3, u - 5, n).x;
            let gap = radius - d.length();
            let air = (0.5 + gap / pixel).clamp(0., 1.);
            let rim = (1. - gap.abs() / (0.041 + pixel)).max(0.);
            let light = (0.61 + d.dot(Vec2::new(0.37, -0.24)) / radius).clamp(0., 1.);
            film = film.max(Vec2::new(air, rim * light));
        }
    }
    film
}

pub(super) fn write(rows: &mut [u8]) {
    // Duplicate the first row and column for linear filtering across the seam.
    for (y, row) in rows
        .as_chunks_mut::<{ WIDTH * 4 }>()
        .0
        .iter_mut()
        .take(128)
        .enumerate()
    {
        for (x, pixel) in row
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .skip(128)
            .take(128)
            .enumerate()
        {
            let p = Vec2::new((x % 127) as f32, (y % 127) as f32) / 127.;
            let a = bubbles(p, 6);
            let b = bubbles(p, 17);
            pixel.copy_from_slice(&[a.x, a.y, b.x, b.y].map(channel));
        }
        // 352 ballistic launch vectors occupy columns 256..608 in row zero.
        for (x, pixel) in row
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .skip(608)
            .take(128)
            .enumerate()
        {
            let p = Vec2::new((x % 127) as f32, (y % 127) as f32) / 127.;
            let a = caps(p, 13);
            let b = caps(p, 31);
            pixel.copy_from_slice(&[a.x, a.y, b.x, b.y].map(channel));
        }
    }
}

// Two maps carry a bubble's point of origin, not its current speed. Restart
// each one when its weight is zero. This bounds stretching without freezing
// the pores in world space or making them jump as the flow reverses.
const PERIOD: u32 = 36;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Coordinates([Map; 2]);

impl Default for Coordinates {
    fn default() -> Self {
        Self([[Vec2::ZERO; COUNT]; 2])
    }
}

impl Coordinates {
    pub(super) fn shift(&mut self, movement: glam::IVec2) {
        for map in &mut self.0 {
            material::shift(map, movement, Vec2::ZERO);
        }
    }

    pub(super) fn advect(&mut self, pool: &Grid, tick: u32) {
        for (map, phase) in self.0.iter_mut().zip([0, PERIOD / 2]) {
            if tick % PERIOD == phase {
                map.fill(Vec2::ZERO);
                continue;
            }
            let old = *map;
            for patch in pool.patches() {
                if let Some(displacement) = map.get_mut(patch.slot) {
                    *displacement = patch.sample(&old) + patch.step;
                }
            }
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The maximum offset per axis is 35 steps at 0.84 m/s, less than 0.5 m"
    )]
    pub(super) fn write(&self, out: &mut [[u8; 4]]) {
        // Decode the linearly filtered bytes as high * 256 + low. Carries
        // across byte boundaries interpolate without pinning slow currents.
        for (pixel, &delta) in out.iter_mut().zip(self.0.iter().flatten()) {
            let code = (delta * 65536. + 32768.).round();
            let [x, u] = (code.x as u16).to_be_bytes();
            let [y, v] = (code.y as u16).to_be_bytes();
            *pixel = [x, y, u, v];
        }
    }

    #[cfg(any(test, feature = "native"))]
    pub(super) fn offsets(&self) -> &[Map; 2] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::fluid::{DT, Medium, material::SIDE};

    #[test]
    fn both_scales_repeat_at_the_seam_and_keep_the_launch_vectors_free() {
        let mut rows = vec![0x71; WIDTH * 4 * 128];
        write(&mut rows);
        let (atlas, rest) = rows.as_chunks::<{ WIDTH * 4 }>();
        assert!(rest.is_empty());
        assert_eq!(atlas.first(), atlas.last());
        for row in atlas {
            assert!(
                row.get(256 * 4..608 * 4)
                    .is_some_and(|s| s.iter().all(|&b| b == 0x71))
            );
            for start in [128, 608] {
                let x = start * 4;
                assert_eq!(row.get(x..x + 4), row.get(x + 508..x + 512));
            }
        }
        for lane in 0..4 {
            let mean = atlas
                .iter()
                .filter_map(|row| row.get(608 * 4 + lane..736 * 4))
                .flat_map(|row| row.iter().step_by(4))
                .map(|&n| f32::from(n))
                .sum::<f32>()
                / (128. * 128. * 255.);
            assert!((0.025..0.66).contains(&mean), "caps {lane} coverage {mean}");
        }
    }

    #[test]
    fn bubbles_remember_the_outward_trip_during_a_flow_reversal() -> Result<(), &'static str> {
        let mut pool = Grid::new();
        let mut pattern = Coordinates::default();
        let centre = (SIDE / 2) * (SIDE + 1);
        let speed = Vec2::new(0.39, -0.21);
        let mut pixels = [[0; 4]; 2 * COUNT];
        for tick in 1..=PERIOD {
            pool.step(Medium::Water, if tick <= 15 { speed } else { -speed });
            pattern.advect(&pool, tick);
            pattern.write(&mut pixels);
            let steps = if tick == PERIOD {
                0.
            } else {
                15. - (15. - tick as f32).abs()
            };
            let [x, y, u, v] = *pixels.get(centre).ok_or("tile")?;
            let packed = Vec2::new(
                u16::from_be_bytes([x, u]) as f32,
                u16::from_be_bytes([y, v]) as f32,
            );
            assert!((packed / 65536. - 0.5).distance(speed * steps * DT) < 0.00002);
        }
        let [a, b] = pattern.offsets();
        assert_eq!(a.get(centre), Some(&Vec2::ZERO));
        assert!(
            b.get(centre)
                .is_some_and(|p| p.distance(-speed * 18. * DT) < 0.00002)
        );
        let before = b.get(centre).copied();
        pattern.shift(glam::IVec2::new(2, -1));
        assert_eq!(pattern.offsets()[1].get(centre + SIDE - 2).copied(), before);
        Ok(())
    }
}
