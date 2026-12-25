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
            ["drone", id] => {
                let drone = Drone::from_id(id).ok_or("Unknown aircraft")?;
                self.switch(Workspace::Model, self.sample);
                self.select_drone(drone);
            }
            ["world", name] => {
                let place = Place::named(name)
                    .ok_or("Expected blueprint, varvet, appelbacken, skaret or koket")?;
                self.set_world(place);
                if self.subject() != Subject::World {
                    self.switch(Workspace::World, self.sample);
                }
            }
            ["shot", name] => {
                let shots = self.settings.place.shots();
                let &view = shots
                    .iter()
                    .find(|s| s.0.eq_ignore_ascii_case(name))
                    .ok_or_else(|| {
                        format!(
                            "Expected one of {}",
                            shots.iter().map(|s| s.0).collect::<Vec<_>>().join(", ")
                        )
                    })?;
                self.shot(view);
            }
            ["launch", index] => {
                let slot = index
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1))
                    .ok_or("Expected a positive launch point number")?;
                self.go_to_start(slot)?;
            }
            ["tour", run @ ("on" | "off")] => self.play(toggle(run)?),
            ["tour", seconds] => {
                self.stop_tour();
                self.seek(number(seconds, 0., environments::LENGTH)?);
            }
            ["time", seconds] => {
                self.stop_tour();
                self.time = number(seconds, 0., 86400.)?;
            }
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
                self.preset(match *angle {
                    "three-quarter" => Angle::ThreeQuarter,
                    "front" => Angle::Front,
                    "side" => Angle::Side,
                    "top" => Angle::Top,
                    _ => return Err(HELP.into()),
                });
            }
            ["orbit", a, e] => {
                self.stop_tour();
                self.camera.preset = None;
                self.camera.yaw = yaw(a)?;
                self.camera.elevation = pitch(e)?;
                self.camera.free = false;
            }
            ["offset", x, y, z] => {
                self.camera.focus = Vec3::new(meters(x)?, meters(y)?, meters(z)?)
            }
            ["fly", x, y, z, a, e] => {
                self.stop_tour();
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
            ["scene", name] => {
                self.set_world(Place::named(name).ok_or("Unknown backdrop")?);
                self.blueprint = true;
            }
            ["rpm", speed] => Slider::set(self, "Speed", speed)?,
            ["diameter", mm] => Slider::set(self, "Diameter", mm)?,
            ["phase", degrees] => {
                self.phase = number(degrees, 0., 360.)?.to_radians();
                self.rpm = 0.;
            }
            ["material", "authored"] => self.authored(),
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
            ["set", name, v] => {
                let previous = self.placement;
                Slider::set(self, name, v)?;
                if previous != self.placement {
                    self.history.remember(&previous);
                }
            }
            ["bloom", value] => self.settings.bloom = f32::from(toggle(value)?),
            ["probe", "reset"] => {
                if let Some((value, default)) = self
                    .probes
                    .get_mut(self.probe)
                    .zip(self.settings.place.probes().get(self.probe))
                {
                    *value = *default;
                }
            }
            ["probes", value] => self.editing_probes = toggle(value)?,
            ["probe", slot, values @ ..] => {
                self.probe = slot
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1))
                    .filter(|&n| n < self.probes.len())
                    .ok_or("Expected a probe number from 1 to 6")?;
                match values {
                    [] => (),
                    [x, y, z, r] => {
                        for (name, value) in [
                            ("Probe-X", x),
                            ("Probe-Y", y),
                            ("Probe-Z", z),
                            ("Radius", r),
                        ] {
                            Slider::set(self, name, value)?;
                        }
                    }
                    _ => return Err("Expected probe INDEX [X Y Z RADIUS]".into()),
                }
            }
            ["sun", a, e] => {
                Slider::set(self, "Azimuth", a)?;
                Slider::set(self, "Elevation", e)?;
            }
            ["tone", name] => self.settings.tone = index(name, &TONES)?,
            ["reflection", name] => self.settings.reflection = index(name, &REFLECTIONS)?,
            ["stochastic", v] => self.settings.stochastic = toggle(v)?,
            ["palette", name] => {
                self.placement.palette = editor::kind(name).ok_or("Unknown module")?
            }
            ["place", args @ ..] => {
                let values = if let [name, tail @ ..] = args
                    && let Some(kind) = editor::kind(name)
                {
                    self.placement.palette = kind;
                    tail
                } else {
                    args
                };
                self.placement.add(&mut self.history, 0., 0.)?;
                let fields = ["X", "Y", "Z", "Width", "Depth", "Height", "Yaw"];
                if !matches!(values.len(), 2 | 3 | 6 | 7) {
                    return Err("Expected place [NAME] X Y [Z [W D H [YAW]]]".into());
                }
                for (field, v) in fields.into_iter().zip(values) {
                    Slider::set(self, field, v)?;
                }
                if values.len() == 2
                    && let Some(obj) = self.placement.selected_mut()
                {
                    let [x, y, z, _, _, _] = &mut obj.bounds;
                    *z += self.settings.place.ground(*x, *y).max(0.);
                }
            }
            ["select", slot] => {
                let index = slot
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1))
                    .ok_or("Expected an object number starting at 1")?;
                self.placement.select(index)?;
            }
            ["focus"] => self.focus_block()?,
            ["undo"] => self.history.undo(&mut self.placement),
            ["delete"] => self.placement.remove(&mut self.history),
            ["clear"] => {
                while !self.placement.objects().is_empty() {
                    self.placement.remove(&mut self.history);
                }
            }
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
        let mut text = String::from("reset\n");
        // Bookmarks can refer to a different environment. Replay them first
        // so their cameras cannot overwrite each world's working view.
        for (slot, saved) in ["a", "b"].into_iter().zip(self.saved) {
            if let Some(saved) = saved {
                let _ = writeln!(text, "world {}", saved.place.slug());
                emit_camera(&mut text, saved.workspace, saved.subject, saved.camera);
                let _ = writeln!(text, "bookmark save {slot}");
            }
        }
        for draft in self.drafts.iter().flatten().copied() {
            draft.emit(&mut text);
        }
        self.snapshot().emit(&mut text);
        let _ = writeln!(
            text,
            "drone {}\nscene {}\ndiameter {}\nphase {}\nrpm {}\nprobes {}\nprofile {}",
            self.drone.id(),
            self.scene(),
            self.diameter,
            self.phase.to_degrees(),
            self.rpm,
            on(self.editing_probes),
            on(self.profile)
        );
        emit_camera(&mut text, self.workspace, self.subject(), self.camera);
        if self.settings.roughness < 0. {
            text.push_str("material authored\n");
        }
        text.push_str("bake quick\n");
        text
    }

    fn scene(&self) -> &'static str {
        if self.blueprint {
            self.settings.place.slug()
        } else {
            "studio"
        }
    }

    pub(crate) fn state(&self, revision: u64) -> String {
        let c = self.camera;
        let scene = self.scene();
        let s = self.settings;
        let mut text = format!(
            r#"{{"model":"{}","revision":{revision},"scene":"{scene}","yaw":{:.3},"elevation":{:.3},"zoom":{:.3},"rpm":{},"diameter_mm":{},"phase":{:.3}"#,
            self.drone.id(),
            c.yaw.to_degrees(),
            c.elevation.to_degrees(),
            c.zoom,
            self.rpm,
            self.diameter,
            self.phase.to_degrees()
        );
        let _ = write!(
            text,
            r#","world":"{}","launch":{},"launch_name":"{}","time":{},"playing":{}"#,
            s.place.slug(),
            self.launch + 1,
            self.launch_title(),
            self.time,
            self.playing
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
            r#","debug":"{}","profile":{},"bloom":{},"probe":{},"probes":{:?},"palette":"{}","selected":{},"placements":["#,
            label(&DEBUG, s.debug),
            self.profile,
            s.bloom,
            self.probe + 1,
            self.probes,
            editor::preset(self.placement.palette).0,
            if self.placement.objects().is_empty() {
                0
            } else {
                self.placement.selected + 1
            },
        );
        for (i, obj) in self.placement.objects().iter().enumerate() {
            if i != 0 {
                text.push(',');
            }
            let _ = write!(
                text,
                r#"{{"kind":"{}","bounds":{:?},"yaw":{}}}"#,
                editor::preset(obj.kind).0,
                obj.bounds,
                obj.yaw
            );
        }
        text.push_str("]}");
        text
    }
}

