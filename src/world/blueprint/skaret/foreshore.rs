use super::*;

fn smooth(t: f32) -> f32 {
    let v = t.clamp(0., 1.);
    v * v * (3. - 2. * v)
}

/// Local outcrops rise through a submerged shelf. A glacial cleft between
/// two ridges on the east side stays deep enough to thread at sea level.
pub(super) fn elevation(x: f32, y: f32) -> f32 {
    let fault = 1.2 * (x * 0.056 + y * 0.091).sin()
        + 0.74 * (x * 0.16 - y * 0.083).cos()
        + 0.19 * (x * 0.44 + y * 0.41).sin()
        + 0.075 * (x * 0.83 - y * 0.18).sin();
    let terrace = smooth((y - 31.) / 31.);
    let high = smooth((y - 66.) / 54.);
    let middle = smooth((x.abs() - 76.) / 18.);
    let back = 1. - smooth((y - 124.) / 55.);
    let shelf = smooth((y - 5.8 - fault * middle * 3.) / 4.2) * back;
    let shoulders = 1. - smooth((x.abs() - 92. + fault * 1.6) / 52.);
    let rise = 29. * high * (0.78 + 0.22 * (x * 0.037 + 0.91).cos());
    let hill = 2.16 + 9.5 * terrace + rise + fault * (1.9 * high + middle + 0.12 * terrace);
    // Glacial polish runs along the bedding plane. Leave the two walking
    // terraces and the lighthouse foundation flat where they were cut out.
    let bed = x * 0.743 - y * 0.331 + fault * 0.824;
    let joint = (x * 0.178 + y * 0.32 - 0.483 * fault).cos();
    let slab = 1.94 * (0.271 * bed).sin() + 0.81 * joint + 0.32 * bed.sin()
        - 0.76 * (1. - (3.4 * joint.abs()).min(1.));
    let inland = high * 0.81 + middle * 0.49;
    let mut height = -5. + (hill + 5. + inland * slab) * shelf * shoulders;
    let polished = smooth(((x - 116.).abs() + (y + 108.).abs() - 13.) / 8.)
        * smooth(((x + 119.).abs() + (y - 4.).abs() - 3.) / 7.);
    for (cx, cy, rx, ry, h) in [
        (-118., 6., 28., 43., 23.),
        (-133., -48., 21., 41., 14.),
        (112., -1., 19., 42., 24.),
        (147., -7., 22., 53., 33.),
        (121., -108., 36., 25., 14.),
        (146., -103., 23., 13., 8.),
        (22., -151., 55., 27., 11.),
        (-32., -170., 23., 33., 9.),
        (-81., -95., 16., 12., 6.),
        (-163., -147., 61., 29., 17.),
        (-196., 32., 29., 74., 22.),
        (-170., 122., 33., 48., 29.),
        (174., 125., 51., 63., 24.),
        (206., -73., 19., 39., 13.),
        (157., -205., 74., 27., 22.),
        (-49., 209., 114., 23., 16.),
    ] {
        let u = (x - cx) / rx;
        let v = (y - cy) / ry;
        let q = u * u + v * v;
        if q < 1.5 {
            let shear = smooth(q * 2.) * polished;
            let contour = q + shear * (0.225 * u * v + 0.087 * (v - u) * fault);
            let crest =
                (h + 5.) * (1. - contour) + fault * 1.24 + slab * polished * (0.686 + shear * 0.66);
            height = height.max(crest - 5.);
        }
    }
    // A jointed shelf of gneiss lies just below the old footpath. The
    // central channel remains submerged and can be crossed under the span.
    if (-101.0..-56.).contains(&x) && (-45.0..-4.).contains(&y) {
        for (u, v, rx, ry, crown) in [
            (-74.8, -12.41, 8.64, 5.73, 0.83),
            (-70.56, -18.29, 5.13, 3.78, 0.59),
            (-83.31, -34.24, 8.44, 5.13, 0.77),
            (-78.58, -36.96, 4.985, 2.665, 0.409),
            (-64.6, -16.2, 4.731, 3.58, 1.156),
            (-86.62, -18.31, 5.978, 3.194, 0.532),
        ] {
            let dx = x - u;
            let dy = y - v;
            let a = (dx * 0.925 - dy * 0.38) / rx;
            let b = (dy * 0.925 + dx * 0.38) / ry;
            let seam = (a * a + b * b + 0.031 * slab).max(0.);
            let rock = crown - 0.773 * seam - 1.865 * seam * seam + 0.176 * joint + 0.091 * slab;
            height = height.max(rock);
        }
    }
    let fissure = (x - 128. - 1.77 * (y * 0.125).sin()).abs();
    if fissure < 7. && y < 32. {
        let cut = smooth((fissure - 1.03) / 5.97) * smooth((32. - y) / 8.);
        let weight = smooth((32. - y) / 8.);
        height -= (height + 5.) * (weight - cut);
    }
    height.max(-5.)
}

