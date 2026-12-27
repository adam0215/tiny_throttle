//! Compact free-surface and tracer solver. Store velocity on the east and
//! north faces, head and density at cell centres. Each open face contributes
//! equal and opposite fluxes to the two cells it joins. Walls have no flux.
mod history;
pub(super) mod material;
use glam::Vec2;
pub(super) use history::Timeline;

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Nonnegative flight clock, rounded only at a step boundary"
)]
pub(super) fn tick(seconds: f32) -> u32 {
    // A recorded timestamp n/60 may be a fraction of an ulp below n.
    (seconds * 60. + 0.0001) as u32
}

pub(super) const N: usize = 96;
pub(super) const CELLS: usize = N * N;
pub(super) const DX: f32 = 0.0625;
pub(super) const DT: f32 = frottle_flight::Ripple::PERIOD_S;
const RATIO: f32 = DT / DX;
const G: f32 = 9.81;
const DEPTH: f32 = 0.17;
pub(super) const EXCURSION: f32 = frottle_flight::Ripple::LIMIT_M;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) struct Cell {
    pub head: f32,
    pub velocity: Vec2,
    pub dye: f32,
}

#[derive(Clone, Copy, Default)]
struct Flux {
    flow: Vec2,
    mass: Vec2,
    tracer: Vec2,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Medium {
    Water,
    Smoke,
}

// Cell coordinates inclusive, never touch the ghost ring. A plume or
// rotor typically loads a few dozen cells out of the nine thousand.
pub(super) fn rectangle(lo: Vec2, hi: Vec2) -> impl Iterator<Item = (usize, Vec2)> {
    let a = lo.floor().max(Vec2::ONE).as_uvec2();
    let b = hi.ceil().min(Vec2::splat(N as f32 - 2.)).as_uvec2();
    (a.y..=b.y).flat_map(move |y| {
        (a.x..=b.x).map(move |x| (y as usize * N + x as usize, Vec2::new(x as f32, y as f32)))
    })
}

pub(super) struct Grid {
    pub cells: Vec<Cell>,
    pub open: Vec<bool>,
    pub origin: Vec2,
    scratch: Vec<Cell>,
    flux: Vec<Flux>,
    pressure: Vec<f32>,
    sponge: Vec<f32>,
}

impl Grid {
    pub(super) fn new() -> Self {
        let mut open = vec![true; CELLS];
        let mut sponge = vec![1.; CELLS];
        for (i, (wet, loss)) in open.iter_mut().zip(&mut sponge).enumerate() {
            let (x, y) = (i % N, i / N);
            let d = x.min(N - 1 - x).min(y.min(N - 1 - y));
            *wet = d > 0;
            let edge = (1. - d as f32 / 12.).max(0.);
            *loss = 1. - edge * edge * 0.32;
        }
        Self {
            cells: vec![Cell::default(); CELLS],
            open,
            origin: Vec2::ZERO,
            scratch: vec![Cell::default(); CELLS],
            flux: vec![Flux::default(); CELLS],
            pressure: vec![0.; CELLS],
            sponge,
        }
    }

    pub(super) fn position(&self, i: usize) -> Vec2 {
        self.origin + Vec2::new((i % N) as f32, (i / N) as f32) * DX
    }

    // Shift by whole cells. A moving source must not drag old waves along
    // with it. The outermost cells are the ghost ring and stay at rest.
    pub(super) fn move_to(&mut self, centre: Vec2, reset: bool) {
        let origin = ((centre / DX).round() - N as f32 * 0.5) * DX;
        let delta = ((origin - self.origin) / DX).round().as_ivec2();
        self.origin = origin;
        self.scratch.fill(Cell::default());
        for (i, (cell, open)) in self.scratch.iter_mut().zip(&mut self.open).enumerate() {
            let (x, y) = (i % N, i / N);
            *open = x > 0 && y > 0 && x < N - 1 && y < N - 1;
            if *open
                && !reset
                && let (Some(u), Some(v)) = (
                    x.checked_add_signed(delta.x as isize),
                    y.checked_add_signed(delta.y as isize),
                )
                && u < N
                && v < N
                && let Some(&old) = self.cells.get(v * N + u)
            {
                *cell = old;
            }
        }
        std::mem::swap(&mut self.scratch, &mut self.cells);
    }

