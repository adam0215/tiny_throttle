//! Distant visual scenery outside the flight course. Bake the sunlight on
//! each facet once and combine all ridges and tree crowns in a single draw.
use glam::{Vec3, vec3};
use wgpu::{util::DeviceExt, *};

pub(super) struct Terrain {
    buffer: Buffer,
    count: u32,
}

pub(super) fn layout() -> VertexBufferLayout<'static> {
    const ATTRIBUTES: [VertexAttribute; 2] = vertex_attr_array![0=>Float32x3,1=>Float32x3];
    VertexBufferLayout {
        array_stride: 24,
        step_mode: VertexStepMode::Vertex,
        attributes: &ATTRIBUTES,
    }
}

fn ridge(angle: f32, t: f32, range: f32, peak: f32) -> Vec3 {
    let (y, x) = angle.sin_cos();
    let fold = (angle * 17. + range * 0.52 + t * 3.).sin();
    let crest = 0.56
        + 0.21 * (angle * 5. + range).cos()
        + 0.12 * fold
        + 0.08 * (angle * 43. + t).sin()
        + 0.04 * (angle * 95.).sin();
    let radius = range * (1. + 0.34 * t + 0.04 * fold);
    let z = peak * crest * (1. - (t * 1.6 - 1.).abs()).max(0.);
    vec3(x * radius, y * radius, z)
}

fn facets(sun: Vec3, light: Vec3) -> Vec<[f32; 6]> {
    const N: u16 = 384;
    let mut vertices = Vec::new();
    let mut triangle = |a: Vec3, b: Vec3, c: Vec3, tree: bool| {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let n = if n.z < 0. { -n } else { n };
        let p = (a + b + c) / 3.;
        let snow = ((p.z - 92.) * 0.032 + n.z * 1.4 - 0.8).clamp(0., 1.);
        let rock = vec3(0.125, 0.154, 0.188).lerp(vec3(0.85, 0.93, 0.99), snow);
        let moss = vec3(0.039, 0.091, 0.082).lerp(rock, (p.z / 48.).min(1.));
        let base = if tree {
            vec3(0.016, 0.058, 0.045)
        } else {
            moss
        };
        let rgb = base * (vec3(0.57, 0.72, 0.94) + light * 1.5 * n.dot(sun).max(0.));
        for v in [a, b, c] {
            vertices.push([v.x, v.y, v.z, rgb.x, rgb.y, rgb.z]);
        }
    };
    let angle = |i: u16| f32::from(i % N) * std::f32::consts::TAU / f32::from(N);
    for (range, peak) in [(255., 34.), (490., 112.), (870., 290.)] {
        for i in 0..N {
            for j in 0..8u16 {
                let point = |u, v| ridge(angle(u), f32::from(v) * 0.125, range, peak);
                let a = point(i, j);
                let b = point(i + 1, j);
                let c = point(i + 1, j + 1);
                let d = point(i, j + 1);
                triangle(a, b, c, false);
                triangle(a, c, d, false);
            }
        }
    }
    for i in 0..N * 3 {
        let a = angle(i / 3) + f32::from(i % 3) * 0.00545;
        let t = 0.05 + 0.28 * (f32::from(i) * 1.71).sin().abs();
        let root = ridge(a, t, 255., 34.) - Vec3::Z * 2.;
        let h = 8. + 4. * (a * 29.).sin() + 2. * (a * 193.).cos();
        for level in [0., 0.38] {
            let foot = root + Vec3::Z * h * level;
            let tip = foot + Vec3::Z * h * 0.77;
            let crown = |k: u16| {
                let (y, x) = (f32::from(k) * std::f32::consts::FRAC_PI_2).sin_cos();
                foot + vec3(x, y, 0.) * h * (0.32 - 0.23 * level)
            };
            for k in 0..4 {
                triangle(crown(k), crown(k + 1), tip, true);
            }
        }
    }
    vertices
}

impl Terrain {
    pub(super) fn new(device: &Device, lights: super::Uniforms) -> Self {
        let [x, y, z, _] = lights.sun;
        let [r, g, b, _] = lights.key;
        let mut vertices = facets(vec3(x, y, z), vec3(r, g, b));
        if lights.location[0] > 0. {
            let field = lights.location[0] == 2.;
            for [x, y, z, r, g, b] in &mut vertices {
                let distance = x.hypot(*y);
                let scale = if field { 2.15 } else { 1.72 };
                *x *= scale;
                *y *= scale;
                *z *= if field {
                    0.72
                } else if distance > 430. {
                    0.165
                } else {
                    0.51
                };
                if field {
                    *z += 16.;
                }
                *r *= 0.86;
                *g *= 1.08;
                *b *= 0.85;
            }
        }
        let buffer = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Alpine ridges and trees"),
            contents: bytemuck::cast_slice(&vertices),
            usage: BufferUsages::VERTEX,
        });
        Self {
            buffer,
            count: u32::try_from(vertices.len()).unwrap_or_default(),
        }
    }
    pub(super) fn draw(&self, pass: &mut RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..self.count, 0..1);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn peaks_and_forests_stay_outside_course() {
        let points = super::facets(glam::Vec3::Z, glam::Vec3::ONE);
        assert!(points.iter().all(|[x, y, ..]| x.hypot(*y) > 220.));
        assert!(points.iter().any(|[_, _, z, ..]| *z > 160.));
    }
}
