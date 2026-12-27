//! Fit the short-wave response along the actual wet perimeter. The hull
//! displaces water back into the same strip, including during pitch and
//! roll. Only the six rigid state variables per hull travel through rewind.
use crate::world::{
    fluid::{DT, DX, EXCURSION, Grid, N},
    mesh::mooring::{CAPACITY, Outline},
};
use frottle_flight::Mooring;
use glam::{DMat3, DVec3, Mat3, Vec2, Vec3};

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Motion {
    // Surface slopes in x and y followed by heave, all about the mooring.
    position: Vec3,
    velocity: Vec3,
}

pub(super) type Motions = [Motion; CAPACITY];

impl Motion {
    pub(super) fn driven(self, hull: Mooring, at: f32, weight: f32) -> Mooring {
        hull.responding(
            at,
            (self.position * weight).into(),
            (self.velocity * weight).into(),
        )
    }
}

struct Tap {
    arm: Vec3,
    weight: f32,
}

struct Rim {
    pivot: Vec2,
    span: f32,
    frequency: Vec3,
    inverse: Mat3,
    taps: Vec<Tap>,
    wet: Vec<(usize, usize)>,
}

pub(super) struct Rims(Vec<Option<Rim>>);

impl Rims {
    pub(super) fn new(outlines: &[Outline]) -> Self {
        Self(outlines.iter().map(Rim::new).collect())
    }

    pub(super) fn locate(&mut self, grid: &Grid) {
        for rim in self.0.iter_mut().flatten() {
            rim.locate(grid);
        }
    }

    pub(super) fn step(&self, grid: &mut Grid, motions: &mut Motions) {
        for (rim, motion) in self.0.iter().zip(motions) {
            if let Some(rim) = rim {
                rim.respond(grid, motion);
            }
        }
    }
}

impl Rim {
    fn new(hull: &Outline) -> Option<Self> {
        if !hull.valid() {
            return None;
        }
        let (low, high) = hull.bounds();
        let base = (low / DX).floor() - 4.;
        let [w, h] = (high / DX - base + 5.).ceil().as_uvec2().to_array();
        // Keep edited assets far outside the scale of these boats static
        // in the short-wave solve. They still block the fluid normally.
        if w > 512 || h > 512 {
            return None;
        }
        let size = [w as usize, h as usize];
        let origin = base * DX;
        let arm = |i: usize| {
            let at = Vec2::new((i % w as usize) as f32, (i / w as usize) as f32);
            (origin + at * DX - hull.pivot).extend(1.)
        };
        let mut dry = vec![false; w as usize * h as usize];
        // Accumulate in double precision only at load. A cutter has
        // thousands of taps whose opposite moments nearly cancel.
        let mut moment = DVec3::ZERO;
        hull.stamp(origin, DX, size, 0., |i| {
            if let Some(cell) = dry.get_mut(i) {
                *cell = true;
                moment += arm(i).as_dvec3();
            }
        });
        let mut gram = DMat3::ZERO;
        let mut taps = Vec::new();
        let width = if hull.buoy { 1.65 } else { 3.0 };
        hull.stamp(origin, DX, size, width * DX, |i| {
            if dry.get(i) == Some(&false) {
                let v = arm(i).as_dvec3();
                gram += DMat3::from_cols(v * v.x, v * v.y, v);
                taps.push(Tap {
                    arm: v.as_vec3(),
                    weight: 0.,
                });
            }
        });
        if moment.z < 1. || gram.determinant().abs() < 1e-7 {
            return None;
        }
        let inverse = gram.inverse();
        // The discrete area and its first moments need to agree with the
        // hull, even on an asymmetric bow. For any rigid increment d,
        // sum_rim w * dot(arm,d) = sum_footprint dot(arm,d).
        let coefficient = (inverse * moment).as_vec3();
        for tap in &mut taps {
            tap.weight = tap.arm.dot(coefficient);
        }
        let span = (high - low).length();
        let frequency = if hull.buoy {
            Vec3::new(8.7, 8.7, 5.3)
        } else if span < 6. {
            Vec3::new(5.8, 5.8, 5.1)
        } else {
            Vec3::new(2.5, 2.5, 2.9)
        };
        Some(Self {
            pivot: hull.pivot,
            span,
            frequency,
            inverse: inverse.as_mat3(),
            wet: Vec::with_capacity(taps.len()),
            taps,
        })
    }

