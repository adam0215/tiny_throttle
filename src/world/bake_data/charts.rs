//! Per-face lightmaps. Adjacent equal-sized charts store incoming light and
//! first-order directional visibility. Texel centres span the closed face
//! interval, keeping even the bevel samples inside their own rectangle.
use super::{
    super::mesh::Surface,
    Quality, Volume, bricks,
    field::{Grid, pack},
};
use glam::{Vec2, Vec3, Vec4};

struct Face {
    key: usize,
    center: Vec3,
    n: Vec3,
    u: Vec3,
    v: Vec3,
    size: Vec2,
    w: u32,
    h: u32,
    x: u32,
    y: u32,
}

impl Face {
    fn visit(&self, mut write: impl FnMut(usize, Vec3)) {
        let start =
            self.center + self.n * 0.12 - 0.5 * (self.u * self.size.x + self.v * self.size.y);
        let du = self.u * (self.size.x / (self.w - 1) as f32);
        let dv = self.v * (self.size.y / (self.h - 1) as f32);
        for y in 0..self.h {
            for x in 0..self.w {
                write(
                    (x + self.w * y) as usize,
                    start + du * x as f32 + dv * y as f32,
                );
            }
        }
    }

    fn descriptor(&self) -> [u8; 4] {
        (self.x | self.y << 11 | (self.w - 1) << 22 | (self.h - 1) << 27).to_le_bytes()
    }

    fn contact(&self, other: &Surface, moments: &mut [Vec4], oriented: bool) {
        let delta = other.center - self.center;
        let half = 0.5 * other.size.abs();
        let bounds = |d: Vec3| (other.rotation.conjugate() * d).abs().dot(half);
        let w = delta.dot(self.n);
        let depth = bounds(self.n);
        let reach = (depth * 2. + 0.045).min(0.35);
        if w + depth < 0.0005 || w - depth >= reach {
            return;
        }
        let offset = Vec2::new(delta.dot(self.u), delta.dot(self.v));
        let span = Vec2::new(bounds(self.u), bounds(self.v));
        let pitch = self.size / Vec2::new((self.w - 1) as f32, (self.h - 1) as f32);
        let center = (offset + 0.5 * self.size) / pitch;
        let radius = (span + reach) / pitch;
        let lo = (center - radius).max(Vec2::ZERO).as_uvec2();
        let hi = (center + radius + 1.)
            .max(Vec2::ZERO)
            .as_uvec2()
            .min(glam::UVec2::new(self.w, self.h));
        let separation = (w - depth).max(0.);
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                let v = (Vec2::new(x as f32, y as f32) - center) * pitch;
                let tangent = self.u * v.x + self.v * v.y;
                let gap = if oriented {
                    // Only use the projected bounds to cull texels. A sloping
                    // brace touches the wall at its foot, not along its length.
                    super::apron::distance(other, tangent - self.n * w)
                } else if other.uses_round_proxy()
                    && (other.rotation * Vec3::Z).dot(self.n).abs() > 0.99
                {
                    v.length() - span.max_element()
                } else {
                    (v.abs() - span).max(Vec2::ZERO).length()
                };
                let d = separation.max(gap);
                if d >= reach {
                    continue;
                }
                let amount = (1. - d / reach).powi(2) * 0.82;
                let dir = tangent.normalize_or_zero();
                if let Some(pixel) = moments.get_mut((x + self.w * y) as usize) {
                    *pixel += dir.extend(1.) * amount;
                }
            }
        }
    }
}

pub(super) struct Layout {
    pub size: u32,
    pub height: u32,
    pub texels: usize,
    faces: Vec<Face>,
    volume: Volume,
}

