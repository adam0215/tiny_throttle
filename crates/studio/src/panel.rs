//! Hit testing and Rune iterate the same visible controls in logical points.
use crate::{
    inspector::Readout,
    preview::{Angle, Bake, DEBUG, MATERIALS, Preview, Slider, Subject, TONES, Workspace, label},
};
use rune::{Color, Cx, El, Family, el, text};

pub(crate) const WIDTH_PX: u32 = 336;
pub(crate) const HEIGHT_PX: u32 = 626;
pub(crate) const WIDTH: f32 = WIDTH_PX as f32;
pub(crate) const HEIGHT: f32 = HEIGHT_PX as f32;
const INSET: f32 = 20.;
const SPAN: f32 = WIDTH - INSET * 2.;
const BAR: f32 = SPAN - 16.;
const WHITE: Color = Color::WHITE;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Control {
    Tab(Workspace),
    View(Angle),
    Scene,
    Adjust(Slider),
    Debug,
    Reset,
    Profile,
    Sample(Subject),
    Material(bool),
    Fly,
    Add,
    Undo,
    ToggleDebug(u32),
    Tone,
    Reflection,
    Stochastic,
    BakeScene(Bake),
    Save(bool),
    Recall(bool),
    Pin,
    Compare,
}
use Control::*;

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Panel {
    pub preview: Preview,
    pub hover: Option<Control>,
    pub readout: Readout,
}

impl Panel {
    /// Camera movement and rotating blades do not invalidate cached typography.
    pub(crate) fn same_layout(self, other: Self) -> bool {
        let (a, b) = (self.preview, other.preview);
        self.hover == other.hover
            && self.readout == other.readout
            && a.workspace == b.workspace
            && a.sample == b.sample
            && a.settings == b.settings
            && a.placement == b.placement
            && a.profile == b.profile
            && a.camera.preset == b.camera.preset
            && a.camera.free == b.camera.free
            && a.blueprint == b.blueprint
            && a.diameter == b.diameter
            && a.rpm == b.rpm
            && a.reference == b.reference
            && a.saved == b.saved
    }

    fn cells(&self, mut visit: impl FnMut(Control, f32, f32, f32)) {
        use Slider::*;
        use Workspace as W;
        visit(Debug, WIDTH - 126., 16., 106.);
        let mut row = |y: f32, cells: &[Control]| {
            let width = (SPAN + 4.) / cells.len() as f32;
            for (i, c) in cells.iter().enumerate() {
                visit(*c, INSET + width * i as f32, y, width - 4.);
            }
        };
        row(
            60.,
            &[
                Tab(W::Model),
                Tab(W::Material),
                Tab(W::World),
                Tab(W::Lighting),
            ],
        );
        let mut sliders = |first: f32, values: &[Slider]| {
            for (i, c) in values.iter().enumerate() {
                row(first + i as f32 * 32., &[Adjust(*c)]);
            }
        };
        match self.preview.workspace {
            W::Model => {
                sliders(306., &[Speed, Diameter]);
                row(164., &[View(Angle::ThreeQuarter), View(Angle::Front)]);
                row(197., &[View(Angle::Side), View(Angle::Top)]);
                row(246., &[Scene]);
            }
            W::Material => {
                sliders(
                    189.,
                    &[Red, Green, Blue, Roughness, Metallic, Normal, Scale, Wear],
                );
                row(108., &[Material(false), Material(true)]);
                row(
                    146.,
                    &[
                        Sample(Subject::Swatch),
                        Sample(Subject::Model),
                        Sample(Subject::World),
                    ],
                );
            }
            W::World => {
                if !self.preview.placement.boxes().is_empty() {
                    sliders(249., &[X, Y, Z, Width, Depth, Height]);
                }
                row(108., &[Fly, ToggleDebug(7), ToggleDebug(8)]);
                row(149., &[Add, Undo]);
            }
            W::Lighting => {
                sliders(
                    108.,
                    &[
                        Azimuth,
                        Elevation,
                        Temperature,
                        Exposure,
                        Fog,
                        Indirect,
                        Softness,
                    ],
                );
                row(337., &[Tone, Reflection]);
                row(369., &[Stochastic]);
                row(408., &[BakeScene(Bake::Quick), BakeScene(Bake::Final)]);
            }
        }
        row(
            466.,
            &[Save(false), Recall(false), Save(true), Recall(true)],
        );
        row(501., &[Pin, Compare, Reset]);
        row(548., &[Profile]);
    }

