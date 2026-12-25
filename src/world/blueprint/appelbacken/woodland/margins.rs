//! Close trees on the two rides and along the stream. Set the feet first
//! and seed each crown independently so pruning never moves a trunk.
use super::*;

const WILLOW: Paint = [0.451, 0.531, 0.229, 22.];
const LIME: Paint = [0.549, 0.568, 0.157, 22.];

pub(super) fn build(s: &mut Scene) {
    let mut row = Seed(0xa32c_8515);
    for side in [-1., 1.] {
        let mut x = -151.;
        while x > -254. {
            x -= row.range(5.2, 10.1);
            let y = ride(x) + side * row.range(4.26, 6.92);
            if (y - bridleway(x)).abs() > 3.9 {
                let hue = if row.range(0., 1.) > 0.63 {
                    LIME
                } else {
                    ALDER
                };
                pollard(s, earth(x, y), -Vec2::Y * side, row.range(7.5, 14.), hue);
            }
        }
    }

    // The white trunks trace the narrow, higher branch. The far side of
    // the fork stays open from both directions through the two junctions.
    for (x, offset) in [
        (-159., 4.9),
        (-165., 3.6),
        (-171., 4.7),
        (-174., -3.1),
        (-179., 3.9),
        (-183., -3.5),
        (-186., 4.2),
        (-190., -3.9),
        (-193., 3.8),
        (-198., 3.3),
        (-201., -3.2),
        (-204., 4.6),
        (-210., -4.5),
        (-212., 3.4),
        (-217., -3.2),
        (-223., 3.7),
        (-228., -4.3),
        (-230., 3.9),
        (-238., -3.4),
        (-240., 3.1),
        (-247., 4.6),
        (-253., 3.8),
        (-262., 5.3),
    ] {
        let y = bridleway(x) + offset;
        if (y - ride(x)).abs() > 3. {
            let at = earth(x, y);
            let hue = if x < -218. { LIME } else { BIRCH };
            pollard(s, at, Vec2::Y * -offset.signum(), row.range(8.7, 13.9), hue);
        }
    }

    // An avenue between the cut hay and standing oats, reachable straight
    // through the threshing barn. Keep the centre line free at speed.
    for (x, y) in [
        (-68., 3.52),
        (-73., -4.39),
        (-81., 3.51),
        (-89., 4.23),
        (-92., -3.81),
        (-98., -4.39),
        (-107., 4.84),
        (-111., -3.91),
        (-116., 3.97),
        (-124., -4.19),
        (-131., 3.87),
        (-138., 4.63),
    ] {
        let at = earth(x, y);
        let hue = if x < -97. { BIRCH } else { LIME };
        pollard(s, at, Vec2::Y * -y.signum(), row.range(6.7, 10.4), hue);
    }

    // Stagger the banks, leaving pools in full sun between shaded reaches.
    // Keep an uninterrupted sightline through the bridge from the south.
    for (y, bank) in [
        (-133., -7.3),
        (-111., 5.8),
        (-103., 7.3),
        (-96., -5.9),
        (-82., -6.1),
        (-63., 5.4),
        (-59., 6.9),
        (-51., -6.7),
        (-30., 5.8),
        (-22., 6.1),
        (-17., -6.2),
        (-11., -7.4),
        (14., 6.2),
        (23., -6.8),
        (31., -7.6),
        (48., 5.8),
        (54., 6.7),
        (69., -5.7),
        (76., -6.8),
        (84., 5.6),
        (97., -7.3),
        (108., -6.6),
        (129., 5.9),
        (133., 7.4),
    ] {
        let at = earth(stream(y) + bank, y);
        pollard(
            s,
            at,
            Vec2::X * -bank.signum(),
            row.range(6.4, 10.9),
            WILLOW,
        );
    }
}

