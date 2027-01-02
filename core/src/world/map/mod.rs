//! The world's map, worked out from its seed: countries, places, the links between them and their roads,
//! and the ground those make. Every value follows from the seed, the content and a position, in whole
//! numbers, so that every peer has the same map whichever part it asks for first (D-276Z5EFVMZJ73CIW).
//!
//! Along the ground lengths are voxels; heights and whatever `Q` marks are 256ths of one. A *square* is
//! the ground one place lies in, by its number along x and along z.
//!
//! The squares, their margin and the region are sized here and not in content: the bounds on links,
//! and with them on what a square of the map costs, are proven for these.

mod asked;
mod bend;
/// cbindgen:ignore
#[cfg(any(test, feature = "test-hooks"))]
pub mod costliest;
mod country;
mod ground;
mod layers;
mod line;
mod links;
mod list;
mod lone;
mod mains;
mod noise;
mod past;
mod places;
mod road;
mod route;
mod tunnel;
/// cbindgen:ignore
#[cfg(any(test, feature = "test-hooks"))]
pub mod worst_batch;
#[cfg(any(test, feature = "test-hooks"))]
pub mod worst_square;

pub use asked::{Asked, Axis, Rect, Survey, window, windows_holding};
pub use bend::{BEND_LENGTHS, MAX_BEND_REACH};
pub use country::Mix;
pub use ground::Foot;
pub use layers::About;
pub use line::{RoadLine, RoadPoint};
pub use links::{Links, NearLinks, PARTNERS, meets, octagon, partners, touches};
pub use list::{Builder, Counts, List, LoneSpot, OnRoad, PlaceSpot};
pub(crate) use lone::{LONE_SPOTS, nearest_even_floor};
pub use lone::{MAX_LONE, MAX_LONE_DENSITY, MAX_LONE_KINDS, MAX_LONE_SIDE, MIN_LONE_SIDE};
pub use noise::value as value_noise;
pub(crate) use past::PAST_ROADS;
pub use past::{Past, PastRoads};
pub use places::Place;
pub(crate) use road::LinkRoad;

use crate::movement::facets::Limit;
use std::sync::Arc;

use super::block::{MorkBlockId, MorkBlockTable};
use super::buildings::CompiledLibrary;
use super::coords::{ChunkPos, MAX_Y, MIN_Y};

/// Whether `Builder::build` and `Survey` count loops by default: only in tests and benches, never in a
/// normal build, where the `COUNT = false` instantiation drops every counter increment.
pub(super) const COUNT_DEFAULT: bool = cfg!(any(test, feature = "test-hooks"));

/// The parts of a voxel that positions within one are counted in.
pub const Q: i64 = 256;
/// A place's square, in voxels: 1024 m.
pub const SQUARE: i64 = 2048;
/// How far a place keeps from its square's edge: 160 m.
pub const MARGIN: i64 = 320;
/// The most a place or a crossroads levels round its middle, so that its level ground stays in its square.
pub const MAX_LEVEL_RADIUS: i64 = MARGIN;
/// Squares along a region's side; each region has one centre.
pub const REGION: i64 = 4;
/// The farthest places two squares off can be kept apart: 1344 m, what lies between two such squares'
/// places at the least. A spacing that could pass it would have to ask more than the eight squares around.
pub const MAX_SPACING: i64 = SQUARE + 2 * MARGIN;
/// The most links that shape one square.
pub const MAX_NEAR_LINKS: usize = 12;
/// The longest link, 1882 m.
pub const MAX_LINK: i64 = 3764;

