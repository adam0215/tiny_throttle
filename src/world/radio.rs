//! A portable receiver on a tool case, confined to the trailer's reveal shot.
//! Upload the dressed shop once, retaining its original light bake and course.
use super::{Geometry, Place, World};
use glam::{Quat, Vec3, vec3};
use std::f32::consts::FRAC_PI_2;

impl World {
    pub fn dress_radio_shot(&mut self, device: &wgpu::Device) {
        let mut scene = self.revisions.scene(Place::Varvet);
        let batch = &mut scene.batch;
        let base = vec3(-28.14, 20.385, 7.22);
        let turn = Quat::from_rotation_z(0.27);
        let point = |x, y, z| base + turn * vec3(x, y, z) * 0.001;
        let steel = [0.68, 0.68, 0.62, 5.];
        let coal = [0.092, 0.101, 0.108, 7.];
        let leather = [0.56, 0.193, 0.072, 19.];
        let cream = [0.89, 0.79, 0.59, 4.];
        let mut block = |x, y, z, w, d, h, paint| {
            batch.oriented(point(x, y, z), vec3(w, d, h) * 0.001, turn, paint);
        };
        block(0., 0., -110., 340., 476., 220., [0.135, 0.216, 0.217, 19.]);
        block(0., 0., -26., 348., 482., 7., steel);
        for y in [-148., 148.] {
            block(-176., y, -38., 10., 32., 53., steel);
            block(-183., y, -34., 6., 22., 17., coal);
            block(0., y, 8., 81., 28., 16., coal);
        }
        block(0., 0., 111., 123., 344., 192., leather);
        block(-62., 0., 111., 6., 331., 179., cream);
        block(-67., 0., 111., 5., 322., 169., coal);
        // Horizontal grille, dial window and illuminated tuning pointer.
        for i in -12i16..=12 {
            block(-71., 65., 111. + 6. * f32::from(i), 4., 166., 2.8, steel);
        }
        block(-71., -90., 155., 4., 119., 48., [0.31, 0.168, 0.052, 19.]);
        for i in -10i16..=10 {
            block(
                -74.,
                -90. + 5. * f32::from(i),
                164.,
                2.,
                1.4,
                if i % 5 == 0 { 19. } else { 9. },
                cream,
            );
        }
        block(-76., -108., 155., 2., 2., 40., [0.98, 0.32, 0.04, 2.]);
        for y in [-116., 116.] {
            block(0., y, 237., 17., 12., 69., steel);
        }
        block(0., 0., 270., 24., 244., 19., coal);
        for y in [-121., -60.] {
            for (x, r, paint) in [(-73., 48., steel), (-84., 41., coal), (-94., 33., cream)] {
                batch.cylinder(
                    point(x, y, 77.),
                    vec3(r, r, 12.) * 0.001,
                    turn * Quat::from_rotation_y(FRAC_PI_2),
                    paint,
                );
            }
        }
        let axis = vec3(0., -0.44, 1.);
        for (z, h, d) in [
            (0., 32., 14.),
            (32., 161., 5.),
            (193., 148., 3.),
            (341., 12., 7.),
        ] {
            batch.cylinder(
                point(34., -142., 205.) + turn * axis * (z + h * 0.5) * 0.001,
                vec3(d, d, h * axis.length()) * 0.001,
                turn * Quat::from_rotation_arc(Vec3::Z, axis.normalize()),
                steel,
            );
        }
        self.maps.scene = Geometry::upload(device, scene.batch, Some(Place::Varvet));
    }
}
