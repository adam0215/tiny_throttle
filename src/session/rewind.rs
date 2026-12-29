//! Keep the complete flight state, including PID memory, rotor wakes and
//! weather. Seeking consumes the future, so the next live tick can branch.
use super::{Buttons, Clock, Course, Pose, Quad, Session, Vec4, controls::REWIND};
use std::{collections::VecDeque, time::Duration};

const CAPACITY: usize = 8 * 500; // Eight seconds at 500 Hz.

struct Snapshot {
    quad: Quad,
    previous: Pose,
    airflow: [f32; 2],
    phase: Vec4,
}

pub(super) struct History {
    states: VecDeque<Snapshot>,
    pub(super) active: bool,
}

impl History {
    pub(super) fn new() -> Self {
        Self {
            states: VecDeque::with_capacity(CAPACITY),
            active: false,
        }
    }

    pub(super) fn clear(&mut self) {
        self.active = false;
        self.states.clear();
    }

    pub(super) fn record(&mut self, quad: &Quad, previous: Pose, airflow: [f32; 2], phase: Vec4) {
        // Go straight back to flying, even just after an automatic respawn.
        if quad.crashed() {
            return;
        }
        if self.states.len() == CAPACITY {
            self.states.pop_front();
        }
        self.states.push_back(Snapshot {
            quad: *quad,
            previous,
            airflow,
            phase,
        });
    }
}

impl Session {
    pub(crate) fn rewinding(&self) -> bool {
        self.rewind.active
    }

    pub(super) fn rewind_flight(
        &mut self,
        dt: Duration,
        buttons: Buttons,
        course: Course<'_>,
    ) -> bool {
        if buttons.held & REWIND == 0 {
            self.rewind.active = false;
            return false;
        }
        if !self.rewinding() {
            if buttons.pressed & REWIND == 0 || self.awaiting_idle || self.rewind.states.is_empty()
            {
                return false;
            }
            self.rewind.active = true;
            self.suspend_input();
            self.notice = None;
        }

        let steps = self.clock.rewind(dt);
        self.dropped = steps.dropped;
        for _ in steps {
            let Some(frame) = self.rewind.states.pop_back() else {
                self.clock = Clock::default();
                break;
            };
            self.quad = frame.quad;
            self.previous = frame.previous;
            self.filtered_airflow = frame.airflow;
            self.phase = frame.phase;
            self.splash = None;
            self.crash = 0.;
        }
        // Keep weather changes the pilot made while paused.
        self.quad.set_wind(self.settings.mean_wind());
        self.height = course
            .at_time(self.quad.elapsed_s())
            .height(self.quad.position_m());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        controls::{A, X},
        menu::Settings,
    };
    use frottle_flight::{Drone, Input, STEP, WaterCell, WaterField};

    fn press(key: u16) -> Buttons {
        Buttons {
            pressed: key,
            held: key,
            ..Buttons::default()
        }
    }

    fn airborne(drone: Drone, altitude: f32) -> Session {
        let mut settings = Settings {
            spawn: Some(([0., 0., altitude], 0.)),
            wind_mps: 4.,
            ..Settings::default()
        };
        settings.choose(drone);
        let mut session = Session::new(settings);
        session.update(Duration::ZERO, press(A), None, Course::default());
        session.update(Duration::ZERO, Buttons::default(), None, Course::default());
        session
    }

    #[test]
    fn shaft_travel_matches_elapsed_revolutions_at_any_display_rate() {
        let mut single = airborne(Drone::Scout, 20.);
        let mut batched = airborne(Drone::Scout, 20.);
        let course = Course::default();
        let mut revolutions = [0_f64; 4];
        for throttle in [0.2, 0.9, 0.7, 0.4, 0., 0.6] {
            let input = Buttons {
                input: Input {
                    throttle,
                    axes: [0.25, 0.1, -0.06],
                },
                ..Buttons::default()
            };
            for _ in 0..15 {
                let start = single.quad.rpm();
                single.update(STEP, input, None, course);
                for ((total, a), b) in revolutions.iter_mut().zip(start).zip(single.quad.rpm()) {
                    // A linear ramp traverses the same distance as its midpoint speed.
                    *total += f64::midpoint(a.into(), b.into()) / 60. / 500.;
                }
            }
            batched.update(STEP * 15, input, None, course);
            assert_eq!(single.phase, batched.phase);
            for (angle, turns) in single.phase.to_array().into_iter().zip(revolutions) {
                assert!((0.0..std::f32::consts::TAU).contains(&angle));
                let error = f64::from(angle) - turns * std::f64::consts::TAU;
                assert!((error * 0.5).sin().abs() < 0.00005, "{error}");
            }
        }
        single.update(Duration::ZERO, press(X), None, course);
        assert_eq!(single.phase, Vec4::ZERO);
    }

