//! Boat sheds stand on two rows of pilings. The open strip along Y=0 links
//! the private pier, main quay, marina and cleft in the eastern headland.
use super::*;

mod boats;
mod dining;
mod landing;

/// Local X runs along the boards. Edges and bearer beams matter from below.
fn jetty(s: &mut Scene, site: Site, len: f32, width: f32, bays: u16) {
    site.box_at(s, vec3(0., 0., -0.108), vec3(len, width, 0.216), DECK);
    for sign in [-1., 1.] {
        let y = sign * (width * 0.5 - 0.177);
        site.box_at(s, vec3(0., y, -0.293), vec3(len, 0.208, 0.176), TAR);
        site.trim(
            s,
            vec3(0., sign * width * 0.5, -0.061),
            vec3(len, 0.064, 0.179),
            WOOD,
        );
        for n in 0..=bays {
            let x = (f32::from(n) / f32::from(bays) - 0.5) * (len - 0.44);
            let foot = vec3(x, y, -site.origin.z - 0.46);
            let cap = vec3(x, y, -0.219);
            site.pile(s, foot, cap, 0.264, TAR);
            site.rod(s, cap - Vec3::Z * 0.39, cap - Vec3::Z * 0.31, 0.272, IRON);
            site.rod(s, foot, foot + Vec3::Z * 0.648, 0.268, tint(TAR, 0.57));
        }
    }
}

fn cleat(s: &mut Scene, site: Site) {
    for x in [-0.043, 0.043] {
        site.rod(s, vec3(x, 0., 0.), vec3(x, 0., 0.105), 0.044, IRON);
    }
    site.rod(
        s,
        vec3(-0.177, 0., 0.105),
        vec3(0.177, 0., 0.105),
        0.052,
        IRON,
    );
    site.trim(s, vec3(0., 0., 0.014), vec3(0.21, 0.104, 0.044), ZINC);
}

fn ladder(s: &mut Scene, site: Site) {
    for x in [-0.227, 0.227] {
        let top = vec3(x, -0.171, 0.714);
        site.rod(s, top, top.with_z(-site.origin.z - 0.34), 0.06, ZINC);
        site.rod(s, top, top.with_y(0.2), 0.06, ZINC);
        site.rod(s, top.with_y(0.2), vec3(x, 0.2, 0.), 0.06, ZINC);
    }
    for i in 0..7u16 {
        let z = 0.034 - f32::from(i) * 0.314;
        site.trim(s, vec3(0., -0.16, z), vec3(0.463, 0.103, 0.044), DECK);
    }
}

/// A bent wooden frame with a mesh of taut lines, a funnel and marker float.
fn lobster_pot(s: &mut Scene, site: Site) {
    site.trim(s, vec3(0., 0., 0.055), vec3(0.95, 0.581, 0.11), TAR);
    for x in [-0.44, 0., 0.44] {
        for sign in [-1., 1.] {
            let shoulder = vec3(x, sign * 0.287, 0.273);
            site.rod(s, shoulder.with_z(0.), shoulder, 0.032, WOOD);
            site.rod(s, shoulder, vec3(x, sign * 0.143, 0.439), 0.032, WOOD);
        }
        site.rod(
            s,
            vec3(x, -0.143, 0.439),
            vec3(x, 0.143, 0.439),
            0.032,
            WOOD,
        );
    }
    for y in [-0.287, 0.287] {
        for z in [0.147, 0.212, 0.279] {
            site.rod(s, vec3(-0.454, y, z), vec3(0.454, y, z), 0.019, CABLE);
        }
    }
    for y in [-0.144, -0.049, 0.049, 0.144] {
        site.rod(
            s,
            vec3(-0.458, y, 0.436),
            vec3(0.458, y, 0.436),
            0.021,
            CABLE,
        );
    }
    site.rod(
        s,
        vec3(-0.457, 0., 0.241),
        vec3(-0.289, 0., 0.241),
        0.259,
        IRON,
    );
    site.rod(
        s,
        vec3(-0.463, 0., 0.241),
        vec3(-0.449, 0., 0.241),
        0.211,
        CABLE,
    );
    s.batch.sphere(
        site.at(vec3(0.181, 0., 0.535)),
        vec3(0.291, 0.212, 0.213),
        BUOY,
    );
}

fn lifering(s: &mut Scene, site: Site) {
    let point = |i: u16| {
        let (sn, cs) = (f32::from(i) * TAU / 16.).sin_cos();
        vec3(cs * 0.344, 0., sn * 0.344)
    };
    for i in 0..16u16 {
        let a = point(i);
        let b = point(i + 1);
        let overhang = (b - a) * 0.11;
        site.rod(
            s,
            a - overhang,
            b + overhang,
            0.116,
            if i % 4 == 0 { SNOW } else { BUOY },
        );
    }
}

