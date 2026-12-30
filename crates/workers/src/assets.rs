//! Static scenery meshes. The flight path only decodes validated, little-endian
//! packets during scene preparation. The source importer belongs to Studio.
#[cfg(feature = "studio")]
mod compile;
#[cfg(feature = "studio")]
mod simplify;
#[cfg(feature = "studio")]
pub use compile::compile;
#[cfg(feature = "native")]
mod manifest;
#[cfg(feature = "native")]
pub use manifest::{Manifest, sha256};

use std::sync::LazyLock;

pub type Triple = [f32; 3];
pub type Triangle = [u16; 3];

const FORMAT: &[u8] = b"FMP1";
const MAX_PARTS: usize = 128;
const MAX_SHAPES: usize = 512;
const MAX_BYTES: usize = 64 * 1024 * 1024;
const INVALID: &str = "Invalid scenery model";
const OVERSIZE: &str = "Scenery model exceeds the per-pack limit";

/// Positions are centred on the model bounds in metres. The baked normal
/// contains the contribution of the full-resolution mesh at both LODs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub point: Triple,
    pub normal: Triple,
    pub ambient: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub triangles: Vec<Triangle>,
}

#[derive(Debug, PartialEq)]
pub struct Part {
    pub paint: [f32; 4],
    /// Bounds of both levels. Derive these once on import so instancing and
    /// profile upload share an identical local frame without vertex scans.
    pub center: Triple,
    pub size: Triple,
    pub near: Mesh,
    pub far: Mesh,
}

