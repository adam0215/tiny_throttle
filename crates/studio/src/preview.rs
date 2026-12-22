use frottle_flight::Freestyle;
use glam::{
    Mat4, Vec3,
    camera::rh::{proj::directx, view},
};
use std::f32::consts::{FRAC_PI_2, TAU};
use tiny_throttle::world::View;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Angle {
    #[default]
    ThreeQuarter,
    Front,
    Side,
    Top,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Camera {
    pub preset: Option<Angle>,
    yaw: f32,
    elevation: f32,
    zoom: f32,
}

impl From<Angle> for Camera {
    fn from(angle: Angle) -> Self {
        let (yaw, elevation) = match angle {
            Angle::ThreeQuarter => (-55_f32.to_radians(), 37_f32.to_radians()),
            Angle::Front => (0., 0.),
            Angle::Side => (-FRAC_PI_2, 0.),
            Angle::Top => (0., FRAC_PI_2),
        };
        Self {
            preset: Some(angle),
            yaw,
            elevation,
            zoom: 1.,
        }
    }
}

impl Camera {
    pub(crate) fn orbit(&mut self, dx: f32, dy: f32) {
        self.preset = None;
        self.yaw = (self.yaw - dx * 0.009) % TAU;
        self.elevation = (self.elevation + dy * 0.009).clamp(-FRAC_PI_2, FRAC_PI_2);
    }

    pub(crate) fn zoom(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(0.52, 5.);
    }

    pub(crate) fn view(self, [w, h]: [f32; 2], blueprint: bool) -> View {
        let center = Vec3::Z * 1.45;
        let (sin, cos) = self.elevation.sin_cos();
        let horizontal = Vec3::new(self.yaw.cos(), self.yaw.sin(), 0.);
        let eye = center + 0.62 * (cos * horizontal + sin * Vec3::Z);
        // Keep a well-defined basis even directly above or below the airframe.
        let up = cos * Vec3::Z - sin * horizontal;
        let aspect = w / h;
        let half_height = (0.208 / aspect).max(0.183) / self.zoom;
        let fov = 2. * (half_height / 0.62).atan();
        View {
            showcase: !blueprint,
            fpv: false,
            vp: directx::perspective(fov, aspect, 0.007, 1200.)
                * view::look_at_mat4(eye, center, up),
            eye,
            body: Mat4::from_translation(center),
            time: 0.,
            rpm: [0.; 4],
        }
    }
}

pub(crate) const MIN_MM: f32 = 76.;
pub(crate) const MAX_RPM: f32 = 360.;
pub(crate) const STOCK_MM: f32 = (Freestyle::PROP_RADIUS_M * 2000.).round();

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Preview {
    pub camera: Camera,
    pub blueprint: bool,
    pub rpm: f32,
    pub diameter: f32,
    pub phase: f32,
}

impl Default for Preview {
    fn default() -> Self {
        Self {
            camera: Angle::ThreeQuarter.into(),
            blueprint: false,
            rpm: 0.,
            diameter: STOCK_MM,
            phase: 0.,
        }
    }
}

impl Preview {
    pub(crate) fn advance(&mut self, seconds: f32) {
        self.phase = (self.phase + seconds * self.rpm * TAU / 60.) % TAU;
    }
}

pub(crate) const HELP: &str = "cargo studio [render [YAW ELEVATION ZOOM] | get | view three-quarter|front|side|top | orbit YAW_DEG ELEVATION_DEG | zoom 0.52..5 | scene studio|blueprint | rpm 0..360 | diameter 76..127 | phase 0..360 | reset | reload | capture | quit]";

fn number(input: &str, low: f32, high: f32) -> Result<f32, String> {
    input
        .parse::<f32>()
        .ok()
        .filter(|v| (low..=high).contains(v))
        .ok_or_else(|| format!("Expected a number in {low}..={high}"))
}

impl Preview {
    pub(crate) fn command(&mut self, command: &str) -> Result<(), String> {
        match command.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["get"] => (),
            ["view", angle] => {
                self.camera = match *angle {
                    "three-quarter" => Angle::ThreeQuarter,
                    "front" => Angle::Front,
                    "side" => Angle::Side,
                    "top" => Angle::Top,
                    _ => return Err(HELP.into()),
                }
                .into();
            }
            ["orbit", yaw, elevation] => {
                self.camera = Camera {
                    preset: None,
                    yaw: number(yaw, -360., 360.)?.to_radians(),
                    elevation: number(elevation, -90., 90.)?.to_radians(),
                    zoom: self.camera.zoom,
                };
            }
            ["zoom", scale] => self.camera.zoom = number(scale, 0.52, 5.)?,
            ["scene", "studio"] => self.blueprint = false,
            ["scene", "blueprint"] => self.blueprint = true,
            ["rpm", speed] => self.rpm = number(speed, 0., MAX_RPM)?,
            ["diameter", mm] => self.diameter = number(mm, MIN_MM, STOCK_MM)?,
            ["phase", degrees] => {
                self.phase = number(degrees, 0., 360.)?.to_radians();
                self.rpm = 0.;
            }
            ["reset"] => *self = Self::default(),
            _ => return Err(HELP.into()),
        }
        Ok(())
    }

    pub(crate) fn state(self, revision: u64) -> String {
        let c = self.camera;
        let scene = if self.blueprint {
            "blueprint"
        } else {
            "studio"
        };
        format!(
            r#"{{"model":"freestyle","revision":{revision},"scene":"{scene}","yaw":{:.3},"elevation":{:.3},"zoom":{:.3},"rpm":{},"diameter_mm":{},"phase":{:.3}}}"#,
            c.yaw.to_degrees(),
            c.elevation.to_degrees(),
            c.zoom,
            self.rpm,
            self.diameter,
            self.phase.to_degrees()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_keep_all_rotor_discs_visible() {
        for angle in [Angle::ThreeQuarter, Angle::Front, Angle::Side, Angle::Top] {
            for size in [[520., 900.], [940., 720.], [1450., 560.]] {
                let v = Camera::from(angle).view(size, false);
                for x in [-0.075, 0.075] {
                    for y in [-0.084, 0.084] {
                        for i in 0..36 {
                            let (sin, cos) = (i as f32 * TAU / 36.).sin_cos();
                            let tip = Vec3::new(x + 0.0635 * cos, y + 0.0635 * sin, 0.02);
                            let ndc = (v.vp * v.body).project_point3(tip);
                            assert!(
                                ndc.is_finite() && ndc.truncate().abs().max_element() < 1.,
                                "{angle:?} {size:?} {ndc}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn commands_are_absolute_and_invalid_input_preserves_the_view() -> Result<(), String> {
        let mut p = Preview::default();
        p.command("orbit 90 -90")?;
        p.command("zoom 2")?;
        p.command("rpm 60")?;
        p.advance(0.25);
        assert!((p.phase - FRAC_PI_2).abs() < 1e-5);
        p.command("phase 45")?;
        p.advance(1.);
        assert!((p.phase - FRAC_PI_2 * 0.5).abs() < 1e-5);
        let before = p;
        for cmd in [
            "orbit 30 NaN",
            "rpm -1",
            "zoom inf",
            "diameter 0",
            "scene x",
        ] {
            assert!(p.command(cmd).is_err());
            assert_eq!(p, before);
        }
        p.command("reset")?;
        assert_eq!(p, Preview::default());
        Ok(())
    }
}
