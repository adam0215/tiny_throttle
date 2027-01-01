//! Spend a second, smaller shadow texture only on the busiest sun-space
//! cells. Bake full occluders into each crop, including objects outside the
//! receiver's world-space neighbourhood. This runs once per scene or sun edit.
use super::{Depth, Uniforms, lighting::Maps, pipeline, texture};
use glam::{Mat4, Vec3, Vec4};
use wgpu::{util::DeviceExt, *};

// Keep in step with the address transform in penumbra.wgsl.
const GRID: u32 = 16;
const ROW: u32 = 3;
const CROP: f32 = 0.88;

fn priority(light: Mat4, interest: &[Vec4]) -> [(u32, f32); 256] {
    let mut ranked = std::array::from_fn(|i| (u32::try_from(i).unwrap_or_default(), 0f32));
    for &feature in interest {
        let p = light * feature.truncate().extend(1.);
        if p.x.abs() >= 1. || p.y.abs() >= 1. {
            continue;
        }
        let xy = glam::Vec2::new(p.x, -p.y) * 0.5 + 0.5;
        let cell = (xy * GRID as f32).as_uvec2();
        if let Some((_, score)) = ranked.get_mut((cell.x + cell.y * GRID) as usize) {
            *score += feature.w;
        }
    }
    ranked.sort_unstable_by(|(a, x), (b, y)| y.total_cmp(x).then(a.cmp(b)));
    ranked
}

/// Move the cell centre to NDC zero, keeping the global depth coefficients.
/// A guard band around each crop contains the complete PCF footprint.
fn crop(light: Mat4, cell: u32) -> Mat4 {
    let x = (cell % GRID) as f32;
    let y = (cell / GRID) as f32;
    let offset = Vec3::new(GRID as f32 - 2. * x - 1., 2. * y + 1. - GRID as f32, 0.) * CROP;
    let k = GRID as f32 * CROP;
    Mat4::from_translation(offset) * Mat4::from_scale(Vec3::new(k, k, 1.)) * light
}

pub(super) struct Detail {
    pub atlas: TextureView,
    pub table: Buffer,
}

