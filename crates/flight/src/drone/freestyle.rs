use super::{Battery, Esc, Gains, Motor, Payload, Profile, Prop};
use glam::{Mat3, Vec3};

/// Nominal 5-inch freestyle build. Loaded RPM and coefficients are estimates.
/// The training pack keeps its charge while terminal voltage follows load.
pub struct Freestyle;

impl Freestyle {
    /// Includes the pack. The mounted camera is a separate rigid payload.
    pub const FRAME_AND_PACK_KG: f32 = 0.620;
    pub const CAMERA_KG: f32 = 0.074;
    pub const CAMERA_CENTER_M: [f32; 3] = [0.041, 0., 0.047];
    pub const CAMERA_TILT_DEG: f32 = 25.;
    pub const CAMERA_SIDE_M: f32 = 0.038;
    pub const MASS_KG: f32 = Self::FRAME_AND_PACK_KG + Self::CAMERA_KG;
    pub const ARM_X_M: f32 = 0.075;
    pub const ARM_Y_M: f32 = 0.084;
    pub const PROP_RADIUS_M: f32 = 0.0635;
    pub const HEIGHT_TO_GROUND_M: f32 = 0.045;
    pub const CELLS: u8 = 6;
    pub const CAPACITY_MAH: u16 = 1400;
    pub const MOTOR_KV: f32 = 1850.;
    pub const NOMINAL_V: f32 = Self::CELLS as f32 * 3.7;
    pub const MAX_RPM: f32 = Self::MOTOR_KV * Self::NOMINAL_V * 0.74;
    pub const HOVER_STICK: f32 = 0.30;

    // Static bench coefficient at nominal pack voltage.
    const THRUST_N_PER_RPM2: f32 = 1.4712852e-8;
    pub const MAX_MOTOR_N: f32 = Self::THRUST_N_PER_RPM2 * Self::MAX_RPM * Self::MAX_RPM;
    pub(crate) const CENTRE_M: Vec3 = {
        let [x, y, z] = Self::CAMERA_CENTER_M;
        let share = Self::CAMERA_KG / Self::MASS_KG;
        Vec3::new(x * share, y * share, z * share)
    };

    // Parallel-axis theorem for a rigid frame and a uniform cube about
    // their common centre. The high forward mount couples roll and yaw.
    pub(crate) const INERTIA_KG_M2: Mat3 = {
        let [x, y, z] = Self::CAMERA_CENTER_M;
        let reduced = Self::FRAME_AND_PACK_KG * Self::CAMERA_KG / Self::MASS_KG;
        let cube = Self::CAMERA_KG * Self::CAMERA_SIDE_M * Self::CAMERA_SIDE_M / 6.;
        let xx = 0.0024 + cube + reduced * (y * y + z * z);
        let yy = 0.0027 + cube + reduced * (x * x + z * z);
        let zz = 0.0040 + cube + reduced * (x * x + y * y);
        let xy = -reduced * x * y;
        let xz = -reduced * x * z;
        let yz = -reduced * y * z;
        Mat3::from_cols(
            Vec3::new(xx, xy, xz),
            Vec3::new(xy, yy, yz),
            Vec3::new(xz, yz, zz),
        )
    };
}

pub(super) const BUILD: Profile = Profile {
    id: "freestyle",
    name: "Freestyle 5\"",
    wheelbase_m: 0.225_219_89,
    ground_height_m: Freestyle::HEIGHT_TO_GROUND_M,
    fpv_mount_m: [0.068, 0., -0.004],
    hover_stick: Freestyle::HOVER_STICK,
    gains: Gains {
        p_per_s: [82., 82., 55.],
        i_per_s2: [250., 250., 130.],
        d: [0.86, 0.86, 0.50],
        feedforward: [0.32, 0.32, 0.15],
    },

    mass_kg: Freestyle::MASS_KG,
    crash_mps: 6.,
    centre_m: Freestyle::CENTRE_M,
    inertia: Freestyle::INERTIA_KG_M2,
    arm_x_m: Freestyle::ARM_X_M,
    arm_y_m: Freestyle::ARM_Y_M,
    prop_radius_m: Freestyle::PROP_RADIUS_M,
    rim_m: Freestyle::PROP_RADIUS_M,
    rim_z_m: [
        -Freestyle::HEIGHT_TO_GROUND_M,
        Freestyle::HEIGHT_TO_GROUND_M,
    ],
    motor_foot_m: [0., 0.],
    payload: &[Payload {
        centre_m: Vec3::from_array(Freestyle::CAMERA_CENTER_M),
        half_m: Vec3::splat(0.5 * Freestyle::CAMERA_SIDE_M),
        tilt_deg: Freestyle::CAMERA_TILT_DEG,
    }],

    area_cd: Vec3::new(0.018, 0.023, 0.026),
    angular_drag: 0.00008,
    planar_drag: 0.32 * Freestyle::FRAME_AND_PACK_KG,
    wake_load_n: 1.5,
    motor: Motor {
        kv: Freestyle::MOTOR_KV,
        max_rpm: Freestyle::MAX_RPM,
        thrust_n_per_rpm2: Freestyle::THRUST_N_PER_RPM2,
        inertia: 3e-6,
        spin_up_s: 0.016,
        // Effective series resistance at 24 V including drive losses.
        ohms: 0.16776,
        burst_a: 60.,
        esc: Esc::Limited { duty: 0.947 },
        reaction_m: 0.0104,
        prop: Prop::Gf51466,
    },
    battery: Battery {
        cells: Freestyle::CELLS,
        capacity_mah: Freestyle::CAPACITY_MAH,
        full_speed_v: Freestyle::NOMINAL_V,
        open_v: Freestyle::CELLS as f32 * 3.95,
        ohms: 0.012,
        polarization_ohms: 0.005,
        relax_s: 0.223,
    },
};
