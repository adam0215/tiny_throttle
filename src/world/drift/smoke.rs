//! A vertical section through one chimney. Share pressure, transport, tracer
//! and the rotor footprint with water, but let hot gas accelerate upwards.
//! Opt in for the smoke rehearsal or set TT_SMOKE=1 for a live flight.
use super::{Batch, Card, Jet, Vec3, View, vec3};
use crate::world::fluid::{DT, DX, Grid, Medium, N, Timeline, material, rectangle, tick as clock};
use glam::Vec2;

const BASE: Vec2 = Vec2::new(1.5, 0.875);
pub(super) const PUFFS: usize = material::COUNT;

// The frame and battery entrain air even with stopped props. Smear
// the estimated solid cross section over a swept kernel large enough
// for the coarse grid. Never move air across a reset or a camera cut.
#[derive(Clone, Copy)]
struct Passage {
    start: Vec3,
    delta: Vec3,
    along: Vec3,
    impulse: Vec3,
    radius: f32,
}

impl Passage {
    fn between(last: Jet, jet: Jet) -> Option<Self> {
        let delta = jet.center - last.center;
        let length = delta.length();
        if last.scale <= 0. || last.scale != jet.scale || !(0.0001..0.85).contains(&length) {
            return None;
        }
        let radius = (jet.scale * 0.17).max(2. * DX);
        // Integral of (1 - d²/r²)² in the cross-section is πr²/3.
        let area = 0.008 * jet.scale * jet.scale;
        let fraction = area * 3. / (std::f32::consts::PI * radius * radius);
        let impulse = (delta / DT).clamp_length_max(6.) * fraction * (length / radius).min(1.);
        Some(Self {
            start: last.center,
            delta,
            along: delta / delta.length_squared(),
            impulse,
            radius,
        })
    }

    fn at(self, point: Vec3) -> Vec3 {
        let p = point - self.start;
        let offset = p - self.delta * p.dot(self.along).clamp(0., 1.);
        let w = (1. - offset.length_squared() / (self.radius * self.radius)).max(0.);
        self.impulse * (w * w)
    }
}

// One extra pair per visible 3×3 patch. The depth of the moving sheet
// and its transverse speed travel with the flow in the XZ section.
#[derive(Clone, Copy, PartialEq)]
struct Bend(material::Map);

impl Default for Bend {
    fn default() -> Self {
        Self([Vec2::ZERO; PUFFS])
    }
}

impl Bend {
    fn depth(&self, x: usize, z: usize) -> f32 {
        self.0
            .get(z / material::STRIDE * material::SIDE + x / material::STRIDE)
            .map_or(0., |v| v.x)
    }

    fn advect(&mut self, field: &Grid, jet: Jet, source: Vec3, frame: Option<Passage>) {
        let old = *self;
        let crosswind = jet.wind.y.clamp(-2., 2.) * 0.21;
        for patch in field.patches() {
            let at = patch.centre - BASE;
            let last = patch.sample(&old.0);
            // Fresh smoke is anchored at the mouth, even in a crosswind.
            let free = (at.y * 3.3).clamp(0., 1.);
            let point = source + vec3(at.x, last.x, at.y);
            let (r, p) = jet.local(point);
            let impulse = (5. * r.y - jet.up.y) * p * 0.64 + frame.map_or(0., |f| f.at(point).y);
            let speed = (0.945 * last.y + 0.055 * crosswind + impulse).clamp(-1.25, 1.25);
            let depth = (0.998 * last.x + DT * speed).clamp(-1.5, 1.5);
            if let Some(bend) = self.0.get_mut(patch.slot) {
                *bend = Vec2::new(depth, speed) * free;
            }
        }
    }
}

pub(super) fn chimney(batch: &Batch) -> Option<Vec3> {
    // The clay pots are authored by cottages::chimney. Use the mouth
    // of the nearest one rather than an absolute position in the village.
    batch
        .surfaces()
        .filter(|s| (s.size - vec3(0.289, 0.289, 0.074)).abs().max_element() < 0.0001)
        .map(|s| s.center + Vec3::Z * 0.037)
        .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
}

