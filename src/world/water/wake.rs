//! Transient disturbances ride on the analytical tide. A 6 m square follows
//! the source on the world grid. No solver work or uploads in quiet water.
use super::{
    View,
    buoyancy::{Motions, Rims},
    crest::Crests,
    film::Film,
    tank,
};
use crate::world::mesh::mooring::{CAPACITY, Outline, Poses};
use crate::world::spray::Rebound;
use crate::world::{
    drift::{Footprint, Jet, Rotors},
    fluid::{CELLS, DT, DX, Grid, N, Timeline, material, tick as clock},
};
use frottle_flight::{Course, Mooring, Quad, Ripple, WakePatch};
use glam::{Quat, Vec2, Vec3, Vec4};
use std::sync::Arc;

const LIFE: u32 = 216;

// Convert the central pressure to the steepest flank of the rotor's
// (1-r²/R²)² dimple. A capillary length sqrt(sigma / rho g) supplies
// a pressure scale for the unresolved surface. The gain is empirical.
fn entrainment(head: f32, radius: f32) -> f32 {
    let steepness = 1.54 * (head - 0.00272).max(0.) / radius;
    let shear = (5.7 * steepness).min(1.35);
    0.052 * shear * shear
}

#[derive(Clone, Copy)]
struct Skim {
    at: Vec2,
    impulse: Vec2,
}

#[derive(Clone, Copy, Default)]
struct Load {
    props: [Option<Footprint>; 4],
    skim: Option<Skim>,
    aircraft: Vec3,
    splash: Option<crate::world::Splash>,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Surface {
    motions: Motions,
    film: Film,
    pub(super) crests: Crests,
    pub(super) rebound: Rebound,
}

pub(super) struct Wake {
    grid: Grid,
    hulls: Arc<[Outline]>,
    rims: Rims,
    fleet: Vec<Mooring>,
    tick: Option<u32>,
    pilot: Option<u32>,
    drag: Vec2,
    pending: bool,
    nodes: Vec<Ripple>,
    until: u32,
    trail: Timeline<Load, Surface>,
    pub(super) surface: Surface,
    paddles: Option<Vec2>,
    pixels: Vec<[u8; 4]>,
}

impl Wake {
    pub(super) fn new(hulls: Arc<[Outline]>) -> Self {
        Self {
            grid: Grid::new(),
            rims: Rims::new(&hulls),
            fleet: Vec::with_capacity(CAPACITY),
            hulls,
            tick: None,
            pilot: None,
            drag: Vec2::ZERO,
            pending: false,
            nodes: vec![Ripple::default(); CELLS],
            until: 0,
            trail: Timeline::new(),
            surface: Surface::default(),
            paddles: None,
            pixels: vec![[0; 4]; CELLS],
        }
    }

    #[cfg(any(test, feature = "native"))]
    pub(super) fn survey(&self) -> &Grid {
        &self.grid
    }

    #[cfg(any(test, feature = "native"))]
    pub(super) fn marks(&self) -> &[f32] {
        self.surface.film.heights()
    }

    #[cfg(any(test, feature = "native"))]
    pub(super) fn foam_offsets(&self) -> &[material::Map; 2] {
        self.surface.film.foam.offsets()
    }

    pub(super) fn set_paddles(&mut self, centre: Option<Vec2>) {
        self.paddles = centre;
        self.tick = None;
        self.pilot = None;
    }

    fn restore(&mut self, course: Course<'_>, level: f32, tick: u32) -> bool {
        let Some((base, until, surface)) = self.trail.restore(&mut self.grid, tick) else {
            return false;
        };
        self.until = until;
        self.surface = surface;
        if until > base {
            boundaries(&mut self.grid, course, level, &self.hulls);
            self.rims.locate(&self.grid);
        }
        for t in (base..tick).map(|n| n + 1) {
            self.step(course, level, t, self.trail.input(t));
        }
        true
    }

