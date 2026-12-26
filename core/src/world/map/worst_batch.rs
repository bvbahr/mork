//! The worst-case work batch over real squares and the generator's own functions (task/map-squares, step 0b).
//!
//! Every input comes from squares the generator genuinely builds on lawful eight-country maps (`blend = 1024`,
//! active `start` fade, three tunnelled road kinds, sixteen lone kinds), each validated through
//! `MapContent::validate` and resolved through `MapContent::resolve`. No link, road, place, bore, bank or plot
//! is constructed by hand or moved. Whole phases of real squares drive every land row to its target (staying
//! within +10 % of total target lands), padding lone lists under 12 roads with neutral real roads of adjacent
//! squares and making up lone-road `LinkRoad::near` looks to the full `184 320` cap (`14 336 * 12 + 12 288`)
//! from captured real calls that run all the way through the projection (`near.is_some()`).
//! Cheap non-land rows still short after whole phases (`third_places`, `window_scans`, `centre_scans`,
//! `mouth_checks`, `links_looked`, `link_tests`, `reserve_tests`, and `room_checks`) are made up by calling the inner
//! generator function on distinct real arguments captured during calibration, with zero growth on any other
//! row and every result consumed via `black_box`. Rows whose inner loop cannot be isolated without
//! restructuring the generator stay at their real-square counts and are reported with their cap and shortfall.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::hint::black_box;
use std::time::Duration;

use super::asked;
use super::links::partners_mode;
use super::list::ListPlace;
use super::noise::NoiseCache;
use super::road::LinkRoad;
use super::route::{HELD, Line, Routing};
use super::tunnel::{self, CLEAR, CallCapture, NearLink, Sought, Tunnels, reserve_clear, with_capture};
use super::{
    Asked, Axis, Counts, LANES, List, MAX_BLEND, MAX_BORES, MAX_FADE, MAX_LONE, MAX_LONE_DENSITY, MAX_LONE_SIDE,
    MAX_NEAR_LINKS, MAX_ROADS, MOVES, Map, NearLinks, PARTNERS, Place, Q, Rect, SIDE_LANES, SQUARE, STATIONS, Square,
    Start, Survey, TESTS, WayCosts,
};
use crate::content::{
    BlockContent, BlockShape, BlocksContent, CentreContent, CountryContent, CrossroadsContent, ExpandedBlock,
    LoneContent, MapContent, PlaceContent, PlaceSpacingContent, RoadContent, SlopesFrom, StartContent, WayContent,
};
use crate::world::hash::{OFFSET_BASIS, fnv1a_step};

/// Single field inventory of `Counts` driving addition, subtraction, row reporting and isolation checks.
macro_rules! for_each_count {
    ($m:ident) => {
        $m! {
            places, origins, settled, windows, centres, way_lands, cut_lands, third_places, search_steps,
            main_road_work, heights_held, wall_lands, cover_lands, plots, lone_node_lands, lone_lands,
            nodes_shaped, nodes_looked, links_looked, link_tests, reserve_tests, resets, near_touches,
            near_links, centre_scans, window_scans, settle_checks, is_main_calls, predecessors_marked,
            lean_calls, lean_pairs, way_links, way_stages, profile_calls, profile_stations, profile_rejected,
            cut_rejected, tunnel_places_loaded, tunnel_links_loaded, measure_speeds, free_calls, walk_tests,
            mouth_checks, bore_runs, bore_grow_steps, room_checks, bore_tries, cover_rejected, bores_rejected,
            strip_cols, strip_advances, lone_clear_calls, lone_clear_places, lone_clear_roads, lone_floor_calls,
            lone_floor_points, lone_spots_rejected,
        }
    };
}

fn add_counts(dst: &mut Counts, src: &Counts) {
    macro_rules! go { ($($f:ident),* $(,)?) => { $(dst.$f += src.$f;)* }; }
    for_each_count!(go);
}

#[cfg(test)]
fn sub_counts(a: &Counts, b: &Counts) -> Counts {
    macro_rules! go { ($($f:ident),* $(,)?) => { Counts { $($f: a.$f - b.$f,)* } }; }
    for_each_count!(go)
}

fn isolated_to(delta: &Counts, allowed: &str) -> bool {
    let mut ok = true;
    macro_rules! go { ($($f:ident),* $(,)?) => { $(if stringify!($f) != allowed && delta.$f != 0 { ok = false; })* }; }
    for_each_count!(go);
    ok
}

fn mix(acc: u64, value: i64) -> u64 {
    value.to_le_bytes().into_iter().fold(acc, fnv1a_step)
}

fn calls_for(gains: &[u32], need: u32) -> usize {
    if need == 0 || gains.is_empty() {
        return 0;
    }
    let round: u64 = gains.iter().map(|&g| u64::from(g)).sum();
    assert!(round > 0, "make-up pool produced zero progress");
    let (full, mut rem, mut extra) = (u64::from(need) / round, u64::from(need) % round, 0usize);
    while rem > 0 {
        rem = rem.saturating_sub(u64::from(gains[extra]));
        extra += 1;
    }
    usize::try_from(full).expect("calls") * gains.len() + extra
}

/// Total lane samples across a longest link (`STATIONS - 1` stages, `SIDE_LANES` lanes to each side).
const WAY_LANES: u32 = {
    let stages = STATIONS - 1;
    let mut sum = 0u32;
    let mut i = 0;
    while i <= stages {
        let end = if i < stages - i { i } else { stages - i };
        let most = if 2 * end < SIDE_LANES as usize { 2 * end } else { SIDE_LANES as usize };
        sum += (2 * most + 1) as u32;
        i += 1;
    }
    sum
};

/// Per-step limits that differ between today's code and Step 3; every other cap comes from one shared set
/// of plain-product formulas over `MAX_NEAR_LINKS`.
#[derive(Clone, Copy)]
pub(super) struct CapSpec {
    pub bores_per_link: u32,
    pub cover_lands_per_link: u32,
    pub nodes_looked_per_link: u32,
    pub strip_cols_per_link: u32,
    pub strip_advances_per_link: u32,
    pub lone_nodes_per_spot: u32,
}

impl CapSpec {
    /// Caps that hold on today's code (`TRIED = 600`, `MAX_BORES = 2`, 3-node `ground_at`).
    #[cfg(test)]
    pub(super) const TODAY: Self = Self {
        bores_per_link: MAX_BORES as u32,
        cover_lands_per_link: 2_760,
        nodes_looked_per_link: 3_900,
        strip_cols_per_link: 370,
        strip_advances_per_link: 81,
        lone_nodes_per_spot: 18,
    };

    /// Step 3 plain-product caps (`TRIED = 600`, `MAX_BORES = 2`, even-corner `ground_at <= 14`).
    pub(super) const STEP_3: Self = Self {
        bores_per_link: 2,
        cover_lands_per_link: 2_760,
        nodes_looked_per_link: 3_900,
        strip_cols_per_link: 370,
        strip_advances_per_link: 81,
        lone_nodes_per_spot: 14,
    };
}

const _: () = {
    let (cols, kept, looked) = tunnel::link_cover_bounds(600, CapSpec::STEP_3.bores_per_link);
    assert!(cols == 333 && cols <= CapSpec::STEP_3.strip_cols_per_link);
    assert!(kept == 2_700 && kept <= CapSpec::STEP_3.cover_lands_per_link);
    assert!(looked == 3_900 && looked <= CapSpec::STEP_3.nodes_looked_per_link);
};
#[cfg(test)]
const _: () = {
    let (cols, kept, looked) = tunnel::link_cover_bounds(tunnel::TRIED as u32, CapSpec::TODAY.bores_per_link);
    assert!(cols <= CapSpec::TODAY.strip_cols_per_link);
    assert!(kept <= CapSpec::TODAY.cover_lands_per_link);
    assert!(looked <= CapSpec::TODAY.nodes_looked_per_link);
};

/// Plain-product work caps over `MAX_NEAR_LINKS`, shared by `tests/roads.rs` and `Targets::STEP_3`.
pub(super) const fn work_caps(spec: CapSpec) -> Counts {
    let links = MAX_NEAR_LINKS as u32;
    let stages = links * (STATIONS - 1) as u32;
    let tests = links * HELD as u32;
    let roads = MAX_ROADS as u32;
    let bores = spec.bores_per_link;
    let is_main = links + links * 2 * 5;
    let (places, origins, settled, windows, centres) = (
        asked::PLACES as u32,
        asked::ORIGINS as u32,
        asked::SETTLED as u32,
        asked::WINDOWS as u32,
        asked::REGIONS as u32,
    );
    let (near, tunnel_places) = (tunnel::NEAR as u32, tunnel::PLACES as u32);
    let way_lands = links * WAY_LANES;
    let cover_lands = links * spec.cover_lands_per_link;
    let plots = MAX_LONE as u32;
    let lone_node_lands = plots * 4 * spec.lone_nodes_per_spot;
    let resets = (asked::SPAN * asked::SPAN) as u32
        + NoiseCache::SLOTS
        + links
        + windows * 60
        + (links + stages) * (LANES * MOVES) as u32
        + links * STATIONS as u32
        + links * roads * 2 * bores
        + links * 2 * HELD as u32;
    Counts {
        places,
        origins,
        settled,
        windows,
        centres,
        way_lands,
        cut_lands: tests * 3,
        third_places: origins * PARTNERS.len() as u32 * 24,
        search_steps: way_lands * 13,
        main_road_work: windows * (60 * 60 + 232),
        heights_held: tests * roads * 3,
        wall_lands: tests * 2,
        cover_lands,
        plots,
        lone_node_lands,
        lone_lands: plots + lone_node_lands,
        nodes_shaped: cover_lands + lone_node_lands,
        nodes_looked: links * spec.nodes_looked_per_link,
        links_looked: stages * near,
        link_tests: tests * near,
        reserve_tests: tests * tunnel_places,
        resets,
        near_touches: 25 * 5,
        near_links: links,
        centre_scans: (settled * 9 + windows * 2) * centres,
        window_scans: is_main * 12 * windows,
        settle_checks: settled * 8,
        is_main_calls: is_main,
        predecessors_marked: windows * 59,
        lean_calls: links * 2,
        lean_pairs: links * 2 * 10,
        way_links: links,
        way_stages: stages,
        profile_calls: links * roads * 2,
        profile_stations: (stages + links) * roads * 2,
        profile_rejected: links * roads * 2,
        cut_rejected: links * roads,
        tunnel_places_loaded: links * tunnel_places,
        tunnel_links_loaded: links * near,
        measure_speeds: stages * TESTS as u32 * 2,
        free_calls: tests,
        walk_tests: tests * roads,
        mouth_checks: tests * roads * 2 * 2 * bores,
        bore_runs: links * roads * bores,
        bore_grow_steps: links * roads * ((HELD as u32 - 1) + bores + bores * 5 + bores * 2),
        room_checks: links * roads * bores * 4,
        bore_tries: links * roads * bores * 2,
        cover_rejected: links * roads * bores * 2,
        bores_rejected: links * roads,
        strip_cols: links * spec.strip_cols_per_link,
        strip_advances: links * spec.strip_advances_per_link,
        lone_clear_calls: plots * 4,
        lone_clear_places: plots * 4 * 9,
        lone_clear_roads: plots * 4 * links,
        lone_floor_calls: plots * 4,
        lone_floor_points: plots * 4 * 6,
        lone_spots_rejected: plots * 4,
    }
}

/// Target row counts for the worst batch.
///
/// cbindgen:ignore
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Targets {
    pub counts: Counts,
}

impl Targets {
    /// Plain-product Step 3 caps over `MAX_NEAR_LINKS = 12` (`111 921` lands before Step 2's `+84`
    /// chord-grade reads; `links_looked = 56 640`, `link_tests = 454 080`, `reserve_tests = 113 520`).
    pub const STEP_3: Self = Self { counts: work_caps(CapSpec::STEP_3) };

