use super::*;

pub(in super::super) fn bench(s: &mut Scene, at: Site) {
    for x in [-0.704, 0.704] {
        at.box_at(s, vec3(x, 0., 0.219), vec3(0.084, 0.477, 0.437), IRON);
        at.trim(s, vec3(x, 0.231, 0.63), vec3(0.083, 0.08, 0.628), IRON);
    }
    for i in -1i16..=1 {
        let n = f32::from(i);
        at.trim(
            s,
            vec3(0., 0.167 * n, 0.447),
            vec3(1.913, 0.152, 0.063),
            WOOD,
        );
        at.trim(
            s,
            vec3(0., 0.18, 0.786 + n * 0.153),
            vec3(1.913, 0.042, 0.135),
            WOOD,
        );
    }
}

fn table(s: &mut Scene, at: Site, canopy: Option<Paint>) {
    at.pile(s, Vec3::ZERO, 0.729 * Vec3::Z, 0.078, SLATE);
    at.pile(s, 0.713 * Vec3::Z, 0.778 * Vec3::Z, 1.161, WOOD);
    for angle in [0., PI, FRAC_PI_2, -FRAC_PI_2] {
        let chair = at.shifted(Vec3::ZERO, angle);
        chair.trim(s, vec3(0.83, 0., 0.446), vec3(0.426, 0.42, 0.061), PINE);
        chair.trim(s, vec3(1.026, 0., 0.752), vec3(0.054, 0.43, 0.207), PINE);
        for sign in [-1., 1.] {
            let foot = vec3(0.643, sign * 0.155, 0.);
            chair.rod(s, foot, foot.with_z(0.434), 0.032, IRON);
            chair.rod(
                s,
                foot.with_x(1.021),
                vec3(1.021, foot.y, 0.733),
                0.032,
                IRON,
            );
        }
    }
    at.rod(
        s,
        vec3(0.13, 0.08, 0.77),
        vec3(0.13, 0.08, 1.037),
        0.119,
        GLASS,
    );
    for y in [-0.261, 0.244] {
        at.rod(s, vec3(0.214, y, 0.777), vec3(0.214, y, 0.906), 0.093, LIME);
    }
    if let Some(color) = canopy {
        at.pile(s, 0.725 * Vec3::Z, 2.973 * Vec3::Z, 0.054, WOOD);
        // Striped, pleated sunshade. Each ring overlaps the narrow edge
        // of the panels below it and the hanging valance hides the rim.
        for n in 0..12u16 {
            let pleat = at.shifted(Vec3::ZERO, f32::from(n) * TAU / 12.);
            let sail = if n % 2 == 0 { color } else { LIME };
            for band in 0..4u16 {
                let r = 0.191 + 0.364 * f32::from(band);
                let center = pleat.at(vec3(r, 0., 2.917 - 0.387 * r));
                let width = 0.536 * (r + 0.189);
                s.batch.oriented(
                    center,
                    vec3(0.407, width, 0.039),
                    pleat.yaw * Quat::from_rotation_y(0.368),
                    sail,
                );
            }
            pleat.trim(s, vec3(1.457, 0., 2.263), vec3(0.042, 0.781, 0.186), sail);
            pleat.rod(s, vec3(0., 0., 2.819), vec3(1.445, 0., 2.293), 0.021, SNOW);
        }
    }
}

fn ice_cream(s: &mut Scene) {
    let stand = Site::new(vec3(-60., 12.997, 2.177), 1.49);
    stand.box_at(s, vec3(0., 0., 1.48), vec3(3.21, 4.87, 2.91), BLUE);
    buildings::roof(
        s,
        stand.shifted(Vec3::Z * 2.914, 0.),
        vec3(3.21, 4.87, 1.291),
        LIME,
        SLATE,
    );
    stand.trim(s, vec3(-1.631, 0., 1.655), vec3(0.12, 3.54, 1.382), GLASS);
    stand.box_at(s, vec3(-1.89, 0., 0.968), vec3(0.798, 3.774, 0.085), SNOW);
    for i in -6i16..=6 {
        let cloth = if i % 2 == 0 { RED } else { LIME };
        let y = 0.326 * f32::from(i);
        s.batch.oriented(
            stand.at(vec3(-2.142, y, 2.573)),
            vec3(1.24, 0.327, 0.055),
            stand.yaw * Quat::from_rotation_y(-0.25),
            cloth,
        );
        stand.trim(s, vec3(-2.731, y, 2.358), vec3(0.052, 0.327, 0.176), cloth);
    }
    for n in 0..8u16 {
        let d = 0.078 + 0.056 * f32::from(n);
        stand.rod(
            s,
            vec3(-1.73, 0., 2.884 + 0.093 * f32::from(n)),
            vec3(-1.73, 0., 2.981 + 0.093 * f32::from(n)),
            d,
            OCHRE,
        );
    }
    for (y, z, color) in [
        (-0.147, 3.658, SNOW),
        (0.139, 3.637, [0.924, 0.52, 0.49, 0.]),
        (0., 3.874, SAGE),
    ] {
        s.batch
            .sphere(stand.at(vec3(-1.732, y, z)), Vec3::splat(0.36), color);
    }
}