/// A road's way is found in stages of 32 m along its link, each of which stands on one of these lanes,
/// 8 m apart, the link's straight line in their middle. It moves at most two lanes from stage to stage.
pub const STAGE: i64 = 64;
pub const LANE: i64 = 16;
pub const LANES: usize = 33;
/// The lanes to one side of the middle.
pub const SIDE_LANES: i64 = 16;
/// The moves a stage may be reached by: two lanes to either side, or none.
pub const MOVES: usize = 5;
/// The stations of the longest link, one more than its stages.
pub const STATIONS: usize = ((MAX_LINK + STAGE / 2) / STAGE) as usize + 1;
/// How often a road's height is held against the land in a stage.
pub const TESTS: i64 = 8;
/// A road does nothing at a node this far from its middle or farther, in voxels: 63.5 m.
pub const ROAD_REACH: i64 = 127;
/// How far the level part of a road reaches past its tread, in voxels: more than a cell's diagonal of
/// nodes, so that no facet of the tread has a node off it.
pub const TREAD_MARGIN: i64 = 6;
/// The nodes the ground is read at lie this far apart, in voxels.
pub const NODE: i64 = 4;
/// The widest half of a road's tread and the deepest cut, in voxels: the level part and the bank as far as
/// the cut end within `ROAD_REACH`, which leaves the bank 16 m to steepen.
pub const MAX_HALF_WIDTH: i64 = 7;
pub const MAX_CUT: i64 = 54;

const _: () = assert!(MAX_HALF_WIDTH + TREAD_MARGIN + MAX_CUT * 3 / 2 + 32 <= ROAD_REACH);

/// A tunnel's room: 6 m high over its road, and 3.5 m past the tread on each side, in voxels. The lattice
/// takes its shape cleanly at these, so content has no say in them.
pub const BORE_CROWN: i64 = 12;
pub const BORE_SIDE: i64 = 7;
/// The most tunnels one road has.
pub const MAX_BORES: usize = 2;
/// The steepest a road with a tunnel may climb, in percent: the highest at which the walls leave the floor
/// as even as the tread outside. A facet's floor is its nodes' heights as long as every node of it, up to
/// the level that the surface reaches, has the floor's value and not the wall's. Such a node lies up to
/// 4√2 past the tread's edge and, over another node of its facet, up to 4 voxels and the road's climb
/// between the two. So `WALL (7 - 4√2) = 5.37` has to hold 4 and that climb. The two nodes are at most
/// 4√2 apart, and on the inside of the tightest bend (232) the road's way between them is 1.058 of that,
/// 5.99. Rounding takes under 0.04 of the 1.37, so 22 % fits (1.36 with it) and 23 % does not (1.42).
pub const MAX_TUNNEL_RISE: i64 = 22;

/// A road's offset from its link's straight line is counted in units of this many 256ths of a voxel, and so
/// in this many to a lane.
pub const OFFSET_UNIT: i64 = 16;
pub const LANE_UNITS: i64 = LANE * Q / OFFSET_UNIT;
/// The tightest radius a road bends at, in voxels: 116 m.
pub const MIN_RADIUS: i64 = 232;
/// The most a road's offset grows over a voxel along its link, as a fraction: 27.7°.
pub const MAX_SLANT: [i64; 2] = [21, 40];
/// The longest stage of a link's road, in 256ths: a link is cut into the whole number of stages nearest its
/// length over `STAGE`, which for one of ten stages or more is off by half a stage in ten at the most.
pub const LONGEST_STAGE: i64 = STAGE * Q * 21 / 20;

/// How much a road's offset may change from one station to the next, in offset units, at a stage `long`
/// 256ths long.
pub const fn most_slant(long: i64) -> i64 {
    long * MAX_SLANT[0] / MAX_SLANT[1] / OFFSET_UNIT
}

/// How much that change may itself change from one stage to the next: the second difference of a radius of
/// `MIN_RADIUS`.
pub const fn most_bend(long: i64) -> i64 {
    long * long / (MIN_RADIUS * Q) / OFFSET_UNIT
}