    pub const NOT_IN_BATCH: [&'static str; 4] = [
        "bends' search (Step 2: draw_bow, shift+frac, slope/bend DP guards)",
        "grade along the chord (Step 2: chord_max_grade_pm, <= 84 lands)",
        "choice of a building's variant (Step 3: LoneSelector::variant + accept)",
        "even-corner lone ground_at deduplication (Step 3: <= 14 nodes/spot; today's 3-node ground_at used)",
    ];
}

const _: () = assert!(WAY_LANES == 1_692 && Targets::STEP_3.counts.lands() == 111_921);
#[cfg(test)]
const _: () = assert!(work_caps(CapSpec::TODAY).lands() == 116_017);

/// Separate timing slot for each whole phase and each Option C inner-function make-up.
///
/// cbindgen:ignore
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimingSlot {
    SurveyAndMains,
    CoverWholeLays,
    WayAndCutLay,
    WallAndBoreLoop,
    LoneBuildings,
    MakeupThirdPlaces,
    MakeupWindowScans,
    MakeupCentreScans,
    MakeupMouthChecks,
    MakeupLinksLooked,
    MakeupLinkTests,
    MakeupReserveTests,
    MakeupRoomChecks,
    MakeupLoneNear,
}

impl TimingSlot {
    pub const ALL: [Self; 14] = [
        Self::SurveyAndMains,
        Self::CoverWholeLays,
        Self::WayAndCutLay,
        Self::WallAndBoreLoop,
        Self::LoneBuildings,
        Self::MakeupThirdPlaces,
        Self::MakeupWindowScans,
        Self::MakeupCentreScans,
        Self::MakeupMouthChecks,
        Self::MakeupLinksLooked,
        Self::MakeupLinkTests,
        Self::MakeupReserveTests,
        Self::MakeupRoomChecks,
        Self::MakeupLoneNear,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::SurveyAndMains => "phase: survey & mains",
            Self::CoverWholeLays => "phase: cover whole lays",
            Self::WayAndCutLay => "phase: way & cut lay",
            Self::WallAndBoreLoop => "phase: wall & bore loop",
            Self::LoneBuildings => "phase: lone buildings",
            Self::MakeupThirdPlaces => "makeup: third_places",
            Self::MakeupWindowScans => "makeup: window_scans",
            Self::MakeupCentreScans => "makeup: centre_scans",
            Self::MakeupMouthChecks => "makeup: mouth_checks",
            Self::MakeupLinksLooked => "makeup: links_looked",
            Self::MakeupLinkTests => "makeup: link_tests",
            Self::MakeupReserveTests => "makeup: reserve_tests",
            Self::MakeupRoomChecks => "makeup: room_checks",
            Self::MakeupLoneNear => "makeup: lone_near",
        }
    }
}

/// Profile-only CPU split of `TimingSlot::CoverWholeLays` by sub-phase (never called in timed runs).
///
/// cbindgen:ignore
#[derive(Clone, Copy, Debug, Default)]
pub struct WholeLaySplit {
    pub ways: Duration,
    pub cuts: Duration,
    pub walls_bores_covers: Duration,
    pub places: Duration,
}

impl WholeLaySplit {
    #[must_use]
    pub fn total(self) -> Duration {
        self.ways + self.cuts + self.walls_bores_covers + self.places
    }
}

/// Lawful eight-country maps (`blend = 1024`, active `start` fade, 8 place kinds, 3 tunnelled road kinds,
/// 16 lone kinds) from which real squares are taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum MapId {
    SurveyClimb,
    CoverHw7_180,
    CoverHw7_150,
    WallT36_150O256,
    WallT36_150R22O256,
    LoneP950Flat,
}

const HOMES: [[i32; 2]; 8] = [[212, 128], [40, 40], [220, 40], [40, 220], [220, 220], [128, 40], [128, 220], [40, 128]];
const R_STD: [i32; 8] = [16, 32, 48, 64, 80, 96, 112, 256];
const WAY_STD: WayCosts = WayCosts { steep: 0, across: 6, turn: 24, lean: 400, wild: 1020, climb: 8 };
const WAY_CLIMB: WayCosts = WayCosts { steep: 0, across: 6, turn: 24, lean: 400, wild: 10_000, climb: 5_000 };
const SP_WIDE: [i32; 3] = [900, 1000, 12];
const ROADS_WALL: [(i32, i32, i32, i32); 3] = [(7, 9, 54, 36), (7, 14, 54, 36), (7, 22, 54, 36)];
const ROADS_WALL_R22: [(i32, i32, i32, i32); 3] = [(7, 16, 54, 36), (7, 19, 54, 36), (7, 22, 54, 36)];
const ROADS_COVER: [(i32, i32, i32, i32); 3] = [(7, 9, 54, 500), (7, 14, 54, 500), (7, 22, 54, 500)];

#[derive(Clone, Copy)]
struct MapSpec {
    name: &'static str,
    base: i32,
    octaves: [i32; 4],
    push: i32,
    settled: [i32; 8],
    odds_kind6: u32,
    radii: [i32; 8],
    cross_rad: i32,
    spacing: [i32; 3],
    roads: [(i32, i32, i32, i32); 3],
    way: WayCosts,
}

const BASE_SPEC: MapSpec = MapSpec {
    name: "",
    base: 190,
    octaves: [150, 96, 24, 3],
    push: 230,
    settled: [20; 8],
    odds_kind6: 30,
    radii: [0; 8],
    cross_rad: 0,
    spacing: SP_WIDE,
    roads: ROADS_WALL,
    way: WAY_STD,
};

const SPECS: [MapSpec; 6] = [
    MapSpec {
        name: "survey_climb",
        settled: [20, 60, 100, 140, 180, 200, 220, 240],
        odds_kind6: 256,
        radii: R_STD,
        cross_rad: 16,
        roads: [(7, 9, 54, 500), (5, 14, 54, 500), (4, 22, 54, 500)],
        way: WAY_CLIMB,
        ..BASE_SPEC
    },
    MapSpec {
        name: "cover_hw7_180",
        octaves: [180, 110, 28, 3],
        radii: R_STD,
        cross_rad: 16,
        roads: ROADS_COVER,
        ..BASE_SPEC
    },
    MapSpec { name: "cover_hw7_150", radii: R_STD, cross_rad: 16, roads: ROADS_COVER, ..BASE_SPEC },
    MapSpec { name: "wall_t36_150_o256", odds_kind6: 256, spacing: [0; 3], ..BASE_SPEC },
    MapSpec { name: "wall_t36_150_r22_o256", odds_kind6: 256, spacing: [0; 3], roads: ROADS_WALL_R22, ..BASE_SPEC },
    MapSpec {
        name: "lone_p950_flat",
        base: 0,
        octaves: [1, 1, 4, 3],
        push: 950,
        roads: [(7, 22, 54, 500), (5, 22, 54, 500), (4, 22, 54, 500)],
        ..BASE_SPEC
    },
];

fn surface_blocks() -> BlocksContent {
    let cube = ExpandedBlock {
        block: BlockContent {
            opaque: true,
            emission: 0,
            solid: true,
            shape: BlockShape::Cube,
            colour: [128, 128, 128],
            ramp_length: 0,
            slopes_from: SlopesFrom::Any,
            toughness: None,
            finish: None,
        },
        shape: 0,
    };
    BlocksContent { blocks: (0..3).map(|i| (format!("m:s{i}"), cube)).collect() }
}

impl MapSpec {
    fn to_content(self) -> MapContent {
        let countries = (0..8)
            .map(|i| {
                let sizes = BTreeMap::from([("m:p6".to_owned(), self.odds_kind6)]);
                let c = CountryContent {
                    home: HOMES[i],
                    base: self.base,
                    octaves: self.octaves,
                    push: self.push,
                    settled: self.settled[i],
                    sizes,
                };
                (format!("m:c{i}"), c)
            })
            .collect();
        let places = (0..8)
            .map(|i| {
                (
                    format!("m:p{i}"),
                    PlaceContent {
                        level_radius: self.radii[i],
                        rank: (i + 1) as u32,
                        asks: Some("m:r0".into()),
                        buildings: None,
                    },
                )
            })
            .collect();
        let roads = self
            .roads
            .into_iter()
            .enumerate()
            .map(|(i, (half_width, rise, cut, tunnel))| {
                let r = RoadContent {
                    half_width,
                    rise,
                    cut,
                    tunnel,
                    surface: format!("m:s{i}"),
                    otherwise: (i < 2).then(|| format!("m:r{}", i + 1)),
                };
                (format!("m:r{i}"), r)
            })
            .collect();
        let lone = (0..16)
            .map(|k| {
                let odds = (0..8).map(|i| (format!("m:c{i}"), 1u16)).collect();
                (format!("m:l{k:02}"), LoneContent { plan: "m:big".into(), odds })
            })
            .collect();
        let [least, more, stretch] = self.spacing;
        MapContent {
            countries,
            blend: MAX_BLEND as i32,
            start: Some(StartContent { country: "m:c0".into(), calm: 0, fade: MAX_FADE as i32 }),
            places: Some(places),
            crossroads: Some(CrossroadsContent { level_radius: self.cross_rad, asks: Some("m:r0".into()) }),
            spacing: Some(PlaceSpacingContent { least, more, stretch }),
            centre: Some(CentreContent { place: "m:p7".into(), joined_by: Some("m:r0".into()) }),
            roads,
            way: Some(WayContent {
                steep: self.way.steep as i32,
                across: self.way.across as i32,
                turn: self.way.turn as i32,
                lean: self.way.lean as i32,
                wild: self.way.wild as i32,
                climb: self.way.climb as i32,
            }),
            lone: Some(lone),
            lone_density: Some(MAX_LONE_DENSITY as i32),
        }
    }

    fn resolve(
        self,
        blocks: &BlocksContent,
        library: &std::sync::Arc<crate::world::buildings::CompiledLibrary>,
    ) -> Map {
        let content = self.to_content();
        content.validate().expect("lawful worst-batch map");
        content.resolve(blocks, std::sync::Arc::clone(library)).expect("resolve worst-batch map")
    }
}

/// Validates every lawful map definition used by the worst batch through `MapContent::validate()`.
pub fn validate_all_maps() -> Result<(), String> {
    for sp in SPECS {
        sp.to_content().validate().map_err(|why| format!("{}: {why}", sp.name))?;
    }
    Ok(())
}

/// One real square chosen by search under a lawful map (`[96..108]^2`, inside `MAX_FADE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RealCase {
    map: MapId,
    seed: u64,
    square: Square,
}

const fn rc(map: MapId, seed: u64, square: Square) -> RealCase {
    RealCase { map, seed, square }
}

const SURVEY_CASES: [RealCase; 2] = [rc(MapId::SurveyClimb, 2, [99, 99]), rc(MapId::SurveyClimb, 1, [100, 96])];

const COVER_CASES: [RealCase; 5] = [
    rc(MapId::CoverHw7_180, 1, [98, 97]),
    rc(MapId::CoverHw7_150, 9, [106, 97]),
    rc(MapId::CoverHw7_180, 1, [104, 101]),
    rc(MapId::CoverHw7_150, 5, [97, 106]),
    rc(MapId::CoverHw7_180, 1, [97, 98]),
];

const WAY_CASES: [RealCase; 2] = [rc(MapId::LoneP950Flat, 12, [102, 105]), rc(MapId::LoneP950Flat, 1, [104, 101])];

