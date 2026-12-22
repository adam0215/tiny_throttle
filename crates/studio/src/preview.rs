use frottle_flight::Freestyle;
use glam::{
    Mat4, Vec3,
    camera::rh::{proj::directx, view},
};
use std::f32::consts::{FRAC_PI_2, TAU};
use tiny_throttle::world::{StudioSettings, View};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Angle {
    #[default]
    ThreeQuarter,
    Front,
    Side,
    Top,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Camera {
    pub preset: Option<Angle>,
    yaw: f32,
    elevation: f32,
    zoom: f32,
    pub focus: Vec3,
    pub free: bool,
}

impl From<Angle> for Camera {
    fn from(angle: Angle) -> Self {
        let (yaw, elevation) = match angle {
            Angle::ThreeQuarter => (-55_f32.to_radians(), 37_f32.to_radians()),
            Angle::Front => (0., 0.),
            Angle::Side => (-FRAC_PI_2, 0.),
            Angle::Top => (0., FRAC_PI_2),
        };
        Self {
            preset: Some(angle),
            yaw,
            elevation,
            zoom: 1.,
            focus: Vec3::ZERO,
            free: false,
        }
    }
}

impl Camera {
    pub(crate) fn orbit(&mut self, dx: f32, dy: f32) {
        let old = self.direction();
        self.preset = None;
        self.yaw = (self.yaw - dx * 0.009) % TAU;
        self.elevation = (self.elevation + dy * 0.009).clamp(-FRAC_PI_2, FRAC_PI_2);
        if self.free {
            self.focus += (old - self.direction()) * DISTANCE;
        }
    }

    pub(crate) fn zoom(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(0.52, 5.);
    }

    fn direction(self) -> Vec3 {
        let (sin, cos) = self.elevation.sin_cos();
        Vec3::new(self.yaw.cos() * cos, self.yaw.sin() * cos, sin)
    }

    fn right(self) -> Vec3 {
        Vec3::new(-self.yaw.sin(), self.yaw.cos(), 0.)
    }

    pub(crate) fn move_local(&mut self, right: f32, forward: f32, up: f32) {
        self.focus += self.right() * right - self.direction() * forward + Vec3::Z * up;
    }

    pub(crate) fn view(self, [w, h]: [f32; 2], target: Subject, blueprint: bool) -> View {
        let aspect = w / h;
        let (center, distance, fov) = match target {
            Subject::Model => (
                Vec3::Z * 1.45,
                0.62,
                2. * ((0.208 / aspect).max(0.183) / 0.62).atan(),
            ),
            Subject::Swatch => (Vec3::ZERO, 2.6, 0.84),
            Subject::World => (WORLD_CENTER, DISTANCE, 1.04),
        };
        let direction = self.direction();
        let eye = center + self.focus + distance * direction;
        let up = direction.cross(self.right());
        let fov = 2. * ((0.5 * fov).tan() / self.zoom).atan();
        View {
            showcase: target == Subject::Model && !blueprint,
            fpv: false,
            vp: directx::perspective(fov, aspect, 0.007, 1200.)
                * view::look_at_mat4(eye, eye - direction, up),
            eye,
            body: Mat4::from_translation(Vec3::Z * 1.45),
            time: 0.,
            rpm: [0.; 4],
        }
    }
}

const WORLD_CENTER: Vec3 = Vec3::new(14., 0., 5.);
const DISTANCE: f32 = 44.;
pub(crate) const MIN_MM: f32 = 76.;
pub(crate) const MAX_RPM: f32 = 360.;
pub(crate) const STOCK_MM: f32 = (Freestyle::PROP_RADIUS_M * 2000.).round();
pub(crate) const MATERIALS: [&str; 11] = [
    "Enamel",
    "Orange",
    "LED",
    "Steel",
    "Lacquer",
    "Aluminium",
    "Concrete",
    "Rubber",
    "Epoxy",
    "Reflective",
    "Zinc",
];
pub(crate) const DEBUG: [&str; 9] = [
    "Shaded",
    "Albedo",
    "Normals",
    "Roughness",
    "Indirect",
    "Sun",
    "Probes",
    "Collision",
    "LOD",
];
pub(crate) const TONES: [&str; 3] = ["Neutral", "AgX", "Tony"];
pub(crate) const REFLECTIONS: [&str; 3] = ["Off", "Single", "Local"];

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Workspace {
    #[default]
    Model,
    Material,
    World,
    Lighting,
}
impl Workspace {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::Material => "material",
            Self::World => "world",
            Self::Lighting => "lighting",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Subject {
    Model,
    #[default]
    Swatch,
    World,
}
impl Subject {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::Swatch => "swatch",
            Self::World => "world",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct Placement {
    solids: [[f32; 6]; 24],
    count: usize,
}

impl Placement {
    pub(crate) fn boxes(&self) -> &[[f32; 6]] {
        self.solids.split_at(self.count).0
    }
    pub(crate) fn add(&mut self, value: [f32; 6]) -> Result<(), String> {
        *self
            .solids
            .get_mut(self.count)
            .ok_or("Placement limit reached (24)")? = value;
        self.count += 1;
        Ok(())
    }
    pub(crate) fn undo(&mut self) {
        if let Some(i) = self.count.checked_sub(1) {
            self.count = i;
        }
    }
    pub(crate) fn last_mut(&mut self) -> Option<&mut [f32; 6]> {
        self.solids.get_mut(self.count.checked_sub(1)?)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Bake {
    Quick,
    Final,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Preview {
    pub workspace: Workspace,
    pub sample: Subject,
    pub settings: StudioSettings,
    pub placement: Placement,
    pub camera: Camera,
    model: Camera,
    swatch: Camera,
    world: Camera,
    pub saved: [Option<Camera>; 2],
    pub reference: Option<StudioSettings>,
    pub blueprint: bool,
    pub rpm: f32,
    pub diameter: f32,
    pub phase: f32,
    pub profile: bool,
    pub bake: Option<Bake>,
}

impl Default for Preview {
    fn default() -> Self {
        let camera = Angle::ThreeQuarter.into();
        Self {
            workspace: Workspace::Model,
            sample: Subject::Swatch,
            settings: StudioSettings::default(),
            placement: Placement::default(),
            camera,
            model: camera,
            swatch: camera,
            world: camera,
            saved: [None; 2],
            reference: None,
            blueprint: false,
            rpm: 0.,
            diameter: STOCK_MM,
            phase: 0.,
            profile: false,
            bake: None,
        }
    }
}

impl Preview {
    pub(crate) fn subject(&self) -> Subject {
        match self.workspace {
            Workspace::Model => Subject::Model,
            Workspace::Material => self.sample,
            Workspace::World | Workspace::Lighting => Subject::World,
        }
    }
    fn stored_camera(&mut self) -> &mut Camera {
        match self.subject() {
            Subject::Model => &mut self.model,
            Subject::Swatch => &mut self.swatch,
            Subject::World => &mut self.world,
        }
    }
    pub(crate) fn switch(&mut self, workspace: Workspace, sample: Subject) {
        *self.stored_camera() = self.camera;
        self.workspace = workspace;
        self.sample = sample;
        self.camera = *self.stored_camera();
        if workspace == Workspace::Material && self.settings.roughness < 0. {
            self.settings.select_material(self.settings.material);
        }
    }

    pub(crate) fn gpu(&self) -> StudioSettings {
        let mut settings = self.settings;
        settings.mode = match self.subject() {
            Subject::Model => 0,
            Subject::Swatch => 1,
            Subject::World => 2,
        };
        settings
    }
    pub(crate) fn view(&self, size: [f32; 2]) -> View {
        self.camera.view(size, self.subject(), self.blueprint)
    }

    pub(crate) fn advance(&mut self, seconds: f32) {
        self.phase = (self.phase + seconds * self.rpm * TAU / 60.) % TAU;
    }

    pub(crate) fn compare(&mut self) {
        if let Some(other) = &mut self.reference {
            std::mem::swap(&mut self.settings, other);
        } else {
            self.reference = Some(self.settings);
        }
    }

    pub(crate) fn bookmark(&mut self, second: bool, save: bool) -> Result<(), String> {
        let [a, b] = &mut self.saved;
        let slot = if second { b } else { a };
        if save {
            *slot = Some(self.camera);
        } else {
            self.camera = slot.ok_or("Save this camera first")?;
        }
        Ok(())
    }

    fn point(&mut self, eye: Vec3, yaw: f32, elevation: f32) {
        self.camera.preset = None;
        self.camera.free = true;
        self.camera.yaw = yaw;
        self.camera.elevation = elevation;
        self.camera.focus = eye - WORLD_CENTER - DISTANCE * self.camera.direction();
    }
}

pub(crate) const HELP: &str = "cargo studio [get | workspace model|material|world|lighting | view three-quarter|front|side|top | orbit YAW ELEVATION | zoom FACTOR | fly X Y Z YAW PITCH | bookmark save|recall a|b | scene studio|blueprint | rpm SPEED | diameter MM | phase DEGREES | material NAME | sample swatch|model|world | tint R G B | set PARAMETER VALUE | sun AZIMUTH ELEVATION | tone neutral|agx|tony | stochastic on|off | reflection off|single|local | place X Y Z W D H | undo | clear | debug MODE | profile on|off | bake quick|final | reference | compare | save | load | reload | capture | render [SCRIPT] | proof [SCRIPT] | reset | quit]";

fn number(input: &str, low: f32, high: f32) -> Result<f32, String> {
    input
        .parse::<f32>()
        .ok()
        .filter(|v| (low..=high).contains(v))
        .ok_or_else(|| format!("Expected a number in {low}..={high}"))
}

fn index(name: &str, names: &[&str]) -> Result<u32, String> {
    names
        .iter()
        .position(|v| name.eq_ignore_ascii_case(v))
        .and_then(|i| u32::try_from(i).ok())
        .ok_or_else(|| format!("Expected one of {}", names.join(", ")))
}

pub(crate) fn label(names: &[&'static str], id: u32) -> &'static str {
    names.get(id as usize).copied().unwrap_or("-")
}
mod slider;
pub(crate) use slider::Slider;

mod script;

#[cfg(test)]
mod tests;
