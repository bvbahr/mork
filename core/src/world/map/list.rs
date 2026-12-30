//! A square's list, all that shapes its ground, and the builder that works it out. A list is one value of
//! fixed size and the builder's tables are too, so that nothing is allocated (D-PSG42SGCEEZ762OS).

use crate::world::square_tally::{self, Stage};
use std::cmp::Reverse;

use super::lone::{LoneBuilding, MAX_LONE, MAX_LONE_SIDE, PLOT, lone_variant_seed};
use super::road::LinkRoad;
use super::route::Routing;
use super::tunnel::Tunnels;
use super::{
    Asked, COUNT_DEFAULT, MAX_NEAR_LINKS, Map, NearLinks, Place, Places, Q, Rect, SQUARE, Spot, Square, Survey,
};

/// The places round a square, its own among them.
const PLACES: usize = 9;

/// What a place makes of the ground round it. Its spot is from the list's square's corner, in 256ths.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct ListPlace {
    pub at: [i32; 2],
    pub height: i32,
    pub level_radius: u16,
    /// Nothing but where roads meet, so its ground keeps none of the land's shape.
    pub crossroads: bool,
    /// Index in `Places::kinds`, or `u8::MAX` for a crossroads (fits in existing struct padding).
    pub kind: u8,
}

const _: () = assert!(size_of::<ListPlace>() <= 56);

impl ListPlace {
    pub(super) const NONE: Self = Self { at: [0; 2], height: 0, level_radius: 0, crossroads: false, kind: u8::MAX };

    /// `place` as it shapes the ground, counted from `corner`, in voxels.
    pub(super) fn of(place: &Place, places: &Places, corner: [i64; 2]) -> Self {
        let narrow = |n: i64| i32::try_from(n).expect("a place beside a square lies near it");
        Self {
            at: [0, 1].map(|i| narrow((place.at[i] - corner[i]) * Q)),
            height: narrow(place.height),
            level_radius: u16::try_from(places.level_radius(place.kind)).expect("content's radius is small"),
            crossroads: place.kind.is_none(),
            kind: place.kind.map_or(u8::MAX, |k| u8::try_from(k).expect("MAX_PLACE_KINDS fits u8")),
        }
    }
}

/// The order of a list's roads.
pub(super) const fn by_rank(road: &LinkRoad) -> (Reverse<u8>, [[i32; 2]; 2]) {
    (Reverse(road.kind), road.ends)
}

/// All that shapes the ground of one square, the places round it and the roads near it, and the lone
/// buildings that stand in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct List {
    pub(super) square: Square,
    pub(super) places: [ListPlace; PLACES],
    pub(super) place_count: usize,
    /// The least kind first, and among equals by their places' squares: an order that is the world's, so that
    /// two squares break a tie between equal banks alike.
    pub(super) roads: [LinkRoad; MAX_NEAR_LINKS],
    pub(super) road_count: usize,
    /// In the order of their plots, row after row.
    pub(super) lone: [LoneBuilding; MAX_LONE],
    pub(super) lone_count: usize,
}

/// The most a list takes (task/map-squares, step 2: 12 links, 2 bores, offsets in two bytes).
const _: () = assert!(size_of::<List>() <= 7_928);

/// A road near a column on the map: its kind index in `Map::roads` (0 is best), horizontal
/// distance from its centerline in `Q`ths of a voxel, road height at that point in `Q`ths, and
/// whether it belongs to the main-road network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnRoad {
    pub kind: usize,
    pub away: i64,
    pub height: i64,
    pub main: bool,
}

/// This square's own place, in world voxels (`at`, `level_radius`) and `Q`ths of a voxel (`height`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceSpot {
    pub at: Spot,
    pub height: i64,
    pub level_radius: i64,
    pub crossroads: bool,
    /// Index into `Places::kinds`, or `None` for a crossroads.
    pub kind: Option<usize>,
}

