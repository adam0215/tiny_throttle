//! One fixed-size record per rendered pose, plus a marker on world departure.
//! The recording spans all worlds and has its own clock, separate from rewind.
use crate::{
    session::Session,
    world::{BenchCamera, View},
};
use frottle_workers::recording::Trace;
use glam::{Mat4, Quat, Vec3, camera::rh::view};
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Clone, Copy)]
pub(crate) struct Frame<S> {
    pub world: S,
    pub hour: f32,
    pub drone: S,
    pub size: [u32; 2],
    pub menu: Option<Selection<S>>,
    pub position_m: [f32; 3],
    pub velocity_mps: [f32; 3],
    orientation_xyzw: [f32; 4],
    sticks: [f32; 4],
    rewind: bool,
    crashed: bool,
    pub scene: Scene,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct Selection<S> {
    pub page: S,
    pub row: usize,
    pub item: S,
    pub value: Option<f32>,
    pub preview: Option<S>,
    pub tuning: bool,
}

#[derive(Clone, Copy)]
pub(crate) enum Scene {
    Loading,
    Bench(BenchCamera),
    Flight {
        eye: [f32; 3],
        forward: [f32; 3],
        vp: [f32; 16],
        body: [f32; 16],
        fpv: bool,
        showcase: bool,
        time: f32,
        rpm: [f32; 4],
        phase: Option<[f32; 4]>,
        wind: [f32; 2],
        airflow: [f32; 3],
    },
}

impl Scene {
    pub(crate) fn flight(v: &View) -> Self {
        Self::Flight {
            eye: v.eye.into(),
            forward: v.vp.row(3).truncate().into(),
            vp: v.vp.to_cols_array(),
            body: v.body.to_cols_array(),
            fpv: v.fpv,
            showcase: v.showcase,
            time: v.time,
            rpm: v.rpm,
            phase: v.phase,
            wind: v.wind,
            airflow: v.airflow,
        }
    }
}

impl Session {
    pub(crate) fn note(&self, size: [u32; 2], scene: impl FnOnce() -> Scene) {
        if !self.recording.active() {
            return;
        }
        self.recording
            .sample(Instant::now(), || self.frame(size, scene()));
    }

    pub(crate) fn frame(&self, size: [u32; 2], scene: Scene) -> Frame<&'static str> {
        Frame {
            world: self.settings.place().slug(),
            hour: self.settings.hour,
            drone: self.settings.drone().id(),
            size,
            menu: self.menu.as_ref().map(|m| {
                let (item, value) = m.focus(self.settings, self.started);
                Selection {
                    page: m.page.title(),
                    row: m.selected,
                    item,
                    value,
                    preview: m.preview(&self.settings).map(|d| d.id()),
                    tuning: m.tuning.is_some(),
                }
            }),
            position_m: self.quad.position_m(),
            velocity_mps: self.quad.velocity_mps(),
            orientation_xyzw: self.quad.orientation_xyzw(),
            sticks: self.sticks,
            rewind: self.rewinding(),
            crashed: self.quad.crashed(),
            scene,
        }
    }
}

#[derive(PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Stage {
    Loading,
    Bench,
    Flight { fpv: bool, showcase: bool },
}

#[derive(PartialEq, Serialize, Deserialize)]
pub(crate) struct Context<S> {
    world: S,
    hour: f32,
    drone: S,
    size: [u32; 2],
    menu: Option<Selection<S>>,
    rewind: bool,
    crashed: bool,
    stage: Stage,
}