    // Pressure is an equivalent head in metres. A sustained rotor load
    // excavates a dimple rather than adding or destroying water every tick.
    pub(super) fn press(&mut self, centre: Vec2, radius: f32, head: f32, air: f32) {
        let uv = (centre - self.origin) / DX;
        let r = radius / DX;
        for (i, at) in rectangle(uv - r, uv + r) {
            if !self.open.get(i).copied().unwrap_or_default() {
                continue;
            }
            let q = (1. - (at - uv).length_squared() / (r * r)).max(0.);
            if let Some(value) = self.pressure.get_mut(i) {
                *value += head * q * q;
            }
            if let Some(cell) = self.cells.get_mut(i) {
                // The strongest free-surface shear lies off the axis.
                cell.dye = (cell.dye + air * 4. * q * (1. - q)).min(1.);
            }
        }
    }

    /// Spread a short vertical impulse over its footprint. Normalize on
    /// the lattice for loads smaller than two cells. Blocked areas of the
    /// disc transfer their share to the structure, not the wet neighbours.
    pub(super) fn impulse(&mut self, at: Vec2, radius: f32, momentum: f32, air: f32) {
        let r = radius / DX;
        let uv = (at - self.origin) / DX;
        let area = rectangle(uv - r, uv + r)
            .map(|(_, p)| {
                let shape = (1. - (p - uv).length_squared() / (r * r)).max(0.);
                shape * shape
            })
            .sum::<f32>()
            * (DX * DX);
        if area > 0. {
            self.press(at, radius, momentum / (DT * 1000. * G * area), air);
        }
    }

