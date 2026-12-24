//! Small producer for live reload. Never link the editor window into the worker.
fn main() -> std::io::Result<()> {
    frottle_workers::studio::export(&tiny_throttle::world::Model::export_all())
}
