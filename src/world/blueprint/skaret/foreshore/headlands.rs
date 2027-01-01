//! A channel follows the joints in the eastern neck. The outer skerries
//! break along the older SE strike, facing the low sun across the sound.
use super::smooth;
use crate::world::blueprint::geology::{Joints, Slab};
use glam::{Vec2, vec2};

const STRIKE: Vec2 = vec2(0.866_025_4, -0.5);
const SHELF: Vec2 = vec2(0.980_581, -0.196_116);
const DIKE: Vec2 = vec2(0.948_683, 0.316_228);
const NORTH: Vec2 = vec2(0.196_116, 0.980_581);
const GULLY: Vec2 = vec2(-0.351_123, 0.936_329);
const DIP: Vec2 = vec2(0.5, 0.866_025_4);

// Interrupted ribs behind the old lots. Village foundations and ramps
// are cut last, so the bare face continues right up to a retaining wall.
const VILLAGE: &[Slab] = &[
    Slab::new(-63., 51., 13.7, 5.3, 10.37, STRIKE),
    Slab::new(-52., 54., 8.7, 4.6, 11.84, DIKE),
    Slab::new(-34., 60., 17.7, 5.7, 14.2, STRIKE),
    Slab::new(-27., 51., 9.9, 3.8, 11.37, SHELF),
    Slab::new(-4., 55.8, 16.7, 6.3, 12.28, DIKE),
    Slab::new(8., 50., 6.3, 3.8, 9.23, STRIKE),
    Slab::new(29., 55.4, 12.9, 5.8, 13.12, SHELF),
    Slab::new(42.4, 52., 8.7, 5.2, 10.45, DIKE),
    Slab::new(62., 53., 13.7, 4.2, 11.49, DIP),
    Slab::new(5., 82., 15., 6.9, 20.86, STRIKE),
    Slab::new(22., 88., 11.4, 5.3, 23.2, STRIKE),
    Slab::new(55., 81., 11.9, 5.4, 20.53, DIKE),
    Slab::new(60., 78., 8.1, 4.7, 17.9, SHELF),
];

const WEST: &[Slab] = &[
    // The daymark is on the highest rib. A split runs behind the slip.
    Slab::new(-119.3, 6.7, 22.7, 15.6, 24.62, NORTH),
    Slab::new(-107.1, 21.3, 19.8, 11.6, 17.73, GULLY),
    Slab::new(-107.5, -1.1, 15.8, 8.5, 16.03, STRIKE),
    Slab::new(-98.83, 7.7, 10.1, 6.7, 11.11, DIP),
    Slab::new(-100.4, 17.3, 11.4, 7.6, 9.79, GULLY),
    Slab::new(-94.49, 17.2, 9.6, 5.2, 6.21, DIP),
    Slab::new(-96.71, 0.39, 9.1, 4.7, 6.13, NORTH),
    Slab::new(-97.73, -8.7, 11.2, 6.5, 3.63, STRIKE),
    Slab::new(-110.5, -11.7, 15.8, 7.3, 7.44, SHELF),
    Slab::new(-104.3, -24.4, 11.6, 6.3, 3.16, STRIKE),
    Slab::new(-98.18, -16.6, 9.2, 5.7, 1.94, STRIKE),
    Slab::new(-125.4, 36.2, 22.6, 12.3, 16.81, GULLY),
    Slab::new(-122.5, -23.6, 21.9, 10.4, 9.69, NORTH),
    Slab::new(-137.3, -48.9, 27.1, 11.7, 14.72, GULLY),
    Slab::new(-126.6, -53.8, 23.8, 9.1, 9.95, NORTH),
    Slab::new(-134.8, -73.8, 15.3, 8.9, 5.26, STRIKE),
    Slab::new(-121.8, -75.3, 13.1, 5.4, 2.43, STRIKE),
];

const EAST: &[Slab] = &[
    // Three courses of granite descend towards the bathing jetty.
    Slab::new(111.9, 1.8, 23.4, 12.1, 22.71, NORTH),
    Slab::new(109.8, -9.1, 16.5, 10.8, 19.75, GULLY),
    Slab::new(112.6, -24.4, 13.2, 8.1, 11.08, NORTH),
    Slab::new(116.8, -11.6, 10.8, 7.9, 18.59, STRIKE),
    Slab::new(115.3, 24.1, 14.7, 9.2, 13.28, DIP),
    Slab::new(103.2, 8.4, 15.7, 8.3, 13.47, DIP),
    Slab::new(102.5, -7.5, 10.3, 6.9, 10.08, NORTH),
    Slab::new(102.6, -16.6, 10.1, 5.7, 6.11, GULLY),
    Slab::new(108.4, -26.4, 12.4, 7.8, 5.23, STRIKE),
    Slab::new(103.7, -1.9, 9.4, 8.2, 4.53, GULLY),
    Slab::new(109.6, -30.4, 14.8, 6.7, 3.94, STRIKE),
    Slab::new(145.5, 3.1, 27.9, 13.3, 31.63, NORTH),
    // A lower ledge at the base of the cliff receives the run-up of
    // incoming waves before the channel narrows beneath the bridge.
    Slab::new(132.31, -20.47, 11., 4.83, 7.94, NORTH),
    Slab::new(144.7, -19.6, 17.4, 11.1, 26.55, DIP),
    Slab::new(153.1, -8.2, 27.3, 9.4, 25.87, GULLY),
    Slab::new(150.7, -32.6, 18.4, 11.5, 17.28, GULLY),
    Slab::new(145.2, -46.5, 13.6, 6.6, 8.93, STRIKE),
    Slab::new(154.7, -47.6, 13.1, 4.9, 4.19, STRIKE),
    Slab::new(150.3, 30.7, 17.8, 8.2, 18.44, STRIKE),
    Slab::new(134.7, 27.5, 17.4, 8.6, 13.09, NORTH),
];

