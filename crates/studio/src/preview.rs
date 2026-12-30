use frottle_flight::Drone;
use glam::{Mat4, Vec3, camera::rh::view};
use std::f32::consts::{FRAC_PI_2, TAU};
use tiny_throttle::world::{Place, StudioSettings, View};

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
    // Look down the launch lane. The aircraft angle sits inside the east tower.
    fn preset(angle: Angle, subject: Subject) -> Self {
        if angle == Angle::ThreeQuarter && subject == Subject::World {
            Self {
                yaw: (-132_f32).to_radians(),
                elevation: 36_f32.to_radians(),
                ..angle.into()
            }
        } else {
            angle.into()
        }
    }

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

    pub(crate) fn view(
        self,
        [w, h]: [f32; 2],
        target: Subject,
        blueprint: bool,
        drone: Drone,
    ) -> View {
        let aspect = w / h;
        let (center, distance, fov) = match target {
            Subject::Model => (
                Vec3::Z * 1.45,
                0.62 * drone.radius_m() / Drone::Freestyle.radius_m(),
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
            vp: View::projection(fov, aspect) * view::look_at_mat4(eye, eye - direction, up),
            eye,
            body: Mat4::from_translation(Vec3::Z * 1.45),
            time: 0.,
            rpm: [0.; 4],
            drone,
            airflow: [0.; 3],
            wind: [0.; 2],
            phase: None,
            splash: None,
        }
    }
}

const WORLD_CENTER: Vec3 = Vec3::new(14., 0., 5.);
const DISTANCE: f32 = 44.;

