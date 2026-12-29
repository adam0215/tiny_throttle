//! Static contact data is built once outside the kernel. A short list of
//! contiguous clusters keeps the steady-state sweep independent of map area.
use crate::{Obstacle, WaterField, WaterSample};
use glam::{Quat, Vec2, Vec3};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContactMaterial {
    #[default]
    Hard,
    Metal,
    Wood,
    Glass,
    Soft,
}

#[derive(Clone, Copy, Debug)]
pub struct Fixture {
    pub(crate) material: ContactMaterial,
    pub(crate) min: Vec3,
    pub(crate) max: Vec3,
    pub(crate) origin: Vec3,
    pub(crate) half: Vec3,
    pub(crate) inverse: Quat,
    pub(crate) round: bool,
    pub(crate) mooring: Option<u8>,
}

impl Fixture {
    pub fn new(
        center: [f32; 3],
        size: [f32; 3],
        rotation: [f32; 4],
        cylinder: bool,
    ) -> Option<Self> {
        let q = Quat::from_array(rotation);
        let half = Vec3::from_array(size) * 0.5;
        let origin = Vec3::from_array(center);
        if !q.is_normalized()
            || !half.is_finite()
            || half.min_element() <= 0.
            || !origin.is_finite()
        {
            return None;
        }
        let extent = (q * Vec3::X).abs() * half.x
            + (q * Vec3::Y).abs() * half.y
            + (q * Vec3::Z).abs() * half.z;
        Some(Self {
            min: origin - extent,
            max: origin + extent,
            origin,
            half,
            inverse: q.conjugate(),
            round: cylinder,
            mooring: None,
            material: ContactMaterial::Hard,
        })
    }

    #[must_use]
    pub fn with_material(mut self, material: ContactMaterial) -> Self {
        self.material = material;
        self
    }

    /// Zero-based index of the waterplane driving this fixture, if any.
    pub fn mooring(self) -> Option<u8> {
        self.mooring
    }

    pub fn bounds(self) -> Obstacle {
        Obstacle {
            min: self.min.into(),
            max: self.max.into(),
        }
    }

    /// Recover the authored shape for inspection. Bounds alone discard
    /// orientation and can turn a narrow opening into a solid wall.
    pub fn pose(&self) -> ([f32; 3], [f32; 3], [f32; 4], bool) {
        (
            self.origin.into(),
            (2. * self.half).into(),
            self.inverse.conjugate().into(),
            self.round,
        )
    }
}

#[derive(Clone, Copy)]
pub struct Cell {
    min: Vec3,
    max: Vec3,
    contents: Contents,
}

#[derive(Clone, Copy)]
enum Contents {
    Children(usize),
    Parts(usize, usize),
}

impl Cell {
    pub fn cover(start: usize, parts: &[Fixture]) -> Self {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = -min;
        for f in parts {
            min = min.min(f.min);
            max = max.max(f.max);
        }
        Self {
            min,
            max,
            contents: Contents::Parts(start, start.saturating_add(parts.len())),
        }
    }

    /// Store each parent immediately before its leaves. A miss skips the
    /// entire run without a stack. Keep the fixture order for equal-time hits.
    pub fn partition(parts: &[Fixture]) -> impl Iterator<Item = Self> + '_ {
        const LEAF: usize = 8;
        const RUN: usize = LEAF * 16;
        parts.chunks(RUN).enumerate().flat_map(|(i, run)| {
            let first = i * RUN;
            let mut parent = Self::cover(first, run);
            let leaves = run.chunks(LEAF);
            parent.contents = Contents::Children(leaves.len());
            core::iter::once(parent).chain(
                leaves
                    .enumerate()
                    .map(move |(j, leaf)| Self::cover(first + j * LEAF, leaf)),
            )
        })
    }
}

/// Samples are row-major, centred at (0,0). The diagonal and triangle
/// interpolation must match the terrain index buffer, including at the seam.
#[derive(Clone, Copy)]
pub struct HeightField<'a> {
    rows: &'a [f32],
    width: usize,
    pitch: f32,
}

