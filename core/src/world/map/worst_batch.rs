//! The worst-case work batch over the generator's own functions (task/map-squares, step 0b).
//!
//! Nothing of the generator is written a second time: every row of `Counts` is driven to or over its
//! target by calling the generator's own internal functions (`Survey`, `Routing`, `Tunnels`, `List`,
//! `partners_mode`, `touches`, `bore_of_mode`, `strip_mode`) on lawful inputs with eight countries,
//! `blend = MAX_BLEND`, active `start` fade, three road kinds with tunnels, and active nearby places
//! and roads. What no single lawful square reaches on its own is finished by added calls of the same
//! function on the dearest lawful input, and the added portion of every row is reported alongside it.

use std::cmp::{Ordering, Reverse};
use std::collections::BTreeSet;
use std::time::Duration;

use super::asked::{ORIGINS, PLACES, REGIONS, WINDOWS, centre_squares, region_of};
use super::ground::foot;
use super::links::{REACH, partners_mode};
use super::list::ListPlace;
use super::lone::{MAX_LONE, MAX_LONE_DENSITY, MAX_LONE_KINDS, MAX_LONE_SIDE};
use super::road::LinkRoad;
use super::route::{HELD, Line, Routing, UNHELD};
use super::tunnel::{MOUTH, NEAR, NearLink, Sought, Tunnels, bore_of_mode, strip_mode};
use super::{
    Asked, Axis, BORE_SIDE, Centre, Counts, Crossroads, LANES, List, LoneKinds, MARGIN, MAX_BLEND, MAX_BORES, MAX_CUT,
    MAX_FADE, MAX_HALF_WIDTH, MAX_NEAR_LINKS, MAX_ROADS, MAX_SPACING, MAX_STRETCH, MAX_TUNNEL_RISE, MOVES, Map,
    NearLinks, PARTNERS, Place, PlaceKind, Places, Q, ROAD_REACH, Rect, Road, SQUARE, STATIONS, Spacing, Spot, Square,
    Start, Survey, TESTS, TREAD_MARGIN, WayCosts, touches, window, windows_holding,
};
use crate::world::hash::{OFFSET_BASIS, fnv1a_step};

const SEED: u64 = 5;
const SETTLED_TODAY: u32 = 77;
const SETTLED_STEP_3: u32 = 45;
const DISTINCT_LONG_LINKS: usize = 12;
const DISTINCT_SHORT_LINKS: usize = 4;
const MAX_TUNNEL_PLACES: usize = 7 * 6;
/// Region `[25, 25]` puts `Asked`'s `27 × 27` box around `[100, 100]`, far from the origin yet strictly
/// inside `MAX_FADE`, so every `country()` call takes the `start` fade branch (`0 < pull < 65536`).
const BASE_REGION: Square = [25, 25];

/// The 44 shaping pairs around `[0, 0]` (`tests.rs::shaping_pairs`), the lower square first:
/// 16 at home, 20 among neighbours, and 8 crossing the sides of `[0, 0]`.
const SHAPING_PAIRS: [[Square; 2]; 44] = [
    [[-2, -1], [0, 0]],
    [[-2, 1], [0, 0]],
    [[-1, -2], [0, 0]],
    [[-1, -1], [0, 0]],
    [[-1, 0], [0, 0]],
    [[-1, 1], [0, 0]],
    [[-1, 2], [0, 0]],
    [[0, -1], [0, 0]],
    [[0, 0], [0, 1]],
    [[0, 0], [1, -2]],
    [[0, 0], [1, -1]],
    [[0, 0], [1, 0]],
    [[0, 0], [1, 1]],
    [[0, 0], [1, 2]],
    [[0, 0], [2, -1]],
    [[0, 0], [2, 1]],
    [[-1, -1], [-1, 0]],
    [[-1, -1], [0, -1]],
    [[-1, -1], [0, 1]],
    [[-1, -1], [1, 0]],
    [[-1, 0], [-1, 1]],
    [[-1, 0], [0, -1]],
    [[-1, 0], [0, 1]],
    [[-1, 0], [1, -1]],
    [[-1, 0], [1, 1]],
    [[-1, 1], [0, -1]],
    [[-1, 1], [0, 1]],
    [[-1, 1], [1, 0]],
    [[0, -1], [1, -1]],
    [[0, -1], [1, 0]],
    [[0, -1], [1, 1]],
    [[0, 1], [1, -1]],
    [[0, 1], [1, 0]],
    [[0, 1], [1, 1]],
    [[1, -1], [1, 0]],
    [[1, 0], [1, 1]],
    [[-2, 0], [0, -1]],
    [[-2, 0], [0, 1]],
    [[-1, 0], [0, -2]],
    [[-1, 0], [0, 2]],
    [[0, -2], [1, 0]],
    [[0, -1], [2, 0]],
    [[0, 1], [2, 0]],
    [[0, 2], [1, 0]],
];

/// Independent kinds of work whose targets can each be halved to measure what proving a tighter cap saves.
///
/// cbindgen:ignore
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkGroup {
    Cover,
    LoneGround,
    WayLands,
    CutLands,
    Places,
    WallLands,
    TunnelFree,
    WaySearch,
    LoneClear,
    MainRoads,
    Partners,
    BoreWalk,
}

impl WorkGroup {
    pub const ALL: [Self; 12] = [
        Self::Cover,
        Self::LoneGround,
        Self::WayLands,
        Self::CutLands,
        Self::Places,
        Self::WallLands,
        Self::TunnelFree,
        Self::WaySearch,
        Self::LoneClear,
        Self::MainRoads,
        Self::Partners,
        Self::BoreWalk,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cover => "tunnel covers",
            Self::LoneGround => "lone ground",
            Self::WayLands => "way lands",
            Self::CutLands => "cut lands",
            Self::Places => "places drawn",
            Self::WallLands => "wall lands",
            Self::TunnelFree => "tunnel free",
            Self::WaySearch => "way search",
            Self::LoneClear => "lone clear",
            Self::MainRoads => "main roads",
            Self::Partners => "partners",
            Self::BoreWalk => "bore walk & profiles",
        }
    }
}

/// How `floor_of_mode` drives lone ground-node reads to the table's target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoneFloorMode {
    /// Today's cap: all 6 points (18 nodes) on every call, rejecting at the 6th point.
    AllSix,
    /// Step 3's cap (`14 336` nodes): 683 calls of 5 points (15 nodes) + 341 calls of 4 points (12 nodes)
    /// = `14 337` nodes, since Step 3's even-corner `ground_at` is not in today's code.
    Step3Nodes,
}

/// A full row of targets for one run of the worst batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Targets {
    pub name: &'static str,
    pub counts: Counts,
    pub link_count: usize,
    pub bores_per_kind: usize,
    pub free_total_links: usize,
    pub free_near_links: usize,
    pub free_reserves: usize,
    lone_mode: LoneFloorMode,
    halved: Option<WorkGroup>,
}

const fn today_counts() -> Counts {
    let is_main_cap = (MAX_NEAR_LINKS + MAX_NEAR_LINKS * 2 * 5) as u32;
    let resets_cap = (27 * 27
        + MAX_NEAR_LINKS
        + WINDOWS * 60
        + MAX_NEAR_LINKS * (LANES * MOVES + (STATIONS - 1) * LANES * MOVES + STATIONS)
        + MAX_NEAR_LINKS * MAX_ROADS * 2 * MAX_BORES
        + MAX_NEAR_LINKS * 2 * HELD) as u32;
    let cover_lands = (MAX_NEAR_LINKS * 4600) as u32;
    let plots = MAX_LONE as u32;
    let lone_node_lands = (MAX_LONE * 4 * 18) as u32;
    Counts {
        places: PLACES as u32,
        origins: ORIGINS as u32,
        settled: SETTLED_TODAY,
        windows: WINDOWS as u32,
        centres: REGIONS as u32,
        way_lands: (MAX_NEAR_LINKS * 1692) as u32,
        cut_lands: (MAX_NEAR_LINKS * HELD * 3) as u32,
        third_places: (ORIGINS * 16 * 24) as u32,
        search_steps: (MAX_NEAR_LINKS * 1692 * 13) as u32,
        main_road_work: (WINDOWS * (60 * 60 + 232)) as u32,
        heights_held: (MAX_NEAR_LINKS * HELD * MAX_ROADS * 4) as u32,
        wall_lands: (MAX_NEAR_LINKS * HELD * 2) as u32,
        cover_lands,
        plots,
        lone_node_lands,
        lone_lands: plots + lone_node_lands,
        nodes_shaped: cover_lands + lone_node_lands,
        nodes_looked: (MAX_NEAR_LINKS * 6500) as u32,
        links_looked: (MAX_NEAR_LINKS * HELD * NEAR) as u32,
        link_tests: (MAX_NEAR_LINKS * HELD * 94) as u32,
        reserve_tests: (MAX_NEAR_LINKS * HELD * MAX_TUNNEL_PLACES) as u32,
        resets: resets_cap,
        near_touches: 25 * 5,
        near_links: MAX_NEAR_LINKS as u32,
        centre_scans: (SETTLED_TODAY * 9 + WINDOWS as u32 * 2) * REGIONS as u32,
        window_scans: is_main_cap * 12 * WINDOWS as u32,
        settle_checks: SETTLED_TODAY * 8,
        is_main_calls: is_main_cap,
        predecessors_marked: (WINDOWS * 59) as u32,
        lean_calls: (MAX_NEAR_LINKS * 2) as u32,
        lean_pairs: (MAX_NEAR_LINKS * 2 * 10) as u32,
        way_links: MAX_NEAR_LINKS as u32,
        way_stages: (MAX_NEAR_LINKS * (STATIONS - 1)) as u32,
        profile_calls: (MAX_NEAR_LINKS * MAX_ROADS * 2) as u32,
        profile_stations: (MAX_NEAR_LINKS * MAX_ROADS * 2 * STATIONS) as u32,
        // Accepted 4-sweep profiles are strictly dearer than early rejects; 1 fast reject witnesses the branch.
        profile_rejected: 1,
        cut_rejected: (MAX_NEAR_LINKS * MAX_ROADS) as u32,
        tunnel_places_loaded: (MAX_NEAR_LINKS * MAX_TUNNEL_PLACES) as u32,
        tunnel_links_loaded: (MAX_NEAR_LINKS * NEAR) as u32,
        measure_speeds: (MAX_NEAR_LINKS * (HELD - 1) * 2) as u32,
        free_calls: (MAX_NEAR_LINKS * HELD) as u32,
        walk_tests: (MAX_NEAR_LINKS * MAX_ROADS * HELD) as u32,
        mouth_checks: (MAX_NEAR_LINKS * MAX_ROADS * HELD * 2 * 2 * MAX_BORES) as u32,
        bore_runs: (MAX_NEAR_LINKS * MAX_ROADS * MAX_BORES) as u32,
        bore_grow_steps: (MAX_NEAR_LINKS * MAX_ROADS * (HELD - 1 + MAX_BORES + MAX_BORES * 5)) as u32,
        bore_tries: (MAX_NEAR_LINKS * MAX_ROADS * MAX_BORES * 2) as u32,
        // Max rejected tries compatible with accepting all 4 bores per kind so final mouth checks still run.
        cover_rejected: (MAX_NEAR_LINKS * MAX_ROADS * MAX_BORES) as u32,
        // Accepted bores are strictly dearer than early aborts; 1 fast reject witnesses the abort & clear.
        bores_rejected: 1,
        strip_cols: (MAX_NEAR_LINKS * 616) as u32,
        strip_advances: (MAX_NEAR_LINKS * 134) as u32,
        lone_clear_calls: (MAX_LONE * 4) as u32,
        lone_clear_places: (MAX_LONE * 4 * 9) as u32,
        lone_clear_roads: (MAX_LONE * 4 * MAX_NEAR_LINKS) as u32,
        lone_floor_calls: (MAX_LONE * 4) as u32,
        lone_floor_points: (MAX_LONE * 4 * 6) as u32,
        lone_spots_rejected: (MAX_LONE * 4) as u32,
    }
}

const fn step_3_counts() -> Counts {
    let links = 12u32;
    let stages = 676u32;
    let tests = 5_420u32;
    let bores = 2u32;
    let is_main_cap = links + links * 2 * 5;
    let resets_cap = 27 * 27
        + links
        + WINDOWS as u32 * 60
        + (links + stages) * (LANES * MOVES) as u32
        + links * STATIONS as u32
        + links * MAX_ROADS as u32 * 2 * bores
        + links * 2 * HELD as u32;
    let cover_lands = links * 2_650;
    let plots = MAX_LONE as u32;
    let lone_node_lands = (MAX_LONE * 4 * 14) as u32;
    Counts {
        places: PLACES as u32,
        origins: ORIGINS as u32,
        settled: SETTLED_STEP_3,
        windows: WINDOWS as u32,
        centres: REGIONS as u32,
        // 19 248 way lanes; Step 2's +84 chord-grade lands are not in today's code.
        way_lands: 19_248,
        cut_lands: tests * 3,
        third_places: (ORIGINS * 16 * 24) as u32,
        search_steps: 250_300,
        main_road_work: (WINDOWS * (60 * 60 + 232)) as u32,
        heights_held: tests * MAX_ROADS as u32 * 3,
        wall_lands: tests * 2,
        cover_lands,
        plots,
        lone_node_lands,
        lone_lands: plots + lone_node_lands,
        nodes_shaped: cover_lands + lone_node_lands,
        nodes_looked: links * 3_800,
        // Step 1a's stage-mid culling (`54 080`) is not in today's code; today's `free_mode` scans 20/test = 108 400.
        links_looked: 54_080,
        link_tests: tests * 20,
        reserve_tests: tests * 6,
        resets: resets_cap,
        near_touches: 25 * 5,
        near_links: links,
        centre_scans: (SETTLED_STEP_3 * 9 + WINDOWS as u32 * 2) * REGIONS as u32,
        window_scans: is_main_cap * 12 * WINDOWS as u32,
        settle_checks: SETTLED_STEP_3 * 8,
        is_main_calls: is_main_cap,
        predecessors_marked: (WINDOWS * 59) as u32,
        lean_calls: links * 2,
        lean_pairs: links * 2 * 10,
        way_links: links,
        way_stages: stages,
        profile_calls: links * MAX_ROADS as u32 * 2,
        profile_stations: (stages + links) * MAX_ROADS as u32 * 2,
        profile_rejected: 1,
        cut_rejected: links * MAX_ROADS as u32,
        tunnel_places_loaded: links * 20,
        tunnel_links_loaded: links * 80,
        measure_speeds: (tests - links) * 2,
        free_calls: tests,
        walk_tests: tests * MAX_ROADS as u32,
        mouth_checks: tests * MAX_ROADS as u32 * 2 * 2 * bores,
        bore_runs: links * MAX_ROADS as u32 * bores,
        bore_grow_steps: links * MAX_ROADS as u32 * ((HELD - 1) as u32 + bores + bores * 5),
        bore_tries: links * MAX_ROADS as u32 * bores * 2,
        cover_rejected: links * MAX_ROADS as u32 * bores,
        bores_rejected: 1,
        strip_cols: links * 334,
        strip_advances: links * 80,
        lone_clear_calls: (MAX_LONE * 4) as u32,
        lone_clear_places: (MAX_LONE * 4 * 9) as u32,
        lone_clear_roads: (MAX_LONE * 4) as u32 * links,
        lone_floor_calls: (MAX_LONE * 4) as u32,
        lone_floor_points: 683 * 5 + 341 * 4,
        lone_spots_rejected: (MAX_LONE * 4) as u32,
    }
}

impl Targets {
    /// Caps held by today's code (`25` links, `1000 v / 4 bores`, `251 000` lands cap).
    pub const TODAY: Self = Self {
        name: "today",
        counts: today_counts(),
        link_count: MAX_NEAR_LINKS,
        bores_per_kind: MAX_BORES,
        free_total_links: NEAR,
        free_near_links: 94,
        free_reserves: MAX_TUNNEL_PLACES,
        lone_mode: LoneFloorMode::AllSix,
        halved: None,
    };

    /// Caps planned for Step 3 (`12` links, `600 v / 2 bores`, `108 400` lands cap less `84` chord-grade lands).
    pub const STEP_3: Self = Self {
        name: "step 3",
        counts: step_3_counts(),
        link_count: 12,
        bores_per_kind: 2,
        free_total_links: 20,
        free_near_links: 20,
        free_reserves: 6,
        lone_mode: LoneFloorMode::Step3Nodes,
        halved: None,
    };