impl Part {
    fn new(paint: [f32; 4], near: Mesh, far: Mesh) -> Self {
        let mut bounds = math::Bounds::default();
        for vertex in near.vertices.iter().chain(&far.vertices) {
            bounds.extend(vertex.point);
        }
        // A millimetre-thin stencil can sit several metres from zero.
        // Enclose both ends using the centre rounded to the GPU precision.
        let center = bounds.center();
        let mut size = bounds.size();
        let lo = math::sub(center, bounds.min);
        let hi = math::sub(bounds.max, center);
        for ((extent, a), b) in size.iter_mut().zip(lo).zip(hi) {
            *extent = extent.max(2. * a.max(b));
        }
        Self {
            paint,
            center,
            size,
            near,
            far,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Proxy {
    pub center: Triple,
    pub size: Triple,
    /// Orthogonal, right-handed axes. Local +Z follows a cylinder's shaft.
    pub axes: [Triple; 3],
    pub round: bool,
}

#[derive(Debug, PartialEq)]
pub struct Pack {
    pub size: Triple,
    pub parts: Vec<Part>,
    pub proxies: Vec<Proxy>,
}

/// Decode one catalog entry on first placement. Each subsequent instance
/// reuses the same immutable vertices, LODs, bounds and contact shapes.
pub type Embedded = LazyLock<Pack>;

impl Pack {
    /// Largest change in any material silhouette, sampled along the same
    /// face, edge and corner directions as the offline simplifier.
    pub fn outline_error_m(&self) -> f32 {
        self.parts
            .iter()
            .map(|part| {
                directions()
                    .map(|d| (support(&part.near, d) - support(&part.far, d)).abs())
                    .fold(0., f32::max)
            })
            .fold(0., f32::max)
    }

    /// Optional third profiles. Zero entries share the second profile's GPU range.
    /// Keep the original bounds, collision proxies and Studio export format.
    #[cfg(feature = "studio")]
    pub fn bake_distance(&self) -> Result<Vec<u8>, String> {
        self.bake_distance_with(None)
    }

    /// An authored horizon may replace automatic clustering for meshes with
    /// many fine ridges. Only the replacement geometry travels with the model.
    #[cfg(feature = "studio")]
    pub fn bake_distance_with(&self, authored: Option<&Self>) -> Result<Vec<u8>, String> {
        if authored.is_some_and(|p| p.parts.len() != self.parts.len()) {
            return Err("Distance profile must retain every material".into());
        }
        let edge = self.size.into_iter().fold(0., f32::max);
        let mut bytes = Vec::new();
        for (index, part) in self.parts.iter().enumerate() {
            let clustered;
            let mesh = if let Some(replacement) = authored.and_then(|p| p.parts.get(index)) {
                let mesh = &replacement.near;
                let same_paint = part
                    .paint
                    .into_iter()
                    .zip(replacement.paint)
                    .all(|(a, b)| (a - b).abs() <= f32::EPSILON);
                let inside = mesh.vertices.iter().all(|v| {
                    math::sub(v.point, part.center)
                        .into_iter()
                        .zip(part.size)
                        .all(|(p, size)| p.abs() <= 0.5001 * size)
                });
                let outline = directions().all(|d| {
                    let edge_at = support(mesh, d);
                    [&part.near, &part.far]
                        .into_iter()
                        .all(|m| (support(m, d) - edge_at).abs() <= edge / 16.)
                });
                if !same_paint || !inside || !outline {
                    return Err(format!(
                        "Distance material {index} changed finish, bounds or silhouette"
                    ));
                }
                mesh
            } else {
                clustered = simplify::horizon(&part.near, edge)?;
                &clustered
            };
            if !mesh.triangles.is_empty() && mesh.triangles.len() * 5 < part.far.triangles.len() * 4
            {
                bytes.push(1);
                compile::write_mesh(&mut bytes, mesh)?;
            } else {
                bytes.push(0);
            }
        }
        Ok(bytes)
    }

    pub fn distance_meshes(&self, bytes: &[u8]) -> Result<Vec<Option<Mesh>>, &'static str> {
        let mut data = Reader(bytes);
        let mut result = Vec::with_capacity(self.parts.len());
        for _ in &self.parts {
            result.push(match data.bytes::<1>()? {
                [0] => None,
                [1] => Some(data.mesh(self.size)?),
                _ => return Err(INVALID),
            });
        }
        if !data.0.is_empty() {
            return Err(INVALID);
        }
        Ok(result)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() > MAX_BYTES {
            return Err(OVERSIZE);
        }
        let mut data = Reader(bytes.strip_prefix(FORMAT).ok_or(INVALID)?);
        let size = data.extent()?;
        let parts = data.count(MAX_PARTS)?;
        let shapes = data.count(MAX_SHAPES)?;
        if parts == 0 {
            return Err(INVALID);
        }
        let mut model = Self {
            size,
            parts: Vec::with_capacity(parts),
            proxies: Vec::with_capacity(shapes),
        };
        for _ in 0..parts {
            let paint = [data.unit()?, data.unit()?, data.unit()?, data.float()?];
            let finish = paint[3];
            if !(0.0..=29.0).contains(&finish)
                || finish.fract() != 0.
                || (11.0..=14.0).contains(&finish)
            {
                return Err(INVALID);
            }
            model
                .parts
                .push(Part::new(paint, data.mesh(size)?, data.mesh(size)?));
        }
        for _ in 0..shapes {
            let round = data.count(1)? != 0;
            let center = data.point()?;
            let size = data.extent()?;
            let axes = [data.normal()?, data.normal()?, data.normal()?];
            let [x, y, z] = axes;
            if dot(cross(x, y), z) < 0.99999
                || dot(x, y).abs().max(dot(x, z).abs()).max(dot(y, z).abs()) > 0.0001
            {
                return Err(INVALID);
            }
            model.proxies.push(Proxy {
                center,
                size,
                axes,
                round,
            });
        }
        if !data.0.is_empty() {
            return Err(INVALID);
        }
        Ok(model)
    }
}

mod atlas;
pub use atlas::Atlas;

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N], &'static str> {
        let (word, rest) = self.0.split_first_chunk().ok_or(INVALID)?;
        self.0 = rest;
        Ok(*word)
    }

    fn count(&mut self, max: usize) -> Result<usize, &'static str> {
        let count = u32::from_le_bytes(self.bytes()?) as usize;
        (count <= max).then_some(count).ok_or(OVERSIZE)
    }

    fn float(&mut self) -> Result<f32, &'static str> {
        let value = f32::from_le_bytes(self.bytes()?);
        (value.abs() <= 8192.).then_some(value).ok_or(INVALID)
    }

    fn point(&mut self) -> Result<Triple, &'static str> {
        Ok([self.float()?, self.float()?, self.float()?])
    }

    fn unit(&mut self) -> Result<f32, &'static str> {
        let x = self.float()?;
        (0.0..=1.0).contains(&x).then_some(x).ok_or(INVALID)
    }

    fn extent(&mut self) -> Result<Triple, &'static str> {
        let v = self.point()?;
        v.into_iter()
            .all(|d| d >= 0.0001)
            .then_some(v)
            .ok_or(INVALID)
    }

    fn normal(&mut self) -> Result<Triple, &'static str> {
        let v = self.point()?;
        ((dot(v, v) - 1.).abs() < 0.00001)
            .then_some(v)
            .ok_or(INVALID)
    }

    fn mesh(&mut self, bounds: Triple) -> Result<Mesh, &'static str> {
        let nv = self.count(usize::from(u16::MAX))?;
        let nt = self.count(1_048_576)?;
        if nv < 3 || nt == 0 || self.0.len() < 28 * nv + 6 * nt {
            return Err(INVALID);
        }
        let mut vertices = Vec::with_capacity(nv);
        let mut triangles = Vec::with_capacity(nt);
        for _ in 0..nv {
            let point = self.point()?;
            if point
                .into_iter()
                .zip(bounds)
                .any(|(x, w)| x.abs() > w * 0.5 + 0.0001)
            {
                return Err(INVALID);
            }
            vertices.push(Vertex {
                point,
                normal: self.normal()?,
                ambient: self.unit()?,
            });
        }
        for _ in 0..nt {
            let mut ids = [0; 3];
            for index in &mut ids {
                *index = u16::from_le_bytes(self.bytes()?);
                if usize::from(*index) >= nv {
                    return Err(INVALID);
                }
            }
            let [a, b, c] = ids;
            if a == b || a == c || b == c {
                return Err(INVALID);
            }
            triangles.push(ids);
        }
        Ok(Mesh {
            vertices,
            triangles,
        })
    }
}

