//! A cross passage and the open hay hatch join the low and high lines.
//! The roof trusses carry the hay track above the flyable upper doorway.
use super::*;
use crate::world::mesh::asset;

const FLOOR: f32 = 4.65;
const EAVES: f32 = 7.;
const RISE: f32 = 4.6;
const EDGE: f32 = 8.;
const PEAK: f32 = EAVES + RISE;
const IRON: Paint = [0.27, 0.255, 0.23, 19.];

pub(super) fn build(s: &mut Scene) {
    let z = YARD;
    let angle = (RISE / EDGE).atan();
    let sheet = EDGE.hypot(RISE) + 0.78;
    s.solid([12., 0., z - 0.085], [24.3, 16., 0.22], SHALE);

    for side in [-1., 1.] {
        facade(s, side);
        flank(s, side);
        let roof = vec3(12., side * 4.3, z + PEAK - 4.3 * angle.tan());
        let turn = Quat::from_rotation_x(-side * angle);
        s.obb(roof, vec3(25.25, sheet, 0.16), turn, IRON);
        for i in -28_i16..=28 {
            s.batch.oriented(
                roof + turn * vec3(f32::from(i) * 0.44, 0., 0.091),
                vec3(0.026, sheet, 0.041),
                turn,
                tint(IRON, 0.72),
            );
        }
        let edge = roof + turn * vec3(0., side * sheet * 0.5, -0.035);
        s.batch.block(edge, vec3(25.29, 0.115, 0.23), LINSEED);
        s.batch.cylinder(
            edge + vec3(0., side * 0.086, 0.044),
            vec3(0.146, 0.146, 25.31),
            Quat::from_rotation_y(FRAC_PI_2),
            ZINC,
        );
        for end in [-1., 1.] {
            s.batch.oriented(
                roof + vec3(end * 12.63, 0., -0.04),
                vec3(0.11, sheet, 0.33),
                turn,
                LINSEED,
            );
            let throat = edge + vec3(end * 11.6, side * 0.09, 0.);
            let pipe = vec3(throat.x, side * 8.19, z + 6.);
            beam(s, throat, pipe, 0.103, ZINC);
            s.batch.cylinder(
                pipe - Vec3::Z * 2.92,
                vec3(0.107, 0.107, 5.86),
                Quat::IDENTITY,
                ZINC,
            );
        }
    }
    s.batch
        .block(vec3(12., 0., z + PEAK + 0.08), vec3(25.3, 0.32, 0.15), ZINC);
    // A real drop through the loft. Boards, joists and wall openings all
    // stop at the edge of the six by five metre hatch.
    for side in [-1., 1.] {
        let x = 12. + side * 7.5;
        s.solid([x, 0., z + FLOOR - 0.095], [9., 15.94, 0.19], TIMBER);
        s.solid(
            [12., side * 5.25, z + FLOOR - 0.095],
            [6., 5.5, 0.19],
            TIMBER,
        );
        for joist in 0_i16..=6 {
            let at = 12. + side * (3.15 + f32::from(joist) * 1.4);
            s.solid([at, 0., z + FLOOR - 0.305], [0.16, 15.94, 0.24], BARK);
        }
        for y in [-2.64, 2.64] {
            s.batch.block(
                vec3(x, y, z + FLOOR - 0.38),
                vec3(8.97, 0.255, 0.31),
                TIMBER,
            );
            for offset in [3.19, 7.65, 11.78] {
                let px = 12. + side * offset;
                s.solid([px, y, z + 2.1], [0.24, 0.24, 4.2], TIMBER);
                for sign in [-1., 1.] {
                    beam(
                        s,
                        vec3(px, y, z + 3.19),
                        vec3(px + sign * 0.78, y, z + 4.2),
                        0.133,
                        TIMBER,
                    );
                }
            }
        }
        for i in 0_i16..=4 {
            let y = side * 7.18;
            let x = 3.5 + f32::from(i) * 3.9;
            beam(
                s,
                vec3(x, y, z + 7.17),
                vec3(x, 0., z + PEAK - 0.12),
                0.18,
                TIMBER,
            );
            beam(
                s,
                vec3(x, y, z + 7.17),
                vec3(x, side * 3., z + FLOOR),
                0.145,
                TIMBER,
            );
            if i != 2 {
                s.solid([x, side * 3.2, z + 6.9], [0.18, 0.18, 4.5], TIMBER);
            }
        }
    }
    s.solid([12., 0., z + 9.89], [24., 0.22, 0.25], TIMBER);
    s.batch
        .block(vec3(12., 0., z + 9.69), vec3(26., 0.13, 0.15), TAR);
    for x in [3.5, 7.4, 11.3, 15.2, 19.1] {
        s.batch
            .block(vec3(x, 0., z + 10.1), vec3(0.185, 5., 0.22), BARK);
        s.batch
            .block(vec3(x, 0., z + 10.8), vec3(0.17, 0.15, 1.53), BARK);
    }
    for (x, scale, angle) in [(3.1, 1.08, 1.788), (21., 0.876, 1.789)] {
        let base = vec3(x, 0., z + PEAK - 0.47 * scale);
        asset::on_base(
            s,
            asset::CUPOLA_ID,
            base,
            Vec3::splat(scale),
            Quat::from_rotation_z(angle),
        );
    }
    stores(s);
}

