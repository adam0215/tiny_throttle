//! Shared identity for saved launches, rehearsals, Studio and the Metal renderer.
use super::{Paint, Quat, Scene, Vec3, appelbacken, koket, skaret, varvet};
use frottle_flight::{Cell, Course, Fixture, HeightField, Obstacle};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Place {
    #[default]
    Blueprint,
    Varvet,
    Appelbacken,
    Skaret,
    Koket,
}

impl Place {
    pub const ALL: [Self; 5] = [
        Self::Blueprint,
        Self::Varvet,
        Self::Appelbacken,
        Self::Skaret,
        Self::Koket,
    ];

    pub fn shots(self) -> &'static [crate::world::Shot] {
        match self {
            Place::Blueprint => &[
                ("launch", [1., 0.6, 1.35], [13., 0., 2.8], 1.08),
                ("tower", [-4., -7., 22.], [27., -3., 6.], 1.05),
                ("detail", [1.4, 0.62, 0.42], [4., 0.24, 0.09], 0.81),
                ("line", [3.401, 1.286, 0.197], [3.19, 1.396, 0.001], 0.651),
            ],
            Place::Varvet => &[
                ("quay", [-88., -9., 12.], [30., 4., 14.], 1.02),
                ("cargo", [-87.4, 0.18, 8.44], [-90.25, 4.42, 8.954], 0.83),
                ("freight", [-95.2, 2.92, 8.734], [-91.35, 5.61, 8.31], 0.756),
                (
                    "cable",
                    [-82.43, -8.92, 8.48],
                    [-78.79, -10.65, 7.974],
                    0.752,
                ),
                (
                    "tunnel",
                    [-106.58, 34.21, 8.538],
                    [-112.16, 35., 8.21],
                    0.769,
                ),
                ("cabside", [-55., -0.1, 8.902], [-54.12, 4.355, 8.34], 0.891),
                ("dock", [-70., -33., 7.4], [32., -36., 8.], 1.14),
                ("hall", [-29., 20., 11.], [26., 23., 13.], 1.18),
                ("hoist", [-21.39, 27.14, 11.49], [-17., 30., 10.81], 0.779),
                ("stock", [-18.57, 31.84, 9.55], [-11.16, 35.25, 7.77], 0.722),
                ("cranes", [-128., -83., 56.], [0., -13., 9.], 0.87),
                ("slipway", [126., -122., 37.], [22., -23., 10.], 0.81),
                ("inlet", [181., -38., 7.], [134., -32., 7.], 0.94),
                ("tug", [-30.7, -98.1, 5.34], [-45., -81.8, 4.7], 0.814),
                ("boatyard", [-67., -139., 9.], [-101., -109., 4.], 0.86),
                ("berth", [-81., -102.2, 3.81], [-106., -109.3, 4.44], 0.921),
                (
                    "pilot",
                    [-88., -126.97, 3.74],
                    [-96., -117.53, 2.243],
                    0.727,
                ),
                ("truck", [-51.74, -1.66, 8.77], [-54.26, 4.51, 8.23], 0.636),
                ("works", [-167., 48., 29.], [-62., 88., 11.], 0.95),
                ("welding", [-32., 15., 9.], [-11., 6., 10.], 0.99),
                ("threshold", [-56., 18., 7.68], [-38., 25., 10.], 1.12),
                ("bogie", [18.12, -6.73, 8.27], [13.57, -11.71, 8.34], 0.756),
                ("cab", [9.44, -33.76, 49.11], [2.28, -40.05, 49.36], 0.678),
                ("fanlight", [-30., -7.42, 12.32], [-34., 0., 13.41], 0.846),
                (
                    "machinery",
                    [-86.4, -80.41, 25.19],
                    [-93.37, -70.09, 23.31],
                    0.759,
                ),
                ("web", [-2., -29., 54.76], [5.5, -27.1, 53.46], 0.811),
                ("welder", [-26.65, 2.128, 8.54], [-29., 4.2, 7.84], 0.801),
                (
                    "winch",
                    [-85.866, -111.738, 3.43],
                    [-88.31, -109.637, 2.547],
                    0.709,
                ),
                (
                    "joinery",
                    [-111.58, -114.384, 3.34],
                    [-103.663, -115.747, 3.51],
                    0.978,
                ),
                ("skerries", [-45., -227., 6.4], [-34., -175., 4.7], 0.936),
                ("splash", [-103.55, -108.81, 0.62], [-102., -108., 0.], 0.63),
                ("concrete", [-149., 1.65, 7.42], [-148.1, 1.13, 7.], 0.95),
                ("detail", [-70.8, 4.01, 8.12], [-67.83, 5.02, 8.83], 0.9),
                ("primer", [-85.58, 4.24, 8.48], [-85.45, 4.693, 8.47], 0.739),
                (
                    "patch",
                    [-40.58, -4.49, 7.59],
                    [-39.52, -4.36, 7.006],
                    0.811,
                ),
                (
                    "tracks",
                    [-61.97, 19.95, 7.309],
                    [-60.576, 20.263, 7.02],
                    0.816,
                ),
                (
                    "aggregate",
                    [-20.3, 20.837, 7.253],
                    [-20.152, 20.67, 7.],
                    0.72,
                ),
                (
                    "shift",
                    [-31.42, 23.11, 8.38],
                    [-9.56, 27.811, 11.324],
                    0.678,
                ),
                (
                    "running",
                    [-38.94, 15.683, 7.416],
                    [3., 16.3, 12.479],
                    0.827,
                ),
                ("fitters", [-7.9, 3.55, 8.48], [-9.6, 1.39, 7.948], 0.666),
                (
                    "moored",
                    [-61.911, -98.421, 2.742],
                    [-43.115, -81.239, 4.175],
                    0.664,
                ),
                (
                    "waterline",
                    [-34.516, -104.24, 2.411],
                    [-46.33, -81.36, 3.55],
                    0.557,
                ),
                (
                    "shingle",
                    [-75.32, -185.78, 3.04],
                    [-77.88, -189.4, 0.66],
                    0.84,
                ),
                ("gneiss", [-39.5, -219.0, 4.7], [-54.0, -208.0, 3.8], 0.81),
                ("brink", [-46.5, -215.2, 1.3], [-51.6, -211.4, 1.75], 0.87),
                ("cut", [-35.5, -232.0, 7.6], [-37.0, -201.0, 2.7], 0.88),
            ],
            Place::Appelbacken => &[
                ("tractor", [2.55, -12.45, 25.9], [7., -16., 25.27], 0.79),
                ("barn", [-24., 0., 25.7], [15., 0., 27.], 1.04),
                ("orchard", [-132., 54., 40.6], [-75., 54., 37.], 1.0),
                ("woodland", [-138., 55., 44.1], [-191., 59., 37.], 0.91),
                ("fork", [-151., 53.6, 42.39], [-170., 58.86, 43.45], 1.03),
                ("birches", [-181., 73., 43.68], [-201., 81., 44.64], 1.02),
                ("ride", [-213., 55., 42.9], [-235., 48.8, 39.16], 1.04),
                ("oats", [-117., 18., 43.98], [-98., 18., 44.3], 0.91),
                ("underleaf", [2.78, 37.27, 26.86], [1.8, 37.84, 28.87], 1.15),
                ("canopy", [-0.12, 38.32, 28.72], [1.91, 37.96, 28.44], 0.89),
                ("upland", [-351., -287., 71.], [-294., -246., 29.], 0.92),
                ("avenue", [-125., 0., 46.96], [-88., 0., 45.01], 0.95),
                (
                    "bales",
                    [-102.26, -13.27, 44.91],
                    [-99.86, -10.73, 44.11],
                    0.762,
                ),
                (
                    "straw",
                    [-99.054, -9.83, 44.72],
                    [-99.87, -10.37, 44.4],
                    0.893,
                ),
                ("pasture", [-149., -27., 66.], [-80., 16., 40.], 0.94),
                ("willows", [88.9, -23.4, 11.03], [95.9, -5., 11.32], 0.92),
                (
                    "birchshoot",
                    [-97.55, -2.62, 48.91],
                    [-98.45, -3.27, 50.34],
                    1.14,
                ),
                (
                    "willowshoot",
                    [90.32, -10.17, 19.05],
                    [88.68, -11.45, 20.92],
                    1.14,
                ),
                ("trunk", [89.52, -12.1, 13.31], [87.78, -11., 17.04], 1.08),
                (
                    "combe",
                    [-314., -254., 45.829],
                    [-281., -218., 39.712],
                    1.06,
                ),
                ("husk", [-270., -241., 38.662], [-272., -234., 38.273], 0.84),
                ("rows", [-272., -278., 48.931], [-278., -227., 39.584], 0.87),
                (
                    "soil",
                    [-272.1, -248., 38.654],
                    [-271., -242., 39.015],
                    1.13,
                ),
                (
                    "drills",
                    [-284., -282., 85.896],
                    [-283., -242., 41.559],
                    1.12,
                ),
                (
                    "beside",
                    [-338., -232., 50.609],
                    [-288., -243., 42.594],
                    0.77,
                ),
                (
                    "driver",
                    [5.79255, -16.83963, 26.18588],
                    [7.22136, -16.89886, 26.00088],
                    0.821,
                ),
                (
                    "tread",
                    [5.27302, -16.78829, 24.84888],
                    [6.42874, -17.26684, 24.64888],
                    0.851,
                ),
                (
                    "hitch",
                    [10.40862, -18.85823, 25.11488],
                    [7.61232, -17.19766, 25.36688],
                    0.883,
                ),
                (
                    "nose",
                    [4.86205, -12.8952, 25.42688],
                    [6.25783, -14.32598, 25.16488],
                    0.765,
                ),
                (
                    "bicycle",
                    [-9.374, -10.8761, 25.116],
                    [-10.6971, -12.0887, 24.57],
                    0.804,
                ),
                (
                    "bench",
                    [16.877, -28.2281, 25.862],
                    [16.8701, -30.7553, 25.51],
                    0.872,
                ),
                (
                    "vise",
                    [16.9776, -29.37, 25.553],
                    [17.798, -29.9986, 25.155],
                    0.7,
                ),
                (
                    "apples",
                    [-12.7524, 5.8237, 25.669],
                    [-11.6835, 6.483, 25.042],
                    0.784,
                ),
                (
                    "juice",
                    [-10.9944, 4.5995, 25.357],
                    [-9.8972, 5.3225, 25.118],
                    0.745,
                ),
                (
                    "porch",
                    [-7.98, -19.4406, 25.93],
                    [-7.2423, -21.5592, 25.127],
                    0.851,
                ),
                (
                    "laundry",
                    [-20.0185, -38.4685, 25.832],
                    [-19.692, -32.9075, 25.431],
                    0.886,
                ),
                ("fields", [89., -24., 45.], [53., 38., 14.], 0.96),
                ("grass", [-128., 56.5, 40.], [-121., 58.2, 39.37], 1.01),
                ("roots", [-32.58, 8.36, 25.], [-29.6, 10.48, 24.7], 1.09),
                ("circuit", [-62., -90., 21.], [4., -98., 19.], 1.03),
                (
                    "timing",
                    [-27.35, -94.52, 22.71],
                    [-16.41, -102.1, 21.6],
                    0.84,
                ),
                ("yard", [-55., -59., 51.], [6., -6., 26.], 0.94),
                ("stream", [90., -29., 14.5], [98., 5., 12.], 1.04),
                ("house", [-20., -2., 26.], [-10.91, -20.3, 26.75], 0.88),
                (
                    "veranda",
                    [-4.23, -14.52, 26.13],
                    [-8.9, -20.1, 25.97],
                    0.934,
                ),
                (
                    "sash",
                    [-19.77, -19.49, 28.65],
                    [-17.01, -21.53, 28.42],
                    0.747,
                ),
                (
                    "verge",
                    [-23.5, -18.82, 31.28],
                    [-17.7, -23.81, 30.67],
                    0.888,
                ),
                ("hayloft", [-6.4, 1.76, 33.25], [-0.29, -0.65, 33.39], 0.791),
                ("press", [-14.04, 0.9, 25.9], [-10.31, 6.84, 25.4], 0.686),
                ("gate", [-13.12, -7.42, 25.6], [-9.2, -13.33, 25.5], 0.815),
                (
                    "workshop",
                    [18.26, -24.25, 25.56],
                    [19.08, -29.13, 25.46],
                    1.12,
                ),
                ("splash", [94.42, -0.57, 10.77], [96., 0., 10.], 0.63),
                (
                    "asphalt",
                    [-62., -90., 18.49],
                    [-60.91, -89.52, 18.05],
                    0.96,
                ),
                (
                    "needles",
                    [-194., 10., 37.82],
                    [-193.37, 10.37, 37.21],
                    0.94,
                ),
                (
                    "detail",
                    [-31.58, 9.42, 24.49],
                    [-30.12, 10.05, 24.33],
                    0.89,
                ),
                (
                    "litter",
                    [-31.37, 8.83, 24.37],
                    [-30.99, 9.25, 24.016],
                    0.85,
                ),
                ("furrows", [-128., 54., 39.66], [-119., 53.35, 38.35], 0.87),
                (
                    "cleats",
                    [-131.11, 53.5793, 39.41],
                    [-129.33, 53.0893, 39.],
                    0.807,
                ),
                ("brook", [95.0, -12.0, 11.3], [99.9, -10.0, 10.96], 0.94),
                ("wall", [-26.7, 20.23, 25.25], [-29.4, 23.12, 24.53], 0.8),
            ],
            Place::Koket => koket::SHOTS,
            Place::Skaret => &[
                ("pier", [-66., -3., 2.7], [-24., 2., 3.], 0.96),
                (
                    "knap",
                    [-63.68, -1.815, 1.738],
                    [-64.124, -1.143, 1.473],
                    0.70,
                ),
                ("tina", [-70.95, 0.12, 2.095], [-69.62, 0.937, 1.706], 0.81),
                ("ring", [-18.93, 6.99, 3.407], [-20.029, 5.637, 2.867], 0.82),
                (
                    "cockpit",
                    [50.62, -35.63, 2.915],
                    [49.3, -32.84, 1.31],
                    0.94,
                ),
                ("piles", [-48., 0., 0.66], [-23., 0., 0.65], 1.17),
                ("quay", [-68., 6.8, 3.3], [15., 5., 5.], 1.08),
                (
                    "cutter",
                    [-32.91, -21.71, 4.65],
                    [-41.91, -10.57, 2.815],
                    0.663,
                ),
                (
                    "snipa",
                    [-34.83, -14.57, 2.05],
                    [-31.08, -9.64, 0.59],
                    0.744,
                ),
                (
                    "foredeck",
                    [-36.77, -15.217, 2.49],
                    [-40.52, -9.499, 2.07],
                    0.731,
                ),
                (
                    "wheelhouse",
                    [-38.23, -12.50, 2.785],
                    [-40.03, -10.18, 2.477],
                    0.612,
                ),
                ("sail", [62.98, -48.35, 5.926], [52., -32., 4.922], 0.89),
                ("sheds", [-49., -23., 2.15], [-29., -2., 3.4], 0.77),
                ("tide", [-59., -9., 0.15], [-29., -3., 2.25], 0.93),
                ("harbour", [-63., -58., 27.], [0., 12., 6.], 0.88),
                ("floats", [2.78, 23.87, 2.98], [1.73, 22.34, 2.57], 0.784),
                ("boardwalk", [-48., 6.32, 2.69], [-43., 7.63, 1.94], 0.994),
                ("street", [-9., 25., 3.55], [58., 25., 4.], 1.06),
                (
                    "handel",
                    [-2.694, 25.476, 3.825],
                    [0.29, 21.88, 3.864],
                    0.878,
                ),
                ("walk", [-76.2, -14.66, 2.76], [-72.94, -25.94, 1.17], 1.13),
                ("cove", [-102., -42., 11.], [-68., -11., 2.85], 0.85),
                ("sound", [128., -26., 7.], [128., 14., 6.], 1.14),
                ("span", [129.48, -39.6, 16.23], [126., -13., 15.58], 0.973),
                ("islets", [148., -63., 45.], [18., -36., 6.], 0.92),
                ("heather", [26., 66., 12.62], [36., 64., 11.74], 1.02),
                ("chapel", [7.6, 44., 24.], [31., 74., 24.9], 0.987),
                ("pavilion", [49.1, -21.4, 6.39], [40., -2.67, 5.436], 0.831),
                (
                    "terrace",
                    [42.61, -12.87, 3.719],
                    [39.24, -6.27, 3.384],
                    0.819,
                ),
                (
                    "estate",
                    [-28.68, 24.73, 3.39],
                    [-31.93, 20.07, 3.02],
                    0.764,
                ),
                (
                    "cottage",
                    [-63.42, 5.876, 5.227],
                    [-68.402, 13.2, 6.481],
                    1.147,
                ),
                ("cafe", [39.7, -2.047, 3.598], [36.827, 0.139, 3.298], 1.082),
                (
                    "kiosk",
                    [-57.91, 6.412, 4.087],
                    [-60.122, 11.771, 4.262],
                    0.962,
                ),
                (
                    "sundae",
                    [-60.614, 9.713, 3.83],
                    [-60.512, 11.757, 3.593],
                    0.813,
                ),
                (
                    "sauna",
                    [-70.24, -3.641, 3.337],
                    [-76.688, 0., 3.659],
                    0.891,
                ),
                (
                    "baths",
                    [78.819, -40.179, 4.475],
                    [83.384, -27.376, 4.009],
                    0.786,
                ),
                (
                    "boards",
                    [85.124, -35.086, 5.458],
                    [79.589, -29.741, 4.918],
                    0.914,
                ),
                (
                    "slip",
                    [-83.161, -6.113, 3.852],
                    [-88.023, -0.744, 1.656],
                    0.809,
                ),
                (
                    "winch",
                    [-85.881, 3.517, 3.217],
                    [-88.037, 5.157, 2.435],
                    0.774,
                ),
                (
                    "light",
                    [99.15, -127.123, 24.291],
                    [119.276, -108.013, 22.968],
                    0.853,
                ),
                (
                    "lantern",
                    [113.07, -111.67, 30.734],
                    [120.881, -108.119, 28.72],
                    0.81,
                ),
                (
                    "kummel",
                    [-112.56, -6.78, 26.312],
                    [-119., 4., 26.938],
                    0.768,
                ),
                ("splash", [-60.38, -9.83, 0.52], [-59., -9., 0.], 0.63),
                ("sand", [-88., -18., 0.79], [-87.51, -18.54, 0.27], 0.94),
                (
                    "detail",
                    [-19.58, 10.717, 2.426],
                    [-19.47, 10.767, 2.22],
                    0.533,
                ),
                ("cobbles", [-3.15, 25.33, 2.37], [-2.49, 25.24, 2.22], 0.812),
                (
                    "planks",
                    [-67.33, -0.57, 1.546],
                    [-67.2, -0.66, 1.374],
                    0.739,
                ),
                ("salt", [-65.60, -1.93, 0.56], [-66.9, -1.27, 0.418], 0.83),
                ("rock", [-74.55, -13.21, 1.53], [-74.3, -12.1, 0.81], 0.82),
                (
                    "paint",
                    [-52.584, -4.235, 2.06],
                    [-52.14, -3.711, 2.139],
                    0.61,
                ),
                ("stones", [-76.1, -13.7, 1.64], [-73.8, -10.77, 0.67], 0.94),
                ("sedge", [-84.4, -95.7, 5.27], [-82.8, -94.7, 4.79], 0.86),
                ("granite", [-94.5, -110.0, 4.2], [-84.0, -95.0, 2.76], 0.95),
                ("strand", [-90.7, -100.7, 1.2], [-86.5, -96.8, 1.32], 0.91),
                ("crown", [-91.0, -95.0, 5.63], [-83.0, -94.5, 4.34], 0.79),
                ("swell", [-95.0, -106.0, 12.7], [-78.0, -95.0, 1.04], 0.91),
            ],
        }
    }

    pub fn from_id(id: u8) -> Self {
        Self::ALL.get(usize::from(id)).copied().unwrap_or_default()
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| {
            p.slug().eq_ignore_ascii_case(name) || p.name().to_lowercase() == name.to_lowercase()
        })
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Blueprint => "Blueprint",
            Self::Varvet => "Varvet",
            Self::Appelbacken => "Äppelbacken",
            Self::Skaret => "Skäret",
            Self::Koket => "Köket",
        }
    }
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Blueprint => "blueprint",
            Self::Varvet => "varvet",
            Self::Appelbacken => "appelbacken",
            Self::Skaret => "skaret",
            Self::Koket => "koket",
        }
    }
    pub const fn starts(self) -> &'static [[f32; 3]] {
        match self {
            Self::Blueprint => &[[0.; 3], [-11., 23., 0.], [8., -22., 0.]],
            Self::Varvet => &varvet::STARTS,
            Self::Appelbacken => &appelbacken::STARTS,
            Self::Skaret => &skaret::STARTS,
            Self::Koket => &koket::STARTS,
        }
    }

    pub fn valid_start(self, index: u8) -> u8 {
        if usize::from(index) < self.starts().len() {
            index
        } else {
            0
        }
    }

    pub fn launch(self, index: u8) -> [f32; 3] {
        let [x, y, z] = self
            .starts()
            .get(usize::from(self.valid_start(index)))
            .copied()
            .unwrap_or_default();
        [x, y, z + 0.12]
    }

    pub const fn launch_names(self) -> &'static [&'static str] {
        match self {
            Self::Blueprint => &["Runway", "Open decks", "Tower"],
            Self::Varvet => &["Quay", "Assembly hall", "Dry dock", "Container run"],
            Self::Appelbacken => &["Barn", "Orchard", "Circuit", "Woodland", "Mill bridge"],
            Self::Skaret => &["Private pier", "Promenade", "Village"],
            Self::Koket => &["Garden doors", "Dining table", "Island"],
        }
    }

    pub const fn probes(self) -> [[f32; 4]; 6] {
        match self {
            Self::Blueprint => crate::world::PROBES,
            Self::Varvet => varvet::PROBES,
            Self::Appelbacken => appelbacken::PROBES,
            Self::Skaret => skaret::PROBES,
            Self::Koket => koket::PROBES,
        }
    }
    /// Centre, elevation and width of a continuous sun receiver, in metres.
    /// Skäret wraps the promenade into six rows. Its width is one row.
    /// Narrow piers and broken terrain keep their per-fragment shadows.
    pub(in crate::world) fn receiver(self) -> [f32; 4] {
        match self {
            Self::Blueprint => [16., 0., 0., 192.],
            Self::Varvet => [-12., 6., varvet::STARTS[0][2], 192.],
            Self::Skaret => [0., 6.881, skaret::STARTS[1][2], 32.],
            Self::Koket => [0., 0., 0., 10.],
            Self::Appelbacken => [0.; 4],
        }
    }

    pub fn lighting(self) -> crate::world::StudioSettings {
        let mut s = crate::world::StudioSettings {
            place: self,
            ..Default::default()
        };
        (s.azimuth, s.elevation, s.temperature, s.fog, s.exposure) = match self {
            Self::Blueprint => return s,
            Self::Varvet => (318., 14., 4160., 0.51, 1.08),
            Self::Appelbacken => (140., 18., 4400., 0.36, 1.09),
            Self::Skaret => (320., 25., 5100., 0.42, 1.09),
            Self::Koket => (311., 21., 4300., 0.25, 1.29),
        };
        s
    }
    pub(in crate::world) fn sea(self) -> bool {
        matches!(self, Self::Varvet | Self::Skaret)
    }

    pub fn has_water(self) -> bool {
        self.water().is_some()
    }

    pub(in crate::world) fn water(self) -> Option<crate::world::water::Settings> {
        use crate::world::water::Settings;
        match self {
            Self::Blueprint | Self::Koket => None,
            Self::Varvet => Some(Settings {
                level: 0.,
                wind: 0.72,
                drift: [0.02, 0.07],
                wet_deck: Some(7.),
                channel: None,
                body: [0.018, 0.05, 0.063],
            }),
            Self::Skaret => Some(Settings {
                level: 0.,
                wind: 1.,
                drift: [0.048, 0.036],
                wet_deck: None,
                channel: None,
                body: [0.009, 0.065, 0.089],
            }),
            Self::Appelbacken => Some(Settings {
                level: 10.,
                wind: 0.21,
                drift: [0., -0.58],
                wet_deck: None,
                channel: Some(appelbacken::stream),
                body: [0.043, 0.069, 0.035],
            }),
        }
    }

    /// Suspended dust or sea spray, centre / density and local half extents.
    pub(in crate::world) fn airborne(self) -> ([f32; 4], [f32; 3]) {
        match self {
            Self::Blueprint => ([0.; 4], [0.; 3]),
            Self::Koket => ([0., 0., 1.525, 0.091], [4.8, 3.25, 1.525]),
            Self::Varvet => ([8., 20., 20., 0.0155], [48., 20., 13.]),
            Self::Appelbacken => ([12., 0., 30., 0.020], [16., 8., 6.]),
            Self::Skaret => ([0., 0., 0.85, 0.004], [72., 5., 0.82]),
        }
    }

    // The barn's 42 m fade finishes at x = -46. The woodland fade starts
    // at -66, so a single light integral can serve both without a cut.
    pub(in crate::world) fn airborne_at(self, eye: Vec3) -> ([f32; 4], [f32; 3]) {
        if self == Self::Appelbacken && eye.x < -56. {
            ([-219., 54., 42.8, 0.0032], [111., 83., 11.6])
        } else {
            self.airborne()
        }
    }

    pub(in crate::world) const fn pitch(self) -> f32 {
        match self {
            Self::Appelbacken => 2.,
            Self::Varvet => 1.5,
            Self::Blueprint | Self::Skaret | Self::Koket => 1.,
        }
    }

    /// During scene authoring the full height field does not exist yet.
    /// Sample its four surrounding vertices and reuse the flight kernel's
    /// diagonal and clamping, including for props crossing a tile edge.
    pub(in crate::world) fn footing(self, x: f32, y: f32) -> f32 {
        self.ground_triangle(x, y).0
    }

    pub(in crate::world) fn ground_triangle(self, x: f32, y: f32) -> (f32, [f32; 3]) {
        let pitch = self.pitch();
        let half = (Site::GRID / 2) as f32;
        let axis = |v: f32| {
            let at = (v / pitch + half).clamp(0., 2. * half);
            let low = at.floor().min(2. * half - 1.);
            ((low - half) * pitch, (at - low - 0.5) * pitch)
        };
        let (a, u) = axis(x);
        let (b, v) = axis(y);
        let corners = [
            self.ground(a, b),
            self.ground(a + pitch, b),
            self.ground(a, b + pitch),
            self.ground(a + pitch, b + pitch),
        ];
        let patch = HeightField::new(&corners, 2, pitch)
            .unwrap_or_else(|| unreachable!("four authored terrain corners"));
        patch.sample(u, v)
    }

    pub fn ground(self, x: f32, y: f32) -> f32 {
        match self {
            Self::Skaret => skaret::ground(x, y),
            Self::Koket => koket::ground(x, y),
            Self::Appelbacken => appelbacken::ground(x, y),
            Self::Varvet => varvet::ground(x, y),
            Self::Blueprint => 0.,
        }
    }

    pub(in crate::world) fn tracks(self, p: glam::Vec2) -> Option<f32> {
        match self {
            Self::Appelbacken => appelbacken::tracks(p),
            Self::Skaret | Self::Varvet | Self::Blueprint | Self::Koket => None,
        }
    }

    pub(in crate::world) fn ground_normal(self, p: Vec3, normal: Vec3) -> Vec3 {
        // The upward component is recoverable on the heightfield. Reserve
        // the unused ends of SNORM16 for bare ground, leaving ~3 cm at 16 m.
        if self == Self::Appelbacken {
            let track = self.tracks(p.truncate()).map_or(-1., |u| u / 64.);
            normal.with_z(track)
        } else {
            normal
        }
    }

    pub(in crate::world) fn ground_cover(self, p: Vec3, up: f32, runoff: f32) -> (Paint, f32) {
        match self {
            Self::Appelbacken => {
                let (tint, litter, grain) = appelbacken::planting(p.x, p.y);
                (tint, if grain > litter { -grain } else { litter })
            }
            Self::Skaret => {
                let [r, g, b, grass] = skaret::biome(p.x, p.y);
                let sand = skaret::beach(p.z, up, runoff, grass);
                let tint = Vec3::new(r, g, b).lerp(Vec3::new(0.73, 0.648, 0.509), sand);
                (tint.extend(grass).into(), sand)
            }
            Self::Blueprint | Self::Varvet | Self::Koket => (self.biome(p.x, p.y), 0.),
        }
    }

    pub(in crate::world) fn planting(self, p: glam::Vec2) -> (Paint, f32, f32) {
        match self {
            Self::Appelbacken => appelbacken::planting(p.x, p.y),
            Self::Skaret | Self::Varvet | Self::Blueprint | Self::Koket => {
                (self.biome(p.x, p.y), 0., 0.)
            }
        }
    }

    pub fn biome(self, x: f32, y: f32) -> Paint {
        match self {
            Self::Appelbacken => appelbacken::biome(x, y),
            Self::Skaret => skaret::biome(x, y),
            Self::Koket => koket::biome(x, y),
            Self::Varvet => varvet::biome(x, y),
            Self::Blueprint => [0.; 4],
        }
    }
}

