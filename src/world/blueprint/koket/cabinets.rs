//! Built-in L, in 650 mm bays. Model a bank in local X with the worktop
//! just in front of y=0. The return rotates the entire assembly, contacts too.
use super::*;
use crate::world::mesh::asset;

const GROUT: Paint = [0.71, 0.68, 0.62, 6.];
const TILE: Paint = [0.917, 0.894, 0.84, 23.];
const STEEL: Paint = [0.71, 0.73, 0.71, 5.];
const OVEN_GLASS: Paint = [0.16, 0.162, 0.154, 29.];
const BAY: f32 = 0.65;
const RANGE: f32 = 2.22;

pub(super) fn build(s: &mut Scene) {
    s.group(Vec3::ZERO, vec3(0., 2.62, 0.), 0., range_wall);
    s.group(Vec3::ZERO, vec3(4.17, 0., 0.), -FRAC_PI_2, sink_wall);
}

// Inset centre, 19 mm rails and stiles. The inner bevel is narrow enough
// to catch a line of window light even when the sun is behind the house.
pub(super) fn panel(s: &mut Scene, c: Vec3, w: f32, h: f32, color: Paint) {
    let rim = (h * 0.26).min(0.055);
    let inner_w = w - 2. * rim;
    let inner_h = h - 2. * rim;
    s.batch.block(
        c + Vec3::Y * 0.007,
        vec3(inner_w + 0.006, 0.012, inner_h + 0.006),
        tint(color, 0.988),
    );
    for d in [-1., 1.] {
        s.batch.block(
            c + Vec3::X * d * (w - rim) * 0.5,
            vec3(rim, 0.019, h),
            color,
        );
        s.batch.block(
            c + Vec3::Z * d * (h - rim) * 0.5,
            vec3(inner_w + 0.002, 0.019, rim),
            color,
        );
        s.batch.oriented(
            c + Vec3::X * d * (inner_w - 0.005) * 0.5,
            vec3(0.011, 0.006, inner_h + 0.015),
            Quat::from_rotation_z(-d * 0.65),
            tint(color, 0.975),
        );
        s.batch.oriented(
            c + Vec3::Z * d * (inner_h - 0.005) * 0.5,
            vec3(inner_w - 0.006, 0.006, 0.011),
            Quat::from_rotation_x(d * 0.65),
            tint(color, 0.975),
        );
    }
}

pub(super) fn knob(s: &mut Scene, p: Vec3) {
    // Patinated backplate and turned shoulders around the brass spindle.
    for (y, depth, width, finish) in [
        (0.010, 0.0016, 0.038, tint(BRASS, 0.48)),
        (0.012, 0.003, 0.035, BRASS),
        (0.015, 0.004, 0.026, tint(BRASS, 0.81)),
        (0.031, 0.004, 0.023, BRASS),
    ] {
        rod(
            s,
            p - Vec3::Y * (y - depth * 0.5),
            p - Vec3::Y * (y + depth * 0.5),
            width,
            finish,
        );
    }
    bar(s, p - Vec3::Y * 0.011, p - Vec3::Y * 0.039, 0.019, BRASS);
    s.batch
        .sphere(p - Vec3::Y * 0.039, vec3(0.034, 0.017, 0.034), BRASS);
}

pub(super) fn pull(s: &mut Scene, p: Vec3) {
    asset::on_base(
        s,
        asset::SKALKOPP_ID,
        p - vec3(0., 0.024, 0.021),
        Vec3::ONE,
        Quat::IDENTITY,
    );
}

fn door(s: &mut Scene, x: f32, y: f32, base: f32, top: f32, side: f32) {
    panel(
        s,
        vec3(x, y, (base + top) * 0.5),
        BAY - 0.021,
        top - base - 0.008,
        SAGE,
    );
    let h = if base > 1.3 {
        base + 0.083
    } else {
        top - 0.082
    };
    knob(s, vec3(x + 0.242 * side, y, h));
}

fn drawers(s: &mut Scene, x: f32) {
    for (z, h) in [(0.261, 0.29), (0.555, 0.284), (0.799, 0.19)] {
        panel(s, vec3(x, 0., z), BAY - 0.021, h, SAGE);
        pull(s, vec3(x, 0., z + 0.5 * h - 0.031));
    }
}

fn base_unit(s: &mut Scene, x: f32, w: f32) {
    s.solid([x, 0.351, 0.055], [w, 0.556, 0.11], tint(SAGE, 0.68));
    s.solid([x, 0.319, 0.503], [w, 0.624, 0.786], tint(SAGE, 0.76));
    for side in [-1., 1.] {
        let end = x + (w * 0.5 - 0.009) * side;
        s.trim([end, 0.026, 0.5], [0.017, 0.071, 0.792], SAGE);
    }
}