/// Lichen stains follow fractures in the granite. Turf concentrates on the
/// sheltered inland shelf and in the gaps between low slabs.
pub(super) fn biome(x: f32, y: f32) -> Paint {
    let z = elevation(x, y);
    let wave = (0.112 * x + 0.247 * y).sin() + 0.54 * (0.287 * x - 0.054 * y).cos();
    let seam = (0.743 * x - 0.331 * y + wave).sin();
    let fracture = (0.73 * x + 1.17 * y + 0.113 * z).cos();
    let lee = smooth((y - 19.) / 19.) * (1. - smooth((x.abs() - 67.) / 49.));
    let tide = smooth((z - 0.08) / 1.48);
    let grass = tide * smooth(0.65 * wave + 0.226 * seam + 0.076 * fracture + 1.18 * lee - 0.523);
    let rose = vec3(0.62, 0.521, 0.459) + vec3(0.042, 0.029, 0.022) * seam;
    let vein = vec3(0.46, 0.459, 0.47) + Vec3::splat(0.069 * fracture);
    let granite = rose.lerp(vein, smooth(0.533 * wave - 0.246 * seam + 0.48));
    let heather = vec3(0.386, 0.431, 0.181) + vec3(0.062, 0.016, 0.035) * wave;
    let rgb = granite * (0.653 + 0.347 * tide);
    rgb.lerp(heather, grass).extend(grass).into()
}

pub(super) fn apple(s: &mut Scene, foot: Vec3, phase: f32) {
    let site = Site::new(foot, phase);
    let trunk = vec3(0.135, 0.076, 1.33);
    site.pile(s, -Vec3::Z * 0.19, trunk, 0.227, TAR);
    for j in 0..5u16 {
        let n = f32::from(j);
        let (sn, cs) = (n * 2.39).sin_cos();
        let limb = vec3(cs * 1.229, sn * 1.18, 2.218 + 0.219 * n);
        site.pile(s, trunk, limb, 0.103, TAR);
        for col in [-1., 1.] {
            let at = limb + vec3(sn * 0.479 * col, cs * 0.466 * col, 0.26 + 0.288 * col);
            let hue = 0.93 + 0.17 * (n * 7. + phase + col).sin();
            s.batch.crown(
                site.at(at),
                vec3(1.763, 1.476, 1.517),
                tint([0.392, 0.515, 0.184, 22.], hue),
            );
            s.batch.sphere(
                site.at(at - 0.569 * Vec3::Z),
                Vec3::splat(0.111),
                [0.759, 0.226, 0.118, 22.],
            );
        }
    }
}

fn pine(s: &mut Scene, p: Vec3, height: f32, seed: f32) {
    let site = Site::new(p, seed * 0.281);
    let elbow = vec3(0.055, 0.043, 0.438) * height;
    let top = vec3(0.233 + 0.076 * seed.cos(), -0.085, 0.891) * height;
    site.pile(s, -Vec3::Z * 0.45, elbow, 0.041 * height, TAR);
    site.pile(s, elbow, top, 0.028 * height, TAR);
    for j in 0..6u16 {
        let n = f32::from(j);
        let (sn, cs) = (n * 2.39 + seed).sin_cos();
        let limb = elbow.lerp(top, n / 6.);
        let tip = limb + vec3(cs * 0.244 + 0.09, sn * 0.21, 0.156) * height;
        site.rod(s, limb, tip, height * 0.013, TAR);
        let paint = tint(
            [0.188, 0.294, 0.152, 22.],
            0.95 + 0.216 * (n * 7. + seed).sin(),
        );
        s.batch
            .crown(site.at(tip), vec3(0.426, 0.437, 0.251) * height, paint);
    }
}