impl<'a> HeightField<'a> {
    pub fn new(rows: &'a [f32], width: usize, pitch: f32) -> Option<Self> {
        (width >= 2
            && width.checked_mul(width) == Some(rows.len())
            && pitch.is_finite()
            && pitch > 0.)
            .then_some(Self { rows, width, pitch })
    }

    pub fn sample(self, x: f32, y: f32) -> (f32, [f32; 3]) {
        let size = (self.width - 1) as f32;
        let uv = Vec2::new(x, y) / self.pitch + size * 0.5;
        let pos = uv.clamp(Vec2::ZERO, Vec2::splat(size));
        let [ix, iy] = pos
            .floor()
            .as_uvec2()
            .to_array()
            .map(|n| (n as usize).min(self.width - 2));
        let [u, v] = (pos - Vec2::new(ix as f32, iy as f32)).to_array();
        let k = ix + iy * self.width;
        let height = |i: usize| self.rows.get(i).copied().unwrap_or_default();
        let (a, b, c, d) = (
            height(k),
            height(k + 1),
            height(k + self.width),
            height(k + self.width + 1),
        );
        let (dx, dy) = if u >= v {
            (b - a, d - b)
        } else {
            (d - c, c - a)
        };
        let z = a + dx * u + dy * v;
        let gradient = Vec2::select(uv.cmpeq(pos), Vec2::new(dx, dy), Vec2::ZERO);
        let n = (-gradient).extend(self.pitch).normalize();
        (z, n.into())
    }

    /// A finite triangle cannot rise above its highest vertex. This is a
    /// conservative rejection test at a crest, where extending one face
    /// under the entire aircraft would invent a slope in open air.
    pub(crate) fn below(self, low: Vec3, high: Vec3) -> bool {
        let last = (self.width - 1) as f32;
        let grid =
            |p: Vec3| (p.truncate() / self.pitch + 0.5 * last).clamp(Vec2::ZERO, Vec2::splat(last));
        let lo = grid(low).floor().as_uvec2();
        let hi = grid(high).ceil().as_uvec2();
        // Keep the rejection bounded even for very fine synthetic terrain.
        if (hi - lo).max_element() > 3 {
            return false;
        }
        (lo.y..=hi.y).all(|y| {
            let row = y as usize * self.width;
            self.rows
                .get(row + lo.x as usize..=row + hi.x as usize)
                .is_some_and(|samples| samples.iter().all(|&z| z <= low.z))
        })
    }

    /// Each triangle edge belongs to one of three parallel families,
    /// x, y or x-y constant. Walk the next crossing of each family. Height
    /// is linear between crossings, including along the clamped perimeter.
    pub(crate) fn clearance(self, p: Vec3, delta: Vec3, limit: f32) -> f32 {
        let gap = |at: Vec3| at.z - self.sample(at.x, at.y).0;
        let mut previous = gap(p);
        if previous < 0. {
            return 0.;
        }
        let axes = |v: Vec3| Vec3::new(v.x, v.y, v.x - v.y) / self.pitch;
        let ray = axes(delta);
        let origin = axes(p) * ray.signum();
        let moving = ray.cmpne(Vec3::ZERO);
        let stride = Vec3::select(moving, ray.abs(), Vec3::ONE).recip();
        let span = Vec3::new(0.5, 0.5, 1.) * (self.width - 1) as f32;
        let mut edge = ((origin + span).floor() + 1. - span).max(-span);
        let mut start = 0.;
        // At most width X edges, width Y edges and 2*width-1 diagonals.
        for _ in 0..4 * self.width {
            let active = edge.cmple(span) & moving;
            let times = Vec3::select(active, (edge - origin) * stride, Vec3::splat(limit));
            let next = times.min_element().min(limit);
            let current = gap(p + delta * next);
            if current < 0. {
                return start + (next - start) * (previous / (previous - current));
            }
            if next >= limit {
                break;
            }
            edge += Vec3::select(times.cmpeq(Vec3::splat(next)), Vec3::ONE, Vec3::ZERO);
            previous = current;
            start = next;
        }
        limit
    }
}

