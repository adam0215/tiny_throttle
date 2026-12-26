//! CPU-only stereo proof of the benchmark flight or an isolated gallery ambience.
//! The live session sends exactly these mixer updates to its speaker callback.
use super::{Error, SAMPLES, STEP, WARMUP, flight_session, fly, locations};
use crate::{session::acoustics::Acoustics, world::TestSite};
use frottle_workers::{AudioMix, write_audio};

// Hear the garden doors from the launch pad, hover, punch up for five
// frames, then settle back onto the parquet and let the room ring out.
fn whoop() -> Result<(Vec<AudioMix>, f32), Error> {
    use crate::{
        controls::{A, Buttons},
        menu::Settings,
        session::Session,
        world::Place,
    };
    use frottle_flight::Drone;
    let site = TestSite::for_place(Place::Koket);
    let course = site.course();
    let mut settings = Settings::default();
    settings.choose(Drone::Whoop);
    settings.launch(Place::Koket, 0);
    let mut session = Session::new(settings);
    let mut updates = Vec::new();
    let mut peak = 0_f32;
    for frame in 0..350 {
        let mut buttons = Buttons::default();
        match frame {
            0 => buttons.pressed = A,
            1..36 | 292.. => {}
            105..110 => buttons.input.throttle = 1.,
            _ => {
                let target = match frame {
                    ..105 => 0.52,
                    105..210 => 1.65,
                    _ => 0.10,
                };
                let error = target - session.quad.position_m()[2];
                let climb = session.quad.velocity_mps()[2];
                buttons.input.throttle =
                    (settings.profile().throttle_mid + 0.24 * error - 0.137 * climb).clamp(0., 0.8);
            }
        }
        session.update(STEP, buttons, None, course);
        if session.quad.crashed() {
            return Err(format!("Whoop interrupted at frame {frame}").into());
        }
        peak = session.quad.rpm().into_iter().fold(peak, f32::max);
        session.view(16. / 9., course, STEP.as_secs_f32());
        updates.push(session.audio_mix());
    }
    updates.extend([AudioMix::default(); 5]);
    Ok((updates, peak))
}

// Use the actual 500 Hz wake, negative thrust power and session envelopes.
// Three independent takes separate the motors, prop wash and hard braking.
fn airflow() -> Result<(Vec<AudioMix>, [[f32; 2]; 3]), Error> {
    use crate::{
        controls::{A, Buttons},
        menu::Settings,
        session::Session,
    };
    use frottle_flight::{Body, Course, Freestyle, Quad};
    let mut updates = Vec::new();
    let mut peaks = [[0_f32; 2]; 3];
    for (peak, (velocity, throttle)) in peaks.iter_mut().zip([
        ([0., 0., 1.], 0.62),
        ([0., 0., -8.], Freestyle::HOVER_STICK),
        ([14., 0., -24.], 0.92),
    ]) {
        let mut session = Session::new(Settings::default());
        let course = Course::default();
        session.update(
            STEP,
            Buttons {
                pressed: A,
                ..Buttons::default()
            },
            None,
            course,
        );
        session.quad =
            Quad::from_body(Body::new([0., 0., 120.], velocity).ok_or("Invalid approach")?);
        for frame in 0..133 {
            let mut buttons = Buttons::default();
            if frame > 0 {
                buttons.input.throttle = if frame < 60 {
                    throttle
                } else {
                    Freestyle::HOVER_STICK
                };
            }
            session.update(STEP, buttons, None, course);
            for (p, value) in peak
                .iter_mut()
                .zip(session.airflow().ok_or("Flight paused")?)
            {
                *p = p.max(value);
            }
            updates.push(session.audio_mix());
        }
        updates.extend([AudioMix::default(); 14]);
    }
    Ok((updates, peaks))
}

// Cross the plate shop portal at x = -40 m halfway through. Repeat
// identical throttle changes so only the acoustic response differs.
fn doorway() -> Vec<AudioMix> {
    let place = crate::world::Place::Varvet;
    let site = TestSite::for_place(place);
    let mut listener = Acoustics::default();
    (0..420)
        .map(|i| {
            let t = i as f32 * STEP.as_secs_f32();
            let x = -10. - t * 10.;
            let mut view = locations::camera(("gate", [x, 20., 11.], [x - 1., 20., 11.], 1.), t);
            view.body = glam::Mat4::from_translation(view.eye);
            let field = listener.listen(&view, site.course(), place, true, 0., 0.);
            let phase = i % 210;
            let load = match phase {
                29..=51 | 103..=128 => 0.63,
                175..=201 => 0.91,
                _ => 0.08,
            };
            let rpm = [1., 1.014, 0.98, 1.034].map(|s| (2800. + load * 14500.) * s);
            AudioMix::new(rpm, 0.38, 0., false, [0.; 2])
                .with_dynamics(10., [load; 4])
                .with_field(field)
        })
        .collect()
}

