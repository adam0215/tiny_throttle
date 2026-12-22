use super::Bounds;

impl Bounds {
    /// Earliest fraction along a point's path through a closed box.
    /// Testing the whole segment catches thin surfaces between physics ticks.
    pub fn entry(self, from: [f32; 3], to: [f32; 3]) -> Option<f32> {
        let mut near = 0.0_f32;
        let mut far = 1.0_f32;
        let axes = from
            .into_iter()
            .zip(to)
            .zip(self.min.into_iter().zip(self.max));
        for ((start, end), (lo, hi)) in axes {
            let delta = end - start;
            if !delta.is_finite() {
                return None;
            }
            if delta == 0. {
                if !(lo..=hi).contains(&start) {
                    return None;
                }
                continue;
            }

            let a = (lo - start) / delta;
            let b = (hi - start) / delta;
            near = near.max(a.min(b));
            far = far.min(a.max(b));
            if near > far {
                return None;
            }
        }
        Some(near)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossing_tangent_inside_and_miss() {
        let b = Bounds {
            min: [0.; 3],
            max: [1.; 3],
        };
        assert_eq!(b.entry([2.; 3], [-2.; 3]), Some(0.25));
        assert_eq!(b.entry([-1., 1., 0.], [1., 1., 0.]), Some(0.5));
        assert_eq!(b.entry([0.; 3], [0.; 3]), Some(0.));
        assert_eq!(b.entry([-1.; 3], [1., -1., 0.]), None);
    }
}
