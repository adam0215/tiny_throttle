//! Conservative footprint of a bounded channel. A camera facing away from
//! the stream can retire the entire water pass, including the reflection.
use super::{Settings, Site, View};
use frottle_frame::{Bounds, Frustum};
use glam::{Mat4, Vec2};

struct Patch {
    bounds: Bounds,
    centre: Vec2,
    half: f32,
}

pub(in crate::world) struct Coverage {
    patches: Vec<Patch>,
    height: f32,
    open: bool,
}

impl Coverage {
    pub(super) fn build(site: &Site, settings: Settings) -> Self {
        let open = site.place.sea();
        let height = settings.level;
        let mut patches = Vec::new();
        if !open {
            const STEP: usize = 8;
            // Keep a full cell around all possible crests. Dry washes can
            // run only a few decimetres above a lake for hundreds of metres.
            let trough = if settings.channel.is_some() {
                -1.
            } else {
                -frottle_flight::WaterField::MAX_RISE_M
            };
            let grid = Site::GRID;
            let origin = 0.5 * (grid - 1) as f32;
            for y in (0..grid - 1).step_by(STEP) {
                for x in (0..grid - 1).step_by(STEP) {
                    let wet = (y..=y + STEP).any(|j| {
                        let start = j * grid + x;
                        site.shore
                            .cells
                            .get(start..=start + STEP)
                            .is_some_and(|row| row.iter().any(|c| c.depth_m > trough))
                    });
                    if wet {
                        let half = site.pitch * (STEP as f32 * 0.5 + 1.);
                        let centre = (Vec2::new(x as f32, y as f32) + STEP as f32 * 0.5 - origin)
                            * site.pitch;
                        let lo = (centre - half).extend(height - 0.18);
                        let hi = (centre + half).extend(height + 0.18);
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
        }
    }

    /// Negative means no visible water. Zero retains the surface with a
    /// distant sky reflection. Otherwise this is the planar blend weight.
    pub(in crate::world) fn weight(&self, view: &View, rays: Mat4) -> f32 {
        if view.eye.z > self.height + 0.18
            && rays.w_axis.z > rays.x_axis.z.abs() + rays.y_axis.z.abs()
        {
            return -1.;
        }
        let altitude = (view.eye.z - self.height).abs();
        if self.open {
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
    fn lake_coverage_stops_before_the_dry_wash() {
        use crate::world::{Place, blueprint::Scene};

        let place = Place::Solgapet;
        let site = Site::build(&Scene::at(place));
        let settings = place.water().unwrap_or_else(|| unreachable!());
        let lake = Coverage::build(&site, settings);
        let covered = |xy: Vec2| {
            lake.patches
                .iter()
                .any(|p| (p.centre - xy).abs().max_element() <= p.half)
        };
        assert!(!lake.open);
        assert!(covered(Vec2::new(4., 0.)));
        assert!(!covered(Vec2::new(-75., 0.)));
    }

    #[test]
    fn horizon_is_independent_of_camera_bank() {
        let area = Coverage {
            patches: Vec::new(),
            height: 0.,
            open: true,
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
                wind: [0.; 2],
                splash: None,
            };
            let rays = (vp * Mat4::from_translation(eye)).inverse();
            assert_eq!(area.weight(&pose, rays), expected);
        }
    }
}
