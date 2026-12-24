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
}

impl FixtureSpec {
    fn fixture(self) -> Result<Fixture> {
        Fixture::new(
            self.center_m,
            self.size_m,
            self.rotation_xyzw.unwrap_or([0., 0., 0., 1.]),
            matches!(self.shape, Shape::Cylinder),
        )
        .ok_or_else(|| "expected positive fixture extents and a unit rotation".into())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Water {
    level_m: f32,
    depth_m: f32,
    amplitude: f32,
    #[serde(default)]
    current_mps: [f32; 2],
    #[serde(default)]
    reflected: f32,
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
        if self.body_rates_dps.is_some()
            || self.rpm.is_some()
            || self.airflow.is_some()
            || self.wind_mps.is_some()
            || self.airspeed_mps.is_some()
            || self.voltage_v.is_some()
            || self.current_a.is_some()
            || self.rotor_loss.is_some()
            || self.motor_load.is_some()
            || self.crashed.is_some()
            || self.peak_impact_mps.is_some()
            || self.water_impact_mps.is_some()
            || self.height_agl_m.is_some()
            || self.clearance.is_some()
        {
            let craft = quad.ok_or("quad expectations require a quad setup")?;
            let course = course.at_time(craft.elapsed_s());
            checked = true;
            for (field, expected, actual) in [
                ("airspeed_mps", self.airspeed_mps, craft.airspeed_mps()),
                ("voltage_v", self.voltage_v, craft.voltage_v()),
                ("current_a", self.current_a, craft.current_a()),
            ] {
                if let Some(value) = expected
                    && (value < 0.
                        || !actual.is_finite()
                        || (actual - value).abs() > self.tolerance)
                {
                    return Err(
                        format!("tick {tick}, {field}: expected {value}, got {actual}").into(),
                    );
                }
            }
            for (field, expected, actual) in [
                ("motor_load", self.motor_load, craft.motor_load()),
                ("rotor_loss", self.rotor_loss, craft.rotor_loss()),
            ] {
                if let Some(expected) = expected
                    && !actual
                        .into_iter()
                        .zip(expected)
                        .all(|(a, b)| (0. ..=1.).contains(&b) && (a - b).abs() <= self.tolerance)
                {
                    return Err(format!(
                        "tick {tick}: expected {field} {expected:?}, got {actual:?}"
                    )
                    .into());
                }
            }
            if let Some(expected) = self.height_agl_m {
                let gap = course.height(body.position_m());
                if expected < 0. || (gap - expected).abs() > self.tolerance {
                    return Err(
                        format!("tick {tick}: expected height {expected}, got {gap}").into(),
                    );
                }
            }
            if let Some(ray) = &self.clearance {
                let actual = ray.measure(body.position_m(), course)?;
                if (actual - ray.free_fraction).abs() > self.tolerance {
                    return Err(format!(
                        "tick {tick}: expected free fraction {}, got {actual}",
                        ray.free_fraction
                    )
                    .into());
                }
            }
            if let Some(expected) = self.airflow
                && !craft
                    .airflow()
                    .into_iter()
                    .zip(expected)
                    .all(|(a, b)| (0. ..=1.).contains(&b) && (a - b).abs() <= self.tolerance)
            {
                return Err(format!(
                    "tick {tick}: expected airflow {expected:?}, got {:?}",
                    craft.airflow()
                )
                .into());
            }
            if let Some(expected) = self.rpm
                && !craft
                    .rpm()
                    .into_iter()
                    .zip(expected)
                    .all(|(a, b)| (a - b).abs() <= self.tolerance)
            {
                return Err(format!(
                    "tick {tick}: expected rpm {expected:?}, got {:?}",
                    craft.rpm()
                )
                .into());
            }
            if let Some(expected) = self.crashed
                && craft.crashed() != expected
            {
                return Err(format!(
                    "tick {tick}: expected crashed={expected}, got {}",
                    craft.crashed()
                )
                .into());
            }
            if let Some(expected) = self.peak_impact_mps
                && (peak - expected).abs() > self.tolerance
            {
                return Err(
                    format!("tick {tick}: expected peak impact {expected}, got {peak}").into(),
                );
            }
            if let Some(expected) = self.water_impact_mps
                && (craft.water_impact_mps() - expected).abs() > self.tolerance
            {
                return Err(format!(
                    "tick {tick}: expected water impact {expected}, got {}",
                    craft.water_impact_mps()
                )
                .into());
            }
        }
        for (field, expected, actual) in [
            ("position_m", self.position_m, body.position_m()),
            (
                "wind_mps",
                self.wind_mps,
                quad.map_or([0.; 3], Quad::wind_mps),
            ),
            ("velocity_mps", self.velocity_mps, body.velocity_mps()),
            ("up", self.up, body.up()),
            ("forward", self.forward, body.forward()),
            (
                "body_rates_dps",
                self.body_rates_dps,
                quad.map_or([0.; 3], Quad::body_rates_dps),
            ),
        ] {
            if let Some(target) = expected {
                checked = true;
                if !actual
                    .into_iter()
                    .zip(target)
                    .all(|(a, b)| (a - b).abs() <= self.tolerance)
                {
                    return Err(format!(
                        "tick {tick}, {field}: expected {target:?} ± {}, got {actual:?}",
                        self.tolerance
                    )
                    .into());
                }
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
            "height_agl_m": course.at_time(quad.elapsed_s()).height(quad.position_m()), "crashed": quad.crashed()
        }),
    )
}

pub(super) fn run(bytes: &[u8], trace: bool) -> Result<()> {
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
    let fixtures = scenario
        .fixtures
        .into_iter()
        .map(FixtureSpec::fixture)
        .collect::<Result<Vec<_>>>()?;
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
    if let Some(water) = scenario.water {
        if quad.is_none() {
            return Err("water requires a quad setup".into());
        }
        cells = water.patch()?;
        course.water = WaterField::new(&cells, 2, 1., water.level_m);
    }
    let mut tick = 0_u32;
    let mut first = vec![None; objects.len()];
    let mut peak = 0_f32;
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
            if trace {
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
    let (key, data) = telemetry(quad.as_ref(), course, peak, &first);
    let summary = json!({"ok":true, "name":scenario.name, "ticks":tick,
        "position_m":body.position_m(), "velocity_mps":body.velocity_mps(),
        "orientation_xyzw":body.orientation_xyzw(), (key):data});
    println!("{summary}");
    Ok(())
}
