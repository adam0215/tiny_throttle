//! Prepare the view once for both the auxiliary maps and the main pass.
use super::{Depth, Place, Uniforms, View, World, drift, haze, meadow, mesh};
use frottle_flight::Drone;
use frottle_frame::Frustum;
use glam::{Mat4, Vec3};

/// Shared by the renderer and offscreen comparisons. Each omission
/// removes one contribution without changing the other passes.
pub mod passes {
    pub const OPAQUE: u32 = 1;
    pub const FOLIAGE: u32 = 1 << 1;
    pub const TRANSLUCENT: u32 = 1 << 2;
    pub const TERRAIN: u32 = 1 << 3;
    pub const WATER: u32 = 1 << 4;
    pub const GRASS: u32 = 1 << 5;
    pub const SKY: u32 = 1 << 6;
    pub const AIRCRAFT: u32 = 1 << 7;
    pub const GEOMETRY: u32 = OPAQUE | FOLIAGE | TRANSLUCENT;
    pub const LANDSCAPE: u32 = TERRAIN | WATER | GRASS | SKY;
    pub const SCENERY: u32 = GEOMETRY | LANDSCAPE;
    pub const FULL: u32 = SCENERY | AIRCRAFT;

    pub const OMIT_AIRFRAME_REFLECTION: u32 = 1 << 8;
    pub const OMIT_FLOOR: u32 = 1 << 9;
    pub const OMIT_POST: u32 = 1 << 10;
    pub const OMIT_DRIFT: u32 = 1 << 11;
    pub const OMIT_WAKE: u32 = 1 << 12;
}

struct Frame {
    uniforms: Uniforms,
    jet: drift::Jet,
    drifting: bool,
    water_weight: f32,
    reflect_aircraft: bool,
}

pub(super) struct Selection {
    camera: Frustum,
    layers: u32,
    full_detail: bool,
    objects: Option<mesh::Selection>,
    grass: Option<meadow::Selection>,
}

impl Selection {
    pub(super) fn collect(&mut self) {
        if let Some(objects) = &mut self.objects {
            objects.collect(&mut self.camera, self.full_detail, self.layers);
        }
        if let Some(grass) = &mut self.grass {
            grass.collect(self.camera);
        }
    }
}

struct Layers {
    draw_water: bool,
    aircraft: bool,
    scenery: bool,
}

type SubmitMaps = fn(&mut wgpu::CommandEncoder) -> Option<wgpu::SubmissionIndex>;

enum Submission<F> {
    Together,
    Early(F),
    Flight(F),
}

#[cfg(test)]
#[test]
fn flight_selection_reuses_scratch_after_worker_startup() -> std::io::Result<()> {
    let mut worker = frottle_workers::FrameWorker::start(Selection::collect)?;
    let make = || Selection {
        camera: Frustum::new(Mat4::IDENTITY.to_cols_array_2d(), [0.; 3]),
        layers: passes::FULL,
        full_detail: false,
        objects: None,
        grass: None,
    };
    for _ in 0..8 {
        worker.run(make(), || ());
    }
    let allocations = allocation_counter::measure(|| {
        for _ in 0..128 {
            worker.run(make(), || ());
        }
    });
    assert_eq!(allocations.count_total, 0);
    Ok(())
}

