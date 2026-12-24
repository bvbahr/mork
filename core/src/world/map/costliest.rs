//! The costliest squares a search found: what the reference machine is timed on and the tests hold under
//! the caps, and the maps they are of (task/map-squares).

use super::{
    Centre, Country, Crossroads, LoneKinds, MAX_LONE_DENSITY, MAX_LONE_SIDE, Map, PlaceKind, Places, Road, Spacing,
    Start, WayCosts,
};
use super::{Counts, Square};

/// The countries the maps here are made of: five as a game has them, then three more, each the fifth's land
/// at a home of its own, so that a map may have as many as load.
const COUNTRIES: [Land; 8] = [
    ([96, 104], 0, [10, 10, 2, 0], 77, 200, [166, 90, 0]),
    ([154, 104], 24, [26, 30, 7, 1], 115, 120, [145, 35, 0]),
    ([84, 200], -4, [8, 14, 20, 3], 190, 50, [69, 6, 0]),
    ([152, 192], 32, [26, 34, 16, 3], 230, 60, [83, 7, 0]),
    ([212, 128], 190, [150, 96, 24, 3], 230, 20, [30, 0, 0]),
    ([40, 40], 190, [150, 96, 24, 3], 230, 20, [30, 0, 0]),
    ([220, 40], 190, [150, 96, 24, 3], 230, 20, [30, 0, 0]),
    ([40, 220], 190, [150, 96, 24, 3], 230, 20, [30, 0, 0]),
];
/// A country's home, base, octaves, push, how settled it is and its odds of the kinds of place.
type Land = ([i64; 2], i64, [i64; 4], i64, i64, [u16; 3]);
/// The homes of the copies of a map's only country.
const COPIES: [[i64; 2]; 7] = [[40, 40], [220, 40], [40, 220], [220, 220], [128, 40], [128, 220], [40, 128]];

/// What a map here differs by from the plain one: three kinds of place in five countries, the last kind each
/// region's centre, roads of three kinds with tunnels, and a lone building of the largest size wanted on
/// every plot that content can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Content {
    /// Which of the countries it has. An only one stands as often as countries load, each time at a home of
    /// its own: the land is the same, and a spot's country costs what it does at the most.
    pub countries: &'static [usize],
    /// Every octave of every country, in percent.
    pub relief: i64,
    pub blend: i64,
    /// Every road's cut, rise, tunnel and half width, where one is given for all.
    pub cut: Option<i64>,
    pub rise: Option<i64>,
    pub tunnel: Option<i64>,
    pub half_width: Option<i64>,
    pub spacing: [i64; 2],
    pub way: WayCosts,
}

impl Content {
    pub const PLAIN: Self = Self {
        countries: &[0, 1, 2, 3, 4],
        relief: 100,
        blend: 28,
        cut: None,
        rise: None,
        tunnel: None,
        half_width: None,
        spacing: [900, 1000],
        way: WayCosts { steep: 160, across: 6, turn: 24, lean: 400, wild: 1020, climb: 8 },
    };

    pub fn map(&self) -> Map {
        let mut map = plain();
        map.countries = self
            .countries
            .iter()
            .map(|&i| {
                let mut country = country(COUNTRIES[i]);
                country.octaves = country.octaves.map(|octave| octave * self.relief / 100);
                country.lone = vec![1];
                country
            })
            .collect();
        if let [only] = &map.countries[..] {
            let only = only.clone();
            map.countries.extend(COPIES.map(|home| Country { home, ..only.clone() }));
        }
        map.blend = self.blend;
        for road in &mut map.roads {
            road.cut = self.cut.unwrap_or(road.cut);
            road.rise = self.rise.unwrap_or(road.rise);
            road.tunnel = self.tunnel.unwrap_or(road.tunnel);
            road.half_width = self.half_width.unwrap_or(road.half_width);
        }
        let places = map.places.as_mut().expect("the plain map has places");
        [places.spacing.least, places.spacing.more] = self.spacing;
        map.way = Some(self.way);
        // A start names a country, which a map need not have.
        map.start = map.start.filter(|start| start.country < map.countries.len());
        map.lone = Some(LoneKinds { density: MAX_LONE_DENSITY, sides: vec![[MAX_LONE_SIDE; 2]] });
        map
    }
}

