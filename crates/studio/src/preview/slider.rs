//! Mouse and CLI edits share the same bounds and units.
use super::{MAX_RPM, Preview, stock_mm};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Slider {
    Speed,
    Diameter,
    Red,
    Green,
    Blue,
    Roughness,
    Metallic,
    Normal,
    Scale,
    Wear,
    Azimuth,
    Elevation,
    Temperature,
    Exposure,
    Fog,
    Indirect,
    Softness,
    Bloom,
    Yaw,
    ProbeX,
    ProbeY,
    ProbeZ,
    Radius,
    X,
    Y,
    Z,
    Width,
    Depth,
    Height,
}
use Slider::*;

pub(crate) struct Binding<'a> {
    pub name: &'static str,
    pub value: &'a mut f32,
    pub low: f32,
    pub high: f32,
    pub unit: &'static str,
}

pub(crate) fn horizontal_limit(place: tiny_throttle::world::Place) -> f32 {
    use tiny_throttle::world::Place;
    match place {
        Place::Blueprint => 100.,
        Place::Appelbacken => 512.,
        Place::Koket => 12.,
        Place::Varvet | Place::Skaret => 256.,
    }
}

impl Slider {
    pub(crate) fn bind(self, p: &mut Preview) -> Option<Binding<'_>> {
        let s = &mut p.settings;
        let [red, green, blue] = &mut s.tint;
        let span = horizontal_limit(s.place);
        let (name, value, low, high, unit) = match self {
            Speed => ("Speed", &mut p.rpm, 0., MAX_RPM, " RPM"),
            Diameter => {
                let max = stock_mm(p.drone);
                ("Diameter", &mut p.diameter, (0.6 * max).round(), max, " mm")
            }
            Red => ("Red", red, 0., 1., ""),
            Green => ("Green", green, 0., 1., ""),
            Blue => ("Blue", blue, 0., 1., ""),
            Roughness => ("Roughness", &mut s.roughness, 0., 1., ""),
            Metallic => ("Metallic", &mut s.metallic, 0., 1., ""),
            Normal => ("Normal", &mut s.normal, 0., 2., ""),
            Scale => ("Scale", &mut s.scale, 0.1, 8., "×"),
            Wear => ("Wear", &mut s.wear, 0., 1., ""),
            Azimuth => ("Azimuth", &mut s.azimuth, -180., 360., "°"),
            Elevation => ("Elevation", &mut s.elevation, 2., 89., "°"),
            Temperature => ("Temperature", &mut s.temperature, 2000., 10000., " K"),
            Exposure => ("Exposure", &mut s.exposure, 0.1, 4., "×"),
            Fog => ("Fog", &mut s.fog, 0., 4., "×"),
            Indirect => ("Indirect", &mut s.indirect, 0., 3., "×"),
            Softness => ("Softness", &mut s.softness, 0., 4., "×"),
            Bloom => ("Bloom", &mut s.bloom, 0., 3., "×"),
            Yaw => (
                "Yaw",
                &mut p.placement.selected_mut()?.yaw,
                -180.,
                180.,
                "°",
            ),
            ProbeX => (
                "Probe-X",
                p.probes.get_mut(p.probe)?.first_mut()?,
                -span,
                span,
                " m",
            ),
            ProbeY => (
                "Probe-Y",
                p.probes.get_mut(p.probe)?.get_mut(1)?,
                -span,
                span,
                " m",
            ),
            ProbeZ => (
                "Probe-Z",
                p.probes.get_mut(p.probe)?.get_mut(2)?,
                0.1,
                120.,
                " m",
            ),
            Radius => (
                "Radius",
                p.probes.get_mut(p.probe)?.last_mut()?,
                0.1,
                4.,
                "×",
            ),
            X => (
                "X",
                p.placement.selected_mut()?.bounds.first_mut()?,
                -span,
                span,
                " m",
            ),
            Y => (
                "Y",
                p.placement.selected_mut()?.bounds.get_mut(1)?,
                -span,
                span,
                " m",
            ),
            Z => (
                "Z",
                p.placement.selected_mut()?.bounds.get_mut(2)?,
                0.,
                120.,
                " m",
            ),
            Width => (
                "Width",
                p.placement.selected_mut()?.bounds.get_mut(3)?,
                0.005,
                60.,
                " m",
            ),
            Depth => (
                "Depth",
                p.placement.selected_mut()?.bounds.get_mut(4)?,
                0.005,
                60.,
                " m",
            ),
            Height => (
                "Height",
                p.placement.selected_mut()?.bounds.get_mut(5)?,
                0.005,
                60.,
                " m",
            ),
        };
        Some(Binding {
            name,
            value,
            low,
            high,
            unit,
        })
    }

    pub(crate) fn apply(self, p: &mut Preview, t: f32) {
        if let Some(b) = self.bind(p) {
            let v = b.low + (b.high - b.low) * t.clamp(0., 1.);
            *b.value = if matches!(b.unit, "°" | " K" | " mm" | " RPM") {
                v.round()
            } else {
                (v * 100.).round() / 100.
            };
        }
    }

    pub(super) fn set(p: &mut Preview, name: &str, value: &str) -> Result<(), String> {
        for slider in [
            Speed,
            Diameter,
            Red,
            Green,
            Blue,
            Roughness,
            Metallic,
            Normal,
            Scale,
            Wear,
            Azimuth,
            Elevation,
            Temperature,
            Exposure,
            Fog,
            Indirect,
            Softness,
            Bloom,
            Yaw,
            ProbeX,
            ProbeY,
            ProbeZ,
            Radius,
            X,
            Y,
            Z,
            Width,
            Depth,
            Height,
        ] {
            if let Some(b) = slider.bind(p)
                && b.name.eq_ignore_ascii_case(name)
            {
                *b.value = super::number(value, b.low, b.high)?;
                return Ok(());
            }
        }
        Err(format!("Unknown or unavailable slider: {name}"))
    }
}
