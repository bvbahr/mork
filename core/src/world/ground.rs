//! Map-driven faceted ground: squares on demand, corner depths, voxel mark decoding, shared
//! sliver ownership, and chunk/column generation from `world::map`.
//!
//! All arithmetic here is integer-only (`D-276Z5EFVMZJ73CIW`) and every square build stays off
//! the simulation and render/API threads: [`MapSquares::with_square`] never builds synchronously,
//! returning `None` immediately when a square is cold and recording it for a worker thread.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::sync::{Arc, Condvar, Mutex, RwLock};

use super::block::{AIR, MorkBlockId, MorkBlockTable};
use super::buildings::{CompiledLibrary, ExteriorEntrance, MAX_EXTERIOR_ENTRANCES, PlacedBuilding, VariantSpec};
use super::chunk::Blocks;
use super::coords::{ChunkPos, EDGE, MAX_Y, MIN_Y, SHIFT, VoxelPos, local_index, local_xyz};
use super::light::NO_TOP;
use super::map::{
    Builder, Foot, LONE_SPOTS, List, LoneSpot, MAX_PLACE_PLOTS, Map, OnRoad, PlaceBuildings, Q, SQUARE, Square,
    nearest_even_floor, place_plot_count,
};
use super::voxel::{RampMode, Voxel};
use super::worldgen::{MorkWorldgen, mix};
use crate::content::Dir;
use crate::movement::facets::{self, ChunkGround, Mark};

/// A lattice cell's edge in voxels and the parts of it a voxel's middle is counted in.
const CELL: i32 = facets::CELL_VOXELS as i32;
const EIGHTHS: i64 = 8;
/// A road's tread top lies within this many voxels of the road's height.
const TREAD_SPREAD: i64 = 3;
/// Widest half-width of a road tread in voxels.
const WIDEST: i64 = 7;
/// Clearance kept between a placed building (including landing and steps) and a road tread's edge in voxels.
const CLEAR_OF_TREAD: i64 = 4;
/// Minimum horizontal gap between two placed buildings' full envelopes, in voxels (2 m).
const BUILDING_GAP: i32 = 4;
/// Candidate nudges tried per settlement plot before moving on.
const PLACE_NUDGES: usize = 4;
/// Maximum vertical steps outside an entrance's 1 m landing (3 m transition at most).
const MAX_ENTRANCE_STEPS: usize = 6;
/// Total strips outside an entrance wall: 2-voxel (1 m) flat landing plus up to `MAX_ENTRANCE_STEPS`.
const MAX_ENTRANCE_STRIPS: usize = 2 + MAX_ENTRANCE_STEPS;
/// Natural ground strip checked beyond the last step of an entrance (4 voxels = 2 m).
const STRIP_BEYOND_STEPS: i32 = 4;
/// Clear headroom voxels kept above every landing and step strip (2.5 m).
const STEP_HEADROOM: i32 = 5;
/// Standing headroom required over the entire entrance approach strip (4 voxels = 2.0 m).
const STANDING_HEADROOM: i32 = 4;
/// Maximum ground height over (+1.0 m) and under (-2.0 m) a building's walking floor across its footprint.
const OVER_FLOOR: i64 = 2;
const UNDER_FLOOR: i64 = 4;
/// Maximum vertical drop from a floor or step walk surface to the lowest corner node of a cell
/// under it (5 voxels = 2.5 m).
const MAX_FOUNDATION_DROP: i32 = 5;
/// `Limit::walk()` = 50 degrees (`tan²(50°) * 65536 = 93_080`) scaled to a 2 m cell (`* 16`).
const WALK_LIMIT_SQ: i64 = 93_080 * 16;
/// Deterministic salts for settlement building plan and variant draws.
const SALT_PLACE: u64 = 0x6d61_7062_6c64_0001;
const SALT_VARIANT: u64 = 0x6d61_7062_6c64_0002;
/// Axis ordering of the six cell tetrahedra (matches `movement::facets::depth`).
const FIRST: [usize; 6] = [0, 0, 2, 1, 1, 2];
const NEXT: [usize; 6] = [1, 2, 0, 0, 2, 1];

/// Whole-number squared tangent `ceil(tan²(deg) * 65536)` for `deg` in `0..=89`
/// (`D-276Z5EFVMZJ73CIW`). Index 50 is `93_080`, matching `movement::facets::Limit::walk()`.
#[rustfmt::skip]
const TAN2_Q16: [u32; 90] = [
    0, 20, 80, 180, 321, 502, 724, 989, 1_295, 1_645,
    2_038, 2_477, 2_961, 3_494, 4_075, 4_706, 5_389, 6_126, 6_919, 7_771,
    8_682, 9_657, 10_698, 11_809, 12_992, 14_251, 15_590, 17_015, 18_529, 20_137,
    21_846, 23_661, 25_590, 27_639, 29_817, 32_132, 34_595, 37_215, 40_004, 42_976,
    46_144, 49_523, 53_132, 56_990, 61_116, 65_536, 70_276, 75_365, 80_837, 86_727,
    93_080, 99_941, 107_365, 115_413, 124_154, 133_668, 144_048, 155_398, 167_843, 181_524,
    196_608, 213_293, 231_810, 252_435, 275_497, 301_395, 330_609, 363_728, 401_478, 444_760,
    494_708, 552_760, 620_766, 701_136, 797_053, 912_799, 1_054_236, 1_229_566, 1_450_544, 1_734_505,
    2_107_864, 2_612_492, 3_317_989, 4_347_028, 5_932_524, 8_562_023, 13_402_706, 23_860_988, 53_741_814, 215_098_308,
];

#[inline]
fn tan2_q16(deg: i32) -> i64 {
    i64::from(TAN2_Q16[deg.clamp(0, 89) as usize])
}

/// Material band of a 2 m cell's natural ground, determined solely from its four corners' heights
/// (`Foot::ground`) in whole numbers so every voxel of the cell, both sides of a chunk border, and
/// coarse chunks far away agree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CellSlope {
    Grass,
    Soil,
    Rock,
}

/// Squared horizontal slope of the steeper triangle in a 2 m cell (over `CELL * Q = 1024`),
/// directly comparable against `tan2_q16(deg) * 16` (`WALK_LIMIT_SQ` for `Limit::walk()`).
#[inline]
const fn cell_max_slope_sq([g00, g10, g01, g11]: [i64; 4]) -> i64 {
    let e0 = g10 - g00;
    let s0 = g11 - g10;
    let e1 = g11 - g01;
    let s1 = g01 - g00;
    let sq0 = e0 * e0 + s0 * s0;
    let sq1 = e1 * e1 + s1 * s1;
    if sq0 >= sq1 { sq0 } else { sq1 }
}

/// Classifies a 2 m cell's natural slope from its four corner ground heights (`Foot::ground`),
/// taking the steeper of its two tetrahedral triangles (`x >= z` and `z >= x`) in whole numbers.
/// Over a cell edge `W = CELL * Q = 1024`, `Limit::holds`'s `(dx² + dz²) << 16 > sq_tan * W²`
/// reduces exactly to `dx² + dz² > sq_tan * 16`.
fn cell_slope_heights(wg: &MorkWorldgen, heights: [i64; 4]) -> CellSlope {
    let max_sq = cell_max_slope_sq(heights);
    if max_sq > tan2_q16(wg.shape.rock_angle) * 16 {
        CellSlope::Rock
    } else if max_sq > tan2_q16(wg.shape.soil_angle) * 16 {
        CellSlope::Soil
    } else {
        CellSlope::Grass
    }
}

fn cell_slope(wg: &MorkWorldgen, feet: &[Foot; 4]) -> CellSlope {
    cell_slope_heights(wg, feet.map(|f| f.ground))
}

/// Unbored ground height at integer cell-local corner `(px, pz) ∈ 0..=4`, in `Q/4`ths of a voxel,
/// bit-exact with tetrahedral interpolation of `Foot::ground`.
fn unbored_corner_g4(feet: &[Foot; 4], px: i64, pz: i64) -> i64 {
    let [g00, g10, g01, g11] = feet.map(|f| f.ground);
    if px >= pz { g00 * 4 + (g10 - g00) * px + (g11 - g10) * pz } else { g00 * 4 + (g01 - g00) * pz + (g11 - g01) * px }
}

/// Unbored ground height at the centre of voxel `(lx, lz)` inside a 2 m cell, in `Q/8`ths of a
/// voxel (`8 * Q` per voxel), matching tetrahedral `facets::depth::of` at `(lx + 0.5, lz + 0.5)`.
fn unbored_center_g8(feet: &[Foot; 4], lx: usize, lz: usize) -> i64 {
    let [g00, g10, g01, g11] = feet.map(|f| f.ground);
    let (px, pz) = (2 * lx as i64 + 1, 2 * lz as i64 + 1);
    if px >= pz { g00 * 8 + (g10 - g00) * px + (g11 - g10) * pz } else { g00 * 8 + (g01 - g00) * pz + (g11 - g01) * px }
}

/// Floor level (`0`, `1`, or `2`) that `movement::facets::Cells::levels` assigns to a built tread
/// voxel whose walking surface is `walk_y` (solid top block at `walk_y - 1`, foundation below).
fn tread_level(feet: &[Foot; 4], lx: usize, lz: usize, walk_y: i32) -> i32 {
    let g8 = unbored_center_g8(feet, lx, lz);
    if g8 > (2 * i64::from(walk_y - 1) + 1) * 4 * Q {
        0
    } else if g8 > (2 * i64::from(walk_y - 2) + 1) * 4 * Q {
        1
    } else {
        2
    }
}

/// Whether any tunnel bore in `feet` cuts into voxel row `y`.
fn feet_bore_cut(feet: &[Foot; 4], y: i32) -> bool {
    let (y0, y1) = (i64::from(y), i64::from(y) + 1);
    feet.iter().any(|f| f.has_bores() && (f.depth(y0) < f.ground - y0 * Q || f.depth(y1) < f.ground - y1 * Q))
}

/// Whether a single corner `Foot`'s tunnel bore cuts into any 2 m cell plane covering `[y_min..=y_max]`.
fn foot_bore_cuts_range(foot: Foot, y_min: i32, y_max: i32) -> bool {
    if !foot.has_bores() {
        return false;
    }
    let mut ny = y_min.div_euclid(CELL) * CELL;
    let hi = (y_max + CELL).div_euclid(CELL) * CELL;
    while ny <= hi {
        let ny64 = i64::from(ny);
        if foot.depth(ny64) < foot.ground - ny64 * Q {
            return true;
        }
        ny += CELL;
    }
    false
}

/// Whether any corner of a 2 m cell has a tunnel bore cutting into `[y_min..=y_max]`.
fn feet_bore_cuts_range(feet: &[Foot; 4], y_min: i32, y_max: i32) -> bool {
    feet.iter().any(|&f| foot_bore_cuts_range(f, y_min, y_max))
}

/// Lowest integer voxel `y` among the four corners of a 2 m cell: filling foundation down to this
/// `y` (inclusive) guarantees the natural voxel immediately below (`y - 1`) is completely solid
/// across the whole cell with zero open air beneath any wall or step.
#[inline]
fn cell_low_ground_y(feet: &[Foot; 4]) -> i32 {
    feet.iter().map(|f| f.ground).min().unwrap_or(0).div_euclid(Q) as i32
}

/// Returns `(floor_g4, centre_g8)` for column `(lx, lz)` inside a 2 m cell:
/// - `floor_g4`: lowest unbored ground height across the voxel's four `(px, pz)` corners (in `Q/4`ths),
/// - `centre_g8`: exact unbored ground height at the voxel's horizontal centre (in `Q/8`ths).
fn column_surface_bounds(feet: &[Foot; 4], lx: usize, lz: usize) -> (i64, i64) {
    let (x0, z0) = (lx as i64, lz as i64);
    let floor_g4 = unbored_corner_g4(feet, x0, z0)
        .min(unbored_corner_g4(feet, x0 + 1, z0))
        .min(unbored_corner_g4(feet, x0, z0 + 1))
        .min(unbored_corner_g4(feet, x0 + 1, z0 + 1));
    let [g00, g10, g01, g11] = feet.map(|f| f.ground);
    let (fx, fz) = (2 * x0 + 1, 2 * z0 + 1);
    let centre_g8 = if lx >= lz {
        g00 * 8 + (g10 - g00) * fx + (g11 - g10) * fz
    } else {
        g00 * 8 + (g01 - g00) * fz + (g11 - g01) * fx
    };
    (floor_g4, centre_g8)
}

/// The six neighbour offsets in sliver-owner priority order:
/// below, `-x`, `+x`, `-z`, `+z`, above (`look-study`, DESIGN.md, "The ground").
pub const SLIVER_SIDES: [[i32; 3]; 6] = [[0, -1, 0], [-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1], [0, 1, 0]];

/// Exterior 1 m landing and optional single-voxel steps connecting one ground-storey entrance
/// to natural ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntranceAccess {
    pub outward: Dir,
    /// World coordinate of the perimeter wall cell along the outward axis.
    pub wall: i32,
    /// Inclusive lower world coordinate of the opening span along the lateral axis.
    pub lat_min: i32,
    /// Exclusive upper world coordinate of the opening span along the lateral axis.
    pub lat_max: i32,
    /// Building ground walking floor `y`, in world voxels.
    pub floor_y: i32,
    /// Number of strips outward from `wall` (`2` for landing alone, up to `MAX_ENTRANCE_STRIPS`).
    pub strip_count: u8,
    /// Walking floor `y` on each strip (`0` = 1 voxel outside wall, `1` = 2 voxels outside wall, ...).
    pub strip_walk_y: [i32; MAX_ENTRANCE_STRIPS],
    pub slab_block: MorkBlockId,
    pub foundation_block: MorkBlockId,
    pub foundation_max_depth: u8,
}

impl EntranceAccess {
    const EMPTY: Self = Self {
        outward: Dir::Nz,
        wall: 0,
        lat_min: 0,
        lat_max: 0,
        floor_y: 0,
        strip_count: 0,
        strip_walk_y: [0; MAX_ENTRANCE_STRIPS],
        slab_block: AIR,
        foundation_block: AIR,
        foundation_max_depth: 0,
    };

    /// Horizontal `[min_xz, max_xz)` of the full checked approach strip: landing, steps, and
    /// `STRIP_BEYOND_STEPS` (2 m) beyond the last step, widened by one voxel on each side.
    #[must_use]
    pub const fn strip_bounds_xz(&self) -> ([i32; 2], [i32; 2]) {
        let reach = self.strip_count as i32 + STRIP_BEYOND_STEPS;
        match self.outward {
            Dir::Pz => ([self.lat_min - 1, self.wall + 1], [self.lat_max + 1, self.wall + 1 + reach]),
            Dir::Nz => ([self.lat_min - 1, self.wall - reach], [self.lat_max + 1, self.wall]),
            Dir::Px => ([self.wall + 1, self.lat_min - 1], [self.wall + 1 + reach, self.lat_max + 1]),
            Dir::Nx => ([self.wall - reach, self.lat_min - 1], [self.wall, self.lat_max + 1]),
        }
    }

    /// Horizontal `[min_xz, max_xz)` of the 2 m natural ground strip strictly beyond the last step,
    /// widened by one voxel on each side.
    #[must_use]
    pub const fn natural_strip_bounds_xz(&self) -> ([i32; 2], [i32; 2]) {
        let count = self.strip_count as i32;
        match self.outward {
            Dir::Pz => (
                [self.lat_min - 1, self.wall + 1 + count],
                [self.lat_max + 1, self.wall + 1 + count + STRIP_BEYOND_STEPS],
            ),
            Dir::Nz => {
                ([self.lat_min - 1, self.wall - count - STRIP_BEYOND_STEPS], [self.lat_max + 1, self.wall - count])
            }
            Dir::Px => (
                [self.wall + 1 + count, self.lat_min - 1],
                [self.wall + 1 + count + STRIP_BEYOND_STEPS, self.lat_max + 1],
            ),
            Dir::Nx => {
                ([self.wall - count - STRIP_BEYOND_STEPS, self.lat_min - 1], [self.wall - count, self.lat_max + 1])
            }
        }
    }

    /// Inclusive lower world `[x, y, z]` bound of every voxel this access can emit.
    #[must_use]
    pub fn bounds_min(&self) -> [i32; 3] {
        let count = i32::from(self.strip_count);
        let min_walk = self.strip_walk_y[..usize::from(self.strip_count)].iter().copied().min().unwrap_or(self.floor_y);
        let min_y = min_walk - 1 - i32::from(self.foundation_max_depth);
        match self.outward {
            Dir::Pz => [self.lat_min, min_y, self.wall + 1],
            Dir::Nz => [self.lat_min, min_y, self.wall - count],
            Dir::Px => [self.wall + 1, min_y, self.lat_min],
            Dir::Nx => [self.wall - count, min_y, self.lat_min],
        }
    }

    /// Exclusive upper world `[x, y, z]` bound of every voxel this access can emit.
    #[must_use]
    pub fn bounds_max(&self) -> [i32; 3] {
        let count = i32::from(self.strip_count);
        let max_walk = self.strip_walk_y[..usize::from(self.strip_count)].iter().copied().max().unwrap_or(self.floor_y);
        let max_y = max_walk + STEP_HEADROOM;
        match self.outward {
            Dir::Pz => [self.lat_max, max_y, self.wall + 1 + count],
            Dir::Nz => [self.lat_max, max_y, self.wall],
            Dir::Px => [self.wall + 1 + count, max_y, self.lat_max],
            Dir::Nx => [self.wall, max_y, self.lat_max],
        }
    }

    /// Samples one world voxel of this landing/step corridor against column natural ground `col_ground`.
    #[must_use]
    pub fn sample(&self, wx: i32, wy: i32, wz: i32, col_ground: i32) -> Option<MorkBlockId> {
        let (s, lat) = match self.outward {
            Dir::Pz => (wz - self.wall, wx),
            Dir::Nz => (self.wall - wz, wx),
            Dir::Px => (wx - self.wall, wz),
            Dir::Nx => (self.wall - wx, wz),
        };
        if lat < self.lat_min || lat >= self.lat_max || s < 1 || s > i32::from(self.strip_count) {
            return None;
        }
        let idx = (s - 1) as usize;
        let walk_y = self.strip_walk_y[idx];
        let prev_y = if idx == 0 { self.floor_y } else { self.strip_walk_y[idx - 1] };
        let next_y = if idx + 1 < usize::from(self.strip_count) { self.strip_walk_y[idx + 1] } else { walk_y };
        let clear_top = walk_y.max(prev_y).max(next_y) + STEP_HEADROOM;
        if wy >= walk_y && wy < clear_top {
            return Some(AIR);
        }
        if wy == walk_y - 1 {
            return Some(self.slab_block);
        }
        let min_fill = col_ground.max(walk_y - 1 - i32::from(self.foundation_max_depth));
        if wy >= min_fill && wy < walk_y - 1 {
            return Some(self.foundation_block);
        }
        None
    }
}

/// Fixed-capacity inline list of exterior entrance accesses for one [`BuiltBuilding`], mirroring
/// [`super::buildings::EntranceList`] so square placement allocates nothing inside its loops.
#[derive(Clone, Copy)]
pub struct AccessList {
    items: [EntranceAccess; MAX_EXTERIOR_ENTRANCES],
    len: u8,
}

impl AccessList {
    pub const EMPTY: Self = Self { items: [EntranceAccess::EMPTY; MAX_EXTERIOR_ENTRANCES], len: 0 };

    pub fn push(&mut self, access: EntranceAccess) {
        let idx = usize::from(self.len);
        assert!(idx < MAX_EXTERIOR_ENTRANCES, "entrance access count exceeds MAX_EXTERIOR_ENTRANCES");
        self.items[idx] = access;
        self.len += 1;
    }

    #[must_use]
    pub fn from_slice(slice: &[EntranceAccess]) -> Self {
        let mut out = Self::EMPTY;
        for &access in slice {
            out.push(access);
        }
        out
    }

    #[must_use]
    pub fn as_slice(&self) -> &[EntranceAccess] {
        &self.items[..usize::from(self.len)]
    }

    #[must_use]
    pub fn as_mut_slice(&mut self) -> &mut [EntranceAccess] {
        &mut self.items[..usize::from(self.len)]
    }
}

impl std::ops::Deref for AccessList {
    type Target = [EntranceAccess];

    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}

impl std::ops::DerefMut for AccessList {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.as_mut_slice()
    }
}

impl<'a> IntoIterator for &'a AccessList {
    type Item = &'a EntranceAccess;
    type IntoIter = std::slice::Iter<'a, EntranceAccess>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

impl PartialEq for AccessList {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl Eq for AccessList {}

impl fmt::Debug for AccessList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

/// One placed building in a built map square: its compact [`PlacedBuilding`] paired with the
/// exterior landing/step accesses for its ground-storey entrances and their combined 3D envelope.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltBuilding {
    pub placed: PlacedBuilding,
    pub accesses: AccessList,
    /// Inclusive lower world `[x, y, z]` bound covering walls, overhang, max foundation, landings, and steps.
    pub bounds_min: [i32; 3],
    /// Exclusive upper world `[x, y, z]` bound covering roof peak, landings, and steps.
    pub bounds_max: [i32; 3],
}

impl BuiltBuilding {
    /// Builds a placed building and computes the tight 3D envelope covering both `placed` and `accesses`.
    #[must_use]
    pub fn new(placed: PlacedBuilding, accesses: AccessList) -> Self {
        let mut bounds_min = placed.bounds_min();
        let mut bounds_max = placed.bounds_max();
        for access in &accesses {
            let amin = access.bounds_min();
            let amax = access.bounds_max();
            for axis in 0..3 {
                bounds_min[axis] = bounds_min[axis].min(amin[axis]);
                bounds_max[axis] = bounds_max[axis].max(amax[axis]);
            }
        }
        Self { placed, accesses, bounds_min, bounds_max }
    }

    /// Whether world column `(wx, wz)` lies inside this building's horizontal envelope (including
    /// overhang, landings, and steps).
    #[must_use]
    pub const fn contains_column(&self, wx: i32, wz: i32) -> bool {
        wx >= self.bounds_min[0] && wx < self.bounds_max[0] && wz >= self.bounds_min[2] && wz < self.bounds_max[2]
    }

    /// Whether this building's 3D envelope overlaps chunk `pos`.
    #[must_use]
    pub const fn overlaps_chunk(&self, pos: ChunkPos) -> bool {
        let x0 = (pos.x as i64) << SHIFT;
        let y0 = (pos.y as i64) << SHIFT;
        let z0 = (pos.z as i64) << SHIFT;
        let edge = EDGE as i64;
        (self.bounds_min[0] as i64) < x0 + edge
            && (self.bounds_max[0] as i64) > x0
            && (self.bounds_min[1] as i64) < y0 + edge
            && (self.bounds_max[1] as i64) > y0
            && (self.bounds_min[2] as i64) < z0 + edge
            && (self.bounds_max[2] as i64) > z0
    }

    /// Whether this building's horizontal envelope comes within `gap` voxels of `other`'s.
    #[must_use]
    pub const fn overlaps_xz_padded(&self, other: &Self, gap: i32) -> bool {
        let g = gap as i64;
        (self.bounds_min[0] as i64) < (other.bounds_max[0] as i64) + g
            && (other.bounds_min[0] as i64) < (self.bounds_max[0] as i64) + g
            && (self.bounds_min[2] as i64) < (other.bounds_max[2] as i64) + g
            && (other.bounds_min[2] as i64) < (self.bounds_max[2] as i64) + g
    }

    /// Highest inclusive world `y` in this building's envelope.
    #[must_use]
    pub const fn top_y(&self) -> i32 {
        self.bounds_max[1] - 1
    }

