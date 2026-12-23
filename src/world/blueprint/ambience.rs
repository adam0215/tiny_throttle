//! Fixed emitters, in metres. The last column is the audible radius.
//! The water and early reflections instead follow the physical course.
use super::Place;
use frottle_workers::Ambient::{self, *};

impl Place {
    pub fn soundscape(self) -> &'static [(Ambient, [f32; 3], f32)] {
        match self {
            Self::Blueprint => &[(Transformer, [20., 23., 3.52], 10.)],
            Self::Varvet => &[
                (Rigging, [-17., 30., 13.2], 28.),
                (Rigging, [-43., -81.8, 9.3], 31.),
                (Rigging, [-105., -109., 6.1], 24.),
                (Transformer, [152.4, -47.6, 8.7], 46.),
                (Rigging, [32., 9., 15.4], 27.),
                (Transformer, [1., 34.5, 15.51], 33.),
                (Transformer, [-79., 56.9, 12.3], 28.),
                (Transformer, [124., 2., 9.], 35.),
                (Gull, [-81., -20., 21.], 52.),
                (Gull, [-57., -84., 13.], 72.),
                (Gull, [80., -89., 17.], 72.),
            ],
            Self::Appelbacken => &[
                (Thrush, [-126., 58., 44.1], 30.),
                (Thrush, [-86., 62., 38.], 38.),
                (Transformer, [18., -26.65, 26.], 12.),
                (Thrush, [-57., 48., 35.], 38.),
                (Thrush, [-24., -16., 28.4], 34.),
                (Thrush, [89., 5., 15.7], 29.),
                (Thrush, [-44., -104., 23.], 32.),
                (Rigging, [13., -4.9, 28.], 14.),
            ],
            Self::Solgapet => &[
                (Thrush, [-18., 5., 11.], 31.),
                (Thrush, [32., -7., 13.], 36.),
                (Thrush, [11., 27., 12.], 28.),
                (Transformer, [17., -5., 7.], 13.),
            ],
            Self::Skaret => &[
                (Gull, [-59., -13., 12.], 51.),
                (Gull, [-56., -71., 17.], 57.),
                (Gull, [32., -19., 12.], 53.),
                (Gull, [121., -99., 23.], 63.),
                (Gull, [124., -27., 25.], 49.),
                (Rigging, [53., -32., 7.5], 33.),
                (Rigging, [-19., -66., 7.5], 33.),
                (Rigging, [24., -114., 7.5], 33.),
                (Rigging, [111., -81., 7.5], 33.),
                (Thrush, [-8., 28., 8.2], 21.),
                (Thrush, [20., 30., 6.8], 24.),
                (Thrush, [-57., 30., 6.8], 24.),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::blueprint::{Scene, Site};
    #[test]
    fn emitters_sit_above_surfaces_outside_collision_proxies() {
        for place in Place::ALL {
            let scene = Scene::at(place);
            let site = Site::build(&scene);
            let course = site.course(&scene.obstacles);
            for &(kind, p, radius) in place.soundscape() {
                assert!(radius > 0. && radius.is_finite());
                assert!(
                    course.height(p) > 0.05 && course.clearance(p, p, 0.05) == 1.,
                    "{place:?} {kind:?} inside scenery at {p:?}"
                );
            }
        }
    }
}
