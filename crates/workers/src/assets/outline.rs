use super::{MeshView, Pack, Part, Triple, Vertex, directions, dot};

impl Pack<MeshView<'_>> {
    pub fn outline_error_m(&self) -> f32 {
        outline(&self.parts, MeshView::vertices)
    }
}

impl Pack {
    pub fn outline_error_m(&self) -> f32 {
        outline(&self.parts, |mesh| mesh.vertices.iter().copied())
    }
}

// Opposite rays share one projection. The first thirteen axes cover all
// directions of the simplifier, with three empty lanes in the last packet.
fn outline<'a, M, I>(parts: &'a [Part<M>], vertices: impl Fn(&'a M) -> I) -> f32
where
    I: Iterator<Item = Vertex>,
{
    let mut rays = directions().take(13);
    let mut error = 0f32;
    for _ in 0..4 {
        let axes = [(); 4].map(|()| rays.next().unwrap_or_default());
        for part in parts {
            let (a, b) = extents(vertices(&part.near), axes);
            let (c, d) = extents(vertices(&part.far), axes);
            for (near, far) in a.into_iter().zip(c).chain(b.into_iter().zip(d)) {
                error = error.max((near - far).abs());
            }
        }
    }
    error
}

fn extents(vertices: impl Iterator<Item = Vertex>, axes: [Triple; 4]) -> ([f32; 4], [f32; 4]) {
    let mut low = [f32::INFINITY; 4];
    let mut high = [f32::NEG_INFINITY; 4];
    for v in vertices {
        for ((axis, lo), hi) in axes.into_iter().zip(&mut low).zip(&mut high) {
            let d = dot(v.point, axis);
            *lo = lo.min(d);
            *hi = hi.max(d);
        }
    }
    (low, high)
}
