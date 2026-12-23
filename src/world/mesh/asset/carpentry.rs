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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::blueprint::Site;

    #[test]
    fn approach_reaches_glass_behind_the_latch_on_every_wall() {
        let centre = Vec3::new(1.7, -8.6, 6.12);
        for n in [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::new(0.6, 0.8, 0.),
        ] {
            let mut s = Scene::default();
            sash(&mut s, centre, n, 1.15, 1.57);
            let site = Site::build(&s);
            let depth = |dx: f32, dz: f32| {
                let p = centre + n.cross(Vec3::Z) * dx + Vec3::Z * dz;
                let travel =
                    site.course(&s.obstacles)
                        .clearance((p + n).into(), (p - n).into(), 0.);
                travel * 2. - 1.
            };
            assert!((depth(0.266, 0.) - 0.112).abs() < 0.001);
            assert!(depth(0., 0.) < 0.);
            assert!(depth(0.244, -0.838) < -0.242);
        }
    }

    #[test]
    fn veranda_has_two_open_lines_and_a_solid_balustrade() {
        let mut scene = Scene::default();
        let base = Vec3::new(13., 6., 2.);
        let q = Quat::from_rotation_z(1.219);
        veranda(&mut scene, base, q, 1.);
        let site = Site::build(&scene);
        let pass = |a, b| {
            site.course(&scene.obstacles).clearance(
                (base + q * Vec3::from_array(a)).into(),
                (base + q * Vec3::from_array(b)).into(),
                0.175,
            )
        };
        assert_eq!(pass([-6., 1.78, 1.8], [6., 1.78, 1.8]), 1.);
        assert_eq!(pass([0., 6., 1.62], [0., 0.74, 1.62]), 1.);
        assert!(pass([-2.47, 6., 0.954], [-2.47, 0.74, 0.954]) < 0.6);
    }
}
