//! A shore line runs with the land on its left. Project each joint onto
//! the actual flight triangles, so a change of sea approach or bed height
//! carries the blocks with it. Leave open water and low sand spits alone.
use super::{Place, Scene};
use crate::world::{foliage::Seed, mesh::Stone};
use glam::{Quat, Vec2, vec2, vec3};

fn water_edge(place: Place, at: Vec2, inland: Vec2) -> Option<Vec2> {
    let bed = |p: Vec2| place.footing(p.x, p.y);
    let mut land = at + 4. * inland;
    let mut sea = at - 4. * inland;
    if bed(land) < 0.53 || bed(sea) >= 0. {
        return None;
    }
    for _ in 0..8 {
        let p = (land + sea) * 0.5;
        if bed(p) >= 0. {
            land = p;
        } else {
            sea = p;
        }
    }
    Some(land)
}

pub(super) fn ledges(s: &mut Scene, lines: &[(f32, f32, f32, f32, u32)]) {
    // Bleached gneiss at the works, warmer feldspar on the outer islands.
    let rock = if s.place == Place::Skaret {
        vec3(0.644, 0.526, 0.445)
    } else {
        vec3(0.506, 0.504, 0.491)
    };
    for &(ax, ay, bx, by, seed) in lines {
        let a = vec2(ax, ay);
        let edge = vec2(bx, by) - a;
        let along = edge.normalize();
        let inland = along.perp();
        let turn = along.y.atan2(along.x);
        let mut rng = Seed(seed);
        let pitch = rng.range(0.08, 0.31);
        let mut distance = 0.;
        while distance < edge.length() {
            let span = rng.range(2.73, 6.98);
            let at = a + along * (distance + 0.5 * span);
            distance += span;
            let Some(p) = water_edge(s.place, at, inland) else {
                continue;
            };
            let depth = rng.range(2.62, 5.22);
            let back = p + inland * (depth * 0.53);
            let rise = s.place.footing(back.x, back.y);
            if rise < 0.34 {
                continue;
            }
            let top = (0.27 + rise * rng.range(0.51, 1.22))
                .min(4.29)
                .min(0.78 * span);
            let bottom = -rng.range(0.51, 1.25);
            let strike = turn + rng.range(-0.38, 0.31);
            let q = Quat::from_rotation_z(strike)
                * Quat::from_rotation_x(pitch + rng.range(-0.15, 0.14));
            let swatch = rock * rng.range(0.93, 1.03);
            let block = p + inland * (depth * rng.range(0.285, 0.62));
            let shape = if top > 2.07 && rng.range(0., 1.) > 0.38 {
                Stone::Plucked
            } else {
                Stone::Skerry
            };
            s.stone(
                shape,
                block.extend(0.5 * (top + bottom)),
                vec3(span * rng.range(1.25, 1.83), depth, top - bottom),
                q,
                swatch.extend(21.).into(),
            );

            // Break the foot into an apron of slabs or a small pocket of
            // wave-rounded clasts. Sink each one into its own sounding.
            let shoal = depth < 3.71;
            let count = if shoal { 16 } else { 3 };
            for _ in 0..count {
                let w = if shoal {
                    rng.range(0.21, 1.16)
                } else {
                    rng.range(1.32, 3.19)
                };
                let xy =
                    p + along * (span * rng.range(-0.77, 0.77)) - inland * rng.range(-0.39, 1.55);
                let floor = s.place.footing(xy.x, xy.y);
                let h = w * rng.range(0.35, 0.72);
                if floor < -h * 0.62 || floor > 0.95 {
                    continue;
                }
                let angle = strike + rng.range(-0.95, 0.95);
                let tilt = rng.range(-0.26, 0.33);
                let rot = Quat::from_rotation_z(angle) * Quat::from_rotation_y(tilt);
                let tint = swatch.lerp(vec3(0.49, 0.478, 0.452), rng.range(0., 0.91));
                let kind = if shoal { Stone::Boulder } else { Stone::Skerry };
                s.stone(
                    kind,
                    xy.extend(floor + h * 0.23),
                    vec3(w, w * rng.range(0.57, 0.92), h),
                    rot,
                    tint.extend(21.).into(),
                );
            }
        }
    }
}
