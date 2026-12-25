//! Offline centre-ray lookup for voice notes. Test individual triangles so
//! a model with a doorway does not hide the object seen through the doorway.
use super::{Bounds, FINISHES, Shape, Surface, Vec3, asset, profiles::Profiles};
use crate::world::{Place, World, blueprint::Scene};

fn triangle(o: Vec3, d: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let edge = b - a;
    let across = c - a;
    let p = d.cross(across);
    let det = edge.dot(p);
    if det.abs() < 1e-10 {
        return None;
    }
    let from = o - a;
    let u = from.dot(p) / det;
    let q = from.cross(edge);
    let v = d.dot(q) / det;
    let t = across.dot(q) / det;
    (u >= 0. && v >= 0. && u + v <= 1. && t >= 0.007).then_some(t)
}

fn nearest(scene: &Scene, eye: Vec3, ray: Vec3, mut limit: f32) -> Option<(usize, Surface, f32)> {
    let mut found = None;
    for (index, s) in scene.batch.surfaces().enumerate() {
        let local = s.rotation.conjugate();
        let origin = local * (eye - s.center);
        let direction = local * ray;
        let half = s.size * 0.5;
        let Some(bounds) = Bounds::new((-half).into(), half.into()) else {
            continue;
        };
        if bounds
            .entry(origin.into(), (origin + limit * direction).into())
            .is_none()
        {
            continue;
        }
        let mut mesh = Profiles::default();
        mesh.profile(s.shape, true);
        for &face in mesh.indices.as_chunks::<3>().0 {
            let [Some(a), Some(b), Some(c)] = face.map(|i| mesh.vertices.get(usize::from(i)))
            else {
                continue;
            };
            let points = [a, b, c].map(|v| Vec3::from(v.position) * s.size);
            if let Some(t) = triangle(origin, direction, points)
                && t < limit
            {
                found = Some((index, s, t));
                limit = t;
            }
        }
    }
    found
}

fn title(scene: &Scene, s: Surface, hit: Vec3) -> String {
    if let Some(number) = scene.freight_at(hit) {
        return format!("Container {number}");
    }
    if let Shape::Imported(id, _) = s.shape
        && let Some(model) = asset::CATALOG.get(usize::from(id))
    {
        return model.title.to_string();
    }
    if s.deck(scene.place) {
        match scene.place {
            Place::Skaret => return "Timber promenade".into(),
            Place::Koket => return "Parquet floor".into(),
            Place::Varvet | Place::Appelbacken | Place::Blueprint => {}
        }
    }
    match FINISHES.iter().find(|(id, _, _)| *id == s.paint[3]) {
        Some((_, _, material)) => format!("{:?} ({material})", s.shape),
        None => format!("{:?}", s.shape),
    }
}

impl World {
    /// Printed by --review only. Static, full-detail geometry, without
    /// alpha-tested leaf cutouts, wind displacement or procedural bevels.
    pub fn subject(&self, eye: Vec3, ray: Vec3) -> Option<String> {
        let ray = ray.try_normalize()?;
        let mut land = self.course();
        land.boxes = &[];
        land.parts = &[];
        land.cells = &[];
        let limit = 800. * land.clearance(eye.into(), (eye + ray * 800.).into(), 0.);
        let scene = Scene::at(self.place());
        if let Some((index, s, t)) = nearest(&scene, eye, ray, limit) {
            let hit = eye + ray * t;
            let name = title(&scene, s, hit);
            return Some(format!(
                "{name} #{index} · finish {} · hit {:.3} m · part centre {:.3} m",
                s.paint[3], hit, s.center
            ));
        }
        (limit < 800.).then(|| format!("Ground or water at {:.3} m", eye + ray * limit))
    }
}

#[test]
fn cargo_view_identifies_the_number_on_the_plate() -> Result<(), &'static str> {
    let scene = Scene::at(Place::Varvet);
    let (_, eye, target, _) = *scene
        .place
        .shots()
        .iter()
        .find(|v| v.0 == "cargo")
        .ok_or("missing cargo view")?;
    let eye = Vec3::from(eye);
    let ray = (Vec3::from(target) - eye).normalize();
    let (_, s, t) = nearest(&scene, eye, ray, 100.).ok_or("no cargo at centre")?;
    assert_eq!(title(&scene, s, eye + ray * t), "Container 35");
    Ok(())
}

#[test]
fn picks_the_front_surface_through_an_open_gap() {
    let mut scene = Scene::default();
    for y in [-1., 1.] {
        scene.batch.block(Vec3::new(1., y, 0.), Vec3::ONE, [1.; 4]);
    }
    scene.batch.block(Vec3::X * 4., Vec3::ONE, [1.; 4]);
    let found = nearest(&scene, Vec3::ZERO, Vec3::X, 10.);
    assert!(matches!(found,Some((2,_,t)) if (t-3.5).abs()<0.0001));
    assert!(nearest(&scene, Vec3::ZERO, Vec3::X, 3.).is_none());
}