// The same glancing landing and hard impact on three surfaces. Let the
// actual solver determine the sliding interval and cut power on impact.
fn contacts() -> Result<Vec<AudioMix>, Error> {
    use crate::{
        controls::{A, Buttons},
        menu::Settings,
        session::Session,
    };
    use frottle_flight::{Body, ContactMaterial, Course, Fixture, Quad};
    let mut updates = Vec::new();
    for finish in [
        ContactMaterial::Hard,
        ContactMaterial::Wood,
        ContactMaterial::Metal,
    ] {
        let floor = Fixture::new(
            [0., 0., 1.],
            [80., 20., 2.],
            glam::Quat::IDENTITY.into(),
            false,
        )
        .ok_or("floor")?
        .with_material(finish);
        let course = Course {
            parts: &[floor],
            ..Course::default()
        };
        for (height, velocity) in [(2.13, [6., 0., -0.65]), (3.65, [0., 0., -8.])] {
            let mut session = Session::new(Settings::default());
            session.update(
                STEP,
                Buttons {
                    pressed: A,
                    ..Buttons::default()
                },
                None,
                course,
            );
            session.quad =
                Quad::from_body(Body::new([0., 0., height], velocity).ok_or("approach")?);
            for _ in 0..79 {
                session.update(STEP, Buttons::default(), None, course);
                updates.push(session.audio_mix());
            }
            updates.extend([AudioMix::default(); 9]);
        }
    }
    Ok(updates)
}

fn rotor_mix(line: &str) -> Result<AudioMix, Error> {
    let mut fields = line.split_whitespace();
    let mut rpm = [0_f32; 4];
    for value in &mut rpm {
        *value = fields.next().ok_or("Missing rotor speed")?.parse()?;
        if !(0.0..=120_000.0).contains(value) {
            return Err("Invalid rotor speed".into());
        }
    }
    if fields.next().is_some() {
        return Err("Expected four rotor speeds".into());
    }
    let load = rpm.map(|r| (r / 25000.).min(1.).powi(2));
    Ok(if rpm == [0.; 4] {
        AudioMix::default()
    } else {
        AudioMix::new(rpm, 0.38, 0., false, [0.; 2]).with_dynamics(0., load)
    })
}