    /// Samples one world voxel `(wx, wy, wz)` of this building and its exterior accesses against
    /// column natural ground `col_ground`.
    #[must_use]
    pub fn sample_voxel(
        &self,
        lib: &CompiledLibrary,
        wx: i32,
        wy: i32,
        wz: i32,
        col_ground: i32,
    ) -> Option<MorkBlockId> {
        if wx < self.bounds_min[0]
            || wx >= self.bounds_max[0]
            || wy < self.bounds_min[1]
            || wy >= self.bounds_max[1]
            || wz < self.bounds_min[2]
            || wz >= self.bounds_max[2]
        {
            return None;
        }
        if let Some(block) = lib.sample_voxel(&self.placed, wx, wy, wz, col_ground) {
            return Some(block);
        }
        let mut hit = None;
        for access in &self.accesses {
            if let Some(block) = access.sample(wx, wy, wz, col_ground) {
                if block != AIR {
                    return Some(block);
                }
                hit = Some(AIR);
            }
        }
        hit
    }
}

/// One built map square: its fixed-size map `List` paired with its deterministic placed buildings.
#[derive(Clone, Debug)]
pub struct BuiltSquare {
    pub list: List,
    pub buildings: Vec<BuiltBuilding>,
}

impl BuiltSquare {
    /// Whether any placed building's 3D envelope (walls, overhang, foundation, landings, or steps)
    /// overlaps chunk `pos`.
    #[must_use]
    pub fn has_building_in_chunk(&self, pos: ChunkPos) -> bool {
        self.buildings.iter().any(|b| b.overlaps_chunk(pos))
    }
}

struct Pending {
    /// Squares asked for or currently building; kept until published in `ready`.
    reserved: BTreeSet<Square>,
    /// FIFO queue of requested squares not yet picked up by a worker.
    order: VecDeque<Square>,
    /// Squares actively executing `Builder::build`.
    building: BTreeSet<Square>,
}

struct Inner {
    map: Arc<Map>,
    seed: u64,
    ready: RwLock<BTreeMap<Square, Arc<BuiltSquare>>>,
    pending: Mutex<Pending>,
    built: Condvar,
}

struct BuildGuard<'a> {
    inner: &'a Inner,
    sq: Square,
    published: bool,
}

impl Drop for BuildGuard<'_> {
    fn drop(&mut self) {
        if !self.published {
            let mut pending = self.inner.pending.lock().expect("pending lock");
            pending.building.remove(&self.sq);
            pending.reserved.remove(&self.sq);
            self.inner.built.notify_all();
        }
    }
}

/// Handle to a world's map squares, pairing the resolved [`Map`] with its terrain `seed`.
///
/// Cloning is cheap (`Arc` bump). Callers that generate map terrain ask `MapSquares` for both the
/// map and the seed. [`Self::with_square`] never builds synchronously: if `sq` is cold it queues
/// `sq` for a worker thread ([`Self::take_requested`] / [`Self::build_square`]) and returns `None`
/// immediately. [`Self::warm`] alone builds synchronously, for startup/spawn before tick 0.
#[derive(Clone)]
pub struct MapSquares {
    inner: Arc<Inner>,
}

impl fmt::Debug for MapSquares {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ready = self.inner.ready.read().map_or(0, |map| map.len());
        f.debug_struct("MapSquares").field("seed", &self.inner.seed).field("ready", &ready).finish_non_exhaustive()
    }
}

impl MapSquares {
    /// Creates an empty square store holding `map` and `seed` together.
    pub fn new(map: impl Into<Arc<Map>>, seed: u64) -> Self {
        Self {
            inner: Arc::new(Inner {
                map: map.into(),
                seed,
                ready: RwLock::new(BTreeMap::new()),
                pending: Mutex::new(Pending {
                    reserved: BTreeSet::new(),
                    order: VecDeque::new(),
                    building: BTreeSet::new(),
                }),
                built: Condvar::new(),
            }),
        }
    }

    /// The resolved map held for this world.
    pub fn map(&self) -> &Map {
        &self.inner.map
    }

    /// The terrain seed (welcomed or saved) paired with this map.
    pub fn seed(&self) -> u64 {
        self.inner.seed
    }

    /// The map square containing chunk `pos` (each square spans `SQUARE` voxels = 128 chunks).
    pub fn square_of(pos: ChunkPos) -> Square {
        let low = pos.voxel(0);
        Self::square_of_voxel(low.x, low.z)
    }

    /// The map square containing world voxel column `(x, z)`.
    pub fn square_of_voxel(x: i32, z: i32) -> Square {
        [i64::from(x).div_euclid(SQUARE), i64::from(z).div_euclid(SQUARE)]
    }

    /// Borrows `sq` without cloning its `List` if already built.
    ///
    /// Never builds on the caller's thread: when `sq` is absent, queues `sq` for a worker thread
    /// and returns `None` immediately.
    pub fn with_square<R>(&self, sq: Square, f: impl FnOnce(&BuiltSquare) -> R) -> Option<R> {
        let built = self.inner.ready.read().expect("squares lock").get(&sq).cloned();
        if let Some(built) = built {
            return Some(f(&built));
        }
        self.request(sq);
        None
    }

    /// Records `sq` as needed by a worker thread if it is not already ready, queued, or in flight.
    pub fn request(&self, sq: Square) {
        if self.inner.ready.read().expect("squares lock").contains_key(&sq) {
            return;
        }
        let mut pending = self.inner.pending.lock().expect("pending lock");
        if self.inner.ready.read().expect("squares lock").contains_key(&sq) {
            return;
        }
        if pending.reserved.insert(sq) {
            pending.order.push_back(sq);
        }
    }

    /// Pops one requested square for a worker thread to build via [`Self::build_square`], or
    /// `None` when the queue is empty.
    ///
    /// Keeps `sq` reserved until [`Self::build_square`] publishes its result so a concurrent miss
    /// does not enqueue a duplicate build for another worker.
    pub fn take_requested(&self) -> Option<Square> {
        let mut pending = self.inner.pending.lock().expect("pending lock");
        while let Some(sq) = pending.order.pop_front() {
            if self.inner.ready.read().expect("squares lock").contains_key(&sq) {
                pending.reserved.remove(&sq);
                continue;
            }
            if pending.building.contains(&sq) {
                continue;
            }
            return Some(sq);
        }
        None
    }

    /// Whether at least one requested square is waiting in the worker queue.
    pub fn has_queued(&self) -> bool {
        !self.inner.pending.lock().expect("pending lock").order.is_empty()
    }

    /// Builds `sq` synchronously if not yet cached. Startup/spawn before tick 0 only.
    pub fn warm(&self, sq: Square) {
        self.build_square(sq);
    }

    /// Builds `sq` on a worker thread (or startup via [`Self::warm`]) and caches the result.
    ///
    /// At most one thread builds a given `sq`; concurrent builders wait for publication.
    pub fn build_square(&self, sq: Square) {
        if self.inner.ready.read().expect("squares lock").contains_key(&sq) {
            return;
        }
        {
            let mut pending = self.inner.pending.lock().expect("pending lock");
            loop {
                if self.inner.ready.read().expect("squares lock").contains_key(&sq) {
                    pending.reserved.remove(&sq);
                    return;
                }
                if !pending.building.contains(&sq) {
                    pending.building.insert(sq);
                    pending.reserved.insert(sq);
                    break;
                }
                pending = self.inner.built.wait(pending).expect("pending lock");
            }
        }
        let mut guard = BuildGuard { inner: &self.inner, sq, published: false };
        // Heap-box `Builder` (~61 KiB) and `List` (~7 KiB) so worker stacks stay small.
        let mut list = Box::new(List::new());
        let mut builder = Box::new(Builder::new());
        builder.build(&self.inner.map, self.inner.seed, sq, &mut list);
        let buildings = build_buildings(&self.inner.map, self.inner.seed, &list, sq);
        let built = Arc::new(BuiltSquare { list: *list, buildings });
        let mut pending = self.inner.pending.lock().expect("pending lock");
        self.inner.ready.write().expect("squares lock").entry(sq).or_insert(built);
        pending.building.remove(&sq);
        pending.reserved.remove(&sq);
        guard.published = true;
        self.inner.built.notify_all();
    }
}

/// Decodes a 16-bit [`Voxel`] word and block `table` into its faceted-ground [`Mark`]:
/// - `RampMode::Default` and `RampMode::On(_)` leave natural ground unmarked (`None`).
/// - `RampMode::Off` with a solid block fills the voxel's cube (`Some(Mark::Whole)`).
/// - `RampMode::Off` with a non-solid block (air, ladders, non-solid lamps, etc.) clears natural
///   ground (`Some(Mark::Nothing)`) while leaving the voxel word intact for drawing and climbing.
///
/// Every place that converts stored or edited voxels into `ChunkGround` marks calls this function.
pub fn voxel_mark(voxel: Voxel, table: &MorkBlockTable) -> Option<Mark> {
    match voxel.mode() {
        RampMode::Off => Some(if table.solid(voxel.block()) { Mark::Whole } else { Mark::Nothing }),
        RampMode::Default | RampMode::On(_) => None,
    }
}

/// Builds a [`ChunkGround`] from its 125 corner depths (`nodes`) and chunk voxels (`blocks`),
/// decoding every voxel's mark through [`voxel_mark`] using `table`.
pub fn chunk_ground_from(nodes: [i16; facets::NODES], blocks: &Blocks, table: &MorkBlockTable) -> ChunkGround {
    let mut ground = ChunkGround::new(nodes);
    for (i, &voxel) in blocks.iter().enumerate() {
        if let Some(mark) = voxel_mark(voxel, table) {
            let (x, y, z) = local_xyz(i);
            ground.set_mark([x, y, z], Some(mark));
        }
    }
    ground
}

/// Result of resolving which voxel owns a natural sliver (`SLIVER_SIDES` order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliverOwner {
    /// The owner voxel: first in-world neighbour whose natural depth fills its middle, or the
    /// sliver voxel itself if every in-world neighbour is held and none is filled.
    Owned(VoxelPos),
    /// A higher-priority neighbour ahead of any filled neighbour lies in an in-world chunk that
    /// the ground view does not hold.
    Unloaded(VoxelPos),
}

/// Lightweight [`facets::Ground`] adapter over a centre chunk and its six face-adjacent neighbours
/// in `-x, +x, -y, +y, -z, +z` order (the order `Mesher::mesh_faceted` takes).
pub struct AdjacentGround<'a> {
    pub centre: ChunkPos,
    pub ground: &'a ChunkGround,
    pub adj: [Option<&'a ChunkGround>; 6],
}

impl facets::Ground for AdjacentGround<'_> {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        let [dx, dy, dz] = [at.x - self.centre.x, at.y - self.centre.y, at.z - self.centre.z];
        match [dx, dy, dz] {
            [0, 0, 0] => Some(self.ground),
            [-1, 0, 0] => self.adj[0],
            [1, 0, 0] => self.adj[1],
            [0, -1, 0] => self.adj[2],
            [0, 1, 0] => self.adj[3],
            [0, 0, -1] => self.adj[4],
            [0, 0, 1] => self.adj[5],
            _ => None,
        }
    }
}

/// Resolves which voxel owns a natural sliver at `v`: the first neighbour in [`SLIVER_SIDES`]
/// order (below, `-x`, `+x`, `-z`, `+z`, above) whose natural depth fills its middle
/// (`ChunkGround::filled`).
///
/// Used by mesh colouring, ray targeting, and dig/place rules so all three agree on sliver
/// ownership. Returns [`SliverOwner::Unloaded`] if a candidate ahead of any filled neighbour lies
/// in an in-world chunk not held by `ground`.
pub fn sliver_owner(ground: &impl facets::Ground, v: VoxelPos) -> SliverOwner {
    for [dx, dy, dz] in SLIVER_SIDES {
        let n = VoxelPos::new(v.x.wrapping_add(dx), v.y.wrapping_add(dy), v.z.wrapping_add(dz));
        let chunk_pos = n.chunk();
        if !chunk_pos.in_world() {
            continue;
        }
        let Some(chunk) = ground.chunk(chunk_pos) else {
            return SliverOwner::Unloaded(n);
        };
        let (lx, ly, lz) = local_xyz(n.index());
        if chunk.filled([lx, ly, lz]) {
            return SliverOwner::Owned(n);
        }
    }
    SliverOwner::Owned(v)
}

/// Chooses the drawn block id for a natural sliver triangle from its resolved [`SliverOwner`].
///
/// Reads the owner's sampled block when held; if the owner's chunk is unloaded or its sampled
/// block is `AIR`, evaluates `fallback_surface` lazily so a visible sliver is never discarded
/// merely because its own voxel sample is air.
pub fn sliver_block_or_else(
    owner: SliverOwner,
    read_block: impl FnOnce(VoxelPos) -> Option<MorkBlockId>,
    fallback_surface: impl FnOnce() -> MorkBlockId,
) -> MorkBlockId {
    match owner {
        SliverOwner::Owned(at) => read_block(at).filter(|&b| b != AIR).unwrap_or_else(fallback_surface),
        SliverOwner::Unloaded(_) => fallback_surface(),
    }
}

/// Chooses the drawn block id for a natural sliver triangle from its resolved [`SliverOwner`] with
/// an eager fallback block id.
pub fn sliver_block(
    owner: SliverOwner,
    read_block: impl FnOnce(VoxelPos) -> Option<MorkBlockId>,
    fallback_surface: MorkBlockId,
) -> MorkBlockId {
    sliver_block_or_else(owner, read_block, || fallback_surface)
}

fn clamp_depth(depth: i64) -> i16 {
    depth.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16
}

fn tetra(within: [i64; 3]) -> usize {
    if within[0] >= within[1] {
        if within[1] >= within[2] {
            0
        } else if within[0] >= within[2] {
            1
        } else {
            2
        }
    } else if within[0] >= within[2] {
        3
    } else if within[1] >= within[2] {
        4
    } else {
        5
    }
}

/// Evaluates whether the clamped 8-corner cell `corners` fills voxel `local` (`0..4` per axis) at
/// its middle. Bit-exact with `ChunkGround::filled`.
fn cell_filled(corners: [i16; 8], local: [usize; 3]) -> bool {
    let within = [
        i64::from(2 * (local[0] as i32) + 1),
        i64::from(2 * (local[1] as i32) + 1),
        i64::from(2 * (local[2] as i32) + 1),
    ];
    let t = tetra(within);
    let (first, next) = (FIRST[t], NEXT[t]);
    let (a, b, c) = (within[first], within[next], within[3 - first - next]);
    let n0 = i64::from(corners[0]);
    let n1 = i64::from(corners[1 << first]);
    let n2 = i64::from(corners[(1 << first) | (1 << next)]);
    let n3 = i64::from(corners[7]);
    n0 * (EIGHTHS - a) + n1 * (a - b) + n2 * (b - c) + n3 * c > 0
}

fn cell_corners_from_feet(feet: &[Foot; 4], y_low: i32) -> [i16; 8] {
    let (y0, y1) = (i64::from(y_low), i64::from(y_low + CELL));
    [
        clamp_depth(feet[0].depth(y0)),
        clamp_depth(feet[1].depth(y0)),
        clamp_depth(feet[0].depth(y1)),
        clamp_depth(feet[1].depth(y1)),
        clamp_depth(feet[2].depth(y0)),
        clamp_depth(feet[3].depth(y0)),
        clamp_depth(feet[2].depth(y1)),
        clamp_depth(feet[3].depth(y1)),
    ]
}

fn column_ground_y(feet: &[Foot; 4], lx: usize, lz: usize) -> i64 {
    let fx = i64::from(2 * (lx as i32) + 1);
    let fz = i64::from(2 * (lz as i32) + 1);
    let near = feet[0].ground * (EIGHTHS - fx) + feet[1].ground * fx;
    let far = feet[2].ground * (EIGHTHS - fx) + feet[3].ground * fx;
    (near * (EIGHTHS - fz) + far * fz).div_euclid(EIGHTHS * EIGHTHS * Q)
}

fn column_feet(map: &Map, list: &List, seed: u64, x: i32, z: i32) -> ([Foot; 4], usize, usize) {
    let low_x = x.div_euclid(CELL) * CELL;
    let low_z = z.div_euclid(CELL) * CELL;
    let feet = [(0, 0), (CELL, 0), (0, CELL), (CELL, CELL)]
        .map(|(dx, dz)| list.foot(map, seed, i64::from(low_x + dx), i64::from(low_z + dz)));
    (feet, x.rem_euclid(CELL) as usize, z.rem_euclid(CELL) as usize)
}

fn chunk_feet(map: &Map, sq: &BuiltSquare, seed: u64, pos: ChunkPos) -> [Foot; 25] {
    let low = pos.voxel(0);
    let first = sq.list.foot(map, seed, i64::from(low.x), i64::from(low.z));
    let mut feet = [first; 25];
    for iz in 0..facets::NODES_A_SIDE {
        let nz = i64::from(low.z + (iz as i32) * CELL);
        for ix in 0..facets::NODES_A_SIDE {
            if ix == 0 && iz == 0 {
                continue;
            }
            let nx = i64::from(low.x + (ix as i32) * CELL);
            feet[ix + facets::NODES_A_SIDE * iz] = sq.list.foot(map, seed, nx, nz);
        }
    }
    feet
}

fn nodes_from_feet(feet: &[Foot; 25], low_y: i32) -> [i16; facets::NODES] {
    let mut nodes = [0i16; facets::NODES];
    for iy in 0..facets::NODES_A_SIDE {
        let ny = i64::from(low_y + (iy as i32) * CELL);
        let plane = iy * facets::NODES_A_SIDE * facets::NODES_A_SIDE;
        for (i, foot) in feet.iter().enumerate() {
            nodes[plane + i] = clamp_depth(foot.depth(ny));
        }
    }
    nodes
}

fn above_cell_corners(nodes: &[i16; facets::NODES], above: &[i16; 25], cx: usize, cz: usize) -> [i16; 8] {
    let base = 4 * facets::NODES_A_SIDE * facets::NODES_A_SIDE;
    let i00 = cx + facets::NODES_A_SIDE * cz;
    let i10 = i00 + 1;
    let i01 = i00 + facets::NODES_A_SIDE;
    let i11 = i01 + 1;
    [
        nodes[base + i00],
        nodes[base + i10],
        above[i00],
        above[i10],
        nodes[base + i01],
        nodes[base + i11],
        above[i01],
        above[i11],
    ]
}

#[derive(Clone, Copy)]
enum TreadCache {
    Unchecked,
    Checked(Option<OnRoad>),
}

impl TreadCache {
    fn resolve(&mut self, list: &List, map: &Map, x: i32, z: i32) -> Option<OnRoad> {
        match *self {
            Self::Unchecked => {
                let road = list.tread(map, i64::from(x), i64::from(z));
                *self = Self::Checked(road);
                road
            }
            Self::Checked(road) => road,
        }
    }
}

struct ColumnSampler<'a> {
    wg: &'a MorkWorldgen,
    map: &'a Map,
    sq: &'a BuiltSquare,
    x: i32,
    z: i32,
    col_ground: i64,
    foundation_ground: i32,
    slope: CellSlope,
    floor_g4: i64,
    centre_g8: i64,
    feet: [Foot; 4],
    has_bores: bool,
    tread: TreadCache,
}

impl<'a> ColumnSampler<'a> {
    fn new(
        wg: &'a MorkWorldgen,
        map: &'a Map,
        sq: &'a BuiltSquare,
        world_xz: [i32; 2],
        local_xz: [usize; 2],
        feet: &[Foot; 4],
    ) -> Self {
        let [x, z] = world_xz;
        let [lx, lz] = local_xz;
        let col_ground = column_ground_y(feet, lx, lz);
        let foundation_ground = cell_low_ground_y(feet);
        let (floor_g4, centre_g8) = column_surface_bounds(feet, lx, lz);
        let has_bores = feet.iter().any(|f| f.has_bores());
        let slope = cell_slope(wg, feet);
        Self {
            wg,
            map,
            sq,
            x,
            z,
            col_ground,
            foundation_ground,
            slope,
            floor_g4,
            centre_g8,
            feet: *feet,
            has_bores,
            tread: TreadCache::Unchecked,
        }
    }

    fn is_bore_cut(&self, y: i32) -> bool {
        self.has_bores && feet_bore_cut(&self.feet, y)
    }

    fn natural_block(&mut self, y: i32, open: bool) -> MorkBlockId {
        if open
            && let Some(road) = self.tread.resolve(&self.sq.list, self.map, self.x, self.z)
            && ((i64::from(y) + 1) * Q - road.height).abs() <= TREAD_SPREAD * Q
        {
            return self.map.roads[road.kind].surface;
        }
        if self.slope == CellSlope::Rock || self.is_bore_cut(y) {
            return self.wg.rock;
        }
        let wy = i64::from(y);
        let on_natural_surface = self.centre_g8 <= (2 * wy + 3) * (4 * Q) || self.floor_g4 <= (wy + 1) * (4 * Q);
        if on_natural_surface {
            return match self.slope {
                CellSlope::Grass => self.wg.surface,
                CellSlope::Soil => self.wg.subsoil,
                CellSlope::Rock => self.wg.rock,
            };
        }
        let depth = self.col_ground - wy;
        if (0..=i64::from(self.wg.shape.subsoil_depth)).contains(&depth) { self.wg.subsoil } else { self.wg.rock }
    }

    fn sample_natural_with_feet(&mut self, feet: &[Foot; 4], cell_xz: [usize; 2], y: i32) -> Voxel {
        let y_low = y.div_euclid(CELL) * CELL;
        let ly = y.rem_euclid(CELL) as usize;
        let corners = cell_corners_from_feet(feet, y_low);
        if !cell_filled(corners, [cell_xz[0], ly, cell_xz[1]]) {
            return Voxel::default();
        }
        let above_filled = if ly < facets::CELL_VOXELS - 1 {
            cell_filled(corners, [cell_xz[0], ly + 1, cell_xz[1]])
        } else {
            cell_filled(cell_corners_from_feet(feet, y_low + CELL), [cell_xz[0], 0, cell_xz[1]])
        };
        let block = self.natural_block(y, !above_filled);
        Voxel::bare(block).expect("worldgen block fits in voxel word")
    }

    fn sample_with_buildings(
        &mut self,
        buildings: &[BuiltBuilding],
        feet: &[Foot; 4],
        cell_xz: [usize; 2],
        y: i32,
    ) -> Voxel {
        if let Some(block) =
            sample_buildings_at(buildings, &self.map.buildings, self.x, y, self.z, self.foundation_ground)
        {
            return Voxel::new(block, RampMode::Off).expect("building block fits in voxel word");
        }
        self.sample_natural_with_feet(feet, cell_xz, y)
    }
}

fn sample_buildings_at(
    buildings: &[BuiltBuilding],
    lib: &CompiledLibrary,
    wx: i32,
    wy: i32,
    wz: i32,
    col_ground: i32,
) -> Option<MorkBlockId> {
    let mut hit = None;
    for b in buildings {
        if let Some(block) = b.sample_voxel(lib, wx, wy, wz, col_ground) {
            if block != AIR {
                return Some(block);
            }
            hit = Some(AIR);
        }
    }
    hit
}

fn pick_weighted_plan(table: &[(usize, u32)], draw: u64) -> Option<usize> {
    let total: u64 = table.iter().map(|&(_, w)| u64::from(w)).sum();
    if total == 0 {
        return None;
    }
    let mut pick = draw % total;
    for &(plan_idx, w) in table {
        let w = u64::from(w);
        if pick < w {
            return Some(plan_idx);
        }
        pick -= w;
    }
    table.last().map(|&(plan_idx, _)| plan_idx)
}

fn road_direction(rdx: i64, rdz: i64) -> Option<Dir> {
    if rdx == 0 && rdz == 0 {
        return None;
    }
    if rdx.abs() >= rdz.abs() {
        Some(if rdx >= 0 { Dir::Px } else { Dir::Nx })
    } else {
        Some(if rdz >= 0 { Dir::Pz } else { Dir::Nz })
    }
}

/// Counts of candidate plots, spots, given-up plots, and step buckets produced while placing
/// buildings in one map square.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlacementStats {
    pub plots_tried: usize,
    pub spots_tried: usize,
    pub given_up: usize,
    pub road_given_up: usize,
    pub flat: usize,
    pub one_step: usize,
    pub two_steps: usize,
    pub three_plus_steps: usize,
}

impl PlacementStats {
    fn record_placed(&mut self, accesses: &[EntranceAccess]) {
        let max_strips = accesses.iter().map(|a| a.strip_count).max().unwrap_or(2);
        match max_strips {
            0..=2 => self.flat += 1,
            3 => self.one_step += 1,
            4 => self.two_steps += 1,
            _ => self.three_plus_steps += 1,
        }
    }
}

