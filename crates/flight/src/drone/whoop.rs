//! Inspired by the BETAFPV Air65 Champion with a LAVA 1S 260 mAh pack.
//! <https://betafpv.com/products/air65-brushless-whoop-quadcopter>
//! <https://betafpv.com/products/lava-1s-260mah-80c-battery-5pcs>
//! <https://betafpv.com/products/0702-ii-brushless-motors>
//! See scenarios/README.md for the 4 V bench fit and modelling assumptions.
use super::{Battery, Esc, Gains, Motor, Payload, Profile, Prop};
use crate::GRAVITY;
use glam::{Mat3, Vec3};

const WHEELBASE: f32 = 0.065;
const ARM: f32 = 0.5 * WHEELBASE * core::f32::consts::FRAC_1_SQRT_2;
const MASS: f32 = 0.0174 + 0.00711;
const KV: f32 = 30_000.;
const RPM: f32 = 80_000.;
const BENCH_V: f32 = 4.;
const BENCH_A: f32 = 5.15;
const BENCH_N: f32 = 0.0372 * GRAVITY;

pub(super) const BUILD: Profile = Profile {
    id: "whoop",
    name: "Tiny Whoop 65",
    wheelbase_m: WHEELBASE,
    ground_height_m: 0.016,
    fpv_mount_m: [0.008, 0., 0.009],
    hover_stick: 0.44,
    gains: Gains {
        p_per_s: [180., 180., 85.],
        i_per_s2: [540., 540., 200.],
        d: [1.70, 1.70, 0.80],
        feedforward: [0.32, 0.32, 0.15],
    },

    // Parallel-axis sum about the loaded centre. The cell runs along X
    // under the ducts, the C03 lens sits high and slightly forward.
    mass_kg: MASS,
    // Training threshold equivalent to a 77 cm drop. See scenarios/README.md.
    crash_mps: 3.8,
    centre_m: Vec3::new(0.000_177_48, 0., -0.005_21),
    inertia: Mat3::from_cols(
        Vec3::new(6.621e-6, 0., -5.31e-8),
        Vec3::new(0., 8.284e-6, 0.),
        Vec3::new(-5.31e-8, 0., 13.118e-6),
    ),
    arm_x_m: ARM,
    arm_y_m: ARM,
    prop_radius_m: 0.0155,
    rim_m: 0.01725,
    rim_z_m: [-0.006, 0.002],
    motor_foot_m: [0.0045, -0.0124],
    payload: &[
        Payload {
            centre_m: Vec3::new(0., 0., -0.01275),
            half_m: Vec3::new(0.027, 0.0055, 0.00325),
            tilt_deg: 0.,
        },
        Payload {
            centre_m: Vec3::new(0., 0., 0.007),
            half_m: Vec3::new(0.010, 0.008, 0.008),
            tilt_deg: 0.,
        },
    ],

    area_cd: Vec3::new(0.00155, 0.0018, 0.00225),
    angular_drag: 1.6e-7,
    planar_drag: 0.5 * MASS,
    wake_load_n: 0.22 * MASS * GRAVITY,
    motor: Motor {
        kv: KV,
        max_rpm: RPM,
        thrust_n_per_rpm2: BENCH_N / (RPM * RPM),
        inertia: 1.8e-8,
        spin_up_s: 0.008,
        ohms: (BENCH_V - RPM / KV) / BENCH_A,
        burst_a: 6.,
        esc: Esc::FullDuty {
            bench_amps: BENCH_A,
        },
        reaction_m: 0.0045,
        prop: Prop::Gf1219s,
    },
    battery: Battery {
        cells: 1,
        capacity_mah: 260,
        full_speed_v: BENCH_V,
        open_v: 4.35,
        ohms: 0.021,
        polarization_ohms: 0.007,
        relax_s: 0.15,
    },
};

// Same guarded airframe and 31 mm props, wound for low speed. The design
// point is 13.67 gf per motor at 4 V. See scenarios/README.md for the fit.
pub(super) const SCOUT: Profile = {
    const KV: f32 = 16_000.;
    const RPM: f32 = 48_500.;
    const AMPS: f32 = 1.53;
    Profile {
        id: "scout",
        name: "Scout 65",
        hover_stick: 0.45,
        motor: Motor {
            kv: KV,
            max_rpm: RPM,
            spin_up_s: 0.010,
            ohms: (BENCH_V - RPM / KV) / AMPS,
            burst_a: 3.2,
            esc: Esc::FullDuty { bench_amps: AMPS },
            reaction_m: 0.00682,
            ..BUILD.motor
        },
        ..BUILD
    }
};
