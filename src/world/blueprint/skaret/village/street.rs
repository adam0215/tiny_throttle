use super::*;

// Kinks at the boat ramps and the cut below the chapel. Keep a straight
// runout opposite the archway where the three lanes share a level crossing.
const LINE: [(f32, f32); 13] = [
    (-78., 26.19),
    (-65.1, 25.63),
    (-53.4, 24.06),
    (-40.3, 24.54),
    (-31., 25.32),
    (-23.2, 26.18),
    (-14.2, 25.),
    (9.5, 25.),
    (20.2, 23.97),
    (35.7, 25.12),
    (47.63, 26.38),
    (62.56, 24.41),
    (77.5, 25.53),
];

pub(super) fn at(x: f32) -> Site {
    let &[a, b] = LINE
        .array_windows()
        .find(|[_, b]| x <= b.0)
        .unwrap_or_else(|| unreachable!("address beyond the end of the lane"));
    let slope = (b.1 - a.1) / (b.0 - a.0);
    Site::new(vec3(x, a.1 + (x - a.0) * slope, 2.22), slope.atan())
}

mod paving;

pub(super) fn paving(s: &mut Scene) {
    paving::road(s);
}

// A slatted fish box doubles as a display for the chandler's cork floats.
// The feet meet the stone apron under the eaves. All the upper fittings
// sit behind the kerb, leaving the gate and the door step clear.
pub(super) fn floats(s: &mut Scene, site: Site) {
    site.box_at(s, Vec3::Z * 0.232, vec3(0.701, 0.419, 0.294), TAR);
    for side in [-1., 1.] {
        for other in [-1., 1.] {
            site.trim(
                s,
                vec3(0.328 * side, 0.188 * other, 0.217),
                vec3(0.06, 0.062, 0.434),
                WOOD,
            );
        }
        for (z, finish) in [(0.117, DECK), (0.201, WOOD), (0.285, DECK), (0.369, LIME)] {
            let at = vec3(0., 0.225 * side, z);
            site.trim(s, at, vec3(0.736, 0.025, 0.073), finish);
            site.trim(
                s,
                vec3(0.364 * side, 0., z),
                vec3(0.026, 0.449, 0.073),
                finish,
            );
            for end in [-1., 1.] {
                let nail = at + Vec3::X * (end * 0.323);
                site.rod(s, nail, nail + Vec3::Y * side * 0.015, 0.011, IRON);
            }
        }
        let grip = vec3(0.381 * side, 0., 0.34);
        let mid = grip + vec3(0.03 * side, 0., -0.073);
        for end in [-1., 1.] {
            site.rod(s, mid, grip + Vec3::Y * end * 0.104, 0.016, CHALK);
        }
    }

    for (i, paint) in (0u16..).zip([BUOY, PINE, OCHRE, RED, LIME, BLUE]) {
        let c = vec3(
            (f32::from(i % 3) - 1.) * 0.208,
            (f32::from(i / 3) - 0.5) * 0.183,
            0.431,
        );
        let q = site.yaw * Quat::from_rotation_y(0.51 * (1.7 * f32::from(i)).sin());
        let center = site.at(c);
        // Keep the curved shoulders clear of the rectangular crate proxy.
        s.fixture(center, vec3(0.152, 0.152, 0.23), q, true);
        s.batch
            .ellipsoid(center, vec3(0.167, 0.164, 0.247), q, paint);
        s.batch.cylinder(center, vec3(0.169, 0.166, 0.026), q, SNOW);
        s.batch.cylinder(
            center + q * Vec3::Z * 0.127,
            vec3(0.052, 0.052, 0.041),
            q,
            TAR,
        );
    }
}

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
    use crate::world::mesh::asset::{ESTATE, ESTATE_ID, variant};
    let size = Vec3::from_array(ESTATE.pack.size);
    let [r, g, b, _] = color;
    variant(
        s,
        ESTATE_ID,
        site.at(Vec3::Z * size.z * 0.5),
        size,
        site.yaw,
        Some([r, g, b, 0.]),
    );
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
    for x in [-61., -33.38, -14., 13., 26.63, 51., 72.26] {
        let lamp = at(x).shifted(vec3(0., 2.14, 0.037), 0.);
        lamp.rod(s, -0.128 * Vec3::Z, Vec3::ZERO, 0.419, GRANITE);
        lamp.rod(s, -0.036 * Vec3::Z, Vec3::Z * 0.008, 0.323, IRON);
        lamp.model(s, crate::world::mesh::asset::LYKTA_ID, Vec3::ZERO);
    }
}