/// Direct-mapped 32×32 sliding-tile cache of 2 m lattice `Foot` samples (64 m × 64 m collision-free
/// window), allocated once per square build so placement loops never allocate on the heap.
const FOOT_CACHE_SIZE: usize = 1024;

type FootSlot = Option<([i32; 2], Foot)>;

struct FootCache {
    slots: Box<[FootSlot]>,
}

impl FootCache {
    fn new() -> Self {
        Self { slots: vec![None; FOOT_CACHE_SIZE].into_boxed_slice() }
    }

    #[inline]
    fn index(x: i32, z: i32) -> usize {
        let gx = (x >> 2) as u32;
        let gz = (z >> 2) as u32;
        ((gx & 31) | ((gz & 31) << 5)) as usize
    }

    #[inline]
    fn get_or_insert(&mut self, x: i32, z: i32, compute: impl FnOnce() -> Foot) -> Foot {
        let idx = Self::index(x, z);
        if let Some(([cx, cz], foot)) = self.slots[idx]
            && cx == x
            && cz == z
        {
            return foot;
        }
        let foot = compute();
        self.slots[idx] = Some(([x, z], foot));
        foot
    }
}

#[inline]
const fn boxes_overlap_xz(a_min: [i32; 2], a_max: [i32; 2], b_min: [i32; 2], b_max: [i32; 2]) -> bool {
    a_min[0] < b_max[0] && b_min[0] < a_max[0] && a_min[1] < b_max[1] && b_min[1] < a_max[1]
}

#[inline]
const fn strip_voxel(outward: Dir, wall: i32, strip: i32, lat: i32) -> (i32, i32) {
    match outward {
        Dir::Pz => (lat, wall + strip),
        Dir::Nz => (lat, wall - strip),
        Dir::Px => (wall + strip, lat),
        Dir::Nx => (wall - strip, lat),
    }
}

/// Checks whether natural ground at voxel `(lx, lz)` inside a 2 m cell with corners `c_feet`
/// clears a landing or step tread at `walk_y` (including the 1-voxel margin on each side):
/// natural ground may not stand higher than one step (`0.5 m` = `1` voxel) over the tread, the
/// cell may not be steeper than `Limit::walk()`, and no road bore may cut the vertical band.
fn step_margin_ground_clears(c_feet: &[Foot; 4], lx: usize, lz: usize, walk_y: i32, max_drop: i32) -> bool {
    if cell_max_slope_sq(c_feet.map(|f| f.ground)) > WALK_LIMIT_SQ {
        return false;
    }
    if feet_bore_cuts_range(c_feet, walk_y - max_drop, walk_y + STEP_HEADROOM) {
        return false;
    }
    let max_g4 = (i64::from(walk_y) + 1) * 4 * Q;
    for (ox_c, oz_c) in [(0_i64, 0_i64), (1, 0), (0, 1), (1, 1)] {
        if unbored_corner_g4(c_feet, lx as i64 + ox_c, lz as i64 + oz_c) > max_g4 {
            return false;
        }
    }
    true
}

/// Checks every 2 m lattice node under footprint `[ox..ox+out_w) × [oz..oz+out_d)` and its 1-node
/// (`CELL = 4` voxel = 2 m) ring against floor height `oy` and foundation drop cap `max_drop`.
fn check_footprint_nodes(
    ox: i32,
    oz: i32,
    out_w: i32,
    out_d: i32,
    oy: i32,
    max_drop: i32,
    mut sample: impl FnMut(i32, i32) -> Option<Foot>,
) -> bool {
    let inner_lo = [ox.div_euclid(CELL) * CELL, oz.div_euclid(CELL) * CELL];
    let inner_hi = [(ox + out_w + CELL - 1).div_euclid(CELL) * CELL, (oz + out_d + CELL - 1).div_euclid(CELL) * CELL];

    let ring_lo = [inner_lo[0] - CELL, inner_lo[1] - CELL];
    let ring_hi = [inner_hi[0] + CELL, inner_hi[1] + CELL];

    let floor_q = i64::from(oy) * Q;
    let lo_q = floor_q - UNDER_FLOOR * Q;
    let hi_q = floor_q + OVER_FLOOR * Q;
    let min_found_y = i64::from(oy - max_drop);

    let mut nz = ring_lo[1];
    while nz <= ring_hi[1] {
        let in_z = nz >= inner_lo[1] && nz <= inner_hi[1];
        let mut nx = ring_lo[0];
        while nx <= ring_hi[0] {
            let Some(foot) = sample(nx, nz) else {
                return false;
            };
            if foot.ground < lo_q || foot.ground > hi_q {
                return false;
            }
            if in_z && nx >= inner_lo[0] && nx <= inner_hi[0] {
                if foot.ground.div_euclid(Q) < min_found_y {
                    return false;
                }
                if foot_bore_cuts_range(foot, oy - max_drop, oy + STANDING_HEADROOM) {
                    return false;
                }
            }
            nx += CELL;
        }
        nz += CELL;
    }
    true
}

struct PlacementCtx<'a> {
    map: &'a Map,
    seed: u64,
    list: &'a List,
    of: Square,
    sq_min: [i64; 2],
    sq_max: [i64; 2],
    feet_cache: FootCache,
    stats: PlacementStats,
}

impl<'a> PlacementCtx<'a> {
    fn new(map: &'a Map, seed: u64, list: &'a List, of: Square) -> Self {
        let sq_min = [of[0] * SQUARE, of[1] * SQUARE];
        let sq_max = [sq_min[0] + SQUARE, sq_min[1] + SQUARE];
        Self { map, seed, list, of, sq_min, sq_max, feet_cache: FootCache::new(), stats: PlacementStats::default() }
    }

    #[inline]
    fn in_square_voxel(&self, wx: i32, wz: i32) -> bool {
        let x = i64::from(wx);
        let z = i64::from(wz);
        x >= self.sq_min[0] && x < self.sq_max[0] && z >= self.sq_min[1] && z < self.sq_max[1]
    }

    #[inline]
    fn in_square_box(&self, min_xz: [i32; 2], max_xz: [i32; 2]) -> bool {
        i64::from(min_xz[0]) >= self.sq_min[0]
            && i64::from(max_xz[0]) <= self.sq_max[0]
            && i64::from(min_xz[1]) >= self.sq_min[1]
            && i64::from(max_xz[1]) <= self.sq_max[1]
    }

    fn foot(&mut self, x: i32, z: i32) -> Foot {
        debug_assert!(
            x.rem_euclid(CELL) == 0
                && z.rem_euclid(CELL) == 0
                && i64::from(x) >= self.sq_min[0]
                && i64::from(x) <= self.sq_max[0]
                && i64::from(z) >= self.sq_min[1]
                && i64::from(z) <= self.sq_max[1],
            "lattice query ({x}, {z}) outside owning square {:?} ({:?}..={:?})",
            self.of,
            self.sq_min,
            self.sq_max
        );
        let list = self.list;
        let map = self.map;
        let seed = self.seed;
        self.feet_cache.get_or_insert(x, z, || list.foot(map, seed, i64::from(x), i64::from(z)))
    }

    fn cell_feet_at(&mut self, low_x: i32, low_z: i32) -> [Foot; 4] {
        [
            self.foot(low_x, low_z),
            self.foot(low_x + CELL, low_z),
            self.foot(low_x, low_z + CELL),
            self.foot(low_x + CELL, low_z + CELL),
        ]
    }

    fn cell_feet_for_voxel(&mut self, wx: i32, wz: i32) -> ([Foot; 4], usize, usize) {
        let low_x = wx.div_euclid(CELL) * CELL;
        let low_z = wz.div_euclid(CELL) * CELL;
        (self.cell_feet_at(low_x, low_z), wx.rem_euclid(CELL) as usize, wz.rem_euclid(CELL) as usize)
    }

    /// Exact tetrahedral ground height at integer voxel corner `(wx, wz)`, matching `map/lone.rs`.
    fn ground_q(&mut self, wx: i32, wz: i32) -> i64 {
        let low_x = wx.div_euclid(CELL) * CELL;
        let low_z = wz.div_euclid(CELL) * CELL;
        let fx = i64::from(wx.rem_euclid(CELL));
        let fz = i64::from(wz.rem_euclid(CELL));
        let a = self.foot(low_x, low_z).ground;
        let c = self.foot(low_x + CELL, low_z + CELL).ground;
        let (b, first, second) = if fx >= fz {
            (self.foot(low_x + CELL, low_z).ground, fx, fz)
        } else {
            (self.foot(low_x, low_z + CELL).ground, fz, fx)
        };
        a + ((b - a) * first + (c - b) * second).div_euclid(i64::from(CELL))
    }

    /// Exact tetrahedral ground height at the horizontal centre of voxel `(wx, wz)`, in `Q`ths.
    fn voxel_centre_ground_q(&mut self, wx: i32, wz: i32) -> i64 {
        let (feet, lx, lz) = self.cell_feet_for_voxel(wx, wz);
        let (_, centre_g8) = column_surface_bounds(&feet, lx, lz);
        centre_g8.div_euclid(8)
    }

    fn try_strip_ground_q(&mut self, outward: Dir, wall: i32, lat_min: i32, lat_max: i32, strip: i32) -> Option<i64> {
        let mut sum = 0i64;
        let count = i64::from((lat_max - lat_min).max(1));
        for lat in lat_min..lat_max {
            let (wx, wz) = strip_voxel(outward, wall, strip, lat);
            if !self.in_square_voxel(wx, wz) {
                return None;
            }
            sum += self.voxel_centre_ground_q(wx, wz);
        }
        Some(sum.div_euclid(count))
    }

    fn on_road_tread(&self, wx: i32, wz: i32) -> bool {
        self.list
            .nearest_road(i64::from(wx), i64::from(wz), WIDEST)
            .is_some_and(|near| near.away < self.map.roads[near.kind].half_width * Q)
    }

    fn footprint_level_and_foundation(
        &mut self,
        ox: i32,
        oz: i32,
        out_w: i32,
        out_d: i32,
        oy: i32,
        max_drop: i32,
    ) -> bool {
        let ring_lo = [ox.div_euclid(CELL) * CELL - CELL, oz.div_euclid(CELL) * CELL - CELL];
        let ring_hi = [
            (ox + out_w + CELL - 1).div_euclid(CELL) * CELL + CELL,
            (oz + out_d + CELL - 1).div_euclid(CELL) * CELL + CELL,
        ];
        if i64::from(ring_lo[0]) < self.sq_min[0]
            || i64::from(ring_hi[0]) > self.sq_max[0]
            || i64::from(ring_lo[1]) < self.sq_min[1]
            || i64::from(ring_hi[1]) > self.sq_max[1]
        {
            return false;
        }
        check_footprint_nodes(ox, oz, out_w, out_d, oy, max_drop, |nx, nz| Some(self.foot(nx, nz)))
    }

    fn check_access_steps(&mut self, placed: &PlacedBuilding, access: &EntranceAccess) -> bool {
        let strip_count = usize::from(access.strip_count);
        let max_step_drop = MAX_FOUNDATION_DROP.min(1 + i32::from(access.foundation_max_depth));
        for s in 1..=(strip_count as i32) {
            let idx = (s - 1) as usize;
            let walk_y = access.strip_walk_y[idx];
            let prev_y = if idx == 0 { access.floor_y } else { access.strip_walk_y[idx - 1] };
            let next_y = if idx + 1 < strip_count { access.strip_walk_y[idx + 1] } else { walk_y };
            let clear_top = walk_y.max(prev_y).max(next_y) + STANDING_HEADROOM;
            for lat in (access.lat_min - 1)..=access.lat_max {
                let (wx, wz) = strip_voxel(access.outward, access.wall, s, lat);
                if self.on_road_tread(wx, wz) {
                    return false;
                }
                let (c_feet, lx, lz) = self.cell_feet_for_voxel(wx, wz);
                let low_g = cell_low_ground_y(&c_feet);
                if lat >= access.lat_min && lat < access.lat_max && low_g < walk_y - max_step_drop {
                    return false;
                }
                if !step_margin_ground_clears(&c_feet, lx, lz, walk_y, max_step_drop) {
                    return false;
                }
                for wy in walk_y..clear_top {
                    if self
                        .map
                        .buildings
                        .sample_voxel(placed, wx, wy, wz, low_g)
                        .is_some_and(|b| b != AIR && self.map.is_block_solid(b))
                    {
                        return false;
                    }
                }
            }
        }

        // Rise from the last tread (`s = strip_count`) to the adjacent natural facet
        // (`s = strip_count + 1`): every horizontal corner of every voxel right past the tread
        // must stay within 0.5 m (`1` voxel = `4 * Q` in `Q/4`ths) of `last_y`, and stepping up
        // from natural ground (`level = 0`) onto a `level = 2` last tread is refused by
        // `facets::step_up`'s block-counting rule.
        let last_y = access.strip_walk_y[strip_count - 1];
        let last_q4 = i64::from(last_y) * 4 * Q;
        for lat in access.lat_min..access.lat_max {
            let (wx, wz) = strip_voxel(access.outward, access.wall, (strip_count + 1) as i32, lat);
            let (c_feet, lx, lz) = self.cell_feet_for_voxel(wx, wz);
            let mut steps_up_onto_tread = false;
            for (ox_c, oz_c) in [(0_i64, 0_i64), (1, 0), (0, 1), (1, 1)] {
                let g4 = unbored_corner_g4(&c_feet, lx as i64 + ox_c, lz as i64 + oz_c);
                if (g4 - last_q4).abs() > 4 * Q {
                    return false;
                }
                if g4 < last_q4 {
                    steps_up_onto_tread = true;
                }
            }
            if steps_up_onto_tread {
                let (twx, twz) = strip_voxel(access.outward, access.wall, strip_count as i32, lat);
                let (t_feet, tlx, tlz) = self.cell_feet_for_voxel(twx, twz);
                if tread_level(&t_feet, tlx, tlz, last_y) == 2 {
                    return false;
                }
            }
        }

        // Between any two adjacent built treads differing by one step, `facets::step_up` refuses
        // stepping up from `level <= 0` onto `level == 2` even when the rise is 0.5 m.
        for s in 2..=(strip_count as i32) {
            let y_prev = access.strip_walk_y[(s - 2) as usize];
            let y_cur = access.strip_walk_y[(s - 1) as usize];
            if y_prev == y_cur {
                continue;
            }
            let (lo_s, lo_y, hi_s, hi_y) =
                if y_prev < y_cur { (s - 1, y_prev, s, y_cur) } else { (s, y_cur, s - 1, y_prev) };
            let mut lo_min_lvl = 2_i32;
            let mut hi_max_lvl = 0_i32;
            for lat in access.lat_min..access.lat_max {
                let (lwx, lwz) = strip_voxel(access.outward, access.wall, lo_s, lat);
                let (l_feet, llx, llz) = self.cell_feet_for_voxel(lwx, lwz);
                lo_min_lvl = lo_min_lvl.min(tread_level(&l_feet, llx, llz, lo_y));
                let (hwx, hwz) = strip_voxel(access.outward, access.wall, hi_s, lat);
                let (h_feet, hlx, hlz) = self.cell_feet_for_voxel(hwx, hwz);
                hi_max_lvl = hi_max_lvl.max(tread_level(&h_feet, hlx, hlz, hi_y));
            }
            if lo_min_lvl <= 0 && hi_max_lvl == 2 {
                return false;
            }
        }
        true
    }

