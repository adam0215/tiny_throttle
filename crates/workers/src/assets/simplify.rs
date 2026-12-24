//! Two offline simplification passes. Material seams and hard normals keep
//! separate shading vertices while coincident positions share one centroid.
//! Normal and hemisphere coverage are baked from the unsimplified triangles.
use super::{
    Mesh, OVERSIZE, Part, Triple, Vertex, cross, dot,
    math::{add, sub, unit},
};
use std::collections::{BTreeMap, BTreeSet};

mod outline;
mod shell;
use outline::{Grid, same_outline};
use shell::Shell;

#[derive(Clone, Copy)]
pub(super) struct Corner {
    pub p: Triple,
    pub n: Triple,
}

pub(super) struct Source {
    pub paint: [f32; 4],
    pub faces: Vec<[Corner; 3]>,
}

// A glTF mirror can produce -0.0. Canonicalize it before using float
// bits as spatial keys to keep adjacent faces welded on the mirror plane.
fn cell(p: Triple, pitch: f32) -> [u32; 3] {
    p.map(|x| ((x / pitch).floor() + 0.).to_bits())
}

fn key(p: Triple, n: Triple, grid: &Grid) -> ([u32; 3], [u32; 3]) {
    (grid.key(p), n.map(|x| ((x + 1.) * 1.5).round().to_bits()))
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

pub(super) fn build(source: &[Source], size: Triple) -> Result<Vec<Part>, String> {
    let edge = size.into_iter().fold(0., f32::max);
    let shell = Shell::new(source, edge / 46.);
    source
        .iter()
        .map(|g| {
            let faces = g.faces.iter().map(|face| {
                face.map(|v| Vertex {
                    point: v.p,
                    normal: v.n,
                    ambient: 1.,
                })
            });
            let near = reduce(faces, &Grid::new(edge / 1427.), Some(&shell))?;
            if near.triangles.is_empty() {
                return Err("A material group has no visible triangles at physical scale".into());
            }
            let far = distant(&near, edge)?;
            Ok(Part::new(g.paint, near, far))
        })
        .collect()
}

fn distant(near: &Mesh, edge: f32) -> Result<Mesh, String> {
    simplify(near, edge / 38., Some(edge / 21.))
}

pub(super) fn horizon(near: &Mesh, edge: f32) -> Result<Mesh, String> {
    simplify(near, edge / 16., None)
}

fn simplify(near: &Mesh, tolerance: f32, wider: Option<f32>) -> Result<Mesh, String> {
    let faces = near.triangles.iter().filter_map(|triangle| {
        let [a, b, c] = triangle.map(|index| near.vertices.get(usize::from(index)).copied());
        Some([a?, b?, c?])
    });
    let mut grid = Grid::new(tolerance);
    let mut far = reduce(faces.clone(), &grid, None)?;
    // Regular pitch, such as a cable winding, can line up with the
    // default grid. Accept a wider cell only if its silhouette survives.
    if let Some(pitch) = wider
        && far.triangles.len() > 768
        && far.triangles.len() * 5 > near.triangles.len() * 3
    {
        let coarse = reduce(faces.clone(), &Grid::new(pitch), None)?;
        if !coarse.triangles.is_empty()
            && coarse.triangles.len() * 4 < far.triangles.len() * 3
            && same_outline(near, &coarse, tolerance)
        {
            return Ok(coarse);
        }
    }
    for divisions in [2., 4., 8., 16., 32.] {
        if !grid.refine(near, &far, divisions) {
            break;
        }
        far = reduce(faces.clone(), &grid, None)?;
    }
    if !same_outline(near, &far, tolerance) {
        return Ok(near.clone());
    }
    Ok(far)
}

// Baked visibility belongs to a surface sample. A far centroid can lie
// inside another fitting, so transfer the near samples with area weights
// instead of querying the high-resolution shell again at that centroid.
fn reduce(
    faces: impl Iterator<Item = [Vertex; 3]> + Clone,
    grid: &Grid,
    shell: Option<&Shell>,
) -> Result<Mesh, String> {
    let mut positions = BTreeMap::<_, Average>::new();
    let mut normals = BTreeMap::<_, (Average, f32)>::new();
    for face in faces.clone() {
        let [a, b, c] = face.map(|v| v.point);
        let n = cross(sub(b, a), sub(c, a));
        let area = dot(n, n).sqrt();
        if area <= 1e-12 {
            continue;
        }
        for v in face {
            let k = key(v.point, v.normal, grid);
            positions.entry(k.0).or_default().append(v.point, area);
            let (average, visibility) = normals.entry(k).or_default();
            average.append(v.normal, area);
            *visibility += v.ambient * area;
        }
    }

    let mut output = Mesh::default();
    let mut shared = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for face in faces {
        let [a, b, c] = face.map(|v| v.point);
        let old = cross(sub(b, a), sub(c, a));
        let keys = face.map(|v| key(v.point, v.normal, grid));
        let [Some(a), Some(b), Some(c)] = keys.map(|k| positions.get(&k.0).map(Average::centroid))
        else {
            continue;
        };
        let new = cross(sub(b, a), sub(c, a));
        // A collapsed or flipped triangle would break back-face culling.
        if dot(old, new) <= 0. {
            continue;
        }
        let Some(plane) = unit(new) else { continue };
        let mut ids = [0; 3];
        for ((key, p), id) in keys.into_iter().zip([a, b, c]).zip(&mut ids) {
            let (sample, visibility) = normals.get(&key).ok_or("Missing detail sample")?;
            let mut normal = unit(sample.centroid()).ok_or("Degenerate detail normal")?;
            // A narrow triangle can turn almost edge-on after clustering.
            // Reflect an inverted normal into its new hemisphere. Only that
            // corner splits, preserving its tangential detail and neighbours.
            let d = dot(plane, normal);
            if d < 0. {
                normal = unit(sub(normal, plane.map(|u| 2. * d * u))).unwrap_or(plane);
            }
            let shading = (key.0, normal.map(f32::to_bits));
            if let Some(&known) = shared.get(&shading) {
                *id = known;
                continue;
            }
            let ambient = shell.map_or_else(
                || (visibility / sample.weight).clamp(0., 1.),
                |shell| shell.ambient(p, normal),
            );
            let next = u16::try_from(output.vertices.len()).map_err(|_| OVERSIZE)?;
            if next == u16::MAX {
                return Err(OVERSIZE.into());
            }
            *id = next;
            shared.insert(shading, next);
            output.vertices.push(Vertex {
                point: p,
                normal,
                ambient,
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
    fn transferred_normals_stay_on_the_visible_side() -> Result<(), String> {
        let v = |x, y| Corner {
            p: [x, y, 0.],
            n: [0., 0., -1.],
        };
        let face = Source {
            paint: [1.; 4],
            faces: vec![[v(0., 0.), v(1., 0.), v(0., 1.)]],
        };
        let model = build(&[face], [1., 1., 0.001])?;
        let p = model.first().ok_or("missing triangle")?;
        assert!(
            p.near
                .vertices
                .iter()
                .chain(&p.far.vertices)
                .all(|v| v.normal[2] > 0.)
        );
        Ok(())
    }

    #[test]
    fn large_receivers_do_not_leave_holes_in_baked_occlusion() {
        let v = |x, y| Corner {
            p: [x, y, 0.],
            n: [0., 0., 1.],
        };
        let a = v(-5., -5.);
        let c = v(5., 5.);
        let wall = Source {
            paint: [1.; 4],
            faces: vec![[a, v(5., -5.), c], [a, c, v(-5., 5.)]],
        };
        let shell = Shell::new(&[wall], 10. / 46.);
        for i in -28_i16..=28 {
            let at = [f32::from(i) * 0.109, 0.39, 0.11];
            let ambient = shell.ambient(at, [0., 0., -1.]);
            assert!(ambient < 0.91, "occlusion {ambient} at {at:?}");
            assert_eq!(shell.ambient(at, [0., 0., 1.]), 1.);
        }
    }

    #[test]
    fn distant_visibility_transfers_from_each_near_face() -> Result<(), String> {
        let v = |x, y, ambient| Vertex {
            point: [x, y, 0.],
            normal: [0., 0., 1.],
            ambient,
        };
        let mut mesh = Mesh::default();
        for (offset, ambient) in [(0.007, 0.3), (0.012, 0.8)] {
            mesh.vertices.extend([
                v(offset, offset, ambient),
                v(1. + offset, offset, ambient),
                v(offset, 1. + offset, ambient),
            ]);
        }
        mesh.triangles.extend([[0, 1, 2], [3, 4, 5]]);
        let far = distant(&mesh, 2.)?;
        assert_eq!(far.triangles.len(), 1);
        assert!(far.vertices.iter().all(|v| (v.ambient - 0.55).abs() < 1e-5));
        Ok(())
    }

    #[test]
    fn separate_thin_rail_keeps_its_span_at_distance() -> Result<(), String> {
        let v = |x, y| Corner {
            p: [x, y, 0.],
            n: [0., 0., 1.],
        };
        let strip = |x, y, width, height| {
            let a = v(x, y);
            let b = v(x + width, y + height);
            [[a, v(x + width, y), b], [a, b, v(x, y + height)]]
        };
        let mut faces = Vec::from(strip(-1., -0.5, 0.45, 1.));
        faces.extend(strip(0.13, 0.011, 0.87, 0.004));
        let parts = build(
            &[Source {
                paint: [1.; 4],
                faces,
            }],
            [2., 1., 0.001],
        )?;
        let p = parts.first().ok_or("missing rail")?;
        assert!(same_outline(&p.near, &p.far, 2. / 38.));
        Ok(())
    }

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
