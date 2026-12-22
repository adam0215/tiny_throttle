//! Bake local wear into a single filtered decal sheet. Distances are in metres.
//! None of the stamp geometry is visited while drawing a frame.
use super::blueprint::Scene;
use glam::{Vec2, vec2};
use wgpu::util::{DeviceExt, TextureDataOrder};

const SIZE: u32 = 2048;
const WIDTH: usize = SIZE as usize;
const LEVELS: u32 = 6;
const PIXELS_PER_M: f32 = 16.;
const ORIGIN: Vec2 = vec2(-50., -68.);
const NEUTRAL: [u8; 4] = [128; 4];

#[derive(Clone, Copy)]
struct Ink {
    slope: f32,
    roughness: f32,
    brightness: f32,
}

const DUST: Ink = Ink {
    slope: 0.018,
    roughness: 0.15,
    brightness: 0.14,
};
const SCUFF: Ink = Ink {
    slope: -0.07,
    roughness: 0.16,
    brightness: 0.21,
};
const RUBBER: Ink = Ink {
    slope: 0.008,
    roughness: -0.09,
    brightness: -0.28,
};
const CRACK: Ink = Ink {
    slope: -0.17,
    roughness: 0.24,
    brightness: -0.48,
};
const REPAIR: Ink = Ink {
    slope: 0.03,
    roughness: -0.12,
    brightness: -0.10,
};

struct Sheet {
    pixels: Vec<[u8; 4]>,
}

impl Sheet {
    fn new() -> Self {
        let mut pixels = Vec::with_capacity(WIDTH * WIDTH * 4 / 3);
        pixels.resize(WIDTH * WIDTH, NEUTRAL);
        Self { pixels }
    }

    /// The caller supplies distance to the nearest point of a stroke or region.
    /// Feather coverage analytically at the native texel footprint.
    fn stamp(&mut self, bounds: [Vec2; 2], radius: f32, ink: Ink, delta: impl Fn(Vec2) -> Vec2) {
        let falloff = radius + 0.5 / PIXELS_PER_M;
        let texel = |p: Vec2| {
            ((p - ORIGIN) * PIXELS_PER_M)
                .clamp(Vec2::ZERO, Vec2::splat(WIDTH as f32))
                .as_uvec2()
        };
        let [lo, hi] = bounds;
        let a = texel(lo - falloff);
        let b = texel(hi + falloff + 1. / PIXELS_PER_M);
        let Some(rows) = self
            .pixels
            .as_chunks_mut::<WIDTH>()
            .0
            .get_mut(a.y as usize..b.y as usize)
        else {
            return;
        };
        let first = ORIGIN + (a.as_vec2() + 0.5) / PIXELS_PER_M;
        for (row, y) in rows.iter_mut().zip(0_u32..) {
            let Some(strip) = row.get_mut(a.x as usize..b.x as usize) else {
                continue;
            };
            for (pixel, x) in strip.iter_mut().zip(0_u32..) {
                let p = first + vec2(x as f32, y as f32) / PIXELS_PER_M;
                let v = delta(p);
                let d = v.length();
                if d >= falloff {
                    continue;
                }
                let edge = d / falloff;
                let weight = (1. - edge) * grain(x + a.x, y + a.y);
                let slope = ink.slope * 4. * edge * weight * v / d.max(0.001);
                let values = [
                    slope.x,
                    slope.y,
                    ink.roughness * weight,
                    ink.brightness * weight,
                ];
                for (channel, value) in pixel.iter_mut().zip(values) {
                    // Overlapping stamps do not multiply dirt at segment joins.
                    let new = unorm(value);
                    if new.abs_diff(128) > channel.abs_diff(128) {
                        *channel = new;
                    }
                }
            }
        }
    }

    fn stroke(&mut self, a: Vec2, b: Vec2, width: f32, ink: Ink) {
        let axis = b - a;
        let inv = axis.length_squared().max(1e-8).recip();
        self.stamp([a.min(b), a.max(b)], width * 0.5, ink, |p| {
            let t = ((p - a).dot(axis) * inv).clamp(0., 1.);
            p - (a + axis * t)
        });
    }

    fn patch(&mut self, lo: Vec2, hi: Vec2, feather: f32, ink: Ink) {
        self.stamp([lo, hi], feather, ink, |p| p - p.clamp(lo, hi));
    }

    fn footprints(&mut self, scene: &Scene) {
        for obstacle in &scene.obstacles {
            let [x, y, z] = obstacle.min;
            let [u, v, h] = obstacle.max;
            if z > 0.015 || h < 0.08 {
                continue;
            }
            let [a, b, c, d] = [vec2(x, y), vec2(u, y), vec2(u, v), vec2(x, v)];
            for (from, to) in [(a, b), (b, c), (c, d), (d, a)] {
                self.stroke(from, to, 0.93, DUST);
            }
        }
    }

