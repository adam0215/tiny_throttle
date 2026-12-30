//! Fourth-order Butterworth band-pass, swept both ways to keep the impact on its cue.
use crate::recipe::RATE;
use std::f64::consts::PI;

#[derive(Clone, Copy, Default)]
struct Section {
    a1: f64,
    a2: f64,
    b0: f64,
    b1: f64,
}

fn band([low, high]: [u32; 2]) -> [Section; 4] {
    let [a, b] = [low, high].map(|hz| (PI * f64::from(hz) / RATE as f64).tan());
    let span = b - a;
    let mut gain = (span * span).powi(2);
    let mut sections = [Section::default(); 4];
    // Two pairs of low-pass poles. Each pair maps to two digital biquads.
    let (pairs, _) = sections.as_chunks_mut::<2>();
    for (angle, pair) in [5., 7.].into_iter().zip(pairs) {
        let (sin, cos) = (angle * PI / 8.).sin_cos();
        let (x, y) = (cos * span * 0.5, sin * span * 0.5);
        let square = x * x - y * y - a * b;
        let length = square.hypot(2. * x * y);
        let dx = ((length + square) * 0.5).sqrt();
        let dy = -((length - square) * 0.5).sqrt();
        for (side, section) in [-1., 1.].into_iter().zip(pair) {
            let (r, s) = (x + side * dx, y + side * dy);
            let denominator = (1. - r).powi(2) + s * s;
            gain /= denominator;
            section.a1 = 2. * (r * r + s * s - 1.) / denominator;
            section.a2 = ((1. + r).powi(2) + s * s) / denominator;
        }
    }
    // Limit internal peaks by placing the less resonant sections first.
    sections.sort_unstable_by(|a, b| a.a2.total_cmp(&b.a2));
    for (i, section) in sections.iter_mut().enumerate() {
        section.b0 = if i == 0 { gain } else { 1. };
        section.b1 = if i < 2 { 2. } else { -2. } * section.b0;
    }
    sections
}

fn sweep(data: &mut [f64], sections: &[Section]) {
    let Some(mut initial) = data.first().copied() else {
        return;
    };
    for &Section { a1, a2, b0, b1 } in sections {
        let dc = (2. * b0 + b1) / (1. + a1 + a2);
        let mut z1 = (dc - b0) * initial;
        let mut z2 = (b0 - a2 * dc) * initial;
        initial *= dc;
        for value in &mut *data {
            let x = *value;
            let y = b0 * x + z1;
            z1 = b1 * x - a1 * y + z2;
            z2 = b0 * x - a2 * y;
            *value = y;
        }
    }
}

pub(super) fn equalize(input: &[f32], edges: [u32; 2]) -> Vec<f64> {
    // Extend by three filter lengths with odd reflection at each endpoint.
    let [first, .., last] = input else {
        return Vec::new();
    };
    let pad = (3 * (2 * 4 + 1)).min(input.len() - 1);
    let mut samples = Vec::with_capacity(input.len() + 2 * pad);
    samples.extend(
        input
            .iter()
            .skip(1)
            .take(pad)
            .rev()
            .map(|x| f64::from(2. * first - x)),
    );
    samples.extend(input.iter().copied().map(f64::from));
    samples.extend(
        input
            .iter()
            .rev()
            .skip(1)
            .take(pad)
            .map(|x| f64::from(2. * last - x)),
    );
    let sections = band(edges);
    for _ in 0..2 {
        sweep(&mut samples, &sections);
        samples.reverse();
    }
    samples.drain(..pad);
    samples.truncate(input.len());
    samples
}
