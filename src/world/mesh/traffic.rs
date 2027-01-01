//! Vehicle tracks and crown footprints on the existing ground binding. The last
//! page is present only at the two sites with heavy vehicle traffic. These
//! are optical depths and tyre coordinates, never collision heights.
use super::{Batch, Shape, Surface, asset, contact::SIZE, weather::Roofs};
use crate::world::{Place, blueprint::appelbacken, surfaces::unorm};
use glam::{Vec2, Vec3, vec2};
use std::hash::{DefaultHasher, Hash, Hasher};

const HALF: f32 = SIZE as f32 * 0.5;
pub(in crate::world) const BYTES: usize = SIZE * SIZE * 4;

// Keep four samples across each metre of the main driving lanes. The
// longer axis covers the outer quays and both ends of the orchard road.
#[derive(Clone, Copy)]
struct Grid {
    centre: Vec2,
    rate: Vec2,
}

const HARBOUR: Grid = Grid {
    centre: vec2(-8., 35.),
    rate: vec2(2.625, 4.),
};
const VALLEY: Grid = Grid {
    centre: vec2(12., 0.),
    rate: vec2(3., 4.),
};

impl Grid {
    fn point(self, i: usize) -> Vec2 {
        self.centre + (vec2((i % SIZE) as f32, (i / SIZE) as f32) + 0.5 - HALF) / self.rate
    }

    fn cell(self, p: Vec2) -> glam::UVec2 {
        ((p - self.centre) * self.rate + HALF)
            .clamp(Vec2::ZERO, Vec2::splat(SIZE as f32))
            .as_uvec2()
    }

    fn projection(self) -> String {
        let scale = self.rate / SIZE as f32;
        let offset = -self.centre * scale;
        format!("vec4f({},{},{},{})", scale.x, scale.y, offset.x, offset.y)
    }
}

pub(in crate::world) fn projections() -> String {
    format!(
        "const YARD_MAP={}; const FARM_MAP={};",
        HARBOUR.projection(),
        VALLEY.projection()
    )
}

fn leaks(s: Surface) -> bool {
    matches!(s.shape, Shape::Imported(model,0) if matches!(usize::from(model),
        asset::FORKLIFT_ID | asset::TRACTOR_ID | asset::BOGIE_ID | asset::WINCH_ID))
        && (s.center.z - 7.).abs() < 3.
}

pub(in crate::world) fn key(batch: &Batch, place: Place) -> u64 {
    let mut hash = DefaultHasher::new();
    hash.write(b"traffic-5");
    if place == Place::Appelbacken {
        hash.write(b"wheel-frame-v2");
    }
    hash.write_u8(place as u8);
    for s in batch.surfaces() {
        let contributes = match place {
            Place::Varvet => Roofs::candidate(s) || leaks(s),
            Place::Appelbacken => {
                matches!(s.shape, Shape::Leaves(_) | Shape::Needles | Shape::Bough)
            }
            Place::Blueprint | Place::Koket | Place::Skaret => false,
        };
        if !contributes {
            continue;
        }
        s.shape.hash(&mut hash);
        hash.write(bytemuck::bytes_of(&s.center.to_array()));
        hash.write(bytemuck::bytes_of(&s.size.to_array()));
        hash.write(bytemuck::bytes_of(&s.rotation.to_array()));
    }
    hash.finish()
}

