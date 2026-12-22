//! Shared unit meshes. Every instance stores three affine rows and a material.
use bytemuck::{Pod, Zeroable};
use frottle_flight::Freestyle;
use glam::{Mat4, Quat, Vec3};
use wgpu::util::DeviceExt;

const VERTEX: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
const INSTANCE: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x3
];

pub(super) fn layouts() -> [Option<wgpu::VertexBufferLayout<'static>>; 2] {
    [
        Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERTEX,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Instance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &INSTANCE,
        }),
    ]
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
}

impl Vertex {
    fn new(position: Vec3, normal: Vec3) -> Self {
        Self {
            position: position.to_array(),
            normal: normal.to_array(),
        }
    }
}

fn cube() -> Vec<Vertex> {
    let mut vertices = Vec::new();
    for (u, v) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] {
        for sign in [-1., 1.] {
            let v = sign * v;
            let n = u.cross(v);
            for (x, y) in [
                (-1., -1.),
                (1., -1.),
                (1., 1.),
                (-1., -1.),
                (1., 1.),
                (-1., 1.),
            ] {
                vertices.push(Vertex::new((n + u * x + v * y) * 0.5, n));
            }
        }
    }
    vertices
}

fn cylinder() -> Vec<Vertex> {
    let mut vertices = Vec::new();
    let axis = |step: u16| {
        let (y, x) = (f32::from(step) * std::f32::consts::TAU / 16.).sin_cos();
        Vec3::new(x, y, 0.)
    };
    for step in 0..16 {
        let a = axis(step);
        let b = axis(step + 1);
        for (n, z) in [(a, -1.), (b, -1.), (b, 1.), (a, -1.), (b, 1.), (a, 1.)] {
            vertices.push(Vertex::new((n + Vec3::Z * z) * 0.5, n));
        }
        for (n, u, v) in [(Vec3::Z, a, b), (Vec3::NEG_Z, b, a)] {
            for p in [Vec3::ZERO, u, v] {
                vertices.push(Vertex::new((n + p) * 0.5, n));
            }
        }
    }
    vertices
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    rows: [[f32; 4]; 3],
    paint: [f32; 4],
    pivot: [f32; 3],
}

impl Instance {
    fn new(center: Vec3, size: Vec3, rotation: Quat, paint: [f32; 4]) -> Self {
        let transform = Mat4::from_scale_rotation_translation(size, rotation, center).transpose();
        Self {
            rows: [
                transform.x_axis.to_array(),
                transform.y_axis.to_array(),
                transform.z_axis.to_array(),
            ],
            paint,
            pivot: [0.; 3],
        }
    }
}

#[derive(Default)]
pub(super) struct Batch {
    buildings: Vec<Instance>,
    fixtures: Vec<Instance>,
    parts: Vec<Instance>,
    motors: Vec<Instance>,
}

type Paint = [f32; 4];
const MM: f32 = 0.001;
const BLACK: Paint = [0.055, 0.063, 0.08, 3.];
const CARBON: Paint = [0.17, 0.19, 0.22, 3.];
const ORANGE: Paint = [1., 0.35, 0.05, 3.];
const METAL: Paint = [0.48, 0.51, 0.53, 3.];
const IVORY: Paint = [0.97, 0.94, 0.86, 3.];

impl Batch {
    pub(super) fn block(&mut self, center: Vec3, size: Vec3, paint: [f32; 4]) {
        self.buildings
            .push(Instance::new(center, size, Quat::IDENTITY, paint));
    }

    pub(super) fn cylinder(&mut self, center: Vec3, size: Vec3, rotation: Quat, paint: [f32; 4]) {
        self.fixtures
            .push(Instance::new(center, size, rotation, paint));
    }

    // Small airframe components are dimensioned in millimetres.
    fn plate(&mut self, at: [f32; 3], size: [f32; 3], paint: Paint) {
        self.parts.push(Instance::new(
            Vec3::from_array(at) * MM,
            Vec3::from_array(size) * MM,
            Quat::IDENTITY,
            paint,
        ));
    }

    fn barrel(&mut self, at: Vec3, diameter: f32, height: f32, rotation: Quat, paint: Paint) {
        self.motors.push(Instance::new(
            at * MM,
            Vec3::new(diameter, diameter, height) * MM,
            rotation,
            paint,
        ));
    }

