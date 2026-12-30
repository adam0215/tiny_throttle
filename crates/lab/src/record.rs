//! Write borrowed observations straight to the trace buffer. Keep the existing
//! JSON field order and the full decimal expansion of each single-precision value.
use crate::Result;
use frottle_flight::{Body, Course, Quad};
use serde::{Serialize, Serializer, ser::SerializeMap};
use std::io::{self, Write};

struct Decimals;

impl serde_json::ser::Formatter for Decimals {
    fn write_f32<W: ?Sized + Write>(&mut self, out: &mut W, value: f32) -> io::Result<()> {
        self.write_f64(out, f64::from(value))
    }
}

pub(super) struct Sample<'a> {
    pub tick: u32,
    pub body: Body,
    pub quad: Option<&'a Quad>,
    pub first: &'a [Option<u32>],
    pub course: Course<'a>,
    pub peak: f32,
}

impl Sample<'_> {
    pub(super) fn write(&self, out: &mut impl Write, name: Option<&str>) -> Result<()> {
        let mut json = serde_json::Serializer::with_formatter(&mut *out, Decimals);
        let mut fields = json.serialize_map(None)?;
        if self.quad.is_none() {
            fields.serialize_entry("first_contact_ticks", self.first)?;
        }
        if let Some(name) = name {
            fields.serialize_entry("name", name)?;
            fields.serialize_entry("ok", &true)?;
        }
        fields.serialize_entry("orientation_xyzw", &self.body.orientation_xyzw())?;
        fields.serialize_entry("position_m", &self.body.position_m())?;
        if let Some(q) = self.quad {
            let telemetry = Telemetry {
                airflow: q.airflow(),
                airspeed_mps: q.airspeed_mps(),
                body_rates_dps: q.body_rates_dps(),
                crashed: q.crashed(),
                current_a: q.current_a(),
                drone: q.drone().id(),
                height_agl_m: self.course.at_time(q.elapsed_s()).height(q.position_m()),
                impact_mps: q.impact_mps(),
                motor_load: q.motor_load(),
                peak_impact_mps: self.peak,
                rotor_loss: q.rotor_loss(),
                rpm: q.rpm(),
                voltage_v: q.voltage_v(),
                water_drag_ns: q.water_drag_ns(),
                water_impact_mps: q.water_impact_mps(),
                wind_mps: q.wind_mps(),
            };
            fields.serialize_entry("quad", &telemetry)?;
        }
        fields.serialize_entry(if name.is_some() { "ticks" } else { "tick" }, &self.tick)?;
        fields.serialize_entry("velocity_mps", &self.body.velocity_mps())?;
        fields.end()?;
        out.write_all(b"\n")?;
        Ok(())
    }
}

#[derive(Serialize)]
struct Telemetry {
    airflow: [f32; 2],
    airspeed_mps: f32,
    body_rates_dps: [f32; 3],
    crashed: bool,
    current_a: f32,
    drone: &'static str,
    height_agl_m: f32,
    impact_mps: f32,
    motor_load: [f32; 4],
    peak_impact_mps: f32,
    rotor_loss: [f32; 4],
    rpm: [f32; 4],
    voltage_v: f32,
    water_drag_ns: [f32; 3],
    water_impact_mps: f32,
    wind_mps: [f32; 3],
}
