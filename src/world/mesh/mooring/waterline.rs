//! Slice each floating model at mean water level once. Planks, keels and
//! interior trim can be separate meshes, so take the convex envelope of
//! all crossings. This suits these single-hulled boats. Do not bridge two
//! hulls of a catamaran with the same outline.
use super::{BUOY_SIZE, Batch, Shape, Vec2, Vec3, asset};

#[derive(Clone, Default)]
pub(in crate::world) struct Outline {
    pub(in crate::world) pivot: Vec2,
    pub(in crate::world) buoy: bool,
    low: Vec2,
    high: Vec2,
    // Outward unit normal and signed support along that normal.
    edges: Vec<Vec3>,
}

fn chain(points: impl Iterator<Item = Vec2>) -> Vec<Vec2> {
    let mut hull = Vec::<Vec2>::new();
    for p in points {
        while let [.., a, b] = hull.as_slice() {
            if (*b - *a).perp_dot(p - *b) > 0. {
                break;
            }
            hull.pop();
        }
        hull.push(p);
    }
    hull.pop();
    hull
}

impl Outline {
    fn new(mut points: Vec<Vec2>) -> Self {
        points.sort_unstable_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
        points.dedup();
        let mut hull = chain(points.iter().copied());
        hull.extend(chain(points.iter().rev().copied()));
        if hull.len() < 3 {
            return Self::default();
        }
        let mut outline = Self {
            pivot: Vec2::ZERO,
            buoy: false,
            low: Vec2::splat(f32::INFINITY),
            high: Vec2::splat(f32::NEG_INFINITY),
            edges: Vec::with_capacity(hull.len()),
        };
        for (&a, &b) in hull.iter().zip(hull.iter().cycle().skip(1)) {
            outline.low = outline.low.min(a);
            outline.high = outline.high.max(a);
            let normal = (a - b).perp().normalize_or_zero();
            outline.edges.push(normal.extend(normal.dot(a)));
        }
        outline
    }

    pub(in crate::world) fn bounds(&self) -> (Vec2, Vec2) {
        (self.low, self.high)
    }

    pub(in crate::world) fn valid(&self) -> bool {
        self.edges.len() >= 3
    }

    /// Intersect one row with the half-planes of the waterline. Cost depends
    /// on the number of edges per row, regardless of the number of wet cells.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Clipped to the caller's rectangular grid"
    )]
    pub(in crate::world) fn stamp(
        &self,
        origin: Vec2,
        pitch: f32,
        [width, height]: [usize; 2],
        padding: f32,
        mut visit: impl FnMut(usize),
    ) {
        // Include nodes exactly on a slanted edge after transforming the
        // packed vertices. At 100 m this adds less than 0.05 mm.
        let padding = padding + 4. * f32::EPSILON * origin.abs().max_element().max(1.);
        let lo = ((self.low - origin - padding) / pitch).max(Vec2::ZERO);
        let hi = ((self.high - origin + padding) / pitch)
            .min(Vec2::new(width as f32 - 1., height as f32 - 1.));
        if !self.valid() || !lo.cmple(hi).all() {
            return;
        }
        for y in lo.y.ceil() as usize..=hi.y as usize {
            let at = origin.y + y as f32 * pitch;
            let mut left = lo.x;
            let mut right = hi.x;
            for &n in &self.edges {
                let b = n.z + padding - at * n.y - origin.x * n.x;
                if n.x > 0. {
                    right = right.min(b / (pitch * n.x));
                } else if n.x < 0. {
                    left = left.max(b / (pitch * n.x));
                } else if b < 0. {
                    left = f32::INFINITY;
                }
                if left > right {
                    break;
                }
            }
            if left <= right {
                for x in left.ceil() as usize..=right as usize {
                    visit(x + y * width);
                }
            }
        }
    }
}

pub(super) fn outlines(
    batch: &Batch,
    tags: &[u32],
    planes: &[frottle_flight::Mooring],
) -> Vec<Outline> {
    let mut points = vec![(Vec::<Vec2>::new(), false); planes.len()];
    for (surface, &tag) in batch.surfaces().zip(tags) {
        let Some(slot) = ((tag >> 24) & 31).checked_sub(1) else {
            continue;
        };
        let Some((hits, buoy)) = points.get_mut(slot as usize) else {
            continue;
        };
        if let Shape::Imported(model, group) = surface.shape {
            let Some(part) = asset::part(model, group) else {
                continue;
            };
            let scale = surface.size / Vec3::from_array(part.size);
            let centre = Vec3::from_array(part.center);
            let mesh = &part.near;
            let vertex = |i: u16| {
                let p = mesh
                    .vertices
                    .get(usize::from(i))
                    .unwrap_or_else(|| unreachable!("verified triangle"));
                surface.center + surface.rotation * (scale * (Vec3::from_array(p.point) - centre))
            };
            for triangle in &mesh.triangles {
                let [a, b, c] = triangle.map(vertex);
                for (u, v) in [(a, b), (b, c), (c, a)] {
                    if (u.z < 0.) != (v.z < 0.) {
                        hits.push(u.lerp(v, u.z / (u.z - v.z)).truncate());
                    }
                }
            }
        } else if matches!(surface.shape, Shape::Sphere) && surface.size == BUOY_SIZE {
            *buoy = true;
            for j in 0..24 {
                let normal = Vec2::from_angle(j as f32 * std::f32::consts::TAU / 24.);
                hits.push(surface.center.truncate() + normal * BUOY_SIZE.x * 0.5);
            }
        }
    }
    points
        .into_iter()
        .zip(planes)
        .map(|((points, buoy), hull)| Outline {
            pivot: Vec3::from_array(hull.pivot_m()).truncate(),
            buoy,
            ..Outline::new(points)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raster_clips_a_slanted_waterline_without_closing_the_gap_beside_it() {
        let outline = Outline::new(vec![
            Vec2::NEG_X,
            Vec2::Y,
            Vec2::X,
            Vec2::NEG_Y,
            Vec2::ZERO,
            Vec2::X,
        ]);
        for offset in [-1.25, -0.75, 0.625, 2.5] {
            let start = Vec2::new(offset, -1.125);
            let mut result = [false; 17 * 15];
            outline.stamp(start, 0.125, [17, 15], 0., |i| {
                let Some(cell) = result.get_mut(i) else {
                    unreachable!("clipped raster")
                };
                *cell = true;
            });
            for (i, &found) in result.iter().enumerate() {
                let p = start + Vec2::new((i % 17) as f32, (i / 17) as f32) * 0.125;
                assert_eq!(found, p.abs().element_sum() <= 1., "{p:?}");
            }
        }
    }
}