fn range_wall(s: &mut Scene) {
    // Full-height integrated fridge, freezer and oven to the left.
    s.solid(
        [-0.38, 0.317, 1.254],
        [1.30, 0.624, 2.508],
        tint(SAGE, 0.75),
    );
    s.trim([-0.055, 0.31, 2.516], [2.011, 0.688, 0.052], SAGE);
    s.trim(
        [-0.055, 0.308, 2.553],
        [2.055, 0.711, 0.024],
        tint(SAGE, 1.08),
    );
    s.group(Vec3::ZERO, vec3(-1.03, 0.317, 0.), -FRAC_PI_2, |s| {
        panel(s, vec3(0., 0., 1.29), 0.604, 2.35, SAGE);
        for z in [0.704, 1.859] {
            s.trim([0., -0.001, z], [0.539, 0.016, 0.041], SAGE);
        }
    });
    for (x, side) in [(-0.705, 1.), (-0.055, -1.)] {
        for (z, h) in [(0.403, 0.571), (1.392, 1.383)] {
            panel(s, vec3(x, 0., z), BAY - 0.021, h, SAGE);
        }
        let grip = x + side * 0.235;
        knob(s, vec3(grip, 0., 1.024));
        knob(s, vec3(grip, 0., 0.602));
        door(s, x, 0., 2.087, 2.49, side);
    }
    oven(s, 0.595);
    let run = 3.88;
    let middle = 0.92 + run * 0.5;
    base_unit(s, middle, run);
    s.solid([middle, 0.297, 0.910], [run, 0.658, 0.03], STONE);
    for i in 0..5i16 {
        drawers(s, 1.245 + BAY * f32::from(i));
    }

    // Straight-edged cream tiles with a thin pressed glaze set into a
    // continuous mortar bed. The depth is too small to catch a prop.
    s.solid([2.554, 0.61, 1.439], [3.268, 0.032, 1.028], GROUT);
    s.trim([2.554, 0.570, 0.961], [3.268, 0.037, 0.072], STONE);
    for j in 0..7i16 {
        for i in 0..22i16 {
            let x = 0.920 + 0.148 * (f32::from(i) + 0.5);
            let z = 0.925 + 0.146 * (f32::from(j) + 0.5);
            let shade = 1. + 0.022 * f32::from(7 * i + 11 * j).sin();
            s.trim([x, 0.593, z], [0.145, 0.009, 0.143], tint(TILE, shade));
        }
    }
    for (x, side) in [(1.245, 1.), (3.195, 1.), (3.845, -1.)] {
        s.solid([x, 0.456, 1.98], [BAY, 0.34, 1.02], tint(SAGE, 0.76));
        door(s, x, 0.278, 1.47, 2.49, side);
        s.trim([x, 0.433, 1.46], [BAY, 0.354, 0.02], SAGE);
        s.trim([x, 0.384, 1.446], [0.61, 0.029, 0.007], BULB);
        s.trim([x, 0.437, 2.51], [BAY, 0.379, 0.04], SAGE);
        s.trim([x, 0.423, 2.542], [BAY, 0.412, 0.027], tint(SAGE, 1.08));
    }
    range(s);
}

fn oven(s: &mut Scene, x: f32) {
    for (z, h) in [(0.27, 0.298), (0.57, 0.286)] {
        panel(s, vec3(x, 0., z), BAY - 0.021, h, SAGE);
        pull(s, vec3(x, 0., z + 0.5 * h - 0.031));
    }
    // The rack, walls and fan extend 447 mm into this bay. A smoked
    // window seals the cavity in front of the rack.
    for (z, h) in [(0.36, 0.72), (1.922, 1.172)] {
        s.solid([x, 0.317, z], [BAY, 0.624, h], tint(SAGE, 0.75));
    }
    for dx in [-0.314, 0.314] {
        s.solid([x + dx, 0.317, 1.028], [0.022, 0.624, 0.616], SAGE);
    }
    s.solid([x, 0.534, 1.028], [0.61, 0.19, 0.616], INK);
    asset::on_base(
        s,
        asset::UGN_ID,
        vec3(x, 0.18325, 0.72),
        Vec3::ONE,
        Quat::IDENTITY,
    );
    s.trim([x, -0.009, 0.957], [0.483, 0.005, 0.343], OVEN_GLASS);
    door(s, x, 0., 1.345, 2.492, 1.);
}