fn lighthouse(s: &mut Scene) {
    let z = ground(121., -108.) + 0.418;
    let base = Site::new(vec3(121., -108., z), -0.617);
    base.pile(s, Vec3::Z * (-2.), Vec3::ZERO, 9.24, GRANITE);
    for (a, b, diameter, paint) in [
        (0., 0.64, 6.81, SLATE),
        (0.64, 1.63, 6.3, CHALK),
        (1.63, 6.18, 5.86, LIME),
        (6.18, 9.59, 5.712, RED),
        (9.59, 13.43, 5.581, CHALK),
        (13.43, 13.926, 6.337, SLATE),
        (13.926, 14.126, 6.824, CHALK),
        (14.126, 14.789, 4.817, RED),
        (14.789, 16.827, 4.327, GLASS),
        (16.827, 17.221, 5.187, SLATE),
        (17.221, 17.501, 4.378, COPPER),
        (17.501, 17.746, 3.892, COPPER),
        (17.746, 17.991, 3.117, COPPER),
        (17.991, 18.181, 2.117, COPPER),
        (18.181, 18.477, 1.095, COPPER),
    ] {
        base.pile(s, Vec3::Z * a, Vec3::Z * b, diameter, paint);
    }
    base.trim(s, vec3(-2.919, 0., 1.618), vec3(0.519, 1.347, 2.603), PINE);
    base.rod(s, Vec3::Z * 18.453, Vec3::Z * 19.881, 0.11, IRON);
    for i in 0..24u16 {
        let spoke = base.shifted(Vec3::ZERO, TAU * f32::from(i) / 24.);
        let bend = vec3(3.233, 0., 15.128);
        spoke.rod(s, bend.with_z(14.091), bend, 0.053, SLATE);
        for z in [14.579, 15.123] {
            spoke.rod(
                s,
                vec3(3.234, -0.432, z),
                vec3(3.234, 0.432, z),
                0.047,
                SLATE,
            );
        }
        if i % 2 == 0 {
            spoke.rod(
                s,
                vec3(2.161, 0., 14.771),
                vec3(2.161, 0., 16.836),
                0.098,
                SLATE,
            );
            spoke.rod(
                s,
                vec3(2.171, -0.566, 15.796),
                vec3(2.171, 0.566, 15.796),
                0.164,
                LAMP,
            );
        }
        if i % 6 == 0 {
            for z in [4.23, 8., 11.84] {
                spoke.trim(s, vec3(-2.817, 0., z), vec3(0.422, 0.718, 1.43), SNOW);
                spoke.trim(s, vec3(-3.029, 0., z), vec3(0.063, 0.57, 1.232), GLASS);
            }
        }
    }
    let house = Site::new(vec3(107., -107., ground(107., -107.) + 1.481), 1.378);
    house.box_at(s, vec3(0., 0., -2.345), vec3(9.63, 6.82, 4.587), GRANITE);
    buildings::cottage(s, house, vec3(9.554, 6.719, 3.578), RED, 3);
}

fn beacon(s: &mut Scene) {
    let frame = Site::new(vec3(-119., 4., ground(-119., 4.) + 0.38), 0.548);
    for sign in [-1., 1.] {
        let foot = vec3(1.476 * sign, 0., -1.024);
        let point = vec3(0., 0., 5.486);
        frame.pile(s, foot, point, 0.204, TAR);
        frame.pile(s, vec3(0., sign * 1.41, -0.856), point, 0.147, TAR);
        frame.rod(
            s,
            vec3(0., 0., 6.083),
            vec3(4.151 * sign, 0., -1.102),
            0.033,
            CABLE,
        );
    }
    frame.pile(s, vec3(0., 0., 3.671), vec3(0., 0., 6.486), 0.24, TAR);
    for i in 0..13u16 {
        let n = f32::from(i);
        frame.trim(
            s,
            vec3(0., -0.214, 4.024 + 0.156 * n),
            vec3(3.383 - 0.237 * n, 0.106, 0.149),
            SNOW,
        );
    }
}

fn span(s: &mut Scene, a: Vec3, b: Vec3, width: f32, rail: bool) {
    let run = b - a;
    let len = run.length();
    let angle = run.y.atan2(run.x);
    let q =
        Quat::from_rotation_z(angle) * Quat::from_rotation_y(-run.z.atan2(run.truncate().length()));
    let mid = (a + b) * 0.5;
    s.obb(
        mid - q * Vec3::Z * 0.14,
        vec3(len + 0.449, width, 0.28),
        q,
        DECK,
    );
    let site = Site::new(Vec3::ZERO, 0.);
    for side in [-1., 1.] {
        let dy = side * (width * 0.5 - 0.122);
        s.batch.oriented(
            mid + q * vec3(0., dy, -0.36),
            vec3(len + 0.24, 0.151, 0.194),
            q,
            TAR,
        );
        let outward = q * (Vec3::Y * dy);
        if rail {
            for h in [0.485, 0.984] {
                let edge = outward + Vec3::Z * h;
                site.pile(s, a + edge, b + edge, 0.061, ZINC);
            }
        }
        for i in 0..4u16 {
            let at = a.lerp(b, 0.25 * f32::from(i)) + outward;
            if rail {
                site.pile(s, at, at + Vec3::Z * 0.989, 0.084, ZINC);
            }
            if i % 2 == 0 && mid.z < 6. {
                site.pile(s, at.with_z(-0.299), at - Vec3::Z * 0.202, 0.231, TAR);
            }
        }
    }
}