    #[test]
    fn reversing_returns_to_the_same_pose_and_reflying_recovers_rotor_and_wind_state() {
        for &drone in Drone::ALL {
            let mut session = airborne(drone, 20.);
            let course = Course::default();
            let commands = Buttons {
                input: Input {
                    throttle: 0.65,
                    axes: [0.2, 0.54, 0.],
                },
                ..Buttons::default()
            };
            for _ in 0..28 {
                session.update(Duration::from_micros(15_750), commands, None, course);
            }
            let before = session.view(1.6, course, 0.016);
            let interval = Duration::from_micros(17_500);
            session.update(interval, commands, None, course);
            let future = session.quad;
            let phase = session.phase;
            session.update(interval, press(REWIND), None, course);
            let back = session.view(1.6, course, 0.016);
            assert_eq!(back.body, before.body);
            assert_eq!(back.time, before.time);
            assert_eq!(back.rpm, before.rpm);
            assert_eq!(back.phase, before.phase);
            assert_ne!(session.phase, phase);
            assert!(session.vibration().is_none());
            session.update(interval, commands, None, course);
            assert!(!session.rewinding());
            assert_eq!(session.quad.drone(), drone);
            assert_eq!(session.quad.orientation_xyzw(), future.orientation_xyzw());
            assert_eq!(session.quad.velocity_mps(), future.velocity_mps());
            assert_eq!(session.quad.body_rates_dps(), future.body_rates_dps());
            assert_eq!(session.quad.wind_mps(), future.wind_mps());
            assert_eq!(session.quad.rotor_loss(), future.rotor_loss());
            assert_eq!(session.quad.rpm(), future.rpm());
            assert_eq!(session.phase, phase);
            assert_eq!(session.quad.voltage_v(), future.voltage_v());
        }
    }

    #[test]
    fn undo_a_crash_before_or_just_after_automatic_respawn() {
        for automatic in [false, true] {
            let mut session = airborne(Drone::Freestyle, 8.);
            let course = Course::default();
            let dt = Duration::from_millis(16);
            for _ in 0..110 {
                session.update(dt, Buttons::default(), None, course);
            }
            assert!(session.quad.crashed());
            if automatic {
                for _ in 0..200 {
                    if session.crash == 0. {
                        break;
                    }
                    session.update(dt, Buttons::default(), None, course);
                }
                assert!(session.height > 7.);
            }
            session.update(dt, press(REWIND), None, course);
            session.update(
                dt,
                Buttons {
                    held: REWIND,
                    ..Default::default()
                },
                None,
                course,
            );
            assert_eq!(session.crash, 0.);
            assert!(!session.quad.crashed());
            assert!(session.quad.velocity_mps()[2] < -8.);
            assert!(session.height < 1.);
            assert!(session.vibration().is_none());
            session.update(dt, press(X), None, course);
            assert!(session.height > 7.);
            session.update(dt, press(REWIND), None, course);
            assert!(session.height > 7.);
        }
    }

    #[test]
    fn recovering_from_water_clears_the_splash_and_reentry_hits_the_same_wave() {
        let cells = [WaterCell {
            amplitude: 1.,
            depth_m: 1.,
            ..WaterCell::default()
        }; 4];
        let course = Course {
            water: WaterField::new(&cells, 2, 10., 1.),
            ..Course::default()
        };
        let mut session = airborne(Drone::Whoop, 2.);
        let dt = STEP * 8;
        for _ in 0..50 {
            session.update(dt, Buttons::default(), None, course);
            if session.splash.is_some() {
                break;
            }
        }
        let impact = session.splash;
        assert!(impact.is_some());
        session.update(dt, press(REWIND), None, course);
        assert_eq!(session.crash, 0.);
        assert_eq!(session.splash, None);
        assert_eq!(session.water_impact, 0.);
        session.update(dt, Buttons::default(), None, course);
        assert_eq!(session.splash, impact);
        assert!(session.water_impact > 1.);
    }

    #[test]
    fn rolling_history_stops_at_eight_seconds_without_allocating_or_replaying_the_future() {
        let mut session = airborne(Drone::Freestyle, 1200.);
        let course = Course::default();
        let dt = STEP * 10;
        eprintln!(
            "Rewind: {} bytes for {CAPACITY} ticks",
            size_of::<Snapshot>() * session.rewind.states.capacity()
        );
        let usage = allocation_counter::measure(|| {
            for _ in 0..450 {
                session.update(dt, Buttons::default(), None, course);
            }
            assert_eq!(session.quad.elapsed_s(), 9.);
            session.update(dt, press(REWIND), None, course);
            for _ in 0..420 {
                session.update(
                    dt,
                    Buttons {
                        held: REWIND,
                        ..Default::default()
                    },
                    None,
                    course,
                );
            }
            assert_eq!(session.quad.elapsed_s(), 1.);
            assert!(session.rewinding());
            let mut branch = Buttons::default();
            branch.input.throttle = 1.;
            session.update(dt, branch, None, course);
            assert!(session.quad.rpm().into_iter().all(|v| v > 0.));
            session.update(dt * 2, press(REWIND), None, course);
            assert_eq!(session.quad.elapsed_s(), 1.);
            assert_eq!(session.quad.rpm(), [0.; 4]);
        });
        assert_eq!(usage.count_total, 0);
    }

    #[test]
    fn disconnect_cancels_rewind_and_still_requires_idle() {
        let mut session = airborne(Drone::Freestyle, 20.);
        let course = Course::default();
        session.update(STEP * 10, Buttons::default(), None, course);
        session.update(STEP, press(REWIND), None, course);
        assert!(session.rewinding());
        let at = session.quad.elapsed_s();
        session.pause(Some("Controller disconnected"));
        assert!(!session.rewinding());
        session.update(STEP, press(A), None, course);
        let mut high = press(REWIND);
        high.input.throttle = 1.;
        session.update(STEP, high, None, course);
        assert_eq!(session.quad.elapsed_s(), at);
        assert!(!session.rewinding());
        let held = Buttons {
            held: REWIND,
            ..Default::default()
        };
        session.update(STEP, held, None, course);
        session.update(STEP, held, None, course);
        assert!(session.quad.elapsed_s() > at);
    }
}
