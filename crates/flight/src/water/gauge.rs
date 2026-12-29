//! A fixed spray source can refer to the same launch on successive frames.
//! Only the travelling bands are reusable. Local wake and reflections can
//! change even at the same instant, for example after rewinding.
use super::{WaterField, WaterSample};
use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Incident {
    pub height_m: f32,
    pub depth_m: f32,
    pub slope: [f32; 2],
    pub rise_mps: f32,
}

impl From<WaterSample> for Incident {
    fn from(s: WaterSample) -> Self {
        Self {
            height_m: s.height_m,
            depth_m: s.depth_m,
            slope: s.slope,
            rise_mps: s.rise_mps,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct WaveGauge {
    key: Option<Key>,
    value: Bands,
}

impl WaveGauge {
    pub fn sample(&mut self, field: WaterField<'_>, x: f32, y: f32, seconds: f32) -> WaterSample {
        field.surface::<true, true>(Vec2::new(x, y), seconds, Some(self))
    }

    pub fn incident(&mut self, field: WaterField<'_>, x: f32, y: f32, seconds: f32) -> Incident {
        field
            .surface::<true, false>(Vec2::new(x, y), seconds, Some(self))
            .into()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    point: [u32; 2],
    seconds: u32,
    phase: u32,
    shift: [u32; 2],
    echo: u32,
    echo_gradient: [u32; 2],
    chop: bool,
    velocity: bool,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Bands {
    pub h: f32,
    pub slope: Vec2,
    pub rise: f32,
    pub drift: Vec2,
}

impl Bands {
    #[inline]
    pub(super) fn at<const GRADIENTS: bool, const VELOCITY: bool>(
        p: Vec2,
        seconds: f32,
        (phase, shift): (f32, Vec2),
        (echo, echo_gradient): (f32, Vec2),
        chop: bool,
        gauge: Option<&mut WaveGauge>,
    ) -> Self {
        if let Some(gauge) = gauge {
            let key = Key {
                point: p.to_array().map(f32::to_bits),
                seconds: seconds.to_bits(),
                phase: phase.to_bits(),
                shift: shift.to_array().map(f32::to_bits),
                echo: echo.to_bits(),
                echo_gradient: echo_gradient.to_array().map(f32::to_bits),
                chop,
                velocity: VELOCITY,
            };
            if gauge.key != Some(key) {
                gauge.key = Some(key);
                gauge.value = Self::sum::<GRADIENTS, VELOCITY>(
                    p,
                    seconds,
                    (phase, shift),
                    (echo, echo_gradient),
                    chop,
                );
            }
            return gauge.value;
        }
        Self::sum::<GRADIENTS, VELOCITY>(p, seconds, (phase, shift), (echo, echo_gradient), chop)
    }

    fn sum<const GRADIENTS: bool, const VELOCITY: bool>(
        p: Vec2,
        seconds: f32,
        (phase, shift): (f32, Vec2),
        (echo, echo_gradient): (f32, Vec2),
        chop: bool,
    ) -> Self {
        let mut h = 0.;
        let mut slope = Vec2::ZERO;
        let mut rise = 0.;
        let mut drift = Vec2::ZERO;
        let [(sx, dx), (sy, dy)] = WaterField::REFRACTION.map(|(axis, distance)| {
            let axis = Vec2::from_array(axis);
            let [cos, sin] = Vec2::from_angle(p.dot(axis)).to_array();
            (distance * sin, axis * (distance * cos))
        });
        let q = p + Vec2::new(sx, sy);
        let short = if chop {
            WaterField::CHOP.as_slice()
        } else {
            &[]
        };
        for &band in WaterField::BANDS.iter().chain(short) {
            let dir = Vec2::from_array(band.direction);
            let k = band.radians_per_m;
            let amplitude = band.amplitude_m * if band.echo { echo } else { 1. };
            let omega = Vec2::splat(9.81 * k).sqrt().x;
            let angle = k * (q.dot(dir) + phase) - omega * (seconds + band.delay_s);
            let [cos, sin] = Vec2::from_angle(angle).to_array();
            h += amplitude * sin;
            if !GRADIENTS {
                continue;
            }
            rise -= amplitude * omega * cos;
            // Pull the phase gradient back to the unwarped surface. The
            // particle velocity must follow that same local wave normal.
            let normal = dir + dx * dir.x + dy * dir.y + shift;
            if VELOCITY {
                drift += normal.normalize_or_zero() * (amplitude * omega * sin);
            }
            slope += normal * (amplitude * k * cos);
            if band.echo {
                slope += echo_gradient * (band.amplitude_m * sin);
            }
        }
        Self {
            h,
            slope,
            rise,
            drift,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Ripple, WakePatch, WaterCell};

    fn bits(w: WaterSample) -> [u32; 14] {
        let [dx, dy] = w.slope;
        let [x, y, z] = w.velocity_mps;
        let [u, v] = w.current_mps;
        [
            w.height_m,
            w.depth_m,
            dx,
            dy,
            x,
            y,
            z,
            u,
            v,
            w.rise_mps,
            w.amplitude,
            w.shore_m,
            w.breaking,
            w.normal().z,
        ]
        .map(f32::to_bits)
    }

    #[test]
    fn reduced_queries_and_repeated_launches_follow_the_complete_surface()
    -> Result<(), &'static str> {
        let cells = [0., 0.4, 0.8, 1.].map(|a| WaterCell {
            depth_m: a - 0.1,
            amplitude: a,
            current_mps: [-a, a],
            phase_m: a * 0.2,
            reflected: a * 0.8,
            shore_m: 2. * a,
        });
        let field = WaterField::new(&cells, 2, 1., 0.07).ok_or("sea")?;
        let echoes = [[128; 4], [150; 4], [132; 4], [136; 4]];
        let coast = field
            .with_scattering(&echoes, 2, [-0.5; 2], 1.)
            .ok_or("echo")?;
        let nodes = [Ripple {
            height_m: 0.015,
            rise_mps: -0.07,
            velocity_mps: [0.2, 0.],
        }; 4];
        let patch = WakePatch::new(&nodes, 2, [-0.5; 2], 1., 1.).ok_or("wake")?;
        let mut gauge = WaveGauge::default();
        for time in [0., 1., 1.002, 5., 1.] {
            for x in [-1., -0.5, 0., 0.27, 0.5, 1.] {
                for y in [-0.5, -0.32, 0., 0.36, 0.5] {
                    for sea in [field, coast, coast.with_wake(patch), coast.with_chop(true)] {
                        let full = sea.sample(x, y, time);
                        let (height, depth) = sea.height_depth(x, y, time);
                        assert_eq!(height.to_bits(), full.height_m.to_bits());
                        assert_eq!(depth.to_bits(), full.depth_m.to_bits());
                        for _ in 0..2 {
                            assert_eq!(bits(gauge.sample(sea, x, y, time)), bits(full));
                        }
                        for wave in [
                            sea.incident(x, y, time),
                            gauge.incident(sea, x, y, time),
                            gauge.incident(sea, x, y, time),
                        ] {
                            assert_eq!(wave.height_m.to_bits(), full.height_m.to_bits());
                            assert_eq!(wave.depth_m.to_bits(), full.depth_m.to_bits());
                            assert_eq!(wave.rise_mps.to_bits(), full.rise_mps.to_bits());
                            assert_eq!(wave.slope.map(f32::to_bits), full.slope.map(f32::to_bits));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn a_gauge_reuses_only_the_travelling_bands() -> Result<(), &'static str> {
        let rows = [WaterCell {
            depth_m: 1.,
            amplitude: 0.7,
            ..WaterCell::default()
        }; 4];
        let mut edited = rows;
        // Preserve the interpolated phase at the origin while changing its gradient.
        for (c, phase) in edited.iter_mut().zip([-0.5, 0.5, -0.5, 0.5]) {
            c.phase_m = phase;
        }
        let a = WaterField::new(&rows, 2, 1., 0.).ok_or("base")?;
        let b = WaterField::new(&edited, 2, 1., 0.).ok_or("edit")?;
        let c = WaterField::new(&edited, 2, 1., 2.).ok_or("tide")?;
        let mut gauge = WaveGauge::default();
        assert_ne!(a.sample(0., 0., 1.).slope, b.sample(0., 0., 1.).slope);
        for sea in [a, b, c, a, b, a] {
            assert_eq!(
                bits(gauge.sample(sea, 0., 0., 1.)),
                bits(sea.sample(0., 0., 1.))
            );
        }
        Ok(())
    }
}