impl Layout {
    pub(super) fn new(surfaces: &[Surface], quality: Quality, volume: Volume) -> Self {
        let size = if quality == Quality::Quick && volume.span <= 192. {
            1024
        } else {
            2048
        };
        let limit = Vec2::splat(if quality == Quality::Quick { 16. } else { 32. });
        let mut faces = Vec::new();
        let mut texels = 0;
        for (i, s) in surfaces.iter().enumerate() {
            if s.uses_round_proxy() || s.size.max_element() < 0.1 {
                continue;
            }
            let [x, y, z] = s.size.abs().to_array();
            for (axis, (n, u, v, depth, width, height)) in [
                (Vec3::X, Vec3::Y, Vec3::Z, x, y, z),
                (Vec3::Y, Vec3::X, Vec3::Z, y, x, z),
                (Vec3::Z, Vec3::X, Vec3::Y, z, x, y),
            ]
            .into_iter()
            .enumerate()
            {
                if width.min(height) < 0.04 {
                    continue;
                }
                let extent = Vec2::new(width, height);
                let density = if extent.max_element() <= 0.9 {
                    40.
                } else {
                    10.
                };
                let pixels = (extent * density * (size as f32 / 2048.) + 1.)
                    .clamp(Vec2::splat(2.), limit)
                    .as_uvec2();
                for (side, sign) in [-1., 1.].into_iter().enumerate() {
                    let n = (s.rotation * n) * sign;
                    faces.push(Face {
                        key: volume.count() + i * 6 + axis * 2 + side,
                        center: s.center + n * depth * 0.5,
                        n,
                        u: s.rotation * u,
                        v: s.rotation * v,
                        size: extent,
                        w: pixels.x,
                        h: pixels.y,
                        x: 0,
                        y: 0,
                    });
                }
            }
        }
        let header = volume.count() + surfaces.len() * 6;
        if quality == Quality::Quality {
            // Increasing density before the global fit can steal samples
            // from large receivers (notably the assembly hall floor). Only
            // spend spare space, reserving the same margin for shelf packing.
            let room = (size as usize * size as usize).saturating_sub(header) as f32 * 0.90;
            let refined = |face: &Face| {
                let pixels = (face.size * 15. + 1.)
                    .clamp(Vec2::splat(2.), limit)
                    .as_uvec2();
                (face.w.max(pixels.x), face.h.max(pixels.y))
            };
            let wanted: usize = faces
                .iter()
                .map(|f| {
                    let (w, h) = refined(f);
                    2 * (w * h) as usize
                })
                .sum();
            if wanted as f32 <= room {
                for face in &mut faces {
                    (face.w, face.h) = refined(face);
                }
            }
        }
        if volume.span > 192. {
            // Reserve descriptor space first, then rescale all faces together.
            // This avoids dropping entire neighbourhoods at the end of a scene.
            let rows = if quality == Quality::Quick {
                1024
            } else {
                2048
            };
            let room = (size as usize * rows).saturating_sub(header) as f32 * 0.90;
            for _ in 0..4 {
                let used: usize = faces.iter().map(|f| 2 * (f.w * f.h) as usize).sum();
                if (used as f32) <= room {
                    break;
                }
                let factor = (room / (used as f32)).sqrt();
                for f in &mut faces {
                    let dims = (Vec2::new(f.w as f32, f.h as f32) * factor)
                        .max(Vec2::splat(2.))
                        .as_uvec2();
                    f.w = dims.x;
                    f.h = dims.y;
                }
            }
        }
        // Descending-height shelves. Oversize Studio scenes fall back to
        // volume sampling for any faces which do not fit the bounded atlas.
        faces.sort_unstable_by_key(|f| std::cmp::Reverse(f.h));
        let mut y = u32::try_from(header).unwrap_or(u32::MAX).div_ceil(size);
        let mut x = 0;
        let mut height = 0;
        faces.retain_mut(|f| {
            if x + 2 * f.w > size {
                x = 0;
                y += height;
                height = 0;
            }
            if y + f.h > size {
                return false;
            }
            f.x = x;
            f.y = y;
            height = height.max(f.h);
            x += 2 * f.w;
            texels += (f.w * f.h) as usize;
            true
        });
        Self {
            size,
            height: (y + height).min(size),
            texels,
            faces,
            volume,
        }
    }

    pub(super) fn occlusion(&self, surfaces: &[(usize, Surface)], oriented: bool) -> Vec<u8> {
        let mut result = Vec::with_capacity(self.texels * 4);
        // Use the same spatial partition as the near field. A long beam may
        // occupy many cells but contributes at most once to each receiver.
        let mut bins = bricks::Bins::new(self.volume);
        for (i, (_, s)) in surfaces.iter().enumerate() {
            let half = ((s.rotation * Vec3::X).abs() * s.size.x
                + (s.rotation * Vec3::Y).abs() * s.size.y
                + (s.rotation * Vec3::Z).abs() * s.size.z)
                * 0.5;
            self.volume
                .visit(s.center - half, s.center + half, |id| bins.add(id, i));
        }
        let mut seen = vec![0; surfaces.len()];
        let mut moments = Vec::new();
        for face in &self.faces {
            let count = (face.w * face.h) as usize;
            moments.clear();
            moments.resize(count, Vec4::ZERO);
            let half = 0.5 * (face.u.abs() * face.size.x + face.v.abs() * face.size.y) + 0.36;
            self.volume
                .visit(face.center - half, face.center + half, |id| {
                    let Some(bin) = bins.at(id) else {
                        return;
                    };
                    for &i in bin {
                        let Some(stamp) = seen.get_mut(i) else {
                            continue;
                        };
                        if *stamp == face.key {
                            continue;
                        }
                        *stamp = face.key;
                        if let Some((id, s)) = surfaces.get(i)
                            && *id != (face.key - self.volume.count()) / 6
                        {
                            face.contact(s, &mut moments, oriented);
                        }
                    }
                });
            for b in &moments {
                result.extend(pack(0.5 + 0.5 * b.truncate() / (1. + b.w), 1. / (1. + b.w)));
            }
        }
        result
    }