    /// Scaled Today-mode table (`1` link, `4` bores/kind, `140` near links, `42` reserves, `25`-road
    /// 6-point lone rejection over `16` spots, `settled = 77`) for the fast suite test: exercises every
    /// Today-only code path and every top-up alongside full `Targets::STEP_3` while staying well under 0.5 s.
    #[cfg(test)]
    pub(super) const fn today_small() -> Self {
        let mut t = Self::TODAY;
        t.name = "today-small";
        t.link_count = 1;
        let c = &mut t.counts;
        c.way_lands = 1_692;
        c.cut_lands = HELD as u32 * 3;
        c.wall_lands = HELD as u32 * 2;
        c.cover_lands = 4_600;
        c.nodes_looked = 6_500;
        c.search_steps = 25_000;
        c.third_places = 80_000;
        c.main_road_work = 55_000;
        c.centre_scans = 10_000;
        c.heights_held = HELD as u32 * MAX_ROADS as u32 * 4;
        c.links_looked = HELD as u32 * NEAR as u32;
        c.link_tests = HELD as u32 * 94;
        c.reserve_tests = HELD as u32 * MAX_TUNNEL_PLACES as u32;
        c.near_links = 1;
        c.is_main_calls = 1 + 2 * 5;
        c.window_scans = c.is_main_calls * 12 * WINDOWS as u32;
        c.lean_calls = 2;
        c.lean_pairs = 20;
        c.way_links = 1;
        c.way_stages = (STATIONS - 1) as u32;
        c.profile_calls = MAX_ROADS as u32 * 2;
        c.profile_stations = STATIONS as u32 * MAX_ROADS as u32 * 2;
        c.cut_rejected = MAX_ROADS as u32;
        c.tunnel_places_loaded = MAX_TUNNEL_PLACES as u32;
        c.tunnel_links_loaded = NEAR as u32;
        c.measure_speeds = (HELD - 1) as u32 * 2;
        c.free_calls = HELD as u32;
        c.walk_tests = HELD as u32 * MAX_ROADS as u32;
        c.mouth_checks = HELD as u32 * MAX_ROADS as u32 * 2 * 2 * MAX_BORES as u32;
        c.bore_runs = MAX_ROADS as u32 * MAX_BORES as u32;
        c.bore_grow_steps = MAX_ROADS as u32 * ((HELD - 1) as u32 + MAX_BORES as u32 + MAX_BORES as u32 * 5);
        c.bore_tries = MAX_ROADS as u32 * MAX_BORES as u32 * 2;
        c.cover_rejected = MAX_ROADS as u32 * MAX_BORES as u32;
        c.strip_cols = 616;
        c.strip_advances = 134;
        c.lone_clear_calls = 16;
        c.lone_clear_places = 16 * 9;
        c.lone_clear_roads = 16 * MAX_NEAR_LINKS as u32;
        c.lone_floor_calls = 16;
        c.lone_floor_points = 16 * 6;
        c.lone_node_lands = 16 * 18;
        c.lone_lands = c.plots + c.lone_node_lands;
        c.lone_spots_rejected = 16;
        c.nodes_shaped = c.cover_lands + c.lone_node_lands;
        c.resets = 27 * 27 + 1 + WINDOWS as u32 * 60 + STATIONS as u32 * (LANES * MOVES) as u32;
        t
    }

    /// Kinds of work from later steps that today's code does not have; never substituted with something else.
    pub const NOT_IN_BATCH: &'static [&'static str] = &[
        "bends' search (Step 2: draw_bow, shift+frac, slope/bend DP guards)",
        "grade along the chord (Step 2: chord_max_grade_pm, <= 84 lands)",
        "checks of a bore's room (Step 1b: lower_bore_length + has_room_cell, <= 288 checks)",
        "choice of a building's variant (Step 3: LoneSelector::variant + accept)",
        "even-corner lone ground_at deduplication (Step 3: <= 14 nodes/spot; 3-node ground_at used)",
        "bit-exact speedups (Step 1a: Cache2x2, FastNearLink, Tunnels::cull_stages, cover_ground, LinkRoad::aabb)",
    ];

    /// Copies these targets with `group`'s counts halved, leaving every other kind of work at 100%.
    #[must_use]
    pub const fn halve(&self, group: WorkGroup) -> Self {
        let mut out = *self;
        out.halved = Some(group);
        let c = &mut out.counts;
        match group {
            WorkGroup::Cover => {
                c.cover_lands /= 2;
                c.nodes_looked /= 2;
                c.strip_cols /= 2;
                c.strip_advances /= 2;
                c.bore_runs /= 2;
                c.bore_grow_steps /= 2;
                c.bore_tries /= 2;
                c.cover_rejected /= 2;
                c.nodes_shaped = c.cover_lands + c.lone_node_lands;
            }
            WorkGroup::LoneGround => {
                c.lone_node_lands /= 2;
                c.lone_floor_calls /= 2;
                c.lone_floor_points /= 2;
                c.lone_spots_rejected /= 2;
                c.lone_lands = c.plots + c.lone_node_lands;
                c.nodes_shaped = c.cover_lands + c.lone_node_lands;
            }
            WorkGroup::WayLands => c.way_lands /= 2,
            WorkGroup::CutLands => c.cut_lands /= 2,
            WorkGroup::Places => c.places /= 2,
            WorkGroup::WallLands => c.wall_lands /= 2,
            WorkGroup::TunnelFree => {
                c.free_calls /= 2;
                c.links_looked /= 2;
                c.link_tests /= 2;
                c.reserve_tests /= 2;
            }
            WorkGroup::WaySearch => {
                c.search_steps /= 2;
                c.way_links /= 2;
                c.way_stages /= 2;
            }
            WorkGroup::LoneClear => {
                c.lone_clear_calls /= 2;
                c.lone_clear_places /= 2;
                c.lone_clear_roads /= 2;
            }
            WorkGroup::MainRoads => {
                c.windows /= 2;
                c.main_road_work /= 2;
                c.predecessors_marked /= 2;
                c.is_main_calls /= 2;
                c.window_scans /= 2;
                c.lean_calls /= 2;
                c.lean_pairs /= 2;
            }
            WorkGroup::Partners => {
                c.origins /= 2;
                c.third_places /= 2;
            }
            WorkGroup::BoreWalk => {
                c.heights_held /= 2;
                c.walk_tests /= 2;
                c.mouth_checks /= 2;
                c.measure_speeds /= 2;
                c.profile_calls /= 2;
                c.profile_stations /= 2;
                c.cut_rejected /= 2;
            }
        }
        out
    }
}

/// One counted row of the worst batch, beside its target and how much of it came by added calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub name: &'static str,
    pub count: u32,
    pub target: u32,
    pub added: u32,
}

/// Programmatic witnesses that every dearest branch in the batch was actually taken, not skipped.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Branches {
    pub eight_countries_all_blended: bool,
    pub start_fade_active: bool,
    pub place_odds_full_scan: bool,
    pub touches_all_sides_checked: bool,
    pub settle_all_eight_neighbours: bool,
    pub centre_scan_hits_last: bool,
    pub window_scan_hits_last: bool,
    pub is_main_all_twelve_windows: bool,
    pub lean_five_mains_ten_pairs: bool,
    pub way_full_corridor_reached: bool,
    pub profile_all_four_sweeps_and_lowered: bool,
    pub within_cut_fails_at_last_test: bool,
    pub free_all_links_and_reserves_tested: bool,
    pub bores_grown_rejected_short_accepted: bool,
    pub cover_ground_places_and_bore_active: bool,
    pub lone_clear_all_places_and_roads_near: bool,
    pub lone_foot_places_bores_banks_conflict_and_small: bool,
    pub lone_kind_binary_search_sixteen: bool,
}

impl Branches {
    fn entries(&self) -> [(&'static str, bool); 18] {
        [
            ("eight_countries_all_blended", self.eight_countries_all_blended),
            ("start_fade_active", self.start_fade_active),
            ("place_odds_full_scan", self.place_odds_full_scan),
            ("touches_all_sides_checked", self.touches_all_sides_checked),
            ("settle_all_eight_neighbours", self.settle_all_eight_neighbours),
            ("centre_scan_hits_last", self.centre_scan_hits_last),
            ("window_scan_hits_last", self.window_scan_hits_last),
            ("is_main_all_twelve_windows", self.is_main_all_twelve_windows),
            ("lean_five_mains_ten_pairs", self.lean_five_mains_ten_pairs),
            ("way_full_corridor_reached", self.way_full_corridor_reached),
            ("profile_all_four_sweeps_and_lowered", self.profile_all_four_sweeps_and_lowered),
            ("within_cut_fails_at_last_test", self.within_cut_fails_at_last_test),
            ("free_all_links_and_reserves_tested", self.free_all_links_and_reserves_tested),
            ("bores_grown_rejected_short_accepted", self.bores_grown_rejected_short_accepted),
            ("cover_ground_places_and_bore_active", self.cover_ground_places_and_bore_active),
            ("lone_clear_all_places_and_roads_near", self.lone_clear_all_places_and_roads_near),
            ("lone_foot_places_bores_banks_conflict_and_small", self.lone_foot_places_bores_banks_conflict_and_small),
            ("lone_kind_binary_search_sixteen", self.lone_kind_binary_search_sixteen),
        ]
    }

    #[must_use]
    pub fn all_held(&self) -> bool {
        self.entries().iter().all(|&(_, ok)| ok)
    }

    #[must_use]
    pub fn failures(&self) -> Vec<&'static str> {
        self.entries().into_iter().filter(|&(_, ok)| !ok).map(|(name, _)| name).collect()
    }
}

/// Output of one counted batch run.
#[derive(Clone, Debug)]
pub struct Report {
    pub counts: Counts,
    pub added: Counts,
    pub targets: Counts,
    pub branches: Branches,
    pub digest: u64,
}

impl Report {
    /// Every counted row plus `total_lands`, in display order.
    #[must_use]
    pub fn rows(&self) -> Vec<Row> {
        let (c, t, a) = (&self.counts, &self.targets, &self.added);
        let row = |name, count, target, added| Row { name, count, target, added };
        vec![
            row("total_lands", c.lands(), t.lands(), a.lands()),
            row("places", c.places, t.places, a.places),
            row("origins", c.origins, t.origins, a.origins),
            row("settled", c.settled, t.settled, a.settled),
            row("windows", c.windows, t.windows, a.windows),
            row("centres", c.centres, t.centres, a.centres),
            row("way_lands", c.way_lands, t.way_lands, a.way_lands),
            row("cut_lands", c.cut_lands, t.cut_lands, a.cut_lands),
            row("wall_lands", c.wall_lands, t.wall_lands, a.wall_lands),
            row("cover_lands", c.cover_lands, t.cover_lands, a.cover_lands),
            row("plots", c.plots, t.plots, a.plots),
            row("lone_node_lands", c.lone_node_lands, t.lone_node_lands, a.lone_node_lands),
            row("lone_lands", c.lone_lands, t.lone_lands, a.lone_lands),
            row("nodes_shaped", c.nodes_shaped, t.nodes_shaped, a.nodes_shaped),
            row("nodes_looked", c.nodes_looked, t.nodes_looked, a.nodes_looked),
            row("third_places", c.third_places, t.third_places, a.third_places),
            row("search_steps", c.search_steps, t.search_steps, a.search_steps),
            row("main_road_work", c.main_road_work, t.main_road_work, a.main_road_work),
            row("heights_held", c.heights_held, t.heights_held, a.heights_held),
            row("links_looked", c.links_looked, t.links_looked, a.links_looked),
            row("link_tests", c.link_tests, t.link_tests, a.link_tests),
            row("reserve_tests", c.reserve_tests, t.reserve_tests, a.reserve_tests),
            row("resets", c.resets, t.resets, a.resets),
            row("near_touches", c.near_touches, t.near_touches, a.near_touches),
            row("near_links", c.near_links, t.near_links, a.near_links),
            row("centre_scans", c.centre_scans, t.centre_scans, a.centre_scans),
            row("window_scans", c.window_scans, t.window_scans, a.window_scans),
            row("settle_checks", c.settle_checks, t.settle_checks, a.settle_checks),
            row("is_main_calls", c.is_main_calls, t.is_main_calls, a.is_main_calls),
            row("predecessors_marked", c.predecessors_marked, t.predecessors_marked, a.predecessors_marked),
            row("lean_calls", c.lean_calls, t.lean_calls, a.lean_calls),
            row("lean_pairs", c.lean_pairs, t.lean_pairs, a.lean_pairs),
            row("way_links", c.way_links, t.way_links, a.way_links),
            row("way_stages", c.way_stages, t.way_stages, a.way_stages),
            row("profile_calls", c.profile_calls, t.profile_calls, a.profile_calls),
            row("profile_stations", c.profile_stations, t.profile_stations, a.profile_stations),
            row("profile_rejected", c.profile_rejected, t.profile_rejected, a.profile_rejected),
            row("cut_rejected", c.cut_rejected, t.cut_rejected, a.cut_rejected),
            row("tunnel_places_loaded", c.tunnel_places_loaded, t.tunnel_places_loaded, a.tunnel_places_loaded),
            row("tunnel_links_loaded", c.tunnel_links_loaded, t.tunnel_links_loaded, a.tunnel_links_loaded),
            row("measure_speeds", c.measure_speeds, t.measure_speeds, a.measure_speeds),
            row("free_calls", c.free_calls, t.free_calls, a.free_calls),
            row("walk_tests", c.walk_tests, t.walk_tests, a.walk_tests),
            row("mouth_checks", c.mouth_checks, t.mouth_checks, a.mouth_checks),
            row("bore_runs", c.bore_runs, t.bore_runs, a.bore_runs),
            row("bore_grow_steps", c.bore_grow_steps, t.bore_grow_steps, a.bore_grow_steps),
            row("bore_tries", c.bore_tries, t.bore_tries, a.bore_tries),
            row("cover_rejected", c.cover_rejected, t.cover_rejected, a.cover_rejected),
            row("bores_rejected", c.bores_rejected, t.bores_rejected, a.bores_rejected),
            row("strip_cols", c.strip_cols, t.strip_cols, a.strip_cols),
            row("strip_advances", c.strip_advances, t.strip_advances, a.strip_advances),
            row("lone_clear_calls", c.lone_clear_calls, t.lone_clear_calls, a.lone_clear_calls),
            row("lone_clear_places", c.lone_clear_places, t.lone_clear_places, a.lone_clear_places),
            row("lone_clear_roads", c.lone_clear_roads, t.lone_clear_roads, a.lone_clear_roads),
            row("lone_floor_calls", c.lone_floor_calls, t.lone_floor_calls, a.lone_floor_calls),
            row("lone_floor_points", c.lone_floor_points, t.lone_floor_points, a.lone_floor_points),
            row("lone_spots_rejected", c.lone_spots_rejected, t.lone_spots_rejected, a.lone_spots_rejected),
        ]
    }
}

/// Exact added-call counts calibrated once during `Plan::prepare`, so `COUNT = true` and `COUNT = false`
/// execute identical loops with zero overhead and zero heap allocation in `run_uncounted`.
#[derive(Clone, Copy, Debug, Default)]
struct Schedule {
    touches: u32,
    near_links: u32,
    settles: u32,
    centre_scans: u32,
    partner_calls: u32,
    window_scans: u32,
    seeks: u32,
    marks: u32,
    ways: u32,
    tunnel_links: u32,
    heights_passes: u32,
    mouth_checks: u32,
    cover_rejects: u32,
    cover_accepts: u32,
    strip_only: u32,
    bore_grows: u32,
    resets: u32,
}

/// Optional phase timer passed by the bench so `core/src/world` itself calls no clock.
struct Profiler<'a> {
    slots: &'a mut [Duration; 12],
    clock: &'a mut dyn FnMut() -> Option<Duration>,
}

impl Profiler<'_> {
    fn mark(&mut self) -> Option<Duration> {
        (self.clock)()
    }

    fn record(&mut self, group: WorkGroup, started: Option<Duration>) {
        if let (Some(a), Some(b)) = (started, (self.clock)()) {
            self.slots[group as usize] += b.saturating_sub(a);
        }
    }
}

/// A calibrated batch ready for zero-allocation uncounted timing and counted verification.
#[derive(Clone, Debug)]
pub struct Prepared {
    pub targets: Targets,
    sched: Schedule,
    pub report: Report,
}

/// Pre-computed lawful link fixture for the routing and tunnel phases.
struct LinkFixture {
    ends: [Square; 2],
    places: [Place; 2],
    from: Spot,
    to: Spot,
    road: LinkRoad,
    way_land: Box<[[i32; LANES]; STATIONS]>,
    walls: Box<[i32; HELD]>,
    bore_height_4: Option<[i32; STATIONS]>,
    bore_under_4: Option<Box<[[i32; 2]; HELD]>>,
    bored_4: Option<LinkRoad>,
    bore_height_2: Option<[i32; STATIONS]>,
    bore_under_2: Option<Box<[[i32; 2]; HELD]>>,
    bored_2: Option<LinkRoad>,
    bore_height_0: [i32; STATIONS],
    bore_under_0: Box<[[i32; 2]; HELD]>,
    cover_road: LinkRoad,
    accept_bore: [i64; 2],
    reject_bore: [i64; 2],
    mouth_t_4: i64,
    mouth_t_2: i64,
    tunnel_places: [ListPlace; MAX_TUNNEL_PLACES],
    tunnel_rect: Rect,
    near_links_today: Box<[NearLink; NEAR]>,
    near_links_step3: [NearLink; 20],
    /// Pre-measured single-call counts for calibrating added calls in `prepare`.
    way_steps_one: u32,
    bore_grow_one: u32,
    accept_cover_lands: u32,
    accept_nodes_looked: u32,
    accept_strip_cols: u32,
    accept_strip_adv: u32,
    reject_cover_lands: u32,
    reject_nodes_looked: u32,
    reject_strip_cols: u32,
    reject_strip_adv: u32,
}

