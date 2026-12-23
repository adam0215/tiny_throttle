//! Patch-local heightfield. Shared edges always have metre-spaced samples,
//! even when neighbouring tiles choose different interior tessellations.
use super::{Place, View, blueprint::Site};
use bytemuck::{Pod, Zeroable};
use frottle_frame::{Bounds, Frustum, Part};
use glam::Vec3;
use std::ops::Range;
use wgpu::{util::DeviceExt, *};

const EDGE: u32 = 32;
const TILES: u32 = 16;
const WIDTH: u32 = EDGE * TILES + 1;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    biome: [f32; 4],
}

pub(super) fn layout() -> VertexBufferLayout<'static> {
    const ATTR: [VertexAttribute; 3] = vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4];
    VertexBufferLayout {
        array_stride: size_of::<Vertex>() as u64,
        step_mode: VertexStepMode::Vertex,
        attributes: &ATTR,
    }
}

fn index(x: u32, y: u32) -> u32 {
    y * WIDTH + x
}

fn patch(out: &mut Vec<u32>, step: u32) -> Range<u32> {
    let first = u32::try_from(out.len()).unwrap_or_default();
    for y in (0..EDGE).step_by(step as usize) {
        for x in (0..EDGE).step_by(step as usize) {
            let a = index(x, y);
            let b = index(x + step, y);
            let c = index(x + step, y + step);
            let d = index(x, y + step);
            if step == 1 || (x > 0 && y > 0 && x + step < EDGE && y + step < EDGE) {
                out.extend([a, b, c, a, c, d]);
            } else {
                let centre = index(x + step / 2, y + step / 2);
                for (u, v, edge) in [
                    (a, b, y == 0),
                    (b, c, x + step == EDGE),
                    (c, d, y + step == EDGE),
                    (d, a, x == 0),
                ] {
                    if edge {
                        let corner = |i: u32| (u * (step - i) + v * i) / step;
                        for i in 0..step {
                            out.extend([centre, corner(i), corner(i + 1)]);
                        }
                    } else {
                        out.extend([centre, u, v]);
                    }
                }
            }
        }
    }
    first..u32::try_from(out.len()).unwrap_or_default()
}

pub(super) struct Land {
    vertices: Buffer,
    indices: Buffer,
    tiles: Vec<Part<i32>>,
    levels: [Range<u32>; 2],
}

impl Land {
    pub(super) fn upload(device: &Device, site: &Site) -> Option<Self> {
        if site.heights.is_empty() {
            return None;
        }
        let pitch = site.pitch;
        let h = |x: u32, y: u32| {
            site.heights
                .get(index(x, y) as usize)
                .copied()
                .unwrap_or_default()
        };
        let xy = |x: u32| (x as f32 - 256.) * pitch;
        let mut vertices = Vec::with_capacity(site.heights.len());
        for y in 0..WIDTH {
            for x in 0..WIDTH {
                let dx = h(x.saturating_sub(1), y) - h((x + 1).min(WIDTH - 1), y);
                let dy = h(x, y.saturating_sub(1)) - h(x, (y + 1).min(WIDTH - 1));
                vertices.push(Vertex {
                    position: [xy(x), xy(y), h(x, y)],
                    normal: Vec3::new(dx, dy, 2. * pitch).normalize().into(),
                    biome: site.place.biome(xy(x), xy(y)),
                });
            }
        }
        let mut tiles = Vec::new();
        for row in 0..TILES {
            for column in 0..TILES {
                let (x, y) = (column * EDGE, row * EDGE);
                let mut low = f32::INFINITY;
                let mut high = f32::NEG_INFINITY;
                let mut bend = 0_f32;
                for v in y..=y + EDGE {
                    for u in x..=x + EDGE {
                        let z = h(u, v);
                        low = low.min(z);
                        high = high.max(z);
                        if u > x && u < x + EDGE && v > y && v < y + EDGE {
                            bend = bend
                                .max((2. * z - h(u - 1, v) - h(u + 1, v)).abs())
                                .max((2. * z - h(u, v - 1) - h(u, v + 1)).abs());
                        }
                    }
                }
                if high < -0.07 {
                    continue;
                }
                let bounds = Bounds::new([xy(x), xy(y), low], [xy(x + EDGE), xy(y + EDGE), high])
                    .unwrap_or_else(|| unreachable!("finite authored heightfield"));
                let curved = if site.place == Place::Skaret {
                    278.
                } else {
                    163.
                };
                tiles.push(Part {
                    bounds,
                    payload: i32::try_from(index(x, y)).ok()?,
                    detail_m: (bend * curved).clamp(54., 312.),
                    limit_m: 3200.,
                });
            }
        }
        let mut indices = Vec::new();
        let levels = [patch(&mut indices, 1), patch(&mut indices, 4)];
        let upload = |contents, usage| {
            device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Height patch atlas"),
                contents,
                usage,
            })
        };
        Some(Self {
            vertices: upload(bytemuck::cast_slice(&vertices), BufferUsages::VERTEX),
            indices: upload(bytemuck::cast_slice(&indices), BufferUsages::INDEX),
            tiles,
            levels,
        })
    }

    pub(super) fn draw(&self, pass: &mut RenderPass<'_>, view: Option<&View>) {
        self.draw_patches(pass, view, false);
    }

    pub(super) fn mirror(&self, pass: &mut RenderPass<'_>, view: &View) {
        self.draw_patches(pass, Some(view), true);
    }

    fn draw_patches(&self, pass: &mut RenderPass<'_>, view: Option<&View>, coarse: bool) {
        pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint32);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        let [near, far] = &self.levels;
        let near = if coarse { far } else { near };
        if let Some(view) = view {
            let frustum = Frustum::new(view.vp.transpose().to_cols_array_2d(), view.eye.into());
            let mut offsets = [0; (TILES * TILES) as usize];
            let [close, distant] = frustum
                .collect(&self.tiles, &mut offsets)
                .unwrap_or_else(|_| unreachable!("one entry per patch"));
            for &offset in offsets.iter().take(close) {
                pass.draw_indexed(near.clone(), offset, 0..1);
            }
            for &offset in offsets.iter().skip(close).take(distant) {
                pass.draw_indexed(far.clone(), offset, 0..1);
            }
        } else {
            for tile in &self.tiles {
                pass.draw_indexed(near.clone(), tile.payload, 0..1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges_stay_watertight_and_triangles_cover_one_tile() {
        for step in [1, 4] {
            let mut mesh = Vec::new();
            patch(&mut mesh, step);
            let mut area = 0.;
            for tri in mesh.as_chunks::<3>().0 {
                let [a, b, c] = tri.map(|k| Vec3::new((k % WIDTH) as f32, (k / WIDTH) as f32, 0.));
                let double = (b - a).cross(c - a).z;
                assert!(double > 0.);
                area += 0.5 * double;
            }
            assert_eq!(area, (EDGE * EDGE) as f32);
            for k in 0..=EDGE {
                for edge in [index(k, 0), index(k, EDGE), index(0, k), index(EDGE, k)] {
                    assert!(mesh.contains(&edge));
                }
            }
        }
    }
}
