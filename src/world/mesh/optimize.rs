//! Offline profile preparation. Shared edges stay continuous, while a
//! duplicated vertex preserves a deliberate hard edge.
use super::Vertex;
use glam::Vec3;

pub(super) fn weighted(vertices: &mut [Vertex], triangles: &[[u16; 3]], base: usize) {
    let mut normals = vec![Vec3::ZERO; vertices.len()];
    for face in triangles {
        let [a, b, c] = face.map(|id| {
            let Some(v) = vertices.get(usize::from(id) - base) else {
                unreachable!()
            };
            let [x, y, z, _] = v.bevel;
            Vec3::from_array(v.position) + Vec3::new(x, y, z) * 0.035
        });
        let area = (b - a).cross(c - a);
        for id in face {
            if let Some(n) = normals.get_mut(usize::from(*id) - base) {
                *n += area;
            }
        }
    }
    for (v, normal) in vertices.iter_mut().zip(normals) {
        let analytic = Vec3::from_array(v.normal);
        // Keep the intended circular tangent on the fillet while weighting
        // the adjacent broad panel much more than a narrow corner triangle.
        let blend = if analytic.abs().max_element() > 0.99 {
            0.85
        } else {
            0.25
        };
        v.normal = analytic
            .lerp(normal.normalize(), blend)
            .normalize()
            .to_array();
    }
}

const CACHE: usize = 16;

fn touch(recent: &mut [u16; CACHE], id: u16) -> usize {
    let pos = recent.iter().position(|&old| old == id);
    let len = pos.unwrap_or(CACHE - 1);
    let (shift, _) = recent.split_at_mut(len + 1);
    shift.rotate_right(1);
    recent[0] = id;
    usize::from(pos.is_none())
}

fn misses(indices: &[u16]) -> usize {
    let mut recent = [u16::MAX; CACHE];
    indices.iter().map(|&id| touch(&mut recent, id)).sum()
}

/// Reorder adjacent triangles for vertex reuse, then store the vertices in
/// order of first use. Preserve winding, and keep the original order when
/// the candidate is worse for a small post-transform cache.
pub(super) fn reorder(vertices: &mut [Vertex], indices: &mut [u16], base: usize) {
    let faces = indices.as_chunks::<3>().0;
    let mut edges = vec![Vec::new(); vertices.len()];
    for (i, face) in faces.iter().enumerate() {
        for &id in face {
            if let Some(list) = edges.get_mut(usize::from(id) - base) {
                list.push(i);
            }
        }
    }
    let mut seen = vec![false; faces.len()];
    let mut recent = [u16::MAX; CACHE];
    let mut order = Vec::with_capacity(indices.len());
    for first in 0..faces.len() {
        let mut next = Some(first);
        while let Some(i) = next {
            let Some(mark) = seen.get_mut(i) else {
                unreachable!()
            };
            if *mark {
                break;
            }
            *mark = true;
            let Some(face) = faces.get(i) else {
                unreachable!()
            };
            order.extend_from_slice(face);
            for &id in face {
                touch(&mut recent, id);
            }
            next = face
                .iter()
                .filter_map(|&id| edges.get(usize::from(id) - base))
                .flatten()
                .copied()
                .filter(|&i| seen.get(i) == Some(&false))
                .max_by_key(|&i| {
                    faces
                        .get(i)
                        .map(|t| t.iter().filter(|v| recent.contains(v)).count())
                });
        }
    }
    if misses(&order) < misses(indices) {
        indices.copy_from_slice(&order);
    }

    let original = vertices.to_vec();
    let mut stream = vertices
        .iter_mut()
        .zip(u16::try_from(base).unwrap_or_default()..);
    let mut remap = vec![None; original.len()];
    for id in indices {
        let local = usize::from(*id) - base;
        let (Some(slot), Some(v)) = (remap.get_mut(local), original.get(local)) else {
            unreachable!()
        };
        *id = *slot.get_or_insert_with(|| {
            let Some((out, new)) = stream.next() else {
                unreachable!()
            };
            *out = *v;
            new
        });
    }
}
