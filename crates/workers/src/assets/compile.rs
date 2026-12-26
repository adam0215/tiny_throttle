//! Offline glTF compiler. Parent transforms are composed before conversion
//! from glTF's right-handed Y-up space to the engine's right-handed Z-up.
use super::{
    FORMAT, INVALID, MAX_BYTES, MAX_PARTS, MAX_SHAPES, OVERSIZE, Pack, Proxy, Triple, cross, dot,
    math::{Bounds, add, sub, unit},
    simplify::{self, Corner, Source},
};
use gltf::accessor::{DataType, Dimensions};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    path::{Component, Path},
};

const MAX_FACES: usize = 1_048_576;
const MAX_INPUT: usize = MAX_BYTES * 2;

pub fn compile(input: &Path, output: &Path, audit: Option<&Path>) -> Result<Pack, String> {
    if input == output || audit == Some(input) || audit == Some(output) {
        return Err("Choose distinct source, pack and preview files".into());
    }
    let bytes = read(input, MAX_INPUT)?;
    let parent = input.parent().unwrap_or_else(|| Path::new("."));
    let pack = import(&bytes, parent)?;
    let compiled = encode(&pack)?;
    if Pack::decode(&compiled)? != pack {
        return Err("Could not verify the compiled model".into());
    }
    if let Some(path) = audit {
        fs::write(path, obj(&pack)?).map_err(|e| e.to_string())?;
    }
    fs::write(output, compiled).map_err(|e| e.to_string())?;
    Ok(pack)
}

fn read(path: &Path, budget: usize) -> Result<Vec<u8>, String> {
    let source = fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !source.is_file() || source.len() > budget as u64 {
        return Err(OVERSIZE.into());
    }
    fs::read(path).map_err(|e| e.to_string())
}

fn import(bytes: &[u8], parent: &Path) -> Result<Pack, String> {
    let gltf::Gltf { document, mut blob } =
        gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
    let mut budget = MAX_INPUT;
    let mut buffers = vec![];
    for b in document.buffers() {
        let data = match b.source() {
            gltf::buffer::Source::Bin => blob.take().ok_or("Missing GLB binary chunk")?,
            gltf::buffer::Source::Uri(name) => {
                let relative = Path::new(name);
                if !name.ends_with(".bin")
                    || relative
                        .components()
                        .any(|c| !matches!(c, Component::Normal(_)))
                {
                    return Err("Use GLB or relative .bin files next to the glTF".into());
                }
                let folder = if parent.as_os_str().is_empty() {
                    Path::new(".")
                } else {
                    parent
                };
                let base = folder.canonicalize().map_err(|e| e.to_string())?;
                let file = base
                    .join(relative)
                    .canonicalize()
                    .map_err(|e| e.to_string())?;
                if !file.starts_with(&base) {
                    return Err("glTF buffers must stay within the source directory".into());
                }
                read(&file, budget)?
            }
        };
        budget = budget.checked_sub(data.len()).ok_or(OVERSIZE)?;
        if data.len() < b.length() {
            return Err("Truncated glTF buffer".into());
        }
        buffers.push(data);
    }
    validate(&document)?;
    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next())
        .ok_or("No default scene")?;
    let mut builder = Builder {
        buffers,
        ..Default::default()
    };
    for node in scene.nodes() {
        builder.visit(node, Frame::Z_UP, 0)?;
    }
    builder.finish()
}

