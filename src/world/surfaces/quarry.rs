//! Cut granite and crushed rock at two scales. Preserve signed distance
//! across the rim instead of baking a soft transition between sand and rock.
//! The close view can then resolve the lip well below the grid spacing.
use super::{RES, finish::field, noise, unorm};
use glam::{Vec2, Vec3, vec2, vec3};

const COURSES: i32 = 6;
const PITCH: f32 = RES as f32 / COURSES as f32;

fn sett(p: Vec2) -> Vec2 {
    // All four sides of a joint meander together. Smaller chips
    // interrupt the split face, leaving a continuous bed of gravel.
    let bend = |q| 7.4 * field(q, 8, 7) + 2.63 * field(q, 18, 19) + 1.17 * field(q, 53, 49);
    let split = field(p, 31, 29);
    let cleft = field(p, 11, 12);
    let chip = (split + 0.41 * cleft - 0.19).max(0.) * 4.8;
    let at = p + vec2(bend(p), bend(p + vec2(87., -33.)));
    let centre = (at / PITCH).floor().as_ivec2();
    let wrap = |v: i32| v.rem_euclid(COURSES).cast_unsigned();
    let course = |j| j as f32 * PITCH + 8.3 * noise(17, wrap(j));
    let mut best = vec2(-PITCH, 0.);
    for j in centre.y - 1..=centre.y + 1 {
        let y = wrap(j);
        let dy = (at.y - course(j)).min(course(j + 1) - at.y);
        if dy < best.x {
            continue;
        }
        let offset = PITCH * (0.19 * (y & 1) as f32 + 0.47 * noise(y, 43));
        let end = |i| i as f32 * PITCH + offset + 11.6 * noise(wrap(i), y + 93);
        for i in centre.x - 1..=centre.x + 1 {
            let dx = (at.x - end(i)).min(end(i + 1) - at.x);
            if dx.min(dy) < best.x {
                continue;
            }
            let x = wrap(i);
            let inset = 2.19 + chip + 2.12 * noise(x + 19, y);
            let radius = 5.12 + 6.24 * noise(x, y);
            let corner = inset + radius - vec2(dx, dy);
            let signed = radius - corner.max(Vec2::ZERO).length() - corner.max_element().min(0.);
            if signed > best.x {
                best = vec2(
                    signed,
                    0.53 + 0.62 * noise(x + 17, y + 61) + 0.37 * cleft - 0.19 * split - 0.17 * chip,
                );
            }
        }
    }
    best
}

// R = signed distance (ten texels span the encoded range), G = the
// individual stone, BA = the outward normal in the face's tangent frame.
pub(super) fn setts() -> Vec<[u8; 4]> {
    let bed: Vec<_> = (0..RES)
        .flat_map(|y| (0..RES).map(move |x| sett(vec2(x as f32, y as f32) + 0.5)))
        .collect();
    let at = |x: u32, y: u32| {
        bed.get(((y % RES) * RES + x % RES) as usize)
            .copied()
            .unwrap_or_default()
    };
    let mut out = Vec::with_capacity(bed.len());
    for y in 0..RES {
        for x in 0..RES {
            let s = at(x, y);
            let u = (at(x + RES - 1, y).x - at(x + 1, y).x) * 0.25;
            let v = (at(x, y + 1).x - at(x, y + RES - 1).x) * 0.25;
            out.push([0.5 + 0.1 * s.x, s.y, 0.5 + u, 0.5 + v].map(unorm));
        }
    }
    out
}

// A distorted cellular cut. Each crystal has its own reflectance. The
// runner-up distance gives a narrow crevice without a ring round the seed.
pub(super) fn crystal(p: Vec2, period: i32) -> Vec3 {
    let q = p * (period as f32 / RES as f32);
    let cell = q.floor().as_ivec2();
    let f = q - cell.as_vec2();
    let mut first = 5.;
    let mut second: f32 = 5.;
    let mut value = 0.;
    let mut tilt = 0.;
    for i in -1..=1 {
        for j in -1..=1 {
            let x = (cell.x + i).rem_euclid(period).cast_unsigned();
            let y = (cell.y + j).rem_euclid(period).cast_unsigned();
            let seed = vec2(noise(x + 11, y), noise(y, x + 17));
            let ray = vec2(i as f32, j as f32) + 0.5 + 0.93 * seed - f;
            let d = ray.length_squared();
            if d < first {
                second = first;
                first = d;
                value = noise(x + 121, y + 67);
                tilt = seed.perp_dot(ray);
            } else {
                second = second.min(d);
            }
        }
    }
    vec3(value, second.sqrt() - first.sqrt(), tilt)
}

