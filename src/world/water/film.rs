//! A transient high-water mark on wood, stone and metal. Only a crest
//! actually touching a solid can leave a mark. An absolute elevation lets
//! the wet band stay on shore while both the wave and the pressure patch move.
use super::foam::Coordinates;
use crate::world::fluid::{
    CELLS, DT, DX, Grid, N,
    material::{self, COUNT, SIDE, STRIDE as GROUP},
};
use frottle_flight::WaterField;
use glam::Vec2;

const DRY: f32 = -0.25;
const DRAIN: f32 = 0.024;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Film {
    marks: [f32; COUNT],
    pub(super) foam: Coordinates,
}

impl Default for Film {
    fn default() -> Self {
        Self {
            marks: [DRY; COUNT],
            foam: Coordinates::default(),
        }
    }
}

impl Film {
    /// Round the scroll, never the rotor centres. Each film texel covers
    /// exactly 3×3 pressure cells even after several changes of direction.
    pub(super) fn scroll(&mut self, movement: Vec2) -> Vec2 {
        let pitch = GROUP as f32 * DX;
        let shift = (movement / pitch).round().as_ivec2();
        self.foam.shift(shift);
        material::shift(&mut self.marks, shift, DRY);
        shift.as_vec2() * pitch
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "The open mask excludes the one-cell ghost ring"
    )]
    pub(super) fn advance(&mut self, pool: &Grid, sea: Option<WaterField<'_>>, level: f32, t: f32) {
        for height in &mut self.marks {
            *height = (*height - DRAIN * DT).max(DRY);
        }
        for i in N..CELLS - N {
            let head = pool.cells[i].head;
            if head <= 0.002 || !pool.open[i] {
                continue;
            }
            let x = i % N;
            let y = i / N;
            if !(2..N - 2).contains(&x) || !(2..N - 2).contains(&y) {
                continue;
            }
            let face = [i - 1, i + 1, i - N, i + N];
            if face.iter().all(|&j| pool.open[j]) {
                continue;
            }
            let p = pool.position(i);
            let base = sea.map_or(0., |water| water.sample(p.x, p.y, t).height_m - level);
            // Express the impinging part of the near-wall velocity as
            // a small run-up head. The face at the wall itself is sealed.
            let speed = [
                -pool.cells[i].velocity.x,
                pool.cells[i - 1].velocity.x,
                -pool.cells[i].velocity.y,
                pool.cells[i - N].velocity.y,
            ];
            for (j, v) in face.into_iter().zip(speed) {
                if pool.open[j] {
                    continue;
                }
                let mark = base + head + v.max(0.).powi(2) / (2. * frottle_flight::GRAVITY);
                for k in [i, j] {
                    let index = (k / N / GROUP) * SIDE + k % N / GROUP;
                    self.marks[index] = self.marks[index].max(mark);
                }
            }
        }
    }

    #[cfg(any(test, feature = "native"))]
    pub(super) fn heights(&self) -> &[f32] {
        &self.marks
    }

    pub(super) fn pixels(&self) -> [[u8; 4]; COUNT * 3] {
        let mut pixels = [[0; 4]; COUNT * 3];
        let (film, advection) = pixels.split_at_mut(COUNT);
        for (pixel, &height) in film.iter_mut().zip(&self.marks) {
            pixel[0] = super::channel((height - DRY) * 2.);
        }
        self.foam.write(advection);
        pixels
    }
}

#[cfg(test)]
#[expect(
    clippy::indexing_slicing,
    reason = "Fixed test coordinates in the centre of a 96-cell basin"
)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_outlasts_the_crest_and_stays_on_the_piling() {
        let mut pool = Grid::new();
        let mut film = Film::default();
        let centre = N / 2 * (N + 1);
        let shore = SIDE / 2 * (SIDE + 1);
        let speed = 0.35;
        pool.cells[centre - 1].head = 0.032;
        pool.cells[centre - 2].velocity.x = speed;
        film.advance(&pool, None, 0., 0.);
        assert!(film.marks.iter().all(|&z| z == DRY));
        pool.open[centre] = false;
        film.advance(&pool, None, 0., DT);
        let mark = 0.032 + speed * speed / (2. * 9.81);
        assert!((film.marks[shore] - mark).abs() < 1e-5);
        pool.cells[centre - 1].head = -0.01;
        for i in 0..30 {
            film.advance(&pool, None, 0., (i + 2) as f32 * DT);
        }
        assert_eq!(film.scroll(Vec2::new(0.39, -0.17)), Vec2::new(6., -3.) * DX);
        assert!((film.marks[shore + SIDE - 2] - (mark - 0.012)).abs() < 1e-5);
        assert_eq!(film.marks[shore], DRY);
    }
}