fn pollard(s: &mut Scene, foot: Vec3, inward: Vec2, height: f32, hue: Paint) {
    let mut rng = Seed(foot.x.to_bits().rotate_left(17) ^ foot.y.to_bits());
    let willow = hue == WILLOW;
    let pale = hue == BIRCH;
    let habit = if willow {
        Habit::Willow
    } else if pale {
        Habit::Birch
    } else {
        Habit::Broadleaf
    };
    let bark = if pale {
        WHITE_BARK
    } else {
        tint(BARK, rng.range(0.82, 1.18))
    };
    let diameter = height
        * if willow {
            0.066
        } else if pale {
            0.028
        } else {
            0.043
        };
    let reach = inward.extend(0.);
    let along = inward.perp().extend(0.);
    let lean = reach * rng.range(-0.15, 0.51) + along * rng.range(-0.56, 0.67);
    let crook = foot + lean * 0.28 + Vec3::Z * height * rng.range(0.113, 0.194);
    let fork = foot + lean + Vec3::Z * (height * rng.range(0.217, 0.342)).max(2.28);
    let heel = foot - Vec3::Z * 0.22;
    // The buttress flares into the roots. Keep each offset smaller than
    // the joint so the taper meets both neighbours from underneath.
    let butt = heel.lerp(crook, 0.34) - reach * diameter * 0.198;
    s.limb(
        heel,
        butt,
        diameter * 1.57,
        tint(bark, if pale { 0.49 } else { 0.78 }),
    );
    s.limb(
        butt,
        crook,
        diameter * 1.23,
        tint(bark, if pale { 0.87 } else { 0.94 }),
    );
    s.limb(crook, fork, diameter, bark);

    let angle = rng.range(0., TAU);
    for i in 0..5_u16 {
        let v = Vec2::from_angle(angle + 1.267 * f32::from(i));
        let base = foot + (v * diameter * rng.range(1.33, 2.26)).extend(0.);
        let root = earth(base.x, base.y) - Vec3::Z * diameter * 0.09;
        let knee = foot.lerp(crook, rng.range(0.19, 0.42)) + v.extend(0.) * diameter * 0.26;
        s.limb(
            knee,
            root,
            diameter * rng.range(0.34, 0.53),
            tint(BARK, 0.91),
        );
    }

    // Follow the main stem through the crown. Each scaffold branches off
    // at a different node, winding towards the light above the open lane.
    let crown = tint(hue, rng.range(0.799, 1.057));
    let leader = lean * 1.38 + along * rng.range(-0.78, 0.73);
    let shoulder = foot + leader + Vec3::Z * height * rng.range(0.55, 0.604);
    let head = foot + leader * 1.61 + reach * rng.range(-0.86, 0.85) + Vec3::Z * height * 0.836;
    s.limb(fork, shoulder, diameter * 0.799, bark);
    s.limb(shoulder, head, diameter * 0.453, tint(bark, 0.883));
    let spread = if pale { 0.351 } else { 0.492 };
    let width = height * spread * rng.range(0.935, 1.147);
    s.batch.foliage(
        habit,
        head,
        vec3(width, width * 0.891, height * 0.43),
        crown,
    );
    s.batch.foliage(
        habit,
        shoulder.lerp(head, 0.31),
        vec3(width * 1.12, width, height * 0.416),
        tint(crown, 0.819),
    );

    let start = angle + rng.range(-0.23, 0.35);
    for (i, at) in [0., 0.218, 0.561, 0.855].into_iter().enumerate() {
        let node = fork.lerp(shoulder, at);
        let turn = start + i as f32 * 2.399 + rng.range(-0.362, 0.284);
        let out = reach * turn.cos() + along * turn.sin();
        let side = out.cross(Vec3::Z) * rng.range(-0.71, 0.795);
        let span = width * rng.range(0.371, 0.722) * (1. - 0.263 * at);
        let lift = height
            * if pale {
                rng.range(0.23, 0.356)
            } else {
                rng.range(0.124, 0.287)
            };
        let elbow =
            node + (out * 0.497 + side * 0.213) * span + Vec3::Z * lift * rng.range(0.218, 0.564);
        let tip = node + (out + side * 0.458) * span + Vec3::Z * lift;
        let wood = tint(bark, rng.range(0.662, 0.913));
        let girth = diameter * rng.range(0.396, 0.569) * (1. - 0.32 * at);
        s.limb(node, elbow, girth, wood);
        s.limb(elbow, tip, girth * 0.587, wood);
        let w = width * rng.range(0.568, 0.944);
        let mass = vec3(w, w * rng.range(0.75, 1.31), lift * rng.range(0.974, 1.491));
        s.batch
            .foliage(habit, tip, mass, tint(crown, rng.range(0.831, 1.071)));

        let spur = elbow + (out * 0.329 - side) * span + Vec3::Z * lift * rng.range(0.036, 0.377);
        let twig = elbow.lerp(tip, 0.619) + side * span * 0.481 + Vec3::Z * lift * 0.39;
        offshoot(s, elbow, spur, girth * 0.279, wood);
        offshoot(s, elbow.lerp(tip, 0.47), twig, girth * 0.197, wood);
        s.batch.foliage(
            habit,
            spur,
            mass * rng.range(0.411, 0.717),
            tint(crown, 0.817),
        );

        if i < 2 && !willow {
            // Secondary branches turn outwards from the shaded interior.
            // Birch twigs hang below their parent. Alders turn up at the tip.
            let origin = node.lerp(elbow, 0.64);
            let split = origin + (out * 0.297 - side * 0.58) * span + Vec3::Z * (0.117 * lift);
            let droop = if pale { -0.165 } else { 0.146 };
            let end = split + (out * 0.331 - side * 0.113) * span + Vec3::Z * (droop * lift);
            let bud = split + (out * 0.243 + side * 0.56) * span + Vec3::Z * (0.274 * lift);
            let bark = tint(BARK, 0.773);
            offshoot(s, origin, split, girth * 0.281, wood);
            offshoot(s, split, end, girth * 0.151, bark);
            offshoot(s, split, bud, girth * 0.122, bark);
            let fringe = vec3(w * 0.369, w * 0.397, w * if pale { 0.447 } else { 0.246 });
            s.batch.foliage(habit, end, fringe, tint(crown, 0.739));
            s.batch
                .foliage(habit, bud, fringe * 0.619, tint(crown, 0.817));
        }

        if willow {
            // Light pendulous sprays follow the outside of older limbs.
            for (root, sign) in [(spur, -1.), (tip, 1.)] {
                let fall = (height * rng.range(0.199, 0.418)).min(root.z - foot.z - 0.91);
                let end = root + out * 0.421 + side * 0.419 * sign - Vec3::Z * (fall * 0.421);
                offshoot(s, root, end, 0.032, wood);
                s.batch.foliage(
                    habit,
                    end,
                    vec3(w * 0.34, w * 0.407, fall),
                    tint(crown, rng.range(0.897, 1.116)),
                );
            }
        } else if i == 0 || pale {
            s.batch
                .foliage(habit, twig, mass * 0.437, tint(crown, 0.965));
        }
    }
    // Suckers and bracken grow on the sheltered side of the root plate.
    for i in 0..7 {
        let p = foot - reach * rng.range(0.42, 1.86) + along * rng.range(-1.6, 1.6);
        let bed = earth(p.x, p.y);
        let h = rng.range(0.38, 0.98);
        if i < 2 {
            s.batch.foliage(
                Habit::Shrub,
                bed + Vec3::Z * h * 0.25,
                vec3(1.8, 1.41, 1.1) * h,
                tint(ALDER, rng.range(0.714, 1.)),
            );
        } else {
            let tilt = Quat::from_rotation_arc(
                Vec3::Z,
                (Vec3::Z + along * rng.range(-0.47, 0.57)).normalize(),
            );
            let axis = tilt * Vec3::Z * h;
            s.batch.tuft(
                bed - Vec3::Z * 0.085 + 0.5 * axis,
                vec3(0.72, 0.59, h),
                tilt,
                [0.401, 0.488, 0.149, 27.],
            );
        }
    }
}
