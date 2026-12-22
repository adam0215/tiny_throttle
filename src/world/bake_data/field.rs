//! Conservative box rasterization. A quadratic height distribution keeps the
//! finest layers around gates, rails and the launch pad. Refine in all three
//! axes near surface transitions, then resolve into a trilinear texture.
use super::{super::mesh::Surface, Quality};
use glam::{Vec3, Vec4};

const ORIGIN: Vec3 = Vec3::new(-80., -96., 0.);
const SPAN: f32 = 192.;
const HEIGHT: f32 = 48.;
pub(super) const FLOOR_REACH: f32 = 3.;

#[derive(Clone, Copy)]
pub(super) struct Grid {
    pub width: u32,
    pub layers: u32,
    pub floor: u32,
}

impl Grid {
    pub(super) fn new(quality: Quality) -> Self {
        match quality {
            Quality::Quick => Self {
                width: 96,
                layers: 24,
                floor: 512,
            },
            Quality::Quality => Self {
                width: 160,
                layers: 36,
                floor: 1024,
            },
        }
    }

    pub(super) fn probes(self) -> usize {
        (self.width * self.width * self.layers) as usize
    }

    pub(super) fn pixels(self) -> usize {
        (self.floor * self.floor) as usize
    }

    fn coords(self, p: Vec3) -> glam::UVec3 {
        let width = self.width as f32;
        let pos = (p - ORIGIN).max(Vec3::ZERO);
        Vec3::new(
            pos.x * width / SPAN,
            pos.y * width / SPAN,
            (pos.z / HEIGHT).sqrt() * self.layers as f32,
        )
        .as_uvec3()
        .min(glam::UVec3::new(
            self.width - 1,
            self.width - 1,
            self.layers - 1,
        ))
    }

    /// Match the GPU's normalized linear sampler, including edge clamping.
    pub(super) fn interpolate(self, p: Vec3, mut accum: impl FnMut(usize, f32)) {
        let w = self.width as f32;
        let h = self.layers as f32;
        let q = (p - ORIGIN).max(Vec3::ZERO);
        let point = (Vec3::new(q.x * w / SPAN, q.y * w / SPAN, (q.z / HEIGHT).sqrt() * h) - 0.5)
            .clamp(Vec3::ZERO, Vec3::new(w, w, h) - 1.);
        let f = point.fract();
        let lower = point.as_uvec3();
        let upper = point.ceil().as_uvec3();
        for (z, tz) in [(lower.z, 1. - f.z), (upper.z, f.z)] {
            for (y, ty) in [(lower.y, 1. - f.y), (upper.y, f.y)] {
                for (x, tx) in [(lower.x, 1. - f.x), (upper.x, f.x)] {
                    accum(
                        (x + self.width * (y + self.width * z)) as usize,
                        tx * ty * tz,
                    );
                }
            }
        }
    }

    pub(super) fn ground(self, x: usize, y: usize) -> Vec3 {
        ORIGIN + Vec3::new(x as f32 + 0.5, y as f32 + 0.5, 0.) * (SPAN / self.width as f32)
    }

    pub(super) fn nearest(self, p: Vec3) -> usize {
        let c = self.coords(p);
        (c.x + self.width * (c.y + self.width * c.z)) as usize
    }

    pub(super) fn stamp(self, solid: &Solid, reach: f32, mut visit: impl FnMut(usize, Vec3, Vec3)) {
        let step = SPAN / self.width as f32;
        let min = self.coords(solid.lo - reach);
        let max = self.coords(solid.hi + reach);
        for z in min.z..=max.z {
            let layer = (z as f32 + 0.5) / self.layers as f32;
            let h = HEIGHT * layer * layer;
            let stride = Vec3::new(step, step, 2. * HEIGHT * layer / self.layers as f32);
            for y in min.y..=max.y {
                let row = self.width * (y + self.width * z);
                let world_y = ORIGIN.y + (y as f32 + 0.5) * step;
                for x in min.x..=max.x {
                    let p = Vec3::new(ORIGIN.x + (x as f32 + 0.5) * step, world_y, h);
                    visit((row + x) as usize, p, stride);
                }
            }
        }
    }
}

pub(super) struct Solid {
    pub lo: Vec3,
    pub hi: Vec3,
    pub color: Vec3,
    pub lamp: bool,
    pub radius: f32,
}

