//! See shore.md for siting, erosion controls and gallery views.
//! A shore line runs with the land on its left. Project each joint onto
//! the actual flight triangles, so a change of sea approach or bed height
//! carries the blocks with it. Leave open water and low sand spits alone.
use super::{Place, Scene, planting::smooth};
use crate::world::{
    foliage::{Habit, Seed},
    mesh::Stone,
};
use glam::{Quat, Vec2, Vec3, vec2, vec3};

/// In a metre-wide hollow the discrete Laplacian is positive. Trap soil
/// there and in open joints. Exposed slopes shed it even above the spray.
pub(super) fn turf(place: Place, p: Vec3, seam: f32, rain: f32) -> f32 {
    let spray = smooth((p.z - 0.79) / 1.53);
    if spray <= 0. {
        return 0.;
    }
    let east = place.ground(p.x + 1., p.y) - p.z;
    let west = place.ground(p.x - 1., p.y) - p.z;
    let north = place.ground(p.x, p.y + 1.) - p.z;
    let south = place.ground(p.x, p.y - 1.) - p.z;
    let slope = vec2(east - west, north - south).length_squared() * 0.25;
    let hollow = (east + west + north + south).clamp(-0.49, 0.81);
    let soil = smooth(rain + 0.94 * seam + 0.53 * hollow);
    spray * soil * (1. - smooth((slope - 0.19) / 0.59))
}

// Soft foliage in the same wind and rotor field as the meadow. The
// salt-exposed ends of a drift ripen before the sheltered centre.
pub(super) fn fescue(s: &mut Scene, root: Vec3, height: f32, dry: f32) {
    if root.z < 0.89 {
        return;
    }
    let dye = vec3(0.319, 0.426, 0.169).lerp(vec3(0.612, 0.516, 0.287), dry);
    let lean = Quat::from_rotation_y(0.21 + 0.23 * dry);
    let size = vec3(1.71, 1.43, 1.) * height;
    s.batch.tuft(
        root + lean * Vec3::Z * (height * 0.5),
        size,
        lean,
        dye.extend(27.).into(),
    );
}

fn rock_grass(s: &mut Scene, shape: Stone, center: Vec3, size: Vec3, q: Quat, mut rng: Seed) {
    // Follow the back edge where the roof vanishes into the hillside.
    // The local cap is the same one used by the collision columns.
    let x = rng.range(-0.54, 0.54);
    let y = rng.range(0.14, 0.48);
    let dry = rng.range(0.13, 0.84);
    for j in -5i16..=5 {
        let t = f32::from(j) * 0.2;
        let u = x + t * 0.29;
        let line = y + 0.19 * t + rng.range(-0.08, 0.08);
        let mut nearest = 0.28;
        let mut seat = None;
        for offset in [0., 0.12, -0.12, 0.24, -0.24, 0.36, 0.48] {
            let v = line + offset;
            let h = shape.cap(u, v, 1.);
            if h < 0.67 {
                continue;
            }
            let p = center + q * (size * vec3(u, v, h) * 0.5);
            let gap = p.z - s.place.footing(p.x, p.y);
            // Prefer a continuous drift along the rock/soil contact.
            let distance = (gap - 0.035).abs() + 0.19 * offset.abs();
            if gap >= -0.04 && distance < nearest {
                nearest = distance;
                seat = Some((p, vec3(u, v, h) * 0.5));
            }
        }
        let Some((p, local)) = seat else { continue };
        let up = q * (shape.gradient(local) / size).normalize();
        if up.z < 0.68 {
            continue;
        }
        let height = rng.range(0.23, 0.49) * (1. - 0.52 * t.abs());
        let root = p - Vec3::Z * (0.024 + 0.013 * size.z);
        let ripe = (dry + 0.23 * t.abs()).min(1.);
        fescue(s, root, height, ripe);
        if root.z > 1.41 && size.x > 2. && j % 2 == 0 {
            let leaves = vec3(0.243, 0.319, 0.129).lerp(vec3(0.527, 0.347, 0.146), ripe);
            s.batch.foliage(
                Habit::Shrub,
                root + Vec3::Z * (height * 0.146),
                vec3(1.84, 1.36, 0.68) * height,
                leaves.extend(22.).into(),
            );
        }
    }
}

// A gently dipping sheet breaks through the host slope higher up.
// Do not align it flush with the ground. At a steep lip the same bed
// presents a plucked wall, on a shallow back just a polished rib.
fn shoulder(s: &mut Scene, at: Vec2, strike: f32, pitch: f32, rock: Vec3, mut rng: Seed) {
    let (z, normal) = s.place.ground_triangle(at.x, at.y);
    if z < 1.34 || normal[2] < 0.39 {
        return;
    }
    let form = Stone::Plucked;
    let width = rng.range(3.72, 7.52);
    let depth = width * rng.range(0.49, 0.86);
    let height = (1.22 - normal[2]) * depth * 0.52 + rng.range(0.61, 1.18);
    let size = vec3(width, depth, height);
    let turn = Quat::from_rotation_z(strike + rng.range(-0.15, 0.15));
    let local = turn.inverse() * Vec3::from_array(normal);
    let along = (0.88 * local.x).clamp(-0.56, 0.56);
    let tilt = pitch * 0.31 - 0.61 * local.y;
    let q = turn * Quat::from_rotation_x(tilt) * Quat::from_rotation_y(along);
    let center = at.extend(z - height * rng.range(0.21, 0.38));
    let color = rock * rng.range(0.97, 1.09);
    s.stone(form, center, size, q, color.extend(21.).into());
    rock_grass(s, form, center, size, q, rng);
}