impl Scene {
    pub(in crate::world) fn at(place: Place) -> Self {
        let mut scene = Self {
            place,
            ..Self::default()
        };
        match place {
            Place::Blueprint => return Self::new(),
            Place::Varvet => varvet::build(&mut scene),
            Place::Appelbacken => appelbacken::build(&mut scene),
            Place::Skaret => skaret::build(&mut scene),
            Place::Koket => koket::build(&mut scene),
        }
        scene
    }

    /// Apply one site transform to structure, fittings and all contact shapes.
    /// Use the building's footing or a hinge in the pier as the pivot.
    pub(in crate::world::blueprint) fn group(
        &mut self,
        pivot: Vec3,
        offset: Vec3,
        yaw: f32,
        build: impl FnOnce(&mut Scene),
    ) {
        let q = Quat::from_rotation_z(yaw);
        let point = |p: Vec3| pivot + offset + q * (p - pivot);
        let mut group = Self {
            place: self.place,
            ..Self::default()
        };
        build(&mut group);
        for mut part in group.batch.surfaces() {
            part.center = point(part.center);
            part.rotation = (q * part.rotation).normalize();
            self.batch.add(part);
        }
        for b in group.obstacles {
            let lo = Vec3::from_array(b.min);
            let hi = Vec3::from_array(b.max);
            self.fixture(point((lo + hi) * 0.5), hi - lo, q, false);
        }
        for f in group.fixtures {
            let (origin, size, r, round) = f.pose();
            self.fixture(
                point(origin.into()),
                size.into(),
                (q * Quat::from_array(r)).normalize(),
                round,
            );
        }
    }