/// The most a cost of `way` may be. A whole way's sum at it fits the search's numbers, which the
/// reckoning here proves. Land lies within the world's heights, so a stage rises `R` = `MAX_Y - MIN_Y`
/// voxels at most, in 256ths. A link's way has `STATIONS - 1` stages, each with a slant of `d1` and a bend of
/// `d2` offset units of `LANE_UNITS` to the lane, at most those of the longest stage, and so costing at most
/// `STAGE + across d1²/LANE_UNITS² + turn d2²/LANE_UNITS² + steep R²/(100 Q²) + 2 bend`, and its end at
/// most 16 `lean`. A way through a window has
/// fewer than 60 links, each at most `MAX_LINK (256 + wild)/256 + climb (MAX_Y - MIN_Y)`. The product
/// `steep R²` is the largest of all, and `2²⁴` keeps it under `2⁶³`.
pub const MAX_WAY_COST: i64 = 1 << 24;

const _: () = {
    let most = MAX_WAY_COST as i128;
    let rise = ((MAX_Y - MIN_Y) as i128) * Q as i128;
    assert!(most * rise * rise <= i64::MAX as i128);
    let slant = most_slant(LONGEST_STAGE) as i128;
    let bend = most_bend(LONGEST_STAGE) as i128;
    let lane = LANE_UNITS as i128;
    let aside = most * slant * slant / (lane * lane) + most * bend * bend / (lane * lane);
    let stage = STAGE as i128 + aside + most * rise * rise / (100 * (Q * Q) as i128) + 2 * most;
    let way = (STATIONS as i128 - 1) * stage + 16 * most;
    let link = MAX_LINK as i128 * (256 + most) / 256 + most * (MAX_Y - MIN_Y) as i128;
    let window = 60 * link;
    assert!(way < i64::MAX as i128 / 4 && window < i64::MAX as i128 / 4);
    // What `wild` is multiplied by before it is divided.
    assert!(most * 510 * (Q as i128) < i64::MAX as i128);
};

/// The most countries, each of which costs a land one distance.
pub const MAX_COUNTRIES: usize = 8;
/// The most kinds of place.
pub const MAX_PLACE_KINDS: usize = 8;
/// The most kinds of road, and with them the bores one link tries.
pub const MAX_ROADS: usize = 3;
/// The widest a country's `blend` reaches: far past the two slow fields' diagonal.
pub const MAX_BLEND: i64 = 1024;
/// The most a border's `fray` is: as far as a slow field goes.
pub const MAX_FRAY: i64 = 255;
/// The farthest out the start's pull fades: within it the square of a distance in 256ths fits.
pub const MAX_FADE: i64 = 1 << 20;
/// The most a spacing's middle part is stretched.
pub const MAX_STRETCH: i64 = 1024;

/// Bounds on place-building placement parameters in content.
pub const MIN_PLOT_STEP: i64 = 8;
pub const MAX_PLOT_STEP: i64 = 128;
pub const MAX_PLACE_BUILDINGS: usize = 64;
/// Maximum number of settlement plots scanned in one place (`place_plot_count`), bounding
/// stack-allocated plot lists and total spot checks (`MAX_PLACE_PLOTS * 4`).
pub const MAX_PLACE_PLOTS: usize = 256;

/// Exact number of settlement plots scanned for a place of `level_radius` and `plot_step`.
#[must_use]
pub fn place_plot_count(level_radius: i64, plot_step: i64) -> usize {
    if plot_step <= 0 || level_radius < 0 {
        return 0;
    }
    let reach = level_radius / plot_step + 1;
    let max_dist_sq = (level_radius + plot_step) * (level_radius + plot_step);
    let mut count = 0usize;
    let mut pz = -reach;
    while pz <= reach {
        let dz = pz * plot_step;
        let dz_sq = dz * dz;
        let mut px = -reach;
        while px <= reach {
            let dx = px * plot_step;
            if dx * dx + dz_sq <= max_dist_sq {
                count += 1;
            }
            px += 1;
        }
        pz += 1;
    }
    count
}

/// A square by its number along x and along z.
pub type Square = [i64; 2];

/// The map square containing chunk `pos` (each square spans `SQUARE` voxels = 128 chunks).
#[must_use]
pub fn square_of(pos: ChunkPos) -> Square {
    let low = pos.voxel(0);
    square_of_voxel(low.x, low.z)
}