pub(super) fn terrace(s: &mut Scene) {
    ice_cream(s);
    let at = Site::new(vec3(40., -2.689, 1.8), 0.);
    jetty(s, at, 16.56, 15.248, 4);
    let house = at.shifted(vec3(0., 3.642, 0.), 0.);
    house.box_at(s, Vec3::Z * 1.94, vec3(14.03, 7.27, 3.88), OCHRE);
    buildings::roof(
        s,
        house.shifted(Vec3::Z * 3.88, 0.),
        vec3(14.03, 7.27, 2.61),
        OCHRE,
        ROOF,
    );
    for side in [-1., 1.] {
        for k in -3i16..=3 {
            let f = house.shifted(
                vec3(1.91 * f32::from(k), 3.639 * side, 1.74),
                -side * FRAC_PI_2,
            );
            if k == 0 {
                f.trim(s, vec3(-0.026, 0., -0.447), vec3(0.141, 1.711, 2.585), PINE);
                for edge in [-1., 1.] {
                    f.trim(
                        s,
                        vec3(-0.116, edge * 0.41, -0.051),
                        vec3(0.056, 0.697, 1.396),
                        GLASS,
                    );
                }
            } else {
                buildings::sash(s, f, 1.571, 1.674);
            }
        }
        let gable = house.shifted(
            vec3(side * 7.016, 0., 4.578),
            if side < 0. { 0. } else { PI },
        );
        buildings::sash(s, gable, 1.193, 1.161);
    }
    for i in -4i16..=4 {
        let x = f32::from(i) * 1.527;
        let cloth = if i % 2 == 0 { PINE } else { LIME };
        s.batch.oriented(
            at.at(vec3(x, -0.934, 3.271)),
            vec3(1.53, 2.13, 0.091),
            Quat::from_rotation_x(0.261),
            cloth,
        );
        at.trim(s, vec3(x, -1.944, 2.891), vec3(1.529, 0.061, 0.24), cloth);
    }
    for (x, y, angle, shade) in [
        (-5.58, -5.11, 0.1, Some(RED)),
        (-1.889, -5.18, 0.491, None),
        (1.931, -5.16, 0.019, Some(BLUE)),
        (5.572, -5.154, -0.138, Some(RED)),
        (-4.246, -1.897, -0.54, None),
        (4.682, -1.789, 0.467, None),
    ] {
        table(s, at.shifted(vec3(x, y, 0.), angle), shade);
    }
    for i in -6i16..=6 {
        at.pile(
            s,
            vec3(1.346 * f32::from(i), -7.412, 0.),
            vec3(1.346 * f32::from(i), -7.412, 0.986),
            0.085,
            SNOW,
        );
    }
    for h in [0.039, 0.488, 0.952] {
        at.trim(s, vec3(0., -7.412, h), vec3(16.247, 0.084, 0.075), SNOW);
    }
    for x in [-7.812, -0.711, 7.667] {
        at.box_at(s, vec3(x, -3.009, 0.348), vec3(0.636, 1.216, 0.769), TAR);
        for i in -2i16..=2 {
            let clump = vec3(x, -3.009 + 0.228 * f32::from(i), 0.787);
            s.batch.crown(
                at.at(clump),
                vec3(0.47, 0.53, 0.46),
                [0.29, 0.44, 0.16, 22.],
            );
            s.batch
                .sphere(at.at(clump + Vec3::Z * 0.173), Vec3::splat(0.14), RED);
        }
    }
}
