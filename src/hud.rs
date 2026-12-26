//! Glyphs upload once, Rune updates a separate atlas region only on menu edits.
//! The hot path writes one fixed-capacity list of instances.
mod workshop;
use crate::{metrics::Metrics, session::Session};
use arrayvec::{ArrayString, ArrayVec};
use bytemuck::{Pod, Zeroable};
use frottle_workers::recording::{Microphone, Status};
use std::fmt::Write;

type Color = [f32; 4];
const WHITE: Color = [1.; 4];
const SOFT: Color = [1., 1., 1., 0.78];
const INK: Color = [0.001, 0.003, 0.006, 0.68];
const CAPACITY: usize = 512;
const GLYPH_SIZE: f32 = 64.;
const CELL: u32 = 96;
const MENU_Y: u32 = CELL * 8;
const MENU_SIZE: u32 = 1280;
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Sprite {
    rect: [f32; 4],
    uv: [f32; 4],
    color: Color,
    shape: [f32; 4],
}

#[derive(Default, Clone, Copy)]
struct Glyph {
    uv: [f32; 4],
    left: f32,
    top: f32,
    advance: f32,
}

#[derive(Default)]
struct Sheet {
    focus: Option<frottle_overlay::Focus>,
    values: workshop::Readouts,
    size: [u32; 2],
}

struct Canvas {
    sheet: Sheet,
    glyphs: [Glyph; 128],
    batch: ArrayVec<Sprite, CAPACITY>,
    width: f32,
    height: f32,
}

impl Canvas {
    fn push(&mut self, rect: [f32; 4], uv: [f32; 4], color: Color, radius: f32) {
        let [x, y, w, h] = rect;
        let sx = 2. / self.width;
        let sy = -2. / self.height;
        self.batch.push(Sprite {
            rect: [x * sx - 1., y * sy + 1., w * sx, h * sy],
            uv,
            color,
            shape: [w, h, radius, 0.],
        });
    }

    fn fill(&mut self, rect: [f32; 4], radius: f32, color: Color) {
        self.push(rect, [0.; 4], color, radius);
    }

    fn text(
        &mut self,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
        content: std::fmt::Arguments<'_>,
    ) -> f32 {
        let mut line = ArrayString::<96>::new();
        if line.write_fmt(content).is_err() {
            return x;
        }
        self.lettering(x, y, size, color, &line, true)
    }

    fn lettering(
        &mut self,
        mut x: f32,
        y: f32,
        size: f32,
        color: Color,
        line: &str,
        shadow: bool,
    ) -> f32 {
        let scale = size / GLYPH_SIZE;
        for c in line.chars() {
            let code = if c == '°' { 127 } else { c as usize };
            let Some(g) = self.glyphs.get(code).copied() else {
                continue;
            };
            let [_, _, w, h] = g.uv;
            if w > 0. {
                let left = x + g.left * scale;
                let top = y + g.top * scale;
                if shadow {
                    self.push([left, top + 1.4, w * scale, h * scale], g.uv, INK, -1.);
                }
                self.push([left, top, w * scale, h * scale], g.uv, color, -1.);
            }
            x += g.advance * scale;
        }
        x
    }

    fn stick(&mut self, x: f32, y: f32, dx: f32, dy: f32) {
        let axis = [1., 1., 1., 0.56];
        self.fill([x - 21., y - 0.5, 42., 1.], 0., axis);
        self.fill([x - 0.5, y - 21., 1., 42.], 0., axis);
        let x = x + 20. * dx;
        let y = y - 20. * dy;
        self.fill([x - 4., y - 3., 8., 8.], 4., INK);
        self.fill([x - 3.5, y - 3.5, 7., 7.], 3.5, WHITE);
    }

    fn panel_rect(w: f32, h: f32) -> (f32, f32, f32) {
        let scale = if w < 1100. { 0.92 } else { 1. };
        let x = w * 0.055;
        let y = (h - 640. * scale) * 0.5;
        (x, y, scale)
    }

