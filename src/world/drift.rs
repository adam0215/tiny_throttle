//! Loose material is visual. A short history follows the flight clock through
//! pauses and rewind, without feeding any of these particles back to the quad.
mod particles;
mod smoke;
mod submerged;

use super::{Place, View, mesh::Batch};
use bytemuck::{Pod, Zeroable};
use frottle_flight::{Course, Drone, Freestyle, Quad};
use glam::{Vec3, vec3};
use particles::{Bough, Frame, Kind};
use std::cell::RefCell;
use std::collections::VecDeque;
use wgpu::*;

const HZ: f32 = 60.;
const STEP: f32 = 1. / HZ;
const HISTORY: usize = 8 * 60 + 1;
const LIMIT: usize = 112;
const SPRAY: usize = 224;
const CARDS: usize = LIMIT + 8 + smoke::PUFFS + SPRAY;

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Jet {
    pub(super) center: Vec3,
    up: Vec3,
    wind: Vec3,
    scale: f32,
    pressure: f32,
}

#[derive(Clone, Copy)]
pub(super) struct Footprint {
    pub at: glam::Vec2,
    pub radius: f32,
    pub head: f32,
}

// Both the fixed clock and a gallery take can supply a rotor pose.
// The jet itself has no dependency on the eye or projection.
#[derive(Clone, Copy)]
pub(super) struct Rotors {
    drone: Drone,
    body: glam::Mat4,
    rpm: [f32; 4],
    pub time: f32,
    pub splash: Option<super::Splash>,
}

impl Rotors {
    pub(super) fn flying(quad: &Quad, splash: Option<super::Splash>) -> Self {
        Self {
            drone: quad.drone(),
            rpm: quad.rpm(),
            body: glam::Mat4::from_rotation_translation(
                glam::Quat::from_array(quad.orientation_xyzw()),
                quad.position_m().into(),
            ),
            time: quad.elapsed_s(),
            splash,
        }
    }
}

impl From<&View> for Rotors {
    fn from(v: &View) -> Self {
        Self {
            drone: v.drone,
            body: v.body,
            rpm: v.rpm,
            time: v.time,
            splash: v.splash,
        }
    }
}

impl Jet {
    pub(super) fn from_view(view: &View) -> Self {
        Self::from_rotors(&view.into(), view.airflow)
    }

    pub(super) fn from_rotors(view: &Rotors, wind: [f32; 3]) -> Self {
        // At fixed pitch ratio the induced speed follows tip speed, while
        // the jet's width and reach scale with the diameter of the discs.
        let scale = view.drone.prop_radius_m() / Freestyle::PROP_RADIUS_M;
        let rpm2 = view.rpm.into_iter().map(|r| r * r).sum::<f32>() * 0.25;
        Self {
            center: view.body.w_axis.truncate(),
            up: view.body.z_axis.truncate(),
            wind: wind.into(),
            scale,
            pressure: (rpm2 * scale * scale / (21_000. * 21_000.)).min(1.),
        }
    }

    pub(super) fn water_load(
        self,
        view: &Rotors,
        course: Course<'_>,
        level: f32,
    ) -> [Option<Footprint>; 4] {
        let Jet {
            center,
            up,
            pressure,
            scale,
            ..
        } = self;
        let range = 1.04 * scale;
        if pressure < 0.001
            || up.z <= 0.06
            || (center.z - level).abs() > range + view.drone.radius_m() + 0.13
        {
            return [None; 4];
        }
        let course = course.at_time(view.time);
        let motors = view.drone.motor_centres_m();
        std::array::from_fn(|i| {
            let rpm = *view.rpm.get(i)?;
            let thrust = view.drone.static_thrust_n(rpm);
            if thrust < 0.008 {
                return None;
            }
            // Sample each disc separately. A piling or the last board on a
            // jetty can shelter just the two rotors nearest to the shore.
            let hub = view.body.transform_point3((*motors.get(i)?).into());
            let distal = hub - range * up;
            let (fraction, _) = course.acoustic_ray(hub.into(), distal.into());
            if fraction <= 0. || fraction >= 1. {
                return None;
            }
            let p = hub.lerp(distal, fraction);
            let sample = course.water?.sample(p.x, p.y, view.time);
            if sample.depth_m <= 0. || (sample.height_m - p.z).abs() > 0.005 {
                return None;
            }
            let travel = fraction * range;
            let decay = 1. - particles::smooth((travel / scale - 0.02) / 1.02);
            // The profile (1-r²/R²)² integrates to πR²/3. Spread tiny jets
            // across enough cells to conserve their load at 6.25 cm pitch.
            let radius = (view.drone.prop_radius_m() * 1.64 + 0.25 * travel).max(0.10);
            let force = thrust * up.z * decay;
            let volume = force / (1_000. * frottle_flight::GRAVITY);
            let head = 3. * volume / (std::f32::consts::PI * radius * radius);
            (head > 0.00005).then_some(Footprint {
                at: p.truncate(),
                radius,
                head,
            })
        })
    }

