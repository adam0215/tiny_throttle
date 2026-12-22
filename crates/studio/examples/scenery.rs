//! Isolate authored world code from the running editor.
fn main() -> std::io::Result<()> {
    frottle_workers::studio::export(&tiny_throttle::world::World::export_scenery())
}
