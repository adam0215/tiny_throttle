//! One continuous, indexed mesh. The first ring follows the physical map
//! exactly. Later bands cover progressively larger areas with fewer samples.
use super::{
    Place, Uniforms,
    region::{Region, hash},
};
use glam::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

#[derive(Default)]
pub(super) struct Mesh {
    pub vertices: Vec<[f32; 8]>,
    pub indices: Vec<u32>,
    pub ground: u32,
}

#[derive(Clone, Copy)]
struct Station {
    id: u32,
    at: Vec3,
    density: f32,
}

struct Stand {
    root: Vec3,
    seed: u32,
}

fn point(k: u16, n: u16, r: f32) -> Vec2 {
    let edge = f32::from(k % n) / f32::from(n) * 2. - 1.;
    r * match (k / n) % 4 {
        0 => vec2(1., edge),
        1 => vec2(-edge, 1.),
        2 => vec2(-1., -edge),
        _ => vec2(edge, -1.),
    }
}

impl Mesh {
    fn push(&mut self, p: Vec3, c: Vec3, uv: Vec2) -> u32 {
        let id =
            u32::try_from(self.vertices.len()).unwrap_or_else(|_| unreachable!("finite horizon"));
        self.vertices
            .push([p.x, p.y, p.z, c.x, c.y, c.z, uv.x, uv.y]);
        id
    }

    fn ring(&mut self, region: &Region, edge: f32, width: u16, seed: u32) -> Vec<Station> {
        let radius = region.rim + edge;
        let jitter = edge.min(radius * 2. / f32::from(width)) * 0.16;
        (0..=4 * width)
            .map(|k| {
                let hash_id = seed + u32::from(k % (width * 4));
                let displacement = vec2(hash(hash_id), hash(hash_id + 913)) - 0.5;
                let pos = point(k, width, radius) + displacement * (jitter * 2.);
                let soil = region.sample(pos);
                let at = pos.extend(soil.altitude);
                let light = if at.z < -0.75 {
                    vec3(0.027, 0.038, 0.032)
                } else {
                    region.light(pos, &soil)
                };
                Station {
                    id: self.push(at, light, Vec2::ZERO),
                    at,
                    density: soil.wood,
                }
            })
            .collect()
    }

    fn patch(&mut self, plants: &mut Vec<Stand>, a: Station, b: Station, c: Station) {
        if a.at.z.max(b.at.z).max(c.at.z) < -0.1 {
            return;
        }
        self.indices.extend([a.id, b.id, c.id]);
        let density = (a.density + b.density + c.density) / 3.;
        if density < 0.24 || a.at.z.min(b.at.z).min(c.at.z) < 1. {
            return;
        }
        let u = b.at - a.at;
        let v = c.at - a.at;
        let normal = u.cross(v);
        let range = a.at.truncate().length_squared();
        if normal.z.abs() < normal.length() * 0.72 || range > 1800. * 1800. {
            return;
        }
        let seed = a.id.wrapping_mul(47) ^ b.id.wrapping_mul(731) ^ c.id;
        // Projected area sets density. Each crown is rooted on the actual
        // triangle, not on a second lookup of the continuous hills beneath it.
        let rate = normal.z.abs() * 0.5 * density / (42. + range * 0.0012);
        for i in 0..4 {
            let seed = seed + 17 * i;
            if rate < i as f32 + hash(seed) {
                break;
            }
            let bary = vec2(hash(seed + 1), hash(seed + 2));
            let q = if bary.x + bary.y > 1. {
                1. - bary
            } else {
                bary
            };
            plants.push(Stand {
                root: a.at + u * q.x + v * q.y,
                seed,
            });
        }
    }

    fn band(&mut self, plants: &mut Vec<Stand>, inner: &[Station], outer: &[Station]) {
        let ratio = (inner.len() - 1) / (outer.len() - 1);
        let half = ratio / 2;
        for (i, &[a, b]) in outer.array_windows().enumerate() {
            let chain = inner
                .get(i * ratio..=i * ratio + ratio)
                .unwrap_or_else(|| unreachable!("integer subdivision"));
            for (j, &[p, q]) in chain.array_windows().enumerate() {
                self.patch(plants, p, q, if j < half { a } else { b });
            }
            if let Some(&pivot) = chain.get(half) {
                self.patch(plants, a, b, pivot);
            }
        }
    }

