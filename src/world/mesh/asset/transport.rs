//! A material can span a roof and a sill, or all the lamps in a building.
//! Resolve the placement from the saved material transform. This also covers
//! groups moved by Studio and scene packets reloaded without their author.
use super::*;

pub(in crate::world) fn receivers(draw: &[Surface]) -> Vec<(usize, Surface)> {
    let mut result = Vec::with_capacity(draw.len());
    for (id, &item) in draw.iter().enumerate() {
        let Shape::Imported(model, group) = item.shape else {
            result.push((id, item));
            continue;
        };
        let Some(part) = part(model, group) else {
            unreachable!("validated material group");
        };
        let scale = item.size / Vec3::from_array(part.size);
        let center = item.center - item.rotation * (scale * Vec3::from_array(part.center));
        // The first swatch owns the structure and may carry an instance tint.
        // Never stamp all the supports once per finish.
        if group == 0 {
            let Some(asset) = CATALOG.get(usize::from(model)) else {
                unreachable!("registered scenery asset");
            };
            let mut paint = item.paint;
            if matches!(paint[3], 2. | 16. | 29.) {
                paint = asset
                    .pack
                    .parts
                    .iter()
                    .find(|p| !matches!(p.paint[3], 2. | 16. | 29.))
                    .map_or([0.45, 0.43, 0.4, 17.], |p| p.paint);
            }
            result.extend(
                supports(&asset.pack, center, item.rotation, scale, paint).map(|p| (id, p)),
            );
        }
        if matches!(item.paint[3], 2. | 16.) {
            for (lo, hi) in lights(&part.near) {
                result.push((
                    id,
                    Surface {
                        center: center + item.rotation * (scale * (lo + hi) * 0.5),
                        size: ((hi - lo) * scale).max(Vec3::splat(0.005)),
                        shape: Shape::Block,
                        cylinder: false,
                        ..item
                    },
                ));
            }
        }
    }
    result
}

/// Fraction of the collision radius occupied by the actual foot of
/// standing crockery. Handles and the flared wall have no contact with
/// the worktop. An assembly can contain several independent feet.
pub(in crate::world) fn foot_radius(swatch: Surface, support: Surface) -> f32 {
    let Shape::Imported(model, group) = swatch.shape else {
        return 0.;
    };
    let (Some(model), Some(part)) = (CATALOG.get(usize::from(model)), part(model, group)) else {
        return 0.;
    };
    let scale = swatch.size / Vec3::from_array(part.size);
    let center = swatch.center - swatch.rotation * (scale * Vec3::from_array(part.center));
    let local = support.rotation.conjugate();
    let offset = local * (center - support.center) + Vec3::Z * (support.size.z * 0.5);
    let orientation = local * swatch.rotation;
    let radius = support.size.truncate() * 0.5;
    let mut rim = 0f32;
    for part in &model.pack.parts {
        for vertex in &part.near.vertices {
            let p = offset + orientation * (scale * Vec3::from_array(vertex.point));
            if p.z.abs() < 0.001 {
                let r2 = (p.truncate() / radius).length_squared();
                // Stay within this support, allowing 5% for simplified proxies.
                if r2 <= 1.05 * 1.05 {
                    rim = rim.max(r2);
                }
            }
        }
    }
    rim.sqrt().min(1.)
}

// Group touching pieces even at UV seams. Keep the empty span between
// pendants dark instead of emitting light from their combined bounds.
fn lights(mesh: &frottle_workers::assets::Mesh) -> Vec<(Vec3, Vec3)> {
    let mut boxes = Vec::<(Vec3, Vec3)>::new();
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|index| {
            let Some(v) = mesh.vertices.get(usize::from(index)) else {
                unreachable!("validated triangle");
            };
            Vec3::from_array(v.point)
        });
        let mut lo = a.min(b).min(c);
        let mut hi = a.max(b).max(c);
        while let Some(i) = boxes
            .iter()
            .position(|&(p, q)| (p - hi).max(lo - q).max_element() < 0.008)
        {
            let (p, q) = boxes.swap_remove(i);
            lo = lo.min(p);
            hi = hi.max(q);
        }
        boxes.push((lo, hi));
    }
    boxes
}
