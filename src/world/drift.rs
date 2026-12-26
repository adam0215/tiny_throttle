//! Loose material is visual. A short history follows the flight clock through
//! pauses and rewind, without feeding any of these particles back to the quad.
mod particles;

use super::{Place, View, mesh::Batch};
use bytemuck::{Pod, Zeroable};
use frottle_flight::{Course, Freestyle};
use glam::{Vec3, vec3};
use particles::{Bough, Frame, Kind};
use std::cell::RefCell;
use std::collections::VecDeque;
use wgpu::*;

const HZ: f32 = 60.;
const STEP: f32 = 1. / HZ;
const HISTORY: usize = 8 * 60 + 1;
const LIMIT: usize = 112;
const CARDS: usize = LIMIT + 8;

#[derive(Clone, Copy, Default)]
pub(super) struct Jet {
    center: Vec3,
    up: Vec3,
    wind: Vec3,
    scale: f32,
    pressure: f32,
}

impl Jet {
    pub(super) fn from_view(view: &View) -> Self {
        // At fixed pitch ratio the induced speed follows tip speed, while
        // the jet's width and reach scale with the diameter of the discs.
        let scale = view.drone.prop_radius_m() / Freestyle::PROP_RADIUS_M;
        let rpm2 = view.rpm.into_iter().map(|r| r * r).sum::<f32>() * 0.25;
        Self {
            center: view.body.w_axis.truncate(),
            up: view.body.z_axis.truncate(),
            wind: view.airflow.into(),
            scale,
            pressure: (rpm2 * scale * scale / (21_000. * 21_000.)).min(1.),
        }
    }

    pub(super) fn uniform(self, [east, north]: [f32; 2]) -> [f32; 4] {
        [east, north, self.scale.recip(), self.pressure]
    }
}

struct History {
    frames: VecDeque<Frame>,
    last: Jet,
    cards: Vec<Card>,
}

impl History {
    fn new() -> Self {
        Self {
            frames: VecDeque::with_capacity(HISTORY),
            last: Jet::default(),
            cards: Vec::with_capacity(CARDS),
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Elapsed visual steps, clipped to the range of the fixed flight clock"
    )]
    fn advance(&mut self, time: f32, jet: Jet, place: Place, trees: &[Bough], course: Course<'_>) {
        let tick = (time * HZ) as u32;
        // A backward seek also discards the old future. Keep the saved launch
        // behind a respawn, but never stir a trail across the intervening map.
        let seeking = self.frames.back().is_some_and(|s| s.tick > tick);
        while self.frames.back().is_some_and(|s| s.tick > tick) {
            self.frames.pop_back();
        }
        let earlier = self.frames.back().map_or(tick, |s| s.tick);
        let previous = self.last;
        self.last = jet;
        if seeking && !self.frames.is_empty() && earlier == tick {
            return;
        }
        let dt = tick - earlier;
        if self.frames.is_empty()
            || dt > 12
            || previous.center.distance_squared(jet.center) > 25.
            || previous.scale != jet.scale
        {
            if self.frames.len() == HISTORY {
                self.frames.pop_front();
            }
            self.frames.push_back(Frame::at(tick));
            return;
        }
        while let Some(last) = self.frames.back().filter(|s| s.tick < tick) {
            let mut next = *last;
            next.tick += 1;
            let t = (next.tick - earlier) as f32 / dt as f32;
            let source = Jet {
                center: previous.center.lerp(jet.center, t),
                up: previous.up.lerp(jet.up, t).normalize_or_zero(),
                ..jet
            };
            next.step(
                source,
                place,
                trees,
                course.at_time(next.tick as f32 * STEP),
            );
            if self.frames.len() == HISTORY {
                self.frames.pop_front();
            }
            self.frames.push_back(next);
        }
    }
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Card {
    center_radius: [f32; 4],
    color: [f32; 4],
    motion: [f32; 4],
}

pub(super) fn layout() -> VertexBufferLayout<'static> {
    const ATTR: [VertexAttribute; 3] = vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4];
    VertexBufferLayout {
        array_stride: size_of::<Card>() as u64,
        step_mode: VertexStepMode::Instance,
        attributes: &ATTR,
    }
}

pub(super) struct Drift {
    pipeline: RenderPipeline,
    buffer: Buffer,
    history: RefCell<History>,
    trees: Vec<Bough>,
    masts: Vec<Vec3>,
}

impl Drift {
    pub(super) fn new(device: &Device, pipeline: RenderPipeline, batch: &Batch) -> Self {
        Self {
            pipeline,
            buffer: device.create_buffer(&BufferDescriptor {
                label: Some("Downwash"),
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                size: (CARDS * size_of::<Card>()) as u64,
                mapped_at_creation: false,
            }),
            history: RefCell::new(History::new()),
            trees: Bough::collect(batch),
            masts: batch.surfaces().filter_map(|s| s.masthead()).collect(),
        }
    }

    pub(super) fn replant(&mut self, batch: &Batch) {
        self.trees = Bough::collect(batch);
        self.masts = batch.surfaces().filter_map(|s| s.masthead()).collect();
        self.history.get_mut().frames.clear();
    }

    pub(super) fn advance(
        &self,
        time: f32,
        jet: Jet,
        place: Place,
        course: Course<'_>,
    ) -> [[f32; 4]; 3] {
        let mut history = self.history.borrow_mut();
        history.advance(time, jet, place, &self.trees, course);
        history
            .frames
            .back()
            .map_or([[0.; 4]; 3], |frame| frame.traces.map(|v| v.to_array()))
    }

    pub(super) fn draw(
        &self,
        pass: &mut RenderPass<'_>,
        queue: &Queue,
        data: &BindGroup,
        view: &View,
    ) {
        let mut history = self.history.borrow_mut();
        let History { frames, cards, .. } = &mut *history;
        let Some(frame) = frames.back() else {
            return;
        };
        cards.clear();
        // Draw the translucent dust first. The folded leaves need six quads,
        // but share the same vertex format, lighting and blend state.
        let mut start = 0;
        let residual = (1. - (view.time * HZ).fract()) * STEP;
        for leaves in [false, true] {
            for p in frame
                .active()
                .iter()
                .filter(|p| (p.kind == Kind::Leaf) == leaves)
            {
                if let Some(card) = p.card(view, residual) {
                    cards.push(card);
                }
            }
            if !leaves {
                start = cards.len();
            }
        }
        // A pennant uses six sections of the same thin two-sided material
        // as a leaf. It is anchored to the mast, outside the rewind buffer.
        for &mast in &self.masts {
            let distance = view.eye.distance(mast);
            let clip = view.vp * mast.extend(1.);
            if distance < 72. && clip.x.abs().max(clip.y.abs()) < clip.w + 2. && cards.len() < CARDS
            {
                cards.push(Card {
                    center_radius: mast.extend(0.82).into(),
                    color: [0.96, 0.21, 0.064, ((72. - distance) / 18.).min(1.)],
                    motion: [mast.x + mast.y, 0., view.time, 4.],
                });
            }
        }
        if cards.is_empty() {
            return;
        }
        let split = u32::try_from(start).unwrap_or_default();
        let count = u32::try_from(cards.len()).unwrap_or_default();
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(cards));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, data, &[]);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        if split > 0 {
            pass.draw(0..6, 0..split);
        }
        if count > split {
            pass.draw(0..36, split..count);
        }
    }
}

#[cfg(test)]
mod tests;
