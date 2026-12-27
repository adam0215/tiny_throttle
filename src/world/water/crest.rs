//! Sources of very short lived spray. A stationary wall can be sampled at
//! launch time directly. Breaking crests in the moving grid retain only their
//! strongest jets for the duration of a ballistic flight.
use super::{Shore, Water, harbour};
use crate::world::fluid::{DT, DX, Grid, Medium};
use frottle_flight::{GRAVITY, WaterField};
use glam::{Vec2, Vec3};

const STEPS: usize = 16;
const JETS: usize = 4;
const REACH: f32 = 7.5;

pub(in crate::world) struct Droplet {
    pub point: Vec3,
    pub velocity: Vec3,
    pub radius: f32,
    pub age: f32,
    pub life: f32,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Jet {
    pub(super) at: Vec3,
    pub(super) velocity: Vec3,
    pub(super) time: f32,
    pub(super) seed: u32,
}

pub(super) fn noise(seed: u32) -> f32 {
    let v = (seed ^ (seed >> 16)).wrapping_mul(0x9e37_79b9);
    f32::from_bits(0x3f80_0000 | (v >> 9)) - 1.
}

impl Jet {
    pub(super) fn draw(&self, now: f32, emit: &mut impl FnMut(Droplet)) {
        let age = now - self.time;
        if !(0. ..STEPS as f32 * DT).contains(&age) || self.velocity.z <= 0. {
            return;
        }
        let mut seed = self.seed;
        let mut random = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            noise(seed)
        };
        // One fat leading bead, then a short filament that separates.
        for n in 0..4 {
            let t = age - 0.003 * n as f32;
            let turn = Vec2::from_angle(std::f32::consts::TAU * random());
            let lateral = self.velocity.truncate() + turn * (0.03 + 0.18 * random());
            let up = self.velocity.z * (1. - 0.11 * n as f32);
            let life = 2. * up / GRAVITY;
            let radius = (0.0016 + random() * 0.0026) * (1. - 0.13 * n as f32);
            if t > 0. && t < life {
                let v = lateral.extend(up);
                let gravity = Vec3::Z * (GRAVITY * t);
                emit(Droplet {
                    point: self.at + t * (v - 0.5 * gravity),
                    velocity: v - gravity,
                    radius,
                    age: t,
                    life,
                });
            }
        }
    }
}

impl Shore {
    fn spray(&self, water: WaterField<'_>, eye: Vec3, now: f32, emit: &mut impl FnMut(Droplet)) {
        use harbour::{HEIGHT, ORIGIN, PITCH, WIDTH};
        let boundary = &self.harbour.boundary;
        if boundary.is_empty() || eye.z.abs() >= REACH {
            return;
        }
        let centre = (eye.truncate() - ORIGIN) / PITCH;
        let lo = (centre - REACH / PITCH).max(Vec2::ONE).as_uvec2();
        let hi = (centre + REACH / PITCH)
            .min(Vec2::new(WIDTH as f32 - 2., HEIGHT as f32 - 2.))
            .as_uvec2();
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let i = y as usize * WIDTH + x as usize;
                let Some(&[nx, ny, d, exposure]) = boundary.get(i) else {
                    continue;
                };
                // Sample just the wet row touching a solid, including
                // diagonal contacts at a jagged rock or a thin post.
                if d == 0 || d > 16 || exposure < 12 {
                    continue;
                }
                let seed = u32::try_from(i)
                    .unwrap_or_default()
                    .wrapping_mul(0x85eb_ca6b);
                let period = 0.51 + 0.4 * noise(seed.rotate_left(11));
                let age = (now + period * noise(seed)).rem_euclid(period);
                if age >= STEPS as f32 * DT {
                    continue;
                }
                let normal =
                    ((Vec2::new(f32::from(nx), f32::from(ny)) - 127.5) / 127.5).normalize_or_zero();
                let p = ORIGIN + Vec2::new(x as f32, y as f32) * PITCH
                    - normal * (f32::from(d) * (4. / 255.) - 0.087)
                    + normal.perp() * (noise(seed.rotate_left(7)) - 0.5) * 0.122;
                if p.distance_squared(eye.truncate()) > REACH * REACH {
                    continue;
                }
                let time = now - age;
                let wave = water.sample(p.x, p.y, time);
                if wave.depth_m <= 0. || wave.rise_mps <= 0.016 {
                    continue;
                }
                let [u, v, _] = wave.velocity_mps;
                let flow = Vec2::new(u, v);
                let approach = (-flow.dot(normal)).max(0.);
                // Deflect only a rising, incident front. A high but
                // retreating crest and steady drift cannot make spray.
                let strength = wave.rise_mps + 0.42 * approach + 0.054 * wave.breaking;
                if strength < 0.058 + 0.054 * noise(seed.rotate_right(8)) {
                    continue;
                }
                let speed = (strength * 6.2).min(1.19);
                let velocity = flow + normal * (1.6 * approach + 0.18 * speed);
                Jet {
                    at: p.extend(wave.height_m),
                    velocity: velocity.extend(speed),
                    time,
                    seed,
                }
                .draw(now, emit);
            }
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Crests {
    launches: [[Jet; JETS]; STEPS],
}

impl Crests {
    pub(super) fn step(
        &mut self,
        grid: &mut Grid,
        water: Option<WaterField<'_>>,
        tick: u32,
        current: Vec2,
    ) {
        let Some(row) = self.launches.get_mut(tick as usize % STEPS) else {
            unreachable!()
        };
        *row = [Jet::default(); JETS];
        let time = tick as f32 * DT;
        let origin = grid.origin;
        grid.step_with_spill(Medium::Water, current, |i, head, velocity, spill| {
            use crate::world::fluid::N;
            // Leave small overturns in the tracer. Only a crest with
            // appreciable freeboard above the trough can shed a jet.
            if spill < 0.055 || head < 0.16 * DX {
                return;
            }
            let seed = u32::try_from(i)
                .unwrap_or_default()
                .wrapping_mul(0x85eb_ca6b)
                ^ tick.wrapping_mul(0x9e37_79b9);
            let Some(jet) = row.get_mut(seed as usize % JETS) else {
                return;
            };
            let speed = (0.28 + 1.54 * spill.sqrt()) * (0.72 + 0.28 * noise(seed));
            if speed <= jet.velocity.z {
                return;
            }
            let p = origin + DX * Vec2::new((i % N) as f32, (i / N) as f32);
            *jet = Jet {
                at: p.extend(head),
                velocity: (velocity + current).extend(speed),
                time,
                seed,
            };
        });
        if let Some(water) = water {
            for jet in row.iter_mut().filter(|j| j.velocity.z > 0.) {
                jet.at.z += water.sample(jet.at.x, jet.at.y, time).height_m;
                // The longest flight must finish before this slot is reused.
                jet.velocity.z = jet.velocity.z.min(1.19);
            }
        }
    }