    pub(in crate::world::blueprint) fn obb(&mut self, c: Vec3, size: Vec3, q: Quat, paint: Paint) {
        self.fixture(c, size, q, false);
        self.batch.oriented(c, size, q, paint);
    }
    pub(in crate::world::blueprint) fn pillar(
        &mut self,
        c: Vec3,
        size: Vec3,
        q: Quat,
        paint: Paint,
    ) {
        self.fixture(c, size, q, true);
        self.batch.cylinder(c, size, q, paint);
    }
    /// The branch and its contacts share a tapered axis. Sink the cuts
    /// into adjoining limbs so bends stay joined from the underside.
    pub(in crate::world::blueprint) fn limb(
        &mut self,
        a: Vec3,
        b: Vec3,
        diameter: f32,
        paint: Paint,
    ) {
        let (center, size, q) = self.limb_contact(a, b, diameter);
        self.batch.bough(center, size, q, paint);
    }

    // Thin offshoots can bow away from the core without changing its
    // contact volume or closing a gap in an established flight line.
    pub(in crate::world::blueprint) fn limb_contact(
        &mut self,
        a: Vec3,
        b: Vec3,
        diameter: f32,
    ) -> (Vec3, Vec3, Quat) {
        let dir = b - a;
        let center = (a + b) * 0.5;
        let size = Vec3::splat(diameter).with_z(dir.length() + diameter * 0.197);
        let q = Quat::from_rotation_arc(Vec3::Z, dir.normalize());
        if size.x > 0.483 {
            for (shift, scale) in [(-0.25, 0.805), (0.25, 0.642)] {
                let c = center + q * Vec3::Z * shift * size.z;
                let part = (size * scale).with_z(size.z * 0.5);
                self.fixture(c, part, q, true);
            }
        } else {
            self.fixture(center, (size * 0.771).with_z(size.z), q, true);
        }
        (center, size, q)
    }

