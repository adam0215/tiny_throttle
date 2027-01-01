//! Glacial ridges close off the works to the north. The exposed southern
//! reefs part in two just west of the fairway mark, leaving a run to the quay.
use super::{CREAM, OAK, OXIDE, Quat, Scene, Vec3, ZINC, pipe, vec3};
use crate::world::blueprint::{
    Place,
    geology::{Joints, Slab},
};
use glam::{Vec2, vec2};

const BED: f32 = -5.;
const STRIKE: Vec2 = vec2(0.96, -0.28);
const DIP: Vec2 = vec2(0.8, -0.6);
const CROSS: Vec2 = vec2(0.28, 0.96);

const NORTH: &[Slab] = &[
    Slab::new(-203., 187., 38., 21., 6., DIP),
    Slab::new(-167., 208., 59., 26., 11., STRIKE),
    Slab::new(-123., 180., 45., 14., 9., STRIKE),
    Slab::new(-117., 198., 24., 26., 14., DIP),
    Slab::new(-58., 211., 49., 19., 12., STRIKE),
    Slab::new(-17., 195., 47., 26., 24., STRIKE),
    Slab::new(-5., 174., 32., 12., 10., STRIKE),
    Slab::new(21., 205., 19., 14., 16., DIP),
    Slab::new(63., 193., 47., 26., 10., STRIKE),
    Slab::new(91., 176., 23., 10., 4., STRIKE),
    Slab::new(164., 199., 43., 27., 15., DIP),
    Slab::new(191., 174., 37., 11., 6., STRIKE),
    Slab::new(221., 221., 47., 22., 9., DIP),
];

const SOUTH: &[Slab] = &[
    Slab::new(-202., -242., 48., 23., 8., STRIKE),
    Slab::new(-179., -251., 29., 25., 14., DIP),
    Slab::new(-158., -230., 39., 12., 6., STRIKE),
    Slab::new(-103., -252., 26., 14., 8., DIP),
    Slab::new(-75., -188., 36., 10., 3., STRIKE),
    Slab::new(-63., -201., 21., 13.4, 9.52, DIP),
    Slab::new(-18., -211., 25., 11., 5., CROSS),
    Slab::new(-5., -195., 19., 8., 2., STRIKE),
    Slab::new(-18., -302., 56., 29., 11., DIP),
    Slab::new(14., -316., 41., 14., 5., STRIKE),
    Slab::new(107., -237., 32., 14., 4., STRIKE),
    Slab::new(144., -253., 38., 16., 13., STRIKE),
    Slab::new(167., -277., 21., 12., 6., DIP),
];

const WEST: &[Slab] = &[
    Slab::new(-239., -136., 32., 15., 6., STRIKE),
    Slab::new(-227., -127., 20., 11., 4., DIP),
    Slab::new(-249., -103., 18., 9., 2., STRIKE),
];

const EAST: &[Slab] = &[
    Slab::new(241., -98., 41., 14., 7., STRIKE),
    Slab::new(268., -117., 26., 13., 10., DIP),
    Slab::new(236., -81., 18., 7., 3., STRIKE),
    Slab::new(270., 23., 27., 14., 6., STRIKE),
    Slab::new(261., 42., 15., 8., 3., DIP),
];

fn granite(x: f32, y: f32) -> Option<(f32, Joints)> {
    // Reject open water before computing the warped bedding planes. The
    // dredged approach between the eastern reefs stays open to the dry dock.
    let slabs = if y > 148. && y < 267. && x.abs() < 282. {
        NORTH
    } else if y < -166. && y > -366. && x.abs() < 261. {
        SOUTH
    } else if x < -196. && x > -283. && (-166. ..-77.).contains(&y) {
        WEST
    } else if x > 188. && x < 309. && (-152. ..69.).contains(&y) {
        EAST
    } else {
        return None;
    };
    let mut joints = Joints::new(x, y, STRIKE);
    let z = joints.raise(BED, BED, slabs);
    if z <= BED {
        return None;
    }
    let relief = (0.193 * (z - BED)).min(1.);
    let height = joints.shore(z, relief * 0.91, 1.31).max(BED);
    Some((height, joints))
}

pub(in crate::world::blueprint) fn ground(x: f32, y: f32) -> f32 {
    granite(x, y).map_or(BED, |(z, _)| z)
}

pub(in crate::world::blueprint) fn biome(x: f32, y: f32) -> [f32; 4] {
    let Some((z, joints)) = granite(x, y) else {
        return [0.19, 0.196, 0.174, 0.];
    };
    let salt = (0.87 * z + 0.075).clamp(0., 1.);
    let iron = 0.44 + 0.26 * (0.138 * x + 0.291 * y).sin() + 0.23 * (0.353 * x - 0.064 * y).cos();
    let mineral = vec3(0.536, 0.552, 0.563).lerp(vec3(0.673, 0.626, 0.568), iron);
    // Fissures retain soil. Above the spray line the same sheltered patches
    // feed the ground colour and the meadow renderer's planting density.
    let heather = super::super::shore::turf(
        Place::Varvet,
        vec3(x, y, z),
        joints.seam,
        0.61 * iron - 0.28,
    );
    let albedo = mineral.lerp(vec3(0.361, 0.392, 0.194), heather)
        * (0.78 + 0.22 * salt)
        * (1. - 0.125 * joints.seam);
    albedo.extend(heather).into()
}