/// One lone building placed in this square: even world origin (`at`), plot coordinates (`plot`),
/// even walking-floor height (`floor`), kind/plan indices, winning candidate `spot` (`0..4`),
/// deterministic `variant_seed`, and front entrance outward direction (`door`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoneSpot {
    pub at: Spot,
    pub plot: [i64; 2],
    pub floor: i64,
    pub kind: usize,
    pub plan_idx: usize,
    pub spot: u8,
    pub variant_seed: u64,
    pub door: u8,
}

impl List {
    pub const fn new() -> Self {
        Self {
            square: [0; 2],
            places: [ListPlace::NONE; PLACES],
            place_count: 0,
            roads: [LinkRoad::NONE; MAX_NEAR_LINKS],
            road_count: 0,
            lone: [LoneBuilding::NONE; MAX_LONE],
            lone_count: 0,
        }
    }

    /// Whether any road shaping this square is a main road.
    pub fn has_main_road(&self) -> bool {
        self.roads[..self.road_count].iter().any(|r| r.main)
    }

    /// The nearest road whose centerline lies within `within` voxels of `(x, z)` (world voxels in
    /// this square or on its border), preferring the better road kind (`kind`, 0 best) and breaking
    /// ties by smaller `away`.
    pub fn nearest_road(&self, x: i64, z: i64, within: i64) -> Option<OnRoad> {
        self.nearest_road_point(x, z, within).map(|(road, _)| road)
    }

    /// Like [`Self::nearest_road`], also returning `[dx, dz]` in `Q`ths from `(x, z)` to the
    /// nearest point on the road's centerline.
    pub fn nearest_road_point(&self, x: i64, z: i64, within: i64) -> Option<(OnRoad, [i64; 2])> {
        let spot = [(x - self.square[0] * SQUARE) * Q, (z - self.square[1] * SQUARE) * Q];
        let limit = within * Q;
        let mut best: Option<(OnRoad, [i64; 2])> = None;
        for road in &self.roads[..self.road_count] {
            if !road.in_aabb(spot) {
                continue;
            }
            let Some(near) = road.near(spot) else { continue };
            if near.away > limit {
                continue;
            }
            let cand = OnRoad { kind: usize::from(road.kind), away: near.away, height: near.height, main: road.main };
            if best.is_none_or(|(b, _)| (cand.kind, cand.away) < (b.kind, b.away)) {
                let pt = road.point(near.stage);
                best = Some((cand, [pt[0] - spot[0], pt[1] - spot[1]]));
            }
        }
        best
    }

    /// The road whose tread covers `(x, z)` (world voxels in this square or on its border),
    /// preferring the better road kind (`kind`, 0 best) at junctions and breaking ties by `away`.
    /// Returns `None` where no road's `half_width` reaches `(x, z)`.
    pub fn tread(&self, map: &Map, x: i64, z: i64) -> Option<OnRoad> {
        self.tread_of(map, x, z, self.roads[..self.road_count].iter())
    }