    pub(super) fn build(
        &self,
        grid: Grid,
        indirect: &[u8],
        bent: &[u8],
        contact: &[u8],
        bricks: &bricks::Layout,
    ) -> Vec<u8> {
        let mut pixels = vec![0; (self.size * self.height * 4) as usize];
        bricks.write_table(&mut pixels);
        let atlas = pixels.as_chunks_mut::<4>().0;
        let mut offset = 0;
        for f in &self.faces {
            if let Some(slot) = atlas.get_mut(f.key) {
                *slot = f.descriptor();
            }
            f.visit(|i, p| {
                let at = (f.y as usize + i / f.w as usize) * self.size as usize
                    + f.x as usize
                    + i % f.w as usize;
                let effects = read(contact, offset + i);
                let mut light = Vec4::ZERO;
                let mut direction = Vec4::ZERO;
                let weight = grid.interpolate(p, f.n, |idx, t| {
                    light += read(indirect, idx) * t;
                    direction += read(bent, idx) * t;
                });
                light /= weight;
                direction /= weight;
                let visibility = direction.w;
                let axis = (direction.truncate() * 2. - 1. + (effects.truncate() * 2. - 1.) * 1.4)
                    .normalize_or_zero();
                let ao = effects.w * (0.42 + 0.58 * visibility);
                if let Some(texel) = atlas.get_mut(at) {
                    *texel = pack(light.truncate(), light.w);
                }
                if let Some(texel) = atlas.get_mut(at + f.w as usize) {
                    *texel = pack(0.5 + axis * 0.5, ao);
                }
            });
            offset += (f.w * f.h) as usize;
        }
        pixels
    }
}

fn read(data: &[u8], idx: usize) -> Vec4 {
    let rgba = data
        .as_chunks::<4>()
        .0
        .get(idx)
        .copied()
        .unwrap_or_default();
    Vec4::from_array(rgba.map(f32::from)) / 255.
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::blueprint::Scene;

    #[test]
    fn a_sloped_stay_darkens_only_its_foot_on_the_receiving_face() -> Result<(), &'static str> {
        use crate::world::mesh::Batch;
        use std::f32::consts::{FRAC_PI_4, SQRT_2};

        let face = Face {
            key: 0,
            center: Vec3::new(1., -3., 7.),
            n: Vec3::Z,
            u: Vec3::X,
            v: Vec3::Y,
            size: Vec2::splat(2.),
            w: 9,
            h: 9,
            x: 0,
            y: 0,
        };
        // The ends project to columns 1 and 7, 1.5 m apart. Only the
        // lower end intersects the face. Mirror the tilt to test both.
        for (angle, foot, high) in [(FRAC_PI_4, 1, 7), (-FRAC_PI_4, 7, 1)] {
            let mut batch = Batch::default();
            batch.oriented(
                face.center + 0.75 * Vec3::Z,
                Vec3::new(0.1, 0.1, 1.5 * SQRT_2),
                glam::Quat::from_rotation_y(angle),
                [1.; 4],
            );
            let stay = batch.surfaces().next().ok_or("missing stay")?;
            let mut moments = [Vec4::ZERO; 81];
            face.contact(&stay, &mut moments, true);
            let row = moments.get(36..45).ok_or("missing central row")?;
            assert!(row.get(foot).is_some_and(|p| p.w > 0.81));
            assert_eq!(row.get(4), Some(&Vec4::ZERO));
            assert_eq!(row.get(high), Some(&Vec4::ZERO));
        }
        Ok(())
    }

    #[test]
    fn both_presets_fit_all_eligible_blueprint_faces() {
        let scene = Scene::new();
        let geometry: Vec<_> = scene.batch.surfaces().collect();
        let eligible: usize = geometry
            .iter()
            .filter(|s| !s.uses_round_proxy() && s.size.max_element() >= 0.1)
            .map(|s| {
                let [x, y, z] = s.size.to_array();
                [x.min(y), y.min(z), z.min(x)]
                    .into_iter()
                    .filter(|&w| w >= 0.04)
                    .count()
                    * 2
            })
            .sum();
        for quality in [Quality::Quick, Quality::Quality] {
            let layout = Layout::new(
                &geometry,
                quality,
                Volume::new(crate::world::Place::Blueprint),
            );
            assert_eq!(layout.faces.len(), eligible, "{quality:?}");
        }
    }
}
