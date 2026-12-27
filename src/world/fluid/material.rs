//! Advect small amounts of extra information with the same face speeds as
//! the density. A 3×3 patch is enough for smoke depth and foam coordinates.
use super::{DT, DX, Grid, N};
use glam::Vec2;

pub(in crate::world) const STRIDE: usize = 3;
pub(in crate::world) const SIDE: usize = N / STRIDE;
pub(in crate::world) const COUNT: usize = SIDE * SIDE;
pub(in crate::world) type Map = [Vec2; COUNT];

pub(in crate::world) fn shift<T: Copy>(tiles: &mut [T; COUNT], movement: glam::IVec2, empty: T) {
    let old = *tiles;
    for (i, dst) in tiles.iter_mut().enumerate() {
        let x = (i % SIDE).checked_add_signed(movement.x as isize);
        let y = (i / SIDE).checked_add_signed(movement.y as isize);
        *dst = x
            .zip(y)
            .filter(|&(u, v)| u < SIDE && v < SIDE)
            .and_then(|(u, v)| old.get(v * SIDE + u))
            .copied()
            .unwrap_or(empty);
    }
}

pub(in crate::world) struct Patch {
    pub slot: usize,
    pub centre: Vec2,
    pub step: Vec2,
}

impl Patch {
    // At 0.84 m/s the departure point is less than a tenth of a patch
    // away. The outer patch ring supplies inflow at exposed boundaries.
    #[expect(clippy::indexing_slicing, reason = "patches excludes the outer ring")]
    pub(in crate::world) fn sample(&self, old: &Map) -> Vec2 {
        let i = self.slot;
        let x = if self.step.x > 0. { i - 1 } else { i + 1 };
        let y = if self.step.y > 0. { i - SIDE } else { i + SIDE };
        let d = self.step.abs() / (STRIDE as f32 * DX);
        old[i]
            .lerp(old[x], d.x)
            .lerp(old[y].lerp(old[x + y - i], d.x), d.y)
    }
}

impl Grid {
    #[expect(
        clippy::indexing_slicing,
        reason = "each patch centre is an interior flow cell"
    )]
    pub(in crate::world) fn patches(&self) -> impl Iterator<Item = Patch> + '_ {
        (1..SIDE - 1).flat_map(move |y| {
            (1..SIDE - 1).map(move |x| {
                let (u, v) = (x * STRIDE + 1, y * STRIDE + 1);
                let i = v * N + u;
                let incoming = Vec2::new(self.flux[i - 1].flow.x, self.flux[i - N].flow.y);
                let velocity = (incoming + self.flux[i].flow) * 0.5;
                Patch {
                    slot: y * SIDE + x,
                    centre: Vec2::new(u as f32, v as f32) * DX,
                    step: velocity * DT,
                }
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::fluid::Medium;

    #[test]
    fn backtrace_a_linear_field_without_smearing_or_drift() {
        let mut grid = Grid::new();
        let wind = Vec2::new(0.37, -0.22);
        let ramp: Map = std::array::from_fn(|i| Vec2::new((i % SIDE) as f32, (i / SIDE) as f32));
        grid.step(Medium::Water, wind);
        for patch in grid.patches() {
            let from = (patch.centre / DX - 1.) / STRIDE as f32;
            let expected = from - wind * (DT / (STRIDE as f32 * DX));
            assert!(patch.sample(&ramp).distance(expected) < 0.00001);
        }
    }
}
