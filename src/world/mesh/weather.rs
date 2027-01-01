//! Static rain shadows and stock selection. Measure exposure in world space
//! once, before sorting instances, splitting decks or choosing mesh LODs.
use super::{Batch, Shape, Surface, asset};
use crate::world::{Place, surfaces::unorm};
use glam::{Vec2, Vec3, vec2};

const SIDE: usize = 512;
const HALF: f32 = SIDE as f32 * 0.5;
const CELL: f32 = 0.75;

pub(super) struct Roofs {
    tops: Vec<f32>,
}

impl Surface {
    pub(super) fn lower_end(self) -> Vec3 {
        let axis = self.rotation * Vec3::Z;
        self.center - axis.z.signum() * axis * (0.5 * self.size.z)
    }
}

impl Roofs {
    pub(super) fn candidate(s: Surface) -> bool {
        s.shape == Shape::Block && s.size.x.min(s.size.y) >= 0.91 && s.size.z <= 0.81
    }

    pub(super) fn over(batch: &Batch, place: Option<Place>) -> Self {
        let mut roofs = Self { tops: Vec::new() };
        if !place.is_some_and(|p| p.water().is_some()) {
            return roofs;
        }
        roofs.tops.resize(SIDE * SIDE, f32::NEG_INFINITY);
        for s in batch.surfaces() {
            if !Self::candidate(s) {
                continue;
            }
            // Rasterize the sloping upper face, including glass skylights.
            // Invert its projected axes, not its axis-aligned bounds.
            let n = s.rotation * Vec3::Z;
            if n.z < 0.56 {
                continue;
            }
            let a = s.rotation * Vec3::X * s.size.x * 0.5;
            let b = s.rotation * Vec3::Y * s.size.y * 0.5;
            let c = s.center + n * s.size.z * 0.5;
            let half = (a.abs() + b.abs()).truncate();
            let corner = |p: Vec2| {
                (p / CELL + HALF)
                    .clamp(Vec2::ZERO, Vec2::splat(SIDE as f32))
                    .as_uvec2()
            };
            let lo = corner(c.truncate() - half);
            let hi = corner(c.truncate() + half + CELL);
            let u = b.truncate();
            let v = a.truncate();
            let inv = v.perp_dot(u).recip();
            for y in lo.y..hi.y {
                for x in lo.x..hi.x {
                    let p = (vec2(x as f32, y as f32) + 0.5 - HALF) * CELL - c.truncate();
                    let i = p.perp_dot(u) * inv;
                    let j = v.perp_dot(p) * inv;
                    if i.abs().max(j.abs()) <= 1.
                        && let Some(z) = roofs.tops.get_mut(y as usize * SIDE + x as usize)
                    {
                        *z = z.max(c.z + i * a.z + j * b.z);
                    }
                }
            }
        }
        roofs
    }

    pub(super) fn rain(&self, p: Vec3) -> f32 {
        if self.tops.is_empty() {
            return 0.;
        }
        let at = (p.truncate() / CELL + HALF).floor().as_ivec2();
        let mut covered = 0.;
        for (u, v) in [(0, 0), (-1, 0), (1, 0), (0, 1), (0, -1)] {
            let x = (at.x + u).cast_unsigned() as usize;
            let y = (at.y + v).cast_unsigned() as usize;
            if x < SIDE && y < SIDE && self.tops.get(y * SIDE + x).is_some_and(|&z| z > p.z + 0.38)
            {
                covered += 0.2;
            }
        }
        1. - covered
    }

    pub(super) fn finish(&self, s: Surface, place: Option<Place>) -> u32 {
        if s.shape == Shape::Bough {
            // Bark already carries its own per-limb phase and exposure.
            // Reuse the stock word for the soil datum at the lower end
            // of a branch, even where an exposed root runs downhill.
            let root = s.lower_end();
            return place
                .map_or(0., |p| p.ground_triangle(root.x, root.y).0)
                .to_bits();
        }
        // Stable in Studio when an unrelated object is inserted or removed.
        let [a, b, c] = s.center.to_array().map(f32::to_bits);
        let mut h = a ^ b.rotate_left(11) ^ c.rotate_left(23);
        h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
        h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
        let [seed, age, ..] = h.to_le_bytes();
        let rain = self.rain(s.center);
        let climate = 0.32 + 0.36 * rain + 0.31 * f32::from(age) / 255.;
        // The dry kitchen can reuse the rain channel to shade the foot
        // of a vessel in the same space as the counter contact map.
        let exposure = if place == Some(Place::Koket) && matches!(s.shape, Shape::Imported(..)) {
            crate::world::bake_data::foot_mask(s)
        } else {
            unorm(rain)
        };
        u32::from_le_bytes([seed, exposure, unorm(climate), stock(s)])
    }
}

// These are surface treatments, not new saved scene tags. The same tag
// can denote plaster on a wall, flax on a towel or clay on a pot.
// Embed the same names in the specialised flight and live Studio shaders.
// No changes to the scene packet or the material catalogue are needed.
macro_rules! treatments {
    ($($name:ident = $value:literal,)*) => {
        $(const $name: u8 = $value;)*
        pub(in crate::world) const TREATMENTS: &str = concat!(
            $("const ", stringify!($name), "=", stringify!($value), "u;\n",)*
        );
    };
}

treatments! {
    PLAIN = 0,
    BOX_STEEL = 1,
    MACHINERY = 2,
    LINEN = 3,
    HANDLED_METAL = 4,
    POTTERY = 5,
    ROOF_SHEET = 6,
    BOOKBINDING = 7,
    PLANT_POT = 8,
    PAPER = 9,
    VINYL = 10,
    TURF = 11,
    INSET_LAMP = 12,
    OUTCROP = 13,
}