const SOUTH: &[Slab] = &[
    // From the drying sheds the long low shoals overlap, with a second
    // serrated skyline behind them. Leave a channel by the keeper's island.
    Slab::new(-82.6, -94.8, 15.2, 6.7, 5.93, STRIKE),
    Slab::new(-74.1, -94.7, 10.1, 4.2, 3.21, STRIKE),
    Slab::new(-92.4, -92.1, 14.7, 5.1, 2.39, SHELF),
    Slab::new(-67.4, -102.3, 9.8, 4.3, 1.27, SHELF),
    Slab::new(-54.3, -130.2, 16.1, 4.2, 1.43, STRIKE),
    Slab::new(-45.2, -147.6, 23.4, 7.1, 5.12, SHELF),
    Slab::new(-39.8, -160.9, 26.3, 11.4, 8.73, GULLY),
    Slab::new(-26.1, -160.4, 17.4, 8.4, 6.49, GULLY),
    Slab::new(-24.4, -146.7, 16.7, 5.7, 2.74, STRIKE),
    Slab::new(-14.9, -152.4, 10.4, 4.5, 1.32, SHELF),
    Slab::new(14.4, -143.5, 39.9, 10.1, 6.95, SHELF),
    Slab::new(20.8, -155.3, 34.8, 13.2, 11.54, SHELF),
    Slab::new(48.5, -164.6, 25.7, 7.7, 8.27, STRIKE),
    Slab::new(44.6, -147.8, 21.7, 9.4, 4.63, DIKE),
    Slab::new(2.6, -129.3, 13.7, 5.4, 1.92, STRIKE),
    Slab::new(59.4, -152.8, 16.3, 4.9, 2.71, STRIKE),
    Slab::new(82.4, -141.5, 10.2, 6.3, 1.88, STRIKE),
    Slab::new(116.6, -106.5, 25.1, 14.8, 12.97, SHELF),
    Slab::new(103.1, -112.2, 17.4, 9.4, 9.72, STRIKE),
    Slab::new(124.7, -101.4, 18.4, 11.3, 10.47, STRIKE),
    Slab::new(124.4, -119.1, 20.3, 7.8, 7.11, STRIKE),
    Slab::new(148.2, -107.4, 19.4, 10.5, 7.25, STRIKE),
    Slab::new(142.2, -96.5, 13.1, 6.7, 3.39, SHELF),
    Slab::new(123.86, -95.31, 15.71, 6.78, 5.26, STRIKE),
    Slab::new(96.6, -93.8, 13.7, 4.8, 3.13, STRIKE),
    Slab::new(102.1, -126.4, 19.1, 5.1, 3.13, SHELF),
];

const OUTER: &[Slab] = &[
    Slab::new(-163., -147., 61., 29., 17., STRIKE),
    Slab::new(-141., -151., 32., 12., 10., DIKE),
    Slab::new(-196., 32., 71., 27., 22., GULLY),
    Slab::new(-170., 122., 49., 28., 29., DIP),
    Slab::new(-157., 103., 43., 14., 21., STRIKE),
    Slab::new(174., 125., 48., 29., 24., STRIKE),
    Slab::new(206., -73., 39., 17., 13., NORTH),
    Slab::new(157., -205., 74., 27., 22., SHELF),
    Slab::new(-49., 209., 117., 24., 16., SHELF),
];

pub(super) fn surface(x: f32, y: f32, land: f32) -> (f32, f32) {
    let mut joints = Joints::new(x, y, STRIKE);
    let mut z = land;
    let village = smooth((y - 43.) / 6.)
        * (1. - smooth((y - 85.) / 12.))
        * (1. - smooth((x.abs() - 69.) / 11.));
    if village > 0. {
        z = joints.raise(z, 2., VILLAGE);
    }
    if x < -78. && (-94.0..70.).contains(&y) {
        z = joints.raise(z, -5., WEST);
    }
    if x > 86. && (-70.0..62.).contains(&y) {
        z = joints.raise(z, -5., EAST);
    }
    if y < -60. {
        z = joints.raise(z, -5., SOUTH);
    }
    if x.abs() > 99. || y.abs() > 89. {
        z = joints.raise(z, -5., OUTER);
    }
    let relief = smooth((x.abs() - 82.) / 14.)
        .max(0.68 * village)
        .max(0.633 * smooth((y - 81.) / 15.))
        .max(smooth((-y - 59.) / 28.));
    let exposed = smooth((z + 4.9) / 5.) * (0.328 + 0.672 * smooth((z - 0.8) / 10.));
    let mut z = joints.shore(z, relief * exposed, 1.78);
    let mast = (x + 119.).hypot(y - 4.);
    z += (23.65 - z) * (1. - smooth((mast - 3.77) / 5.89));
    let margin = (256. - x.abs().max(y.abs())) / 12.;
    (-5. + (z + 5.) * smooth(margin), joints.seam)
}
