//! Advance four adjacent columns together. Samplers and emitted droplets
//! still see cells in row order, including the first crest after a wall.
use super::{CELLS, Cell, DEPTH, DT, EXCURSION, G, Grid, Medium, N, RATIO};
use glam::{Vec2, Vec4};

// A constant packet avoids per-face pattern fills in Apple Silicon builds.
const SPEED: Vec4 = Vec4::splat(0.84);
const SKIN: Vec4 = Vec4::splat(0.24);
const COLUMN: Vec4 = Vec4::splat(EXCURSION);
const SMOKE_HEAD: Vec4 = Vec4::splat(0.069);

const ROW: usize = N / 4;
pub(super) const PACKETS: usize = CELLS / 4;
const _: () = assert!(N.is_multiple_of(4));

#[derive(Clone, Copy, Default)]
pub(super) struct Flux {
    east: Face,
    north: Face,
}

#[derive(Clone, Copy, Default)]
struct Face {
    flow: Vec4,
    mass: Vec4,
    tracer: Vec4,
}

#[derive(Clone, Copy)]
struct Columns {
    head: Vec4,
    x: Vec4,
    y: Vec4,
    dye: Vec4,
}

impl Columns {
    #[expect(
        clippy::indexing_slicing,
        reason = "The ghost ring contains the neighbouring columns"
    )]
    fn read(cells: &[Cell], i: usize) -> Self {
        let row = [cells[i], cells[i + 1], cells[i + 2], cells[i + 3]];
        Self {
            head: Vec4::from_array(row.map(|a| a.head)),
            x: Vec4::from_array(row.map(|a| a.velocity.x)),
            y: Vec4::from_array(row.map(|a| a.velocity.y)),
            dye: Vec4::from_array(row.map(|a| a.dye)),
        }
    }
}

fn upwind(rate: Vec4, a: Vec4, b: Vec4) -> Vec4 {
    Vec4::select(rate.cmpge(Vec4::ZERO), a, b)
}

fn bound(speed: Vec4) -> Vec4 {
    speed.clamp(-SPEED, SPEED)
}

fn transport(
    a: Columns,
    b: Columns,
    velocity: Vec4,
    current: f32,
    pressure: Vec4,
    active: Vec4,
    smoke: bool,
) -> Face {
    // Surface bubbles can slip outward even in a stationary column.
    let skin = (pressure * 32.).clamp(-SKIN, SKIN);
    let flow = bound(velocity + current + skin) * active;
    let tracer = flow * upwind(flow, a.dye, b.dye);
    let mass = if smoke {
        velocity * DEPTH
    } else {
        let depth = DEPTH + 0.5 * (b.head + a.head);
        let surface = if current >= 0. { a.head } else { b.head };
        let flux = velocity * depth + current * surface * active;
        // Limit the shared flux once. Each face can spend a quarter of
        // the donor's available column and the receiver's freeboard.
        let out = (COLUMN + a.head).min(COLUMN - b.head).max(Vec4::ZERO);
        let back = (COLUMN - a.head).min(COLUMN + b.head).max(Vec4::ZERO);
        flux.clamp(-back * (0.25 / RATIO), out * (0.25 / RATIO))
    };
    Face { flow, mass, tracer }
}

fn west(previous: Vec4, here: Vec4) -> Vec4 {
    Vec4::new(previous.w, here.x, here.y, here.z)
}

#[expect(
    clippy::indexing_slicing,
    reason = "Four-column packets on equal planes with a one-cell ghost ring"
)]
impl Grid {
    pub(super) fn flow(&self, i: usize) -> Vec2 {
        if !self.open[i] {
            return Vec2::ZERO;
        }
        let flux = &self.flux[i / 4];
        Vec2::new(flux.east.flow[i % 4], flux.north.flow[i % 4])
    }