pub(super) fn build(s: &mut Scene) {
    daymark(s);
    for (x, y, span, scale) in [
        (-201., 187., 15., 0.71),
        (-124., 185., 21., 1.),
        (-38., 199., 24., 0.86),
        (-7., 190., 15., 1.22),
        (16., 204., 14., 0.71),
        (65., 194., 25., 0.93),
        (166., 199., 19., 1.09),
        (-177., -243., 21., 0.79),
        (-107., -252., 10., 0.56),
        (145., -253., 15., 0.84),
        (269., -117., 9., 0.72),
    ] {
        for i in 0..10u16 {
            let t = f32::from(i);
            let a = x + 2.4 * t;
            let (c, d) = a.sin_cos();
            let p = vec2(x, y) + (STRIKE * c + DIP.perp() * d * 0.57) * t.sqrt() * span * 0.346;
            let z = Place::Varvet.footing(p.x, p.y);
            if z < 3.1 || (Place::Varvet.footing(p.x + 0.61, p.y - 0.3) - z).abs() > 0.48 {
                continue;
            }
            let root = p.extend(z - 0.21);
            let height = scale * (5.82 + c + (3.4 * a).sin() * 1.15);
            let top = root + vec3(0.109 + d * 0.052, c * 0.043, 0.83) * height;
            s.limb(root, top, height * 0.041, OAK);
            let size = vec3(0.61 + d * 0.081, 0.53, 0.81) * height;
            let needles = [0.189 + c * 0.061, 0.276 + d * 0.036, 0.182 + c * 0.041, 22.];
            s.batch
                .conifer(top - Vec3::Z * height * 0.21, size, needles);
        }
    }
}

// A slatted daymark on the west lip of the cut. Pin each brace to its own
// point on the sloping rock rather than the foot of the central spindle.
fn daymark(s: &mut Scene) {
    let point = |p: Vec2| p.extend(Place::Varvet.footing(p.x, p.y) - 0.09);
    let at = vec2(-56., -201.);
    let root = point(at);
    let top = root + Vec3::Z * 4.65;
    pipe(s, root, top, 0.162, ZINC);
    for angle in [0.17_f32, 2.26, 4.36] {
        let foot = point(at + Vec2::from_angle(angle) * 1.41);
        pipe(s, foot, foot + Vec3::Z * 0.32, 0.184, OXIDE);
        pipe(s, foot + Vec3::Z * 0.19, root + Vec3::Z * 2.45, 0.071, ZINC);
    }
    for angle in [-0.31_f32, 1.26] {
        let rot = Quat::from_rotation_z(angle);
        let post = top - Vec3::Z * 1.15;
        for i in -5i16..=5 {
            let k = f32::from(i);
            let slat = vec3(2.15 - k.abs() * 0.35, 0.063, 0.156);
            let paint = if i.abs() <= 1 { OXIDE } else { CREAM };
            for sign in [-1., 1.] {
                let centre = post + rot * vec3(sign * (slat.x * 0.25 + 0.061), 0., k * 0.197);
                s.obb(centre, slat.with_x(slat.x * 0.5), rot, paint);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::TestSite;

    #[test]
    fn dredged_basins_and_the_open_sea_remain_below_the_deepest_trough() {
        let pitch = Place::Varvet.pitch();
        for row in -256i16..=256 {
            let y = f32::from(row) * pitch;
            for column in -256i16..=256 {
                let x = f32::from(column) * pitch;
                let port = (-192. ..=182.).contains(&x) && (-158. ..=146.).contains(&y);
                let approach = x > 165. && (-61. ..=-7.).contains(&y);
                if port || approach || row.abs().max(column.abs()) >= 251 {
                    assert_eq!(ground(x, y), BED, "shoal at ({x}, {y})");
                }
            }
        }
    }

    #[test]
    fn the_daymark_cut_reaches_the_quay_between_breakers() -> Result<(), &'static str> {
        let site = TestSite::for_place(Place::Varvet);
        let course = site.course();
        let terrain = course.terrain.ok_or("missing submerged bed")?;
        let water = course.water.ok_or("missing waves")?;
        let at = course.at_time(0.271);
        assert_eq!(
            at.clearance([-36., -226., 1.7], [-36., -91., 1.7], 0.62),
            1.
        );
        let y = -201.;
        let offshore = water.sample(-36., y, 0.271);
        let breaker = water.sample(-48., y, 0.271);
        assert!(offshore.depth_m > 4.5 && offshore.shore_m > 9.);
        assert!((0.2..1.1).contains(&breaker.depth_m) && breaker.shore_m < 2.);
        assert!(breaker.amplitude > 0. && breaker.amplitude < offshore.amplitude);
        let (z, normal) = terrain.sample(-52., y);
        assert!(z > 4. && normal[2] < 0.7);
        assert_eq!(z, Place::Varvet.footing(-52., y));
        assert!(water.sample(-52., y, 0.271).depth_m < -3.);
        let hit = at.clearance([-52., y, 9.], [-52., y, -1.], 0.);
        assert!((9. - 10. * hit - z).abs() < 0.001);
        Ok(())
    }
}
