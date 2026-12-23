//! Shared inspection and flight values. The flight defaults always use authored finishes.
use glam::Vec3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct StudioSettings {
    pub place: super::Place,
    pub mode: u32,
    pub material: u32,
    pub tint: [f32; 3],
    pub roughness: f32,
    pub metallic: f32,
    pub normal: f32,
    pub scale: f32,
    pub wear: f32,
    pub time: Option<super::TimeOfDay>,
    pub azimuth: f32,
    pub elevation: f32,
    pub exposure: f32,
    pub fog: f32,
    pub bloom: f32,
    pub temperature: f32,
    pub indirect: f32,
    pub softness: f32,
    pub reflection: u32,
    pub water_quality: u32,
    pub stochastic: bool,
    pub tone: u32,
    pub debug: u32,
}

impl Default for StudioSettings {
    fn default() -> Self {
        Self {
            place: super::Place::Blueprint,
            mode: 0,
            material: 0,
            tint: [1.; 3],
            roughness: -1.,
            metallic: 0.,
            normal: 1.,
            scale: 1.,
            wear: 0.25,
            time: None,
            azimuth: 32.,
            elevation: 16.,
            exposure: 1.,
            fog: 1.,
            bloom: 1.,
            temperature: 4800.,
            indirect: 1.,
            softness: 1.,
            reflection: 2,
            water_quality: 2,
            stochastic: true,
            tone: 0,
            debug: 0,
        }
    }
}

impl StudioSettings {
    /// Isolate the environment in Studio, galleries and reprojection tests.
    /// This also removes the aircraft's shadow, contact and rotor wash.
    pub const WORLD_ONLY: u32 = 2;

    pub fn select_material(&mut self, material: u32) {
        self.material = material.min(25);
        (self.tint, self.roughness, self.metallic) = match self.material {
            1 => ([1., 0.45, 0.13], 0.30, 0.),
            2 => ([0.67, 1., 1.], 0.23, 0.),
            3 => ([0.32, 0.43, 0.55], 0.34, 0.82),
            4 => ([0.88, 0.92, 0.96], 0.42, 0.),
            5 => ([0.78, 0.81, 0.85], 0.28, 0.95),
            6 => ([0.64, 0.68, 0.72], 0.84, 0.),
            7 => ([0.15, 0.18, 0.22], 0.72, 0.),
            8 => ([0.12, 0.36, 0.62], 0.39, 0.),
            9 => ([0.89, 0.95, 0.99], 0.54, 0.),
            10 => ([0.63, 0.67, 0.7], 0.48, 0.78),
            11 => ([0.095, 0.22, 0.31], 0.125, 0.),
            12 => ([0.87, 0.94, 1.], 0.36, 0.),
            13 => ([0.54, 0.41, 0.30], 0.68, 0.),
            14 => ([0.62, 0.32, 0.20], 0.78, 0.),
            15 => ([0.48, 0.35, 0.26], 0.54, 0.62),
            16 => ([0.33, 0.32, 0.31], 0.76, 0.),
            17 => ([0.59, 0.50, 0.44], 0.81, 0.),
            18 => ([0.36, 0.49, 0.16], 0.83, 0.),
            19 => ([0.65, 0.29, 0.19], 0.71, 0.),
            20 => ([0.84, 0.79, 0.65], 0.86, 0.),
            21 => ([0.47, 0.42, 0.34], 0.92, 0.),
            22 => ([0.67, 0.17, 0.11], 0.60, 0.),
            23 => ([0.69, 0.59, 0.28], 0.73, 0.),
            24 => ([0.49, 0.47, 0.43], 0.91, 0.),
            25 => ([0.08, 0.26, 0.29], 0.09, 0.),
            _ => ([0.26, 0.53, 0.84], 0.36, 0.),
        };
    }

    pub(super) fn palette(mut self) -> [[f32; 4]; 26] {
        std::array::from_fn(|i| {
            self.select_material(u32::try_from(i).unwrap_or_default());
            [self.roughness, self.metallic, 0., 0.]
        })
    }

    pub(super) fn sun(self) -> Vec3 {
        let (y, x) = self.azimuth.to_radians().sin_cos();
        let (z, r) = self.elevation.clamp(2., 89.9).to_radians().sin_cos();
        Vec3::new(r * x, r * y, z)
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct BakeStats {
    pub elapsed_ms: f32,
    pub hits: u32,
    pub stages: u32,
}