#[derive(Clone, Copy, Default)]
pub struct Course<'a> {
    pub canopies: &'a [crate::Canopy],
    pub boxes: &'a [Obstacle],
    pub parts: &'a [Fixture],
    pub cells: &'a [Cell],
    pub terrain: Option<HeightField<'a>>,
    /// Smooth sea at zero for courses without a sampled water field.
    pub sea: bool,
    pub water: Option<WaterField<'a>>,
}

impl<'a> Course<'a> {
    pub fn flat(boxes: &'a [Obstacle]) -> Self {
        Self {
            boxes,
            ..Self::default()
        }
    }

    /// Lock height, camera and placement queries to one instant. The aircraft
    /// supplies its own fixed-step time in `Quad::step_in`.
    pub fn at_time(mut self, seconds: f32) -> Self {
        if let Some(field) = self.water.as_mut() {
            field.time = if seconds.is_finite() { seconds } else { 0. };
        }
        self
    }

    pub(crate) fn ground(self, p: Vec3) -> Option<(f32, Vec3)> {
        if let Some(field) = self.terrain {
            let (z, n) = field.sample(p.x, p.y);
            return Some((z, n.into()));
        }
        if self.sea || self.water.is_some() {
            return None;
        }
        Some((0., Vec3::Z))
    }

    pub(crate) fn surface(self, p: Vec3, dt: f32) -> Option<WaterSample> {
        if let Some(field) = self.water {
            let wave = field.sample(p.x, p.y, field.time + dt);
            return (wave.depth_m > 0.).then_some(wave);
        }
        if self.sea {
            return Some(WaterSample {
                depth_m: f32::MAX,
                ..WaterSample::default()
            });
        }
        None
    }

    pub(crate) fn land(self, p: Vec3) -> (f32, Vec3) {
        let dry = self.ground(p);
        if let Some(sample) = self.surface(p, 0.)
            && dry.is_none_or(|(z, _)| z < sample.height_m)
        {
            return (sample.height_m, sample.normal());
        }
        dry.unwrap_or((0., Vec3::Z))
    }

    /// Visit intersecting fixture bounds in spatial-index order. Use this same
    /// broad phase for local water boundaries and flight contacts.
    pub fn visit_fixtures(self, low: [f32; 3], high: [f32; 3], visit: impl FnMut(&Fixture)) {
        self.nearby(low.into(), high.into(), visit);
    }

    pub(crate) fn nearby(self, low: Vec3, high: Vec3, mut visit: impl FnMut(&Fixture)) {
        self.visit_until(low, high, |part| {
            visit(part);
            false
        });
    }