fn facade(s: &mut Scene, sign: f32) {
    let x = 12. + sign * 12.;
    let outside = x + sign * 0.17;
    let bottom = YARD;
    // The upper hatch remains open between two sliding shutters.
    for side in [-1., 1.] {
        boarded_wall(
            s,
            vec3(x, side * 5.35, bottom),
            Vec3::X * sign,
            vec2(5.3, 7.),
            &[side * 1.29],
            1.12,
            &[[2.28, 1.5], [5.96, 1.07]],
        );
        lantern(
            s,
            vec3(outside, side * 6.638, bottom + 4.108),
            Vec3::X * sign,
        );
        s.solid([x, side * 2.275, bottom + 5.715], [0.25, 0.85, 2.57], FALU);
        s.batch.block(
            vec3(x, side * 5.35, bottom + 0.185),
            vec3(0.33, 5.3, 0.37),
            SHALE,
        );
        s.batch.block(
            vec3(outside, side * 7.92, bottom + 3.5),
            vec3(0.14, 0.22, 7.06),
            LINSEED,
        );
        for (start, width, foot, height) in [(2.7, 2.9, 0.13, 4.11), (1.85, 1.98, 4.69, 3.68)] {
            let center = vec3(
                outside,
                side * (start + width * 0.51),
                bottom + foot + height * 0.5,
            );
            let face = center + Vec3::X * sign * 0.079;
            let dy = side * (width * 0.5 - 0.09) * Vec3::Y;
            let dz = (height * 0.5 - 0.115) * Vec3::Z;
            s.obb(center, vec3(0.14, width, height), Quat::IDENTITY, OXBLOOD);
            latch(s, face, side, sign, width, height);
            for dir in [-1., 1.] {
                s.batch
                    .block(face + dz * dir, vec3(0.089, width, 0.134), FALU);
                s.batch
                    .block(face + dy * dir, vec3(0.091, 0.14, height), FALU);
                beam(s, face - dy + dz * dir, face + dy - dz * dir, 0.122, FALU);
                let wheel = face + dir * 0.79 * dy + dz + Vec3::Z * 0.247;
                s.batch
                    .block(wheel - Vec3::Z * 0.17, vec3(0.113, 0.1, 0.33), TAR);
                s.batch.cylinder(
                    wheel,
                    vec3(0.147, 0.147, 0.14),
                    Quat::from_rotation_y(FRAC_PI_2),
                    TAR,
                );
            }
            s.batch.block(
                face + Vec3::Y * (-side * width * 0.48),
                vec3(0.21, 0.154, height + 0.09),
                LINSEED,
            );
        }
        // Split the gable at the upper opening. A rectangle with a triangular
        // cap has its high end at the hatch, leaving no horizontal ledges.
        let high = 8.5;
        let outer = (PEAK - high) * EDGE / RISE;
        let mid = side * (1.85 + outer) * 0.5;
        s.solid([x, mid, bottom + 7.75], [0.25, outer - 1.85, 1.5], FALU);
        for j in 0_i16..12 {
            let w = (EDGE - outer) / 12.;
            let y = outer + w * (f32::from(j) + 0.5);
            let h = RISE * (1. - y / EDGE);
            s.solid(
                [x, side * y, bottom + EAVES + h * 0.5],
                [0.249, w + 0.002, h],
                FALU,
            );
        }
        for i in 0_i16..=23 {
            let y = 2.78 + f32::from(i) * 0.22;
            if (y - 6.64).abs() < 0.592 {
                continue;
            }
            let h = PEAK - y * RISE / EDGE;
            s.batch.block(
                vec3(x + sign * 0.133, side * y, bottom + h * 0.5),
                vec3(0.037, 0.047, h),
                tint(FALU, 0.94),
            );
        }
    }
    s.batch.gable(
        vec3(x, 0., bottom + (8.5 + PEAK) * 0.5),
        vec3(0.25, 2. * EDGE * (PEAK - 8.5) / RISE, PEAK - 8.5),
        Quat::IDENTITY,
        FALU,
    );
    for tier in 0..16_i16 {
        let h = (PEAK - 8.5) / 16.;
        let dz = h * (f32::from(tier) + 0.5);
        let width = 2. * EDGE * (PEAK - 8.5 - dz) / RISE;
        s.collider(vec3(x, 0., bottom + 8.5 + dz), vec3(0.25, width, h));
    }
    for (z, length) in [(4.36, 11.96), (8.5, 8.34)] {
        s.batch
            .block(vec3(outside, 0., bottom + z), vec3(0.16, length, 0.13), TAR);
        s.batch.block(
            vec3(outside + sign * 0.05, 0., bottom + z + 0.115),
            vec3(0.38, length + 0.04, 0.11),
            LINSEED,
        );
    }
    // The hoist canopy is centred on the door and seated into the facade.
    // The hook clears the lintel even at the bottom of its travel.
    let anchor = vec3(outside, 0., bottom + 9.49);
    let q = Quat::from_rotation_z(-sign * FRAC_PI_2);
    let center = anchor + q * vec3(0., 0.66425, 0.235628);
    let size = Vec3::from_array(asset::HAYLIFT.pack.size);
    asset::place(s, asset::HAYLIFT_ID, center, size, q);
}

