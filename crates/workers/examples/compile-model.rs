//! Compile a single static Blender export and optionally emit a UV audit mesh.
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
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