fn range(s: &mut Scene) {
    s.solid([RANGE, 0.262, 0.932], [0.905, 0.533, 0.014], INK);
    for x in [-0.254, 0.254] {
        for y in [0.144, 0.39] {
            disc(s, vec3(RANGE + x, y, 0.939), 0.222, 0.0012, tint(INK, 1.56));
            disc(s, vec3(RANGE + x, y, 0.940), 0.217, 0.0012, INK);
        }
    }
    for i in -3i16..=3 {
        disc(
            s,
            vec3(RANGE + f32::from(i) * 0.024, 0.076, 0.94),
            0.007,
            0.0016,
            STEEL,
        );
    }
    asset::on_base(
        s,
        asset::SPISKAPA_ID,
        vec3(RANGE, 0.3135, 1.608),
        Vec3::ONE,
        Quat::IDENTITY,
    );
}

fn sink_wall(s: &mut Scene) {
    for (center, len) in [(-1.625, 1.95), (1.625, 1.95)] {
        base_unit(s, center, len);
        s.solid([center, 0.297, 0.91], [len, 0.658, 0.03], STONE);
    }
    // Leave the actual cavity below the rim open. A whoop can touch down
    // inside the bowl and a prop can strike either side of the mixer.
    s.solid([0., 0.308, 0.349], [1.30, 0.603, 0.698], tint(SAGE, 0.76));
    s.solid([0., 0.044, 0.791], [1.30, 0.07, 0.211], SAGE);
    for side in [-1., 1.] {
        door(s, side * 0.325, 0., 0.113, 0.895, -side);
        door(s, side * 0.975, 0., 0.113, 0.895, side);
        for x in [side * 1.625, side * 2.275] {
            drawers(s, x);
        }
        s.solid([side * 0.5025, 0.297, 0.91], [0.295, 0.658, 0.03], STONE);
        s.solid([side * 0.50, 0.303, 0.794], [0.301, 0.566, 0.202], SAGE);
        s.trim([side * 0.35, 0.289, 0.786], [0.012, 0.443, 0.211], STEEL);
        s.solid(
            [0., 0.283 + side * 0.207, 0.79],
            [0.71, 0.016, 0.218],
            STEEL,
        );
    }
    s.solid([0., 0.024, 0.91], [0.711, 0.112, 0.03], STONE);
    s.solid([0., 0.556, 0.91], [0.711, 0.14, 0.03], STONE);
    s.solid([0., 0.282, 0.702], [0.724, 0.462, 0.018], STEEL);
    disc(s, vec3(0., 0.334, 0.713), 0.109, 0.006, INK);
    disc(s, vec3(0., 0.334, 0.717), 0.084, 0.004, BRASS);
    // Raised basket strainer with radial slots, centre screw and gasket.
    disc(s, vec3(0., 0.334, 0.721), 0.024, 0.004, STEEL);
    s.trim([0., 0.334, 0.723], [0.015, 0.002, 0.001], INK);
    for i in 0..16u16 {
        let turn = f32::from(i) * (std::f32::consts::TAU / 16.);
        let q = Quat::from_rotation_z(turn);
        s.batch.ellipsoid(
            vec3(0., 0.334, 0.719) + q * Vec3::X * 0.027,
            vec3(0.018, 0.006, 0.001),
            q,
            INK,
        );
    }
    // The thin rolled rim runs underneath the stone. The overflow grille
    // stays tight to the rear wall, clear of the landing in the bowl.
    for side in [-1., 1.] {
        rod(
            s,
            vec3(0.341 * side, 0.085, 0.891),
            vec3(0.341 * side, 0.479, 0.891),
            0.012,
            STEEL,
        );
        rod(
            s,
            vec3(-0.342, 0.282 + 0.196 * side, 0.891),
            vec3(0.342, 0.282 + 0.196 * side, 0.891),
            0.012,
            STEEL,
        );
    }
    s.trim([0., 0.481, 0.849], [0.133, 0.006, 0.046], STEEL);
    for i in -3i16..=3 {
        s.trim(
            [0.016 * f32::from(i), 0.477, 0.849],
            [0.006, 0.003, 0.024],
            INK,
        );
    }
    // The rear flange stands 54 mm from the wall. The arch is a real
    // opening with a fine chain of round contacts mirroring the tube.
    asset::on_base(
        s,
        asset::BLANDARE_ID,
        vec3(0., 0.427, 0.925),
        Vec3::ONE,
        Quat::IDENTITY,
    );
}
