//! Low-order inflow approximations. All factors act on actual rotor thrust,
//! so walls and neighbouring rotors exert no phantom force with power cut.
use super::{AIR_DENSITY, Profile};
use crate::Fixture;
use glam::{Vec2, Vec3, Vec4};

/// Fractional flight time from a donor disk to a downstream disk. Each
/// slot stores thrust deficits due at the same tick, in mixer order.
/// Wakes are ballistic over the short crossing, even if the donor stops.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Transport {
    pending: [Vec4; 32],
    cursor: usize,
}

impl Transport {
    pub(super) fn step(&mut self, flight: &Profile, v: Vec3, force: Vec4, eddies: Vec4) -> Vec4 {
        let arriving = self
            .pending
            .get_mut(self.cursor)
            .map(core::mem::take)
            .unwrap_or_default();
        let speed2 = v.truncate().length_squared();
        if speed2 > 1. && force.max_element() > 0. {
            let induced = (force * (4. / (2. * AIR_DENSITY * flight.disc_area_m2()))).sqrt();
            let strength =
                force / (force + Vec4::splat(flight.wake_load_n)) * (Vec4::ONE + eddies * 0.32);
            let x = Vec2::X * (2. * flight.arm_x_m);
            let y = Vec2::Y * (2. * flight.arm_y_m);
            let [fl, fr, rl, rr] = [Vec4::X, Vec4::Y, Vec4::Z, Vec4::W];
            for (a, b, span) in [
                (fl, rl, x),
                (fr, rr, x),
                (fl, fr, y),
                (rl, rr, y),
                (fl, rr, x + y),
                (fr, rl, x - y),
            ] {
                let seconds = span.dot(v.truncate()) / speed2;
                let (donor, receiver) = if seconds > 0. { (a, b) } else { (b, a) };
                let ticks = seconds.abs() / crate::STEP.as_secs_f32();
                if ticks >= 31. {
                    continue;
                }
                let radius = flight.prop_radius_m;
                let miss = span - seconds * v.truncate();
                let overlap = 1. - miss.length_squared() / (4. * radius * radius);
                if overlap <= 0. {
                    continue;
                }
                let drop = seconds * (v.z + donor.dot(induced)) / (2. * radius);
                let reach = overlap / (1. + drop * drop);
                // Diffuse the oldest parcels smoothly out of the time window.
                let fade = ((31. - ticks) * 0.2).min(1.);
                let loss = 0.036 * reach * reach * donor.dot(strength) * fade;
                self.deposit(ticks.max(1.), receiver * loss);
            }
        }
        self.cursor = (self.cursor + 1) % self.pending.len();
        // Multiple arrivals can coincide as airspeed changes rapidly.
        Vec4::ONE - arriving.min(Vec4::splat(0.12))
    }

