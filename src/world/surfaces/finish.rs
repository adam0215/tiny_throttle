//! Periodic relief in texels, perceptual roughness and a material-specific
//! mask. Differentiate *after* growing the surface. The two sides of a crack
//! then agree in the albedo, the specular response and the normal map.
use super::{BARK, RES, bark, noise, quarry, unorm};
use glam::{FloatExt, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

// Flight can omit the tail of the array. Keep indices in the generator
// and WGSL together. In Studio every material stays live across site changes.
macro_rules! layers {
    ($($name:ident = $value:literal,)*) => {
        $(pub(super) const $name: u32 = $value;)*
        pub(in crate::world) const SHADER_LAYERS: &str = concat!(
            $("const ", stringify!($name), "=", stringify!($value), "u;\n",)*
        );
    };
}

layers! {
    CRYSTALS = 26,
    GRAVEL = 27,
    VESSELS = 28,
    RINGS = 29,
    SEBUM = 30,
    WEAVE = 31,
    HIDE = 32,
    STRAW = 33,
    BOARDS = 34,
    FLASHING = 35,
    STRIAE = 36,
    FRACTURE = 37,
    PLATES = 38,
    SETTS = 39,
    GLAZE = 40,
    MARBLE = 41,
}

pub(super) const FIRST: u32 = CRYSTALS;

fn ramp(x: f32) -> f32 {
    let a = x.clamp(0., 1.);
    a * a * (3. - 2. * a)
}

// The long axis follows ice flow. A clast trapped in the ice scores the
// softer matrix in parallel passes, interrupted by polished quartz grains.
// Vary hardness on the scale of crystals, wear on the scale of the slab.
fn striae(p: Vec2, dust: f32) -> Vec3 {
    let clast = field(p, 103, 137) + 0.39 * dust;
    let quartz = ramp((clast - 0.15) * 5.3);
    let mica = ramp((-clast - 0.19) * 6.1);
    let wear = ramp(0.52 + 1.74 * field(p, 5, 9));
    let flute = field(p, 3, 43);
    let scratch = field(p, 6, 191);
    let groove = ramp((-flute - 0.18 * scratch - 0.173) * 5.8) * (1.0 - 0.76 * quartz);
    let abrasion = (0.34 + 0.66 * wear) * (0.43 * groove - 0.25 * scratch);
    vec3(
        0.15 * clast + 0.09 * dust - abrasion,
        0.75 - 0.23 * wear + 0.11 * groove - 0.13 * quartz + 0.07 * mica,
        0.53 + 0.25 * quartz - 0.33 * mica - 0.14 * groove + 0.13 * dust,
    )
}

// A periodic lattice. Frequencies are integers along both axes. Displaced
// coordinates can wrap in either direction, including across zero.
pub(super) fn field(p: Vec2, u: u32, v: u32) -> f32 {
    let q = p * vec2(u as f32, v as f32) / RES as f32;
    let base = q.floor();
    let [x, y] = base.as_ivec2().to_array();
    let get = |a: i32, b: i32| {
        noise(
            (x + a).rem_euclid(u as i32).cast_unsigned(),
            (y + b).rem_euclid(v as i32).cast_unsigned(),
        )
    };
    let t = q - base;
    get(0, 0)
        .lerp(get(1, 0), ramp(t.x))
        .lerp(get(0, 1).lerp(get(1, 1), ramp(t.x)), ramp(t.y))
}

fn distance(x: f32, pitch: f32) -> f32 {
    x - (x / pitch).round() * pitch
}

// Belt-ground stainless. Long cuts overlap, some catch a tool or a piece
// of grit. A groove has a polished shoulder and a dull, recessed centre.
fn brush(p: Vec2, dust: f32) -> Vec3 {
    let pass = field(p, 3, 191);
    let hair = field(p, 7, 243);
    let score = ramp((pass.abs() - 0.32) * 9.);
    let cut = field(p + vec2(16., 0.), 2, 71);
    vec3(
        0.13 * hair + 0.28 * pass - 0.18 * score + 0.037 * dust,
        0.49 + 0.36 * pass + 0.31 * score + 0.21 * cut,
        0.5 + 0.18 * hair - 0.27 * score,
    )
}

// Signed distances to the main fissure and a branch, in texels. Gate
// the two independently so a clipped change of sign at the far side of
// the repeat never creates a second fracture.
fn fissure(p: Vec2, chip: f32, fines: f32) -> Vec2 {
    vec2(
        distance(
            p.x - p.y + 32. * field(p, 4, 5) + 10. * field(p, 13, 13) + 6. * chip,
            256.,
        ),
        distance(p.y * 2. + p.x + 19. * field(p, 7, 5) + 6. * fines, 256.),
    )
}

fn crack_profile(p: Vec2) -> [u8; 4] {
    let d = fissure(p, field(p, 53, 65), field(p, 114, 132));
    let age = field(p, 8, 9);
    let rough = field(p, 41, 47);
    let width = ramp(0.66 + 0.98 * age + 0.44 * rough);
    let fork = ramp(1. - d.x.abs() / 90.) * ramp(0.52 + rough - 0.51 * age);
    [
        0.5 + d.x / 16.,
        0.5 + d.y / 16.,
        width * ramp(1. - d.x.abs() / 23.),
        fork * ramp(1. - d.y.abs() / 23.),
    ]
    .map(unorm)
}

// The coarse relief and close cut follow the same path. Calcium migrates
// to the porous shoulders and accumulates around unsealed aggregate.
fn concrete(p: Vec2, dust: f32) -> Vec3 {
    let chip = field(p, 53, 65);
    let fines = field(p, 114, 132);
    let [fracture, fork] = fissure(p, chip, fines).abs().to_array();
    let crack = ramp(1.3 - fracture) + ramp(1. - fork) * ramp(1. - fracture / 90.);
    let lime = ramp(1. - fracture / 13.) * ramp(0.45 + 1.65 * field(p, 11, 12));
    let pebble = ramp(7. * (chip + 0.38 * fines - 0.085));
    let void = ramp((-fines - dust * 0.49 - 0.38) * 6.);
    vec3(
        0.36 * pebble + 0.23 * dust - 0.65 * void - 0.82 * crack,
        0.57 - 0.18 * pebble + 0.21 * void + 0.33 * crack,
        0.48 + 0.27 * dust + 0.18 * pebble + 0.29 * lime - 0.37 * void - 0.54 * crack,
    )
}

fn epoxy(p: Vec2, dust: f32) -> Vec3 {
    let roller = field(p, 6, 79);
    let bubbles = ramp((0.42 * roller - dust - 0.45) * 9.);
    let arc = vec2(distance(p.x - 133., 256.), distance(p.y - 141., 256.));
    let scar = ramp(1. - distance(arc.length(), 4.).abs())
        * ramp((26. - (arc.length() - 82.).abs()) * 0.15)
        * ramp((arc.x - 52.) * 0.11);
    vec3(
        0.26 * dust + 0.4 * roller - 0.44 * bubbles - 0.35 * scar,
        0.47 + 0.32 * dust + 0.21 * roller + 0.38 * scar,
        0.51 + 0.21 * dust - 0.33 * bubbles - 0.26 * scar,
    )
}

// 1.92 x 1.10 m section of decking, eight 137 mm boards. Nails sit in
// pairs over the same cross-bearer, with dark iron tannate in the fibres.
fn boards(p: Vec2, dust: f32) -> Vec3 {
    let board = p.as_uvec2().y / 32;
    let seed = noise(board, 37);
    let q = vec2(distance(p.x + seed * 64., 256.), distance(p.y + 16., 32.));
    let v = q.y + 0.61 * field(p, 9, 8);
    let seam = ramp(v.abs() - 14.31);
    let knot = vec2(q.x * 0.52, q.y + seed * 12.).length();
    let curl = ramp(1. - knot * 0.086);
    let fibre = field(p + vec2(0., curl * 5.), 7, 183);
    let head = vec2(distance(p.x + seed * 1.6, 64.) * 1.68, v.abs() - 9.3).length();
    let nail = ramp(1.51 - head);
    let stain = ramp(1. - head * 0.18) * (0.72 + fibre);
    let check = ramp((fibre - 0.274) * 11.) * ramp((0.48 + field(p, 4, 9)) * 1.6);
    vec3(
        0.15 * fibre - 1.19 * seam - 0.27 * check - 0.29 * nail - 0.18 * curl,
        0.67 + 0.13 * seed + 0.18 * seam - 0.37 * nail + 0.11 * fibre,
        0.54 + 0.21 * seed + 0.18 * fibre + 0.092 * dust
            - 0.55 * seam
            - 0.21 * check
            - 0.19 * nail
            - 0.23 * stain
            - 0.21 * curl,
    )
}

// Gravity is -V. A raised rolled seam traps water under a fixing. Rust
// follows that particular fixing downwards and spreads as the film thins.
fn flashing(p: Vec2, dust: f32) -> Vec3 {
    let z = (p.y + 3.).rem_euclid(256.);
    let drop = 256. - z;
    let x = distance(p.x, 128.);
    let ripple = field(p, 32, 6);
    let fold = ramp(3.2 - x.abs());
    let bead = ramp(2.1 - distance(z, 256.).abs()) * (0.62 + 0.24 * (p.x * TAU / 4.).cos());
    let bolt = vec2(x - 6., distance(z, 256.) + 6.).length();
    let fixing = ramp(3.1 - bolt);
    let groove = ramp(1.5 - (bolt - 3.).abs());
    let spill = ramp((drop - 5.) * 0.3) * ramp(1. - drop * (0.006 + 0.006 * ripple));
    // A broad dry stain and a narrower interrupted bleed below the
    // fixing. Capillary flow bends round the ridges of the rolled seam.
    let striation = field(p, 143, 9);
    let chip = field(p, 78, 71);
    let line = x - 6. + ripple * 3.9 + 1.37 * chip;
    let stain = ramp(1.2 - line.abs() / (2.31 + 0.057 * drop));
    let flow = ramp(1.46 - line.abs() / (0.69 + 0.012 * drop));
    let rust = (0.38 * stain + 0.69 * flow) * spill * (1.08 + 0.82 * striation + 0.52 * chip);
    let scale = ramp(0.92 * groove + rust + 0.43 * bead + 0.32 * fold + 0.36 * dust);
    vec3(
        1.27 * fold + 0.49 * bead + 0.8 * fixing - 0.46 * groove + 0.09 * dust,
        0.45 + 0.36 * scale - 0.29 * fixing + 0.08 * ripple,
        scale,
    )
}

// Linen, with the warp rising over alternating picks. Separate twists
// along the yarn make the grazing response different on each face.
fn cloth(p: Vec2, dust: f32) -> Vec3 {
    let q = p + vec2(field(p, 4, 11), field(p, 13, 5)) * 1.3;
    let w = (q.x * TAU / 16.).cos();
    let v = (q.y * TAU / 16.).cos();
    let twist = ((q.x + q.y * 2.) * TAU / 4.).sin();
    let crossed = w * w + v * v - 0.4 * (w * v).abs() + w * v * 0.31;
    vec3(
        crossed * 0.58 + 0.069 * twist + 0.14 * dust,
        0.81 - 0.076 * crossed + 0.081 * dust,
        0.29 + 0.244 * crossed + 0.18 * dust + 0.045 * twist,
    )
}

// Fired feldspar glaze. The small voids are rare and distributed in
// clusters. Large gentle undulations bend the reflection of a window.
fn glaze(p: Vec2, dust: f32) -> Vec3 {
    let ripple = field(p, 9, 8);
    let clay = field(p, 35, 29);
    let pin = ramp(15. * (dust + 0.22 * clay + 0.19 * ripple - 0.516));
    // Cooling tension opens minute crazing in the thicker pockets. The
    // hairlines stop in the thin, clear glaze over the high points.
    let seam = quarry::crystal(p + vec2(clay, ripple) * 3.5, 14).y;
    let craze = ramp(1. - 10. * seam) * ramp(0.55 - 3.8 * ripple);
    vec3(
        0.68 * ripple + 0.24 * clay + 0.033 * dust - 0.16 * pin - 0.044 * craze,
        0.34 + 0.14 * ripple + 0.16 * clay + 0.19 * pin + 0.048 * craze,
        0.52 + 0.096 * ripple + 0.071 * clay + 0.042 * dust - 0.271 * pin - 0.081 * craze,
    )
}

// A fingerprint is a film, so store three different contacts and a
// continuous wipe in place of slopes. Each pad fades out before the edge
// of the 76 mm cell, where the shader can freely choose the next one.
fn oil(p: Vec2, dust: f32) -> [u8; 4] {
    let drag = field(p, 7, 9);
    let touch = |q: Vec2, tilt: f32, radius: f32| {
        let r = vec2(q.x + q.y * tilt, (q.y + 0.006 * q.x * q.x) * 0.71);
        let whorl = (r.length() * TAU / 2.95 + r.x * 0.11 + drag * 2.1).cos();
        let pad = ramp((radius - r.length()) * 0.074) * (0.67 + 0.36 * dust);
        pad * (0.61 + 0.39 * whorl)
    };
    let wipe = field(p, 3, 7) + 0.17 * field(p, 8, 66);
    [
        touch(p - vec2(99., 116.), 0.24, 36.),
        touch(p - vec2(188., 89.), 0.42, 30.),
        touch(p - vec2(153., 180.), -0.56, 38.),
        0.5 + 0.49 * wipe,
    ]
    .map(unorm)
}

// Mineral veins split into finer branches in a folded stratum.
fn marble(p: Vec2, dust: f32) -> Vec3 {
    let small = field(p, 28, 21);
    let warp = field(p, 3, 4) * 38. + field(p, 10, 9) * 13. + small * 4.;
    let main = distance(p.y + warp - p.x, 128.).abs();
    let hair = distance(p.y * 3. + warp * 2. + 7. * small - p.x, 128.).abs();
    let vein = ramp(1. - main / 4.) + 0.58 * ramp(1. - hair / 2.) * ramp(1. - main / 38.);
    let spar = ramp((dust + small - 0.56) * 4.);
    vec3(
        0.1 * small + 0.048 * spar,
        0.32 + 0.12 * vein + 0.1 * small,
        0.53 - 0.37 * vein + 0.085 * dust + 0.12 * spar + 0.13 * small,
    )
}

fn straw(p: Vec2, dust: f32) -> Vec3 {
    let sweep = field(p, 3, 7);
    let fibre = field(p + vec2(0., sweep * 4.), 11, 171);
    let cut = field(p, 21, 64);
    let stalk = ramp(5. * (fibre + cut * 0.44 - 0.02));
    vec3(
        0.61 * stalk + 0.15 * dust,
        0.77 + 0.19 * fibre,
        0.35 + 0.28 * stalk + 0.28 * cut + 0.38 * fibre,
    )
}

// Alternating early and late wood, sampled by (longitudinal distance,
// radius about the pith). No discontinuity at a change of dominant face.
fn rings(p: Vec2, dust: f32) -> Vec3 {
    let ray = field(p, 5, 147);
    let bend = field(p, 4, 3);
    let r = p.y + 8.3 * bend + 1.31 * field(p, 7, 13);
    let eye = vec2(distance(p.x - 73., 256.) * 0.45, distance(p.y - 113., 256.));
    let knot = ramp(1. - eye.length() / 17.);
    let r = r + knot * 14. + 2. * field(p, 1, 16);
    let late = ramp(0.7 + 0.73 * (r * TAU / 8.).cos() + 0.18 * ray);
    let pore = ramp(7. * (ray - 0.29));
    vec3(
        0.24 * late + 0.14 * ray - 0.29 * pore,
        0.51 + 0.11 * late + 0.18 * pore,
        0.585 - 0.15 * late + 0.21 * ray + 0.074 * dust - 0.23 * pore - 0.33 * knot,
    )
}

// The irregular grain on a hide rises between shallow creases. The
// ridges smooth and darken where a book spine is repeatedly handled.
fn leather(p: Vec2, dust: f32) -> Vec3 {
    let drag = field(p, 4, 7);
    let q = p + vec2(4. * drag, 9. * field(p, 6, 9));
    let pore = field(q, 81, 69);
    let ridge = field(q, 27, 42).abs();
    let crease = ramp(1.12 - ridge * 12.);
    let pit = ramp((-pore - 0.31) * 8.);
    vec3(
        0.13 * dust + 0.14 * pore - 0.22 * crease - 0.15 * pit,
        0.53 + 0.22 * crease + 0.19 * pit + 0.14 * drag,
        0.55 + 0.21 * pore + 0.13 * drag + 0.08 * dust - 0.18 * crease - 0.12 * pit,
    )
}

// Quarter-sawn oak. Millimetre vessels follow the annual growth, while
// short rays cross it and catch light on a polished board. Pore depth is
// independent of the larger-scale pattern in the veneer scan.
fn vessels(p: Vec2, dust: f32) -> Vec3 {
    let drift = field(p, 3, 5);
    let taper = field(p, 4, 17);
    let v = 9.3 * drift + 2.71 * taper + 0.74 * field(p, 7, 18);
    let uv = p + vec2(0., v);
    let fibre = field(uv, 5, 147);
    let streak = field(uv, 19, 201);
    let pore = ramp(10.3 * (0.77 * streak + 0.41 * fibre - 0.27));
    let ray = ramp((field(p + vec2(v, 0.), 83, 11) - 0.315) * 11.) * ramp(0.82 + 3.2 * taper);
    let early = field(uv, 2, 31);
    // Dense latewood bands narrower than the intervening spring growth.
    // Split fibres start in the softer portion and die out along the grain.
    let phase = uv.y * (TAU * 17. / 256.) + 2.7 * drift + 0.78 * early;
    let late = ramp((phase.sin() - 0.44) * 2.1);
    let check = ramp((fibre + 0.24 * streak - 0.29) * 13.) * ramp(0.38 + 2.7 * drift);
    vec3(
        0.33 * fibre - 0.39 * pore + 0.105 * dust + 0.109 * ray + 0.18 * late - 0.54 * check,
        0.56 + 0.21 * fibre + 0.265 * pore - 0.145 * ray - 0.08 * late + 0.24 * check,
        0.535 + 0.22 * fibre + 0.192 * early + 0.13 * dust + 0.175 * ray
            - 0.31 * pore
            - 0.125 * late
            - 0.36 * check,
    )
}

pub(super) fn relief(layer: u32) -> Vec<[u8; 4]> {
    if layer == PLATES {
        return (0..RES)
            .flat_map(|y| (0..RES).map(move |x| super::enamel::plate(x, y)))
            .collect();
    }
    if layer == SETTS {
        return quarry::setts();
    }
    if layer == SEBUM || layer == FRACTURE {
        return (0..RES)
            .flat_map(|y| {
                (0..RES).map(move |x| {
                    let p = vec2(x as f32, y as f32) + 0.5;
                    if layer == SEBUM {
                        oil(p, noise(x + 57, y + 91))
                    } else {
                        crack_profile(p)
                    }
                })
            })
            .collect();
    }
    let sample: fn(Vec2, f32) -> Vec3 = match layer {
        1 => brush,
        2 => concrete,
        3 => epoxy,
        BARK => bark::relief,
        BOARDS => boards,
        FLASHING => flashing,
        STRIAE => striae,
        GRAVEL => quarry::aggregate,
        WEAVE => cloth,
        GLAZE => glaze,
        MARBLE => marble,
        STRAW => straw,
        RINGS => rings,
        HIDE => leather,
        CRYSTALS => quarry::mineral,
        VESSELS => vessels,
        _ => unreachable!("relief layer"),
    };
    let mut tile = Vec::with_capacity((RES * RES) as usize);
    for y in 0..RES {
        for x in 0..RES {
            tile.push(sample(
                vec2(x as f32, y as f32) + 0.5,
                noise(x + 57, y + 91),
            ));
        }
    }
    let at = |x: u32, y: u32| {
        tile.get(((y % RES) * RES + x % RES) as usize)
            .copied()
            .unwrap_or_default()
    };
    let mut out = Vec::with_capacity(tile.len());
    for y in 0..RES {
        for x in 0..RES {
            let m = at(x, y);
            let du = at(x + RES - 1, y).x - at(x + 1, y).x;
            let dv = at(x, y + 1).x - at(x, y + RES - 1).x;
            if layer == BARK {
                // Cylindrical V runs up the branch. B is exposure.
                out.push([0.5 + du * 0.83, 0.5 - dv * 0.73, m.y, m.z].map(unorm));
                continue;
            }
            let u = du * 0.25;
            let v = dv * 0.25;
            // The mip chain averages the second moment. Subtract the
            // squared filtered slope in the shader to recover variance.
            out.push([0.5 + u, 0.5 + v, m.y + 0.72 * (u * u + v * v), m.z].map(unorm));
        }
    }
    out
}
