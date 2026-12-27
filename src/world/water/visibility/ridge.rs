//! A conservative test for an inland view. If every descending screen
//! cone passes through high ground before it could reach the highest
//! crest, even the infinite sea beyond the island is hidden.
use super::Site;
use glam::{Mat4, Vec2, Vec3};

// Each block covers exactly one coarse land quad. Fine triangles, edge
// stitches and the coarse diagonal all lie inside the same height bounds.
const STEP: usize = crate::world::land::LOD_STEP as usize;
const ROW: i32 = 20;
const WIDTH: usize = (Site::GRID - 1) / STEP;

pub(super) struct Ridge {
    blocks: Vec<[f32; 2]>,
    scale: f32,
}

impl Ridge {
    pub(super) fn build(site: &Site) -> Self {
        let mut blocks = Vec::with_capacity(WIDTH * WIDTH);
        for y in 0..WIDTH {
            for x in 0..WIDTH {
                let mut low = f32::INFINITY;
                let mut high = f32::NEG_INFINITY;
                for line in y * STEP..=y * STEP + STEP {
                    let i = line * Site::GRID + x * STEP;
                    let row = site
                        .heights
                        .get(i..=i + STEP)
                        .unwrap_or_else(|| unreachable!("complete terrain survey"));
                    for &h in row {
                        low = low.min(h);
                        high = high.max(h);
                    }
                }
                blocks.push([low, high]);
            }
        }
        Self {
            blocks,
            scale: (STEP as f32 * site.pitch).recip(),
        }
    }

    fn covers(&self, lo: Vec2, hi: Vec2, test: impl Fn([f32; 2]) -> bool) -> bool {
        let uv = |p: Vec2| p * self.scale + WIDTH as f32 * 0.5;
        let a = uv(lo - 0.035);
        let b = uv(hi + 0.035);
        if a.min_element() < 0. || b.max_element() >= WIDTH as f32 {
            return false;
        }
        let (a, b) = (a.as_uvec2(), b.as_uvec2());
        for v in a.y..=b.y {
            let row = v as usize * WIDTH;
            if !self
                .blocks
                .get(row + a.x as usize..=row + b.x as usize)
                .is_some_and(|cells| cells.iter().copied().all(&test))
            {
                return false;
            }
        }
        true
    }

    pub(super) fn blocks_sea(&self, eye: Vec3, rays: Mat4, crest: f32) -> bool {
        let p = eye.truncate();
        // Keep the near clip plane entirely clear of terrain. Low passes
        // over water take the early out before walking any screen cones.
        if eye.z < crest + 2.
            || !self.covers(p - 0.14, p + 0.14, |[low, high]| {
                low > crest && high < eye.z - 0.14
            })
        {
            return false;
        }
        let front = rays.w_axis.truncate();
        let dx = rays.x_axis.truncate() / ROW as f32;
        let dy = rays.y_axis.truncate() / ROW as f32;
        let spread = dx.abs() + dy.abs() + 0.0001;
        if spread.max_element() * ROW as f32 > 6.24 {
            return false;
        }
        for y in (1 - ROW..ROW).step_by(2) {
            for x in (1 - ROW..ROW).step_by(2) {
                let ray = front + dx * x as f32 + dy * y as f32;
                let bottom = ray - spread;
                if bottom.z >= 0. {
                    continue;
                }
                let top = ray + spread;
                let first = (eye.z - crest - 0.04) / -bottom.z;
                let hidden = [first.min(110.), 32., 48., 66., 84., 96.]
                    .into_iter()
                    .any(|d| {
                        if d > first {
                            return false;
                        }
                        let ceiling = eye.z + top.z.min(0.) * d + 0.04;
                        self.covers(
                            p + d * bottom.truncate(),
                            p + d * top.truncate(),
                            |[low, _]| low > ceiling,
                        )
                    });
                if !hidden {
                    return false;
                }
            }
        }
        true
    }
}
