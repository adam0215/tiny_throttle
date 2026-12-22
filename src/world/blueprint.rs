//! Metres, Z up. Every solid comes from the same extents as its collision proxy.
//! Trim is surface decoration only. Keep the centre line clear for the first takeoff.
#[cfg(all(test, feature = "native"))]
mod inspection;
use super::mesh::Batch;
use frottle_flight::Obstacle;
use glam::{Quat, Vec3};

type Paint = [f32; 4];

const ENAMEL: Paint = [0.26, 0.53, 0.84, 0.];
const STEEL: Paint = [0.18, 0.32, 0.54, 3.];
const PORCELAIN: Paint = [0.82, 0.91, 0.98, 4.];
const SIGNAL: Paint = [1., 0.45, 0.13, 1.];
const LIGHT: Paint = [0.67, 1., 1., 2.];

#[derive(Default)]
pub(super) struct Scene {
    pub obstacles: Vec<Obstacle>,
    pub batch: Batch,
}

impl Scene {
    pub(super) fn new() -> Self {
        let mut scene = Self::default();
        for (x, y, w, h) in [
            (12., 0., 8., 5.5),
            (28., 0., 5., 4.),
            (44., 0., 3.5, 3.),
            (60., 0., 3.5, 3.),
            (-18., 0., 7., 6.),
            (-32., -4., 5., 5.),
            (-46., -10., 5., 5.),
        ] {
            scene.gate(x, y, w, h);
        }
        // Split tower and offset slabs for power loops, alley dives and roof gaps.
        for (x, y, h, n) in [
            (35., -22., 36., 1.),
            (45., -22., 27., 2.),
            (62., 18., 21., 3.),
            (-41., 26., 29., 4.),
        ] {
            scene.tower(x, y, h, n);
        }
        // Exposed structural frames form two intersecting multilevel flight lines.
        for (x, y, levels) in [(12., 23., 3u16), (-12., -27., 2), (38., -46., 4)] {
            scene.deck(x, y, levels);
        }
        // Uneven low features for orbit practice and clear speed cues near the pad.
        for (x, y, d) in [
            (5., -7., 2.8),
            (9., -10., 4.),
            (3., 9., 1.5),
            (25., 10., 3.),
            (31., 15., 6.),
            (51., 12., 4.),
            (-7., -9., 2.),
            (-13., 14., 5.),
            (-19., 23., 3.5),
            (-15., 34., 2.5),
            (-26., -26., 4.),
            (2., -50., 6.),
            (59., -14., 2.),
            (73., 3., 5.),
            (44., 36., 3.),
            (50., 42., 7.),
        ] {
            scene.solid([x, y, d * 0.5], [d, d, d], ENAMEL);
            scene.trim([x, y, d * 0.8], [d + 0.012, d + 0.012, 0.07], LIGHT);
        }
        for y in [-12., -15.] {
            for x in [15., 23.] {
                scene.solid([x, y, 0.7], [0.2, 0.2, 1.4], STEEL);
            }
            scene.solid([19., y, 1.5], [10., 0.22, 0.2], SIGNAL);
        }
        scene.runway_lights();
        scene
    }

    pub(super) fn place(&mut self, placements: &[[f32; 6]]) {
        for &[x, y, z, w, d, h] in placements {
            let at = [x, y, z];
            let size = [w, d, h];
            if at.into_iter().all(f32::is_finite)
                && size.into_iter().all(|v| v.is_finite() && v > 0.)
            {
                self.solid(at, size, PORCELAIN);
            }
        }
    }

    pub(super) fn collision_batch(&self) -> Batch {
        let mut batch = Batch::default();
        for b in &self.obstacles {
            let min = Vec3::from_array(b.min);
            let max = Vec3::from_array(b.max);
            batch.block((min + max) * 0.5, max - min, SIGNAL);
        }
        batch
    }

    fn solid(&mut self, at: [f32; 3], size: [f32; 3], color: Paint) {
        self.collider(at.into(), size.into());
        self.trim(at, size, color);
    }

    fn collider(&mut self, center: Vec3, size: Vec3) {
        let half = size * 0.5;
        self.obstacles.push(Obstacle {
            min: (center - half).to_array(),
            max: (center + half).to_array(),
        });
    }

