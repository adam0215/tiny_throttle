//! Close reflections on curved metal and glazing. In FPV the aircraft is
//! behind the eye, so a screen-space trace would have nothing to sample.
//! Store a small distance field in body space instead. One word holds the
//! nearest paint and an upper byte of Manhattan distance in cells.
use super::model::Model;
use crate::world::surfaces::unorm;
use frottle_flight::Drone;
use glam::{Vec3, vec3};

const WIDTH: u32 = 80;
const SIDE: usize = WIDTH as usize;
const DEPTH: usize = SIDE / 2;
const SLICE: usize = SIDE * SIDE;
const CELLS: usize = DEPTH * SLICE;
const CENTER: Vec3 = vec3(SIDE as f32 * 0.5, SIDE as f32 * 0.5, SIDE as f32 * 0.1875);
const STEP: u32 = 1 << 24;

fn address(p: Vec3) -> Option<usize> {
    if p.cmplt(Vec3::ZERO).any() || p.cmpge(vec3(SIDE as f32, SIDE as f32, DEPTH as f32)).any() {
        return None;
    }
    let [x, y, z] = p.as_uvec3().to_array();
    Some(x as usize + y as usize * SIDE + z as usize * SLICE)
}

pub(super) fn texture(device: &wgpu::Device) -> wgpu::TextureView {
    let count = u32::try_from(Drone::ALL.len()).unwrap_or_else(|_| unreachable!());
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("Local airframe reflections"),
            size: crate::world::extent([WIDTH, WIDTH, (WIDTH / 2) * count]),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
}

pub(super) fn upload(
    queue: &wgpu::Queue,
    volume: &wgpu::TextureView,
    drone: Drone,
    model: &Model,
) -> [f32; 3] {
    let index = Drone::ALL
        .iter()
        .position(|&id| id == drone)
        .unwrap_or_else(|| unreachable!());
    let first = u32::try_from(index * DEPTH).unwrap_or_else(|_| unreachable!());
    let mut grid = bake(drone, model);
    // Half the alpha range resolves occupancy continuously across a cell.
    // The upper half encodes a conservative skip in empty space.
    for cell in &mut grid {
        let d = *cell >> 24;
        if d > 0 {
            *cell = (*cell & 0x00ff_ffff) | ((124 + 4 * d).min(255) << 24);
        }
    }
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: volume.texture(),
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: first,
            },
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(&grid),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * WIDTH),
            rows_per_image: Some(WIDTH),
        },
        crate::world::extent([WIDTH, WIDTH, WIDTH / 2]),
    );
    let radius = drone.radius_m();
    [radius, CENTER.x / radius, first as f32]
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "finite subdivision count bounded to 1..=128"
)]
fn bake(drone: Drone, model: &Model) -> Vec<u32> {
    let mut grid = vec![u32::MAX; CELLS];
    let scale = CENTER.x * 0.001 / drone.radius_m();
    for &face in model.indices.as_chunks::<3>().0 {
        let [Some(a), Some(b), Some(c)] = face.map(|id| model.vertices.get(id as usize)) else {
            continue;
        };
        // The rotor envelope and moving blades don't form a solid shell.
        // Keep the motor bells, prop nuts and the two micro frames' guards.
        let [r, g, b_tint, finish] = a.finish;
        if matches!(finish, 3. | -2. | 7.) {
            continue;
        }
        let paint = u32::from_le_bytes([unorm(r), unorm(g), unorm(b_tint), 0]);
        let [p, q, r] = [a, b, c].map(|v| Vec3::from(v.position) * scale + CENTER);
        let edge = p.distance(q).max(p.distance(r)).max(q.distance(r));
        // Bound subdivision even for an oversized live Studio edit.
        let n = (edge * 1.5).ceil().clamp(1., 128.) as u16;
        let du = (q - p) / f32::from(n);
        let dv = (r - p) / f32::from(n);
        for i in 0..=n {
            let row = p + du * f32::from(i);
            for j in 0..=n - i {
                if let Some(cell) = address(row + dv * f32::from(j)).and_then(|i| grid.get_mut(i)) {
                    *cell = (*cell).min(paint);
                }
            }
        }
    }

    // Each sweep admits one direction along each axis. Propagating the
    // colour with distance keeps a dark edge from bleeding into the hull.
    propagate(&mut grid);
    grid.reverse();
    propagate(&mut grid);
    grid.reverse();
    grid
}

fn propagate(grid: &mut [u32]) {
    for i in 0..grid.len() {
        let (before, tail) = grid.split_at_mut(i);
        let Some(cell) = tail.first_mut() else { break };
        for (stride, row) in [(1, i % SIDE), (SIDE, i % SLICE), (SLICE, i)] {
            if row >= stride
                && let Some(&next) = before.get(i - stride)
            {
                *cell = (*cell).min(next.saturating_add(STEP));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reflected_models_keep_the_core_and_four_motor_bells() -> Result<(), &'static str> {
        for &drone in Drone::ALL {
            let grid = bake(drone, &Model::for_drone(drone));
            let distance = |p: Vec3| {
                address(CENTER + p * (CENTER.x / drone.radius_m()))
                    .and_then(|i| grid.get(i))
                    .map(|&v| v >> 24)
                    .ok_or("aircraft volume")
            };
            assert!(distance(Vec3::ZERO)? < 5);
            for motor in drone.motor_centres_m() {
                assert!(distance(motor.into())? <= 2, "{drone:?}");
            }
            assert!(distance(Vec3::new(0.8, 0.8, 0.5) * drone.radius_m())? > 5);
            assert!(grid.iter().all(|&cell| cell != u32::MAX));
        }
        Ok(())
    }
}