const WALL_CASES: [RealCase; 14] = [
    rc(MapId::WallT36_150R22O256, 8, [101, 106]),
    rc(MapId::WallT36_150R22O256, 1, [102, 104]),
    rc(MapId::WallT36_150R22O256, 6, [101, 97]),
    rc(MapId::WallT36_150R22O256, 3, [97, 97]),
    rc(MapId::WallT36_150R22O256, 2, [106, 96]),
    rc(MapId::WallT36_150R22O256, 7, [106, 100]),
    rc(MapId::WallT36_150R22O256, 5, [104, 98]),
    rc(MapId::WallT36_150O256, 8, [101, 106]),
    rc(MapId::WallT36_150O256, 1, [102, 104]),
    rc(MapId::WallT36_150O256, 6, [101, 97]),
    rc(MapId::WallT36_150O256, 3, [97, 97]),
    rc(MapId::WallT36_150O256, 2, [106, 96]),
    rc(MapId::WallT36_150O256, 7, [106, 100]),
    rc(MapId::WallT36_150O256, 5, [104, 98]),
];

const LONE_CASES: [RealCase; 2] = [rc(MapId::LoneP950Flat, 23, [98, 105]), rc(MapId::LoneP950Flat, 7, [97, 104])];

/// Summary of one real square included in a phase, printed in the report.
///
/// cbindgen:ignore
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SquareInfo {
    pub phase: &'static str,
    pub map: &'static str,
    pub seed: u64,
    pub square: Square,
    pub natural_links: usize,
    pub natural_roads: Option<usize>,
    pub padded_roads: Option<usize>,
}

impl SquareInfo {
    fn of(
        phase: &'static str,
        case: RealCase,
        natural_links: usize,
        natural_roads: Option<usize>,
        padded_roads: Option<usize>,
    ) -> Self {
        Self {
            phase,
            map: SPECS[case.map as usize].name,
            seed: case.seed,
            square: case.square,
            natural_links,
            natural_roads,
            padded_roads,
        }
    }
}

/// Whether a reported row is a work cap or a branch-taken witness (`>= 1`, bounded above by `target`).
///
/// cbindgen:ignore
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Cap,
    Witness,
}

/// One row of the calibration report: whole-phase count, Option C make-up count, target, and any shortfall.
///
/// cbindgen:ignore
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowReport {
    pub name: &'static str,
    pub kind: RowKind,
    pub whole: u32,
    pub makeup: u32,
    pub target: u32,
    pub missing_note: Option<&'static str>,
}

impl RowReport {
    #[must_use]
    pub const fn total(self) -> u32 {
        self.whole + self.makeup
    }

    #[must_use]
    pub const fn missing(self) -> u32 {
        self.target.saturating_sub(self.total())
    }
}

/// Witnesses derived directly from the counted run on real squares.
///
/// cbindgen:ignore
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Witnesses {
    pub checks: [(&'static str, bool); 10],
}

impl Witnesses {
    #[must_use]
    pub fn failures(&self) -> Vec<&'static str> {
        self.checks.into_iter().filter_map(|(name, ok)| (!ok).then_some(name)).collect()
    }

    #[must_use]
    pub fn all_held(&self) -> bool {
        self.checks.iter().all(|&(_, ok)| ok)
    }
}

/// Calibration report for one prepared table.
///
/// cbindgen:ignore
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub targets: Targets,
    pub whole_counts: Counts,
    pub makeup_counts: Counts,
    pub total_counts: Counts,
    pub lone_near_whole: u32,
    pub lone_near_makeup: u32,
    pub lone_near_target: u32,
    pub digest: u64,
    pub squares: Vec<SquareInfo>,
    pub witnesses: Witnesses,
    pub makeup_pool_sizes: [(&'static str, usize, usize); 9],
}

impl Report {
    #[must_use]
    pub fn rows(&self) -> Vec<RowReport> {
        let mut out = Vec::with_capacity(59);
        out.push(RowReport {
            name: "total_lands",
            kind: RowKind::Cap,
            whole: self.whole_counts.lands(),
            makeup: self.makeup_counts.lands(),
            target: self.targets.counts.lands(),
            missing_note: None,
        });
        macro_rules! push_all {
            ($($f:ident),* $(,)?) => {
                $(
                    let name = stringify!($f);
                    let (whole, makeup, target) = (self.whole_counts.$f, self.makeup_counts.$f, self.targets.counts.$f);
                    let kind = if matches!(name, "profile_rejected" | "bores_rejected") { RowKind::Witness } else { RowKind::Cap };
                    let missing_note = (kind == RowKind::Cap && whole + makeup < target).then(|| shortfall_note(name));
                    out.push(RowReport { name, kind, whole, makeup, target, missing_note });
                )*
            };
        }
        for_each_count!(push_all);
        out.push(RowReport {
            name: "lone_near",
            kind: RowKind::Cap,
            whole: self.lone_near_whole,
            makeup: self.lone_near_makeup,
            target: self.lone_near_target,
            missing_note: (self.lone_near_whole + self.lone_near_makeup < self.lone_near_target)
                .then_some("no real-square lone LinkRoad::near full projection captured"),
        });
        out
    }
}

fn shortfall_note(name: &str) -> &'static str {
    match name {
        "bore_grow_steps" => "inline in bore_of; cannot isolate without restructuring generator",
        "lone_floor_points" => "today's 3-node ground_at hits 14 336+ nodes before 6 144 points",
        "search_steps" => "Routing::way also grows way_links/way_stages/resets; real links are shorter than 59 stages",
        "centres" => "more cold surveys would exceed +10% total lands",
        "predecessors_marked" => "real main-road paths average ~8 links vs 59-link cap",
        "lean_pairs" => "real squares have fewer main-road junctions than 240-pair cap",
        "nodes_looked" | "strip_cols" => "real cover tries achieve cap cover_lands in fewer strip cols/looks",
        "bore_tries" | "cover_rejected" => {
            "real squares reach cover_lands cap in fewer tries; bore_of not restructured"
        }
        "mouth_checks" => "no real-square call checked a mouth with bores > 0",
        "links_looked" => "no real-square stage-mask look captured",
        "link_tests" => "no real-square free_mode link test captured",
        "reserve_tests" => "no real-square free_mode reserve test captured",
        "room_checks" => "no real-square has_room_cell call captured",
        _ => "left at real-square count without restructuring generator",
    }
}

#[derive(Clone)]
struct CachedLaySquare {
    case: RealCase,
    asked: Box<Asked>,
}

#[derive(Clone)]
struct WallLink {
    line: Line,
    station_land: [i32; STATIONS],
    under: Box<[[i32; 2]; HELD]>,
    road: LinkRoad,
    tests: usize,
    places: [Place; 2],
    radius: [i64; 2],
    ends: [Square; 2],
    wanted: usize,
}

#[derive(Clone)]
struct WallSquare {
    case: RealCase,
    asked: Box<Asked>,
    links: Vec<WallLink>,
    natural_links: usize,
}

#[derive(Clone)]
struct LoneSquare {
    case: RealCase,
    list: Box<List>,
    natural_roads: usize,
    natural_links: usize,
}

#[derive(Clone)]
struct SurveyCache {
    asked: Vec<Box<Asked>>,
    infos: Vec<SquareInfo>,
    seek_windows: Vec<(Square, Axis)>,
    partner_args: Vec<(usize, Square)>,
    partner_gains: Vec<u32>,
    window_scan_args: Vec<(usize, Square, bool)>,
    window_scan_gains: Vec<u32>,
    centre_scan_args: Vec<(usize, Square)>,
    centre_scan_gains: Vec<u32>,
    counts: Counts,
    digest: u64,
}

/// Prepared real-square inputs and captured real make-up argument pools for one table.
///
/// cbindgen:ignore
#[derive(Clone)]
pub struct Prepared {
    pub report: Report,
    survey_seek_windows: Vec<(Square, Axis)>,
    survey_asked: Vec<Box<Asked>>,
    cover_squares: Vec<CachedLaySquare>,
    way_squares: Vec<CachedLaySquare>,
    wall_squares: Vec<WallSquare>,
    lone_squares: Vec<LoneSquare>,
    partner_args: Vec<(usize, Square)>,
    partner_calls: usize,
    window_scan_args: Vec<(usize, Square, bool)>,
    window_scan_calls: usize,
    centre_scan_args: Vec<(usize, Square)>,
    centre_scan_calls: usize,
    mouth_tunnels: Vec<Box<Tunnels>>,
    mouth_roads: Vec<(usize, LinkRoad)>,
    mouth_args: Vec<(usize, i64)>,
    mouth_calls: usize,
    look_links: Vec<NearLink>,
    look_args: Vec<(u32, [i32; 2], i32)>,
    look_calls: usize,
    unique_links: Vec<NearLink>,
    link_test_args: Vec<(u32, [i32; 2])>,
    link_test_calls: usize,
    reserve_args: Vec<(ListPlace, [i32; 2])>,
    reserve_calls: usize,
    room_roads: Vec<LinkRoad>,
    room_args: Vec<(u32, u8, [i32; 2])>,
    room_calls: usize,
    unique_lone_roads: Vec<LinkRoad>,
    lone_near_args: Vec<(u8, [i32; 2])>,
    lone_near_calls: usize,
}

type CapturedMouth = (LinkRoad, Box<[i32; HELD]>, i64, u32);
type LookCall = (NearLink, [i32; 2], i32);
type LookPool = (Vec<NearLink>, Vec<(u32, [i32; 2], i32)>);
type RoomCall = (LinkRoad, u8, [i32; 2]);
type RoomPool = (Vec<LinkRoad>, Vec<(u32, u8, [i32; 2])>);

struct MouthPool {
    tunnels: Vec<Box<Tunnels>>,
    roads: Vec<(usize, LinkRoad)>,
    args: Vec<(usize, i64)>,
    gains: Vec<u32>,
}

struct CachedLay {
    sq: CachedLaySquare,
    list: Box<List>,
    natural_links: usize,
    natural_roads: usize,
    counts: Counts,
    digest: u64,
    mouth_calls: Vec<CapturedMouth>,
    look_calls: Vec<(NearLink, [i32; 2], i32)>,
    link_calls: Vec<(NearLink, [i32; 2])>,
    reserve_calls: Vec<(ListPlace, [i32; 2])>,
    room_calls: Vec<RoomCall>,
}

struct WallGeom {
    asked: Box<Asked>,
    links: Vec<WallLink>,
    natural_links: usize,
}

struct CachedWall {
    ws: WallSquare,
    counts: Counts,
    digest: u64,
    laid_roads: usize,
    mouth_calls: Vec<CapturedMouth>,
    look_calls: Vec<(NearLink, [i32; 2], i32)>,
    link_calls: Vec<(NearLink, [i32; 2])>,
    reserve_calls: Vec<(ListPlace, [i32; 2])>,
    room_calls: Vec<RoomCall>,
}

#[derive(Clone)]
struct LoneCache {
    entries: Vec<(LoneSquare, Counts, u64)>,
    unique_lone_roads: Vec<LinkRoad>,
    lone_near_args: Vec<(u8, [i32; 2])>,
    lone_near_whole: u32,
    neutral: bool,
}

struct Scratch {
    asked: Asked,
    survey_asked: [Box<Asked>; 2],
    routing: Routing,
    tunnels: Tunnels,
    near: NearLinks,
    list: List,
}

/// Owns the lawful maps, reusable generator scratch (zero allocations during `run_uncounted`), and a
/// `prepare`-only cache of real squares shared across tables.
///
/// cbindgen:ignore
pub struct Plan {
    maps: [Map; 6],
    scratch: Box<Scratch>,
    lay_cache: BTreeMap<(MapId, u64, Square), CachedLay>,
    survey_cache: Option<SurveyCache>,
    wall_geom_cache: BTreeMap<(u64, Square), WallGeom>,
    wall_cache: BTreeMap<(MapId, u64, Square), CachedWall>,
    lone_cache: Option<LoneCache>,
}

struct PhaseAcc {
    squares: Vec<SquareInfo>,
    whole_counts: Counts,
    digest: u64,
    raw_mouths: Vec<CapturedMouth>,
    raw_looks: Vec<(NearLink, [i32; 2], i32)>,
    raw_links: Vec<(NearLink, [i32; 2])>,
    raw_reserves: Vec<(ListPlace, [i32; 2])>,
    raw_rooms: Vec<RoomCall>,
}

struct LayProfile<'a> {
    split: &'a mut WholeLaySplit,
    clock: &'a mut dyn FnMut() -> Option<Duration>,
}