fn ramp(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// A crown sheds across its whole footprint. Separate roots displace the
// litter and expose dark soil at the bases of the actual trunk and limbs.
fn stamp(grid: Grid, pixels: &mut [f32], at: Vec2, reach: Vec2, gain: f32) {
    let lo = grid.cell(at - reach);
    let hi = grid.cell(at + reach + grid.rate.recip());
    for row in lo.y..hi.y {
        for col in lo.x..hi.x {
            let i = row as usize * SIZE + col as usize;
            let d = ((grid.point(i) - at) / reach).length_squared();
            if let Some(value) = pixels.get_mut(i) {
                let w = gain * ramp(1. - d);
                *value += w * (1. - *value);
            }
        }
    }
}

fn orchard(batch: &Batch) -> Vec<u8> {
    let mut litter = vec![0.; SIZE * SIZE];
    let mut height = vec![0.; SIZE * SIZE];
    for s in batch.surfaces() {
        match s.shape {
            Shape::Leaves(_) | Shape::Needles if s.size.max_element() > 0.51 => {
                let drift = vec2(0.13, -0.05) * s.size.z;
                stamp(
                    VALLEY,
                    &mut litter,
                    s.center.truncate() + drift,
                    s.size.truncate() * 0.72 + 0.37,
                    0.42,
                );
            }
            Shape::Bough if s.size.x > 0.082 => {
                let base = s.lower_end();
                if (base.z - Place::Appelbacken.footing(base.x, base.y)).abs() > 0.69 {
                    continue;
                }
                let radius = Vec2::splat(0.63 + s.size.x.min(1.1) * 1.37);
                stamp(VALLEY, &mut litter, base.truncate(), radius * 1.37, 0.92);
                stamp(VALLEY, &mut height, base.truncate(), radius, 0.048);
            }
            Shape::Block
            | Shape::Cylinder
            | Shape::Sphere
            | Shape::Hex
            | Shape::Gable
            | Shape::Crown
            | Shape::Stone(_)
            | Shape::Bough
            | Shape::Tuft
            | Shape::Reed { .. }
            | Shape::Imported(..)
            | Shape::Leaves(_)
            | Shape::Needles => {}
        }
    }
    // One bilinear lookup returns the cover, bed height and the wheel
    // coordinates. The two sides of each impression push earth upwards.
    let mut out = Vec::with_capacity(BYTES);
    for (row, (roots, cover)) in height
        .as_chunks::<SIZE>()
        .0
        .iter()
        .zip(litter.as_chunks::<SIZE>().0)
        .enumerate()
    {
        let river = appelbacken::stream(VALLEY.point(row * SIZE).y);
        for (col, (&root, &leaves)) in roots.iter().zip(cover).enumerate() {
            let p = VALLEY.point(row * SIZE + col);
            let (depth, wheel) = appelbacken::wheel_imprint(p, river);
            let bed = root.min(0.0625) + depth;
            out.extend([leaves, 0.5 - bed * 8., 0.5 + wheel.x, 0.5 + 0.5 * wheel.y].map(unorm));
        }
    }
    out
}

fn yard(batch: &Batch) -> Vec<u8> {
    let sky = Roofs::over(batch, Some(Place::Varvet));
    let mut grease = vec![0.; SIZE * SIZE];
    for s in batch.surfaces() {
        if leaks(s) {
            for (d, r) in [(0., 1.13), (0.74, 0.57), (-0.63, 0.37)] {
                let leak = s.center + s.rotation * Vec3::new(d, d * 0.41, 0.);
                stamp(
                    HARBOUR,
                    &mut grease,
                    leak.truncate(),
                    vec2(r, r * 0.74),
                    0.93,
                );
            }
        }
    }
    // Every row shares the sway of each lane and its asphalt repairs.
    let columns: Vec<_> = (0..SIZE)
        .map(|i| {
            let x = HARBOUR.point(i).x;
            let shift = (x * 0.065).sin() * 0.33;
            let bay = (x / 17.).round();
            let dx = (x - bay * 17.).abs();
            let offset = 1.37 * (bay * 4.23).sin();
            let width = ramp((2.1 + 0.82 * (bay * 1.89).cos() - dx) * 4.);
            (shift, offset, width)
        })
        .collect();
    let mut out = Vec::with_capacity(BYTES);
    for (i, (oil, &(shift, offset, width))) in
        grease.into_iter().zip(columns.iter().cycle()).enumerate()
    {
        let p = HARBOUR.point(i);
        // Same centrelines as varvet/quays.rs. Follow the lanes and the
        // turn through the west doors. Keep oil, rubber and bitumen separate.
        let road = (p.y + 6.9).abs().min((p.y - 49.5).abs());
        let lane = (road - 2.57 + shift).abs();
        let door = (p.y - 20. + shift).abs();
        let wheels = |d: f32| ramp((0.42 - (d - 0.91).abs()) * 3.46);
        let turn = if (-64.0..-47.).contains(&p.x) && (5.0..22.).contains(&p.y) {
            wheels(((p - vec2(-47., 5.)).length() - 15.).abs())
        } else {
            0.
        };
        let track = wheels(lane).max(wheels(door) * 0.68).max(turn);
        let patch = width * ramp((0.96 - (road - 2.61 - offset).abs()) * 4.);
        let rain = sky.rain(p.extend(7.));
        out.extend([rain, track, patch, oil].map(unorm));
    }
    out
}

pub(in crate::world) fn bake(batch: &Batch, place: Place) -> Vec<u8> {
    match place {
        Place::Varvet => yard(batch),
        Place::Appelbacken => orchard(batch),
        Place::Blueprint | Place::Skaret | Place::Koket => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;

    fn read(map: &[u8], grid: Grid, p: Vec2) -> [u8; 4] {
        let q = grid.cell(p);
        map.as_chunks::<4>()
            .0
            .get(q.y as usize * SIZE + q.x as usize)
            .copied()
            .unwrap_or_default()
    }

    #[test]
    fn both_ends_of_each_road_fit_inside_the_unfaded_page() {
        for (grid, lo, hi) in [
            (HARBOUR, vec2(-184., -75.), vec2(168., 145.)),
            (VALLEY, vec2(-144., -99.), vec2(169., 97.)),
        ] {
            for p in [lo, hi] {
                assert!(((p - grid.centre) * grid.rate).abs().max_element() < 0.46 * SIZE as f32);
                let cell = grid.cell(p);
                let centre = grid.point(cell.y as usize * SIZE + cell.x as usize);
                assert!(((p - centre) * grid.rate).abs().max_element() <= 0.501);
            }
        }
    }

    #[test]
    fn shelter_and_grease_follow_the_geometry_not_the_light() {
        use glam::Quat;
        let mut batch = Batch::default();
        let before = key(&batch, Place::Varvet);
        batch.block(vec3(-24., 0., 12.), vec3(15., 13., 0.26), [0.4; 4]);
        let roof = key(&batch, Place::Varvet);
        assert_ne!(before, roof);
        batch.add(Surface {
            center: vec3(-24., 0., 8.),
            size: Vec3::ONE,
            rotation: Quat::IDENTITY,
            paint: [0.5; 4],
            shape: Shape::Imported(u16::try_from(asset::FORKLIFT_ID).unwrap_or_default(), 0),
        });
        assert_ne!(roof, key(&batch, Place::Varvet));
        let map = yard(&batch);
        assert_eq!(map.len(), BYTES);
        let at = |x, y| read(&map, HARBOUR, vec2(x, y));
        let [rain, _, _, oil] = at(-24., 0.);
        assert_eq!(rain, 0);
        assert!(oil > 198);
        let [rain, _, _, oil] = at(-14., 0.);
        assert_eq!([rain, oil], [255, 0]);
        // The middle of a repaired section on the southern apron.
        assert!(at(0., -4.29)[2] > 193);
    }

    #[test]
    fn canopy_and_wheel_paths_are_registered_in_metres() {
        let mut batch = Batch::default();
        let before = key(&batch, Place::Appelbacken);
        batch.bough(
            vec3(-32., 10., Place::Appelbacken.ground(-32., 10.) + 1.),
            vec3(0.42, 0.42, 2.),
            glam::Quat::IDENTITY,
            [0.5; 4],
        );
        assert_ne!(before, key(&batch, Place::Appelbacken));
        // A floating branch cannot push soil up from the base.
        batch.bough(
            vec3(11., 12., 32.),
            vec3(0.39, 0.41, 2.),
            glam::Quat::IDENTITY,
            [0.5; 4],
        );
        let map = orchard(&batch);
        assert_eq!(map.len(), BYTES);
        let pix = |x, y| read(&map, VALLEY, vec2(x, y));
        let [leaf, root, _, _] = pix(-32., 10.);
        assert!(leaf > 195);
        assert!(pix(11., 12.)[1].abs_diff(128) <= 1);
        assert!(root < 60);
        let [_, bed, _, east] = pix(0., 0.93);
        assert!(bed > 169 && east > 244);
        let [_, _, left, _] = pix(0., 0.69);
        let [_, _, right, _] = pix(0., 1.19);
        assert!(left < right);
    }
}