    fn draw(&self, now: f32, emit: &mut impl FnMut(Droplet)) {
        for jet in self.launches.iter().flatten() {
            jet.draw(now, emit);
        }
    }
}

impl Water {
    pub(in crate::world) fn whitecaps(
        &self,
        shore: &Shore,
        field: WaterField<'_>,
        view: &super::View,
        mut emit: impl FnMut(Droplet),
    ) {
        self.wake.borrow().surface.crests.draw(view.time, &mut emit);
        if let Some(coast) = &self.runup {
            coast.spray(field, view, &mut emit);
        }
        shore.spray(field, view.eye, view.time, &mut emit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Place, TestSite, water::tank};
    use frottle_flight::WaterCell;

    #[test]
    fn only_a_rising_sea_sheds_drops_against_the_real_waterlines() -> Result<(), &'static str> {
        let scene = TestSite::for_place(Place::Skaret);
        let sea = scene.course().water.ok_or("sea")?;
        let cells = [WaterCell {
            depth_m: 2.,
            current_mps: [0.65, 0.21],
            ..Default::default()
        }; 4];
        let flat = WaterField::new(&cells, 2, 200., 0.).ok_or("flat")?;
        let shore = &scene.site.shore;
        for eye in [
            Vec3::new(-52., -25., 0.6),
            Vec3::new(-61., -22., 1.),
            Vec3::new(-34., -14., 1.),
        ] {
            let mut count = 0;
            let mut peak = 0;
            let mut quiet = 0;
            let allocs = allocation_counter::measure(|| {
                for step in 1..=240 {
                    let t = step as f32 * DT;
                    let mut visible = 0;
                    shore.spray(flat, eye, t, &mut |_| quiet += 1);
                    shore.spray(sea, eye, t, &mut |drop| {
                        assert!(drop.point.is_finite() && drop.point.z.abs() < 0.2);
                        assert!(drop.life > drop.age && drop.age >= 0.);
                        visible += 1;
                    });
                    count += visible;
                    peak = peak.max(visible);
                }
            });
            eprintln!(
                "{eye} shore drops in range, average {:.1} peak {peak}, steady current {quiet}",
                count as f32 / 240.
            );
            assert_eq!(allocs.count_total, 0);
            assert!(count > 0 && peak <= 224);
            assert_eq!(quiet, 0);
        }
        Ok(())
    }

    #[test]
    fn colliding_waves_throw_flecks_only_during_breaking() {
        let cells = [WaterCell {
            depth_m: 2.,
            ..Default::default()
        }; 4];
        let sea = WaterField::new(&cells, 2, 200., 0.);
        let peaks = [20, 141, 262].map(|start| {
            let mut pool = Grid::new();
            let mut crests = Crests::default();
            let mut peak = 0;
            let mut speed = 0_f32;
            let mut total = 0;
            for t in 0..155 {
                if t < 56 {
                    tank::drive(&mut pool, start + t);
                }
                crests.step(&mut pool, sea, t, Vec2::ZERO);
                let mut count = 0;
                for jet in crests.launches.iter().flatten() {
                    if (jet.at.x - 3.).abs() < 0.35 {
                        speed = speed.max(jet.velocity.z);
                    }
                }
                crests.draw(t as f32 * DT, &mut |drop| {
                    if (drop.point.x - 3.).abs() < 0.35 {
                        count += 1;
                    }
                });
                peak = count.max(peak);
                total += count;
            }
            eprintln!("piston {start}, {total} drop samples, top speed {speed:.2} m/s");
            let mut count = 0;
            crests.draw(10., &mut |_| count += 1);
            assert_eq!(count, 0);
            peak
        });
        let [a, b, pair] = peaks;
        eprintln!("drops crossing the middle of the tank {peaks:?}");
        assert!(pair > a.max(b));
    }
}