    /// The first sufficient hit can terminate an indexed or a linear scan.
    pub(crate) fn visit_until(
        self,
        low: Vec3,
        high: Vec3,
        mut found: impl FnMut(&Fixture) -> bool,
    ) -> bool {
        // One waterplane serves neighbouring proxies on the same boat.
        // Leave the common static path free of wave evaluations.
        let mut last = None;
        let mut scan = |parts: &[Fixture]| {
            for part in parts {
                if part.min.cmple(high).all() && part.max.cmpge(low).all() {
                    if let Some(slot) = part.mooring
                        && let Some(water) = self.water
                        && let Some(hull) = water.moorings.get(usize::from(slot))
                    {
                        let pose = match last {
                            Some((id, pose)) if id == slot => pose,
                            _ => {
                                let pose = hull.pose(water);
                                last = Some((slot, pose));
                                pose
                            }
                        };
                        if found(&pose.apply(*part)) {
                            return true;
                        }
                    } else if found(part) {
                        return true;
                    }
                }
            }
            false
        };
        if self.cells.is_empty() {
            return scan(self.parts);
        }
        let mut cells = self.cells.iter();
        while let Some(cell) = cells.next() {
            let overlaps = cell.min.cmple(high).all() && cell.max.cmpge(low).all();
            match cell.contents {
                Contents::Children(n) => {
                    if !overlaps {
                        cells = cells.as_slice().get(n..).unwrap_or_default().iter();
                    }
                }
                Contents::Parts(start, end) => {
                    if overlaps
                        && let Some(items) = self.parts.get(start..end)
                        && scan(items)
                    {
                        return true;
                    }
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexed_queries_preserve_linear_order_and_touching_faces() -> Result<(), &'static str> {
        let mut parts =
            [Fixture::new([0.; 3], [2.; 3], Quat::IDENTITY.into(), false).ok_or("fixture")?; 291];
        for (i, part) in parts.iter_mut().enumerate() {
            let p = Vec3::new(i as f32 * 2., (i % 5) as f32, 0.);
            part.origin += p;
            part.min += p;
            part.max += p;
        }
        let mut storage = [Cell::cover(0, &[]); 64];
        let mut count = 0;
        for (dst, cell) in storage.iter_mut().zip(Cell::partition(&parts)) {
            *dst = cell;
            count += 1;
        }
        let linear = Course {
            parts: &parts,
            ..Course::default()
        };
        let indexed = Course {
            cells: storage.get(..count).ok_or("storage")?,
            ..linear
        };
        for x in [-1., 15., 255., 511., 581., 583.] {
            for span in [0., 1., 17., 600.] {
                let query = |course: Course<'_>| {
                    let mut hits = [0.; 291];
                    let mut out = hits.iter_mut();
                    course.nearby(Vec3::new(x, -1., -1.), Vec3::new(x + span, 3., 1.), |f| {
                        *out.next().unwrap_or_else(|| unreachable!()) = f.origin.x + 1.;
                    });
                    hits
                };
                assert_eq!(query(indexed), query(linear));
            }
        }
        Ok(())
    }

    #[test]
    fn outside_the_sampled_grid_only_unclamped_axes_keep_their_slope() -> Result<(), &'static str> {
        let field = HeightField::new(&[0., 2., 1., 3.], 2, 2.).ok_or("grid")?;
        assert_eq!(field.sample(-3., 2.), (1., [0., 0., 1.]));
        let (z, normal) = field.sample(2., 0.);
        assert_eq!(z, 2.5);
        assert_eq!(Vec3::from_array(normal), Vec3::new(0., -1., 2.).normalize());
        Ok(())
    }

    #[test]
    fn clearance_includes_a_buried_origin() {
        let ground = Course::default();
        assert_eq!(ground.clearance([0., 0., 0.01], [0., 0., 1.], 0.02), 0.);
    }

    #[test]
    fn grazing_rays_stop_at_grid_edges_and_diagonal_creases() -> Result<(), &'static str> {
        let heights = [0., 1., 0., 0., 1., 0., 0., 1., 0.];
        let bank = Course {
            terrain: Some(HeightField::new(&heights, 3, 1.).ok_or("bank")?),
            ..Course::default()
        };
        // The ridge rises to z=1 at x=0, with unit slope on both sides.
        let a = [-12., 0., 0.925];
        let b = [13., 0., 0.925];
        assert!((bank.clearance(a, b, 0.) * 25. - 11.925).abs() < 0.00001);
        assert!((bank.clearance(b, a, 0.) * 25. - 12.925).abs() < 0.00001);
        let diagonal = Course {
            terrain: Some(HeightField::new(&[1., 0., 0., 1.], 2, 2.).ok_or("crease")?),
            ..Course::default()
        };
        // The shared edge has z=1-|x-y|/2, first contact is at x=0.045.
        let t = diagonal.clearance([-0.97, 0.065, 0.99], [0.83, 0.065, 0.99], 0.);
        assert!((t * 1.8 - 1.015).abs() < 0.00001);
        Ok(())
    }

