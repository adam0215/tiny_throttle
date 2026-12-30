//! Offline conversion of upper-hemisphere RGBE panoramas to GPU texture data.
use std::f32::consts::TAU;
use std::io::{self, BufRead, Error, ErrorKind, Read, Result, Write};

const WIDTH: usize = 4096;
const HEIGHT: usize = WIDTH / 4;
const RAD: f32 = TAU / WIDTH as f32;
type Rgb = [f32; 3];

fn invalid(message: &'static str) -> Error {
    Error::new(ErrorKind::InvalidData, message)
}

fn header(input: &mut impl BufRead) -> Result<()> {
    let mut format = false;
    let mut line = String::new();
    let mut bytes = 0;
    loop {
        line.clear();
        bytes += input.by_ref().take(4096).read_line(&mut line)?;
        if !line.ends_with('\n') || bytes > 65536 {
            return Err(invalid("Invalid or oversized Radiance header"));
        }
        let text = line.trim();
        if text.is_empty() {
            break;
        }
        format |= text == "FORMAT=32-bit_rle_rgbe";
    }
    line.clear();
    input.take(4096).read_line(&mut line)?;
    if !format || !line.ends_with('\n') || line.trim() != "-Y 2048 +X 4096" {
        return Err(invalid(
            "Expected a 4096×2048 Radiance RGBE panorama, top row first",
        ));
    }
    Ok(())
}

fn scanline<const N: usize>(input: &mut impl Read, row: &mut [[u8; N]; 4]) -> Result<()> {
    let mut mark = [0; 4];
    input.read_exact(&mut mark)?;
    if mark[..2] != [2, 2] || usize::from(u16::from_be_bytes([mark[2], mark[3]])) != N {
        return Err(invalid("Invalid Radiance scanline marker"));
    }
    for channel in row {
        let mut tail = channel.as_mut_slice();
        while !tail.is_empty() {
            let mut code = [0];
            input.read_exact(&mut code)?;
            let n = usize::from(code[0]);
            let len = if n > 128 { n - 128 } else { n };
            if len == 0 || len > tail.len() {
                return Err(invalid("Invalid Radiance channel run length"));
            }
            let (run, rest) = tail.split_at_mut(len);
            if n > 128 {
                let mut value = [0];
                input.read_exact(&mut value)?;
                run.fill(value[0]);
            } else {
                input.read_exact(run)?;
            }
            tail = rest;
        }
    }
    Ok(())
}

fn hemisphere(input: &mut impl BufRead) -> Result<Vec<Rgb>> {
    header(input)?;
    let mut scale = [0.; 256];
    for (n, factor) in scale.iter_mut().enumerate().skip(1) {
        *factor = (n as f32 - 136.).exp2();
    }
    let mut pixels = Vec::with_capacity(WIDTH * HEIGHT);
    let mut channels = [[0u8; WIDTH]; 4];
    for _ in 0..HEIGHT {
        scanline(input, &mut channels)?;
        let [red, green, blue, exponent] = &channels;
        for i in 0..WIDTH {
            let factor = scale[usize::from(exponent[i])];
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
fn expose(pixels: &mut [Rgb]) -> Result<f32> {
    let mut weight = 0.;
    let mut sky = 0.;
    let mut sun = (0., 0);
    for (row, scan) in pixels.chunks_exact(WIDTH).enumerate() {
        let elevation = (HEIGHT as f32 - row as f32 - 0.5) * RAD;
        let w = f64::from(elevation.sin() * elevation.cos());
        for (x, rgb) in scan.iter().enumerate() {
            let l = luminance(*rgb);
            if !l.is_finite() {
                return Err(invalid("Non-finite sky radiance"));
            }
            if l > sun.0 {
                sun = (l, row * WIDTH + x);
            }
            sky += w * f64::from(l.min(4.));
            weight += w;
        }
    }
    if sky <= 0. {
        return Err(invalid("The upper hemisphere is black"));
    }
    let factor = (0.68 * weight / sky) as f32;
    if !(factor * sun.0).is_finite() {
        return Err(invalid("Sky exposure exceeds the RGBE range"));
    }
    let column = sun.1 % WIDTH;
    let angle = (HEIGHT as f32 - (sun.1 / WIDTH) as f32 - 0.5) * RAD;
    eprintln!(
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
    Ok(angle.sin())
}

// Keep the full codebook for chromaticity and luminance around the sun.
// The compressed range 0..1 maps to scene-linear radiance 0..9.
fn encode(p: [f32; 3]) -> [u8; 4] {
    let [r, g, b] = p.map(|v| ((1. + 7. * v).log2() * (255. / 6.)).round() as u8);
    [r, g, b, 255]
}

fn half(pixels: &[Rgb], width: usize) -> Vec<Rgb> {
    let mut next = Vec::with_capacity(pixels.len() / 4);
    for rows in pixels.chunks_exact(2 * width) {
        for x in (0..width).step_by(2) {
            next.push(std::array::from_fn(|c| {
                (rows[x][c] + rows[x + 1][c] + rows[x + width][c] + rows[x + width + 1][c]) * 0.25
            }));
        }
    }
    next
}

fn main() -> Result<()> {
    let mut pixels = hemisphere(&mut io::stdin().lock())?;
    let z = expose(&mut pixels)?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    out.write_all(b"FSK2")?;
    out.write_all(&z.to_le_bytes())?;
    // The encoder consumes four log RGB levels. Average the radiance before
    // applying the transfer function. The last level also feeds CPU lighting.
    for width in [4096, 2048, 1024, 512] {
        let row: Vec<_> = pixels.iter().copied().map(encode).collect();
        out.write_all(row.as_flattened())?;
        if width > 512 {
            pixels = half(&pixels, width);
        }
    }
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_header_checks_format_and_orientation() {
        let data = b"#?RADIANCE\r\nFORMAT=32-bit_rle_rgbe\r\n\r\n-Y 2048 +X 4096\r\nmore";
        let mut input = data.as_slice();
        assert!(header(&mut input).is_ok());
        assert_eq!(input, b"more");
        assert!(header(&mut b"FORMAT=32-bit_rle_rgbe\n\n+Y 2048 +X 4096\n".as_slice()).is_err());
        assert!(header(&mut b"\n-Y 2048 +X 4096\n".as_slice()).is_err());
        assert!(header(&mut vec![b'x'; 4096].as_slice()).is_err());
    }

    #[test]
    fn planar_runs_stop_at_each_channel() {
        let mut row = [[0; 4]; 4];
        let good = [2, 2, 0, 4, 132, 7, 2, 9, 6, 130, 4, 132, 8, 132, 131];
        assert!(scanline(&mut good.as_slice(), &mut row).is_ok());
        assert_eq!(row, [[7; 4], [9, 6, 4, 4], [8; 4], [131; 4]]);
        for end in 0..good.len() {
            assert!(scanline(&mut &good[..end], &mut row).is_err());
        }
        for code in [0, 5, 128, 133] {
            let mut bad = good;
            bad[4] = code;
            assert!(scanline(&mut bad.as_slice(), &mut row).is_err());
        }
    }

    #[test]
    fn filter_linear_light_and_reject_invalid_exposure() {
        assert_eq!(half(&[[0.; 3], [4.; 3], [0.; 3], [0.; 3]], 2), [[1.; 3]]);
        assert_eq!(encode([0., 1., 9.]), [0, 128, 255, 255]);
        for v in [0., f32::NAN, f32::INFINITY] {
            assert!(expose(&mut vec![[v; 3]; WIDTH]).is_err());
        }
    }
}
