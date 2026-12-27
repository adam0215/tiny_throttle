use super::*;

use crate::world::mesh::{
    asset,
    mooring::{BUOY_SIZE, PAINTER_DIAMETER, STEM},
};

/// The source meshes place the waterline at local Z=0. Account for the
/// compiler centring each mesh, then scale about its waterline.
fn launch(s: &mut Scene, at: Site, model: usize, draft: f32, scale: f32, color: Paint) {
    let Some(boat) = asset::CATALOG.get(model) else {
        unreachable!("registered boat")
    };
    let size = Vec3::from_array(boat.pack.size) * scale;
    let center = at.origin + Vec3::Z * (size.z * 0.5 - draft * scale);
    // Boards follow the keel. The upperworks keep their vertical finish.
    let [r, g, b, _] = color;
    asset::variant(s, model, center, size, at.yaw, Some([r, g, b, 17.]));
}

pub(super) fn tender(s: &mut Scene, at: Site, length: f32, color: Paint) {
    launch(s, at, asset::SNIPA_ID, 0.31, length / 4.5, color);
}

/// Register the painter at the actual deck fitting. The boats float at the
/// common datum even where a carpenter has shimmed an individual platform.
pub(super) fn alongside(s: &mut Scene, serial: u16, edge: Site, raised: f32) {
    let (offset, gap, yaw, len, color) = match serial {
        2 => (2.55, 3.93, 1.82, 4.395, WOOD),
        3 => (0.193, 3.48, 1.74, 4.187, tint(SNOW, 0.81)),
        4 => (-2.32, 3.75, 1.24, 3.907, PINE),
        13 => (-1.88, 3.76, 1.724, 4.762, BLUE),
        _ => return,
    };
    let boat = edge.shifted(vec3(offset, -gap, -edge.origin.z - raised), yaw);
    tender(s, boat, len, color);
    let stem = boat.at(STEM * (len / 4.5));
    let tie = edge.at(vec3(offset * 0.5, 0.21, 0.09));
    cleat(s, edge.shifted(vec3(offset * 0.5, 0.21, 0.), 0.));
    let slack = (stem + tie) * 0.5 - Vec3::Z * 0.164;
    let rope = Site::new(Vec3::ZERO, 0.);
    rope.rod(s, stem, slack, PAINTER_DIAMETER, TAR);
    rope.rod(s, slack, tie, PAINTER_DIAMETER, TAR);
}

pub(super) fn mooring(s: &mut Scene) {
    launch(
        s,
        Site::new(vec3(-41.64, -10.279, 0.), 0.104),
        asset::FISKARE_ID,
        1.135,
        1.,
        PINE,
    );
    launch(
        s,
        Site::new(vec3(17., -10.113, 0.), PI + 0.08),
        asset::FISKARE_ID,
        1.135,
        0.864,
        BLUE,
    );
    for (x, y, angle, color) in [
        (-67., -3.137, 0.19, OCHRE),
        (-49.461, -12.254, 1.43, RED),
        (-17.237, -7.452, -0.172, BLUE),
        (53., -7.44, 0.226, LIME),
        (74.538, -21.075, 0.15, SNOW),
        (130., -87.5, -0.386, RED),
    ] {
        let at = Site::new(vec3(x, y, 0.), angle);
        tender(s, at, 4.43 + 0.29 * (x * 0.473).cos(), color);
    }
    for (x, y, yaw) in [
        (52., -32., 0.313),
        (-20., -66., -0.174),
        (23., -114., 0.243),
        (110., -81., -0.66),
    ] {
        launch(
            s,
            Site::new(vec3(x, y, 0.), yaw),
            asset::SEGLARE_ID,
            1.176,
            0.925 + 0.105 * (y * 0.36).sin(),
            LIME,
        );
    }
    for (x, y) in [
        (-52., -23.),
        (-20., -15.),
        (31., -19.),
        (65., -43.),
        (-88., -63.),
        (-94., -79.),
        (74., -134.),
    ] {
        let at = Site::new(vec3(x, y, 0.), 0.);
        s.batch.sphere(at.origin, BUOY_SIZE, BUOY);
        at.rod(s, Vec3::Z * 0.29, Vec3::Z * 1.751, 0.086, SNOW);
        at.rod(s, Vec3::Z * 1.487, Vec3::Z * 1.94, 0.266, RED);
    }
}