    /// Transfer the skids' tangential momentum to the staggered faces.
    /// The quadratic B-spline integrates to one on either shifted lattice.
    /// A closed face takes its share of the impulse into the structure.
    #[expect(
        clippy::indexing_slicing,
        reason = "The rectangle omits the outer ring"
    )]
    pub(super) fn drag(&mut self, at: Vec2, impulse: Vec2) {
        fn weight(x: f32) -> f32 {
            if x.abs() < 0.5 {
                0.75 - x * x
            } else {
                0.5 * (1.5 - x.abs()).max(0.).powi(2)
            }
        }

        let uv = (at - self.origin) / DX;
        for (i, p) in rectangle(uv - 2., uv + 1.5) {
            if !self.open[i] {
                continue;
            }

            let v = uv - p;
            let share = Vec2::new(
                weight(v.x - 0.5) * weight(v.y) * f32::from(self.open[i + 1]),
                weight(v.y - 0.5) * weight(v.x) * f32::from(self.open[i + N]),
            );
            let next = Vec2::new(self.cells[i + 1].head, self.cells[i + N].head);
            let cell = &mut self.cells[i];
            let mass = (1000. * DX * DX) * (DEPTH + 0.5 * (next + cell.head));
            let change = impulse * share / mass;
            cell.velocity += change;
            // Small shears only move the water. A faster skid draws a
            // narrow wake of air into the top layer.
            cell.dye = (cell.dye + (change.length() - 0.0015).max(0.) * 4.2).min(1.);
        }
    }

    #[cfg(test)]
    pub(super) fn applied_impulse(&self) -> f32 {
        self.pressure.iter().sum::<f32>() * (DT * DX * DX * 1000. * G)
    }

    /// One layer of ghost samples for interpolation at a reflecting face.
    /// Keep a one-cell wall separating two pools opaque. Its two sides may
    /// be at different levels. The outer absorbing ring stays at rest.
    #[expect(clippy::indexing_slicing, reason = "Test the entire ghost ring first")]
    pub(super) fn bank(&self, i: usize) -> Option<[usize; 2]> {
        if !(N..CELLS - N).contains(&i) || i.is_multiple_of(N) || i % N == N - 1 {
            return None;
        }
        let [w, e, s, n] = [i - 1, i + 1, i - N, i + N];
        if (self.open[w] && self.open[e]) || (self.open[s] && self.open[n]) {
            return None;
        }
        let mut wet = [w, e, s, n].into_iter().filter(|&j| self.open[j]);
        let first = wet.next()?;
        Some([first, wet.next().unwrap_or(first)])
    }

    // Centre the staggered velocities for the flight kernel. Reconstruct
    // the local rise from continuity, so a restored state needs no second
    // time level. The open ring is always present, also after scrolling.
    #[expect(clippy::indexing_slicing, reason = "Open cells exclude the outer ring")]
    pub(super) fn sample_wake(&self, out: &mut [frottle_flight::Ripple], weight: f32) {
        use frottle_flight::Ripple;
        let sample = |i: usize| {
            let cell = self.cells[i];
            let incoming = Vec2::new(self.cells[i - 1].velocity.x, self.cells[i - N].velocity.y);
            let divergence = (cell.velocity - incoming).element_sum() / DX;
            Ripple {
                height_m: weight * cell.head,
                velocity_mps: ((cell.velocity + incoming) * (0.5 * weight)).into(),
                rise_mps: -weight * (DEPTH + cell.head) * divergence,
            }
        };
        for (i, dst) in out.iter_mut().take(CELLS).enumerate() {
            *dst = if self.open[i] {
                sample(i)
            } else if let Some(pair) = self.bank(i) {
                let [a, b] = pair.map(sample);
                Ripple {
                    height_m: 0.5 * (a.height_m + b.height_m),
                    rise_mps: 0.5 * (a.rise_mps + b.rise_mps),
                    velocity_mps: [0.; 2],
                }
            } else {
                Ripple::default()
            };
        }
    }

    // On the staggered grid dx*curl lives at a cell's north-east corner.
    // Reuse the retired head plane. The unit gradient of |curl| points
    // inward. Its cross product with curl restores a little circulation
    // lost in the upwind step. The two adjoining faces share each kick.
    #[expect(
        clippy::indexing_slicing,
        reason = "The one-cell ghost ring surrounds each stencil"
    )]
    fn confine(&mut self) {
        for i in N..CELLS - N {
            let at = self.cells[i].velocity;
            self.scratch[i].head =
                self.cells[i + 1].velocity.y - at.y - (self.cells[i + N].velocity.x - at.x);
        }
        let magnitude = |i: usize| self.scratch[i].head.abs();
        for i in N..CELLS - N {
            let curl = self.scratch[i].head;
            if curl.abs() < 0.0007
                || self.cells[i].dye < 0.001
                || !(self.open[i] && self.open[i + 1] && self.open[i + N] && self.open[i + N + 1])
            {
                continue;
            }
            let tangent = Vec2::new(
                magnitude(i + N) - magnitude(i - N),
                magnitude(i - 1) - magnitude(i + 1),
            );
            let rate = 4.65 * DT * curl * 0.5;
            let kick = tangent * (rate / (tangent.length_squared() + 0.0001).sqrt());
            self.cells[i].velocity += kick;
            self.cells[i + N].velocity.x += kick.x;
            self.cells[i + 1].velocity.y += kick.y;
        }
    }

    pub(super) fn step(&mut self, medium: Medium, current: Vec2) {
        self.step_with_spill(medium, current, |_, _, _, _| {});
    }

    // In a vertical smoke section the tracer supplies buoyancy. The same
    // pressure step transports a weakly compressible carrier instead of a
    // column of varying depth. Damp acoustic modes at the open boundary.
    #[expect(
        clippy::indexing_slicing,
        reason = "Equal-size preallocated planes with a one-cell ghost ring"
    )]
    pub(super) fn step_with_spill(
        &mut self,
        medium: Medium,
        current: Vec2,
        mut spill: impl FnMut(usize, f32, Vec2, f32),
    ) {
        let smoke = medium == Medium::Smoke;
        if smoke {
            self.confine();
        }
        // Read velocities from a single time level, write into the spare plane.
        let drag = if smoke { 0.982 } else { 0.989 };
        let decay = if smoke { 0.991 } else { 0.984 };
        for i in N..CELLS - N {
            if !self.open[i] {
                self.flux[i] = Flux::default();
                self.scratch[i] = Cell::default();
                continue;
            }
            let a = self.cells[i];
            let b = self.cells[i + 1];
            let c = self.cells[i + N];
            let active = Vec2::new(f32::from(self.open[i + 1]), f32::from(self.open[i + N]));
            let head = Vec2::new(b.head, c.head);
            let forced = Vec2::new(self.pressure[i + 1], self.pressure[i + N]);
            let gradient = (a.head + self.pressure[i]) - head - forced;
            let mut u = a.velocity * drag + gradient * (G * RATIO);
            // The two components live half a cell apart. Interpolate the
            // transverse wind from the four faces bracketing each normal.
            let west = self.cells[i - 1].velocity;
            let south = self.cells[i - N].velocity;
            let across =
                0.25 * (a.velocity.x + west.x + c.velocity.x + self.cells[i + N - 1].velocity.x);
            let along =
                0.25 * (a.velocity.y + south.y + b.velocity.y + self.cells[i - N + 1].velocity.y);
            let wx = Vec2::new(a.velocity.x, across) + current.x;
            let wy = Vec2::new(along, a.velocity.y) + current.y;
            let x = Vec2::select(wx.cmpge(Vec2::ZERO), west, b.velocity);
            let y = Vec2::select(wy.cmpge(Vec2::ZERO), south, c.velocity);
            u += ((x - a.velocity) * wx.abs() + (y - a.velocity) * wy.abs()) * RATIO;
            if smoke {
                u.y += DT * 2.7 * (a.dye + c.dye);
            }
            // With |u| <= 0.84 the upwind tracer can lose at most 90%
            // of its mass across all four faces during a step.
            u = u.clamp(Vec2::splat(-0.84), Vec2::splat(0.84)) * active * self.sponge[i];
            self.scratch[i] = Cell { velocity: u, ..a };
            let depth = if smoke {
                Vec2::splat(DEPTH)
            } else {
                DEPTH + 0.5 * (head + a.head)
            };
            // The turbulent skin slips outward even when the depressed
            // water underneath reaches equilibrium with a hovering rotor.
            let skin =
                ((self.pressure[i] - forced) * 32.).clamp(Vec2::splat(-0.24), Vec2::splat(0.24));
            let flow = (u + current + skin).clamp(Vec2::splat(-0.84), Vec2::splat(0.84)) * active;
            let upwind = Vec2::select(
                flow.cmpge(Vec2::ZERO),
                Vec2::splat(a.dye),
                Vec2::new(b.dye, c.dye),
            );
            let mut mass = u * depth;
            if !smoke {
                // Transport the perturbation with the local orbital velocity.
                let surface = Vec2::select(current.cmpge(Vec2::ZERO), Vec2::splat(a.head), head);
                mass += current * surface * active;
                // Limit the shared flux, not the height after integration.
                // Each of four faces can spend at most a quarter of both
                // the donor's available column and the receiver's freeboard.
                let spare = Vec2::splat(EXCURSION);
                let out = (spare + a.head).min(spare - head).max(Vec2::ZERO);
                let back = (spare - a.head).min(spare + head).max(Vec2::ZERO);
                mass = mass.clamp(-back * (0.25 / RATIO), out * (0.25 / RATIO));
            }
            self.flux[i] = Flux {
                flow,
                mass,
                tracer: flow * upwind,
            };
        }
        std::mem::swap(&mut self.cells, &mut self.scratch);
        self.pressure.fill(0.);
        for i in N..CELLS - N {
            if !self.open[i] {
                continue;
            }
            let east = self.flux[i];
            let west = self.flux[i - 1];
            let south = self.flux[i - N];
            let rise = (west.mass.x + south.mass.y - east.mass.element_sum()) * RATIO;
            let dye = (west.tracer.x + south.tracer.y - east.tracer.element_sum()) * RATIO;
            let cell = &mut self.cells[i];
            let level = cell.head + rise;
            // Under-resolved steep fronts spill kinetic energy into bubbles.
            // The limiter bounds the effective depth and hence the wave CFL.
            let breaking = if smoke {
                0.
            } else {
                (rise * 155. - 0.50).clamp(0., 1.) * (level * 42.).clamp(0., 1.)
            };
            cell.dye = ((cell.dye + dye) * decay + breaking * 0.43).clamp(0., 1.) * self.sponge[i];
            cell.head = if smoke {
                0.91 * level.clamp(-0.069, 0.069)
            } else {
                level
            } * self.sponge[i];
            if breaking > 0. {
                spill(i, cell.head, cell.velocity, breaking);
                // Charge each side of the breaker equally, including the
                // west and south faces stored in the neighbouring cells.
                let loss = 1. - 0.13 * breaking;
                cell.velocity *= loss;
                self.cells[i - 1].velocity.x *= loss;
                self.cells[i - N].velocity.y *= loss;
            }
        }
    }
}

