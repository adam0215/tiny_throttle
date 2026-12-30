//! Cut points are integer milliseconds. Each millisecond contains exactly 24 samples.
use crate::filter;
use std::f64::consts::{FRAC_PI_2, TAU};
use std::io;
use std::ops::Range;

pub(super) const RATE: usize = 24_000;

pub(super) const fn frames(ms: usize) -> usize {
    ms * (RATE / 1000)
}

pub(super) struct Cut {
    pub name: &'static str,
    pub source: u32,
    pub ms: Range<usize>,
    band: [u32; 2],
    overlap: usize,
}

impl Cut {
    pub(super) fn range(&self) -> Range<usize> {
        frames(self.ms.start)..frames(self.ms.end)
    }
}

const fn cut(
    name: &'static str,
    source: u32,
    ms: Range<usize>,
    band: [u32; 2],
    overlap: usize,
) -> Cut {
    Cut {
        name,
        source,
        ms,
        band,
        overlap: frames(overlap),
    }
}

pub(super) const CUTS: [Cut; 13] = [
    cut("hard1", 556648, 1390..1610, [80, 8900], 0),
    cut("hard2", 556648, 2500..2740, [80, 8900], 0),
    cut("wood1", 556648, 8930..9180, [75, 5400], 0),
    cut("wood2", 556648, 10440..10710, [75, 5400], 0),
    cut("soft1", 556648, 24860..25130, [75, 2300], 0),
    cut("soft2", 556648, 27030..27360, [75, 2300], 0),
    cut("alloy1", 238897, 21900..22150, [80, 8900], 0),
    cut("alloy2", 238897, 22740..22980, [80, 8900], 0),
    cut("sheet", 262516, 0..330, [125, 7900], 0),
    cut("crack", 332036, 48748..48930, [190, 6800], 0),
    cut("cement", 422431, 360..760, [210, 6800], 80),
    cut("plank", 104013, 1060..3460, [130, 5200], 230),
    cut("rail", 238897, 1680..2960, [220, 8100], 150),
];

pub(super) struct Clip {
    pub bytes: Vec<u8>,
    pub peak: f64,
    pub rms: f64,
}

fn stretch(input: &[f64]) -> Vec<f64> {
    // The short scrape would repeat a squeak. Overlap 100 ms grains at
    // the same offsets as the original PCG64 sequence seeded with 422431.
    let starts = [
        3645, 889, 1767, 3938, 1938, 3691, 5522, 1851, 2570, 2677, 3272, 7001, 72, 1445, 770, 4089,
        6225, 6890, 3252, 3051, 337, 1995, 4576, 2884, 4594, 6455, 3619, 4911, 683, 2293, 234,
        4911, 5182, 3087, 6907, 6194, 1820, 14, 553, 7043, 4559, 4926, 5545, 1456, 1803, 2386,
        5431, 2719, 1146, 1593, 2304, 5286, 6420, 6720, 3527, 641, 3864,
    ];
    let hann: [f64; 2400] = std::array::from_fn(|i| 0.5 - 0.5 * (TAU * i as f64 / 2399.).cos());
    let mut bed = vec![0.; RATE * 2];
    for (i, start) in starts.into_iter().enumerate() {
        let grain = input.split_at(start).1;
        let dest = bed.split_at_mut(i * 800).1;
        for ((value, sample), weight) in dest.iter_mut().zip(grain).zip(&hann) {
            *value += sample * weight;
        }
    }
    bed.drain(..hann.len());
    bed.truncate(2 * RATE - 2 * hann.len());
    bed
}

fn peak(samples: &[f64]) -> f64 {
    samples.iter().copied().map(f64::abs).fold(0., f64::max)
}

fn deviation(samples: &[f64]) -> f64 {
    let n = samples.len() as f64;
    let mean = samples.iter().sum::<f64>() / n;
    (samples.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n).sqrt()
}

fn sustain(samples: &mut [f64], overlap: usize) -> (&mut [f64], f64) {
    // Blend the tail into the discarded head. The last sample and the
    // new first sample are neighbours in the original recording.
    let (head, body) = samples.split_at_mut(overlap);
    let tail = body.split_at_mut(body.len() - overlap).1;
    for (i, (a, b)) in head.iter().zip(tail).enumerate() {
        let (sin, cos) = (FRAC_PI_2 * i as f64 / (overlap - 1) as f64).sin_cos();
        *b = *b * cos + a * sin;
    }
    let drive = 3.4 * deviation(body);
    if drive == 0. {
        return (body, 0.);
    }
    for x in &mut *body {
        *x = (*x / drive).tanh();
    }
    let gain = 0.19 / deviation(body);
    (body, gain)
}

fn strike(samples: &mut [f64]) -> (&mut [f64], f64) {
    let threshold = 0.055 * peak(samples);
    let onset = samples
        .iter()
        .position(|v| v.abs() >= threshold)
        .unwrap_or_default();
    let body = samples.split_at_mut(onset.saturating_sub(frames(1))).1;
    for (i, sample) in body.iter_mut().take(12).enumerate() {
        *sample *= i as f64 / 11.;
    }
    let n = frames(28).min(body.len());
    for (i, sample) in body.iter_mut().rev().take(n).enumerate() {
        *sample *= (i as f64 / (n - 1) as f64).powi(2);
    }
    // Match the loudest 20 ms while reserving ten percent peak headroom.
    let mut power = 0.;
    let mut loudest: f64 = 0.;
    let mut expired = body.iter();
    for (i, x) in body.iter().enumerate() {
        power += x * x;
        if i >= frames(20)
            && let Some(old) = expired.next()
        {
            power -= old * old;
        }
        loudest = loudest.max(power);
    }
    let rms = (loudest / frames(20) as f64).sqrt();
    let gain = (0.90 / peak(body)).min(0.22 / rms);
    (body, gain)
}

pub(super) fn bake(cut: &Cut, input: &[f32]) -> io::Result<Clip> {
    let invalid = || {
        io::Error::other(format!(
            "Incomplete, silent or clipped audio in {}",
            cut.name
        ))
    };
    if input.len() != cut.range().len() || !input.iter().all(|v| v.is_finite()) {
        return Err(invalid());
    }
    let mut samples = filter::equalize(input, cut.band);
    if cut.name == "cement" {
        samples = stretch(&samples);
    }
    let (body, gain) = if cut.overlap == 0 {
        strike(&mut samples)
    } else {
        sustain(&mut samples, cut.overlap)
    };
    if gain <= 0. || !gain.is_finite() {
        return Err(invalid());
    }
    let mut bytes = Vec::with_capacity(body.len() * 2);
    for value in &mut *body {
        *value *= gain;
        if !value.is_finite() || value.abs() >= 1. {
            return Err(invalid());
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "finite PCM sample inside ±32767"
        )]
        let pcm = (*value * 32767.).round_ties_even() as i16;
        bytes.extend_from_slice(&pcm.to_le_bytes());
    }
    Ok(Clip {
        bytes,
        peak: peak(body),
        rms: deviation(body),
    })
}
