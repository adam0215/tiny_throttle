//! Borrow the interleaved FMP records directly. A triangle occupies six
//! bytes, so the following vertex need not be aligned for an f32.
use super::{Mesh, Triangle, Vertex};

type Corner = [[u8; 4]; 7];
type Face = [[u8; 2]; 3];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshView<'a> {
    pub(super) vertices: &'a [Corner],
    pub(super) triangles: &'a [Face],
}

fn vertex(words: &Corner) -> Vertex {
    let [x, y, z, nx, ny, nz, ambient] = words.map(f32::from_le_bytes);
    Vertex {
        point: [x, y, z],
        normal: [nx, ny, nz],
        ambient,
    }
}

impl MeshView<'_> {
    pub fn vertex(&self, index: u16) -> Option<Vertex> {
        self.vertices.get(usize::from(index)).map(vertex)
    }

    pub fn vertices(&self) -> impl ExactSizeIterator<Item = Vertex> {
        self.vertices.iter().map(vertex)
    }

    pub fn triangles(&self) -> impl ExactSizeIterator<Item = Triangle> {
        self.triangles.iter().map(|t| t.map(u16::from_le_bytes))
    }
}

impl From<MeshView<'_>> for Mesh {
    fn from(mesh: MeshView<'_>) -> Self {
        Self {
            vertices: mesh.vertices().collect(),
            triangles: mesh.triangles().collect(),
        }
    }
}
