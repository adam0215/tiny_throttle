//! CPU preparation only. The internal 70 FPS budget is 14.29 ms for a complete frame.
use std::hint::black_box;
use std::time::{Duration, Instant};
use tt_flight::{Body, Clock, Control};
use tt_frame::{Bounds, Instance, InstanceId, visible};
use tt_overlay::Overlay;
use tt_workers::Sticks;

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
    let mut prepare = || {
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
    };

    for _ in 0..16 {
        prepare()?;
    }
    let allocations = allocation_counter::measure(|| {
        for _ in 0..60 {
            assert!(prepare().is_ok());
        }
    });
    assert_eq!(allocations.count_total, 0, "frame preparation allocated");

    let mut samples = [Duration::ZERO; 101];
    for sample in &mut samples {
        let start = Instant::now();
        prepare()?;
        *sample = start.elapsed();
    }
    samples.sort_unstable();
    let p95 = samples[95];
    let limit = Duration::from_micros(500);
    println!("10,000 instances, CPU preparation p95 {p95:?}, budget {limit:?}");
    assert!(p95 < limit);
    Ok(())
}
