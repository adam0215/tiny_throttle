//! Compile a single static Blender export and optionally emit a UV audit mesh.
use frottle_workers::assets::Pack;
use std::path::Path;

// Linux and macOS math libraries can disagree on the last bit of sRGB
// conversion and on tiny components of axis-aligned normals.
fn compare_portable(actual: &Path, expected: &Path) -> Result<(), String> {
    let read = |path| {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        Pack::decode(&bytes).map_err(String::from)
    };
    let mut model = read(actual)?;
    let reference = read(expected)?;
    for (part, other) in model.parts.iter_mut().zip(&reference.parts) {
        for (color, target) in part.paint.iter_mut().zip(other.paint).take(3) {
            if color.to_bits().abs_diff(target.to_bits()) == 1 {
                *color = target;
            }
        }
        for (mesh, original) in [(&mut part.near, &other.near), (&mut part.far, &other.far)] {
            for (vertex, source) in mesh.vertices.iter_mut().zip(&original.vertices) {
                for (value, target) in vertex.normal.iter_mut().zip(source.normal) {
                    if value.abs().max(target.abs()) < 1e-13 {
                        *value = target;
                    }
                }
            }
        }
    }
    if model != reference {
        return Err(format!("Scenery differs: {}", expected.display()));
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let [flag, actual, expected] = args.as_slice()
        && flag == "--compare-portable"
    {
        return compare_portable(actual.as_ref(), expected.as_ref());
    }
    if let [flag, output, inputs @ ..] = args.as_slice()
        && flag == "--distance"
    {
        let mut offsets = Vec::new();
        let mut meshes = Vec::new();
        let read = |path| {
            Pack::decode(&std::fs::read(path).map_err(|e| e.to_string())?).map_err(String::from)
        };
        let mut files = inputs.iter();
        while let Some(path) = files.next() {
            offsets.push(meshes.len());
            let (model, horizon) = if path == "--horizon" {
                let model = read(files.next().ok_or("Missing source model")?)?;
                let horizon = read(files.next().ok_or("Missing horizon model")?)?;
                (model, Some(horizon))
            } else {
                (read(path)?, None)
            };
            let data = model.bake_distance_with(horizon.as_ref())?;
            model.distance_meshes(&data)?;
            meshes.extend(data);
        }
        offsets.push(meshes.len());
        let header = offsets.len() * 4;
        let mut bytes = Vec::new();
        for start in offsets {
            bytes.extend(
                u32::try_from(start + header)
                    .map_err(|e| e.to_string())?
                    .to_le_bytes(),
            );
        }
        bytes.extend(meshes);
        return std::fs::write(output, bytes).map_err(|e| e.to_string());
    }
    let [input, output, rest @ ..] = args.as_slice() else {
        return Err("Usage: scripts/compile-model INPUT.glb OUTPUT.fmp [AUDIT.obj]".into());
    };
    if rest.len() > 1 {
        return Err("Only one optional OBJ output is supported".into());
    }
    let model = frottle_workers::assets::compile(
        input.as_ref(),
        output.as_ref(),
        rest.first().map(AsRef::as_ref),
    )?;
    let near: usize = model.parts.iter().map(|m| m.near.triangles.len()).sum();
    let far: usize = model.parts.iter().map(|m| m.far.triangles.len()).sum();
    println!(
        "{} material groups, {} proxies, {near} → {far} triangles, {} px UV atlas, bounds {:?} m",
        model.parts.len(),
        model.proxies.len(),
        model.atlas(true).resolution(),
        model.size
    );
    Ok(())
}