fn dot([x, y, z]: Triple, [u, v, w]: Triple) -> f32 {
    x * u + y * v + z * w
}

fn directions() -> impl Iterator<Item = Triple> {
    let axes = [-1., 0., 1.];
    axes.into_iter().flat_map(move |x| {
        axes.into_iter()
            .flat_map(move |y| axes.into_iter().filter_map(move |z| math::unit([x, y, z])))
    })
}

fn support(mesh: &Mesh, direction: Triple) -> f32 {
    mesh.vertices
        .iter()
        .map(|v| dot(v.point, direction))
        .fold(f32::NEG_INFINITY, f32::max)
}

fn cross([x, y, z]: Triple, [u, v, w]: Triple) -> Triple {
    [y * w - z * v, z * u - x * w, x * v - y * u]
}

mod math {
    use super::Triple;

    pub(super) fn add([x, y, z]: Triple, [u, v, w]: Triple) -> Triple {
        [x + u, y + v, z + w]
    }

    pub(super) fn sub([x, y, z]: Triple, [u, v, w]: Triple) -> Triple {
        [x - u, y - v, z - w]
    }

    pub(super) fn unit(v: Triple) -> Option<Triple> {
        let length = super::dot(v, v).sqrt();
        (length.is_finite() && length > 1e-12).then(|| v.map(|x| x / length))
    }

    #[derive(Debug)]
    pub(super) struct Bounds {
        pub min: Triple,
        pub max: Triple,
    }

    impl Default for Bounds {
        fn default() -> Self {
            Self {
                min: [f32::INFINITY; 3],
                max: [f32::NEG_INFINITY; 3],
            }
        }
    }

    impl Bounds {
        pub(super) fn extend(&mut self, p: Triple) {
            for ((low, high), x) in self.min.iter_mut().zip(&mut self.max).zip(p) {
                *low = low.min(x);
                *high = high.max(x);
            }
        }

        pub(super) fn size(&self) -> Triple {
            sub(self.max, self.min).map(|d| d.max(0.001))
        }

        pub(super) fn center(&self) -> Triple {
            add(self.max, self.min).map(|x| x * 0.5)
        }
    }
}

#[cfg(test)]
mod tests;
