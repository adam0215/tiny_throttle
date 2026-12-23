//! Low-order inflow approximations. All factors act on actual rotor thrust,
//! so walls and neighbouring rotors exert no phantom force with power cut.
use super::{AIR_DENSITY, Freestyle};
use crate::Fixture;
use glam::{Vec3, Vec4};

/// Project the upstream rotor wake onto its neighbour. Transverse flight
/// moves it off the adjacent disk. Axial flow carries it out of the plane.
pub(super) fn interference(v: Vec3, force: Vec4) -> Vec4 {
    let induced2 = force.element_sum() / (2. * AIR_DENSITY * Freestyle::ROTOR_AREA_M2);
    let baseline = induced2 + v.z * v.z + 1.;
    let reach = |along: f32, across: f32| {
        let square = along * along;
        let overlap = square / (baseline + square + 3.5 * across * across);
        0.036 * overlap * overlap
    };
    let x = reach(v.x, v.y);
    let y = reach(v.y, v.x);
    let [fl, fr, rl, rr] = (force / (force + Vec4::splat(1.5))).to_array();
    let streamwise = if v.x >= 0. {
        Vec4::new(0., 0., fl, fr)
    } else {
        Vec4::new(rl, rr, 0., 0.)
    };
    let lateral = if v.y >= 0. {
        Vec4::new(0., fl, 0., rl)
    } else {
        Vec4::new(fr, 0., rr, 0.)
    };
    Vec4::ONE - streamwise * x - lateral * y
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
        p: Vec3,
        up: Vec3,
        low: Vec3,
        high: Vec3,
        fixture: Option<&Fixture>,
    ) {
        let range = 4. * Freestyle::PROP_RADIUS_M;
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
        let rim = ((range - gap) / (range - Freestyle::PROP_RADIUS_M)).min(1.);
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

    #[test]
    fn wake_moves_downstream_and_needs_a_loaded_donor() {
        let force = Vec4::splat(1.7);
        let advance = Vec3::X * 21.;
        assert_eq!(interference(Vec3::ZERO, force), Vec4::ONE);
        assert_eq!(interference(advance, Vec4::new(0., 0., 2., 2.)), Vec4::ONE);
        let [a, b, c, d] = interference(advance, force).to_array();
        assert_eq!((a, b), (1., 1.));
        assert!(c < 0.99 && c == d);
        assert_eq!(interference(-advance, force), Vec4::new(c, d, 1., 1.));
        assert_eq!(interference(Vec3::Y * 21., force), Vec4::new(1., c, 1., d));
        assert!(interference(advance + 33. * Vec3::Z, force).z > c);
    }

    #[test]
    fn round_post_ignores_empty_corners_and_duplicate_surfaces() -> Result<(), &'static str> {
        let post = Fixture::new([0.; 3], [2.; 3], [0., 0., 0., 1.], true).ok_or("post")?;
        let mut flow = Surface::default();
        let mut probe = |p| {
            flow.inspect(p, Vec3::Z, post.min, post.max, Some(&post));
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