    pub(in crate::world::blueprint) fn fixture(
        &mut self,
        c: Vec3,
        size: Vec3,
        q: Quat,
        cylinder: bool,
    ) {
        let Some(fixture) = Fixture::new(c.into(), size.into(), q.into(), cylinder) else {
            unreachable!("invalid authored collider {c} {size} {q}")
        };
        self.fixtures.push(fixture);
    }
}

#[derive(Default)]
pub(in crate::world) struct Site {
    pub shore: crate::world::water::Shore,
    pub fleet: crate::world::mesh::mooring::Fleet,
    pub parts: Vec<Fixture>,
    canopies: Vec<frottle_flight::Canopy>,
    cells: Vec<Cell>,
    pub heights: Vec<f32>,
    pub pitch: f32,
    pub place: Place,
}

impl Site {
    pub(in crate::world) const GRID: usize = 513;
    pub(in crate::world) fn build(scene: &Scene) -> Self {
        let mut parts = scene.fixtures.clone();
        let place = scene.place;
        if place != Place::Blueprint {
            for b in &scene.obstacles {
                let (lo, hi) = (Vec3::from_array(b.min), Vec3::from_array(b.max));
                if let Some(f) = Fixture::new(
                    ((lo + hi) * 0.5).into(),
                    (hi - lo).into(),
                    Quat::IDENTITY.into(),
                    false,
                ) {
                    parts.push(f);
                }
            }
        }
        assign_materials(scene, &mut parts);
        let fleet = if place == Place::Skaret {
            crate::world::mesh::mooring::collect(&scene.batch, &mut parts)
        } else {
            Default::default()
        };
        parts.sort_unstable_by_key(|f| {
            let b = f.bounds();
            let [x, y, z] = ((Vec3::from_array(b.min) + Vec3::from_array(b.max)) / 16.)
                .floor()
                .as_ivec3()
                .to_array();
            (x, y, z)
        });
        let cells = Cell::partition(&parts).collect();
        let pitch = place.pitch();
        let heights = if place == Place::Blueprint {
            Vec::new()
        } else {
            use rayon::prelude::*;

            let metres = |i: usize| (i as f32 - (Self::GRID / 2) as f32) * pitch;
            (0..Self::GRID * Self::GRID)
                .into_par_iter()
                .with_min_len(Self::GRID * 4)
                .map(|i| place.ground(metres(i % Self::GRID), metres(i / Self::GRID)))
                .collect()
        };
        let mut site = Self {
            canopies: scene.batch.canopies().collect(),
            shore: Default::default(),
            fleet,
            parts,
            cells,
            heights,
            pitch,
            place,
        };
        site.shore = crate::world::water::Shore::build(&site);
        site
    }