    fn locate(&mut self, grid: &Grid) {
        self.wet.clear();
        let centre = grid.origin + DX * (N / 2) as f32;
        if (self.pivot - centre).abs().max_element() > self.span + DX * (N / 2 + 4) as f32 {
            return;
        }
        for (sample, t) in self.taps.iter().enumerate() {
            let xy = ((self.pivot + t.arm.truncate() - grid.origin) / DX).round();
            if xy.min_element() < 1. || xy.max_element() > (N - 2) as f32 {
                continue;
            }
            let at = xy.as_uvec2();
            let index = at.y as usize * N + at.x as usize;
            if grid.open.get(index) == Some(&true) {
                self.wet.push((index, sample));
            }
        }
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "The open wet rim is validated after every shift"
    )]
    fn respond(&self, grid: &mut Grid, motion: &mut Motion) {
        if self.wet.is_empty() && *motion == Motion::default() {
            return;
        }
        let mut moment = Vec3::ZERO;
        for &(i, k) in &self.wet {
            moment += self.taps[k].arm * grid.cells[i].head;
        }
        // Outside the moving patch the perturbation is zero. Keep the
        // full hull's inertia even if the wave only touches its stern.
        let target = (self.inverse * moment) * Vec3::new(0.74, 0.74, 1.);
        let omega = self.frequency;
        motion.velocity +=
            ((target - motion.position) * omega - 1.28 * motion.velocity) * omega * DT;
        let tilt = (0.062 / self.span.max(1.)).min(0.052);
        let limits = Vec3::new(tilt, tilt, Mooring::MAX_HEAVE_M);
        let next = (motion.position + DT * motion.velocity).clamp(-limits, limits);
        let step = next - motion.position;
        // Limit the whole step if a single wet cell would overfill.
        // Clamping each cell independently would lose displaced volume.
        let mut fraction = 1_f32;
        for &(i, k) in &self.wet {
            let t = &self.taps[k];
            let displaced = t.weight * step.dot(t.arm);
            let room = EXCURSION + displaced.signum() * grid.cells[i].head;
            if displaced.abs() > room.max(0.) {
                fraction = fraction.min(room.max(0.) / displaced.abs());
            }
        }
        motion.velocity = step * (fraction / DT);
        motion.position += step * fraction;
        for &(i, k) in &self.wet {
            let t = &self.taps[k];
            grid.cells[i].head -= t.weight * fraction * step.dot(t.arm);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Place, TestSite, fluid::Medium, water::tank};

    #[test]
    fn wet_rim_returns_the_water_displaced_by_each_inclined_hull() -> Result<(), &'static str> {
        let site = TestSite::for_place(Place::Skaret);
        let mut count = 0;
        let mut error = 0_f64;
        for hull in site.site.fleet.outlines.iter() {
            let rim = Rim::new(hull).ok_or("no rim")?;
            let shift = Vec3::new(0.0015, -0.0007, 0.008);
            let origin = ((hull.pivot / DX).round() - 256.) * DX;
            let mut reference = 0_f64;
            hull.stamp(origin, DX, [512; 2], 0., |i| {
                let p = origin + Vec2::new((i % 512) as f32, (i / 512) as f32) * DX;
                reference += f64::from((p - hull.pivot).extend(1.).dot(shift) * DX * DX);
            });
            assert!(
                rim.taps
                    .iter()
                    .all(|t| t.weight.is_finite() && t.weight >= 0.)
            );
            let amount = rim
                .taps
                .iter()
                .map(|t| f64::from(t.weight * t.arm.dot(shift) * DX * DX))
                .sum::<f64>();
            error = error.max((amount - reference).abs());
            count += 1;
        }
        eprintln!(
            "{count} hulls and buoys, max displaced volume error {} ml",
            error * 1e6
        );
        assert_eq!(count, 24);
        assert!(error < 1e-6);
        Ok(())
    }

    #[test]
    fn the_rising_marker_returns_exactly_its_change_in_displacement() -> Result<(), &'static str> {
        let site = TestSite::for_place(Place::Skaret);
        let outline = site
            .site
            .fleet
            .outlines
            .iter()
            .find(|h| h.buoy)
            .ok_or("missing buoy")?;
        let mut rim = Rim::new(outline).ok_or("rim")?;
        let mut grid = Grid::new();
        grid.move_to(outline.pivot, true);
        let mut moment = Vec3::ZERO;
        outline.stamp(grid.origin, DX, [N, N], 0., |i| {
            moment += (grid.position(i) - outline.pivot).extend(1.);
            if let Some(open) = grid.open.get_mut(i) {
                *open = false;
            }
        });
        rim.locate(&grid);
        let mut buoy = Motion::default();
        for &(i, k) in &rim.wet {
            let tap = rim.taps.get(k).ok_or("station")?;
            grid.cells.get_mut(i).ok_or("tap")?.head = 0.021 + 0.034 * tap.arm.x;
        }
        let volume =
            |g: &Grid| g.cells.iter().map(|c| f64::from(c.head)).sum::<f64>() * f64::from(DX * DX);
        let initial = volume(&grid);
        for _ in 0..15 {
            rim.respond(&mut grid, &mut buoy);
            let moved = volume(&grid) - initial + f64::from(moment.dot(buoy.position) * DX * DX);
            assert!(moved.abs() < 1e-8, "residual {moved} m³");
        }
        assert!(buoy.position.z > 0.002 && buoy.position.x > 0.002);
        assert!(buoy.position.y.abs() < 1e-6);
        for _ in 0..180 {
            grid.step(Medium::Water, Vec2::ZERO);
            rim.respond(&mut grid, &mut buoy);
        }
        assert!(buoy.position.length() < 0.002);
        Ok(())
    }

    #[test]
    fn cross_sea_rolls_the_red_tender_and_its_collision_proxies() -> Result<(), &'static str> {
        let site = TestSite::for_place(Place::Skaret);
        let course = site.course();
        let sea = course.water.ok_or("sea")?;
        let (slot, outline) = site
            .site
            .fleet
            .outlines
            .iter()
            .enumerate()
            .find(|(_, o)| o.pivot.distance(Vec2::new(-49.461, -12.254)) < 0.01)
            .ok_or("missing tender")?;
        let hull = *sea.moorings().get(slot).ok_or("hull")?;
        let mut grid = Grid::new();
        grid.move_to(outline.pivot, true);
        super::super::wake::boundaries(&mut grid, course, 0., &site.site.fleet.outlines);
        let mut rim = Rim::new(outline).ok_or("rim")?;
        rim.locate(&grid);
        assert_eq!(rim.taps.len(), rim.wet.len());
        let mut motion = Motion::default();
        let mut peak = Vec3::ZERO;
        let mut hull_gain = 0_f32;
        let mut fleet = sea.moorings().to_vec();
        let mut checked = 0;
        for t in 0..660 {
            tank::drive(&mut grid, t);
            grid.step(Medium::Water, Vec2::ZERO);
            rim.respond(&mut grid, &mut motion);
            peak = peak.max(motion.position.abs());
            let now = t as f32 * DT;
            let driven = motion.driven(hull, now, 1.);
            let a = hull.plane(sea, now);
            let b = driven.plane(sea, now);
            assert_eq!(driven.correct(a, now), b);
            hull_gain = hull_gain.max((a.0[2] - b.0[2]).abs());
            if checked == 0 && motion.position.x.abs() > 0.003 {
                *fleet.get_mut(slot).ok_or("slot")? = driven;
                let mut live = course;
                live.water = Some(sea.with_moorings(&fleet));
                let pivot = outline.pivot.extend(0.);
                let mut rest = course;
                rest.water = None;
                let origins = |scene: frottle_flight::Course<'_>| {
                    let mut out = Vec::new();
                    scene.visit_fixtures(
                        (pivot - Vec3::splat(4.)).into(),
                        (pivot + Vec3::splat(4.)).into(),
                        |part| {
                            if part.mooring().map(usize::from) == Some(slot) {
                                out.push(Vec3::from_array(part.pose().0));
                            }
                        },
                    );
                    out
                };
                let original = origins(rest);
                let actual = origins(live.at_time(now));
                assert_eq!(original.len(), actual.len());
                let (at, [x, y]) = b;
                let up = Vec3::new(-x, -y, 1.).normalize();
                let turn = glam::Quat::from_axis_angle(
                    Vec3::Z.cross(up).normalize(),
                    Vec3::Z.angle_between(up),
                );
                for (p, q) in original.into_iter().zip(actual) {
                    let expected = Vec3::from_array(at) + turn * (p - pivot);
                    assert!(expected.distance(q) < 0.00015, "{q:?} {expected:?}");
                    checked += 1;
                }
            }
            if t < 49 {
                assert!(motion.position.z.abs() < 0.0001);
            }
        }
        eprintln!("tender peak slopes and heave {peak:?}, displacement {hull_gain} m");
        assert!(checked > 0);
        assert!(peak.x > 0.001 && hull_gain > 0.001);
        assert!(peak.max_element() < 0.04);
        assert!(motion.position.length() < 0.002);
        Ok(())
    }
}