// Crushed aggregate. Sparse large clasts break the tar or cement matrix.
// Fines pack into the spaces between those stones. Individual fracture
// planes share both the lightness and the normal of their exposed face.
pub(super) fn aggregate(p: Vec2, dust: f32) -> Vec3 {
    let bed = field(p, 13, 11);
    let joint = field(p, 57, 48);
    let warp = vec2(joint, field(p, 39, 43)) * 2.67;
    let q = p + warp;
    let rock = crystal(q, 28);
    let gravel = crystal(q + vec2(15., 23.) + 0.63 * dust, 53);
    let smooth = |v: f32| {
        let t = v.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let clast =
        smooth(6. * (rock.y - 0.089 + 0.12 * dust)) * smooth(5.2 * (rock.x + 0.21 * bed + 0.18));
    let grit = smooth(7.7 * (gravel.y - 0.131)) * smooth(4.5 * (gravel.x + 0.32)) * (1. - clast);
    let pit = smooth((-dust - 0.39 + 0.37 * joint) * 9.) * (1. - clast);
    let stone = clast * (0.25 + 0.73 * rock.x) + 0.88 * grit * gravel.x;
    let height =
        0.63 * clast + 0.26 * grit + 0.16 * stone + 0.52 * rock.z * clast + 0.29 * gravel.z * grit
            - 0.46 * pit;
    vec3(
        height + 0.19 * joint + 0.21 * dust,
        0.827 + 0.12 * dust - 0.179 * clast - 0.09 * grit + 0.12 * pit,
        0.435 + 0.62 * stone + 0.09 * grit + 0.23 * dust + 0.24 * bed + 0.11 * joint - 0.241 * pit,
    )
}

pub(super) fn mineral(p: Vec2, dust: f32) -> Vec3 {
    // A mix of large milky feldspar and narrower groundmass. Only some
    // grains trap dark biotite. Vary their size as well as their tone.
    let vein = field(p, 9, 13);
    let grain = field(p, 113, 101);
    let offset = vec2(field(p, 26, 33), field(p, 41, 38)) * 3.4;
    let q = p + offset + grain * 1.46;
    let c = crystal(q, 31);
    let small = crystal(q + vec2(15., 71.) + 0.64 * dust, 65);
    let branch = (0.32 - 0.97 * vein + 0.84 * grain).clamp(0., 1.);
    let shape = c.lerp(small, branch);
    let boundary = (1. - shape.y * 8.).max(0.);
    let mica = ((-small.x - 0.404 + 0.15 * vein + 0.061 * dust) * 13.).clamp(0., 1.);
    let quartz = ((c.x - 0.16 + 0.23 * grain + 0.24 * dust) * 4.).clamp(0., 1.);
    let weather = 0.32 * dust + 0.26 * grain + 0.113 * vein;
    vec3(
        0.24 * shape.z + 0.51 * weather - 0.094 * boundary - 0.12 * mica,
        0.68 + 0.14 * boundary + 0.21 * weather - 0.21 * quartz - 0.26 * mica,
        0.529 + weather + shape.x * 0.19 + 0.112 * quartz - 0.38 * mica - 0.079 * boundary,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aggregate_and_inclusions_wrap_in_both_directions() {
        for x in 0..RES {
            let q = vec2(x as f32 + 0.5, 0.25);
            for (p, step) in [(q, Vec2::Y), (vec2(q.y, q.x), Vec2::X)] {
                let t = p + step * RES as f32;
                for sample in [aggregate, mineral] {
                    let a = sample(p, 0.25);
                    let b = sample(t, 0.25);
                    assert!(a.abs_diff_eq(b, 0.0007), "{p} gave {a} versus {b}");
                }
            }
        }
    }

    #[test]
    fn both_sides_of_each_joint_survive_filtering() {
        for i in 0..RES {
            let q = vec2(i as f32, 0.125);
            for (p, step) in [(q, Vec2::Y), (vec2(q.y, q.x), Vec2::X)] {
                assert!(sett(p).abs_diff_eq(sett(p + step * RES as f32), 0.0008));
            }
        }
        let tile = setts();
        let sand = tile.iter().filter(|v| v[0] < 128).count();
        let edges = tile.iter().filter(|v| (105..151).contains(&v[0])).count();
        assert!((tile.len() / 8..tile.len() / 3).contains(&sand));
        assert!(edges > tile.len() / 20);
    }
}