    /// The one of `roads`, counted from this square and in its order, that [`Self::tread`] would tell of `(x, z)`.
    pub(super) fn tread_of<'a>(
        &self,
        map: &Map,
        x: i64,
        z: i64,
        roads: impl Iterator<Item = &'a LinkRoad>,
    ) -> Option<OnRoad> {
        let spot = [(x - self.square[0] * SQUARE) * Q, (z - self.square[1] * SQUARE) * Q];
        let mut best: Option<OnRoad> = None;
        for road in roads {
            if !road.in_aabb(spot) {
                continue;
            }
            let Some(near) = road.near(spot) else { continue };
            let kind = usize::from(road.kind);
            if near.away > map.roads[kind].half_width * Q {
                continue;
            }
            let cand = OnRoad { kind, away: near.away, height: near.height, main: road.main };
            if best.is_none_or(|b| (cand.kind, cand.away) < (b.kind, b.away)) {
                best = Some(cand);
            }
        }
        best
    }

    /// For the tests of the ground that look for a spot of a kind: a point every half stage along the
    /// middle of every road, in voxels, its height in 256ths, and whether it lies in a bore.
    #[cfg(test)]
    pub(crate) fn road_spots(&self) -> impl Iterator<Item = ([i64; 2], i64, bool)> + '_ {
        let corner = self.square.map(|n| n * SQUARE);
        self.roads[..self.road_count].iter().flat_map(move |road| {
            (0..=road.whole()).step_by(2048).map(move |t| {
                let at = road.point(t);
                let bored = road.bores[..usize::from(road.bored)]
                    .iter()
                    .any(|&[from, to]| (i64::from(from)..=i64::from(to)).contains(&t));
                ([0, 1].map(|i| corner[i] + at[i] / Q), road.height_at(t), bored)
            })
        })
    }

    /// This square's own place, or `None` when the map has no places (so `place_count == 0`).
    pub fn own_place(&self) -> Option<PlaceSpot> {
        // `Builder::build_mode` fills `places` in `Rect::neighbours(square)` order (3×3, z outer,
        // x inner), so index 4 is always `self.square` itself.
        if self.place_count < PLACES {
            return None;
        }
        let own = self.places[4];
        let corner = self.square.map(|n| n * SQUARE);
        Some(PlaceSpot {
            at: [0, 1].map(|i| corner[i] + i64::from(own.at[i]).div_euclid(Q)),
            height: i64::from(own.height),
            level_radius: i64::from(own.level_radius),
            crossroads: own.crossroads,
            kind: (!own.crossroads && own.kind != u8::MAX).then_some(usize::from(own.kind)),
        })
    }

    /// Number of lone building plots chosen in this square (`<= MAX_LONE`).
    pub const fn lone_count(&self) -> usize {
        self.lone_count
    }

    /// The `idx`-th lone building plot chosen in this square, without allocating.
    pub fn lone_at(&self, map: &Map, seed: u64, idx: usize) -> Option<LoneSpot> {
        let b = self.lone[..self.lone_count].get(idx)?;
        let kinds = map.lone.as_ref()?;
        let kind = usize::from(b.kind);
        let plan_idx = *kinds.plans.get(kind)?;
        let corner = self.square.map(|n| n * SQUARE);
        let at = [corner[0] + i64::from(b.at[0]), corner[1] + i64::from(b.at[1])];
        let plot = [at[0].div_euclid(PLOT), at[1].div_euclid(PLOT)];
        let spot = b.spot();
        Some(LoneSpot {
            at,
            plot,
            floor: i64::from(b.floor),
            kind,
            plan_idx,
            spot,
            variant_seed: lone_variant_seed(seed, plot, u64::from(spot)),
            door: b.door,
        })
    }

    /// This list's square, by its number along x and along z.
    pub const fn square(&self) -> Square {
        self.square
    }

    /// Whether a body at world spot `at` (in `Q`ths of a voxel) with built-structure clearance `keep`
    /// (`Q`ths) yields to a place, open road (or tunnel within `mouth` `Q`ths of a mouth), or lone
    /// building in this list.
    pub fn yields_spot(&self, map: &Map, seed: u64, at: [i64; 2], keep: i64, mouth: i64) -> bool {
        let spot = [0, 1].map(|i| at[i] - self.square[i] * SQUARE * Q);
        let on_place = self.places[..self.place_count].iter().any(|place| {
            let [dx, dz] = [0, 1].map(|i| spot[i] - i64::from(place.at[i]));
            let off = i64::from(place.level_radius) * Q + keep;
            dx * dx + dz * dz < off * off
        });
        if on_place {
            return true;
        }
        let on_road = self.roads[..self.road_count].iter().any(|road| {
            let limit = map.roads[usize::from(road.kind)].half_width * Q + keep;
            if limit <= super::ROAD_REACH * Q && !road.in_aabb(spot) {
                return false;
            }
            road.near(spot).is_some_and(|near| near.away < limit && road.within(road.abreast(spot)) <= mouth)
        });
        if on_road {
            return true;
        }
        map.lone.as_ref().is_some_and(|kinds| {
            let corner = self.square.map(|n| n * SQUARE);
            self.lone[..self.lone_count].iter().any(|lone| {
                // No lone building's walls exceed `MAX_LONE_SIDE` on either side, as its padded side does not,
                // so a spot already at
                // least `keep` outside that coarse square cannot lie within `keep` of the variant.
                let [bx, bz] = [0, 1].map(|i| {
                    let low = i64::from(lone.at[i]) * Q;
                    (low - spot[i]).max(spot[i] - (low + MAX_LONE_SIDE * Q)).max(0)
                });
                if bx >= keep || bz >= keep || bx * bx + bz * bz >= keep * keep {
                    return false;
                }
                let Some(&plan_idx) = kinds.plans.get(usize::from(lone.kind)) else {
                    return false;
                };
                let world_low = [corner[0] + i64::from(lone.at[0]), corner[1] + i64::from(lone.at[1])];
                let plot = [world_low[0].div_euclid(PLOT), world_low[1].div_euclid(PLOT)];
                let vseed = lone_variant_seed(seed, plot, u64::from(lone.spot()));
                let fp = map.buildings.pick_variant_footprint(plan_idx, vseed);
                let sides = [i64::from(fp.out_w), i64::from(fp.out_d)];
                let [dx, dz] = [0, 1].map(|i| {
                    let low = i64::from(lone.at[i]) * Q;
                    (low - spot[i]).max(spot[i] - (low + sides[i] * Q)).max(0)
                });
                dx * dx + dz * dz < keep * keep
            })
        })
    }

    /// The lone buildings standing in this square, in plot order; empty when `map.lone` is `None`.
    pub fn lone_buildings<'a>(&'a self, map: &'a Map, seed: u64) -> impl Iterator<Item = LoneSpot> + 'a {
        (0..self.lone_count).filter_map(move |idx| self.lone_at(map, seed, idx))
    }
}

