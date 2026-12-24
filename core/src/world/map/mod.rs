//! The world's map, worked out from its seed: countries, places and the links between them. Every value
//! follows from the seed, the content and a position, in whole numbers, so that every peer has the same
//! map whichever part it asks for first (D-276Z5EFVMZJ73CIW).
//!
//! Along the ground lengths are voxels; heights and whatever `Q` marks are 256ths of one. A *square* is
//! the ground one place lies in, by its number along x and along z.
//!
//! The squares, their margin and the region are sized here and not in content: the bounds on links,
//! and with them on what a square of the map costs, are proven for these.

mod asked;
mod country;
mod links;
mod noise;
mod places;

pub use asked::{Asked, Axis, Rect, Survey, window, windows_holding};
pub use country::Mix;
pub use links::{Links, NearLinks, PARTNERS, meets, octagon, partners, touches};
pub use places::Place;

use super::block::MorkBlockId;

/// The parts of a voxel that positions within one are counted in.
pub const Q: i64 = 256;
/// A place's square, in voxels: 1024 m.
pub const SQUARE: i64 = 2048;
/// How far a place keeps from its square's edge: 160 m.
pub const MARGIN: i64 = 320;
/// Squares along a region's side; each region has one centre.
pub const REGION: i64 = 4;
/// The farthest places two squares off can be kept apart: 1344 m, what lies between two such squares'
/// places at the least. A spacing that could pass it would have to ask more than the eight squares around.
pub const MAX_SPACING: i64 = SQUARE + 2 * MARGIN;
/// The most links that shape one square.
pub const MAX_NEAR_LINKS: usize = 25;

/// The most countries, each of which costs a land one distance.
pub const MAX_COUNTRIES: usize = 8;
/// The most kinds of place.
pub const MAX_PLACE_KINDS: usize = 8;
/// The most kinds of road, and with them the bores one link tries.
pub const MAX_ROADS: usize = 3;
/// The widest a country's `blend` reaches: far past the two slow fields' diagonal.
pub const MAX_BLEND: i64 = 1024;
/// The farthest out the start's pull fades: within it the square of a distance in 256ths fits.
pub const MAX_FADE: i64 = 1 << 20;
/// The most a spacing's middle part is stretched.
pub const MAX_STRETCH: i64 = 1024;

/// A square by its number along x and along z.
pub type Square = [i64; 2];
/// A spot on the ground, in voxels, x and z.
pub type Spot = [i64; 2];

/// What content says of the map, resolved: names are gone, and countries and places lie in the order of
/// their names, so that nothing follows from the order content writes them in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Map {
    pub countries: Vec<Country>,
    /// Countries this much farther than the nearest, in the slow fields' steps, still have a share.
    pub blend: i64,
    pub start: Option<Start>,
    /// A map without places has no links and no square to ask for.
    pub places: Option<Places>,
    /// The better road first: each becomes the next where the land is too steep for it.
    pub roads: Vec<Road>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceKind {
    /// How far its level ground reaches.
    pub level_radius: i64,
    /// Which of two places too near each other stays.
    pub rank: u32,
    /// The road it wants to its neighbours, by its index in `Map::roads`.
    pub asks: Option<usize>,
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