/// The map square containing world voxel column `(x, z)`.
#[must_use]
pub fn square_of_voxel(x: i32, z: i32) -> Square {
    [i64::from(x).div_euclid(SQUARE), i64::from(z).div_euclid(SQUARE)]
}

/// A spot on the ground, in voxels, x and z.
pub type Spot = [i64; 2];

/// What content says of the map, resolved: names are gone, and countries and places lie in the order of
/// their names, so that nothing follows from the order content writes them in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Map {
    pub countries: Vec<Country>,
    /// Countries this much farther than the nearest, in the slow fields' steps, still have a share.
    pub blend: i64,
    /// Where the nearest country of other ground is less than this much farther than the nearest, in the same steps, the
    /// ground may be that one's, in patches.
    pub fray: i64,
    pub start: Option<Start>,
    /// A map without places has no links and no square to ask for.
    pub places: Option<Places>,
    /// The better road first: each becomes the next where the land is too steep for it.
    pub roads: Vec<Road>,
    /// What a road's way costs. A map with roads has it.
    pub way: Option<WayCosts>,
    /// Without it nothing stands alone in the country. Only a map with places has squares to keep them in.
    pub lone: Option<LoneKinds>,
    /// Compiled building library shared by lone and place building placement.
    pub buildings: Arc<CompiledLibrary>,
    /// 256-bit solid-block bitset copied from `MorkBlockTable` for building-entrance strip checks.
    pub solid_blocks: [u64; 4],
    /// The steepest natural ground that is walked up, which the ways to the buildings' doors are laid by
    /// (`MorkWorldgen::walk_limit`). A map whose library holds a plan must have it.
    pub walk_limit: Option<Limit>,
}

impl Map {
    /// Builds the 256-bit solid-block bitset from `table`.
    #[must_use]
    pub fn solid_bits_of(table: &MorkBlockTable) -> [u64; 4] {
        let mut bits = [0_u64; 4];
        for id in 0..table.kinds.min(256) as u16 {
            if table.solid(id) {
                bits[usize::from(id / 64)] |= 1_u64 << (id % 64);
            }
        }
        bits
    }

    /// Every block that a country's ground or a road's tread is of, one maybe more than once: with the worldgen's rock
    /// all that natural ground is made of.
    pub(crate) fn ground_blocks(&self) -> impl Iterator<Item = MorkBlockId> {
        let layers = self.countries.iter().flat_map(|country| [country.layers, country.place_layers]);
        let treads = self.roads.iter().map(|road| road.surface);
        layers.flat_map(|layers| [layers.surface, layers.subsoil]).chain(treads)
    }

    /// Whether block `id` is solid according to [`Self::solid_blocks`].
    #[must_use]
    pub const fn is_block_solid(&self, id: MorkBlockId) -> bool {
        (id as usize) < 256 && ((self.solid_blocks[(id / 64) as usize] >> (id % 64)) & 1 != 0)
    }
}

/// The kinds of building that stand alone in the country, and how many of them there are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoneKinds {
    /// How many plots ask for one, as buildings on a square kilometre.
    pub density: i64,
    /// Each kind's compiled building plan index in `Map::buildings`.
    pub plans: Vec<usize>,
}

/// What a road pays on its way, in voxels of road beside its length. One set for all kinds, since a
/// road's way is sought before its kind is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WayCosts {
    /// For a stage that climbs 5 m, and by the square of the climb for any other.
    pub steep: i64,
    /// For a stage that moves a lane aside, times the square of the lanes.
    pub across: i64,
    /// For a move that changes by a lane, times the square of the change.
    pub turn: i64,
    /// What any road pays for arriving at its far place off the straight line, by the lane and squared, or off
    /// the bend that a main road shares there.
    pub lean: i64,
    /// What a main road pays over a link between places in country that nobody settles, in 256ths of
    /// its length; less the more the two are settled.
    pub wild: i64,
    /// What a main road pays for each voxel of height between two places.
    pub climb: i64,
    /// The farthest off its straight line, in voxels, that a link of `bend_length` voxels is laid out in an
    /// arch where the land is gentle; a shorter or longer one by the square of its length. 0 is no arches.
    pub bend_reach: i64,
    pub bend_length: i64,
    /// What a road pays for a stage that leaves its arch, once for one lane and twice for more. Nothing where
    /// its link has no arch to keep: where `bend_reach` is 0, or the land leaves it none.
    pub bend: i64,
}

