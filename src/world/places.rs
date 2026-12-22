//! Shared identity for saved launches, rehearsals, Studio and the Metal renderer.
use super::{Paint, Quat, Scene, Vec3, appelbacken, skaret, varvet};
use frottle_flight::{Cell, Course, Fixture, HeightField, Obstacle};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Place {
    #[default]
    Blueprint,
    Varvet,
    Appelbacken,
    Skaret,
}

impl Place {
    pub const ALL: [Self; 4] = [
        Self::Blueprint,
        Self::Varvet,
        Self::Appelbacken,
        Self::Skaret,
    ];

    pub fn from_id(id: u8) -> Self {
        Self::ALL.get(usize::from(id)).copied().unwrap_or_default()
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| {
            p.slug().eq_ignore_ascii_case(name) || p.name().to_lowercase() == name.to_lowercase()
        })
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Blueprint => "Blueprint",
            Self::Varvet => "Varvet",
            Self::Appelbacken => "Äppelbacken",
            Self::Skaret => "Skäret",
        }
    }
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Blueprint => "blueprint",
            Self::Varvet => "varvet",
            Self::Appelbacken => "appelbacken",
            Self::Skaret => "skaret",
        }
    }
    pub const fn starts(self) -> [[f32; 3]; 3] {
        match self {
            Self::Blueprint => [[0.; 3], [-24., 23., 0.], [8., -22., 0.]],
            Self::Varvet => varvet::STARTS,
            Self::Appelbacken => appelbacken::STARTS,
            Self::Skaret => skaret::STARTS,
        }
    }

    pub fn launch(self, index: u8) -> [f32; 3] {
        let [x, y, z] = self
            .starts()
            .get(usize::from(index))
            .copied()
            .unwrap_or_else(|| self.starts()[0]);
        [x, y, z + 0.12]
    }

    pub const fn launch_names(self) -> [&'static str; 3] {
        match self {
            Self::Blueprint => ["Runway", "Open decks", "Tower"],
            Self::Varvet => ["Quay", "Assembly hall", "Dry dock"],
            Self::Appelbacken => ["Barn", "Orchard", "Circuit"],
            Self::Skaret => ["Private pier", "Promenade", "Village"],
        }
    }

    pub const fn probes(self) -> [[f32; 4]; 6] {
        match self {
            Self::Blueprint => crate::world::PROBES,
            Self::Varvet => varvet::PROBES,
            Self::Appelbacken => appelbacken::PROBES,
            Self::Skaret => skaret::PROBES,
        }
    }
    pub fn lighting(self) -> crate::world::StudioSettings {
        let mut s = crate::world::StudioSettings {
            place: self,
            ..Default::default()
        };
        (s.azimuth, s.elevation, s.temperature, s.fog, s.exposure) = match self {
            Self::Blueprint => return s,
            Self::Varvet => (318., 14., 4160., 0.51, 1.08),
            Self::Appelbacken => (140., 18., 4400., 0.36, 1.09),
            Self::Skaret => (320., 25., 5100., 0.42, 1.09),
        };
        s
    }
    pub fn ground(self, x: f32, y: f32) -> f32 {
        match self {
            Self::Skaret => skaret::ground(x, y),
            Self::Appelbacken => appelbacken::ground(x, y),
            Self::Blueprint | Self::Varvet => 0.,
        }
    }

    pub fn biome(self, x: f32, y: f32) -> Paint {
        match self {
            Self::Appelbacken => appelbacken::biome(x, y),
            Self::Skaret => [0.625, 0.555, 0.504, 0.],
            Self::Blueprint | Self::Varvet => [0.; 4],
        }
    }
}

impl Scene {
    pub(in crate::world) fn at(place: Place) -> Self {
        let mut scene = Self {
            place,
            ..Self::default()
        };
        match place {
            Place::Blueprint => return Self::new(),
            Place::Varvet => varvet::build(&mut scene),
            Place::Appelbacken => appelbacken::build(&mut scene),
            Place::Skaret => skaret::build(&mut scene),
        }
        scene
    }

    pub(in crate::world::blueprint) fn obb(&mut self, c: Vec3, size: Vec3, q: Quat, paint: Paint) {
        self.fixture(c, size, q, false);
        self.batch.oriented(c, size, q, paint);
    }
    pub(in crate::world::blueprint) fn pillar(
        &mut self,
        c: Vec3,
        size: Vec3,
        q: Quat,
        paint: Paint,
    ) {
        self.fixture(c, size, q, true);
        self.batch.cylinder(c, size, q, paint);
    }
    fn fixture(&mut self, c: Vec3, size: Vec3, q: Quat, cylinder: bool) {
        let Some(fixture) = Fixture::new(c.into(), size.into(), q.into(), cylinder) else {
            unreachable!("invalid authored collider {c} {size} {q}")
        };
        self.fixtures.push(fixture);
    }
}

#[derive(Default)]
pub(in crate::world) struct Site {
    pub parts: Vec<Fixture>,
    cells: Vec<Cell>,
    pub heights: Vec<f32>,
    pub pitch: f32,
    pub place: Place,
}

impl Site {
    pub(in crate::world) const GRID: usize = 513;
    pub(in crate::world) fn build(scene: &Scene) -> Self {
        let mut parts = scene.fixtures.clone();
        let place = scene.place;
        if place != Place::Blueprint {
            for b in &scene.obstacles {
                let (lo, hi) = (Vec3::from_array(b.min), Vec3::from_array(b.max));
                if let Some(f) = Fixture::new(
                    ((lo + hi) * 0.5).into(),
                    (hi - lo).into(),
                    Quat::IDENTITY.into(),
                    false,
                ) {
                    parts.push(f);
                }
            }
        }
        parts.sort_unstable_by_key(|f| {
            let b = f.bounds();
            let [x, y, z] = ((Vec3::from_array(b.min) + Vec3::from_array(b.max)) / 16.)
                .floor()
                .as_ivec3()
                .to_array();
            (x, y, z)
        });
        let cells = parts
            .chunks(16)
            .enumerate()
            .map(|(i, group)| Cell::cover(i * 16, group))
            .collect();
        let pitch = if place == Place::Appelbacken { 2. } else { 1. };
        let mut heights = Vec::new();
        if matches!(place, Place::Appelbacken | Place::Skaret) {
            heights.reserve_exact(Self::GRID * Self::GRID);
            for y in -256i16..=256 {
                for x in -256i16..=256 {
                    heights.push(place.ground(f32::from(x) * pitch, f32::from(y) * pitch));
                }
            }
        }
        Self {
            parts,
            cells,
            heights,
            pitch,
            place,
        }
    }

    pub(in crate::world) fn course<'a>(&'a self, boxes: &'a [Obstacle]) -> Course<'a> {
        Course {
            boxes: if self.place == Place::Blueprint {
                boxes
            } else {
                &[]
            },
            parts: &self.parts,
            cells: &self.cells,
            terrain: HeightField::new(&self.heights, Self::GRID, self.pitch),
            sea: matches!(self.place, Place::Skaret | Place::Varvet),
        }
    }
}