    fn deposit(&mut self, ticks: f32, loss: Vec4) {
        let whole = Vec2::splat(ticks).floor();
        let delay = whole.as_uvec2().x as usize;
        let fraction = ticks - whole.x;
        for (dt, weight) in [(delay, 1. - fraction), (delay + 1, fraction)] {
            let slot = (self.cursor + dt) % self.pending.len();
            if let Some(value) = self.pending.get_mut(slot) {
                *value += loss * weight;
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Surface {
    ceiling: f32,
    wall: f32,
    pub(super) draw: Vec3,
}

impl Surface {
    pub(super) fn lift(self) -> f32 {
        1. + 0.231 * self.ceiling - 0.085 * self.wall
    }

    pub(super) fn inspect(
        &mut self,
        radius: f32,
        p: Vec3,
        up: Vec3,
        low: Vec3,
        high: Vec3,
        fixture: Option<&Fixture>,
    ) {
        let range = 4. * radius;
        let to_bounds = p - p.clamp(low, high);
        if to_bounds.length_squared() >= range * range {
            return;
        }
        let delta = if let Some(part) = fixture {
            let at = part.inverse * (p - part.origin);
            let mut nearest = at.clamp(-part.half, part.half);
            if part.round {
                let radial = at.truncate() / part.half.truncate();
                nearest = (radial.clamp_length_max(1.) * part.half.truncate()).extend(nearest.z);
            }
            part.inverse.conjugate() * (at - nearest)
        } else {
            to_bounds
        };
        let gap = delta.length();
        if !(1e-6..range).contains(&gap) {
            return;
        }
        let n = delta / gap;
        let cosine = n.dot(up);
        // The inflow side gains thrust near a ceiling. A close wall
        // recirculates air at the disk edge and pulls toward the surface.
        // Keep only the strongest exposure, independent of panel count.
        let axial = (-cosine).max(0.) * (1. - gap / range);
        self.ceiling = self.ceiling.max(axial * axial);
        let side = (1. - 4. * cosine * cosine).max(0.);
        let rim = ((range - gap) / (range - radius)).min(1.);
        let wall = side * rim * rim;
        if wall > self.wall {
            self.wall = wall;
            self.draw = (up * cosine - n) * (wall * 0.042);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FIVE: &Profile = crate::Drone::Freestyle.profile();

    fn steady(v: Vec3, force: Vec4) -> Vec4 {
        let mut flow = Transport::default();
        for _ in 0..32 {
            flow.step(FIVE, v, force, Vec4::ZERO);
        }
        flow.step(FIVE, v, force, Vec4::ZERO)
    }

    #[test]
    fn wake_moves_downstream_and_needs_a_loaded_donor() {
        let force = Vec4::splat(1.7);
        let advance = Vec3::X * 21.;
        assert_eq!(steady(Vec3::ZERO, force), Vec4::ONE);
        assert_eq!(steady(advance, Vec4::new(0., 0., 2., 2.)), Vec4::ONE);
        let [a, b, c, d] = steady(advance, force).to_array();
        assert_eq!((a, b), (1., 1.));
        assert!(c < 0.99 && c == d);
        assert_eq!(steady(-advance, force), Vec4::new(c, d, 1., 1.));
        let side = steady(Vec3::Y * 21., force);
        assert_eq!((side.x, side.z), (1., 1.));
        assert!(side.y < 0.99 && side.y == side.w);
        assert!(steady(advance + 33. * Vec3::Z, force).z > c);
    }

    #[test]
    fn diagonal_wake_reaches_opposite_corner_and_carries_donor_turbulence() {
        let mut flow = Transport::default();
        // 150 mm by 168 mm at (15, 16.8) m/s is a five-tick crossing.
        let v = Vec3::new(15., 16.8, 0.);
        for tick in 0..8 {
            let load = if tick < 2 { Vec4::X * 2. } else { Vec4::ZERO };
            let eddy = if tick == 0 { Vec4::X } else { -Vec4::X };
            let factor = flow.step(FIVE, v, load, eddy);
            if tick == 5 {
                // 8.03 m/s induced velocity drops the wake 80 mm in 10 ms.
                assert!((factor.w - 0.9861).abs() < 0.0001);
            } else if tick == 6 {
                assert!((factor.w - 0.9928).abs() < 0.0001);
            } else {
                assert!((factor.w - 1.).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn a_single_wake_survives_cut_and_splits_over_fractional_arrival_ticks() {
        let mut flow = Transport::default();
        // Front to back at 30 m/s takes 5 ms, between ticks two and three.
        assert_eq!(
            flow.step(FIVE, Vec3::X * 30., Vec4::X * 2., Vec4::ZERO),
            Vec4::ONE
        );
        let mut coast = || flow.step(FIVE, Vec3::ZERO, Vec4::ZERO, Vec4::ZERO);
        assert_eq!(coast(), Vec4::ONE);
        let first = coast();
        assert!(first.z < 1. && first.x == 1. && first.y == 1. && first.w == 1.);
        assert!(first.abs_diff_eq(coast(), 1e-6));
        for _ in 0..64 {
            assert_eq!(coast(), Vec4::ONE);
        }
    }

    #[test]
    fn round_post_ignores_empty_corners_and_duplicate_surfaces() -> Result<(), &'static str> {
        let post = Fixture::new([0.; 3], [2.; 3], [0., 0., 0., 1.], true).ok_or("post")?;
        let mut flow = Surface::default();
        let mut probe = |p| {
            flow.inspect(
                FIVE.prop_radius_m,
                p,
                Vec3::Z,
                post.min,
                post.max,
                Some(&post),
            );
            (flow.draw, flow.lift())
        };
        assert_eq!(probe(Vec3::new(1.04, 1.04, 0.)), (Vec3::ZERO, 1.));
        let p = Vec3::X * 1.11;
        let (draw, gain) = probe(p);
        assert!(draw.x < 0. && gain < 1.);
        assert_eq!(probe(p), (draw, gain));
        Ok(())
    }
}
