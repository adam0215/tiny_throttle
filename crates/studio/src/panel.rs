//! Hit testing and Rune iterate the same visible controls in logical points.
use crate::{
    inspector::Readout,
    preview::{Angle, Bake, DEBUG, MATERIALS, Preview, Slider, Subject, TONES, Workspace, label},
};
use frottle_workers::studio::{Notice, SceneJob};
use rune::{Color, Cx, El, Family, el, row, text};
use tiny_throttle::world::editor;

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
    Aircraft,
    Scene,
    Adjust(Slider),
    Debug,
    Reset,
    Profile,
    Sample(Subject),
    Material(bool),
    Environment,
    Launch,
    Tour,
    Shot(usize),
    Gallery(usize),
    Fly,
    Palette,
    Choice(usize),
    Group(usize),
    Add,
    Delete,
    Probes,
    Probe(bool),
    ResetProbe,
    BloomOn,
    SaveScene,
    LoadScene,
    Undo,
    Focus,
    Block(bool),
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
    pub notice: Option<Notice>,
}

// Keep a full-size hit target for every choice. Library modules live on
// the first page, followed by one or more pages of compiled models.
const PAGE: usize = 3 * 8;
const SHOTS: usize = 3 * 6;
const MODULE_PAGES: usize = editor::IMPORTS.div_ceil(PAGE);
const PAGES: usize = MODULE_PAGES + (editor::COUNT - editor::IMPORTS).div_ceil(PAGE);

fn palette_page(index: usize) -> usize {
    if index < editor::IMPORTS {
        index / PAGE
    } else {
        MODULE_PAGES + (index - editor::IMPORTS) / PAGE
    }
}

fn page_items(page: usize) -> std::ops::Range<usize> {
    let (first, end) = if page < MODULE_PAGES {
        (page * PAGE, editor::IMPORTS)
    } else {
        (
            editor::IMPORTS + (page - MODULE_PAGES) * PAGE,
            editor::COUNT,
        )
    };
    first..(first + PAGE).min(end)
}

