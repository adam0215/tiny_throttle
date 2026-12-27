//! A single impact can emit a crown and a dispersing ripple. Reconstruct both
//! from a fixed-step contact so pause, slow captures and replay agree.
mod rebound;
pub(super) use rebound::Rebound;

use frottle_flight::{Course, Drone, GRAVITY, Input, Quad, Tune, WaterField};
use glam::{Quat, Vec2, Vec3};

const DROPS: u32 = 352;
const BEADS: usize = DROPS as usize;
pub(super) const SECTORS: u32 = 192;
pub(super) const ROWS: u32 = 3;
const SHEET: u32 = SECTORS * ROWS;
pub(super) const INSTANCES: u32 = SHEET + DROPS;
pub(super) const COLUMN: u32 = 16 * 9 + 56;

// Pack azimuth, inclination, ejection speed and delay once. The shader
// follows each trajectory, the height solver catches it on the way down.
// The same four bytes drive both, without a GPU readback or a particle list.
pub(super) static LAUNCH: [[u8; 4]; BEADS] = {
    let mut launch = [[0; 4]; BEADS];
    let mut state = 0x5eed_31f4_u32;
    let mut slots = launch.as_mut_slice();
    while let [first, rest @ ..] = slots {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        *first = state.to_le_bytes();
        slots = rest;
    }
    launch
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splash {
    origin: Vec3,
    normal: Vec3,
    motion: Vec3,
    speed: f32,
    start: f32,
    drone: Drone,
    rotation: Quat,
}

impl Splash {
    /// Studio and the offscreen gallery reproduce a drop over a surveyed
    /// patch of water. The same swept contact decides when the spray starts.
    pub fn rehearsal(shot: super::Shot, course: Course<'_>) -> Option<Self> {
        let ("splash", _, [x, y, z], _) = shot else {
            return None;
        };
        let mut quad = Quad::new([x, y, z + 1.159], 0.);
        let tune = Tune::default();
        for _ in 0..340 {
            quad.step_in(Input::default(), &tune, course);
            if quad.crashed() {
                return Self::from_contact(&quad, course.water?);
            }
        }
        None
    }

    pub fn preview_time(self) -> f32 {
        self.start + 0.118
    }

    // Residual gas clinging to the frame is released as it floods.
    // Approximate a 0.74 s half-life, measured from the first wet tick.
    pub(super) fn air_remaining(self, time: f32) -> f32 {
        (-(time - self.start).max(0.) / 0.74).exp2()
    }

    pub fn strike(self, previous: f32, now: f32) -> Option<(Vec3, f32)> {
        (previous < self.start && self.start <= now).then_some((self.origin, self.speed))
    }

    pub fn from_contact(quad: &Quad, water: WaterField<'_>) -> Option<Self> {
        let speed = quad.water_impact_mps();
        // Sliding past a piling or barely touching a crest cannot eject a
        // visible sheet. Tangential speed only biases an existing splash.
        if speed < 0.65 {
            return None;
        }
        let start = quad.elapsed_s();
        let [x, y, _] = quad.position_m();
        let sample = water.sample(x, y, start);
        let normal = (-Vec2::from_array(sample.slope)).extend(1.).normalize();
        let flow = Vec3::from_array(sample.velocity_mps);
        let relative = Vec3::from_array(quad.velocity_mps()) - flow;
        let tangent = relative - normal * relative.dot(normal);
        Some(Self {
            origin: Vec3::new(x, y, sample.height_m),
            normal,
            motion: flow + (tangent * 0.17).clamp_length_max(1.7),
            speed,
            start,
            drone: quad.drone(),
            rotation: Quat::from_array(quad.orientation_xyzw()),
        })
    }

    pub(super) fn scale(self) -> f32 {
        self.drone.radius_m() / Drone::Freestyle.radius_m()
    }

    fn axis(self) -> Vec3 {
        let front = self.rotation * Vec3::X;
        let tangent = front - self.normal * front.dot(self.normal);
        if tangent.length_squared() > 0.0001 {
            tangent.normalize()
        } else {
            Vec3::Y.cross(self.normal).normalize()
        }
    }

    fn lift(self) -> f32 {
        (self.speed * 0.39 * self.scale().sqrt()).min(3.9)
    }

    /// The frame and four motor bells arrive at different times in a
    /// bank. Integrate a decaying load over the actual contact fraction of
    /// each step. The five impulses sum to the incoming normal momentum.
    pub(super) fn enter(self, previous: f32, now: f32, grid: &mut super::fluid::Grid) {
        let age = now - self.start;
        if age <= 0. || previous - self.start > 0.18 {
            return;
        }
        let momentum = self.drone.mass_kg() * self.speed * self.normal.z;
        let radius = self.drone.radius_m();
        let duration = (1.48 * radius / self.speed).clamp(0.022, 0.081);
        let hubs = self
            .drone
            .motor_centres_m()
            .map(|p| self.rotation * Vec3::from_array(p));
        let base = hubs.iter().map(|p| p.dot(self.normal)).fold(0., f32::min);
        let mut stamp = |arm: Vec3, span: f32, fraction: f32| {
            let delay = ((arm.dot(self.normal) - base) / self.speed).clamp(0., 0.074);
            let remaining = |t: f32| (1. - ((t - delay) / duration).clamp(0., 1.)).powi(3);
            let load = remaining(previous - self.start) - remaining(age);
            if load > 0. {
                let at = self.origin + arm + self.motion * (age - 0.5 * (now - previous)).max(0.);
                let air = load * fraction * (self.speed * 0.34).min(1.7) * self.scale();
                grid.impulse(
                    at.truncate(),
                    span.max(0.085),
                    momentum * fraction * load,
                    air,
                );
            }
        };
        stamp(Vec3::ZERO, radius * 1.58, 0.68);
        for hub in hubs {
            stamp(hub, radius * 0.97, 0.08);
        }
    }

    /// Re-enter the tangent patch at the impact elevation. Ignore a bead
    /// that never cleared it, and integrate each crossing exactly once.
    pub(super) fn reentry(self, previous: f32, now: f32, mut land: impl FnMut(Vec2, f32)) {
        let age = now - self.start;
        if !(0.0..1.35).contains(&age) {
            return;
        }
        let x = self.axis();
        let y = self.normal.cross(x);
        let lift = self.lift();
        for &seed in &LAUNCH {
            let [a, b, c, delay] = seed.map(|i| f32::from(i) / 255.);
            let (sin, cos) = (std::f32::consts::TAU * a).sin_cos();
            let dir = x * cos + y * sin;
            let up = 0.4 + 0.6 * b;
            let speed = lift * (0.61 + 0.69 * c);
            let v = self.motion + speed * (self.normal * up + dir * (1. - up * up).sqrt());
            let start = dir * (0.086 * self.scale());
            let discriminant = v.z * v.z + 2. * GRAVITY * start.z;
            if discriminant <= 0. {
                continue;
            }
            let fall = discriminant.sqrt();
            let t = (v.z + fall) / GRAVITY;
            let arrival = self.start + 0.058 * delay + t;
            if t > 0. && previous < arrival && arrival <= now {
                land((self.origin + start + v * t).truncate(), fall);
            }
        }
    }

    pub(super) fn parameters(self, time: f32) -> [[f32; 4]; 4] {
        let age = time - self.start;
        if !(0.0..1.35).contains(&age) {
            return [[0.; 4]; 4];
        }
        [
            self.origin.extend(age).to_array(),
            self.normal.extend(self.lift()).to_array(),
            self.motion.extend(GRAVITY).to_array(),
            self.axis().extend(self.scale()).to_array(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Place;

    #[test]
    fn every_airframe_delivers_its_momentum_across_partial_steps() -> Result<(), &'static str> {
        use crate::world::fluid::{DT, Grid, Medium, N};
        for &drone in Drone::ALL {
            for bank in [0., 0.63, 1.4] {
                for phase in [0., 0.21, 0.998] {
                    let event = Splash {
                        origin: Vec3::new(0.026, -0.011, 0.),
                        normal: Vec3::Z,
                        motion: Vec3::X * 0.12,
                        speed: 4.65,
                        start: phase * DT,
                        drone,
                        rotation: Quat::from_rotation_x(bank),
                    };
                    let mut grid = Grid::new();
                    grid.move_to(Vec2::ZERO, true);
                    let mut delivered = 0.;
                    let mut previous = 0.;
                    let mut speed = 0_f32;
                    let mut pit = 0_f32;
                    let mut peak = 0_f32;
                    let mut tick = 0;
                    for i in 1..=34 {
                        event.enter((i - 1) as f32 * DT, i as f32 * DT, &mut grid);
                        delivered += grid.applied_impulse();
                        grid.step(Medium::Water, Vec2::ZERO);
                        let h = grid.cells.get(N / 2 * (N + 1)).ok_or("centre")?.head;
                        pit = h.min(pit);
                        peak = h.max(peak);
                        if (h - previous) / DT > speed {
                            tick = i;
                            speed = (h - previous) / DT;
                        }
                        previous = h;
                    }
                    if phase == 0. && bank == 0. {
                        eprintln!(
                            "{drone:?} impulse {delivered:.4} Ns, central height {pit:.4}..{peak:.4} m, peak rise {speed:.3} m/s at tick {tick}"
                        );
                    }
                    let expected = drone.mass_kg() * 4.65;
                    assert!(
                        (delivered - expected).abs() < 0.00005,
                        "{drone:?} {delivered} {expected}"
                    );
                    assert!(pit < 0. && peak > 0.);
                }
            }
        }
        Ok(())
    }

    #[test]
    fn falling_drops_return_once_and_follow_the_carrier() {
        let event = Splash {
            origin: Vec3::ZERO,
            normal: Vec3::Z,
            motion: Vec3::X * 0.8,
            speed: 5.,
            start: 0.,
            rotation: Quat::IDENTITY,
            drone: Drone::Freestyle,
        };
        let mut count = 0;
        let mut centroid = Vec2::ZERO;
        for i in 1..=80 {
            event.reentry((i - 1) as f32 / 60., i as f32 / 60., |p, speed| {
                assert!((0.4..2.6).contains(&speed));
                centroid += p;
                count += 1;
            });
        }
        assert_eq!(count, BEADS);
        centroid /= count as f32;
        // Mean vertical launch speed 0.39 * 5 * 0.955 * 0.7. The
        // horizontal carrier acts for the entire ballistic round trip.
        let drift = 0.8 * 2. * 0.39 * 5. * 0.955 * 0.7 / GRAVITY;
        assert!(centroid.distance(Vec2::X * drift) < 0.04, "{centroid:?}");
    }

    #[test]
    fn only_a_real_contact_emits_and_the_disturbance_expires() -> Result<(), &'static str> {
        for place in Place::ALL {
            let site = crate::world::TestSite::for_place(place);
            let mut events = place
                .shots()
                .iter()
                .filter_map(|&shot| Splash::rehearsal(shot, site.course()));
            if place.water().is_none() {
                assert!(events.next().is_none());
                continue;
            }
            let hit = events.next().ok_or("drop missed the water")?;
            assert!(events.next().is_none());
            assert!((0.3..0.66).contains(&hit.start));
            assert!(hit.normal.is_normalized());
            assert!(hit.strike(0., hit.start).is_some());
            assert!(hit.strike(hit.start, hit.preview_time()).is_none());
            assert_eq!(hit.parameters(hit.start - 0.001), [[0.; 4]; 4]);
            let [origin, ejection, ..] = hit.parameters(hit.preview_time());
            assert!((origin[3] - 0.118).abs() < 1e-5);
            assert!((0.5..2.2).contains(&ejection[3]));
            assert_eq!(hit.parameters(hit.start + 1.4), [[0.; 4]; 4]);
        }
        Ok(())
    }
}