#[cfg(test)]
#[expect(
    clippy::indexing_slicing,
    reason = "Fixed test probes inside the 96 by 96 grid"
)]
mod tests {
    use super::*;
    const MID: usize = (N / 2) * N + N / 2;

    #[test]
    fn skimming_transfers_the_full_impulse_without_crossing_a_wall_or_adding_water() {
        let impulse = Vec2::new(0.127, -0.035);
        for shift in [0., 0.125, 0.47, 0.5, 0.75, 0.997] {
            let mut grid = Grid::new();
            for (i, c) in grid.cells.iter_mut().enumerate() {
                c.head = (i as f32 * 0.17).cos() * 0.023;
            }
            grid.drag(
                grid.position(MID) + Vec2::new(shift, 1. - shift) * DX,
                impulse,
            );
            let mut received = Vec2::ZERO;
            for (i, c) in grid.cells.iter().enumerate().filter(|(i, _)| grid.open[*i]) {
                let next = Vec2::new(grid.cells[i + 1].head, grid.cells[i + N].head);
                let mass = 1000. * DX * DX * (DEPTH + (next + c.head) * 0.5);
                received += mass * c.velocity;
            }
            assert!(received.distance(impulse) < 1e-6);
        }

        let mut grid = Grid::new();
        grid.sponge.fill(1.);
        for row in grid.open.as_chunks_mut::<N>().0 {
            row[N / 2 + 1] = false;
        }
        // Centre half a cell in front of the wall, so no weight reaches its far side.
        grid.drag(grid.position(MID) - Vec2::X * (0.5 * DX), impulse);
        assert_eq!(grid.cells[MID].velocity.x, 0.);
        for _ in 0..72 {
            grid.step(Medium::Water, Vec2::ZERO);
        }
        let volume = grid.cells.iter().map(|c| f64::from(c.head)).sum::<f64>() * f64::from(DX * DX);
        assert!(volume.abs() < 1e-8);
        assert!(
            grid.cells
                .iter()
                .enumerate()
                .all(|(i, c)| i % N <= N / 2 || c.head == 0.)
        );
    }