// Keep the physical and interpolated poses separate. Derive the projection
// and body matrices on review, instead of storing their redundant columns.
// Scales are units per metre, second or radian.
impl Trace for Frame<&'static str> {
    type State = Context<&'static str>;

    fn pack(self, row: &mut Vec<i32>) -> Self::State {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Round to the nearest fixed-point recording unit"
        )]
        let mut add = |values: &[f32], scale: f32| {
            row.extend(values.iter().map(|&v| (v * scale).round() as i32));
        };
        add(&self.position_m, 10000.);
        add(&self.velocity_mps, 1000.);
        add(&self.orientation_xyzw, 100000.);
        add(&self.sticks, 1000.);
        let stage = match self.scene {
            Scene::Loading => Stage::Loading,
            Scene::Bench(camera) => {
                add(bytemuck::cast_slice(std::slice::from_ref(&camera)), 100000.);
                Stage::Bench
            }
            Scene::Flight {
                eye,
                forward,
                vp,
                body,
                fpv,
                showcase,
                time,
                rpm,
                phase,
                wind,
                airflow,
            } => {
                let up = Mat4::from_cols_array(&vp).row(1).truncate();
                let transform = Mat4::from_cols_array(&body);
                add(&eye, 100000.);
                add(&forward, 100000.);
                add(&up.to_array(), 100000.);
                add(&transform.w_axis.truncate().to_array(), 100000.);
                add(&Quat::from_mat4(&transform).to_array(), 100000.);
                add(&[time], 10000.);
                add(&rpm, 1.);
                add(&wind, 1000.);
                add(&airflow, 1000.);
                // Keep the original forty channels in place. A seek must
                // reproduce all four blades without replaying earlier ticks.
                if let Some(angles) = phase {
                    row.extend(angles.map(|v| v.to_bits().cast_signed()));
                }
                Stage::Flight { fpv, showcase }
            }
        };
        Context {
            world: self.world,
            hour: self.hour,
            drone: self.drone,
            size: self.size,
            menu: self.menu,
            rewind: self.rewind,
            crashed: self.crashed,
            stage,
        }
    }
}

fn read<const N: usize>(data: &mut &[i32], scale: f32) -> Result<[f32; N], &'static str> {
    let (v, rest) = data.split_first_chunk::<N>().ok_or("Short motion record")?;
    *data = rest;
    Ok(v.map(|n| n as f32 / scale))
}

