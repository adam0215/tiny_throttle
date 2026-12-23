//! Folded metal and painted joinery follow the actual roof planes. Local
//! X runs along the ridge, the weather face looks down the negative X axis.
use super::*;

const ALLOY: Paint = [0.478, 0.519, 0.541, 9.];
const WEATHER: Paint = [0.232, 0.317, 0.34, 19.];
const COPPER: Paint = [0.407, 0.299, 0.186, 9.];

pub(super) fn roof(s: &mut Scene, top: Site, size: Vec3, standing: bool) {
    let [length, width, rise] = size.to_array();
    let pitch = rise.atan2(width * 0.5);
    let half = width * 0.5 + 0.29;
    let extent = length * 0.5 + 0.32;
    let span = half / pitch.cos();
    for sign in [-1., 1.] {
        let q = top.yaw * Quat::from_rotation_x(-sign * pitch);
        let anchor = top.at(vec3(0., sign * half * 0.5, rise - half * 0.5 * pitch.tan()));
        for side in [-1., 1.] {
            let at = vec3(side * (extent + 0.008), 0., 0.102);
            s.batch
                .oriented(anchor + q * at, vec3(0.129, span + 0.171, 0.041), q, ALLOY);
            s.batch.oriented(
                anchor + q * (at + vec3(side * 0.056, 0., -0.027)),
                vec3(0.018, span + 0.181, 0.061),
                q,
                WEATHER,
            );
        }
        let edge = vec3(0., sign * half, -0.29 * pitch.tan() - 0.075);
        for f in [-0.765, 0., 0.765] {
            let p = edge + Vec3::X * extent * f;
            top.rod(s, p - Vec3::X * 0.045, p + Vec3::X * 0.045, 0.146, WEATHER);
        }
        if standing {
            for i in -8i16..=8 {
                let x = f32::from(i) * (length + 0.441) / 17.;
                s.batch.oriented(
                    anchor + q * vec3(x, 0., 0.104),
                    vec3(0.035, span + 0.041, 0.047),
                    q,
                    WEATHER,
                );
            }
        }
    }
}

// Vapour vents on the fish stores have low hipped caps and slatted
// openings. The smaller smoke pipes belong to the heated workshops.
pub(super) fn vent(s: &mut Scene, crest: Site, serial: u16) {
    let knee = crest.shifted(vec3(0., 0., -0.31), 0.);
    if matches!(serial, 1 | 6 | 8 | 12) {
        knee.box_at(s, Vec3::Z * 0.471, vec3(1.13, 0.922, 0.968), TAR);
        for x in [-0.526, 0.526] {
            for y in [-0.437, 0.437] {
                knee.trim(s, vec3(x, y, 0.471), vec3(0.134, 0.119, 0.968), SNOW);
            }
        }
        for i in 0..4u16 {
            knee.trim(
                s,
                vec3(0., 0., 0.479 + 0.118 * f32::from(i)),
                vec3(1.172, 0.989, 0.068),
                LIME,
            );
        }
        for side in [-1., 1.] {
            s.obb(
                knee.at(vec3(0., side * 0.334, 1.067)),
                vec3(1.546, 0.749, 0.076),
                knee.yaw * Quat::from_rotation_x(-side * 0.342),
                WEATHER,
            );
        }
        knee.rod(
            s,
            vec3(-0.818, 0., 1.183),
            vec3(0.818, 0., 1.183),
            0.099,
            ALLOY,
        );
    } else if matches!(serial, 0 | 3 | 5 | 11 | 13) {
        knee.pile(s, Vec3::ZERO, Vec3::Z * 1.387, 0.227, SLATE);
        for (z, w, h) in [
            (0.442, 0.339, 0.269),
            (0.589, 0.283, 0.054),
            (1.344, 0.276, 0.092),
        ] {
            knee.rod(
                s,
                Vec3::Z * (z - h * 0.5),
                Vec3::Z * (z + h * 0.5),
                w,
                ALLOY,
            );
        }
        for x in [-0.094, 0.094] {
            knee.rod(s, vec3(x, 0., 1.371), vec3(x, 0., 1.536), 0.021, ZINC);
        }
        knee.rod(s, Vec3::Z * 1.532, Vec3::Z * 1.581, 0.442, WEATHER);
        knee.rod(s, Vec3::Z * 1.574, Vec3::Z * 1.62, 0.294, WEATHER);
    }
}