impl LayProfile<'_> {
    fn add(&mut self, slot: impl FnOnce(&mut WholeLaySplit) -> &mut Duration, t0: Option<Duration>) {
        if let (Some(a), Some(b)) = (t0, (self.clock)()) {
            *slot(self.split) += b.saturating_sub(a);
        }
    }
}

impl Plan {
    #[must_use]
    pub fn new() -> Self {
        let blocks = surface_blocks();
        let library = std::sync::Arc::new(crate::world::buildings::CompiledLibrary::from_box_plans(&[(
            "m:big",
            MAX_LONE_SIDE as i32,
            MAX_LONE_SIDE as i32,
        )]));
        Self {
            maps: SPECS.map(|sp| sp.resolve(&blocks, &library)),
            scratch: Box::new(Scratch {
                asked: Asked::new(),
                survey_asked: [Box::new(Asked::new()), Box::new(Asked::new())],
                routing: Routing::new(),
                tunnels: Tunnels::new(),
                near: NearLinks::NONE,
                list: List::new(),
            }),
            lay_cache: BTreeMap::new(),
            survey_cache: None,
            wall_geom_cache: BTreeMap::new(),
            wall_cache: BTreeMap::new(),
            lone_cache: None,
        }
    }

    fn build_asked(&self, case: RealCase) -> (Box<Asked>, usize) {
        let map = &self.maps[case.map as usize];
        let (mut asked, mut near, mut tunnels) = (Box::new(Asked::new()), NearLinks::NONE, Box::new(Tunnels::new()));
        let mut survey = Survey::new_mode::<false>(map, case.seed, case.square, &mut asked).expect("places");
        survey.near_links_mode::<false>(&mut near);
        for &ends in near.as_slice() {
            if survey.is_main_mode::<false>(ends[0], ends[1]) {
                let _ = (survey.lean_mode::<false>(ends[0], ends[1]), survey.lean_mode::<false>(ends[1], ends[0]));
            }
            let _ = (survey.place_mode::<false>(ends[0]), survey.place_mode::<false>(ends[1]));
            tunnels.load_mode::<false>(&mut survey, ends);
        }
        for sq in Rect::neighbours(case.square).squares() {
            let _ = survey.place_mode::<false>(sq);
        }
        (asked, near.as_slice().len())
    }

    fn ensure_lay(&mut self, case: RealCase) -> &CachedLay {
        let key = (case.map, case.seed, case.square);
        if !self.lay_cache.contains_key(&key) {
            let (asked, natural_links) = self.build_asked(case);
            let sq = CachedLaySquare { case, asked };
            let cap = CallCapture { want: CallCapture::TUNNELS, ..CallCapture::default() };
            let ((counts, digest), mut captured) = with_capture(cap, || self.run_cached_lay::<true>(&sq));
            captured.look_calls.sort_unstable();
            captured.look_calls.dedup();
            captured.link_calls.sort_unstable();
            captured.link_calls.dedup();
            captured.reserve_calls.sort_unstable();
            captured.reserve_calls.dedup();
            let list = Box::new(self.scratch.list);
            let natural_roads = list.road_count;
            self.lay_cache.insert(
                key,
                CachedLay {
                    sq,
                    list,
                    natural_links,
                    natural_roads,
                    counts,
                    digest,
                    mouth_calls: captured.mouth_calls,
                    look_calls: captured.look_calls,
                    link_calls: captured.link_calls,
                    reserve_calls: captured.reserve_calls,
                    room_calls: captured.room_calls,
                },
            );
        }
        &self.lay_cache[&key]
    }

    fn ensure_survey_cache(&mut self) -> &SurveyCache {
        if self.survey_cache.is_none() {
            let (mut asked_vec, mut infos) = (Vec::with_capacity(2), Vec::with_capacity(2));
            let (mut partner_args, mut partner_gains) = (Vec::new(), Vec::new());
            let (mut window_scan_args, mut window_scan_gains) = (Vec::new(), Vec::new());
            let (mut centre_scan_args, mut centre_scan_gains) = (Vec::new(), Vec::new());
            let (mut counts, mut digest) = (Counts::NONE, OFFSET_BASIS);
            for (idx, &case) in SURVEY_CASES.iter().enumerate() {
                let (c, d, natural_links) = self.run_survey_cold::<true>(case);
                add_counts(&mut counts, &c);
                digest = mix(digest, d as i64);
                let asked = Box::new(self.scratch.asked);
                let map = &self.maps[case.map as usize];
                for orig in asked.cached_origins() {
                    let mut tried = 0u32;
                    black_box(partners_mode::<true>(orig, |sq| asked.cached_spot(sq), &mut tried));
                    partner_args.push((idx, orig));
                    partner_gains.push(tried);
                }
                let mut probe = *asked;
                for (reg, south) in asked.cached_windows() {
                    let before = probe.counts.window_scans;
                    black_box(probe.seek_mode::<true>(reg, south));
                    window_scan_args.push((idx, reg, south));
                    window_scan_gains.push(probe.counts.window_scans - before);
                }
                let mut survey = Survey {
                    map,
                    places: map.places.as_ref().expect("places"),
                    seed: case.seed,
                    square: case.square,
                    asked: &mut probe,
                };
                for reg in asked.cached_centres() {
                    let before = survey.asked.counts.centre_scans;
                    black_box(survey.centre_of_mode::<true>(reg));
                    centre_scan_args.push((idx, reg));
                    centre_scan_gains.push(survey.asked.counts.centre_scans - before);
                }
                infos.push(SquareInfo::of("survey", case, natural_links, None, None));
                asked_vec.push(asked);
            }
            let seek_windows: Vec<_> = asked_vec[0]
                .cached_windows()
                .into_iter()
                .map(|(reg, south)| (reg, if south { Axis::South } else { Axis::East }))
                .collect();
            let (c_seek, d_seek) = self.run_survey_seek::<true>(&asked_vec[0], &seek_windows);
            add_counts(&mut counts, &c_seek);
            digest = mix(digest, d_seek as i64);
            self.survey_cache = Some(SurveyCache {
                asked: asked_vec,
                infos,
                seek_windows,
                partner_args,
                partner_gains,
                window_scan_args,
                window_scan_gains,
                centre_scan_args,
                centre_scan_gains,
                counts,
                digest,
            });
        }
        self.survey_cache.as_ref().expect("survey cache")
    }

    fn ensure_wall(&mut self, case: RealCase) -> &CachedWall {
        debug_assert!(matches!(case.map, MapId::WallT36_150O256 | MapId::WallT36_150R22O256));
        let key = (case.map, case.seed, case.square);
        if !self.wall_cache.contains_key(&key) {
            // `WallT36_150O256` and `WallT36_150R22O256` share identical countries, places, spacing and way
            // costs (differing only in `roads.rise`), so survey/way/cut geometry depends only on `(seed, square)`.
            let geom_key = (case.seed, case.square);
            if !self.wall_geom_cache.contains_key(&geom_key) {
                let map = &self.maps[case.map as usize];
                let (mut asked, mut near) = (Box::new(Asked::new()), NearLinks::NONE);
                let mut routing = Box::new(Routing::new());
                let mut links = Vec::new();
                let (corner, narrow) = (case.square.map(|n| n * SQUARE), |n: i64| i32::try_from(n).expect("near"));
                let mut survey = Survey::new_mode::<false>(map, case.seed, case.square, &mut asked).expect("places");
                survey.near_links_mode::<false>(&mut near);
                for &ends in near.as_slice() {
                    let main = survey.is_main_mode::<false>(ends[0], ends[1]);
                    let places = ends.map(|sq| survey.place_mode::<false>(sq));
                    let wanted = if main {
                        survey.places.centre.and_then(|c| c.joined_by)
                    } else {
                        places.iter().filter_map(|p| survey.places.asks(p.kind)).min()
                    };
                    let Some(wanted) = wanted else { continue };
                    let line = Line::between(places[0].at, places[1].at);
                    let (first, last) = if main {
                        (survey.lean_mode::<false>(ends[0], ends[1]), survey.lean_mode::<false>(ends[1], ends[0]))
                    } else {
                        (0, 0)
                    };
                    survey.sample_way_lands_mode::<false>(&line, &mut routing);
                    let narrow_axis = |n: i64| i16::try_from(n).expect("axis fits i16");
                    let mut road = LinkRoad {
                        ends: ends.map(|e| e.map(narrow)),
                        start: [0, 1].map(|i| narrow((places[0].at[i] - corner[i]) * Q)),
                        axis: line.axis.map(narrow_axis),
                        len: narrow(line.len),
                        stages: line.stages as u8,
                        main,
                        ..LinkRoad::NONE
                    };
                    let mut dummy = Counts::NONE;
                    routing.way_mode::<false>(&line, &map.way.expect("way"), first, last, &mut road.side, &mut dummy);
                    let road = road.with_line();
                    let radius = places.map(|p| survey.places.level_radius(p.kind));
                    let tests = survey.sample_cut_lands_mode::<false>(&line, &road, radius, &mut routing);
                    let mut station_land = [0i32; STATIONS];
                    for (i, slot) in station_land.iter_mut().enumerate().take(line.stages + 1) {
                        *slot = routing.land[i][(i64::from(road.side[i]) + (LANES / 2) as i64) as usize];
                    }
                    links.push(WallLink {
                        line,
                        station_land,
                        under: Box::new(routing.under),
                        road,
                        tests,
                        places,
                        radius,
                        ends,
                        wanted,
                    });
                }
                let natural_links = near.as_slice().len();
                self.wall_geom_cache.insert(geom_key, WallGeom { asked, links, natural_links });
            }
            let g = &self.wall_geom_cache[&geom_key];
            let ws =
                WallSquare { case, asked: g.asked.clone(), links: g.links.clone(), natural_links: g.natural_links };
            let cap = CallCapture { want: CallCapture::TUNNELS, ..CallCapture::default() };
            let ((counts, digest, laid_roads), mut captured) = with_capture(cap, || self.run_wall_square::<true>(&ws));
            captured.look_calls.sort_unstable();
            captured.look_calls.dedup();
            captured.link_calls.sort_unstable();
            captured.link_calls.dedup();
            captured.reserve_calls.sort_unstable();
            captured.reserve_calls.dedup();
            self.wall_cache.insert(
                key,
                CachedWall {
                    ws,
                    counts,
                    digest,
                    laid_roads,
                    mouth_calls: captured.mouth_calls,
                    look_calls: captured.look_calls,
                    link_calls: captured.link_calls,
                    reserve_calls: captured.reserve_calls,
                    room_calls: captured.room_calls,
                },
            );
        }
        &self.wall_cache[&key]
    }

