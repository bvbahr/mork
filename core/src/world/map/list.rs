//! A square's list, all that shapes its ground, and the builder that works it out. A list is one value of
//! fixed size and the builder's tables are too, so that nothing is allocated (D-PSG42SGCEEZ762OS).

use std::cmp::Reverse;

use super::lone::{LoneBuilding, MAX_LONE};
use super::road::LinkRoad;
use super::route::Routing;
use super::tunnel::Tunnels;
use super::{Asked, MAX_NEAR_LINKS, Map, NearLinks, Place, Places, Q, Rect, SQUARE, Square, Survey};

/// The places round a square, its own among them.
const PLACES: usize = 9;

/// What a place makes of the ground round it. Its spot is from the list's square's corner, in 256ths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ListPlace {
    pub at: [i32; 2],
    pub height: i32,
    pub level_radius: u16,
    /// Nothing but where roads meet, so its ground keeps none of the land's shape.
    pub crossroads: bool,
}

const _: () = assert!(size_of::<ListPlace>() <= 56);

impl ListPlace {
    pub(super) const NONE: Self = Self { at: [0; 2], height: 0, level_radius: 0, crossroads: false };

    /// `place` as it shapes the ground, counted from `corner`, in voxels.
    pub(super) fn of(place: &Place, places: &Places, corner: [i64; 2]) -> Self {
        let narrow = |n: i64| i32::try_from(n).expect("a place beside a square lies near it");
        Self {
            at: [0, 1].map(|i| narrow((place.at[i] - corner[i]) * Q)),
            height: narrow(place.height),
            level_radius: u16::try_from(places.level_radius(place.kind)).expect("content's radius is small"),
            crossroads: place.kind.is_none(),
        }
    }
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

/// The most a list takes (task/map-squares).
const _: () = assert!(size_of::<List>() <= 19_800);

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
    /// Plots that asked for a lone building, and the lands read for them: one for each one's country, and
    /// one for each node under its spots.
    pub plots: u32,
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
        third_places: 0,
        search_steps: 0,
        main_road_work: 0,
        heights_held: 0,
        wall_lands: 0,
        cover_lands: 0,
        plots: 0,
        lone_lands: 0,
        nodes_shaped: 0,
        nodes_looked: 0,
        links_looked: 0,
        link_tests: 0,
        reserve_tests: 0,
    };

    /// All the lands of the list, a drawn place counted as 25 (task/map-squares).
    pub fn lands(&self) -> u32 {
        25 * self.places + self.way_lands + self.cut_lands + self.wall_lands + self.cover_lands + self.lone_lands
    }
}

/// Works out lists. It holds what one takes, so whoever owns it makes any number with no allocation.
#[derive(Clone, Copy)]
pub struct Builder {
    asked: Asked,
    routing: Routing,
    near: NearLinks,
    tunnels: Tunnels,
}

/// The cap of task/map-squares on a worker's scratch: a builder, and on the stack beside it the places round
/// a square while its partners are sought and a place's main roads while its lean is worked out.
const _: () = assert!(size_of::<Builder>() + 24 * size_of::<[i32; 2]>() + size_of::<([[i32; 2]; 16], u16)>() <= 61_494);

impl Builder {
    pub const fn new() -> Self {
        Self { asked: Asked::new(), routing: Routing::new(), near: NearLinks::NONE, tunnels: Tunnels::new() }
    }

    /// Fills `list` with what shapes the ground of `square`, and returns the work done.
    pub fn build(&mut self, map: &Map, seed: u64, square: Square, list: &mut List) -> Counts {
        let Self { asked, routing, near, tunnels } = self;
        (list.square, list.place_count, list.road_count, list.lone_count) = (square, 0, 0, 0);
        let Some(mut survey) = Survey::new(map, seed, square, asked) else {
            return Counts::NONE;
        };
        survey.near_links(near);
        for ends in near.as_slice() {
            if let Some(road) = survey.lay(routing, tunnels, *ends) {
                list.roads[list.road_count] = road;
                list.road_count += 1;
            }
        }
        list.roads[..list.road_count].sort_unstable_by_key(|road| (Reverse(road.kind), road.ends));
        let corner = square.map(|n| n * SQUARE);
        let content = map.places.as_ref().expect("a survey is made of a map with places");
        for near in Rect::neighbours(square).squares() {
            let place = survey.place(near);
            list.places[list.place_count] = ListPlace::of(&place, content, corner);
            list.place_count += 1;
        }
        let mut counts = survey.asked.counts;
        list.add_lone(map, seed, &mut counts);
        counts
    }
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

/// What the trial's generator reads of a list beyond its ground (task/map-walk, never merged). Positions are voxels
/// of the world, heights 256ths of one.
pub mod trial {
    use super::super::lone::before_door;
    use super::{List, Map, Q, SQUARE};