pub(super) fn loft(s: &mut Scene, front: Site, h: f32, serial: u16, accent: Paint) {
    if !matches!(serial, 1 | 4 | 7 | 9 | 12) {
        return;
    }
    let porch = front.shifted(vec3(0., if serial == 4 { 0.28 } else { 0. }, h - 0.342), 0.);
    let w = if serial == 4 { 1.047 } else { 1.193 };
    let d = if serial == 9 { 0.837 } else { 1.196 };
    porch.box_at(s, vec3(-d * 0.5, 0., -0.048), vec3(d, w * 2., 0.106), DECK);
    for side in [-1., 1.] {
        let y = side * (w - 0.086);
        porch.trim(
            s,
            vec3(-d * 0.5, y, -0.132),
            vec3(d + 0.049, 0.108, 0.139),
            TAR,
        );
        porch.pile(
            s,
            vec3(-0.042, y, -1.018),
            vec3(-d * 0.901, y, -0.148),
            0.101,
            WOOD,
        );
        for x in [-0.101, -d + 0.047] {
            porch.box_at(s, vec3(x, y, 0.468), vec3(0.093, 0.093, 1.08), accent);
            porch.trim(s, vec3(x, y, 1.017), vec3(0.117, 0.117, 0.049), ZINC);
        }
        porch.box_at(s, vec3(-d * 0.5, y, 0.937), vec3(d, 0.131, 0.082), accent);
        for z in [0.135, 0.471, 0.721] {
            porch.rod(s, vec3(-d, y, z), vec3(0., y, z), 0.028, IRON);
        }
    }
    let lip = -d + 0.044;
    porch.box_at(s, vec3(lip, 0., 0.937), vec3(0.115, 2. * w, 0.089), accent);
    porch.trim(s, vec3(lip, 0., 0.134), vec3(0.067, 2. * w, 0.079), accent);
    for i in -5i16..=5 {
        porch.trim(
            s,
            vec3(lip, f32::from(i) * (w - 0.089) / 6., 0.539),
            vec3(0.052, 0.068, 0.827),
            accent,
        );
    }
}

pub(super) fn hood(s: &mut Scene, frame: Site, width: f32, cloth: Option<Paint>) {
    let depth = if cloth.is_some() { 0.854 } else { 0.628 };
    let pitch = 0.342_f32;
    let q = frame.yaw * Quat::from_rotation_y(-pitch);
    let mid = frame.at(vec3(-depth * 0.5, 0., 0.));
    s.obb(
        mid,
        vec3(depth / pitch.cos() + 0.091, width, 0.068),
        q,
        cloth.unwrap_or(WEATHER),
    );
    let end = vec3(-depth - 0.024, 0., -depth * 0.5 * pitch.tan());
    if let Some(colour) = cloth {
        for j in -5i16..=5 {
            let stripe = if j % 2 == 0 { colour } else { SNOW };
            let y = Vec3::Y * (f32::from(j) * width / 11.);
            s.batch.oriented(
                mid + q * (y + Vec3::Z * 0.038),
                vec3(depth / pitch.cos() + 0.076, width / 11., 0.021),
                q,
                stripe,
            );
            frame.trim(
                s,
                end + y - Vec3::Z * 0.083,
                vec3(0.039, width / 11. - 0.003, 0.202),
                stripe,
            );
            frame.rod(
                s,
                end + y + vec3(-0.019, 0., -0.172),
                end + y + vec3(0.019, 0., -0.172),
                width / 11. - 0.004,
                stripe,
            );
        }
    } else {
        frame.trim(s, end, vec3(0.06, width + 0.038, 0.108), ALLOY);
        for i in -2i16..=2 {
            s.batch.oriented(
                mid + q * vec3(0., f32::from(i) * width / 5., 0.046),
                vec3(depth / pitch.cos() + 0.076, 0.027, 0.037),
                q,
                ZINC,
            );
        }
    }
    for sign in [-1., 1.] {
        let y = sign * (width * 0.5 - 0.124);
        frame.rod(s, vec3(-0.056, y, -0.731), end.with_y(y), 0.046, IRON);
        frame.rod(s, vec3(-0.056, y, 0.102), end.with_y(y), 0.047, COPPER);
    }
}