impl World {
    // The Studio key light is fixed relative to the frame. Orbiting, changing
    // the diameter and advancing the rotors all reuse the same shadow map.
    fn cast_key(&self, encoder: &mut wgpu::CommandEncoder, drone: Drone) {
        let key = Some(drone);
        if self.key_drone.replace(key) == key {
            return;
        }
        let mut shadows = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Aircraft self-shadow"),
            depth_stencil_attachment: Some(Depth::Shadow.attachment(&self.maps.key)),
            ..Default::default()
        });
        shadows.set_pipeline(&self.cast);
        shadows.set_bind_group(0, &self.key_caster, &[]);
        self.craft(drone).draw(&mut shadows);
    }

    pub fn draw(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        view: &View,
    ) {
        drop(self.draw_frame(queue, encoder, target, view));
    }

    /// Leave the final colour pass open so the host can draw HUD sprites
    /// before Metal stores the tile. The scene-only profiler omits this pass.
    pub fn draw_frame<'a>(
        &self,
        queue: &wgpu::Queue,
        encoder: &'a mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        view: &View,
    ) -> Option<wgpu::RenderPass<'a>> {
        self.render(
            queue,
            encoder,
            target,
            view,
            None,
            Submission::<SubmitMaps>::Together,
        )
    }

    /// The host can start the GPU on the maps while the CPU collects the
    /// visible instances. Both command buffers use this same camera pose.
    /// Return the queue submission index, or None when discarding the frame.
    pub fn draw_flight<'a>(
        &self,
        queue: &wgpu::Queue,
        encoder: &'a mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        view: &View,
        submit_maps: impl FnOnce(&mut wgpu::CommandEncoder) -> Option<wgpu::SubmissionIndex>,
    ) -> Option<wgpu::RenderPass<'a>> {
        self.render(
            queue,
            encoder,
            target,
            view,
            None,
            Submission::Flight(submit_maps),
        )
    }

    /// The offscreen check isolates early map submission from CPU scheduling.
    /// As in draw_flight, only a submitted map is eligible for reuse.
    pub fn draw_split<'a>(
        &self,
        queue: &wgpu::Queue,
        encoder: &'a mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        view: &View,
        submit_maps: impl FnOnce(&mut wgpu::CommandEncoder) -> Option<wgpu::SubmissionIndex>,
    ) -> Option<wgpu::RenderPass<'a>> {
        self.render(
            queue,
            encoder,
            target,
            view,
            None,
            Submission::Early(submit_maps),
        )
    }

    /// The inspector owns the rotor angle and reserves part of the window for Rune.
    pub fn preview(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        view: &View,
        phase: f32,
        viewport: [f32; 2],
    ) {
        drop(self.render(
            queue,
            encoder,
            target,
            view,
            Some((phase, viewport)),
            Submission::<SubmitMaps>::Together,
        ));
    }

    fn prepare_view(
        &self,
        view: &View,
        preview: Option<(f32, [f32; 2])>,
        frustum: &Frustum,
    ) -> Frame {
        let (phase, viewport) = if let Some((angle, size)) = preview {
            ([angle; 4], Some(size))
        } else if let Some(phase) = view.phase {
            (phase, None)
        } else {
            let rotors = self.rotors.get().advance(view.drone, view.time, view.rpm);
            self.rotors.set(rotors);
            (rotors.phase, None)
        };
        let studio = viewport.is_some() && view.showcase;
        let rays = if studio {
            Mat4::IDENTITY
        } else {
            (view.vp * Mat4::from_translation(view.eye)).inverse()
        };
        let mut eye = self.eye.get();
        let cover = eye.adapt(view, self.site.place, self.course());
        self.eye.set(eye);
        let mut key = self.lighting.key;
        key[3] *= 1. + 0.77 * cover;
        let (dust, extent) = self.site.place.airborne_at(view.eye);
        let [x, y, z, density] = dust;
        let centre = Vec3::new(x, y, z);
        let half = Vec3::from_array(extent);
        let mut volume = half.extend(0.).to_array();
        let delta = (view.eye - centre).abs() - half;
        volume[3] = (1. - delta.max_element().max(0.) / 42.).clamp(0., 1.);
        // The dust has finite extent. Skip the shadow walk in clear air
        // while keeping the open sky's height-dependent extinction.
        if view.showcase
            || self.settings.debug != 0
            || self.settings.mode == 1
            || self.profile_mask & passes::GEOMETRY == 0
            || density == 0.
            || frottle_frame::Bounds::new((centre - half).into(), (centre + half).into())
                .is_some_and(|bounds| !frustum.intersects(bounds))
        {
            volume[3] = 0.;
        }
        let water_weight = self
            .maps
            .water
            .as_ref()
            .map_or(-1., |w| w.coverage.weight(view, rays));
        let [[arm_x, arm_y, _], ..] = view.drone.motor_centres_m();
        let reflect_aircraft = !view.showcase
            && self.settings.mode == 0
            && self.settings.reflection != 0
            && self.profile_mask & passes::AIRCRAFT != 0
            && self.profile_mask & passes::OMIT_AIRFRAME_REFLECTION == 0;
        let jet = drift::Jet::from_view(view);
        let drifting = !view.showcase
            && self.settings.mode != 1
            && self.settings.debug == 0
            && self.profile_mask & (passes::TRANSLUCENT | passes::OMIT_DRIFT)
                == passes::TRANSLUCENT
            && self.site.place != Place::Blueprint;
        let traces = if drifting {
            self.drift
                .advance(view.time, jet, self.site.place, self.course())
        } else {
            [[0.; 4]; 3]
        };
        let frame = viewport.unwrap_or_else(|| self.dimensions.map(|d| d as f32));
        let uniforms = Uniforms {
            selected: [self.lighting.selected[0], u32::from(self.full_detail), 0, 0],
            key,
            dust,
            volume,
            atmosphere: haze::Haze::parameters(self.site.place, frame),
            vp: view.vp.to_cols_array(),
            rays: rays.to_cols_array(),
            body: view.body.to_cols_array(),
            eye_showcase: view
                .eye
                .extend(if studio { 2. } else { f32::from(view.showcase) })
                .to_array(),
            phase,
            moorings: self
                .maps
                .scene
                .floating_poses(self.course().water, view.time),
            location: [
                self.lighting.location[0],
                view.time,
                self.settings.water_quality as f32,
                water_weight,
            ],
            effects: [
                self.settings.bloom,
                f32::from(self.profile_mask & passes::OMIT_FLOOR != 0),
                arm_x,
                arm_y,
            ],
            prop: self.prop(view.drone),
            mirror: self.craft(view.drone).mirror(reflect_aircraft),
            rpm: view.rpm,
            wind: jet.uniform(view.wind),
            traces,
            splash: view
                .splash
                .map_or([[0.; 4]; 4], |hit| hit.parameters(view.time)),
            ..self.lighting
        };
        Frame {
            uniforms,
            jet,
            drifting,
            water_weight,
            reflect_aircraft,
        }
    }

    fn layers(&self, view: &View) -> Layers {
        Layers {
            draw_water: self.profile_mask & passes::WATER != 0,
            aircraft: self.settings.mode == 0 && self.profile_mask & passes::AIRCRAFT != 0,
            scenery: !view.showcase && self.settings.mode != 1 && self.settings.debug == 0,
        }
    }

    fn prepare_maps(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &View,
        preview: Option<(f32, [f32; 2])>,
        frustum: &Frustum,
        submission: Submission<
            impl FnOnce(&mut wgpu::CommandEncoder) -> Option<wgpu::SubmissionIndex>,
        >,
    ) -> Frame {
        let craft = self.craft(view.drone);
        let Layers {
            draw_water,
            aircraft,
            scenery,
        } = self.layers(view);
        let Frame {
            mut uniforms,
            jet,
            drifting,
            water_weight,
            reflect_aircraft,
        } = self.prepare_view(view, preview, frustum);
        if view.showcase {
            self.cast_key(encoder, view.drone);
        }
        if scenery
            && draw_water
            && let Some(water) = &self.maps.water
        {
            let course = self.course();
            uniforms.discs = jet.rings(view, course, uniforms.water[0]);
            if self.profile_mask & passes::OMIT_WAKE == 0 {
                water.disturb(queue, view, jet, course, &mut uniforms);
            }
        }
        if scenery && draw_water && self.site.place == Place::Skaret && water_weight >= 0. {
            uniforms.lattice = super::water::Lattice::around(view.eye, uniforms.water[0]);
        }
        queue.write_buffer(&self.maps.uniform, 0, bytemuck::bytes_of(&uniforms));
        if !view.showcase && aircraft {
            let mut shadows = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Airframe silhouette"),
                timestamp_writes: self.stamps(2),
                depth_stencil_attachment: Some(Depth::Shadow.attachment(&self.maps.silhouette)),
                ..Default::default()
            });
            shadows.set_pipeline(&self.cast_sun);
            shadows.set_bind_group(0, &self.caster, &[]);
            craft.draw_silhouette(&mut shadows, 0);
        }
        let force_split = matches!(&submission, Submission::Early(_));
        let submit_maps = match submission {
            Submission::Early(send) => Some(send),
            Submission::Flight(send) => {
                (scenery && self.maps.haze.is_some() && self.profile_mask == passes::FULL)
                    .then_some(send)
            }
            Submission::Together => None,
        };
        let mut integrated = None;
        if !view.showcase
            && self.settings.mode != 1
            && self.profile_mask & passes::SCENERY != 0
            && let Some(haze) = &self.maps.haze
        {
            integrated = haze.render(encoder, &uniforms);
        }
        if scenery
            && draw_water
            && self.settings.reflection != 0
            && self.settings.water_quality >= 2
            && uniforms.immersion[0] == 0.
            && let Some(water) = &self.maps.water
        {
            water.reflect(
                encoder,
                &self.maps.scene,
                self.maps.land.as_ref(),
                view,
                water_weight,
                reflect_aircraft.then_some(craft),
            );
        }

        // Let Metal integrate the air volume while the CPU encodes the
        // main pass. Only the diagnostic splits an unchanged map on purpose.
        if (force_split || integrated.is_some() || water_weight > 0.)
            && let Some(submit) = submit_maps
        {
            let sent = submit(encoder);
            if let (Some(_), Some(publish)) = (sent, integrated) {
                publish();
            }
        }

        Frame {
            uniforms,
            jet,
            drifting,
            water_weight,
            reflect_aircraft,
        }
    }

    fn render<'a>(
        &self,
        queue: &wgpu::Queue,
        encoder: &'a mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        view: &View,
        preview: Option<(f32, [f32; 2])>,
        submission: Submission<
            impl FnOnce(&mut wgpu::CommandEncoder) -> Option<wgpu::SubmissionIndex>,
        >,
    ) -> Option<wgpu::RenderPass<'a>> {
        let mut frustum = view.frustum();
        frustum.extend_detail(self.detail_scale);
        frustum.set_full_detail(self.full_detail);
        let craft = self.craft(view.drone);
        let Layers {
            draw_water,
            aircraft,
            scenery,
        } = self.layers(view);
        let scene = if view.showcase || self.profile_mask & passes::GEOMETRY == 0 {
            None
        } else if self.settings.mode == 1 {
            self.swatch.as_ref()
        } else if self.settings.debug == 7 {
            self.collisions.as_ref()
        } else {
            Some(&self.maps.scene)
        };
        let grass = self
            .cover
            .as_ref()
            .filter(|_| scenery && self.profile_mask & passes::GRASS != 0);
        let mut selected = Selection {
            camera: frustum,
            layers: self.profile_mask,
            full_detail: self.full_detail,
            objects: scene.map(mesh::Geometry::selection),
            grass: grass.map(meadow::Meadow::selection),
        };
        let parallel = matches!(&submission, Submission::Flight(_))
            && selected.objects.as_ref().is_some_and(|s| s.len() >= 2048);
        // This closure always runs on the host. The helper owns no handles
        // and works from the same unoccluded camera as the auxiliary maps.
        let maps = || self.prepare_maps(queue, encoder, view, preview, &frustum, submission);
        let (selected, frame) = if let Some(worker) = self.worker.as_ref().filter(|_| parallel) {
            worker.borrow_mut().run(selected, maps)
        } else {
            let frame = maps();
            selected.collect();
            (selected, frame)
        };
        let Frame {
            uniforms,
            jet,
            drifting,
            water_weight,
            ..
        } = frame;
        let frustum = selected.camera;
        if let Some((scene, objects)) = scene.zip(selected.objects) {
            scene.upload_visible(queue, objects);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Opaque scene"),
            timestamp_writes: self.stamps(0),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.color,
                resolve_target: Some(&self.glow.scene),
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(Depth::Camera.attachment(&self.depth)),
            ..Default::default()
        });
        if let Some((_, [width, height])) = preview {
            pass.set_viewport(0., 0., width, height, 0., 1.);
        }
        // Submit the solid aircraft before any alpha-to-coverage foliage.
        // Leave glass and moving rotor envelopes until the sky is in place.
        let [shell, clear] = &self.aircraft;
        if aircraft && !view.showcase {
            pass.set_bind_group(0, &self.data, &[]);
            craft.draw_layer(&mut pass, shell, view.fpv, false);
        }

        // Geometry, ground and vegetation share one conservative visibility
        // mask. A profiling pass without walls must also omit their coverage.
        let mut foliage_or_glass = None;
        if let Some(scene) = scene {
            pass.set_pipeline(&self.solid);
            let data = if self.settings.mode == 1 {
                self.maps.swatch_data.as_ref().unwrap_or(&self.data)
            } else {
                &self.data
            };
            pass.set_bind_group(0, data, &[]);
            let finishes = self.finishes.as_ref().filter(|_| {
                self.settings.place != Place::Blueprint
                    && self.settings.mode != 1
                    && self.settings.debug != 7
            });
            foliage_or_glass = scene
                .draw_opaque(&mut pass, finishes)
                .map(|tail| (scene, tail));
        }

        // Finish the opaque scenery before foliage starts using alpha to
        // coverage. Metal can then reject hidden samples across the tile.
        let mut wet_edge = None;
        if scenery {
            if self.profile_mask & passes::TERRAIN != 0
                && let Some(land) = &self.maps.land
            {
                pass.set_pipeline(&self.earth);
                pass.set_bind_group(0, &self.data, &[]);
                land.draw(&mut pass, &frustum);
            }
            if draw_water
                && water_weight >= 0.
                && let Some(water) = &self.maps.water
            {
                pass.set_pipeline(&self.ocean);
                pass.set_bind_group(0, &self.data, &[]);
                water.ocean(&mut pass, view.eye, &frustum, &uniforms.lattice);
                if self.settings.water_quality > 0 && uniforms.immersion[0] == 0. {
                    wet_edge = water.runup.as_ref();
                }
            }
        }
        let glass = foliage_or_glass.and_then(|(scene, tail)| {
            scene
                .draw_foliage(&mut pass, tail, &self.foliage, &self.sprigs)
                .map(|range| (scene, range))
        });
        if let Some((cover, plants)) = grass.zip(selected.grass) {
            pass.set_pipeline(&self.grass);
            pass.set_bind_group(0, &self.data, &[]);
            cover.draw(&mut pass, plants);
        }
        if self.profile_mask & passes::SKY != 0 {
            if scenery {
                pass.set_pipeline(&self.hills);
                pass.set_bind_group(0, &self.data, &[]);
                self.maps.terrain.draw(&mut pass);
            }
            pass.set_pipeline(&self.horizon);
            pass.set_bind_group(0, &self.data, &[]);
            pass.draw(0..3, 0..1);
        }
        if aircraft {
            if view.showcase {
                pass.set_pipeline(&self.showcase);
                pass.set_bind_group(0, &self.showcase_data, &[]);
                craft.draw(&mut pass);
            } else {
                pass.set_bind_group(0, &self.data, &[]);
                craft.draw_layer(&mut pass, clear, view.fpv, true);
            }
        }
        // The thin crest writes a sample mask. Keep it after the opaque
        // depth writers, but ahead of transparent spray and glass.
        if let Some(coast) = wet_edge {
            pass.set_bind_group(0, &self.data, &[]);
            coast.draw(&mut pass, &self.runup, view.eye, &frustum);
        }
        let submerged = uniforms.immersion[0] > 0.;
        if scenery
            && draw_water
            && !submerged
            && uniforms.splash[1][3] > 0.
            && uniforms.splash[0][3] < 0.93
        {
            pass.set_pipeline(&self.spray);
            pass.set_bind_group(0, &self.data, &[]);
            let count = if uniforms.rebound[1][3] > 0. {
                super::spray::INSTANCES + super::spray::COLUMN
            } else {
                super::spray::INSTANCES
            };
            pass.draw(0..6, 0..count);
        }
        if drifting {
            self.drift.draw(
                &mut pass,
                queue,
                &self.data,
                view,
                jet,
                (
                    self.course(),
                    self.maps
                        .water
                        .as_ref()
                        .filter(|_| draw_water && (water_weight >= 0. || submerged))
                        .map(|w| (w, submerged)),
                ),
            );
        }
        if let Some((scene, range)) = glass {
            pass.set_bind_group(0, &self.data, &[]);
            scene.draw_panes(&mut pass, range, &self.panes);
        }
        drop(pass);
        if self.profile_mask & passes::OMIT_POST != 0 {
            return None;
        }
        let enabled = !view.showcase && self.settings.debug == 0 && self.settings.bloom > 0.;
        let stamps = if self.profile_mask == passes::FULL {
            self.stamps(6)
        } else {
            None
        };
        Some(self.glow.encode(encoder, target, enabled, stamps))
    }
}