    fn details(&mut self) {
        // Irregular, short fissures branch off a few of the expansion seams.
        for center in [
            vec2(10., -3.5),
            vec2(30., 4.2),
            vec2(50., -5.),
            vec2(10., 16.),
            vec2(30., -23.),
        ] {
            let mut last = center;
            for step in [
                vec2(0.33, 0.11),
                vec2(0.15, -0.06),
                vec2(0.37, 0.21),
                vec2(0.24, 0.032),
                vec2(0.14, 0.16),
            ] {
                self.stroke(last, last + step, 0.07, CRACK);
                last += step;
            }
            self.stroke(
                center + vec2(0.49, 0.06),
                center + vec2(0.73, -0.13),
                0.039,
                CRACK,
            );
        }
        // Each recoated patch has a short group of scrapes in the old finish.
        for p in [
            vec2(7.5, 2.1),
            vec2(21., -4.),
            vec2(3.2, -2.8),
            vec2(40., -17.),
            vec2(-14., 13.),
        ] {
            self.patch(p, p + vec2(1.34, 0.52), 0.04, REPAIR);
            for offset in [-0.14, -0.025, 0.09] {
                let start = p + vec2(-0.88, offset);
                self.stroke(start, start + vec2(0.51 + offset, 0.16), 0.054, SCUFF);
            }
        }
        // Paired marks retain a consistent wheel track through each turn.
        for (center, heading) in [
            (vec2(16., -8.), 0.92),
            (vec2(-5., 11.), -1.42),
            (vec2(38., -3.), 1.81),
            (vec2(-14., -28.), 0.27),
        ] {
            for radius in [4.1, 5.25] {
                let point =
                    |i: u16| center + Vec2::from_angle(heading + f32::from(i) * 0.041) * radius;
                for i in 0..18 {
                    let fade = (f32::from(i + 1) * 0.16).sin();
                    self.stroke(
                        point(i),
                        point(i + 1),
                        0.17,
                        Ink {
                            brightness: RUBBER.brightness * fade,
                            ..RUBBER
                        },
                    );
                }
            }
        }
    }

    fn finish(mut self) -> Vec<u8> {
        // Linear signed channels share a neutral midpoint. Average all four
        // independently to retain the height gradient through the mip chain.
        let mut offset = 0;
        let mut size = WIDTH;
        for _ in 1..LEVELS {
            let next = offset + size * size;
            self.pixels.resize(next + size * size / 4, NEUTRAL);
            let (src, dst) = self.pixels.split_at_mut(next);
            for (rows, out) in src
                .split_at(offset)
                .1
                .chunks_exact(2 * size)
                .zip(dst.chunks_exact_mut(size / 2))
            {
                let (top, bottom) = rows.split_at(size);
                for (([a, b], [c, d]), pixel) in top
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .zip(bottom.as_chunks::<2>().0)
                    .zip(out)
                {
                    let widen = |v: &[u8; 4]| glam::UVec4::from_array(v.map(u32::from));
                    let sum = widen(a) + widen(b) + widen(c) + widen(d);
                    *pixel = sum
                        .to_array()
                        .map(|x| u8::try_from((x + 2) / 4).unwrap_or(255));
                }
            }
            offset = next;
            size /= 2;
        }
        self.pixels.into_flattened()
    }
}

fn grain(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9e3779b9) ^ y.wrapping_mul(0x85ebca6b);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    0.62 + 0.38 * f32::from(h.to_le_bytes()[3]) / 255.
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Clamped UNORM channel"
)]
fn unorm(value: f32) -> u8 {
    (value * 255. + 128.5).clamp(0., 255.) as u8
}

pub(super) fn bake(scene: &Scene) -> Vec<u8> {
    if scene.place != super::Place::Blueprint {
        return Vec::new();
    }
    let mut sheet = Sheet::new();
    sheet.footprints(scene);
    sheet.details();
    sheet.finish()
}

pub(super) fn atlas(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &Scene,
) -> wgpu::TextureView {
    upload(device, queue, &bake(scene))
}

pub(super) fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bytes: &[u8],
) -> wgpu::TextureView {
    if bytes.is_empty() {
        return super::texture(
            device,
            1,
            1,
            wgpu::TextureFormat::Rgba8Unorm,
            1,
            wgpu::TextureUsages::TEXTURE_BINDING,
        );
    }
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("Floor decals"),
                texture_binding_view_dimension: None,
                size: super::extent([SIZE, SIZE, 1]),
                mip_level_count: LEVELS,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            TextureDataOrder::LayerMajor,
            bytes,
        )
        .create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage_and_material_response_survive_filtering() {
        let scene = Scene::new();
        let start = std::time::Instant::now();
        let bytes = bake(&scene);
        eprintln!(
            "Floor wear bake {:?}, {} bytes",
            start.elapsed(),
            bytes.len()
        );
        let levels: usize = (0..LEVELS).map(|lod| (WIDTH >> lod).pow(2) * 4).sum();
        assert_eq!(levels, bytes.len());
        let samples = bytes.as_chunks::<4>().0;
        assert_eq!(samples.first(), Some(&NEUTRAL));
        assert!(
            samples
                .iter()
                .any(|&[x, y, r, w]| (x != 128 || y != 128) && r > 128 && w < 128)
        );
        assert!(samples.iter().any(|&[_, _, r, w]| r < 128 && w < 128));
        assert!(samples.iter().any(|&[_, _, r, w]| r > 128 && w > 128));
    }
}