    pub(crate) fn hit(&self, x: f32, y: f32) -> Option<Control> {
        let mut hit = None;
        self.cells(|id, left, top, w| {
            if (left..left + w).contains(&x) && (top..top + 29.).contains(&y) {
                hit = Some(id);
            }
        });
        hit
    }
}

impl Control {
    pub(crate) fn apply(self, p: &mut Preview, x: f32) {
        match self {
            Tab(w) => p.switch(w, p.sample),
            View(angle) => p.camera = angle.into(),
            Scene => p.blueprint = !p.blueprint,
            Reset => *p = Preview::default(),
            Profile => p.profile = !p.profile,
            Debug => p.settings.debug = (p.settings.debug + 1) % 9,
            ToggleDebug(id) => p.settings.debug = if p.settings.debug == id { 0 } else { id },
            Adjust(slider) => slider.apply(p, (x - INSET - 8.) / BAR),
            Sample(s) => p.switch(Workspace::Material, s),
            Material(next) => {
                let id = (p.settings.material + if next { 1 } else { 10 }) % 11;
                p.settings.select_material(id);
            }
            Fly => p.camera.free = !p.camera.free,
            Add => {
                let offset = p.placement.boxes().len() as f32;
                let _ = p.placement.add([
                    4. + 4. * (offset % 8.),
                    4. + 4. * (offset / 8.).floor(),
                    1.5,
                    3.,
                    3.,
                    3.,
                ]);
            }
            Undo => p.placement.undo(),
            Tone => p.settings.tone = (p.settings.tone + 1) % 3,
            Reflection => p.settings.reflection = (p.settings.reflection + 1) % 3,
            Stochastic => p.settings.stochastic = !p.settings.stochastic,
            BakeScene(quality) => p.bake = Some(quality),
            Save(second) | Recall(second) => {
                let _ = p.bookmark(second, matches!(self, Save(_)));
            }
            Pin => p.reference = Some(p.settings),
            Compare => {
                if p.reference.is_some() {
                    p.compare();
                }
            }
        }
    }

    fn caption(self, p: &Preview) -> &'static str {
        match self {
            Tab(Workspace::Model) | Sample(Subject::Model) => "Model",
            Tab(Workspace::Material) => "Material",
            Tab(Workspace::World) | Sample(Subject::World) => "World",
            Tab(Workspace::Lighting) => "Lighting",
            View(Angle::ThreeQuarter) => "Three-quarter",
            View(Angle::Front) => "Front",
            View(Angle::Side) => "Side",
            View(Angle::Top) => "Top",
            Scene => {
                if p.blueprint {
                    "Scene    /    Blueprint"
                } else {
                    "Scene    /    Studio"
                }
            }
            Debug => label(&DEBUG, p.settings.debug),
            Sample(Subject::Swatch) => "Swatch",
            Material(false) => "‹   Previous",
            Material(true) => label(&MATERIALS, p.settings.material),
            Fly => {
                if p.camera.free {
                    "Free flight"
                } else {
                    "Orbit"
                }
            }
            ToggleDebug(7) => "Collision",
            ToggleDebug(_) => "LOD",
            Add => "Add block",
            Undo => "Undo block",
            Tone => label(&TONES, p.settings.tone),
            Reflection => match p.settings.reflection {
                0 => "Probes off",
                1 => "Single probe",
                _ => "Local probes",
            },
            Stochastic => {
                if p.settings.stochastic {
                    "Local lights    /    Stochastic"
                } else {
                    "Local lights    /    Standard"
                }
            }
            BakeScene(Bake::Quick) => "Quick bake",
            BakeScene(Bake::Final) => "Final bake",
            Save(false) => "Save 1",
            Save(true) => "Save 2",
            Recall(false) => "View 1",
            Recall(true) => "View 2",
            Pin => "Set A",
            Compare => "A  /  B",
            Reset => "Reset all",
            Profile => {
                if p.profile {
                    "Pause profiler"
                } else {
                    "Profile frame time"
                }
            }
            Adjust(_) => "",
        }
    }

    fn active(self, p: &Preview) -> bool {
        matches!(self,Tab(w) if w==p.workspace)
            || matches!(self,View(v) if Some(v)==p.camera.preset)
            || matches!(self,Sample(s) if s==p.sample)
            || matches!(self,ToggleDebug(id) if id==p.settings.debug)
            || (self == Fly && p.camera.free)
            || (self == Profile && p.profile)
    }

    fn disabled(self, p: &Preview) -> bool {
        let [a, b] = p.saved;
        (self == Compare && p.reference.is_none())
            || (self == Recall(false) && a.is_none())
            || (self == Recall(true) && b.is_none())
            || (self == Undo && p.placement.boxes().is_empty())
            || (self == Add && p.placement.boxes().len() == 24)
    }
}

