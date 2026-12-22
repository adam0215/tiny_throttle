use crate::preview::{Angle, MAX_RPM, MIN_MM, Preview, STOCK_MM};
use rune::{Color, Cx, El, Family, el, row, text};

pub(crate) const WIDTH: f32 = 240.;
pub(crate) const HEIGHT: f32 = 548.;
const INSET: f32 = 26.;
const TRACK: f32 = WIDTH - 2. * INSET;
const ROW: f32 = 36.;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Control {
    View(Angle),
    Scene,
    Speed,
    Diameter,
    Reset,
}

use Control::{Diameter, Reset, Scene, Speed, View};

const ROWS: [(Control, f32, &str); 8] = [
    (View(Angle::ThreeQuarter), 95., "THREE-QUARTER"),
    (View(Angle::Front), 131., "FRONT"),
    (View(Angle::Side), 167., "SIDE"),
    (View(Angle::Top), 203., "TOP"),
    (Scene, 264., "BLUEPRINT"),
    (Speed, 334., "SPEED"),
    (Diameter, 398., "DIAMETER"),
    (Reset, 482., "RESET ALL"),
];

impl Control {
    pub(crate) fn hit(x: f32, y: f32) -> Option<Self> {
        if !(INSET - 10. ..WIDTH - INSET + 10.).contains(&x) {
            return None;
        }
        ROWS.into_iter().find_map(|(control, top, _)| {
            let height = if matches!(control, Speed | Diameter) {
                52.
            } else {
                ROW
            };
            (top..top + height).contains(&y).then_some(control)
        })
    }

    pub(crate) fn apply(self, preview: &mut Preview, x: f32) {
        let t = ((x - INSET) / TRACK).clamp(0., 1.);
        match self {
            View(angle) => preview.camera = angle.into(),
            Scene => preview.blueprint = !preview.blueprint,
            Speed => preview.rpm = (MAX_RPM * t).round(),
            Diameter => preview.diameter = (MIN_MM + (STOCK_MM - MIN_MM) * t).round(),
            Reset => *preview = Preview::default(),
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Panel {
    pub preview: Preview,
    pub hover: Option<Control>,
}

pub(crate) fn layout(s: &Panel, _: &mut Cx<Panel>) -> El {
    let kit = frottle_overlay::menu_theme(true);
    let mut label = kit.ty.body_medium;
    label.family = Family::Named("DIN Condensed");
    label.weight = 700.;
    label.size = 21.;
    label.tracking = 0.6;
    label.line_height = 24.;
    let mut title = label;
    title.size = 43.;
    title.line_height = 48.;
    let mut value = kit.ty.ui_medium;
    value.size = 13.;
    value.line_height = 20.;
    let white = Color::WHITE;
    let dark = Color::srgb(0x0f1720);
    let muted = Color::srgb(0xb7c5d2);
    let mut panel = el().key("inspector").size(WIDTH, HEIGHT).child(
        text("FREESTYLE")
            .font(title)
            .color(white)
            .absolute(INSET, 18.),
    );

    let p = s.preview;
    for (control, top, name) in ROWS {
        let selected = matches!(control, View(angle) if p.camera.preset == Some(angle));
        let hover = s.hover == Some(control);
        let ink = if selected {
            dark
        } else if hover {
            white
        } else {
            muted
        };
        if selected || hover {
            let fill = if selected {
                white
            } else {
                Color::srgb(0x202c38)
            };
            let h = if matches!(control, Speed | Diameter) {
                50.
            } else {
                ROW - 2.
            };
            panel = panel.child(
                el().absolute(INSET - 10., top)
                    .size(TRACK + 20., h)
                    .fill(fill),
            );
        }

        let mut line = row()
            .size(TRACK, 24.)
            .justify_between()
            .absolute(INSET, top + 6.)
            .child(text(name).font(label).color(ink));
        let readout = match control {
            Scene => Some(if p.blueprint {
                "ON".into()
            } else {
                "OFF".into()
            }),
            Speed => Some(format!("{:.0} RPM", p.rpm)),
            Diameter => Some(format!("{:.0} mm", p.diameter)),
            View(_) | Reset => None,
        };
        if let Some(content) = readout {
            line = line.child(text(content).font(value).color(white));
        }
        panel = panel.child(line);
        let progress = match control {
            Speed => p.rpm / MAX_RPM,
            Diameter => (p.diameter - MIN_MM) / (STOCK_MM - MIN_MM),
            View(_) | Scene | Reset => continue,
        };
        let w = progress * TRACK;
        panel = panel
            .child(
                el().absolute(INSET, top + 35.)
                    .size(TRACK, 2.)
                    .fill(Color::srgb(0x495766)),
            )
            .child(el().absolute(INSET, top + 35.).size(w, 2.).fill(white))
            .child(
                el().absolute(INSET + w - 2., top + 29.)
                    .size(4., 14.)
                    .fill(white),
            );
    }
    panel
}
