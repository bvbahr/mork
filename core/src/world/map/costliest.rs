//! The costliest squares a search found: what the reference machine is timed on and the tests hold under
//! the caps, and the maps they are of (task/map-squares).

use std::sync::Arc;

use super::{
    Centre, Country, Crossroads, Layers, LoneKinds, MAX_LONE_DENSITY, MAX_LONE_SIDE, Map, PlaceKind, Places, Road,
    Spacing, Start, WayCosts,
};
use super::{Counts, Square};
use crate::movement::facets::Limit;
use crate::world::buildings::CompiledLibrary;

/// The countries the maps here are made of: five as a game has them, in the order content loads them (that of
/// their names: crags, farmland, gullies, mountains, wooded hills), then three more, each the mountains' land at
/// a home of its own, so that a map may have as many as load. The order decides which of two equally near wins.
const COUNTRIES: [Land; 8] = [
    ([152, 192], 32, [26, 34, 16, 3], 230, 60, [111, 0, 9]),
    ([96, 104], 0, [10, 10, 2, 0], 77, 200, [166, 0, 90]),
    ([84, 200], -4, [8, 14, 20, 3], 190, 50, [92, 0, 8]),
    ([212, 128], 190, [150, 96, 24, 3], 230, 20, [40, 0, 0]),
    ([154, 104], 24, [26, 30, 7, 1], 115, 120, [193, 0, 47]),
    ([40, 40], 190, [150, 96, 24, 3], 230, 20, [40, 0, 0]),
    ([220, 40], 190, [150, 96, 24, 3], 230, 20, [40, 0, 0]),
    ([40, 220], 190, [150, 96, 24, 3], 230, 20, [40, 0, 0]),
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
        spacing: [900, 1200],
        way: WayCosts {
            steep: 160,
            across: 6,
            turn: 24,
            lean: 400,
            wild: 1020,
            climb: 8,
            bend_reach: 160,
            bend_length: 1700,
            bend: 12,
        },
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
        // Walls of the longest padded side, which its door's approach passes: more than loads, so a bound.
        map.buildings =
            Arc::new(CompiledLibrary::from_box_plans(&[("m:big", MAX_LONE_SIDE as i32, MAX_LONE_SIDE as i32)]));
        map.lone = Some(LoneKinds { density: MAX_LONE_DENSITY, plans: vec![0] });
        map
    }
}

/// One square the search kept, and what it took: the rows of DESIGN.md's two tables of work, the lands'
/// first, but the chords', last. The places' row counts places, each 25 lands.
#[derive(Clone, Copy, Debug)]
pub struct Case {
    pub content: Content,
    pub seed: u64,
    pub square: Square,
    pub rows: [u32; ROWS],
}

pub const ROWS: usize = 16;

impl Case {
    /// The lands the square took.
    #[must_use]
    pub const fn lands(&self) -> u32 {
        let [places, ways, cuts, walls, covers, lone, .., chords] = self.rows;
        25 * places + ways + cuts + walls + covers + lone + chords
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
            self.chord_lands,
        ]
    }
}

/// The mountains everywhere, and then with no price on a climb's steepness, so that ways go straight
/// at the hills.
const MOUNTAINS: Content = Content { countries: &[3], ..Content::PLAIN };
const STRAIGHT: Content = Content { way: WayCosts { steep: 0, ..Content::PLAIN.way }, ..MOUNTAINS };
const CUT_44: Content = Content { cut: Some(44), ..STRAIGHT };

const fn case(content: Content, seed: u64, square: Square, rows: [u32; ROWS]) -> Case {
    Case { content, seed, square, rows }
}

