//! Draw Scout from above for the Finder icon. Work in display space and
//! keep the black drop shadow transparent through every filter level.
use rayon::prelude::*;
use std::path::Path;

type Pixel = [f32; 4];

fn radius(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

fn tint([r, g, b]: [f32; 3], light: f32) -> Pixel {
    [r * light, g * light, b * light, 1.]
}

fn tile_edge(x: f32, y: f32) -> f32 {
    let a = (x.abs() - 0.166).max(0.);
    let b = (y.abs() - 0.166).max(0.);
    (a * a * a + b * b * b).powf(1. / 3.) - 0.236
}

fn camera_glass(u: f32, v: f32, r: f32) -> Pixel {
    let light = 0.97 - 1.5 * (u + v);
    if r > 0.064 {
        let edge = (0.080 - r) / 0.009;
        return tint([0.147, 0.196, 0.222], light * edge.clamp(0.45, 1.));
    }
    if r > 0.058 {
        return tint([0.54, 0.61, 0.63], light);
    }
    if r > 0.050 {
        return [0.05, 0.065, 0.09, 1.];
    }

    let gleam = radius(u + 0.017, v + 0.020);
    if gleam < 0.006 {
        return [0.86, 0.98, 1., 1.];
    }
    let caustic = (1. - radius(u - 0.013, v - 0.042) * 31.).max(0.);
    let glass = (1. - gleam * 28.).max(0.);
    [
        0.034 + 0.21 * glass,
        0.066 + 0.56 * caustic + 0.23 * glass,
        0.115 + 0.54 * caustic + 0.37 * glass,
        1.,
    ]
}

fn rotor(x: f32, y: f32, r: f32, light: f32) -> Pixel {
    if r < 0.011 {
        return tint([0.87, 0.92, 0.89], light);
    }
    if r < 0.026 {
        return tint([0.065, 0.69, 0.71], light);
    }

    // Fold the three blades into one sector. Leave a gap between tip and duct.
    if r < 0.107 {
        let a = 0.966 * x + 0.259 * y;
        let b = 0.966 * y - 0.259 * x;
        let along = a.max(-0.5 * a + 0.866_025_4 * b.abs());
        let across = if along == a {
            b
        } else if b > 0. {
            -0.5 * b - 0.866_025_4 * a
        } else {
            -0.5 * b + 0.866_025_4 * a
        };
        let t = along / 0.107;
        let chord = 0.014 + 0.014 * (1. - (t - 0.68) * (t - 0.68) * 2.8);
        let bend = (across - t * (t - 0.56) * 0.045) / chord;
        if bend.abs() < 1. && along + 0.005 * bend * bend < 0.106 {
            return tint([0.14, 0.85, 0.855], light * (1.02 - 0.17 * bend));
        }
    }
    tint([0.073, 0.131, 0.17], light * (1.55 - 5. * r))
}

fn scout(x: f32, y: f32) -> Pixel {
    let edge = tile_edge(x, y);
    if edge > 0. {
        let shadow = (1. - tile_edge(x, y - 0.012) * 19.).clamp(0., 1.);
        return [0., 0., 0., 0.22 * shadow * shadow];
    }

    let u = 0.978_147_6 * x + 0.207_911_7 * y;
    let v = 0.978_147_6 * y - 0.207_911_7 * x;
    let dx = u.abs() - 0.148;
    let dy = v.abs() - 0.148;
    let r = radius(dx, dy);
    let body = r.min(u.abs().max(v.abs()) + 0.004) - 0.150;
    if body > 0. {
        let du = (u - 0.005).abs() - 0.148;
        let dv = (v - 0.023).abs() - 0.148;
        let shadow = (1. - (radius(du, dv) - 0.142) * 22.).clamp(0., 1.);
        let glow = (1. + edge * 230.).max(0.) * (0.10 - y * 0.22);
        let base = [1., 0.375 - y * 0.38, 0.138 - 0.125 * y];
        return tint(base, 0.979 - 0.28 * shadow + glow);
    }

    let lens = radius(u, v);
    if lens < 0.080 {
        return camera_glass(u, v, lens);
    }
    let light = 1. - 0.096 * x - 0.18 * y;
    if r < 0.119 {
        return rotor(dx, dy, r, light);
    }

    let rim = (1. + body * 78.).max(0.) * 0.19;
    let lip = (1. - (r - 0.119).abs() * 110.).max(0.) * 0.24;
    tint([0.986, 0.966, 0.90], light - rim - lip)
}

fn artwork() -> Vec<Pixel> {
    const SIDE: u16 = 2048;
    let position = |n: u16| (f32::from(n) + 0.5) / f32::from(SIDE) - 0.5;
    let mut image = vec![[0.; 4]; usize::from(SIDE).pow(2)];
    image
        .par_chunks_exact_mut(usize::from(SIDE))
        .zip_eq(0..SIDE)
        .for_each(|(row, y)| {
            for (pixel, x) in row.iter_mut().zip(0..SIDE) {
                *pixel = scout(position(x), position(y));
            }
        });
    image
}

fn half(image: &[Pixel], side: usize) -> Vec<Pixel> {
    let mut level = Vec::with_capacity(image.len() / 4);
    for rows in image.chunks_exact(2 * side) {
        let (top, bottom) = rows.split_at(side);
        for ([a, b], [c, d]) in top.as_chunks::<2>().0.iter().zip(bottom.as_chunks::<2>().0) {
            let mut sum = *a;
            for other in [b, c, d] {
                for (value, add) in sum.iter_mut().zip(other) {
                    *value += add;
                }
            }
            level.push(sum.map(|value| value * 0.25));
        }
    }
    level
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn unorm(value: f32) -> u8 {
    (value.clamp(0., 1.) * 255.).round_ties_even() as u8
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::args_os()
        .nth(1)
        .ok_or("Supply an output iconset folder")?;
    let mut image = artwork();
    for size in [1024u16, 512, 256, 128, 64, 32, 16] {
        image = half(&image, 2 * usize::from(size));
        let rgba: Vec<_> = image
            .iter()
            .copied()
            .map(|pixel| pixel.map(unorm))
            .collect();
        for (points, scale) in [(size, ""), (size / 2, "@2x")] {
            if matches!(points, 16 | 32 | 128 | 256 | 512) {
                let name = format!("icon_{points}x{points}{scale}.png");
                let path = Path::new(&folder).join(name);
                let width = u32::from(size);
                frottle_workers::write_capture(
                    path.to_str().ok_or("Invalid icon path")?,
                    width,
                    width,
                    rgba.as_flattened(),
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn four_enclosed_rotors_and_an_opaque_lens_over_transparent_corners() {
    let [red, _, _, alpha] = scout(0., 0.);
    assert!(red < 0.1 && alpha == 1.);
    for s in [-1., 1.] {
        for t in [-1., 1.] {
            let x = 0.148 * (0.978_147_6 * s - 0.207_911_7 * t);
            let y = 0.148 * (0.207_911_7 * s + 0.978_147_6 * t);
            assert!(scout(x, y)[0] > 0.72);
            assert_eq!(scout(0.46 * s, 0.46 * t)[3], 0.);
        }
    }
}
