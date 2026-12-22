//! Spend a second, smaller shadow texture only on the busiest sun-space
//! cells. Bake full occluders into each crop, including objects outside the
//! receiver's world-space neighbourhood. This runs once per scene or sun edit.
use super::{Depth, Geometry, Uniforms, pipeline, texture};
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
    shader: &ShaderModule,
    geometry: &Geometry,
    lights: Uniforms,
    interest: &[Vec4],
    high: bool,
) -> Detail {
    let size = if high { 768 } else { 384 };
    let atlas = texture(
        device,
        size * ROW,
        size * ROW,
        TextureFormat::Depth32Float,
        1,
        TextureUsages::TEXTURE_BINDING,
    );
    let shadow = pipeline(device, shader, "shadow", None, None);
    let layout = shadow.get_bind_group_layout(0);
    let mut table = [0u32; 256];
    let light = Mat4::from_cols_array(&lights.light);
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Detail shadow atlas"),
            depth_stencil_attachment: Some(Depth::Shadow.attachment(&atlas)),
            ..Default::default()
        });
        pass.set_pipeline(&shadow);
        for (slot, (cell, score)) in (0..ROW * ROW).zip(priority(light, interest)) {
            if score <= 0. {
                break;
            }
            if let Some(index) = table.get_mut(cell as usize) {
                *index = slot + 1;
            }
            let projection = Uniforms {
                light: crop(light, cell).to_cols_array(),
                ..lights
            };
            let buffer = device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Cropped sun projection"),
                usage: BufferUsages::UNIFORM,
                contents: bytemuck::bytes_of(&projection),
            });
            let bind = device.create_bind_group(&BindGroupDescriptor {
                label: Some("Detail projection"),
                layout: &layout,
                entries: &[BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            });
            let left = slot % ROW * size;
            let top = slot / ROW * size;
            pass.set_viewport(left as f32, top as f32, size as f32, size as f32, 0., 1.);
            pass.set_scissor_rect(left, top, size, size);
            pass.set_bind_group(0, &bind, &[]);
            geometry.draw(&mut pass);
        }
    }
    queue.submit([encoder.finish()]);
    let table = device.create_buffer_init(&util::BufferInitDescriptor {
        label: Some("Sun detail addresses"),
        usage: BufferUsages::UNIFORM,
        contents: bytemuck::cast_slice(&table),
    });
    Detail { atlas, table }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