/// The costliest squares found for the work of their lists, over 251 maps, each with the 1600 squares from 100
/// to 139 either way of each of seeds 1 to 8, all worked out in full. The making of a square's ground from its
/// list was not searched over these: `worst_square`'s placements and the server's guard squares each come from a
/// smaller search of their own. The maps an earlier search had kept, with the bends' costs, reach and lengths and wider and
/// narrower spacings, and then the dearest of those made costlier or cheaper one key at a time. Dearness is by
/// counted work at map-squares' prices on the reference machine (`weight` in the server's `square_table`), and
/// by no clock. Each of the 16 rows' largest square is among them, and the rest are the dearest; a square
/// that several maps give alike is taken once. The dearest is first.
pub const CASES: [Case; 32] = [
    case(
        Content { way: WayCosts { across: 1000, ..MOUNTAINS.way }, cut: Some(44), half_width: Some(6), ..MOUNTAINS },
        2,
        [108, 132],
        [350, 3270, 3078, 596, 7910, 5929, 13583, 9219, 33069, 1729, 27, 298, 2970, 35602, 26406, 28],
    ),
    case(
        Content {
            way: WayCosts { across: 1000, ..Content::PLAIN.way },
            countries: &[3, 0, 2],
            cut: Some(44),
            ..Content::PLAIN
        },
        1,
        [139, 107],
        [370, 3906, 3699, 758, 7243, 5737, 12724, 8348, 39186, 2169, 16, 1127, 2693, 40069, 29690, 35],
    ),
    case(
        Content { cut: Some(36), rise: Some(22), ..STRAIGHT },
        1,
        [138, 129],
        [319, 3510, 3327, 446, 7805, 6450, 14000, 8974, 33338, 1336, 10, 539, 2445, 32176, 23461, 35],
    ),
    case(
        Content { way: WayCosts { across: 300, ..STRAIGHT.way }, cut: Some(54), ..STRAIGHT },
        8,
        [111, 113],
        [341, 3402, 3174, 830, 7205, 5851, 12800, 8339, 33707, 2415, 31, 661, 3296, 36057, 27729, 28],
    ),
    case(
        Content { way: WayCosts { climb: 200, ..STRAIGHT.way }, cut: Some(54), ..STRAIGHT },
        6,
        [136, 116],
        [369, 4434, 4065, 824, 5727, 6477, 11949, 6531, 44454, 2539, 51, 2235, 2792, 37273, 27988, 35],
    ),
    case(
        Content { way: WayCosts { across: 0, ..STRAIGHT.way }, cut: Some(54), ..STRAIGHT },
        4,
        [133, 115],
        [346, 3666, 2982, 1012, 6772, 6049, 12565, 7837, 37567, 2484, 48, 1025, 2827, 36195, 26730, 28],
    ),
    case(
        Content { way: WayCosts { climb: 200, ..STRAIGHT.way }, cut: Some(54), ..STRAIGHT },
        6,
        [125, 113],
        [370, 4194, 3738, 870, 5928, 5632, 11304, 6891, 43101, 2504, 21, 1081, 3389, 38876, 29634, 28],
    ),
    case(
        Content { way: WayCosts { across: 0, ..STRAIGHT.way }, cut: Some(54), ..STRAIGHT },
        7,
        [112, 100],
        [325, 3897, 3414, 876, 6668, 5650, 12062, 7572, 39990, 2926, 96, 1169, 3635, 35267, 26894, 28],
    ),
    case(
        Content { way: WayCosts { across: 300, ..STRAIGHT.way }, cut: Some(36), ..STRAIGHT },
        3,
        [124, 131],
        [351, 3303, 3060, 718, 6671, 6394, 12809, 7795, 32515, 1889, 40, 1545, 1790, 37436, 29808, 28],
    ),
    case(
        Content { way: WayCosts { across: 300, ..STRAIGHT.way }, cut: Some(54), ..STRAIGHT },
        7,
        [100, 122],
        [324, 4500, 4089, 582, 6236, 5956, 11936, 7086, 46332, 1782, 21, 1004, 2446, 33262, 26322, 35],
    ),
    case(
        Content { relief: 130, cut: Some(54), ..STRAIGHT },
        5,
        [126, 114],
        [316, 3501, 3246, 914, 6607, 6526, 12877, 7670, 35981, 2601, 42, 963, 2519, 31852, 24254, 28],
    ),
    case(
        Content { way: WayCosts { across: 1000, turn: 500, ..MOUNTAINS.way }, cut: Some(44), ..MOUNTAINS },
        5,
        [110, 121],
        [307, 3798, 3078, 604, 7128, 5341, 12213, 8273, 39421, 1908, 26, 741, 3083, 31212, 23535, 28],
    ),
    case(
        Content { way: WayCosts { turn: 500, ..STRAIGHT.way }, cut: Some(54), ..STRAIGHT },
        4,
        [137, 117],
        [237, 4227, 3678, 844, 6995, 5917, 12656, 8139, 44582, 2424, 37, 848, 3410, 20786, 13827, 28],
    ),
    case(
        Content { way: WayCosts { across: 0, ..STRAIGHT.way }, cut: Some(54), ..STRAIGHT },
        4,
        [113, 139],
        [376, 3237, 3042, 630, 6388, 5734, 11866, 7424, 32263, 1561, 0, 705, 2926, 40099, 29796, 28],
    ),
    case(
        Content { cut: Some(54), half_width: Some(6), ..STRAIGHT },
        3,
        [110, 123],
        [346, 2940, 2832, 646, 6794, 5706, 12245, 7847, 28015, 2001, 56, 545, 3472, 36474, 29255, 28],
    ),
    case(
        Content { relief: 130, cut: Some(54), ..STRAIGHT },
        4,
        [103, 120],
        [348, 4368, 4023, 676, 5442, 6412, 11598, 6355, 44744, 2124, 54, 565, 2359, 37425, 28362, 35],
    ),
    case(
        Content { way: WayCosts { climb: 200, ..STRAIGHT.way }, cut: Some(54), ..STRAIGHT },
        2,
        [135, 123],
        [377, 4095, 3660, 616, 5648, 5812, 11204, 6578, 42452, 1745, 32, 227, 2562, 38602, 27730, 28],
    ),
    case(
        Content { way: WayCosts { climb: 200, ..STRAIGHT.way }, cut: Some(36), ..STRAIGHT },
        6,
        [116, 107],
        [328, 3864, 3504, 904, 5884, 6274, 11902, 6943, 40348, 2635, 33, 532, 2524, 33429, 24300, 28],
    ),
    case(
        Content { way: WayCosts { across: 300, ..STRAIGHT.way }, cut: Some(54), ..STRAIGHT },
        8,
        [118, 100],
        [313, 3996, 3606, 706, 6147, 5980, 11871, 7094, 41803, 2107, 37, 832, 2891, 30991, 22604, 28],
    ),
    case(
        Content { relief: 115, cut: Some(54), ..STRAIGHT },
        3,
        [119, 122],
        [349, 3171, 3006, 602, 6438, 6352, 12534, 7521, 32011, 1876, 44, 464, 1519, 37664, 27152, 28],
    ),
    case(
        Content { way: WayCosts { climb: 200, ..STRAIGHT.way }, cut: Some(54), ..STRAIGHT },
        6,
        [136, 115],
        [369, 3006, 2838, 602, 6487, 6111, 12343, 7408, 28942, 1936, 52, 1569, 1663, 37273, 27988, 28],
    ),
    case(
        CUT_44,
        4,
        [114, 108],
        [288, 3873, 3669, 600, 6493, 5812, 12049, 7449, 37296, 1839, 41, 600, 2985, 28123, 18627, 35],
    ),
    case(
        Content { cut: Some(36), half_width: Some(6), ..STRAIGHT },
        2,
        [102, 115],
        [308, 3906, 3351, 1356, 4801, 6118, 10663, 5482, 37217, 3666, 4, 1187, 2484, 31449, 22025, 35],
    ),
    case(
        Content { way: WayCosts { across: 0, ..STRAIGHT.way }, cut: Some(54), ..STRAIGHT },
        2,
        [121, 138],
        [282, 4773, 4338, 1354, 3356, 6205, 9305, 3859, 47816, 4268, 83, 1400, 3639, 27747, 17363, 42],
    ),
    case(
        Content {
            way: WayCosts { across: 1000, ..Content::PLAIN.way },
            countries: &[3, 4],
            relief: 200,
            cut: Some(44),
            ..Content::PLAIN
        },
        7,
        [125, 134],
        [309, 4881, 4515, 272, 3352, 5707, 8803, 3850, 47405, 898, 20, 1070, 2981, 30886, 21234, 49],
    ),
    case(
        Content {
            way: WayCosts { across: 1000, ..Content::PLAIN.way },
            countries: &[3, 4],
            relief: 200,
            cut: Some(44),
            ..Content::PLAIN
        },
        2,
        [106, 114],
        [246, 5895, 5292, 488, 1674, 6211, 7629, 1970, 61713, 1364, 10, 1071, 1207, 23289, 14928, 42],
    ),
    case(
        Content { way: WayCosts { across: 1000, climb: 0, ..MOUNTAINS.way }, cut: Some(44), ..MOUNTAINS },
        6,
        [130, 123],
        [215, 3864, 3510, 404, 3550, 5158, 8452, 4170, 39673, 1587, 134, 108, 2509, 20465, 13525, 28],
    ),
    case(
        Content { countries: &[0], relief: 200, ..Content::PLAIN },
        3,
        [136, 109],
        [340, 4260, 3768, 88, 354, 6256, 6354, 444, 41459, 609, 50, 176, 4977, 35924, 27644, 28],
    ),
    case(
        Content { blend: 1024, ..Content::PLAIN },
        4,
        [111, 116],
        [404, 3171, 2844, 0, 0, 5740, 5484, 0, 27659, 0, 0, 0, 948, 43728, 34501, 28],
    ),
    case(
        Content {
            way: WayCosts { across: 1000, ..Content::PLAIN.way },
            countries: &[3, 4],
            blend: 1024,
            cut: Some(44),
            ..Content::PLAIN
        },
        7,
        [107, 100],
        [399, 2502, 2175, 0, 0, 5530, 5274, 0, 25497, 0, 0, 0, 725, 44054, 32640, 21],
    ),
    case(
        Content {
            way: WayCosts { across: 1000, ..Content::PLAIN.way },
            countries: &[3, 4],
            cut: Some(44),
            rise: Some(2),
            ..Content::PLAIN
        },
        7,
        [109, 109],
        [271, 2671, 2313, 1124, 0, 6676, 6420, 0, 27327, 2474, 4, 5827, 2238, 25162, 15932, 21],
    ),
    case(
        Content {
            way: WayCosts { steep: 0, ..Content::PLAIN.way },
            countries: &[3, 1],
            cut: Some(36),
            ..Content::PLAIN
        },
        1,
        [121, 124],
        [343, 1074, 1116, 0, 0, 8317, 8061, 0, 3501, 0, 0, 0, 372, 35509, 26485, 14],
    ),
];

