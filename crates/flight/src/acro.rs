//! Stick shaping and rate control. No notion of level or world orientation.
use glam::Vec3;

use crate::{Drone, GRAVITY, STEP};

/// Axes are roll right, pitch nose-down and yaw left, all in [-1, 1].
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// Positive travel from stick centre to the top, in [0, 1].
    pub throttle: f32,
    pub axes: [f32; 3],
}

/// Acceleration-domain gains in roll, pitch, yaw order. Independent of mass.
#[derive(Clone, Copy, Debug)]
pub struct Gains {
    pub p_per_s: [f32; 3],
    pub i_per_s2: [f32; 3],
    pub d: [f32; 3],
    pub feedforward: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct Tune {
    /// Reference build for the stand-alone throttle curve and default gains.
    pub drone: Drone,
    /// Maximum rates in degrees/s, ordered roll, pitch, yaw.
    pub rates: [f32; 3],
    /// Bend of the Actual Rates curve, in [0, 1].
    pub expo: [f32; 3],
    /// Centre sensitivity in degrees/s per unit of stick movement.
    pub center: [f32; 3],
    /// Positive stick position at static hover, after dead zone.
    pub throttle_mid: f32,
    /// Fractional reduction in sensitivity at hover.
    pub throttle_expo: f32,
    pub gains: Gains,
}

impl Default for Tune {
    fn default() -> Self {
        Self::for_drone(Drone::default())
    }
}

impl Tune {
    /// Pilot defaults only. Neither stick travel nor expo changes the motor
    /// limits, the PID gains, or the maximum angular rate.
    pub fn for_drone(drone: Drone) -> Self {
        let (rates, center, expo, throttle_expo) = match drone {
            Drone::Freestyle => (
                [850., 850., 650.],
                [120., 120., 100.],
                [0.45, 0.45, 0.40],
                0.25,
            ),
            Drone::Whoop => (
                [870., 870., 670.],
                [45., 45., 55.],
                [0.85, 0.85, 0.77],
                0.80,
            ),
            Drone::Scout => (
                [850., 850., 650.],
                [30., 30., 40.],
                [0.91, 0.91, 0.85],
                0.77,
            ),
        };
        Self {
            drone,
            rates,
            expo,
            center,
            throttle_mid: drone.hover_stick(),
            throttle_expo,
            gains: drone.profile().gains,
        }
    }

    /// Betaflight Actual Rates, with the settings already expressed in degrees/s.
    pub fn target_dps(&self, axes: [f32; 3]) -> [f32; 3] {
        let stick = Vec3::from_array(axes.map(|x| finite(x).clamp(-1., 1.)));
        let max = Vec3::from_array(self.rates.map(|x| finite(x).clamp(0., 2000.)));
        let center = Vec3::from_array(self.center.map(finite))
            .max(Vec3::ZERO)
            .min(max);
        let expo = Vec3::from_array(self.expo.map(|x| finite(x).clamp(0., 1.)));
        let square = stick * stick;
        let bend = Vec3::ONE + expo * (square * square - Vec3::ONE);
        (stick * (center + (max - center) * stick.abs() * bend)).to_array()
    }
}

fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0. }
}

impl Tune {
    pub const MID_RANGE: (f32, f32) = (0.20, 0.50);
    pub const EXPO_RANGE: (f32, f32) = (0., 0.85);

    /// Map stick travel to a fraction of maximum static thrust. The two
    /// curves meet at weight balance with identical slopes. Above hover,
    /// higher expo also spreads small climbs over more stick travel.
    pub fn collective(&self, throttle: f32) -> f32 {
        self.collective_for(self.drone, throttle)
    }