    fn check_access_natural(&mut self, placed: &PlacedBuilding, access: &EntranceAccess) -> bool {
        let (nat_min, nat_max) = access.natural_strip_bounds_xz();
        let cell_lo = [nat_min[0].div_euclid(CELL) * CELL, nat_min[1].div_euclid(CELL) * CELL];
        let cell_hi = [(nat_max[0] - 1).div_euclid(CELL) * CELL, (nat_max[1] - 1).div_euclid(CELL) * CELL];
        let mut cz = cell_lo[1];
        while cz <= cell_hi[1] {
            let mut cx = cell_lo[0];
            while cx <= cell_hi[0] {
                let c_feet = self.cell_feet_at(cx, cz);
                if cell_max_slope_sq(c_feet.map(|f| f.ground)) > WALK_LIMIT_SQ {
                    return false;
                }
                let min_g_vox = cell_low_ground_y(&c_feet);
                let max_g_vox = c_feet.iter().map(|f| f.ground).max().unwrap_or(0).div_euclid(Q) as i32 + 1;
                if feet_bore_cuts_range(&c_feet, min_g_vox - 1, max_g_vox + STANDING_HEADROOM) {
                    return false;
                }
                cx += CELL;
            }
            cz += CELL;
        }
        for wz in nat_min[1]..nat_max[1] {
            for wx in nat_min[0]..nat_max[0] {
                if self.on_road_tread(wx, wz) {
                    return false;
                }
                let (c_feet, lx, lz) = self.cell_feet_for_voxel(wx, wz);
                let low_g = cell_low_ground_y(&c_feet);
                let mut g_lo = i64::MAX;
                let mut g_hi = i64::MIN;
                for (ox_c, oz_c) in [(0_i64, 0_i64), (1, 0), (0, 1), (1, 1)] {
                    let g4 = unbored_corner_g4(&c_feet, lx as i64 + ox_c, lz as i64 + oz_c);
                    g_lo = g_lo.min(g4);
                    g_hi = g_hi.max(g4);
                }
                let surf_lo = g_lo.div_euclid(4 * Q) as i32;
                let surf_hi = (g_hi + 4 * Q - 1).div_euclid(4 * Q) as i32;
                for wy in surf_lo..(surf_hi + STANDING_HEADROOM) {
                    if self
                        .map
                        .buildings
                        .sample_voxel(placed, wx, wy, wz, low_g)
                        .is_some_and(|b| b != AIR && self.map.is_block_solid(b))
                    {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Whole-number door-strip rule (D-276Z5EFVMZJ73CIW): builds the 1 m landing and up to 6 steps
    /// for one exterior entrance and checks the entire strip (landing, steps, and 2 m beyond the
    /// last step, widened by 1 voxel each side) using only lattice nodes, steps, road queries, and
    /// built voxels, with zero heap allocation and strict owning-square containment.
    fn build_access_one(
        &mut self,
        placed: &PlacedBuilding,
        spec: &VariantSpec,
        e: &ExteriorEntrance,
    ) -> Option<EntranceAccess> {
        let origin = placed.origin;
        let open_min = [origin[0] + e.opening_min[0], origin[2] + e.opening_min[1]];
        let open_max = [origin[0] + e.opening_max[0], origin[2] + e.opening_max[1]];
        let (wall, lat_min, lat_max) = match e.outward {
            Dir::Pz | Dir::Nz => (open_min[1], open_min[0], open_max[0]),
            Dir::Px | Dir::Nx => (open_min[0], open_min[1], open_max[1]),
        };
        let floor_y = origin[1];
        let mut strip_walk_y = [floor_y; MAX_ENTRANCE_STRIPS];
        let mut strip_count = 2usize;
        let mut cur_y = floor_y;

        let g3 = self.try_strip_ground_q(e.outward, wall, lat_min, lat_max, 3)?;
        let step_dir = if g3 > i64::from(cur_y) * Q + Q / 2 {
            1
        } else if g3 < i64::from(cur_y) * Q - Q / 2 {
            -1
        } else {
            0
        };
        if step_dir != 0 {
            for s in 3..=MAX_ENTRANCE_STRIPS {
                let gs = self.try_strip_ground_q(e.outward, wall, lat_min, lat_max, s as i32)?;
                let met = (step_dir > 0 && gs <= i64::from(cur_y) * Q + Q / 2)
                    || (step_dir < 0 && gs >= i64::from(cur_y) * Q - Q / 2);
                if met {
                    break;
                }
                cur_y += step_dir;
                strip_walk_y[s - 1] = cur_y;
                strip_count = s;
            }
        }

        let plan = &self.map.buildings.plans[usize::from(spec.plan_idx)];
        let look = usize::from(spec.look_idx);
        let access = EntranceAccess {
            outward: e.outward,
            wall,
            lat_min,
            lat_max,
            floor_y,
            strip_count: strip_count as u8,
            strip_walk_y,
            slab_block: plan.look_slab[look],
            foundation_block: plan.look_foundation[look],
            foundation_max_depth: plan.foundation_max_depth,
        };

        // Entire strip (landing + steps + 2 m beyond last step, +1 voxel laterally) must stay
        // strictly inside the owning map square so every cell corner node lies in `[sq_min..=sq_max]`.
        let (strip_min, strip_max) = access.strip_bounds_xz();
        if !self.in_square_box(strip_min, strip_max) {
            return None;
        }
        if access.bounds_min()[1] < MIN_Y || access.bounds_max()[1] > MAX_Y {
            return None;
        }
        if !self.check_access_steps(placed, &access) || !self.check_access_natural(placed, &access) {
            return None;
        }
        Some(access)
    }

    fn fits_bounds_in_square_and_world(&self, bounds_min: [i32; 3], bounds_max: [i32; 3]) -> bool {
        i64::from(bounds_min[0]) >= self.sq_min[0]
            && i64::from(bounds_max[0]) <= self.sq_max[0]
            && i64::from(bounds_min[2]) >= self.sq_min[1]
            && i64::from(bounds_max[2]) <= self.sq_max[1]
            && bounds_min[1] >= MIN_Y
            && bounds_max[1] <= MAX_Y
    }

    #[cfg(test)]
    fn fits_square_and_world(&self, cand: &BuiltBuilding) -> bool {
        self.fits_bounds_in_square_and_world(cand.bounds_min, cand.bounds_max)
            && cand.accesses.iter().all(|a| {
                let (smin, smax) = a.strip_bounds_xz();
                self.in_square_box(smin, smax)
            })
    }

    fn clear_of_roads(&self, min_xz: [i32; 2], max_xz: [i32; 2]) -> bool {
        let on_road = |x: i32, z: i32| {
            self.list
                .nearest_road(i64::from(x), i64::from(z), WIDEST + CLEAR_OF_TREAD)
                .is_some_and(|near| near.away < (self.map.roads[near.kind].half_width + CLEAR_OF_TREAD) * Q)
        };
        let xs = (min_xz[0]..max_xz[0]).step_by(2).chain([max_xz[0] - 1]);
        for x in xs {
            let zs = (min_xz[1]..max_xz[1]).step_by(2).chain([max_xz[1] - 1]);
            for z in zs {
                if on_road(x, z) {
                    return false;
                }
            }
        }
        true
    }

    fn try_place_candidate(
        &mut self,
        buildings: &[BuiltBuilding],
        spec: &VariantSpec,
        origin: [i32; 3],
    ) -> Option<BuiltBuilding> {
        let [ox, oy, oz] = origin;
        let (out_w, out_d) = (i32::from(spec.out_w), i32::from(spec.out_d));
        let placed = self.map.buildings.place(spec, origin);
        let mut bounds_min = placed.bounds_min();
        let mut bounds_max = placed.bounds_max();
        if !self.fits_bounds_in_square_and_world(bounds_min, bounds_max) {
            return None;
        }
        let max_foot_drop = MAX_FOUNDATION_DROP.min(i32::from(spec.slab_depth) + i32::from(spec.foundation_max_depth));
        if !self.footprint_level_and_foundation(ox, oz, out_w, out_d, oy, max_foot_drop) {
            return None;
        }

        let mut accesses = AccessList::EMPTY;
        for e in &spec.entrances {
            let access = self.build_access_one(&placed, spec, e)?;
            let amin = access.bounds_min();
            let amax = access.bounds_max();
            let (smin, smax) = access.strip_bounds_xz();
            // Two entrances on the same building must not collide in their strips or steps.
            for prev in &accesses {
                let prev_box_min = prev.bounds_min();
                let prev_box_max = prev.bounds_max();
                let (prev_strip_min, prev_strip_max) = prev.strip_bounds_xz();
                if boxes_overlap_xz([amin[0], amin[2]], [amax[0], amax[2]], prev_strip_min, prev_strip_max)
                    || boxes_overlap_xz(
                        [prev_box_min[0], prev_box_min[2]],
                        [prev_box_max[0], prev_box_max[2]],
                        smin,
                        smax,
                    )
                {
                    return None;
                }
            }
            for axis in 0..3 {
                bounds_min[axis] = bounds_min[axis].min(amin[axis]);
                bounds_max[axis] = bounds_max[axis].max(amax[axis]);
            }
            accesses.push(access);
        }

        if !self.fits_bounds_in_square_and_world(bounds_min, bounds_max) {
            return None;
        }
        // Check `BUILDING_GAP` and ensure neither candidate nor any existing building intrudes into
        // the other's entrance approach strip.
        let g = i64::from(BUILDING_GAP);
        for other in buildings {
            let padded_overlap = i64::from(bounds_min[0]) < i64::from(other.bounds_max[0]) + g
                && i64::from(other.bounds_min[0]) < i64::from(bounds_max[0]) + g
                && i64::from(bounds_min[2]) < i64::from(other.bounds_max[2]) + g
                && i64::from(other.bounds_min[2]) < i64::from(bounds_max[2]) + g;
            if padded_overlap {
                return None;
            }
            let ob_min = [other.bounds_min[0], other.bounds_min[2]];
            let ob_max = [other.bounds_max[0], other.bounds_max[2]];
            if accesses.iter().any(|a| {
                let (smin, smax) = a.strip_bounds_xz();
                boxes_overlap_xz(smin, smax, ob_min, ob_max)
            }) {
                return None;
            }
            let cb_min = [bounds_min[0], bounds_min[2]];
            let cb_max = [bounds_max[0], bounds_max[2]];
            if other.accesses.iter().any(|a| {
                let (smin, smax) = a.strip_bounds_xz();
                boxes_overlap_xz(smin, smax, cb_min, cb_max)
            }) {
                return None;
            }
        }
        if !self.clear_of_roads([bounds_min[0], bounds_min[2]], [bounds_max[0], bounds_max[2]]) {
            return None;
        }

        self.stats.record_placed(&accesses);
        Some(BuiltBuilding { placed, accesses, bounds_min, bounds_max })
    }

    fn road_facing_at(&self, x: i32, z: i32, road_search: i64, plot_step: i64) -> Option<Dir> {
        self.list.nearest_road_point(i64::from(x), i64::from(z), road_search).and_then(|(r, [rdx, rdz])| {
            (r.away <= (self.map.roads[r.kind].half_width + plot_step * 2) * Q)
                .then(|| road_direction(rdx, rdz))
                .flatten()
        })
    }

    fn collect_settlement_plots(radius: i32, step: i32) -> ([[i32; 2]; MAX_PLACE_PLOTS], usize) {
        let reach_plots = radius / step + 1;
        let max_dist_sq = i64::from(radius + step) * i64::from(radius + step);
        let expected_plots = place_plot_count(i64::from(radius), i64::from(step));
        assert!(
            expected_plots <= MAX_PLACE_PLOTS,
            "settlement plot count {expected_plots} exceeds MAX_PLACE_PLOTS ({MAX_PLACE_PLOTS})"
        );
        let mut plots = [[0_i32; 2]; MAX_PLACE_PLOTS];
        let mut plot_len = 0usize;
        for pz in -reach_plots..=reach_plots {
            for px in -reach_plots..=reach_plots {
                let (dx, dz) = (i64::from(px * step), i64::from(pz * step));
                if dx * dx + dz * dz <= max_dist_sq {
                    plots[plot_len] = [px, pz];
                    plot_len += 1;
                }
            }
        }
        assert_eq!(plot_len, expected_plots, "settlement plot scan must match place_plot_count");
        plots[..plot_len].sort_unstable_by_key(|&[x, z]| (x * x + z * z, x, z));
        (plots, plot_len)
    }

    fn place_settlement(
        &mut self,
        buildings: &mut Vec<BuiltBuilding>,
        centre: [i32; 2],
        radius: i32,
        cfg: &PlaceBuildings,
    ) {
        const NUDGES: [[i32; 2]; PLACE_NUDGES] = [[0, 0], [8, 0], [-8, 0], [0, 8]];
        let step = cfg.plot_step as i32;
        let (plots, plot_len) = Self::collect_settlement_plots(radius, step);

        let has_main = self.list.has_main_road();
        let road_search = WIDEST + cfg.main_road_reach.max(cfg.plot_step * 2);
        let radius_sq = i64::from(radius) * i64::from(radius);

        for (plot_ord, &[px, pz]) in plots[..plot_len].iter().enumerate() {
            if buildings.len() >= cfg.max_buildings {
                break;
            }
            self.stats.plots_tried += 1;
            let [ax, az] = [centre[0] + px * step, centre[1] + pz * step];
            let near = self.list.nearest_road_point(i64::from(ax), i64::from(az), road_search);
            let use_along_road = !cfg.along_road.is_empty()
                && cfg.main_road_reach > 0
                && near.is_some_and(|(r, _)| {
                    (r.main || !has_main) && r.away <= (self.map.roads[r.kind].half_width + cfg.main_road_reach) * Q
                });

            let plot_h = mix(self.seed, SALT_PLACE, self.of[0] as i32, plot_ord as i32, self.of[1] as i32);
            let table = if use_along_road { &cfg.along_road } else { &cfg.plans };
            let Some(plan_idx) = pick_weighted_plan(table, plot_h) else {
                self.stats.given_up += 1;
                continue;
            };
            if plan_idx >= self.map.buildings.plan_count() {
                self.stats.given_up += 1;
                continue;
            }
            let var_seed = mix(self.seed, SALT_VARIANT, self.of[0] as i32, plot_ord as i32, self.of[1] as i32);

            let mut placed_any = false;
            let mut road_turned = false;
            for (nudge, [nx, nz]) in NUDGES.into_iter().enumerate() {
                self.stats.spots_tried += 1;
                let jx = (((plot_h >> (20 + 6 * nudge)) as i32 & 3) * 2) - 2;
                let jz = (((plot_h >> (22 + 6 * nudge)) as i32 & 3) * 2) - 2;
                let [cand_x, cand_z] = [ax + jx + nx, az + jz + nz];
                let front_dir = self.road_facing_at(cand_x, cand_z, road_search, cfg.plot_step);
                if front_dir.is_some() {
                    road_turned = true;
                }
                let spec = self.map.buildings.pick_variant_facing(plan_idx, var_seed, front_dir);
                let (out_w, out_d) = (i32::from(spec.out_w), i32::from(spec.out_d));
                let ox = (cand_x - out_w / 2) & !1;
                let oz = (cand_z - out_d / 2) & !1;
                let front_before = [i32::from(spec.front_before[0]), i32::from(spec.front_before[1])];
                let inside_place = [[ox, oz], [ox + out_w, oz], [ox, oz + out_d], [ox + out_w, oz + out_d]]
                    .into_iter()
                    .all(|[x, z]| {
                        let (dx, dz) = (i64::from(x - centre[0]), i64::from(z - centre[1]));
                        dx * dx + dz * dz <= radius_sq
                    });
                if !inside_place {
                    continue;
                }
                let rough_in_sq = i64::from(ox) - i64::from(spec.envelope_pad[0]) >= self.sq_min[0]
                    && i64::from(ox + out_w) + i64::from(spec.envelope_pad[1]) <= self.sq_max[0]
                    && i64::from(oz) - i64::from(spec.envelope_pad[2]) >= self.sq_min[1]
                    && i64::from(oz + out_d) + i64::from(spec.envelope_pad[3]) <= self.sq_max[1];
                if !rough_in_sq || !self.in_square_voxel(ox + front_before[0], oz + front_before[1]) {
                    continue;
                }
                let oy = nearest_even_floor(self.ground_q(ox + front_before[0], oz + front_before[1])) as i32;
                if let Some(cand) = self.try_place_candidate(buildings, &spec, [ox, oy, oz]) {
                    buildings.push(cand);
                    placed_any = true;
                    break;
                }
            }
            if !placed_any {
                self.stats.given_up += 1;
                if road_turned {
                    self.stats.road_given_up += 1;
                }
            }
        }
    }

    fn place_lone(&mut self, buildings: &mut Vec<BuiltBuilding>, initial: LoneSpot) {
        if initial.plan_idx >= self.map.buildings.plan_count() {
            return;
        }
        self.stats.plots_tried += 1;
        let try_spot = |ctx: &mut Self, spot: LoneSpot| -> Option<BuiltBuilding> {
            ctx.stats.spots_tried += 1;
            let spec = ctx.map.buildings.pick_variant(spot.plan_idx, spot.variant_seed, None);
            let origin = [spot.at[0] as i32, spot.floor as i32, spot.at[1] as i32];
            ctx.try_place_candidate(buildings, &spec, origin)
        };
        if let Some(cand) = try_spot(self, initial) {
            buildings.push(cand);
            return;
        }
        for next_spot in (u64::from(initial.spot) + 1)..LONE_SPOTS {
            let Some(alt) = self.list.lone_try_spot(self.map, self.seed, initial.plot, initial.kind, next_spot) else {
                continue;
            };
            if let Some(cand) = try_spot(self, alt) {
                buildings.push(cand);
                return;
            }
        }
        self.stats.given_up += 1;
    }
}

/// Deterministic real buildings for one built map square together with placement statistics:
/// content-driven settlement buildings followed by lone country buildings, placed strictly in
/// whole numbers (`D-276Z5EFVMZJ73CIW`).
pub(crate) fn build_buildings_with_stats(
    map: &Map,
    seed: u64,
    list: &List,
    of: Square,
) -> (Vec<BuiltBuilding>, PlacementStats) {
    if map.buildings.plan_count() == 0 {
        return (Vec::new(), PlacementStats::default());
    }
    let place_cfg = list.own_place().filter(|p| !p.crossroads).and_then(|place| {
        let kind = place.kind?;
        let cfg = map.places.as_ref()?.kinds.get(kind)?.buildings.as_ref()?;
        Some((place, cfg))
    });
    let reserve = place_cfg.map_or(0, |(_, cfg)| cfg.max_buildings) + list.lone_count();
    let mut buildings = Vec::with_capacity(reserve);
    let mut ctx = PlacementCtx::new(map, seed, list, of);

    if let Some((place, cfg)) = place_cfg {
        ctx.place_settlement(&mut buildings, [place.at[0] as i32, place.at[1] as i32], place.level_radius as i32, cfg);
    }

    for idx in 0..list.lone_count() {
        if let Some(lone) = list.lone_at(map, seed, idx) {
            ctx.place_lone(&mut buildings, lone);
        }
    }
    (buildings, ctx.stats)
}

/// Deterministic real buildings for one built map square.
fn build_buildings(map: &Map, seed: u64, list: &List, of: Square) -> Vec<BuiltBuilding> {
    build_buildings_with_stats(map, seed, list, of).0
}

/// Computes the 125 (`facets::NODES`) corner depths of chunk `pos` in `Q`ths of a voxel (clamped
/// to `i16`), ordered `x` fastest, then `z`, then `y`.
pub fn chunk_nodes(map: &Map, sq: &BuiltSquare, seed: u64, pos: ChunkPos) -> [i16; facets::NODES] {
    let feet = chunk_feet(map, sq, seed, pos);
    nodes_from_feet(&feet, pos.voxel(0).y)
}

struct ChunkBuildings {
    indices: [usize; 16],
    len: usize,
    overflow: bool,
}

impl ChunkBuildings {
    fn collect(buildings: &[BuiltBuilding], pos: ChunkPos) -> Self {
        let mut out = Self { indices: [0; 16], len: 0, overflow: false };
        for (idx, b) in buildings.iter().enumerate() {
            if b.overlaps_chunk(pos) {
                if out.len < out.indices.len() {
                    out.indices[out.len] = idx;
                    out.len += 1;
                } else {
                    out.overflow = true;
                }
            }
        }
        out
    }

    const fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn sample_at(
        &self,
        buildings: &[BuiltBuilding],
        lib: &CompiledLibrary,
        wx: i32,
        wy: i32,
        wz: i32,
        col_ground: i32,
    ) -> Option<MorkBlockId> {
        if self.len == 0 {
            return None;
        }
        if self.overflow {
            return sample_buildings_at(buildings, lib, wx, wy, wz, col_ground);
        }
        let mut hit = None;
        for &idx in &self.indices[..self.len] {
            if let Some(block) = buildings[idx].sample_voxel(lib, wx, wy, wz, col_ground) {
                if block != AIR {
                    return Some(block);
                }
                hit = Some(AIR);
            }
        }
        hit
    }
}

struct ChunkFill<'a> {
    table: &'a MorkBlockTable,
    low_y: i32,
    ground: &'a mut ChunkGround,
    out: &'a mut Blocks,
}

impl ChunkFill<'_> {
    fn fill_column(
        &mut self,
        sampler: &mut ColumnSampler<'_>,
        chunk_buildings: &ChunkBuildings,
        cell_xz: [usize; 2],
        local_xz: [usize; 2],
        top_corners: [i16; 8],
    ) {
        let [cx, cz] = cell_xz;
        let [lx, lz] = local_xz;
        let x = cx * facets::CELL_VOXELS + lx;
        let z = cz * facets::CELL_VOXELS + lz;
        let open_cells = self.ground.open_cells();
        let solid_cells = self.ground.solid_cells();
        let foundation_ground = sampler.foundation_ground;

        for cy in 0..facets::CHUNK_CELLS {
            let cell_idx = cx + facets::CHUNK_CELLS * (cz + facets::CHUNK_CELLS * cy);
            let is_open = (open_cells >> cell_idx) & 1 != 0;
            let is_solid = (solid_cells >> cell_idx) & 1 != 0;
            let corners = if is_open || is_solid { [0; 8] } else { self.ground.cell_depths(cell_idx) };

            for ly in 0..facets::CELL_VOXELS {
                let y = cy * facets::CELL_VOXELS + ly;
                let wy = self.low_y + y as i32;
                let idx = local_index(x, y, z);

                if let Some(block) = chunk_buildings.sample_at(
                    &sampler.sq.buildings,
                    &sampler.map.buildings,
                    sampler.x,
                    wy,
                    sampler.z,
                    foundation_ground,
                ) {
                    let voxel = Voxel::new(block, RampMode::Off).expect("building block fits in voxel word");
                    self.out[idx] = voxel;
                    if let Some(mark) = voxel_mark(voxel, self.table) {
                        self.ground.set_mark([x, y, z], Some(mark));
                    }
                    continue;
                }

                let filled = if is_open {
                    false
                } else if is_solid {
                    true
                } else {
                    cell_filled(corners, [lx, ly, lz])
                };
                if !filled {
                    self.out[idx] = Voxel::default();
                    continue;
                }

                let above_filled = if ly < facets::CELL_VOXELS - 1 {
                    if is_open {
                        false
                    } else if is_solid {
                        true
                    } else {
                        cell_filled(corners, [lx, ly + 1, lz])
                    }
                } else if cy < facets::CHUNK_CELLS - 1 {
                    let next_cell = cx + facets::CHUNK_CELLS * (cz + facets::CHUNK_CELLS * (cy + 1));
                    if (open_cells >> next_cell) & 1 != 0 {
                        false
                    } else if (solid_cells >> next_cell) & 1 != 0 {
                        true
                    } else {
                        cell_filled(self.ground.cell_depths(next_cell), [lx, 0, lz])
                    }
                } else {
                    cell_filled(top_corners, [lx, 0, lz])
                };

                let block = sampler.natural_block(wy, !above_filled);
                self.out[idx] = Voxel::bare(block).expect("worldgen block fits in voxel word");
            }
        }
    }
}

/// Generates sampled chunk voxels into `out` and returns the matching [`ChunkGround`] (depths +
/// marks decoded with `table` via [`voxel_mark`]) for map square `sq` at chunk `pos`.
pub fn generate_map_chunk(
    wg: &MorkWorldgen,
    table: &MorkBlockTable,
    map: &Map,
    sq: &BuiltSquare,
    seed: u64,
    pos: ChunkPos,
    out: &mut Blocks,
) -> ChunkGround {
    let low = pos.voxel(0);
    let feet = chunk_feet(map, sq, seed, pos);
    let nodes = nodes_from_feet(&feet, low.y);
    let mut ground = ChunkGround::new(nodes);
    let chunk_buildings = ChunkBuildings::collect(&sq.buildings, pos);

    if chunk_buildings.is_empty() && ground.open_cells() == u64::MAX {
        out.fill(Voxel::default());
        return ground;
    }

    let above_y = i64::from(low.y + (facets::NODES_A_SIDE as i32) * CELL);
    let mut above_nodes = [0i16; 25];
    for (i, foot) in feet.iter().enumerate() {
        above_nodes[i] = clamp_depth(foot.depth(above_y));
    }

    if chunk_buildings.is_empty() && ground.solid_cells() == u64::MAX && above_nodes.iter().all(|&d| d > 0) {
        let min_ground = feet.iter().map(|f| f.ground).min().unwrap_or(0).div_euclid(Q);
        if min_ground - i64::from(low.y + EDGE as i32 - 1) > i64::from(wg.shape.subsoil_depth) {
            out.fill(Voxel::bare(wg.rock).expect("rock block fits in voxel word"));
            return ground;
        }
    }

    let mut fill = ChunkFill { table, low_y: low.y, ground: &mut ground, out };
    for cz in 0..facets::CHUNK_CELLS {
        for cx in 0..facets::CHUNK_CELLS {
            let f00 = cx + facets::NODES_A_SIDE * cz;
            let c_feet =
                [feet[f00], feet[f00 + 1], feet[f00 + facets::NODES_A_SIDE], feet[f00 + facets::NODES_A_SIDE + 1]];
            let top_corners = above_cell_corners(&nodes, &above_nodes, cx, cz);

            for lz in 0..facets::CELL_VOXELS {
                let wz = low.z + (cz * facets::CELL_VOXELS + lz) as i32;
                for lx in 0..facets::CELL_VOXELS {
                    let wx = low.x + (cx * facets::CELL_VOXELS + lx) as i32;
                    let mut sampler = ColumnSampler::new(wg, map, sq, [wx, wz], [lx, lz], &c_feet);
                    fill.fill_column(&mut sampler, &chunk_buildings, [cx, cz], [lx, lz], top_corners);
                }
            }
        }
    }
    ground
}

/// Natural surface block for voxel `v` from its own 2 m cell's steepness (road tread and tunnel
/// bores accounted for), reusing the cell's 8 corner depths `cell_d` so non-bored cells avoid
/// recomputing the four corner feet. Used by `mesh_faceted` lazily when an unfilled sliver's
/// owner has no block to show (unloaded, air, or across a 2 m cell border).
pub fn cell_surface_block(
    wg: &MorkWorldgen,
    map: &Map,
    sq: &BuiltSquare,
    seed: u64,
    v: VoxelPos,
    cell_d: &[i16; 8],
) -> MorkBlockId {
    if let Some(road) = sq.list.tread(map, i64::from(v.x), i64::from(v.z))
        && ((i64::from(v.y) + 1) * Q - road.height).abs() <= TREAD_SPREAD * Q
    {
        return map.roads[road.kind].surface;
    }
    let bot = [cell_d[0], cell_d[1], cell_d[4], cell_d[5]];
    let slope = if !sq.list.cell_near_bore(i64::from(v.x), i64::from(v.z))
        && bot.iter().all(|&c| c != i16::MIN && c != i16::MAX)
    {
        cell_slope_heights(wg, bot.map(i64::from))
    } else {
        let (feet, _, _) = column_feet(map, &sq.list, seed, v.x, v.z);
        if feet_bore_cut(&feet, v.y) {
            return wg.rock;
        }
        cell_slope(wg, &feet)
    };
    match slope {
        CellSlope::Grass => wg.surface,
        CellSlope::Soil => wg.subsoil,
        CellSlope::Rock => wg.rock,
    }
}

/// Samples the generated [`Voxel`] (block and ramp mode) at world voxel `v` inside built square
/// `sq`, matching [`generate_map_chunk`].
pub(crate) fn map_voxel_at(wg: &MorkWorldgen, map: &Map, sq: &BuiltSquare, seed: u64, v: VoxelPos) -> Voxel {
    let (feet, lx, lz) = column_feet(map, &sq.list, seed, v.x, v.z);
    let mut sampler = ColumnSampler::new(wg, map, sq, [v.x, v.z], [lx, lz], &feet);
    sampler.sample_with_buildings(&sq.buildings, &feet, [lx, lz], v.y)
}

/// Samples the generated block at world voxel `v` inside built square `sq`, matching
/// [`generate_map_chunk`].
pub fn map_block_at(wg: &MorkWorldgen, map: &Map, sq: &BuiltSquare, seed: u64, v: VoxelPos) -> MorkBlockId {
    map_voxel_at(wg, map, sq, seed, v).block()
}

/// Returns the topmost generated voxel `y` in world column `(x, z)` inside built square `sq` for
/// which `opaque(block)` is true, or `NO_TOP` if none exists.
pub fn map_column_top(
    wg: &MorkWorldgen,
    map: &Map,
    sq: &BuiltSquare,
    seed: u64,
    x: i32,
    z: i32,
    opaque: impl Fn(MorkBlockId) -> bool,
) -> i32 {
    let building_top = sq.buildings.iter().filter(|b| b.contains_column(x, z)).map(BuiltBuilding::top_y).max();
    let (feet, lx, lz) = column_feet(map, &sq.list, seed, x, z);
    let most = feet.iter().map(|f| f.ground).max().unwrap_or(0);
    let over_y = most.div_euclid(Q) as i32 + 1;
    let start_y = over_y.max(building_top.unwrap_or(MIN_Y - 1)).min(MAX_Y - 1);
    let mut sampler = ColumnSampler::new(wg, map, sq, [x, z], [lx, lz], &feet);
    for y in (MIN_Y..=start_y).rev() {
        if opaque(sampler.sample_with_buildings(&sq.buildings, &feet, [lx, lz], y).block()) {
            return y;
        }
    }
    NO_TOP
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::{base_blocks, base_shared};
    use crate::movement::facets::DoorWalkTarget;
    use crate::world::chunk::air;
    use crate::world::coords::local_index;

    #[test]
    fn voxel_mark_clears_non_solid_off_and_fills_solid_off() {
        let shared = base_shared();
        let table = base_blocks();
        let wg = shared.worldgen();
        assert_eq!(voxel_mark(Voxel::bare(wg.surface).unwrap(), &table), None);
        assert_eq!(voxel_mark(Voxel::bare(AIR).unwrap(), &table), None);
        assert_eq!(voxel_mark(Voxel::new(wg.surface, RampMode::On(3)).unwrap(), &table), None);
        assert_eq!(voxel_mark(Voxel::new(wg.slab, RampMode::Off).unwrap(), &table), Some(Mark::Whole));
        assert_eq!(voxel_mark(Voxel::new(AIR, RampMode::Off).unwrap(), &table), Some(Mark::Nothing));
        // A ladder is non-solid, so (ladder, Off) clears natural ground without filling the cube.
        assert!(!table.solid(wg.ladder));
        assert_eq!(voxel_mark(Voxel::new(wg.ladder, RampMode::Off).unwrap(), &table), Some(Mark::Nothing));

        let mut blocks = air();
        blocks[local_index(2, 3, 4)] = Voxel::new(wg.ladder, RampMode::Off).unwrap();
        blocks[local_index(5, 6, 7)] = Voxel::new(wg.slab, RampMode::Off).unwrap();
        let ground = chunk_ground_from([100; facets::NODES], &blocks, &table);
        assert_eq!(ground.mark([2, 3, 4]), Some(Mark::Nothing));
        assert_eq!(ground.mark([5, 6, 7]), Some(Mark::Whole));
        assert_eq!(ground.mark([0, 0, 0]), None);
    }

    #[test]
    fn sliver_owner_follows_priority_and_reports_unloaded_neighbour() {
        let open = ChunkGround::new([-256; facets::NODES]);
        let solid = ChunkGround::new([256; facets::NODES]);
        let centre = ChunkPos::new(0, 0, 0);
        // Voxel at bottom face (y = 0): below is in chunk (0, -1, 0).
        let v = VoxelPos::new(4, 0, 4);
        let unloaded = AdjacentGround { centre, ground: &open, adj: [None; 6] };
        assert_eq!(sliver_owner(&unloaded, v), SliverOwner::Unloaded(VoxelPos::new(4, -1, 4)));
        assert_eq!(sliver_block(sliver_owner(&unloaded, v), |_| Some(AIR), 7), 7);

        // Below is solid -> owned by below.
        let below_solid = AdjacentGround { centre, ground: &open, adj: [None, None, Some(&solid), None, None, None] };
        assert_eq!(sliver_owner(&below_solid, v), SliverOwner::Owned(VoxelPos::new(4, -1, 4)));

        // Below open, -x solid -> owned by -x.
        let vx = VoxelPos::new(0, 0, 4);
        let minus_x =
            AdjacentGround { centre, ground: &open, adj: [Some(&solid), None, Some(&open), None, None, None] };
        assert_eq!(sliver_owner(&minus_x, vx), SliverOwner::Owned(VoxelPos::new(-1, 0, 4)));
        assert_eq!(sliver_block(SliverOwner::Owned(VoxelPos::new(-1, 0, 4)), |_| Some(AIR), 9), 9);
        assert_eq!(sliver_block(SliverOwner::Owned(VoxelPos::new(-1, 0, 4)), |_| Some(3), 9), 3);
    }

    const TEST_SEED: u64 = 1_618_033_988_749;

    fn base_squares() -> (MorkWorldgen, MorkBlockTable, MapSquares) {
        let shared = base_shared();
        let mut wg = shared.worldgen();
        wg.faceted = 1;
        let table = base_blocks();
        let map = shared.map().expect("base content has a map");
        (wg, table, MapSquares::new(map, TEST_SEED))
    }

    #[test]
    fn chunk_nodes_matches_foot_depth_across_chunk_and_square_borders() {
        let (_, _, squares) = base_squares();
        squares.warm([0, 0]);
        squares.warm([-1, 0]);
        let map = squares.map();

        let origin = ChunkPos::new(0, 0, 0);
        let origin_nodes = squares.with_square([0, 0], |sq| {
            let nodes = chunk_nodes(map, sq, TEST_SEED, origin);
            let low = origin.voxel(0);
            let mut non_zero = false;
            for iy in 0..facets::NODES_A_SIDE {
                for iz in 0..facets::NODES_A_SIDE {
                    for ix in 0..facets::NODES_A_SIDE {
                        let nx = i64::from(low.x + (ix * facets::CELL_VOXELS) as i32);
                        let ny = i64::from(low.y + (iy * facets::CELL_VOXELS) as i32);
                        let nz = i64::from(low.z + (iz * facets::CELL_VOXELS) as i32);
                        let expected =
                            sq.list
                                .foot(map, TEST_SEED, nx, nz)
                                .depth(ny)
                                .clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16;
                        let idx = ix + facets::NODES_A_SIDE * (iz + facets::NODES_A_SIDE * iy);
                        assert_eq!(nodes[idx], expected, "node ({ix},{iy},{iz})");
                        non_zero |= nodes[idx] != 0;
                    }
                }
            }
            assert!(non_zero, "origin chunk nodes should reflect real ground depths");
            nodes
        });
        let origin_nodes = origin_nodes.expect("square [0, 0] is warm");

        // Intra-square +x, +y, +z chunk borders match bit-for-bit.
        squares.with_square([0, 0], |sq| {
            let plus_x = chunk_nodes(map, sq, TEST_SEED, ChunkPos::new(1, 0, 0));
            let plus_y = chunk_nodes(map, sq, TEST_SEED, ChunkPos::new(0, 1, 0));
            let plus_z = chunk_nodes(map, sq, TEST_SEED, ChunkPos::new(0, 0, 1));
            let n = facets::NODES_A_SIDE;
            for a in 0..n {
                for b in 0..n {
                    assert_eq!(origin_nodes[(n - 1) + n * (a + n * b)], plus_x[n * (a + n * b)]);
                    assert_eq!(origin_nodes[a + n * (b + n * (n - 1))], plus_y[a + n * b]);
                    assert_eq!(origin_nodes[a + n * ((n - 1) + n * b)], plus_z[a + n * (n * b)]);
                }
            }
        });

        // Cross-square x = 0 border between chunk (-1, 0, 0) in [-1, 0] and (0, 0, 0) in [0, 0].
        let minus_x = squares
            .with_square([-1, 0], |sq| chunk_nodes(map, sq, TEST_SEED, ChunkPos::new(-1, 0, 0)))
            .expect("square [-1, 0] is warm");
        let n = facets::NODES_A_SIDE;
        for iy in 0..n {
            for iz in 0..n {
                assert_eq!(
                    minus_x[(n - 1) + n * (iz + n * iy)],
                    origin_nodes[n * (iz + n * iy)],
                    "cross-square x=0 plane at ({iy},{iz})"
                );
            }
        }
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn tunnel_bore_is_open_and_house_interior_and_ladder_decode_to_nothing() {
        let (wg, table, squares) = base_squares();
        let map = squares.map();

        // Square [-1, 2] holds a road tunnel ~40-70 m ahead of (-477, 4204) along heading 46 deg.
        let tunnel_sq = MapSquares::square_of_voxel(-477, 4204);
        squares.warm(tunnel_sq);
        let bore_found = squares
            .with_square(tunnel_sq, |sq| {
                for step in (76..=156).step_by(4) {
                    let (cx, cz) = (-477 + step * 72 / 100, 4204 + step * 69 / 100);
                    for off in [-4, 0, 4] {
                        let (x, z) = (cx + off, cz - off);
                        let foot = sq.list.foot(map, TEST_SEED, i64::from(x), i64::from(z));
                        let surf = foot.ground.div_euclid(Q) as i32;
                        // A tunnel bore cuts well below `foot.ground`: check `Foot::depth` first.
                        let Some(bore_y) = ((surf - 40)..(surf - 4)).find(|&y| foot.depth(i64::from(y)) <= 0) else {
                            continue;
                        };
                        let v = VoxelPos::new(x, bore_y, z);
                        let mut blocks = air();
                        let ground = generate_map_chunk(&wg, &table, map, sq, TEST_SEED, v.chunk(), &mut blocks);
                        let (lx, ly, lz) = local_xyz(v.index());
                        let roof_solid = map_block_at(&wg, map, sq, TEST_SEED, VoxelPos::new(x, surf - 2, z)) != AIR;
                        let floor_solid = (1..=14)
                            .any(|d| map_block_at(&wg, map, sq, TEST_SEED, VoxelPos::new(x, bore_y - d, z)) != AIR);
                        if !ground.filled([lx, ly, lz])
                            && ground.mark([lx, ly, lz]).is_none()
                            && blocks[v.index()] == Voxel::default()
                            && roof_solid
                            && floor_solid
                        {
                            return true;
                        }
                    }
                }
                false
            })
            .expect("tunnel square is warm");
        assert!(bore_found, "expected an open tunnel bore with natural floor and rock roof");

        // Square [-1, 0] holds a village with placed buildings (slab, interior air, and ladders).
        let village_sq = MapSquares::square_of_voxel(-692, 316);
        squares.warm(village_sq);
        let mut found_slab = None;
        let mut found_interior = None;
        let mut found_ladder = None;
        for probe_sq in [village_sq, [0, 0], [1, 0], [0, 1], [-1, 1]] {
            squares.warm(probe_sq);
            squares
                .with_square(probe_sq, |sq| {
                    for b in &sq.buildings {
                        let [ox, oy, oz] = b.placed.origin;
                        let (ow, od) = (i32::from(b.placed.out_w), i32::from(b.placed.out_d));
                        if found_slab.is_none() {
                            let sv = VoxelPos::new(ox + ow / 2, oy - 1, oz + od / 2);
                            let block = map_block_at(&wg, map, sq, TEST_SEED, sv);
                            if table.solid(block) {
                                found_slab = Some((probe_sq, sv, block));
                            }
                        }
                        if found_interior.is_none() {
                            for lz in 1..od - 1 {
                                for lx in 1..ow - 1 {
                                    let iv = VoxelPos::new(ox + lx, oy, oz + lz);
                                    if map_block_at(&wg, map, sq, TEST_SEED, iv) == AIR {
                                        found_interior = Some((probe_sq, iv, AIR));
                                        break;
                                    }
                                }
                                if found_interior.is_some() {
                                    break;
                                }
                            }
                        }
                        if found_ladder.is_none() {
                            for wy in oy..b.bounds_max[1] {
                                for wz in oz..oz + od {
                                    for wx in ox..ox + ow {
                                        let lv = VoxelPos::new(wx, wy, wz);
                                        let block = map_block_at(&wg, map, sq, TEST_SEED, lv);
                                        if table.ladder(block).is_some() {
                                            found_ladder = Some((probe_sq, lv, block));
                                            break;
                                        }
                                    }
                                    if found_ladder.is_some() {
                                        break;
                                    }
                                }
                                if found_ladder.is_some() {
                                    break;
                                }
                            }
                        }
                    }
                })
                .expect("probe square is warm");
            if found_slab.is_some() && found_interior.is_some() && found_ladder.is_some() {
                break;
            }
        }
        let (slab_sq, slab_v, slab_b) = found_slab.expect("expected a placed building slab");
        let (int_sq, int_v, int_b) = found_interior.expect("expected a placed building interior air cell");
        let (lad_sq, lad_v, lad_b) = found_ladder.expect("expected a placed building ladder cell");
        for (sq_id, v, expected_block, expected_mark) in [
            (slab_sq, slab_v, slab_b, Some(Mark::Whole)),
            (int_sq, int_v, int_b, Some(Mark::Nothing)),
            (lad_sq, lad_v, lad_b, Some(Mark::Nothing)),
        ] {
            squares
                .with_square(sq_id, |sq| {
                    let mut blocks = air();
                    let ground = generate_map_chunk(&wg, &table, map, sq, TEST_SEED, v.chunk(), &mut blocks);
                    let (lx, ly, lz) = local_xyz(v.index());
                    assert_eq!(blocks[v.index()], Voxel::new(expected_block, RampMode::Off).unwrap(), "at {v:?}");
                    assert_eq!(ground.mark([lx, ly, lz]), expected_mark, "mark at {v:?}");
                })
                .expect("square warm");
        }
    }

    #[test]
    fn map_squares_dedupes_until_published_and_chunk_matches_samplers() {
        use crate::world::sky::SkyStore;
        use crate::world::store::ChunkStore;
        use crate::world::worldgen::PointReader;

        let (wg, table, squares) = base_squares();
        let sq = MapSquares::square_of_voxel(-692, 316);

        // Cold miss queues once, never builds synchronously, and stays reserved until publication.
        assert!(squares.with_square(sq, |_| ()).is_none());
        assert!(squares.with_square(sq, |_| ()).is_none());
        assert_eq!(squares.take_requested(), Some(sq));
        assert_eq!(squares.take_requested(), None);
        assert!(squares.with_square(sq, |_| ()).is_none(), "still not published");
        assert_eq!(squares.take_requested(), None, "still reserved while in flight; no duplicate dispatch");

        // Publish on worker path.
        squares.build_square(sq);
        let map = squares.map();

        // PointReader::try_block returns None on a cold square without building it.
        let mut reader = PointReader::with_squares(wg, squares.clone());
        let cold_v = VoxelPos::new(2500, 10, 2500);
        let cold_sq = MapSquares::square_of_voxel(cold_v.x, cold_v.z);
        assert_eq!(reader.try_block(cold_v), None);
        assert_eq!(squares.take_requested(), Some(cold_sq));

        // Pick a surface chunk containing a house or road in `sq` and verify full agreement.
        let store = ChunkStore::with_squares(TEST_SEED, wg, table.kinds, 8, Some(squares.clone()));
        let mut sky = SkyStore::new(TEST_SEED, wg, table, 8);
        let mut store_mut = ChunkStore::with_squares(TEST_SEED, wg, table.kinds, 8, Some(squares.clone()));

        squares
            .with_square(sq, |built| {
                let sample_col =
                    built.buildings.first().map_or((-692, 316), |b| (b.placed.origin[0] + 1, b.placed.origin[2] + 1));
                let top_y = map_column_top(&wg, map, built, TEST_SEED, sample_col.0, sample_col.1, |b| table.opaque(b));
                assert_ne!(top_y, NO_TOP, "sampled column should have opaque ground or house");
                let pos = VoxelPos::new(sample_col.0, top_y, sample_col.1).chunk();
                let mut blocks = air();
                let ground = generate_map_chunk(&wg, &table, map, built, TEST_SEED, pos, &mut blocks);
                let low = pos.voxel(0);
                for (idx, &vox) in blocks.iter().enumerate() {
                    let (lx, ly, lz) = local_xyz(idx);
                    let v = VoxelPos::new(low.x + lx as i32, low.y + ly as i32, low.z + lz as i32);
                    assert_eq!(map_block_at(&wg, map, built, TEST_SEED, v), vox.block(), "map_block_at at {v:?}");
                    assert_eq!(store.voxel(v), vox, "ChunkStore::voxel at {v:?}");
                    assert_eq!(reader.try_block(v), Some(vox.block()), "PointReader::try_block at {v:?}");
                    assert_eq!(ground.mark([lx, ly, lz]), voxel_mark(vox, &table), "mark at {v:?}");
                }
                // Verify map_column_top matches ChunkStore::seed_top and SkyStore::edit restores it.
                assert_eq!(store.seed_top(sample_col.0, sample_col.1, |b| table.opaque(b)), top_y);
                let roof = VoxelPos::new(sample_col.0, top_y + 20, sample_col.1);
                let old = store_mut.voxel(roof).block();
                store_mut
                    .edit(roof, wg.slab, RampMode::Off, |b| {
                        generate_map_chunk(&wg, &table, map, built, TEST_SEED, roof.chunk(), b);
                    })
                    .expect("room")
                    .expect("roof placed");
                let raised = sky.edit(roof, old, wg.slab, &store_mut).expect("sky raised");
                assert_eq!(raised.top, roof.y);
                store_mut.edit(roof, AIR, RampMode::Off, |_| unreachable!()).expect("room").expect("roof removed");
                let lowered = sky.edit(roof, wg.slab, AIR, &store_mut).expect("sky lowered back to map_column_top");
                assert_eq!(lowered.top, top_y);
            })
            .expect("sq is built");
    }

    #[test]
    fn new_ground_set_spawns_on_open_road_clear_of_houses() {
        use crate::content::{ServerLocal, SharedContent};

        let folder = mork_test_support::content::compiled("new-ground");
        let shared = SharedContent::load(&folder).expect("new-ground shared content loads");
        let local = ServerLocal::load(&folder, &shared).expect("new-ground server content loads");
        let wg = shared.worldgen();
        assert!(wg.is_faceted(), "new-ground must enable faceted ground");
        let map = shared.map().expect("new-ground keeps the map");
        let table = shared.table();
        let seed = local.server.world.terrain_seed;
        let squares = MapSquares::new(map.clone(), seed);
        let players = &local.server.players;
        assert!(!local.mob_spawns.is_empty(), "new-ground places mobs ahead of spawn");

        let mut cols = vec![
            ("seat 0", players.spawn_x, players.spawn_z),
            ("seat 1", players.spawn_x + players.spawn_spacing_voxels, players.spawn_z),
        ];
        for mob in &local.mob_spawns {
            cols.push(("mob", mob.x, mob.z));
        }
        for (label, x, z) in cols {
            let sq = MapSquares::square_of_voxel(x, z);
            squares.warm(sq);
            squares
                .with_square(sq, |built| {
                    let in_building = built.buildings.iter().any(|b| {
                        (b.bounds_min[0] - 1..=b.bounds_max[0]).contains(&x)
                            && (b.bounds_min[2] - 1..=b.bounds_max[2]).contains(&z)
                    });
                    assert!(!in_building, "{label} at ({x}, {z}) overlaps a placed building");
                    if label == "seat 0" {
                        assert!(built.list.tread(&map, i64::from(x), i64::from(z)).is_some(), "seat 0 sits on a road");
                    }
                    let top = map_column_top(&wg, &map, built, seed, x, z, |b| table.solid(b));
                    assert_ne!(top, NO_TOP, "{label} at ({x}, {z}) has solid ground");
                    for dy in 1..=4 {
                        assert_eq!(
                            map_block_at(&wg, &map, built, seed, VoxelPos::new(x, top + dy, z)),
                            AIR,
                            "{label} headroom at ({x}, {}, {z})",
                            top + dy
                        );
                    }
                })
                .expect("square warmed");
        }
    }

    /// Evaluates whether unit voxel `(lx, ly, lz)` inside a 2 m cell straddles the ground surface
    /// (matching `mesh/facets.rs`).
    fn voxel_straddles_surface(corners: [i16; 8], lx: usize, ly: usize, lz: usize) -> bool {
        let corner_d = |p: [i32; 3]| -> i64 {
            let t = tetra(p.map(i64::from));
            let (first, next) = (FIRST[t], NEXT[t]);
            let third = 3 - first - next;
            let n0 = i64::from(corners[0]);
            let n1 = i64::from(corners[1 << first]);
            let n2 = i64::from(corners[(1 << first) | (1 << next)]);
            let n3 = i64::from(corners[7]);
            n0 * 4 + (n1 - n0) * i64::from(p[first]) + (n2 - n1) * i64::from(p[next]) + (n3 - n2) * i64::from(p[third])
        };
        let (mut any_pos, mut any_nonpos) = (false, false);
        for dy in 0..=1 {
            for dz in 0..=1 {
                for dx in 0..=1 {
                    if corner_d([lx as i32 + dx, ly as i32 + dy, lz as i32 + dz]) > 0 {
                        any_pos = true;
                    } else {
                        any_nonpos = true;
                    }
                }
            }
        }
        any_pos && any_nonpos
    }

    #[derive(Default)]
    struct BankAudit {
        total_cells: usize,
        walkable_cells: usize,
        steep_cells: usize,
        steep_violations: usize,
        walkable_rock_violations: usize,
        walkable_speck_violations: usize,
        tunnel_wall_checked: usize,
        tunnel_roof_checked: usize,
        tunnel_non_rock: usize,
        road_voxels_checked: usize,
        house_voxels_checked: usize,
        gentle_dig_checked: usize,
        steep_dig_checked: usize,
        gentle_dig_failed: usize,
        steep_dig_failed: usize,
    }

    struct AuditEnv<'a> {
        wg: &'a MorkWorldgen,
        map: &'a Map,
        built: &'a BuiltSquare,
        seed: u64,
    }

    fn cell_surface_voxel_block(
        env: &AuditEnv<'_>,
        chunks: &BTreeMap<ChunkPos, (Box<Blocks>, ChunkGround)>,
        adj_ground: &AdjacentGround<'_>,
        blk: &Blocks,
        v: [usize; 3],
        wv: VoxelPos,
        corners: &[i16; 8],
    ) -> MorkBlockId {
        if adj_ground.ground.filled(v) {
            return blk[local_index(v[0], v[1], v[2])].block();
        }
        match sliver_owner(adj_ground, wv) {
            SliverOwner::Owned(owner)
                if owner.x.div_euclid(CELL) == wv.x.div_euclid(CELL)
                    && owner.z.div_euclid(CELL) == wv.z.div_euclid(CELL) =>
            {
                chunks
                    .get(&owner.chunk())
                    .map(|(cb, _)| cb[owner.index()].block())
                    .filter(|&b| b != AIR)
                    .unwrap_or_else(|| cell_surface_block(env.wg, env.map, env.built, env.seed, wv, corners))
            }
            SliverOwner::Owned(_) | SliverOwner::Unloaded(_) => {
                cell_surface_block(env.wg, env.map, env.built, env.seed, wv, corners)
            }
        }
    }

    fn cell_has_building_or_road(env: &AuditEnv<'_>, origin: [i32; 2], audit: &mut BankAudit) -> bool {
        let mut found = false;
        for lz in 0..facets::CELL_VOXELS {
            for lx in 0..facets::CELL_VOXELS {
                let wx = origin[0] + lx as i32;
                let wz = origin[1] + lz as i32;
                if let Some(b) = env.built.buildings.iter().find(|b| b.contains_column(wx, wz)) {
                    found = true;
                    if audit.house_voxels_checked < 32 {
                        let (feet, clx, clz) = column_feet(env.map, &env.built.list, env.seed, wx, wz);
                        let col_ground = column_ground_y(&feet, clx, clz) as i32;
                        for wy in [b.placed.origin[1] - 1, b.placed.origin[1]] {
                            if let Some(expected) = b.sample_voxel(&env.map.buildings, wx, wy, wz, col_ground) {
                                let hv = VoxelPos::new(wx, wy, wz);
                                assert_eq!(
                                    map_block_at(env.wg, env.map, env.built, env.seed, hv),
                                    expected,
                                    "building keeps material at {hv:?}"
                                );
                                audit.house_voxels_checked += 1;
                            }
                        }
                    }
                }
                if let Some(r) = env.built.list.tread(env.map, i64::from(wx), i64::from(wz)) {
                    found = true;
                    if audit.road_voxels_checked < 16 {
                        let ry = r.height.div_euclid(Q) as i32 - 1;
                        let on_road = (ry - 2..=ry + 2).any(|y| {
                            map_block_at(env.wg, env.map, env.built, env.seed, VoxelPos::new(wx, y, wz))
                                == env.map.roads[r.kind].surface
                        });
                        assert!(on_road, "road keeps material at ({wx},{ry},{wz})");
                        audit.road_voxels_checked += 1;
                    }
                }
            }
        }
        found
    }

    fn audit_dig_column(env: &AuditEnv<'_>, xz: [i32; 2], cell_sq_max: i64, audit: &mut BankAudit) {
        let [wx, wz] = xz;
        let top = map_column_top(env.wg, env.map, env.built, env.seed, wx, wz, |b| b != AIR);
        if top == NO_TOP {
            return;
        }
        let cell_steep = cell_sq_max > WALK_LIMIT_SQ;
        if !cell_steep && audit.gentle_dig_checked < 10 && cell_sq_max < 10_000 * 16 {
            let at_top = map_block_at(env.wg, env.map, env.built, env.seed, VoxelPos::new(wx, top, wz));
            let at_soil = map_block_at(env.wg, env.map, env.built, env.seed, VoxelPos::new(wx, top - 1, wz));
            let at_rock = map_block_at(
                env.wg,
                env.map,
                env.built,
                env.seed,
                VoxelPos::new(wx, top - env.wg.shape.subsoil_depth - 2, wz),
            );
            if at_top != env.wg.surface || at_soil != env.wg.subsoil || at_rock != env.wg.rock {
                audit.gentle_dig_failed += 1;
            }
            audit.gentle_dig_checked += 1;
        } else if cell_steep && audit.steep_dig_checked < 10 {
            for d in 0..=env.wg.shape.subsoil_depth + 2 {
                if map_block_at(env.wg, env.map, env.built, env.seed, VoxelPos::new(wx, top - d, wz)) != env.wg.rock {
                    audit.steep_dig_failed += 1;
                    break;
                }
            }
            audit.steep_dig_checked += 1;
        }
    }

    fn audit_seed_patch(
        wg: &MorkWorldgen,
        table: &MorkBlockTable,
        map: &Map,
        seed: u64,
        [cxs, czs]: [std::ops::RangeInclusive<i32>; 2],
        require_steep: bool,
        audit: &mut BankAudit,
    ) {
        let (before_walkable, before_steep) = (audit.walkable_cells, audit.steep_cells);
        let squares = MapSquares::new(map.clone(), seed);
        let mut sqs = BTreeSet::new();
        for cz in czs.clone() {
            for cx in cxs.clone() {
                sqs.insert(MapSquares::square_of(ChunkPos::new(cx, 0, cz)));
            }
        }
        for &sq in &sqs {
            squares.warm(sq);
        }

        let mut chunks: BTreeMap<ChunkPos, (Box<Blocks>, ChunkGround)> = BTreeMap::new();
        let mut y_bands: BTreeMap<(i32, i32), (i32, i32)> = BTreeMap::new();
        for cz in czs.clone() {
            for cx in cxs.clone() {
                let sq = MapSquares::square_of(ChunkPos::new(cx, 0, cz));
                squares
                    .with_square(sq, |built| {
                        let feet = chunk_feet(map, built, seed, ChunkPos::new(cx, 0, cz));
                        let (mut min_y, mut max_y) = (i32::MAX, i32::MIN);
                        for f in feet {
                            let gy = f.ground.div_euclid(Q) as i32;
                            min_y = min_y.min(gy - 16);
                            max_y = max_y.max(gy + 4);
                            if f.has_bores() {
                                for y in ((gy - 128)..gy).step_by(2) {
                                    if f.depth(i64::from(y)) <= 0 {
                                        min_y = min_y.min(y - 4);
                                        break;
                                    }
                                }
                            }
                        }
                        let (low_x, low_z) = (cx * EDGE as i32, cz * EDGE as i32);
                        let edge = EDGE as i32;
                        for b in &built.buildings {
                            if b.bounds_min[0] < low_x + edge
                                && b.bounds_max[0] > low_x
                                && b.bounds_min[2] < low_z + edge
                                && b.bounds_max[2] > low_z
                            {
                                min_y = min_y.min(b.bounds_min[1]);
                                max_y = max_y.max(b.top_y() + 2);
                            }
                        }
                        let (cy_lo, cy_hi) = (min_y.div_euclid(EDGE as i32), max_y.div_euclid(EDGE as i32));
                        y_bands.insert((cx, cz), (cy_lo, cy_hi));
                        for cy in cy_lo..=cy_hi {
                            let pos = ChunkPos::new(cx, cy, cz);
                            let mut blk = air();
                            let g = generate_map_chunk(wg, table, map, built, seed, pos, &mut blk);
                            chunks.insert(pos, (blk, g));
                        }
                    })
                    .expect("square warm");
            }
        }

        for cz in (czs.start() + 1)..*czs.end() {
            for cx in (cxs.start() + 1)..*cxs.end() {
                let sq = MapSquares::square_of(ChunkPos::new(cx, 0, cz));
                let (cy_lo, cy_hi) = y_bands[&(cx, cz)];
                squares
                    .with_square(sq, |built| {
                        let env = AuditEnv { wg, map, built, seed };
                        audit_chunk_column(&env, [cx, cz], cy_lo..=cy_hi, &chunks, audit);
                    })
                    .expect("square warm");
            }
        }
        if require_steep {
            assert!(audit.walkable_cells - before_walkable > 100, "seed {seed} should cover walkable cells");
            assert!(audit.steep_cells - before_steep > 0, "seed {seed} should cover steep cells");
        }
    }

    struct AuditChunk<'a> {
        buildings: &'a ChunkBuildings,
        chunks: &'a BTreeMap<ChunkPos, (Box<Blocks>, ChunkGround)>,
        adj_ground: &'a AdjacentGround<'a>,
        blk: &'a Blocks,
        low: [i32; 3],
    }

    fn audit_bored_cell(
        env: &AuditEnv<'_>,
        chunk: &AuditChunk<'_>,
        cell_base: [usize; 3],
        c_feet: &[Foot; 4],
        corners: &[i16; 8],
        audit: &mut BankAudit,
    ) {
        let filled_at = |wv: VoxelPos| {
            let (lx, ly, lz) = local_xyz(wv.index());
            chunk.chunks.get(&wv.chunk()).is_some_and(|(_, ag)| ag.filled([lx, ly, lz]))
        };
        for ly in 0..4 {
            for lz in 0..4 {
                for lx in 0..4 {
                    if !voxel_straddles_surface(*corners, lx, ly, lz) {
                        continue;
                    }
                    let v = [cell_base[0] + lx, cell_base[1] + ly, cell_base[2] + lz];
                    let wv = VoxelPos::new(
                        chunk.low[0] + v[0] as i32,
                        chunk.low[1] + v[1] as i32,
                        chunk.low[2] + v[2] as i32,
                    );
                    let col_ground = column_ground_y(c_feet, lx, lz) as i32;
                    if chunk
                        .buildings
                        .sample_at(&env.built.buildings, &env.map.buildings, wv.x, wv.y, wv.z, col_ground)
                        .is_some()
                    {
                        continue;
                    }
                    if !feet_bore_cut(c_feet, wv.y) {
                        continue;
                    }
                    let on_road_tread = env
                        .built
                        .list
                        .tread(env.map, i64::from(wv.x), i64::from(wv.z))
                        .is_some_and(|r| ((i64::from(wv.y) + 1) * Q - r.height).abs() <= TREAD_SPREAD * Q);
                    if on_road_tread {
                        continue;
                    }
                    let id = cell_surface_voxel_block(env, chunk.chunks, chunk.adj_ground, chunk.blk, v, wv, corners);
                    if id == AIR {
                        continue;
                    }
                    let below_filled = filled_at(VoxelPos::new(wv.x, wv.y - 1, wv.z));
                    let above_filled = filled_at(VoxelPos::new(wv.x, wv.y + 1, wv.z));
                    if !below_filled && above_filled {
                        audit.tunnel_roof_checked += 1;
                    } else {
                        audit.tunnel_wall_checked += 1;
                    }
                    if id != env.wg.rock {
                        audit.tunnel_non_rock += 1;
                    }
                }
            }
        }
    }

    fn audit_chunk_column(
        env: &AuditEnv<'_>,
        cxz: [i32; 2],
        cys: std::ops::RangeInclusive<i32>,
        chunks: &BTreeMap<ChunkPos, (Box<Blocks>, ChunkGround)>,
        audit: &mut BankAudit,
    ) {
        let [cx, cz] = cxz;
        let feet = chunk_feet(env.map, env.built, env.seed, ChunkPos::new(cx, 0, cz));
        let (low_x, low_z) = (cx * EDGE as i32, cz * EDGE as i32);

        for cy in cys {
            let pos = ChunkPos::new(cx, cy, cz);
            let buildings = ChunkBuildings::collect(&env.built.buildings, pos);
            let (ref blk, ref g) = chunks[&pos];
            let low_y = cy * EDGE as i32;
            let adj = [
                chunks.get(&ChunkPos::new(cx - 1, cy, cz)).map(|(_, ag)| ag),
                chunks.get(&ChunkPos::new(cx + 1, cy, cz)).map(|(_, ag)| ag),
                chunks.get(&ChunkPos::new(cx, cy - 1, cz)).map(|(_, ag)| ag),
                chunks.get(&ChunkPos::new(cx, cy + 1, cz)).map(|(_, ag)| ag),
                chunks.get(&ChunkPos::new(cx, cy, cz - 1)).map(|(_, ag)| ag),
                chunks.get(&ChunkPos::new(cx, cy, cz + 1)).map(|(_, ag)| ag),
            ];
            let adj_ground = AdjacentGround { centre: pos, ground: g, adj };
            let mixed = !(g.solid_cells() | g.open_cells());

            for cell_z in 0..facets::CHUNK_CELLS {
                for cell_x in 0..facets::CHUNK_CELLS {
                    let f00 = cell_x + facets::NODES_A_SIDE * cell_z;
                    let c_feet = [
                        feet[f00],
                        feet[f00 + 1],
                        feet[f00 + facets::NODES_A_SIDE],
                        feet[f00 + facets::NODES_A_SIDE + 1],
                    ];
                    let [g00, g10, g01, g11] = c_feet.map(|f| f.ground);
                    let sq = |east: i64, south: i64| east * east + south * south;
                    let cell_sq_max = sq(g10 - g00, g11 - g10).max(sq(g11 - g01, g01 - g00));
                    let cell_steep = cell_sq_max > WALK_LIMIT_SQ;
                    let origin = [low_x + (cell_x * 4) as i32, low_z + (cell_z * 4) as i32];
                    let has_house_or_road = cell_has_building_or_road(env, origin, audit);

                    for cell_y in 0..facets::CHUNK_CELLS {
                        let ci = cell_x + facets::CHUNK_CELLS * (cell_z + facets::CHUNK_CELLS * cell_y);
                        if mixed >> ci & 1 == 0 {
                            continue;
                        }
                        let corners = g.cell_depths(ci);
                        let y0 = i64::from(low_y + (cell_y * 4) as i32);
                        let y1 = y0 + i64::from(CELL);
                        let is_bored =
                            c_feet.iter().any(|f| f.depth(y0) < f.ground - y0 * Q || f.depth(y1) < f.ground - y1 * Q);

                        if is_bored {
                            let chunk = AuditChunk {
                                buildings: &buildings,
                                chunks,
                                adj_ground: &adj_ground,
                                blk,
                                low: [low_x, low_y, low_z],
                            };
                            audit_bored_cell(
                                env,
                                &chunk,
                                [cell_x * 4, cell_y * 4, cell_z * 4],
                                &c_feet,
                                &corners,
                                audit,
                            );
                            continue;
                        }
                        if has_house_or_road {
                            continue;
                        }

                        audit.total_cells += 1;
                        if cell_steep {
                            audit.steep_cells += 1;
                        } else {
                            audit.walkable_cells += 1;
                        }
                        for ly in 0..4 {
                            for lz in 0..4 {
                                for lx in 0..4 {
                                    if !voxel_straddles_surface(corners, lx, ly, lz) {
                                        continue;
                                    }
                                    let v = [cell_x * 4 + lx, cell_y * 4 + ly, cell_z * 4 + lz];
                                    let wv =
                                        VoxelPos::new(low_x + v[0] as i32, low_y + v[1] as i32, low_z + v[2] as i32);
                                    let id = cell_surface_voxel_block(env, chunks, &adj_ground, blk, v, wv, &corners);
                                    if id == AIR {
                                        continue;
                                    }
                                    if cell_steep {
                                        if id != env.wg.rock {
                                            audit.steep_violations += 1;
                                        }
                                    } else if id == env.wg.rock {
                                        audit.walkable_rock_violations += 1;
                                    } else if id != env.wg.surface {
                                        audit.walkable_speck_violations += 1;
                                    }
                                }
                            }
                        }
                        audit_dig_column(env, [origin[0] + 2, origin[1] + 2], cell_sq_max, audit);
                    }
                }
            }
        }
    }

    #[test]
    fn steep_and_walkable_cells_match_material_across_three_seeds() {
        let shared = base_shared();
        let table = base_blocks();
        let mut wg = shared.worldgen();
        wg.faceted = 1;
        let map = shared.map().expect("base content has a map");

        let seeds = [
            (1_618_033_988_749u64, -28..=-22, 263..=271),
            (42u64, -97..=-91, 365..=371),
            (77_777u64, 478..=484, 261..=267),
        ];
        let mut audit = BankAudit::default();
        for (seed, cxs, czs) in seeds {
            audit_seed_patch(&wg, &table, &map, seed, [cxs, czs], true, &mut audit);
        }

        // Also audit a 3x3 chunk patch over a populated village building on `TEST_SEED`.
        let house_squares = MapSquares::new(map.clone(), TEST_SEED);
        let house_sq = [-1, 0];
        house_squares.warm(house_sq);
        let (hcx, hcz) = house_squares
            .with_square(house_sq, |built| {
                let b = built.buildings.first().expect("village square [-1, 0] has a placed building");
                (
                    (b.placed.origin[0] + i32::from(b.placed.out_w) / 2).div_euclid(EDGE as i32),
                    (b.placed.origin[2] + i32::from(b.placed.out_d) / 2).div_euclid(EDGE as i32),
                )
            })
            .expect("house square warm");
        audit_seed_patch(
            &wg,
            &table,
            &map,
            TEST_SEED,
            [(hcx - 1)..=(hcx + 1), (hcz - 1)..=(hcz + 1)],
            false,
            &mut audit,
        );

        // Verify content-configured soil band (`soil_angle < rock_angle`) classifies intermediate slopes as subsoil.
        let mut banded = wg;
        banded.shape.soil_angle = 40;
        banded.shape.rock_angle = 50;
        let w = i64::from(CELL) * Q;
        assert_eq!(cell_slope_heights(&banded, [0, w / 3, 0, w / 3]), CellSlope::Grass);
        assert_eq!(cell_slope_heights(&banded, [0, w, 0, w]), CellSlope::Soil);
        assert_eq!(cell_slope_heights(&banded, [0, w * 3 / 2, 0, w * 3 / 2]), CellSlope::Rock);
        assert_eq!(cell_slope_heights(&wg, [0, w, 0, w]), CellSlope::Grass, "equal angles disable soil band");

        assert!(audit.total_cells >= 1000, "expected >= 1000 cells, got {}", audit.total_cells);
        assert!(audit.steep_cells > 50, "expected steep cells across 3 seeds, got {}", audit.steep_cells);
        assert!(audit.walkable_cells > 500, "expected walkable cells across 3 seeds, got {}", audit.walkable_cells);
        assert!(audit.road_voxels_checked > 0, "expected road voxels checked");
        assert!(audit.house_voxels_checked > 0, "expected house voxels checked");
        assert!(audit.tunnel_wall_checked > 0, "expected tunnel wall voxels checked");
        assert!(audit.tunnel_roof_checked > 0, "expected tunnel roof voxels checked");
        assert_eq!(audit.steep_violations, 0, "steep cells must not show grass or soil");
        assert_eq!(audit.walkable_rock_violations, 0, "walkable cells must not show rock");
        assert_eq!(audit.walkable_speck_violations, 0, "walkable cells must not show soil specks");
        assert_eq!(audit.tunnel_non_rock, 0, "tunnel bore walls and roof must stay rock");
        assert!(audit.gentle_dig_checked > 0 && audit.gentle_dig_failed == 0, "gentle dig must find grass->soil->rock");
        assert!(
            audit.steep_dig_checked > 0 && audit.steep_dig_failed == 0,
            "steep dig must find rock all the way down"
        );
    }

    #[test]
    fn cell_surface_block_reuses_cell_corners_and_matches_column_feet() {
        let shared = base_shared();
        let mut wg = shared.worldgen();
        wg.faceted = 1;
        wg.shape.soil_angle = 35;
        wg.shape.rock_angle = 50;
        let map = shared.map().expect("base content has a map");
        let squares = MapSquares::new(map.clone(), TEST_SEED);
        let sq = MapSquares::square_of_voxel(-420, 4259);
        squares.warm(sq);
        let reference = |built: &BuiltSquare, v: VoxelPos| -> MorkBlockId {
            if let Some(road) = built.list.tread(&map, i64::from(v.x), i64::from(v.z))
                && ((i64::from(v.y) + 1) * Q - road.height).abs() <= TREAD_SPREAD * Q
            {
                return map.roads[road.kind].surface;
            }
            let (feet, _, _) = column_feet(&map, &built.list, TEST_SEED, v.x, v.z);
            if feet_bore_cut(&feet, v.y) {
                return wg.rock;
            }
            match cell_slope(&wg, &feet) {
                CellSlope::Grass => wg.surface,
                CellSlope::Soil => wg.subsoil,
                CellSlope::Rock => wg.rock,
            }
        };
        let (mut fast_path_cells, mut bore_cells, mut road_cells) = (0usize, 0usize, 0usize);
        squares
            .with_square(sq, |built| {
                for cz in 263..=271 {
                    for cx in -28..=-22 {
                        let feet = chunk_feet(&map, built, TEST_SEED, ChunkPos::new(cx, 0, cz));
                        let (low_x, low_z) = (cx * EDGE as i32, cz * EDGE as i32);
                        for cell_z in 0..facets::CHUNK_CELLS {
                            for cell_x in 0..facets::CHUNK_CELLS {
                                let f00 = cell_x + facets::NODES_A_SIDE * cell_z;
                                let c_feet = [
                                    feet[f00],
                                    feet[f00 + 1],
                                    feet[f00 + facets::NODES_A_SIDE],
                                    feet[f00 + facets::NODES_A_SIDE + 1],
                                ];
                                let wx = low_x + (cell_x * 4 + 1) as i32;
                                let wz = low_z + (cell_z * 4 + 1) as i32;
                                let gy = c_feet[0].ground.div_euclid(Q) as i32;
                                let near_bore = built.list.cell_near_bore(i64::from(wx), i64::from(wz));
                                for dy in [-32, -16, -4, 0] {
                                    let wy = gy + dy;
                                    let y_low = wy.div_euclid(CELL) * CELL;
                                    let cell_d = cell_corners_from_feet(&c_feet, y_low);
                                    let v = VoxelPos::new(wx, wy, wz);
                                    assert_eq!(
                                        cell_surface_block(&wg, &map, built, TEST_SEED, v, &cell_d),
                                        reference(built, v),
                                        "mismatch at {v:?}"
                                    );
                                    if !near_bore {
                                        fast_path_cells += 1;
                                    } else if feet_bore_cut(&c_feet, wy) {
                                        bore_cells += 1;
                                    }
                                    if built.list.tread(&map, i64::from(wx), i64::from(wz)).is_some() {
                                        road_cells += 1;
                                    }
                                }
                                // Saturated corner falls back cleanly to `column_feet`.
                                let v = VoxelPos::new(wx, gy, wz);
                                let clamped = [i16::MAX, 0, 0, 0, 0, 0, 0, 0];
                                assert_eq!(
                                    cell_surface_block(&wg, &map, built, TEST_SEED, v, &clamped),
                                    reference(built, v)
                                );
                            }
                        }
                    }
                }
            })
            .expect("sq warm");
        assert!(
            fast_path_cells > 100 && bore_cells > 0 && road_cells > 0,
            "coverage fast={fast_path_cells} bore={bore_cells} road={road_cells}"
        );
    }

    fn verify_border_chunk_meshes(
        wg: &MorkWorldgen,
        table: &MorkBlockTable,
        map: &Map,
        built: &BuiltSquare,
        pos: ChunkPos,
        chunks: &BTreeMap<ChunkPos, (Box<Blocks>, ChunkGround)>,
        tops_map: &BTreeMap<(i32, i32), [i32; crate::world::coords::AREA]>,
    ) {
        use crate::world::coords::AREA;
        use crate::world::light::{LightVolume, NEIGHBOUR_COLUMNS, neighbour};
        use crate::world::mesh::Mesher;

        let mut col_tops = [[NO_TOP; AREA]; NEIGHBOUR_COLUMNS];
        for dz in -1i32..=1 {
            for dx in -1i32..=1 {
                col_tops[((dz + 1) * 3 + (dx + 1)) as usize] = tops_map[&(pos.x + dx, pos.z + dz)];
            }
        }
        let mut volume = LightVolume::new();
        volume.begin(pos, col_tops.each_ref());
        for dy in -1i32..=1 {
            for dz in -1i32..=1 {
                for dx in -1i32..=1 {
                    let np = ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz);
                    if let Some((nb, _)) = chunks.get(&np) {
                        volume.lay(neighbour(dx, dy, dz), nb.iter().map(|v| v.block()), table);
                    }
                }
            }
        }
        volume.flood(table);
        let adj = [
            chunks.get(&ChunkPos::new(pos.x - 1, pos.y, pos.z)).map(|(_, ag)| ag),
            chunks.get(&ChunkPos::new(pos.x + 1, pos.y, pos.z)).map(|(_, ag)| ag),
            chunks.get(&ChunkPos::new(pos.x, pos.y - 1, pos.z)).map(|(_, ag)| ag),
            chunks.get(&ChunkPos::new(pos.x, pos.y + 1, pos.z)).map(|(_, ag)| ag),
            chunks.get(&ChunkPos::new(pos.x, pos.y, pos.z - 1)).map(|(_, ag)| ag),
            chunks.get(&ChunkPos::new(pos.x, pos.y, pos.z + 1)).map(|(_, ag)| ag),
        ];
        let mut mesher = Mesher::new();
        let (mut fine, mut coarse) = (Vec::new(), Vec::new());
        let g = &chunks[&pos].1;
        mesher.mesh_faceted(&volume, g, adj, |v, d| cell_surface_block(wg, map, built, TEST_SEED, v, d), 0, &mut fine);
        mesher.mesh_faceted(
            &volume,
            g,
            adj,
            |v, d| cell_surface_block(wg, map, built, TEST_SEED, v, d),
            1,
            &mut coarse,
        );
        let fine_facets: Vec<_> = fine.iter().filter(|q| q.is_facet()).map(|q| q.block()).collect();
        let coarse_facets: Vec<_> = coarse.iter().filter(|q| q.is_facet()).map(|q| q.block()).collect();
        assert_eq!(fine_facets, coarse_facets, "fine and coarse facets agree at {pos:?}");
    }

    fn check_steep_border_cells(
        wg: &MorkWorldgen,
        map: &Map,
        built: &BuiltSquare,
        pos: ChunkPos,
        feet_here: &[Foot; 25],
        blk: &Blocks,
    ) -> bool {
        let low = pos.voxel(0);
        let mut has_steep = false;
        for cell_z in 0..facets::CHUNK_CELLS {
            for cell_x in 0..facets::CHUNK_CELLS {
                if cell_x != 0 && cell_x != 3 && cell_z != 0 && cell_z != 3 {
                    continue;
                }
                let f00 = cell_x + facets::NODES_A_SIDE * cell_z;
                let c_feet = [
                    feet_here[f00],
                    feet_here[f00 + 1],
                    feet_here[f00 + facets::NODES_A_SIDE],
                    feet_here[f00 + facets::NODES_A_SIDE + 1],
                ];
                if cell_slope(wg, &c_feet) != CellSlope::Rock {
                    continue;
                }
                has_steep = true;
                for ly in 0..EDGE {
                    for lz in 0..facets::CELL_VOXELS {
                        for lx in 0..facets::CELL_VOXELS {
                            let (vx, vz) = (cell_x * 4 + lx, cell_z * 4 + lz);
                            let v = VoxelPos::new(low.x + vx as i32, low.y + ly as i32, low.z + vz as i32);
                            let chunk_b = blk[local_index(vx, ly, vz)].block();
                            assert_eq!(chunk_b, map_block_at(wg, map, built, TEST_SEED, v));
                            if chunk_b != AIR && built.list.tread(map, i64::from(v.x), i64::from(v.z)).is_none() {
                                assert_eq!(chunk_b, wg.rock, "steep border voxel at {v:?} must be rock");
                            }
                        }
                    }
                }
            }
        }
        has_steep
    }

    #[test]
    fn adjacent_chunks_and_coarse_meshes_agree_on_steep_border() {
        use crate::world::coords::{AREA, column_index};
        use crate::world::light::ColumnTops;

        let (wg, table, squares) = base_squares();
        let map = squares.map();

        let sq = MapSquares::square_of_voxel(-420, 4259);
        squares.warm(sq);
        let mut steep_border_chunks_checked = 0usize;
        squares
            .with_square(sq, |built| {
                let mut chunks: BTreeMap<ChunkPos, (Box<Blocks>, ChunkGround)> = BTreeMap::new();
                let mut tops_map: BTreeMap<(i32, i32), ColumnTops> = BTreeMap::new();
                for cy in 3..=6 {
                    for cz in 264..=268 {
                        for cx in -28..=-23 {
                            let pos = ChunkPos::new(cx, cy, cz);
                            let mut blk = air();
                            let g = generate_map_chunk(&wg, &table, map, built, TEST_SEED, pos, &mut blk);
                            let entry = tops_map.entry((cx, cz)).or_insert([NO_TOP; AREA]);
                            for (i, &vox) in blk.iter().enumerate() {
                                if table.opaque(vox.block()) {
                                    let (lx, ly, lz) = local_xyz(i);
                                    let ci = column_index(lx, lz);
                                    entry[ci] = entry[ci].max(cy * EDGE as i32 + ly as i32);
                                }
                            }
                            chunks.insert(pos, (blk, g));
                        }
                    }
                }

                for cy in 4..=5 {
                    for cz in 265..=267 {
                        for cx in -27..=-24 {
                            let pos = ChunkPos::new(cx, cy, cz);
                            let feet_here = chunk_feet(map, built, TEST_SEED, pos);
                            let feet_east = chunk_feet(map, built, TEST_SEED, ChunkPos::new(cx + 1, cy, cz));
                            let feet_south = chunk_feet(map, built, TEST_SEED, ChunkPos::new(cx, cy, cz + 1));
                            for iz in 0..facets::NODES_A_SIDE {
                                assert_eq!(
                                    feet_here[(facets::NODES_A_SIDE - 1) + facets::NODES_A_SIDE * iz].ground,
                                    feet_east[facets::NODES_A_SIDE * iz].ground
                                );
                            }
                            for ix in 0..facets::NODES_A_SIDE {
                                assert_eq!(
                                    feet_here[ix + facets::NODES_A_SIDE * (facets::NODES_A_SIDE - 1)].ground,
                                    feet_south[ix].ground
                                );
                            }
                            if check_steep_border_cells(&wg, map, built, pos, &feet_here, &chunks[&pos].0) {
                                steep_border_chunks_checked += 1;
                                verify_border_chunk_meshes(&wg, &table, map, built, pos, &chunks, &tops_map);
                            }
                        }
                    }
                }
            })
            .expect("square warmed");
        assert!(steep_border_chunks_checked > 0, "expected steep border chunks");

        squares.warm([-1, 0]);
        squares.warm([0, 0]);
        for (sq_id, pos) in [([-1, 0], ChunkPos::new(-1, 0, 0)), ([0, 0], ChunkPos::new(0, 0, 0))] {
            squares
                .with_square(sq_id, |built| {
                    let mut blk = air();
                    generate_map_chunk(&wg, &table, map, built, TEST_SEED, pos, &mut blk);
                    let low = pos.voxel(0);
                    let border_x = if pos.x < 0 { EDGE - 1 } else { 0 };
                    for ly in 0..EDGE {
                        for lz in 0..EDGE {
                            let v = VoxelPos::new(low.x + border_x as i32, low.y + ly as i32, low.z + lz as i32);
                            assert_eq!(
                                blk[local_index(border_x, ly, lz)].block(),
                                map_block_at(&wg, map, built, TEST_SEED, v)
                            );
                        }
                    }
                })
                .expect("square warm");
        }
    }

    fn find_sample_settlement_squares(map: &Map, seed: u64) -> Vec<Square> {
        let kind_count = map.places.as_ref().map_or(0, |p| p.kinds.len());
        let mut by_kind: Vec<Option<Square>> = vec![None; kind_count];
        let mut list = Box::new(List::new());
        let mut builder = Box::new(Builder::new());
        let mut coords: Vec<Square> = (-4..=4).flat_map(|sz| (-4..=4).map(move |sx| [sx, sz])).collect();
        coords.sort_by_key(|&[sx, sz]| (sx * sx + sz * sz, sx, sz));
        for sq in coords {
            builder.build(map, seed, sq, &mut list);
            if let Some(place) = list.own_place().filter(|p| !p.crossroads)
                && let Some(kind) = place.kind
                && kind < kind_count
                && by_kind[kind].is_none()
            {
                by_kind[kind] = Some(sq);
                if by_kind.iter().all(Option::is_some) {
                    break;
                }
            }
        }
        let mut out: Vec<Square> = by_kind.into_iter().flatten().collect();
        if !out.contains(&[-1, 0]) {
            out.push([-1, 0]);
        }
        out
    }

    struct ChunkGroundMap(BTreeMap<ChunkPos, ChunkGround>);

    impl facets::Ground for ChunkGroundMap {
        fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
            self.0.get(&at)
        }
    }