    fn panel(&mut self) -> (f32, f32, f32) {
        let (x, y, scale) = Self::panel_rect(self.width, self.height);
        let place =
            |[left, top, w, h]: [f32; 4]| [x + left * scale, y + top * scale, w * scale, h * scale];
        let source =
            |[left, top, w, h]: [f32; 4]| [2. * left, MENU_Y as f32 + 2. * top, 2. * w, 2. * h];
        if let Some(focus) = self.sheet.focus {
            for (name, button) in focus.tiles() {
                self.fill(place(name), 0., [0.025, 0.034, 0.045, 0.70]);
                self.fill(place(button), 0., [0.055, 0.067, 0.084, 0.76]);
            }
        }
        let [w, h] = self.sheet.size.map(|v| v as f32 * 0.5);
        let panel = [0., 0., w, h];
        self.push(place(panel), source(panel), WHITE, -1.);
        if let Some(focus) = self.sheet.focus {
            let rect = focus.highlight();
            self.fill(place(rect), 0., WHITE);
            self.push(place(rect), source(rect), [0.005, 0.012, 0.02, 1.], -1.);
        }
        self.readouts(x, y, scale);
        (x, y, scale)
    }

    fn loading(&mut self, elapsed: f32) {
        self.batch.clear();
        let (x, y, scale) = self.panel();
        // An indeterminate cue does not pretend to know Metal's compile time.
        for i in [0., 1., 2.] {
            let pulse = (elapsed * 5. - i).cos();
            self.fill(
                [x + (14. + 10. * i) * scale, y + 112. * scale, 4., 4.],
                2.,
                [1., 1., 1., 0.60 + 0.38 * pulse],
            );
        }
    }

    fn recording(&mut self, status: Status) {
        let w = self.width;
        if let Status::Active(mic) = status {
            let label = match mic {
                Microphone::Live => "REC   MIC",
                Microphone::Unavailable => "REC   MIC ERR",
                Microphone::Opening => "REC   MIC ...",
                Microphone::Muted => "REC",
            };
            self.fill([w - 40., 29., 9., 9.], 4.5, [1., 0.18, 0.09, 1.]);
            self.text(
                w - 56. - label.len() as f32 * 8.,
                39.,
                15.,
                WHITE,
                format_args!("{label}"),
            );
        }
    }

    fn layout(&mut self, s: &Session, metrics: &Metrics) {
        let w = self.width;
        let h = self.height;
        self.batch.clear();
        // Interference belongs to the crash state, even with instruments hidden.
        if s.crash > 0. && s.menu.is_none() {
            let age = crate::session::RESPAWN_SECONDS - s.crash;
            self.push([0., 0., w, h], [0.; 4], [age, 0., 0., 1.], -3.);
        }
        if let Some(menu) = &s.menu {
            let alpha = match menu.layout(&s.settings) {
                frottle_overlay::Layout::Home => 0.78,
                frottle_overlay::Layout::Picker { .. } => 0.74,
                frottle_overlay::Layout::Tuning => 0.80,
                frottle_overlay::Layout::Settings => 0.91,
            };
            self.push([0., 0., w, h], [0.; 4], [0.001, 0.004, 0.009, alpha], -2.);
            self.panel();
        }
        self.recording(s.recording.status());
        if s.settings.debug && s.menu.as_ref().is_none_or(|m| m.page.in_workshop()) {
            // The picker and all its tuning pages occupy the left edge.
            let (x, mut y) = if s.menu.is_some() {
                (w - 336., h - 78.)
            } else {
                (38., 45.)
            };
            for line in metrics.lines() {
                self.text(x, y, 16., WHITE, format_args!("{line}"));
                y += 20.;
            }
        }
        if s.menu.is_some() {
            return;
        }

        if s.settings.hud {
            let baseline = h - 34.;
            let x = self.text(
                38.,
                baseline,
                30.,
                WHITE,
                format_args!("{:.0}", s.speed() * 3.6),
            );
            let x = self.text(x + 6., baseline, 14., SOFT, format_args!("KM/H"));
            self.fill([x + 16., baseline - 19., 1., 19.], 0., [1., 1., 1., 0.48]);
            let x = self.text(
                x + 33.,
                baseline,
                30.,
                WHITE,
                format_args!("{:.1}", s.height),
            );
            self.text(x + 6., baseline, 14., SOFT, format_args!("M"));
            if s.settings.sticks {
                let [lx, ly, rx, ry] = s.sticks;
                self.stick(w - 117., h - 54., lx, ly);
                self.stick(w - 58., h - 54., rx, ry);
            }
        }
        let cam = s.settings.profile().camera;
        let mut say = |args| self.text(38., h - 80., 18., WHITE, args);
        if s.rewinding() {
            say(format_args!("REWIND"));
        } else if s.crash > 0. {
            say(format_args!("RESPAWN    {:.1} s", s.crash));
        } else if s.save_hold > 0. {
            say(format_args!("SAVE SPAWN    {:.0}%", 100. * s.save_hold));
        } else if let Some((notice, _)) = s.notice {
            if notice == "Camera" {
                if cam.chase {
                    say(format_args!(
                        "CHASE    {:.0}°     {:.1} m",
                        cam.boom, cam.distance
                    ));
                } else {
                    say(format_args!("FPV    {:.0}°", cam.tilt));
                }
            } else {
                say(format_args!("{notice}"));
            }
        }
    }
}