    /// A transplanted pilot tune must still hover on the receiving aircraft.
    pub(super) fn collective_for(&self, drone: Drone, throttle: f32) -> f32 {
        let stick = finite(throttle).clamp(0., 1.);
        if stick == 0. || stick == 1. {
            return stick;
        }
        let mid = finite(self.throttle_mid).clamp(Self::MID_RANGE.0, Self::MID_RANGE.1);
        let expo = finite(self.throttle_expo).clamp(Self::EXPO_RANGE.0, Self::EXPO_RANGE.1);
        let hover = drone.mass_kg() * GRAVITY / (4. * drone.profile().motor.max_motor_n());
        let slope = hover / mid * (1. - expo);
        if stick <= mid {
            let t = 1. - stick / mid;
            return hover - slope * mid * t - hover * expo * t * t * t;
        }
        let t = (stick - mid) / (1. - mid);
        let start = slope * (1. - mid) / (1. - hover);
        let end = 0.72;
        let hermite = t * (start + t * (3. - 2. * start - end + t * (start + end - 2.)));
        // Keep the freestyle curve through its stock 25% expo. A quartic
        // shares its initial slope and full-power endpoint, but reserves
        // more thrust for the top of the stick on a short, sprung axis.
        let reserve = ((expo - 0.25) / (Self::EXPO_RANGE.1 - 0.25)).max(0.);
        let fine = t * start + (1. - start) * (t * t) * (t * t);
        let progress = hermite + (fine - hermite) * reserve;
        hover + (1. - hover) * progress
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Controller {
    setpoint: Vec3,
    integral: Vec3,
    last_gyro: Vec3,
    gyro_slope: Vec3,
}

impl Controller {
    /// Return requested body accelerations in rad/s². Derivative on measurement
    /// keeps a stick step out of D. Gate I during flips and mixer saturation.
    pub(super) fn command(
        &mut self,
        input: Input,
        tune: &Tune,
        gyro: Vec3,
        saturated: bool,
    ) -> Vec3 {
        let dt = STEP.as_secs_f32();
        let target = Vec3::from_array(tune.target_dps(input.axes).map(f32::to_radians));
        let feedforward = (target - self.setpoint) / (0.008 + dt);
        self.setpoint += feedforward * dt;

        let error = self.setpoint - gyro;
        if !saturated {
            let weight = (Vec3::ONE - error.abs() * 0.5).max(Vec3::ZERO);
            self.integral =
                (self.integral + weight * error * dt).clamp(Vec3::splat(-0.15), Vec3::splat(0.15));
        }
        let slope = (gyro - self.last_gyro) / dt;
        self.gyro_slope += (slope - self.gyro_slope) * (dt / (0.004 + dt));
        self.last_gyro = gyro;

        let gains = tune.gains;
        Vec3::from_array(gains.p_per_s) * error + Vec3::from_array(gains.i_per_s2) * self.integral
            - Vec3::from_array(gains.d) * self.gyro_slope
            + Vec3::from_array(gains.feedforward) * feedforward
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_rates_match_independent_stick_samples() {
        let tune = Tune::default();
        assert_eq!(tune.target_dps([1., -1., 0.]), [850., -850., 0.]);
        let [roll, pitch, yaw] = tune.target_dps([0.5, -0.5, 0.5]);
        assert!((roll - 165.50781).abs() < 0.001);
        assert_eq!(pitch, -roll);
        assert!((yaw - 135.9375).abs() < 0.001);
    }

    #[test]
    fn indoor_profiles_keep_the_centre_fine_and_full_roll_available() {
        let scout = Tune::for_drone(Drone::Scout);
        let whoop = Tune::for_drone(Drone::Whoop);
        let old = Tune {
            rates: [850., 850., 650.],
            expo: [0.83, 0.83, 0.75],
            ..whoop
        };
        let rates = |t: Tune, stick| Vec3::from_array(t.target_dps([stick; 3]));
        assert!(rates(scout, 0.25).cmplt(rates(whoop, 0.25)).all());
        assert!(rates(whoop, 0.25).cmplt(rates(old, 0.25)).all());
        assert!(rates(whoop, 0.9).cmpgt(rates(old, 0.9)).all());
        assert_eq!(rates(scout, 1.), rates(old, 1.));
    }

    #[test]
    fn hover_curve_is_monotone_and_retains_full_range() {
        for &drone in Drone::ALL {
            let weight = drone.mass_kg() * GRAVITY;
            let thrust = 4. * drone.profile().motor.max_motor_n();
            for throttle_mid in [Tune::MID_RANGE.0, drone.hover_stick(), Tune::MID_RANGE.1] {
                for throttle_expo in [0., 0.25, 0.50, 0.80, Tune::EXPO_RANGE.1] {
                    let t = Tune {
                        throttle_mid,
                        throttle_expo,
                        ..Tune::for_drone(drone)
                    };
                    assert_eq!(t.collective(-1.), 0.);
                    assert_eq!(t.collective(f32::NAN), 0.);
                    assert_eq!(t.collective(1.), 1.);
                    assert!((t.collective(throttle_mid) * thrust - weight).abs() < 0.0001);
                    let mut last = 0.;
                    for i in 1_u16..=1000 {
                        let current = t.collective(f32::from(i) / 1000.);
                        assert!(current > last);
                        last = current;
                    }
                }
            }
        }
    }
}
