use super::{Batch, Card, Course, Jet, LIMIT, Place, STEP, Vec3, View, vec3};
use frottle_flight::{ContactMaterial, GRAVITY};
use glam::{IVec2, Vec2};
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
struct Seed(u32);

impl Seed {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f32::from_bits(0x3f80_0000 | (self.0 >> 9)) - 1.
    }

    fn direction(&mut self) -> Vec3 {
        Vec2::from_angle(TAU * self.unit()).extend(0.)
    }
}

// One small bed of windfall under each deciduous cluster. The ground seeds
// are stable across visits and independent of scenery order or frame rate.
pub(super) struct Bough {
    center: Vec3,
    radius: f32,
    color: Vec3,
}

impl Bough {
    pub(super) fn collect(batch: &Batch) -> Vec<Self> {
        let mut boughs = batch
            .surfaces()
            .filter(|s| s.is_broadleaf())
            .map(|s| {
                let [r, g, b, _] = s.paint;
                let p = s.center;
                Self {
                    center: p,
                    radius: (s.size.min_element() * 0.5).clamp(0.13, 3.),
                    color: vec3(r, g, b),
                }
            })
            .collect::<Vec<_>>();
        boughs.sort_unstable_by(|a, b| a.center.x.total_cmp(&b.center.x));
        boughs
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Kind {
    #[default]
    Cloud,
    Mote,
    Drop,
    Leaf,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Particle {
    pub(super) kind: Kind,
    pub(super) position: Vec3,
    velocity: Vec3,
    color: Vec3,
    radius: f32,
    phase: f32,
    spin: f32,
    age: f32,
    life: f32,
    bed: u32,
}

pub(super) fn smooth(t: f32) -> f32 {
    let v = t.clamp(0., 1.);
    v * v * (3. - 2. * v)
}

fn inside_dust_volume(place: Place, p: Vec3) -> bool {
    let ([x, y, z, density], span) = place.airborne();
    density >= 0.005
        && (p - vec3(x, y, z))
            .abs()
            .cmple(Vec3::from_array(span))
            .all()
}

impl Jet {
    // Match rotor_jet in airflow.wgsl. The central stream carries loose
    // material down. At a solid surface it turns into a radial wall jet.
    pub(super) fn local(self, p: Vec3) -> (Vec3, f32) {
        if self.up.z <= 0.06 || p.z >= self.center.z || self.pressure <= 0. {
            return (Vec3::ZERO, 0.);
        }
        let offset = (p - self.center) / self.scale;
        let travel = -offset.z / self.up.z;
        let radial = (offset + self.up * travel).with_z(0.);
        let load = self.pressure * self.up.z * (1. - smooth((travel - 0.02) / 1.02));
        let reach = 1. - smooth((radial.length() - 0.13) / 0.58);
        (radial, load * reach)
    }
}

impl Particle {
    fn flutter(&mut self, jet: Jet, radial: Vec3, pressure: f32) {
        let wind = jet.wind;
        if self.velocity == Vec3::ZERO {
            // A settled leaf can be lifted again. Stagger the release so
            // leaves with different stem orientations peel away in sequence.
            let load = pressure + 0.003 * wind.length_squared();
            if load < 0.043 + 0.064 * self.phase.sin().abs() {
                self.spin *= 0.81;
                return;
            }
            let direction =
                (radial + Vec2::from_angle(self.phase).extend(0.) * 0.087).normalize_or_zero();
            let speed = (load * jet.scale).sqrt();
            self.velocity = (direction * 3.7 + Vec3::Z * 4.1) * speed + wind * 0.16;
            self.spin = 0.47;
        }
        let slip = wind - self.velocity;
        self.velocity += slip * (STEP * 3.7);
        let turn = Vec2::from_angle(self.phase).extend(0.);
        self.velocity += (turn * 5.2 + radial * (18. * pressure)) * STEP;
        // A broad leaf flutters with a much lower terminal velocity than grit.
        self.velocity.z -= (GRAVITY - 1.35 * self.phase.cos()) * STEP;
        self.velocity.z = self.velocity.z.max(-1.3 + 0.33 * self.phase.sin());
        self.spin += (1. - self.spin) * 0.23;
        self.phase += (5.4 + self.radius * 74. + pressure * 6.) * STEP;
    }

    fn step(&mut self, jet: Jet, course: Course<'_>) -> bool {
        self.age += STEP;
        let settled = self.bed != 0 && self.velocity == Vec3::ZERO;
        let reach = if settled { 10. } else { 100. };
        if self.age > self.life || self.position.distance_squared(jet.center) > reach {
            return false;
        }
        let (radial, mut pressure) = jet.local(self.position);
        if pressure > 0.001 && course.clearance(jet.center.into(), self.position.into(), 0.) < 1. {
            pressure = 0.;
        }
        match self.kind {
            Kind::Leaf => self.flutter(jet, radial, pressure),
            Kind::Drop => {
                self.velocity += (jet.wind - self.velocity) * (1.3 * STEP);
                self.velocity.z -= GRAVITY * STEP;
            }
            Kind::Cloud | Kind::Mote => {
                let t = self.phase + self.age * 5.6;
                let curl = vec3(t.cos(), t.sin(), 0.42 * (t * 1.83).sin());
                let updraft = (radial.length() - 0.21) * 8.;
                let flow =
                    jet.wind * 0.82 + (radial * 9.2 + Vec3::Z * updraft) * pressure + curl * 0.32;
                self.velocity += (flow - self.velocity) * (2.7 * STEP);
                self.velocity.z -= 0.27 * STEP;
            }
        }
        if self.velocity == Vec3::ZERO {
            return true;
        }
        let next = self.position + self.velocity * STEP;
        let hit = course.clearance(self.position.into(), next.into(), 0.);
        if hit < 1. {
            if self.kind != Kind::Leaf {
                return false;
            }
            let point = self.position.lerp(next, hit);
            let above = point + Vec3::Z * 0.005;
            if self.velocity.z < 0. && course.height(above.into()) < 0.015 {
                self.position = above;
                self.velocity = Vec3::ZERO;
            } else {
                // A vertical hit sheds lateral speed without pinning a leaf
                // to the wall for the rest of the flight.
                self.velocity = self.velocity.with_z(0.) * -0.31 - Vec3::Z * 0.48;
            }
        } else {
            self.position = next;
        }
        true
    }

    pub(super) fn bead(drop: crate::world::water::Droplet) -> Self {
        Self {
            kind: Kind::Drop,
            position: drop.point,
            velocity: drop.velocity,
            color: vec3(0.65, 0.82, 0.91),
            radius: drop.radius,
            age: drop.age,
            life: drop.life,
            ..Self::default()
        }
    }

    pub(super) fn card(mut self, view: &View, residual: f32) -> Option<Card> {
        // Draw between the previous and current positions at refresh rates
        // above 60 Hz. Never extrapolate through the next collision.
        self.position -= self.velocity * residual;
        let clip = view.vp * self.position.extend(1.);
        let distance = self.position.distance(view.eye);
        if clip.w < 0.012 || clip.x.abs().max(clip.y.abs()) > clip.w + self.radius * 2. {
            return None;
        }
        let t = self.age / self.life;
        let mut fade = smooth(self.age * 18.) * (1. - smooth((t - 0.52) * 2.09));
        fade *= 1. - smooth((distance - 4.5) / 4.5);
        let (radius, alpha) = match self.kind {
            Kind::Leaf => {
                if self.bed != 0 && self.velocity == Vec3::ZERO {
                    fade *= 1.
                        - smooth(
                            (self.position.distance(view.body.w_axis.truncate()) - 2.2) / 0.95,
                        );
                }
                (self.radius, 1.)
            }
            Kind::Cloud => {
                let r = self.radius * (0.53 + 1.62 * t);
                // Limit the projected area before a grain brushes the lens.
                fade *= smooth((distance / r - 3.) * 0.37);
                (r, 0.18 / (1. + 2.7 * t))
            }
            Kind::Drop => (self.radius, 0.54),
            Kind::Mote => (self.radius, 0.58),
        };
        if fade < 0.01 {
            return None;
        }
        let orientation = if self.kind == Kind::Leaf {
            self.spin
        } else {
            let v = view.vp * self.velocity.extend(0.);
            v.y.atan2(v.x)
        };
        Some(Card {
            center_radius: self.position.extend(radius).into(),
            color: self.color.extend(fade * alpha).into(),
            motion: [
                self.phase,
                orientation,
                self.age,
                f32::from(self.kind as u8),
            ],
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub(super) tick: u32,
    // Three recent patches in surface coordinates. Keep these in the
    // fixed-step history so rewinding restores both the dust and its source.
    pub(super) traces: [glam::Vec4; 3],
    material: [Particle; LIMIT],
    count: usize,
    seed: Seed,
    flow: f32,
}

impl Frame {
    pub(super) fn at(tick: u32) -> Self {
        Self {
            tick,
            traces: [glam::Vec4::ZERO; 3],
            material: [Particle::default(); LIMIT],
            count: 0,
            seed: Seed(0xba12_8801),
            flow: 0.,
        }
    }

    pub(super) fn active(&self) -> &[Particle] {
        self.material.get(..self.count).unwrap_or_default()
    }

    // Full pools simply leave the next grain on the ground until a slot opens.
    fn add(&mut self, p: Particle) {
        if let Some(slot) = self.material.get_mut(self.count) {
            *slot = p;
            self.count += 1;
        }
    }

    fn leaves(&mut self, jet: Jet, trees: &[Bough], course: Course<'_>) {
        let Some(terrain) = course.terrain else {
            return;
        };
        // Leave space for a fresh plume even in the middle of an orchard.
        let mut available = 56_usize.saturating_sub(
            self.active()
                .iter()
                .filter(|p| p.kind == Kind::Leaf)
                .count(),
        );
        if available == 0 {
            return;
        }
        let left = trees.partition_point(|b| b.center.x < jet.center.x - 8.);
        let right = trees.partition_point(|b| b.center.x < jet.center.x + 8.);
        for tree in trees.get(left..right).unwrap_or_default() {
            let delta = jet.center - tree.center;
            if delta.truncate().length_squared() > 64. {
                continue;
            }
            // A flying branch tip belongs to the actual crown. Neither sticks
            // nor conifers can release broad leaves in an empty part of a field.
            let tip = tree.center + delta.clamp_length_max(tree.radius);
            let (_, load) = jet.local(tip - Vec3::Z * 0.087);
            let gust = (jet.wind.length() - 1.1).max(0.) * 0.00027;
            if delta.length_squared() < 49. && self.seed.unit() < load * 0.34 + gust {
                let leaf = Particle {
                    kind: Kind::Leaf,
                    position: tip + self.seed.direction() * 0.074,
                    velocity: jet.wind * 0.38 + self.seed.direction() * 0.41 - jet.up * load,
                    color: tree.color,
                    radius: 0.033 + self.seed.unit() * 0.025,
                    phase: self.seed.unit() * TAU,
                    spin: 1.,
                    life: 7.,
                    ..Particle::default()
                };
                self.add(leaf);
                available -= 1;
                if available == 0 {
                    return;
                }
            }
        }

        // Jitter one site per patch of ground, shared by overlapping crowns.
        // Without this spacing a mature oak's hundreds of small tufts crowd
        // out the dust plume and give it more litter than a whole orchard.
        const CELL: f32 = 0.56;
        let home = (jet.center.truncate() / CELL).floor().as_ivec2();
        let trees = trees.get(left..right).unwrap_or_default();
        if trees.is_empty() {
            return;
        }
        for y in -4..=4 {
            for x in -4..=4 {
                let cell = home + IVec2::new(x, y);
                let mut rng = Seed(
                    cell.x.cast_unsigned().wrapping_mul(0x9e37_79b9)
                        ^ cell.y.cast_unsigned().wrapping_mul(0x85eb_ca6b),
                );
                let xy = (cell.as_vec2() + Vec2::new(rng.unit(), rng.unit())) * CELL;
                let bed = rng.0.max(1);
                if xy.distance_squared(jet.center.truncate()) > 4.
                    || self.active().iter().any(|p| p.bed == bed)
                {
                    continue;
                }
                let Some(tree) = trees.iter().find(|tree| {
                    let reach = tree.radius * 1.33 + 0.72;
                    tree.center.truncate().distance_squared(xy) < reach * reach
                }) else {
                    continue;
                };
                let (height, normal) = terrain.sample(xy.x, xy.y);
                if (height - jet.center.z).abs() > 2.8 || normal[2] < 0.84 {
                    continue;
                }
                let position = xy.extend(height + 0.006);
                if course.clearance(position.into(), position.into(), 0.001) < 1. {
                    continue;
                }
                self.add(Particle {
                    kind: Kind::Leaf,
                    position,
                    color: tree
                        .color
                        .lerp(vec3(0.843, 0.363, 0.088), 0.26 + rng.unit() * 0.51),
                    radius: 0.039 + rng.unit() * 0.022,
                    phase: rng.unit() * TAU,
                    bed,
                    life: f32::INFINITY,
                    ..Particle::default()
                });
                available -= 1;
                if available == 0 {
                    return;
                }
            }
        }
    }

    fn scatter(&mut self, jet: Jet, place: Place, course: Course<'_>) {
        for spot in &mut self.traces {
            spot.w = (spot.w - STEP * 0.49).max(0.);
        }
        if jet.pressure < 0.016 || jet.up.z <= 0.06 {
            return;
        }
        let end = jet.center - jet.up * (1.04 * jet.scale);
        let (fraction, finish) = course.acoustic_ray(jet.center.into(), end.into());
        if fraction >= 1. || finish == ContactMaterial::Glass {
            return;
        }
        let source = jet.center.lerp(end, fraction);
        let (_, pressure) = jet.local(source);
        let power = pressure.sqrt();
        if power < 0.12 {
            return;
        }
        let wet = course
            .water
            .map(|w| w.sample(source.x, source.y, self.tick as f32 * STEP))
            .filter(|s| s.depth_m > 0. && (s.height_m - source.z).abs() < 0.005);
        // Reuse the same occlusion-tested receiver as the plume. A water
        // hit sprays droplets but cannot displace the sediment below it.
        if wet.is_none() {
            if self.traces[0].w == 0.
                || source.distance_squared(self.traces[0].truncate())
                    > 0.041 * jet.scale * jet.scale
            {
                self.traces.rotate_right(1);
                self.traces[0] = source.extend(0.);
            }
            let trace = &mut self.traces[0];
            let strength = (trace.w + pressure * (STEP * 11.)).min(1.);
            *trace = trace.truncate().lerp(source, 0.42).extend(strength);
        }
        let scale = jet.scale.sqrt();
        let cloud = match (place, finish) {
            (Place::Koket | Place::Blueprint, _) => 0.,
            (_, ContactMaterial::Metal) => 0.037,
            (Place::Appelbacken, ContactMaterial::Soft) => {
                0.45 - 0.34 * place.biome(source.x, source.y)[3]
            }
            (Place::Varvet, _) if inside_dust_volume(place, source + Vec3::Z * 0.01) => 0.37,
            _ => 0.12,
        };
        self.flow += 108. * STEP * power * scale;
        while self.flow >= 1. && self.count < LIMIT {
            self.flow -= 1.;
            let dir = self.seed.direction();
            let height = 0.029 * jet.scale;
            let position =
                source + Vec3::Z * height + dir * (0.056 + self.seed.unit() * 0.117) * jet.scale;
            if course.clearance(jet.center.into(), position.into(), 0.) < 1. {
                continue;
            }
            let speed = (1.71 + self.seed.unit() * 2.07) * scale * power;
            let mut velocity = (dir - jet.up.with_z(0.)) * speed;
            let (kind, color, radius, life) = if let Some(wave) = wet {
                velocity += Vec3::from_array(wave.velocity_mps);
                velocity.z += (0.31 + 0.62 * self.seed.unit()) * speed;
                (
                    Kind::Drop,
                    vec3(0.72, 0.88, 0.95),
                    0.00074 + 0.00219 * self.seed.unit(),
                    0.57,
                )
            } else {
                velocity.z += (0.18 + 0.47 * self.seed.unit()) * speed;
                let tint = match place {
                    Place::Appelbacken => vec3(0.793, 0.613, 0.378),
                    Place::Varvet => vec3(0.62, 0.54, 0.45),
                    Place::Blueprint | Place::Skaret | Place::Koket => vec3(0.81, 0.77, 0.63),
                };
                if self.seed.unit() < cloud {
                    (Kind::Cloud, tint, 0.096 + self.seed.unit() * 0.094, 1.36)
                } else {
                    (Kind::Mote, tint, 0.00086 + self.seed.unit() * 0.0017, 0.95)
                }
            };
            let grain = Particle {
                kind,
                position,
                velocity,
                color,
                radius: radius * scale,
                life: life * (0.72 + self.seed.unit() * 0.61),
                phase: self.seed.unit() * TAU,
                ..Particle::default()
            };
            self.add(grain);
        }
        self.flow = self.flow.fract();
    }

    fn suspend(&mut self, jet: Jet, place: Place, course: Course<'_>) {
        if self.seed.unit() > 0.14 {
            return;
        }
        let offset = self.seed.direction() * (0.36 + self.seed.unit() * 1.83)
            + Vec3::Z * (self.seed.unit() * 2.84 - 1.16);
        let p = jet.center + offset;
        if !inside_dust_volume(place, p) || course.clearance(jet.center.into(), p.into(), 0.) < 1. {
            return;
        }
        let grain = Particle {
            kind: Kind::Mote,
            position: p,
            velocity: self.seed.direction() * 0.06,
            color: vec3(0.985, 0.943, 0.813),
            radius: 0.00062 + self.seed.unit() * 0.00076,
            phase: self.seed.unit() * TAU,
            life: 2.7,
            ..Particle::default()
        };
        self.add(grain);
    }

    pub(super) fn step(&mut self, jet: Jet, place: Place, trees: &[Bough], course: Course<'_>) {
        let mut kept = 0;
        for i in 0..self.count {
            if let Some(p) = self.material.get_mut(i)
                && p.step(jet, course)
            {
                self.material.swap(i, kept);
                kept += 1;
            }
        }
        self.count = kept;
        if self.tick.is_multiple_of(4) && place != Place::Koket {
            self.leaves(jet, trees, course);
        }
        self.scatter(jet, place, course);
        self.suspend(jet, place, course);
    }
}