fn walkway(s: &mut Scene) {
    // Measured above the pink granite left by the last ice sheet.
    for &[a, b] in [
        vec3(85., 6.88, 1.804),
        vec3(91.784, 6.88, 1.925),
        vec3(93.019, -4.24, 2.036),
        vec3(94.836, -14.72, 2.17),
        vec3(96.317, -23.013, 2.879),
        vec3(101.386, -33.198, 3.838),
        vec3(105.124, -38.858, 4.237),
        vec3(113.676, -38.611, 4.852),
        vec3(119.74, -32.471, 4.308),
        vec3(124.877, -21.721, 3.061),
    ]
    .array_windows::<2>()
    {
        span(s, a, b, 2.43, true);
    }
    // A clear water slot continuing north below the suspension crossing.
    let a = vec3(116.31, -12., 19.164);
    let b = vec3(138.39, -12., 19.316);
    span(s, a, b, 2.61, true);
    for y in [-13.202, -10.798] {
        let run = Site::new(Vec3::ZERO, 0.);
        for x in [119., 135.68] {
            run.pile(s, vec3(x, y, 11.917), vec3(x, y, 23.578), 0.284, SLATE);
        }
        let top = |i: u16| {
            let u = f32::from(i) / 16.;
            vec3(119. + 16.68 * u, y, 20.387 + 3.16 * (2. * u - 1.).powi(2))
        };
        for i in 0..16u16 {
            let p = top(i);
            run.rod(s, p, top(i + 1), 0.086, SLATE);
            run.rod(s, p, p.with_z(19.2), 0.031, IRON);
        }
    }
}

fn shelter(s: &mut Scene) {
    let mut seq = 9627053u32;
    let mut sample = || {
        seq = seq.wrapping_mul(1664525).wrapping_add(1013904223);
        (seq >> 8) as f32 * (1. / 16777216.)
    };
    for _ in 0..610 {
        let x = sample() * 404. - 202.;
        let y = sample() * 373. - 175.;
        let z = ground(x, y);
        if z < 1.339 || (y < 92. && y > -67. && x.abs() < 156.) || (x > 76. && y < -72.) {
            continue;
        }
        pine(s, vec3(x, y, z), 3.12 + sample() * 5.277, sample() * TAU);
    }
    // Windbreaks and juniper hug the lee of exposed rock. Keep the crest,
    // sea slot, roofs and start lanes clear of generated props.
    for (cx, cy, radius, count) in [
        (-119., 20., 9., 8),
        (107., 12., 7., 6),
        (155., -24., 8., 5),
        (-92., 57., 13., 12),
        (88., 58., 9., 9),
        (-63., 95., 21., 17),
        (-29., 93., 11., 11),
        (18., 95., 9., 11),
        (76., 90., 11., 8),
        (58., 51., 6., 4),
        (-44., 52., 5., 4),
        (-19., 56., 2., 3),
        (4., -151., 9., 5),
    ] {
        for _ in 0..count {
            let x = cx + radius * (2. * sample() - 1.);
            let y = cy + radius * (2. * sample() - 1.);
            let z = ground(x, y);
            if z > 1.653 {
                pine(s, vec3(x, y, z), 4.5 + sample() * 4.1, sample() * TAU);
            }
        }
    }
    for _ in 0..1659 {
        let x = sample() * 336. - 168.;
        let y = sample() * 311. - 171.;
        let z = ground(x, y);
        if z < 0.438
            || (x.abs() < 88. && y < 86. && y > -64.)
            || ((x - 121.).abs() < 19. && (y + 108.).abs() < 11.)
        {
            continue;
        }
        let leaf = sample() < 0.67;
        let width = 0.837 + 2.417 * sample();
        let paint = if leaf {
            [0.266, 0.363, 0.149, 22.]
        } else {
            GRANITE
        };
        s.batch.crown(
            vec3(x, y, z - 0.104),
            vec3(width, width * 0.69, width * 0.49),
            tint(paint, 0.78 + 0.35 * sample()),
        );
        if leaf && sample() < 0.611 {
            let tuft = Site::new(vec3(x - 0.21, y + 0.165, z), sample() * TAU);
            for j in -2i16..=2 {
                let k = f32::from(j);
                s.batch.oriented(
                    tuft.at(vec3(0.136 * k, 0., 0.34)),
                    vec3(0.059, 0.082, 0.863 - 0.062 * k.abs()),
                    tuft.yaw * Quat::from_rotation_y(0.27 * k),
                    [0.694, 0.618, 0.289, 27.],
                );
            }
        }
    }
}

pub(super) fn build(s: &mut Scene) {
    lighthouse(s);
    beacon(s);
    walkway(s);
    shelter(s);
}