impl Default for List {
    fn default() -> Self {
        Self::new()
    }
}

/// The work done for one list, a number for each kind of it that has a cap (task/map-squares). Lands
/// are readings of the ground before places and roads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Places drawn, places whose links were asked, places settled, main roads sought and regions whose
    /// centre was chosen.
    pub places: u32,
    pub origins: u32,
    pub settled: u32,
    pub windows: u32,
    pub centres: u32,
    /// Lands read on the lanes, and under the roads' lines.
    pub way_lands: u32,
    pub cut_lands: u32,
    /// Lands read along links' chords, for the arches of their roads.
    pub chord_lands: u32,
    /// Third places held against a link.
    pub third_places: u32,
    /// Steps of the searches for roads' ways.
    pub search_steps: u32,
    /// Squares looked over to pick the next of a main road's search, and links looked along.
    pub main_road_work: u32,
    /// Tests at which a road's height was held against the land.
    pub heights_held: u32,
    /// Lands read over the walls of bores, and under the cover's nodes.
    pub wall_lands: u32,
    pub cover_lands: u32,
    /// Plots that asked for a lone building (each reads its country once), the ground-node reads under
    /// their spots, and the sum of both (kept for `Case::rows`).
    pub plots: u32,
    pub lone_node_lands: u32,
    pub lone_lands: u32,
    /// Nodes of covers and under lone buildings whose ground was worked out, and nodes looked at to find
    /// the covers'.
    pub nodes_shaped: u32,
    pub nodes_looked: u32,
    /// Links looked through for those near a tunnel's point, tunnels' points held against them, and against
    /// places' reserves.
    pub links_looked: u32,
    pub link_tests: u32,
    pub reserve_tests: u32,
    /// Array elements cleared when resetting tables across `Asked`, `NearLinks`, `Search`, `Routing`,
    /// `LinkRoad::clear_bores` and `Tunnels`.
    pub resets: u32,
    /// `touches` (`octagon` + `meets`) checks in `near_links`, and shaping links kept in `NearLinks`.
    pub near_touches: u32,
    pub near_links: u32,
    /// Linear-scan entries checked in `Asked::centres` and `Asked::windows`.
    pub centre_scans: u32,
    pub window_scans: u32,
    /// Neighbour `too_near`/`claim` checks in `settle`.
    pub settle_checks: u32,
    /// Main-road lookups (`is_main`, each checking `<= 32` window rects), predecessor links marked in
    /// `mains::seek`, `lean` calls and angle pairs evaluated in `lean`.
    pub is_main_calls: u32,
    pub predecessors_marked: u32,
    pub lean_calls: u32,
    pub lean_pairs: u32,
    /// Links laid, stages routed (and backtracked), `profile` calls, stations swept in accepted profiles,
    /// profiles rejected early by height gap, and `within_cut` calls rejected.
    pub way_links: u32,
    pub way_stages: u32,
    pub profile_calls: u32,
    pub profile_stations: u32,
    pub profile_rejected: u32,
    pub cut_rejected: u32,
    /// Places loaded (`ListPlace::of`) and near links built (`NearLink::of`) in `Tunnels::load`.
    pub tunnel_places_loaded: u32,
    pub tunnel_links_loaded: u32,
    /// `speed` (`offset` + `isqrt`) evaluations in `Tunnels::measure`, and calls to `Tunnels::free`.
    pub measure_speeds: u32,
    pub free_calls: u32,
    /// `Walk::test` calls in `Tunnels::bores` and mouths inspected in `near_a_mouth`.
    pub walk_tests: u32,
    pub mouth_checks: u32,
    /// Calls to `bore_of`, iterations of its `grown` + `short` loops, `has_room_cell` checks, cover tries,
    /// failed cover tries, and failed `Tunnels::bore` calls.
    pub bore_runs: u32,
    pub bore_grow_steps: u32,
    pub room_checks: u32,
    pub bore_tries: u32,
    pub cover_rejected: u32,
    pub bores_rejected: u32,
    /// Columns iterated in `tunnel::strip` and `while next[0] < u` advances.
    pub strip_cols: u32,
    pub strip_advances: u32,
    /// Calls to `List::clear` and `List::floor_of`, places and roads checked in `clear`, ground points
    /// read in `floor_of`, and spots rejected in `lone_of`.
    pub lone_clear_calls: u32,
    pub lone_clear_places: u32,
    pub lone_clear_roads: u32,
    pub lone_floor_calls: u32,
    pub lone_floor_points: u32,
    pub lone_spots_rejected: u32,
}

