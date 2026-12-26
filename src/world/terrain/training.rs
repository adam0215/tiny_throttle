//! The original procedural alpine backdrop of the calibration course.
use super::{Place, Uniforms, backdrop::Mesh, region::Region};
use glam::{Vec3, Vec4, vec3};

fn ridge(angle: f32, t: f32, range: f32, peak: f32) -> Vec3 {
    let (y, x) = angle.sin_cos();
    let fold = (angle * 17. + range * 0.52 + t * 3.).sin();
    let crest = 0.56
        + 0.21 * (angle * 5. + range).cos()
        + 0.12 * fold
        + 0.08 * (angle * 43. + t).sin()
        + 0.04 * (angle * 95.).sin();
    let radius = range * (1. + 0.34 * t + 0.04 * fold);
    let z = peak * crest * (1. - (t * 1.6 - 1.).abs()).max(0.);
    vec3(x * radius, y * radius, z)
}

pub(super) fn facets(lights: Uniforms) -> Mesh {
    const N: u16 = 384;
    let sun = Vec4::from_array(lights.sun).truncate();
    let light = Vec4::from_array(lights.key).truncate();
    let ambient = Vec4::from_array(lights.ambient).truncate();
    let mut mesh = Mesh::default();
    let mut triangle = |a: Vec3, b: Vec3, c: Vec3| {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let n = if n.z < 0. { -n } else { n };
        let p = (a + b + c) / 3.;
        let snow = ((p.z - 92.) * 0.032 + n.z * 1.4 - 0.8).clamp(0., 1.);
        let rock = vec3(0.125, 0.154, 0.188).lerp(vec3(0.85, 0.93, 0.99), snow);
        let base = vec3(0.039, 0.091, 0.082).lerp(rock, (p.z / 48.).min(1.));
        let rgb = base * (ambient * vec3(0.57, 0.72, 0.94) + light * 1.5 * n.dot(sun).max(0.));
        for v in [a, b, c] {
            mesh.vertices
                .push([v.x, v.y, v.z, rgb.x, rgb.y, rgb.z, 0., 0.]);
        }
    };
    let angle = |i: u16| f32::from(i % N) * std::f32::consts::TAU / f32::from(N);
    for (range, peak) in [(255., 34.), (490., 112.), (870., 290.)] {
        for i in 0..N {
            for j in 0..8u16 {
                let point = |u, v| ridge(angle(u), f32::from(v) * 0.125, range, peak);
                let a = point(i, j);
                let b = point(i + 1, j);
                let c = point(i + 1, j + 1);
                let d = point(i, j + 1);
                triangle(a, b, c);
                triangle(a, c, d);
            }
        }
    }
    mesh.ground = u32::try_from(mesh.vertices.len()).unwrap_or_default();
    mesh.indices.extend(0..mesh.ground);

    // Keep the calibrated ridgeline and the same stands. Filter each
    // spruce or birch silhouette with the shared distant tree profiles.
    let region = Region::new(Place::Blueprint, lights);
    for i in 0..N * 3 {
        let a = angle(i / 3) + f32::from(i % 3) * 0.00545;
        let t = 0.05 + 0.28 * (f32::from(i) * 1.71).sin().abs();
        let root = ridge(a, t, 255., 34.) - Vec3::Z * 2.;
        mesh.crown(&region, root, u32::from(i) * 157);
    }
    mesh
}

#[cfg(test)]
mod tests {
    #[test]
    fn peaks_and_forests_stay_outside_course() {
        use bytemuck::Zeroable;
        let mesh = super::facets(super::Uniforms::zeroed());
        let points = &mesh.vertices;
        assert!(mesh.indices.len() > mesh.ground as usize);
        assert!(points.iter().any(|v| v[6] > 9.));
        assert!(points.iter().all(|[x, y, ..]| x.hypot(*y) > 220.));
        assert!(points.iter().any(|[_, _, z, ..]| *z > 160.));
    }
}