impl environments::Draft {
    fn emit(self, text: &mut String) {
        let s = self.settings;
        let _ = writeln!(
            text,
            "world {}\nlaunch {}\ntime {}",
            s.place.slug(),
            self.launch + 1,
            self.time
        );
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
            ("bloom", s.bloom),
            ("exposure", s.exposure),
        ] {
            let _ = writeln!(text, "set {field} {value}");
        }
        let _ = writeln!(
            text,
            "sun {} {}\ntone {}\nreflection {}\nstochastic {}\ndebug {}",
            s.azimuth,
            s.elevation,
            label(&TONES, s.tone),
            label(&REFLECTIONS, s.reflection),
            on(s.stochastic),
            label(&DEBUG, s.debug),
        );
        for (i, [x, y, z, r]) in self.probes.into_iter().enumerate() {
            let _ = writeln!(text, "probe {} {x} {y} {z} {r}", i + 1);
        }
        let _ = writeln!(text, "probe {}", self.probe + 1);
        for obj in self.placement.objects() {
            let [x, y, z, w, d, h] = obj.bounds;
            let _ = writeln!(
                text,
                "place {} {x} {y} {z} {w} {d} {h} {}",
                editor::preset(obj.kind).0,
                obj.yaw
            );
        }
        let _ = writeln!(text, "palette {}", editor::preset(self.placement.palette).0);
        if !self.placement.objects().is_empty() {
            let _ = writeln!(text, "select {}", self.placement.selected + 1);
        }
        emit_camera(text, Workspace::World, Subject::World, self.camera);
        if s.roughness < 0. {
            text.push_str("material authored\n");
        }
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
