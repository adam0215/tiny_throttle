//! Sculpted unit profiles for the dry valley. Keep the same primary facets
//! and leaf tips at both resolutions, including their projected shadows.
use super::{Profiles, Vec3, Vertex};
use glam::vec3;

impl Profiles {
    pub(super) fn outcrop(&mut self, near: bool) {
        let sides = if near { 24 } else { 12 };
        let mut previous = Vec::new();
        for (z, r, tilt) in [
            (-0.5, 0.38, -1.7),
            (-0.41, 0.484, -0.36),
            (-0.16, 0.493, 0.04),
            (0.25, 0.471, -0.04),
            (0.426, 0.49, 0.46),
            (0.5, 0.366, 2.4),
        ] {
            let mut row = Vec::new();
            for i in 0..sides {
                let v = Self::circle(i, sides);
                let flute = (v.x * 7. + v.y * 3. + z).sin();
                let chip = (v.y * 9. - v.x * 4. + z * 2.).cos();
                let radius = r * (0.953 + 0.032 * flute + 0.015 * chip);
                let pos = v * radius + Vec3::Z * z;
                let n = (v + Vec3::Z * tilt + v.cross(Vec3::Z) * (0.12 * chip)).normalize();
                row.push(self.vertex(Vertex::new(pos, n)));
            }
            if z.abs() == 0.5 {
                let cap = self.vertex(Vertex::new(Vec3::Z * z, Vec3::Z * z.signum()));
                for (&a, &b) in row.iter().zip(row.iter().cycle().skip(1)) {
                    self.indices
                        .extend(if z < 0. { [cap, b, a] } else { [cap, a, b] });
                }
            }
            for ((&a, &b), (&c, &d)) in previous
                .iter()
                .zip(previous.iter().cycle().skip(1))
                .zip(row.iter().zip(row.iter().cycle().skip(1)))
            {
                self.quad(a, b, d, c);
            }
            previous = row;
        }
    }

    // Fold each blade around its midrib. Downward tips bend with the breeze,
    // the joint remains attached to the stem. Both sides catch light.
    pub(super) fn palm(&mut self, near: bool) {
        let steps = if near { 8u16 } else { 3 };
        for leaf in 0..13u16 {
            let a = f32::from(leaf) * 2.399963;
            let axis = vec3(a.cos(), a.sin(), 0.);
            let cross = Vec3::Z.cross(axis);
            let age = f32::from(leaf) / 12.;
            let reach = 0.207 + age * 0.244 + 0.041 * (a * 5.).sin();
            let rise = 0.44 - age * 0.86;
            let bow = 0.22 + age * 0.74;
            let mut last: Option<[u16; 3]> = None;
            for step in 0..=steps {
                let t = f32::from(step) / f32::from(steps);
                let lift = t * rise + bow * t * (1. - t);
                let spine = axis * (reach * t) + Vec3::Z * lift;
                let width = 0.003 + (0.063 + 0.017 * age) * (t * (1. - t) * 4.).sqrt();
                let normal = (Vec3::Z * reach - axis * (rise + bow * (1. - 2. * t))).normalize();
                let row = [-1_f32, 0., 1.].map(|side| {
                    if !near && side == 0. {
                        return 0;
                    }
                    let fold = if near { side.abs() } else { 0.68 };
                    let p = spine + cross * (side * width) - Vec3::Z * (fold * width * 0.58);
                    let n = (normal + cross * side * 0.58).normalize();
                    let mut v = Vertex::new(p, n);
                    let shade = 0.77 + 0.35 * t + 0.12 * (1. - side.abs()) - 0.11 * age;
                    v.bevel = [side, t, 0., 2. + shade];
                    self.vertex(v)
                });
                if let Some([a, b, c]) = last {
                    let [d, e, f] = row;
                    if near {
                        self.quad(a, d, e, b);
                        self.quad(b, e, f, c);
                        self.quad(a, b, e, d);
                        self.quad(b, c, f, e);
                    } else {
                        // Retain every blade, unfolding the midrib into the
                        // edge normals below one pixel of projected relief.
                        self.quad(a, d, f, c);
                        self.quad(a, c, f, d);
                    }
                }
                last = Some(row);
            }
        }
    }
}