/// One square the search kept, and what it took: the rows of DESIGN.md's two tables of work, the lands'
/// first. The places' row counts places, each 25 lands.
#[derive(Clone, Copy, Debug)]
pub struct Case {
    pub content: Content,
    pub seed: u64,
    pub square: Square,
    pub rows: [u32; ROWS],
}

pub const ROWS: usize = 15;

impl Case {
    /// The lands the square took.
    #[must_use]
    pub const fn lands(&self) -> u32 {
        let [places, ways, cuts, walls, covers, lone, ..] = self.rows;
        25 * places + ways + cuts + walls + covers + lone
    }
}

impl Counts {
    /// The counts in the order of `Case::rows`.
    #[must_use]
    pub const fn rows(&self) -> [u32; ROWS] {
        [
            self.places,
            self.way_lands,
            self.cut_lands,
            self.wall_lands,
            self.cover_lands,
            self.lone_lands,
            self.nodes_shaped,
            self.nodes_looked,
            self.search_steps,
            self.links_looked,
            self.link_tests,
            self.reserve_tests,
            self.heights_held,
            self.third_places,
            self.main_road_work,
        ]
    }
}

/// The fifth country everywhere, and then with no price on a climb's steepness, so that ways go straight
/// at the hills.
const MOUNTAINS: Content = Content { countries: &[4], ..Content::PLAIN };
const STRAIGHT: Content = Content { way: WayCosts { steep: 0, ..Content::PLAIN.way }, ..MOUNTAINS };
const CUT_54: Content = Content { cut: Some(54), ..STRAIGHT };
const CUT_44: Content = Content { cut: Some(44), ..STRAIGHT };
const CUT_36: Content = Content { cut: Some(36), ..STRAIGHT };
const HALF_6: Content = Content { half_width: Some(6), ..STRAIGHT };
const HALF_4: Content = Content { half_width: Some(4), ..STRAIGHT };
const TAME: Content = Content { way: WayCosts { wild: 0, ..STRAIGHT.way }, ..STRAIGHT };
const CLIMBING: Content = Content { way: WayCosts { climb: 200, ..STRAIGHT.way }, ..STRAIGHT };
const TURNING: Content = Content { way: WayCosts { turn: 500, ..STRAIGHT.way }, ..STRAIGHT };
const CUT_AND_STEEP: Content = Content { way: WayCosts { steep: 40, ..MOUNTAINS.way }, cut: Some(44), ..MOUNTAINS };
const CLIMBING_ONLY: Content = Content { way: WayCosts { climb: 200, ..MOUNTAINS.way }, ..MOUNTAINS };
const HILLS: Content = Content { countries: &[1], ..Content::PLAIN };

const fn case(content: Content, seed: u64, square: Square, rows: [u32; ROWS]) -> Case {
    Case { content, seed, square, rows }
}