impl Counts {
    pub(super) const NONE: Self = Self {
        places: 0,
        origins: 0,
        settled: 0,
        windows: 0,
        centres: 0,
        way_lands: 0,
        cut_lands: 0,
        chord_lands: 0,
        third_places: 0,
        search_steps: 0,
        main_road_work: 0,
        heights_held: 0,
        wall_lands: 0,
        cover_lands: 0,
        plots: 0,
        lone_node_lands: 0,
        lone_lands: 0,
        nodes_shaped: 0,
        nodes_looked: 0,
        links_looked: 0,
        link_tests: 0,
        reserve_tests: 0,
        resets: 0,
        near_touches: 0,
        near_links: 0,
        centre_scans: 0,
        window_scans: 0,
        settle_checks: 0,
        is_main_calls: 0,
        predecessors_marked: 0,
        lean_calls: 0,
        lean_pairs: 0,
        way_links: 0,
        way_stages: 0,
        profile_calls: 0,
        profile_stations: 0,
        profile_rejected: 0,
        cut_rejected: 0,
        tunnel_places_loaded: 0,
        tunnel_links_loaded: 0,
        measure_speeds: 0,
        free_calls: 0,
        walk_tests: 0,
        mouth_checks: 0,
        bore_runs: 0,
        bore_grow_steps: 0,
        room_checks: 0,
        bore_tries: 0,
        cover_rejected: 0,
        bores_rejected: 0,
        strip_cols: 0,
        strip_advances: 0,
        lone_clear_calls: 0,
        lone_clear_places: 0,
        lone_clear_roads: 0,
        lone_floor_calls: 0,
        lone_floor_points: 0,
        lone_spots_rejected: 0,
    };

