//! Bake the white Rune labels while the world loads. Most of a page is
//! transparent, so keep only the ink and reuse one upload buffer. Sliders
//! and readouts use the same sprites as the live instruments.
use super::{Canvas, Hud, Sheet, WHITE};
use crate::menu::{Menu, Page, Settings};
use arrayvec::{ArrayString, ArrayVec};
use frottle_flight::Drone;
use frottle_overlay::{Layout, Panel};

struct PageInk {
    panel: Panel,
    size: [u32; 2],
    pixels: Vec<(u32, [u8; 4])>,
}

#[derive(Default)]
pub(super) struct Labels {
    pages: Vec<PageInk>,
    scratch: Vec<[u8; 4]>,
}

impl Labels {
    pub(super) fn find(&mut self, panel: &Panel) -> Option<([u32; 2], &[u8])> {
        let page = self.pages.iter().find(|p| &p.panel == panel)?;
        let [w, h] = page.size;
        let pixels = self.scratch.get_mut(..(w * h) as usize)?;
        pixels.fill([0; 4]);
        for &(at, rgba) in &page.pixels {
            *pixels.get_mut(at as usize)? = rgba;
        }
        Some((page.size, bytemuck::cast_slice(pixels)))
    }
}

#[derive(Clone, Copy, Default)]
struct Readout {
    value: ArrayString<24>,
    progress: Option<f32>,
}

#[derive(Default)]
pub(super) struct Readouts(ArrayVec<Readout, 12>);

impl Sheet {
    pub(super) fn separate(&mut self, panel: &mut Panel) {
        self.focus = panel.detach_focus();
        self.values.0.clear();
        if self.focus.is_none() || panel.layout != Layout::Tuning {
            return;
        }
        // Keep unknown layouts intact for the ordinary Rune fallback.
        if panel.rows.len() > self.values.0.capacity()
            || panel.rows.iter().any(|r| r.value.len() > 24)
        {
            return;
        }
        for row in &mut panel.rows {
            self.values.0.push(Readout {
                value: ArrayString::from(&row.value).unwrap_or_default(),
                progress: row.progress.take(),
            });
            row.value.clear();
        }
    }
}

impl Hud {
    pub(crate) fn workshop_labels(&mut self, mut settings: Settings) -> Result<(), String> {
        for &drone in Drone::ALL {
            settings.choose(drone);
            for page in [
                Page::Drones,
                Page::Parameters,
                Page::Throttle,
                Page::Camera,
                Page::Rates,
                Page::ResetDrone,
            ] {
                let menu = Menu {
                    page,
                    ..Default::default()
                };
                let mut panel = menu.panel(settings, false);
                Sheet::default().separate(&mut panel);
                if self.labels.pages.iter().any(|p| p.panel == panel) {
                    continue;
                }
                self.layer.paint(panel.clone(), |w, h, data| {
                    let rgba = data.as_chunks::<4>().0;
                    let pixels = (0u32..)
                        .zip(rgba.iter().copied())
                        .filter(|(_, c)| c[3] != 0)
                        .collect();
                    if self.labels.scratch.len() < rgba.len() {
                        self.labels.scratch.resize(rgba.len(), [0; 4]);
                    }
                    self.labels.pages.push(PageInk {
                        panel,
                        size: [w, h],
                        pixels,
                    });
                })?;
            }
        }
        Ok(())
    }
}

impl Canvas {
    pub(super) fn readouts(&mut self, x: f32, y: f32, scale: f32) {
        let Some(focus) = self.sheet.focus else {
            return;
        };
        for row in 0..self.sheet.values.0.len() {
            let Some(&readout) = self.sheet.values.0.get(row) else {
                continue;
            };
            let Some((at, width, mid, selected)) = focus.track(row) else {
                continue;
            };
            let color = if selected {
                [0.005, 0.012, 0.02, 1.]
            } else {
                WHITE
            };
            let cy = y + mid * scale;
            if let Some(t) = readout.progress {
                let start = x + at * scale;
                let width = width * scale;
                let mut dim = color;
                dim[3] = 0.32;
                self.fill([start, cy - scale, width, 2. * scale], 0., dim);
                self.fill([start, cy - scale, width * t, 2. * scale], 0., color);
                self.fill(
                    [
                        start + width * t - scale * 2.,
                        cy - scale * 8.,
                        scale * 4.,
                        scale * 16.,
                    ],
                    0.,
                    color,
                );
            }
            self.lettering(
                x + 310. * scale,
                cy + 6. * scale,
                16. * scale,
                color,
                &readout.value,
                false,
            );
        }
    }
}