fn country((home, base, octaves, push, settled, odds): Land) -> Country {
    let layers = Layers { surface: 1, subsoil: 2 };
    Country { home, base, octaves, push, settled, odds: odds.to_vec(), lone: Vec::new(), layers, place_layers: layers }
}

/// The plain map: the base content's map as the loader makes it, countries and kinds of place in the order of
/// their names (farm, town, village). Left out: lone buildings, the places' building plans, the blocks the
/// roads are surfaced with and the countries' layers are of (stand-ins here) and the solid blocks' bits.
pub(super) fn plain() -> Map {
    let kind = |level_radius, rank, asks| PlaceKind { level_radius, rank, asks: Some(asks), buildings: None };
    let road = |half_width, rise, surface| Road { half_width, rise, cut: 32, tunnel: 500, surface };
    Map {
        countries: COUNTRIES[..5].iter().copied().map(country).collect(),
        blend: Content::PLAIN.blend,
        fray: 6,
        start: Some(Start { country: 1, calm: 1024, fade: 6144 }),
        places: Some(Places {
            kinds: vec![kind(48, 1, 2), kind(256, 3, 1), kind(112, 2, 1)],
            crossroads: Crossroads { level_radius: 16, asks: Some(2) },
            spacing: Spacing { least: 900, more: 1200, stretch: 16 },
            centre: Some(Centre { kind: 1, joined_by: Some(0) }),
        }),
        roads: vec![road(7, 9, 1), road(5, 14, 1), road(4, 22, 2)],
        way: Some(Content::PLAIN.way),
        lone: None,
        buildings: Arc::new(CompiledLibrary::default()),
        solid_blocks: [0; 4],
        walk_limit: Some(Limit::FIFTY_DEGREES),
    }
}
