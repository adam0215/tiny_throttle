//! Steam feed from the boiler house, with flanged joints, shaped
//! expansion loops and branch lines into the fabrication shop.
use super::*;

pub(super) fn build(s: &mut Scene) {
    for (x, y, h, r) in [(109., 88., 53., 2.83), (-65., 99., 34., 2.16)] {
        stack(s, vec3(x, y, 7.), h, r);
    }
    for (x, y, h, r) in [
        (132., 8., 18., 9.),
        (152., 8., 18., 9.),
        (141., 30., 23., 10.),
        (129., -12.9, 12., 6.2),
        (146., -13.1, 14., 5.7),
    ] {
        tank(s, vec3(x, y, 7.), h, r);
    }
    for n in 0..=16_i16 {
        let x = -130. + 16. * f32::from(n);
        for y in [57.29, 61.07] {
            s.solid([x, y, 10.06], [0.284, 0.294, 6.12], IRON);
            s.trim([x, y, 7.33], [0.59, 0.59, 0.66], SLIP);
            girder(s, vec3(x, y, 11.44), vec3(x, 59.18, 13.07), 0.17, TEAL);
        }
        s.solid([x, 59.18, 13.18], [0.48, 4.35, 0.361], TEAL);
    }
    for (y, r, tint) in [
        (58., 0.44, OXIDE),
        (59.34, 0.656, ZINC),
        (60.58, 0.359, TEAL),
    ] {
        let mut start = vec3(-130., y, 13.345 + r);
        for x in [-78., -15., 48., 93.] {
            let at = vec3(x, y, start.z);
            pipe(s, start, at, r * 2., tint);
            let mut last = at;
            for (dx, dz) in [(0., 3.18), (6., 3.18), (6., 0.)] {
                let p = at + vec3(dx, 0., dz);
                pipe(s, last, p, r * 2., tint);
                s.batch.sphere(p, Vec3::splat(2. * r), tint);
                last = p;
            }
            s.batch.sphere(at, Vec3::splat(2. * r), tint);
            start = last;
        }
        let end = vec3(139., y, start.z);
        pipe(s, start, end, 2. * r, tint);
        for (x, endpoint) in [
            (-130., 65.5),
            (-2., 40.),
            (28., 40.),
            (75., 74.5),
            (139., 30.),
        ] {
            let p = vec3(x, y, start.z);
            let approach = if endpoint > y { 1. } else { -1. };
            // Each pipe takes its own lane on the cross-over.
            let delta = vec3((y - 59.34) * 1.59, 0., 0.);
            let elbow = p + delta;
            let wall = if x == -130. {
                RAIL.south_wall(elbow.x)
            } else if x == 75. {
                FOUNDRY.south_wall(elbow.x)
            } else {
                endpoint
            };
            let finish = vec3(elbow.x, wall, start.z);
            s.batch.sphere(elbow, Vec3::splat(2. * r), tint);
            pipe(s, elbow, finish, 2. * r, tint);
            for offset in [2., 5.] {
                let p = finish - Vec3::Y * offset * approach;
                wire(s, p - Vec3::Y * 0.135, p + Vec3::Y * 0.135, 2.38 * r, IRON);
            }
        }
        for j in -8..=8_i16 {
            let p = vec3(16. * f32::from(j) - 2., y, start.z);
            for dx in [-0.126, 0.126] {
                let at = p + Vec3::X * dx;
                wire(
                    s,
                    at - Vec3::X * 0.092,
                    at + Vec3::X * 0.092,
                    2.32 * r,
                    IRON,
                );
            }
        }
    }
}

