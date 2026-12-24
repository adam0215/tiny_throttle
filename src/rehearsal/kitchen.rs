//! Closed-loop camera track for the timing lap and fixed Xbox gestures for
//! the handling check. Both drive the same flight session as the game.
use super::{Buttons, Input, Quat, STEP, Session, Vec3};
use glam::Vec4;

pub(super) fn orbit(s: &Session, frame: usize, pressed: u16) -> Buttons {
    let time = frame as f32 * STEP.as_secs_f32();
    let rate = std::f32::consts::TAU / 8.6;
    let (a, b) = (rate * (time - 0.6) - 0.85).sin_cos();
    let offset = Vec3::new(3.1 * a, -1.73 * b, 0.);
    let target = offset + Vec3::new(-0.2, -0.07, 1.35 - 0.14 * b);
    let tangent = Vec3::new(3.1 * b, 1.73 * a, 0.) * rate;
    let pos = Vec3::from_array(s.quad.position_m());
    let v = Vec3::from_array(s.quad.velocity_mps());
    let q = Quat::from_array(s.quad.orientation_xyzw());
    let ahead = q * Vec3::X;

    let accel = 4.5 * (target - pos) + 3.2 * (tangent - v) - offset * rate * rate;
    let local = q.conjugate() * accel.with_z(9.81).normalize();
    let heading = tangent.y.atan2(tangent.x) + 0.42;
    let error = heading - ahead.y.atan2(ahead.x);
    let dps = Vec3::new(
        -local.y * 480.,
        local.x * 480.,
        error.sin().atan2(error.cos()) * 230.,
    );
    let up = (q * Vec3::Z).z.max(0.65);
    let lift = (1. + 0.92 * (target.z - pos.z) - 0.48 * v.z) / up;

    // Ask for physical rates and lift, then find ordinary stick positions
    // on the selected curves. A change to expo must not steer the lap.
    let tune = s.settings.tune();
    let target_thrust = tune.collective(tune.throttle_mid) * lift.clamp(0.2, 2.65);
    let demand = dps.abs().extend(target_thrust);
    let mut lo = Vec4::ZERO;
    let mut hi = Vec4::ONE;
    for _ in 0..15 {
        let mid = 0.5 * (lo + hi);
        let rates = Vec3::from_array(tune.target_dps(mid.truncate().into()));
        let below = rates.extend(tune.collective(mid.w)).cmplt(demand);
        lo = Vec4::select(below, mid, lo);
        hi = Vec4::select(below, hi, mid);
    }
    let sticks = (lo + hi) * 0.5;
    let [roll, pitch, turn] = (sticks.truncate() * dps.signum()).to_array();
    let throttle = sticks.w;
    Buttons {
        pressed,
        input: Input {
            throttle,
            axes: [roll, pitch, turn],
        },
        sticks: [-turn, throttle, roll, pitch],
        ..Buttons::default()
    }
}

// An open-loop check of the actual Xbox response, starting at rest on the
// dining table. Each segment specifies frames at 70 Hz and raw stick travel.
pub(super) fn sticks(
    course: frottle_flight::Course<'_>,
    mut visit: impl FnMut(&mut Session, usize) -> Result<(), crate::Error>,
) -> Result<(), crate::Error> {
    use super::{Place, Settings};
    use crate::controls::{A, Controls, shape_xbox};
    use frottle_workers::Pad;

    // Physical travel from centre, before the stock dead zone and expo.
    const HOVER: f32 = 0.489;

    let mut settings = Settings::default();
    settings.choose(frottle_flight::Drone::Scout);
    settings.launch(Place::Koket, 1);

    let mut s = Session::new(settings);
    let mut controls = Controls::default();
    let mut frame = 0;

    for (count, lift, roll, pitch) in [
        // Settle on the table, lift off and brake.
        (35, 0., 0., 0.),
        (56, 0.62, 0., 0.),
        (55, 0.355, 0., 0.),
        // Pitch for half a second, coast for a second, then level out.
        (35, HOVER, 0., 0.25),
        (70, HOVER, 0., 0.),
        (70, HOVER, 0., -0.25),
        (20, HOVER, 0., 0.),
        (35, HOVER, 0., 0.25),
        (50, HOVER, 0., 0.),
        // A 200 ms punch, one roll with the last two frames eased off,
        // then a second burst to arrest the fall.
        (14, 1., 0., 0.),
        (28, HOVER, 1., 0.),
        (2, HOVER, 0.972, 0.),
        (13, 1., 0., 0.),
        (177, HOVER, 0., 0.),
    ] {
        for _ in 0..count {
            let raw = Pad {
                axes: [0., lift, roll, pitch],
                buttons: if frame == 0 { A } else { 0 },
                sampled_at: std::time::Instant::now(),
            };
            let mut buttons = controls.sample(
                Some(raw),
                raw.buttons,
                &settings.calibration,
                STEP.as_secs_f32(),
                s.menu.is_some(),
            );
            let profile = s.settings.profile();
            shape_xbox(&mut buttons.input, profile.throttle_mid, profile.precision);
            s.update(STEP, buttons, Some(raw.axes), course);
            if s.quad.crashed() {
                return Err(format!("Scout hit an obstacle on frame {frame}").into());
            }
            visit(&mut s, frame)?;
            frame += 1;
        }
    }
    Ok(())
}

#[test]
fn scout_tap_and_roll_in_koket() -> Result<(), crate::Error> {
    let room = crate::world::TestSite::for_place(super::Place::Koket);
    let mut inverted = false;
    let mut recovered = false;
    sticks(room.course(), |s, i| {
        let p = Vec3::from_array(s.quad.position_m());
        let v = Vec3::from_array(s.quad.velocity_mps());
        let up = Quat::from_array(s.quad.orientation_xyzw()) * Vec3::Z;
        if i >= 145 {
            assert!((1.2..2.6).contains(&p.z), "frame {i} at {p}");
        }
        // A 2.6° nose-down tilt gives roughly 0.45 m/s² before drag.
        if i == 250 {
            assert!((0.3..0.5).contains(&v.x));
        }
        if i == 425 {
            assert!(v.length() < 0.15 && up.z > 0.99);
        }
        inverted |= up.z < -0.98;
        if i >= 490 {
            assert!(
                inverted && up.z > 0.99 && v.length() < 0.2,
                "frame {i} at {v}"
            );
            recovered = true;
        }
        Ok(())
    })?;
    assert!(recovered);
    Ok(())
}