pub(super) struct Smoke {
    source: Vec3,
    last: Option<u32>,
    pilot: Option<u32>,
    bend: Bend,
    trail: Timeline<Jet, Bend>,
    field: Grid,
}

impl Smoke {
    pub(super) fn new(source: Vec3) -> Self {
        Self {
            source,
            last: None,
            pilot: None,
            field: Grid::new(),
            bend: Bend::default(),
            trail: Timeline::new(),
        }
    }

    fn emit(&mut self, jet: Jet, tick: u32) {
        let t = tick as f32 * DT;
        let outlet = BASE + Vec2::new(0.035 * (t * 7.).sin(), 0.11);
        let thrust = 0.82 + 0.12 * (t * 8.).cos() + 0.06 * (t * 15.).sin();
        let radius = 0.15;
        let flow = Vec2::new(0.19 * (6.4 * t).sin(), 0.42);
        for (i, uv) in rectangle((outlet - radius) / DX, (outlet + radius) / DX) {
            let delta = uv * DX - outlet;
            let v = (1. - delta.length_squared() / 0.0225).max(0.);
            let source = v * v * thrust;
            if let Some(c) = self.field.cells.get_mut(i) {
                c.dye = (c.dye + source * 0.54).min(1.);
                c.velocity += flow * source;
            }
        }
        let frame = Passage::between(self.trail.input(tick.saturating_sub(1)), jet);
        if let Some(body) = frame {
            let from = body.start - self.source;
            let to = jet.center - self.source;
            let at = |v: Vec3| (Vec2::new(v.x, v.z) + BASE) / DX;
            let lo = from.min(to) - body.radius - DX;
            let hi = from.max(to) + body.radius;
            for (i, uv) in rectangle(at(lo), at(hi)) {
                let xz = uv * DX - BASE;
                let point = self.source + vec3(xz.x, self.bend.depth(i % N, i / N), xz.y);
                // The two air speeds live on different faces.
                if let Some(cell) = self.field.cells.get_mut(i) {
                    cell.velocity.x += body.at(point + Vec3::X * (0.5 * DX)).x;
                    cell.velocity.y += body.at(point + Vec3::Z * (0.5 * DX)).z;
                }
            }
        }
        // Only visit the projected swept cylinder of the downwash.
        // Jet::local still tests the full 3D distance from the rotor axis.
        if jet.pressure > 0. && jet.up.z > 0.06 {
            let a = jet.center - self.source;
            let b = a - 1.04 * jet.scale * jet.up;
            let r = vec3(0.71 * jet.scale, 0.71 * jet.scale, 0.);
            let lo = a.min(b) - r;
            let hi = a.max(b) + r;
            if lo.y <= 1.5 && hi.y >= -1.5 {
                let to_grid = |v: Vec3| (Vec2::new(v.x, v.z) + BASE) / DX;
                for (i, uv) in rectangle(to_grid(lo), to_grid(hi)) {
                    let at = uv * DX - BASE;
                    let p = self.source + vec3(at.x, self.bend.depth(i % N, i / N), at.y);
                    let (radial, pressure) = jet.local(p);
                    if pressure > 0.
                        && let Some(c) = self.field.cells.get_mut(i)
                    {
                        let draft = Vec2::new(radial.x * 5. - jet.up.x, -jet.up.z);
                        c.velocity += draft * (pressure * 0.64);
                    }
                }
            }
        }
        let wind = Vec2::new(
            0.25 + 0.067 * (2.1 * t).cos() + 0.21 * jet.wind.x.clamp(-2., 2.),
            0.23,
        );
        self.field.step(Medium::Smoke, wind);
        self.bend.advect(&self.field, jet, self.source, frame);
    }