    fn step(&mut self, course: Course<'_>, level: f32, tick: u32, load: Load) {
        let previous = (tick - 1) as f32 * DT;
        let now = tick as f32 * DT;
        let impact = load.splash.and_then(|s| s.strike(previous, now));
        if let Some(point) = self
            .paddles
            .or_else(|| impact.map(|i| i.0.truncate()))
            .or_else(|| load.skim.map(|s| s.at))
            .or_else(|| load.props.iter().flatten().next().map(|j| j.at))
        {
            let delta = (point - self.grid.origin) - DX * (N as f32 * 0.5);
            let reset = tick >= self.until || delta.length_squared() > 25.;
            if reset || delta.abs().max_element() > 1.1 {
                let centre = if reset {
                    self.surface = Surface::default();
                    point
                } else {
                    point - delta + self.surface.film.scroll(delta)
                };
                self.grid.move_to(centre, reset);
                boundaries(&mut self.grid, course, level, &self.hulls);
                self.rims.locate(&self.grid);
            }
            self.until = tick.saturating_add(LIFE);
        }
        if self.until > tick {
            if self.paddles.is_some() {
                tank::drive(&mut self.grid, tick);
            }
            for (i, prop) in load.props.into_iter().enumerate() {
                let Some(Footprint { at, radius, head }) = prop else {
                    continue;
                };
                // Slow, uncorrelated load fluctuations stand in for the
                // unresolved rotor jets. Air entrainment rises with shear.
                let phase = i as f32 * 2.4;
                let t = tick as f32 * DT;
                let flutter = 1. + 0.21 * (31. * t + phase).sin() + 0.15 * (49. * t - phase).sin();
                let pressure = head * flutter;
                self.grid
                    .press(at, radius, pressure, entrainment(pressure, radius));
            }
            if let Some(skim) = load.skim {
                self.grid.drag(skim.at, skim.impulse);
            }
            if let Some(splash) = load.splash {
                splash.enter(previous, now, &mut self.grid);
                splash.reentry(previous, now, |at, speed| {
                    let strength = (speed * 0.45).min(1.25) * splash.scale();
                    self.grid.press(
                        at,
                        0.067 + strength * 0.025,
                        strength * 0.016,
                        strength * 0.128,
                    );
                });
            }
            let centre = self.grid.origin + 0.5 * N as f32 * DX;
            let current = course.water.map_or(Vec2::ZERO, |w| {
                let [u, v, _] = w.sample(centre.x, centre.y, now).velocity_mps;
                Vec2::new(u, v).clamp_length_max(0.76)
            });
            self.surface
                .crests
                .step(&mut self.grid, course.water, tick, current);
            if let Some(splash) = load.splash {
                if impact.is_some() {
                    self.surface.rebound = Rebound::default();
                }
                self.surface
                    .rebound
                    .observe(splash, now, &self.grid, course.water);
            }
            self.surface.film.foam.advect(&self.grid, tick);
            self.rims.step(&mut self.grid, &mut self.surface.motions);
            self.surface
                .film
                .advance(&self.grid, course.water, level, now);
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Time is the finite nonnegative flight clock"
    )]
    fn advance(
        &mut self,
        view: &Rotors,
        jet: Jet,
        course: Course<'_>,
        level: f32,
        skim: Option<Skim>,
    ) -> bool {
        let tick = clock(view.time);
        let previous = self.tick.replace(tick);
        if previous == Some(tick) {
            return false;
        }
        if previous.is_some_and(|old| tick < old)
            && self.restore(course, level, tick)
            && (self.until > tick || view.splash.is_none())
        {
            return true;
        }
        let start = match previous {
            Some(old) if tick >= old && tick - old <= 12 => old,
            _ => {
                self.until = 0;
                self.surface = Surface::default();
                // A stand-alone gallery frame can already be in the first
                // quarter second of a real impact.
                let age = view.splash.map_or(0., |s| s.parameters(view.time)[0][3]);
                let base = if age > 0. {
                    tick.saturating_sub((age * 60.) as u32 + 1)
                } else {
                    tick
                };
                self.trail.begin(base);
                base
            }
        };
        let latest = jet.water_load(view, course, level);
        let earlier = self.trail.input(start).props;
        for t in (start..tick).map(|n| n + 1) {
            let blend = (t - start) as f32 / (tick - start) as f32;
            let mut props = latest;
            for (now, before) in props.iter_mut().zip(earlier) {
                if let (Some(b), Some(a)) = (now, before)
                    && a.at.distance_squared(b.at) < 4.
                {
                    b.at = a.at.lerp(b.at, blend);
                    b.radius = a.radius + blend * (b.radius - a.radius);
                    b.head = a.head + blend * (b.head - a.head);
                }
            }
            let input = Load {
                props,
                skim: if t == tick { skim } else { None },
                aircraft: jet.center,
                splash: view.splash,
            };
            self.step(course, level, t, input);
            self.trail
                .record(t, input, &self.grid, self.until, self.surface);
        }
        true
    }

    /// Consume the authoritative rotor state on the first flight tick of
    /// each water step. Repeated samples by the pilot, eye and microphone
    /// only borrow the result. A skipped draw cannot skip an impulse.
    pub(super) fn contact(
        &mut self,
        quad: &Quad,
        splash: Option<crate::world::Splash>,
        course: Course<'_>,
        level: f32,
    ) -> Option<(WakePatch<'_>, &[Mooring])> {
        let tick = clock(quad.elapsed_s());
        if !quad.crashed() {
            self.drag = Vec2::ZERO;
        }
        if self.pilot != Some(tick) {
            // Sum the 8 or 9 flight steps between surface updates exactly
            // once. Rewinds restore the accumulated load from the log.
            let drag = Vec3::from_array(quad.water_drag_ns()).truncate();
            let impulse = drag - self.drag;
            self.drag = drag;
            let skim = (self.pilot.is_some_and(|t| t.checked_add(1) == Some(tick))
                && impulse.length_squared() > 0.0004_f32.powi(2))
            .then(|| Skim {
                at: Vec3::from_array(quad.position_m()).truncate()
                    - Vec3::from_array(quad.velocity_mps()).truncate() * (0.5 * DT),
                // Deep below the hull, momentum stirs the subsurface.
                impulse: impulse * ((quad.position_m()[2] - level + 0.45) / 0.30).clamp(0., 1.),
            })
            .filter(|s| s.impulse != Vec2::ZERO);
            let rotors = Rotors::flying(quad, splash);
            let jet = Jet::from_rotors(&rotors, quad.wind_mps());
            self.advance(&rotors, jet, course, level, skim);
            self.pilot = Some(tick);
            self.pending = self.until > tick;
            if self.pending {
                let weight = self.weight(tick);
                self.grid.sample_wake(&mut self.nodes, weight);
                self.follow(course);
            }
        }
        if self.until <= tick {
            return None;
        }
        let patch = WakePatch::new(
            &self.nodes,
            N,
            self.grid.origin.into(),
            DX,
            tick as f32 * DT,
        )?;
        Some((patch, &self.fleet))
    }

