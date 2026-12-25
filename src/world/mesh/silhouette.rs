//! Secondary views share the full model's vertex buffer. Never weld a blade
//! to a motor bell or the transparent canopy to a carbon panel.
use super::model::Model;
use frottle_flight::Drone;
use glam::Vec3;

// Keep the grid in millimetres. Match the reach of sun_space in lighting.wgsl.
fn texel_mm(drone: Drone) -> f32 {
    let relative = (drone.prop_radius_m() / 0.0635).clamp(0.28, 1.);
    560. * relative / 256.
}

fn representatives(drone: Drone, model: &Model) -> Vec<u32> {
    use std::collections::HashMap;
    let scale = 1. / (texel_mm(drone) * 0.53);
    let mut cells = HashMap::with_capacity(model.vertices.len() / 2);
    (0u32..)
        .zip(&model.vertices)
        .map(|(index, v)| {
            let cell = (Vec3::from_array(v.position) * scale).round().as_ivec3();
            let material = v.finish.map(f32::to_bits);
            let rotor = v.rotor.map(f32::to_bits);
            *cells.entry((cell, material, rotor)).or_insert(index)
        })
        .collect()
}

pub(super) fn append(drone: Drone, model: &Model, result: &mut Vec<u32>) {
    let map = representatives(drone, model);
    for &face in model.indices.as_chunks::<3>().0 {
        let [Some(&a), Some(&b), Some(&c)] = face.map(|id| map.get(id as usize)) else {
            unreachable!("validated aircraft mesh");
        };
        if a != b && b != c && c != a {
            result.extend([a, b, c]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secondary_views_stay_within_one_sun_texel_and_keep_rotors_separate()
    -> Result<(), &'static str> {
        for &drone in Drone::ALL {
            let model = Model::for_drone(drone);
            let remap = representatives(drone, &model);
            assert_eq!(model.vertices.len(), remap.len());
            let mut max_error = 0_f32;
            for (p, id) in model.vertices.iter().zip(remap) {
                let q = model
                    .vertices
                    .get(id as usize)
                    .ok_or("Missing representative")?;
                assert_eq!(p.rotor, q.rotor);
                assert_eq!(p.finish, q.finish);
                max_error = max_error.max(Vec3::from_array(p.position).distance(q.position.into()));
            }
            let mut reduced = Vec::new();
            append(drone, &model, &mut reduced);
            eprintln!(
                "{drone:?} · {} of {} triangles · max displacement {max_error:.4} mm",
                reduced.len() / 3,
                model.indices.len() / 3
            );
            assert!(max_error < texel_mm(drone));
            assert!(!reduced.is_empty() && reduced.len() < model.indices.len());
            for [a, b, c] in reduced.as_chunks::<3>().0 {
                assert!(a != b && b != c && c != a);
            }
        }
        Ok(())
    }
}