    fn target_from_access(access: &EntranceAccess) -> DoorWalkTarget {
        let (opening_min, opening_max) = match access.outward {
            Dir::Pz | Dir::Nz => ([access.lat_min, access.wall], [access.lat_max, access.wall + 1]),
            Dir::Px | Dir::Nx => ([access.wall, access.lat_min], [access.wall + 1, access.lat_max]),
        };
        let outside_y = access.strip_walk_y[usize::from(access.strip_count) - 1];
        DoorWalkTarget {
            opening_min,
            opening_max,
            floor_y: access.floor_y,
            outward: access.outward,
            strip_count: i32::from(access.strip_count),
            outside_y,
        }
    }

    /// Fails if any placed building's outer door or gate cannot be walked both into and out of on
    /// real generated faceted chunks (`generate_map_chunk` + `facets::door_walkable`), if a chunk
    /// crossing a square boundary is read from the wrong square, if stepped sites disappear
    /// (removing steps or dropping sloped sites), or if a given-up plot goes uncounted.
    fn player_reach() -> facets::Reach {
        let shared = base_shared();
        let actors = shared.actors();
        facets::Reach::of(&actors.kinds[&actors.player].habitus, 30, facets::Limit::walk())
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn placed_building_outer_entrances_are_walkable_over_real_facets() {
        let shared = base_shared();
        let mut wg = shared.worldgen();
        wg.faceted = 1;
        let table = base_blocks();
        let map = shared.map().expect("base content has a map");
        let reach = player_reach();
        let mut cells = facets::Cells::new(facets::Limit::walk());
        let edge = EDGE as i32;

        let mut buildings_checked = 0usize;
        let mut entrances_checked = 0usize;
        let mut total_flat = 0usize;
        let mut total_one_step = 0usize;
        let mut total_two_steps = 0usize;
        let mut total_three_plus_steps = 0usize;
        let mut total_given_up = 0usize;
        let mut sabotage_sample: Option<(i64, u64, Square, BuiltBuilding, usize)> = None;

        for seed in [TEST_SEED, 42, 77_777] {
            let squares = MapSquares::new(map.clone(), seed);
            let sample_sqs = find_sample_settlement_squares(&map, seed);
            assert!(sample_sqs.len() >= 3, "seed {seed}: expected hamlet, village, and town squares");
            let mut cache = ChunkGroundMap(BTreeMap::new());
            let mut scratch = air();

            for sq in sample_sqs {
                squares.warm(sq);
                let (list, buildings) =
                    squares.with_square(sq, |built| (built.list, built.buildings.clone())).expect("warm");
                let (rebuilt, stats) = build_buildings_with_stats(&map, seed, &list, sq);
                assert_eq!(rebuilt.len(), buildings.len(), "deterministic rebuild count in {sq:?}");
                assert_eq!(
                    stats.plots_tried,
                    buildings.len() + stats.given_up,
                    "every attempted plot is either placed or counted as given up ({sq:?})"
                );
                assert_eq!(
                    stats.flat + stats.one_step + stats.two_steps + stats.three_plus_steps,
                    buildings.len(),
                    "step buckets partition placed buildings ({sq:?})"
                );
                total_flat += stats.flat;
                total_one_step += stats.one_step;
                total_two_steps += stats.two_steps;
                total_three_plus_steps += stats.three_plus_steps;
                total_given_up += stats.given_up;

                for b in &buildings {
                    buildings_checked += 1;
                    assert!(!b.accesses.is_empty(), "every placed building has at least one exterior entrance");
                    for (acc_idx, access) in b.accesses.iter().enumerate() {
                        if access.strip_count >= 3 {
                            let (sx, sz) =
                                strip_voxel(access.outward, access.wall, 3, (access.lat_min + access.lat_max) / 2);
                            let (c_feet, lx, lz) = column_feet(&map, &list, seed, sx, sz);
                            let (_, g8) = column_surface_bounds(&c_feet, lx, lz);
                            let jump_q = (g8.div_euclid(8) - i64::from(access.floor_y) * Q).abs();
                            if jump_q > Q + Q / 4 && sabotage_sample.as_ref().is_none_or(|best| jump_q > best.0) {
                                sabotage_sample = Some((jump_q, seed, sq, b.clone(), acc_idx));
                            }
                        }
                        let target = target_from_access(access);
                        let (dx, dz) = target.outward.delta();
                        let reach_out = target.strip_count + 3;
                        let x0 = target.opening_min[0]
                            .min(target.opening_min[0] + dx * reach_out)
                            .min(target.opening_min[0] - dx * 2)
                            - 6;
                        let x1 = (target.opening_max[0] - 1)
                            .max(target.opening_max[0] - 1 + dx * reach_out)
                            .max(target.opening_max[0] - 1 - dx * 2)
                            + 6;
                        let z0 = target.opening_min[1]
                            .min(target.opening_min[1] + dz * reach_out)
                            .min(target.opening_min[1] - dz * 2)
                            - 6;
                        let z1 = (target.opening_max[1] - 1)
                            .max(target.opening_max[1] - 1 + dz * reach_out)
                            .max(target.opening_max[1] - 1 - dz * 2)
                            + 6;
                        let y0 = (target.floor_y.min(target.outside_y) - 6).max(MIN_Y);
                        let y1 = (target.floor_y.max(target.outside_y) + 10).min(MAX_Y - 1);
                        for cy in y0.div_euclid(edge)..=y1.div_euclid(edge) {
                            for cz in z0.div_euclid(edge)..=z1.div_euclid(edge) {
                                for cx in x0.div_euclid(edge)..=x1.div_euclid(edge) {
                                    let pos = ChunkPos::new(cx, cy, cz);
                                    if pos.in_world() && !cache.0.contains_key(&pos) {
                                        // Always generate each chunk from its own owning map square.
                                        let chunk_sq = MapSquares::square_of(pos);
                                        squares.warm(chunk_sq);
                                        let g = squares
                                            .with_square(chunk_sq, |owner| {
                                                generate_map_chunk(&wg, &table, &map, owner, seed, pos, &mut scratch)
                                            })
                                            .expect("chunk owning square warm");
                                        cache.0.insert(pos, g);
                                    }
                                }
                            }
                        }
                        assert!(
                            facets::door_walkable(&mut cells, &reach, &cache, &target),
                            "entrance {target:?} of building at {:?} in square {sq:?} (seed {seed}) failed walk",
                            b.placed.origin
                        );
                        entrances_checked += 1;
                    }
                }
            }
        }
        assert!(
            buildings_checked >= 150,
            "expected >= 150 placed buildings across seeds, got {buildings_checked} (flat={total_flat}, 1-step={total_one_step}, 2-step={total_two_steps}, 3+-step={total_three_plus_steps}, given_up={total_given_up})"
        );
        assert!(entrances_checked >= buildings_checked, "expected every building entrance checked");
        assert!(total_one_step > 0, "expected placed buildings standing on 1 step (got 0)");
        assert!(total_two_steps > 0, "expected placed buildings standing on 2 steps (got 0)");
        assert!(total_three_plus_steps > 0, "expected placed buildings standing on 3+ steps (got 0)");
        assert!(total_given_up > 0, "expected some unbuildable plots counted in given_up (got 0)");

        // Sabotage check 1 (real map): unconditionally strip steps off the steepest real-map
        // entrance whose unstepped jump exceeds 1.25 voxels — never skips itself.
        let (sab_jump, sab_seed, sab_sq, mut sab_building, sab_idx) = sabotage_sample
            .expect("sample must include a stepped entrance with unstepped jump > 1.25 voxels for sabotage check");
        sab_building.accesses[sab_idx].strip_count = 2;
        let sab_target = target_from_access(&sab_building.accesses[sab_idx]);
        let sab_squares = MapSquares::new(map.clone(), sab_seed);
        sab_squares.warm(sab_sq);
        let sab_list = sab_squares.with_square(sab_sq, |b| b.list).expect("warm");
        let sab_built = BuiltSquare { list: sab_list, buildings: vec![sab_building] };
        let mut sab_cache = ChunkGroundMap(BTreeMap::new());
        let mut scratch = air();
        let (dx, dz) = sab_target.outward.delta();
        let reach_out = sab_target.strip_count + 3;
        let x0 = sab_target.opening_min[0]
            .min(sab_target.opening_min[0] + dx * reach_out)
            .min(sab_target.opening_min[0] - dx * 2)
            - 6;
        let x1 = (sab_target.opening_max[0] - 1)
            .max(sab_target.opening_max[0] - 1 + dx * reach_out)
            .max(sab_target.opening_max[0] - 1 - dx * 2)
            + 6;
        let z0 = sab_target.opening_min[1]
            .min(sab_target.opening_min[1] + dz * reach_out)
            .min(sab_target.opening_min[1] - dz * 2)
            - 6;
        let z1 = (sab_target.opening_max[1] - 1)
            .max(sab_target.opening_max[1] - 1 + dz * reach_out)
            .max(sab_target.opening_max[1] - 1 - dz * 2)
            + 6;
        let y0 = (sab_target.floor_y.min(sab_target.outside_y) - 6).max(MIN_Y);
        let y1 = (sab_target.floor_y.max(sab_target.outside_y) + 10).min(MAX_Y - 1);
        for cy in y0.div_euclid(edge)..=y1.div_euclid(edge) {
            for cz in z0.div_euclid(edge)..=z1.div_euclid(edge) {
                for cx in x0.div_euclid(edge)..=x1.div_euclid(edge) {
                    let pos = ChunkPos::new(cx, cy, cz);
                    if !pos.in_world() {
                        continue;
                    }
                    let chunk_sq = MapSquares::square_of(pos);
                    let g = if chunk_sq == sab_sq {
                        generate_map_chunk(&wg, &table, &map, &sab_built, sab_seed, pos, &mut scratch)
                    } else {
                        sab_squares.warm(chunk_sq);
                        sab_squares
                            .with_square(chunk_sq, |owner| {
                                generate_map_chunk(&wg, &table, &map, owner, sab_seed, pos, &mut scratch)
                            })
                            .expect("neighbour square warm")
                    };
                    sab_cache.0.insert(pos, g);
                }
            }
        }
        assert!(
            !facets::door_walkable(&mut cells, &reach, &sab_cache, &sab_target),
            "removing steps from real-map stepped entrance (jump={sab_jump}) must fail real-facets walk"
        );

        // Sabotage check 2 (deterministic 1.0 m drop): a 2-voxel drop walks cleanly with 2 steps
        // and fails `door_walkable` when steps are removed (`strip_count = 2`).
        let plan_idx = (0..map.buildings.plan_count())
            .min_by_key(|&i| map.buildings.plans[i].base_w * map.buildings.plans[i].base_d)
            .expect("base content has at least one plan");
        let spec = map.buildings.pick_variant_facing(plan_idx, 3, Some(Dir::Pz));
        let origin = [32, 12, 32];
        let placed = map.buildings.place(&spec, origin);
        let e = &spec.entrances[0];
        let plan = &map.buildings.plans[plan_idx];
        let look = usize::from(spec.look_idx);
        let mut step_walk = [12; MAX_ENTRANCE_STRIPS];
        step_walk[2] = 11;
        step_walk[3] = 10;
        let stepped_access = EntranceAccess {
            outward: e.outward,
            wall: origin[2] + e.opening_min[1],
            lat_min: origin[0] + e.opening_min[0],
            lat_max: origin[0] + e.opening_max[0],
            floor_y: 12,
            strip_count: 4,
            strip_walk_y: step_walk,
            slab_block: plan.look_slab[look],
            foundation_block: plan.look_foundation[look],
            foundation_max_depth: plan.foundation_max_depth,
        };
        let build_flat_ground = |b: &BuiltBuilding| -> ChunkGroundMap {
            let mut map_chunks = BTreeMap::new();
            let feet = [Foot::unbored(10 * Q); 25];
            for cy in 0..=2 {
                for cz in 1..=4 {
                    for cx in 1..=4 {
                        let pos = ChunkPos::new(cx, cy, cz);
                        let low = pos.voxel(0);
                        let mut g = ChunkGround::new(nodes_from_feet(&feet, low.y));
                        if b.overlaps_chunk(pos) {
                            for ly in 0..EDGE {
                                for lz in 0..EDGE {
                                    for lx in 0..EDGE {
                                        let (wx, wy, wz) = (low.x + lx as i32, low.y + ly as i32, low.z + lz as i32);
                                        if let Some(blk) = b.sample_voxel(&map.buildings, wx, wy, wz, 10) {
                                            let vox = Voxel::new(blk, RampMode::Off).unwrap();
                                            if let Some(mark) = voxel_mark(vox, &table) {
                                                g.set_mark([lx, ly, lz], Some(mark));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        map_chunks.insert(pos, g);
                    }
                }
            }
            ChunkGroundMap(map_chunks)
        };
        let with_steps = BuiltBuilding::new(placed, AccessList::from_slice(&[stepped_access]));
        let g_with = build_flat_ground(&with_steps);
        assert!(
            facets::door_walkable(&mut cells, &reach, &g_with, &target_from_access(&stepped_access)),
            "1.0 m drop with 2 steps must walk cleanly"
        );
        let mut no_steps_access = stepped_access;
        no_steps_access.strip_count = 2;
        let without_steps = BuiltBuilding::new(placed, AccessList::from_slice(&[no_steps_access]));
        let g_without = build_flat_ground(&without_steps);
        assert!(
            !facets::door_walkable(&mut cells, &reach, &g_without, &target_from_access(&no_steps_access)),
            "1.0 m drop with steps removed must fail real-facets walk"
        );
    }

    /// Fails if landing/step clearance allows natural ground higher than 0.5 m (1 voxel) over the
    /// tread or a facet steeper than `Limit::walk()` inside the landing, steps, or 1-voxel margin.
    #[test]
    fn step_margin_rejects_high_or_steep_bank_beside_steps() {
        let walk_y = 20;
        let flat = [Foot::unbored(20 * Q); 4];
        assert!(step_margin_ground_clears(&flat, 1, 1, walk_y, MAX_FOUNDATION_DROP));

        // Natural ground rising by exactly 0.5 m (`+1` voxel) beside the tread is still allowed.
        let one_step_bank = [Foot::unbored(21 * Q); 4];
        assert!(step_margin_ground_clears(&one_step_bank, 1, 1, walk_y, MAX_FOUNDATION_DROP));

        // Natural ground standing > 0.5 m over the tread is refused even on a flat cell.
        let too_high_bank = [Foot::unbored(21 * Q + 1); 4];
        assert!(!step_margin_ground_clears(&too_high_bank, 1, 1, walk_y, MAX_FOUNDATION_DROP));

        // A steep (> 50 deg) bank beside the steps is refused even where below `walk_y + 1`.
        let steep_bank = [Foot::unbored(20 * Q), Foot::unbored(15 * Q), Foot::unbored(20 * Q), Foot::unbored(15 * Q)];
        assert!(cell_max_slope_sq(steep_bank.map(|f| f.ground)) > WALK_LIMIT_SQ);
        assert!(!step_margin_ground_clears(&steep_bank, 1, 1, walk_y, MAX_FOUNDATION_DROP));
    }

    /// Fails if chunk generation drops a second building overlapping the same 16x16x16 chunk
    /// (regression against single-building-per-chunk lookup).
    #[test]
    fn several_buildings_in_one_chunk_emit_every_voxel() {
        let (wg, table, squares) = base_squares();
        let map = squares.map();
        squares.warm([0, 0]);
        let list = squares.with_square([0, 0], |built| built.list).expect("warm");
        let plan_idx = (0..map.buildings.plan_count())
            .min_by_key(|&i| map.buildings.plans[i].base_w * map.buildings.plans[i].base_d)
            .expect("base content has at least one plan");
        let spec_a = map.buildings.pick_variant(plan_idx, 11, Some(0));
        let spec_b = map.buildings.pick_variant(plan_idx, 29, Some(2));

        // Place both buildings so each contributes >= 4 full columns inside chunk (2, 2, 2)
        // (voxels 32..48 on X, Y, Z) while staying horizontally disjoint by >= 4 voxels.
        let ax = (36 - i32::from(spec_a.out_w)) & !1;
        let bx = (ax + i32::from(spec_a.out_w) + 6) & !1;
        let b_a = BuiltBuilding::new(map.buildings.place(&spec_a, [ax, 34, 34]), AccessList::EMPTY);
        let b_b = BuiltBuilding::new(map.buildings.place(&spec_b, [bx, 34, 34]), AccessList::EMPTY);
        let shared_chunk = ChunkPos::new(2, 2, 2);
        assert!(b_a.overlaps_chunk(shared_chunk) && b_b.overlaps_chunk(shared_chunk));

        let built = BuiltSquare { list, buildings: vec![b_a.clone(), b_b.clone()] };
        let mut blocks = air();
        let ground = generate_map_chunk(&wg, &table, map, &built, TEST_SEED, shared_chunk, &mut blocks);
        let low = shared_chunk.voxel(0);
        let (mut seen_a, mut seen_b) = (0usize, 0usize);

        for idx in 0..blocks.len() {
            let (lx, ly, lz) = local_xyz(idx);
            let v = VoxelPos::new(low.x + lx as i32, low.y + ly as i32, low.z + lz as i32);
            let (feet, _, _) = column_feet(map, &built.list, TEST_SEED, v.x, v.z);
            let col_ground = cell_low_ground_y(&feet);
            let hit_a = b_a.sample_voxel(&map.buildings, v.x, v.y, v.z, col_ground);
            let hit_b = b_b.sample_voxel(&map.buildings, v.x, v.y, v.z, col_ground);
            if let Some(expected) = hit_a.or(hit_b) {
                assert_eq!(blocks[idx], Voxel::new(expected, RampMode::Off).unwrap(), "chunk voxel at {v:?}");
                assert_eq!(map_voxel_at(&wg, map, &built, TEST_SEED, v), blocks[idx], "map_voxel_at at {v:?}");
                assert_eq!(ground.mark([lx, ly, lz]), voxel_mark(blocks[idx], &table), "mark at {v:?}");
                if hit_a.is_some() {
                    seen_a += 1;
                }
                if hit_b.is_some() {
                    seen_b += 1;
                }
            }
        }
        assert!(seen_a > 50 && seen_b > 50, "expected voxels from both buildings in shared chunk: {seen_a}, {seen_b}");
    }

    /// Fails if a building's overhang, exterior landing, or steps spill past its owning map
    /// square `[sq_min..sq_max)` or if two placed buildings violate `BUILDING_GAP`.
    #[test]
    fn building_overhang_landing_and_steps_stay_inside_owning_square() {
        let (_, _, squares) = base_squares();
        let map = squares.map();
        let sample_sqs = find_sample_settlement_squares(map, TEST_SEED);
        let mut checked = 0usize;

        for sq in sample_sqs {
            let sq_min = [sq[0] * SQUARE, sq[1] * SQUARE];
            let sq_max = [sq_min[0] + SQUARE, sq_min[1] + SQUARE];
            squares.warm(sq);
            squares
                .with_square(sq, |built| {
                    for (i, b) in built.buildings.iter().enumerate() {
                        assert!(
                            i64::from(b.bounds_min[0]) >= sq_min[0]
                                && i64::from(b.bounds_max[0]) <= sq_max[0]
                                && i64::from(b.bounds_min[2]) >= sq_min[1]
                                && i64::from(b.bounds_max[2]) <= sq_max[1],
                            "building {:?} bounds {:?}..{:?} spill outside square {sq:?} ({sq_min:?}..{sq_max:?})",
                            b.placed.origin,
                            b.bounds_min,
                            b.bounds_max
                        );
                        for access in &b.accesses {
                            let (smin, smax) = access.strip_bounds_xz();
                            assert!(
                                i64::from(smin[0]) >= sq_min[0]
                                    && i64::from(smax[0]) <= sq_max[0]
                                    && i64::from(smin[1]) >= sq_min[1]
                                    && i64::from(smax[1]) <= sq_max[1],
                                "entrance strip {smin:?}..{smax:?} spills outside square {sq:?} ({sq_min:?}..{sq_max:?})"
                            );
                        }
                        for other in &built.buildings[i + 1..] {
                            assert!(
                                !b.overlaps_xz_padded(other, BUILDING_GAP),
                                "buildings {:?} and {:?} violate BUILDING_GAP={BUILDING_GAP}",
                                b.placed.origin,
                                other.placed.origin
                            );
                        }
                        checked += 1;
                    }
                })
                .expect("sample square warm");
        }
        assert!(checked >= 15, "expected at least 15 placed buildings checked");

        // Targeted square-edge guard with real exterior access: overhang, landing, and 2 m strip
        // spilling past `sq_max` are refused by `fits_square_and_world`, while pulling inside passes.
        let pitched_idx = (0..map.buildings.plan_count())
            .find(|&idx| {
                map.buildings.plans[idx].layouts.iter().any(|l| matches!(l.roof, super::super::buildings::CompiledRoof::Pitched { overhang, .. } if overhang > 0))
            })
            .expect("base content includes a pitched-roof plan with overhang");
        let spec = map.buildings.pick_variant_facing(pitched_idx, 7, Some(Dir::Px));
        assert!(spec.overhang > 0);
        let list = squares.with_square([-1, 0], |built| built.list).expect("warm");
        let ctx = PlacementCtx::new(map, TEST_SEED, &list, [0, 0]);
        let make_access = |origin: [i32; 3]| {
            let e = &spec.entrances[0];
            EntranceAccess {
                outward: e.outward,
                wall: origin[0] + e.opening_min[0],
                lat_min: origin[2] + e.opening_min[1],
                lat_max: origin[2] + e.opening_max[1],
                floor_y: origin[1],
                strip_count: 2,
                strip_walk_y: [origin[1]; MAX_ENTRANCE_STRIPS],
                slab_block: 1,
                foundation_block: 1,
                foundation_max_depth: 8,
            }
        };
        let spill_origin = [((SQUARE - i64::from(spec.out_w) - 4) as i32) & !1, 20, 64];
        let spill = BuiltBuilding::new(
            map.buildings.place(&spec, spill_origin),
            AccessList::from_slice(&[make_access(spill_origin)]),
        );
        assert!(!ctx.fits_square_and_world(&spill), "strip spilling past sq_max must be refused");

        let safe_x = ((SQUARE - i64::from(spec.out_w) - i64::from(spec.envelope_pad[1]) - 8) as i32) & !1;
        let safe_origin = [safe_x, 20, 64];
        let safe = BuiltBuilding::new(
            map.buildings.place(&spec, safe_origin),
            AccessList::from_slice(&[make_access(safe_origin)]),
        );
        assert!(ctx.fits_square_and_world(&safe), "building and strip tucked inside square must fit");
    }

    /// Fails if a lone hut standing 6 voxels from its owning square edge with an outward-facing
    /// door ever queries `List::foot` outside `[sq_min..=sq_max]` or is accepted with a spilling
    /// landing/strip.
    #[test]
    fn lone_hut_at_square_edge_is_refused_without_leaving_square() {
        let (_, _, squares) = base_squares();
        let map = squares.map();
        squares.warm([0, 0]);
        let list = squares.with_square([0, 0], |built| built.list).expect("warm");
        let hut_idx =
            map.lone.as_ref().and_then(|l| l.plans.first().copied()).expect("base content has at least one lone plan");
        let spec = map.buildings.pick_variant_facing(hut_idx, 13, Some(Dir::Px));
        let mut ctx = PlacementCtx::new(map, TEST_SEED, &list, [0, 0]);
        let wz = 128;
        let sample_y = nearest_even_floor(ctx.ground_q(SQUARE as i32 - 16, wz)) as i32;

        // Wall 6 voxels and 4 voxels from `sq_max[0]`: landing + 2 m strip / 1-node ring reach
        // past `sq_max[0]`, so placement must refuse cleanly without panicking in `List::foot_with`.
        for wall_gap in [6_i32, 4_i32] {
            let ox = (SQUARE as i32 - i32::from(spec.out_w) - wall_gap) & !1;
            assert!(
                ctx.try_place_candidate(&[], &spec, [ox, sample_y, wz]).is_none(),
                "lone hut {wall_gap} voxels from square edge must be refused cleanly"
            );
        }
    }

    /// Fails if footprint level judging misses a ridge or hollow between the four corners and
    /// centre, misses a height violation in the 1-node lattice ring around the footprint, or
    /// accepts a drop exceeding the plan's foundation limit (capped at 2.5 m).
    #[test]
    fn footprint_level_rejects_mid_wall_ridge_and_hollow() {
        let (ox, oz, out_w, out_d, oy) = (16, 16, 16, 12, 20);
        assert!(check_footprint_nodes(ox, oz, out_w, out_d, oy, MAX_FOUNDATION_DROP, |_, _| {
            Some(Foot::unbored(i64::from(oy) * Q))
        }));

        // Mid-wall ridge: four corners and centre stay flat, one mid-wall node exceeds +1.0 m.
        assert!(!check_footprint_nodes(ox, oz, out_w, out_d, oy, MAX_FOUNDATION_DROP, |nx, nz| {
            let g = if (nx, nz) == (24, 16) { (i64::from(oy) + OVER_FLOOR) * Q + 1 } else { i64::from(oy) * Q };
            Some(Foot::unbored(g))
        }));

        // Mid-wall hollow: four corners and centre stay flat, one mid-wall node drops past -2.0 m.
        assert!(!check_footprint_nodes(ox, oz, out_w, out_d, oy, MAX_FOUNDATION_DROP, |nx, nz| {
            let g = if (nx, nz) == (24, 28) { (i64::from(oy) - UNDER_FLOOR) * Q - 1 } else { i64::from(oy) * Q };
            Some(Foot::unbored(g))
        }));

        // 1-node ring around footprint: all inner nodes flat, one ring node outside wall fails.
        assert!(!check_footprint_nodes(ox, oz, out_w, out_d, oy, MAX_FOUNDATION_DROP, |nx, nz| {
            let g = if (nx, nz) == (12, 24) { (i64::from(oy) + OVER_FLOOR + 1) * Q } else { i64::from(oy) * Q };
            Some(Foot::unbored(g))
        }));
        assert!(!check_footprint_nodes(ox, oz, out_w, out_d, oy, MAX_FOUNDATION_DROP, |nx, nz| {
            let g = if (nx, nz) == (36, 20) { (i64::from(oy) - UNDER_FLOOR - 1) * Q } else { i64::from(oy) * Q };
            Some(Foot::unbored(g))
        }));

        // Plan with shallower foundation cap (3 voxels): a 4-voxel drop passes UNDER_FLOOR but is refused.
        assert!(!check_footprint_nodes(ox, oz, out_w, out_d, oy, 3, |nx, nz| {
            let g = if (nx, nz) == (20, 20) { (i64::from(oy) - 4) * Q } else { i64::from(oy) * Q };
            Some(Foot::unbored(g))
        }));
    }

    /// Fails if foundation depth stops above the lowest node of a 2 m cell on a planar slope or
    /// hollow (leaving open air beneath any wall or step), or if a drop needing more than 2.5 m
    /// is accepted.
    #[test]
    fn foundation_reaches_lowest_cell_node_on_slope_and_hollow_with_no_air() {
        let (_, _, squares) = base_squares();
        let map = squares.map();
        let plan_idx = (0..map.buildings.plan_count())
            .min_by_key(|&i| map.buildings.plans[i].base_w * map.buildings.plans[i].base_d)
            .expect("base content has at least one plan");
        let spec = map.buildings.pick_variant(plan_idx, 5, Some(0));
        let oy = 12;
        let placed = map.buildings.place(&spec, [0, oy, 0]);
        let access = EntranceAccess {
            outward: Dir::Pz,
            wall: 0,
            lat_min: 0,
            lat_max: 2,
            floor_y: oy,
            strip_count: 2,
            strip_walk_y: [oy; MAX_ENTRANCE_STRIPS],
            slab_block: 1,
            foundation_block: 2,
            foundation_max_depth: 8,
        };

        let assert_no_air_under = |label: &str, feet: [Foot; 4]| {
            let col_low = cell_low_ground_y(&feet);
            // Every voxel from `col_low` up to `oy - 1` must be filled by the building wall/slab
            // foundation AND by entrance access foundation.
            for wy in col_low..oy {
                let b = map.buildings.sample_voxel(&placed, 0, wy, 0, col_low);
                assert!(b.is_some_and(|id| id != AIR), "{label}: open air under wall at wy={wy} (low={col_low})");
                let a = access.sample(0, wy, 1, col_low);
                assert!(a.is_some_and(|id| id != AIR), "{label}: open air under landing at wy={wy} (low={col_low})");
            }
            // The natural voxel row immediately below `col_low` (`wy = col_low - 1`) must be 100%
            // solid across every `(lx, lz)` column of the 2 m cell.
            let below_y = col_low - 1;
            let y_low = below_y.div_euclid(CELL) * CELL;
            let ly = below_y.rem_euclid(CELL) as usize;
            let corners = cell_corners_from_feet(&feet, y_low);
            for lz in 0..facets::CELL_VOXELS {
                for lx in 0..facets::CELL_VOXELS {
                    assert!(
                        cell_filled(corners, [lx, ly, lz]),
                        "{label}: natural voxel below foundation at ({lx},{below_y},{lz}) is not solid"
                    );
                }
            }
        };

        // Case A: planar slope crossing integer voxel 10 inside cell `[0..4]` — bilinear centre at
        // `(0, 1)` is 10 while the downhill edge is 9.31 (`cell_low_ground_y == 9`).
        let slope_feet = [
            Foot::unbored(10 * Q + 200),
            Foot::unbored(10 * Q + 200),
            Foot::unbored(9 * Q + 80),
            Foot::unbored(9 * Q + 80),
        ];
        assert_eq!(column_ground_y(&slope_feet, 0, 1), 10);
        assert_eq!(cell_low_ground_y(&slope_feet), 9);
        assert_no_air_under("planar slope", slope_feet);

        // Case B: hollow under one corner dipping 2.0 m (`4` voxels) below floor `oy = 12`.
        let hollow_feet = [Foot::unbored(12 * Q), Foot::unbored(12 * Q), Foot::unbored(12 * Q), Foot::unbored(8 * Q)];
        assert_eq!(cell_low_ground_y(&hollow_feet), 8);
        assert_no_air_under("hollow", hollow_feet);

        // Case C: hollow dipping past 2.5 m (`col_low = 6 < 12 - 5 = 7`) must be refused.
        assert!(!check_footprint_nodes(0, 0, 8, 8, oy, MAX_FOUNDATION_DROP, |nx, nz| {
            let g = if (nx, nz) == (4, 4) { 6 * Q + 200 } else { i64::from(oy) * Q };
            Some(Foot::unbored(g))
        }));
    }

    /// Fails if rotating or mirroring a two-door plan swaps which entrance is chosen as the front
    /// door, which would orient one door toward the road while setting floor height from another.
    #[test]
    fn front_entrance_is_invariant_across_turns_and_mirrors() {
        let (_, _, squares) = base_squares();
        let map = squares.map();
        let two_door_plan = (0..map.buildings.plan_count())
            .find(|&idx| {
                let s = map.buildings.build_variant(idx, 0, 0, &[], false, 0);
                s.entrances.len() >= 2
                    && s.entrances.iter().skip(1).any(|e| e.outward == s.entrances[0].outward.opposite())
            })
            .expect("base content includes a plan with opposite exterior doors");

        let (mut saw_unmirrored, mut saw_mirrored) = (false, false);
        for seed in 0..64u64 {
            let probe = map.buildings.pick_variant_facing(two_door_plan, seed, Some(Dir::Pz));
            if probe.mirror_x {
                saw_mirrored = true;
            } else {
                saw_unmirrored = true;
            }
            for want in [Dir::Pz, Dir::Px, Dir::Nz, Dir::Nx] {
                let spec = map.buildings.pick_variant_facing(two_door_plan, seed, Some(want));
                assert_eq!(
                    spec.front_outward, want,
                    "seed={seed} mirror={} want={want:?}: front_outward must face requested road dir",
                    spec.mirror_x
                );
                assert_eq!(
                    spec.entrances[0].outward, want,
                    "seed={seed} mirror={} want={want:?}: entrances[0] must face requested road dir",
                    spec.mirror_x
                );
                let fb = [i32::from(spec.front_before[0]), i32::from(spec.front_before[1])];
                let e = &spec.entrances[0];
                let mid_x = (e.opening_min[0] + e.opening_max[0]) / 2;
                let mid_z = (e.opening_min[1] + e.opening_max[1]) / 2;
                let (dx, dz) = want.delta();
                let proj = dx * (fb[0] - mid_x) + dz * (fb[1] - mid_z);
                assert!(proj > 0, "front_before {fb:?} must sit outside entrances[0] along {want:?}");
            }
            if saw_mirrored && saw_unmirrored {
                break;
            }
        }
        assert!(saw_unmirrored && saw_mirrored, "expected both mirrored and unmirrored seeds tested");
    }

    /// Fails if `generate_map_chunk`, `map_voxel_at`, `map_block_at`, and `map_column_top`
    /// disagree on any voxel of a sloped building (roof overhang, interior air, slab, sloped
    /// foundation, landing, steps, or untouched earth below).
    #[test]
    fn chunk_voxel_block_and_column_top_agree_on_sloped_building() {
        let (wg, table, squares) = base_squares();
        let map = squares.map();
        let sample_sqs = find_sample_settlement_squares(map, TEST_SEED);
        let mut chosen: Option<(Square, BuiltBuilding)> = None;

        for sq in sample_sqs {
            squares.warm(sq);
            squares
                .with_square(sq, |built| {
                    for b in &built.buildings {
                        let mut min_g = i32::MAX;
                        let mut max_g = i32::MIN;
                        for wz in (b.bounds_min[2]..b.bounds_max[2]).step_by(2) {
                            for wx in (b.bounds_min[0]..b.bounds_max[0]).step_by(2) {
                                let (feet, lx, lz) = column_feet(map, &built.list, TEST_SEED, wx, wz);
                                let g = column_ground_y(&feet, lx, lz) as i32;
                                min_g = min_g.min(g);
                                max_g = max_g.max(g);
                            }
                        }
                        if max_g > min_g && b.accesses.iter().any(|a| a.strip_count > 2) && chosen.is_none() {
                            chosen = Some((sq, b.clone()));
                        }
                    }
                })
                .expect("sample square warm");
            if chosen.is_some() {
                break;
            }
        }
        let (sq, b) = chosen.expect("expected at least one placed building standing on sloped natural ground");
        let edge = EDGE as i32;
        let cx0 = b.bounds_min[0].div_euclid(edge);
        let cx1 = (b.bounds_max[0] - 1).div_euclid(edge);
        let cy0 = (b.bounds_min[1] - 2).max(MIN_Y).div_euclid(edge);
        let cy1 = (b.bounds_max[1] + 1).min(MAX_Y - 1).div_euclid(edge);
        let cz0 = b.bounds_min[2].div_euclid(edge);
        let cz1 = (b.bounds_max[2] - 1).div_euclid(edge);

        squares
            .with_square(sq, |built| {
                let mut chunks: BTreeMap<ChunkPos, Box<Blocks>> = BTreeMap::new();
                for cy in cy0..=cy1 {
                    for cz in cz0..=cz1 {
                        for cx in cx0..=cx1 {
                            let pos = ChunkPos::new(cx, cy, cz);
                            let mut blk = air();
                            let ground = generate_map_chunk(&wg, &table, map, built, TEST_SEED, pos, &mut blk);
                            let low = pos.voxel(0);
                            for idx in 0..blk.len() {
                                let (lx, ly, lz) = local_xyz(idx);
                                let v = VoxelPos::new(low.x + lx as i32, low.y + ly as i32, low.z + lz as i32);
                                assert_eq!(
                                    map_voxel_at(&wg, map, built, TEST_SEED, v),
                                    blk[idx],
                                    "map_voxel_at disagrees with generate_map_chunk at {v:?}"
                                );
                                assert_eq!(
                                    map_block_at(&wg, map, built, TEST_SEED, v),
                                    blk[idx].block(),
                                    "map_block_at disagrees at {v:?}"
                                );
                                assert_eq!(
                                    ground.mark([lx, ly, lz]),
                                    voxel_mark(blk[idx], &table),
                                    "mark disagrees at {v:?}"
                                );
                            }
                            chunks.insert(pos, blk);
                        }
                    }
                }
                for wz in b.bounds_min[2]..b.bounds_max[2] {
                    for wx in b.bounds_min[0]..b.bounds_max[0] {
                        let col_top = map_column_top(&wg, map, built, TEST_SEED, wx, wz, |id| table.opaque(id));
                        let mut expected_top = NO_TOP;
                        for wy in ((cy0 * edge)..((cy1 + 1) * edge)).rev() {
                            let v = VoxelPos::new(wx, wy, wz);
                            let block = chunks[&v.chunk()][v.index()].block();
                            if table.opaque(block) {
                                expected_top = wy;
                                break;
                            }
                        }
                        if expected_top != NO_TOP {
                            assert_eq!(col_top, expected_top, "map_column_top disagrees at ({wx}, {wz})");
                        }
                    }
                }
            })
            .expect("chosen square warm");
    }

    /// Fails if any placed building has an odd origin coordinate or any pitched-roof building has
    /// an odd lowest roof course height (`origin[1] + top_y`), which would misalign future slanted
    /// roofs against 1 m coarse slope cells.
    #[test]
    fn placed_pitched_buildings_have_even_origin_and_even_lowest_roof_course() {
        use super::super::buildings::CompiledRoof;

        let (_, _, squares) = base_squares();
        let map = squares.map();
        let sample_sqs = find_sample_settlement_squares(map, TEST_SEED);
        let mut total = 0usize;
        let mut pitched_placed = 0usize;

        for sq in sample_sqs {
            squares.warm(sq);
            squares
                .with_square(sq, |built| {
                    for b in &built.buildings {
                        let [ox, oy, oz] = b.placed.origin;
                        assert!(
                            ox % 2 == 0 && oy % 2 == 0 && oz % 2 == 0,
                            "placed building origin must be even on every axis, got {:?} in {sq:?}",
                            b.placed.origin
                        );
                        let plan = &map.buildings.plans[usize::from(b.placed.plan_idx)];
                        let layout = &plan.layouts[usize::from(b.placed.layout_idx)];
                        if matches!(layout.roof, CompiledRoof::Pitched { .. }) {
                            assert!(
                                b.placed.lowest_roof_world_y() % 2 == 0,
                                "pitched building lowest roof course must be even, got {}",
                                b.placed.lowest_roof_world_y()
                            );
                            pitched_placed += 1;
                        }
                        total += 1;
                    }
                })
                .expect("sample square warm");
        }
        assert!(total >= 15, "expected placed buildings across sample squares, got {total}");
        assert!(pitched_placed > 0, "expected pitched-roof buildings placed across sample squares");

        // Also sweep every pitched plan x layout x turn against `nearest_even_floor`.
        let mut swept = 0usize;
        for (plan_idx, plan) in map.buildings.plans.iter().enumerate() {
            for (layout_idx, layout) in plan.layouts.iter().enumerate() {
                if !matches!(layout.roof, CompiledRoof::Pitched { .. }) {
                    continue;
                }
                for turn in 0..4u8 {
                    let spec = map.buildings.build_variant(plan_idx, layout_idx, 0, &[], false, turn);
                    for g_q in [-512, -129, 0, 127, 256, 385, 1024] {
                        let oy = nearest_even_floor(g_q) as i32;
                        let pb = map.buildings.place(&spec, [0, oy, 0]);
                        assert_eq!(pb.lowest_roof_world_y() % 2, 0);
                        swept += 1;
                    }
                }
            }
        }
        assert!(swept > 0, "expected pitched layouts swept");
    }

    fn count_wall_blocks(
        lib: &CompiledLibrary,
        placed: &PlacedBuilding,
        side: Dir,
        dy: i32,
        target: MorkBlockId,
    ) -> usize {
        let [ox, oy, oz] = placed.origin;
        let w = i32::from(placed.out_w);
        let d = i32::from(placed.out_d);
        let wy = oy + dy;
        let mut hits = 0_usize;
        match side {
            Dir::Nz | Dir::Pz => {
                let wz = if side == Dir::Nz { oz } else { oz + d - 1 };
                for wx in ox..(ox + w) {
                    if lib.sample_voxel(placed, wx, wy, wz, oy - 1) == Some(target) {
                        hits += 1;
                    }
                }
            }
            Dir::Nx | Dir::Px => {
                let wx = if side == Dir::Nx { ox } else { ox + w - 1 };
                for wz in oz..(oz + d) {
                    if lib.sample_voxel(placed, wx, wy, wz, oy - 1) == Some(target) {
                        hits += 1;
                    }
                }
            }
        }
        hits
    }

    fn check_settlement_road_facing(
        shared: &crate::content::SharedContent,
        map: &Map,
        built: &BuiltSquare,
        sq: Square,
        target: (&str, usize),
        glass_id: MorkBlockId,
    ) {
        let (label, kind) = target;
        let place = built.list.own_place().expect("settlement square has own_place");
        let cfg = map
            .places
            .as_ref()
            .and_then(|p| p.kinds.get(kind))
            .and_then(|k| k.buildings.as_ref())
            .expect("settlement kind has buildings config");
        let mut settle_ctx = PlacementCtx::new(map, TEST_SEED, &built.list, sq);
        let mut settle_only = Vec::new();
        settle_ctx.place_settlement(
            &mut settle_only,
            [place.at[0] as i32, place.at[1] as i32],
            place.level_radius as i32,
            cfg,
        );
        assert_eq!(&built.buildings[..settle_only.len()], settle_only.as_slice());

        let road_search = WIDEST + cfg.main_road_reach.max(cfg.plot_step * 2);
        let mut near_road = 0_usize;
        let mut facing_road = 0_usize;
        let mut shops_checked = 0_usize;

        for b in &settle_only {
            let cx = b.placed.origin[0] + i32::from(b.placed.out_w) / 2;
            let cz = b.placed.origin[2] + i32::from(b.placed.out_d) / 2;
            let Some(want) = settle_ctx.road_facing_at(cx, cz, road_search, cfg.plot_step) else {
                continue;
            };
            near_road += 1;
            let plan_name = map.buildings.plan_name(usize::from(b.placed.plan_idx)).expect("placed plan name");
            let raw_plan = &shared.buildings().plans[plan_name];
            let actual = map.buildings.front_outward(&b.placed);
            assert_eq!(actual, raw_plan.front.transform(b.placed.mirror_x, b.placed.turn));
            assert_eq!(
                b.accesses[0].outward, actual,
                "{label} {sq:?} {plan_name} {:?}: front steps must lie on front {actual:?}",
                b.placed.origin
            );
            assert_eq!(
                actual, want,
                "{label} {sq:?} {plan_name} {:?}: front {actual:?} does not face road {want:?}",
                b.placed.origin
            );
            facing_road += 1;

            if plan_name == "mork.deadvox:shop" {
                let front_glass = count_wall_blocks(&map.buildings, &b.placed, actual, 2, glass_id);
                let back_glass = count_wall_blocks(&map.buildings, &b.placed, actual.opposite(), 2, glass_id);
                assert!(
                    front_glass > back_glass,
                    "{label} {sq:?} shop {:?}: front wall ({front_glass} glass) must be glazed shopfront, not back wall ({back_glass} glass)",
                    b.placed.origin
                );
                shops_checked += 1;
            }
        }

        println!(
            "road-facing {label} {sq:?}: placed={} near_road={near_road} facing_road={facing_road} shops_checked={shops_checked} road_turned_did_not_fit={} given_up={}",
            settle_only.len(),
            settle_ctx.stats.road_given_up,
            settle_ctx.stats.given_up
        );
        assert!(near_road > 0, "{label} {sq:?}: expected buildings within road reach");
        assert!(shops_checked > 0, "{label} {sq:?}: expected road-facing shops");
    }

    /// Real-content check on the first village and first town near spawn: every settlement
    /// building within road reach turns its declared front (and front door steps; glazed
    /// shopfront for shops) toward that road, printing how many turned plots did not fit.
    #[test]
    fn settlement_buildings_within_road_reach_face_the_road() {
        let shared = base_shared();
        let map = shared.map().expect("base content has a map");
        let glass_id = shared.blocks().id("mork.structures:glass").expect("base content has glass");
        let place_names =
            shared.worldgen.map.as_ref().and_then(|m| m.places.as_ref()).expect("base content has places");
        let village_kind = place_names.keys().position(|k| k.ends_with(":village")).expect("village place kind");
        let town_kind = place_names.keys().position(|k| k.ends_with(":town")).expect("town place kind");

        let spawn = [-692_i64, 316_i64];
        let mut builder = Box::new(Builder::new());
        let mut list = Box::new(List::new());
        let mut nearest = [None::<(i64, Square)>; 2];
        for sz in -4..=4 {
            for sx in -4..=4 {
                let sq = [sx, sz];
                builder.build(&map, TEST_SEED, sq, &mut list);
                if let Some(place) = list.own_place().filter(|p| !p.crossroads) {
                    for (slot, target_kind) in [village_kind, town_kind].into_iter().enumerate() {
                        if place.kind == Some(target_kind) {
                            let d2 = (place.at[0] - spawn[0]).pow(2) + (place.at[1] - spawn[1]).pow(2);
                            if nearest[slot].is_none_or(|(best, _)| d2 < best) {
                                nearest[slot] = Some((d2, sq));
                            }
                        }
                    }
                }
            }
        }

        let squares = MapSquares::new(map, TEST_SEED);
        let map = squares.map();
        for (slot, (label, kind)) in [("village", village_kind), ("town", town_kind)].into_iter().enumerate() {
            let (_, sq) = nearest[slot].expect("expected nearest settlement within [-4..=4]^2");
            squares.warm(sq);
            squares
                .with_square(sq, |built| {
                    check_settlement_road_facing(&shared, map, built, sq, (label, kind), glass_id);
                })
                .expect("settlement square warm");
        }
    }
}
