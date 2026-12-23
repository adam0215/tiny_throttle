//! A transparent Rune layer, uploaded only on navigation and value changes.
use alloc::{format, string::String, vec::Vec};
use core::time::Duration;
use rune::{Color, Cx, El, Env, Family, Runtime, el, text};

#[derive(Default)]
pub struct Panel {
    pub title: &'static str,
    pub home: bool,
    pub playtime: Option<Duration>,
    pub message: Option<String>,
    pub rows: Vec<Row>,
    pub selected: usize,
}

pub struct Row {
    pub name: &'static str,
    pub value: String,
    pub progress: Option<f32>,
}

const TRACK: f32 = 184.;
const TRACK_X: f32 = 230.;

impl Panel {
    fn layout(home: bool) -> (f32, f32, f32) {
        if home {
            (241., 54., 248.)
        } else {
            (119., 46., 552.)
        }
    }

    /// Pointer positions are in the same logical coordinates as the Rune layer.
    pub fn hit(home: bool, rows: usize, [x, y]: [f32; 2]) -> Option<usize> {
        let (top, stride, width) = Self::layout(home);
        if !(0. ..width).contains(&x) {
            return None;
        }
        (0..rows).find(|&i| (0. ..stride - 2.).contains(&(y - top - i as f32 * stride)))
    }

    pub fn slider(x: f32) -> f32 {
        (x - TRACK_X) / TRACK
    }
}

pub struct MenuLayer(Runtime<Panel>);

impl Default for MenuLayer {
    fn default() -> Self {
        Self(Runtime::new(
            Panel::default(),
            view,
            (640., 640.),
            Env::new(true, 2.),
        ))
    }
}

impl MenuLayer {
    pub fn paint(
        &mut self,
        panel: Panel,
        upload: impl FnOnce(u32, u32, &[u8]),
    ) -> Result<(), String> {
        self.0.update(move |state, tx| {
            tx.instant();
            *state = panel;
        });
        self.0.frame(0.);
        self.0.capture_subtree_pixels("panel")?.with_rgba(upload);
        Ok(())
    }
}

fn playtime_label(time: Duration) -> String {
    let minutes = time.as_secs() / 60;
    format!("Time played   {}h {:02}m", minutes / 60, minutes % 60)
}

fn view(s: &Panel, _: &mut Cx<Panel>) -> El {
    let k = super::menu_theme(true);
    let mut title = k.ty.body_medium;
    title.family = Family::Named("DIN Condensed");
    title.size = if s.home { 84. } else { 58. };
    title.line_height = title.size * 1.1;
    title.weight = 700.;
    title.tracking = 0.2;
    let mut item = title;
    item.size = if s.home { 33. } else { 25. };
    item.line_height = item.size * 1.1;
    item.tracking = 0.6;
    let mut small = k.ty.ui_medium;
    small.size = 16.;
    small.line_height = 20.;
    let white = Color::WHITE;
    let dark = Color {
        r: 0.005,
        g: 0.012,
        b: 0.02,
        a: 1.,
    };

    let mut panel = el().key("panel").size(640., 640.).child(
        text(s.title.to_uppercase())
            .font(title)
            .color(white)
            .absolute(12., if s.home { 58. } else { 32. }),
    );
    if let Some(time) = s.playtime {
        panel = panel.child(
            text(playtime_label(time))
                .font(small)
                .color(Color { a: 0.8, ..white })
                .absolute(14., 156.),
        );
    }

    let (mut y, stride, w) = Panel::layout(s.home);
    for (i, row) in s.rows.iter().enumerate() {
        let selected = i == s.selected;
        let ink = if selected { dark } else { white };
        if selected {
            panel = panel.child(el().absolute(0., y).size(w, stride - 2.).fill(white));
        }
        let baseline = y + (stride - 2. - item.line_height) * 0.5;
        panel = panel.child(
            text(row.name.to_uppercase())
                .font(item)
                .color(ink)
                .absolute(14., baseline),
        );
        if !row.value.is_empty() {
            let x = if row.progress.is_some() { 448. } else { 350. };
            panel = panel.child(
                text(row.value.clone())
                    .font(small)
                    .color(ink)
                    .absolute(x, y + (stride - 22.) * 0.5),
            );
        }
        if let Some(progress) = row.progress {
            let x = TRACK_X;
            let track = TRACK;
            let cy = y + stride * 0.5 - 1.;
            panel = panel
                .child(
                    el().absolute(x, cy - 1.)
                        .size(track, 2.)
                        .fill(Color { a: 0.32, ..ink }),
                )
                .child(
                    el().absolute(x, cy - 1.)
                        .size(track * progress, 2.)
                        .fill(ink),
                )
                .child(
                    el().absolute(x + track * progress - 2., cy - 8.)
                        .size(4., 16.)
                        .fill(ink),
                );
        }
        y += stride;
    }
    if let Some(message) = &s.message {
        panel = panel.child(
            text(message.clone())
                .font(small)
                .color(white)
                .absolute(14., 598.),
        );
    }
    panel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_matches_row_bounds_and_slider_ends() {
        assert_eq!(Panel::hit(true, 5, [24., 360.]), Some(2));
        assert_eq!(Panel::hit(false, 4, [322., 141.]), Some(0));
        assert_eq!(Panel::hit(false, 4, [322., 164.]), None);
        assert_eq!(Panel::hit(false, 4, [322., 310.]), None);
        assert_eq!(Panel::slider(230.), 0.);
        assert_eq!(Panel::slider(414.), 1.);
    }

    #[test]
    fn playtime_shows_whole_minutes_and_total_hours() {
        assert_eq!(playtime_label(Duration::ZERO), "Time played   0h 00m");
        assert_eq!(
            playtime_label(Duration::from_secs(3599)),
            "Time played   0h 59m"
        );
        assert_eq!(
            playtime_label(Duration::from_secs(90_120)),
            "Time played   25h 02m"
        );
    }

    #[test]
    fn selection_moves_immediately_without_a_background() -> Result<(), String> {
        let mut layer = MenuLayer::default();
        for selected in [0, 1] {
            let mut drawn = false;
            layer.paint(
                Panel {
                    home: true,
                    playtime: Some(Duration::from_secs(90_120)),
                    title: "Tiny Throttle",
                    rows: ["Fly", "Settings"]
                        .map(|name| Row {
                            name,
                            value: String::new(),
                            progress: None,
                        })
                        .into(),
                    selected,
                    message: None,
                },
                |w, h, bytes| {
                    assert_eq!((w, h), (1280, 1280));
                    let alpha =
                        |x: usize, y: usize| bytes.get((y * 2 * 1280 + x * 2) * 4 + 3).copied();
                    assert_eq!(alpha(230, 260 + 54 * selected), Some(255));
                    assert_eq!(alpha(230, 260 + 54 * (1 - selected)), Some(0));
                    assert_eq!(alpha(560, 230), Some(0));
                    drawn = true;
                },
            )?;
            assert!(drawn);
        }
        Ok(())
    }
}
