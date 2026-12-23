//! Conservative world-space culling before GPU encoding. Buffers belong to the caller.
#![no_std]
#![forbid(clippy::arithmetic_side_effects)]
mod frustum;
pub use frustum::{Cluster, Frustum, Panel, Part};
mod sweep;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct InstanceId(pub u32);

#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    min: [f32; 3],
    max: [f32; 3],
}

impl Bounds {
    /// Validate at load time. Flat surfaces are valid.
    pub fn new(min: [f32; 3], max: [f32; 3]) -> Option<Self> {
        min.into_iter()
            .zip(max)
            .all(|(lo, hi)| lo.is_finite() && hi.is_finite() && lo <= hi)
            .then_some(Self { min, max })
    }

    /// A box around the camera for coarse visibility queries.
    pub fn around(position: [f32; 3], radius: f32) -> Option<Self> {
        Self::new(position.map(|v| v - radius), position.map(|v| v + radius))
    }

    fn overlaps(self, other: Self) -> bool {
        self.min.into_iter().zip(other.max).all(|(lo, hi)| lo <= hi)
            && other.min.into_iter().zip(self.max).all(|(lo, hi)| lo <= hi)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Instance {
    pub id: InstanceId,
    pub bounds: Bounds,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CapacityExceeded;

/// Returns only initialized IDs in input order. On overflow the scratch contents are invalid.
/// The visible slice keeps scratch borrowed until the consumer finishes.
///
/// ```compile_fail
/// use frottle_frame::{Bounds, InstanceId, visible};
/// fn encode(view: Bounds) {
///     let mut scratch = [InstanceId(0); 4];
///     let ids = visible(view, &[], &mut scratch);
///     scratch.fill(InstanceId(1));
///     core::hint::black_box(ids);
/// }
/// ```
pub fn visible<'a>(
    view: Bounds,
    scene: &[Instance],
    scratch: &'a mut [InstanceId],
) -> Result<&'a [InstanceId], CapacityExceeded> {
    let mut slots = scratch.iter_mut();
    for item in scene {
        if view.overlaps(item.bounds) {
            *slots.next().ok_or(CapacityExceeded)? = item.id;
        }
    }
    let remaining = slots.len();
    let used = scratch.len().saturating_sub(remaining);
    Ok(scratch.split_at(used).0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_bounds() {
        for low in [f32::NAN, f32::NEG_INFINITY, 2.] {
            assert!(Bounds::new([low; 3], [1.; 3]).is_none());
        }
    }

    #[test]
    fn culls_before_writing_and_reports_overflow() -> Result<(), CapacityExceeded> {
        let view = Bounds {
            min: [0.; 3],
            max: [1.; 3],
        };
        let scene = [2_u8, 1, 0].map(|n| Instance {
            id: InstanceId(u32::from(n)),
            bounds: Bounds {
                min: [f32::from(n); 3],
                max: [3.; 3],
            },
        });
        let mut slots = [InstanceId(99); 3];
        assert_eq!(
            visible(view, &scene, &mut slots)?,
            &[InstanceId(1), InstanceId(0)]
        );
        assert_eq!(
            visible(view, &scene, &mut [InstanceId(0)]),
            Err(CapacityExceeded)
        );
        assert_eq!(visible(view, &[], &mut slots)?, &[]);
        Ok(())
    }
}