impl Solid {
    pub(super) fn new(surface: Surface) -> Option<Self> {
        let [r, g, b, tag] = surface.paint;
        let lamp = tag == 2.;
        // Match circular footprint area with a square of equal area.
        let mut size = surface.size.abs();
        if surface.cylinder {
            let ratio = std::f32::consts::FRAC_PI_4.sqrt();
            size.x *= ratio;
            size.y *= ratio;
        }
        // Painted seams and bezels must not turn into occluding walls.
        let middle = size.element_sum() - size.max_element() - size.min_element();
        let structural_web =
            size.min_element() >= 0.06 && middle >= 0.22 && size.max_element() >= 1.;
        if !lamp && size.min_element() < 0.15 && !structural_web {
            return None;
        }
        let q = surface.rotation;
        let half = ((q * Vec3::X).abs() * size.x
            + (q * Vec3::Y).abs() * size.y
            + (q * Vec3::Z).abs() * size.z)
            * 0.5;
        let radius = (size.element_sum() - size.max_element() - size.min_element()).clamp(0.2, 6.);
        Some(Self {
            lo: surface.center - half,
            hi: surface.center + half,
            // Decode once per source. Match linear_rgb in materials.wgsl.
            color: Vec3::from_array([r, g, b].map(|c| {
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            })),
            lamp,
            radius,
        })
    }

    pub(super) fn closest(&self, p: Vec3) -> Vec3 {
        p.clamp(self.lo, self.hi)
    }

    /// Approximate projected solid angle. The direction is away from the
    /// nearest surface. Nearby walls receive more weight than distant roofs.
    fn blocking(&self, p: Vec3, reach: f32) -> Vec4 {
        let delta = p - self.closest(p);
        let d = delta.length();
        let attenuation = (1. - d / reach).max(0.);
        let w = attenuation * attenuation * self.radius / (self.radius + d);
        (delta / d.max(0.01)).extend(1.) * w
    }
}

pub(super) fn pack(rgb: Vec3, alpha: f32) -> [u8; 4] {
    let [r, g, b, a] = (rgb.extend(alpha).clamp(Vec4::ZERO, Vec4::ONE) * 255. + 0.5)
        .as_uvec4()
        .to_array();
    [r, g, b, a].map(|v| u8::try_from(v).unwrap_or(255))
}

pub(super) fn visibility(grid: Grid, solids: &[Solid]) -> Vec<u8> {
    let mut moments = vec![Vec4::ZERO; grid.probes()];
    for solid in solids.iter().filter(|s| !s.lamp) {
        let reach = (solid.radius * 2. + 2.).min(12.);
        grid.stamp(solid, reach, |i, p, step| {
            let Some(sum) = moments.get_mut(i) else {
                return;
            };
            let distance = p.distance(solid.closest(p));
            if distance > reach {
                return;
            }
            if distance < 0.85 * step.max_element() {
                let offset = step * 0.25;
                for x in [-offset.x, offset.x] {
                    for y in [-offset.y, offset.y] {
                        for z in [-offset.z, offset.z] {
                            *sum += solid.blocking(p + Vec3::new(x, y, z), reach) * 0.125;
                        }
                    }
                }
            } else {
                *sum += solid.blocking(p, reach);
            }
        });
    }
    let mut bytes = Vec::with_capacity(grid.probes() * 5);
    let mut sky = Vec::with_capacity(grid.probes());
    for block in moments {
        let bent = (Vec3::Z + block.truncate() * 0.8).normalize_or_zero();
        let ao = 1. / (1. + 0.83 * block.w);
        let visible = 1. / (1. + 1.8 * (block.w * 0.52 - block.z * 0.48).max(0.));
        bytes.extend(pack(0.5 + 0.5 * bent, ao));
        let [_, _, _, a] = pack(Vec3::ZERO, visible);
        sky.push(a);
    }
    bytes.extend(sky);
    bytes
}

/// The floor resolves sub-probe contact shading and low emissive strips,
/// including the recessed runway lamps.
pub(super) fn floor(grid: Grid, solids: &[Solid]) -> Vec<u8> {
    let width = grid.floor;
    let step = SPAN / width as f32;
    let mut field = vec![Vec4::ZERO; grid.pixels()];
    let uv = |p: Vec3| {
        ((p - ORIGIN) / step)
            .truncate()
            .max(glam::Vec2::ZERO)
            .as_uvec2()
            .min(glam::UVec2::splat(width - 1))
    };
    for solid in solids.iter().filter(|s| s.lo.z < FLOOR_REACH) {
        let min = uv(solid.lo - FLOOR_REACH);
        let max = uv(solid.hi + FLOOR_REACH);
        for y in min.y..=max.y {
            for x in min.x..=max.x {
                let p = ORIGIN + Vec3::new(x as f32 + 0.5, y as f32 + 0.5, 0.) * step;
                let d = p.distance(solid.closest(p));
                if d >= FLOOR_REACH {
                    continue;
                }
                let falloff = (1. - d / FLOOR_REACH).powi(2);
                let Some(pixel) = field.get_mut((y * width + x) as usize) else {
                    continue;
                };
                if solid.lamp {
                    *pixel += (solid.color * (0.25 * falloff / (1. + 5. * d * d))).extend(0.);
                } else {
                    pixel.w += 1.8 * falloff / (1. + 3. * d);
                }
            }
        }
    }
    let mut bytes = Vec::with_capacity(grid.pixels() * 4);
    for value in field {
        bytes.extend(pack(value.truncate(), 1. / (1. + value.w)));
    }
    bytes
}