// Bound buffer reads before constructing gltf::mesh::Reader, including the
// stride of interleaved Blender exports. Sparse animation data has no static
// representation in this format.
fn validate(document: &gltf::Document) -> Result<(), String> {
    if document.animations().next().is_some() || document.skins().next().is_some() {
        return Err("Export a static scene without animations or armatures".into());
    }
    for view in document.views() {
        if view
            .offset()
            .checked_add(view.length())
            .is_none_or(|end| end > view.buffer().length())
        {
            return Err("Invalid glTF buffer view".into());
        }
    }
    for a in document.accessors() {
        let Some(view) = a.view() else {
            return Err("Expected dense glTF vertex data".into());
        };
        let stride = view.stride().unwrap_or(a.size());
        if a.sparse().is_some()
            || a.count() == 0
            || a.count() > MAX_FACES * 3
            || stride < a.size()
            || (a.count() - 1)
                .checked_mul(stride)
                .and_then(|v| v.checked_add(a.offset()))
                .and_then(|v| v.checked_add(a.size()))
                .is_none_or(|end| end > view.length())
        {
            return Err("Invalid or sparse glTF accessor".into());
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Frame {
    xyz: [Triple; 3],
    origin: Triple,
}

impl Frame {
    const Z_UP: Self = Self {
        xyz: [[1., 0., 0.], [0., 0., 1.], [0., -1., 0.]],
        origin: [0.; 3],
    };

    fn vector(&self, [x, y, z]: Triple) -> Triple {
        let [a, b, c] = self.xyz;
        add(add(a.map(|k| k * x), b.map(|k| k * y)), c.map(|k| k * z))
    }

    fn point(&self, v: Triple) -> Triple {
        add(self.origin, self.vector(v))
    }

    fn local(self, matrix: [[f32; 4]; 4]) -> Result<Self, String> {
        let [a, b, c, [x, y, z, w]] = matrix;
        let child = Self {
            xyz: [a, b, c].map(|[i, j, k, _]| self.vector([i, j, k])),
            origin: self.point([x, y, z]),
        };
        if !child.det().is_finite()
            || child.det().abs() <= 1e-12
            || w != 1.
            || [a, b, c].into_iter().any(|axis| axis[3] != 0.)
        {
            return Err("Singular or non-affine glTF transform".into());
        }
        Ok(child)
    }

    fn det(&self) -> f32 {
        let [x, y, z] = self.xyz;
        dot(cross(x, y), z)
    }

    fn normal(&self, n: Triple) -> Option<Triple> {
        let [x, y, z] = self.xyz;
        let cofactor = Self {
            xyz: [cross(y, z), cross(z, x), cross(x, y)],
            origin: [0.; 3],
        };
        unit(cofactor.vector(n).map(|k| k * self.det().signum()))
    }

    fn proxy(self, bounds: &Bounds, round: bool) -> Result<Proxy, String> {
        let [x, y, z] = self.xyz;
        let [dx, dy, dz] = bounds.size();
        let size = [x, z, y].map(|axis| dot(axis, axis).sqrt());
        let Some(mut right) = unit(x) else {
            return Err(INVALID.into());
        };
        let front = unit(z.map(|v| -v)).ok_or(INVALID)?;
        let up = unit(y).ok_or(INVALID)?;
        if self.det() < 0. {
            right = right.map(|v| -v);
        }
        if dot(cross(right, front), up) < 0.99999 {
            return Err("Apply non-uniform parent scale before exporting collision shapes".into());
        }
        Ok(Proxy {
            center: self.point(bounds.center()),
            size: [dx * size[0], dz * size[1], dy * size[2]],
            axes: [right, front, up],
            round,
        })
    }
}

#[derive(Default)]
struct Builder {
    buffers: Vec<Vec<u8>>,
    visited: BTreeSet<usize>,
    materials: BTreeMap<Option<usize>, Source>,
    proxies: Vec<Proxy>,
    bounds: Bounds,
    count: usize,
}

impl Builder {
    fn visit(&mut self, node: gltf::Node<'_>, parent: Frame, depth: u32) -> Result<(), String> {
        if depth > 64 || !self.visited.insert(node.index()) {
            return Err("Invalid or excessively deep glTF node hierarchy".into());
        }
        let frame = parent.local(node.transform().matrix())?;
        if let Some(mesh) = node.mesh() {
            let name = node.name().or_else(|| mesh.name()).unwrap_or_default();
            let proxy = name.starts_with("COLLIDER_");
            let round = name.starts_with("COLLIDER_cylinder");
            if proxy && !round && !name.starts_with("COLLIDER_box") {
                return Err("Collision nodes use COLLIDER_box or COLLIDER_cylinder".into());
            }
            let mut bounds = Bounds::default();
            for prim in mesh.primitives() {
                if prim.mode() != gltf::mesh::Mode::Triangles
                    || prim.morph_targets().next().is_some()
                {
                    return Err("Export triangulated static meshes".into());
                }
                if prim.attributes().any(|(semantic, a)| {
                    matches!(
                        semantic,
                        gltf::Semantic::Positions | gltf::Semantic::Normals
                    ) && (a.dimensions() != Dimensions::Vec3 || a.data_type() != DataType::F32)
                }) || prim.indices().is_some_and(|a| {
                    a.dimensions() != Dimensions::Scalar
                        || !matches!(a.data_type(), DataType::U8 | DataType::U16 | DataType::U32)
                }) {
                    return Err("Invalid position, normal or index format".into());
                }
                let reader = prim.reader(|b| self.buffers.get(b.index()).map(Vec::as_slice));
                let positions = reader.read_positions().ok_or("Missing glTF positions")?;
                let count = u32::try_from(positions.len()).map_err(|_| OVERSIZE)?;
                let vertices: Vec<_> = positions
                    .map(|p| if proxy { p } else { frame.point(p) })
                    .collect();
                if vertices
                    .iter()
                    .flatten()
                    .any(|x| !x.is_finite() || x.abs() > 8192.)
                {
                    return Err("Non-finite or out-of-bounds glTF position".into());
                }
                let indices: Vec<_> = reader
                    .read_indices()
                    .map(|it| it.into_u32().collect())
                    .unwrap_or_else(|| (0..count).collect());
                let (faces, extra) = indices.as_chunks::<3>();
                self.count += faces.len();
                if !extra.is_empty() || self.count > MAX_FACES || self.materials.len() > MAX_PARTS {
                    return Err("Invalid or excessive triangle count".into());
                }
                // Separate primitives can share a POSITION accessor. Only
                // referenced vertices define the local collider and the
                // assembled mesh bounds used for placement and LOD scale.
                if proxy {
                    for &id in &indices {
                        let p = vertices
                            .get(id as usize)
                            .ok_or("Index outside proxy buffer")?;
                        bounds.extend(*p);
                    }
                    continue;
                }
                let normals = reader
                    .read_normals()
                    .map(|ns| {
                        ns.map(|n| frame.normal(n).ok_or("Invalid glTF normal"))
                            .collect::<Result<Vec<_>, _>>()
                    })
                    .transpose()?;
                if normals
                    .as_ref()
                    .is_some_and(|ns| ns.len() != vertices.len())
                {
                    return Err("Mismatched normal count".into());
                }
                let paint = material(prim.material())?;
                let source = self
                    .materials
                    .entry(prim.material().index())
                    .or_insert_with(|| Source {
                        paint,
                        faces: Vec::new(),
                    });
                for &face in faces {
                    let [a, b, c] = face;
                    let ids = if frame.det() < 0. {
                        [a, c, b]
                    } else {
                        [a, b, c]
                    };
                    let [Some(a), Some(b), Some(c)] =
                        ids.map(|id| vertices.get(id as usize).copied())
                    else {
                        return Err("Index outside vertex buffer".into());
                    };
                    let Some(flat) = unit(cross(sub(b, a), sub(c, a))) else {
                        continue;
                    };
                    for p in [a, b, c] {
                        self.bounds.extend(p);
                    }
                    let mut triangle = [Corner { p: a, n: flat }; 3];
                    for ((corner, id), p) in triangle.iter_mut().zip(ids).zip([a, b, c]) {
                        corner.p = p;
                        if let Some(n) = normals.as_ref().and_then(|ns| ns.get(id as usize)) {
                            corner.n = *n;
                        }
                    }
                    source.faces.push(triangle);
                }
            }
            if proxy {
                self.proxies.push(frame.proxy(&bounds, round)?);
                if self.proxies.len() > MAX_SHAPES {
                    return Err(OVERSIZE.into());
                }
            }
        }
        for child in node.children() {
            self.visit(child, frame, depth + 1)?;
        }
        Ok(())
    }

    fn finish(mut self) -> Result<Pack, String> {
        if self.materials.is_empty() {
            return Err("Scene contains no renderable meshes".into());
        }
        let size = self.bounds.size();
        let pivot = self.bounds.center();
        let mut source: Vec<_> = self.materials.into_values().collect();
        for corner in source
            .iter_mut()
            .flat_map(|group| &mut group.faces)
            .flatten()
        {
            corner.p = sub(corner.p, pivot);
        }
        for shape in &mut self.proxies {
            shape.center = sub(shape.center, pivot);
        }
        let parts = simplify::build(&source, size)?;
        Ok(Pack {
            size,
            parts,
            proxies: self.proxies,
        })
    }
}

fn material(m: gltf::Material<'_>) -> Result<[f32; 4], String> {
    let metallic = m.pbr_metallic_roughness();
    let [r, g, b, _] = metallic.base_color_factor();
    if metallic.base_color_texture().is_some()
        || metallic.metallic_roughness_texture().is_some()
        || m.normal_texture().is_some()
        || m.emissive_texture().is_some()
        || m.occlusion_texture().is_some()
    {
        return Err(
            "Scenery uses procedural finishes. Use material colors without image textures".into(),
        );
    }
    let linear = [r, g, b];
    if !linear.into_iter().all(|v| (0.0..=1.0).contains(&v)) {
        return Err("Invalid base color".into());
    }
    let [r, g, b] = linear.map(|v| {
        if v <= 0.0031308 {
            12.92 * v
        } else {
            1.055 * v.powf(1. / 2.4) - 0.055
        }
    });
    let tag = if let Some((_, suffix)) = m.name().and_then(|s| s.rsplit_once('@')) {
        f32::from(
            suffix
                .parse::<u8>()
                .map_err(|_| "Expected a material number after @")?,
        )
    } else if m.emissive_factor().iter().any(|v| *v > 0.) {
        2.
    } else if metallic.metallic_factor() > 0.5 {
        5.
    } else if metallic.roughness_factor() > 0.7 {
        6.
    } else {
        4.
    };
    Ok([r, g, b, tag])
}

fn encode(model: &Pack) -> Result<Vec<u8>, String> {
    let mut bytes = FORMAT.to_vec();
    let count = |n: usize| u32::try_from(n).map(u32::to_le_bytes).map_err(|_| OVERSIZE);
    bytes.extend(model.size.into_iter().flat_map(f32::to_le_bytes));
    bytes.extend(count(model.parts.len())?);
    bytes.extend(count(model.proxies.len())?);
    for part in &model.parts {
        bytes.extend(part.paint.into_iter().flat_map(f32::to_le_bytes));
        for mesh in [&part.near, &part.far] {
            write_mesh(&mut bytes, mesh)?;
        }
    }
    for proxy in &model.proxies {
        bytes.extend(u32::from(proxy.round).to_le_bytes());
        bytes.extend(
            proxy
                .center
                .into_iter()
                .chain(proxy.size)
                .chain(proxy.axes.into_iter().flatten())
                .flat_map(f32::to_le_bytes),
        );
    }
    Ok(bytes)
}

fn obj(pack: &Pack) -> Result<String, String> {
    let mut out = String::new();
    let mut first = 1;
    let mut chart = 0;
    let atlas = pack.atlas(true);
    for (number, part) in pack.parts.iter().enumerate() {
        writeln!(out, "o material_{number}").map_err(|e| e.to_string())?;
        for vertex in &part.near.vertices {
            let [x, y, z] = vertex.point;
            let [a, b, c] = vertex.normal;
            writeln!(out, "v {x} {z} {}\nvn {a} {c} {}", -y, -b).map_err(|e| e.to_string())?;
        }
        for &[a, b, c] in &part.near.triangles {
            for [u, v] in atlas.uv(chart).ok_or("UV atlas mismatch")? {
                writeln!(out, "vt {u} {v}").map_err(|e| e.to_string())?;
            }
            let [a, b, c] = [a, b, c].map(|i| first + usize::from(i));
            let t = chart * 3 + 1;
            writeln!(out, "f {a}/{t}/{a} {b}/{}/{b} {c}/{}/{c}", t + 1, t + 2)
                .map_err(|e| e.to_string())?;
            chart += 1;
        }
        first += part.near.vertices.len();
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_external_sources_before_opening_a_buffer() {
        let source =
            br#"{"asset":{"version":"2.0"},"buffers":[{"uri":"../outside.bin","byteLength":12}]}"#;
        let error = import(source, Path::new(".")).err();
        assert!(error.is_some_and(|reason| reason.contains("relative .bin")));
    }

    #[test]
    fn transformed_normals_follow_mirrored_hierarchy() -> Result<(), String> {
        let frame = Frame::Z_UP.local([
            [2., 0., 0., 0.],
            [0., 3., 0., 0.],
            [0., 0., -4., 0.],
            [11., 12., 13., 1.],
        ])?;
        assert_eq!(frame.point([1., 2., 3.]), [13., -1., 18.]);
        assert_eq!(frame.normal([0., 0., 1.]), Some([0., 1., 0.]));
        let mut b = Bounds::default();
        b.extend([-1.; 3]);
        b.extend([1.; 3]);
        let proxy = frame.proxy(&b, true)?;
        assert_eq!(proxy.size, [4., 8., 6.]);
        let [x, y, z] = proxy.axes;
        assert!(dot(cross(x, y), z) > 0.9999);
        Ok(())
    }
}

#[cfg(test)]
mod import_tests {
    use super::*;

    fn triangle() -> Vec<u8> {
        let json = br#"{
            "asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],
            "nodes":[{"translation":[1,2,3],"children":[1,2]},
                     {"mesh":0,"scale":[2,1,-1]},
                     {"mesh":0,"name":"COLLIDER_box_01"}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0},"material":0}]}],
            "materials":[{"name":"timber@17","pbrMetallicRoughness":{"baseColorFactor":[1,0.5,0.25,1]}}],
            "buffers":[{"byteLength":36}],
            "bufferViews":[{"buffer":0,"byteLength":36}],
            "accessors":[{"bufferView":0,"componentType":5126,"count":3,
                "type":"VEC3","min":[0,0,0],"max":[1,1,1]}]
        }"#.to_vec();
        glb(
            json,
            [0_f32, 0., 0., 1., 0., 0., 0., 1., 1.]
                .into_iter()
                .flat_map(f32::to_le_bytes)
                .collect(),
        )
    }

    fn glb(mut json: Vec<u8>, data: Vec<u8>) -> Vec<u8> {
        let payload = u32::try_from(data.len()).unwrap_or_default();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let mut bytes = b"glTF".to_vec();
        let length = u32::try_from(json.len()).unwrap_or_default();
        bytes.extend(2_u32.to_le_bytes());
        bytes.extend((length + 28 + payload).to_le_bytes());
        bytes.extend(length.to_le_bytes());
        bytes.extend(b"JSON");
        bytes.extend(json);
        bytes.extend(payload.to_le_bytes());
        bytes.extend(b"BIN\0");
        bytes.extend(data);
        bytes
    }

    #[test]
    fn unused_positions_do_not_rescale_the_render_mesh_or_its_proxy() -> Result<(), String> {
        let json = br#"{
            "asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0,1]}],
            "nodes":[{"mesh":0},{"mesh":0,"name":"COLLIDER_box_01"}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],
            "buffers":[{"byteLength":60}],
            "bufferViews":[{"buffer":0,"byteLength":48},{"buffer":0,"byteOffset":48,"byteLength":12}],
            "accessors":[{"bufferView":0,"componentType":5126,"count":4,
                "type":"VEC3","min":[0,0,0],"max":[81,67,49]},
                {"bufferView":1,"componentType":5125,"count":3,"type":"SCALAR"}]
        }"#.to_vec();
        let data = [0_f32, 0., 0., 1., 0., 0., 0., 1., 1., 81., 67., 49.]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .chain([0_u32, 1, 2].into_iter().flat_map(u32::to_le_bytes))
            .collect();
        let pack = import(&glb(json, data), Path::new("."))?;
        assert_eq!(pack.size, [1.; 3]);
        let proxy = pack.proxies.first().ok_or("missing proxy")?;
        assert_eq!(proxy.size, [1.; 3]);
        assert_eq!(proxy.center, [0.; 3]);
        Ok(())
    }

    #[test]
    fn static_glb_roundtrips_with_a_separate_proxy_and_a_uv_chart() -> Result<(), String> {
        let source = triangle();
        let pack = import(&source, Path::new("."))?;
        let bytes = encode(&pack)?;
        assert_eq!(pack, Pack::decode(&bytes)?);
        assert_eq!(pack.size, [2., 1., 1.]);
        assert_eq!(pack.proxies.len(), 1);
        let Some(p) = pack.parts.first() else {
            return Err("material".into());
        };
        assert_eq!(p.paint[3], 17.);
        assert_eq!(p.near.triangles.len(), 1);
        assert_eq!(p.far.triangles.len(), 1);
        let preview = obj(&pack)?;
        assert_eq!(preview.lines().filter(|l| l.starts_with("vt ")).count(), 3);
        assert!(import(source.split_at(source.len() - 3).0, Path::new(".")).is_err());
        Ok(())
    }
}

pub(super) fn write_mesh(bytes: &mut Vec<u8>, mesh: &super::Mesh) -> Result<(), String> {
    let count = |n: usize| u32::try_from(n).map(u32::to_le_bytes).map_err(|_| OVERSIZE);
    bytes.extend(count(mesh.vertices.len())?);
    bytes.extend(count(mesh.triangles.len())?);
    for v in &mesh.vertices {
        bytes.extend(
            v.point
                .into_iter()
                .chain(v.normal)
                .chain([v.ambient])
                .flat_map(f32::to_le_bytes),
        );
    }
    bytes.extend(
        mesh.triangles
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes()),
    );
    Ok(())
}
