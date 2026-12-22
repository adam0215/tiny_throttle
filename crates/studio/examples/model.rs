//! Small producer for live reload. Never link the editor window into the worker.
fn main() -> std::io::Result<()> {
    let model = tiny_throttle::world::Model::freestyle();
    frottle_workers::studio::export(&model.encode())
}
