//! Conservative Metal clip planes and projected detail selection. No GPU types.
use super::{Bounds, CapacityExceeded};
mod occlusion;
pub use occlusion::Panel;

pub struct Frustum {
    planes: [[f32; 4]; 6],
    eye: [f32; 3],
    zoom_squared: f32,
    screen: occlusion::Screen,
}

/// A reusable draw payload and its distance limits at 90 degrees vertical FOV.
/// Near vertices share the same bounds as their simplified far counterparts.
pub struct Part<T> {
    pub bounds: Bounds,
    pub detail_m: f32,
    pub limit_m: f32,
    pub payload: T,
}

/// Broad-phase node for one run of spatially adjacent instances.
pub struct Cluster {
    bounds: Bounds,
    limit_m: f32,
}

impl Cluster {
    const WIDTH: usize = 32;

    pub fn build<T>(parts: &[Part<T>]) -> impl Iterator<Item = Self> + '_ {
        parts.chunks(Self::WIDTH).map(|items| {
            let mut bounds = Bounds {
                min: [f32::INFINITY; 3],
                max: [f32::NEG_INFINITY; 3],
            };
            let mut limit_m = 0_f32;
            for item in items {
                limit_m = limit_m.max(item.limit_m);
                for (lo, v) in bounds.min.iter_mut().zip(item.bounds.min) {
                    *lo = lo.min(v);
                }
                for (hi, v) in bounds.max.iter_mut().zip(item.bounds.max) {
                    *hi = hi.max(v);
                }
            }
            Self { bounds, limit_m }
        })
    }
}

impl Frustum {
    /// Rows of the view-projection matrix. Metal depth runs from zero to w.
    pub fn new(rows: [[f32; 4]; 4], eye: [f32; 3]) -> Self {
        let [x, y, z, w] = rows;
        let plane = |[a, b, c, d]: [f32; 4], sign: f32| {
            let [u, v, s, t] = w;
            [u + sign * a, v + sign * b, s + sign * c, t + sign * d]
        };
        let [a, b, c, _] = y;
        Self {
            planes: [
                plane(x, 1.),
                plane(x, -1.),
                plane(y, 1.),
                plane(y, -1.),
                z,
                plane(z, -1.),
            ],
            eye,
            screen: occlusion::Screen::default(),
            zoom_squared: a * a + b * b + c * c,
        }
    }

    pub fn intersects(&self, bounds: Bounds) -> bool {
        let [x0, y0, z0] = bounds.min;
        let [x1, y1, z1] = bounds.max;
        // Reject only when the most positive corner lies outside the plane.
        self.planes.iter().all(|&[a, b, c, d]| {
            a * if a >= 0. { x1 } else { x0 }
                + b * if b >= 0. { y1 } else { y0 }
                + c * if c >= 0. { z1 } else { z0 }
                + d
                >= -0.0001
        }) && !self.screen.hides(bounds)
    }

    fn distance_squared(&self, bounds: Bounds) -> f32 {
        // Distance to the closest point avoids downgrading a long nearby beam.
        self.eye
            .into_iter()
            .zip(bounds.min)
            .zip(bounds.max)
            .map(|((v, lo), hi)| {
                let d = v - v.clamp(lo, hi);
                d * d
            })
            .sum()
    }

    fn visible(&self, node: &Cluster) -> bool {
        self.distance_squared(node.bounds) <= self.zoom_squared * node.limit_m * node.limit_m
            && self.intersects(node.bounds)
    }