fn flank(s: &mut Scene, side: f32) {
    let y = side * 8.;
    let z = YARD;
    for end in [-1., 1.] {
        let x = 12. + 7.5 * end;
        boarded_wall(
            s,
            vec3(x, y, z),
            Vec3::Y * side,
            vec2(9., 7.),
            &[-2.8, 0., 2.8],
            1.31,
            &[[2.47, 1.74]],
        );
        s.batch
            .block(vec3(x, y, z + 0.3), vec3(9., 0.38, 0.6), SHALE);
        s.batch.block(
            vec3(x, y + side * 0.16, z + 4.49),
            vec3(9.03, 0.18, 0.22),
            LINSEED,
        );
        for i in -18_i16..=18 {
            let dx = f32::from(i) * 0.24;
            if dx.abs() < 0.705 || (dx.abs() - 2.8).abs() < 0.704 {
                continue;
            }
            s.batch.block(
                vec3(x + f32::from(i) * 0.24, y + side * 0.124, z + 3.78),
                vec3(0.043, 0.035, 6.44),
                tint(FALU, 0.93),
            );
        }
        for dx in [-2.8, 0., 2.8] {
            for dy in [-0.5, -0.3, -0.1, 0.1, 0.3, 0.5] {
                s.batch.block(
                    vec3(x + dx + dy, y + side * 0.145, z + 5.87),
                    vec3(0.085, 0.033, 0.94),
                    OXBLOOD,
                );
            }
        }
        s.batch.block(
            vec3(x - end * 4.48, y + side * 0.076, z + 3.5),
            vec3(0.19, 0.27, 7.),
            LINSEED,
        );
    }
    boarded_wall(
        s,
        vec3(12., y, z + 4.46),
        Vec3::Y * side,
        vec2(6., 2.54),
        &[-1.4, 1.4],
        1.81,
        &[[1.34, 1.23]],
    );
    s.batch
        .block(vec3(12., y, z + 4.47), vec3(6.32, 0.42, 0.24), LINSEED);
}

