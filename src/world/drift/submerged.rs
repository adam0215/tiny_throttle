//! Suspended grains are fixed in the slow-moving water. The larger air
//! bubbles come from actual positions of the sinking aircraft. Looking
//! around or skipping a draw changes neither their age nor their origin.
use super::{CARDS, Card, STEP, View};
use crate::world::{spray::LAUNCH, water::Water};
use glam::{Vec3, vec2, vec3};

const PER_STEP: usize = 18;
const _: () = assert!(48 * PER_STEP + LAUNCH.len() <= CARDS);

pub(super) fn draw(water: &Water, level: f32, view: &View, cards: &mut Vec<Card>) {
    let [x, y] = water.drift();
    let current = vec3(x, y, -0.003);
    let mut add = |point: Vec3, radius: f32, alpha: f32, air: f32, wobble: f32| {
        let q = point - view.eye;
        let d = q.length();
        let clip = view.vp * point.extend(1.);
        if clip.w < 0.018 || clip.x.abs().max(clip.y.abs()) > clip.w + radius * 2. {
            return;
        }
        let rim = ((d - 0.018) * 25.).clamp(0., 1.);
        let fade = ((level - point.z + 0.004) * 46.).clamp(0., 1.);
        let coverage = alpha * fade * rim * (1. - 0.63 * d).clamp(0., 1.);
        if coverage > 0.006 {
            cards.push(Card {
                center_radius: point.extend(radius).into(),
                color: [0.42, 0.78, 0.92, coverage],
                motion: [wobble, 0.38 * wobble, air, 5.],
            });
        }
    };
    for bytes in LAUNCH {
        let [a, b, c, k] = bytes.map(|v| f32::from(v) / 255.);
        let point = vec3(a, b, c) * 2.8 + current * view.time;
        let delta = point - view.eye;
        let near = delta - (delta / 2.8).round() * 2.8;
        add(view.eye + near, 0.00057 + k * k * 0.00164, 0.26, 0., 0.);
    }
    let Some(splash) = view.splash else {
        return;
    };
    water.trail(view, |tick, origin, age| {
        let gas = splash.air_remaining(view.time - age);
        let start = (tick as usize % LAUNCH.len()) * PER_STEP;
        let radius = view.drone.radius_m();
        for j in 0..PER_STEP {
            let Some(seed) = LAUNCH.get((start + j) % LAUNCH.len()) else {
                continue;
            };
            let [a, b, c, k] = seed.map(|v| f32::from(v) / 255.);
            let t = age - k * STEP;
            if t <= 0. || k > gas.sqrt() {
                continue;
            }
            let direction = glam::Vec2::from_angle(std::f32::consts::TAU * a);
            let reach = radius * (0.25 + 0.79 * b + 1.4 * (t * 5.).min(1.));
            let sway =
                direction + vec2(-direction.y, direction.x) * (t * 25. + 13. * c).sin() * 0.092;
            let rise = (0.089 + 0.177 * c) * t;
            let p = origin + current * t + (sway * reach).extend(rise - 0.032 * b);
            let fade = (t * 26.).min(1.) * (1. - t * 1.34).max(0.);
            add(
                p,
                (0.00067 + 0.00322 * c * c) * radius * 5.7,
                fade * (0.55 + 0.31 * gas),
                1.,
                c * (t * 21. + 13. * b).sin(),
            );
        }
    });
}