    pub(super) fn quad(&mut self) {
        // Sandwich frame, electronics stack, battery and skid rails.
        for (at, size, paint) in [
            ([0., 0., -27.], [108., 45., 3.], CARBON),
            ([0., 0., -4.], [105., 43., 3.], CARBON),
            ([-5., 0., -14.], [78., 34., 20.], BLACK),
            ([-5., 0., -10.], [77., 36., 2.], METAL),
            ([-12., 0., 16.], [71., 36., 36.], IVORY),
            ([-12., 0., 34.], [62., 28., 1.], CARBON),
            ([-12., 0., 34.6], [18., 19., 1.], ORANGE),
            ([-49., 0., 14.], [4., 37., 32.], BLACK),
            ([-54., 0., -9.], [6., 36., 9.], ORANGE),
        ] {
            self.plate(at, size, paint);
        }

        for side in [-1., 1.] {
            self.plate(
                [0., side * 14., -Freestyle::HEIGHT_TO_GROUND_M / MM + 8.5],
                [67., 7., 17.],
                BLACK,
            );
            self.plate([-12., side * 18., 22.], [68., 1., 1.8], ORANGE);
            let strap = -12. + side * 21.;
            self.plate([strap, 0., 16.], [9., 39., 39.], BLACK);
            self.plate([strap, 0., 36.], [10., 13., 2.], METAL);
            self.plate([strap, 0., 37.], [7., 9., 1.], BLACK);
            for x in [-42., 0., 42.] {
                self.barrel(
                    Vec3::new(x, side * 19., -15.),
                    4.5,
                    23.,
                    Quat::IDENTITY,
                    ORANGE,
                );
            }
        }
        // Antenna mast with protective end caps.
        self.barrel(
            Vec3::new(-63., 0., 18.),
            4.,
            57.,
            Quat::from_rotation_y(-0.4),
            BLACK,
        );
        for (y, width, paint) in [(0., 43., CARBON), (-22., 4., ORANGE), (22., 4., ORANGE)] {
            self.barrel(
                Vec3::new(-74., y, 44.),
                5.,
                width,
                Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
                paint,
            );
        }
        self.camera();
        let x = Freestyle::ARM_X_M / MM;
        let y = Freestyle::ARM_Y_M / MM;
        for (index, (x, y)) in (0u16..).zip([(x, y), (x, -y), (-x, y), (-x, -y)]) {
            self.arm(Vec3::new(x, y, 0.), index);
        }
    }

    fn camera(&mut self) {
        self.plate([34., 0., 15.], [20., 24., 34.], BLACK);
        for side in [-1., 1.] {
            self.plate([34., side * 13., 17.], [20., 4., 40.], ORANGE);
            self.barrel(
                Vec3::new(34., side * 16., 27.),
                7.,
                3.,
                Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
                METAL,
            );
        }
        let axis = Quat::from_rotation_y(1.25);
        let lens = Vec3::new(49., 0., 32.);
        for (z, d, h, paint) in [
            (-13., 27., 12., CARBON),
            (-7., 24., 4., BLACK),
            (-4., 23., 2., ORANGE),
            (-2., 22., 3., CARBON),
            (-0.5, 17., 1., METAL),
            (0., 15., 1., BLACK),
            (0.5, 12., 1., [0.06, 0.26, 0.35, 3.]),
            (1., 8., 0.4, [0.015, 0.06, 0.12, 3.]),
        ] {
            self.barrel(lens + axis * Vec3::Z * z, d, h, axis, paint);
        }
        self.barrel(lens + axis * Vec3::new(-2., -3., 1.3), 2., 0.4, axis, IVORY);
    }