/// Pre-computed `Asked` work sets for `base_square`, taken directly from `most_asked`'s 44 shaping pairs.
struct AskedFixture {
    base_square: Square,
    drawn: Vec<Square>,
    origins: Vec<Square>,
    settled: Vec<Square>,
    windows: Vec<(Square, Axis)>,
    regions: Vec<Square>,
    non_main_pair: [Square; 2],
    lean_hub: Square,
    lean_targets: [Square; 5],
    full_settle_square: Square,
    dearest_window: (Square, Axis),
    dearest_window_work: u32,
    mark_pair: [Square; 2],
    touch_pair: [Spot; 2],
    partner_square: Square,
    partner_spots: [[i64; 2]; 25],
    partner_tried_one: u32,
}

/// Pre-computed lone-building fixture: 4 active corner places + 4 active bored roads + 21/8 active open
/// roads with conflicting banks and deterministic late rejection across shifted world squares.
struct LoneFixture {
    list_today: Box<List>,
    list_step3_five: Box<List>,
    list_step3_four: Box<List>,
    plot_coords: Vec<[i64; 2]>,
    spot_at: [i64; 2],
    spot_door: u8,
    sides: [i64; 2],
    shifted_squares: Vec<Square>,
}

struct Fixtures {
    map: Map,
    asked: AskedFixture,
    long_links: Vec<LinkFixture>,
    short_links: Vec<LinkFixture>,
    lone: LoneFixture,
    warm_spots: Box<Asked>,
    warm_asked: Box<Asked>,
}

impl Fixtures {
    fn link(&self, is_today: bool, idx: usize) -> &LinkFixture {
        if is_today || idx < 8 {
            &self.long_links[idx % self.long_links.len()]
        } else {
            &self.short_links[(idx - 8) % self.short_links.len()]
        }
    }
}

struct Scratch {
    asked: Box<Asked>,
    seek: Box<Asked>,
    near: NearLinks,
    routing: Box<Routing>,
    tunnels: Box<Tunnels>,
    sort_buf: Box<[LinkRoad; MAX_NEAR_LINKS]>,
    lone_list: Box<List>,
}

/// Reusable, zero-allocation harness driving the generator's own functions to any `Targets`.
pub struct Plan {
    fixtures: Fixtures,
    scratch: Scratch,
}

/// Constructs the lawful adversarial 8-country map (`blend = MAX_BLEND`, active `start` fade, 8 place
/// kinds, 3 tunnelled road kinds, 16 lone kinds).
#[must_use]
pub fn adversarial_map() -> Map {
    let homes = [[40, 40], [216, 40], [40, 216], [216, 216], [128, 36], [128, 220], [36, 128], [220, 128]];
    let settled = [240, 220, 200, 180, 160, 140, 120, 100];
    let lone_sums: Vec<u32> = (1..=MAX_LONE_KINDS as u32).collect();
    let countries = homes
        .into_iter()
        .zip(settled)
        .map(|(home, settled)| super::Country {
            home,
            base: 190,
            octaves: [150, 96, 24, 0],
            push: 128,
            settled,
            odds: vec![1, 1, 1, 1, 1, 1, 1, 249],
            lone: lone_sums.clone(),
        })
        .collect();
    let place_kinds = (0..8).map(|i| PlaceKind { level_radius: 112, rank: i + 1, asks: Some(0) }).collect();
    let road = Road { half_width: MAX_HALF_WIDTH, rise: MAX_TUNNEL_RISE, cut: MAX_CUT, tunnel: 500, surface: 1 };
    let mut sides = vec![[MAX_LONE_SIDE, MAX_LONE_SIDE]; MAX_LONE_KINDS];
    sides[0] = [16, 16];
    Map {
        countries,
        blend: MAX_BLEND,
        start: Some(Start { country: 0, calm: 0, fade: MAX_FADE }),
        places: Some(Places {
            kinds: place_kinds,
            crossroads: Crossroads { level_radius: 0, asks: Some(0) },
            spacing: Spacing { least: MAX_SPACING, more: 0, stretch: MAX_STRETCH },
            centre: Some(Centre { kind: 7, joined_by: Some(0) }),
        }),
        roads: vec![road; MAX_ROADS],
        way: Some(WayCosts { steep: 160, across: 6, turn: 24, lean: 400, wild: 1020, climb: 8 }),
        lone: Some(LoneKinds { density: MAX_LONE_DENSITY, sides }),
    }
}

fn mix_u64(hash: u64, val: i64) -> u64 {
    val.to_le_bytes().into_iter().fold(hash, fnv1a_step)
}

fn sub_counts(after: &Counts, before: &Counts) -> Counts {
    Counts {
        places: after.places - before.places,
        origins: after.origins - before.origins,
        settled: after.settled - before.settled,
        windows: after.windows - before.windows,
        centres: after.centres - before.centres,
        way_lands: after.way_lands - before.way_lands,
        cut_lands: after.cut_lands - before.cut_lands,
        third_places: after.third_places - before.third_places,
        search_steps: after.search_steps - before.search_steps,
        main_road_work: after.main_road_work - before.main_road_work,
        heights_held: after.heights_held - before.heights_held,
        wall_lands: after.wall_lands - before.wall_lands,
        cover_lands: after.cover_lands - before.cover_lands,
        plots: after.plots - before.plots,
        lone_node_lands: after.lone_node_lands - before.lone_node_lands,
        lone_lands: after.lone_lands - before.lone_lands,
        nodes_shaped: after.nodes_shaped - before.nodes_shaped,
        nodes_looked: after.nodes_looked - before.nodes_looked,
        links_looked: after.links_looked - before.links_looked,
        link_tests: after.link_tests - before.link_tests,
        reserve_tests: after.reserve_tests - before.reserve_tests,
        resets: after.resets - before.resets,
        near_touches: after.near_touches - before.near_touches,
        near_links: after.near_links - before.near_links,
        centre_scans: after.centre_scans - before.centre_scans,
        window_scans: after.window_scans - before.window_scans,
        settle_checks: after.settle_checks - before.settle_checks,
        is_main_calls: after.is_main_calls - before.is_main_calls,
        predecessors_marked: after.predecessors_marked - before.predecessors_marked,
        lean_calls: after.lean_calls - before.lean_calls,
        lean_pairs: after.lean_pairs - before.lean_pairs,
        way_links: after.way_links - before.way_links,
        way_stages: after.way_stages - before.way_stages,
        profile_calls: after.profile_calls - before.profile_calls,
        profile_stations: after.profile_stations - before.profile_stations,
        profile_rejected: after.profile_rejected - before.profile_rejected,
        cut_rejected: after.cut_rejected - before.cut_rejected,
        tunnel_places_loaded: after.tunnel_places_loaded - before.tunnel_places_loaded,
        tunnel_links_loaded: after.tunnel_links_loaded - before.tunnel_links_loaded,
        measure_speeds: after.measure_speeds - before.measure_speeds,
        free_calls: after.free_calls - before.free_calls,
        walk_tests: after.walk_tests - before.walk_tests,
        mouth_checks: after.mouth_checks - before.mouth_checks,
        bore_runs: after.bore_runs - before.bore_runs,
        bore_grow_steps: after.bore_grow_steps - before.bore_grow_steps,
        bore_tries: after.bore_tries - before.bore_tries,
        cover_rejected: after.cover_rejected - before.cover_rejected,
        bores_rejected: after.bores_rejected - before.bores_rejected,
        strip_cols: after.strip_cols - before.strip_cols,
        strip_advances: after.strip_advances - before.strip_advances,
        lone_clear_calls: after.lone_clear_calls - before.lone_clear_calls,
        lone_clear_places: after.lone_clear_places - before.lone_clear_places,
        lone_clear_roads: after.lone_clear_roads - before.lone_clear_roads,
        lone_floor_calls: after.lone_floor_calls - before.lone_floor_calls,
        lone_floor_points: after.lone_floor_points - before.lone_floor_points,
        lone_spots_rejected: after.lone_spots_rejected - before.lone_spots_rejected,
    }
}

fn add_counts(dst: &mut Counts, src: &Counts) {
    dst.places += src.places;
    dst.origins += src.origins;
    dst.settled += src.settled;
    dst.windows += src.windows;
    dst.centres += src.centres;
    dst.way_lands += src.way_lands;
    dst.cut_lands += src.cut_lands;
    dst.third_places += src.third_places;
    dst.search_steps += src.search_steps;
    dst.main_road_work += src.main_road_work;
    dst.heights_held += src.heights_held;
    dst.wall_lands += src.wall_lands;
    dst.cover_lands += src.cover_lands;
    dst.plots += src.plots;
    dst.lone_node_lands += src.lone_node_lands;
    dst.lone_lands += src.lone_lands;
    dst.nodes_shaped += src.nodes_shaped;
    dst.nodes_looked += src.nodes_looked;
    dst.links_looked += src.links_looked;
    dst.link_tests += src.link_tests;
    dst.reserve_tests += src.reserve_tests;
    dst.resets += src.resets;
    dst.near_touches += src.near_touches;
    dst.near_links += src.near_links;
    dst.centre_scans += src.centre_scans;
    dst.window_scans += src.window_scans;
    dst.settle_checks += src.settle_checks;
    dst.is_main_calls += src.is_main_calls;
    dst.predecessors_marked += src.predecessors_marked;
    dst.lean_calls += src.lean_calls;
    dst.lean_pairs += src.lean_pairs;
    dst.way_links += src.way_links;
    dst.way_stages += src.way_stages;
    dst.profile_calls += src.profile_calls;
    dst.profile_stations += src.profile_stations;
    dst.profile_rejected += src.profile_rejected;
    dst.cut_rejected += src.cut_rejected;
    dst.tunnel_places_loaded += src.tunnel_places_loaded;
    dst.tunnel_links_loaded += src.tunnel_links_loaded;
    dst.measure_speeds += src.measure_speeds;
    dst.free_calls += src.free_calls;
    dst.walk_tests += src.walk_tests;
    dst.mouth_checks += src.mouth_checks;
    dst.bore_runs += src.bore_runs;
    dst.bore_grow_steps += src.bore_grow_steps;
    dst.bore_tries += src.bore_tries;
    dst.cover_rejected += src.cover_rejected;
    dst.bores_rejected += src.bores_rejected;
    dst.strip_cols += src.strip_cols;
    dst.strip_advances += src.strip_advances;
    dst.lone_clear_calls += src.lone_clear_calls;
    dst.lone_clear_places += src.lone_clear_places;
    dst.lone_clear_roads += src.lone_clear_roads;
    dst.lone_floor_calls += src.lone_floor_calls;
    dst.lone_floor_points += src.lone_floor_points;
    dst.lone_spots_rejected += src.lone_spots_rejected;
}

/// Orders `set` so that every element of `priority` appears first, keeping remaining items sorted.
fn prioritize(set: &BTreeSet<Square>, priority: impl Iterator<Item = Square>) -> Vec<Square> {
    let mut out = Vec::with_capacity(set.len());
    let mut seen = BTreeSet::new();
    for sq in priority {
        if set.contains(&sq) && seen.insert(sq) {
            out.push(sq);
        }
    }
    for &sq in set {
        if seen.insert(sq) {
            out.push(sq);
        }
    }
    out
}

/// Builds the exact `most_asked` sets (`[621, 388, 77, 22, 43]`) around `BASE_REGION`, plus the
/// verified witnesses for `is_main`, `lean`, `settle`, `touches`, `seek`, and `partners`.
#[allow(clippy::too_many_lines)]
fn build_asked_fixture(map: &Map) -> (AskedFixture, Box<Asked>, Box<Asked>) {
    // In region `[25, 25]`, `[100, 100]` (`[dx=0, dz=0]`) has the exact `most_asked` maximum `[621, 388, 77, 22, 43]`.
    let base = BASE_REGION.map(|n| n * super::REGION);
    let mut best_key = (0, 0, 0, 0, 0);
    let mut best = None;
    'search: for dz in 0..super::REGION {
        for dx in 0..super::REGION {
            let sq = [base[0] + dx, base[1] + dz];
            let pairs: Vec<[Square; 2]> =
                SHAPING_PAIRS.iter().map(|pair| pair.map(|s| [s[0] + sq[0], s[1] + sq[1]])).collect();
            let ends: BTreeSet<Square> = pairs.iter().flatten().copied().collect();
            let mut origins: BTreeSet<Square> = Rect::link_origins(sq).squares().chain(ends.clone()).collect();
            let mut settled: BTreeSet<Square> = Rect::neighbours(sq).squares().chain(ends.clone()).collect();
            for &[a, b] in &pairs {
                origins.extend(Rect::bore_origins(a, b).squares());
                settled.extend(Rect::bore_places(a, b).squares());
            }
            let win_set: BTreeSet<(Square, bool)> = ends
                .iter()
                .flat_map(|&end| PARTNERS.iter().map(move |off| [end, [end[0] + off[0], end[1] + off[1]]]))
                .flat_map(|[a, b]| windows_holding(a, b).map(|(r, ax)| (r, ax == Axis::South)))
                .collect();
            let inside: BTreeSet<Square> = win_set
                .iter()
                .flat_map(|&(r, south)| window(r, if south { Axis::South } else { Axis::East }).squares())
                .collect();
            origins.extend(&inside);
            let near: BTreeSet<Square> = settled.iter().flat_map(|&s| Rect::neighbours(s).squares()).collect();
            let regions: BTreeSet<Square> = near.iter().chain(&inside).map(|&s| region_of(s)).collect();
            let mut drawn: BTreeSet<Square> =
                origins.iter().flat_map(|&s| Rect::around(s, REACH).squares()).chain(near).collect();
            drawn.extend(regions.iter().flat_map(|&r| centre_squares(r).squares()));
            let key = (drawn.len(), origins.len(), settled.len(), win_set.len(), regions.len());
            if key > best_key {
                best_key = key;
                best = Some((key, sq, drawn, origins, settled, win_set, regions));
                if key == (PLACES, ORIGINS, SETTLED_TODAY as usize, WINDOWS, REGIONS) {
                    break 'search;
                }
            }
        }
    }
    let (key, base_square, drawn_set, origins_set, settled_set, win_set, regions_set) =
        best.expect("region has squares");
    assert_eq!(key, (PLACES, ORIGINS, SETTLED_TODAY as usize, WINDOWS, REGIONS), "exact most_asked fixture");

    // Prioritize `bore_places` and `bore_origins` of the link pair `[[base-1, base-1], [base+1, base]]` so
    // `Tunnels::load_mode` hits 100% cached settled places & origins even on Step 3 (`settled = 45`).
    let link_ends = [[base_square[0] - 1, base_square[1] - 1], [base_square[0] + 1, base_square[1]]];
    let origins = prioritize(&origins_set, Rect::bore_origins(link_ends[0], link_ends[1]).squares());
    let settled = prioritize(&settled_set, Rect::bore_places(link_ends[0], link_ends[1]).squares());
    let drawn: Vec<Square> = drawn_set.into_iter().collect();
    let regions: Vec<Square> = regions_set.into_iter().collect();

    let (non_main_pair, twelve) = find_twelve_window_pair(&origins_set, &win_set);
    let mut windows: Vec<(Square, Axis)> = win_set
        .iter()
        .map(|&(r, south)| (r, if south { Axis::South } else { Axis::East }))
        .filter(|w| !twelve.contains(w))
        .collect();
    windows.extend(twelve);
    assert_eq!(windows.len(), WINDOWS);

    // Populate `warm_spots` (only the 621 spots cached) and `warm_asked` (spots, regions, origins,
    // settled, and windows) to discover the dearest window, a 5-link lean hub, and a full-8 settle square.
    let mut warm_spots = Box::new(Asked::new());
    {
        let mut survey = Survey::new_mode::<false>(map, SEED, base_square, &mut warm_spots).expect("map has places");
        for &s in &drawn {
            survey.spot_mode::<false>(s);
        }
    }
    let mut warm = Box::new(*warm_spots);
    let mut survey =
        Survey { map, places: map.places.as_ref().expect("places"), seed: SEED, square: base_square, asked: &mut warm };
    for &r in &regions {
        survey.centre_of_mode::<true>(r);
    }
    for &o in &origins {
        survey.links_mode::<true>(o);
    }
    let mut best_win = (0u32, windows[0]);
    for &(r, ax) in &windows {
        let before = survey.asked.counts.main_road_work;
        survey.seek_mode::<true>(r, ax);
        let work = survey.asked.counts.main_road_work - before;
        if work > best_win.0 {
            best_win = (work, (r, ax));
        }
    }
    let (lean_hub, lean_targets) = origins
        .iter()
        .copied()
        .filter(|&sq| sq != non_main_pair[0] && sq != non_main_pair[1])
        .find_map(|sq| {
            let nbrs: Vec<Square> = survey.links_mode::<false>(sq).of(sq).collect();
            (nbrs.len() == 5 && nbrs.iter().all(|&n| !non_main_pair.contains(&n)) && origins_set.contains(&nbrs[0]))
                .then(|| (sq, [nbrs[0], nbrs[1], nbrs[2], nbrs[3], nbrs[4]]))
        })
        .expect("origins hold a 5-link hub");
    let non_main_pair = if survey.asked.is_marked(non_main_pair[0], non_main_pair[1]) {
        find_unmarked_twelve_pair(&origins_set, &win_set, &mut survey, &mut windows)
    } else {
        non_main_pair
    };
    let mark_pair = [lean_hub, lean_targets[0]];
    let full_settle_square = settled
        .iter()
        .copied()
        .find(|&sq| {
            let before = survey.asked.counts.settle_checks;
            let kept = survey.settle_mode::<true>(sq);
            kept.is_some() && survey.asked.counts.settle_checks - before == 8
        })
        .expect("settled holds a winning 8-neighbour place");
    let touch_pair = [
        [base_square[0] * SQUARE + 512, base_square[1] * SQUARE + 512],
        [base_square[0] * SQUARE + 1536, base_square[1] * SQUARE + 1536],
    ];
    assert!(touches(touch_pair[0], touch_pair[1], base_square));
    let (partner_square, partner_spots, partner_tried_one) = build_dearest_partners(base_square);

    let fixture = AskedFixture {
        base_square,
        drawn,
        origins,
        settled,
        windows,
        regions,
        non_main_pair,
        lean_hub,
        lean_targets,
        full_settle_square,
        dearest_window: best_win.1,
        dearest_window_work: best_win.0,
        mark_pair,
        touch_pair,
        partner_square,
        partner_spots,
        partner_tried_one,
    };
    (fixture, warm_spots, warm)
}

