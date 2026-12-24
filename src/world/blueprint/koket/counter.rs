//! Countertop still lifes. All appliance plugs share the actual wall plane.
//! Each item and its contacts use the same local datum in art/kitchenware.py.
use super::*;
use crate::world::mesh::asset::{self, *};
use frottle_flight::ContactMaterial;

const TOP: f32 = 0.925;

pub(super) fn build(s: &mut Scene) {
    // The full-size stockpot sits on the left front ring. Leave the right
    // pair clear so a low pass can continue under the extractor.
    for (model, x, y, z, angle) in [
        (BRADOR_ID, 1.187, 3.135, TOP, 0.),
        (REDSKAP_ID, 1.549, 2.992, TOP, -0.24),
        (KVARNAR_ID, 1.672, 2.801, TOP, -0.23),
        (GRYTA_ID, 1.966, 2.764, 0.941, 0.18),
        (DRESSING_ID, 2.849, 3.093, TOP, -0.23),
        (BRYGGARE_ID, 3.555, 3.0475, TOP, 0.),
        (KOPP_ID, 3.364, 2.765, TOP, -0.37),
        (VATTENKOKARE_ID, 4.630, -1.931, TOP, -FRAC_PI_2),
        (BASILIKA_ID, 4.579, -1.237, TOP, 1.48),
        (DISKMEDEL_ID, 4.534, -0.558, TOP, -1.02),
        // Two plants share the left sill. Turn the third towards the sink.
        (PELARGON_ID, 4.712, 0.843, 1.071, 1.25),
        (PELARGON_ID, 4.708, 0.484, 1.071, -0.65),
        (PELARGON_ID, 4.726, -0.729, 1.071, 2.95),
        (APPLEN_ID, -3.118, -0.17, 0.753, 0.63),
        (SYREN_ID, 1.304, 0.150, TOP, 0.),
        (LJUSSTAKAR_ID, 1.089, 0.28, TOP, -0.28),
        (CITRONER_ID, 2.164, 0.403, TOP, 0.27),
        // The folded hem falls 178 mm below the nose of the stone.
        (HANDDUK_ID, 2.511, -0.347, TOP - 0.178, 0.),
    ] {
        let start = s.fixtures.len();
        asset::on_base(
            s,
            model,
            vec3(x, y, z),
            Vec3::ONE,
            Quat::from_rotation_z(angle),
        );
        if model == PELARGON_ID {
            shade_feet(s, start, z, LINEN);
        }
        let finish = match model {
            GRYTA_ID | VATTENKOKARE_ID => ContactMaterial::Metal,
            BRADOR_ID | KVARNAR_ID => ContactMaterial::Wood,
            HANDDUK_ID => ContactMaterial::Soft,
            DRESSING_ID | SYREN_ID | DISKMEDEL_ID => ContactMaterial::Glass,
            _ => continue,
        };
        for part in s.fixtures.iter_mut().skip(start) {
            *part = part.with_material(finish);
        }
    }

    // One bay of oak each side of the window. Location is the rear edge
    // of the board. The daylight gap through each bracket remains open.
    for side in [-1., 1.] {
        let p = vec3(4.799, 1.89 * side, 0.);
        s.group(Vec3::ZERO, p, -FRAC_PI_2, |s| {
            shelf(s, 1.492);
            shelf(s, 1.951);
            let mut place = |model, x, z, scale, angle| {
                let start = s.fixtures.len();
                asset::on_base(
                    s,
                    model,
                    vec3(x, -0.124, z),
                    Vec3::splat(scale),
                    Quat::from_rotation_z(angle),
                );
                shade_feet(s, start, z, OAK);
            };
            if side < 0. {
                place(FIKA_ID, 0., 1.492, 1., 0.);
                place(SERVERING_ID, -0.035, 1.951, 1., 0.);
            } else {
                place(SERVERING_ID, 0.014, 1.492, 0.899, 0.);
                place(BASILIKA_ID, -0.367, 1.951, 0.81, -0.35);
                place(DRESSING_ID, 0.278, 1.951, 1.11, 0.34);
            }
        });
    }
}

// Shelves and window sills sit above the room's baked contact planes.
// Feather a short occlusion ring around each actual foot, beneath the
// flaring sides of the crockery. Omit cup handles and raised parts.
fn shade_feet(s: &mut Scene, start: usize, z: f32, surface: Paint) {
    for fixture in s.fixtures.iter().skip(start) {
        let ([x, y, h], [d, _, height], _, round) = fixture.pose();
        if !round || (h - height * 0.5 - z).abs() > 0.002 {
            continue;
        }
        for (extent, shade, lift) in [
            (1.15, 0.944, 0.0002),
            (0.96, 0.865, 0.0004),
            (0.77, 0.755, 0.0006),
        ] {
            s.batch.cylinder(
                vec3(x, y, z),
                vec3(d * extent, d * extent, lift * 2.),
                Quat::IDENTITY,
                tint(surface, shade),
            );
        }
    }
}

fn shelf(s: &mut Scene, z: f32) {
    s.solid([0., -0.124, z - 0.017], [1.12, 0.248, 0.034], OAK);
    s.trim(
        [0., -0.247, z - 0.026],
        [1.12, 0.006, 0.009],
        tint(OAK, 0.83),
    );
    for x in [-0.484, 0.484] {
        let foot = vec3(x, -0.007, z - 0.14);
        s.solid(foot.into(), [0.033, 0.014, 0.212], BRASS);
        s.solid([x, -0.114, z - 0.04], [0.024, 0.222, 0.012], BRASS);
        for h in [-0.085, 0.084] {
            let at = foot + vec3(0., -0.008, h);
            rod(s, at, at - Vec3::Y * 0.004, 0.011, tint(BRASS, 0.72));
        }
        let bracket = |i: i16| {
            let angle = FRAC_PI_2 * f32::from(i) / 8.;
            vec3(
                x,
                -0.185 + 0.174 * angle.cos(),
                z - 0.209 + 0.166 * angle.sin(),
            )
        };
        for i in 0..8 {
            bar(s, bracket(i), bracket(i + 1), 0.012, BRASS);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::world::{Place, TestSite};

    #[test]
    fn coffee_pot_and_hob_are_solid_and_the_island_stays_open() {
        let site = TestSite::for_place(Place::Koket);
        let course = site.course();
        for (x, z) in [(1.966, 1.00), (3.606, 1.03)] {
            let lane = |y| [x, y, z];
            assert!(course.clearance(lane(2.42), lane(3.1), 0.016) < 0.8);
        }
        for y in [-0.18, 0., 0.18] {
            assert_eq!(course.clearance([1.77, y, 1.], [2.86, y, 1.], 0.05), 1.);
        }
    }
}
