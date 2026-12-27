//! A separable ocean mesh. Compute 193 positions per axis instead of 37,249
//! vertex positions. The culler and the vertex shader see the same numbers.
//! Turning the camera never moves the grid. A translation across a cell only
//! renumbers the fine vertices. The stretches beyond them change smoothly.
use super::EXCURSION;
use crate::world::fluid::DX;
use bytemuck::{Pod, Zeroable};
use frottle_frame::{Bounds, Frustum};
use glam::{Vec2, Vec3};
use std::ops::Range;

const TILE: u32 = 16;
const ACROSS: u32 = 12;
const EDGE: u32 = TILE * ACROSS;
const INDICES: u32 = TILE * TILE * 6;
const PAIRS: usize = EDGE as usize / 2 + 1;

// Each lane pair supplies one X cut and one Y cut. Pad the final pair
// to match the uniform alignment of a vec4f array.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(transparent)]
pub(in crate::world) struct Lattice([[f32; 4]; PAIRS]);

impl Lattice {
    pub(super) const SIDE: u32 = EDGE + 1;

    pub(super) fn indices() -> Vec<u16> {
        let mut data = Vec::with_capacity((EDGE * EDGE * 6) as usize);
        for y in 0..ACROSS {
            for x in 0..ACROSS {
                for row in 0..TILE {
                    for col in 0..TILE {
                        let a = (y * TILE + row) * Self::SIDE + x * TILE + col;
                        let b = a + Self::SIDE;
                        for k in [a, a + 1, b + 1, a, b + 1, b] {
                            data.push(
                                u16::try_from(k)
                                    .unwrap_or_else(|_| unreachable!("193 squared fits")),
                            );
                        }
                    }
                }
            }
        }
        data
    }

    pub(in crate::world) fn around(eye: Vec3, level: f32) -> Self {
        let xy = eye.truncate();
        let centre = (xy / DX).round() * DX;
        let altitude = (((eye.z - level).abs() - 1.6) / 6.4).clamp(0., 1.);
        let high = altitude * altitude * (3. - 2. * altitude);
        let extent = 56. * (1. - high);
        let radius = EDGE as f32 * 0.5;
        let cut = |i: usize| {
            let point = centre + (i as f32 - radius) * DX;
            let r = point - xy;
            let t = (r.abs() / DX - extent).max(Vec2::ZERO) / (radius - extent);
            let t2 = t * t;
            let t4 = t2 * t2;
            let t8 = t4 * t4;
            let reach = (4.8 + 6. * high) * t2 + (13. + 31. * high) * t4 + 1772. * t8 * t8 * t8;
            point + r.signum() * reach
        };
        Self(std::array::from_fn(|i| {
            let a = cut(i * 2);
            let b = cut(i * 2 + 1);
            [a.x, a.y, b.x, b.y]
        }))
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "Tile starts and ends are even cuts in 0..=EDGE"
    )]
    fn corner(&self, x: u32, y: u32) -> Vec2 {
        let start = |n| self.0[(n * TILE / 2) as usize];
        Vec2::new(start(x)[0], start(y)[1])
    }

    // Tile bounds contain the whole column between the most extreme
    // trough and crest. A run can span rows when no gap is visible.
    pub(super) fn visible(&self, camera: &Frustum, level: f32, mut draw: impl FnMut(Range<u32>)) {
        let mut start = 0;
        let mut end = 0;
        for y in 0..ACROSS {
            for x in 0..ACROSS {
                let a = self.corner(x, y).extend(level - EXCURSION);
                let b = self.corner(x + 1, y + 1).extend(level + EXCURSION);
                let bounds = Bounds::new((a - 0.001).into(), (b + 0.001).into());
                if bounds.is_some_and(|tile| !camera.intersects(tile)) {
                    if start != end {
                        draw(start..end);
                    }
                    start = end + INDICES;
                }
                end += INDICES;
            }
        }
        if start != end {
            draw(start..end);
        }
    }
}

#[cfg(test)]
#[expect(
    clippy::indexing_slicing,
    reason = "The test enumerates every cut and emitted triangle"
)]
mod tests {
    use super::*;
    use crate::world::View;
    use glam::camera::rh::view;

    fn axis(lattice: Lattice) -> Vec<Vec2> {
        lattice
            .0
            .into_iter()
            .flat_map(|[a, b, c, d]| [Vec2::new(a, b), Vec2::new(c, d)])
            .take(Lattice::SIDE as usize)
            .collect()
    }

    #[test]
    fn a_cell_crossing_preserves_the_world_lattice() {
        let boundary = Vec3::new(-48. + DX * 0.5, 0.5 * DX, 0.6);
        let a = axis(Lattice::around(boundary - 0.00001, 0.));
        let b = axis(Lattice::around(boundary + 0.00001, 0.));
        for (pair, next) in a.windows(2).zip(&b) {
            assert!(pair[0].cmplt(pair[1]).all());
            if pair[1].distance(boundary.truncate()) < 4.8 {
                assert_eq!(pair[1], *next);
            }
            if pair[1].distance(boundary.truncate()) < 26. {
                assert!(pair[1].distance(*next) < 0.005);
            }
        }
    }

    #[test]
    fn tiles_cover_all_visible_cells_at_the_trough_and_crest() {
        let indices = Lattice::indices();
        let side = Lattice::SIDE as usize;
        assert_eq!(indices.len(), EDGE as usize * EDGE as usize * 6);
        let mut seen = vec![false; side * side];
        for quad in indices.as_chunks::<6>().0 {
            let k = usize::from(quad[0]);
            assert!(!seen[k] && k % side < side - 1);
            seen[k] = true;
            let corners = [k, k + 1, k + side + 1, k, k + side + 1, k + side];
            assert!(quad.iter().copied().map(usize::from).eq(corners));
            assert!(k + side + 1 < side * side);
        }
        for eye in [
            Vec3::new(-59., -9., 0.15),
            Vec3::new(-6., 4., 4.),
            Vec3::Z * 28.,
        ] {
            let mesh = Lattice::around(eye, 0.);
            let positions = axis(mesh);
            let vp = View::projection(0.93, 16. / 9.)
                * view::look_to_mat4(eye, Vec3::new(1., 0.4, -0.2).normalize(), Vec3::Z);
            let camera = Frustum::new(vp.transpose().to_cols_array_2d(), eye.into());
            let mut used = vec![false; side * side];
            mesh.visible(&camera, 0., |range| {
                for quad in indices[range.start as usize..range.end as usize]
                    .as_chunks::<6>()
                    .0
                {
                    used[usize::from(quad[0])] = true;
                }
            });
            let count = used.iter().filter(|v| **v).count();
            eprintln!(
                "{} of {} sea quads submitted at {} m",
                count,
                EDGE * EDGE,
                eye.z
            );
            assert!(count < 21_000);
            for (k, &in_view) in used.iter().enumerate() {
                if in_view || !seen[k] {
                    continue;
                }
                let (x, y) = (k % side, k / side);
                let bounds = Bounds::new(
                    [positions[x].x, positions[y].y, -EXCURSION],
                    [positions[x + 1].x, positions[y + 1].y, EXCURSION],
                );
                assert!(
                    bounds.is_some_and(|b| !camera.intersects(b)),
                    "lost cell {x} {y}"
                );
            }
        }
    }
}