impl Panel {
    /// Camera movement and rotating blades do not invalidate cached typography.
    pub(crate) fn same_layout(self, other: Self) -> bool {
        let (a, b) = (self.preview, other.preview);
        self.hover == other.hover
            && self.readout == other.readout
            && self.notice == other.notice
            && a.workspace == b.workspace
            && a.sample == b.sample
            && a.settings == b.settings
            && a.launch == b.launch
            && a.playing == b.playing
            && a.placement == b.placement
            && a.probe == b.probe
            && a.probes == b.probes
            && a.editing_probes == b.editing_probes
            && a.palette_open == b.palette_open
            && a.palette_page == b.palette_page
            && a.gallery_page == b.gallery_page
            && a.history.available() == b.history.available()
            && a.profile == b.profile
            && a.camera.preset == b.camera.preset
            && a.camera.free == b.camera.free
            && a.blueprint == b.blueprint
            && a.drone == b.drone
            && a.diameter == b.diameter
            && a.rpm == b.rpm
            && a.reference == b.reference
            && a.showing_a == b.showing_a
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
                row(103., &[Aircraft]);
                row(164., &[View(Angle::ThreeQuarter), View(Angle::Front)]);
                row(197., &[View(Angle::Side), View(Angle::Top)]);
                row(246., &[Scene]);
            }
            W::Material => {
                if !self.preview.palette_open {
                    sliders(
                        189.,
                        &[Red, Green, Blue, Roughness, Metallic, Normal, Scale, Wear],
                    );
                }
                row(108., &[Material(false), Palette, Material(true)]);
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
                if !self.preview.palette_open && !self.preview.placement.objects().is_empty() {
                    sliders(226., &[X, Y, Z, Width, Depth, Height, Yaw]);
                }
                row(104., &[Environment, Launch, Tour]);
                row(136., &[Palette, Add, Undo]);
                if !self.preview.palette_open {
                    row(197., &[Fly, ToggleDebug(7), ToggleDebug(8)]);
                    if self.preview.placement.objects().is_empty() {
                        row(168., &[View(Angle::ThreeQuarter), View(Angle::Top)]);
                        let shots = self.preview.settings.place.shots();
                        let columns = if shots.len() > 10 { 3 } else { 2 };
                        let pages = shots.len().div_ceil(SHOTS);
                        let page = self.preview.gallery_page.min(pages.saturating_sub(1));
                        if pages > 1 {
                            let first = page.saturating_sub(1).min(pages.saturating_sub(3));
                            let tabs = [Gallery(first), Gallery(first + 1), Gallery(first + 2)];
                            row(229., tabs.split_at(pages.min(3)).0);
                        }
                        let start = page * SHOTS;
                        for (n, index) in (start..(start + SHOTS).min(shots.len()))
                            .step_by(columns)
                            .enumerate()
                        {
                            let cells = [Shot(index), Shot(index + 1), Shot(index + 2)];
                            let count = (shots.len() - index).min(columns);
                            let y = if pages > 1 { 259. } else { 256. };
                            row(y + 30. * n as f32, cells.split_at(count).0);
                        }
                    } else {
                        row(168., &[Block(false), Focus, Delete, Block(true)]);
                    }
                }
            }
            W::Lighting => {
                if self.preview.editing_probes {
                    sliders(191., &[ProbeX, ProbeY, ProbeZ, Radius]);
                    row(139., &[Probe(false), ResetProbe, Probe(true)]);
                    row(338., &[ToggleDebug(6), Reflection]);
                    row(371., &[Stochastic]);
                } else {
                    sliders(
                        138.,
                        &[
                            Azimuth,
                            Elevation,
                            Temperature,
                            Exposure,
                            Fog,
                            Indirect,
                            Softness,
                            Bloom,
                        ],
                    );
                }
                row(104., &[Tone, BloomOn, Probes]);
                row(409., &[BakeScene(Bake::Quick), BakeScene(Bake::Final)]);
            }
        }
        if self.preview.palette_open {
            let (items, y) = if self.preview.workspace == W::Material {
                (0..MATERIALS.len() + 1, 182.)
            } else {
                let page = self.preview.palette_page;
                let first = page.saturating_sub(1).min(PAGES.saturating_sub(3));
                let groups = [Group(first), Group(first + 1), Group(first + 2)];
                row(175., groups.split_at(PAGES.min(3)).0);
                (page_items(page), 211.)
            };
            let end = items.end;
            for (r, start) in items.step_by(3).enumerate() {
                let choices = [Choice(start), Choice(start + 1), Choice(start + 2)];
                row(y + r as f32 * 30., choices.split_at((end - start).min(3)).0);
            }
        }
        row(
            466.,
            &[Save(false), Recall(false), Save(true), Recall(true)],
        );
        row(501., &[Pin, Compare, Reset]);
        row(548., &[Profile, SaveScene, LoadScene]);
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
    pub(crate) fn apply(self, p: &mut Preview, x: f32) -> Option<SceneJob> {
        match self {
            Tab(w) => p.switch(w, p.sample),
            View(angle) => p.preset(angle),
            Aircraft => {
                let drones = frottle_flight::Drone::ALL;
                if let Some(i) = drones.iter().position(|&drone| drone == p.drone)
                    && let Some(&next) = drones.get((i + 1) % drones.len())
                {
                    p.select_drone(next);
                }
            }
            Scene => p.blueprint = !p.blueprint,
            Reset => p.reset(),
            Profile => p.profile = !p.profile,
            Debug => p.settings.debug = (p.settings.debug + 1) % 9,
            ToggleDebug(id) => p.settings.debug = if p.settings.debug == id { 0 } else { id },
            Adjust(slider) => slider.apply(p, (x - INSET - 8.) / BAR),
            Sample(s) => p.switch(Workspace::Material, s),
            Material(next) => {
                let count = u32::try_from(MATERIALS.len()).unwrap_or(1);
                let id = (p.settings.material + if next { 1 } else { count - 1 }) % count;
                p.settings.select_material(id);
            }
            Environment => p.next_world(),
            Launch => {
                let index = (p.launch + 1) % p.settings.place.starts().len();
                let _ = p.go_to_start(index);
            }
            Tour => p.play(!p.playing),
            Gallery(page) => p.gallery_page = page,
            Shot(i) => {
                if let Some(&shot) = p.settings.place.shots().get(i) {
                    p.shot(shot);
                }
            }
            Fly => {
                p.stop_tour();
                p.camera.free = !p.camera.free;
            }
            SaveScene => return Some(SceneJob::Save(p.export())),
            LoadScene => return Some(SceneJob::Load),
            Palette => {
                p.palette_open = !p.palette_open;
                p.palette_page = palette_page(p.placement.palette);
            }
            Group(i) => p.palette_page = i,
            Choice(i) => {
                if p.workspace == Workspace::Material {
                    if let Ok(id) = u32::try_from(i)
                        && i < MATERIALS.len()
                    {
                        p.settings.select_material(id);
                    } else {
                        p.authored();
                    }
                } else {
                    p.placement.palette = i;
                }
                p.palette_open = false;
            }
            Add => {
                p.palette_open = false;
                p.add_near_view();
            }
            Undo => p.history.undo(&mut p.placement),
            Delete => p.placement.remove(&mut p.history),
            Probes => p.editing_probes = !p.editing_probes,
            Probe(next) => p.probe = (p.probe + if next { 1 } else { 5 }) % 6,
            ResetProbe => {
                if let Some((value, default)) = p
                    .probes
                    .get_mut(p.probe)
                    .zip(p.settings.place.probes().get(p.probe))
                {
                    *value = *default;
                }
            }
            BloomOn => p.settings.bloom = f32::from(p.settings.bloom == 0.),
            Block(next) => p.placement.cycle(next),
            Focus => {
                let _ = p.focus_block();
            }
            Tone => p.settings.tone = (p.settings.tone + 1) % 4,
            Reflection => p.settings.reflection = (p.settings.reflection + 1) % 3,
            Stochastic => p.settings.stochastic = !p.settings.stochastic,
            BakeScene(quality) => p.bake = Some(quality),
            Save(second) | Recall(second) => {
                let _ = p.bookmark(second, matches!(self, Save(_)));
            }
            Pin => p.pin(),
            Compare => {
                if p.reference.is_some() {
                    p.compare();
                }
            }
        }
        None
    }

    fn caption(self, p: &Preview) -> &'static str {
        match self {
            Tab(Workspace::Model) | Sample(Subject::Model) => "Model",
            Tab(Workspace::Material) => "Material",
            Tab(Workspace::World) | Sample(Subject::World) => "World",
            Tab(Workspace::Lighting) => "Lighting",
            Aircraft => p.drone.name(),
            View(Angle::ThreeQuarter) => "Three-quarter",
            View(Angle::Front) => "Front",
            View(Angle::Side) => "Side",
            View(Angle::Top) => "Top",
            Scene => {
                if p.blueprint {
                    p.settings.place.name()
                } else {
                    "Scene    /    Studio"
                }
            }
            Debug => label(&DEBUG, p.settings.debug),
            Sample(Subject::Swatch) => "Swatch",
            Material(false) => "‹   Previous",
            Material(true) => "Next    ›",
            Environment => p.settings.place.name(),
            Shot(i) => p.settings.place.shots().get(i).map_or("", |s| s.0),
            Gallery(_) => "Cameras",
            Launch => p.launch_title(),
            Tour => {
                if p.playing {
                    "Pause tour"
                } else {
                    "Tour"
                }
            }
            Fly => {
                if p.camera.free {
                    "Free flight"
                } else {
                    "Orbit"
                }
            }
            ToggleDebug(6) => "Probe field",
            ToggleDebug(7) => "Collision",
            ToggleDebug(_) => "LOD",
            Palette if p.workspace == Workspace::Material => "Finishes",
            Palette => editor::preset(p.placement.palette).0,
            Choice(i) if p.workspace == Workspace::Material => {
                MATERIALS.get(i).copied().unwrap_or("Authored")
            }
            Choice(i) => editor::preset(i).0,
            Group(i) if i < MODULE_PAGES => "Structures",
            Group(_) => "Models",
            Add => "Add",
            Undo => "Undo",
            Delete => "Delete",
            Probes => {
                if p.editing_probes {
                    "Sun & sky"
                } else {
                    "Probes"
                }
            }
            Probe(false) => "‹   Previous",
            Probe(true) => "Next   ›",
            ResetProbe => "Reset",
            BloomOn => {
                if p.settings.bloom == 0. {
                    "Bloom off"
                } else {
                    "Bloom on"
                }
            }
            SaveScene => "Save scene",
            LoadScene => "Load scene",
            Focus => "Focus",
            Block(next) => {
                if next {
                    "Next   ›"
                } else {
                    "‹   Prev"
                }
            }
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
            Compare => {
                if p.showing_a {
                    "Show B"
                } else {
                    "Show A"
                }
            }
            Reset => "Reset all",
            Profile => {
                if p.profile {
                    "Pause"
                } else {
                    "Profile"
                }
            }
            Adjust(_) => "",
        }
    }

    fn active(self, p: &Preview) -> bool {
        if let Choice(i) = self {
            return if p.workspace == Workspace::Material {
                if p.settings.roughness < 0. {
                    i == MATERIALS.len()
                } else {
                    i == p.settings.material as usize
                }
            } else {
                i == p.placement.palette
            };
        }
        matches!(self, Tab(w) if w == p.workspace)
            || matches!(self, Group(i) if i == p.palette_page)
            || matches!(self, Gallery(i) if i == p.gallery_page)
            || (self == Palette && p.palette_open)
            || matches!(self, View(v) if Some(v) == p.camera.preset)
            || matches!(self, Sample(s) if s == p.sample)
            || matches!(self, ToggleDebug(id) if id == p.settings.debug)
            || (self == Fly && p.camera.free && !p.playing)
            || (self == Tour && p.playing)
            || (self == Profile && p.profile)
    }

    fn disabled(self, p: &Preview) -> bool {
        let [a, b] = p.saved;
        (self == Compare && p.reference.is_none())
            || (self == Recall(false) && a.is_none())
            || (self == Recall(true) && b.is_none())
            || (self == Undo && !p.history.available())
            || (self == Add && p.placement.full())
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
    let heading = match p.workspace {
        Workspace::Model => "AIRCRAFT".to_owned(),
        Workspace::Material if p.settings.roughness < 0. => "AUTHORED".to_owned(),
        Workspace::Material => label(&MATERIALS, p.settings.material).to_uppercase(),
        Workspace::World
            if let Some(selected) = p.placement.objects().get(p.placement.selected) =>
        {
            format!(
                "{} {} / {}",
                editor::preset(selected.kind).0.to_uppercase(),
                p.placement.selected + 1,
                p.placement.objects().len()
            )
        }
        Workspace::World => p.settings.place.name().to_uppercase(),
        Workspace::Lighting if p.editing_probes => format!("PROBE {} / 6", p.probe + 1),
        Workspace::Lighting => "SUN & SKY".to_owned(),
    };
    let mut panel = el().key("inspector").size(WIDTH, HEIGHT).fill(dark);
    let mut offset = 0.;
    if p.workspace == Workspace::Material {
        let [r, g, b] = p.settings.tint;
        panel = panel.child(
            el().absolute(INSET, 20.)
                .size(20., 20.)
                .radius(10.)
                .fill(Color { r, g, b, a: 1. }),
        );
        offset = 30.;
    }
    panel = panel.child(
        text(heading)
            .font(title)
            .color(WHITE)
            .absolute(INSET + offset, 14.),
    );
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
        if active || (hover && !id.disabled(&p)) {
            let fill = if active { WHITE } else { edge };
            panel = panel.child(el().absolute(x, y).size(w, 29.).fill(fill));
        }
        if let Adjust(slider) = id {
            if let Some(b) = slider.bind(&mut p) {
                let t = ((*b.value - b.low) / (b.high - b.low)).clamp(0., 1.);
                let value = if matches!(b.unit, "°" | " K" | " mm" | " RPM") {
                    format!("{:.0}{}", b.value, b.unit)
                } else {
                    format!("{:.2}{}", b.value, b.unit)
                };
                panel = panel
                    .child(
                        row()
                            .size(BAR, 18.)
                            .justify_between()
                            .absolute(x + 8., y + 2.)
                            .child(text(b.name).font(font).color(ink))
                            .child(text(value).font(small).color(WHITE)),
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
            if matches!(
                id,
                Debug
                    | Aircraft
                    | Tone
                    | Reflection
                    | Scene
                    | Stochastic
                    | Fly
                    | Palette
                    | Probes
                    | Environment
            ) {
                panel = panel.child(
                    text("›")
                        .font(font)
                        .color(ink)
                        .absolute(x + w - 16., y + 5.),
                );
            }
            let mut caption = id.caption(&p).to_owned();
            if let Gallery(i) = id {
                caption = format!("{caption} {}", i + 1);
            }
            if let Group(i) = id {
                let (index, pages) = if i < MODULE_PAGES {
                    (i, MODULE_PAGES)
                } else {
                    (i - MODULE_PAGES, PAGES - MODULE_PAGES)
                };
                if pages > 1 {
                    caption = format!("{caption} {}", index + 1);
                }
            }
            if matches!(id, Shot(_))
                && let Some(first) = caption.get_mut(..1)
            {
                first.make_ascii_uppercase();
            }
            panel = panel.child(text(caption).font(font).color(ink).absolute(x + 7., y + 5.));
        }
    }
    let r = s.readout;
    if p.workspace == Workspace::Model {
        let mut section = title;
        section.size = 19.;
        section.line_height = 22.;
        for (name, y) in [("CAMERA", 139.), ("PROPELLERS", 282.)] {
            panel = panel.child(
                text(name)
                    .font(section)
                    .color(WHITE)
                    .absolute(INSET + 8., y),
            );
        }
    }
    if p.workspace == Workspace::World && !p.palette_open && p.placement.objects().is_empty() {
        if p.settings.place.shots().len() <= SHOTS {
            panel = panel.child(
                text("CAMERAS")
                    .font(small)
                    .color(muted)
                    .absolute(INSET + 8., 236.),
            );
        }
        panel = panel.child(
            text(format!("{} colliders", r.objects))
                .font(small)
                .color(muted)
                .absolute(INSET + 8., 438.),
        );
    }
    let status = if r.shader_error {
        "WGSL error    ·    Previous shaders active".into()
    } else if let Some(notice) = s.notice {
        match notice {
            Notice::Saved => "Scene saved",
            Notice::Loaded => "Scene loaded",
            Notice::SaveError => "Could not save this scene",
            Notice::LoadError => "Could not load this scene",
        }
        .into()
    } else if r.placing {
        "Release to rebuild shadows".into()
    } else if p.profile && r.samples > 0 {
        format!(
            "{:.0} fps     P95 {:.1} ms     CPU {:.1} ms",
            r.fps, r.frame_p95, r.cpu_ms
        )
    } else if r.stale {
        "Lighting changed    ·    Bake to update".into()
    } else {
        let quality = match r.quality {
            Some(Bake::Quick) => "Quick",
            Some(Bake::Final) => "Final",
            None => "Bake",
        };
        format!(
            "{quality}  {:.0} ms   ·   {}/{} cached   ·   14.29 ms",
            r.bake.elapsed_ms, r.bake.hits, r.bake.stages
        )
    };
    let cost = if matches!(s.notice, Some(Notice::SaveError | Notice::LoadError))
        || (s.notice.is_none()
            && p.profile
            && r.samples > 0
            && (r.frame_p95 > 1000. / 70. || r.fps < 70.))
    {
        Color::srgb(0xff9a5c)
    } else {
        muted
    };
    panel.child(
        text(status)
            .font(small)
            .color(cost)
            .absolute(INSET + 8., 588.),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn material_buttons_and_cli_share_the_renderer_palette() -> Result<(), String> {
        let mut p = Preview::default();
        p.switch(Workspace::Material, Subject::Swatch);
        for name in MATERIALS {
            let mut copy = Preview::default();
            copy.command(&format!("material {name}"))?;
            assert_eq!(copy.settings.material, p.settings.material);
            assert_eq!(label(&MATERIALS, p.settings.material), name);
            Material(true).apply(&mut p, 0.);
        }
        assert_eq!(p.settings.material, 0);
        Material(false).apply(&mut p, 0.);
        assert_eq!(label(&MATERIALS, p.settings.material), "Water");
        Ok(())
    }

    #[test]
    fn every_gallery_button_is_clear_of_the_footer_and_can_be_selected() {
        for place in tiny_throttle::world::Place::ALL {
            let mut s = Panel::default();
            s.preview.switch(Workspace::World, Subject::World);
            s.preview.set_world(place);
            let mut count = 0;
            for page in 0..place.shots().len().div_ceil(SHOTS) {
                if page > 0 {
                    let mut tab = None;
                    s.cells(|c, x, y, w| {
                        if c == Gallery(page) {
                            tab = s.hit(x + w * 0.5, y + 14.);
                        }
                    });
                    assert_eq!(tab, Some(Gallery(page)));
                    Gallery(page).apply(&mut s.preview, 0.);
                }
                s.cells(|c, x, y, w| {
                    if let Shot(index) = c {
                        assert_eq!(index, count);
                        assert!(y + 29. <= 438. && w > 70.);
                        assert_eq!(s.hit(x + w * 0.5, y + 14.), Some(c));
                        count += 1;
                    }
                });
            }
            assert_eq!(count, place.shots().len());
        }
    }

    #[test]
    fn every_module_is_selectable_and_reopening_returns_to_its_group() {
        let mut panel = Panel::default();
        panel.preview.switch(Workspace::World, Subject::World);
        Palette.apply(&mut panel.preview, 0.);
        let mut count = 0;
        for page in 0..PAGES {
            let mut next = None;
            panel.cells(|id, x, y, w| {
                if id == Group(page) {
                    next = panel.hit(x + w * 0.5, y + 14.);
                }
            });
            assert_eq!(next, Some(Group(page)));
            Group(page).apply(&mut panel.preview, 0.);
            panel.cells(|id, x, y, w| {
                if let Choice(i) = id {
                    assert_eq!(i, count);
                    assert!(y + 29. < 466.);
                    assert_eq!(panel.hit(x + w * 0.5, y + 14.), Some(id));
                    let mut p = panel.preview;
                    id.apply(&mut p, 0.);
                    assert!(!p.palette_open);
                    Palette.apply(&mut p, 0.);
                    assert_eq!(p.palette_page, page);
                    assert_eq!(p.placement.palette, i);
                    count += 1;
                }
            });
        }
        assert_eq!(count, editor::COUNT);
    }

    #[test]
    fn add_tracks_the_placement_limit_and_undo_reopens_it() -> Result<(), String> {
        let mut p = Preview::default();
        p.command("workspace world")?;
        while !Add.disabled(&p) {
            p.command("place Block 0 0")?;
        }
        let full = p;
        assert!(p.command("place Gate 1 1").is_err());
        assert_eq!(p, full);
        p.command("undo")?;
        assert!(!Add.disabled(&p));
        p.command("place Gate 3 4")?;
        assert!(Add.disabled(&p));
        Ok(())
    }

    #[test]
    fn all_visible_controls_have_distinct_hits() {
        for workspace in [
            Workspace::Model,
            Workspace::Material,
            Workspace::World,
            Workspace::Lighting,
        ] {
            let mut s = Panel::default();
            s.preview.switch(workspace, Subject::Swatch);
            Add.apply(&mut s.preview, 0.);
            for editing in [false, true] {
                s.preview.editing_probes = editing;
                s.preview.palette_open =
                    editing && matches!(workspace, Workspace::World | Workspace::Material);
                s.cells(|c, x, y, w| {
                    assert_eq!(s.hit(x + w * 0.5, y + 14.), Some(c));
                    assert!(x >= 0. && x + w <= WIDTH && y >= 0. && y + 29. <= HEIGHT);
                });
            }
        }
    }

    #[test]
    #[ignore = "Writes the four Rune inspectors to target/ for visual inspection"]
    fn inspect_panels() -> Result<(), crate::Error> {
        for workspace in [
            Workspace::Model,
            Workspace::Material,
            Workspace::World,
            Workspace::Lighting,
        ] {
            let mut s = Panel::default();
            s.preview.switch(workspace, Subject::Swatch);
            if workspace == Workspace::World {
                Add.apply(&mut s.preview, 0.);
            }
            let mut runtime =
                rune::Runtime::new(s, layout, (WIDTH, HEIGHT), rune::Env::new(true, 2.));
            runtime.frame(0.);
            let path = format!("../../target/studio-panel-{}.png", workspace.name());
            runtime
                .capture_subtree_pixels("inspector")?
                .with_rgba(|w, h, bytes| frottle_workers::write_capture(&path, w, h, bytes))
                .ok_or("Missing panel pixels")??;
        }
        Ok(())
    }
}
