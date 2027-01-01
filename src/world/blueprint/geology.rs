//! Heightfield construction for fractured rock. Work in metres and let
//! the same surface carry collisions, light, water and vegetation.
use super::super::mesh::Stone;
use glam::{Quat, Vec2, Vec3, vec2, vec3};

fn smooth(t: f32) -> f32 {
    let v = t.clamp(0., 1.);
    v * v * (3. - 2. * v)
}

/// Half lengths run along and across the long axis. Place several
/// overlapping slabs at different elevations to form a headland.
#[derive(Clone, Copy)]
pub(super) struct Slab {
    centre: Vec2,
    along: Vec2,
    across: Vec2,
    limit: Vec2,
    height: f32,
}

impl Slab {
    pub(super) const fn new(
        x: f32,
        y: f32,
        length: f32,
        width: f32,
        height: f32,
        axis: Vec2,
    ) -> Self {
        let half_x = axis.x.abs() * length + axis.y.abs() * width;
        let half_y = axis.y.abs() * length + axis.x.abs() * width;
        Self {
            centre: vec2(x, y),
            along: vec2(axis.x / length, axis.y / length),
            across: vec2(-axis.y / width, axis.x / width),
            limit: vec2(half_x, half_y),
            height,
        }
    }

    fn surface(&self, p: Vec2, floor: f32) -> f32 {
        let d = p - self.centre;
        if d.x.abs() >= self.limit.x || d.y.abs() >= self.limit.y {
            return floor;
        }
        let u = d.dot(self.along);
        let v = d.dot(self.across);
        if u.abs() >= 1. || v.abs() >= 1. {
            return floor;
        }
        // A rounded rectangle in plan. The glacial stoss side slopes
        // gently. The plucked lee edge drops away much more quickly.
        let a = u * u;
        let b = v * v;
        let r = a + b - 0.748 * a * b;
        let face = 0.368 + 0.256 * u - 0.123 * v;
        let profile = (1. - r) * (1. + r * (1. - face));
        let tilt = (0.124 * u - 0.071 * v) * (1. - r);
        floor.max(floor + (self.height - floor) * (profile + tilt))
    }
}

/// One warped joint system shared by all intersecting slabs. A fissure
/// should cross a ridge without changing direction at the next outcrop.
pub(super) struct Joints {
    point: Vec2,
    relief: f32,
    dip: f32,
    pub(super) seam: f32,
}

fn gap(coord: f32, period: f32, width: f32) -> f32 {
    let nearest = (coord / period).round() * period;
    let t = (coord - nearest) / width;
    1. - smooth(t.abs())
}

impl Joints {
    pub(super) fn new(x: f32, y: f32, strike: Vec2) -> Self {
        let point = vec2(x, y);
        let along = point.dot(strike);
        let across = point.dot(strike.perp());
        let drift = (along * 0.096 + across * 0.052).sin();
        let swell = (across * 0.137 - along * 0.034).cos();
        let wrinkle = (along * 0.397 + across * 0.244).sin();
        let s = along + 1.18 * swell + 0.381 * wrinkle;
        let t = across + 2.337 * drift - 0.382 * wrinkle;
        let cleft = gap(t + 4.945 + 3.377 * swell, 28.161, 4.715);
        let seam = gap(t + 1.625 * swell, 9.758, 1.688);
        let cross = gap(s + 0.218 * t - 2.458 * drift, 17.293, 2.529);
        let rib = (s * 0.126 - t * 0.244).cos();
        let relief = 1.583 * drift + 0.924 * swell + 0.458 * wrinkle + 0.671 * rib
            - cleft * (4.183 + 1.873 * rib)
            - seam * 1.182
            - cross * (1.412 + 0.714 * swell);
        Self {
            point: point + strike * (s - along) + strike.perp() * (t - across),
            relief,
            dip: 0.068 * along - 0.164 * across + 0.419 * swell + 0.116 * wrinkle,
            seam: seam.max(cross).max(cleft * 0.71),
        }
    }

    pub(super) fn raise(&self, mut level: f32, floor: f32, slabs: &[Slab]) -> f32 {
        for slab in slabs {
            level = level.max(slab.surface(self.point, floor));
        }
        level
    }

    /// Round the lip of each inclined bed over a fraction of its depth.
    /// Varying the dip prevents terraces following equal-height contours.
    pub(super) fn break_up(&self, level: f32, strength: f32) -> f32 {
        let z = level + self.relief * strength;
        let scale = 4.285;
        let t = ((z + self.dip) / scale + 0.5).rem_euclid(1.);
        let step = smooth((t - 0.267) / 0.466) - t;
        z + strength * scale * step * 0.871
    }
}

/// Fit contact columns to the same joint planes as the rendered outline.
/// Low rubble needs only one. Large slabs get a stepped shoulder instead
/// of a single box hanging out over their rounded rims.
impl super::Scene {
    pub(super) fn stone(
        &mut self,
        form: Stone,
        center: Vec3,
        size: Vec3,
        q: Quat,
        paint: super::Paint,
    ) {
        self.batch.stone(form, center, size, q, paint);
        let divisions = |span| {
            if span < 0.90 {
                1u16
            } else if span < 2.45 {
                3
            } else {
                5
            }
        };
        let nx = divisions(size.x);
        let ny = divisions(size.y);
        let inset = if form == Stone::Boulder { 0.88 } else { 0.963 };
        let dx = inset / f32::from(nx);
        let dy = inset / f32::from(ny);
        for j in 0..ny {
            let y = f32::from(2 * j + 1) * dy - inset;
            for i in 0..nx {
                let x = f32::from(2 * i + 1) * dx - inset;
                let top = form.cap(x, y, 1.);
                let bottom = form.cap(x, y, -1.);
                if top - bottom < 0.1 {
                    continue;
                }
                let local = size * vec3(0.5 * x, 0.5 * y, 0.25 * (bottom + top));
                let span = size * vec3(dx, dy, 0.49 * (top - bottom));
                self.fixture(center + q * local, span, q, false);
            }
        }
    }
}
