//! Eight seconds of fixed-step input. Store a full state once every eight
//! steps, then replay at most seven inputs on a backward seek. A seek also
//! retires the old future so a second take can branch at any step.
use super::{CELLS, Cell, DX, Grid, N};
use glam::Vec2;

const STEPS: usize = 512;
const STRIDE: u32 = 8;

struct Snapshot<State> {
    extra: State,
    tick: Option<u32>,
    until: u32,
    origin: Vec2,
    cells: Vec<Cell>,
}

pub(in crate::world) struct Timeline<Input, State = ()> {
    history: Vec<Snapshot<State>>,
    inputs: Vec<Input>,
}

fn frame(tick: u32) -> usize {
    (tick as usize % STEPS) / STRIDE as usize
}

impl<Input: Copy + Default, State: Copy + Default> Timeline<Input, State> {
    pub(in crate::world) fn new() -> Self {
        Self {
            history: (0..STEPS / STRIDE as usize)
                .map(|_| Snapshot {
                    extra: State::default(),
                    tick: None,
                    until: 0,
                    origin: Vec2::ZERO,
                    cells: vec![Cell::default(); CELLS],
                })
                .collect(),
            inputs: vec![Input::default(); STEPS],
        }
    }

    pub(in crate::world) fn begin(&mut self, tick: u32) {
        for entry in &mut self.history {
            entry.tick = None;
        }
        // The first step need not be a multiple of STRIDE.
        if let Some(entry) = self.history.get_mut(frame(tick)) {
            entry.tick = Some(tick);
            entry.until = 0;
            entry.extra = State::default();
        }
        if let Some(input) = self.inputs.get_mut(tick as usize % STEPS) {
            *input = Input::default();
        }
    }

    pub(in crate::world) fn record(
        &mut self,
        tick: u32,
        input: Input,
        grid: &Grid,
        until: u32,
        extra: State,
    ) {
        if let Some(slot) = self.inputs.get_mut(tick as usize % STEPS) {
            *slot = input;
        }
        if !tick.is_multiple_of(STRIDE) {
            return;
        }
        if let Some(entry) = self.history.get_mut(frame(tick)) {
            entry.tick = Some(tick);
            entry.until = until;
            entry.extra = extra;
            if until > tick {
                entry.origin = grid.origin;
                entry.cells.copy_from_slice(&grid.cells);
            }
        }
    }

    pub(in crate::world) fn input(&self, tick: u32) -> Input {
        self.inputs
            .get(tick as usize % STEPS)
            .copied()
            .unwrap_or_default()
    }

    pub(in crate::world) fn restore(
        &mut self,
        grid: &mut Grid,
        tick: u32,
    ) -> Option<(u32, u32, State)> {
        let checkpoint = self.history.get(frame(tick))?;
        let base = checkpoint.tick?;
        if base > tick || tick - base >= STRIDE {
            return None;
        }
        let until = checkpoint.until;
        let extra = checkpoint.extra;
        if until > base {
            grid.move_to(checkpoint.origin + DX * (N as f32 * 0.5), true);
            grid.cells.copy_from_slice(&checkpoint.cells);
        } else {
            grid.cells.fill(Cell::default());
        }
        for snapshot in &mut self.history {
            if snapshot.tick.is_some_and(|t| t > tick) {
                snapshot.tick = None;
            }
        }
        Some((base, until, extra))
    }
}