/// Wave-washed pockets on low shelves. Lay down the largest clasts first
/// and fill the interstices at successively smaller sieve diameters.
pub(super) fn shingle(s: &mut Scene, center: Vec2, radii: Vec2, angle: f32, seed: u32) {
    let Some(water) = s.place.water() else { return };
    let min_up = if water.channel.is_some() { 0.69 } else { 0.77 };
    let mut rng = Seed(seed);
    let mut disks: Vec<(Vec2, f32)> = Vec::new();
    let axis = Vec2::from_angle(angle);
    let mut diameter = 0.648;
    for _ in 0..4 {
        for _ in 0..54 {
            let at = vec2(rng.range(-1., 1.), rng.range(-1., 1.));
            if at.length_squared() > 1. {
                continue;
            }
            let offset = at * radii * (1.13 - 0.59 * diameter);
            let p = center + axis * offset.x + axis.perp() * offset.y;
            let d = diameter * rng.range(0.59, 1.31);
            let r = 0.413 * d;
            if disks
                .iter()
                .any(|&(xy, radius)| p.distance_squared(xy) < (r + radius) * (r + radius))
            {
                continue;
            }
            let (z, normal) = s.place.ground_triangle(p.x, p.y);
            let above = z - water.level;
            if above < -0.21 * d || above > 1.07 || normal[2] < min_up {
                continue;
            }
            disks.push((p, r));
            let h = d * rng.range(0.376, 0.69);
            let width = d * rng.range(0.54, 0.86);
            let turn = Quat::from_rotation_z(angle + rng.range(-1.3, 1.3));
            let roll = rng.range(-0.61, 0.53);
            let (q, seat) = if water.channel.is_some() {
                let bed = Quat::from_rotation_arc(Vec3::Z, normal.into());
                (bed * turn * Quat::from_rotation_x(roll * 0.41), 0.053)
            } else {
                (turn * Quat::from_rotation_x(roll), 0.251)
            };
            let tone = vec3(0.377, 0.397, 0.408).lerp(vec3(0.724, 0.617, 0.493), rng.range(0., 1.));
            let form = if d > 0.47 && at.x < 0. {
                Stone::Rubble
            } else {
                Stone::Boulder
            };
            s.stone(
                form,
                p.extend(z + h * seat),
                vec3(d, width, h),
                q,
                tone.extend(21.).into(),
            );
        }
        diameter *= 0.59;
    }
}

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
            let center = block.extend(0.5 * (top + bottom));
            let size = vec3(span * rng.range(1.25, 1.83), depth, top - bottom);
            s.stone(shape, center, size, q, swatch.extend(21.).into());
            rock_grass(s, shape, center, size, q, Seed(rng.0 ^ 0x7bc2a5));

            let lip = p + inland * (depth * 0.91) + along * (span * 0.28);
            shoulder(s, lip, strike, pitch, rock, Seed(rng.0 ^ 0x87a65));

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fescue_takes_root_inside_the_tilted_stone_above_the_spray() {
        let mut scene = Scene {
            place: Place::Skaret,
            ..Scene::default()
        };
        let exposed = vec3(-88., -18., 0.741);
        let center = vec3(-84., -34., 0.741);
        let size = vec3(1.3, 1., 0.6);
        let q = Quat::from_rotation_x(0.13);
        let shape = Stone::Skerry;
        // A low wet seam and a bare roof high above its soil both stay clear.
        rock_grass(&mut scene, shape, exposed, size, q, Seed(29));
        rock_grass(
            &mut scene,
            shape,
            exposed - 0.42 * Vec3::Z,
            size,
            q,
            Seed(29),
        );
        assert_eq!(scene.batch.surfaces().count(), 0);
        rock_grass(&mut scene, shape, center, size, q, Seed(29));
        assert!(scene.batch.surfaces().count() > 2);
        for tuft in scene.batch.surfaces() {
            let root = tuft.center - tuft.rotation * Vec3::Z * (tuft.size.z * 0.5);
            let d = q.inverse() * (root - center) * 2. / size;
            let depth = (shape.cap(d.x, d.y, 1.) - d.z) * size.z * 0.5;
            assert!(tuft.is_tuft() && root.z >= 0.89 && (0.01..0.06).contains(&depth));
        }
        assert!(scene.obstacles.is_empty() && scene.fixtures.is_empty());
    }
}