    fn advance(&mut self, jet: Jet, tick: u32) {
        match self.last.replace(tick) {
            Some(last) if tick >= last && tick - last <= 12 => {
                for step in (last..tick).map(|n| n + 1) {
                    self.emit(jet, step);
                    self.trail
                        .record(step, jet, &self.field, u32::MAX, self.bend);
                }
            }
            Some(last)
                if tick < last
                    && let Some((base, _, bend)) = self.trail.restore(&mut self.field, tick) =>
            {
                self.bend = bend;
                for step in (base..tick).map(|n| n + 1) {
                    self.emit(self.trail.input(step), step);
                }
            }
            _ => {
                self.bend = Bend::default();
                self.field.cells.fill(Default::default());
                self.trail.begin(tick);
            }
        }
    }

    pub(super) fn preroll(&mut self, jet: Jet, seconds: f32) {
        let tick = clock(seconds);
        if self.last == Some(tick) && self.pilot.is_none() && self.trail.input(tick) == jet {
            return;
        }
        self.last = None;
        self.pilot = None;
        // A still has no pilot history. Advance at most four seconds with
        // the aircraft fixed at the requested pose, even for a late cut.
        for step in tick.saturating_sub(240)..=tick {
            self.advance(jet, step);
        }
    }

    // Only the first authoritative flight step of each air step samples
    // the motors. A slightly delayed camera must never rewind the plume.
    pub(super) fn drive(&mut self, tick: u32, rotors: impl FnOnce() -> Jet) {
        if self.pilot != Some(tick) {
            self.advance(rotors(), tick);
            self.pilot = Some(tick);
        }
    }