    fn ensure_lone_cache(&mut self) -> &LoneCache {
        if self.lone_cache.is_none() {
            let mut offsets: Vec<[i64; 2]> = (-2..=2)
                .flat_map(|dz| (-2..=2).map(move |dx| [dx, dz]))
                .filter(|&[dx, dz]| dx != 0 || dz != 0)
                .collect();
            offsets.sort_by_key(|&[dx, dz]| Reverse(dx.abs().max(dz.abs())));
            let (mut adj_asked, mut adj_routing, mut adj_tunnels) =
                (Box::new(Asked::new()), Box::new(Routing::new()), Box::new(Tunnels::new()));
            let mut adj_near = NearLinks::NONE;
            let (mut entries, mut neutral) = (Vec::with_capacity(LONE_CASES.len()), true);
            let (mut unique_lone_roads, mut lone_near_args, mut lone_near_whole) = (Vec::new(), Vec::new(), 0u32);
            for &case in &LONE_CASES {
                let (mut list, natural_roads, natural_links) = {
                    let cl = self.ensure_lay(case);
                    (cl.list.clone(), cl.natural_roads, cl.natural_links)
                };
                let (mut base_list, mut base_counts) = (list.clone(), Counts::NONE);
                let mut base_noise = super::noise::NoiseCache::new();
                base_list.add_lone_mode::<true>(
                    &self.maps[case.map as usize],
                    case.seed,
                    &mut base_noise,
                    &mut base_counts,
                );
                let mut seen: BTreeSet<[[i32; 2]; 2]> = list.roads[..list.road_count].iter().map(|r| r.ends).collect();
                'pad: for &[dx, dz] in &offsets {
                    let adj = [case.square[0] + dx, case.square[1] + dz];
                    let map = &self.maps[case.map as usize];
                    let mut survey = Survey::new_mode::<false>(map, case.seed, adj, &mut adj_asked).expect("places");
                    survey.near_links_mode::<false>(&mut adj_near);
                    let shift = [dx * SQUARE * Q, dz * SQUARE * Q];
                    for &ends in adj_near.as_slice() {
                        if list.road_count >= 12 {
                            break 'pad;
                        }
                        if seen.contains(&ends.map(|e| e.map(|v| v as i32))) {
                            continue;
                        }
                        if let Some(mut road) = survey.lay_mode::<false>(&mut adj_routing, &mut adj_tunnels, ends) {
                            seen.insert(road.ends);
                            road.start =
                                [0, 1].map(|i| i32::try_from(i64::from(road.start[i]) + shift[i]).expect("shift"));
                            road.finish_aabb();
                            list.roads[list.road_count] = road;
                            list.road_count += 1;
                        }
                    }
                }
                assert_eq!(list.road_count, 12, "lone square {:?} could not be padded to 12 real roads", case.square);
                let ls = LoneSquare { case, list, natural_roads, natural_links };
                let cap = CallCapture { want: CallCapture::LONE_NEAR, ..CallCapture::default() };
                let ((padded_counts, digest), mut captured) = with_capture(cap, || self.run_lone_square::<true>(&ls));
                let padded = &self.scratch.list;
                neutral &= padded.lone_count == base_list.lone_count
                    && padded.lone[..padded.lone_count] == base_list.lone[..base_list.lone_count]
                    && padded_counts.lone_node_lands == base_counts.lone_node_lands
                    && padded_counts.lone_floor_points == base_counts.lone_floor_points;
                let road_offset = u8::try_from(unique_lone_roads.len()).expect("lone roads fit u8");
                unique_lone_roads.extend_from_slice(&ls.list.roads[..ls.list.road_count]);
                captured.lone_near_calls.sort_unstable();
                captured.lone_near_calls.dedup();
                for (local_idx, pt) in captured.lone_near_calls {
                    lone_near_args.push((road_offset + local_idx, pt));
                }
                lone_near_whole += captured.lone_near_hits;
                entries.push((ls, padded_counts, digest));
            }
            self.lone_cache = Some(LoneCache { entries, unique_lone_roads, lone_near_args, lone_near_whole, neutral });
        }
        self.lone_cache.as_ref().expect("lone cache")
    }

    /// Deduplicates captured `near_a_mouth_mode` calls preserving each call's exact captured
    /// `(road.bores, road.bored, lengths, t)` state.
    fn build_mouth_pool(raw: &[CapturedMouth]) -> MouthPool {
        let mut seen = BTreeSet::new();
        let mut tun_idx_by_len: BTreeMap<[i32; HELD], usize> = BTreeMap::new();
        let mut road_idx_by_key: BTreeMap<(usize, [[i32; 2]; MAX_BORES], u8), usize> = BTreeMap::new();
        let (mut tunnels, mut roads, mut args, mut gains) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (road, lengths, t, gain) in raw {
            let key = (road.bores, road.bored, **lengths, *t);
            if !seen.insert(key) {
                continue;
            }
            let tun_idx = *tun_idx_by_len.entry(**lengths).or_insert_with(|| {
                let idx = tunnels.len();
                let mut tun = Box::new(Tunnels::new());
                tun.lengths = **lengths;
                tunnels.push(tun);
                idx
            });
            let road_idx = *road_idx_by_key.entry((tun_idx, road.bores, road.bored)).or_insert_with(|| {
                let idx = roads.len();
                roads.push((tun_idx, *road));
                idx
            });
            args.push((road_idx, *t));
            gains.push(*gain);
        }
        MouthPool { tunnels, roads, args, gains }
    }

    /// Deduplicates captured `build_stage_mask` `(NearLink, mid, limit)` calls into an indexed table.
    fn build_look_pool(mut raw: Vec<LookCall>) -> LookPool {
        raw.sort_unstable();
        raw.dedup();
        let mut unique_links = Vec::new();
        let mut look_args = Vec::with_capacity(raw.len());
        let mut prev: Option<(NearLink, u32)> = None;
        for (nl, pt, lim) in raw {
            let idx = match prev {
                Some((last, idx)) if last == nl => idx,
                _ => {
                    let idx = u32::try_from(unique_links.len()).expect("unique look links fit u32");
                    unique_links.push(nl);
                    prev = Some((nl, idx));
                    idx
                }
            };
            look_args.push((idx, pt, lim));
        }
        (unique_links, look_args)
    }

    /// Deduplicates captured `free_mode` `(NearLink, point)` calls into an indexed table so
    /// `unique_links` stays compact while every distinct real call appears once.
    fn build_link_pool(mut raw: Vec<(NearLink, [i32; 2])>) -> (Vec<NearLink>, Vec<(u32, [i32; 2])>) {
        raw.sort_unstable();
        raw.dedup();
        let mut unique_links = Vec::new();
        let mut link_args = Vec::with_capacity(raw.len());
        let mut prev: Option<(NearLink, u32)> = None;
        for (nl, pt) in raw {
            let idx = match prev {
                Some((last, idx)) if last == nl => idx,
                _ => {
                    let idx = u32::try_from(unique_links.len()).expect("unique links fit u32");
                    unique_links.push(nl);
                    prev = Some((nl, idx));
                    idx
                }
            };
            link_args.push((idx, pt));
        }
        (unique_links, link_args)
    }

    /// Deduplicates captured `has_room_cell` `(LinkRoad, half_width, bore)` calls into an indexed table.
    fn build_room_pool(raw: &[RoomCall]) -> RoomPool {
        type RoadKey = ([[i32; 2]; 2], [i32; 2], [i16; 2], i32, u8, u8, [i8; STATIONS], [i32; STATIONS]);
        let mut road_idx_by_key: BTreeMap<RoadKey, u32> = BTreeMap::new();
        let mut seen: BTreeSet<(u32, u8, [i32; 2])> = BTreeSet::new();
        let (mut roads, mut args) = (Vec::new(), Vec::new());
        for &(road, hw, bore) in raw {
            let key = (road.ends, road.start, road.axis, road.len, road.stages, road.kind, road.side, road.height);
            let idx = *road_idx_by_key.entry(key).or_insert_with(|| {
                let idx = u32::try_from(roads.len()).expect("unique room roads fit u32");
                roads.push(road);
                idx
            });
            if seen.insert((idx, hw, bore)) {
                args.push((idx, hw, bore));
            }
        }
        (roads, args)
    }

    fn blend_and_fade_active(&self, squares: &[SquareInfo]) -> bool {
        squares.iter().all(|info| {
            let map = &self.maps[SPECS.iter().position(|sp| sp.name == info.map).expect("known map")];
            let [x, z] = info.square.map(|n| n * SQUARE + SQUARE / 2);
            let d2 = i128::from(x) * i128::from(x) + i128::from(z) * i128::from(z);
            let _ = map.country(info.seed, x, z);
            map.countries.len() == 8
                && map.blend == MAX_BLEND
                && map.start == Some(Start { country: 0, calm: 0, fade: MAX_FADE })
                && d2 > 0
                && d2 < i128::from(MAX_FADE) * i128::from(MAX_FADE)
        })
    }

    fn collect_lay_phase(
        &mut self,
        phase: &'static str,
        list: &[RealCase],
        acc: &mut PhaseAcc,
    ) -> (Vec<CachedLaySquare>, bool) {
        let (mut out, mut bored_seen) = (Vec::with_capacity(list.len()), false);
        for &case in list {
            let cl = self.ensure_lay(case);
            acc.squares.push(SquareInfo::of(phase, case, cl.natural_links, Some(cl.natural_roads), None));
            add_counts(&mut acc.whole_counts, &cl.counts);
            acc.digest = mix(acc.digest, cl.digest as i64);
            bored_seen |= cl.list.roads[..cl.list.road_count].iter().any(|r| r.bored > 0);
            acc.raw_mouths.extend(cl.mouth_calls.iter().cloned());
            acc.raw_looks.extend_from_slice(&cl.look_calls);
            acc.raw_links.extend_from_slice(&cl.link_calls);
            acc.raw_reserves.extend_from_slice(&cl.reserve_calls);
            acc.raw_rooms.extend_from_slice(&cl.room_calls);
            out.push(cl.sq.clone());
        }
        (out, bored_seen)
    }

    fn collect_wall_phase(&mut self, list: &[RealCase], acc: &mut PhaseAcc) -> Vec<WallSquare> {
        let mut out = Vec::with_capacity(list.len());
        for &case in list {
            let cw = self.ensure_wall(case);
            acc.squares.push(SquareInfo::of("wall+bore", case, cw.ws.natural_links, Some(cw.laid_roads), None));
            add_counts(&mut acc.whole_counts, &cw.counts);
            acc.digest = mix(acc.digest, cw.digest as i64);
            acc.raw_mouths.extend(cw.mouth_calls.iter().cloned());
            acc.raw_looks.extend_from_slice(&cw.look_calls);
            acc.raw_links.extend_from_slice(&cw.link_calls);
            acc.raw_reserves.extend_from_slice(&cw.reserve_calls);
            acc.raw_rooms.extend_from_slice(&cw.room_calls);
            out.push(cw.ws.clone());
        }
        out
    }

    fn collect_lone_phase(&mut self, acc: &mut PhaseAcc) -> (Vec<LoneSquare>, LoneCache) {
        let lc = self.ensure_lone_cache().clone();
        let mut out = Vec::with_capacity(lc.entries.len());
        for (ls, l_counts, l_digest) in &lc.entries {
            acc.squares.push(SquareInfo::of(
                "lone",
                ls.case,
                ls.natural_links,
                Some(ls.natural_roads),
                Some(ls.list.road_count),
            ));
            add_counts(&mut acc.whole_counts, l_counts);
            acc.digest = mix(acc.digest, *l_digest as i64);
            out.push(ls.clone());
        }
        (out, lc)
    }

    /// Prepares the real-square phases, captures distinct real make-up arguments, calibrates call counts,
    /// and verifies every witness and isolation invariant.
    #[must_use]
    pub fn prepare(&mut self, targets: &Targets) -> Prepared {
        let all_maps_valid = validate_all_maps().is_ok();
        let sc = self.ensure_survey_cache().clone();
        let mut acc = PhaseAcc {
            squares: sc.infos,
            whole_counts: sc.counts,
            digest: mix(OFFSET_BASIS, sc.digest as i64),
            raw_mouths: Vec::new(),
            raw_looks: Vec::new(),
            raw_links: Vec::new(),
            raw_reserves: Vec::new(),
            raw_rooms: Vec::new(),
        };
        let (cover_squares, bored_road_in_cover) = self.collect_lay_phase("cover", &COVER_CASES, &mut acc);
        let (way_squares, _) = self.collect_lay_phase("way+cut", &WAY_CASES, &mut acc);
        let wall_squares = self.collect_wall_phase(&WALL_CASES, &mut acc);
        let (lone_squares, lone_cache) = self.collect_lone_phase(&mut acc);
        let mouths = Self::build_mouth_pool(&acc.raw_mouths);
        let (look_links, look_args) = Self::build_look_pool(acc.raw_looks);
        let (unique_links, link_test_args) = Self::build_link_pool(acc.raw_links);
        let (room_roads, room_args) = Self::build_room_pool(&acc.raw_rooms);
        let mut reserve_args = acc.raw_reserves;
        reserve_args.sort_unstable();
        reserve_args.dedup();
        let blend_and_fade_active = self.blend_and_fade_active(&acc.squares);
        let (wc, tc) = (acc.whole_counts, targets.counts);
        let need_calls = |empty: bool, target: u32, whole: u32| {
            if empty { 0 } else { usize::try_from(target.saturating_sub(whole)).expect("u32") }
        };
        let (look_calls, link_test_calls, reserve_calls, room_calls) = (
            need_calls(look_args.is_empty(), tc.links_looked, wc.links_looked),
            need_calls(link_test_args.is_empty(), tc.link_tests, wc.link_tests),
            need_calls(reserve_args.is_empty(), tc.reserve_tests, wc.reserve_tests),
            need_calls(room_args.is_empty(), tc.room_checks, wc.room_checks),
        );
        let lone_near_target = tc.lone_node_lands * tc.near_links + tc.lone_clear_roads;
        let lone_near_calls =
            need_calls(lone_cache.lone_near_args.is_empty(), lone_near_target, lone_cache.lone_near_whole);
        let lone_near_all_full = !lone_cache.lone_near_args.is_empty()
            && lone_cache
                .lone_near_args
                .iter()
                .all(|&(idx, pt)| lone_cache.unique_lone_roads[usize::from(idx)].near(pt.map(i64::from)).is_some());
        let report = Self::initial_report(
            *targets,
            wc,
            lone_cache.lone_near_whole,
            lone_near_calls,
            lone_near_target,
            acc.squares,
            [all_maps_valid, blend_and_fade_active, bored_road_in_cover, lone_cache.neutral, lone_near_all_full],
        );
        let prep = Prepared {
            report,
            survey_seek_windows: sc.seek_windows,
            survey_asked: sc.asked,
            cover_squares,
            way_squares,
            wall_squares,
            lone_squares,
            partner_calls: calls_for(&sc.partner_gains, tc.third_places.saturating_sub(wc.third_places)),
            partner_args: sc.partner_args,
            window_scan_calls: calls_for(&sc.window_scan_gains, tc.window_scans.saturating_sub(wc.window_scans)),
            window_scan_args: sc.window_scan_args,
            centre_scan_calls: calls_for(&sc.centre_scan_gains, tc.centre_scans.saturating_sub(wc.centre_scans)),
            centre_scan_args: sc.centre_scan_args,
            mouth_calls: calls_for(&mouths.gains, tc.mouth_checks.saturating_sub(wc.mouth_checks)),
            mouth_tunnels: mouths.tunnels,
            mouth_roads: mouths.roads,
            mouth_args: mouths.args,
            look_links,
            look_args,
            look_calls,
            unique_links,
            link_test_args,
            link_test_calls,
            reserve_args,
            reserve_calls,
            room_roads,
            room_args,
            room_calls,
            unique_lone_roads: lone_cache.unique_lone_roads,
            lone_near_args: lone_cache.lone_near_args,
            lone_near_calls,
        };
        self.finalize_prepared(prep, acc.digest)
    }

    fn initial_report(
        targets: Targets,
        whole_counts: Counts,
        lone_near_whole: u32,
        lone_near_calls: usize,
        lone_near_target: u32,
        squares: Vec<SquareInfo>,
        [valid, fade, bored, neutral, full]: [bool; 5],
    ) -> Report {
        Report {
            targets,
            whole_counts,
            makeup_counts: Counts::NONE,
            total_counts: Counts::NONE,
            lone_near_whole,
            lone_near_makeup: u32::try_from(lone_near_calls).expect("u32"),
            lone_near_target,
            digest: 0,
            squares,
            witnesses: Witnesses {
                checks: [
                    ("all_maps_valid", valid),
                    ("blend_and_fade_active", fade),
                    ("bored_road_in_cover", bored),
                    ("lone_padding_neutral", neutral),
                    ("lone_near_full_projections", full),
                    ("", false),
                    ("", false),
                    ("", false),
                    ("", false),
                    ("", false),
                ],
            },
            makeup_pool_sizes: [("", 0, 0); 9],
        }
    }

    fn finalize_prepared(&mut self, mut prep: Prepared, mut digest: u64) -> Prepared {
        let whole_counts = prep.report.whole_counts;
        let (makeup_counts, isolated) = self.run_makeups::<true>(&prep, &mut digest, None);
        let mut total_counts = whole_counts;
        add_counts(&mut total_counts, &makeup_counts);

        let (target_lands, total_lands) = (prep.report.targets.counts.lands(), total_counts.lands());
        (prep.report.makeup_counts, prep.report.total_counts, prep.report.digest) =
            (makeup_counts, total_counts, digest);
        prep.report.makeup_pool_sizes = [
            ("third_places", prep.partner_args.len(), prep.partner_calls),
            ("window_scans", prep.window_scan_args.len(), prep.window_scan_calls),
            ("centre_scans", prep.centre_scan_args.len(), prep.centre_scan_calls),
            ("mouth_checks", prep.mouth_args.len(), prep.mouth_calls),
            ("links_looked", prep.look_args.len(), prep.look_calls),
            ("link_tests", prep.link_test_args.len(), prep.link_test_calls),
            ("reserve_tests", prep.reserve_args.len(), prep.reserve_calls),
            ("room_checks", prep.room_args.len(), prep.room_calls),
            ("lone_near", prep.lone_near_args.len(), prep.lone_near_calls),
        ];
        prep.report.witnesses.checks[5..].copy_from_slice(&[
            ("profile_rejected_seen", total_counts.profile_rejected >= 1),
            ("bores_rejected_seen", total_counts.bores_rejected >= 1),
            ("cover_rejected_seen", total_counts.cover_rejected >= 1),
            ("makeups_isolated", isolated),
            (
                "lands_within_tenth",
                total_lands >= target_lands && u64::from(total_lands) * 10 <= u64::from(target_lands) * 11,
            ),
        ]);
        prep
    }

    /// Runs the full batch with `COUNT = false` (the exact shipped instantiation, zero allocations).
    pub fn run_uncounted(&mut self, prep: &Prepared) -> u64 {
        let (_, mut digest) = self.run_whole_phases::<false>(prep, None);
        let _ = self.run_makeups::<false>(prep, &mut digest, None);
        digest
    }

    /// Measures each whole phase and each make-up separately using an injected thread-CPU clock.
    pub fn profile_phases(
        &mut self,
        prep: &Prepared,
        mut clock: impl FnMut() -> Option<Duration>,
    ) -> [(TimingSlot, Duration); TimingSlot::ALL.len()] {
        let mut times = [Duration::ZERO; TimingSlot::ALL.len()];
        let mut runner = PhaseTimer { clock: &mut clock, times: &mut times };
        let (_, mut digest) = self.run_whole_phases::<false>(prep, Some(&mut runner));
        let _ = self.run_makeups::<false>(prep, &mut digest, Some(&mut runner));
        black_box(digest);
        std::array::from_fn(|i| (TimingSlot::ALL[i], times[i]))
    }

    fn profile_one_link(
        survey: &mut Survey<'_>,
        routing: &mut Routing,
        tunnels: &mut Tunnels,
        ends: [Square; 2],
        lp: &mut LayProfile<'_>,
    ) -> Option<LinkRoad> {
        let (corner, narrow) = (survey.square.map(|n| n * SQUARE), |n: i64| i32::try_from(n).expect("near"));
        let (map, costs, mut dummy) = (survey.map, survey.map.way.expect("way"), Counts::NONE);

        let t0 = (lp.clock)();
        let main = survey.is_main_mode::<false>(ends[0], ends[1]);
        let places = ends.map(|p| survey.place_mode::<false>(p));
        let wanted = if main {
            survey.places.centre.and_then(|c| c.joined_by)
        } else {
            places.iter().filter_map(|p| survey.places.asks(p.kind)).min()
        };
        let Some(wanted) = wanted else {
            lp.add(|s| &mut s.places, t0);
            return None;
        };
        let [a, b] = places;
        let line = Line::between(a.at, b.at);
        let (first, last) = if main {
            (survey.lean_mode::<false>(ends[0], ends[1]), survey.lean_mode::<false>(ends[1], ends[0]))
        } else {
            (0, 0)
        };
        lp.add(|s| &mut s.places, t0);

        let t0 = (lp.clock)();
        survey.sample_way_lands_mode::<false>(&line, routing);
        let narrow_axis = |n: i64| i16::try_from(n).expect("axis fits i16");
        let mut road = LinkRoad {
            ends: ends.map(|end| end.map(narrow)),
            start: [0, 1].map(|i| narrow((a.at[i] - corner[i]) * Q)),
            axis: line.axis.map(narrow_axis),
            len: narrow(line.len),
            stages: line.stages as u8,
            main,
            ..LinkRoad::NONE
        };
        routing.way_mode::<false>(&line, &costs, first, last, &mut road.side, &mut dummy);
        let mut road = road.with_line();
        lp.add(|s| &mut s.ways, t0);

        let t0 = (lp.clock)();
        let radius = places.map(|p| survey.places.level_radius(p.kind));
        let tests = survey.sample_cut_lands_mode::<false>(&line, &road, radius, routing);
        lp.add(|s| &mut s.cuts, t0);

        let t0 = (lp.clock)();
        tunnels.start_mode::<false>(&mut dummy);
        let (heights, mut laid) = ([a.height, b.height], None);
        for (kind, wish) in map.roads.iter().enumerate().skip(wanted) {
            road.kind = kind as u8;
            road.clear_bores();
            if routing.profile_mode::<false>(&mut road, wish.rise, heights, radius, None, &mut dummy)
                && routing.within_cut_mode::<false>(&road, tests, wish.cut * Q, &mut dummy)
            {
                laid = Some(road);
                break;
            }
            if wish.tunnel != 0
                && routing.profile_mode::<false>(&mut road, wish.rise, heights, radius, Some(wish.cut * Q), &mut dummy)
            {
                let sought = Sought { line: &line, under: &routing.under[..tests], places, radius, ends };
                if tunnels.bore_mode::<false>(survey, &sought, &mut road) {
                    laid = Some(road);
                    break;
                }
            }
        }
        lp.add(|s| &mut s.walls_bores_covers, t0);
        laid
    }

    fn profile_one_whole_lay(&mut self, sq: &CachedLaySquare, lp: &mut LayProfile<'_>) {
        let (map, s) = (&self.maps[sq.case.map as usize], &mut *self.scratch);
        let t0 = (lp.clock)();
        s.asked = *sq.asked;
        s.asked.noise.reset_seed(sq.case.seed);
        (s.list.square, s.list.place_count, s.list.road_count, s.list.lone_count) = (sq.case.square, 0, 0, 0);
        let mut survey = Survey {
            map,
            places: map.places.as_ref().expect("places"),
            seed: sq.case.seed,
            square: sq.case.square,
            asked: &mut s.asked,
        };
        survey.near_links_mode::<false>(&mut s.near);
        lp.add(|sp| &mut sp.places, t0);

        for &ends in s.near.as_slice() {
            if let Some(road) = Self::profile_one_link(&mut survey, &mut s.routing, &mut s.tunnels, ends, lp) {
                s.list.roads[s.list.road_count] = road;
                s.list.road_count += 1;
            }
        }

        let t0 = (lp.clock)();
        s.list.roads[..s.list.road_count].sort_unstable_by_key(|road| (Reverse(road.kind), road.ends));
        let (corner, places) = (sq.case.square.map(|n| n * SQUARE), map.places.as_ref().expect("places"));
        for near_sq in Rect::neighbours(sq.case.square).squares() {
            s.list.places[s.list.place_count] = ListPlace::of(&survey.place_mode::<false>(near_sq), places, corner);
            s.list.place_count += 1;
        }
        lp.add(|sp| &mut sp.places, t0);
        black_box(&s.list);
    }

    /// Profile-only sub-phase breakdown of `TimingSlot::CoverWholeLays` (never called in timed runs):
    /// splits the cover whole-lay squares into `ways`, `cuts`, `walls_bores_covers`, and `places`
    /// using the exact `COUNT = false` generator functions.
    pub fn profile_cover_whole_lays(
        &mut self,
        prep: &Prepared,
        mut clock: impl FnMut() -> Option<Duration>,
    ) -> WholeLaySplit {
        let mut split = WholeLaySplit::default();
        let mut lp = LayProfile { split: &mut split, clock: &mut clock };
        for sq in &prep.cover_squares {
            self.profile_one_whole_lay(sq, &mut lp);
        }
        split
    }

    /// Times `batch_size` `land()` reads in the adversarial 8-country `blend = 1024` + active `start`-fade map.
    pub fn one_land_batch(&self, batch: u32, batch_size: u32) -> i64 {
        let map = &self.maps[MapId::CoverHw7_180 as usize];
        let mut acc = 0i64;
        for n in batch * batch_size..(batch + 1) * batch_size {
            let (x, z) = (200_000 + i64::from(n % 512) * 97, 200_000 + i64::from(n / 512) * 97);
            acc = acc.wrapping_add(black_box(map.land(5, x, z)));
        }
        acc
    }

    fn run_whole_phases<const COUNT: bool>(
        &mut self,
        prep: &Prepared,
        mut timer: Option<&mut PhaseTimer<'_>>,
    ) -> (Counts, u64) {
        let (mut counts, mut digest) = (Counts::NONE, OFFSET_BASIS);

        let t0 = timer.as_mut().and_then(|t| t.start());
        let (c, d) = self.run_survey_phase::<COUNT>(&prep.survey_asked[0], &prep.survey_seek_windows);
        if COUNT {
            add_counts(&mut counts, &c);
        }
        digest = mix(digest, d as i64);
        if let Some(t) = timer.as_mut() {
            t.record(TimingSlot::SurveyAndMains, t0);
        }

        for (slot, list) in
            [(TimingSlot::CoverWholeLays, &prep.cover_squares), (TimingSlot::WayAndCutLay, &prep.way_squares)]
        {
            let t0 = timer.as_mut().and_then(|t| t.start());
            for sq in list {
                let (c, d) = self.run_cached_lay::<COUNT>(sq);
                if COUNT {
                    add_counts(&mut counts, &c);
                }
                digest = mix(digest, d as i64);
            }
            if let Some(t) = timer.as_mut() {
                t.record(slot, t0);
            }
        }

        let t0 = timer.as_mut().and_then(|t| t.start());
        for ws in &prep.wall_squares {
            let (c, d, _) = self.run_wall_square::<COUNT>(ws);
            if COUNT {
                add_counts(&mut counts, &c);
            }
            digest = mix(digest, d as i64);
        }
        if let Some(t) = timer.as_mut() {
            t.record(TimingSlot::WallAndBoreLoop, t0);
        }

        let t0 = timer.as_mut().and_then(|t| t.start());
        for ls in &prep.lone_squares {
            let (c, d) = self.run_lone_square::<COUNT>(ls);
            if COUNT {
                add_counts(&mut counts, &c);
            }
            digest = mix(digest, d as i64);
        }
        if let Some(t) = timer.as_mut() {
            t.record(TimingSlot::LoneBuildings, t0);
        }

        (counts, digest)
    }

    fn run_survey_phase<const COUNT: bool>(
        &mut self,
        survey_asked0: &Asked,
        seek_windows: &[(Square, Axis)],
    ) -> (Counts, u64) {
        let (mut counts, mut digest) = (Counts::NONE, OFFSET_BASIS);
        for &case in &SURVEY_CASES {
            let (c, d, _) = self.run_survey_cold::<COUNT>(case);
            if COUNT {
                add_counts(&mut counts, &c);
            }
            digest = mix(digest, d as i64);
        }
        let (c_seek, d_seek) = self.run_survey_seek::<COUNT>(survey_asked0, seek_windows);
        if COUNT {
            add_counts(&mut counts, &c_seek);
        }
        digest = mix(digest, d_seek as i64);
        (counts, digest)
    }

    fn run_survey_cold<const COUNT: bool>(&mut self, case: RealCase) -> (Counts, u64, usize) {
        let (map, s) = (&self.maps[case.map as usize], &mut *self.scratch);
        let mut digest = OFFSET_BASIS;
        let mut survey = Survey::new_mode::<COUNT>(map, case.seed, case.square, &mut s.asked).expect("places");
        survey.near_links_mode::<COUNT>(&mut s.near);
        for &ends in s.near.as_slice() {
            let main = survey.is_main_mode::<COUNT>(ends[0], ends[1]);
            let (p0, p1) = (survey.place_mode::<COUNT>(ends[0]), survey.place_mode::<COUNT>(ends[1]));
            let lean = if main {
                survey.lean_mode::<COUNT>(ends[0], ends[1]) ^ survey.lean_mode::<COUNT>(ends[1], ends[0])
            } else {
                0
            };
            s.tunnels.load_mode::<COUNT>(&mut survey, ends);
            black_box(&s.tunnels);
            digest = mix(digest, p0.height ^ p1.height ^ lean ^ s.tunnels.link_count as i64);
        }
        for sq in Rect::neighbours(case.square).squares() {
            digest = mix(digest, survey.place_mode::<COUNT>(sq).height);
        }
        let counts = if COUNT { survey.asked.counts } else { Counts::NONE };
        let links = s.near.as_slice().len();
        black_box((&s.asked, &s.near));
        (counts, digest, links)
    }

    fn run_survey_seek<const COUNT: bool>(
        &mut self,
        survey_asked0: &Asked,
        seek_windows: &[(Square, Axis)],
    ) -> (Counts, u64) {
        let (case, s) = (SURVEY_CASES[0], &mut *self.scratch);
        let map = &self.maps[case.map as usize];
        s.asked = *survey_asked0;
        s.asked.clear_windows();
        if COUNT {
            s.asked.counts = Counts::NONE;
        }
        let mut survey = Survey {
            map,
            places: map.places.as_ref().expect("places"),
            seed: case.seed,
            square: case.square,
            asked: &mut s.asked,
        };
        for &(reg, axis) in seek_windows {
            survey.seek_mode::<COUNT>(reg, axis);
        }
        let digest =
            mix(OFFSET_BASIS, i64::from(survey.asked.is_marked(case.square, [case.square[0] + 1, case.square[1]])));
        let counts = if COUNT { survey.asked.counts } else { Counts::NONE };
        black_box(&s.asked);
        (counts, digest)
    }

    fn run_cached_lay<const COUNT: bool>(&mut self, sq: &CachedLaySquare) -> (Counts, u64) {
        let (map, s) = (&self.maps[sq.case.map as usize], &mut *self.scratch);
        s.asked = *sq.asked;
        s.asked.noise.reset_seed(sq.case.seed);
        if COUNT {
            s.asked.counts = Counts::NONE;
        }
        (s.list.square, s.list.place_count, s.list.road_count, s.list.lone_count) = (sq.case.square, 0, 0, 0);
        let mut survey = Survey {
            map,
            places: map.places.as_ref().expect("places"),
            seed: sq.case.seed,
            square: sq.case.square,
            asked: &mut s.asked,
        };
        survey.near_links_mode::<COUNT>(&mut s.near);
        for &ends in s.near.as_slice() {
            if let Some(road) = survey.lay_mode::<COUNT>(&mut s.routing, &mut s.tunnels, ends) {
                s.list.roads[s.list.road_count] = road;
                s.list.road_count += 1;
            }
        }
        s.list.roads[..s.list.road_count].sort_unstable_by_key(|road| (Reverse(road.kind), road.ends));
        let (corner, places) = (sq.case.square.map(|n| n * SQUARE), map.places.as_ref().expect("places"));
        for near_sq in Rect::neighbours(sq.case.square).squares() {
            s.list.places[s.list.place_count] = ListPlace::of(&survey.place_mode::<COUNT>(near_sq), places, corner);
            s.list.place_count += 1;
        }
        let mut digest = mix(OFFSET_BASIS, s.list.road_count as i64);
        for r in &s.list.roads[..s.list.road_count] {
            digest = mix(digest, i64::from(r.kind) ^ i64::from(r.bored) ^ i64::from(r.height[0]));
        }
        let counts = if COUNT { survey.asked.counts } else { Counts::NONE };
        black_box((&s.list, &s.routing, &s.tunnels));
        (counts, digest)
    }

    fn run_wall_square<const COUNT: bool>(&mut self, ws: &WallSquare) -> (Counts, u64, usize) {
        let (map, s) = (&self.maps[ws.case.map as usize], &mut *self.scratch);
        s.asked = *ws.asked;
        s.asked.noise.reset_seed(ws.case.seed);
        if COUNT {
            s.asked.counts = Counts::NONE;
        }
        let mut survey = Survey {
            map,
            places: map.places.as_ref().expect("places"),
            seed: ws.case.seed,
            square: ws.case.square,
            asked: &mut s.asked,
        };
        let (mut digest, mut laid_here) = (OFFSET_BASIS, 0usize);
        for link in &ws.links {
            for (i, &val) in link.station_land.iter().enumerate().take(link.line.stages + 1) {
                s.routing.land[i][(i64::from(link.road.side[i]) + (LANES / 2) as i64) as usize] = val;
            }
            s.routing.under = *link.under;
            let (mut road, heights, mut laid) = (link.road, [link.places[0].height, link.places[1].height], false);
            s.tunnels.start_mode::<COUNT>(&mut survey.asked.counts);
            for (kind, wish) in map.roads.iter().enumerate().skip(link.wanted) {
                road.kind = kind as u8;
                road.clear_bores();
                if COUNT {
                    survey.asked.counts.resets += MAX_BORES as u32;
                }
                let c = &mut survey.asked.counts;
                if s.routing.profile_mode::<COUNT>(&mut road, wish.rise, heights, link.radius, None, c)
                    && s.routing.within_cut_mode::<COUNT>(&road, link.tests, wish.cut * Q, c)
                {
                    laid = true;
                    break;
                }
                if wish.tunnel != 0
                    && s.routing.profile_mode::<COUNT>(
                        &mut road,
                        wish.rise,
                        heights,
                        link.radius,
                        Some(wish.cut * Q),
                        &mut survey.asked.counts,
                    )
                {
                    let sought = Sought {
                        line: &link.line,
                        under: &s.routing.under[..link.tests],
                        places: link.places,
                        radius: link.radius,
                        ends: link.ends,
                    };
                    if s.tunnels.bore_mode::<COUNT>(&mut survey, &sought, &mut road) {
                        laid = true;
                        break;
                    }
                }
            }
            laid_here += usize::from(laid);
            digest = mix(digest, i64::from(laid) ^ i64::from(road.kind) ^ i64::from(road.bored));
            black_box((&road, &s.tunnels));
        }
        let counts = if COUNT { survey.asked.counts } else { Counts::NONE };
        black_box(&s.asked);
        (counts, digest, laid_here)
    }

    fn run_lone_square<const COUNT: bool>(&mut self, ls: &LoneSquare) -> (Counts, u64) {
        let (map, s) = (&self.maps[ls.case.map as usize], &mut *self.scratch);
        s.list = *ls.list;
        s.asked.noise.reset_seed(ls.case.seed);
        let mut counts = Counts::NONE;
        s.list.add_lone_mode::<COUNT>(map, ls.case.seed, &mut s.asked.noise, &mut counts);
        let mut digest = mix(OFFSET_BASIS, s.list.lone_count as i64);
        for b in &s.list.lone[..s.list.lone_count] {
            digest = mix(digest, i64::from(b.floor) ^ i64::from(b.at[0]) ^ i64::from(b.at[1]));
        }
        black_box(&s.list);
        (counts, digest)
    }

    fn run_asked_makeups<const COUNT: bool>(
        &mut self,
        prep: &Prepared,
        mut on_done: impl FnMut(TimingSlot, &str, Option<Duration>, Counts, i64, &mut Option<&mut PhaseTimer<'_>>),
        timer: &mut Option<&mut PhaseTimer<'_>>,
    ) {
        // 2. window_scans: `Asked::seek_mode` on distinct real cached Survey windows.
        let t0 = timer.as_mut().and_then(|t| t.start());
        if prep.window_scan_calls > 0 {
            let (s, mut c, mut acc) = (&mut *self.scratch, Counts::NONE, 0i64);
            for idx in 0..2 {
                *s.survey_asked[idx] = *prep.survey_asked[idx];
                if COUNT {
                    s.survey_asked[idx].counts = Counts::NONE;
                }
            }
            for i in 0..prep.window_scan_calls {
                let (idx, reg, south) = prep.window_scan_args[i % prep.window_scan_args.len()];
                acc += i64::from(black_box(s.survey_asked[idx].seek_mode::<COUNT>(reg, south)));
            }
            if COUNT {
                for a in &s.survey_asked {
                    add_counts(&mut c, &a.counts);
                }
            }
            on_done(TimingSlot::MakeupWindowScans, "window_scans", t0, c, acc, timer);
        }

        // 3. centre_scans: `Survey::centre_of_mode` on distinct real cached Survey regions.
        let t0 = timer.as_mut().and_then(|t| t.start());
        if prep.centre_scan_calls > 0 {
            let (s, mut c, mut acc) = (&mut *self.scratch, Counts::NONE, 0i64);
            for idx in 0..2 {
                *s.survey_asked[idx] = *prep.survey_asked[idx];
                if COUNT {
                    s.survey_asked[idx].counts = Counts::NONE;
                }
            }
            for i in 0..prep.centre_scan_calls {
                let (idx, reg) = prep.centre_scan_args[i % prep.centre_scan_args.len()];
                let case = SURVEY_CASES[idx];
                let map = &self.maps[case.map as usize];
                let mut survey = Survey {
                    map,
                    places: map.places.as_ref().expect("places"),
                    seed: case.seed,
                    square: case.square,
                    asked: &mut s.survey_asked[idx],
                };
                let centre = black_box(survey.centre_of_mode::<COUNT>(reg));
                acc = acc.wrapping_add(centre[0] ^ centre[1]);
            }
            if COUNT {
                for a in &s.survey_asked {
                    add_counts(&mut c, &a.counts);
                }
            }
            on_done(TimingSlot::MakeupCentreScans, "centre_scans", t0, c, acc, timer);
        }
    }

    fn run_tunnel_makeups<const COUNT: bool>(
        prep: &Prepared,
        room: &mut [[[i32; 2]; 6]; 6],
        mut on_done: impl FnMut(TimingSlot, &str, Option<Duration>, Counts, i64, &mut Option<&mut PhaseTimer<'_>>),
        timer: &mut Option<&mut PhaseTimer<'_>>,
    ) {
        // 4. mouth_checks: `Tunnels::near_a_mouth_mode` on distinct real bored Cover `(road, t)` pairs.
        let t0 = timer.as_mut().and_then(|t| t.start());
        if prep.mouth_calls > 0 {
            let (mut c, mut acc) = (Counts::NONE, 0i64);
            for i in 0..prep.mouth_calls {
                let (road_idx, t) = prep.mouth_args[i % prep.mouth_args.len()];
                let (tun_idx, ref road) = prep.mouth_roads[road_idx];
                let mut checked = 0u32;
                acc +=
                    i64::from(black_box(prep.mouth_tunnels[tun_idx].near_a_mouth_mode::<COUNT>(road, t, &mut checked)));
                if COUNT {
                    c.mouth_checks += checked;
                }
            }
            on_done(TimingSlot::MakeupMouthChecks, "mouth_checks", t0, c, acc, timer);
        }

        // 5. links_looked: `NearLink::off_at_least` at stage-mask limit on distinct real captures.
        let t0 = timer.as_mut().and_then(|t| t.start());
        if prep.look_calls > 0 {
            let (mut c, mut acc) = (Counts::NONE, 0i64);
            for i in 0..prep.look_calls {
                let (nl_idx, pt, lim) = prep.look_args[i % prep.look_args.len()];
                let nl = &prep.look_links[nl_idx as usize];
                let mid = [i64::from(pt[0]), i64::from(pt[1])];
                acc = acc.wrapping_add(i64::from(black_box(nl.off_at_least(mid, i64::from(lim)))));
                if COUNT {
                    c.links_looked += 1;
                }
            }
            on_done(TimingSlot::MakeupLinksLooked, "links_looked", t0, c, acc, timer);
        }

        // 6. link_tests: `NearLink::check_clear` (`ends_near` + `off_at_least`) on distinct real pairs.
        let t0 = timer.as_mut().and_then(|t| t.start());
        if prep.link_test_calls > 0 {
            let (mut c, mut acc) = (Counts::NONE, 0i64);
            for i in 0..prep.link_test_calls {
                let (nl_idx, pt) = prep.link_test_args[i % prep.link_test_args.len()];
                let nl = &prep.unique_links[nl_idx as usize];
                let point = [i64::from(pt[0]), i64::from(pt[1])];
                let square = point.map(|at| at.div_euclid(SQUARE * Q));
                acc = acc.wrapping_add(i64::from(black_box(nl.check_clear(square, point, CLEAR * Q))));
                if COUNT {
                    c.link_tests += 1;
                }
            }
            on_done(TimingSlot::MakeupLinkTests, "link_tests", t0, c, acc, timer);
        }

        // 7. reserve_tests: `tunnel::reserve_clear` on distinct real `(ListPlace, point)` captures.
        let t0 = timer.as_mut().and_then(|t| t.start());
        if prep.reserve_calls > 0 {
            let (mut c, mut acc) = (Counts::NONE, 0i64);
            for i in 0..prep.reserve_calls {
                let (ref place, pt) = prep.reserve_args[i % prep.reserve_args.len()];
                let point = [i64::from(pt[0]), i64::from(pt[1])];
                acc = acc.wrapping_add(i64::from(black_box(reserve_clear(place, point))));
                if COUNT {
                    c.reserve_tests += 1;
                }
            }
            on_done(TimingSlot::MakeupReserveTests, "reserve_tests", t0, c, acc, timer);
        }

        // 8. room_checks: `tunnel::has_room_cell` on distinct real `(LinkRoad, half_width, bore)` captures.
        let t0 = timer.as_mut().and_then(|t| t.start());
        if prep.room_calls > 0 {
            let (mut c, mut acc) = (Counts::NONE, 0i64);
            for i in 0..prep.room_calls {
                let (road_idx, hw, bore) = prep.room_args[i % prep.room_args.len()];
                let road = &prep.room_roads[road_idx as usize];
                let ok = black_box(tunnel::has_room_cell(room, road, i64::from(hw), bore.map(i64::from)));
                acc = acc.wrapping_add(i64::from(ok));
                if COUNT {
                    c.room_checks += 1;
                }
            }
            on_done(TimingSlot::MakeupRoomChecks, "room_checks", t0, c, acc, timer);
        }
    }

    fn run_makeups<const COUNT: bool>(
        &mut self,
        prep: &Prepared,
        digest: &mut u64,
        mut timer: Option<&mut PhaseTimer<'_>>,
    ) -> (Counts, bool) {
        let (mut total, mut isolated) = (Counts::NONE, true);
        let mut record_makeup = |slot: TimingSlot,
                                 row: &str,
                                 t0: Option<Duration>,
                                 c: Counts,
                                 acc: i64,
                                 timer: &mut Option<&mut PhaseTimer<'_>>| {
            *digest = mix(*digest, acc);
            if COUNT {
                isolated &= isolated_to(&c, row);
                add_counts(&mut total, &c);
            }
            if let Some(t) = timer.as_mut() {
                t.record(slot, t0);
            }
        };

        // 1. third_places: `partners_mode` on distinct real Survey origins.
        let t0 = timer.as_mut().and_then(|t| t.start());
        if prep.partner_calls > 0 {
            let (mut c, mut acc) = (Counts::NONE, 0u64);
            for i in 0..prep.partner_calls {
                let (idx, origin) = prep.partner_args[i % prep.partner_args.len()];
                let asked = &prep.survey_asked[idx];
                let mut tried = 0u32;
                acc ^= u64::from(black_box(partners_mode::<COUNT>(origin, |sq| asked.cached_spot(sq), &mut tried)).0);
                if COUNT {
                    c.third_places += tried;
                }
            }
            record_makeup(TimingSlot::MakeupThirdPlaces, "third_places", t0, c, acc as i64, &mut timer);
        }

        // 2 & 3. window_scans & centre_scans on distinct real cached Survey state.
        self.run_asked_makeups::<COUNT>(prep, &mut record_makeup, &mut timer);

        // 4–8. mouth_checks, links_looked, link_tests, reserve_tests & room_checks.
        Self::run_tunnel_makeups::<COUNT>(prep, &mut self.scratch.tunnels.room, &mut record_makeup, &mut timer);

        // 9. lone_near: `LinkRoad::near` on distinct real full-projection calls (`near.is_some()`),
        //    pricing all `14 336 * 12 + 12 288 = 184 320` looks at the cap (0 growth on `Counts`).
        let t0 = timer.as_mut().and_then(|t| t.start());
        if prep.lone_near_calls > 0 {
            let (mut acc, len) = (0i64, prep.lone_near_args.len());
            for i in 0..prep.lone_near_calls {
                let (road_idx, pt) = prep.lone_near_args[i % len];
                let near =
                    black_box(prep.unique_lone_roads[usize::from(road_idx)].near([i64::from(pt[0]), i64::from(pt[1])]));
                if let Some(n) = near {
                    acc = acc.wrapping_add(n.away ^ n.height);
                }
            }
            record_makeup(TimingSlot::MakeupLoneNear, "", t0, Counts::NONE, acc, &mut timer);
        }

        (total, isolated)
    }
}

impl Default for Plan {
    fn default() -> Self {
        Self::new()
    }
}

struct PhaseTimer<'a> {
    clock: &'a mut dyn FnMut() -> Option<Duration>,
    times: &'a mut [Duration; TimingSlot::ALL.len()],
}

impl PhaseTimer<'_> {
    fn start(&mut self) -> Option<Duration> {
        (self.clock)()
    }

    fn record(&mut self, slot: TimingSlot, started: Option<Duration>) {
        if let (Some(t0), Some(t1)) = (started, (self.clock)()) {
            self.times[slot as usize] += t1.saturating_sub(t0);
        }
    }
}

/// Checks `sub_counts` identity for test coverage of the macro-generated arithmetic.
#[cfg(test)]
pub(super) fn counts_diff(a: &Counts, b: &Counts) -> Counts {
    sub_counts(a, b)
}