pub(crate) const MAX_RPM: f32 = 360.;
pub(crate) fn stock_mm(drone: Drone) -> f32 {
    (drone.prop_radius_m() * 2000.).round()
}
pub(crate) const MATERIALS: [&str; 26] = [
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
    "Glass",
    "Opal",
    "Wood",
    "Brick",
    "Patina",
    "Asphalt",
    "Rock",
    "Leaves",
    "Tiles",
    "Plaster",
    "Gravel",
    "Boards",
    "Grass",
    "Cobbles",
    "Water",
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
pub(crate) const TONES: [&str; 4] = ["Neutral", "AgX", "Tony", "Film"];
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
    pub(crate) const ALL: [Self; 4] = [Self::Model, Self::Material, Self::World, Self::Lighting];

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

mod environments;
mod placement;
pub(crate) use placement::{History, Placement};
use tiny_throttle::world::{PROBES, editor};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Bake {
    Quick,
    Final,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Bookmark {
    place: Place,
    camera: Camera,
    workspace: Workspace,
    subject: Subject,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Look {
    drone: Drone,
    settings: StudioSettings,
    placement: Placement,
    probes: [[f32; 4]; 6],
    history: History,
    diameter: f32,
    blueprint: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Preview {
    pub drone: Drone,
    drafts: [Option<environments::Draft>; Place::ALL.len()],
    splash: Option<tiny_throttle::world::Splash>,
    pub launch: usize,
    pub time: f32,
    pub playing: bool,
    pub workspace: Workspace,
    pub sample: Subject,
    pub settings: StudioSettings,
    pub placement: Placement,
    pub history: History,
    pub probes: [[f32; 4]; 6],
    pub probe: usize,
    pub editing_probes: bool,
    pub palette_open: bool,
    pub palette_page: usize,
    pub gallery_page: usize,
    pub camera: Camera,
    model: Camera,
    swatch: Camera,
    world: Camera,
    pub saved: [Option<Bookmark>; 2],
    pub reference: Option<Look>,
    pub showing_a: bool,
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
            drafts: [None; Place::ALL.len()],
            splash: None,
            launch: 0,
            time: 0.,
            playing: false,
            workspace: Workspace::Model,
            sample: Subject::Swatch,
            settings: StudioSettings::default(),
            placement: Placement::default(),
            history: History::default(),
            probes: PROBES,
            probe: 0,
            editing_probes: false,
            palette_open: false,
            palette_page: 0,
            gallery_page: 0,
            camera,
            model: camera,
            swatch: camera,
            world: Camera::preset(Angle::ThreeQuarter, Subject::World),
            saved: [None; 2],
            reference: None,
            showing_a: false,
            blueprint: false,
            rpm: 0.,
            drone: Drone::default(),
            diameter: stock_mm(Drone::default()),
            phase: 0.,
            profile: false,
            bake: None,
        }
    }
}

impl Preview {
    pub(crate) fn select_drone(&mut self, drone: Drone) {
        if drone != self.drone {
            self.drone = drone;
            self.diameter = stock_mm(drone);
            self.camera.focus = Vec3::ZERO;
        }
    }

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
        self.palette_open = false;
        self.workspace = workspace;
        self.sample = sample;
        self.camera = *self.stored_camera();
        if self.subject() != Subject::World {
            self.stop_tour();
        }
        if workspace == Workspace::Material && self.settings.roughness < 0. {
            self.settings.select_material(self.settings.material);
        }
    }

    pub(crate) fn authored(&mut self) {
        let default = StudioSettings::default();
        self.settings.roughness = default.roughness;
        self.settings.material = default.material;
        self.settings.tint = default.tint;
        self.settings.metallic = default.metallic;
    }

    pub(crate) fn gpu(&self) -> StudioSettings {
        let mut settings = self.settings;
        settings.mode = match self.subject() {
            Subject::Model => 0,
            Subject::Swatch => 1,
            Subject::World => StudioSettings::WORLD_ONLY,
        };
        settings
    }
    pub(crate) fn preset(&mut self, angle: Angle) {
        self.stop_tour();
        self.camera = if self.subject() == Subject::World {
            environments::overview(self.settings.place, angle)
        } else {
            Camera::preset(angle, self.subject())
        };
    }

    pub(crate) fn prepare_view(&self, world: &tiny_throttle::world::World, size: [f32; 2]) -> View {
        let view = self.view(size);
        if !self.playing && !view.showcase && self.subject() != Subject::Swatch {
            world.prepare_still(&view);
        }
        view
    }

    pub(crate) fn view(&self, size: [f32; 2]) -> View {
        let mut view = self
            .camera
            .view(size, self.subject(), self.blueprint, self.drone);
        view.time = self.time;
        if self.subject() == Subject::World {
            view.splash = self.splash;
        }
        if self.subject() == Subject::Model && self.blueprint {
            let at = self
                .settings
                .place
                .starts()
                .get(self.launch)
                .copied()
                .unwrap_or_default();
            let offset = Vec3::from_array(at);
            view.eye += offset;
            view.vp *= Mat4::from_translation(-offset);
            view.body = Mat4::from_translation(offset) * view.body;
        }
        view
    }

    pub(crate) fn advance(&mut self, seconds: f32) {
        self.phase = (self.phase + seconds * self.rpm * TAU / 60.) % TAU;
        if self.playing {
            self.seek(self.time + seconds);
            if self.time >= environments::LENGTH {
                self.stop_tour();
            }
        }
    }

    pub(crate) fn focus_block(&mut self) -> Result<(), String> {
        let [x, y, z, w, d, h] = self
            .placement
            .objects()
            .get(self.placement.selected)
            .map(|s| s.bounds)
            .ok_or("Select an object first")?;
        if self.subject() != Subject::World {
            self.switch(Workspace::World, self.sample);
        }
        self.preset(Angle::ThreeQuarter);
        self.camera.focus = Vec3::new(x, y, z) - WORLD_CENTER;
        self.camera.zoom = (24. / w.max(d).max(h)).clamp(0.52, 5.);
        Ok(())
    }

    pub(crate) fn reset(&mut self) {
        let s = self.settings;
        *self = Self::default();
        if s.azimuth != self.settings.azimuth || s.elevation != self.settings.elevation {
            self.bake = Some(Bake::Quick);
        }
    }

    pub(crate) fn pin(&mut self) {
        self.reference = Some(Look {
            settings: self.settings,
            placement: self.placement,
            history: self.history,
            probes: self.probes,
            drone: self.drone,
            diameter: self.diameter,
            blueprint: self.blueprint,
        });
        self.showing_a = false;
    }

    /// Keep a fixed eye and rotor phase while swapping the two looks.
    pub(crate) fn compare(&mut self) {
        if let Some(other) = &mut self.reference {
            let sun = (self.settings.azimuth, self.settings.elevation);
            std::mem::swap(&mut self.settings, &mut other.settings);
            std::mem::swap(&mut self.probes, &mut other.probes);
            std::mem::swap(&mut self.history, &mut other.history);
            std::mem::swap(&mut self.placement, &mut other.placement);
            std::mem::swap(&mut self.drone, &mut other.drone);
            std::mem::swap(&mut self.diameter, &mut other.diameter);
            std::mem::swap(&mut self.blueprint, &mut other.blueprint);
            if sun != (self.settings.azimuth, self.settings.elevation) {
                self.bake = Some(Bake::Quick);
            }
            self.showing_a = !self.showing_a;
        } else {
            self.pin();
        }
    }

    pub(crate) fn bookmark(&mut self, second: bool, save: bool) -> Result<(), String> {
        let subject = self.subject();
        self.stop_tour();
        let [a, b] = &mut self.saved;
        let slot = if second { b } else { a };
        if save {
            *slot = Some(Bookmark {
                place: self.settings.place,
                camera: self.camera,
                workspace: self.workspace,
                subject,
            });
        } else {
            let saved = slot.ok_or("Save this camera first")?;
            self.set_world(saved.place);
            if saved.subject != subject || saved.workspace != self.workspace {
                let target = if saved.workspace == Workspace::Material {
                    saved.subject
                } else {
                    self.sample
                };
                self.switch(saved.workspace, target);
            }
            self.camera = saved.camera;
        }
        Ok(())
    }

    fn point(&mut self, eye: Vec3, yaw: f32, elevation: f32) {
        self.camera.preset = None;
        self.camera.free = true;
        self.camera.yaw = yaw % TAU;
        self.camera.elevation = elevation;
        self.camera.focus = eye - WORLD_CENTER - DISTANCE * self.camera.direction();
    }
}

pub(crate) const HELP: &str = concat!(
    "cargo studio [--panels | --window-test [reload] | get | drone freestyle|whoop|scout | ",
    "world blueprint|varvet|appelbacken|skaret|koket | shot NAME | launch INDEX | ",
    "tour on|off|SECONDS | time SECONDS | workspace model|material|world|lighting | ",
    "view three-quarter|front|side|top | orbit YAW ELEVATION | offset X Y Z | zoom FACTOR | ",
    "fly X Y Z YAW PITCH | free on|off | bookmark save|recall a|b | scene studio|WORLD | ",
    "rpm SPEED | diameter MM | phase DEGREES | material NAME|authored | sample swatch|model|world | ",
    "tint R G B | set PARAMETER VALUE | sun AZIMUTH ELEVATION | tone neutral|agx|tony|film | ",
    "stochastic on|off | reflection off|single|local | palette NAME | place [NAME] X Y [Z [W D H [YAW]]] | ",
    "select INDEX | focus | delete | undo | clear | probe INDEX [X Y Z RADIUS] | probe reset | ",
    "probes on|off | bloom on|off | shaders | export | debug MODE | profile on|off | bake quick|final | ",
    "reference | compare | save | load | reload | scenery | capture | render [SCRIPT] | proof [SCRIPT] | ",
    "reset | quit]"
);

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
pub(crate) use slider::{Slider, horizontal_limit};

mod script;

#[cfg(test)]
mod tests;