    /// All the lands of the list, a drawn place counted as 25 (task/map-squares).
    pub const fn lands(&self) -> u32 {
        25 * self.places
            + self.way_lands
            + self.cut_lands
            + self.chord_lands
            + self.wall_lands
            + self.cover_lands
            + self.plots
            + self.lone_node_lands
    }
}

/// Works out lists. It holds what one takes, so whoever owns it makes any number with no allocation.
#[derive(Clone, Copy)]
pub struct Builder {
    pub(super) asked: Asked,
    pub(super) routing: Routing,
    near: NearLinks,
    pub(super) tunnels: Tunnels,
}

/// The cap of task/map-squares on a worker's scratch: a builder (which holds `Tunnels`'s 512-byte
/// scratch for the window of the room-cell check, keeping it off the stack), and on the stack beside it 324 bytes for
/// the places round a square while its partners are sought and a place's main roads while its lean is
/// worked out.
const _: () = assert!(size_of::<Builder>() + 24 * size_of::<[i32; 2]>() + size_of::<([[i32; 2]; 16], u16)>() <= 61_494);

impl Builder {
    pub const fn new() -> Self {
        Self { asked: Asked::new(), routing: Routing::new(), near: NearLinks::NONE, tunnels: Tunnels::new() }
    }

    /// Fills `list` with what shapes the ground of `square`, and returns the work done (all zeros in a
    /// normal build, where counting is compiled out).
    pub fn build(&mut self, map: &Map, seed: u64, square: Square, list: &mut List) -> Counts {
        self.build_mode::<COUNT_DEFAULT>(map, seed, square, list)
    }

    /// Fills `list` with the normal build's uncounted instantiation (`COUNT = false`), for tests and
    /// benches to time the exact shipped code and check that counting changes no result.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn build_uncounted(&mut self, map: &Map, seed: u64, square: Square, list: &mut List) {
        self.build_mode::<false>(map, seed, square, list);
    }

    pub(super) fn build_mode<const COUNT: bool>(
        &mut self,
        map: &Map,
        seed: u64,
        square: Square,
        list: &mut List,
    ) -> Counts {
        let Self { asked, routing, near, tunnels } = self;
        (list.square, list.place_count, list.road_count, list.lone_count) = (square, 0, 0, 0);
        let Some(mut survey) = Survey::new_mode::<COUNT>(map, seed, square, asked) else {
            return Counts::NONE;
        };
        survey.near_links_mode::<COUNT>(near);
        for ends in near.as_slice() {
            if let Some(road) = survey.lay_mode::<COUNT>(routing, tunnels, *ends) {
                list.roads[list.road_count] = road;
                list.road_count += 1;
            }
        }
        list.roads[..list.road_count].sort_unstable_by_key(by_rank);
        let corner = square.map(|n| n * SQUARE);
        let content = map.places.as_ref().expect("a survey is made of a map with places");
        for near in Rect::neighbours(square).squares() {
            let place = survey.place_mode::<COUNT>(near);
            list.places[list.place_count] = ListPlace::of(&place, content, corner);
            list.place_count += 1;
        }
        let mut counts = if COUNT { survey.asked.counts } else { Counts::NONE };
        square_tally::stage(Stage::ListLone);
        list.add_lone_mode::<COUNT>(map, seed, &mut survey.asked.noise, &mut counts);
        square_tally::rest();
        counts
    }
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}
