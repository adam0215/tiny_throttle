//! A borrowed disturbance around an active rotor or entry. Its samples
//! arrive at 60 Hz. Between them the 500 Hz sweep follows the vertical
//! velocity, including the fraction of a tick at which contact occurs.
use glam::{Vec2, Vec4};

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Ripple {
    pub height_m: f32,
    pub rise_mps: f32,
    pub velocity_mps: [f32; 2],
}

impl Ripple {
    pub const LIMIT_M: f32 = 0.0625;
    pub const PERIOD_S: f32 = 1. / 60.;
}

#[derive(Clone, Copy)]
pub struct WakePatch<'a> {
    nodes: &'a [Ripple],
    width: usize,
    origin: Vec2,
    pitch: f32,
    time: f32,
}

impl<'a> WakePatch<'a> {
    /// A square lattice of perturbations relative to the background water.
    /// The caller supplies one stationary row around the moving fluid.
    pub fn new(
        nodes: &'a [Ripple],
        width: usize,
        origin_m: [f32; 2],
        pitch_m: f32,
        seconds: f32,
    ) -> Option<Self> {
        let origin = Vec2::from_array(origin_m);
        (width >= 2
            && width.checked_mul(width) == Some(nodes.len())
            && origin.is_finite()
            && (0.001..=10.).contains(&pitch_m)
            && seconds.is_finite())
        .then_some(Self {
            nodes,
            width,
            origin,
            pitch: pitch_m,
            time: seconds,
        })
    }

    pub(super) fn spacing(self) -> f32 {
        self.pitch * 0.5
    }

    #[inline]
    pub(super) fn sample(self, p: Vec2, seconds: f32) -> (f32, Vec2, f32, Vec2) {
        let uv = (p - self.origin) / self.pitch;
        let dt = seconds - self.time;
        if !(-0.003..=Ripple::PERIOD_S + 0.003).contains(&dt)
            || !uv.cmpge(Vec2::ZERO).all()
            || uv.max_element() >= (self.width - 1) as f32
        {
            return (0., Vec2::ZERO, 0., Vec2::ZERO);
        }
        let [x, y] = uv.as_uvec2().to_array();
        let k = x as usize + y as usize * self.width;
        let [u, v] = uv.fract().to_array();
        let [a, b, c, d] = [k, k + 1, k + self.width, k + self.width + 1].map(|i| {
            let r = self.nodes.get(i).copied().unwrap_or_default();
            let [vx, vy] = r.velocity_mps;
            let h = r.height_m + dt * r.rise_mps;
            let bounded = h.clamp(-Ripple::LIMIT_M, Ripple::LIMIT_M);
            let rate = if h == bounded { r.rise_mps } else { 0. };
            Vec4::new(bounded, rate, vx, vy)
        });
        let mixed = d - c - b + a;
        let value = a + u * (b - a) + v * (c - a + u * mixed);
        let gradient = Vec2::new(b.x - a.x + v * mixed.x, c.x - a.x + u * mixed.x) / self.pitch;
        (value.x, gradient, value.y, Vec2::new(value.z, value.w))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{WaterCell, WaterField};
    use glam::Vec3;

    #[test]
    fn a_local_surface_transports_particles_and_expires_at_the_next_sample()
    -> Result<(), &'static str> {
        let nodes = core::array::from_fn::<_, 16, _>(|k| {
            let x = k % 4;
            let y = k / 4;
            if matches!(x, 1 | 2) && matches!(y, 1 | 2) {
                Ripple {
                    height_m: 0.01 * x as f32 - 0.003 * y as f32,
                    rise_mps: 0.2,
                    velocity_mps: [0.3, -0.5],
                }
            } else {
                Ripple::default()
            }
        });
        let cells = [WaterCell {
            depth_m: 2.,
            ..WaterCell::default()
        }; 4];
        let patch = WakePatch::new(&nodes, 4, [-0.15; 2], 0.1, 1.).ok_or("patch")?;
        let base = WaterField::new(&cells, 2, 1., 0.).ok_or("water")?;
        let water = base.with_wake(patch);
        let hit = water.sample(0., 0., 1.01);
        assert!((hit.height_m - 0.0125).abs() < 1e-6);
        assert!(Vec2::from_array(hit.slope).distance(Vec2::new(0.1, -0.03)) < 1e-5);
        // A particle moving across the tilted wave also gains 45 mm/s.
        assert!(Vec3::from_array(hit.velocity_mps).distance(Vec3::new(0.3, -0.5, 0.245)) < 1e-5);
        assert_eq!(water.sample(0., 0., 1.03).height_m, 0.);
        assert_eq!(water.sample(0.3, 0., 1.01).height_m, 0.);
        assert!(WakePatch::new(&nodes, 3, [0.; 2], 0.1, 0.).is_none());
        Ok(())
    }
}