/// Rows of windows in 250 mm deep stud walls. Build the reveals from the
/// same spans as the contact shapes, so a skim reaches the actual glass.
pub(super) fn boarded_wall(
    s: &mut Scene,
    base: Vec3,
    outward: Vec3,
    size: Vec2,
    columns: &[f32],
    width: f32,
    rows: &[[f32; 2]],
) {
    let cross = outward.cross(Vec3::Z).abs();
    let timber = |s: &mut Scene, left: f32, right: f32, lower: f32, upper: f32| {
        let p = base + cross * ((left + right) * 0.5) + Vec3::Z * ((lower + upper) * 0.5);
        let d = cross * (right - left) + Vec3::Z * (upper - lower) + outward.abs() * 0.25;
        s.solid(p.into(), d.into(), FALU);
    };
    let mut x = -size.x * 0.5;
    for &offset in columns {
        let left = offset - width * 0.5;
        let right = offset + width * 0.5;
        timber(s, x, left, 0., size.y);
        let mut bottom = 0.;
        for &[height, h] in rows {
            timber(s, left, right, bottom, height - h * 0.5);
            let sill = base + cross * offset + Vec3::Z * height + outward * 0.125;
            asset::sash(s, sill, outward, width, h);
            bottom = height + h * 0.5;
        }
        timber(s, left, right, bottom, size.y);
        x = right;
    }
    timber(s, x, size.x * 0.5, 0., size.y);
}

fn latch(s: &mut Scene, face: Vec3, side: f32, outward: f32, span: f32, height: f32) {
    let out = Vec3::X * outward;
    let along = Vec3::Y * side;
    let anchor = face + out * 0.103 - along * (span * 0.5 - 0.234) - Vec3::Z * (height * 0.24);
    s.batch.block(anchor, vec3(0.027, 0.101, 0.391), TAR);
    let loop_end = anchor + out * 0.089;
    for z in [0.131, -0.131] {
        let shift = Vec3::Z * z;
        rod(s, anchor + shift, loop_end + shift, 0.035, IRON);
    }
    rod(
        s,
        loop_end - Vec3::Z * 0.129,
        loop_end + Vec3::Z * 0.129,
        0.039,
        IRON,
    );
    let hinge = face + out * 0.079 + along * (span * 0.5 - 0.452);
    for f in [-0.38, 0.38] {
        let at = hinge + Vec3::Z * (height * f);
        s.batch.block(at, vec3(0.034, 0.872, 0.082), TAR);
        for offset in [-0.368, -0.048, 0.269] {
            let screw = at + along * offset;
            rod(s, screw, screw + out * 0.043, 0.034, ZINC);
        }
    }
}

fn lantern(s: &mut Scene, mount: Vec3, normal: Vec3) {
    let end = mount + normal * 0.512;
    let bulb = end - Vec3::Z * 0.283;
    rod(s, mount - normal * 0.034, end, 0.049, IRON);
    rod(
        s,
        mount - Vec3::Z * 0.234,
        end - normal * 0.103,
        0.026,
        IRON,
    );
    rod(s, end, bulb, 0.058, TAR);
    for (z, r) in [
        (0.136, 0.154),
        (0.115, 0.234),
        (0.094, 0.294),
        (0.081, 0.339),
    ] {
        s.batch
            .cylinder(bulb + Vec3::Z * z, vec3(r, r, 0.024), Quat::IDENTITY, TAR);
    }
    s.batch
        .sphere(bulb, vec3(0.167, 0.167, 0.207), [1., 0.756, 0.413, 2.]);
}

fn stores(s: &mut Scene) {
    for (x, y, h, layers) in [
        (4., -6.3, FLOOR, 2),
        (20., 6.4, FLOOR, 2),
        (5., 6.4, 0.04, 4),
        (19., -6., 0.04, 3),
    ] {
        for layer in 0_i16..layers {
            let z = YARD + h + 0.32 + f32::from(layer) * 0.64;
            for k in (layer - 3)..=(3 - layer) {
                let bale = vec3(x + f32::from(k) * 0.99, y, z);
                s.solid(
                    bale.into(),
                    [0.985, 1.41, 0.638],
                    tint(STRAW, 0.85 + 0.05 * f32::from(k)),
                );
                for offset in [-0.27, 0.27] {
                    s.batch
                        .block(bale + Vec3::X * offset, vec3(0.027, 1.42, 0.652), SILVER);
                }
            }
        }
    }
    // A ladder leans against the loft, clear of the vertical line through it.
    for x in [15.3, 15.84] {
        beam(
            s,
            vec3(x, 3.96, YARD),
            vec3(x, 2.53, YARD + 4.89),
            0.076,
            TIMBER,
        );
    }
    for i in 0_i16..14 {
        let z = f32::from(i) * 0.326 + 0.23;
        s.batch.block(
            vec3(15.57, 3.96 - z * 1.43 / 4.89, YARD + z),
            vec3(0.55, 0.05, 0.06),
            SILVER,
        );
    }
}