    #[test]
    fn pressure_creates_a_trough_and_conserves_volume_in_a_closed_tank() {
        let mut pool = Grid::new();
        pool.sponge.fill(1.);
        let at = pool.position(MID);
        pool.press(at, 0.28, 0.024, 0.);
        pool.step(Medium::Water, Vec2::ZERO);
        assert!(pool.cells[MID].head < 0.);
        assert!(pool.cells[MID + 4].head > 0.);
        for _ in 0..180 {
            pool.step(Medium::Water, Vec2::ZERO);
            let volume =
                pool.cells.iter().map(|c| f64::from(c.head)).sum::<f64>() * f64::from(DX * DX);
            assert!(volume.abs() < 1e-8, "{volume}");
        }
    }

    #[test]
    fn a_solid_wall_reflects_and_a_gap_transmits() {
        let mut pool = Grid::new();
        let at = pool.position(MID - 10);
        let mut peak = [0_f32; 3];
        for (case, result) in peak.iter_mut().enumerate() {
            pool.cells.fill(Cell::default());
            for y in 1..N - 1 {
                pool.open[y * N + N / 2] = case == 0 || (case == 2 && y.abs_diff(N / 2) <= 2);
            }
            pool.press(at, 0.22, 0.024, 0.12);
            for _ in 0..65 {
                pool.step(Medium::Water, Vec2::ZERO);
                *result = result.max(pool.cells[MID + 4].head.abs());
            }
            if case == 1 {
                for row in pool.cells.as_chunks::<N>().0 {
                    assert!(row.iter().skip(N / 2).all(|c| *c == Cell::default()));
                }
            }
        }
        eprintln!("transmission open, wall, slot {peak:?}");
        assert_eq!(peak[1], 0.);
        assert!(peak[0] > 0.00005 && peak[2] > 0.00001);
    }

    #[test]
    fn opposing_fronts_raise_the_centre_and_cancel_horizontal_momentum() {
        let mut pool = Grid::new();
        let mut crests = [0_f32; 2];
        for (case, crest) in crests.iter_mut().enumerate() {
            pool.cells.fill(Cell::default());
            pool.press(pool.position(MID - 9), 0.23, 0.028, 0.);
            if case > 0 {
                pool.press(pool.position(MID + 9), 0.23, 0.028, 0.);
            }
            for _ in 0..38 {
                pool.step(Medium::Water, Vec2::ZERO);
                *crest = crest.max(pool.cells[MID].head);
                if case > 0 {
                    assert!(
                        (pool.cells[MID].velocity.x + pool.cells[MID - 1].velocity.x).abs() < 1e-6
                    );
                }
            }
        }
        eprintln!("crest with one and two packets {crests:?}");
        assert!(crests[0] > 0. && crests[1] > 1.8 * crests[0]);
    }

