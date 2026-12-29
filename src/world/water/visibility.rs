//! Conservative footprint of a bounded channel. A camera facing away from
//! the stream can retire the entire water pass, including the reflection.
mod ridge;
use super::{Settings, Site, View};
use frottle_frame::{Bounds, Frustum};
use glam::{Mat4, Vec2};

// Include the largest clipped transient above a coherent crest.
pub(in crate::world) const EXCURSION: f32 =
    frottle_flight::WaterField::MAX_RISE_M + crate::world::fluid::EXCURSION;

struct Patch {
    bounds: Bounds,
    centre: Vec2,
    half: f32,
}

pub(in crate::world) struct Coverage {
    patches: Vec<Patch>,
    height: f32,
    open: bool,
    ridge: Option<ridge::Ridge>,
}

impl Coverage {
    pub(super) fn build(site: &Site, settings: Settings) -> Self {
        let open = site.place.sea();
        let height = settings.level;
        let mut patches = Vec::new();
        if !open {
            const STEP: usize = 8;
            let grid = Site::GRID;
            let origin = 0.5 * (grid - 1) as f32;
            for y in (0..grid - 1).step_by(STEP) {
                for x in (0..grid - 1).step_by(STEP) {
                    let wet = (y..=y + STEP).any(|j| {
                        let start = j * grid + x;
                        site.shore
                            .cells
                            .get(start..=start + STEP)
                            .is_some_and(|row| row.iter().any(|c| c.depth_m > -1.))
                    });
                    if wet {
                        let half = site.pitch * (STEP as f32 * 0.5 + 1.);
                        let centre = (Vec2::new(x as f32, y as f32) + STEP as f32 * 0.5 - origin)
                            * site.pitch;
                        let lo = (centre - half).extend(height - EXCURSION);
                        let hi = (centre + half).extend(height + EXCURSION);
                        if let Some(bounds) = Bounds::new(lo.into(), hi.into()) {
                            patches.push(Patch {
                                bounds,
                                centre,
                                half,
                            });
                        }
                    }
                }
            }
        }
        Self {
            patches,
            height,
            open,
            ridge: (site.place == crate::world::Place::Skaret).then(|| ridge::Ridge::build(site)),
        }
    }

