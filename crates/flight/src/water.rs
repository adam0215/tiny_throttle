//! Low-frequency free surface shared by the fixed-step simulation, audio and
//! the coastal shader. Micro-ripple normal maps never participate in contact.
mod gauge;
mod ripple;
use gauge::Bands;
pub use gauge::{Incident, WaveGauge};
use glam::{Vec2, Vec3, Vec4};
pub use ripple::{Ripple, WakePatch};

/// Two complex amplitudes in metres. Cosine and sine at each frequency
/// share one spatial interpolation, including the derivatives at contact.
#[derive(Clone, Copy)]
struct Scattering<'a> {
    rows: &'a [[u8; 4]],
    width: usize,
    origin: Vec2,
    pitch: f32,
}

impl Scattering<'_> {
    #[inline]
    fn sample(self, p: Vec2, time: f32) -> (f32, Vec2, f32, Vec2) {
        let uv = (p - self.origin) / self.pitch;
        let edge = Vec2::new(self.width as f32, (self.rows.len() / self.width) as f32) - 1.;
        if !uv.cmpge(Vec2::ZERO).all() || !uv.cmplt(edge).all() {
            return (0., Vec2::ZERO, 0., Vec2::ZERO);
        }
        let [x, y] = uv.as_uvec2().to_array();
        let k = x as usize + y as usize * self.width;
        let [u, v] = uv.fract().to_array();
        let [a, b, c, d] = [k, k + 1, k + self.width, k + self.width + 1].map(|i| {
            let rgba = self.rows.get(i).copied().unwrap_or([128; 4]);
            Vec4::from_array(rgba.map(|n| (f32::from(n) - 128.) * WaterField::RESPONSE_UNIT_M))
        });
        let mixed = d - c - b + a;
        let value = a + u * (b - a) + v * (c - a + u * mixed);
        let [low, high] = WaterField::response_omega();
        let [l, h] = [low, high].map(|w| Vec2::from_angle(w * time));
        let phase = Vec4::new(l.x, l.y, h.x, h.y);
        let rate = Vec4::new(-low * l.y, low * l.x, -high * h.y, high * h.x);
        let derivative = |coeff: Vec4| {
            Vec2::new(coeff.dot(b - a + v * mixed), coeff.dot(c - a + u * mixed)) / self.pitch
        };
        // Deep-water potential at the surface is (∂h/∂t)/k. Its gradient
        // recovers horizontal velocity even where incident and reflected
        // slopes cancel and the water oscillates in a standing wave.
        let [a, b] = WaterField::RESPONSE_BANDS.map(|wave| wave.radians_per_m);
        let orbital = derivative(rate / Vec4::new(a, a, b, b));
        (
            phase.dot(value),
            derivative(phase),
            rate.dot(value),
            orbital,
        )
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WaterCell {
    /// Signed distance from the bed to mean level. Dry land is negative.
    pub depth_m: f32,
    pub amplitude: f32,
    pub current_mps: [f32; 2],
    pub phase_m: f32,
    pub reflected: f32,
    pub shore_m: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WaterSample {
    pub height_m: f32,
    /// Partial derivatives of height with respect to world x and y.
    pub slope: [f32; 2],
    pub velocity_mps: [f32; 3],
    pub current_mps: [f32; 2],
    /// Local time derivative of elevation at a fixed point.
    pub rise_mps: f32,
    pub depth_m: f32,
    pub amplitude: f32,
    pub shore_m: f32,
    pub breaking: f32,
}

impl WaterSample {
    pub(crate) fn normal(self) -> Vec3 {
        (-Vec2::from_array(self.slope)).extend(1.).normalize()
    }
}

/// One directional component, with gravity dispersion in deep water.
/// The renderer specializes its wave evaluator from these same constants.
#[derive(Clone, Copy)]
pub struct WaterBand {
    pub direction: [f32; 2],
    pub radians_per_m: f32,
    pub amplitude_m: f32,
    pub delay_s: f32,
    pub echo: bool,
}

const fn band(direction: [f32; 2], radians_per_m: f32, mm: f32, delay_s: f32) -> WaterBand {
    WaterBand {
        direction,
        radians_per_m,
        amplitude_m: mm * 0.001,
        delay_s,
        echo: false,
    }
}

const fn envelope(mut bands: &[WaterBand]) -> f32 {
    let mut height = 0.;
    while let [first, rest @ ..] = bands {
        height += first.amplitude_m;
        bands = rest;
    }
    height
}

#[derive(Clone, Copy)]
pub struct WaterField<'a> {
    rows: &'a [WaterCell],
    chop: bool,
    scattering: Option<Scattering<'a>>,
    wake: Option<WakePatch<'a>>,
    pub(crate) moorings: &'a [crate::Mooring],
    width: usize,
    pitch: f32,
    pub(crate) level_m: f32,
    pub(crate) time: f32,
}

impl<'a> WaterField<'a> {
    // Separate travel directions and periods avoid a stationary checkerboard
    // of crests. Only the return of the primary swell follows the echo field.
    pub const BANDS: [WaterBand; 6] = [
        band([0.8, 0.6], 1.31, 21., 0.),
        band([0.986, 0.166], 1.651, 15., 0.66),
        band([-0.385, 0.923], 2.93, 9., 3.1),
        band([0.328, 0.945], 2.473, 6., 2.61),
        band([0.736, -0.677], 4.117, 5., 1.27),
        WaterBand {
            echo: true,
            ..band([-0.8, -0.6], 1.31, 21., 0.)
        },
    ];

    // Short, crossing wind seas between the swell and the optical ripples.
    // The shortest wavelength is 50 cm, eight samples on the harbour grid
    // used for the near surface. Keep sheltered channels on the swell alone.
    pub const CHOP: [WaterBand; 3] = [
        band([0.740, 0.673], 6.42, 10.5, 0.34),
        band([0.964, -0.266], 9.37, 6.1, 1.52),
        band([0.270, 0.963], 12.60, 3.9, 1.70),
    ];

    // Stationary, long-scale changes in propagation direction. X and Y
    // offsets are in metres, the two phase gradients in radians per metre.
    pub const REFRACTION: [([f32; 2], f32); 2] = [([0.078, -0.165], 2.15), ([0.181, 0.07], 1.58)];

    // The harbour solves the long swell and the shorter cross sea.
    pub const RESPONSE_BANDS: [WaterBand; 2] = [Self::BANDS[0], Self::BANDS[2]];
    pub fn response_omega() -> [f32; 2] {
        Self::RESPONSE_BANDS.map(|b| Vec2::splat(9.81 * b.radians_per_m).sqrt().x)
    }
    pub const RESPONSE_UNIT_M: f32 = 0.000_125;
    // Each signed byte is at most 16 mm. Two complex pairs can contribute
    // 2 * sqrt(2) * 16 mm even when both frequencies arrive in phase.
    pub const MAX_RETURN_M: f32 = 0.046;
    pub const MAX_RISE_M: f32 = Self::MAX_SWELL_M + Self::MAX_RETURN_M;
    pub const MAX_SWELL_M: f32 = envelope(&Self::BANDS) + envelope(&Self::CHOP);

    pub fn new(rows: &'a [WaterCell], width: usize, pitch: f32, level_m: f32) -> Option<Self> {
        (width >= 2
            && width.checked_mul(width) == Some(rows.len())
            && pitch.is_finite()
            && pitch > 0.
            && level_m.is_finite())
        .then_some(Self {
            rows,
            chop: false,
            scattering: None,
            wake: None,
            moorings: &[],
            width,
            pitch,
            level_m,
            time: 0.,
        })
    }

    #[must_use]
    pub fn with_chop(mut self, enabled: bool) -> Self {
        self.chop = enabled;
        self
    }

    #[must_use]
    pub fn with_wake(mut self, patch: WakePatch<'a>) -> Self {
        self.wake = Some(patch);
        self
    }

    pub(crate) fn background(mut self) -> Self {
        self.wake = None;
        self
    }

    pub(crate) fn crest(self) -> f32 {
        self.level_m + Self::MAX_RISE_M + self.wake.map_or(0., |_| Ripple::LIMIT_M)
    }

    /// Fixtures use the same zero-based ordering as this slice.
    #[must_use]
    pub fn with_moorings(mut self, moorings: &'a [crate::Mooring]) -> Self {
        self.moorings = moorings;
        self
    }

    pub fn moorings(self) -> &'a [crate::Mooring] {
        self.moorings
    }

    /// Attach the precomputed response to incident waves. The outer row
    /// and column on each side must fade to neutral (128 in all channels).
    pub fn with_scattering(
        mut self,
        rows: &'a [[u8; 4]],
        width: usize,
        origin: [f32; 2],
        pitch: f32,
    ) -> Option<Self> {
        let origin = Vec2::from_array(origin);
        if width < 2
            || !rows.len().is_multiple_of(width)
            || rows.len() / width < 2
            || !origin.is_finite()
            || !(pitch.is_finite() && pitch > 0.)
        {
            return None;
        }
        self.scattering = Some(Scattering {
            rows,
            width,
            origin,
            pitch,
        });
        Some(self)
    }

    pub fn sample(self, x: f32, y: f32, seconds: f32) -> WaterSample {
        self.surface::<true, true>(Vec2::new(x, y), seconds, None)
    }

    /// The launch of a breaker needs slope and rise, without particle motion.
    pub fn incident(self, x: f32, y: f32, seconds: f32) -> Incident {
        self.surface::<true, false>(Vec2::new(x, y), seconds, None)
            .into()
    }

    /// Height and water depth for a sight line or a mooring.
    pub fn height_depth(self, x: f32, y: f32, seconds: f32) -> (f32, f32) {
        let s = self.surface::<false, false>(Vec2::new(x, y), seconds, None);
        (s.height_m, s.depth_m)
    }

    #[inline]
    fn surface<const GRADIENTS: bool, const VELOCITY: bool>(
        self,
        p: Vec2,
        seconds: f32,
        gauge: Option<&mut WaveGauge>,
    ) -> WaterSample {
        let edge = (self.width - 1) as f32;
        let uv = p / self.pitch + 0.5 * edge;
        let at = uv.clamp(Vec2::ZERO, Vec2::splat(edge));
        let [ix, iy] = at
            .floor()
            .as_uvec2()
            .to_array()
            .map(|n| (n as usize).min(self.width - 2));
        let [u, v] = (at - Vec2::new(ix as f32, iy as f32)).to_array();
        let k = ix + iy * self.width;
        let cells = [k, k + 1, k + self.width, k + self.width + 1]
            .map(|i| self.rows.get(i).copied().unwrap_or_default());
        let derivative = Vec2::select(uv.cmpeq(at), Vec2::splat(self.pitch.recip()), Vec2::ZERO);
        let filter = |value: fn(WaterCell) -> f32| {
            let [a, b, c, d] = cells.map(value);
            let mixed = d - c - b + a;
            let f = a + u * (b - a) + v * (c - a + u * mixed);
            (
                f,
                derivative * Vec2::new(b - a + v * mixed, c - a + u * mixed),
            )
        };
        let (gain, fade) = filter(|c| c.amplitude);
        let (echo, echo_gradient) = filter(|c| c.reflected);
        let Bands {
            h,
            slope,
            rise,
            drift,
        } = if gain != 0. || (GRADIENTS && fade != Vec2::ZERO) {
            Bands::at::<GRADIENTS, VELOCITY>(
                p,
                seconds,
                filter(|c| c.phase_m),
                (echo, echo_gradient),
                self.chop,
                gauge,
            )
        } else {
            Bands::default()
        };
        let (returned, tilt, speed, orbital) = self
            .scattering
            .map_or((0., Vec2::ZERO, 0., Vec2::ZERO), |s| s.sample(p, seconds));
        let (ripple, bank, rate, local) = self
            .wake
            .map_or((0., Vec2::ZERO, 0., Vec2::ZERO), |w| w.sample(p, seconds));
        let elevation = h * gain + returned + ripple;
        let depth_m = filter(|c| c.depth_m).0 + elevation;
        let height_m = self.level_m + elevation;
        if !GRADIENTS {
            return WaterSample {
                height_m,
                depth_m,
                ..WaterSample::default()
            };
        }
        let slope = slope * gain + fade * h + tilt + bank;
        let rise = rise * gain + speed + rate;
        if !VELOCITY {
            return WaterSample {
                height_m,
                depth_m,
                slope: slope.into(),
                rise_mps: rise,
                ..WaterSample::default()
            };
        }
        let shore = filter(|c| c.shore_m).0;
        let current = Vec2::new(
            filter(|c| c.current_mps[0]).0,
            filter(|c| c.current_mps[1]).0,
        );
        let flow = current + drift * gain + orbital + local;
        let t = (shore / 2.4).clamp(0., 1.);
        let edge = 1. - t * t * (3. - 2. * t);
        let strength = (slope.length() * 5. + rise.abs() * 1.5) * edge * (0.6 + 0.4 * echo);
        WaterSample {
            height_m,
            slope: slope.into(),
            // The moving particle must remain on the graph z = h(x,y,t).
            velocity_mps: flow.extend(rise + flow.dot(slope)).into(),
            current_mps: current.into(),
            rise_mps: rise,
            depth_m,
            amplitude: gain,
            shore_m: shore,
            breaking: if depth_m > 0. {
                strength.clamp(0., 1.)
            } else {
                0.
            },
        }
    }

    /// Static camera and audio rays can skip the entire air column above
    /// the largest crest. Only refine the first bracket that enters water.
    pub(crate) fn clearance(self, p: Vec3, delta: Vec3, limit: f32) -> f32 {
        let top = self.crest();
        let end = p.z + delta.z * limit;
        if p.z.min(end) > top {
            return limit;
        }
        if delta.x == 0. && delta.y == 0. {
            let (height, depth) = self.height_depth(p.x, p.y, self.time);
            return if depth <= 0. {
                limit
            } else if p.z < height {
                0.
            } else if end < height {
                (height - p.z) / delta.z
            } else {
                limit
            };
        }
        let start = if p.z > top { (top - p.z) / delta.z } else { 0. };
        let gap = |t: f32| {
            let at = p + delta * t;
            let (height, depth) = self.height_depth(at.x, at.y, self.time);
            (at.z - height).max(-depth)
        };
        let mut lo = start;
        let mut a = gap(lo);
        if a < 0. {
            return lo;
        }
        let n = self.intervals(delta * (limit - start));
        for i in 1..=n {
            let mut hi = start + (limit - start) * (i as f32 / n as f32);
            let mut b = gap(hi);
            if b < 0. {
                for _ in 0..7 {
                    let mid = 0.5 * (lo + hi);
                    let m = gap(mid);
                    if m < 0. {
                        hi = mid;
                        b = m;
                    } else {
                        lo = mid;
                        a = m;
                    }
                }
                return lo + (hi - lo) * (a / (a - b));
            }
            lo = hi;
            a = b;
        }
        limit
    }

    /// Resolve half a local cell on short sweeps, keeping a hard cap on
    /// long camera and acoustic rays.
    pub(crate) fn intervals(self, delta: Vec3) -> u32 {
        let spacing = self.wake.map_or(0.125, |w| w.spacing().min(0.125));
        Vec3::splat(delta.truncate().length() / spacing)
            .ceil()
            .as_uvec3()
            .x
            .clamp(1, 512)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Course, HeightField, Input, Quad, STEP, Tune};

    #[test]
    fn reflected_crossing_has_the_expected_height_slope_and_vertical_speed()
    -> Result<(), &'static str> {
        let sea = [WaterCell {
            depth_m: 2.,
            ..WaterCell::default()
        }; 4];
        let base = WaterField::new(&sea, 2, 1., 0.).ok_or("sea")?;
        let mut response = [[128; 4]; 16];
        // At t=0 the cosine terms add, and only the sine terms contribute
        // to speed. The ramp rises 8 mm over 0.5 m, with a flat cross wave.
        response[5] = [160, 144, 144, 128];
        response[6] = [224, 144, 144, 128];
        response[9] = response[5];
        response[10] = response[6];
        let field = base
            .with_scattering(&response, 4, [0.; 2], 0.5)
            .ok_or("response")?;
        let s = field.sample(0.75, 0.75, 0.);
        assert!((s.height_m - 0.010).abs() < 1e-6);
        assert!(
            (s.slope[0] - 0.016).abs() < 1e-6 && s.slope[1].abs() < 1e-6,
            "{s:?}"
        );
        assert!((s.rise_mps - 0.002 * (9.81_f32 * 1.31).sqrt()).abs() < 1e-6);
        assert_eq!(field.sample(-0.2, 0.5, 0.).height_m, 0.);
        let period = core::f32::consts::TAU / (9.81_f32 * 1.31).sqrt();
        let quarter = field.sample(0.75, 0.75, 0.25 * period);
        assert!(quarter.slope[0].abs() < 1e-6);
        assert!((quarter.velocity_mps[0] + 0.016 * (9.81_f32 / 1.31).sqrt()).abs() < 1e-6);
        assert!(base.with_scattering(&response, 3, [0.; 2], 0.5).is_none());
        Ok(())
    }

    #[test]
    fn a_long_raking_ray_meets_the_first_tall_crest() -> Result<(), &'static str> {
        let cells = [WaterCell {
            amplitude: 1.,
            depth_m: 4.,
            ..WaterCell::default()
        }; 4];
        let ocean = Course {
            water: Some(WaterField::new(&cells, 2, 1., 0.).ok_or("surface")?),
            ..Course::default()
        };
        // Solving the five travelling sines at t=0 gives the first 42 mm
        // crossing at x = -7.996556 m, using double precision.
        let t = ocean.clearance([-10., 0., 0.042], [15., 0., 0.042], 0.);
        assert!((25. * t - 2.003_444).abs() < 0.001, "{t}");
        Ok(())
    }

    #[test]
    fn analytic_derivatives_include_the_spatial_variation_of_the_shore() -> Result<(), &'static str>
    {
        let cells = [0.2, 0.4, 0.95, 0.65].map(|a| WaterCell {
            depth_m: 3. + a,
            amplitude: a,
            phase_m: a * 0.43,
            reflected: a * 0.75,
            current_mps: [0.31, -0.6],
            shore_m: 0.23,
        });
        let field = WaterField::new(&cells, 2, 2., 0.).ok_or("surface")?;
        for field in [field, field.with_chop(true)] {
            let (x, y, t) = (0.23, -0.49, 0.76);
            let sample = field.sample(x, y, t);
            let h = |dx, dy, dt| field.sample(x + dx, y + dy, t + dt).height_m;
            let e = 0.001;
            let [sx, sy] = sample.slope;
            for (calculated, delta) in [
                (sx, h(e, 0., 0.) - h(-e, 0., 0.)),
                (sy, h(0., e, 0.) - h(0., -e, 0.)),
                (sample.rise_mps, h(0., 0., e) - h(0., 0., -e)),
            ] {
                assert!((calculated - delta / (2. * e)).abs() < 0.00005);
            }
            let [u, v, w] = sample.velocity_mps;
            let moving = (h(u * e, v * e, e) - h(-u * e, -v * e, -e)) / (2. * e);
            assert!((w - moving).abs() < 0.00005);
            assert!((sample.depth_m - 3. - sample.amplitude - sample.height_m).abs() < 0.00001);
            assert!(sample.breaking > 0.);
        }
        Ok(())
    }

    #[test]
    fn swept_camera_and_height_follow_crests_and_troughs_at_the_selected_instant()
    -> Result<(), &'static str> {
        let cells = [WaterCell {
            amplitude: 1.,
            depth_m: 4.,
            shore_m: 30.,
            ..WaterCell::default()
        }; 4];
        let field = WaterField::new(&cells, 2, 2., 0.).ok_or("sea")?;
        let ocean = Course {
            sea: true,
            water: Some(field),
            ..Course::default()
        };
        for x in [-2., 1.] {
            for time in [0., 1.4, 27.5] {
                let z = field.sample(x, 0., time).height_m;
                let course = ocean.at_time(time);
                assert!((course.height([x, 0., 1.]) - (1. - z)).abs() < 0.000001);
                let t = course.clearance([x, 0., 1.], [x, 0., -1.], 0.);
                assert!((t - (1. - z) * 0.5).abs() < 0.000001);
            }
        }
        assert!(ocean.height([-5.7, 0., 1.]) > 1.035);
        assert!(ocean.height([-7.6, 0., 1.]) < 0.952);
        assert_eq!(field.sample(-2., 0., 0.).breaking, 0.);
        Ok(())
    }

    #[test]
    fn a_dry_bank_below_the_stream_datum_is_not_flooded() -> Result<(), &'static str> {
        let cells = [WaterCell {
            amplitude: 1.,
            depth_m: -20.,
            ..WaterCell::default()
        }; 4];
        let field = WaterField::new(&cells, 2, 1., 10.).ok_or("dry")?;
        let course = Course {
            water: Some(field),
            terrain: HeightField::new(&[8.; 4], 2, 1.),
            ..Course::default()
        };
        let mut quad = Quad::new([0., 0., 8.15], 0.);
        for _ in 0..150 {
            quad.step_in(Input::default(), &Tune::default(), course);
        }
        assert!(!quad.crashed());
        assert!((quad.position_m()[2] - 8.0451).abs() < 0.001);
        assert_eq!(field.sample(0., 0., 0.).breaking, 0.);
        Ok(())
    }

    #[test]
    fn respawning_keeps_world_time_and_resets_contact_energy() -> Result<(), &'static str> {
        let cells = [WaterCell {
            amplitude: 1.,
            depth_m: 0.75,
            ..WaterCell::default()
        }; 4];
        let field = WaterField::new(&cells, 2, 1., 10.).ok_or("stream")?;
        let course = Course {
            water: Some(field),
            ..Course::default()
        };
        let mut quad = Quad::new([5.85, 0., 10.080_06], 0.);
        quad.step_in(Input::default(), &Tune::default(), course);
        assert!(!quad.crashed());
        quad.step_in(Input::default(), &Tune::default(), course);
        assert!(quad.crashed());
        assert!((0.156..0.162).contains(&quad.water_impact_mps()));
        quad.respawn([0., 0., 15.], 0.);
        assert_eq!(quad.elapsed_s(), 2. * STEP.as_secs_f32());
        assert_eq!(quad.water_impact_mps(), 0.);
        assert!(!quad.crashed());
        Ok(())
    }
}