fn stock(s: Surface) -> u8 {
    let [red, green, _, tag] = s.paint;
    match s.shape {
        Shape::Imported(model, _) => match usize::from(model) {
            asset::PARASOL_ID if tag == 8. => LINEN,
            asset::PAVILION_ID | asset::HANDEL_ID if tag == 4. => LINEN,
            // The pack shares tag 7 between the light vinyl (78/255)
            // and darker rubber (47/255). Both are distinct from the chassis.
            asset::FORKLIFT_ID if tag == 7. && red > 0.245 => VINYL,
            asset::KOKBOK_ID if tag == 6. => PAPER,
            asset::KOKBOK_ID if tag == 7. => BOOKBINDING,
            asset::CONTAINER_ID => BOX_STEEL,
            asset::BOGIE_ID
            | asset::HOIST_ID
            | asset::WINCH_ID
            | asset::FORKLIFT_ID
            | asset::TRACTOR_ID
            | asset::MACHINERY_ID
            | asset::WELDER_ID
            | asset::CABIN_ID
            | asset::HAYLIFT_ID => MACHINERY,
            asset::HANDDUK_ID | asset::LOPARE_ID | asset::GARDIN_ID => LINEN,
            asset::SKALKOPP_ID
            | asset::BLANDARE_ID
            | asset::BRYGGARE_ID
            | asset::GRYTA_ID
            | asset::VATTENKOKARE_ID
            | asset::UGN_ID
            | asset::DISKMEDEL_ID
            | asset::KVARNAR_ID => HANDLED_METAL,
            asset::KOPP_ID
            | asset::KRUS_ID
            | asset::PENDEL_ID
            | asset::SERVERING_ID
            | asset::BLOMSTERVAS_ID
            | asset::REDSKAP_ID => POTTERY,
            asset::BASILIKA_ID | asset::PELARGON_ID | asset::SYREN_ID => PLANT_POT,
            _ => PLAIN,
        },
        Shape::Stone(_) => OUTCROP,
        // Grass verges and hay both use the same organic finish.
        Shape::Block if tag == 27. && green > red => TURF,
        Shape::Block if tag == 10. && s.size.x.min(s.size.y) > 0.88 => ROOF_SHEET,
        // The four shallow concentric discs in Scene::runway_lights.
        Shape::Cylinder if s.size.z <= 0.004 && (0.137..=0.25).contains(&s.size.x) => INSET_LAMP,
        Shape::Cylinder | Shape::Sphere if tag == 5. && s.size.max_element() < 0.088 => {
            HANDLED_METAL
        }
        Shape::Block if tag == 7. && s.size.max_element() < 0.32 => {
            if red < 0.88 {
                BOOKBINDING
            } else {
                PAPER
            }
        }
        Shape::Block
        | Shape::Cylinder
        | Shape::Sphere
        | Shape::Hex
        | Shape::Gable
        | Shape::Crown
        | Shape::Bough
        | Shape::Tuft
        | Shape::Reed { .. }
        | Shape::Leaves(_)
        | Shape::Needles => PLAIN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Quat, vec3};

    #[test]
    fn treatments_follow_the_stock_across_all_five_sites() {
        use crate::world::blueprint::Scene;
        let mut seen = [false; OUTCROP as usize + 1];
        for place in Place::ALL {
            let scene = Scene::at(place);
            let roofs = Roofs::over(&scene.batch, Some(place));
            for s in scene.batch.surfaces() {
                let info = roofs.finish(s, Some(place));
                if s.shape == Shape::Bough {
                    let foot = s.lower_end();
                    assert_eq!(f32::from_bits(info), place.footing(foot.x, foot.y));
                    continue;
                }
                let [_, _, age, treatment] = info.to_le_bytes();
                assert!((81..=253).contains(&age));
                assert_eq!(treatment == OUTCROP, matches!(s.shape, Shape::Stone(_)));
                if let Some(slot) = seen.get_mut(usize::from(treatment)) {
                    *slot = true;
                }
            }
        }
        assert!(seen.into_iter().all(|s| s), "{seen:?}");
    }

    #[test]
    fn counter_shades_the_foot_of_the_cup_but_not_its_rim() -> Result<(), &'static str> {
        use crate::world::blueprint::Scene;
        let scene = Scene::at(Place::Koket);
        let roofs = Roofs::over(&scene.batch, Some(Place::Koket));
        let cup = scene
            .batch
            .surfaces()
            .find(|s| matches!(s.shape, Shape::Imported(n, 0) if usize::from(n) == asset::KOPP_ID))
            .ok_or("missing cup")?;
        let foot = |lift: f32| {
            let part = Surface {
                center: cup.center + Vec3::Z * lift,
                ..cup
            };
            roofs.finish(part, Some(Place::Koket)).to_le_bytes()[1]
        };
        assert!(foot(0.) > 250);
        assert!((124..131).contains(&foot(0.012)));
        assert_eq!(foot(0.03), 0);
        Ok(())
    }

    #[test]
    fn sloping_roofs_shelter_the_floor_and_leave_the_ridge_exposed() {
        let mut batch = Batch::default();
        batch.oriented(
            vec3(0., 0., 4.),
            vec3(12., 6., 0.17),
            Quat::from_rotation_x(0.35),
            [0.5; 4],
        );
        let cover = Roofs::over(&batch, Some(Place::Varvet));
        assert!(cover.rain(Vec3::ZERO) < 0.01);
        assert!(cover.rain(vec3(0., 0., 4.7)) > 0.99);
        assert!(cover.rain(vec3(0., 5., 1.)) > 0.99);
        assert!(cover.rain(vec3(-305., 1., 0.)) > 0.99);
    }
}
