//! The costliest squares a search found: what the reference machine is timed on and the tests hold under
//! the caps, and the maps they are of (task/map-squares).

use std::sync::Arc;

use super::{
    Centre, Country, Crossroads, LoneKinds, MAX_LONE_DENSITY, MAX_LONE_SIDE, Map, PlaceKind, Places, Road, Spacing,
    Start, WayCosts,
};
use super::{Counts, Square};
use crate::world::buildings::CompiledLibrary;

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
        map.buildings =
            Arc::new(CompiledLibrary::from_box_plans(&[("m:big", MAX_LONE_SIDE as i32, MAX_LONE_SIDE as i32)]));
        map.lone = Some(LoneKinds { density: MAX_LONE_DENSITY, plans: vec![0] });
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
const ACROSS: Content = Content { way: WayCosts { across: 1000, ..STRAIGHT.way }, ..STRAIGHT };

const fn case(content: Content, seed: u64, square: Square, rows: [u32; ROWS]) -> Case {
    Case { content, seed, square, rows }
}

/// The costliest squares found, over nine maps and then maps made costlier one key at a time, each map with
/// 1600 squares of each of eight seeds, all worked out in full. Of the squares that search kept, these took
/// the reference machine longest, the slowest first.
pub const CASES: [Case; 32] = [
    case(
        CUT_54,
        1,
        [138, 129],
        [344, 3510, 3327, 752, 6298, 5868, 11911, 7248, 33338, 2307, 38, 784, 3170, 35574, 24972],
    ),
    case(
        CUT_54,
        6,
        [109, 122],
        [280, 3699, 3246, 1024, 5923, 5782, 11449, 6872, 37146, 2814, 26, 1074, 2763, 27714, 18061],
    ),
    case(
        CUT_54,
        4,
        [137, 117],
        [217, 4227, 3678, 856, 6833, 5875, 12452, 7950, 44582, 2346, 37, 882, 3503, 18496, 12889],
    ),
    case(
        CUT_54,
        7,
        [100, 122],
        [342, 4500, 4089, 638, 8497, 5689, 13930, 9640, 46332, 1930, 28, 1088, 2538, 35120, 26827],
    ),
    case(
        CUT_44,
        2,
        [111, 133],
        [343, 2940, 2820, 454, 10023, 6403, 16170, 11509, 28015, 1671, 75, 68, 2884, 34921, 26599],
    ),
    case(
        CUT_44,
        4,
        [137, 117],
        [217, 4227, 3678, 766, 9503, 5968, 15215, 11066, 44582, 2189, 37, 863, 2840, 18496, 12889],
    ),
    case(
        CUT_44,
        4,
        [134, 108],
        [345, 3303, 3072, 680, 9268, 5860, 14872, 10771, 33466, 1938, 53, 1188, 2191, 36170, 28282],
    ),
    case(
        CUT_44,
        1,
        [138, 129],
        [344, 3510, 3327, 710, 8968, 6465, 15178, 10383, 33338, 2097, 28, 718, 2446, 35574, 24972],
    ),
    case(
        Content { way: WayCosts { across: 1000, ..MOUNTAINS.way }, cut: Some(44), ..MOUNTAINS },
        5,
        [102, 114],
        [312, 3906, 3621, 1226, 7652, 5665, 13061, 8964, 38258, 2967, 24, 1046, 3181, 30428, 20931],
    ),
    case(
        CUT_44,
        1,
        [109, 125],
        [331, 3336, 2856, 698, 9677, 6100, 15521, 11104, 33188, 1836, 14, 787, 2216, 32672, 24349],
    ),
    case(
        CUT_54,
        8,
        [111, 113],
        [341, 3402, 3174, 832, 8350, 5716, 13810, 9667, 33707, 2415, 31, 662, 3328, 36057, 27729],
    ),
    case(
        CUT_36,
        4,
        [115, 128],
        [318, 4038, 3819, 634, 8543, 5965, 14252, 9976, 40800, 1903, 14, 439, 3684, 32347, 26227],
    ),
    case(
        CUT_54,
        5,
        [127, 117],
        [339, 4566, 3741, 586, 8630, 5770, 14144, 9939, 46584, 1675, 5, 811, 1708, 35953, 27696],
    ),
    case(
        TURNING,
        5,
        [102, 114],
        [312, 3906, 3621, 1238, 7494, 6397, 13635, 8817, 38258, 3004, 19, 1057, 2904, 30428, 20931],
    ),
    case(
        Content { cut: Some(54), ..MOUNTAINS },
        2,
        [134, 118],
        [279, 3270, 3072, 688, 8918, 6255, 14918, 10070, 32527, 1708, 34, 659, 1798, 27194, 18156],
    ),
    case(
        Content { cut: Some(48), ..MOUNTAINS },
        2,
        [134, 118],
        [279, 3270, 3072, 688, 8920, 5619, 14284, 10092, 32527, 1708, 33, 659, 2785, 27194, 18156],
    ),
    case(
        CUT_36,
        1,
        [113, 123],
        [373, 3765, 3342, 446, 8666, 5938, 14348, 10175, 38615, 1332, 19, 540, 2764, 39854, 30313],
    ),
    case(
        CUT_36,
        5,
        [102, 114],
        [312, 3906, 3621, 1290, 7189, 6073, 13006, 8449, 38258, 3152, 33, 1110, 2862, 30428, 20931],
    ),
    case(
        CUT_44,
        6,
        [109, 122],
        [280, 3699, 3246, 896, 8573, 6049, 14366, 10030, 37146, 2496, 36, 899, 2859, 27714, 18061],
    ),
    case(
        ACROSS,
        5,
        [102, 114],
        [312, 3906, 3621, 1226, 7367, 6397, 13508, 8656, 38258, 2930, 19, 1045, 2840, 30428, 20931],
    ),
    case(
        CUT_54,
        8,
        [118, 100],
        [312, 3996, 3606, 930, 7928, 5527, 13199, 9150, 41803, 2702, 45, 1056, 3135, 30623, 22541],
    ),
    case(
        HALF_6,
        2,
        [101, 115],
        [233, 3138, 2772, 1104, 8838, 6346, 14928, 10110, 30014, 3089, 31, 1205, 1982, 20659, 13876],
    ),
    case(
        HALF_4,
        4,
        [115, 128],
        [318, 4038, 3819, 496, 8582, 6445, 14771, 10102, 40800, 1516, 4, 329, 2985, 32347, 26227],
    ),
    case(
        HALF_6,
        4,
        [115, 128],
        [318, 4038, 3819, 540, 8309, 5950, 14003, 9730, 40800, 1750, 16, 373, 3008, 32347, 26227],
    ),
    case(
        CUT_44,
        2,
        [112, 132],
        [343, 2676, 2634, 730, 8594, 6259, 14597, 9811, 24430, 2560, 66, 365, 2576, 34921, 26599],
    ),
    case(
        CUT_44,
        5,
        [102, 114],
        [312, 3906, 3621, 1272, 6750, 5668, 12162, 7927, 38258, 3078, 32, 1092, 3626, 30428, 20931],
    ),
    case(TAME, 5, [127, 117], [340, 4566, 3741, 490, 8648, 5950, 14342, 9918, 46451, 1428, 6, 696, 894, 35599, 27454]),
    case(
        CUT_36,
        1,
        [138, 129],
        [344, 3510, 3327, 724, 8131, 6465, 14341, 9428, 33338, 2097, 28, 733, 2188, 35574, 24972],
    ),
    case(
        CUT_44,
        6,
        [116, 129],
        [267, 3831, 3390, 920, 8042, 5722, 13508, 9378, 39818, 2569, 49, 460, 3890, 24860, 20244],
    ),
    case(
        HALF_6,
        4,
        [116, 128],
        [318, 4929, 4455, 596, 7517, 5679, 12941, 8766, 51493, 1814, 14, 500, 2817, 32347, 26227],
    ),
    case(
        CLIMBING,
        5,
        [127, 117],
        [341, 4566, 3741, 456, 8648, 5950, 14342, 9918, 46451, 1320, 6, 645, 788, 35295, 27269],
    ),
    case(
        Content { cut: Some(40), ..MOUNTAINS },
        2,
        [127, 110],
        [352, 2304, 2193, 606, 8774, 5602, 14120, 10035, 22440, 1599, 0, 447, 2245, 36645, 26620],
    ),
];

fn country((home, base, octaves, push, settled, odds): Land) -> Country {
    Country { home, base, octaves, push, settled, odds: odds.to_vec(), lone: Vec::new() }
}

/// The plain map, without lone buildings.
pub(super) fn plain() -> Map {
    let kind = |level_radius, rank, asks| PlaceKind { level_radius, rank, asks: Some(asks), buildings: None };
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
        buildings: Arc::new(CompiledLibrary::default()),
        solid_blocks: [0; 4],
        player_body: None,
    }
}
