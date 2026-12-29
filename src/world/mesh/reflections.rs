//! Secondary views share the camera mesh atlas. Build a static stream of
//! silhouettes on load and draw only the visible Morton runs per plane.
use super::{Cluster, Frustum, Geometry, Instance, Part, Range, Zeroable, spatial_key};
use crate::world::View;
use std::collections::BTreeMap;
use wgpu::{Buffer, BufferUsages, Device, RenderPass, util::DeviceExt};

struct Run {
    crossing: bool,
    indices: Range<u32>,
    base: i32,
    start: u32,
    count: usize,
    clusters: Vec<Cluster>,
}

pub(in crate::world) struct Silhouettes {
    instances: Buffer,
    runs: Vec<Run>,
}

fn needs_clip(part: &Part<Instance>, height: f32) -> Option<bool> {
    let [a, b, c, z] = part.payload.rows[2];
    let span = a.abs() + b.abs() + c.abs();
    let float = if part.payload.id & 0x1f00_0000 != 0 {
        super::mooring::SWEEP_M
    } else {
        0.
    };
    // Reject parts below the clipping plane. Keep slender outlines such as
    // masts and guard rails, even if the body is below two reflection pixels.
    (z + 0.5 * span + float > height + 0.015 && (part.limit_m >= 136. || span > 3.))
        .then_some(z - 0.5 * span - float <= height + 0.016)
}

impl Silhouettes {
    pub(in crate::world) fn new(device: &Device, geometry: &Geometry, height: f32) -> Self {
        // A reflection uses one shader for every finish. Merge copies of
        // the same far mesh before clustering, even across material runs.
        let mut batches = BTreeMap::<_, Vec<_>>::new();
        for group in geometry.groups.iter() {
            if group.camera_only() {
                continue;
            }
            let [_, (indices, base), _] = &group.levels;
            for material in &group.parts {
                // Impostor handoffs apply to the camera only. Reflect the
                // original material with its own bounds and draw distance.
                let payload = *geometry
                    .transforms
                    .get(material.payload as usize)
                    .unwrap_or_else(|| unreachable!("static transform index"));
                let (bounds, limit_m) = geometry
                    .reflected_limits
                    .get(&(payload.id & Instance::ID))
                    .copied()
                    .unwrap_or((material.bounds, material.limit_m));
                let p = Part {
                    bounds,
                    limit_m,
                    detail_m: material.detail_m,
                    payload,
                };
                // Include the full heave of registered boats when deciding
                // whether the mirror needs per-fragment clipping.
                let Some(crossing) = needs_clip(&p, height) else {
                    continue;
                };
                batches
                    .entry((crossing, indices.start, indices.end, *base))
                    .or_default()
                    .push(Part {
                        bounds: p.bounds,
                        payload: p.payload,
                        detail_m: 0.,
                        limit_m: (p.limit_m * 0.42).max(85.),
                    });
            }
        }
        let mut instances = Vec::new();
        let mut runs = Vec::new();
        for ((crossing, begin, end, base), mut parts) in batches {
            parts.sort_unstable_by_key(|p| spatial_key(&p.payload));
            let start = u32::try_from(instances.len())
                .unwrap_or_else(|_| unreachable!("instance buffer fits u32"));
            runs.push(Run {
                crossing,
                indices: begin..end,
                base,
                start,
                count: parts.len(),
                clusters: Cluster::build(&parts).collect(),
            });
            instances.extend(parts.iter().map(|p| p.payload));
        }
        if instances.is_empty() {
            instances.push(Instance::zeroed());
        }
        Self {
            instances: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Static reflection silhouettes"),
                contents: bytemuck::cast_slice(&instances),
                usage: BufferUsages::VERTEX,
            }),
            runs,
        }
    }

    pub(in crate::world) fn draw(
        &self,
        pass: &mut RenderPass<'_>,
        geometry: &Geometry,
        view: &View,
        mut select: impl FnMut(&mut RenderPass<'_>, bool),
    ) {
        let camera = Frustum::new(view.vp.transpose().to_cols_array_2d(), view.eye.into());
        geometry.bind(pass, &self.instances);
        let mut active = None;
        for run in &self.runs {
            let offset = |i| {
                run.start
                    + u32::try_from(i).unwrap_or_else(|_| unreachable!("instance count fits u32"))
            };
            for range in camera.ranges(&run.clusters, run.count) {
                if active != Some(run.crossing) {
                    select(pass, run.crossing);
                    active = Some(run.crossing);
                }
                pass.draw_indexed(
                    run.indices.clone(),
                    run.base,
                    offset(range.start)..offset(range.end),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Quat, Vec3};

    #[test]
    fn retain_poles_and_hull_at_waterline_but_drop_submerged_members_and_small_trim() {
        let part = |z, span, limit| Part {
            payload: Instance::new(
                Vec3::Z * z,
                Vec3::new(1., 1., span),
                Quat::IDENTITY,
                [0.; 4],
                0,
            ),
            detail_m: 0.,
            limit_m: limit,
            bounds: frottle_frame::Bounds::around([0.; 3], 1.).unwrap_or_else(|| unreachable!()),
        };
        assert_eq!(needs_clip(&part(-0.2, 0.8, 800.), 0.), Some(true));
        assert_eq!(needs_clip(&part(2., 5., 32.), 0.), Some(true));
        assert_eq!(needs_clip(&part(4., 5., 32.), 0.), Some(false));
        assert_eq!(needs_clip(&part(4., 5., 32.), 1.5), Some(true));
        assert_eq!(needs_clip(&part(-1., 0.8, 800.), 0.), None);
        assert_eq!(needs_clip(&part(2., 0.04, 64.), 0.), None);
    }
}