pub(crate) fn layout(s: &Panel, _: &mut Cx<Panel>) -> El {
    let kit = frottle_overlay::menu_theme(true);
    let mut font = kit.ty.ui_medium;
    font.size = 13.;
    font.line_height = 18.;
    let mut small = font;
    small.size = 12.;
    let mut title = font;
    title.family = Family::Named("DIN Condensed");
    title.weight = 700.;
    title.size = 30.;
    title.line_height = 34.;
    let muted = Color::srgb(0xb7c5d2);
    let faint = Color::srgb(0x637787);
    let dark = Color::srgb(0x0f1720);
    let edge = Color::srgb(0x32404d);
    let mut p = s.preview;
    let mut panel = el()
        .key("inspector")
        .size(WIDTH, HEIGHT)
        .child(text("STUDIO").font(title).color(WHITE).absolute(INSET, 14.));
    for top in [96., 454., 540.] {
        panel = panel.child(el().absolute(INSET, top).size(SPAN, 1.).fill(edge));
    }
    let mut cells = Vec::new();
    s.cells(|c, x, y, w| cells.push((c, x, y, w)));
    for (id, x, y, w) in cells {
        let active = id.active(&p);
        let hover = s.hover == Some(id);
        let ink = if id.disabled(&p) {
            faint
        } else if active {
            dark
        } else if hover {
            WHITE
        } else {
            muted
        };
        let fill = if active {
            WHITE
        } else if hover {
            edge
        } else {
            Color::srgb(0x18232f)
        };
        panel = panel.child(el().absolute(x, y).size(w, 29.).radius(4.).fill(fill));
        if let Adjust(slider) = id {
            if let Some(b) = slider.bind(&mut p) {
                let t = ((*b.value - b.low) / (b.high - b.low)).clamp(0., 1.);
                let value = if b.high > 50. {
                    format!("{:.0}{}", b.value, b.unit)
                } else {
                    format!("{:.2}{}", b.value, b.unit)
                };
                panel = panel
                    .child(text(b.name).font(font).color(ink).absolute(x + 8., y + 2.))
                    .child(
                        text(value)
                            .font(small)
                            .color(WHITE)
                            .absolute(x + w - 70., y + 2.),
                    )
                    .child(el().absolute(x + 8., y + 23.).size(BAR, 2.).fill(edge))
                    .child(el().absolute(x + 8., y + 23.).size(t * BAR, 2.).fill(muted))
                    .child(
                        el().absolute(x + 6. + t * BAR, y + 21.)
                            .size(4., 6.)
                            .fill(WHITE),
                    );
            }
        } else {
            panel = panel.child(
                text(id.caption(&p))
                    .font(font)
                    .color(ink)
                    .absolute(x + 7., y + 5.),
            );
        }
    }
    let r = s.readout;
    if p.workspace == Workspace::Model {
        panel = panel.child(
            text("FREESTYLE")
                .font(title)
                .color(WHITE)
                .absolute(INSET, 113.),
        );
    }
    if p.workspace == Workspace::World {
        panel = panel.child(
            text(format!(
                "{} colliders     ·     {} placed",
                r.objects,
                p.placement.boxes().len()
            ))
            .font(font)
            .color(muted)
            .absolute(INSET, 203.),
        );
    }
    let status = if p.profile && r.samples > 0 {
        format!(
            "{:.0} fps    P95 {:.1} ms    CPU {:.1} ms    / 14.29",
            r.fps, r.frame_p95, r.cpu_ms
        )
    } else if r.stale {
        "Lighting changed    ·    Bake to update".into()
    } else {
        format!(
            "Bake   {:.1} ms     ·     {}/{} cached",
            r.bake.elapsed_ms, r.bake.hits, r.bake.stages
        )
    };
    panel.child(text(status).font(small).color(muted).absolute(INSET, 588.))
}