impl<S> Frame<S> {
    pub(crate) fn unpack(context: Context<S>, mut row: &[i32]) -> Result<Self, &'static str> {
        let Context {
            world,
            hour,
            drone,
            size,
            menu,
            rewind,
            crashed,
            stage,
        } = context;
        if !(0.0..=24.0).contains(&hour) {
            return Err("Invalid recording hour");
        }
        let [width, height] = size;
        if !(1..=8192).contains(&width)
            || !(1..=8192).contains(&height)
            || width * height > 16_777_216
        {
            return Err("Invalid recording dimensions");
        }
        let position_m = read(&mut row, 10000.)?;
        let velocity_mps = read(&mut row, 1000.)?;
        let orientation_xyzw = read(&mut row, 100000.)?;
        let sticks = read(&mut row, 1000.)?;
        let scene = match stage {
            Stage::Loading => Scene::Loading,
            Stage::Bench => {
                let floats =
                    read::<{ size_of::<BenchCamera>() / size_of::<f32>() }>(&mut row, 100000.)?;
                let camera = bytemuck::pod_read_unaligned(bytemuck::cast_slice(&floats));
                Scene::Bench(camera)
            }
            Stage::Flight { fpv, showcase } => {
                let eye = read(&mut row, 100000.)?;
                let forward = Vec3::from_array(read(&mut row, 100000.)?)
                    .try_normalize()
                    .ok_or("Invalid camera direction")?;
                let up = Vec3::from_array(read(&mut row, 100000.)?);
                let centre = Vec3::from_array(read(&mut row, 100000.)?);
                let rotation = Quat::from_array(read(&mut row, 100000.)?);
                if rotation.length_squared() < 0.5 || forward.cross(up).length_squared() < 0.0001 {
                    return Err("Invalid recorded pose");
                }
                let aspect = width as f32 / height as f32;
                let projection = View::projection(2. * up.length().recip().atan(), aspect);
                let vp =
                    projection * view::look_to_mat4(Vec3::from_array(eye), forward, up.normalize());
                let body = Mat4::from_rotation_translation(rotation.normalize(), centre);
                let [time] = read(&mut row, 10000.)?;
                let rpm = read(&mut row, 1.)?;
                let wind = read(&mut row, 1000.)?;
                let airflow = read(&mut row, 1000.)?;
                let phase = if row.is_empty() {
                    // Legacy recordings use the same speed-only clock as camera tracks.
                    None
                } else {
                    let (bits, rest) = row.split_first_chunk::<4>().ok_or("Short rotor record")?;
                    row = rest;
                    let angles = bits.map(|v| f32::from_bits(v.cast_unsigned()));
                    if !angles.iter().all(|v| v.abs() <= std::f32::consts::TAU) {
                        return Err("Invalid rotor angle");
                    }
                    Some(angles)
                };
                Scene::Flight {
                    eye,
                    forward: forward.to_array(),
                    vp: vp.to_cols_array(),
                    body: body.to_cols_array(),
                    fpv,
                    showcase,
                    time,
                    rpm,
                    phase,
                    wind,
                    airflow,
                }
            }
        };
        if !row.is_empty() {
            return Err("Unexpected motion channels");
        }
        Ok(Self {
            world,
            hour,
            drone,
            size,
            menu,
            position_m,
            velocity_mps,
            orientation_xyzw,
            sticks,
            rewind,
            crashed,
            scene,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Settings;

    #[test]
    fn trace_keeps_the_rolled_lens_and_the_interpolated_body() -> Result<(), &'static str> {
        let session = Session::new(Settings::default());
        let eye = Vec3::new(-83.415_27, 4.329_174, 2.45);
        let forward = Vec3::new(0.7, 0.3, -0.5).normalize();
        let up = forward.cross(Vec3::Y).normalize();
        let vp = View::projection(1.13, 1.6) * view::look_to_mat4(eye, forward, up);
        let body = Mat4::from_rotation_translation(Quat::from_rotation_x(2.373), eye - up);
        let scene = Scene::Flight {
            eye: eye.into(),
            forward: forward.into(),
            vp: vp.to_cols_array(),
            body: body.to_cols_array(),
            fpv: false,
            showcase: false,
            time: 3577.25,
            rpm: [22010., 24018., 22808., 19023.],
            phase: Some([0.10007243, 2.003456, std::f32::consts::PI, 6.28317]),
            wind: [-1.135, 0.35],
            airflow: [0.771, 0., 0.127],
        };
        let frame = session.frame([2560, 1600], scene);
        let mut row = Vec::new();
        let context = frame.pack(&mut row);
        assert_eq!(row.len(), 44);
        let decoded = Frame::unpack(context, &row)?;
        let Scene::Flight {
            vp: lens,
            body: craft,
            time,
            rpm,
            phase,
            ..
        } = decoded.scene
        else {
            return Err("Missing camera");
        };
        assert_eq!(time, 3577.25);
        assert_eq!(rpm, [22010., 24018., 22808., 19023.]);
        assert_eq!(
            phase,
            Some([0.10007243, 2.003456, std::f32::consts::PI, 6.28317])
        );
        assert!(Mat4::from_cols_array(&craft).abs_diff_eq(body, 0.00002));
        let lens = Mat4::from_cols_array(&lens);
        for d in [0.5, 2., 40.] {
            let at = eye + (forward + 0.4 * up) * d;
            let drift = (lens.project_point3(at) - vp.project_point3(at)).abs();
            assert!(drift.max_element() * 1280. < 0.2, "{drift:?}");
        }
        let unpack = |row: &[i32]| Frame::unpack(frame.pack(&mut Vec::new()), row);
        for angle in [f32::NAN, f32::INFINITY, 7., -7.] {
            *row.last_mut().ok_or("Missing angle")? = angle.to_bits().cast_signed();
            assert!(unpack(&row).is_err());
        }
        for n in (41..44).rev() {
            row.truncate(n);
            assert!(unpack(&row).is_err());
        }
        row.truncate(40);
        assert!(matches!(
            unpack(&row)?.scene,
            Scene::Flight { phase: None, .. }
        ));
        Ok(())
    }
}
