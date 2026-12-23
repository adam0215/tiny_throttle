//! Optional lightmap coordinates for DCC export. Projection and packing are
//! derived entirely from the chosen LOD and need no extra fields in FMP1.
use super::{Mesh, Pack, Triangle, cross, dot, math::sub};

type Uvs = [[f32; 2]; 3];
const GUTTER: f32 = 1.;
const MIN_SPAN: f32 = 2.;

pub struct Atlas {
    charts: Vec<Uvs>,
    resolution: usize,
}

impl Atlas {
    /// Corners follow the original index order in the selected LOD.
    pub fn uv(&self, triangle: usize) -> Option<Uvs> {
        self.charts.get(triangle).copied()
    }

    pub fn resolution(&self) -> usize {
        self.resolution
    }
}

struct Face {
    index: usize,
    first: usize,
    base: f32,
    height: f32,
    apex: f32,
}

impl Face {
    fn new(index: usize, mesh: &Mesh, tri: Triangle) -> Option<Self> {
        let [a, b, c] = tri.map(|id| mesh.vertices.get(usize::from(id)).map(|v| v.point));
        let [a, b, c] = [a?, b?, c?];
        // Any cyclic rotation has the same winding. Placing the longest edge
        // along U bounds the third corner between its two ends.
        let (first, u, v) = [(a, b, c), (b, c, a), (c, a, b)]
            .into_iter()
            .enumerate()
            .map(|(i, (p, q, r))| (i, sub(q, p), sub(r, p)))
            .max_by(|(_, x, _), (_, y, _)| dot(*x, *x).total_cmp(&dot(*y, *y)))?;
        let n = cross(u, v);
        let base = dot(u, u).sqrt();
        let height = dot(n, n).sqrt() / base;
        let apex = (dot(u, v) / dot(u, u)).clamp(0., 1.);
        (base > 0. && height > 0. && height.is_finite()).then_some(Self {
            index,
            first,
            base,
            height,
            apex,
        })
    }
}

impl Pack {
    /// One chart per face across all material groups, in metres at a common
    /// texel density. Preserve a minimal footprint for sub-texel slivers.
    /// Generated only on request, never during scene upload or drawing.
    pub fn atlas(&self, near: bool) -> Atlas {
        let faces = self
            .parts
            .iter()
            .map(|part| if near { &part.near } else { &part.far })
            .flat_map(|mesh| mesh.triangles.iter().map(move |&tri| (mesh, tri)))
            .enumerate()
            .map(|(i, (mesh, tri))| Face::new(i, mesh, tri))
            .collect::<Option<Vec<_>>>();
        let Some(mut faces) = faces else {
            return Atlas {
                charts: Vec::new(),
                resolution: 0,
            };
        };
        let columns = (faces.len().saturating_sub(1).isqrt() + 1).next_power_of_two();
        let resolution = (columns * 8).max(32);
        let side = resolution as f32;
        let mut charts = vec![[[0.; 2]; 3]; faces.len()];
        faces.sort_by(|a, b| b.height.total_cmp(&a.height));
        let area: f32 = faces.iter().map(|f| f.base * f.height).sum();
        let span = faces.iter().map(|f| f.base).fold(0., f32::max);
        let mut density = (0.85 * side / area.sqrt()).min((side - 2. * GUTTER) / span);
        // Packing in descending height fixes row order. A zero density fits
        // at least four times the original face count even with the gutters.
        for _ in 0..10 {
            if place(&faces, &mut charts, side, density) {
                return Atlas { charts, resolution };
            }
            density *= 0.76;
        }
        place(&faces, &mut charts, side, 0.);
        Atlas { charts, resolution }
    }
}

fn place(faces: &[Face], charts: &mut [Uvs], side: f32, density: f32) -> bool {
    let (mut x, mut y, mut row) = (0., 0., 0.);
    for face in faces {
        let w = (face.base * density).max(MIN_SPAN);
        let h = (face.height * density).max(MIN_SPAN);
        let advance = w.ceil() + GUTTER * 2.;
        if x + advance > side {
            x = 0.;
            y += row;
        }
        if x == 0. {
            row = h.ceil() + GUTTER * 2.;
            if y + row > side || advance > side {
                return false;
            }
        }
        let mut uv = [[0., 0.], [w, 0.], [face.apex * w, h]]
            .map(|[u, v]| [(x + u + GUTTER) / side, (y + v + GUTTER) / side]);
        uv.rotate_right(face.first);
        let Some(chart) = charts.get_mut(face.index) else {
            return false;
        };
        *chart = uv;
        x += advance;
    }
    true
}
