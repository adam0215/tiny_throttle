//! Catalogue shared by the pilot, lab, renderer and fixed-step simulation.
//! IDs belong to save files. The order of ALL is only the display order.
use crate::Gains;
use glam::{Mat3, Vec3};

mod freestyle;
mod whoop;

pub use freestyle::Freestyle;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Drone {
    #[default]
    Freestyle,
    Whoop,
    Scout,
}

impl Drone {
    pub const ALL: &'static [Self] = &[Self::Freestyle, Self::Whoop, Self::Scout];

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|drone| drone.id() == id)
    }

    pub(super) const fn profile(self) -> &'static Profile {
        match self {
            Self::Freestyle => &freestyle::BUILD,
            Self::Whoop => &whoop::BUILD,
            Self::Scout => &whoop::SCOUT,
        }
    }

    pub const fn id(self) -> &'static str {
        self.profile().id
    }

    pub const fn name(self) -> &'static str {
        self.profile().name
    }

    /// Flight mass, including battery and camera.
    pub const fn mass_kg(self) -> f32 {
        self.profile().mass_kg
    }

    pub const fn cells(self) -> u8 {
        self.profile().battery.cells
    }

    pub const fn capacity_mah(self) -> u16 {
        self.profile().battery.capacity_mah
    }

    pub const fn max_rpm(self) -> f32 {
        self.profile().motor.max_rpm
    }

    /// Static bench force of one rotor at its measured shaft speed. Inflight
    /// forces also include inflow and proximity corrections in propulsion.
    pub const fn static_thrust_n(self, rpm: f32) -> f32 {
        self.profile().motor.thrust_n_per_rpm2 * rpm * rpm
    }

    pub const fn wheelbase_m(self) -> f32 {
        self.profile().wheelbase_m
    }

    pub const fn prop_radius_m(self) -> f32 {
        self.profile().prop_radius_m
    }

    /// Outer radius of one rotor, including its guard if fitted.
    pub const fn rim_radius_m(self) -> f32 {
        self.profile().rim_m
    }

    /// Planar reach from frame centre, including any prop guards.
    pub const fn radius_m(self) -> f32 {
        0.5 * self.wheelbase_m() + self.rim_radius_m()
    }

    pub const fn ground_height_m(self) -> f32 {
        self.profile().ground_height_m
    }

    pub const fn fpv_mount_m(self) -> [f32; 3] {
        self.profile().fpv_mount_m
    }

    pub const fn hover_stick(self) -> f32 {
        self.profile().hover_stick
    }

    /// Front left, front right, rear left, rear right in body axes.
    pub const fn motor_centres_m(self) -> [[f32; 3]; 4] {
        let flight = self.profile();
        let x = flight.arm_x_m;
        let y = flight.arm_y_m;
        [[x, y, 0.], [x, -y, 0.], [-x, y, 0.], [-x, -y, 0.]]
    }
}

pub(super) struct Profile {
    id: &'static str,
    name: &'static str,
    wheelbase_m: f32,
    ground_height_m: f32,
    fpv_mount_m: [f32; 3],
    hover_stick: f32,
    pub(super) gains: Gains,

    pub(super) mass_kg: f32,
    /// Motor cut on a solid strike, measured along the contact normal.
    pub(super) crash_mps: f32,
    pub(super) centre_m: Vec3,
    pub(super) inertia: Mat3,
    pub(super) arm_x_m: f32,
    pub(super) arm_y_m: f32,
    pub(super) prop_radius_m: f32,
    pub(super) rim_m: f32,
    pub(super) rim_z_m: [f32; 2],
    pub(super) motor_foot_m: [f32; 2],
    pub(super) payload: &'static [Payload],

    pub(super) area_cd: Vec3,
    pub(super) angular_drag: f32,
    pub(super) planar_drag: f32,
    pub(super) wake_load_n: f32,
    pub(super) motor: Motor,
    pub(super) battery: Battery,
}

impl Profile {
    pub(super) const fn torque_arms(&self) -> Vec3 {
        Vec3::new(self.arm_y_m, self.arm_x_m, self.motor.reaction_m)
    }

    pub(super) const fn disc_area_m2(&self) -> f32 {
        4. * core::f32::consts::PI * self.prop_radius_m * self.prop_radius_m
    }
}

pub(super) struct Payload {
    pub(super) centre_m: Vec3,
    pub(super) half_m: Vec3,
    pub(super) tilt_deg: f32,
}

pub(super) struct Motor {
    pub(super) kv: f32,
    pub(super) max_rpm: f32,
    pub(super) thrust_n_per_rpm2: f32,
    pub(super) inertia: f32,
    pub(super) spin_up_s: f32,
    pub(super) ohms: f32,
    pub(super) burst_a: f32,
    pub(super) esc: Esc,
    pub(super) reaction_m: f32,
    pub(super) prop: Prop,
}

impl Motor {
    pub(super) const fn max_motor_n(&self) -> f32 {
        self.thrust_n_per_rpm2 * self.max_rpm * self.max_rpm
    }

    pub(super) const fn kt(&self) -> f32 {
        60. / (core::f32::consts::TAU * self.kv)
    }
}

pub(super) enum Esc {
    /// Reserve modulation headroom at the nominal voltage.
    Limited { duty: f32 },
    /// Use the full rail and budget for all four motors under load.
    FullDuty { bench_amps: f32 },
}

pub(super) enum Prop {
    Gf51466,
    Gf1219s,
}

pub(super) struct Battery {
    cells: u8,
    capacity_mah: u16,
    pub(super) full_speed_v: f32,
    pub(super) open_v: f32,
    pub(super) ohms: f32,
    pub(super) polarization_ohms: f32,
    pub(super) relax_s: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_ids_and_geometry_match_each_production_build() {
        for &drone in Drone::ALL {
            assert_eq!(Drone::from_id(drone.id()), Some(drone));
            let [fl, fr, rl, rr] = drone.motor_centres_m().map(Vec3::from_array);
            assert!(fl.x > 0. && fl.y > 0. && fr.x > 0. && fr.y < 0.);
            assert_eq!((fl, fr), (-rr, -rl));
            assert!((fl.distance(rr) - drone.wheelbase_m()).abs() < 1e-7);
            assert!(fl.distance(rl).min(fl.distance(fr)) > 2. * drone.prop_radius_m());
            assert!(drone.rim_radius_m() >= drone.prop_radius_m());
            let inertia = drone.profile().inertia;
            assert_eq!(inertia, inertia.transpose());
            assert!(inertia.determinant() > 0.);
        }
        assert_eq!(Drone::from_id(""), None);
    }
}