    /// Coalesce visible cluster runs for immutable secondary views. Unlike
    /// compacting, this deliberately retains the hidden members of a visible
    /// cluster to avoid an extra per-frame buffer upload.
    pub fn ranges<'a>(
        &'a self,
        clusters: &'a [Cluster],
        count: usize,
    ) -> impl Iterator<Item = core::ops::Range<usize>> + 'a {
        let mut remaining = clusters.iter().enumerate();
        core::iter::from_fn(move || {
            let (start, _) = remaining.find(|(_, c)| self.visible(c))?;
            let first = start.saturating_mul(Cluster::WIDTH);
            let end = remaining
                .find(|(_, c)| !self.visible(c))
                .map_or(count, |(i, _)| i.saturating_mul(Cluster::WIDTH).min(count));
            (first < end).then_some(first..end)
        })
    }

    /// Compact visible instances into caller storage. The first count is detailed,
    /// followed by the second count of distant instances. Capacity covers all
    /// source instances, so a change of camera can never overrun a valid buffer.
    pub fn collect<T: Copy>(
        &self,
        source: &[Part<T>],
        storage: &mut [T],
    ) -> Result<[usize; 2], CapacityExceeded> {
        self.compact(source.iter(), source.len(), storage)
    }

    /// Build clusters once, after sorting. Never mutate the source between
    /// building the hierarchy and collecting its visible instances.
    pub fn collect_clustered<T: Copy>(
        &self,
        source: &[Part<T>],
        clusters: &[Cluster],
        storage: &mut [T],
    ) -> Result<[usize; 2], CapacityExceeded> {
        let groups = source.chunks(Cluster::WIDTH);
        if clusters.len() != groups.len() {
            return Err(CapacityExceeded);
        }
        let parts = clusters
            .iter()
            .zip(groups)
            .filter(|(node, _)| self.visible(node))
            .flat_map(|(_, members)| members);
        self.compact(parts, source.len(), storage)
    }

    fn compact<'a, T: Copy + 'a>(
        &self,
        source: impl Iterator<Item = &'a Part<T>>,
        capacity: usize,
        storage: &mut [T],
    ) -> Result<[usize; 2], CapacityExceeded> {
        let output = storage.get_mut(..capacity).ok_or(CapacityExceeded)?;
        let mut slots = output.iter_mut();
        let mut near = 0usize;
        for item in source {
            let d = self.distance_squared(item.bounds);
            if d > self.zoom_squared * item.limit_m * item.limit_m || !self.intersects(item.bounds)
            {
                continue;
            }
            let slot = if d <= self.zoom_squared * item.detail_m * item.detail_m {
                near = near.saturating_add(1);
                slots.next()
            } else {
                slots.next_back()
            };
            *slot.ok_or(CapacityExceeded)? = item.payload;
        }
        let start = near.saturating_add(slots.len());
        let far = output.len().saturating_sub(start);
        if start > near && far > 0 {
            output.copy_within(start.., near);
        }
        Ok([near, far])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn camera() -> Frustum {
        // Forward +X, vertical +Z, 90 degree field, z-near 1, z-far 11.
        Frustum::new(
            [
                [0., -1., 0., 0.],
                [0., 0., 1., 0.],
                [1.1, 0., 0., -1.1],
                [1., 0., 0., 0.],
            ],
            [0.; 3],
        )
    }

    #[test]
    fn secondary_view_merges_runs_and_clips_the_final_partial_cluster() {
        let nodes = [true, true, false, false, true].map(|inside| Cluster {
            bounds: Bounds::around([if inside { 4. } else { -4. }, 0., 0.], 0.5)
                .unwrap_or_else(|| unreachable!()),
            limit_m: 50.,
        });
        let f = camera();
        let mut runs = f.ranges(&nodes, 131);
        assert_eq!(runs.next(), Some(0..64));
        assert_eq!(runs.next(), Some(128..131));
        assert_eq!(runs.next(), None);
        assert_eq!(f.ranges(&nodes, 27).next(), Some(0..27));
    }

    #[test]
    fn clips_against_all_six_planes_including_metal_near() {
        let f = camera();
        for p in [
            [0.5, 0., 0.],
            [12., 0., 0.],
            [4., 5., 0.],
            [4., -5., 0.],
            [4., 0., 5.],
            [4., 0., -5.],
        ] {
            assert!(!f.intersects(Bounds { min: p, max: p }));
        }
        assert!(f.intersects(Bounds {
            min: [3., 4., -1.],
            max: [5., 7., 1.]
        }));
        assert!(f.intersects(Bounds {
            min: [1., 0., 0.],
            max: [1., 0., 0.]
        }));
    }

    #[test]
    fn compacts_two_lods_with_a_clipped_gap() -> Result<(), CapacityExceeded> {
        let f = camera();
        let source = [7., -4., 2., 9., 6.].map(|x| Part {
            bounds: Bounds {
                min: [x, 0., 0.],
                max: [x, 0., 0.],
            },
            detail_m: 3.,
            limit_m: 8.,
            payload: x,
        });
        let mut out = [0.; 5];
        assert_eq!(f.collect(&source, &mut out)?, [1, 2]);
        assert_eq!(out.as_slice().first_chunk::<3>(), Some(&[2., 6., 7.]));
        assert_eq!(f.collect(&source, &mut []), Err(CapacityExceeded));
        Ok(())
    }
}
