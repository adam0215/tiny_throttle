//! Bake the hemisphere coverage of each high-resolution surface before
//! simplification. Each source triangle contributes exactly its area, even
//! when a wall and a centimetre-wide railing occupy the same cell.
use super::{Average, Source, Triple, add, cell, cross, dot, sub};
use std::collections::BTreeMap;

pub(super) struct Shell {
    points: BTreeMap<[u32; 3], Average>,
    pitch: f32,
}

fn divisions(length: f32, interval: f32) -> u16 {
    (1..=128)
        .find(|&n| f32::from(n) * interval >= length)
        .unwrap_or(128)
}

impl Shell {
    pub(super) fn new(source: &[Source], pitch: f32) -> Self {
        let mut points = BTreeMap::<_, Average>::new();
        // Many disconnected, overlapping sheets may all span the full
        // model. Bound aggregate work by their squared longest edges.
        let triangles = source
            .iter()
            .flat_map(|group| &group.faces)
            .filter_map(|face| {
                let [a, b, c] = face.map(|v| v.p);
                [(a, b, c), (b, c, a), (c, a, b)]
                    .into_iter()
                    .map(|(origin, end, apex)| {
                        let base = sub(end, origin);
                        (dot(base, base), origin, base, sub(apex, origin))
                    })
                    .max_by(|a, b| a.0.total_cmp(&b.0))
            });
        let span_sum = triangles.clone().map(|(d, ..)| d).sum::<f32>();
        let interval = (pitch * 0.67).max((span_sum / 3_000_000.).sqrt());
        for (span, a, ab, ac) in triangles {
            let n = cross(ab, ac);
            let area = dot(n, n).sqrt();
            if area <= 1e-12 {
                continue;
            }
            // Scan parallel to the longest edge. Rows narrow towards the
            // apex. A thin brace therefore costs one row across its width
            // and broad faces cannot leave periodic holes in the shell.
            let width = span.sqrt();
            let rows = divisions(area / width, interval);
            for row in 0..rows {
                let t = (f32::from(row) + 0.5) / f32::from(rows);
                let columns = divisions(width * (1. - t), interval);
                let weight = area * 2. * (1. - t) / f32::from(rows) / f32::from(columns);
                let origin = add(a, ac.map(|v| v * t));
                for column in 0..columns {
                    let s = (f32::from(column) + 0.5) * (1. - t) / f32::from(columns);
                    let p = add(origin, ab.map(|v| v * s));
                    points.entry(cell(p, pitch)).or_default().append(p, weight);
                }
            }
        }
        Self { points, pitch }
    }

    pub(super) fn ambient(&self, p: Triple, n: Triple) -> f32 {
        let mut coverage = 0.;
        let patch = self.pitch * self.pitch;
        for i in -1_i16..=1 {
            for j in -1_i16..=1 {
                for k in -1_i16..=1 {
                    let probe = add(p, [i, j, k].map(|x| f32::from(x) * self.pitch));
                    let Some(sample) = self.points.get(&cell(probe, self.pitch)) else {
                        continue;
                    };
                    let r = sub(sample.centroid(), p);
                    let d2 = dot(r, r);
                    let facing = (dot(n, r) - self.pitch * 0.055).max(0.);
                    coverage += facing * sample.weight.min(patch)
                        / ((d2 + 0.39 * patch) * (d2 + patch * 0.01).sqrt());
                }
            }
        }
        // Display-referred attenuation. Preserve shadow detail when local
        // crease darkening combines with baked ambient and direct shadows.
        0.59 + 0.41 / (1. + coverage * 0.49)
    }
}
