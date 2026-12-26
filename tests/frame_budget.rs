//! CPU preparation only. The internal 70 FPS budget is 14.29 ms for a complete frame.
use frottle_flight::{
    Body, Canopy, Clock, Control, Course, Input, MAX_STEPS, Obstacle, Quad, Tune,
};
use frottle_frame::{Bounds, Instance, InstanceId, visible};
use frottle_overlay::Overlay;
use frottle_workers::Sticks;
use std::hint::black_box;
use std::time::{Duration, Instant};

#[test]
#[ignore = "scripts/check measures optimized code"]
fn prepare_ten_thousand_instances() -> Result<(), &'static str> {
    let view = Bounds::new([-10.; 3], [10.; 3]).ok_or("bad view")?;
    let scene = (0_u16..10_000)
        .map(|n| {
            let x = f32::from(n % 100) - 50.;
            Ok(Instance {
                id: InstanceId(u32::from(n)),
                bounds: Bounds::new([x; 3], [x + 1.; 3]).ok_or("bad bounds")?,
            })
        })
        .collect::<Result<Vec<_>, &'static str>>()?;
    let mut scratch = vec![InstanceId::default(); scene.len()];
    let sticks = Sticks::default();
    let mut clock = Clock::default();
    let menu = Overlay::Hidden;
    let mut body = Body::new([0.; 3], [0.; 3]).ok_or("spawn")?;
    let input = Control::new(0.25, [60., 10., 0.]).ok_or("input")?;
    measure("10,000 instances, CPU preparation", || {
        black_box(sticks.latest());
        for _ in clock.advance(black_box(Duration::from_millis(17))) {
            body.step(black_box(input));
            black_box(body);
        }
        assert_eq!(menu.draw(|| ()), None);
        let ids = visible(black_box(view), black_box(&scene), black_box(&mut scratch))
            .map_err(|_| "scratch overflow")?;
        assert_eq!(black_box(ids).len(), 2200);
        Ok::<_, &'static str>(())
    })
}

#[test]
#[ignore = "scripts/check measures optimized code"]
fn fly_a_full_catch_up_batch() -> Result<(), &'static str> {
    // Include a glancing contact, a descent through the wake and a nonzero
    // rate command. Replay the same active flight instead of timing a wreck.
    let scene: Vec<_> = (0_u16..128)
        .map(|column| {
            let x = 2. * f32::from(column);
            Obstacle {
                min: [x, -2., 0.],
                max: [x + 1., 2., 40.],
            }
        })
        .collect();
    let body = Body::new([-0.15, 0., 30.], [1., 0., -35.]).ok_or("spawn")?;
    let initial = Quad::from_body(body);
    let tune = Tune::default();
    let input = Input {
        throttle: 0.4,
        axes: [0.2, 0.1, -0.08],
    };

    measure("Quad, 128 solids, maximum catch-up batch", || {
        let mut quad = black_box(initial);
        let mut peak = 0_f32;
        for _ in 0..MAX_STEPS {
            quad.step(black_box(input), black_box(&tune), black_box(&scene));
            peak = peak.max(quad.impact_mps());
        }
        assert!(peak > 0.9 && !quad.crashed());
        black_box(quad);
        Ok(())
    })
}

#[test]
#[ignore = "scripts/check measures optimized code"]
fn fly_through_a_windy_forest() -> Result<(), &'static str> {
    let crowns = (0..4096_u16)
        .map(|id| {
            let x = f32::from(id / 64) * 4. - 128.;
            let y = f32::from(id % 64) * 4. - 128.;
            Canopy::new([x, y, 10.], [3., 4., 5.], [0., 0., 0., 1.], 0.18).ok_or("crown")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let course = Course {
        canopies: &crowns,
        ..Course::default()
    };
    let body = Body::new([1., 0., 10.], [30., 0., 0.]).ok_or("spawn")?;
    let mut initial = Quad::from_body(body);
    initial.set_wind([8., 0., 0.]);
    let input = Input {
        throttle: 1.,
        axes: [0., 0.1, 0.],
    };
    let tune = Tune::default();
    measure(
        "Quad, 4096 crowns, gusts and rotor wakes, maximum catch-up batch",
        || {
            let mut quad = black_box(initial);
            for _ in 0..MAX_STEPS {
                quad.step_in(black_box(input), black_box(&tune), black_box(course));
            }
            assert!((0. ..7.).contains(&quad.wind_mps()[0]));
            assert!(quad.rotor_loss()[2] > 0.);
            black_box(quad);
            Ok(())
        },
    )
}

fn measure(
    label: &str,
    mut prepare: impl FnMut() -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    for _ in 0..16 {
        prepare()?;
    }
    let allocations = allocation_counter::measure(|| {
        for _ in 0..60 {
            assert!(prepare().is_ok());
        }
    });
    assert_eq!(allocations.count_total, 0, "{label} allocated");

    let mut samples = [Duration::ZERO; 101];
    for sample in &mut samples {
        let start = Instant::now();
        prepare()?;
        *sample = start.elapsed();
    }
    samples.sort_unstable();
    let p95 = samples[95];
    let limit = Duration::from_micros(500);
    println!(
        "{label} p95 {p95:?}, budget {limit:?}, allocations {}",
        allocations.count_total
    );
    assert!(p95 < limit);
    Ok(())
}

#[test]
#[ignore = "scripts/check measures optimized code"]
fn compact_three_scenery_levels() -> Result<(), &'static str> {
    use frottle_frame::{Cluster, Frustum, Part};
    // Interleaved bands exercise the in-place middle swaps and the far
    // tail. The 68-byte payload matches an instanced scenery record.
    let camera = Frustum::new(
        [
            [0., -1., 0., 0.],
            [0., 0., 1., 0.],
            [0., 0., 0., 0.01],
            [1., 0., 0., 0.],
        ],
        [0.; 3],
    );
    let parts = (0_u16..10_000)
        .map(|id| {
            let x = f32::from(id % 4) * 10. + 5.;
            Ok(Part {
                bounds: Bounds::around([x, 0., 0.], 0.5).ok_or("bounds")?,
                detail_m: 10.,
                limit_m: 30.,
                payload: [u32::from(id); 17],
            })
        })
        .collect::<Result<Vec<_>, &'static str>>()?;
    let clusters: Vec<_> = Cluster::build(&parts).collect();
    let mut scratch = vec![[0; 17]; parts.len()];
    measure("10,000 scenery instances, three LODs", || {
        let counts = camera
            .collect_three(black_box(&parts), &clusters, black_box(&mut scratch), 2.)
            .map_err(|_| "instance overflow")?;
        assert_eq!(counts, [2500; 3]);
        Ok(())
    })?;
    let mut seen = vec![false; parts.len()];
    for (band, group) in scratch.as_chunks::<2500>().0.iter().take(3).enumerate() {
        for &[id, ..] in group {
            assert_eq!(id as usize % 4, band);
            let slot = seen.get_mut(id as usize).ok_or("invalid instance")?;
            assert!(!*slot);
            *slot = true;
        }
    }
    Ok(())
}
