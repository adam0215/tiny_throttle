//! The old drying shed is reached on foot over three skerries at low tide.
//! The boards follow rock bearing points, changing direction at each trestle.
use super::*;

const TIMBER: Paint = [0.61, 0.553, 0.472, 17.];
const WEATHER: Paint = [0.411, 0.382, 0.341, 17.];

const WALK: [(f32, f32); 7] = [
    (-78.4, -4.78),
    (-78.7, -11.2),
    (-74.6, -16.9),
    (-70.32, -19.3),
    (-72.4, -26.4),
    (-82.2, -33.87),
    (-90.72, -31.94),
];

fn span(s: &mut Scene, a: Vec3, b: Vec3, serial: u16) {
    let v = b - a;
    let length = v.length();
    let yaw = v.y.atan2(v.x);
    let at = Site::new((a + b) * 0.5, yaw);
    let count = if serial == 2 { 8_u16 } else { 7 };
    let width = f32::from(count) * 0.184;
    // A single, continuous impact proxy keeps the blade tips from catching
    // individual 6 mm joints while the planks themselves remain separate.
    at.box_at(
        s,
        vec3(0., 0., -0.09),
        vec3(length + 0.12, width, 0.135),
        WEATHER,
    );
    for j in 0..count {
        let n = f32::from(j);
        let y = 0.184 * (n + 0.5) - 0.5 * width;
        let phase = n * 7.37 + f32::from(serial) * 4.37;
        let dye = if (j, serial) == (3, 3) {
            WOOD
        } else {
            tint(TIMBER, 0.95 + 0.102 * phase.sin())
        };
        let z = 0.007 * (phase * 1.6).cos();
        at.trim(
            s,
            vec3(0., y, z - 0.021),
            vec3(length + 0.081, 0.177, 0.044),
            dye,
        );
        for side in [-1., 1.] {
            at.rod(
                s,
                vec3(side * (0.5 * length - 0.173), y, z - 0.005),
                vec3(side * (0.5 * length - 0.173), y, z + 0.005),
                0.024,
                IRON,
            );
        }
    }
    for side in [-1., 1.] {
        let y = side * (width * 0.5 - 0.094);
        at.box_at(
            s,
            vec3(0., y, -0.215),
            vec3(length + 0.195, 0.142, 0.173),
            TAR,
        );
        for t in [-0.46, -0.081, 0.435] {
            let foot = vec3(length * t, y, -at.origin.z - 0.57);
            let cap = vec3(length * t, y, -0.228);
            at.pile(s, foot, cap, 0.174, TAR);
            at.rod(s, cap - Vec3::Z * 0.27, cap - Vec3::Z * 0.21, 0.185, ZINC);
        }
    }
    if serial != 0 {
        // Butt joints and a slightly higher cross plank where the boards
        // change bearing. No ray can see through the outside of the bend.
        let landing = Site::new(a, yaw - 0.11);
        landing.box_at(
            s,
            Vec3::Z * -0.032,
            vec3(1.34, width + 0.132, 0.107),
            WEATHER,
        );
        for j in 0..7u16 {
            landing.trim(
                s,
                vec3(f32::from(j) * 0.191 - 0.573, 0., 0.035),
                vec3(0.184, width + 0.141, 0.035),
                tint(DECK, 0.91 + f32::from(j) * 0.018),
            );
        }
    }
}

pub(super) fn build(s: &mut Scene) {
    let points = WALK.map(|(x, y)| vec3(x, y, 1.411));
    for (number, &[a, b]) in (0u16..).zip(points.array_windows()) {
        span(s, a, b, number);
    }
    let deck = Site::new(vec3(-94.62, -30.89, 1.396), PI - 0.237);
    jetty(s, deck, 8.75, 6.53, 3);
    buildings::shed(
        s,
        deck.shifted(vec3(0.789, -0.32, 0.), 0.),
        vec3(6.32, 4.117, 3.456),
        tint(OXIDE, 1.08),
        2,
    );
    lobster_pot(s, deck.shifted(vec3(-3.59, -1.62, 0.), 0.134));
    ladder(s, deck.shifted(vec3(-1.61, -3.246, 0.), 0.));
    cleat(s, deck.shifted(vec3(-2.51, 2.822, 0.), 0.23));
    boats::tender(s, Site::new(vec3(-92.65, -35.99, 0.), -0.541), 3.94, WOOD);
    let point = Site::new(vec3(-73.22, -12.84, ground(-73.22, -12.84)), 0.54);
    for i in 0..6u16 {
        let phase = f32::from(i) * 2.12;
        let mut p = point.at(vec3(phase.cos() * 0.636, phase.sin() * 0.513, 0.));
        p.z = ground(p.x, p.y);
        let q = Quat::from_rotation_z(phase);
        if p.z > 0.22 {
            s.batch.tuft(
                p + Vec3::Z * 0.218,
                vec3(0.69, 0.45, 0.47),
                q,
                [0.65, 0.61, 0.293, 27.],
            );
        }
    }
    // Remnants of the old landing stagger out into the cove.
    for (x, y, z, lean) in [
        (-77.35, -18.7, 1.61, 0.142),
        (-80.4, -20.4, 1.07, -0.183),
        (-84.23, -22.3, 0.53, 0.05),
    ] {
        let at = Site::new(vec3(x, y, 0.), 0.);
        let top = vec3(lean, lean * 0.42, z);
        at.pile(s, -Vec3::Z * 1.6, top, 0.247, TAR);
        at.rod(s, top - Vec3::Z * 0.14, top - Vec3::Z * 0.067, 0.264, IRON);
    }
}
