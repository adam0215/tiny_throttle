//! Controlled wave-tank excitation for Skäret. Drive two opposing rows of
//! normal velocities like paddles. The interior sees only the resulting
//! fluxes, never an imposed surface or an artificial source of foam.
use crate::world::fluid::{DX, Grid, N};

fn stroke(tick: u32, start: u32, period: u32) -> f32 {
    let fraction = tick.saturating_sub(start) as f32 / period as f32;
    if fraction >= 1. {
        return 0.;
    }
    // One forward and one return stroke. No net displacement of a paddle.
    let phase = fraction * std::f32::consts::PI;
    0.96 * phase.sin() * (2. * phase).sin()
}

pub(super) fn drive(grid: &mut Grid, tick: u32) {
    // The first two strokes can be compared directly. Then a pair of
    // synchronous crests, followed by a shorter, asymmetric doublet.
    let t = tick % 660;
    let pair = stroke(t, 262, 56);
    let left = stroke(t, 20, 56) + pair + stroke(t, 388, 46) + stroke(t, 434, 46);
    let right = stroke(t, 141, 56) + pair + stroke(t, 405, 61);
    for (x, speed) in [(13, left), (N - 15, -right)] {
        if speed == 0. {
            continue;
        }
        for y in 1..N - 1 {
            let at = y * N + x;
            let distance = y.abs_diff(N / 2) as f32 * DX;
            let weight = (1. - (distance / 2.26).powi(4)).max(0.);
            if let Some(cell) = grid.cells.get_mut(at) {
                cell.velocity.x += weight * (speed - cell.velocity.x);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::fluid::{EXCURSION, Medium};
    use glam::Vec2;

    #[test]
    fn return_stroke_balances_the_piston() {
        for period in [46, 56, 61] {
            let net = (0..100).map(|t| stroke(t, 5, period)).sum::<f32>();
            assert!(net.abs() < 1e-5, "net stroke {net}");
        }
    }

    #[test]
    fn a_pair_of_wakes_reaches_the_centre_after_the_paddles_stop() {
        let mut pool = Grid::new();
        let mid = (N / 2) * (N + 1);
        let mut peaks = [0_f32; 3];
        let mut foam = [0_f32; 3];
        let mut times = [0; 3];
        for t in 0..388 {
            drive(&mut pool, t);
            pool.step(Medium::Water, Vec2::ZERO);
            let Some(probe) = pool.cells.get(mid) else {
                unreachable!()
            };
            assert!(probe.head.abs() <= EXCURSION);
            for (i, start) in [20, 141, 262].into_iter().enumerate() {
                if (start..start + 121).contains(&t)
                    && let (Some(peak), Some(air), Some(time)) =
                        (peaks.get_mut(i), foam.get_mut(i), times.get_mut(i))
                {
                    if probe.head > *peak {
                        *peak = probe.head;
                        *time = t - start;
                    }
                    *air = air.max(probe.dye);
                }
            }
        }
        eprintln!("paddles at centre: crest {peaks:?} m, peak ticks {times:?}, air {foam:?}");
        let [a, b, c] = peaks;
        // Wave speed sqrt(g * 0.17) ≈ 1.29 m/s. A free ripple needs
        // about 100 ticks to travel 2.125 m. Large crests steepen earlier.
        assert!(times.iter().all(|t| (57..121).contains(t)));
        assert!(a > 0.005 && b > 0.005);
        assert!(c > 1.2 * a.max(b) && c < a + b);
        let [a, b, both] = foam;
        assert!(a.max(b) < 0.01 && both > 0.12);
    }
}