    fn follow(&mut self, course: Course<'_>) {
        self.fleet.clear();
        let Some(sea) = course.water else { return };
        let tick = self.tick.unwrap_or_default();
        let weight = self.weight(tick);
        for (&hull, motion) in sea.moorings().iter().zip(self.surface.motions) {
            self.fleet
                .push(motion.driven(hull, tick as f32 * DT, weight));
        }
    }

    pub(super) fn correct(&self, poses: &mut Poses, time: f32) {
        for (hull, [pivot, tilt]) in self.fleet.iter().zip(poses.iter_mut().skip(1)) {
            let base = ([pivot[0], pivot[1], pivot[2]], [tilt[0], tilt[1]]);
            let ([_, _, z], [x, y]) = hull.correct(base, time);
            pivot[2] = z;
            tilt[0] = x;
            tilt[1] = y;
        }
    }

    pub(super) fn trail(&self, view: &View, mut release: impl FnMut(u32, Vec3, f32)) {
        let Some(splash) = view.splash else {
            return;
        };
        let t = self.tick.unwrap_or_default();
        for tick in t.saturating_sub(47)..=t {
            let input = self.trail.input(tick);
            let at = tick as f32 * DT;
            if input.splash == Some(splash) && at <= view.time {
                release(tick, input.aircraft, view.time - at);
            }
        }
    }

    pub(super) fn immersion<'a>(
        &'a self,
        mut field: frottle_flight::WaterField<'a>,
        view: &View,
    ) -> [f32; 4] {
        let t = self.tick.unwrap_or_default();
        if self.until > t
            && self.pilot == Some(t)
            && let Some(patch) =
                WakePatch::new(&self.nodes, N, self.grid.origin.into(), DX, t as f32 * DT)
        {
            field = field.with_wake(patch);
        }
        let wave = field.sample(view.eye.x, view.eye.y, view.time);
        if wave.depth_m > 0. && view.eye.z < wave.height_m {
            [
                wave.height_m - view.eye.z,
                wave.depth_m,
                wave.slope[0],
                wave.slope[1],
            ]
        } else {
            [0.; 4]
        }
    }

    fn weight(&self, tick: u32) -> f32 {
        (self.until.saturating_sub(tick) as f32 / 30.).min(1.)
    }

    fn present(&mut self, view: &View, jet: Jet, course: Course<'_>, level: f32) -> bool {
        // The camera interpolates up to one 2 ms flight tick behind the
        // pilot. Never rewind the solver for this sub-frame difference.
        if self
            .pilot
            .is_some_and(|t| t.abs_diff(clock(view.time)) <= 1)
        {
            return std::mem::take(&mut self.pending);
        }
        self.pilot = None;
        let changed = self.advance(&view.into(), jet, course, level, None);
        if changed && self.until > self.tick.unwrap_or_default() {
            self.follow(course);
        }
        changed
    }

    pub(super) fn update(
        &mut self,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        view: &View,
        jet: Jet,
        course: Course<'_>,
        level: f32,
    ) -> [f32; 4] {
        let changed = self.present(view, jet, course, level);
        let weight = self.weight(self.tick.unwrap_or_default());
        if weight == 0. {
            return [0.; 4];
        }
        if changed {
            self.encode();
            let write = |x, n, rows, data: &[[u8; 4]]| {
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x, y: 2052, z: 0 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytemuck::cast_slice(data),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(n * 4),
                        rows_per_image: None,
                    },
                    crate::world::extent([n, rows, 1]),
                )
            };
            let n = u32::try_from(N).unwrap_or_default();
            let side = u32::try_from(material::SIDE).unwrap_or_default();
            write(0, n, n, &self.pixels);
            write(n, side, 3 * side, &self.surface.film.pixels());
        }
        let p = self.grid.origin;
        [p.x, p.y, DX.recip(), weight]
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "One-cell ghost ring around the central difference stencil"
    )]
    fn encode(&mut self) {
        let cells = &self.grid.cells;
        for (i, pixel) in self.pixels.iter_mut().enumerate() {
            if !self.grid.open[i] {
                *pixel = if let Some([a, b]) = self.grid.bank(i) {
                    let head = 0.5 * (cells[a].head + cells[b].head);
                    let foam = 0.5 * (cells[a].dye + cells[b].dye);
                    wake_pixel(0., 0., head, foam)
                } else {
                    [128, 128, 128, 0]
                };
                continue;
            }
            let h = cells[i].head;
            let elevation = |j: usize| if self.grid.open[j] { cells[j].head } else { h };
            let dx = (elevation(i + 1) - elevation(i - 1)) / (2. * DX);
            let dy = (elevation(i + N) - elevation(i - N)) / (2. * DX);
            *pixel = wake_pixel(dx * 2., dy * 2., h, cells[i].dye);
        }
    }
}