fn stack(s: &mut Scene, p: Vec3, h: f32, r: f32) {
    s.solid((p + Vec3::Z * 2.7).into(), [r * 2.47, r * 2.47, 5.4], BRICK);
    let slice = h / 15.;
    for i in 1..15_u16 {
        let t = f32::from(i);
        let width = (1. - 0.023 * t) * r;
        let bottom = p + Vec3::Z * slice * t;
        let paint = match i {
            9 | 11 | 13 => CREAM,
            10 | 12 | 14 => RED,
            _ => BRICK,
        };
        pipe(s, bottom, bottom + Vec3::Z * slice, 2. * width, paint);
        column(s, bottom, width + 0.098, 0.237, IRON);
        if matches!(i, 7 | 13) {
            let rail = |angle: f32| bottom + vec3(angle.cos(), angle.sin(), 0.) * (width + 1.23);
            column(s, bottom, width + 1.474, 0.382, TEAL);
            for j in 0..14_u16 {
                let t = f32::from(j) * TAU / 14.;
                let a = rail(t);
                let b = rail(t + TAU / 14.);
                wire(s, a, a + Vec3::Z * 1.35, 0.078, YELLOW);
                wire(s, a + Vec3::Z * 1.35, b + Vec3::Z * 1.35, 0.072, YELLOW);
            }
        }
    }
    let top = p + Vec3::Z * h;
    column(s, top, 0.681 * r, 0.397, IRON);
    column(s, top + Vec3::Z * 0.22, 0.553 * r, 0.091, RUBBER);
    for side in [-1., 1.] {
        column(
            s,
            top + vec3(side * r * 0.633, 0., 0.38),
            0.146,
            0.41,
            BEACON,
        );
    }
}

fn tank(s: &mut Scene, p: Vec3, h: f32, r: f32) {
    pipe(s, p, p + Vec3::Z * h, 2. * r, CREAM);
    column(s, p + Vec3::Z * 0.37, r + 0.56, 0.74, SLIP);
    column(s, p + Vec3::Z * 1.66, r + 0.036, 1.81, SEA_GREEN);
    let top = p + Vec3::Z * h;
    column(s, top, r + 0.229, 0.335, ROOF);
    // Identification bands wrap the shell. A breather and its isolation
    // valve stand off the west side, visible down the shop's centre line.
    let band = if h > 18. { SEA_GREEN } else { OXIDE };
    column(s, p + Vec3::Z * h * 0.741, r + 0.052, 0.437, band);
    if r >= 9. {
        let base = p - Vec3::X * (r + 0.496);
        let head = base + Vec3::Z * (h + 0.968);
        pipe(s, base, head, 0.364, TEAL);
        pipe(s, head, head + Vec3::X * 1.69, 0.364, TEAL);
        pipe(
            s,
            head + Vec3::X * 1.69,
            head + vec3(1.69, 0., -0.92),
            0.364,
            TEAL,
        );
        for segment in 0..5_u16 {
            let foot = base + Vec3::Z * (1.193 + h * 0.194 * f32::from(segment));
            column(s, foot, 0.293, 0.174, ZINC);
            s.trim((foot + Vec3::X * 0.293).into(), [0.536, 0.188, 0.126], IRON);
        }
        let valve = base + Vec3::Z * 1.726;
        column(s, valve, 0.278, 0.506, IRON);
        wire(s, valve, valve - Vec3::X * 0.635, 0.124, ZINC);
        wire(s, valve - Vec3::X * 0.6, valve - Vec3::X * 0.68, 0.654, RED);
        column(s, head, 0.283, 0.474, ZINC);
        column(s, head + Vec3::Z * 0.301, 0.198, 0.206, BEACON);
    }
    for i in 1..=4_u16 {
        column(
            s,
            p + Vec3::Z * h * 0.198 * f32::from(i),
            r + 0.06,
            0.104,
            ZINC,
        );
    }
    for offset in [0.273, 0.788] {
        let theta = offset * TAU;
        let vent = top + vec3(theta.cos(), theta.sin(), 0.) * (r * 0.69);
        column(s, vent + Vec3::Z * 0.7, 0.49, 1.37, ZINC);
        column(s, vent + Vec3::Z * 1.38, 0.67, 0.112, IRON);
    }
    for sign in [-1., 1.] {
        let p = p + vec3(0.407 * sign, -r - 0.44, 0.);
        wire(s, p, p + Vec3::Z * (h + 1.1), 0.102, IRON);
    }
    for i in 0..43_u16 {
        s.batch.block(
            p + vec3(0., -r - 0.44, (h + 0.91) * f32::from(i) / 43.),
            vec3(0.86, 0.068, 0.075),
            ZINC,
        );
    }
    let point = |theta: f32| top + vec3(theta.cos(), theta.sin(), 0.) * (r - 0.29);
    for i in 0..20_u16 {
        let angle = f32::from(i) * TAU / 20.;
        let a = point(angle);
        let b = point(angle + TAU / 20.);
        wire(s, a, a + Vec3::Z * 1.32, 0.083, IRON);
        wire(s, a + Vec3::Z * 1.32, b + Vec3::Z * 1.32, 0.082, YELLOW);
    }
}
