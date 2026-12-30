//! Parse once, replay fixed ticks, compare observations at segment boundaries.
use crate::Result;
use frottle_flight::{
    Body, Control, Course, Drone, Fixture, HeightField, Input, Obstacle, Quad, Tune, WaterCell,
    WaterField,
};
use frottle_frame::{Bounds, Instance, InstanceId};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    name: String,
    quad: Option<Setup>,
    wind_mps: Option<[f32; 3]>,
    water: Option<Water>,
    terrain: Option<Terrain>,
    position_m: [f32; 3],
    #[serde(default)]
    velocity_mps: [f32; 3],
    #[serde(default)]
    boxes: Vec<BoxSpec>,
    #[serde(default)]
    fixtures: Vec<FixtureSpec>,
    #[serde(default)]
    canopies: Vec<CanopySpec>,
    segments: Vec<Segment>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CanopySpec {
    center_m: [f32; 3],
    size_m: [f32; 3],
    rotation_xyzw: Option<[f32; 4]>,
    drag_per_m: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Terrain {
    width: usize,
    pitch_m: f32,
    heights_m: Vec<f32>,
}

impl Terrain {
    fn field(&self) -> Result<HeightField<'_>> {
        HeightField::new(&self.heights_m, self.width, self.pitch_m)
            .filter(|_| self.heights_m.iter().all(|v| v.is_finite()))
            .ok_or_else(|| "expected a square, finite terrain grid with positive spacing".into())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Shape {
    Box,
    Cylinder,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureSpec {
    shape: Shape,
    center_m: [f32; 3],
    size_m: [f32; 3],
    rotation_xyzw: Option<[f32; 4]>,
    #[serde(default)]
    floating: bool,
}

impl FixtureSpec {
    fn fixture(self, moorings: &mut Vec<frottle_flight::Mooring>) -> Result<Fixture> {
        let part = Fixture::new(
            self.center_m,
            self.size_m,
            self.rotation_xyzw.unwrap_or([0., 0., 0., 1.]),
            matches!(self.shape, Shape::Cylinder),
        )
        .ok_or("expected positive fixture extents and a unit rotation")?;
        if !self.floating {
            return Ok(part);
        }
        let [x, y, _] = self.center_m;
        let [length, width, _] = self.size_m;
        let mooring = frottle_flight::Mooring::new(
            [x, y, 0.],
            [length * 0.4, 0.],
            [0., width * 0.4],
            0.,
            0.05,
        )
        .ok_or("invalid floating waterplane")?;
        let index = u8::try_from(moorings.len()).map_err(|_| "too many floating fixtures")?;
        moorings.push(mooring);
        Ok(mooring.attach(part, index))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Water {
    level_m: f32,
    depth_m: f32,
    amplitude: f32,
    #[serde(default)]
    chop: bool,
    #[serde(default)]
    current_mps: [f32; 2],
    #[serde(default)]
    reflected: f32,
    response: Option<[u8; 4]>,
    wake: Option<Wake>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wake {
    height_m: f32,
    rise_mps: f32,
}

impl Water {
    fn patch(&self) -> Result<[WaterCell; 4]> {
        if !self.level_m.is_finite()
            || !(0. ..=10000.).contains(&self.depth_m)
            || !(0. ..=1.).contains(&self.amplitude)
            || !(0. ..=1.).contains(&self.reflected)
            || !self.current_mps.iter().all(|v| v.is_finite())
        {
            return Err("invalid water level, depth, amplitude, reflection or current".into());
        }
        Ok([WaterCell {
            depth_m: self.depth_m,
            amplitude: self.amplitude,
            current_mps: self.current_mps,
            reflected: self.reflected,
            ..WaterCell::default()
        }; 4])
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Setup {
    drone: Option<String>,
    rates_dps: Option<[f32; 3]>,
    center_dps: Option<[f32; 3]>,
    expo: Option<[f32; 3]>,
    throttle_mid: Option<f32>,
    throttle_expo: Option<f32>,
}

impl Setup {
    fn tune(self) -> Result<Tune> {
        let drone = match self.drone {
            Some(id) => Drone::from_id(&id).ok_or_else(|| format!("unknown drone {id}"))?,
            None => Drone::default(),
        };
        let defaults = Tune::for_drone(drone);
        let tune = Tune {
            rates: self.rates_dps.unwrap_or(defaults.rates),
            center: self.center_dps.unwrap_or(defaults.center),
            expo: self.expo.unwrap_or(defaults.expo),
            throttle_mid: self.throttle_mid.unwrap_or(defaults.throttle_mid),
            throttle_expo: self.throttle_expo.unwrap_or(defaults.throttle_expo),
            ..defaults
        };
        for ((rate, center), expo) in tune.rates.into_iter().zip(tune.center).zip(tune.expo) {
            if !(0.0..=2000.).contains(&rate)
                || !(0.0..=rate).contains(&center)
                || !(0.0..=1.).contains(&expo)
            {
                return Err("invalid quad rates, centre sensitivity or expo".into());
            }
        }
        if !(Tune::MID_RANGE.0..=Tune::MID_RANGE.1).contains(&tune.throttle_mid)
            || !(Tune::EXPO_RANGE.0..=Tune::EXPO_RANGE.1).contains(&tune.throttle_expo)
        {
            return Err("invalid throttle mid or expo".into());
        }
        Ok(tune)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoxSpec {
    id: u32,
    min_m: [f32; 3],
    max_m: [f32; 3],
    /// Omit to require no contact throughout the replay.
    first_contact_tick: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Segment {
    ticks: u32,
    throttle: f32,
    rates_dps: Option<[f32; 3]>,
    axes: Option<[f32; 3]>,
    expect: Option<Expected>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expected {
    position_m: Option<[f32; 3]>,
    velocity_mps: Option<[f32; 3]>,
    body_rates_dps: Option<[f32; 3]>,
    rpm: Option<[f32; 4]>,
    airflow: Option<[f32; 2]>,
    wind_mps: Option<[f32; 3]>,
    airspeed_mps: Option<f32>,
    current_a: Option<f32>,
    voltage_v: Option<f32>,
    rotor_loss: Option<[f32; 4]>,
    motor_load: Option<[f32; 4]>,
    crashed: Option<bool>,
    peak_impact_mps: Option<f32>,
    water_impact_mps: Option<f32>,
    water_drag_ns: Option<[f32; 3]>,
    height_agl_m: Option<f32>,
    clearance: Option<Clearance>,
    /// World direction of the drone's local +Z axis.
    up: Option<[f32; 3]>,
    forward: Option<[f32; 3]>,
    view: Option<View>,
    #[serde(default)]
    tolerance: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct View {
    radius_m: f32,
    visible_ids: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Clearance {
    offset_m: [f32; 3],
    #[serde(default)]
    radius_m: f32,
    free_fraction: f32,
}

impl Clearance {
    fn measure(&self, from: [f32; 3], course: Course<'_>) -> Result<f32> {
        let [x, y, z] = from;
        let [dx, dy, dz] = self.offset_m;
        let to = [x + dx, y + dy, z + dz];
        if !to.into_iter().all(f32::is_finite)
            || !self.radius_m.is_finite()
            || self.radius_m < 0.
            || !(0. ..=1.).contains(&self.free_fraction)
        {
            return Err("invalid clearance offset, radius or free fraction".into());
        }
        Ok(course.clearance(from, to, self.radius_m))
    }
}

impl Expected {
    fn verify(
        &self,
        tick: u32,
        body: Body,
        objects: &[Instance],
        quad: Option<&Quad>,
        peak: f32,
        course: Course<'_>,
    ) -> Result<()> {
        if !self.tolerance.is_finite() || self.tolerance < 0. {
            return Err("expected a nonnegative finite tolerance".into());
        }
        let mut checked = false;
        let mut compare = |field: &str,
                           expected: &[f32],
                           actual: &[f32],
                           range: std::ops::RangeInclusive<f32>|
         -> Result<()> {
            checked = true;
            if expected.len() != actual.len()
                || !expected.iter().zip(actual).all(|(&want, &got)| {
                    range.contains(&want) && got.is_finite() && (want - got).abs() <= self.tolerance
                })
            {
                return Err(format!(
                    "tick {tick}, {field}: expected {expected:?} ± {}, got {actual:?}",
                    self.tolerance
                )
                .into());
            }
            Ok(())
        };

        // Only a requested channel needs a measurement. A missing quad has
        // no wind, RPM or impact observations to compare against.
        const NEED_QUAD: &str = "quad expectations require a quad setup";
        let craft = quad.ok_or(NEED_QUAD);
        for (field, expected, actual) in [
            ("position_m", self.position_m, Some(body.position_m())),
            ("velocity_mps", self.velocity_mps, Some(body.velocity_mps())),
            ("up", self.up, Some(body.up())),
            ("forward", self.forward, Some(body.forward())),
            ("wind_mps", self.wind_mps, quad.map(Quad::wind_mps)),
            (
                "water_drag_ns",
                self.water_drag_ns,
                quad.map(Quad::water_drag_ns),
            ),
            (
                "body_rates_dps",
                self.body_rates_dps,
                quad.map(Quad::body_rates_dps),
            ),
        ] {
            if let Some(target) = expected {
                compare(
                    field,
                    &target,
                    &actual.ok_or(NEED_QUAD)?,
                    f32::MIN..=f32::MAX,
                )?;
            }
        }
        for (field, expected, actual) in [
            (
                "airspeed_mps",
                self.airspeed_mps,
                quad.map(Quad::airspeed_mps),
            ),
            ("voltage_v", self.voltage_v, quad.map(Quad::voltage_v)),
            ("current_a", self.current_a, quad.map(Quad::current_a)),
            ("peak_impact_mps", self.peak_impact_mps, quad.map(|_| peak)),
            (
                "water_impact_mps",
                self.water_impact_mps,
                quad.map(Quad::water_impact_mps),
            ),
        ] {
            if let Some(target) = expected {
                compare(
                    field,
                    &[target],
                    &[actual.ok_or(NEED_QUAD)?],
                    0. ..=f32::MAX,
                )?;
            }
        }
        if let Some(target) = self.rpm {
            compare("rpm", &target, &craft?.rpm(), 0. ..=f32::MAX)?;
        }
        if let Some(target) = self.motor_load {
            compare("motor_load", &target, &craft?.motor_load(), 0. ..=1.)?;
        }
        if let Some(target) = self.rotor_loss {
            compare("rotor_loss", &target, &craft?.rotor_loss(), 0. ..=1.)?;
        }
        if let Some(target) = self.airflow {
            compare("airflow", &target, &craft?.airflow(), 0. ..=1.)?;
        }
        if let Some(height) = self.height_agl_m {
            let gap = course.at_time(craft?.elapsed_s()).height(body.position_m());
            compare("height_agl_m", &[height], &[gap], 0. ..=f32::MAX)?;
        }
        if let Some(ray) = &self.clearance {
            let actual = ray.measure(body.position_m(), course.at_time(craft?.elapsed_s()))?;
            compare("clearance", &[ray.free_fraction], &[actual], 0. ..=1.)?;
        }
        if let Some(expected) = self.crashed {
            checked = true;
            let actual = craft?.crashed();
            if actual != expected {
                return Err(
                    format!("tick {tick}: expected crashed={expected}, got {actual}").into(),
                );
            }
        }
        if let Some(view) = &self.view {
            checked = true;
            let bounds =
                Bounds::around(body.position_m(), view.radius_m).ok_or("invalid view radius")?;
            let mut scratch = vec![InstanceId::default(); objects.len()];
            let visible = frottle_frame::visible(bounds, objects, &mut scratch)
                .map_err(|_| "view overflow")?;
            if !visible
                .iter()
                .map(|id| id.0)
                .eq(view.visible_ids.iter().copied())
            {
                return Err(format!(
                    "tick {tick}: expected visible {:?}, got {visible:?}",
                    view.visible_ids
                )
                .into());
            }
        }
        if !checked {
            return Err("empty expectation".into());
        }
        Ok(())
    }
}

fn telemetry(
    quad: Option<&Quad>,
    course: Course<'_>,
    peak: f32,
    first: &[Option<u32>],
) -> (&'static str, serde_json::Value) {
    let Some(quad) = quad else {
        return ("first_contact_ticks", json!(first));
    };
    (
        "quad",
        json!({
            "drone": quad.drone().id(),
            "body_rates_dps": quad.body_rates_dps(), "rpm": quad.rpm(),
            "airflow": quad.airflow(), "wind_mps":quad.wind_mps(),
            "rotor_loss":quad.rotor_loss(), "airspeed_mps": quad.airspeed_mps(), "motor_load":quad.motor_load(),
            "voltage_v":quad.voltage_v(), "current_a":quad.current_a(),
            "impact_mps": quad.impact_mps(), "peak_impact_mps": peak,
            "water_impact_mps":quad.water_impact_mps(),
            "water_drag_ns":quad.water_drag_ns(),
            "height_agl_m": course.at_time(quad.elapsed_s()).height(quad.position_m()), "crashed": quad.crashed()
        }),
    )
}

#[derive(Clone, Copy)]
pub(super) enum Output<'a> {
    Check,
    Trace,
    Parity(&'a crate::parity::Reference),
}

pub(super) fn run(bytes: &[u8], output: Output<'_>) -> Result<()> {
    let scenario: Scenario = serde_json::from_slice(bytes)?;
    if scenario.name.trim().is_empty() || scenario.segments.is_empty() {
        return Err("supply a name and at least one segment".into());
    }
    if (scenario.boxes.is_empty() || scenario.quad.is_some())
        && scenario.segments.iter().all(|s| s.expect.is_none())
    {
        return Err("no assertions: supply an expectation".into());
    }

    let mut body = Body::new(scenario.position_m, scenario.velocity_mps).ok_or("invalid spawn")?;
    let tune = scenario.quad.map(Setup::tune).transpose()?;
    let mut quad = tune.map(|settings| Quad::from_state(settings.drone, body));
    if let Some(wind) = scenario.wind_mps {
        if wind.into_iter().map(|x| x * x).sum::<f32>() > 40. * 40. {
            return Err("mean wind exceeds 40 m/s".into());
        }
        quad.as_mut()
            .ok_or("wind requires a quad setup")?
            .set_wind(wind);
    }
    let mut boxes = Vec::new();
    let mut objects = Vec::new();
    let mut ids = std::collections::BTreeSet::new();
    for spec in &scenario.boxes {
        if !ids.insert(spec.id) {
            return Err("duplicate box id".into());
        }
        objects.push(Instance {
            id: InstanceId(spec.id),
            bounds: Bounds::new(spec.min_m, spec.max_m).ok_or("invalid box")?,
        });
        if quad.is_some() {
            if spec.first_contact_tick.is_some() {
                return Err("use peak_impact_mps or crashed with a quad".into());
            }
            boxes.push(Obstacle {
                min: spec.min_m,
                max: spec.max_m,
            });
        }
    }

    if quad.is_none()
        && (!scenario.canopies.is_empty()
            || !scenario.fixtures.is_empty()
            || scenario.terrain.is_some())
    {
        return Err("terrain, canopies and fixtures require a quad setup".into());
    }
    let mut moorings = Vec::new();
    let fixtures = scenario
        .fixtures
        .into_iter()
        .map(|spec| spec.fixture(&mut moorings))
        .collect::<Result<Vec<_>>>()?;
    if !moorings.is_empty() && scenario.water.is_none() {
        return Err("floating fixtures require water".into());
    }
    let canopies = scenario
        .canopies
        .into_iter()
        .map(|c| {
            frottle_flight::Canopy::new(
                c.center_m,
                c.size_m,
                c.rotation_xyzw.unwrap_or([0., 0., 0., 1.]),
                c.drag_per_m,
            )
            .ok_or("invalid canopy")
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut course = Course {
        canopies: &canopies,
        boxes: &boxes,
        parts: &fixtures,
        terrain: scenario.terrain.as_ref().map(Terrain::field).transpose()?,
        ..Course::default()
    };
    let cells;
    let mut response = [[128; 4]; 16];
    let mut patch = [frottle_flight::Ripple::default(); 16];
    if let Some(water) = scenario.water {
        if quad.is_none() {
            return Err("water requires a quad setup".into());
        }
        cells = water.patch()?;
        let mut field = WaterField::new(&cells, 2, 1., water.level_m)
            .ok_or("invalid water")?
            .with_chop(water.chop)
            .with_moorings(&moorings);
        if let Some(wake) = water.wake {
            if !(wake.height_m.abs() <= frottle_flight::Ripple::LIMIT_M
                && wake.rise_mps.abs() <= 5.)
            {
                return Err("invalid wave height or rate".into());
            }
            for i in [5, 6, 9, 10] {
                if let Some(r) = patch.get_mut(i) {
                    r.height_m = wake.height_m;
                    r.rise_mps = wake.rise_mps;
                }
            }
            field = field.with_wake(
                frottle_flight::WakePatch::new(&patch, 4, [-1.5; 2], 1., 0.)
                    .ok_or("invalid wake")?,
            );
        }
        course.water = if let Some(value) = water.response {
            for i in [5, 6, 9, 10] {
                if let Some(sample) = response.get_mut(i) {
                    *sample = value;
                }
            }
            field.with_scattering(&response, 4, [-1.5; 2], 1.)
        } else {
            Some(field)
        };
    }
    let mut tick = 0_u32;
    let mut first = vec![None; objects.len()];
    let mut peak = 0_f32;
    let mut fingerprint = crate::parity::Fingerprint::default();
    for segment in scenario.segments {
        if segment.ticks == 0 || segment.ticks > 1_000_000 - tick {
            return Err("expected 1..=1000000 ticks in total and nonempty segments".into());
        }
        if (quad.is_none() && segment.axes.is_some())
            || (quad.is_some() && segment.rates_dps.is_some())
        {
            return Err("use axes for a quad and rates_dps for ideal motion".into());
        }
        let input = Control::new(segment.throttle, segment.rates_dps.unwrap_or_default())
            .ok_or("invalid controls")?;
        let sticks = Input {
            throttle: segment.throttle,
            axes: segment.axes.unwrap_or_default(),
        };
        if !sticks.axes.iter().all(|v| v.abs() <= 1.) {
            return Err("stick axes must be in [-1, 1]".into());
        }
        peak = 0.;
        for _ in 0..segment.ticks {
            tick += 1;
            if let (Some(craft), Some(settings)) = (&mut quad, &tune) {
                craft.step_in(sticks, settings, course);
                peak = peak.max(craft.impact_mps());
                body = craft.body();
            } else {
                let from = body.position_m();
                body.step(input);
                for (object, contact) in objects.iter().zip(&mut first) {
                    if contact.is_none() && object.bounds.entry(from, body.position_m()).is_some() {
                        *contact = Some(tick);
                    }
                }
            }
            if !body.is_finite() {
                return Err(format!("non-finite state at tick {tick}").into());
            }
            if matches!(output, Output::Parity(_)) {
                fingerprint.observe(&body, quad.as_ref(), course, peak, &first);
            }
            if matches!(output, Output::Trace) {
                let (key, data) = telemetry(quad.as_ref(), course, peak, &first);
                let sample = json!({"tick":tick, "position_m":body.position_m(),
                    "velocity_mps":body.velocity_mps(), "orientation_xyzw":body.orientation_xyzw(),
                    (key):data
                });
                println!("{sample}");
            }
        }
        if let Some(expected) = segment.expect {
            expected.verify(tick, body, &objects, quad.as_ref(), peak, course)?;
        }
    }

    for (spec, contact) in scenario.boxes.iter().zip(&first) {
        if *contact != spec.first_contact_tick {
            return Err(format!(
                "box {}: first contact expected {:?}, got {contact:?}",
                spec.id, spec.first_contact_tick
            )
            .into());
        }
    }
    if let Output::Parity(expected) = output {
        return fingerprint.verify(tick, expected);
    }
    let (key, data) = telemetry(quad.as_ref(), course, peak, &first);
    let summary = json!({"ok":true, "name":scenario.name, "ticks":tick,
        "position_m":body.position_m(), "velocity_mps":body.velocity_mps(),
        "orientation_xyzw":body.orientation_xyzw(), (key):data});
    println!("{summary}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn replay(expect: serde_json::Value, quad: bool) -> Result<()> {
        let scenario = json!({
            "name": "validation", "position_m": [0,0,10],
            "quad": quad.then(|| json!({})),
            "segments": [{"ticks": 1, "throttle": 0, "expect": expect}]
        });
        run(&serde_json::to_vec(&scenario)?, Output::Check)
    }

    #[test]
    fn rejects_empty_or_malformed_observations() {
        for expect in [
            json!({}),
            json!({"tolerance": 1}),
            json!({"position_m": [0,0,10], "tolerance": -1}),
            json!({"position_m": [0,0]}),
            json!({"velocity_mps": [0,0,0,0]}),
            json!({"wind_mps": [0,0,0]}),
            json!({"crashed": false}),
            json!({"peak_impact_mps": 0}),
            json!({"height_agl_m": 10}),
        ] {
            assert!(replay(expect.clone(), false).is_err(), "{expect}");
        }
    }

    #[test]
    fn a_large_tolerance_cannot_make_an_impossible_measurement_valid() {
        for expect in [
            json!({"rpm": [-1,0,0,0], "tolerance": 100000}),
            json!({"water_impact_mps": -1, "tolerance": 2}),
            json!({"airflow": [0,1.1], "tolerance": 2}),
            json!({"motor_load": [-1,0,0,0], "tolerance": 2}),
        ] {
            assert!(replay(expect.clone(), true).is_err(), "{expect}");
        }
    }
}