    // A pressure footprint is instantaneous, even when the gallery or
    // inspector changes RPM or roll at a fixed time. The long waves and
    // foam keep their own history on the 60 Hz simulation clock.
    pub(super) fn rings(self, view: &View, course: Course<'_>, level: f32) -> [[f32; 4]; 4] {
        self.water_load(&view.into(), course, level).map(|disc| {
            disc.map_or([0.; 4], |p| {
                [p.at.x, p.at.y, p.radius.recip(), (p.head / 0.009).min(1.7)]
            })
        })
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
    masts: Vec<(Vec3, u32)>,
    chimney: Option<Vec3>,
    smoke: Option<RefCell<smoke::Smoke>>,
}

fn mastheads(batch: &Batch, tags: &[u32]) -> Vec<(Vec3, u32)> {
    batch
        .surfaces()
        .enumerate()
        .filter_map(|(i, s)| {
            let slot = tags.get(i).copied().unwrap_or_default() >> 24;
            s.masthead().map(|point| (point, slot))
        })
        .collect()
}

impl Drift {
    pub(super) fn new(
        device: &Device,
        pipeline: RenderPipeline,
        batch: &Batch,
        tags: &[u32],
        place: Place,
    ) -> Self {
        let mut drift = Self {
            pipeline,
            buffer: device.create_buffer(&BufferDescriptor {
                label: Some("Downwash"),
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                size: (CARDS * size_of::<Card>()) as u64,
                mapped_at_creation: false,
            }),
            history: RefCell::new(History::new()),
            chimney: None,
            smoke: None,
            trees: Bough::collect(batch),
            masts: mastheads(batch, tags),
        };
        drift.stove(batch, place);
        drift
    }

    pub(super) fn light_stove(&mut self) -> Option<Vec3> {
        self.smoke = self.chimney.map(|at| RefCell::new(smoke::Smoke::new(at)));
        self.chimney
    }

    fn stove(&mut self, batch: &Batch, place: Place) {
        self.chimney = smoke::chimney(batch);
        self.smoke = None;
        if place == Place::Skaret && std::env::var_os("TT_SMOKE").as_deref() == Some("1".as_ref()) {
            self.light_stove();
        }
    }

    pub(super) fn preroll(&self, view: &View) {
        if let Some(smoke) = &self.smoke {
            smoke.borrow_mut().preroll(Jet::from_view(view), view.time);
        }
    }

    pub(super) fn replant(&mut self, batch: &Batch, tags: &[u32], place: Place) {
        self.stove(batch, place);
        self.trees = Bough::collect(batch);
        self.masts = mastheads(batch, tags);
        self.history.get_mut().frames.clear();
    }

    pub(super) fn fly(&self, quad: &Quad) {
        if let Some(smoke) = &self.smoke {
            smoke
                .borrow_mut()
                .drive(super::fluid::tick(quad.elapsed_s()), || {
                    Jet::from_rotors(&Rotors::flying(quad, None), quad.wind_mps())
                });
        }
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
        jet: Jet,
        scene: (Course<'_>, Option<(&super::water::Water, bool)>),
    ) {
        let (course, water) = scene;
        let mut history = self.history.borrow_mut();
        let History { frames, cards, .. } = &mut *history;
        let Some(frame) = frames.back() else {
            return;
        };
        cards.clear();
        if let Some(smoke) = &self.smoke {
            smoke.borrow_mut().draw(jet, view, cards);
        }
        if let (Some((water, submerged)), Some(surface)) = (water, course.water) {
            if submerged {
                cards.clear();
                let (height, _) = surface.height_depth(view.eye.x, view.eye.y, view.time);
                submerged::draw(water, height, view, cards);
                self.submit(pass, queue, data, cards, cards.len());
                return;
            }
            let limit = cards.len() + SPRAY;
            water.whitecaps(surface, view, |drop| {
                if cards.len() < limit
                    && let Some(card) = particles::Particle::bead(drop).card(view, 0.)
                {
                    cards.push(card);
                }
            });
        }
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
        for &(mast, slot) in &self.masts {
            let distance = view.eye.distance(mast);
            let clip = view.vp * mast.extend(1.);
            if distance < 72. && clip.x.abs().max(clip.y.abs()) < clip.w + 2. && cards.len() < CARDS
            {
                cards.push(Card {
                    center_radius: mast.extend(0.82).into(),
                    color: [0.96, 0.21, 0.064, ((72. - distance) / 18.).min(1.)],
                    motion: [mast.x + mast.y, slot as f32, view.time, 4.],
                });
            }
        }
        self.submit(pass, queue, data, cards, start);
    }

    fn submit(
        &self,
        pass: &mut RenderPass<'_>,
        queue: &Queue,
        data: &BindGroup,
        cards: &[Card],
        start: usize,
    ) {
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
