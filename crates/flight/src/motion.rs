//! Reference model at the rate-controller output. SI units, right-handed, Z up.
//! The lab can also inject ideal rates and thrust to isolate integration errors.
use glam::{Quat, Vec3};

use crate::STEP;

pub const GRAVITY: f32 = 9.80665;
const MAX_THRUST: f32 = 4.0 * GRAVITY;

#[derive(Clone, Copy, Debug)]
pub struct Control {
    acceleration_local: Vec3,
    rotation: Quat,
}

impl Control {
    /// Constant input for one or more ticks. Rates are about local X, Y, Z in degrees/s.
    pub fn new(throttle: f32, rates_dps: [f32; 3]) -> Option<Self> {
        if !(0.0..=1.0).contains(&throttle) || !rates_dps.iter().all(|rate| rate.abs() <= 2_000.) {
            return None;
        }
        let radians = Vec3::from_array(rates_dps.map(f32::to_radians));
        Some(Self::from_dynamics(
            Vec3::Z * (throttle * MAX_THRUST),
            radians,
        ))
    }

    pub(crate) fn from_dynamics(acceleration_local: Vec3, radians: Vec3) -> Self {
        Self {
            acceleration_local,
            rotation: Quat::from_scaled_axis(radians * STEP.as_secs_f32()),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub(crate) position: Vec3,
    pub(crate) velocity: Vec3,
    pub(crate) orientation: Quat,
}

impl Body {
    pub fn new(position_m: [f32; 3], velocity_mps: [f32; 3]) -> Option<Self> {
        let position = Vec3::from_array(position_m);
        let velocity = Vec3::from_array(velocity_mps);
        (position.is_finite() && velocity.is_finite()).then_some(Self {
            position,
            velocity,
            orientation: Quat::IDENTITY,
        })
    }

    /// One fixed tick. Never accept a display-frame duration as physics dt.
    pub fn step(&mut self, control: Control) {
        let dt = STEP.as_secs_f32();
        self.orientation = (self.orientation * control.rotation).normalize();
        let acceleration = self.orientation * control.acceleration_local - Vec3::Z * GRAVITY;
        self.position += (self.velocity + acceleration * (0.5 * dt)) * dt;
        self.velocity += acceleration * dt;
    }

    pub fn is_finite(&self) -> bool {
        self.position.is_finite() && self.velocity.is_finite() && self.orientation.is_finite()
    }

    pub fn forward(&self) -> [f32; 3] {
        (self.orientation * Vec3::X).to_array()
    }

    pub fn up(&self) -> [f32; 3] {
        (self.orientation * Vec3::Z).to_array()
    }

    pub fn position_m(&self) -> [f32; 3] {
        self.position.to_array()
    }
    pub fn velocity_mps(&self) -> [f32; 3] {
        self.velocity.to_array()
    }
    pub fn orientation_xyzw(&self) -> [f32; 4] {
        self.orientation.to_array()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_commands() {
        assert!(Control::new(f32::NAN, [0.; 3]).is_none());
        assert!(Control::new(1.1, [0.; 3]).is_none());
        assert!(Control::new(0., [f32::INFINITY; 3]).is_none());
    }

    #[test]
    fn sustained_roll_keeps_attitude_normalized() -> Result<(), &'static str> {
        let mut body = Body::new([0.; 3], [0.; 3]).ok_or("spawn")?;
        let input = Control::new(0., [720., 0., 0.]).ok_or("rates")?;
        for _ in 0..30_000 {
            body.step(input);
        }
        assert!(body.orientation.is_normalized());
        assert!(body.orientation.abs_diff_eq(Quat::IDENTITY, 0.001));
        Ok(())
    }
}