// Pack directly in byte units. The first three channels are centred at
// 128, the last spans the full unsigned range. The cast saturates at both ends.
fn wake_pixel(x: f32, y: f32, head: f32, foam: f32) -> [u8; 4] {
    const OFFSET: Vec4 = Vec4::new(128., 128., 128., 0.);
    const SCALE: Vec4 = Vec4::new(127., 127., 127. / Ripple::LIMIT_M, 255.);
    (OFFSET + SCALE * Vec4::new(x, y, head, foam))
        .round()
        .as_u8vec4()
        .to_array()
}

pub(super) fn boundaries(grid: &mut Grid, course: Course<'_>, level: f32, hulls: &[Outline]) {
    if let Some(terrain) = course.terrain {
        for i in 0..CELLS {
            let p = grid.position(i);
            if let Some(open) = grid.open.get_mut(i) {
                *open &= terrain.sample(p.x, p.y).0 < level;
            }
        }
    }
    let origin = grid.origin;
    let end = origin + N as f32 * DX;
    for hull in hulls {
        hull.stamp(origin, DX, [N, N], 0., |i| {
            if let Some(cell) = grid.open.get_mut(i) {
                *cell = false;
            }
        });
    }
    course.visit_fixtures(origin.extend(level).into(), end.extend(level).into(), |f| {
        if f.mooring()
            .and_then(|i| hulls.get(usize::from(i)))
            .is_some_and(Outline::valid)
        {
            return;
        }
        let bounds = f.bounds();
        let uv = |xyz| (Vec3::from_array(xyz).truncate() - origin) / DX;
        let lo = uv(bounds.min).floor().max(Vec2::ONE).as_uvec2();
        let hi = uv(bounds.max)
            .ceil()
            .min(Vec2::splat(N as f32 - 2.))
            .as_uvec2();
        let (p, size, rotation, round) = f.pose();
        let half = Vec3::from_array(size) * 0.5;
        let inverse = Quat::from_array(rotation).conjugate();
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let i = y as usize * N + x as usize;
                let local = inverse * (grid.position(i).extend(level) - Vec3::from_array(p));
                let inside = if round {
                    local.truncate().length_squared() <= half.x * half.x
                } else {
                    local.truncate().abs().cmple(half.truncate()).all()
                };
                if inside
                    && local.z.abs() <= half.z
                    && let Some(open) = grid.open.get_mut(i)
                {
                    *open = false;
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Place, Splash, TestSite};
    use frottle_flight::{Fixture, WaterCell, WaterField};
    use glam::Mat4;

    #[test]
    fn wake_bytes_preserve_unorm_rounding_at_every_transition() {
        use crate::world::surfaces::unorm;
        let signed = |x: f32| unorm((128. + 127. * x) / 255.);
        for n in 0..255 {
            let threshold = n as f32 + 0.5;
            let t = (threshold - 128.) / 127.;
            for adjust in [f32::next_down, std::convert::identity, f32::next_up] {
                let x = adjust(t);
                let y = adjust(-t);
                let h = adjust(t * Ripple::LIMIT_M);
                let foam = adjust(threshold / 255.);
                assert_eq!(
                    wake_pixel(x, y, h, foam),
                    [
                        signed(x),
                        signed(y),
                        signed(h / Ripple::LIMIT_M),
                        unorm(foam)
                    ]
                );
            }
        }
        assert_eq!(wake_pixel(-2., 2., 0., 1.5), [0, 255, 128, 255]);
    }

    fn view(tick: u32, x: f32, rpm: f32) -> View {
        View {
            drone: Default::default(),
            showcase: false,
            fpv: false,
            vp: Mat4::IDENTITY,
            eye: Vec3::Y,
            body: Mat4::from_translation(Vec3::new(x, 0., 0.22)),
            time: (tick as f32 + 0.001) * DT,
            rpm: [rpm; 4],
            airflow: [0.; 3],
            wind: [0.; 2],
            phase: None,
            splash: None,
        }
    }

    fn trace(wake: &mut Wake, course: Course<'_>, view: &View) -> bool {
        wake.advance(&view.into(), Jet::from_view(view), course, 0., None)
    }

    fn pond(cells: &[WaterCell]) -> Course<'_> {
        Course {
            water: WaterField::new(cells, 2, 8., 0.),
            sea: true,
            ..Default::default()
        }
    }

    #[test]
    #[ignore = "CPU only. Use --test-threads=1 and keep the Metal measurements separate"]
    fn fluid_cost() -> Result<(), &'static str> {
        use crate::world::fluid::Medium;
        use std::{hint::black_box, time::Instant};
        const COUNT: usize = 1800;
        fn report(label: &str, values: &mut [u64]) {
            values.sort_unstable();
            let mean = values.iter().sum::<u64>() as f64 / COUNT as f64;
            let peak = values.last().copied().unwrap_or_default();
            let high = values
                .get(COUNT * 95 / 100 - 1)
                .copied()
                .unwrap_or_default();
            eprintln!(
                "{label:<25} mean {:7.2} µs p95 {:7.2} µs max {:7.2} µs",
                mean / 1e3,
                high as f64 / 1e3,
                peak as f64 / 1e3
            );
        }

        let site = TestSite::for_place(Place::Skaret);
        let course = site.course();
        let mut wake = Wake::new(site.site.fleet.outlines.clone());
        let mark = Vec2::new(-52., -23.);
        let mut physics = Vec::with_capacity(COUNT);
        let mut fleet = Vec::with_capacity(COUNT);
        let mut sample = Vec::with_capacity(COUNT);
        let mut transfer = Vec::with_capacity(COUNT);
        for tick in 0..=u32::try_from(COUNT).map_err(|_| "steps")? {
            let mut frame = view(tick, 0., 10_760.);
            let offset = Vec2::new(1.7 * frame.time.sin(), -0.78);
            frame.body = Mat4::from_translation((mark + offset).extend(0.15));
            let start = Instant::now();
            trace(&mut wake, course, &frame);
            let afloat = Instant::now();
            wake.follow(course);
            let gather = Instant::now();
            wake.grid.sample_wake(black_box(&mut wake.nodes), 1.);
            let ready = Instant::now();
            wake.encode();
            black_box(&wake.pixels);
            black_box(wake.surface.film.pixels());
            let finish = Instant::now();
            if tick > 0 {
                let ns = |dt: std::time::Duration| u64::try_from(dt.as_nanos()).unwrap_or_default();
                physics.push(ns(afloat - start));
                fleet.push(ns(gather - afloat));
                sample.push(ns(ready - gather));
                transfer.push(ns(finish - ready));
            }
        }
        report("Rotors, water and hulls", &mut physics);
        report("Publish hull motion", &mut fleet);
        report("Flight samples", &mut sample);
        report("Pixel packing", &mut transfer);
        for medium in [Medium::Water, Medium::Smoke] {
            let mut grid = Grid::new();
            let mut times = Vec::with_capacity(COUNT);
            for _ in 0..COUNT {
                grid.press(Vec2::splat(2.5), 0.21, 0.013, 0.07);
                let before = Instant::now();
                grid.step(medium, Vec2::new(0.071, 0.046));
                black_box(&grid.cells);
                times.push(u64::try_from(before.elapsed().as_nanos()).map_err(|_| "tick")?);
            }
            report(
                if medium == Medium::Water {
                    "Water kernel alone"
                } else {
                    "Smoke kernel alone"
                },
                &mut times,
            );
        }
        Ok(())
    }

    #[test]
    fn lens_and_trapped_air_follow_the_flown_path_through_immersion() -> Result<(), &'static str> {
        use frottle_flight::{Body, Input, Tune};
        let cells = [WaterCell {
            depth_m: 2.,
            ..WaterCell::default()
        }; 4];
        let base = pond(&cells);
        let sea = base.water.ok_or("sea")?;
        let body = Body::new([0., 0., 0.051], [1.71, 0., -1.02]).ok_or("body")?;
        let mut wake = Wake::new(Arc::default());
        let mut quad = Quad::from_body(body);
        let mut camera = view(0, 0., 0.);
        let tune = Tune::default();
        let mut anchors = [Vec3::ZERO; 61];
        let mut observed = None;
        let mut submerged = 0;
        for _ in 0..=500 {
            let time = quad.elapsed_s();
            let step = clock(time);
            camera.time = time;
            camera.eye = Vec3::from_array(quad.position_m());
            if observed != Some(step) {
                *anchors.get_mut(step as usize).ok_or("clock")? = camera.eye;
                observed = Some(step);
            }
            let mut field = sea;
            if let Some((patch, _)) = wake.contact(&quad, camera.splash, base, 0.) {
                field = sea.with_wake(patch);
            }
            let lens = field.sample(camera.eye.x, camera.eye.y, time);
            let above = lens.height_m - camera.eye.z;
            let mut course = base;
            course.water = Some(field);
            quad.step_in(Input::default(), &tune, course);
            if camera.splash.is_none() {
                camera.splash = Splash::from_contact(&quad, field);
            }
            let [depth, ..] = wake.immersion(sea, &camera);
            assert!((depth - above.max(0.)).abs() < 1e-5);
            submerged += usize::from(depth > 0.);
        }
        let mut emitted = 0;
        wake.trail(&camera, |step, origin, age| {
            assert_eq!(anchors.get(step as usize), Some(&origin));
            assert!((0.0..0.8).contains(&age));
            emitted += 1;
        });
        assert!(submerged > 350);
        assert_eq!(emitted, 48);
        camera.splash = None;
        wake.trail(&camera, |_, _, _| emitted += 1);
        assert_eq!(emitted, 48, "stale air after respawn");
        Ok(())
    }

    #[test]
    fn skimming_crosses_both_clocks_once_and_replays_the_same_trail() -> Result<(), &'static str> {
        use frottle_flight::{Body, Input, Tune};
        let cells = [WaterCell {
            depth_m: 2.,
            ..WaterCell::default()
        }; 4];
        let base = pond(&cells);
        let tune = Tune::default();
        let body = Body::new([0., 0., 0.043], [3., 0., -0.2]).ok_or("body")?;
        let mut wake = Wake::new(Arc::default());
        let run = |wake: &mut Wake| {
            let mut quad = Quad::from_body(body);
            for _ in 0..125 {
                // Three observers see the same surface. Keep spray and
                // rotor forcing off to isolate the horizontal response.
                for _ in 0..3 {
                    wake.contact(&quad, None, base, 0.);
                }
                quad.step_in(Input::default(), &tune, base);
            }
            wake.contact(&quad, None, base, 0.);
            let impulse = (1..=15)
                .filter_map(|t| wake.trail.input(t).skim)
                .map(|s| s.impulse)
                .sum::<Vec2>();
            let lost = Vec3::from_array(quad.water_drag_ns()).truncate();
            assert!(
                lost.x > 0.15 && lost.distance(impulse) < 1e-5,
                "{lost} vs {impulse}"
            );
            assert!(wake.grid.cells.iter().any(|c| c.dye > 0.001));
            assert!(wake.grid.cells.iter().any(|c| c.head > 0.0001));
            eprintln!("Skim at 250 ms, drag {lost} N·s, transferred {impulse} N·s");
            quad
        };
        let quad = run(&mut wake);
        let first = wake.grid.cells.clone();
        let repeat = run(&mut wake);
        assert!(first == wake.grid.cells);
        assert_eq!(repeat.position_m(), quad.position_m());
        Ok(())
    }

    #[test]
    fn the_pilot_drives_the_wake_even_when_draws_are_skipped() -> Result<(), &'static str> {
        use frottle_flight::{Input, Tune};
        let cells = [WaterCell {
            depth_m: 2.,
            ..WaterCell::default()
        }; 4];
        let base = pond(&cells);
        let sea = base.water.ok_or("water")?;
        let tune = Tune::default();
        let launch = Quad::new([0., 0., 0.27], 0.);
        let run = |draw: usize, coupled: bool| {
            let mut wake = Wake::new(Arc::default());
            let mut quad = launch;
            let mut splash = None;
            let mut measured = (0, 0., 0.);
            let mut gap = 0_f32;
            let allocs = allocation_counter::measure(|| {
                for step in 0..490 {
                    let patch = wake.contact(&quad, splash, base, 0.);
                    let mut course = base;
                    if coupled && let Some((local, _)) = patch {
                        course.water = Some(sea.with_wake(local));
                    }
                    if !quad.crashed() {
                        let time = quad.elapsed_s();
                        let difference = course.at_time(time).height(quad.position_m())
                            - base.at_time(time).height(quad.position_m());
                        gap = gap.max(difference.abs());
                    }
                    quad.step_in(
                        Input {
                            throttle: 0.14,
                            ..Input::default()
                        },
                        &tune,
                        course,
                    );
                    if splash.is_none() && quad.water_impact_mps() > 0. {
                        splash = Splash::from_contact(&quad, course.water.unwrap_or(sea));
                        measured = (step, quad.water_impact_mps(), gap);
                    }
                    if step % draw == 0 {
                        let mut v = view(0, 0., 0.);
                        v.time = (quad.elapsed_s() - 0.002).max(0.);
                        let jet = Jet::from_view(&v);
                        if wake.present(&v, jet, base, 0.) {
                            wake.encode();
                            assert!(!wake.present(&v, jet, base, 0.));
                        }
                    }
                }
            });
            assert_eq!(allocs.count_total, 0);
            (measured, quad.position_m(), wake)
        };
        let (a, end, live) = run(8, true);
        let (b, sparse, offscreen) = run(39, true);
        let (dry, _, _) = run(8, false);
        eprintln!("flight wake (tick, speed, gap) {a:?}, no local response {dry:?}");
        assert_eq!(a, b);
        assert_eq!(end, sparse);
        assert!(a.1 > 0.65 && a.2 > 0.0001 && (a.1 - dry.1).abs() > 1e-5);
        assert!(live.grid.cells == offscreen.grid.cells);
        assert!(live.surface.rebound == offscreen.surface.rebound);
        assert!(live.grid.cells.iter().any(|c| c.dye > 0.05));
        Ok(())
    }

    #[test]
    fn tracking_a_buoy_for_longer_than_the_history_reuses_the_allocated_planes() {
        let site = TestSite::for_place(Place::Skaret);
        let mut wake = Wake::new(site.site.fleet.outlines.clone());
        let course = site.course();
        let advance = |wake: &mut Wake, t| {
            let mut eye = view(t, 0., 21300.);
            eye.body = Mat4::from_translation(Vec3::new(
                -52. + 1.8 * (t as f32 * 0.024).sin(),
                -23.7,
                0.22,
            ));
            trace(wake, course, &eye);
            wake.encode();
        };
        let allocs = allocation_counter::measure(|| {
            for t in 0..=615 {
                advance(&mut wake, t);
            }
        });
        assert_eq!(allocs.count_total, 0);
        let end = wake.pixels.clone();
        let crests = wake.surface.crests;
        let film = wake.surface.film;
        assert!(end.iter().any(|p| p[3] > 0));
        advance(&mut wake, 143);
        for t in 144..=615 {
            advance(&mut wake, t);
        }
        assert!(wake.pixels == end);
        assert!(crests == wake.surface.crests);
        assert!(film == wake.surface.film);
    }

    #[test]
    #[expect(clippy::indexing_slicing, reason = "Two test piers inside the grid")]
    fn a_rising_wall_contact_does_not_interpolate_towards_still_water() -> Result<(), &'static str>
    {
        let mut wake = Wake::new(Arc::default());
        let pool = &mut wake.grid;
        pool.move_to(Vec2::ZERO, true);
        let edge = (N + 1) * (N / 2);
        // Flat raised water on one side of a thick post. Two cells
        // inside the wet face the level must still vanish.
        for y in 1..N - 1 {
            for x in 1..N - 1 {
                let i = y * N + x;
                if x < N / 2 {
                    pool.cells[i].head = 0.023;
                    pool.cells[i].dye = 0.38;
                } else if x < N / 2 + 3 {
                    pool.open[i] = false;
                }
            }
        }
        pool.cells[edge - 2].velocity.x = 0.064;
        pool.sample_wake(&mut wake.nodes, 1.);
        let patch = WakePatch::new(&wake.nodes, N, pool.origin.into(), DX, 0.).ok_or("tile")?;
        let cells = [WaterCell {
            depth_m: 2.,
            ..Default::default()
        }; 4];
        let sea = pond(&cells).water.ok_or("sea")?.with_wake(patch);
        let dt = DT * 0.75;
        let expected = 0.023 + dt * (0.17 + 0.023) * 0.064 / DX;
        let surface = sea.sample(-0.5 * DX, 0., dt);
        eprintln!(
            "wall gauge {:.6} m, expected {expected:.6} m",
            surface.height_m
        );
        assert!((surface.height_m - expected).abs() < 1e-6);
        assert!(surface.slope[0].abs() < 1e-5);
        assert_eq!(sea.sample(2.5 * DX, 0., dt).height_m, 0.);
        wake.encode();
        assert_eq!(wake.pixels[edge][2..], wake.pixels[edge - 1][2..]);
        assert_eq!(wake.pixels[edge + 1], [128, 128, 128, 0]);
        assert_eq!(wake.grid.cells[edge].head, 0.);
        Ok(())
    }

    #[test]
    fn only_a_steep_rotor_dimple_entrains_significant_air() {
        let water = [WaterCell {
            depth_m: 2.,
            ..Default::default()
        }; 4];
        let sea = pond(&water);
        let mut wake = Wake::new(Arc::default());
        let mut trial = |height, rpm| {
            wake.tick = None;
            for t in 0..=60 {
                let mut v = view(t, 0., rpm);
                v.body.w_axis.z = height;
                trace(&mut wake, sea, &v);
            }
            let cells = &wake.grid.cells;
            let peak = cells.iter().map(|c| -c.head).fold(0., f32::max);
            let area = cells.iter().map(|c| c.dye).sum::<f32>() * DX * DX;
            eprintln!("altitude={height:.2} m rpm={rpm:.0} pit={peak:.6} m tracer={area:.7} m²");
            (peak, area)
        };
        let high = trial(0.65, 10760.);
        let hover = trial(0.22, 10760.);
        let low = trial(0.11, 10760.);
        let burst = trial(0.11, 21000.);
        assert!(high.0 > 0. && high.0 < hover.0 && hover.0 < low.0 && low.0 < burst.0);
        // Model criterion. Hover should displace water well before there
        // is enough air to whiten a whole patch the size of the aircraft.
        assert!(high.1 < 0.0001 && hover.1 < 0.018);
        assert!(high.1 < hover.1 && hover.1 < low.1 && low.1 < burst.1);
    }

    #[test]
    fn each_rotor_loads_its_own_patch_and_a_deck_can_shield_just_one_side()
    -> Result<(), &'static str> {
        let water = [WaterCell {
            depth_m: 2.,
            ..Default::default()
        }; 4];
        let sea = pond(&water);
        let mut frame = view(60, 0., 10_760.);
        let from = |v: &View, course| Jet::from_view(v).water_load(&v.into(), course, 0.);
        let loads = from(&frame, sea);
        let mut force = 0.;
        for (jet, hub) in loads.into_iter().zip(frame.drone.motor_centres_m()) {
            let footprint = jet.ok_or("unloaded rotor")?;
            assert!(footprint.at.distance(Vec3::from_array(hub).truncate()) < 1e-4);
            // Integrate the actual pressure over a discrete tank, independent
            // of the normalisation in the jet model.
            let mut column = 0.;
            for y in -8..=8 {
                for x in -8..=8 {
                    let delta = DX * Vec2::new(x as f32, y as f32) - footprint.at;
                    let shape = (1. - delta.length_squared() / footprint.radius.powi(2)).max(0.);
                    column += shape * shape * footprint.head;
                }
            }
            force += column * DX * DX * 9810.;
        }
        let weight = frame.drone.mass_kg() * 9.81;
        eprintln!("hover weight {weight:.3} N, surface load {force:.3} N after jet spread");
        assert!((0.82 * weight..0.97 * weight).contains(&force));

        let parts = [Fixture::new(
            [0., 0.25, 0.11],
            [1., 0.5, 0.02],
            Quat::IDENTITY.into(),
            false,
        )
        .ok_or("half deck")?];
        let shield = Course {
            parts: &parts,
            ..sea
        };
        assert_eq!(
            from(&frame, shield).map(|p| p.is_some()),
            [false, true, false, true]
        );
        let discs = |frame: &View| Jet::from_view(frame).rings(frame, shield, 0.);
        assert_eq!(discs(&frame).map(|p| p[3] > 0.), [false, true, false, true]);
        frame.rpm = [0.; 4];
        assert_eq!(discs(&frame), [[0.; 4]; 4]);
        frame.rpm = [0., 20_000., 0., 10_000.];
        let [None, Some(full), None, Some(half)] = from(&frame, sea) else {
            return Err("rotors");
        };
        assert!((full.head - 4. * half.head).abs() < 1e-5);
        Ok(())
    }

    #[test]
    fn only_a_powered_jet_with_a_clear_path_can_load_the_surface() -> Result<(), &'static str> {
        let cells = [WaterCell {
            depth_m: 2.,
            ..Default::default()
        }; 4];
        let sea = pond(&cells);
        let plank = Fixture::new([0., 0., 0.11], [1., 1., 0.02], Quat::IDENTITY.into(), false)
            .ok_or("deck")?;
        let parts = [plank];
        let bridge = Course {
            parts: &parts,
            ..sea
        };
        let mut wake = Wake::new(Arc::default());
        for t in 0..12 {
            trace(&mut wake, bridge, &view(t, 0., 21000.));
        }
        trace(&mut wake, sea, &view(12, 0., 0.));
        assert_eq!(wake.until, 0);
        trace(&mut wake, sea, &view(13, 0., 21000.));
        assert!(wake.grid.cells.iter().any(|c| c.head < 0. && c.dye > 0.));
        for t in 14..=13 + LIFE {
            trace(&mut wake, sea, &view(t, 0., 0.));
        }
        assert_eq!(Some(wake.until), wake.tick);
        trace(&mut wake, sea, &view(14 + LIFE, 8., 21000.));
        let mut fresh = Wake::new(Arc::default());
        trace(&mut fresh, sea, &view(13 + LIFE, 8., 0.));
        trace(&mut fresh, sea, &view(14 + LIFE, 8., 21000.));
        assert!(fresh.grid.cells == wake.grid.cells);
        Ok(())
    }

    #[test]
    fn pausing_rewinding_and_crossing_a_grid_boundary_preserve_the_wake() {
        let cells = [WaterCell {
            depth_m: 2.,
            current_mps: [0.17, 0.07],
            ..Default::default()
        }; 4];
        let course = pond(&cells);
        let mut wake = Wake::new(Arc::default());
        let sample = |wake: &mut Wake, t| trace(wake, course, &view(t, t as f32 * 0.042, 21300.));
        for t in 3..=5 {
            sample(&mut wake, t);
        }
        let start = wake.grid.cells.clone();
        let origin = wake.grid.origin;
        for t in 6..=67 {
            sample(&mut wake, t);
        }
        let end = wake.grid.cells.clone();
        assert_ne!(origin, wake.grid.origin);
        assert!(end.iter().any(|c| c.dye > 0.1));
        assert!(!sample(&mut wake, 67));
        assert!(end == wake.grid.cells);
        for t in 68..=100 {
            sample(&mut wake, t);
        }
        sample(&mut wake, 67);
        assert!(end == wake.grid.cells);
        sample(&mut wake, 5);
        assert!(start == wake.grid.cells && origin == wake.grid.origin);
        for t in 6..=67 {
            sample(&mut wake, t);
        }
        assert!(end == wake.grid.cells);
    }

    #[test]
    fn an_isolated_gallery_impact_agrees_with_a_running_flight() -> Result<(), &'static str> {
        let site = TestSite::for_place(Place::Skaret);
        let course = site.course();
        let event = Place::Skaret
            .shots()
            .iter()
            .find_map(|&shot| Splash::rehearsal(shot, course))
            .ok_or("impact")?;
        let mut preview = view(0, 0., 0.);
        preview.time = event.preview_time();
        preview.splash = Some(event);
        let mut gallery = Wake::new(Arc::default());
        trace(&mut gallery, course, &preview);
        assert!(gallery.grid.cells.iter().any(|c| c.dye > 0.3));
        let mut live = Wake::new(Arc::default());
        for t in 0..=gallery.tick.ok_or("tick")? {
            let mut frame = view(t, 0., 0.);
            frame.splash = Some(event);
            trace(&mut live, course, &frame);
        }
        assert!(live.grid.cells == gallery.grid.cells);
        Ok(())
    }
}
