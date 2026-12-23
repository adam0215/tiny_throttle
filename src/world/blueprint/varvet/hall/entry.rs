//! The plate shop's outer doors were retrofitted with powered slides.
//! Keep the personnel access and its crash guards outside both leaves.
use super::*;

pub(super) fn apron(s: &mut Scene, x: f32, outer: f32, side: f32) {
    let edge = |u: f32, v: f32, h: f32| vec3(x + outer * u, 20. + side * v, 7. + h);
    // A flangeway lets forklift wheels cross the recessed runner. Break at
    // both transfer rails rather than drawing a second track through them.
    for (a, b) in [(0., 4.82), (5.18, 17.59)] {
        let span = b - a;
        let y = (a + b) * 0.5;
        s.batch
            .block(edge(0.61, y, 0.005), vec3(0.334, span, 0.012), IRON);
        s.batch
            .block(edge(0.54, y, 0.014), vec3(0.064, span, 0.013), ZINC);
    }
    let stop = edge(0.62, 17.583, 0.3185);
    s.batch.block(stop, vec3(0.82, 0.163, 0.638), RUST);
    s.batch.block(
        stop - Vec3::Y * side * 0.137,
        vec3(0.66, 0.15, 0.449),
        RUBBER,
    );
    // Sagging motor feed loops, suspended from a narrow carrier below
    // the glazing. The last loop bunches up against the parked trolley.
    let support = edge(1.11, 12.856, 14.859);
    s.batch.block(support, vec3(0.213, 9.719, 0.155), ZINC);
    for v in [8.14, 11.85, 15.18, 17.62] {
        s.batch
            .block(edge(0.739, v, 14.861), vec3(0.82, 0.148, 0.168), RUST);
    }
    for [a, b] in [8.26, 10.82, 13.18, 15.22, 16.51, 17.49].array_windows() {
        let start = edge(1.136, *a, 14.756);
        let end = edge(1.136, *b, 14.756);
        s.batch.block(start, vec3(0.26, 0.193, 0.21), IRON);
        catenary(s, start, end, 1.58 - 0.35 * (b - a), 0.057, RUBBER);
    }
    let signal = edge(1.085, 8.29, 13.965);
    s.batch.block(signal, vec3(0.284, 0.579, 1.318), IRON);
    s.batch.block(
        signal + vec3(-outer * 0.212, 0., 0.394),
        vec3(0.225, 0.215, 0.936),
        ZINC,
    );
    for (h, glass) in [(0.271, RED), (-0.271, SEA_GREEN)] {
        let p = signal + Vec3::Z * h;
        wire(s, p, p + Vec3::X * outer * 0.198, 0.434, RUBBER);
        wire(
            s,
            p + Vec3::X * outer * 0.19,
            p + Vec3::X * outer * 0.223,
            0.311,
            glass,
        );
        s.batch.block(
            p + vec3(outer * 0.273, 0., 0.211),
            vec3(0.34, 0.451, 0.059),
            ROOF,
        );
    }

    let y = 18.6;
    let down = Quat::from_rotation_y(outer * 0.147);
    s.batch
        .oriented(edge(0.793, y, 2.92), vec3(1.25, 2.36, 0.1), down, ROOF);
    s.batch
        .block(edge(1.422, y, 2.804), vec3(0.068, 2.431, 0.19), ZINC);
    for i in -2..=2i16 {
        s.batch.oriented(
            edge(0.798, y + f32::from(i) * 0.476, 2.99),
            vec3(1.265, 0.044, 0.066),
            down,
            ZINC,
        );
    }
    for sign in [-1., 1.] {
        let jamb = y + sign * 0.695;
        s.batch
            .block(edge(0.374, jamb, 1.263), vec3(0.223, 0.105, 2.526), IRON);
        let v = y + sign * 1.048;
        wire(s, edge(0.214, v, 2.211), edge(1.264, v, 2.824), 0.089, RUST);
        let foot = edge(1.385, v, 0.);
        column(s, foot + Vec3::Z * 0.068, 0.237, 0.132, IRON);
        pipe(s, foot, foot + Vec3::Z * 1.01, 0.183, CRANE);
        for z in [0.427, 0.693, 0.981] {
            column(s, foot + Vec3::Z * z, 0.1, 0.104, IRON);
        }
    }
    s.batch
        .block(edge(0.413, y, 2.457), vec3(0.168, 1.374, 0.122), TEAL);
    s.batch
        .block(edge(0.684, y, 0.047), vec3(0.789, 1.542, 0.106), SLIP);
    s.drain(edge(1.44, y, 0.004));
    for i in -4i16..=4 {
        let v = 12.863 + f32::from(i) * 0.853;
        if x > 0. && i == -2 {
            continue;
        }
        let color = weathered(YELLOW, 0.692 + (v * 8.15).sin() * 0.121);
        s.batch.oriented(
            edge(1.669, v, 0.005),
            vec3(1.27, 0.134, 0.011),
            Quat::from_rotation_z(side * outer * 0.692),
            color,
        );
    }
}

// Recess the rotor in a turned casing. Flat oblique vanes read in silhouette
// behind a pair of steel guards even when the gable is backlit.
pub(super) fn extractor(s: &mut Scene, x: f32, outer: f32) {
    let axis = Vec3::X * outer;
    let base = vec3(x, 20., 31.52);
    for (u, depth, diameter, paint) in [
        (0.157, 0.31, 4.27, IRON),
        (0.458, 0.058, 4.106, ZINC),
        (0.51, 0.049, 3.94, RUBBER),
        (0.546, 0.414, 0.916, TEAL),
        (0.948, 0.126, 0.641, IRON),
    ] {
        wire(
            s,
            base + axis * u,
            base + axis * (u + depth),
            diameter,
            paint,
        );
    }
    for i in 0..8u16 {
        let turn = Quat::from_rotation_x(f32::from(i) * TAU / 8. + 0.285);
        let blade = base + axis * 0.746 + turn * vec3(0., 0.078, 1.117);
        s.batch.oriented(
            blade,
            vec3(0.096, 0.639, 1.49),
            turn * Quat::from_rotation_z(outer * 0.417),
            weathered(ZINC, 0.736),
        );
        let rim = base + turn * vec3(0., 0., 2.032);
        wire(s, rim + axis * 0.483, rim + axis * 0.682, 0.124, RUST);
    }
    for i in -3i16..=3 {
        let y = f32::from(i) * 0.563;
        let half = (4.219 - y * y).sqrt();
        let delta = Vec3::Z * half;
        let point = base + Vec3::Y * y + axis * 1.117;
        wire(s, point - delta, point + delta, 0.056, IRON);
        for tip in [point - delta, point + delta] {
            wire(s, tip, tip - axis * 0.683, 0.056, IRON);
        }
    }
}