pub(crate) fn run() -> Result<(), Error> {
    let place = locations::selected()?;
    let mut args = std::env::args().skip(2);
    let take = args.next();
    if args.next().is_some() {
        return Err("Use --listen [SHOT|whoop|airflow|doorway|contacts|trailer]".into());
    }
    if take.as_deref() == Some("trailer") {
        // One row per 10 ms of the edit, including silent exterior shots.
        let updates = super::trailer::rows(std::io::stdin().lock()).map(|line| {
            rotor_mix(&line?).map_err(|error| {
                std::io::Error::new(std::io::ErrorKind::InvalidData, error.to_string())
            })
        });
        frottle_workers::write_audio_stream(
            "target/trailer/fpv.wav",
            updates,
            std::time::Duration::from_millis(10),
        )?;
        return Ok(());
    }
    if take.as_deref() == Some("whoop") {
        let (updates, rpm) = whoop()?;
        let path = "target/whoop.wav";
        let report = write_audio(path, &updates, STEP)?;
        println!(
            "{path} · 48 kHz stereo · peak {:.5} · {rpm:.0} rpm",
            report.peak
        );
        return Ok(());
    }
    if let Some(name @ ("doorway" | "contacts")) = take.as_deref() {
        let updates = if name == "doorway" {
            doorway()
        } else {
            contacts()?
        };
        let path = format!("target/{name}.wav");
        let report = write_audio(&path, &updates, STEP)?;
        println!("{path} · 48 kHz stereo · peak {:.5}", report.peak);
        return Ok(());
    }
    if take.as_deref() == Some("airflow") {
        let (updates, peaks) = airflow()?;
        let path = "target/airflow.wav";
        let report = write_audio(path, &updates, STEP)?;
        println!(
            "{path} · 48 kHz stereo · peak {:.5} · [wash, brake] {peaks:.3?}",
            report.peak
        );
        return Ok(());
    }
    let point = take.map(|name| locations::shot(place, &name)).transpose()?;
    let site = TestSite::for_place(place);
    let splash = point.and_then(|shot| crate::world::Splash::rehearsal(shot, site.course()));
    let mut session = flight_session(place);
    let mut listener = Acoustics::default();
    let mut updates = Vec::with_capacity(WARMUP + SAMPLES + 5);
    for frame in 0..WARMUP + SAMPLES {
        let mix = if let Some(point) = point {
            let mut view = locations::camera(point, frame as f32 * STEP.as_secs_f32());
            let hit = splash.and_then(|event| {
                let prev = frame.saturating_sub(1) as f32 * STEP.as_secs_f32();
                event.strike(prev, view.time)
            });
            let mut impact = 0.;
            if let Some((origin, speed)) = hit {
                view.body = glam::Mat4::from_translation(origin);
                impact = speed;
            }
            let field = listener.listen(
                &view,
                site.course(),
                place,
                false,
                session.settings.ambience,
                impact,
            );
            AudioMix::default().with_field(field)
        } else {
            fly(&mut session, frame, site.course())?;
            session.view(16. / 9., site.course(), STEP.as_secs_f32());
            session.audio_mix()
        };
        updates.push(mix);
    }
    updates.extend([AudioMix::default(); 5]);
    let take = point.map_or("flight", |v| v.0);
    let path = format!("target/{}-{take}.wav", place.slug());
    let report = write_audio(&path, &updates, STEP)?;
    let [l, r] = report.rms;
    println!(
        "{path} · 48 kHz stereo · {} samples · peak {:.5} · RMS {l:.5} L {r:.5} R",
        report.frames, report.peak
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Place;
    use frottle_workers::Ambient;

    #[test]
    fn whoop_climb_reaches_the_high_blade_passage_register() -> Result<(), Error> {
        let (_, rpm) = whoop()?;
        assert!(rpm > 60_000. && rpm <= frottle_flight::Drone::Whoop.max_rpm());
        Ok(())
    }

    #[test]
    fn listen_exercises_distinct_physical_airflow_cues() -> Result<(), Error> {
        let (_, peaks @ [climb, wake, stop]) = airflow()?;
        assert_eq!(climb, [0.; 2]);
        assert!(wake[0] > 0.9 && wake[1] < 0.6, "{peaks:?}");
        assert!(stop[0] < 0.6 && stop[1] > 0.9, "{peaks:?}");
        Ok(())
    }

    #[test]
    fn deployed_soundscapes_follow_the_baked_courses_without_hot_path_allocations()
    -> Result<(), Error> {
        use Ambient::{Lap, Rigging, Shore, Stream, Thrush};
        for (place, checks) in [
            (Place::Skaret, [("piles", Lap), ("sound", Shore)]),
            (
                Place::Appelbacken,
                [("orchard", Thrush), ("stream", Stream)],
            ),
            (Place::Varvet, [("hall", Rigging), ("tug", Rigging)]),
            (
                Place::Koket,
                [("island", Ambient::Fridge), ("garden", Thrush)],
            ),
        ] {
            let site = TestSite::for_place(place);
            for (name, voice) in checks {
                let mut listener = Acoustics::default();
                let mut peak = 0_f32;
                let &shot = place
                    .shots()
                    .iter()
                    .find(|shot| shot.0 == name)
                    .ok_or("Missing acoustic test point")?;
                let usage = allocation_counter::measure(|| {
                    for i in 0..60 {
                        let view = locations::camera(shot, i as f32 * 0.067);
                        let field = listener.listen(&view, site.course(), place, true, 1., 0.);
                        let [l, r] = field.level(voice);
                        peak = peak.max(l.max(r));
                    }
                });
                assert_eq!(usage.count_total, 0);
                assert!(peak > 0.005, "{place:?} {name} lost {voice:?}");
            }
        }
        Ok(())
    }

    #[test]
    fn exposed_water_breaks_in_short_bursts_without_a_flying_quad() {
        let place = Place::Skaret;
        let site = TestSite::for_place(place);
        let mut listener = Acoustics::default();
        let mut count = 0;
        for i in 0..500 {
            let view = locations::camera(
                ("crest", [-25., -67., 1.], [-20., -65., 1.], 1.),
                i as f32 * 0.05,
            );
            let field = listener.listen(&view, site.course(), place, false, 0.25, 0.);
            count += usize::from(field.level(Ambient::Splash) != [0.; 2]);
        }
        assert!(
            (1..150).contains(&count),
            "splash audible for {count} of 500 samples"
        );
    }
}