pub(crate) struct Hud {
    pub(crate) profile_queries: Option<wgpu::QuerySet>,
    canvas: Canvas,
    layer: frottle_overlay::MenuLayer,
    labels: workshop::Labels,
    cached: Option<frottle_overlay::Panel>,
    atlas: wgpu::Texture,
    pipeline: wgpu::RenderPipeline,
    data: wgpu::BindGroup,
    instances: wgpu::Buffer,
}

fn upload(
    queue: &wgpu::Queue,
    atlas: &wgpu::Texture,
    [x, y, width, height]: [u32; 4],
    bytes: &[u8],
) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            origin: wgpu::Origin3d { x, y, z: 0 },
            ..atlas.as_image_copy()
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

fn glyphs(queue: &wgpu::Queue, atlas: &wgpu::Texture) -> Result<[Glyph; 128], crate::Error> {
    let font = fontdue::Font::from_bytes(frottle_workers::hud_font()?, Default::default())?;
    let mut glyphs = [Glyph::default(); 128];
    for (index, g) in (0u8..).zip(&mut glyphs).skip(32) {
        let c = if index == 127 {
            '°'
        } else {
            char::from(index)
        };
        let (m, bitmap) = font.rasterize(c, GLYPH_SIZE);
        let x = u32::from(index % 16) * CELL + 1;
        let y = u32::from(index / 16) * CELL + 1;
        let width = u32::try_from(m.width)?;
        let height = u32::try_from(m.height)?;
        if width > CELL - 2 || height > CELL - 2 {
            return Err("Glyph exceeds atlas cell".into());
        }
        if width > 0 && height > 0 {
            let rgba: Vec<_> = bitmap
                .into_iter()
                .flat_map(|a| [255, 255, 255, a])
                .collect();
            upload(queue, atlas, [x, y, width, height], &rgba);
        }
        *g = Glyph {
            uv: [x as f32, y as f32, width as f32, height as f32],
            left: m.xmin as f32,
            top: -m.ymin as f32 - height as f32,
            advance: m.advance_width,
        };
    }
    Ok(glyphs)
}