    /// Negative means no visible water. Zero retains the surface with a
    /// distant sky reflection. Otherwise this is the planar blend weight.
    pub(in crate::world) fn weight(&self, view: &View, rays: Mat4) -> f32 {
        let top = self.height + EXCURSION + if self.open { super::runup::LIFT } else { 0. };
        if view.eye.z > top && rays.w_axis.z > rays.x_axis.z.abs() + rays.y_axis.z.abs() {
            return -1.;
        }
        let altitude = (view.eye.z - self.height).abs();
        if self.open {
            if self
                .ridge
                .as_ref()
                .is_some_and(|ridge| ridge.blocks_sea(view.eye, rays, top))
            {
                return -1.;
            }
            return ((218. - altitude) / 70.).clamp(0., 1.);
        }
        let f = Frustum::new(view.vp.transpose().to_cols_array_2d(), view.eye.into());
        let mut near = f32::INFINITY;
        for patch in &self.patches {
            if f.intersects(patch.bounds) {
                let d = ((view.eye.truncate() - patch.centre).abs() - patch.half).max(Vec2::ZERO);
                near = near.min(d.extend(altitude).length_squared());
                if near < 42. * 42. {
                    return 1.;
                }
            }
        }
        if !near.is_finite() {
            return -1.;
        }
        ((82. - near.sqrt()) / 40.).clamp(0., 1.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec3, camera::rh::view};

    #[test]
    fn stream_coverage_stops_before_the_barn() {
        use crate::world::{Place, blueprint::Scene};

        let place = Place::Appelbacken;
        let site = Site::build(&Scene::at(place));
        let settings = place.water().unwrap_or_else(|| unreachable!());
        let stream = Coverage::build(&site, settings);
        let covered = |xy: Vec2| {
            stream
                .patches
                .iter()
                .any(|p| (p.centre - xy).abs().max_element() <= p.half)
        };
        assert!(!stream.open);
        assert!(covered(Vec2::new(96., 0.)));
        assert!(!covered(Vec2::ZERO));
    }

    #[test]
    fn the_high_ground_can_hide_the_sea_but_the_same_rooftop_can_overlook_the_pier() {
        use crate::world::{Place, blueprint::Scene};

        let place = Place::Skaret;
        let site = Site::build(&Scene::at(place));
        let settings = place.water().unwrap_or_else(|| unreachable!());
        let area = Coverage::build(&site, settings);
        let eye = Vec3::new(-5.586, 14.527, 14.99);
        let view_from_roof = |aim: Vec3| {
            let vp = View::projection(0.72, 16. / 9.) * view::look_at_mat4(eye, aim, Vec3::Z);
            let rays = (vp * Mat4::from_translation(eye)).inverse();
            let pose = View {
                eye,
                vp,
                fpv: false,
                showcase: false,
                body: Mat4::IDENTITY,
                time: 0.,
                rpm: [0.; 4],
                drone: Default::default(),
                airflow: [0.; 3],
                wind: [0.; 2],
                phase: None,
                splash: None,
            };
            area.weight(&pose, rays)
        };
        assert_eq!(view_from_roof(Vec3::new(-6., -28., 0.)), 1.);
        assert_eq!(view_from_roof(Vec3::new(-6.356, 19.747, 13.92)), -1.);
    }

    #[test]
    fn every_rejected_sea_view_hits_terrain_before_the_highest_possible_water()
    -> Result<(), &'static str> {
        use crate::world::{Place, blueprint::Scene};
        use frottle_flight::{Course, HeightField};
        let site = Site::build(&Scene::at(Place::Skaret));
        let ground = HeightField::new(&site.heights, Site::GRID, site.pitch).ok_or("terrain")?;
        let course = Course {
            terrain: Some(ground),
            ..Course::default()
        };
        let ridge = ridge::Ridge::build(&site);
        let mut hidden = 0;
        let mut checked = 0;
        for i in 0..192 {
            let at = Vec2::new(-48. + 13. * (i % 8) as f32, 16. + 7. * (i / 8 % 6) as f32);
            let eye = at.extend(ground.sample(at.x, at.y).0 + 5. + 0.6 * (i % 15) as f32);
            let t = i as f32;
            let aim = Vec3::new(0.52 * t.sin(), 1., -0.15 - (0.32 * t).cos() * 0.35);
            let up = Vec3::new((0.31 * t).cos(), 0., 1.);
            let vp = View::projection(0.66 + 0.2 * (0.77 * t).sin(), 1.77)
                * view::look_to_mat4(eye, aim.normalize(), up.normalize());
            let rays = (vp * Mat4::from_translation(eye)).inverse();
            if !ridge.blocks_sea(eye, rays, EXCURSION) {
                continue;
            }
            hidden += 1;
            for y in -4..=4 {
                for x in -6..=6 {
                    let ray =
                        (rays * glam::Vec4::new(x as f32 / 6., y as f32 / 4., 0., 1.)).truncate();
                    if ray.z < -0.025 {
                        let end = eye + ray * ((EXCURSION - eye.z) / ray.z);
                        let (hit, _) = course.acoustic_ray(eye.into(), end.into());
                        assert!(hit < 1., "view {i} lost the sea along {eye} to {end}");
                        checked += 1;
                    }
                }
            }
        }
        eprintln!("{hidden} inland views culled, {checked} land intercepts independently checked");
        assert!(hidden >= 10 && checked > 500);
        Ok(())
    }

    #[test]
    fn horizon_is_independent_of_camera_bank() {
        let area = Coverage {
            patches: Vec::new(),
            height: 0.,
            open: true,
            ridge: None,
        };
        let eye = Vec3::Z * 5.;
        for (dir, expected) in [(Vec3::Z, -1.), (-Vec3::Z, 1.), (Vec3::X, 1.)] {
            let vp = View::projection(1.2, 1.8) * view::look_to_mat4(eye, dir, Vec3::Y);
            let pose = View {
                eye,
                vp,
                fpv: true,
                showcase: false,
                body: Mat4::IDENTITY,
                time: 0.,
                rpm: [0.; 4],
                drone: Default::default(),
                airflow: [0.; 3],
                wind: [0.; 2],
                phase: None,
                splash: None,
            };
            let rays = (vp * Mat4::from_translation(eye)).inverse();
            assert_eq!(area.weight(&pose, rays), expected);
        }
    }
}