pub(super) fn bake(
    device: &Device,
    queue: &Queue,
    maps: &Maps,
    lights: Uniforms,
    interest: &[Vec4],
    high: bool,
) -> (TextureView, Detail) {
    let size = if high { 768 } else { 384 };
    let atlas = texture(
        device,
        size * ROW,
        size * ROW,
        TextureFormat::Depth32Float,
        1,
        TextureUsages::TEXTURE_BINDING,
    );
    let edge = device
        .limits()
        .max_texture_dimension_2d
        .min(if high { 4096 } else { 2048 });
    let global = texture(
        device,
        edge,
        edge,
        TextureFormat::Depth32Float,
        1,
        TextureUsages::TEXTURE_BINDING,
    );
    let shadow = pipeline(device, &maps.shader, "shadow", None, None);
    let ground = maps.land.as_ref().map(|land| {
        (
            land,
            pipeline(device, &maps.shader, "hill_shadow", None, None),
        )
    });
    let draw = |pass: &mut RenderPass<'_>, uniform: &Buffer, projection: Mat4, coarse: bool| {
        let bind = |p: &RenderPipeline| {
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("Sun projection"),
                layout: &p.get_bind_group_layout(0),
                entries: &[BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                }],
            })
        };
        pass.set_pipeline(&shadow);
        pass.set_bind_group(0, &bind(&shadow), &[]);
        if coarse {
            maps.scene.draw_coarse(pass);
        } else {
            maps.scene.draw_shadow(pass);
        }
        // A ridge outside a cropped footprint can still cast into it. Use
        // the light frustum and the same terrain triangles in both atlases.
        if let Some((land, p)) = &ground {
            pass.set_pipeline(p);
            pass.set_bind_group(0, &bind(p), &[]);
            land.shadow(pass, projection);
        }
    };
    let mut table = [0u32; 256];
    let light = Mat4::from_cols_array(&lights.light);
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Global shadow atlas"),
            depth_stencil_attachment: Some(Depth::Shadow.attachment(&global)),
            ..Default::default()
        });
        draw(&mut pass, &maps.uniform, light, !high);
    }
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Detail shadow atlas"),
            depth_stencil_attachment: Some(Depth::Shadow.attachment(&atlas)),
            ..Default::default()
        });
        for (slot, (cell, score)) in (0..ROW * ROW).zip(priority(light, interest)) {
            if score <= 0. {
                break;
            }
            if let Some(index) = table.get_mut(cell as usize) {
                *index = slot + 1;
            }
            let local = crop(light, cell);
            let projection = Uniforms {
                light: local.to_cols_array(),
                ..lights
            };
            let buffer = device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Cropped sun projection"),
                usage: BufferUsages::UNIFORM,
                contents: bytemuck::bytes_of(&projection),
            });
            let left = slot % ROW * size;
            let top = slot / ROW * size;
            pass.set_viewport(left as f32, top as f32, size as f32, size as f32, 0., 1.);
            pass.set_scissor_rect(left, top, size, size);
            draw(&mut pass, &buffer, local, false);
        }
    }
    queue.submit([encoder.finish()]);
    let table = device.create_buffer_init(&util::BufferInitDescriptor {
        label: Some("Sun detail addresses"),
        usage: BufferUsages::UNIFORM,
        contents: bytemuck::cast_slice(&table),
    });
    (global, Detail { atlas, table })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytemuck::Zeroable;

    #[test]
    fn a_metre_in_sun_space_keeps_its_size_across_worlds() {
        for place in crate::world::Place::ALL {
            let settings = place.lighting();
            let mut lights = Uniforms::zeroed();
            lights.set_sun(settings);
            let projection = Mat4::from_cols_array(&lights.light);
            let sun = settings.sun();
            // The moving silhouette reuses these signed atlas axes in
            // sun_space. Its projection must preserve both orientation and scale.
            let side = Vec3::Z.cross(sun).normalize();
            let up = sun.cross(side);
            let [u, v, depth, _] = lights.shadow_scale;
            let unit = projection.transform_vector3(side - up + sun);
            assert!((unit.x / (2. * u) - 1.).abs() < 1e-5);
            assert!((unit.y / (2. * v) + 1.).abs() < 1e-5);
            assert!((unit.z * depth + 1.).abs() < 1e-5);
        }
    }

    #[test]
    fn every_crop_preserves_depth_and_has_a_filter_guard_band() {
        for i in 0..GRID * GRID {
            let center = Vec3::new(
                2. * ((i % GRID) as f32 + 0.5) / GRID as f32 - 1.,
                1. - 2. * ((i / GRID) as f32 + 0.5) / GRID as f32,
                0.64,
            );
            let local = crop(Mat4::IDENTITY, i);
            let origin = local.transform_point3(center);
            assert!(origin.abs_diff_eq(Vec3::Z * 0.64, 1e-5));
            let corner = local.transform_point3(center + (Vec3::X + Vec3::Y) / GRID as f32);
            assert!((corner.x - CROP).abs() < 1e-5 && (corner.y - CROP).abs() < 1e-5);
            assert!((1. - corner.y) * 92. / (GRID as f32 * CROP) > 0.48);
        }
    }

    #[test]
    fn sun_projection_changes_the_selected_shadow_tiles() {
        let interest = [Vec4::new(0.43, 0.88, 0., 4.), Vec4::new(-0.2, 0.2, 0., 1.)];
        let a = priority(Mat4::IDENTITY, &interest);
        let b = priority(Mat4::from_rotation_z(std::f32::consts::PI), &interest);
        assert_eq!(a.first(), Some(&(11, 4.)));
        assert_eq!(b.first(), Some(&(244, 4.)));
    }

    #[test]
    fn yard_crops_cover_the_hook_and_the_two_ends_of_the_tug() {
        use crate::world::{Place, TimeOfDay, bake_data::shadow_features, blueprint::Scene};

        let place = Place::Varvet;
        let surfaces = Scene::at(place).batch.surfaces().collect::<Vec<_>>();
        let features = shadow_features(&surfaces, place);
        let mut lights = Uniforms::zeroed();
        for hour in [
            TimeOfDay::AFTERNOON,
            TimeOfDay::new(16.75).unwrap_or(TimeOfDay::AFTERNOON),
        ] {
            lights.set_sun(place.lighting().at_time(hour));
            let m = Mat4::from_cols_array(&lights.light);
            let chosen = priority(m, &features);
            for p in [
                Vec3::new(-17., 30., 12.),
                Vec3::new(-48., -85., 1.),
                Vec3::new(-41., -85., 1.),
            ] {
                assert!(
                    chosen.iter().take((ROW * ROW) as usize).any(|&(cell, _)| {
                        let local = crop(m, cell).transform_point3(p).abs();
                        local.x.max(local.y) <= CROP
                    }),
                    "missing shadow detail at {p:?} at {hour:?}"
                );
            }
        }
    }
}