fn painted_row(s: &mut Scene) {
    // The west end follows the parcel edges above the slip. The three
    // short sheds built against the later landing share a different bearing.
    // The last two sit on a dogleg around the corner of the bathing cove.
    // X, width, length, eaves, angle, setback and old sill height.
    let chalk_blue = [0.35, 0.54, 0.67, 26.];
    let pear = [0.495, 0.661, 0.515, 26.];
    let yellow = [0.93, 0.716, 0.336, 26.];
    let dusk = [0.275, 0.425, 0.492, 26.];
    for (serial, (x, w, len, h, yaw, dy, dz, paint)) in (0u16..).zip([
        (-49.1, 5.48, 8.64, 3.54, -0.123, 0., 0., RED),
        (-42.83, 5.37, 8.97, 3.20, -0.083, 0., -0.082, pear),
        (-36.45, 5.12, 8.35, 3.36, -0.067, 0., -0.056, OXIDE),
        (-30.43, 4.76, 8.38, 3.03, -0.04, 0., 0.028, chalk_blue),
        (-22.96, 5.28, 7.44, 3.56, 0.124, -0.18, 0.084, SNOW),
        (-16.06, 5.88, 7.13, 4.19, 0.079, 0., 0., RED),
        (-9.41, 5.09, 8.09, 3.16, 0.112, -0.48, -0.059, yellow),
        (11.42, 5.64, 8.55, 3.41, 0.135, -0.41, 0.062, dusk),
        (17.91, 5.81, 8.01, 3.72, 0.088, 0., 0.084, OXIDE),
        (24.47, 5.16, 7.26, 3.11, 0.069, -0.61, 0., RED),
        (30.26, 4.14, 6.53, 3.17, -0.014, -0.18, 0.092, LIME),
        (52.22, 5.33, 7.06, 3.07, -0.191, 0., 0., RED),
        (
            58.99,
            5.60,
            9.23,
            3.13,
            -0.165,
            -0.12,
            0.061,
            tint(RED, 0.84),
        ),
        (67.31, 5.96, 9.56, 4.18, -0.036, -0.24, 0., OXIDE),
    ]) {
        let hinge = vec3(x, 4.94, 1.8);
        s.group(hinge, vec3(0., dy, dz), yaw, |s| {
            let deck_width = w + 0.69;
            let y = 4.94 - (len + 1.984) * 0.5;
            let platform = Site::new(vec3(x, y, 1.8), 0.);
            jetty(s, platform, deck_width, len + 1.984, 2);
            // Keep the batten lines under the house separate from the seawall.
            for sign in [-1., 1.] {
                let x = sign * (w * 0.5 - 0.1);
                for y in [-2.119, 2.117] {
                    platform.pile(s, vec3(x, y, -2.16), vec3(x, y, -0.206), 0.261, TAR);
                }
                platform.box_at(s, vec3(x, 0., -0.31), vec3(0.221, len + 1.1, 0.194), WOOD);
            }
            let facade = Site::new(vec3(x, 4.62 - len * 0.5, 1.8), FRAC_PI_2);

            buildings::shed(s, facade, vec3(len, w, h), paint, serial);
            let edge = 4.94 - len - 1.984;
            boats::alongside(s, serial, Site::new(vec3(x, edge, 1.8), 0.), dz);
            cleat(s, Site::new(vec3(x - 1.9, edge + 0.21, 1.8), 0.));
            if serial % 3 == 0 {
                ladder(s, Site::new(vec3(x + 1.47, edge, 1.8), 0.));
            } else {
                lobster_pot(s, Site::new(vec3(x + 1.72, edge + 0.799, 1.8), -0.25));
            }
            if serial % 4 == 1 {
                lifering(s, Site::new(vec3(x - 1.919, 4.62 - len - 0.13, 3.407), 0.));
            }
            // Pitched braces are outside the central flight line.
            for side in [-1., 1.] {
                let lower = vec3(side * (w * 0.5 - 0.11), -2.117, -1.301);
                platform.rod(s, lower, lower + vec3(-side * 0.735, 0., 1.005), 0.105, TAR);
            }
            // The narrow plank bridging the newer part of the walk is inset
            // from the shed front. Old frames were shimmed to different levels.
            let sill = Site::new(vec3(x, 4.94, 1.8), 0.);
            sill.box_at(
                s,
                vec3(0., 0.24 - dy * 0.5, -0.061),
                vec3(1.63, 0.66 - dy, 0.11),
                tint(DECK, 0.91),
            );
            let repair = if serial % 3 == 0 {
                tint(WOOD, 1.23)
            } else {
                tint(DECK, 0.93)
            };
            for j in 0..3u16 {
                let stripe = -0.38 + f32::from(j) * 0.154;
                platform.trim(
                    s,
                    vec3(stripe + 0.5, -(len + 1.984) * 0.5 + 0.64, 0.006),
                    vec3(0.142, 1.05, 0.012),
                    repair,
                );
            }
        });
    }
}

