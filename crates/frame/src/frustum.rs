//! Conservative Metal clip planes and projected detail selection. No GPU types.
use super::{Bounds, CapacityExceeded};
mod occlusion;
mod packets;
pub use occlusion::Panel;

// Walk just the planes or blockers that still intersect this cluster.
#[inline]
fn selected<T>(items: &[T], mut mask: u8) -> impl Iterator<Item = &T> {
    core::iter::from_fn(move || {
        if mask == 0 {
            return None;
        }
        let index = mask.trailing_zeros();
        mask &= mask.wrapping_sub(1);
        items.get(index as usize)
    })
}

#[inline]
fn inside([a, b, c, d]: [f32; 4], [x0, y0, z0]: [f32; 3], [x1, y1, z1]: [f32; 3]) -> bool {
    a * if a >= 0. { x1 } else { x0 }
        + b * if b >= 0. { y1 } else { y0 }
        + c * if c >= 0. { z1 } else { z0 }
        + d
        >= -0.0001
}

#[derive(Clone, Copy, PartialEq)]
pub struct Frustum {
    planes: [[f32; 4]; 6],
    eye: [f32; 3],
    zoom_squared: f32,
    full_detail: bool,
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
            full_detail: false,
            zoom_squared: a * a + b * b + c * c,
        }
    }

    /// Extend mesh and ground cover detail without changing the clip planes.
    pub fn extend_detail(&mut self, scale: f32) {
        self.zoom_squared *= scale * scale;
    }

    /// Keep the nearest profile at any distance, retaining planes and blockers.
    pub fn set_full_detail(&mut self, enabled: bool) {
        self.full_detail = enabled;
    }

    pub fn intersects(&self, bounds: Bounds) -> bool {
        self.planes
            .iter()
            .all(|&p| inside(p, bounds.min, bounds.max))
            && !self.screen.hides(bounds)
    }

    // The most positive corner rejects a whole run. The opposite corner
    // proves that a plane can be dropped for every member of that run.
    fn clip_planes(&self, b: Bounds) -> Option<u8> {
        let mut mask = 0;
        for (i, &p) in self.planes.iter().enumerate() {
            if !inside(p, b.min, b.max) {
                return None;
            }
            if !inside(p, b.max, b.min) {
                mask |= 1 << i;
            }
        }
        Some(mask)
    }

    fn distance_squared(&self, bounds: Bounds) -> f32 {
        if self.full_detail {
            return 0.;
        }
        // Distance to the closest point avoids downgrading a long nearby beam.
        self.eye
            .into_iter()
            .zip(bounds.min)
            .zip(bounds.max)
            .map(|((v, lo), hi)| {
                // Bounds have already been validated during scene preparation.
                let d = v - v.max(lo).min(hi);
                d * d
            })
            .sum()
    }

    fn within_range(&self, node: &Cluster) -> bool {
        self.distance_squared(node.bounds) <= self.zoom_squared * node.limit_m * node.limit_m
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
        let visible = |node: &Cluster| self.within_range(node) && self.intersects(node.bounds);
        core::iter::from_fn(move || {
            let (start, _) = remaining.find(|(_, c)| visible(c))?;
            let first = start.saturating_mul(Cluster::WIDTH);
            let end = remaining
                .find(|(_, c)| !visible(c))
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
        let [a, b, _] = self.compact(source, None, storage, 0.)?;
        Ok([a, b])
    }

    /// Build clusters once, after sorting. Never mutate the source between
    /// building the hierarchy and collecting its visible instances.
    pub fn collect_clustered<T: Copy>(
        &self,
        source: &[Part<T>],
        clusters: &[Cluster],
        storage: &mut [T],
    ) -> Result<[usize; 2], CapacityExceeded> {
        let [a, b, _] = self.collect_three(source, clusters, storage, 0.)?;
        Ok([a, b])
    }

    /// Partition in one pass into caller-owned storage. Grow the first two
    /// levels from the front and the last from the back. Inserting a near
    /// item displaces at most one middle item. Order within an opaque level
    /// is unspecified. A zero factor selects just two levels.
    pub fn collect_three<T: Copy>(
        &self,
        source: &[Part<T>],
        clusters: &[Cluster],
        storage: &mut [T],
        factor: f32,
    ) -> Result<[usize; 3], CapacityExceeded> {
        self.compact(source, Some(clusters), storage, factor)
    }

    fn compact<T: Copy>(
        &self,
        source: &[Part<T>],
        clusters: Option<&[Cluster]>,
        storage: &mut [T],
        factor: f32,
    ) -> Result<[usize; 3], CapacityExceeded> {
        let groups = source.chunks(Cluster::WIDTH);
        if clusters.is_some_and(|nodes| nodes.len() != groups.len()) {
            return Err(CapacityExceeded);
        }
        let output = storage.get_mut(..source.len()).ok_or(CapacityExceeded)?;
        let mut near = 0usize;
        let mut front = 0usize;
        let mut tail = output.len();
        let factor2 = if factor == 0. { 1. } else { factor * factor };
        let mut keep = |item: &Part<T>, close: bool, far: bool| {
            if far || (factor == 0. && !close) {
                tail = tail.saturating_sub(1);
                *output.get_mut(tail).ok_or(CapacityExceeded)? = item.payload;
            } else {
                let mut value = item.payload;
                if close {
                    if near != front {
                        core::mem::swap(output.get_mut(near).ok_or(CapacityExceeded)?, &mut value);
                    }
                    near = near.saturating_add(1);
                }
                *output.get_mut(front).ok_or(CapacityExceeded)? = value;
                front = front.saturating_add(1);
            }
            Ok(())
        };

        for (i, parts) in groups.enumerate() {
            let (clip, blockers) = if let Some(nodes) = clusters {
                let node = nodes.get(i).ok_or(CapacityExceeded)?;
                if !self.within_range(node) {
                    continue;
                }
                let Some(clip) = self.clip_planes(node.bounds) else {
                    continue;
                };
                let Some(blockers) = self.screen.blockers(node.bounds) else {
                    continue;
                };
                (clip, blockers)
            } else {
                (0b11_1111, self.screen.all())
            };

            // Widely scattered groups touch many planes and masks. Most of
            // their members fail early, at different planes in each lane.
            let (packets, rest) = if blockers != 0 && clip.count_ones() >= 4 {
                ([].as_slice(), parts)
            } else {
                parts.as_chunks::<4>()
            };
            for packet in packets {
                let (live, close, far) = self.visible_lanes(packet, clip, blockers, factor2);
                for (lane, item) in packet.iter().enumerate() {
                    let bit = 1 << lane;
                    if live & bit != 0 {
                        keep(item, close & bit != 0, far & bit != 0)?;
                    }
                }
            }

            for item in rest {
                let b = item.bounds;
                let d = self.distance_squared(b);
                if d > self.zoom_squared * item.limit_m * item.limit_m
                    || !selected(&self.planes, clip).all(|&p| inside(p, b.min, b.max))
                    || self.screen.hidden_by(b, blockers)
                {
                    continue;
                }
                let threshold = self.zoom_squared * item.detail_m * item.detail_m;
                keep(item, d <= threshold, d > threshold * factor2)?;
            }
        }

        let far = output.len().saturating_sub(tail);
        if tail > front && far > 0 {
            output.copy_within(tail.., front);
        }
        if factor == 0. {
            Ok([near, far, 0])
        } else {
            Ok([near, front.saturating_sub(near), far])
        }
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
    fn full_detail_preserves_clipping_and_skips_mesh_retirement() {
        let mut f = camera();
        let parts = [8., -3.].map(|x| Part {
            bounds: Bounds::around([x, 0., 0.], 0.2).unwrap_or_else(|| unreachable!()),
            detail_m: 0.5,
            limit_m: 1.,
            payload: 1u32,
        });
        let mut out = [0; 2];
        assert_eq!(f.collect(&parts, &mut out), Ok([0, 0]));
        f.set_full_detail(true);
        assert_eq!(f.collect(&parts, &mut out), Ok([1, 0]));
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
    fn partial_cluster_keeps_only_the_crossing_planes_and_blockers() -> Result<(), CapacityExceeded>
    {
        let mut f = camera();
        let panel = |y| {
            Panel::new([3., y, 0.], [0., 0.5, 0.], [0., 0., 0.5]).unwrap_or_else(|| unreachable!())
        };
        f.cover(&[panel(-1.), panel(1.5)]);
        // The second panel hides the point at y=3 but only grazes the
        // one at y=4. The last two points cross different clip planes.
        let parts = [
            [6., 3., 0.],
            [6., 4., 0.],
            [3., 1., 0.],
            [6., 7., 0.],
            [6., 5., -7.],
        ]
        .map(|p| Part {
            bounds: Bounds { min: p, max: p },
            detail_m: 5.,
            limit_m: 20.,
            payload: p,
        });
        let node = Cluster::build(&parts).next().ok_or(CapacityExceeded)?;
        let mut out = [[0.; 3]; 5];
        assert_eq!(f.collect_clustered(&parts, &[node], &mut out)?, [1, 1]);
        assert_eq!(out[0], [3., 1., 0.]);
        assert_eq!(out[1], [6., 4., 0.]);
        Ok(())
    }

    #[test]
    fn four_lanes_match_scalar_clipping_masks_and_distance_boundaries() {
        let mut f = camera();
        let walls = [-2., -0.5, 0.75, 2.].map(|y| {
            Panel::new([3., y, 0.], [0.2, 0.5, 0.], [0., 0., 1.]).unwrap_or_else(|| unreachable!())
        });
        f.cover(&walls);
        for full in [false, true] {
            f.set_full_detail(full);
            for step in -36i16..=36 {
                for x in [0.8, 2., 3., 6., 8., 11.2] {
                    let parts = [-1., -0.01, 0., 0.3].map(|offset| {
                        let point = [x, f32::from(step) * 0.22 + offset, offset * 1.7];
                        Part {
                            bounds: Bounds::around(point, 0.13).unwrap_or_else(|| unreachable!()),
                            limit_m: 9.,
                            detail_m: 3.,
                            payload: (),
                        }
                    });
                    let (live, close, far) = f.visible_lanes(&parts, 63, f.screen.all(), 4.);
                    for (i, part) in parts.iter().enumerate() {
                        let bit = 1 << i;
                        let d = f.distance_squared(part.bounds);
                        let visible = d <= 81. && f.intersects(part.bounds);
                        assert_eq!(live & bit != 0, visible);
                        if visible {
                            assert_eq!(close & bit != 0, d <= 9.);
                            assert_eq!(far & bit != 0, d > 36.);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn three_levels_preserve_thresholds_and_report_short_scratch() -> Result<(), CapacityExceeded> {
        let f = camera();
        let source = [7., -4., 2., 9., 6., 3., 8.].map(|x| Part {
            bounds: Bounds {
                min: [x, 0., 0.],
                max: [x, 0., 0.],
            },
            detail_m: 3.,
            limit_m: 8.,
            payload: x,
        });
        let cluster = Cluster::build(&source).next().ok_or(CapacityExceeded)?;
        let nodes = &[cluster];
        let mut out = [0.; 7];
        assert_eq!(f.collect_three(&source, nodes, &mut out, 2.)?, [2, 1, 2]);
        assert_eq!(out.first_chunk::<5>(), Some(&[2., 3., 6., 8., 7.]));
        assert_eq!(
            f.collect_three(&source, nodes, &mut [0.; 6], 2.),
            Err(CapacityExceeded)
        );
        assert_eq!(f.collect_three(&source, nodes, &mut out, 0.)?, [2, 3, 0]);
        assert_eq!(
            f.collect_three(&source, &[], &mut out, 2.),
            Err(CapacityExceeded)
        );
        Ok(())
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

        let mut extended = f;
        extended.extend_detail(2.5);
        assert_eq!(extended.collect(&source, &mut out)?, [3, 1]);
        Ok(())
    }
}
