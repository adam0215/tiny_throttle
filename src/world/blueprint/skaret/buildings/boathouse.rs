//! Construction datums for the two assemblies in art/shed.py.
use super::*;
use crate::world::mesh::asset;

pub(super) fn gable(s: &mut Scene, site: Site, size: Vec3, wall: Paint, door: Paint) {
    let peak = site.shifted(Vec3::Z * size.z, 0.);
    let scale = vec3(1., size.y / 5., size.x / 1.8);
    asset::variant(
        s,
        asset::VINDSKIVA_ID,
        peak.at(scale * vec3(-0.222, 0., 0.7773)),
        Vec3::from_array(asset::VINDSKIVA.pack.size) * scale,
        site.yaw,
        Some(wall),
    );
    asset::variant(
        s,
        asset::PORT_ID,
        site.at(vec3(-0.1265, 0., 1.2633)),
        Vec3::from_array(asset::PORT.pack.size),
        site.yaw,
        Some(door),
    );
    // The thin cover strips run above the door but stop at the casings.
    // Vary the exposed end grain of the planks next to the damp sill.
    for i in -17i16..=17 {
        let n = f32::from(i);
        let y = n * 0.168;
        if y.abs() >= size.y * 0.5 - 0.09 {
            continue;
        }
        let lower = if y.abs() < 1.29 {
            2.545
        } else {
            0.112 + 0.034 * (n * 7.315).sin()
        };
        let height = size.z - lower;
        let tinting = 0.94 + 0.07 * (n * 1.78).cos();
        site.trim(
            s,
            vec3(-0.021, y, lower + height * 0.5),
            vec3(0.048, 0.043, height),
            tint(wall, tinting),
        );
    }
}

pub(super) fn casement(s: &mut Scene, site: Site, width: f32, height: f32) {
    let normal = site.yaw * -Vec3::X;
    asset::sash(s, site.origin + normal * 0.213, normal, width, height);
}

pub(super) fn shutter(s: &mut Scene, site: Site, accent: Paint, side: f32, opened: f32) {
    let hinge = site.shifted(vec3(-0.121, side * 0.634, 0.), -side * opened);
    let at = hinge.shifted(vec3(0., -side * 0.314, 0.), 0.);
    at.box_at(s, Vec3::ZERO, vec3(0.063, 0.611, 1.187), accent);
    for j in -2i16..=2 {
        let y = f32::from(j) * 0.121;
        at.trim(
            s,
            vec3(-0.038, y, 0.),
            vec3(0.02, 0.112, 1.182),
            tint(accent, 0.975 + 0.043 * (y * 19.).sin()),
        );
    }
    for end in [-1., 1.] {
        let z = end * 0.422;
        at.trim(s, vec3(-0.062, 0., z), vec3(0.041, 0.608, 0.082), accent);
        at.trim(
            s,
            vec3(-0.088, side * 0.157, z),
            vec3(0.023, 0.357, 0.047),
            IRON,
        );
        hinge.rod(
            s,
            vec3(-0.078, 0., z - 0.072),
            vec3(-0.078, 0., z + 0.072),
            0.041,
            IRON,
        );
    }
}