/// What a country's natural ground is made of above the rock that lies under all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layers {
    /// The ground's skin: every voxel that its surface cuts through.
    pub surface: MorkBlockId,
    /// What lies under the skin, down to the shape's `subsoil_depth`.
    pub subsoil: MorkBlockId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Country {
    /// Where it lies in the two slow fields, 0..=255 each.
    pub home: [i64; 2],
    /// Its middle height, in voxels.
    pub base: i64,
    /// How far each octave lifts and lowers the ground, in voxels: cells of 512, 128, 32 and 4 m.
    pub octaves: [i64; 4],
    /// How far the noise at the nodes moves the ground, in 256ths of a voxel.
    pub push: i64,
    /// How readily a place settles here, 0..=255: a spot and a centre prefer more.
    pub settled: i64,
    /// The chance in 256, for each kind of place, that a square's place here is of that kind. What is
    /// left of 256 is the chance of a crossroads.
    pub odds: Vec<u16>,
    /// The odds of the kinds of lone building here, as running sums in the kinds' order: a plot's draw
    /// under the last of them falls to the first kind whose sum passes it.
    pub lone: Vec<u32>,
    pub layers: Layers,
    /// The ground of a place here, a little past its level ground ([`List::layers`]).
    pub place_layers: Layers,
}

/// Near the world's start the country is one that content names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    pub country: usize,
    /// Within this far of the start the country is wholly that one.
    pub calm: i64,
    /// From this far on the start pulls no more.
    pub fade: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
    pub kinds: Vec<PlaceKind>,
    /// What a square holds where nothing else does.
    pub crossroads: Crossroads,
    pub spacing: Spacing,
    pub centre: Option<Centre>,
}

/// Resolved building mix and layout parameters for one kind of place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceBuildings {
    /// Grid step between candidate plot centres, in voxels (even).
    pub plot_step: i64,
    /// Maximum buildings placed in one place of this kind.
    pub max_buildings: usize,
    /// Distance from a road's edge (in voxels) inside which `along_road` plans are drawn.
    pub main_road_reach: i64,
    /// `(plan_idx, weight)` drawn along the main road (or any road when a place has no main road).
    pub along_road: Vec<(usize, u32)>,
    /// `(plan_idx, weight)` drawn for all other plots (or every plot when `along_road` is empty).
    pub plans: Vec<(usize, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceKind {
    /// How far its level ground reaches.
    pub level_radius: i64,
    /// Which of two places too near each other stays.
    pub rank: u32,
    /// The road it wants to its neighbours, by its index in `Map::roads`.
    pub asks: Option<usize>,
    /// Which building plans stand in this kind of place and at what spacing/mix.
    pub buildings: Option<PlaceBuildings>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crossroads {
    pub level_radius: i64,
    pub asks: Option<usize>,
}

/// No two places with something in them lie nearer than `least`, or in some districts as much as `more`
/// farther than that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spacing {
    pub least: i64,
    pub more: i64,
    /// How much of the districts lies at the two ends: 4 is as the noise is.
    pub stretch: i64,
}

/// The place each region has once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Centre {
    pub kind: usize,
    /// The road between the centres of neighbouring regions.
    pub joined_by: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Road {
    pub half_width: i64,
    /// The steepest it climbs, in percent.
    pub rise: i64,
    /// The most it is cut into the land or raised above it.
    pub cut: i64,
    /// The longest tunnel it may have; 0 is none.
    pub tunnel: i64,
    pub surface: MorkBlockId,
}

#[cfg(test)]
mod tests;
