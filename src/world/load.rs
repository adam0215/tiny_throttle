//! Prepare every CPU resource before the host starts uploading a location.
use super::{
    StudioSettings,
    bake_data::{self, Bake, Quality},
    blueprint::{Scene, Site},
    decals, land, meadow, mesh,
};
use frottle_flight::Course;
use glam::Vec3;

pub(super) struct Assets {
    pub scene: Scene,
    pub site: Site,
    pub baked: Bake,
    pub geometry: mesh::Prepared,
    pub collisions: Option<mesh::Prepared>,
    pub swatch: Option<mesh::Prepared>,
    pub wear: Vec<u8>,
    pub seeds: meadow::Seeds,
    pub patches: Option<land::Patches>,
}

fn sample() -> mesh::Prepared {
    let mut batch = mesh::Batch::default();
    batch.sphere(Vec3::ZERO, Vec3::splat(1.2), [0.8; 4]);
    batch.block(Vec3::new(0., 0., -0.66), Vec3::new(2.6, 2.6, 0.1), [0.8; 4]);
    mesh::Prepared::new(&batch, None, &[])
}

pub(super) fn collisions(course: Course<'_>) -> Option<mesh::Prepared> {
    if course.parts.is_empty() && course.boxes.is_empty() {
        return None;
    }
    let (debug, tags) = Scene::collision_batch(course);
    Some(mesh::Prepared::new(&debug, None, &tags))
}

impl Assets {
    pub(super) fn prepare(
        scene: Scene,
        settings: StudioSettings,
        quality: Quality,
        studio: bool,
    ) -> Self {
        let (baked, (site, mut geometry, wear, seeds, patches)) = rayon::join(
            || bake_data::for_settings(&scene, settings, quality),
            || {
                let (site, wear) = rayon::join(|| Site::build(&scene), || decals::bake(&scene));
                let (geometry, (seeds, patches)) = rayon::join(
                    || mesh::Prepared::new(&scene.batch, Some(site.place), &site.fleet.tags),
                    || {
                        rayon::join(
                            || meadow::Seeds::bake(&site, &scene),
                            || land::Patches::bake(&site),
                        )
                    },
                );
                (site, geometry, wear, seeds, patches)
            },
        );
        geometry.classify_receivers(baked.chart_table(site.place));

        // Studio can switch inspection modes without loading another scene.
        let collisions = if studio || settings.debug == 7 {
            collisions(site.course(&scene.obstacles))
        } else {
            None
        };
        let swatch = (studio || settings.mode == 1).then(sample);
        Self {
            scene,
            site,
            baked,
            geometry,
            collisions,
            swatch,
            wear,
            seeds,
            patches,
        }
    }
}