    fn crown(&mut self, region: &Region, stand: Stand) {
        let Stand { root, seed } = stand;
        let value = |k: u32| hash(seed + k);
        let birch = value(6) > 0.72;
        let height = (6.2 + value(3) * 9.1)
            * if region.place == Place::Appelbacken {
                1.09
            } else {
                0.83
            };
        let radius = height * (0.25 + 0.12 * value(4) + if birch { 0.21 } else { 0. });
        let green = vec3(0.028, 0.059, 0.035)
            .lerp(vec3(0.13, 0.145, 0.044), if birch { value(5) } else { 0. });
        let tint = green * (0.73 + value(7) * 0.63);
        let slant = vec3(-0.064 + 0.13 * value(8), 0.072 - 0.145 * value(9), 1.) * height;
        let sky = region.ambient(Vec3::Z);
        let base = root - Vec3::Z;
        let tip = root + slant;
        let angle = value(11) * TAU;
        let pattern = if birch { 10. } else { 9. };
        // The two cuts share a trunk, and stay fixed when the camera rolls.
        // Integer U selects the layer. Fractional UVs address its mip chain.
        let left = pattern + 0.001;
        let right = pattern + 0.999;
        let root_id = self.push(base, tint * sky * 0.32, vec2(pattern + 0.5, 0.));
        let axis = Vec2::from_angle(angle);
        for direction in [axis, axis.perp()] {
            let axis = direction.extend(0.);
            let offset = axis * radius;
            let sun = axis.dot(region.sun);
            let edge = |side: f32| tint * (sky * 0.94 + region.key * (0.52 + side * 0.39 * sun));
            let a = self.push(base - offset, tint * sky * 0.31, vec2(left, 0.));
            let b = self.push(tip - offset, edge(-1.), vec2(left, 1.));
            let c = self.push(tip + offset, edge(1.), vec2(right, 1.));
            let d = self.push(base + offset, tint * sky * 0.31, vec2(right, 0.));
            self.indices
                .extend([root_id, a, b, root_id, b, c, root_id, c, d]);
        }
    }

    pub(super) fn new(place: Place, lighting: Uniforms) -> Self {
        let region = Region::new(place, lighting);
        let full_edge = matches!(place, Place::Appelbacken | Place::Solgapet);
        let mut mesh = Self::default();
        let mut plants = Vec::new();
        let mut ring = mesh.ring(&region, 0., if full_edge { 512 } else { 128 }, 0);
        for (index, edge) in [
            9., 19., 30., 43., 58., 74., 93., 115., 140., 169., 202., 240., 284., 335., 394., 462.,
            541., 632., 737., 859., 1000., 1162., 1350., 1567., 1817., 2106., 2440., 2825., 3270.,
        ]
        .into_iter()
        .enumerate()
        {
            let width = if edge >= 734. || (full_edge && edge >= 58.) {
                64
            } else {
                128
            };
            let seed = 2000 + u32::try_from(index).unwrap_or_default() * 8329;
            let next = mesh.ring(&region, edge, width, seed);
            mesh.band(&mut plants, &ring, &next);
            ring = next;
        }
        mesh.ground = u32::try_from(mesh.indices.len()).unwrap_or_default();
        for stand in plants {
            mesh.crown(&region, stand);
        }
        mesh
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytemuck::Zeroable;

    fn mesh(place: Place) -> Mesh {
        let s = place.lighting();
        let mut u = Uniforms::zeroed();
        u.set_sun(s);
        u.tune(s);
        Mesh::new(place, u)
    }

    #[test]
    fn full_rings_match_every_physical_grid_vertex() {
        for p in [Place::Appelbacken, Place::Solgapet] {
            let terrain = mesh(p);
            for (i, &[x, y, z, ..]) in (0..=2048u16).zip(&terrain.vertices) {
                assert_eq!(vec2(x, y), point(i, 512, 256. * p.pitch()));
                assert_eq!(z, p.ground(x, y));
            }
        }
    }

    fn on_face(root: Vec3, [a, b, c]: [Vec3; 3]) -> bool {
        let u = b - a;
        let v = c - a;
        let p = root - a;
        let area = u.truncate().perp_dot(v.truncate());
        if area.abs() < 0.01 {
            return false;
        }
        let x = p.truncate().perp_dot(v.truncate()) / area;
        let y = u.truncate().perp_dot(p.truncate()) / area;
        x >= -0.0001 && y >= -0.0001 && x + y <= 1.0001 && (p.z - u.z * x - v.z * y).abs() < 0.002
    }

    #[test]
    fn rooted_canopies_and_low_relief_stay_outside_the_course() -> Result<(), &'static str> {
        for place in [Place::Appelbacken, Place::Varvet, Place::Skaret] {
            let terrain = mesh(place);
            let margin = if place == Place::Appelbacken {
                512.
            } else {
                256.
            };
            assert!(terrain.vertices.iter().all(|&[x, y, z, r, g, b, ..]| {
                x.abs().max(y.abs()) >= margin && (-6.0..161.).contains(&z) && r.min(g).min(b) >= 0.
            }));
            assert!(
                terrain
                    .indices
                    .iter()
                    .all(|&id| (id as usize) < terrain.vertices.len())
            );
            let (soil, stands) = terrain.indices.split_at(terrain.ground as usize);
            let get = |i: u32| {
                let [x, y, z, ..] = terrain
                    .vertices
                    .get(i as usize)
                    .copied()
                    .unwrap_or_default();
                vec3(x, y, z)
            };
            let trees = stands.as_chunks::<18>().0;
            println!(
                "{}: {} horizon vertices, {} triangles, {} crown groups",
                place.name(),
                terrain.vertices.len(),
                terrain.indices.len() / 3,
                trees.len()
            );
            assert!(!trees.is_empty());
            for crown in trees.iter().step_by(67) {
                let root = get(*crown.first().ok_or("missing crown base")?) + Vec3::Z;
                assert!(
                    soil.as_chunks::<3>()
                        .0
                        .iter()
                        .any(|ids| on_face(root, ids.map(get))),
                    "{place:?} tree at {root:?}"
                );
            }
        }
        Ok(())
    }
}
