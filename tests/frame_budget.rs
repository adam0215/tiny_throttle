//! CPU preparation only. The internal 70 FPS budget is 14.29 ms for a complete frame.
use frottle_flight::{Body, Clock, Control, Input, MAX_STEPS, Obstacle, Quad, Tune};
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
