use super::*;

fn laundry(s: &mut Scene, site: Site) {
    for x in [-2.84, 2.84] {
        site.pile(s, vec3(x, 0., -0.121), vec3(x, 0., 2.124), 0.073, TAR);
        site.rod(s, vec3(x, -0.329, 2.018), vec3(x, 0.329, 2.018), 0.066, TAR);
        site.rod(s, vec3(x, 0., 2.018), vec3(0., 0., 1.891), 0.017, CABLE);
    }
    for (x, size, color) in [
        (-2.0_f32, 1.126, SNOW),
        (-0.981, 0.712, RED),
        (0., 0.863, LIME),
        (1.082, 1.091, BLUE),
        (2.074, 0.571, SNOW),
    ] {
        let p = vec3(x, 0.023, 1.889 - 0.5 * size + 0.046 * x.abs());
        s.batch.oriented(
            site.at(p),
            vec3(size * 0.875, 0.032, size),
            site.yaw * Quat::from_rotation_x(0.076),
            color,
        );
    }
}

fn cycle(s: &mut Scene, site: Site) {
    // Spoked bicycle leaned against a stone wall.
    let wheel = |x: f32, i: u16| {
        let (sn, cs) = (f32::from(i) * TAU / 14.).sin_cos();
        vec3(x + cs * 0.327, 0., 0.341 + sn * 0.327)
    };
    for x in [-0.551, 0.551] {
        for n in 0..14u16 {
            site.rod(s, wheel(x, n), wheel(x, n + 1), 0.041, CABLE);
            if n % 2 == 0 {
                site.rod(s, vec3(x, 0., 0.341), wheel(x, n), 0.011, ZINC);
            }
        }
    }
    let front = vec3(0.551, 0., 0.34);
    let saddle = vec3(-0.123, 0., 0.918);
    let rear = vec3(-0.551, 0., 0.34);
    let crank = vec3(-0.032, 0., 0.299);
    let fork = vec3(0.363, 0., 0.921);
    for (a, b) in [
        (front, fork),
        (rear, saddle),
        (saddle, crank),
        (rear, crank),
        (crank, fork),
        (fork, saddle),
    ] {
        site.rod(s, a, b, 0.051, PINE);
    }
    site.rod(
        s,
        fork - Vec3::Y * 0.293,
        fork + Vec3::Y * 0.293,
        0.035,
        ZINC,
    );
    site.trim(s, saddle, vec3(0.213, 0.149, 0.089), CABLE);
}

fn estate(s: &mut Scene, site: Site, color: Paint) {
    site.box_at(s, Vec3::Z * 0.56, vec3(4.612, 1.72, 0.637), color);
    site.box_at(s, vec3(-0.468, 0., 1.168), vec3(3.353, 1.628, 0.636), GLASS);
    site.trim(s, vec3(-0.458, 0., 1.485), vec3(3.484, 1.739, 0.107), color);
    s.batch.oriented(
        site.at(vec3(1.38, 0., 1.114)),
        vec3(0.739, 1.641, 0.117),
        site.yaw * Quat::from_rotation_y(0.829),
        GLASS,
    );
    for sign in [-1., 1.] {
        for x in [-2.019, -0.967, 0.098, 1.079] {
            site.trim(
                s,
                vec3(x, sign * 0.821, 1.184),
                vec3(0.108, 0.068, 0.631),
                color,
            );
        }
        for x in [-1.451, 1.461] {
            site.rod(
                s,
                vec3(x, sign * 0.718, 0.311),
                vec3(x, sign * 0.921, 0.311),
                0.628,
                CABLE,
            );
            site.rod(
                s,
                vec3(x, sign * 0.921, 0.311),
                vec3(x, sign * 0.931, 0.311),
                0.391,
                ZINC,
            );
        }
        site.trim(
            s,
            vec3(2.307, sign * 0.554, 0.649),
            vec3(0.059, 0.436, 0.174),
            CHALK,
        );
        site.trim(
            s,
            vec3(-2.307, sign * 0.61, 0.65),
            vec3(0.058, 0.364, 0.264),
            OXIDE,
        );
        site.trim(
            s,
            vec3(2.306 * sign, 0., 0.393),
            vec3(0.114, 1.818, 0.157),
            CABLE,
        );
        site.trim(
            s,
            vec3(2.321 * sign, 0., 0.539),
            vec3(0.041, 0.464, 0.128),
            LIME,
        );
    }
}

pub(super) fn props(s: &mut Scene) {
    laundry(s, Site::new(vec3(-17., 17.3, 2.16), FRAC_PI_2));
    laundry(s, Site::new(vec3(30.2, 29.782, 2.16), 0.181));
    cycle(s, Site::new(vec3(9.69, 13.512, 2.16), 0.172));
    cycle(s, Site::new(vec3(-38.51, 22.012, 2.16), -0.111));
    estate(
        s,
        Site::new(vec3(-31.906, 20.051, 2.219), FRAC_PI_2 - 0.10),
        PINE,
    );
    estate(
        s,
        Site::new(vec3(40.218, 15.804, 2.21), FRAC_PI_2 + 0.04),
        OXIDE,
    );
    for x in [-61., -33., -14., 13., 26., 51., 72.] {
        let lamp = Site::new(vec3(x, 26.857, 2.22), 0.);
        lamp.pile(s, Vec3::ZERO, Vec3::Z * 3.34, 0.096, SLATE);
        lamp.rod(s, Vec3::Z * 3.32, Vec3::Z * 3.759, 0.287, LAMP);
        lamp.trim(s, Vec3::Z * 3.767, vec3(0.477, 0.477, 0.076), SLATE);
        lamp.trim(s, Vec3::Z * 3.831, vec3(0.324, 0.324, 0.105), SLATE);
    }
}
