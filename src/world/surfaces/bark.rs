//! A tile of furrowed bark. Bent vertical ridges break into smaller plates
//! along a second system of cracks. RG stores the signed height gradient,
//! B the exposed wood and A the depth of the fissures.
use super::{RES, Vec2, noise, vec2};
use std::f32::consts::TAU;

fn fissure(uv: Vec2, x: u32, y: u32) -> f32 {
    let p = (uv + 1.) * vec2(x as f32, y as f32);
    let at = p.floor().as_uvec2();
    let inside = p - p.floor();
    let (mut closest, mut next) = (4_f32, 4_f32);
    for j in 0..3 {
        for i in 0..3 {
            let u = (at.x + i) % x;
            let v = (at.y + j) % y;
            let offset = vec2(noise(u, v), noise(v + 73, u + 91)) * 0.854;
            let ray = vec2(i as f32, j as f32) - 0.5 + offset - inside;
            let r = ray.length_squared();
            next = next.min(closest.max(r));
            closest = closest.min(r);
        }
    }
    (next.sqrt() - closest.sqrt()).min(0.55)
}

fn height(p: Vec2) -> f32 {
    let uv = p / RES as f32;
    let q = uv * TAU;
    let drift = (q.y * 3. + (q.x * 2.).cos()).sin() + 0.32 * (q.y * 7. + q.x * 5.).sin();
    let bend = uv + vec2(drift * 0.012, (q.x * 6. + q.y * 2.).cos() * 0.017);
    let blocks = fissure(bend, 12, 4);
    let splits = fissure(bend, 29, 11);
    let coarse = (blocks * 4.7).min(1.).sqrt();
    let fine = (splits * 6.2).min(1.);
    let grain = (q.x * 87. + drift * 4. + q.y * 2.).cos();
    (0.18 + coarse * 0.61 + fine * 0.21 + grain * 0.044).min(1.)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "saturated bark texture in RGBA8"
)]
pub(super) fn texel(x: u32, y: u32) -> [u8; 4] {
    let p = vec2(x as f32, y as f32) + 0.5;
    let h = height(p);
    let dx = height(p - Vec2::X) - height(p + Vec2::X);
    let dy = height(p - Vec2::Y) - height(p + Vec2::Y);
    let fibre = noise(x + 11, y / 3);
    let light = h * 0.824 + fibre * 0.229 + noise(x, y) * 0.189;
    [0.5 + dx * 0.83, 0.5 + dy * 0.73, light, h].map(|v| (v.clamp(0., 1.) * 255.).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fissures_continue_around_the_trunk() {
        for y in 0..RES {
            let at = vec2(0., y as f32);
            assert!((height(at) - height(at + Vec2::X * RES as f32)).abs() < 0.001);
        }
    }
}