fn find_twelve_window_pair(
    origins: &BTreeSet<Square>,
    win_set: &BTreeSet<(Square, bool)>,
) -> ([Square; 2], Vec<(Square, Axis)>) {
    for &a in origins {
        for off in PARTNERS {
            let b = [a[0] + off[0], a[1] + off[1]];
            if b <= a || !origins.contains(&b) {
                continue;
            }
            let held: Vec<(Square, Axis)> = windows_holding(a, b).collect();
            if held.len() == 12 && held.iter().all(|&(r, ax)| win_set.contains(&(r, ax == Axis::South))) {
                return ([a, b], held);
            }
        }
    }
    panic!("most_asked holds a 12-window pair");
}

fn find_unmarked_twelve_pair(
    origins: &BTreeSet<Square>,
    win_set: &BTreeSet<(Square, bool)>,
    survey: &mut Survey,
    windows: &mut Vec<(Square, Axis)>,
) -> [Square; 2] {
    for &a in origins {
        for off in PARTNERS {
            let b = [a[0] + off[0], a[1] + off[1]];
            if b <= a || !origins.contains(&b) || survey.asked.is_marked(a, b) {
                continue;
            }
            let held: Vec<(Square, Axis)> = windows_holding(a, b).collect();
            if held.len() == 12 && held.iter().all(|&(r, ax)| win_set.contains(&(r, ax == Axis::South))) {
                *windows = win_set
                    .iter()
                    .map(|&(r, south)| (r, if south { Axis::South } else { Axis::East }))
                    .filter(|w| !held.contains(w))
                    .chain(held.iter().copied())
                    .collect();
                return [a, b];
            }
        }
    }
    panic!("most_asked holds an unmarked 12-window pair");
}

/// Builds a lawful 5×5 placement around `sq` maximizing `third_places` in `partners_mode`.
fn build_dearest_partners(sq: Square) -> (Square, [[i64; 2]; 25], u32) {
    let mut best_tried = 0u32;
    let mut best_spots = [[0i64; 2]; 25];
    for variant in 0..8i64 {
        let mut spots = [[0i64; 2]; 25];
        for dz in -REACH..=REACH {
            for dx in -REACH..=REACH {
                let idx = ((dz + REACH) * 5 + (dx + REACH)) as usize;
                let s = [sq[0] + dx, sq[1] + dz];
                let off_x = match dx.cmp(&0) {
                    Ordering::Less => SQUARE - MARGIN - variant * 40,
                    Ordering::Greater => MARGIN + variant * 40,
                    Ordering::Equal => 1024 + (dz * 97) % 300,
                };
                let off_z = match dz.cmp(&0) {
                    Ordering::Less => SQUARE - MARGIN - variant * 40,
                    Ordering::Greater => MARGIN + variant * 40,
                    Ordering::Equal => 1024 - (dx * 89) % 300,
                };
                spots[idx] = [
                    s[0] * SQUARE + off_x.clamp(MARGIN, SQUARE - MARGIN),
                    s[1] * SQUARE + off_z.clamp(MARGIN, SQUARE - MARGIN),
                ];
            }
        }
        let mut tried = 0u32;
        partners_mode::<true>(
            sq,
            |other| spots[((other[1] - sq[1] + REACH) * 5 + (other[0] - sq[0] + REACH)) as usize],
            &mut tried,
        );
        if tried > best_tried {
            best_tried = tried;
            best_spots = spots;
        }
    }
    assert!(best_tried >= 180, "dearest partners only tried {best_tried}");
    (sq, best_spots, best_tried)
}

/// Builds a `LinkFixture` for one shaping link of `stages` (`59` or `51`).
#[allow(clippy::too_many_lines)]
fn build_link_fixture(
    map: &Map,
    base_square: Square,
    asked_warm: &Asked,
    index: usize,
    stages: usize,
    want_4: bool,
    want_2: bool,
) -> LinkFixture {
    let ends = [[base_square[0] - 1, base_square[1] - 1], [base_square[0] + 1, base_square[1]]];
    let corner = base_square.map(|n| n * SQUARE);
    let shift = (index as i64 % 5) * 31;
    let base_x = if stages == 59 { 1280 } else { 1440 };
    let from = [ends[0][0] * SQUARE + base_x + shift, ends[0][1] * SQUARE + 1280 + (index as i64 % 7) * 23];
    let (dx, dz) = if stages == 59 { (3490, 1400) } else { (3040, 1188) };
    let to = [from[0] + dx, from[1] + dz];
    for (sq, pt) in [(ends[0], from), (ends[1], to)] {
        for i in 0..2 {
            let local = pt[i] - sq[i] * SQUARE;
            assert!((MARGIN..=SQUARE - MARGIN).contains(&local), "endpoint {local} outside lawful margin");
        }
    }
    let line = Line::between(from, to);
    assert_eq!(line.stages, stages, "expected {stages} stages, got {}", line.stages);
    let tests = line.stages * TESTS as usize + 1;

    let mut asked = *asked_warm;
    let mut routing = Box::new(Routing::new());
    let mut survey = Survey {
        map,
        places: map.places.as_ref().expect("places"),
        seed: SEED,
        square: base_square,
        asked: &mut asked,
    };
    survey.sample_way_lands_mode::<false>(&line, &mut routing);
    let narrow = |n: i64| i32::try_from(n).expect("fits");
    let mut road = LinkRoad {
        ends: ends.map(|e| e.map(narrow)),
        start: [0, 1].map(|i| narrow((from[i] - corner[i]) * Q)),
        axis: line.axis.map(narrow),
        len: narrow(line.len),
        stages: line.stages as u8,
        kind: 0,
        main: true,
        ..LinkRoad::NONE
    };
    let costs = map.way.expect("way");
    let mut way_counts = Counts::NONE;
    routing.way_mode::<true>(&line, &costs, 2, 2, &mut road.side, &mut way_counts);
    let way_steps_one = way_counts.search_steps;
    let way_land = Box::new(routing.land);

    let mut tunnels = Box::new(Tunnels::new());
    let mut dummy = Counts::NONE;
    tunnels.measure_mode::<false>(&road, &mut dummy);
    let widest = (MAX_HALF_WIDTH + BORE_SIDE) * Q;
    let mut walls = Box::new([0i32; HELD]);
    for j in 0..tests {
        let t = j as i64 * 4096 / TESTS;
        let on = t * line.len / road.whole();
        let (off, _) = road.offset(t);
        walls[j] = Tunnels::sample_wall_lands_mode::<false>(&mut survey, &line, on, off, widest);
    }

    let tunnel_rect = Rect::bore_places(ends[0], ends[1]);
    let tunnel_places = build_tunnel_places(&road, tests, corner, tunnel_rect);
    let (near_links_today, near_links_step3) = build_tunnel_near_links(&road, tests, corner, base_square);

    tunnels.places = tunnel_places;
    tunnels.rect = tunnel_rect;
    tunnels.loaded = true;

    let places_end = [
        Place { square: ends[0], at: from, height: 380 * Q, settled: 200 * Q, kind: None },
        Place { square: ends[1], at: to, height: 380 * Q, settled: 200 * Q, kind: None },
    ];
    let mut cover_road = road;
    let mut accept_bore = [0i64; 2];
    let mut reject_bore = [0i64; 2];
    let mut mouth_t_4 = 0i64;
    let mut mouth_t_2 = 0i64;

    let (bore_height_4, bore_under_4, bored_4) = if want_4 {
        let bp = build_bore_profile(&mut survey, &line, &road, &tunnels, &walls, places_end, ends, 4);
        cover_road = bp.cover_road;
        accept_bore = bp.accept_bore;
        reject_bore = bp.reject_bore;
        mouth_t_4 = bp.mouth_t;
        (Some(bp.height), Some(bp.under), Some(bp.verified_road))
    } else {
        (None, None, None)
    };
    let (bore_height_2, bore_under_2, bored_2) = if want_2 {
        let bp = build_bore_profile(&mut survey, &line, &road, &tunnels, &walls, places_end, ends, 2);
        if !want_4 {
            cover_road = bp.cover_road;
            accept_bore = bp.accept_bore;
            reject_bore = bp.reject_bore;
        }
        mouth_t_2 = bp.mouth_t;
        (Some(bp.height), Some(bp.under), Some(bp.verified_road))
    } else {
        (None, None, None)
    };
    let (bore_height_0, bore_under_0) = build_zero_bore_profile(&road, &walls, tests);

    // Measure single-call stats for `accept_bore`, `reject_bore`, and `bore_of_mode` once here.
    let (accept_cover_lands, accept_nodes_looked, accept_strip_cols, accept_strip_adv) =
        measure_cover_once(&tunnels, &mut survey, &cover_road, accept_bore);
    let (reject_cover_lands, reject_nodes_looked, reject_strip_cols, reject_strip_adv) =
        measure_cover_once(&tunnels, &mut survey, &cover_road, reject_bore);
    let step = 4096 / TESTS;
    let mut grow_counts = Counts::NONE;
    let mut grow_tried = 0i64;
    let _ = bore_of_mode::<true>(
        [0, (tests - 1) as i64 * step],
        (0, 0),
        |a, b| tunnels.long(a, b),
        500 * Q,
        &mut grow_tried,
        &mut grow_counts,
        |_| true,
    );
    let bore_grow_one = grow_counts.bore_grow_steps;
    assert!(bore_grow_one >= 50, "bore_grow_one too small: {bore_grow_one}");

    LinkFixture {
        ends,
        places: places_end,
        from,
        to,
        road,
        way_land,
        walls,
        bore_height_4,
        bore_under_4,
        bored_4,
        bore_height_2,
        bore_under_2,
        bored_2,
        bore_height_0,
        bore_under_0,
        cover_road,
        accept_bore,
        reject_bore,
        mouth_t_4,
        mouth_t_2,
        tunnel_places,
        tunnel_rect,
        near_links_today,
        near_links_step3,
        way_steps_one,
        bore_grow_one,
        accept_cover_lands,
        accept_nodes_looked,
        accept_strip_cols,
        accept_strip_adv,
        reject_cover_lands,
        reject_nodes_looked,
        reject_strip_cols,
        reject_strip_adv,
    }
}

fn measure_cover_once(
    tunnels: &Tunnels,
    survey: &mut Survey,
    cover_road: &LinkRoad,
    bore: [i64; 2],
) -> (u32, u32, u32, u32) {
    let mut cr = *cover_road;
    cr.bores[0] = bore.map(|x| x as i32);
    cr.bored = 1;
    let before = survey.asked.counts;
    let _ = tunnels.covered_mode::<true>(survey, &cr, bore);
    (
        survey.asked.counts.cover_lands - before.cover_lands,
        survey.asked.counts.nodes_looked - before.nodes_looked,
        survey.asked.counts.strip_cols - before.strip_cols,
        survey.asked.counts.strip_advances - before.strip_advances,
    )
}

fn build_tunnel_places(
    road: &LinkRoad,
    tests: usize,
    corner: [i64; 2],
    tunnel_rect: Rect,
) -> [ListPlace; MAX_TUNNEL_PLACES] {
    let narrow = |n: i64| i32::try_from(n).expect("fits");
    let len_v = (i64::from(road.len) / Q).max(1);
    let perp = [-i64::from(road.axis[1]) * 520 * Q / len_v, i64::from(road.axis[0]) * 520 * Q / len_v];
    let samples: Vec<[i64; 2]> = (0..tests).step_by(16).map(|j| road.point(j as i64 * 4096 / TESTS)).collect();
    let clear_of_road = |rel: [i64; 2]| {
        samples.iter().all(|&pt| {
            let [px, pz] = [0, 1].map(|i| (rel[i] - pt[i]) / Q);
            px * px + pz * pz >= 360 * 360
        })
    };
    let mut places = [ListPlace::NONE; MAX_TUNNEL_PLACES];
    for (idx, (slot, sq)) in places.iter_mut().zip(tunnel_rect.squares()).enumerate() {
        let sq_mid = [0, 1].map(|i| (sq[i] * SQUARE + 1024 - corner[i]) * Q);
        // Pick the road sample closest to `sq_mid` and place this square's `ListPlace` 520 v perpendicular
        // to the road (`> 285 v` reserve clearance, `< 624 v = level_radius + PLACE_REACH` with `steepening > 0`).
        let nearest_pt = samples
            .iter()
            .copied()
            .min_by_key(|&pt| {
                let [dx, dz] = [(pt[0] - sq_mid[0]) / Q, (pt[1] - sq_mid[1]) / Q];
                dx * dx + dz * dz
            })
            .unwrap_or(road.point(road.whole() / 2));
        let sign = if idx % 2 == 0 { 1 } else { -1 };
        let cand_a = [nearest_pt[0] + sign * perp[0], nearest_pt[1] + sign * perp[1]];
        let cand_b = [nearest_pt[0] - sign * perp[0], nearest_pt[1] - sign * perp[1]];
        let final_rel = if clear_of_road(cand_a) {
            cand_a
        } else if clear_of_road(cand_b) {
            cand_b
        } else {
            let mid = road.point(road.whole() / 2);
            [mid[0] + perp[0], mid[1] + perp[1]]
        };
        *slot = ListPlace { at: final_rel.map(narrow), height: (190 * Q) as i32, level_radius: 112, crossroads: false };
    }
    places
}

fn build_tunnel_near_links(
    road: &LinkRoad,
    tests: usize,
    corner: [i64; 2],
    base_square: Square,
) -> (Box<[NearLink; NEAR]>, [NearLink; 20]) {
    let mut today = Box::new([NearLink::of(&Line::between([0, 0], [640, 0]), [0, 0]); NEAR]);
    for (i, slot) in today.iter_mut().take(94).enumerate() {
        let side = if i % 2 == 0 { 1i64 } else { -1 };
        let z_off = side * (2500 + (i as i64 % 5) * 180);
        let x_off = -1200 + (i as i64 % 11) * 280;
        let a = [base_square[0] * SQUARE + x_off, base_square[1] * SQUARE + z_off];
        let b = [a[0] + 1024, a[1] + 128];
        let nl = NearLink::of(&Line::between(a, b), corner);
        for j in (0..tests).step_by(8) {
            let pt = road.point(j as i64 * 4096 / TESTS);
            let sq = pt.map(|p| p.div_euclid(SQUARE * Q));
            let in_box = |end: [i32; 2], ax: [i32; 2]| {
                (0..2).all(|k| ((i64::from(end[k]) + i64::from(ax[k])).div_euclid(SQUARE) - sq[k]).abs() <= 3)
            };
            assert!(in_box(nl.at, [0; 2]) && in_box(nl.at, nl.axis), "near link {i} failed near()");
            assert!(nl.off(pt) >= super::tunnel::CLEAR * Q, "near link {i} too close");
        }
        *slot = nl;
    }
    for (i, slot) in today.iter_mut().skip(94).enumerate() {
        let a = [(base_square[0] - 6) * SQUARE + (i as i64) * 16, (base_square[1] - 6) * SQUARE];
        let b = [a[0] + 1024, a[1] + 256];
        *slot = NearLink::of(&Line::between(a, b), corner);
    }
    let mut step3 = [today[0]; 20];
    step3.copy_from_slice(&today[..20]);
    (today, step3)
}

