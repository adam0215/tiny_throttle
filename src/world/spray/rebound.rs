//! Focus part of the closing cavity into a narrow upward jet. Detect the
//! crossing on the local grid. A glancing impact with no cavity just leaves
//! its ordinary wake. The visible column is a sub-cell approximation.
use super::{GRAVITY, Splash, Vec2, Vec3};
use crate::world::fluid::{DT, DX, Grid, N};
use frottle_flight::WaterField;

#[derive(Clone, Copy, Default, PartialEq)]
pub(in crate::world) struct Rebound {
    bottom: f32,
    head: f32,
    fastest: f32,
    jet: Option<Column>,
}

#[derive(Clone, Copy, PartialEq)]
struct Column {
    origin: Vec3,
    velocity: Vec3,
    radius: f32,
    start: f32,
}

fn height(grid: &Grid, point: Vec2) -> Option<f32> {
    let uv = (point - grid.origin) / DX;
    if uv.min_element() < 1. || uv.max_element() > N as f32 - 2. {
        return None;
    }
    let [x, y] = uv.as_uvec2().to_array();
    let i = y as usize * N + x as usize;
    let [a, b, c, d] =
        [i, i + 1, i + N, i + N + 1].map(|j| grid.cells.get(j).map_or(0., |c| c.head));
    let f = uv.fract();
    Some((a + (b - a) * f.x) * (1. - f.y) + (c + (d - c) * f.x) * f.y)
}

impl Rebound {
    pub(in crate::world) fn observe(
        &mut self,
        hit: Splash,
        now: f32,
        grid: &Grid,
        sea: Option<WaterField<'_>>,
    ) {
        let age = now - hit.start;
        if self.jet.is_some() || !(0. ..0.48).contains(&age) {
            return;
        }
        let p = (hit.origin + hit.motion * (0.32 * age)).truncate();
        let Some(h) = height(grid, p) else {
            return;
        };
        let previous = self.head;
        self.head = h;
        self.bottom = self.bottom.min(h);
        self.fastest = self.fastest.max((h - previous) / DT);
        if previous >= 0. || h < 0. || self.bottom > -0.009 || self.fastest < 0.26 {
            return;
        }
        let start = now - DT * (h / (h - previous));
        let Some(wave) = sea.map(|w| w.sample(p.x, p.y, start)) else {
            return;
        };
        if wave.depth_m < 0.07 {
            return;
        }
        // Convert a fraction of the recovered head to speed in addition
        // to the measured rise. Bound the launch by the entry velocity.
        let focus = 0.79 * (-2. * GRAVITY * self.bottom).sqrt();
        let speed = ((self.fastest + focus) * hit.scale().sqrt())
            .min(0.52 * hit.speed)
            .min(2.6);
        self.jet = Some(Column {
            origin: p.extend(wave.height_m),
            velocity: hit.normal * speed + hit.motion * 0.26,
            radius: hit.drone.radius_m() * 0.32,
            start,
        });
    }

    pub(in crate::world) fn parameters(&self, now: f32) -> [[f32; 4]; 2] {
        if let Some(j) = self.jet {
            let time = now - j.start;
            if time >= 0. && time * GRAVITY < 2. * j.velocity.z {
                return [
                    j.origin.extend(time).into(),
                    j.velocity.extend(j.radius).into(),
                ];
            }
        }
        [[0.; 4]; 2]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::fluid::Medium;
    use frottle_flight::{Drone, WaterCell};
    use glam::Quat;

    #[test]
    fn only_a_closing_cavity_launches_a_column() -> Result<(), &'static str> {
        let hit = Splash {
            origin: Vec3::ZERO,
            normal: Vec3::Z,
            rotation: Quat::IDENTITY,
            motion: Vec3::ZERO,
            speed: 4.65,
            drone: Drone::Freestyle,
            start: 0.,
        };
        let cells = [WaterCell {
            depth_m: 2.,
            ..Default::default()
        }; 4];
        let sea = WaterField::new(&cells, 2, 20., 0.);
        let mut pool = Grid::new();
        pool.move_to(Vec2::ZERO, true);
        let mut recoil = Rebound::default();
        for t in 1..=35 {
            recoil.observe(hit, t as f32 * DT, &pool, sea);
        }
        assert!(recoil.jet.is_none());
        for t in 1..=35 {
            let now = t as f32 * DT;
            hit.enter(now - DT, now, &mut pool);
            pool.step(Medium::Water, Vec2::ZERO);
            recoil.observe(hit, now, &pool, sea);
        }
        let jet = recoil.jet.ok_or("cavity failed to return")?;
        let time = jet.velocity.z / GRAVITY;
        eprintln!(
            "rebound after {:.3} s, {:.1} mm pit, {:.2} m/s launch, {:.1} mm apex",
            jet.start,
            -1000. * recoil.bottom,
            jet.velocity.z,
            500. * jet.velocity.z * time
        );
        assert!(jet.start > 0.14 && jet.start < 0.35);
        assert!(jet.velocity.z > 0.6 && jet.velocity.z < hit.speed);
        assert_eq!(recoil.parameters(jet.start - DT), [[0.; 4]; 2]);
        assert!(recoil.parameters(jet.start + time)[1][3] > 0.);
        assert_eq!(recoil.parameters(jet.start + 2. * time + DT), [[0.; 4]; 2]);
        Ok(())
    }
}