impl Hud {
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<Self, crate::Error> {
        let shader = device.create_shader_module(wgpu::include_wgsl!("hud.wgsl"));
        let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{
            label:Some("Pilot overlay"),layout:None,vertex:wgpu::VertexState{
                module:&shader,entry_point:Some("sprite"),compilation_options:Default::default(),
                buffers:&[Some(wgpu::VertexBufferLayout{array_stride:size_of::<Sprite>() as u64, step_mode:wgpu::VertexStepMode::Instance,attributes:&wgpu::vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4,3=>Float32x4]})]
            },primitive:Default::default(),depth_stencil:None,multisample:Default::default(),
            fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some("paint"),compilation_options:Default::default(),
                targets:&[Some(wgpu::ColorTargetState{format,blend:Some(wgpu::BlendState::ALPHA_BLENDING),write_mask:wgpu::ColorWrites::ALL})]}),
            multiview_mask:None,cache:None
        });
        let atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("HUD and menu"),
            size: wgpu::Extent3d {
                width: CELL * 16,
                height: MENU_Y + MENU_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let data = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Atlas"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &atlas.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("HUD instances"),
            size: (CAPACITY * size_of::<Sprite>()) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::VERTEX,
            mapped_at_creation: false,
        });
        let canvas = Canvas {
            sheet: Sheet::default(),
            glyphs: glyphs(queue, &atlas)?,
            batch: ArrayVec::new(),
            width: 0.,
            height: 0.,
        };
        Ok(Self {
            profile_queries: None,
            canvas,
            layer: frottle_overlay::MenuLayer::default(),
            cached: None,
            labels: workshop::Labels::default(),
            atlas,
            pipeline,
            data,
            instances,
        })
    }

    pub(crate) fn menu(
        &mut self,
        queue: &wgpu::Queue,
        mut panel: frottle_overlay::Panel,
    ) -> Result<(), String> {
        self.canvas.sheet.separate(&mut panel);
        if self.cached.as_ref() == Some(&panel) {
            return Ok(());
        }
        if let Some(([w, h], bytes)) = self.labels.find(&panel) {
            self.canvas.sheet.size = [w, h];
            upload(queue, &self.atlas, [0, MENU_Y, w, h], bytes);
        } else {
            self.layer.paint(panel.clone(), |w, h, bytes| {
                self.canvas.sheet.size = [w, h];
                upload(queue, &self.atlas, [0, MENU_Y, w, h], bytes)
            })?;
        }
        self.cached = Some(panel);
        Ok(())
    }

    fn scale(width: u32, height: u32) -> f32 {
        (height as f32 / 720.).min(width as f32 / 960.)
    }

    pub(crate) fn pointer((w, h): (u32, u32), x: f32, y: f32) -> [f32; 2] {
        let scale = Self::scale(w, h);
        let (left, top, size) = Canvas::panel_rect(w as f32 / scale, h as f32 / scale);
        [(x / scale - left) / size, (y / scale - top) / size]
    }

    fn viewport(&mut self, [width, height]: [u32; 2]) {
        let scale = Self::scale(width, height);
        self.canvas.width = width as f32 / scale;
        self.canvas.height = height as f32 / scale;
    }

    pub(crate) fn loading(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: [u32; 2],
        elapsed: f32,
        recording: Status,
    ) {
        self.viewport(size);
        self.canvas.loading(elapsed);
        self.canvas.recording(recording);
        let clear = wgpu::Color {
            r: 0.002,
            g: 0.005,
            b: 0.009,
            a: 1.,
        };
        self.submit(queue, encoder, target, wgpu::LoadOp::Clear(clear));
    }

    pub(crate) fn draw(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        session: &Session,
        metrics: &Metrics,
        size: [u32; 2],
    ) {
        self.viewport(size);
        self.canvas.layout(session, metrics);
        self.submit(queue, encoder, target, wgpu::LoadOp::Load);
    }

    pub(crate) fn draw_on(
        &mut self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        session: &Session,
        metrics: &Metrics,
        size: [u32; 2],
    ) {
        self.viewport(size);
        self.canvas.layout(session, metrics);
        self.sprites(queue, pass);
    }

    fn submit(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
    ) {
        if self.canvas.batch.is_empty() {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Overlay"),
            timestamp_writes: self.profile_queries.as_ref().map(|query_set| {
                wgpu::RenderPassTimestampWrites {
                    query_set,
                    beginning_of_pass_write_index: Some(4),
                    end_of_pass_write_index: Some(5),
                }
            }),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        self.sprites(queue, &mut pass);
    }

    fn sprites(&self, queue: &wgpu::Queue, pass: &mut wgpu::RenderPass<'_>) {
        let batch = &self.canvas.batch;
        if batch.is_empty() {
            return;
        }
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(batch));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.data, &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        pass.draw(0..6, 0..u32::try_from(batch.len()).unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        controls::{self, Buttons},
        menu::Settings,
    };
    use std::{hint::black_box, time::Duration};

    #[test]
    fn flight_camera_and_hud_preparation_never_allocate() {
        let mut s = Session::new(Settings {
            debug: true,
            ..Default::default()
        });
        let mut metrics = Metrics::default();
        let mut canvas = Canvas {
            sheet: Sheet::default(),
            glyphs: [Glyph {
                uv: [0., 0., 20., 20.],
                advance: 20.,
                ..Default::default()
            }; 128],
            width: 1280.,
            height: 720.,
            batch: ArrayVec::new(),
        };
        let dt = Duration::from_millis(16);
        let boxes = crate::world::test_obstacles();
        let mut sample = |pressed| {
            let buttons = Buttons {
                pressed,
                ..Default::default()
            };
            metrics.begin(dt, None);
            s.update(dt, buttons, None, frottle_flight::Course::flat(&boxes));
            black_box(s.view(
                16. / 9.,
                frottle_flight::Course::flat(&boxes),
                dt.as_secs_f32(),
            ));
            canvas.layout(&s, &metrics);
            black_box(&canvas.batch);
        };
        sample(controls::A);
        sample(0);
        let usage = allocation_counter::measure(|| {
            for _ in 0..10 {
                for key in [
                    0,
                    controls::UP,
                    controls::Y,
                    controls::RIGHT,
                    controls::VIEW,
                    controls::VIEW,
                ] {
                    sample(key);
                }
            }
        });
        assert_eq!(usage.count_total, 0);
        assert!(canvas.batch.len() > 12);
    }
}