    /// The place of the list's own square.
    #[derive(Clone, Copy, Debug)]
    pub struct OwnPlace {
        pub at: [i64; 2],
        pub height: i64,
        pub level_radius: i64,
    }

    /// A lone building: its low corner, its sides, the spot before its door and the side the door is on.
    #[derive(Clone, Copy, Debug)]
    pub struct Lone {
        pub at: [i64; 2],
        pub sides: [i64; 2],
        pub before: [i64; 2],
        pub door: u8,
    }

    /// Where a column lies on the nearest road: its kind, how far from the middle and its height there.
    #[derive(Clone, Copy, Debug)]
    pub struct OnRoad {
        pub kind: usize,
        pub away: i64,
        pub height: i64,
    }

    /// A road's middle, a point about every metre.
    #[derive(Clone, Debug)]
    pub struct Route {
        pub kind: usize,
        /// The squares of its two places.
        pub ends: [[i64; 2]; 2],
        /// x and z in 256ths of a voxel, the height in 256ths, and whether it runs in a tunnel.
        pub points: Vec<([i64; 2], i64, bool)>,
    }

    impl List {
        fn corner(&self) -> [i64; 2] {
            self.square.map(|n| n * SQUARE)
        }

        pub fn own_place(&self) -> Option<OwnPlace> {
            let corner = self.corner();
            self.places[..self.place_count]
                .iter()
                .find(|place| place.at.iter().all(|&at| (0..SQUARE * Q).contains(&i64::from(at))))
                .map(|place| OwnPlace {
                    at: [0, 1].map(|i| corner[i] + i64::from(place.at[i]) / Q),
                    height: place.height.into(),
                    level_radius: place.level_radius.into(),
                })
        }

        pub fn lone_buildings(&self, map: &Map) -> Vec<Lone> {
            let Some(kinds) = map.lone.as_ref() else { return Vec::new() };
            let corner = self.corner();
            self.lone[..self.lone_count]
                .iter()
                .map(|lone| {
                    let [w, d] = kinds.sides[usize::from(lone.kind)];
                    let sides = if lone.turned { [d, w] } else { [w, d] };
                    let at = [0, 1].map(|i| corner[i] + i64::from(lone.at[i]));
                    Lone { at, sides, before: before_door(at, sides, lone.door), door: lone.door }
                })
                .collect()
        }

        /// The road nearest to the middle of column (`x`, `z`), if one comes within `within` voxels.
        pub fn nearest_road(&self, x: i64, z: i64, within: i64) -> Option<OnRoad> {
            let spot = [x, z];
            let corner = self.corner();
            let spot = [0, 1].map(|i| (spot[i] - corner[i]) * Q + Q / 2);
            self.roads[..self.road_count]
                .iter()
                .filter_map(|road| {
                    let near = road.near(spot)?;
                    (near.away <= within * Q).then_some(OnRoad {
                        kind: usize::from(road.kind),
                        away: near.away,
                        height: near.height,
                    })
                })
                .min_by_key(|near| near.away)
        }

        pub fn routes(&self) -> Vec<Route> {
            let corner = self.corner();
            self.roads[..self.road_count]
                .iter()
                .map(|road| {
                    let steps = (i64::from(road.len) / (2 * Q)).max(1);
                    let points = (0..=steps)
                        .map(|i| {
                            let t = road.whole() * i / steps;
                            let at = road.point(t);
                            let at = [0, 1].map(|i| corner[i] * Q + at[i]);
                            (at, road.height_at(t), road.within(t) >= 0)
                        })
                        .collect();
                    Route { kind: road.kind.into(), ends: road.ends.map(|end| end.map(i64::from)), points }
                })
                .collect()
        }
    }
}
