//! Exercise the two production kernels with one frame of caller-owned storage.
use crate::Result;
use frottle_flight::{Clock, Course, Drone, Input, Quad, STEP, Tune};
use frottle_frame::{Bounds, Cluster, Frustum, Panel, Part};
use std::time::Duration;

pub(super) fn check() -> Result<()> {
    let steps = Clock::default().advance(Duration::from_secs(1) / 60);
    let ticks = steps.len();
    if ticks != 8 || !steps.dropped.is_zero() {
        return Err("unexpected tick count or frame debt".into());
    }
    let course = Course::default();
    let mut quad = Quad::launch(Drone::Freestyle, [4., 0., 2.], 0.);
    let tune = Tune::for_drone(quad.drone());
    let input = Input {
        throttle: tune.throttle_mid,
        axes: [0.; 3],
    };
    for _ in steps {
        quad.step_in(input, &tune, course);
    }
    let position = quad.position_m();
    if quad.elapsed_s() != (8 * STEP).as_secs_f32()
        || !quad.body().is_finite()
        || course.clearance(position, [5., 0., 2.], 0.1) <= 0.
    {
        return Err("invalid motion or swept clearance".into());
    }

    let mut camera = Frustum::new(
        [
            [0., -1., 0., 0.],
            [0., 0., 1., 0.],
            [1.1, 0., 0., -1.1],
            [1., 0., 0., 0.],
        ],
        [0.; 3],
    );
    let panel = Panel::new([8., 0., 0.], [0., 1., 0.], [0., 0., 1.]).ok_or("invalid panel")?;
    camera.cover(&[panel]);
    let parts = [Part {
        bounds: Bounds::around(position, 0.15).ok_or("invalid moving bounds")?,
        detail_m: 2.,
        limit_m: 80.,
        // A quad with two indexed triangles.
        payload: (17u32, [0u16, 1, 2, 2, 3, 0]),
    }];
    let cluster = Cluster::build(&parts).next().ok_or("missing cluster")?;
    let mut draws = [(0, [0; 6]); 1];
    let levels = camera
        .collect_three(&parts, &[cluster], &mut draws, 1.)
        .map_err(|_| "visibility scratch overflow")?;
    let visible: usize = levels.iter().sum();
    let [(id, indices)] = draws;
    let triangles = indices.as_chunks::<3>().0.len();
    if visible != 1 || id != 17 || triangles != 2 {
        return Err("expected a visible two-triangle quad".into());
    }
    println!(
        "{}",
        serde_json::json!({"ok":true, "ticks":ticks, "visible":visible, "triangles":triangles})
    );
    Ok(())
}

#[test]
fn one_frame_moves_the_quad_and_keeps_it_in_front_of_the_panel() -> Result<()> {
    check()
}
