//! A transparent Rune layer, uploaded only on navigation and value changes.
use alloc::{format, string::String, vec::Vec};
use core::time::Duration;
use rune::{Color, Cx, El, Env, Family, Runtime, el, text};

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Layout {
    Home,
    #[default]
    Settings,
    Picker {
        models: usize,
        parameters: bool,
    },
    Tuning,
}

#[derive(Clone, Default, PartialEq)]
pub struct Panel {
    pub title: &'static str,
    pub layout: Layout,
    pub playtime: Option<Duration>,
    pub message: Option<String>,
    pub rows: Vec<Row>,
    pub selected: usize,
}

#[derive(Clone, PartialEq)]
pub struct Row {
    pub name: &'static str,
    pub value: String,
    pub progress: Option<f32>,
}

// The workshop camera keeps moving while the pilot navigates. Keep the
// Rune glyphs in one mask and move the highlight with the existing sprites.
const LABELS: usize = usize::MAX;

#[derive(Clone, Copy)]
pub struct Focus {
    layout: Layout,
    row: usize,
    rows: usize,
}

impl Focus {
    pub fn highlight(self) -> [f32; 4] {
        let (_, stride, width) = Panel::bounds(self.layout);
        let y = Panel::row_top(self.layout, self.row);
        let height = stride - 2.;
        if let Some(x) = Panel::split(self.layout, self.row) {
            if matches!(
                self.layout,
                Layout::Picker {
                    parameters: true,
                    ..
                }
            ) {
                return [x, y, height, height];
            }
            return [0., y, x - 2., height];
        }
        [0., y, width, height]
    }

    pub fn track(self, row: usize) -> Option<(f32, f32, f32, bool)> {
        if self.layout != Layout::Tuning || row >= self.rows {
            return None;
        }
        let (x, width) = Panel::track(self.layout);
        let y = Panel::row_top(self.layout, row) + Panel::bounds(self.layout).1 * 0.5 - 1.;
        Some((x, width, y, self.row == row))
    }

    pub fn tiles(self) -> impl Iterator<Item = ([f32; 4], [f32; 4])> {
        (0..self.rows).filter_map(move |row| {
            let x = Panel::split(self.layout, row)?;
            let y = Panel::row_top(self.layout, row);
            let height = Panel::bounds(self.layout).1 - 2.;
            Some(([0., y, x - 2., height], [x, y, height, height]))
        })
    }
}

impl Panel {
    pub fn detach_focus(&mut self) -> Option<Focus> {
        if self.selected >= self.rows.len()
            || !matches!(self.layout, Layout::Picker { .. } | Layout::Tuning)
        {
            return None;
        }
        let focus = Focus {
            layout: self.layout,
            row: self.selected,
            rows: self.rows.len(),
        };
        self.selected = LABELS;
        if let Layout::Picker { parameters, .. } = &mut self.layout {
            *parameters = false;
        }
        Some(focus)
    }

    fn bounds(layout: Layout) -> (f32, f32, f32) {
        match layout {
            Layout::Home => (211., 52., 248.),
            Layout::Settings => (119., 46., 552.),
            Layout::Picker { .. } => (119., 50., 272.),
            Layout::Tuning => (119., 46., 400.),
        }
    }

    // Leave some space between the aircraft and Back.
    fn row_top(layout: Layout, row: usize) -> f32 {
        let (top, stride, _) = Self::bounds(layout);
        let gap = matches!(layout, Layout::Picker { models, .. } if models > 0 && row >= models);
        top + row as f32 * stride + if gap { 20. } else { 0. }
    }

    fn split(layout: Layout, row: usize) -> Option<f32> {
        let (_, stride, width) = Self::bounds(layout);
        matches!(layout, Layout::Picker { models, .. } if row < models)
            .then_some(width - (stride - 2.))
    }

    pub fn parameters(layout: Layout, row: usize, x: f32) -> bool {
        Self::split(layout, row).is_some_and(|start| x >= start)
    }

    /// Pointer positions are in the same logical coordinates as the Rune layer.
    pub fn hit(layout: Layout, rows: usize, [x, y]: [f32; 2]) -> Option<usize> {
        let (_, stride, width) = Self::bounds(layout);
        if !(0. ..width).contains(&x) {
            return None;
        }
        let row =
            (0..rows).find(|&i| (0. ..stride - 2.).contains(&(y - Self::row_top(layout, i))))?;
        if Self::split(layout, row).is_some_and(|start| (start - 2. ..start).contains(&x)) {
            return None;
        }
        Some(row)
    }