    fn face_fluxes<const SMOKE: bool>(&mut self, current: Vec2) {
        let drag = if SMOKE { 0.982 } else { 0.989 };
        for packet in ROW..PACKETS - ROW {
            let i = packet * 4;
            let cells = |at| Columns::read(&self.cells, at);
            let a = cells(i);
            let b = cells(i + 1);
            let c = cells(i + N);
            let west = cells(i - 1);
            let south = cells(i - N);
            let pressure = |at| Vec4::from_slice(&self.pressure[at..]);
            let p = pressure(i);
            let east = pressure(i + 1);
            let north = pressure(i + N);
            let mut u = a.x * drag + (a.head + p - b.head - east) * (G * RATIO);
            let mut v = a.y * drag + (a.head + p - c.head - north) * (G * RATIO);

            // Each transverse speed lies between four staggered faces.
            let across = 0.25 * (a.x + west.x + c.x + cells(i + N - 1).x);
            let along = 0.25 * (a.y + south.y + b.y + cells(i - N + 1).y);
            let wx = a.x + current.x;
            let wy = across + current.x;
            let sx = along + current.y;
            let sy = a.y + current.y;
            u += ((upwind(wx, west.x, b.x) - a.x) * wx.abs()
                + (upwind(sx, south.x, c.x) - a.x) * sx.abs())
                * RATIO;
            v += ((upwind(wy, west.y, b.y) - a.y) * wy.abs()
                + (upwind(sy, south.y, c.y) - a.y) * sy.abs())
                * RATIO;
            if SMOKE {
                v += (DT * 2.7) * (a.dye + c.dye);
            }

            // At 0.84 m/s at most 90% of a cell's tracer can escape per tick.
            let active = |offset: usize| {
                Vec4::from_array(
                    [i, i + 1, i + 2, i + 3]
                        .map(|k| f32::from(self.open[k] & self.open[k + offset])),
                )
            };
            let open_x = active(1);
            let open_y = active(N);
            let loss = Vec4::from_slice(&self.sponge[i..]);
            u = bound(u) * open_x * loss;
            v = bound(v) * open_y * loss;
            self.flux[packet] = Flux {
                east: transport(a, b, u, current.x, p - east, open_x, SMOKE),
                north: transport(a, c, v, current.y, p - north, open_y, SMOKE),
            };
            for lane in 0..4 {
                let j = i + lane;
                self.scratch[j] = if self.open[j] {
                    Cell {
                        velocity: Vec2::new(u[lane], v[lane]),
                        ..self.cells[j]
                    }
                } else {
                    Cell::default()
                };
            }
        }
        std::mem::swap(&mut self.cells, &mut self.scratch);
        self.pressure.fill(0.);
    }

    // Smoke transports a weakly compressible carrier at constant depth.
    // Water transports the displaced column and releases bubbles at crests.
    pub(in crate::world) fn step_with_spill(
        &mut self,
        medium: Medium,
        current: Vec2,
        mut spill: impl FnMut(usize, f32, Vec2, f32),
    ) {
        let smoke = medium == Medium::Smoke;
        if smoke {
            self.confine();
            self.face_fluxes::<true>(current);
        } else {
            self.face_fluxes::<false>(current);
        }
        let decay = if smoke { 0.991 } else { 0.984 };
        for packet in ROW..PACKETS - ROW {
            let i = packet * 4;
            let Flux { east, north } = self.flux[packet];
            let prev = self.flux[packet - 1].east;
            let south = self.flux[packet - ROW].north;
            let incoming = west(prev.mass, east.mass) + south.mass;
            let tracer = west(prev.tracer, east.tracer) + south.tracer;
            let rise = (incoming - (east.mass + north.mass)) * RATIO;
            let dye = (tracer - (east.tracer + north.tracer)) * RATIO;
            let cells = Columns::read(&self.cells, i);
            let level = cells.head + rise;
            let breaking = if smoke {
                Vec4::ZERO
            } else {
                (rise * 155. - 0.50).clamp(Vec4::ZERO, Vec4::ONE)
                    * (level * 42.).clamp(Vec4::ZERO, Vec4::ONE)
            };
            let loss = Vec4::from_slice(&self.sponge[i..]);
            let color =
                ((cells.dye + dye) * decay + breaking * 0.43).clamp(Vec4::ZERO, Vec4::ONE) * loss;
            let heads = if smoke {
                0.91 * level.clamp(-SMOKE_HEAD, SMOKE_HEAD)
            } else {
                level
            } * loss;

            // Charge the two adjoining faces as well as both outgoing faces.
            for lane in 0..4 {
                let j = i + lane;
                if !self.open[j] {
                    continue;
                }
                let cell = &mut self.cells[j];
                cell.dye = color[lane];
                cell.head = heads[lane];
                if breaking[lane] > 0. {
                    spill(j, cell.head, cell.velocity, breaking[lane]);
                    let drag = 1. - 0.13 * breaking[lane];
                    cell.velocity *= drag;
                    self.cells[j - 1].velocity.x *= drag;
                    self.cells[j - N].velocity.y *= drag;
                }
            }
        }
    }
}