    pub(in crate::world) fn course<'a>(&'a self, boxes: &'a [Obstacle]) -> Course<'a> {
        Course {
            boxes: if self.place == Place::Blueprint {
                boxes
            } else {
                &[]
            },
            canopies: &self.canopies,
            parts: &self.parts,
            cells: &self.cells,
            terrain: HeightField::new(&self.heights, Self::GRID, self.pitch),
            water: self.place.water().and_then(|s| {
                frottle_flight::WaterField::new(&self.shore.cells, Self::GRID, self.pitch, s.level)
                    .map(|w| {
                        self.shore
                            .harbour
                            .apply(w.with_chop(self.place.sea()))
                            .with_moorings(&self.fleet.planes)
                    })
            }),
            sea: self.place.sea(),
        }
    }
}

#[cfg(test)]
#[path = "places/tests.rs"]
mod tests;

// Join the collision proxies to their visible finish once, after group
// transforms and Studio edits. Only index colliders, never decorative trim.
fn assign_materials(scene: &Scene, parts: &mut [Fixture]) {
    use frottle_flight::ContactMaterial;
    use std::collections::HashMap;
    let key = |center: Vec3, size: Vec3| {
        let mm = |v: Vec3| (v * 1000.).round().as_ivec3();
        (mm(center), mm(size))
    };
    let mut lookup = HashMap::with_capacity(parts.len());
    for part in parts {
        let (center, size, _, _) = part.pose();
        lookup.insert(key(center.into(), size.into()), part);
    }
    for surface in scene.batch.surfaces() {
        let material = match surface.paint[3] {
            3. | 5. | 10. | 19. => ContactMaterial::Metal,
            17. | 26. => ContactMaterial::Wood,
            15. | 29. => ContactMaterial::Glass,
            7. | 22. | 27. => ContactMaterial::Soft,
            _ => continue,
        };
        if let Some(part) = lookup.get_mut(&key(surface.center, surface.size)) {
            **part = part.with_material(material);
        }
    }
}