    #[test]
    fn both_triangles_share_the_same_diagonal() -> Result<(), &'static str> {
        let field = HeightField::new(&[1., 2., 3., 5.], 2, 2.).ok_or("grid")?;
        assert_eq!(field.sample(0., 0.).0, 3.);
        assert_eq!(field.sample(1., 0.).0, 3.5);
        assert_eq!(field.sample(0., 1.).0, 4.);
        assert_eq!(field.sample(3., 3.).0, 5.);
        assert!(HeightField::new(&[0.], 2, 1.).is_none());
        Ok(())
    }
}

#[cfg(test)]
mod replays {
    use super::*;
    use crate::{Body, HeightField, Input, Quad, Tune};
    #[test]
    fn boom_under_a_stilt_house_and_through_the_corner_of_a_round_pier() -> Result<(), &'static str>
    {
        let pile =
            Fixture::new([1., 0., 1.], [1., 1., 2.], Quat::IDENTITY.into(), true).ok_or("pile")?;
        let deck = Fixture::new([0., 0., 2.1], [5., 5., 0.2], Quat::IDENTITY.into(), false)
            .ok_or("deck")?;
        let parts = [pile, deck];
        let cells = [Cell::cover(0, &parts)];
        let course = Course {
            parts: &parts,
            cells: &cells,
            ..Course::default()
        };
        // At y=0.4 the circular section is 0.6 wide. A box would hit at x=0.5.
        let t = course.clearance([0., 0.4, 1.], [2., 0.4, 1.], 0.);
        assert!((t - 0.35).abs() < 0.0001);
        assert!((course.clearance([-1., 0., 1.], [-1., 0., 3.], 0.) - 0.5).abs() < 0.0001);
        assert_eq!(course.height([-1., 0., 1.]), 1.);
        assert!((course.height([-1., 0., 3.]) - 0.8).abs() < 0.0001);
        Ok(())
    }

    #[test]
    fn slide_along_an_oblique_railing_preserves_tangent_velocity() -> Result<(), &'static str> {
        let q = Quat::from_rotation_z(0.61);
        let post = Fixture::new([0., 0., 5.], [0.2, 12., 1.], q.into(), false)
            .ok_or("rail")?
            .with_material(ContactMaterial::Metal);
        let course = Course {
            parts: &[post],
            ..Course::default()
        };
        let p = q * Vec3::new(-0.26, 0., 5.);
        let v = q * Vec3::new(1., 32., 0.);
        let mut quad = Quad::from_body(Body::new(p.into(), v.into()).ok_or("state")?);
        let (_, material) = course.acoustic_ray(p.into(), [0., 0., 5.]);
        assert_eq!(material, ContactMaterial::Metal);
        let mut impact = 0_f32;
        for _ in 0..10 {
            quad.step_in(Input::default(), &Tune::default(), course);
            if quad.impact_mps() > impact {
                let contact = quad.surface_contact();
                assert_eq!(contact.material, ContactMaterial::Metal);
                assert!((31. ..33.).contains(&contact.slide_mps));
                assert_eq!(contact.normal_mps, quad.impact_mps());
                impact = quad.impact_mps();
            }
        }
        let velocity = q.conjugate() * Vec3::from_array(quad.velocity_mps());
        assert!((0.7..1.3).contains(&impact), "{impact}");
        assert!(!quad.crashed() && velocity.y > 30.);
        Ok(())
    }

    #[test]
    fn slope_contact_and_sea_entry_have_different_outcomes() -> Result<(), &'static str> {
        let field = HeightField::new(&[1., 2., 1., 2.], 2, 10.).ok_or("terrain")?;
        for sea in [false, true] {
            let course = Course {
                sea,
                terrain: (!sea).then_some(field),
                ..Course::default()
            };
            let mut quad = Quad::new([0., 0., if sea { 0.15 } else { 1.65 }], 0.);
            for _ in 0..140 {
                quad.step_in(Input::default(), &Tune::default(), course);
            }
            assert_eq!(quad.crashed(), sea);
            assert!(course.height(quad.position_m()) > 0.);
            if !sea {
                assert!(quad.position_m()[0] < 0.);
            }
        }
        Ok(())
    }
}