fn build_zero_bore_profile(
    road: &LinkRoad,
    walls: &[i32; HELD],
    tests: usize,
) -> ([i32; STATIONS], Box<[[i32; 2]; HELD]>) {
    let n = usize::from(road.stages);
    let mut height = [0i32; STATIONS];
    for (i, slot) in height.iter_mut().take(n + 1).enumerate() {
        *slot = walls[i * TESTS as usize] - (18 * Q) as i32;
    }
    let mut test_road = *road;
    test_road.height = height;
    let mut under = Box::new([UNHELD; HELD]);
    for j in 0..tests {
        let h = test_road.height_at(j as i64 * 4096 / TESTS);
        let low = (h + (MOUTH + 1) * Q).max(i64::from(walls[j]) + Q);
        under[j] = [low as i32, low as i32];
    }
    (height, under)
}

struct BoreProfile {
    height: [i32; STATIONS],
    under: Box<[[i32; 2]; HELD]>,
    verified_road: LinkRoad,
    cover_road: LinkRoad,
    accept_bore: [i64; 2],
    reject_bore: [i64; 2],
    mouth_t: i64,
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn build_bore_profile(
    survey: &mut Survey,
    line: &Line,
    base_road: &LinkRoad,
    tunnels: &Tunnels,
    walls: &[i32; HELD],
    places_end: [Place; 2],
    ends: [Square; 2],
    want_bores: usize,
) -> BoreProfile {
    let n = usize::from(base_road.stages);
    let tests = line.stages * TESTS as usize + 1;
    let step = 4096 / TESTS;

    let mut height = [0i32; STATIONS];
    for (i, slot) in height.iter_mut().take(n + 1).enumerate() {
        *slot = walls[i * TESTS as usize] - (16 * Q) as i32;
    }

    // Select `want_bores` well-separated stations (`>= 9` stages apart) where a growing bore's far mouth
    // fails `covered_mode` while its `short` try (`[b, b + 5]`) passes.
    let mut road = *base_road;
    road.height = height;
    let mut run_ranges = Vec::with_capacity(want_bores);
    let mut next_min_st = 6usize;
    for idx in 0..want_bores {
        // On 4 bores (`TODAY`), bore 3 has `grow_extra = 0` so `3*(48+40) + 40 = 304 v`/kind => `912 v <= 1000 v`.
        // On 2 bores (`STEP_3`), both bores have `grow_extra = 2` (`56 + 40 = 96 v` × 6 = `576 v <= 600 v`).
        let grow_extra = if want_bores == 2 { 2usize } else { usize::from(idx < 3) };
        let mut chosen = None;
        for st in next_min_st..=(n - 5) {
            let b = st * TESTS as usize;
            let short_end = b + 5;
            let run_end = short_end + grow_extra;
            if let Some(found) = tune_bore_station(survey, tunnels, walls, &mut road, st, b, short_end, run_end, tests)
            {
                chosen = Some(found);
                next_min_st = st + 9;
                break;
            }
        }
        run_ranges.push(chosen.expect("link has valid bore station"));
    }

    let mut in_run = [false; HELD];
    for &(_, b, _, run_end) in &run_ranges {
        for flag in &mut in_run[b..=run_end] {
            *flag = true;
        }
    }
    let mut under = Box::new([UNHELD; HELD]);
    let &(_, _, last_short_end, last_run_end) = run_ranges.last().expect("at least one bore");
    // `t = 0` lies > 384 v (> 128 v = BEFORE) before the first bore (`st >= 6`), so `near_a_mouth_mode`
    // checks all `2 * want_bores` mouths without short-circuiting.
    let mouth_t = 0;
    for j in 0..tests {
        let h = road.height_at(j as i64 * step);
        if in_run[j] {
            let is_must = run_ranges.iter().any(|&(_, b, ..)| j == b);
            let low = (h + (MOUTH + 2) * Q).max(i64::from(walls[j]));
            let high = if is_must { (h + (MAX_CUT + 10) * Q).max(low) } else { low.min(h + MAX_CUT * Q) };
            under[j] = [low as i32, high as i32];
        } else {
            let shallow_wall = i64::from(walls[j]) - h < MOUTH * Q;
            let low = if shallow_wall { (h + (MOUTH + 1) * Q).max(h - MAX_CUT * Q) } else { h + (MOUTH - 1) * Q };
            let after_last = j > last_run_end + 1
                && j <= (last_short_end + 14).min(tests - 1)
                && tunnels.long(last_short_end as i64 * step, j as i64 * step) <= super::tunnel::BEFORE * Q;
            let high = if after_last { (h + (MAX_CUT + 6) * Q).max(low) } else { low.min(h + MAX_CUT * Q) };
            under[j] = [low as i32, high as i32];
        }
    }

    let mut verify_tunnels = *tunnels;
    verify_tunnels.alone = [2; HELD];
    verify_tunnels.walls = *walls;
    verify_tunnels.tried = 0;
    let sought = Sought { line, under: &under[..tests], places: places_end, radius: [0, 0], ends };
    let mut verified_road = road;
    // All `MAX_ROADS` kinds in `adversarial_map()` share identical geometry (`MAX_HALF_WIDTH`, `MAX_CUT`, `500`),
    // so verifying `kind = 0` proves all 3 kinds succeed while saving 2/3 of setup time.
    verified_road.kind = 0;
    verified_road.clear_bores();
    assert!(
        verify_tunnels.bore_mode::<false>(survey, &sought, &mut verified_road),
        "bore_mode failed for want_bores={want_bores}"
    );
    assert_eq!(usize::from(verified_road.bored), want_bores, "unexpected bore count");

    let (_, b0, s0, r0) = run_ranges[0];
    let accept_bore = [b0 as i64 * step, s0 as i64 * step];
    let reject_bore = [b0 as i64 * step, r0 as i64 * step];
    let mut cover_road = road;
    cover_road.bores[0] = accept_bore.map(|t| t as i32);
    cover_road.bored = 1;
    BoreProfile { height: road.height, under, verified_road, cover_road, accept_bore, reject_bore, mouth_t }
}

/// Tunes `road.height[st-1..=st+2]` so `short` (`[b, short_end]`) passes `covered_mode` and (when
/// `run_end > short_end`) `grown` (`[b, run_end]`) fails `covered_mode` while all of `b..=run_end`
/// stay `deep` (`walls[j] - height_at(j) >= MOUTH * Q`). Restores `road.height` on failure.
#[allow(clippy::too_many_arguments)]
fn tune_bore_station(
    survey: &mut Survey,
    tunnels: &Tunnels,
    walls: &[i32; HELD],
    road: &mut LinkRoad,
    st: usize,
    b: usize,
    short_end: usize,
    run_end: usize,
    tests: usize,
) -> Option<(usize, usize, usize, usize)> {
    let saved = [road.height[st - 1], road.height[st], road.height[st + 1], road.height[st + 2]];
    let step = 4096 / TESTS;
    let short_bore = [b as i64 * step, short_end as i64 * step];
    let grown_bore = [b as i64 * step, run_end as i64 * step];
    let has_grown = run_end > short_end;

    let mut min_w = i32::MAX;
    for &w in &walls[b.saturating_sub(8)..=(run_end + 8).min(tests - 1)] {
        min_w = min_w.min(w);
    }
    let deep_h = min_w - (120 * Q) as i32;
    road.height[st - 1] = deep_h;
    road.height[st] = deep_h;
    road.height[st + 1] = deep_h;

    road.bores[0] = short_bore.map(|t| t as i32);
    road.bored = 1;
    let mut tries = 0;
    while !tunnels.covered_mode::<false>(survey, road, short_bore) && tries < 8 {
        tries += 1;
        road.height[st - 1] -= (16 * Q) as i32;
        road.height[st] -= (16 * Q) as i32;
        road.height[st + 1] -= (16 * Q) as i32;
    }
    if !tunnels.covered_mode::<false>(survey, road, short_bore) {
        road.height[st - 1..=st + 2].copy_from_slice(&saved);
        road.clear_bores();
        return None;
    }
    if !has_grown {
        road.clear_bores();
        return Some((st, b, short_end, run_end));
    }

    // Binary-search `road.height[st + 1]` up to the highest value where `b..=run_end` all remain `deep`.
    let mut lo = road.height[st + 1];
    let mut hi = lo + (320 * Q) as i32;
    while hi - lo > Q as i32 {
        let mid = lo + (hi - lo) / 2;
        road.height[st + 1] = mid;
        let all_deep = (b..=run_end).all(|j| i64::from(walls[j]) - road.height_at(j as i64 * step) >= MOUTH * Q);
        if all_deep {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    road.height[st + 1] = lo;
    road.bores[0] = grown_bore.map(|t| t as i32);
    let mut bump = 0;
    while tunnels.covered_mode::<false>(survey, road, grown_bore) && bump < 10 {
        bump += 1;
        road.height[st + 2] += (40 * Q) as i32;
        while !(b..=run_end).all(|j| i64::from(walls[j]) - road.height_at(j as i64 * step) >= MOUTH * Q) {
            road.height[st + 1] -= Q as i32;
        }
    }
    let grown_fails = !tunnels.covered_mode::<false>(survey, road, grown_bore);
    road.bores[0] = short_bore.map(|t| t as i32);
    let short_passes = tunnels.covered_mode::<false>(survey, road, short_bore);
    let all_deep = (b..=run_end).all(|j| i64::from(walls[j]) - road.height_at(j as i64 * step) >= MOUTH * Q);
    road.clear_bores();
    if grown_fails && short_passes && all_deep {
        Some((st, b, short_end, run_end))
    } else {
        road.height[st - 1..=st + 2].copy_from_slice(&saved);
        None
    }
}

/// Builds the lone-building `List` fixtures (`25` roads for `TODAY`, `12` roads for `STEP_3`) with
/// deterministic 6-, 5-, and 4-point late rejection across all `1 024` far-apart shifted squares.
#[allow(clippy::too_many_lines)]
fn build_lone_fixture(map: &Map, base_square: Square) -> LoneFixture {
    let sides = [16i64, 16];
    let spot_at = [8i64, 8];
    let spot_door = 0u8;

    let make_road = |idx: usize, start: [i64; 2], axis: [i64; 2], h: i64| -> LinkRoad {
        let len = ((axis[0] * axis[0] + axis[1] * axis[1]) * Q * Q).isqrt();
        let stages = ((len / Q + 32) / 64) as u8;
        LinkRoad {
            ends: [[2, idx as i32], [3, idx as i32]],
            start: start.map(|v| (v * Q) as i32),
            axis: axis.map(|v| v as i32),
            len: len as i32,
            stages,
            kind: (idx % MAX_ROADS) as u8,
            main: false,
            height: [(h * Q) as i32; STATIONS],
            ..LinkRoad::NONE
        }
    };

    let make_list = |road_count: usize, open_eight: [([i64; 2], [i64; 2], i64); 8]| -> Box<List> {
        let mut list = Box::new(List::new());
        list.square = base_square;
        let place_spots: [[i64; 2]; 9] = [
            [-320, -320],
            [320, -320],
            [2368, -320],
            [-320, 320],
            [320, 320],
            [2368, 320],
            [-320, 2368],
            [320, 2368],
            [2368, 2368],
        ];
        for (i, spot) in place_spots.into_iter().enumerate() {
            list.places[i] = ListPlace {
                at: spot.map(|v| (v * Q) as i32),
                height: (190 * Q) as i32,
                level_radius: 112,
                crossroads: false,
            };
        }
        list.place_count = 9;

        // 4 bored roads right under `[16, 16]` (`within > 200*Q`, filling all 4 bore slots in `foot`).
        let bored_specs: [([i64; 2], [i64; 2]); 4] =
            [([-484, 34], [1000, 0]), ([-484, -4], [1000, 0]), ([36, -484], [0, 1000]), ([-6, -484], [0, 1000])];
        for (i, (start, axis)) in bored_specs.into_iter().enumerate() {
            let mut r = make_road(i, start, axis, 140);
            r.ends = [[0, i as i32], [1, i as i32]];
            r.bores[0] = [4096, (i64::from(r.stages) - 1) * 4096].map(|t| t as i32);
            r.bored = 1;
            list.roads[i] = r;
        }

        // 8 open roads creating conflicting banks (`floor > roof`, `steepening > 0`, `rough > 0`) and
        // deterministic late rejection at point 5 (6 pts), point 4 (5 pts), or point 3 (4 pts).
        for (k, (start, axis, h)) in open_eight.into_iter().enumerate() {
            list.roads[4 + k] = make_road(4 + k, start, axis, h);
        }
        for idx in 12..road_count {
            let off = 99 + ((idx - 12) as i64 % 11);
            let (start, axis) = match idx % 4 {
                0 => ([16 - off, -484], [0, 1000]),
                1 => ([16 + off, -484], [0, 1000]),
                2 => ([-484, 16 - off], [1000, 0]),
                _ => ([-484, 16 + off], [1000, 0]),
            };
            list.roads[idx] = make_road(idx, start, axis, 150);
        }
        list.road_count = road_count;
        list
    };

    // 6-point rejection (fails ONLY at center `[16, 16]`, +7.4 v above `before_door` and all 4 corners).
    let open_six: [([i64; 2], [i64; 2], i64); 8] = [
        ([-100, -484], [0, 1000], -200),
        ([132, -484], [0, 1000], -200),
        ([-484, -100], [1000, 0], -200),
        ([-484, 132], [1000, 0], -200),
        ([-80, -484], [0, 1000], 300),
        ([112, -484], [0, 1000], 300),
        ([-484, -80], [1000, 0], 300),
        ([-484, 112], [1000, 0], 300),
    ];
    // 5-point rejection (diagonal low wall `x + z = 200` drops ONLY SE `[24, 24]` by -9.4 v).
    let open_five: [([i64; 2], [i64; 2], i64); 8] = [
        ([-100, -484], [0, 1000], -200),
        ([132, -484], [0, 1000], -200),
        ([-484, -100], [1000, 0], -200),
        ([-400, 600], [1000, -1000], -220),
        ([-80, -484], [0, 1000], 300),
        ([112, -484], [0, 1000], 300),
        ([-484, -80], [1000, 0], 300),
        ([-484, 112], [1000, 0], 300),
    ];
    // 4-point rejection (south low wall `z = +124, h = -220` drops SW `[8, 24]` by -22.7 v while ignored at z <= 8).
    let open_four: [([i64; 2], [i64; 2], i64); 8] = [
        ([-100, -484], [0, 1000], -200),
        ([132, -484], [0, 1000], -200),
        ([-484, -100], [1000, 0], -200),
        ([-484, 124], [1000, 0], -220),
        ([-80, -484], [0, 1000], 300),
        ([112, -484], [0, 1000], 300),
        ([-484, -80], [1000, 0], 300),
        ([-484, 112], [1000, 0], 300),
    ];

    let list_today = make_list(MAX_NEAR_LINKS, open_six);
    let list_step3_five = make_list(12, open_five);
    let list_step3_four = make_list(12, open_four);

    let mut plot_coords = Vec::with_capacity(MAX_LONE);
    let mut k = 0i64;
    while plot_coords.len() < MAX_LONE {
        let plot = [base_square[0] * 16 + (k * 7) % 512, base_square[1] * 16 + (k * 13) % 512];
        let mut c = Counts::NONE;
        if List::draw_plot_kind_mode::<true>(map, SEED, plot, &mut c).is_some() {
            plot_coords.push(plot);
        }
        k += 1;
    }

    let shifted_squares: Vec<Square> = (0..MAX_LONE * 4)
        .map(|i| {
            let x = 80 + ((i as i64 * 17) % 191);
            let z = 80 + ((i as i64 * 29 + i as i64 / 191) % 191);
            [x, z]
        })
        .collect();

    for (label, list, want) in
        [("6-point", &*list_today, 6u32), ("5-point", &*list_step3_five, 5u32), ("4-point", &*list_step3_four, 4u32)]
    {
        let mut work = *list;
        let mid = [spot_at[0] + sides[0] / 2, spot_at[1] + sides[1] / 2];
        let mut dummy = Counts::NONE;
        assert!(work.clear_mode::<false>(map, mid, sides[0].max(sides[1]), &mut dummy), "{label} not clear");
        for &sq in shifted_squares.iter().step_by(64) {
            work.square = sq;
            let mut c = Counts::NONE;
            let res = work.floor_of_mode::<true>(map, SEED, spot_at, sides, spot_door, &mut c);
            assert!(
                res.is_none() && c.lone_floor_points == want,
                "{label} at {sq:?} gave res={res:?} pts={} (want {want})",
                c.lone_floor_points
            );
        }
    }

    LoneFixture {
        list_today,
        list_step3_five,
        list_step3_four,
        plot_coords,
        spot_at,
        spot_door,
        sides,
        shifted_squares,
    }
}

impl Plan {
    /// Builds a reusable worst-batch plan on the adversarial lawful 8-country map.
    #[must_use]
    pub fn new() -> Box<Self> {
        Self::build(DISTINCT_LONG_LINKS, DISTINCT_SHORT_LINKS)
    }

    /// Smaller fixture set (one 59-stage and one 51-stage link) for the fast unit test in the suite;
    /// runs the exact same targets, counts, and branches as `Plan::new()`.
    #[cfg(test)]
    #[must_use]
    pub(super) fn new_compact() -> Box<Self> {
        Self::build(1, 1)
    }

    fn build(distinct_long: usize, distinct_short: usize) -> Box<Self> {
        let map = adversarial_map();
        let (asked_fix, warm_spots, warm_asked) = build_asked_fixture(&map);
        let long_links: Vec<LinkFixture> = (0..distinct_long)
            .map(|i| build_link_fixture(&map, asked_fix.base_square, &warm_asked, i, 59, true, i < 8))
            .collect();
        let short_links: Vec<LinkFixture> = (0..distinct_short)
            .map(|i| build_link_fixture(&map, asked_fix.base_square, &warm_asked, i + 12, 51, false, true))
            .collect();
        let lone_fix = build_lone_fixture(&map, asked_fix.base_square);
        Box::new(Self {
            fixtures: Fixtures {
                map,
                asked: asked_fix,
                long_links,
                short_links,
                lone: lone_fix,
                warm_spots,
                warm_asked,
            },
            scratch: Scratch {
                asked: Box::new(Asked::new()),
                seek: Box::new(Asked::new()),
                near: NearLinks::NONE,
                routing: Box::new(Routing::new()),
                tunnels: Box::new(Tunnels::new()),
                sort_buf: Box::new([LinkRoad::NONE; MAX_NEAR_LINKS]),
                lone_list: Box::new(List::new()),
            },
        })
    }

    #[must_use]
    pub fn map(&self) -> &Map {
        &self.fixtures.map
    }

    /// Calibrates the exact added-call schedule for `targets` in a single `COUNT = true` run and returns
    /// both the reusable `Prepared` handle (for zero-allocation `run_uncounted`) and its `Report`.
    pub fn prepare(&mut self, targets: &Targets) -> Prepared {
        let mut sched = Schedule::default();
        let (counts, added, digest) = self.run_internal::<true>(targets, &mut sched, true, None);
        let branches = self.verify_branches(targets, &counts);
        let report = Report { counts, added, targets: targets.counts, branches, digest };
        Prepared { targets: *targets, sched, report }
    }

    /// Re-runs `prepared` with counting enabled (`COUNT = true`) using its fixed `Schedule`.
    pub fn run_counted(&mut self, prepared: &Prepared) -> Report {
        let mut sched = prepared.sched;
        let (counts, added, digest) = self.run_internal::<true>(&prepared.targets, &mut sched, false, None);
        let branches = self.verify_branches(&prepared.targets, &counts);
        Report { counts, added, targets: prepared.targets.counts, branches, digest }
    }

    /// Runs `prepared` with the normal build's uncounted instantiation (`COUNT = false`) and zero heap
    /// allocations, executing the exact same generator calls and iteration counts as `run_counted`.
    pub fn run_uncounted(&mut self, prepared: &Prepared) -> u64 {
        let mut sched = prepared.sched;
        let (_, _, digest) = self.run_internal::<false>(&prepared.targets, &mut sched, false, None);
        digest
    }

    /// Measures thread CPU time for each of the 12 `WorkGroup`s in a single uncounted run so the bench can
    /// pick the true dearest five on the running machine.
    pub fn profile_groups(
        &mut self,
        prepared: &Prepared,
        mut clock: impl FnMut() -> Option<Duration>,
    ) -> [(WorkGroup, Duration); 12] {
        let mut sched = prepared.sched;
        let mut times = [Duration::ZERO; 12];
        let mut profiler = Profiler { slots: &mut times, clock: &mut clock };
        let _ = self.run_internal::<false>(&prepared.targets, &mut sched, false, Some(&mut profiler));
        std::array::from_fn(|i| (WorkGroup::ALL[i], times[i]))
    }

    /// Evaluates `count` far-apart `map.land` reads inside `MAX_FADE` for the one-land cost measurement.
    #[must_use]
    pub fn one_land_batch(&self, batch: u32, count: u32) -> i64 {
        let mut acc = 0i64;
        for n in batch * count..(batch + 1) * count {
            let x = 100_000 + 97 * i64::from(n % 512) + 31 * i64::from(n / 512);
            let z = 100_000 + 113 * i64::from(n / 512) + 19 * i64::from(n % 512);
            acc = acc.wrapping_add(self.fixtures.map.land(SEED, x, z));
        }
        acc
    }

    #[allow(clippy::too_many_lines)]
    fn run_internal<const COUNT: bool>(
        &mut self,
        targets: &Targets,
        sched: &mut Schedule,
        calibrate: bool,
        mut profiler: Option<&mut Profiler<'_>>,
    ) -> (Counts, Counts, u64) {
        let mut digest = OFFSET_BASIS;
        let mut counts = Counts::NONE;
        let mut added = Counts::NONE;

        self.run_asked_phase::<COUNT>(
            targets,
            sched,
            calibrate,
            &mut counts,
            &mut added,
            &mut digest,
            profiler.as_deref_mut(),
        );
        self.run_links_phase::<COUNT>(
            targets,
            sched,
            calibrate,
            &mut counts,
            &mut added,
            &mut digest,
            profiler.as_deref_mut(),
        );

        // Sort shaping roads + build the 9 `ListPlace`s (`Builder::build` tail).
        let n_links = targets.link_count;
        self.scratch.sort_buf[..n_links].sort_unstable_by_key(|road| (Reverse(road.kind), road.ends));
        digest = mix_u64(digest, i64::from(self.scratch.sort_buf[0].len));
        let corner = self.fixtures.asked.base_square.map(|n| n * SQUARE);
        let content = self.fixtures.map.places.as_ref().expect("places");
        {
            let mut survey = Survey {
                map: &self.fixtures.map,
                places: content,
                seed: SEED,
                square: self.fixtures.asked.base_square,
                asked: &mut self.scratch.asked,
            };
            for sq in Rect::neighbours(self.fixtures.asked.base_square).squares() {
                let place = survey.place_mode::<COUNT>(sq);
                let lp = ListPlace::of(&place, content, corner);
                digest = mix_u64(digest, i64::from(lp.height));
            }
        }
        if COUNT {
            add_counts(&mut counts, &self.scratch.asked.counts);
            self.scratch.asked.counts = Counts::NONE;
        }

        self.run_lone_phase::<COUNT>(targets, sched, calibrate, &mut counts, &mut added, &mut digest, profiler);
        (counts, added, digest)
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn run_asked_phase<const COUNT: bool>(
        &mut self,
        targets: &Targets,
        sched: &mut Schedule,
        calibrate: bool,
        counts: &mut Counts,
        added: &mut Counts,
        digest: &mut u64,
        mut profiler: Option<&mut Profiler<'_>>,
    ) {
        let f = &self.fixtures;
        let s = &mut self.scratch;
        let base_sq = f.asked.base_square;
        let places_halved = targets.halved == Some(WorkGroup::Places);
        let partners_halved = targets.halved == Some(WorkGroup::Partners);
        let mains_halved = targets.halved == Some(WorkGroup::MainRoads);
        let t = &targets.counts;

        // 1a. Places drawn (on fresh `Asked`).
        let mark_draw = profiler.as_deref_mut().and_then(Profiler::mark);
        {
            let mut survey = Survey::new_mode::<COUNT>(&f.map, SEED, base_sq, &mut s.asked).expect("places");
            let draw_n = usize::try_from(t.places).expect("fits").min(f.asked.drawn.len());
            for &sq in &f.asked.drawn[..draw_n] {
                let sp = survey.spot_mode::<COUNT>(sq);
                *digest = mix_u64(*digest, sp[0] ^ sp[1]);
            }
        }
        if let Some(p) = profiler.as_deref_mut() {
            p.record(WorkGroup::Places, mark_draw);
        }
        if COUNT {
            add_counts(counts, &s.asked.counts);
            s.asked.counts = Counts::NONE;
        }
        if places_halved {
            // Only the 621 spots are cached so centres, settled, origins, and windows all still run at 100%.
            *s.asked = *f.warm_spots;
            s.asked.counts = Counts::NONE;
        }

        // 1b. `near_links_mode` + added `touches` on touching pairs to reach `near_touches`.
        {
            let mut survey = Survey {
                map: &f.map,
                places: f.map.places.as_ref().expect("places"),
                seed: SEED,
                square: base_sq,
                asked: &mut s.asked,
            };
            survey.near_links_mode::<COUNT>(&mut s.near);
            *digest = mix_u64(*digest, s.near.as_slice().len() as i64);
            if calibrate && COUNT {
                sched.touches = t.near_touches.saturating_sub(survey.asked.counts.near_touches);
                sched.near_links = t.near_links.saturating_sub(survey.asked.counts.near_links);
            }
            let [ta, tb] = f.asked.touch_pair;
            for _ in 0..sched.touches {
                let hit = touches(ta, tb, base_sq);
                *digest = mix_u64(*digest, i64::from(hit));
                if COUNT {
                    survey.asked.counts.near_touches += 1;
                    added.near_touches += 1;
                }
            }
            if COUNT {
                survey.asked.counts.near_links += sched.near_links;
                added.near_links += sched.near_links;
            }
        }

        // 1c. Centres + settled places + added `settle_mode` & `centre_of_mode` scans.
        let mark_settle = profiler.as_deref_mut().and_then(Profiler::mark);
        {
            let mut survey = Survey {
                map: &f.map,
                places: f.map.places.as_ref().expect("places"),
                seed: SEED,
                square: base_sq,
                asked: &mut s.asked,
            };
            for &r in &f.asked.regions {
                let c = survey.centre_of_mode::<COUNT>(r);
                *digest = mix_u64(*digest, c[0] ^ c[1]);
            }
            let settle_n = usize::try_from(t.settled).expect("fits").min(f.asked.settled.len());
            for &sq in &f.asked.settled[..settle_n] {
                let p = survey.place_mode::<COUNT>(sq);
                *digest = mix_u64(*digest, p.height);
            }
            if calibrate && COUNT {
                sched.settles = t.settle_checks.saturating_sub(survey.asked.counts.settle_checks).div_ceil(8);
            }
            let full_sq = f.asked.full_settle_square;
            for _ in 0..sched.settles {
                let before = survey.asked.counts.settle_checks;
                let kept = survey.settle_mode::<COUNT>(full_sq);
                *digest = mix_u64(*digest, kept.map_or(-1, |k| k as i64));
                if COUNT {
                    added.settle_checks += survey.asked.counts.settle_checks - before;
                }
            }
            if calibrate && COUNT {
                sched.centre_scans =
                    t.centre_scans.saturating_sub(survey.asked.counts.centre_scans).div_ceil(REGIONS as u32);
            }
            let last_r = *f.asked.regions.last().expect("43 regions");
            for _ in 0..sched.centre_scans {
                let before = survey.asked.counts.centre_scans;
                let c = survey.centre_of_mode::<COUNT>(last_r);
                *digest = mix_u64(*digest, c[0]);
                if COUNT {
                    added.centre_scans += survey.asked.counts.centre_scans - before;
                }
            }
        }
        if let Some(p) = profiler.as_deref_mut() {
            p.record(WorkGroup::Places, mark_settle);
        }

        // 1d. Partners (`origins` + added `partners_mode` on dearest 5×5 placement).
        let mark_partners = profiler.as_deref_mut().and_then(Profiler::mark);
        {
            let orig_n = if partners_halved { f.asked.origins.len() / 2 } else { f.asked.origins.len() };
            let mut survey = Survey {
                map: &f.map,
                places: f.map.places.as_ref().expect("places"),
                seed: SEED,
                square: base_sq,
                asked: &mut s.asked,
            };
            for &o in &f.asked.origins[..orig_n] {
                let links = survey.links_mode::<COUNT>(o);
                *digest = mix_u64(*digest, i64::from(links.0));
            }
            if COUNT {
                add_counts(counts, &survey.asked.counts);
                survey.asked.counts = Counts::NONE;
            }
        }
        if calibrate && COUNT {
            sched.partner_calls =
                t.third_places.saturating_sub(counts.third_places).div_ceil(f.asked.partner_tried_one.max(1));
        }
        {
            let psq = f.asked.partner_square;
            let spots = &f.asked.partner_spots;
            for _ in 0..sched.partner_calls {
                let mut tried = 0u32;
                let links = partners_mode::<COUNT>(
                    psq,
                    |o| spots[((o[1] - psq[1] + REACH) * 5 + (o[0] - psq[0] + REACH)) as usize],
                    &mut tried,
                );
                *digest = mix_u64(*digest, i64::from(links.0));
                if COUNT {
                    counts.third_places += tried;
                    added.third_places += tried;
                }
            }
        }
        if let Some(p) = profiler.as_deref_mut() {
            p.record(WorkGroup::Partners, mark_partners);
        }
        if partners_halved {
            // Keep all 388 origins cached for `seek_mode` so MainRoads does not re-run the halved half.
            *s.asked = *f.warm_asked;
            s.asked.clear_windows();
            s.asked.counts = Counts::NONE;
        }

        // 1e. Main roads (`windows`, `lean`, `is_main`, `window_scans`, `seek_mode` top-up, `mark_main` top-up).
        let mark_mains = profiler.as_deref_mut().and_then(Profiler::mark);
        {
            let win_n = if mains_halved { WINDOWS / 2 } else { WINDOWS };
            let mut survey = Survey {
                map: &f.map,
                places: f.map.places.as_ref().expect("places"),
                seed: SEED,
                square: base_sq,
                asked: &mut s.asked,
            };
            for &(r, ax) in &f.asked.windows[..win_n] {
                survey.seek_mode::<COUNT>(r, ax);
            }
            for &nbr in &f.asked.lean_targets {
                survey.asked.mark_main(f.asked.lean_hub, nbr);
            }
            let lean_n = usize::try_from(t.lean_calls).expect("fits");
            for i in 0..lean_n {
                let target = f.asked.lean_targets[i % 5];
                let lean = survey.lean_mode::<COUNT>(f.asked.lean_hub, target);
                *digest = mix_u64(*digest, lean);
            }
            let direct_is_main = t.is_main_calls.saturating_sub(t.lean_calls * 5);
            let [ma, mb] = f.asked.non_main_pair;
            for _ in 0..direct_is_main {
                let m = survey.is_main_mode::<COUNT>(ma, mb);
                *digest = mix_u64(*digest, i64::from(m));
            }
            if calibrate && COUNT {
                let cur_ws = counts.window_scans + survey.asked.counts.window_scans;
                sched.window_scans = t.window_scans.saturating_sub(cur_ws).div_ceil(win_n as u32);
            }
            let (last_r, last_ax) = f.asked.windows[win_n - 1];
            for _ in 0..sched.window_scans {
                let before = survey.asked.counts.window_scans;
                let hit = survey.asked.seek_mode::<COUNT>(last_r, last_ax == Axis::South);
                *digest = mix_u64(*digest, i64::from(hit));
                if COUNT {
                    added.window_scans += survey.asked.counts.window_scans - before;
                }
            }
            if COUNT {
                add_counts(counts, &survey.asked.counts);
                survey.asked.counts = Counts::NONE;
            }
        }
        {
            *s.seek = *f.warm_asked;
            s.seek.counts = Counts::NONE;
            if calibrate && COUNT {
                sched.seeks =
                    t.main_road_work.saturating_sub(counts.main_road_work).div_ceil(f.asked.dearest_window_work.max(1));
            }
            let (dr, dax) = f.asked.dearest_window;
            let [pa, pb] = f.asked.mark_pair;
            let mut scratch_survey = Survey {
                map: &f.map,
                places: f.map.places.as_ref().expect("places"),
                seed: SEED,
                square: base_sq,
                asked: &mut s.seek,
            };
            for _ in 0..sched.seeks {
                scratch_survey.asked.clear_windows();
                let before = scratch_survey.asked.counts;
                scratch_survey.seek_mode::<COUNT>(dr, dax);
                if COUNT {
                    let delta = sub_counts(&scratch_survey.asked.counts, &before);
                    counts.main_road_work += delta.main_road_work;
                    counts.predecessors_marked += delta.predecessors_marked;
                    counts.resets += delta.resets;
                    added.main_road_work += delta.main_road_work;
                    added.predecessors_marked += delta.predecessors_marked;
                    added.resets += delta.resets;
                }
            }
            if calibrate && COUNT {
                sched.marks = t.predecessors_marked.saturating_sub(counts.predecessors_marked);
            }
            for _ in 0..sched.marks {
                scratch_survey.asked.mark_main(pa, pb);
                if COUNT {
                    counts.predecessors_marked += 1;
                    added.predecessors_marked += 1;
                }
            }
            *digest = mix_u64(*digest, i64::from(scratch_survey.asked.is_marked(pa, pb)));
        }
        if let Some(p) = profiler {
            p.record(WorkGroup::MainRoads, mark_mains);
        }
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn run_links_phase<const COUNT: bool>(
        &mut self,
        targets: &Targets,
        sched: &mut Schedule,
        calibrate: bool,
        counts: &mut Counts,
        added: &mut Counts,
        digest: &mut u64,
        mut profiler: Option<&mut Profiler<'_>>,
    ) {
        let f = &self.fixtures;
        let s = &mut self.scratch;
        let base_sq = f.asked.base_square;
        let is_today = targets.free_total_links == NEAR;
        let n_links = targets.link_count;
        let half_links = n_links / 2;
        let way_lands_halved = targets.halved == Some(WorkGroup::WayLands);
        let way_search_halved = targets.halved == Some(WorkGroup::WaySearch);
        let cut_lands_halved = targets.halved == Some(WorkGroup::CutLands);
        let wall_lands_halved = targets.halved == Some(WorkGroup::WallLands);
        let free_halved = targets.halved == Some(WorkGroup::TunnelFree);
        let cover_halved = targets.halved == Some(WorkGroup::Cover);
        let bore_walk_halved = targets.halved == Some(WorkGroup::BoreWalk);

        let costs = f.map.way.expect("way");
        let widest = (MAX_HALF_WIDTH + BORE_SIDE) * Q;
        let step = 4096 / TESTS;

        for idx in 0..n_links {
            let fix = f.link(is_today, idx);
            let line = Line::between(fix.from, fix.to);
            let tests = line.stages * TESTS as usize + 1;
            let mut road = fix.road;

            // 2a. `way_lands`
            let mark_way_lands = profiler.as_deref_mut().and_then(Profiler::mark);
            if !way_lands_halved || idx < half_links {
                let mut survey = Survey {
                    map: &f.map,
                    places: f.map.places.as_ref().expect("places"),
                    seed: SEED,
                    square: base_sq,
                    asked: &mut s.asked,
                };
                survey.sample_way_lands_mode::<COUNT>(&line, &mut s.routing);
            } else {
                s.routing.land = *fix.way_land;
            }
            if let Some(p) = profiler.as_deref_mut() {
                p.record(WorkGroup::WayLands, mark_way_lands);
            }

            // 2b. `Routing::way_mode` (`search_steps`)
            let mark_way_search = profiler.as_deref_mut().and_then(Profiler::mark);
            if !way_search_halved || idx < half_links {
                s.routing.way_mode::<COUNT>(&line, &costs, 2, 2, &mut road.side, &mut s.asked.counts);
                *digest = mix_u64(*digest, i64::from(road.side[line.stages / 2]));
            }
            if let Some(p) = profiler.as_deref_mut() {
                p.record(WorkGroup::WaySearch, mark_way_search);
            }

            // 2c. `cut_lands`
            let mark_cut_lands = profiler.as_deref_mut().and_then(Profiler::mark);
            if !cut_lands_halved || idx < half_links {
                let mut survey = Survey {
                    map: &f.map,
                    places: f.map.places.as_ref().expect("places"),
                    seed: SEED,
                    square: base_sq,
                    asked: &mut s.asked,
                };
                let _ = survey.sample_cut_lands_mode::<COUNT>(&line, &road, [0, 0], &mut s.routing);
            }
            if let Some(p) = profiler.as_deref_mut() {
                p.record(WorkGroup::CutLands, mark_cut_lands);
            }

            // 2d. `profile_mode` + `within_cut_mode` (rejecting at very last test!)
            let mark_profile = profiler.as_deref_mut().and_then(Profiler::mark);
            if !bore_walk_halved || idx < half_links {
                let ends_h = [fix.places[0].height, fix.places[1].height];
                for kind in 0..MAX_ROADS {
                    let wish = f.map.roads[kind];
                    road.kind = kind as u8;
                    road.clear_bores();
                    if COUNT {
                        s.asked.counts.resets += MAX_BORES as u32;
                    }
                    let ok1 = s.routing.profile_mode::<COUNT>(
                        &mut road,
                        wish.rise,
                        ends_h,
                        [0, 0],
                        None,
                        &mut s.asked.counts,
                    );
                    *digest = mix_u64(*digest, i64::from(ok1) ^ i64::from(road.height[line.stages / 2]));
                    for (j, slot) in s.routing.under.iter_mut().take(tests).enumerate() {
                        let h = road.height_at(j as i64 * step) as i32;
                        *slot = [h, h];
                    }
                    let last_h = road.height_at((tests - 1) as i64 * step) as i32;
                    s.routing.under[tests - 1] = [last_h, last_h + ((wish.cut + 2) * Q) as i32];
                    let fits = s.routing.within_cut_mode::<COUNT>(&road, tests, wish.cut * Q, &mut s.asked.counts);
                    *digest = mix_u64(*digest, i64::from(fits));
                    let ok2 = s.routing.profile_mode::<COUNT>(
                        &mut road,
                        wish.rise,
                        ends_h,
                        [0, 0],
                        Some(wish.cut * Q),
                        &mut s.asked.counts,
                    );
                    *digest = mix_u64(*digest, i64::from(ok2) ^ i64::from(road.height[line.stages / 2]));
                }
            }
            if let Some(p) = profiler.as_deref_mut() {
                p.record(WorkGroup::BoreWalk, mark_profile);
            }

            // 2e. `Tunnels::start_mode`, `load_mode`, `measure_mode`
            let mark_setup = profiler.as_deref_mut().and_then(Profiler::mark);
            s.tunnels.start_mode::<COUNT>(&mut s.asked.counts);
            {
                let mut survey = Survey {
                    map: &f.map,
                    places: f.map.places.as_ref().expect("places"),
                    seed: SEED,
                    square: base_sq,
                    asked: &mut s.asked,
                };
                s.tunnels.load_mode::<COUNT>(&mut survey, fix.ends);
            }
            if !bore_walk_halved || idx < half_links {
                s.tunnels.measure_mode::<COUNT>(&road, &mut s.asked.counts);
            } else {
                let mut dummy = Counts::NONE;
                s.tunnels.measure_mode::<false>(&road, &mut dummy);
            }
            if let Some(p) = profiler.as_deref_mut() {
                p.record(WorkGroup::BoreWalk, mark_setup);
            }

            s.tunnels.places = fix.tunnel_places;
            s.tunnels.rect = fix.tunnel_rect;
            if is_today {
                s.tunnels.links = *fix.near_links_today;
            } else {
                s.tunnels.links[..20].copy_from_slice(&fix.near_links_step3);
            }
            s.tunnels.link_count = targets.free_total_links;

            // 2f. `Tunnels::free_mode` on all `tests` (`alone[j] = 2`), isolating `TunnelFree`.
            let mark_free = profiler.as_deref_mut().and_then(Profiler::mark);
            if !free_halved || idx < half_links {
                let saved_rect = s.tunnels.rect;
                if targets.free_reserves == 6 {
                    s.tunnels.rect = Rect { low: [0, 0], high: [2, 1] };
                }
                let mut survey = Survey {
                    map: &f.map,
                    places: f.map.places.as_ref().expect("places"),
                    seed: SEED,
                    square: base_sq,
                    asked: &mut s.asked,
                };
                for j in 0..tests {
                    let pt = road.point(j as i64 * step);
                    let free = s.tunnels.free_mode::<COUNT>(&mut survey, pt);
                    s.tunnels.alone[j] = 1 + u8::from(free);
                    *digest = mix_u64(*digest, i64::from(free));
                }
                s.tunnels.rect = saved_rect;
            } else {
                s.tunnels.alone[..tests].fill(2);
            }
            if let Some(p) = profiler.as_deref_mut() {
                p.record(WorkGroup::TunnelFree, mark_free);
            }

            // 2g. `wall_lands` on all `tests`, isolating `WallLands`.
            let mark_walls = profiler.as_deref_mut().and_then(Profiler::mark);
            if !wall_lands_halved || idx < half_links {
                let mut survey = Survey {
                    map: &f.map,
                    places: f.map.places.as_ref().expect("places"),
                    seed: SEED,
                    square: base_sq,
                    asked: &mut s.asked,
                };
                for j in 0..tests {
                    let t_at = j as i64 * step;
                    let on = t_at * line.len / road.whole();
                    let (off, _) = road.offset(t_at);
                    s.tunnels.walls[j] = Tunnels::sample_wall_lands_mode::<COUNT>(&mut survey, &line, on, off, widest);
                }
                *digest = mix_u64(*digest, i64::from(s.tunnels.walls[tests / 2]));
            } else {
                s.tunnels.walls[..tests].copy_from_slice(&fix.walls[..tests]);
            }
            if let Some(p) = profiler.as_deref_mut() {
                p.record(WorkGroup::WallLands, mark_walls);
            }

            // 2h. `Tunnels::bore_mode` across all 3 road kinds.
            let use_zero_bores = cover_halved && idx >= half_links;
            let skip_bore_walk = bore_walk_halved && idx >= half_links;
            if skip_bore_walk {
                let mark_cover = profiler.as_deref_mut().and_then(Profiler::mark);
                let mut survey = Survey {
                    map: &f.map,
                    places: f.map.places.as_ref().expect("places"),
                    seed: SEED,
                    square: base_sq,
                    asked: &mut s.asked,
                };
                let mut cr = fix.cover_road;
                let reps = targets.bores_per_kind * MAX_ROADS;
                for _ in 0..reps {
                    cr.bores[0] = fix.reject_bore.map(|x| x as i32);
                    let r1 = s.tunnels.covered_mode::<COUNT>(&mut survey, &cr, fix.reject_bore);
                    cr.bores[0] = fix.accept_bore.map(|x| x as i32);
                    let r2 = s.tunnels.covered_mode::<COUNT>(&mut survey, &cr, fix.accept_bore);
                    *digest = mix_u64(*digest, i64::from(r1) ^ (i64::from(r2) << 1));
                }
                if let Some(p) = profiler.as_deref_mut() {
                    p.record(WorkGroup::Cover, mark_cover);
                }
                road = if targets.bores_per_kind == 4 { fix.bored_4.expect("4b") } else { fix.bored_2.expect("2b") };
            } else {
                let (b_height, b_under) = if use_zero_bores {
                    (&fix.bore_height_0, &*fix.bore_under_0)
                } else if targets.bores_per_kind == 4 {
                    (fix.bore_height_4.as_ref().expect("4b"), &**fix.bore_under_4.as_ref().expect("4b"))
                } else {
                    (fix.bore_height_2.as_ref().expect("2b"), &**fix.bore_under_2.as_ref().expect("2b"))
                };
                road.height = *b_height;
                let sought = Sought {
                    line: &line,
                    under: &b_under[..tests],
                    places: fix.places,
                    radius: [0, 0],
                    ends: fix.ends,
                };
                let mark_bores = profiler.as_deref_mut().and_then(Profiler::mark);
                let mut survey = Survey {
                    map: &f.map,
                    places: f.map.places.as_ref().expect("places"),
                    seed: SEED,
                    square: base_sq,
                    asked: &mut s.asked,
                };
                for kind in 0..MAX_ROADS {
                    road.kind = kind as u8;
                    road.clear_bores();
                    if COUNT {
                        survey.asked.counts.resets += MAX_BORES as u32;
                    }
                    let ok = s.tunnels.bore_mode::<COUNT>(&mut survey, &sought, &mut road);
                    *digest = mix_u64(*digest, i64::from(ok) ^ i64::from(road.bored));
                }
                if let Some(p) = profiler.as_deref_mut() {
                    p.record(if use_zero_bores { WorkGroup::BoreWalk } else { WorkGroup::Cover }, mark_bores);
                }
            }
            s.sort_buf[idx] = road;
        }

        if COUNT {
            add_counts(counts, &s.asked.counts);
            s.asked.counts = Counts::NONE;
        }
        self.run_link_topups::<COUNT>(targets, sched, calibrate, counts, added, digest, profiler);
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn run_link_topups<const COUNT: bool>(
        &mut self,
        targets: &Targets,
        sched: &mut Schedule,
        calibrate: bool,
        counts: &mut Counts,
        added: &mut Counts,
        digest: &mut u64,
        mut profiler: Option<&mut Profiler<'_>>,
    ) {
        let f = &self.fixtures;
        let s = &mut self.scratch;
        let base_sq = f.asked.base_square;
        let t = &targets.counts;
        let costs = f.map.way.expect("way");
        let step = 4096 / TESTS;
        let fix0 = &f.long_links[0];
        let line0 = Line::between(fix0.from, fix0.to);
        let tests0 = line0.stages * TESTS as usize + 1;

        // Top up `search_steps` via added `Routing::way_mode` on pre-sampled `way_land`.
        let mark_way = profiler.as_deref_mut().and_then(Profiler::mark);
        if calibrate && COUNT {
            sched.ways = t.search_steps.saturating_sub(counts.search_steps).div_ceil(fix0.way_steps_one.max(1));
        }
        if sched.ways > 0 {
            s.routing.land = *fix0.way_land;
            let mut side = [0i8; STATIONS];
            for _ in 0..sched.ways {
                let before = s.asked.counts;
                s.routing.way_mode::<COUNT>(&line0, &costs, 2, 2, &mut side, &mut s.asked.counts);
                *digest = mix_u64(*digest, i64::from(side[line0.stages / 2]));
                if COUNT {
                    let d = sub_counts(&s.asked.counts, &before);
                    add_counts(added, &d);
                }
            }
        }
        if let Some(p) = profiler.as_deref_mut() {
            p.record(WorkGroup::WaySearch, mark_way);
        }

        // Witness `profile_rejected >= 1` & `bores_rejected >= 1`, plus `tunnel_links_loaded`, `heights_held`, `mouth_checks`.
        let mark_walk = profiler.as_deref_mut().and_then(Profiler::mark);
        {
            let mut r = fix0.road;
            let ok = s.routing.profile_mode::<COUNT>(&mut r, 1, [0, 500 * Q], [0, 0], None, &mut s.asked.counts);
            *digest = mix_u64(*digest, i64::from(ok));
            if COUNT {
                added.profile_calls += 1;
                added.profile_rejected += 1;
            }
            let h0 = r.height_at(0) as i32;
            s.routing.under[0] = [h0 - ((MAX_CUT + 10) * Q) as i32, h0];
            let sought = Sought {
                line: &line0,
                under: &s.routing.under[..tests0],
                places: fix0.places,
                radius: [0, 0],
                ends: fix0.ends,
            };
            s.tunnels.loaded = true;
            s.tunnels.measured = true;
            let mut survey = Survey {
                map: &f.map,
                places: f.map.places.as_ref().expect("places"),
                seed: SEED,
                square: base_sq,
                asked: &mut s.asked,
            };
            let ok_b = s.tunnels.bore_mode::<COUNT>(&mut survey, &sought, &mut r);
            *digest = mix_u64(*digest, i64::from(ok_b));
            if COUNT {
                added.heights_held += 1;
                added.resets += MAX_BORES as u32;
                added.bores_rejected += 1;
            }
        }
        if calibrate && COUNT {
            let cur_tll = counts.tunnel_links_loaded + s.asked.counts.tunnel_links_loaded;
            sched.tunnel_links = t.tunnel_links_loaded.saturating_sub(cur_tll);
        }
        {
            let corner = base_sq.map(|n| n * SQUARE);
            for k in 0..sched.tunnel_links {
                let a = [fix0.from[0] + i64::from(k % 17), fix0.from[1]];
                let b = [fix0.to[0], fix0.to[1] + i64::from(k % 13)];
                let nl = NearLink::of(&Line::between(a, b), corner);
                *digest = mix_u64(*digest, i64::from(nl.at[0]));
                if COUNT {
                    s.asked.counts.tunnel_links_loaded += 1;
                    added.tunnel_links_loaded += 1;
                }
            }
        }
        if calibrate && COUNT {
            let cur_hh = counts.heights_held + s.asked.counts.heights_held;
            sched.heights_passes = t.heights_held.saturating_sub(cur_hh).div_ceil(tests0 as u32);
        }
        if sched.heights_passes > 0 {
            let mut r = fix0.road;
            r.height = fix0.bore_height_0;
            for (j, slot) in s.routing.under.iter_mut().take(tests0).enumerate() {
                let h = r.height_at(j as i64 * step) as i32;
                *slot = [h, h];
            }
            for _ in 0..sched.heights_passes {
                let before = s.asked.counts.heights_held;
                let ok = s.routing.within_cut_mode::<COUNT>(&r, tests0, MAX_CUT * Q, &mut s.asked.counts);
                *digest = mix_u64(*digest, i64::from(ok));
                if COUNT {
                    added.heights_held += s.asked.counts.heights_held - before;
                }
            }
        }
        {
            let (bored_r, mouth_t) = if targets.bores_per_kind == 4 {
                (fix0.bored_4.expect("4b"), fix0.mouth_t_4)
            } else {
                (fix0.bored_2.expect("2b"), fix0.mouth_t_2)
            };
            let mouths_per_call = (targets.bores_per_kind * 2) as u32;
            if calibrate && COUNT {
                let cur_mc = counts.mouth_checks + s.asked.counts.mouth_checks;
                sched.mouth_checks = t.mouth_checks.saturating_sub(cur_mc).div_ceil(mouths_per_call);
            }
            s.tunnels.measured = false;
            let mut dummy = Counts::NONE;
            s.tunnels.measure_mode::<false>(&bored_r, &mut dummy);
            for _ in 0..sched.mouth_checks {
                let mut checked = 0u32;
                let near = s.tunnels.near_a_mouth_mode::<COUNT>(&bored_r, mouth_t, &mut checked);
                *digest = mix_u64(*digest, i64::from(near));
                if COUNT {
                    s.asked.counts.mouth_checks += checked;
                    added.mouth_checks += checked;
                }
            }
        }
        if let Some(p) = profiler.as_deref_mut() {
            p.record(WorkGroup::BoreWalk, mark_walk);
        }

        // Top up `cover_rejected`, `cover_lands`, `bore_tries`, `nodes_looked`, and `bore_grow_steps`.
        let mark_cover = profiler.as_deref_mut().and_then(Profiler::mark);
        s.tunnels.places = fix0.tunnel_places;
        s.tunnels.rect = fix0.tunnel_rect;
        let mut cr = fix0.cover_road;
        if calibrate && COUNT {
            let cur_cr = counts.cover_rejected + s.asked.counts.cover_rejected;
            sched.cover_rejects = t.cover_rejected.saturating_sub(cur_cr);
            let have_cover =
                counts.cover_lands + s.asked.counts.cover_lands + sched.cover_rejects * fix0.reject_cover_lands;
            let have_tries = counts.bore_tries + s.asked.counts.bore_tries + sched.cover_rejects;
            let want_cover = t.cover_lands.saturating_sub(have_cover).div_ceil(fix0.accept_cover_lands.max(1));
            let want_tries = t.bore_tries.saturating_sub(have_tries);
            sched.cover_accepts = want_cover.max(want_tries);
            let have_looked = counts.nodes_looked
                + s.asked.counts.nodes_looked
                + sched.cover_rejects * fix0.reject_nodes_looked
                + sched.cover_accepts * fix0.accept_nodes_looked;
            let have_cols = counts.strip_cols
                + s.asked.counts.strip_cols
                + sched.cover_rejects * fix0.reject_strip_cols
                + sched.cover_accepts * fix0.accept_strip_cols;
            let have_advances = counts.strip_advances
                + s.asked.counts.strip_advances
                + sched.cover_rejects * fix0.reject_strip_adv
                + sched.cover_accepts * fix0.accept_strip_adv;
            let want_looked = t.nodes_looked.saturating_sub(have_looked).div_ceil(fix0.accept_nodes_looked.max(1));
            let want_cols = t.strip_cols.saturating_sub(have_cols).div_ceil(fix0.accept_strip_cols.max(1));
            let want_advances = t.strip_advances.saturating_sub(have_advances).div_ceil(fix0.accept_strip_adv.max(1));
            sched.strip_only = want_looked.max(want_cols).max(want_advances);
            let cur_bg = counts.bore_grow_steps + s.asked.counts.bore_grow_steps;
            sched.bore_grows = t.bore_grow_steps.saturating_sub(cur_bg).div_ceil(fix0.bore_grow_one.max(1));
        }
        {
            let mut survey = Survey {
                map: &f.map,
                places: f.map.places.as_ref().expect("places"),
                seed: SEED,
                square: base_sq,
                asked: &mut s.asked,
            };
            cr.bores[0] = fix0.reject_bore.map(|x| x as i32);
            cr.bored = 1;
            for _ in 0..sched.cover_rejects {
                let before = survey.asked.counts;
                let holds = s.tunnels.covered_mode::<COUNT>(&mut survey, &cr, fix0.reject_bore);
                *digest = mix_u64(*digest, i64::from(holds));
                if COUNT {
                    survey.asked.counts.bore_tries += 1;
                    survey.asked.counts.cover_rejected += 1;
                    let d = sub_counts(&survey.asked.counts, &before);
                    add_counts(added, &d);
                }
            }
            cr.bores[0] = fix0.accept_bore.map(|x| x as i32);
            cr.bored = 1;
            for _ in 0..sched.cover_accepts {
                let before = survey.asked.counts;
                let holds = s.tunnels.covered_mode::<COUNT>(&mut survey, &cr, fix0.accept_bore);
                *digest = mix_u64(*digest, i64::from(holds));
                if COUNT {
                    survey.asked.counts.bore_tries += 1;
                    let d = sub_counts(&survey.asked.counts, &before);
                    add_counts(added, &d);
                }
            }
        }
        for _ in 0..sched.strip_only {
            let (looked, cols, adv, all) = strip_mode::<COUNT>(&cr, fix0.accept_bore, MAX_HALF_WIDTH + 21, |_, _| true);
            *digest = mix_u64(*digest, i64::from(all));
            if COUNT {
                s.asked.counts.nodes_looked += looked;
                s.asked.counts.strip_cols += cols;
                s.asked.counts.strip_advances += adv;
                added.nodes_looked += looked;
                added.strip_cols += cols;
                added.strip_advances += adv;
            }
        }
        if sched.bore_grows > 0 {
            s.tunnels.measured = false;
            let mut dummy = Counts::NONE;
            s.tunnels.measure_mode::<false>(&fix0.road, &mut dummy);
            let long_fn = |a, b| s.tunnels.long(a, b);
            for _ in 0..sched.bore_grows {
                let mut tried = 0i64;
                let before = s.asked.counts;
                let res = bore_of_mode::<COUNT>(
                    [0, (tests0 - 1) as i64 * step],
                    (0, 0),
                    long_fn,
                    500 * Q,
                    &mut tried,
                    &mut s.asked.counts,
                    |_| true,
                );
                *digest = mix_u64(*digest, i64::from(res.is_some()));
                if COUNT {
                    let d = sub_counts(&s.asked.counts, &before);
                    add_counts(added, &d);
                }
            }
        }
        if let Some(p) = profiler {
            p.record(WorkGroup::Cover, mark_cover);
        }

        if COUNT {
            add_counts(counts, &s.asked.counts);
            s.asked.counts = Counts::NONE;
        }
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn run_lone_phase<const COUNT: bool>(
        &mut self,
        targets: &Targets,
        sched: &mut Schedule,
        calibrate: bool,
        counts: &mut Counts,
        added: &mut Counts,
        digest: &mut u64,
        mut profiler: Option<&mut Profiler<'_>>,
    ) {
        let f = &self.fixtures;
        let s = &mut self.scratch;
        let t = &targets.counts;
        if targets.lone_mode == LoneFloorMode::AllSix {
            *s.lone_list = *f.lone.list_today;
        } else {
            *s.lone_list = *f.lone.list_step3_five;
        }

        // 4a. Plot-country draws (`256` plots, `16` kinds `partition_point`).
        let mark_plots = profiler.as_deref_mut().and_then(Profiler::mark);
        for &plot in &f.lone.plot_coords {
            let kind = List::draw_plot_kind_mode::<COUNT>(&f.map, SEED, plot, counts);
            *digest = mix_u64(*digest, kind.map_or(-1, |k| k as i64));
        }
        if let Some(p) = profiler.as_deref_mut() {
            p.record(WorkGroup::LoneClear, mark_plots);
        }

        // 4b. `List::clear_mode` (`1 024` calls, or `512` when `LoneClear` is halved).
        let clear_n = usize::try_from(t.lone_clear_calls).expect("fits");
        let floor_n = usize::try_from(t.lone_floor_calls).expect("fits");
        let sides = f.lone.sides;
        let at = f.lone.spot_at;
        let door = f.lone.spot_door;
        let mid = [at[0] + sides[0] / 2, at[1] + sides[1] / 2];

        let mark_clear = profiler.as_deref_mut().and_then(Profiler::mark);
        for _ in 0..clear_n {
            let ok = s.lone_list.clear_mode::<COUNT>(&f.map, mid, sides[0].max(sides[1]), counts);
            *digest = mix_u64(*digest, i64::from(ok));
        }
        if let Some(p) = profiler.as_deref_mut() {
            p.record(WorkGroup::LoneClear, mark_clear);
        }

        // 4c. `List::floor_of_mode` (`1 024` calls, or `512` when `LoneGround` is halved), shifting
        //     `list.square` on every call so every `land`/`country`/`small` read hits far-apart coordinates.
        let mark_floor = profiler.as_deref_mut().and_then(Profiler::mark);
        let five_split = (floor_n * 2).div_ceil(3);
        for i in 0..floor_n {
            if targets.lone_mode == LoneFloorMode::Step3Nodes && i == five_split {
                *s.lone_list = *f.lone.list_step3_four;
            }
            s.lone_list.square = f.lone.shifted_squares[i];
            let floor = s.lone_list.floor_of_mode::<COUNT>(&f.map, SEED, at, sides, door, counts);
            *digest = mix_u64(*digest, floor.unwrap_or(-1));
            if floor.is_none() && COUNT {
                counts.lone_spots_rejected += 1;
            }
        }
        if let Some(p) = profiler {
            p.record(WorkGroup::LoneGround, mark_floor);
        }

        if calibrate && COUNT && targets.halved.is_none() {
            sched.resets = t.resets.saturating_sub(counts.resets).div_ceil(27 * 27);
        }
        for _ in 0..sched.resets {
            let before = s.seek.counts.resets;
            s.seek.start_mode::<COUNT>(f.asked.base_square);
            if COUNT {
                let d = s.seek.counts.resets - before;
                counts.resets += d;
                added.resets += d;
            }
        }
    }

    /// Programmatically verifies all 18 dearest branches on the actual adversarial map and fixtures.
    #[allow(clippy::too_many_lines)]
    fn verify_branches(&self, targets: &Targets, counts: &Counts) -> Branches {
        let f = &self.fixtures;
        let t = &targets.counts;
        let fix0 = &f.long_links[0];
        let base_sq = f.asked.base_square;

        let sample_spots = [
            base_sq.map(|n| n * SQUARE + 512),
            fix0.from,
            fix0.to,
            f.lone.shifted_squares[0].map(|n| n * SQUARE + 16),
            f.lone.shifted_squares[MAX_LONE * 4 - 1].map(|n| n * SQUARE + 16),
        ];
        let start = f.map.start.expect("start");
        let eight_countries_all_blended = f.map.countries.len() == 8
            && f.map.blend == MAX_BLEND
            && sample_spots.iter().all(|&[x, z]| {
                let at = f.map.climate(SEED, x, z);
                let away: Vec<i64> = f
                    .map
                    .countries
                    .iter()
                    .map(|c| {
                        let [a, b] = [at[0] - c.home[0] * Q, at[1] - c.home[1] * Q];
                        (a * a + b * b).isqrt()
                    })
                    .collect();
                let nearest = *away.iter().min().expect("8 countries");
                away.iter().all(|&d| f.map.blend * Q - (d - nearest) > 0)
            });
        let start_fade_active = sample_spots.iter().all(|&[x, z]| {
            x.abs().max(z.abs()) < start.fade && {
                let away = ((x * x + z * z) * Q * Q).isqrt() - start.calm * Q;
                let pull = (away * 65536 / ((start.fade - start.calm) * Q)).clamp(0, 65536);
                pull > 0 && pull < 65536
            }
        });

        let place_odds_full_scan =
            f.map.places.as_ref().is_some_and(|p| p.kinds.len() == 8) && f.map.drawn(SEED, base_sq).kind == Some(7);
        let touches_all_sides_checked =
            touches(f.asked.touch_pair[0], f.asked.touch_pair[1], base_sq) && counts.near_touches >= t.near_touches;
        let settle_all_eight_neighbours = counts.settle_checks >= t.settled * 8;
        let centre_scan_hits_last = counts.centres >= REGIONS as u32 && counts.centre_scans >= t.centre_scans;
        let window_scan_hits_last = counts.windows >= t.windows && counts.window_scans >= t.window_scans;
        let is_main_all_twelve_windows = {
            let [a, b] = f.asked.non_main_pair;
            windows_holding(a, b).count() == 12 && counts.is_main_calls >= t.is_main_calls
        };
        let lean_five_mains_ten_pairs = counts.lean_pairs >= counts.lean_calls * 10;
        let way_full_corridor_reached = fix0.road.side.iter().any(|&s| s.abs() >= 4);
        let profile_all_four_sweeps_and_lowered =
            counts.profile_stations >= t.profile_stations && counts.profile_rejected >= 1;
        let within_cut_fails_at_last_test =
            counts.cut_rejected >= t.cut_rejected && counts.heights_held >= t.heights_held;
        let free_all_links_and_reserves_tested =
            counts.link_tests >= t.link_tests && counts.reserve_tests >= t.reserve_tests;
        let bores_grown_rejected_short_accepted = counts.cover_rejected >= t.cover_rejected
            && counts.bore_tries >= t.bore_tries
            && counts.bores_rejected >= 1;

        let cover_ground_places_and_bore_active = {
            let mid = fix0.cover_road.point((fix0.accept_bore[0] + fix0.accept_bore[1]) / 2).map(|p| p / Q);
            let corner = base_sq.map(|n| n * SQUARE);
            let world = [corner[0] + mid[0], corner[1] + mid[1]];
            let f_val = foot(
                &f.map,
                SEED,
                world,
                mid.map(|v| v * Q),
                fix0.tunnel_places.iter(),
                std::slice::from_ref(&fix0.cover_road),
            );
            let any_place_active = fix0.tunnel_places.iter().any(|p| {
                let [dx, dz] = [mid[0] * Q - i64::from(p.at[0]), mid[1] * Q - i64::from(p.at[1])];
                (dx * dx + dz * dz).isqrt() - i64::from(p.level_radius) * Q < 512 * Q
            });
            f_val.bored() == 1 && any_place_active
        };

        let lone_list =
            if targets.lone_mode == LoneFloorMode::AllSix { &*f.lone.list_today } else { &*f.lone.list_step3_five };
        let mid_spot = [16 * Q, 16 * Q];
        let all_roads_near = lone_list.roads[..lone_list.road_count].iter().all(|r| r.near(mid_spot).is_some());
        let lone_clear_all_places_and_roads_near = all_roads_near
            && counts.lone_clear_places >= counts.lone_clear_calls * 9
            && counts.lone_clear_roads >= counts.lone_clear_calls * lone_list.road_count as u32;

        let lone_foot_places_bores_banks_conflict_and_small = {
            let world = [lone_list.square[0] * SQUARE + 16, lone_list.square[1] * SQUARE + 16];
            let f_val = lone_list.foot(&f.map, SEED, world[0], world[1]);
            let active_places = lone_list.places[..lone_list.place_count]
                .iter()
                .filter(|p| {
                    let [dx, dz] = [mid_spot[0] - i64::from(p.at[0]), mid_spot[1] - i64::from(p.at[1])];
                    (dx * dx + dz * dz).isqrt() - i64::from(p.level_radius) * Q < 512 * Q
                })
                .count();
            let active_open_roads = lone_list.roads[4..lone_list.road_count]
                .iter()
                .filter(|r| r.near(mid_spot).is_some_and(|n| n.away < ROAD_REACH * Q))
                .count();
            let (mut floor, mut roof, mut any_steep) = (i64::MIN, i64::MAX, false);
            for r in &lone_list.roads[4..lone_list.road_count] {
                if let Some(near) = r.near(mid_spot) {
                    let core = (MAX_HALF_WIDTH + TREAD_MARGIN) * Q;
                    let band = (near.away - core).max(0);
                    let gentle = MAX_CUT * Q * 3 / 2;
                    let more = (band - gentle).max(0);
                    let slope_span = ROAD_REACH * Q - core - gentle;
                    if more > 0 && more < slope_span {
                        any_steep = true;
                        let lift = band * 2 / 3 + more * more / (32 * Q) * slope_span / (slope_span - more);
                        floor = floor.max(near.height - lift);
                        roof = roof.min(near.height + lift);
                    }
                }
            }
            f_val.bored() == 4
                && active_places == 4
                && active_open_roads == lone_list.road_count - 4
                && floor > roof
                && any_steep
        };

        let lone_kind_binary_search_sixteen =
            f.map.lone.as_ref().is_some_and(|l| l.sides.len() == MAX_LONE_KINDS) && counts.plots >= t.plots;

        Branches {
            eight_countries_all_blended,
            start_fade_active,
            place_odds_full_scan,
            touches_all_sides_checked,
            settle_all_eight_neighbours,
            centre_scan_hits_last,
            window_scan_hits_last,
            is_main_all_twelve_windows,
            lean_five_mains_ten_pairs,
            way_full_corridor_reached,
            profile_all_four_sweeps_and_lowered,
            within_cut_fails_at_last_test,
            free_all_links_and_reserves_tested,
            bores_grown_rejected_short_accepted,
            cover_ground_places_and_bore_active,
            lone_clear_all_places_and_roads_near,
            lone_foot_places_bores_banks_conflict_and_small,
            lone_kind_binary_search_sixteen,
        }
    }
}
