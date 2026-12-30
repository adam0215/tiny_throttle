//! Catchments follow the same triangles' height samples as the flight mesh.
//! Accumulate a unit of rain per square metre in one high-to-low pass. Split
//! the flow between downhill neighbours to keep the grid out of the texture.
use super::Site;
use frottle_workers::bake::Cache;
use std::hash::{DefaultHasher, Hasher};

pub(super) fn bake(site: &Site) -> Vec<u8> {
    if site.heights.is_empty() {
        return Vec::new();
    }
    // An upstream edit can affect a distant basin. Keep this stage independent
    // of the sun, props, shoreline and paint, but key the entire height field.
    let cache = Cache::local();
    let slot = 51000 + u32::from(site.place as u8);
    let mut hash = DefaultHasher::new();
    hash.write(b"drainage-1");
    hash.write_u32(site.pitch.to_bits());
    hash.write(bytemuck::cast_slice(&site.heights));
    let key = hash.finish();
    if let Some(data) = cache
        .as_ref()
        .and_then(|c| c.read(slot, key, site.heights.len()))
    {
        return data;
    }
    let map = accumulate(&site.heights, Site::GRID, site.pitch);
    if let Some(cache) = cache
        && let Err(error) = cache.write(slot, key, &map)
    {
        eprintln!("Drainage cache unavailable · {error}");
    }
    map
}

fn accumulate(heights: &[f32], width: usize, pitch: f32) -> Vec<u8> {
    let mut order: Vec<_> = heights.iter().copied().enumerate().collect();
    order.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
    let mut runoff = vec![0_f32; heights.len()];
    let mut sediment = vec![0; heights.len()];
    for (index, z) in order {
        let Some(&incoming) = runoff.get(index) else {
            continue;
        };
        let x = index % width;
        let y = index / width;
        let mut branches = [(0, 0_f32); 8];
        let mut next = branches.iter_mut();
        let mut total = 0.;
        let mut steepest = 0_f32;
        for row in y.saturating_sub(1)..=(y + 1).min(width - 1) {
            for col in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                let i = row * width + col;
                let Some(&down) = heights.get(i) else {
                    continue;
                };
                if down >= z {
                    continue;
                }
                let weight = if col != x && row != y { 0.5 } else { 1. };
                let slope_sq = (z - down) * (z - down) * weight;
                steepest = steepest.max(slope_sq);
                total += slope_sq;
                if let Some(branch) = next.next() {
                    *branch = (i, slope_sq);
                }
            }
        }
        // A hollow collects fines while a steep rock face sheds them. A
        // springless flat patch receives no runoff and remains untouched.
        let load = incoming / (incoming + 32.);
        let settling = pitch / (pitch + 3. * steepest.sqrt());
        if let Some(value) = sediment.get_mut(index) {
            let amount = load * (0.32 + 0.68 * settling);
            *value = super::unorm(amount);
        }
        if total > f32::EPSILON {
            let flow = (incoming + pitch * pitch) / total;
            for (i, weight) in branches.into_iter().take_while(|&(_, w)| w > 0.) {
                if let Some(cell) = runoff.get_mut(i) {
                    *cell += weight * flow;
                }
            }
        }
    }
    sediment
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rain_collects_in_a_hollow_but_never_crosses_a_divide() {
        // Two downhill runs end at different sides of a ridge. The second
        // receives no rain from the far side after the first valley changes.
        let field = |peak: f32| [peak, 0., 4., 1., 2.].repeat(5);
        let a = accumulate(&field(2.), 5, 1.);
        let b = accumulate(&field(0.), 5, 1.);
        assert!(a.get(11) > b.get(11));
        assert_eq!(a.get(13), b.get(13));
        assert_eq!(a.get(12), Some(&0));
        assert_eq!(accumulate(&[2.; 25], 5, 1.), vec![0; 25]);
    }

    #[test]
    fn mirrored_slopes_feed_the_same_basin() {
        let h = [2., 2., 2., 2., 1., 2., 2., 2., 2.];
        let map = accumulate(&h, 3, 1.);
        // Eight one-square-metre cells drain into the lowest cell.
        assert_eq!(map.get(4), Some(&51));
        assert_eq!(map.iter().filter(|&&s| s != 0).count(), 1);
    }
}
