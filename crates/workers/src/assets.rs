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

mod views;
use std::sync::LazyLock;
pub use views::MeshView;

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
pub struct Part<M = Mesh> {
    pub paint: [f32; 4],
    /// Bounds of both levels. Derive these once on import so instancing and
    /// profile upload share an identical local frame without vertex scans.
    pub center: Triple,
    pub size: Triple,
    pub near: M,
    pub far: M,
}

#[cfg(any(test, feature = "studio"))]
impl Part {
    fn new(paint: [f32; 4], near: Mesh, far: Mesh) -> Self {
        let mut bounds = math::Bounds::default();
        for vertex in near.vertices.iter().chain(&far.vertices) {
            bounds.extend(vertex.point);
        }
        Self::with_bounds(paint, near, far, bounds)
    }
}

impl<M> Part<M> {
    fn with_bounds(paint: [f32; 4], near: M, far: M, bounds: math::Bounds) -> Self {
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
pub struct Pack<M = Mesh> {
    pub size: Triple,
    pub parts: Vec<Part<M>>,
    pub proxies: Vec<Proxy>,
}

/// Keep the catalogue's bounds and contacts. The three levels of geometry
/// remain in the executable even when switching between worlds.
pub type Embedded = LazyLock<Pack<MeshView<'static>>>;

impl Pack<MeshView<'_>> {
    pub fn outline_error_m(&self) -> f32 {
        self.outline(|mesh, d| {
            mesh.vertices()
                .map(|v| dot(v.point, d))
                .fold(f32::NEG_INFINITY, f32::max)
        })
    }
}

impl Pack {
    /// Borrow the validated meshes in a compiled pack for scene preparation.
    pub fn view(bytes: &[u8]) -> Result<Pack<MeshView<'_>>, &'static str> {
        Pack::read(bytes)
    }

    /// Materialise an editable pack for Studio's authoring tools.
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        Self::read(bytes)
    }

    pub fn outline_error_m(&self) -> f32 {
        self.outline(support)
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
}

impl<M> Pack<M> {
    // Sample the same face, edge and corner directions as the simplifier.
    fn outline(&self, support: impl Fn(&M, Triple) -> f32) -> f32 {
        self.parts
            .iter()
            .map(|part| {
                directions()
                    .map(|d| (support(&part.near, d) - support(&part.far, d)).abs())
                    .fold(0., f32::max)
            })
            .fold(0., f32::max)
    }

    pub fn distance_meshes<'a>(&self, bytes: &'a [u8]) -> Result<Vec<Option<M>>, &'static str>
    where
        M: From<MeshView<'a>>,
    {
        let mut data = Reader(bytes);
        let mut result = Vec::with_capacity(self.parts.len());
        for _ in &self.parts {
            result.push(match data.bytes::<1>()? {
                [0] => None,
                [1] => Some(data.mesh(self.size, &mut math::Bounds::default())?.into()),
                _ => return Err(INVALID),
            });
        }
        if !data.0.is_empty() {
            return Err(INVALID);
        }
        Ok(result)
    }

    fn read<'a>(bytes: &'a [u8]) -> Result<Self, &'static str>
    where
        M: From<MeshView<'a>>,
    {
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
            let mut bounds = math::Bounds::default();
            let near = data.mesh(size, &mut bounds)?;
            let far = data.mesh(size, &mut bounds)?;
            model
                .parts
                .push(Part::with_bounds(paint, near.into(), far.into(), bounds));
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

impl<'a> Reader<'a> {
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
        unit_normal(v).then_some(v).ok_or(INVALID)
    }

    fn records<const N: usize, const W: usize>(
        &mut self,
        count: usize,
    ) -> Result<&'a [[[u8; W]; N]], &'static str> {
        // Counts are capped before we take the two fixed-width tables.
        let (records, rest) = self.0.split_at_checked(count * N * W).ok_or(INVALID)?;
        self.0 = rest;
        Ok(records.as_chunks::<W>().0.as_chunks::<N>().0)
    }

    fn mesh(
        &mut self,
        size: Triple,
        bounds: &mut math::Bounds,
    ) -> Result<MeshView<'a>, &'static str> {
        let nv = self.count(usize::from(u16::MAX))?;
        let nt = self.count(1_048_576)?;
        if nv < 3 || nt == 0 {
            return Err(INVALID);
        }
        let mesh = MeshView {
            vertices: self.records(nv)?,
            triangles: self.records(nt)?,
        };
        for v in mesh.vertices() {
            if !v
                .point
                .into_iter()
                .zip(size)
                .all(|(x, w)| x.abs() <= w * 0.5 + 0.0001)
                || !unit_normal(v.normal)
                || !(0.0..=1.0).contains(&v.ambient)
            {
                return Err(INVALID);
            }
            bounds.extend(v.point);
        }
        for ids @ [a, b, c] in mesh.triangles() {
            if a == b || a == c || b == c || ids.into_iter().any(|id| usize::from(id) >= nv) {
                return Err(INVALID);
            }
        }
        Ok(mesh)
    }
}

fn unit_normal(v: Triple) -> bool {
    (dot(v, v) - 1.).abs() < 0.00001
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
