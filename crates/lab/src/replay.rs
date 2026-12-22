//! Parse once, replay fixed ticks, compare observations at segment boundaries.
use crate::Result;
use serde::Deserialize;
use serde_json::json;
use tt_flight::{Body, Control};
use tt_frame::{Bounds, Instance, InstanceId};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    name: String,
    position_m: [f32; 3],
    #[serde(default)]
    velocity_mps: [f32; 3],
    #[serde(default)]
    boxes: Vec<BoxSpec>,
    segments: Vec<Segment>,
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
    #[serde(default)]
    rates_dps: [f32; 3],
    expect: Option<Expected>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expected {
    position_m: Option<[f32; 3]>,
    velocity_mps: Option<[f32; 3]>,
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

impl Expected {
    fn verify(&self, tick: u32, body: Body, objects: &[Instance]) -> Result<()> {
        if !self.tolerance.is_finite() || self.tolerance < 0. {
            return Err("expected a nonnegative finite tolerance".into());
        }
        let mut checked = false;
        for (field, expected, actual) in [
            ("position_m", self.position_m, body.position_m()),
            ("velocity_mps", self.velocity_mps, body.velocity_mps()),
            ("up", self.up, body.up()),
            ("forward", self.forward, body.forward()),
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
            let visible =
                tt_frame::visible(bounds, objects, &mut scratch).map_err(|_| "view overflow")?;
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

pub(super) fn run(bytes: &[u8], trace: bool) -> Result<()> {
    let scenario: Scenario = serde_json::from_slice(bytes)?;
    if scenario.name.trim().is_empty() || scenario.segments.is_empty() {
        return Err("supply a name and at least one segment".into());
    }
    if scenario.boxes.is_empty() && scenario.segments.iter().all(|s| s.expect.is_none()) {
        return Err("no assertions: supply an expectation or a map".into());
    }

    let mut body = Body::new(scenario.position_m, scenario.velocity_mps).ok_or("invalid spawn")?;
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
    }

    let mut tick = 0_u32;
    let mut first = vec![None; objects.len()];
    for segment in scenario.segments {
        if segment.ticks == 0 || segment.ticks > 1_000_000 - tick {
            return Err("expected 1..=1000000 ticks in total and nonempty segments".into());
        }
        let input = Control::new(segment.throttle, segment.rates_dps).ok_or("invalid controls")?;
        for _ in 0..segment.ticks {
            tick += 1;
            let from = body.position_m();
            body.step(input);
            if !body.is_finite() {
                return Err(format!("non-finite state at tick {tick}").into());
            }
            for (object, contact) in objects.iter().zip(&mut first) {
                if contact.is_none() && object.bounds.entry(from, body.position_m()).is_some() {
                    *contact = Some(tick);
                }
            }
            if trace {
                println!(
                    "{}",
                    json!({"tick":tick, "position_m":body.position_m(),
                    "velocity_mps":body.velocity_mps(), "orientation_xyzw":body.orientation_xyzw(),
                    "first_contact_ticks":first})
                );
            }
        }
        if let Some(expected) = segment.expect {
            expected.verify(tick, body, &objects)?;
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
    println!(
        "{}",
        json!({"ok":true, "name":scenario.name, "ticks":tick,
        "position_m":body.position_m(), "velocity_mps":body.velocity_mps(),
        "orientation_xyzw":body.orientation_xyzw(), "first_contact_ticks":first})
    );
    Ok(())
}
