//! Two offline simplification passes. Material seams and hard normals keep
//! separate shading vertices while coincident positions share one centroid.
//! Normal and hemisphere coverage are baked from the unsimplified triangles.
use super::{
    Mesh, OVERSIZE, Part, Triple, Vertex, cross, dot,
    math::{add, sub, unit},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub(super) struct Corner {
    pub p: Triple,
    pub n: Triple,
}

pub(super) struct Source {
    pub paint: [f32; 4],
    pub faces: Vec<[Corner; 3]>,
}

fn cell(p: Triple, pitch: f32) -> [u32; 3] {
    p.map(|x| (x / pitch).floor().to_bits())
}

fn key(p: Triple, n: Triple, pitch: f32) -> ([u32; 3], [u32; 3]) {
    (
        cell(p, pitch),
        n.map(|x| ((x + 1.) * 1.5).round().to_bits()),
    )
}

/// Area-weighted high-resolution samples. A long narrow triangle has little
/// effect on the normal of a broad face meeting it at a shallow angle.
#[derive(Default)]
struct Average {
    sum: Triple,
    weight: f32,
}

impl Average {
    fn append(&mut self, v: Triple, area: f32) {
        self.sum = add(self.sum, v.map(|x| x * area));
        self.weight += area;
    }

    fn centroid(&self) -> Triple {
        self.sum.map(|x| x / self.weight)
    }
}

/// A sparse map of the original object's occupied shell. Sampling from
/// the shaded hemisphere gives soft creases around small attachments and
/// a directional detail normal on the simplified mesh at no runtime cost.
struct Shell {
    points: BTreeMap<[u32; 3], Average>,
    pitch: f32,
}

impl Shell {
    fn new(source: &[Source], pitch: f32) -> Self {
        let mut points = BTreeMap::<_, Average>::new();
        for [a, b, c] in source.iter().flat_map(|group| &group.faces) {
            let ab = sub(b.p, a.p);
            let ac = sub(c.p, a.p);
            let n = cross(ab, ac);
            let area = dot(n, n).sqrt();
            if area <= 1e-12 {
                continue;
            }
            let longest = dot(ab, ab).max(dot(ac, ac)).sqrt();
            // The common case is a small fraction of a cell. Larger faces
            // receive an interior grid in addition to the three corners.
            let resolution = (1_u16..=12)
                .find(|&r| f32::from(r) * pitch >= longest)
                .unwrap_or(12);
            let triangle = f32::from(resolution);
            let weight = area / ((triangle + 1.) * (triangle + 2.) * 0.5);
            for u in 0..=resolution {
                for v in 0..=(resolution - u) {
                    let p = add(
                        add(a.p, ab.map(|x| x * f32::from(u) / triangle)),
                        ac.map(|x| x * f32::from(v) / triangle),
                    );
                    points.entry(cell(p, pitch)).or_default().append(p, weight);
                }
            }
        }
        Self { points, pitch }
    }

    fn ambient(&self, p: Triple, n: Triple) -> f32 {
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

pub(super) fn build(source: &[Source], size: Triple) -> Result<Vec<Part>, String> {
    let edge = size.into_iter().fold(0., f32::max);
    let shell = Shell::new(source, edge / 46.);
    source
        .iter()
        .map(|g| {
            let near = reduce(g, edge / 1427., &shell)?;
            let mut far = reduce(g, edge / 38., &shell)?;
            if near.triangles.is_empty() {
                return Err("A material group has no visible triangles at physical scale".into());
            }
            // An entire thin fitting can collapse inside a single coarse cell.
            // Fall back to the original silhouette for this material alone.
            if far.triangles.is_empty() {
                far = reduce(g, edge / 1427., &shell)?;
            } else if far.triangles.len() > 768
                && far.triangles.len() * 5 > near.triangles.len() * 3
            {
                // Regular pitch, such as a cable winding, can line up with
                // the default grid and keep almost the entire source mesh.
                // Try a wider cell only when the projected outline survives.
                let coarse = reduce(g, edge / 21., &shell)?;
                if !coarse.triangles.is_empty()
                    && coarse.triangles.len() * 4 < far.triangles.len() * 3
                    && same_outline(&near, &coarse, edge / 38.)
                {
                    far = coarse;
                }
            }
            Ok(Part::new(g.paint, near, far))
        })
        .collect()
}

// Sample the support function along the faces, edges and corners of a box.
// The projected silhouette may recede by at most one original far cell.
fn same_outline(reference: &Mesh, candidate: &Mesh, tolerance: f32) -> bool {
    let support = |mesh: &Mesh, direction| {
        mesh.vertices
            .iter()
            .map(|v| dot(v.point, direction))
            .fold(f32::NEG_INFINITY, f32::max)
    };
    for x in [-1., 0., 1.] {
        for y in [-1., 0., 1.] {
            for z in [-1., 0., 1.] {
                let Some(d) = unit([x, y, z]) else { continue };
                if (support(reference, d) - support(candidate, d)).abs() > tolerance {
                    return false;
                }
            }
        }
    }
    true
}

fn reduce(source: &Source, pitch: f32, shell: &Shell) -> Result<Mesh, String> {
    let mut positions = BTreeMap::<_, Average>::new();
    let mut normals = BTreeMap::<_, Average>::new();
    for face in &source.faces {
        let [a, b, c] = face.map(|v| v.p);
        let n = cross(sub(b, a), sub(c, a));
        let area = dot(n, n).sqrt();
        if area <= 1e-12 {
            continue;
        }
        for v in face {
            let k = key(v.p, v.n, pitch);
            positions.entry(k.0).or_default().append(v.p, area);
            normals.entry(k).or_default().append(v.n, area);
        }
    }

    let mut output = Mesh::default();
    let mut shared = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for face in &source.faces {
        let [a, b, c] = face.map(|v| v.p);
        let old = cross(sub(b, a), sub(c, a));
        let keys = face.map(|v| key(v.p, v.n, pitch));
        let [Some(a), Some(b), Some(c)] = keys.map(|k| positions.get(&k.0).map(Average::centroid))
        else {
            continue;
        };
        let new = cross(sub(b, a), sub(c, a));
        // A collapsed or flipped triangle would break back-face culling.
        if dot(old, new) <= 0. {
            continue;
        }
        let mut ids = [0; 3];
        for ((key, p), id) in keys.into_iter().zip([a, b, c]).zip(&mut ids) {
            if let Some(&known) = shared.get(&key) {
                *id = known;
                continue;
            }
            let normal = normals
                .get(&key)
                .and_then(|n| unit(n.centroid()))
                .ok_or("Degenerate detail normal")?;
            let next = u16::try_from(output.vertices.len()).map_err(|_| OVERSIZE)?;
            *id = next;
            shared.insert(key, next);
            output.vertices.push(Vertex {
                point: p,
                normal,
                ambient: shell.ambient(p, normal),
            });
        }
        let mut fingerprint = ids;
        fingerprint.sort_unstable();
        if seen.insert(fingerprint) {
            output.triangles.push(ids);
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regular_grids_keep_their_span_without_retaining_every_face() -> Result<(), String> {
        let corner = |x: i16, y: i16| Corner {
            p: [f32::from(x) / 32., f32::from(y) / 32., 0.],
            n: [0., 0., 1.],
        };
        let mut faces = Vec::new();
        for i in -16..16 {
            for j in -16..16 {
                let a = corner(i, j);
                let c = corner(i + 1, j + 1);
                faces.extend([[a, corner(i + 1, j), c], [a, c, corner(i, j + 1)]]);
            }
        }
        let model = build(
            &[Source {
                paint: [1.; 4],
                faces,
            }],
            [1., 1., 0.001],
        )?;
        let sheet = model.first().ok_or("missing sheet")?;
        assert_eq!(sheet.near.triangles.len(), 2048);
        assert!(sheet.far.triangles.len() < 1024);
        assert!(same_outline(&sheet.near, &sheet.far, 1. / 38.));
        Ok(())
    }
    #[test]
    fn area_blends_fine_normals_but_preserves_a_hard_edge() -> Result<(), String> {
        let a = Corner {
            p: [0.; 3],
            n: [0., 0., 1.],
        };
        let b = Corner {
            p: [1., 0., 0.],
            ..a
        };
        let c = Corner {
            p: [0., 1., 0.],
            ..a
        };
        let side = Corner {
            p: [0., 0., 1.],
            n: [1., 0., 0.],
        };
        let tilt = unit([0.16, 0., 1.]).ok_or("unit")?;
        let source = [Source {
            paint: [1.; 4],
            faces: vec![
                [a, b, c],
                [
                    Corner { n: tilt, ..a },
                    c,
                    Corner {
                        p: [-1., 0., 0.],
                        n: tilt,
                    },
                ],
                [Corner { n: side.n, ..a }, Corner { n: side.n, ..c }, side],
            ],
        }];
        let parts = build(&source, [2., 1., 1.])?;
        let Some(g) = parts.first() else {
            return Err("missing geometry".into());
        };
        let at_origin: Vec<_> = g.near.vertices.iter().filter(|v| v.point == a.p).collect();
        assert_eq!(at_origin.len(), 2);
        assert!(
            at_origin
                .iter()
                .any(|v| (0.07..0.09).contains(&v.normal[0]))
        );
        assert!(at_origin.iter().any(|v| v.normal == side.n));
        Ok(())
    }
}