    pub(super) fn draw(&mut self, jet: Jet, view: &View, cards: &mut Vec<Card>) {
        let tick = clock(view.time);
        if self.pilot.is_none_or(|t| t.abs_diff(tick) > 1) {
            self.pilot = None;
            self.advance(jet, tick);
        }

        // Integrate 3×3 patches into soft, overlapping volumes. Their depth
        // spread grows with height. There is no gas solve across that axis.
        for y in (1..N - 1).step_by(3) {
            for x in (1..N - 1).step_by(3) {
                let mut density = 0.;
                let mut centroid = Vec2::ZERO;
                for v in y - 1..=y + 1 {
                    for u in x - 1..=x + 1 {
                        if let Some(c) = self.field.cells.get(v * N + u) {
                            density += c.dye;
                            centroid += Vec2::new(u as f32, v as f32) * c.dye;
                        }
                    }
                }
                if density < 0.008 {
                    continue;
                }
                let at = centroid * (DX / density) - BASE;
                let phase = (x * 17 + y * 67) as f32;
                let side = (0.17 * phase + view.time * 0.29).sin();
                let height = (at.y * 0.41).clamp(0., 1.);
                let depth = self.bend.depth(x, y) + side * (0.035 + 0.115 * height);
                let p = self.source + vec3(at.x, depth, at.y);
                let radius = 0.235 + 0.175 * height;
                let opacity = (0.076 * density).min(0.31) * (1. - 0.51 * height);
                cards.push(Card {
                    center_radius: p.extend(radius).into(),
                    color: [0.59, 0.61, 0.65, opacity],
                    motion: [phase, side, view.time * 0.46, 0.],
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Place, blueprint::Scene};
    fn test_frame() -> View {
        View {
            drone: Default::default(),
            showcase: false,
            fpv: false,
            vp: glam::Mat4::IDENTITY,
            eye: Vec3::Y,
            body: glam::Mat4::IDENTITY,
            time: 0.,
            rpm: [21800.; 4],
            airflow: [0.; 3],
            wind: [0.; 2],
            phase: None,
            splash: None,
        }
    }

    #[test]
    fn a_still_rebuilds_the_live_plume_after_a_cut_without_replaying_the_day() {
        let jet = Jet {
            up: Vec3::Z,
            wind: Vec3::Y,
            scale: 1.,
            ..Default::default()
        };
        let mut still = Smoke::new(Vec3::ZERO);
        let mut live = Smoke::new(Vec3::ZERO);
        let mut view = test_frame();
        view.time = 0.5;
        for n in 0..=30 {
            live.drive(n, || jet);
        }

        let mut cards = Vec::with_capacity(PUFFS);
        still.preroll(jet, view.time);
        still.draw(jet, &view, &mut cards);
        assert!(!cards.is_empty());
        assert!(still.field.cells == live.field.cells && still.bend == live.bend);
        let allocs = allocation_counter::measure(|| {
            still.preroll(jet, 86400.);
            let end = clock(86400.);
            assert_eq!(still.last, Some(end));
            assert_eq!(still.trail.input(end - 240).scale, 0.);
            assert_eq!(still.trail.input(end - 239).scale, 1.);
            still.preroll(jet, view.time);
        });
        assert_eq!(allocs.count_total, 0);
        assert!(still.field.cells == live.field.cells && still.bend == live.bend);
        still.preroll(jet, 0.);
        cards.clear();
        view.time = 0.;
        still.draw(jet, &view, &mut cards);
        assert!(cards.is_empty());
    }

    #[test]
    fn hot_smoke_and_a_passing_quad_stay_within_the_card_budget() {
        let mut smoke = Smoke::new(Vec3::ZERO);
        let mut cards = Vec::with_capacity(PUFFS);
        let mut frame = test_frame();
        let mut peak = 0;
        let allocs = allocation_counter::measure(|| {
            for t in 0..=460 {
                frame.time = t as f32 * DT;
                frame.body =
                    glam::Mat4::from_translation(vec3((frame.time - 6.1) * 1.32, 0., 1.84));
                cards.clear();
                smoke.draw(Jet::from_view(&frame), &frame, &mut cards);
                peak = peak.max(cards.len());
            }
        });
        assert_eq!(allocs.count_total, 0);
        assert!(peak > 5 && peak <= PUFFS);
        eprintln!("peak {peak} smoke patches of {PUFFS}");
    }

    #[test]
    fn a_coasting_airframe_moves_smoke_even_with_stopped_rotors() {
        let coast = |y| {
            let mut field = Smoke::new(Vec3::ZERO);
            for t in 0..=218 {
                let x = 0.39 + 3.4 * (t as f32 - 211.) * DT;
                field.advance(
                    Jet {
                        center: vec3(x, y, 1.35),
                        up: Vec3::Z,
                        scale: 1.,
                        ..Jet::default()
                    },
                    t,
                );
            }
            field
        };
        let far = coast(2.);
        let close = coast(0.);
        let mut delta = 0.;
        let mut mass = 0.;
        for (a, b) in far.field.cells.iter().zip(&close.field.cells) {
            delta += (a.dye - b.dye).abs();
            mass += a.dye;
        }
        eprintln!(
            "coasting through a plume, displaced density fraction {}",
            delta / mass
        );
        assert!(delta > 0.0001 * mass);
    }

    #[test]
    fn skipping_views_during_a_crossing_preserves_the_air_and_suspended_smoke() {
        let run = |draw_every| {
            let mut smoke = Smoke::new(Vec3::ZERO);
            let mut view = test_frame();
            let mut cards = Vec::with_capacity(PUFFS);
            let allocs = allocation_counter::measure(|| {
                for step in 0..=1750 {
                    view.time = step as f32 * 0.002;
                    let x = (view.time - 2.85) * 2.4;
                    view.body = glam::Mat4::from_translation(vec3(x, 0.11, 1.57));
                    let jet = Jet::from_view(&view);
                    smoke.drive(clock(view.time), || jet);
                    if step % draw_every == 0 || step == 1750 {
                        cards.clear();
                        // Camera interpolation can lag the last pilot tick.
                        view.time = (view.time - 0.002).max(0.);
                        smoke.draw(jet, &view, &mut cards);
                    }
                }
            });
            assert_eq!(allocs.count_total, 0);
            smoke
        };
        let frequent = run(8);
        let sparse = run(39);
        let delta: f32 = frequent
            .field
            .cells
            .iter()
            .zip(&sparse.field.cells)
            .map(|(a, b)| (a.dye - b.dye).abs())
            .sum();
        eprintln!("smoke at 3.5 s, sum of density differences {delta}");
        assert!(frequent.field.cells.iter().any(|c| c.dye > 0.12));
        assert!(frequent.bend != Bend::default());
        assert!(frequent.field.cells == sparse.field.cells);
        assert!(frequent.bend == sparse.bend);
    }

    #[test]
    fn rewinding_a_smoke_trail_restores_the_same_density() {
        let mut field = Smoke::new(Vec3::ZERO);
        let at = |field: &mut Smoke, t| {
            field.advance(
                Jet {
                    wind: Vec3::Y,
                    ..Jet::default()
                },
                t,
            )
        };
        for t in 0..=27 {
            at(&mut field, t);
        }
        let first = field.field.cells.clone();
        let bend = field.bend;
        assert!(bend != Bend::default());
        assert!(first.iter().any(|c| c.dye > 0.2));
        for t in 28..42 {
            at(&mut field, t);
        }
        at(&mut field, 27);
        assert!(field.field.cells == first);
        assert!(field.bend == bend);
    }

    #[test]
    fn crossing_on_opposite_sides_pushes_the_plume_in_opposite_directions() {
        let shifted = |offset| {
            let frame = View {
                body: glam::Mat4::from_translation(vec3(0.35, offset, 1.64)),
                rpm: [12_000.; 4],
                ..test_frame()
            };
            let mut field = Smoke::new(Vec3::ZERO);
            for t in 0..=240 {
                field.advance(
                    if t > 214 {
                        Jet::from_view(&frame)
                    } else {
                        Jet::default()
                    },
                    t,
                );
            }
            let mut cards = Vec::with_capacity(PUFFS);
            field.draw(Jet::default(), &View { time: 4., ..frame }, &mut cards);
            let mut moment = 0.;
            let mut mass = 0.;
            for c in cards {
                let [_, y, z, _] = c.center_radius;
                let [_, _, _, weight] = c.color;
                if (0.75..1.6).contains(&z) {
                    moment += y * weight;
                    mass += weight;
                }
            }
            moment / mass
        };
        let from_left = shifted(-0.23);
        let from_right = shifted(0.23);
        let far = shifted(2.);
        eprintln!("lateral centroids {from_left:.4} {from_right:.4} control {far:.4} m");
        assert!(from_left > far + 0.025 && from_right < far - 0.025);
        assert!((from_left + from_right - 2. * far).abs() < 0.01);
    }

    #[test]
    fn smoke_changes_course_when_the_rotors_cross_the_column() -> Result<(), &'static str> {
        let scene = Scene::at(Place::Skaret);
        let source = chimney(&scene.batch).ok_or("missing clay pot")?;
        let mut idle = Smoke::new(source);
        let mut wake = Smoke::new(source);
        let jet = Jet {
            center: source + vec3(0.44, 0., 1.62),
            up: Vec3::Z,
            scale: 1.,
            pressure: 0.91,
            ..Jet::default()
        };
        for t in 0..280 {
            idle.emit(Jet::default(), t);
            wake.emit(if t > 215 { jet } else { Jet::default() }, t);
        }
        let mut diff = 0.;
        let mut mass = 0.;
        for (a, b) in idle.field.cells.iter().zip(&wake.field.cells) {
            diff += (a.dye - b.dye).abs();
            mass += a.dye;
        }
        eprintln!(
            "chimney {source}, displaced density fraction {}",
            diff / mass
        );
        assert!(mass > 1. && diff / mass > 0.08);
        Ok(())
    }
}
