//! Offline conversion of upper-hemisphere RGBE panoramas to GPU texture data.
use std::f32::consts::TAU;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Result};
use std::path::Path;

const WIDTH: usize = 4096;
const HEIGHT: usize = WIDTH / 4;
const RAD: f32 = TAU / WIDTH as f32;
type Rgb = [f32; 3];

fn hemisphere(path: &Path) -> Result<Vec<Rgb>> {
    let mut input = BufReader::new(File::open(path)?);
    let mut header = String::new();
    while input.read_line(&mut header)? > 0 && !header.ends_with("\n\n") {}
    assert!(header.contains("FORMAT=32-bit_rle_rgbe"));
    header.clear();
    input.read_line(&mut header)?;
    assert_eq!(header.trim(), "-Y 2048 +X 4096");
    let mut pixels = Vec::with_capacity(WIDTH * HEIGHT);
    let mut scanline = [[0u8; WIDTH]; 4];
    for _ in 0..HEIGHT {
        let mut marker = [0; 4];
        input.read_exact(&mut marker)?;
        assert_eq!(marker, [2, 2, 16, 0]);
        for channel in &mut scanline {
            let mut cursor = 0;
            while cursor < WIDTH {
                let mut count = [0];
                input.read_exact(&mut count)?;
                let n = usize::from(count[0]);
                assert!(n > 0);
                if n > 128 {
                    let mut literal = [0];
                    input.read_exact(&mut literal)?;
                    channel[cursor..cursor + n - 128].fill(literal[0]);
                    cursor += n - 128;
                } else {
                    input.read_exact(&mut channel[cursor..cursor + n])?;
                    cursor += n;
                }
            }
        }
        let [red, green, blue, exponent] = &scanline;
        for i in 0..WIDTH {
            let factor = if exponent[i] == 0 {
                0.
            } else {
                2f32.powi(i32::from(exponent[i]) - 136)
            };
            pixels.push([red[i], green[i], blue[i]].map(|m| (f32::from(m) + 0.5) * factor));
        }
    }
    Ok(pixels)
}

fn luminance(rgb: Rgb) -> f32 {
    0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
}

// Expose each panorama against the same upward diffuse sky. Exclude the
// direct solar beam from the estimate as flight already has a directional key.
fn expose(pixels: &mut [Rgb]) -> f32 {
    let mut weight = 0.;
    let mut sky = 0.;
    let mut sun = (0., 0);
    for (row, scan) in pixels.chunks_exact(WIDTH).enumerate() {
        let elevation = (HEIGHT as f32 - row as f32 - 0.5) * RAD;
        let w = f64::from(elevation.sin() * elevation.cos());
        for (x, rgb) in scan.iter().enumerate() {
            let l = luminance(*rgb);
            if l > sun.0 {
                sun = (l, row * WIDTH + x);
            }
            sky += w * f64::from(l.min(4.));
            weight += w;
        }
    }
    let factor = (0.68 * weight / sky) as f32;
    let column = sun.1 % WIDTH;
    let angle = (HEIGHT as f32 - (sun.1 / WIDTH) as f32 - 0.5) * RAD;
    println!(
        "solar elevation {:.2}° · radiance scale {factor:.4}",
        angle.to_degrees()
    );
    for scan in pixels.chunks_exact_mut(WIDTH) {
        scan.rotate_left((column + WIDTH / 2) % WIDTH);
        for rgb in scan {
            // Preserve colour ratios in bright clouds while gently rolling
            // the direct beam into an HDR aureole. The solar disc remains analytic.
            let p = rgb.iter().copied().fold(0., f32::max) * factor;
            let gain = if p > 2. {
                factor * (2. + (p - 2.) / (1. + (p - 2.) / 7.)) / p
            } else {
                factor
            };
            *rgb = rgb.map(|c| c * gain);
        }
    }
    angle.sin()
}

// A shared logarithmic scale above 1.125 keeps clear skies in a single
// ASTC plane without discarding the much brighter lining of a cloud.
fn encode(p: [f32; 3]) -> [u8; 4] {
    let gain = (p.into_iter().fold(0., f32::max) / 1.125).max(1.);
    let [r, g, b] = p.map(|v| (v / (gain * 1.125)).sqrt());
    [r, g, b, gain.log2() / 3.].map(|v| (255. * v).round() as u8)
}

fn compress(
    pixels: &[Rgb],
    width: usize,
    encoder: &str,
    path: &Path,
    sky: &mut Vec<u8>,
) -> Result<()> {
    use std::{fs, io::Write, process::Command};
    let height = pixels.len() / width;
    let source = path.with_extension("ktx");
    let packed = path.with_extension("astc");
    let mut header = Vec::from(*b"\xabKTX 11\xbb\r\n\x1a\n");
    for word in [
        0x04030201u32,
        0x1401,
        1,
        0x1908,
        0x8058,
        0x1908,
        width as u32,
        height as u32,
        0,
        0,
        1,
        1,
        0,
        (4 * pixels.len()) as u32,
    ] {
        header.extend(word.to_le_bytes());
    }
    let mut data = File::create(&source)?;
    data.write_all(&header)?;
    data.write_all(
        pixels
            .iter()
            .copied()
            .map(encode)
            .collect::<Vec<_>>()
            .as_flattened(),
    )?;
    drop(data);
    let result = Command::new(encoder)
        .arg("-cl")
        .arg(source)
        .arg(&packed)
        .args(["8x8", "-medium", "-j", "2", "-silent"])
        .status()?;
    assert!(result.success());
    let blocks = fs::read(packed)?;
    assert_eq!(&blocks[..7], &[0x13, 0xab, 0xa1, 0x5c, 8, 8, 1]);
    assert_eq!(blocks.len(), 16 + width * height / 4);
    sky.extend_from_slice(&blocks[16..]);
    Ok(())
}

fn main() -> Result<()> {
    use std::fs;
    let [_, input, encoder, output]: [String; 4] =
        std::env::args().collect::<Vec<_>>().try_into().unwrap();
    let mut pixels = hemisphere(Path::new(&input))?;
    let z = expose(&mut pixels);
    let path = Path::new(&output);
    let mut sky = Vec::from(*b"FSK1");
    sky.extend(z.to_le_bytes());
    // Each level averages scene-linear energy before packing to RGB and
    // a shared exposure. The fourth also supplies CPU irradiance quadrature.
    for width in [4096, 2048, 1024, 512] {
        compress(&pixels, width, &encoder, path, &mut sky)?;
        if width == 512 {
            sky.extend(pixels.iter().copied().flat_map(encode));
            break;
        }
        let mut next = Vec::with_capacity(pixels.len() / 4);
        for rows in pixels.chunks_exact(2 * width) {
            for x in (0..width).step_by(2) {
                next.push(std::array::from_fn(|c| {
                    (rows[x][c] + rows[x + 1][c] + rows[x + width][c] + rows[x + width + 1][c])
                        * 0.25
                }));
            }
        }
        pixels = next;
    }
    let tmp = path.with_extension("new");
    fs::write(&tmp, sky)?;
    fs::rename(tmp, path)
}
