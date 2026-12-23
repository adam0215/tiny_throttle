//! Refine only where quantization would erase a silhouette. This matters for
//! disconnected details sharing one material, such as a steel rail and its
//! supporting columns. Refining the entire material would bring back every
//! bolt along with the missing span.
use super::{Mesh, Triple, cell, dot, unit};
use std::collections::BTreeMap;

pub(super) struct Grid {
    pitch: f32,
    divisions: BTreeMap<[u32; 3], f32>,
}

impl Grid {
    pub(super) fn new(pitch: f32) -> Self {
        Self {
            pitch,
            divisions: BTreeMap::new(),
        }
    }

    pub(super) fn key(&self, point: Triple) -> [u32; 3] {
        let parent = cell(point, self.pitch);
        let Some(&n) = self.divisions.get(&parent) else {
            return parent;
        };
        // Powers of two give each child a distinct, exact fractional address
        // inside its parent. Shared corners on the boundary always agree.
        point.map(|x| ((x / self.pitch * n).floor() / n + 0.).to_bits())
    }

    pub(super) fn refine(&mut self, near: &Mesh, far: &Mesh, divisions: f32) -> bool {
        let missing: Vec<_> = directions()
            .filter_map(|d| {
                let edge = support(far, d);
                (support(near, d) > edge + self.pitch).then_some((d, edge))
            })
            .collect();
        if missing.is_empty() {
            return false;
        }
        for v in &near.vertices {
            if missing.iter().any(|&(d, edge)| dot(v.point, d) > edge) {
                self.divisions.insert(cell(v.point, self.pitch), divisions);
            }
        }
        true
    }
}

// Sample the support function along the faces, edges and corners of a box.
fn directions() -> impl Iterator<Item = Triple> {
    let axes = [-1., 0., 1.];
    axes.into_iter().flat_map(move |x| {
        axes.into_iter()
            .flat_map(move |y| axes.into_iter().filter_map(move |z| unit([x, y, z])))
    })
}

fn support(mesh: &Mesh, direction: Triple) -> f32 {
    mesh.vertices
        .iter()
        .map(|v| dot(v.point, direction))
        .fold(f32::NEG_INFINITY, f32::max)
}

pub(super) fn same_outline(reference: &Mesh, candidate: &Mesh, tolerance: f32) -> bool {
    directions().all(|d| (support(reference, d) - support(candidate, d)).abs() <= tolerance)
}