    #[test]
    fn intersecting_breakers_release_air_but_keep_their_water_in_a_closed_pool() {
        let mut pool = Grid::new();
        pool.sponge.fill(1.);
        let mut air = 0_f32;
        let mut peak = 0_f32;
        let mut lost = 0_f64;
        for t in 0..180 {
            if t < 4 {
                for j in [MID - 6, MID + 6] {
                    pool.press(pool.position(j), 0.31, 0.22, 0.);
                }
            }
            pool.step(Medium::Water, Vec2::ZERO);
            let mut volume = 0_f64;
            for c in &pool.cells {
                volume += f64::from(c.head);
                air = air.max(c.dye);
                peak = peak.max(c.head.abs());
            }
            lost = lost.max(volume.abs() * f64::from(DX * DX));
        }
        eprintln!(
            "violent encounter peak {peak} m, aeration {air}, volume error {:.4} ml",
            lost * 1e6
        );
        assert!(air > 0.1);
        assert!(peak <= 0.062501);
        assert!(lost < 2e-8, "{lost}");
    }

    #[test]
    fn translating_a_patch_preserves_stationary_world_coordinates() {
        let mut grid = Grid::new();
        let marker = grid.position(MID);
        grid.cells[MID].head = 0.01;
        grid.cells[MID].dye = 0.5;
        let original = grid.cells[MID];
        grid.move_to(marker + Vec2::new(1.1875, -0.75), false);
        let location = grid
            .cells
            .iter()
            .position(|c| *c == original)
            .map(|i| grid.position(i));
        assert_eq!(location, Some(marker));
        grid.move_to(marker + Vec2::X * 7., false);
        assert!(grid.cells.iter().all(|c| *c == Cell::default()));
    }

    #[test]
    fn confinement_follows_the_sign_of_the_vortex_and_preserves_uniform_flow() {
        let mut pool = Grid::new();
        let centre = pool.position(MID) + Vec2::splat(0.5 * DX);
        for spin in [-1., 1.] {
            for i in 0..CELLS {
                let v = (pool.position(i) - centre) / DX;
                let arm_x = v + 0.5 * Vec2::X;
                let arm_y = v + 0.5 * Vec2::Y;
                pool.cells[i].velocity =
                    spin * Vec2::new(
                        -arm_x.y * (-0.17 * arm_x.length_squared()).exp(),
                        arm_y.x * (-0.17 * arm_y.length_squared()).exp(),
                    ) * 0.23;
                pool.cells[i].dye = 0.2;
            }
            let before = pool.cells[MID].velocity;
            pool.confine();
            let kick = (pool.cells[MID].velocity - before) * spin;
            assert!(kick.x > 0.001 && kick.y < -0.001, "vortex {spin}: {kick}");
            assert!(kick.element_sum().abs() < 1e-6);
        }
        let flow = Vec2::new(0.12, -0.13);
        for cell in &mut pool.cells {
            cell.velocity = flow;
        }
        pool.confine();
        assert!(pool.cells.iter().all(|c| c.velocity == flow));
    }

    #[test]
    fn tracer_rises_in_air_and_is_carried_by_a_current_in_water() {
        for medium in [Medium::Water, Medium::Smoke] {
            let mut grid = Grid::new();
            grid.cells[MID].dye = 0.7;
            let flow = if medium == Medium::Water {
                Vec2::X * 0.25
            } else {
                Vec2::ZERO
            };
            for _ in 0..60 {
                grid.step(medium, flow);
            }
            let mut moment = Vec2::ZERO;
            let mut total = 0.;
            for (i, c) in grid.cells.iter().enumerate() {
                moment += grid.position(i) * c.dye;
                total += c.dye;
            }
            let drift = moment / total - grid.position(MID);
            if medium == Medium::Water {
                assert!(drift.distance(Vec2::X * 0.25) < 1e-4);
            } else {
                assert!(drift.y > 0.04, "{drift:?}");
            }
            assert!(total > 0. && total < 0.7);
        }
    }
}