fn bathing_jetty(s: &mut Scene) {
    let walkway = Site::new(vec3(82., -9., 1.8), FRAC_PI_2);
    jetty(s, walkway, 27.92, 2.61, 7);
    let pool = Site::new(vec3(83., -26.87, 1.8), 0.);
    jetty(s, pool, 15.3, 7.83, 4);
    buildings::shed(
        s,
        pool.shifted(vec3(3.43, 0., 0.), FRAC_PI_2),
        vec3(5.32, 5.39, 3.44),
        BLUE,
        5,
    );
    for x in [76.56, 82.] {
        ladder(s, Site::new(vec3(x, -30.79, 1.8), 0.));
    }
    for z in [2.4, 4.8] {
        let jump = pool.shifted(vec3(-3.43, -2.82, z), 0.);
        jump.box_at(s, Vec3::ZERO, vec3(2.61, 2.85, 0.131), DECK);
        jump.box_at(s, vec3(0., -2., 0.101), vec3(0.58, 2.877, 0.094), LIME);
        for sign in [-1., 1.] {
            for y in [-1.25, 1.25] {
                jump.pile(
                    s,
                    vec3(sign * 1.16, y, -2.4),
                    vec3(sign * 1.16, y, 0.91),
                    0.094,
                    ZINC,
                );
            }
            jump.rod(
                s,
                vec3(sign * 1.16, 1.25, 0.91),
                vec3(sign * 1.16, -1.25, 0.91),
                0.071,
                ZINC,
            );
        }
        for i in 0..7u16 {
            jump.rod(
                s,
                vec3(-0.291, 1.25, -0.315 * f32::from(i)),
                vec3(0.291, 1.25, -0.315 * f32::from(i)),
                0.041,
                ZINC,
            );
        }
        for x in [-0.29, 0.29] {
            jump.rod(s, vec3(x, 1.25, -2.408), vec3(x, 1.25, 0.217), 0.047, ZINC);
        }
    }
    lifering(s, pool.shifted(vec3(-4.556, -3.808, 1.49), 0.));
}

fn prom(s: &mut Scene) {
    jetty(s, Site::new(vec3(0., 6.881, 1.8), 0.), 172., 3.91, 38);
    // Slip runs inland under the overhanging rail.
    let slope = Quat::from_rotation_x(0.151);
    for x in [-89.36, -86.78] {
        s.obb(
            vec3(x, -2.105, 0.644),
            vec3(0.143, 16.14, 0.132),
            slope,
            IRON,
        );
    }
    for n in 0..13u16 {
        let p = vec3(-88.07, -2.105, 0.644) + slope * vec3(0., 1.21 * f32::from(n) - 7.2, -0.153);
        s.batch.oriented(p, vec3(3.326, 0.246, 0.18), slope, TAR);
    }
    // A natural jump over the rails, then 120 m clear below the sheds.
    for (x, yaw) in [(-71., 0.14), (-27.9, -0.22), (35., 0.072), (74., -0.18)] {
        let foot = Site::new(vec3(x, 5.311, 1.8), yaw);
        foot.pile(s, Vec3::ZERO, Vec3::Z * 3.86, 0.108, SLATE);
        foot.rod(s, Vec3::Z * 3.62, Vec3::Z * 3.978, 0.281, LAMP);
        foot.rod(s, Vec3::Z * 3.981, Vec3::Z * 4.081, 0.447, SLATE);
        foot.rod(s, Vec3::ZERO, Vec3::Z * 0.317, 0.246, SLATE);
        dining::bench(s, foot.shifted(vec3(-1.961, 0.29, 0.), 0.));
    }
    for x in [-59., -20.029, 0., 31.289, 55.589] {
        let station = Site::new(vec3(x, 5.488, 1.8), 0.);
        station.pile(s, Vec3::ZERO, Vec3::Z * 1.396, 0.116, TAR);
        lifering(s, station.shifted(vec3(0., 0.149, 1.067), 0.));
    }
}

pub(super) fn build(s: &mut Scene) {
    prom(s);
    painted_row(s);
    bathing_jetty(s);
    // The landing extends east from the private sauna. No rail across launch.
    jetty(s, Site::new(vec3(-68.52, 0., 1.4), 0.), 10.281, 2.921, 3);
    jetty(
        s,
        Site::new(vec3(-77.23, -0.017, 1.4), FRAC_PI_2),
        10.,
        7.14,
        3,
    );
    buildings::shed(
        s,
        Site::new(vec3(-77., 0., 1.4), PI),
        vec3(5.07, 5.36, 3.25),
        TAR,
        9,
    );
    ladder(s, Site::new(vec3(-66.9, -1.461, 1.4), 0.));
    cleat(s, Site::new(vec3(-64.124, -1.143, 1.4), 0.));
    cleat(s, Site::new(vec3(-64.124, 1.143, 1.4), 0.));
    lobster_pot(s, Site::new(vec3(-69.62, 0.937, 1.4), 0.26));
    dining::terrace(s);
    boats::mooring(s);
    landing::build(s);
}
