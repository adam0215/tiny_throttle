//! Lighting volume dimensions are in metres. The same transform is used
//! by broad irradiance, near-field bricks and local specular captures.
use crate::world::Place;
use glam::{UVec3, Vec3};

#[derive(Clone, Copy)]
pub(in crate::world) struct Volume {
    pub origin: Vec3,
    pub span: f32,
    pub height: f32,
}

impl Volume {
    pub(in crate::world) fn new(place: Place) -> Self {
        // Keep all sides divisible by the four metre brick span. Leave a
        // border beyond playable lanes for the smooth fade to global IBL.
        let (x, y, span, height) = match place {
            Place::Blueprint => (-80., -96., 192., 48.),
            Place::Varvet => (-208., -208., 416., 80.),
            Place::Appelbacken => (-400., -400., 800., 96.),
            Place::Koket => (-12., -12., 24., 8.),
            Place::Skaret => (-208., -208., 416., 80.),
        };
        Self {
            origin: Vec3::new(x, y, 0.),
            span,
            height,
        }
    }

    pub(in crate::world) fn extent(self) -> Vec3 {
        Vec3::new(self.span, self.span, self.height)
    }

    pub(in crate::world) fn cells(self) -> UVec3 {
        (self.extent() * 0.25).as_uvec3()
    }
}