    fn track(layout: Layout) -> (f32, f32) {
        if layout == Layout::Tuning {
            (171., 122.)
        } else {
            (230., 184.)
        }
    }

    pub fn slider(layout: Layout, x: f32) -> f32 {
        let (start, width) = Self::track(layout);
        (x - start) / width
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
    title.size = if s.layout == Layout::Home { 84. } else { 58. };
    title.line_height = title.size * 1.1;
    title.weight = 700.;
    title.tracking = 0.2;
    let mut item = title;
    item.size = if s.layout == Layout::Home { 33. } else { 25. };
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

    let labels = s.selected == LABELS;
    let (width, height) = if labels && s.message.is_none() {
        let (_, stride, width) = Panel::bounds(s.layout);
        (
            width.max(352.) + 4.,
            (Panel::row_top(s.layout, s.rows.len().saturating_sub(1)) + stride + 2.).min(640.),
        )
    } else {
        (640., 640.)
    };
    let mut panel = el().key("panel").size(width, height).child(
        text(s.title.to_uppercase())
            .font(title)
            .color(white)
            .absolute(12., if s.layout == Layout::Home { 58. } else { 32. }),
    );
    if let Some(time) = s.playtime {
        panel = panel.child(
            text(playtime_label(time))
                .font(small)
                .color(Color { a: 0.8, ..white })
                .absolute(14., 156.),
        );
    }

    let (_, stride, w) = Panel::bounds(s.layout);
    for (i, row) in s.rows.iter().enumerate() {
        let y = Panel::row_top(s.layout, i);
        let split = Panel::split(s.layout, i);
        let focus = i == s.selected;
        let button = focus
            && split.is_some()
            && matches!(
                s.layout,
                Layout::Picker {
                    parameters: true,
                    ..
                }
            );
        let selected = focus && !button;
        let ink = if selected { dark } else { white };
        let label_width = split.map_or(w, |x| x - 2.);
        let height = stride - 2.;
        if !labels && (selected || split.is_some()) {
            let fill = if selected {
                white
            } else {
                Color {
                    r: 0.025,
                    g: 0.034,
                    b: 0.045,
                    a: 0.70,
                }
            };
            panel = panel.child(el().absolute(0., y).size(label_width, height).fill(fill));
        }
        if let Some(x) = split {
            let fill = if button {
                white
            } else {
                Color {
                    r: 0.055,
                    g: 0.067,
                    b: 0.084,
                    a: 0.76,
                }
            };
            if !labels {
                panel = panel.child(el().absolute(x, y).size(height, height).fill(fill));
            }
            let icon = if button { dark } else { white };
            let cx = x + height * 0.5;
            let cy = y + height * 0.5;
            for (dx, dy) in [(-4., -8.), (5., 0.), (-2., 8.)] {
                panel = panel
                    .child(
                        el().absolute(cx - 11., cy + dy - 1.)
                            .size(22., 2.)
                            .fill(icon),
                    )
                    .child(
                        el().absolute(cx + dx - 2., cy + dy - 3.)
                            .size(4., 6.)
                            .fill(icon),
                    );
            }
        }
        let baseline = y + (stride - 2. - item.line_height) * 0.5;
        panel = panel.child(
            text(row.name.to_uppercase())
                .font(item)
                .color(ink)
                .absolute(14., baseline),
        );
        if !row.value.is_empty() {
            let x = if matches!(s.layout, Layout::Picker { .. }) {
                label_width - 34.
            } else if s.layout == Layout::Tuning {
                310.
            } else if row.progress.is_some() {
                448.
            } else {
                350.
            };
            panel = panel.child(
                text(row.value.clone())
                    .font(small)
                    .color(ink)
                    .absolute(x, y + (stride - 22.) * 0.5),
            );
        }
        if let Some(progress) = row.progress {
            let (x, track) = Panel::track(s.layout);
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
    }
    if let Some(message) = &s.message {
        panel = panel.child(
            text(message.clone())
                .font(small)
                .color(white)
                .absolute(14., 598.),
        );
    }
    el().size(640., 640.).child(panel.absolute(0., 0.))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_matches_row_bounds_and_slider_ends() {
        assert_eq!(Panel::hit(Layout::Home, 7, [24., 350.]), Some(2));
        assert_eq!(Panel::hit(Layout::Settings, 4, [322., 141.]), Some(0));
        assert_eq!(Panel::hit(Layout::Settings, 4, [322., 164.]), None);
        assert_eq!(Panel::hit(Layout::Settings, 4, [322., 310.]), None);
        assert_eq!(Panel::slider(Layout::Settings, 230.), 0.);
        assert_eq!(Panel::slider(Layout::Settings, 414.), 1.);
        let picker = Layout::Picker {
            models: 2,
            parameters: false,
        };
        assert_eq!(Panel::hit(picker, 7, [20., 209.]), Some(1));
        assert_eq!(Panel::hit(picker, 7, [223., 209.]), None);
        assert_eq!(Panel::hit(picker, 7, [224., 209.]), Some(1));
        assert!(!Panel::parameters(picker, 1, 221.));
        assert!(Panel::parameters(picker, 1, 224.));
        assert!(!Panel::parameters(picker, 2, 242.));
        assert_eq!(Panel::hit(picker, 7, [20., 221.]), None);
        assert_eq!(Panel::hit(picker, 7, [20., 240.]), Some(2));
        assert_eq!(Panel::slider(Layout::Tuning, 171.), 0.);
        assert_eq!(Panel::slider(Layout::Tuning, 293.), 1.);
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
    fn picker_navigation_reuses_ink_on_both_sides_of_the_row() -> Result<(), String> {
        let mut layer = MenuLayer::default();
        let mut mask = None;
        for (row, parameters, expected) in [
            (0, false, [0., 119., 222., 48.]),
            (1, true, [224., 169., 48., 48.]),
        ] {
            let mut panel = Panel {
                layout: Layout::Picker {
                    models: 2,
                    parameters,
                },
                rows: ["Whoop", "Scout"]
                    .map(|name| Row {
                        name,
                        value: String::new(),
                        progress: None,
                    })
                    .into(),
                selected: row,
                ..Panel::default()
            };
            let focus = panel.detach_focus().ok_or("Missing focus")?;
            assert_eq!(focus.highlight(), expected);
            assert_eq!(focus.tiles().count(), 2);
            if let Some(ref previous) = mask {
                assert!(previous == &panel);
            }
            mask = Some(panel.clone());
            layer.paint(panel, |w, h, bytes| {
                assert!(w < 1280 && h < 1280);
                let alpha =
                    |x: usize, y: usize| bytes.get((y * 2 * w as usize + x * 2) * 4 + 3).copied();
                assert_eq!(alpha(216, 125), Some(0));
                assert_eq!(alpha(248, 143), Some(255));
            })?;
        }
        Ok(())
    }

    #[test]
    fn picker_paints_exactly_one_half_of_the_split_row_in_focus() -> Result<(), String> {
        let mut layer = MenuLayer::default();
        for parameters in [false, true] {
            let layout = Layout::Picker {
                models: 1,
                parameters,
            };
            let (_, stride, width) = Panel::bounds(layout);
            assert_eq!(Panel::split(layout, 0), Some(width - (stride - 2.)));
            layer.paint(
                Panel {
                    layout,
                    rows: alloc::vec![Row {
                        name: "Scout 65",
                        value: String::new(),
                        progress: None,
                    }],
                    ..Panel::default()
                },
                |w, _, bytes| {
                    let alpha = |x: usize, y: usize| {
                        bytes.get((y * 2 * w as usize + x * 2) * 4 + 3).copied()
                    };
                    assert_eq!(alpha(216, 125) == Some(255), !parameters);
                    assert_eq!(alpha(228, 125) == Some(255), parameters);
                    assert_eq!(alpha(223, 125), Some(0));
                    for y in [135, 143, 151] {
                        assert_eq!(alpha(248, y), Some(255));
                    }
                },
            )?;
        }
        Ok(())
    }

    #[test]
    fn selection_moves_immediately_without_a_background() -> Result<(), String> {
        let mut layer = MenuLayer::default();
        for selected in [0, 1] {
            let mut drawn = false;
            layer.paint(
                Panel {
                    layout: Layout::Home,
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
                    assert_eq!(alpha(230, 236 + 52 * selected), Some(255));
                    assert_eq!(alpha(230, 236 + 52 * (1 - selected)), Some(0));
                    assert_eq!(alpha(560, 230), Some(0));
                    drawn = true;
                },
            )?;
            assert!(drawn);
        }
        Ok(())
    }
}