    fn arm(&mut self, offset: Vec3, index: u16) {
        let angle = offset.y.atan2(offset.x);
        let axis = Quat::from_rotation_z(angle);
        let length = offset.length();
        // Laminated arm, three motor leads and two strain relief bands.
        for (y, z, width, height, paint) in [
            (0., -18., 16., 6., CARBON),
            (0., -21., 13., 2., BLACK),
            (-2.5, -14., 2., 2., BLACK),
            (0., -14., 2., 2., ORANGE),
            (2.5, -14., 2., 2., BLACK),
        ] {
            self.parts.push(Instance::new(
                (offset * 0.5 + axis * Vec3::new(0., y, z)) * MM,
                Vec3::new(length, width, height) * MM,
                axis,
                paint,
            ));
        }
        for r in [0.47, 0.77] {
            self.parts.push(Instance::new(
                (offset * r - Vec3::Z * 17.) * MM,
                Vec3::new(5., 17., 10.) * MM,
                axis,
                BLACK,
            ));
        }
        for (z, d, h, paint) in [
            (-19., 31., 6., BLACK),
            (-14., 29., 4., METAL),
            (-6., 27., 13., CARBON),
            (1., 26., 3., ORANGE),
            (7., 28., 9., BLACK),
            (12., 27., 2., METAL),
            (14., 19., 3., CARBON),
            (18., 12., 7., BLACK),
            (23., 8., 4., ORANGE),
            (25., 4., 1., METAL),
        ] {
            self.barrel(offset + Vec3::Z * z, d, h, Quat::IDENTITY, paint);
        }
        let pivot = (offset + Vec3::Z * 20.) * MM;
        let direction = if index == 0 || index == 3 { 1. } else { -1. };
        let radius = Freestyle::PROP_RADIUS_M / MM;
        for blade in [0., 1., 2.] {
            let spin = Quat::from_rotation_z(angle + blade * std::f32::consts::TAU / 3.);
            let paint = |[r, g, b, _]: Paint| [r, g, b, 4. + f32::from(index)];
            // A pitched root leads to a swept elliptical blade with a contrasting tip.
            let mut neck = Instance::new(
                pivot + spin * Vec3::X * 0.013,
                Vec3::new(22., 7., 2.) * MM,
                spin * Quat::from_rotation_x(direction * 0.34),
                paint(CARBON),
            );
            neck.pivot = pivot.to_array();
            self.parts.push(neck);
            for (r, drift, len, width, tint) in [
                ((radius + 11.) * 0.5, -1., radius - 11., 14., CARBON),
                (radius - 5., -4., 10., 8., ORANGE),
            ] {
                let mut foil = Instance::new(
                    pivot + spin * Vec3::new(r, direction * drift, 0.) * MM,
                    Vec3::new(len, width, 1.6) * MM,
                    spin * Quat::from_rotation_z(-0.12 * direction)
                        * Quat::from_rotation_x(direction * 0.21),
                    paint(tint),
                );
                foil.pivot = pivot.to_array();
                self.motors.push(foil);
            }
        }
    }
}

mod model;
pub use model::Model;

struct Primitives {
    vertices: wgpu::Buffer,
    instances: wgpu::Buffer,
    count: u32,
    copies: u32,
    fixed: u32,
}

impl Primitives {
    fn upload(
        device: &wgpu::Device,
        vertices: &[Vertex],
        mut instances: Vec<Instance>,
        moving: &[Instance],
    ) -> Self {
        // The shadow pass draws only the prefix. Flight uses the very same buffer.
        let fixed = instances.len();
        instances.extend_from_slice(moving);
        let buffer = |contents| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Blueprint instance batch"),
                contents,
                usage: wgpu::BufferUsages::VERTEX,
            })
        };
        Self {
            vertices: buffer(bytemuck::cast_slice(vertices)),
            instances: buffer(bytemuck::cast_slice(&instances)),
            fixed: u32::try_from(fixed).unwrap_or_default(),
            count: u32::try_from(vertices.len()).unwrap_or_default(),
            copies: u32::try_from(instances.len()).unwrap_or_default(),
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, fly: bool) {
        let count = if fly { self.copies } else { self.fixed };
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.draw(0..self.count, 0..count);
    }
}

pub(super) struct Geometry {
    boxes: Primitives,
    cylinders: Primitives,
}

impl Geometry {
    pub(super) fn upload(device: &wgpu::Device, batch: Batch) -> Self {
        Self {
            boxes: Primitives::upload(device, &cube(), batch.buildings, &batch.parts),
            cylinders: Primitives::upload(device, &cylinder(), batch.fixtures, &batch.motors),
        }
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, fly: bool) {
        self.boxes.draw(pass, fly);
        self.cylinders.draw(pass, fly);
    }
}
