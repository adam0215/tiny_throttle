//! Anchors for the pinework in art/carpentry.py. Each offset runs from a
//! construction datum to the measured centre of the compiled mesh bounds.
use super::*;

fn wall_facing(normal: Vec3) -> Quat {
    Quat::from_rotation_z((-normal.x).atan2(normal.y))
}

/// Six panes set into a rough opening. Leave 210 mm behind the outer face.
pub(in crate::world) fn sash(s: &mut Scene, opening: Vec3, normal: Vec3, w: f32, h: f32) {
    let q = wall_facing(normal);
    let scale = Vec3::new(w / 1.15, 1., h / 1.57);
    let offset = Vec3::new(0., 0.0335, 0.0445);
    let size = Vec3::from_array(SASH.pack.size);
    place(s, SASH_ID, opening + q * (scale * offset), size * scale, q);
}

/// Front wall centre at finished ground level. Steps project towards local +Y.
pub(in crate::world) fn veranda(s: &mut Scene, base: Vec3, rotation: Quat, scale: f32) {
    let offset = Vec3::new(0., 2.06925, 1.985);
    let size = Vec3::from_array(VERANDA.pack.size);
    place(
        s,
        VERANDA_ID,
        base + rotation * offset * scale,
        size * scale,
        rotation,
    );
}

/// Start of the gable at the upper storey's wall plate.
pub(in crate::world) fn verge(s: &mut Scene, base: Vec3, normal: Vec3) {
    let q = wall_facing(normal);
    let offset = Vec3::new(0., 0.33075, 1.42);
    let size = Vec3::from_array(VERGE.pack.size);
    place(s, VERGE_ID, base + q * offset, size, q);
    sash(s, base + Vec3::Z * 0.88, normal, 0.88, 1.13);
}
