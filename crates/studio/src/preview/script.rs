//! One transactional command parser serves the socket, live edits and offline proofs.
use super::*;
use std::fmt::Write;

fn toggle(value: &str) -> Result<bool, String> {
    match value {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err("Expected on or off".into()),
    }
}
fn on(value: bool) -> &'static str {
    if value { "on" } else { "off" }
}

impl Preview {
    pub(crate) fn command(&mut self, command: &str) -> Result<(), String> {
        let mut draft = *self;
        for line in command.strip_prefix("apply ").unwrap_or(command).lines() {
            let code = line.split_once('#').map_or(line, |(text, _)| text);
            for expression in code.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                draft
                    .edit(expression)
                    .map_err(|why| format!("{expression}: {why}"))?;
            }
        }
        *self = draft;
        Ok(())
    }

    fn edit(&mut self, command: &str) -> Result<(), String> {
        let meters = |v: &str| number(v, -10000., 10000.);
        let yaw = |v: &str| number(v, -360., 360.).map(f32::to_radians);
        let pitch = |v: &str| number(v, -90., 90.).map(f32::to_radians);
        match command.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["get"] => (),
            ["workspace", name] => {
                let workspace = match *name {
                    "model" => Workspace::Model,
                    "material" => Workspace::Material,
                    "world" => Workspace::World,
                    "lighting" => Workspace::Lighting,
                    _ => return Err("Expected model, material, world or lighting".into()),
                };
                self.switch(workspace, self.sample);
            }
            ["view", angle] => {
                self.camera = match *angle {
                    "three-quarter" => Angle::ThreeQuarter,
                    "front" => Angle::Front,
                    "side" => Angle::Side,
                    "top" => Angle::Top,
                    _ => return Err(HELP.into()),
                }
                .into();
            }
            ["orbit", a, e] => {
                self.camera.preset = None;
                self.camera.yaw = yaw(a)?;
                self.camera.elevation = pitch(e)?;
                self.camera.free = false;
            }
            ["offset", x, y, z] => {
                self.camera.focus = Vec3::new(meters(x)?, meters(y)?, meters(z)?)
            }
            ["fly", x, y, z, a, e] => {
                if self.subject() != Subject::World {
                    self.switch(Workspace::World, self.sample);
                }
                self.point(
                    Vec3::new(meters(x)?, meters(y)?, meters(z)?),
                    yaw(a)? + std::f32::consts::PI,
                    -pitch(e)?,
                );
            }
            ["free", value] if self.subject() == Subject::World => {
                self.camera.free = toggle(value)?
            }
            ["bookmark", op @ ("save" | "recall"), slot @ ("a" | "b")] => {
                self.bookmark(*slot == "b", *op == "save")?
            }
            ["zoom", scale] => self.camera.zoom = number(scale, 0.52, 5.)?,
            ["scene", "studio"] => self.blueprint = false,
            ["scene", "blueprint"] => self.blueprint = true,
            ["rpm", speed] => Slider::set(self, "Speed", speed)?,
            ["diameter", mm] => Slider::set(self, "Diameter", mm)?,
            ["phase", degrees] => {
                self.phase = number(degrees, 0., 360.)?.to_radians();
                self.rpm = 0.;
            }
            ["material", "authored"] => {
                let default = StudioSettings::default();
                self.settings.roughness = default.roughness;
                self.settings.material = default.material;
                self.settings.tint = default.tint;
                self.settings.metallic = default.metallic;
            }
            ["material", name] => {
                self.settings.select_material(index(name, &MATERIALS)?);
            }
            ["sample", name] => {
                let subject = match *name {
                    "model" => Subject::Model,
                    "swatch" => Subject::Swatch,
                    "world" => Subject::World,
                    _ => return Err("Expected swatch, model or world".into()),
                };
                self.switch(Workspace::Material, subject);
            }
            ["tint", r, g, b] => {
                self.settings.tint = [number(r, 0., 1.)?, number(g, 0., 1.)?, number(b, 0., 1.)?]
            }
            ["set", name, v] => Slider::set(self, name, v)?,
            ["sun", a, e] => {
                Slider::set(self, "Azimuth", a)?;
                Slider::set(self, "Elevation", e)?;
            }
            ["tone", name] => self.settings.tone = index(name, &TONES)?,
            ["reflection", name] => self.settings.reflection = index(name, &REFLECTIONS)?,
            ["stochastic", v] => self.settings.stochastic = toggle(v)?,
            ["place", x, y, z, w, d, h] => {
                self.placement.add([0.; 6])?;
                for (field, v) in [
                    ("X", x),
                    ("Y", y),
                    ("Z", z),
                    ("Width", w),
                    ("Depth", d),
                    ("Height", h),
                ] {
                    Slider::set(self, field, v)?;
                }
            }
            ["select", slot] => {
                let index = slot
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1))
                    .ok_or("Expected a block number starting at 1")?;
                self.placement.select(index)?;
            }
            ["focus"] => self.focus_block()?,
            ["undo"] => self.placement.undo(),
            ["clear"] => self.placement = Placement::default(),
            ["debug", name] => self.settings.debug = index(name, &DEBUG)?,
            ["profile", v] => self.profile = toggle(v)?,
            ["bake", "quick"] => self.bake = Some(Bake::Quick),
            ["bake", "final"] => self.bake = Some(Bake::Final),
            ["reference"] => self.pin(),
            ["compare"] if self.reference.is_some() => self.compare(),
            ["reset"] => self.reset(),
            _ => return Err(HELP.into()),
        }
        Ok(())
    }

    pub(crate) fn export(&self) -> String {
        let s = self.settings;
        let mut text = String::from("reset\n");
        if s.roughness >= 0. {
            let [r, g, b] = s.tint;
            let _ = writeln!(
                text,
                "material {}\ntint {r} {g} {b}\nset roughness {}\nset metallic {}",
                label(&MATERIALS, s.material),
                s.roughness,
                s.metallic
            );
        }
        for (field, value) in [
            ("normal", s.normal),
            ("scale", s.scale),
            ("wear", s.wear),
            ("temperature", s.temperature),
            ("indirect", s.indirect),
            ("softness", s.softness),
            ("fog", s.fog),
            ("exposure", s.exposure),
        ] {
            let _ = writeln!(text, "set {field} {value}");
        }
        let _ = writeln!(
            text,
            "sun {} {}\ntone {}\nreflection {}\nstochastic {}\ndebug {}\nprofile {}",
            s.azimuth,
            s.elevation,
            label(&TONES, s.tone),
            label(&REFLECTIONS, s.reflection),
            on(s.stochastic),
            label(&DEBUG, s.debug),
            on(self.profile)
        );
        for [x, y, z, w, d, h] in self.placement.boxes() {
            let _ = writeln!(text, "place {x} {y} {z} {w} {d} {h}");
        }
        if !self.placement.boxes().is_empty() {
            let _ = writeln!(text, "select {}", self.placement.selected + 1);
        }
        let _ = writeln!(
            text,
            "scene {}\ndiameter {}\nphase {}\nrpm {}",
            self.scene(),
            self.diameter,
            self.phase.to_degrees(),
            self.rpm
        );
        for (slot, saved) in ["a", "b"].into_iter().zip(self.saved) {
            if let Some(saved) = saved {
                emit_camera(&mut text, saved.workspace, saved.subject, saved.camera);
                let _ = writeln!(text, "bookmark save {slot}");
            }
        }
        emit_camera(&mut text, self.workspace, self.subject(), self.camera);
        if s.roughness < 0. {
            text.push_str("material authored\n");
        }
        text.push_str("bake quick\n");
        text
    }

    fn scene(&self) -> &'static str {
        if self.blueprint {
            "blueprint"
        } else {
            "studio"
        }
    }

    pub(crate) fn state(&self, revision: u64) -> String {
        let c = self.camera;
        let scene = self.scene();
        let s = self.settings;
        let mut text = format!(
            r#"{{"model":"freestyle","revision":{revision},"scene":"{scene}","yaw":{:.3},"elevation":{:.3},"zoom":{:.3},"rpm":{},"diameter_mm":{},"phase":{:.3}"#,
            c.yaw.to_degrees(),
            c.elevation.to_degrees(),
            c.zoom,
            self.rpm,
            self.diameter,
            self.phase.to_degrees()
        );
        let _ = write!(
            text,
            r#","workspace":"{}","subject":"{}","free":{},"offset":{:?},"material":"{}","tint":{:?},"roughness":{},"metallic":{},"normal":{},"wear":{},"scale":{}"#,
            self.workspace.name(),
            self.subject().name(),
            c.free,
            c.focus.to_array(),
            label(&MATERIALS, s.material),
            s.tint,
            s.roughness,
            s.metallic,
            s.normal,
            s.wear,
            s.scale
        );
        let _ = write!(
            text,
            r#","sun":[{},{}],"temperature":{},"exposure":{},"fog":{},"indirect":{},"softness":{},"tone":"{}","reflection":"{}","stochastic":{}"#,
            s.azimuth,
            s.elevation,
            s.temperature,
            s.exposure,
            s.fog,
            s.indirect,
            s.softness,
            label(&TONES, s.tone),
            label(&REFLECTIONS, s.reflection),
            s.stochastic
        );
        let _ = write!(
            text,
            r#","debug":"{}","profile":{},"placements":{:?}}}"#,
            label(&DEBUG, s.debug),
            self.profile,
            self.placement.boxes()
        );
        text
    }
}

fn emit_camera(text: &mut String, workspace: Workspace, subject: Subject, c: Camera) {
    if workspace == Workspace::Material {
        let _ = writeln!(text, "sample {}", subject.name());
    } else {
        let _ = writeln!(text, "workspace {}", workspace.name());
    }
    let [x, y, z] = c.focus.to_array();
    if let Some(angle) = c.preset {
        let name = match angle {
            Angle::ThreeQuarter => "three-quarter",
            Angle::Front => "front",
            Angle::Side => "side",
            Angle::Top => "top",
        };
        let _ = writeln!(text, "view {name}");
    } else {
        let _ = writeln!(
            text,
            "orbit {} {}",
            c.yaw.to_degrees() % 360.,
            c.elevation.to_degrees()
        );
    }
    let _ = writeln!(text, "offset {x} {y} {z}\nzoom {}", c.zoom);
    if c.free {
        text.push_str("free on\n");
    }
}