/// The costliest squares found, over nine maps and then maps made costlier one key at a time, each map with
/// 1600 squares of each of eight seeds, all worked out in full. First the 24 with the most lands, costliest
/// first. Then, for each of the eight other rows whose worst came nearest its cap, the worst square in it that
/// was not yet kept: places, lone lands, main road work, third places, cut lands, way lands, nodes shaped and
/// search steps.
pub const CASES: [Case; 32] = [
    case(
        CUT_54,
        1,
        [138, 129],
        [344, 3510, 3327, 778, 10875, 5712, 16332, 12550, 33338, 30057, 24915, 2811, 3443, 35764, 24972],
    ),
    case(
        CUT_54,
        7,
        [100, 122],
        [343, 4500, 4089, 638, 8497, 5689, 13930, 9640, 46332, 25793, 21755, 1366, 2538, 35298, 26827],
    ),
    case(
        TAME,
        5,
        [127, 117],
        [341, 4566, 3741, 490, 8648, 5950, 14342, 9918, 46451, 19032, 15239, 1264, 894, 36162, 27454],
    ),
    case(
        CLIMBING,
        5,
        [127, 117],
        [341, 4566, 3741, 456, 8648, 5950, 14342, 9918, 46451, 17791, 14152, 1179, 788, 35665, 27269],
    ),
    case(
        CUT_54,
        5,
        [127, 117],
        [340, 4566, 3741, 586, 8630, 5770, 14144, 9939, 46584, 22639, 18219, 1533, 1708, 36335, 27696],
    ),
    case(
        CUT_44,
        1,
        [138, 129],
        [344, 3510, 3327, 710, 8968, 6465, 15178, 10383, 33338, 27096, 22381, 2575, 2446, 35764, 24972],
    ),
    case(
        CUT_36,
        1,
        [113, 123],
        [373, 3765, 3342, 446, 8666, 5938, 14348, 10175, 38615, 16166, 14113, 930, 2764, 40057, 30313],
    ),
    case(
        CUT_36,
        4,
        [116, 128],
        [318, 4929, 4455, 654, 7257, 6111, 13113, 8466, 51493, 23777, 20779, 973, 3116, 32717, 26227],
    ),
    case(
        HALF_4,
        4,
        [115, 128],
        [318, 4038, 3819, 496, 8582, 6445, 14771, 10102, 40800, 18357, 16078, 840, 2985, 32347, 26227],
    ),
    case(
        CUT_44,
        2,
        [111, 133],
        [346, 2940, 2820, 454, 10023, 6403, 16170, 11509, 28015, 19219, 15746, 853, 2884, 35828, 26599],
    ),
    case(
        HALF_6,
        5,
        [127, 117],
        [340, 4566, 3741, 654, 7731, 5950, 13425, 8858, 46584, 25257, 20343, 1716, 1016, 36335, 27696],
    ),
    case(
        HALF_6,
        4,
        [116, 128],
        [318, 4929, 4455, 596, 7517, 5679, 12941, 8766, 51493, 21725, 19017, 891, 2817, 32717, 26227],
    ),
    case(
        CUT_44,
        5,
        [127, 117],
        [340, 4566, 3741, 622, 7723, 5893, 13360, 8887, 46584, 24075, 19342, 1625, 1382, 36335, 27696],
    ),
    case(
        HALF_6,
        4,
        [103, 120],
        [368, 4368, 4023, 450, 6347, 6655, 12746, 7407, 44744, 17050, 14716, 1133, 1277, 40444, 29794],
    ),
    case(
        CUT_44,
        1,
        [109, 125],
        [335, 3336, 2856, 698, 9677, 6100, 15521, 11104, 33188, 26450, 21684, 1678, 2216, 33799, 24349],
    ),
    case(
        CUT_36,
        5,
        [127, 117],
        [340, 4566, 3741, 638, 7591, 5950, 13285, 8760, 46584, 24678, 19842, 1669, 1140, 36335, 27696],
    ),
    case(
        CUT_36,
        4,
        [115, 128],
        [318, 4038, 3819, 634, 8543, 5965, 14252, 9976, 40800, 23449, 20351, 1060, 3684, 32347, 26227],
    ),
    case(
        CUT_AND_STEEP,
        5,
        [127, 117],
        [340, 4566, 3741, 488, 7729, 5830, 13303, 8891, 46584, 18906, 15036, 1276, 1556, 36335, 27696],
    ),
    case(
        CUT_44,
        4,
        [134, 108],
        [345, 3303, 3072, 680, 9268, 5860, 14872, 10771, 33466, 24838, 21449, 2040, 2191, 36170, 28282],
    ),
    case(
        CUT_36,
        1,
        [138, 129],
        [344, 3510, 3327, 724, 8131, 6465, 14341, 9428, 33338, 27658, 22812, 2629, 2188, 35764, 24972],
    ),
    case(
        TURNING,
        5,
        [127, 117],
        [340, 4566, 3741, 552, 7437, 5950, 13131, 8536, 46584, 21493, 17121, 1423, 842, 36335, 27696],
    ),
    case(
        TAME,
        8,
        [128, 110],
        [351, 3666, 3342, 466, 7942, 6550, 14236, 9253, 36882, 16908, 14803, 867, 1405, 35247, 26518],
    ),
    case(
        HALF_4,
        4,
        [103, 120],
        [368, 4368, 4023, 460, 5989, 6655, 12388, 7075, 44744, 17477, 15088, 1160, 1361, 40444, 29794],
    ),
    case(
        CLIMBING,
        8,
        [128, 110],
        [348, 3666, 3342, 466, 7942, 6550, 14236, 9253, 36882, 16908, 14803, 867, 1405, 34283, 24766],
    ),
    // The rows' own.
    case(
        CLIMBING,
        4,
        [100, 127],
        [396, 2478, 2502, 124, 1511, 6346, 7601, 1741, 23541, 4866, 3872, 248, 1102, 43139, 30096],
    ),
    case(Content::PLAIN, 7, [102, 127], [224, 744, 822, 0, 0, 8274, 8019, 0, 5886, 0, 0, 0, 274, 18519, 12049]),
    case(
        Content { countries: &[4, 3], ..Content::PLAIN },
        4,
        [131, 135],
        [386, 1371, 1344, 24, 408, 6601, 6753, 488, 13425, 964, 844, 74, 386, 41778, 33444],
    ),
    case(
        CLIMBING_ONLY,
        4,
        [100, 127],
        [396, 2478, 2502, 30, 364, 6256, 6364, 418, 23541, 1245, 930, 60, 1292, 43139, 30096],
    ),
    case(
        Content { countries: &[4, 1], ..Content::PLAIN },
        2,
        [106, 114],
        [240, 5895, 5208, 0, 0, 5332, 5076, 0, 61713, 0, 0, 0, 1736, 21928, 14543],
    ),
    case(HILLS, 4, [128, 127], [329, 5457, 4803, 0, 0, 5641, 5385, 0, 56894, 0, 0, 0, 1601, 34740, 27367]),
    case(
        HALF_6,
        4,
        [133, 114],
        [217, 3369, 3054, 542, 9100, 6634, 15478, 10532, 34127, 20295, 17586, 1261, 1197, 19416, 8911],
    ),
    case(
        Content { relief: 200, ..HILLS },
        4,
        [128, 127],
        [329, 5457, 4803, 0, 0, 5185, 4929, 0, 56894, 0, 0, 0, 2259, 34923, 27429],
    ),
];

fn country((home, base, octaves, push, settled, odds): Land) -> Country {
    Country { home, base, octaves, push, settled, odds: odds.to_vec(), lone: Vec::new() }
}

/// The plain map, without lone buildings.
pub(super) fn plain() -> Map {
    let kind = |level_radius, rank, asks| PlaceKind { level_radius, rank, asks: Some(asks) };
    let road = |half_width, rise, surface| Road { half_width, rise, cut: 32, tunnel: 500, surface };
    Map {
        countries: COUNTRIES[..5].iter().copied().map(country).collect(),
        blend: Content::PLAIN.blend,
        start: Some(Start { country: 0, calm: 1024, fade: 6144 }),
        places: Some(Places {
            kinds: vec![kind(48, 1, 2), kind(112, 2, 1), kind(256, 3, 1)],
            crossroads: Crossroads { level_radius: 16, asks: Some(2) },
            spacing: Spacing { least: 900, more: 1000, stretch: 12 },
            centre: Some(Centre { kind: 2, joined_by: Some(0) }),
        }),
        roads: vec![road(7, 9, 1), road(5, 14, 1), road(4, 22, 2)],
        way: Some(Content::PLAIN.way),
        lone: None,
    }
}