    fn runway_lights(&mut self) {
        for x in [3., 6., 9., 12., 16., 20., 24., 28.] {
            for y in [-1.4, 1.4] {
                // Both the surround and the lens sit within 4 mm of the ground.
                for (diameter, height, paint) in [(0.23, 0.002, STEEL), (0.15, 0.004, LIGHT)] {
                    self.batch.cylinder(
                        Vec3::new(x, y, height * 0.5),
                        Vec3::new(diameter, diameter, height),
                        Quat::IDENTITY,
                        paint,
                    );
                }
            }
        }
    }

    fn trim(&mut self, at: [f32; 3], size: [f32; 3], color: Paint) {
        self.batch.block(at.into(), size.into(), color);
    }

    fn gate(&mut self, x: f32, y: f32, width: f32, height: f32) {
        for side in [-1., 1.] {
            let post = y + side * (width * 0.5 + 0.23);
            self.solid([x, post, height * 0.5], [0.7, 0.46, height], PORCELAIN);
            self.trim(
                [x, post, height * 0.88],
                [0.73, 0.48, height * 0.24],
                SIGNAL,
            );
            self.trim([x, post, 0.35], [0.72, 0.47, 0.7], STEEL);
            for z in [0.84, 1.06, 1.28] {
                self.trim([x, post, z], [0.72, 0.47, 0.11], SIGNAL);
            }
            self.trim(
                [x, post - side * 0.23, height * 0.58],
                [0.32, 0.03, height * 0.79],
                LIGHT,
            );
        }
        self.solid([x, y, height + 0.22], [0.72, width + 0.92, 0.44], SIGNAL);
        self.trim([x, y, height + 0.18], [0.73, width * 0.4, 0.055], LIGHT);
    }

    fn tower(&mut self, x: f32, y: f32, h: f32, n: f32) {
        let mut panel = ENAMEL;
        panel[3] = 10. + n;
        self.solid([x, y, h * 0.5], [7., 9., h], panel);
        for side in [-1., 1.] {
            for t in [-1., 1.] {
                self.trim(
                    [x + t * 3.47, y + side * 4.48, h * 0.5],
                    [0.15, 0.15, h],
                    PORCELAIN,
                );
            }
        }
        for (z, w, paint) in [
            (h - 0.7, 1.3, SIGNAL),
            (h - 1.6, 0.15, LIGHT),
            (2., 0.4, STEEL),
        ] {
            self.trim([x, y, z], [7.12, 9.1, w], paint);
        }
        for z in [3., 6., 9., 12., 15.] {
            self.trim([x, y, z], [7.1, 9.1, 0.14], STEEL);
        }
    }

    fn deck(&mut self, x: f32, y: f32, levels: u16) {
        let h = f32::from(levels) * 4.5;
        for dx in [-9., 0., 9.] {
            for dy in [-5., 5.] {
                self.solid([x + dx, y + dy, h * 0.5], [0.6, 0.6, h], PORCELAIN);
                self.trim([x + dx, y + dy, 1.1], [0.62, 0.62, 0.6], SIGNAL);
            }
        }
        for level in 1..=levels {
            let z = f32::from(level) * 4.5;
            self.solid([x, y, z - 0.23], [20., 12., 0.46], STEEL);
            self.trim(
                [x, y, z - 0.17],
                [20.03, 12.03, 0.2],
                if level == levels { SIGNAL } else { ENAMEL },
            );
            self.trim([x, y, z - 0.33], [20.03, 12.03, 0.046], LIGHT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recessed_lights_create_no_collision_surfaces() {
        let mut scene = Scene::default();
        scene.runway_lights();
        assert!(scene.obstacles.is_empty());
    }

    #[test]
    fn level_starts_with_an_unobstructed_three_metre_lane() {
        let scene = Scene::new();
        assert!(scene.obstacles.len() > 60);
        for obstacle in scene.obstacles {
            let min = Vec3::from_array(obstacle.min);
            let max = Vec3::from_array(obstacle.max);
            assert!(min.cmplt(max).all() && min.z >= -0.0001);
            assert!(max.x < 0. || min.x > 64. || min.y >= 1.5 || max.y <= -1.5 || min.z >= 3.);
        }
    }
}
