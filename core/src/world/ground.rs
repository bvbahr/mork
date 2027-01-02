//! Map-driven faceted ground: squares on demand, corner depths, voxel mark decoding, shared
//! sliver ownership, and chunk/column generation from `world::map`.
//!
//! All arithmetic here is integer-only (`D-276Z5EFVMZJ73CIW`) and every square is made off the
//! simulation and render/API threads, into a slot of a table ([`SquareSlots::make`]).

use super::block::{AIR, MorkBlockId, MorkBlockTable};
use super::buildings::{
    Area, CompiledLibrary, ExteriorEntrance, MAX_EXTERIOR_ENTRANCES, PORCH_DEPTH, PlacedBuilding, VariantSpec,
};
use super::chunk::Blocks;
use super::coords::{ChunkPos, EDGE, MAX_Y, MIN_Y, SHIFT, VoxelPos, local_index, local_xyz};
use super::lent::{Filling, Lent};
use super::light::NO_TOP;
use super::map::{
    Foot, LONE_SPOTS, Layers, List, LoneSpot, MAX_PLACE_PLOTS, Map, OnRoad, PastRoads, PlaceBuildings, PlaceSpot, Q,
    SQUARE, Square, nearest_even_floor, place_plot_count,
};
use super::shape::SolidShape;
use super::square_tally::{self, Refused, Stage, Work};
use super::voxel::{RampMode, Voxel};
use super::worldgen::{MorkWorldgen, mix};
use crate::content::{Dir, MAX_BUILDING_FOOTPRINT};
use crate::movement::facets::{self, ChunkGround, Limit, Mark};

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
/// Maximum vertical steps outside an entrance's level landing (3 m transition at most).
const MAX_ENTRANCE_STEPS: usize = 6;
/// Total strips outside an entrance wall: the longest landing, a porch's, plus up to `MAX_ENTRANCE_STEPS`.
const MAX_ENTRANCE_STRIPS: usize = PORCH_DEPTH as usize + MAX_ENTRANCE_STEPS;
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
/// Deterministic salts for settlement building plan and variant draws.
const SALT_PLACE: u64 = 0x6d61_7062_6c64_0001;
const SALT_VARIANT: u64 = 0x6d61_7062_6c64_0002;
/// Axis ordering of the six cell tetrahedra (matches `movement::facets::depth`).
const FIRST: [usize; 6] = [0, 0, 2, 1, 1, 2];
const NEXT: [usize; 6] = [1, 2, 0, 0, 2, 1];

/// The squared slope at the limit `walk` over a 2 m cell's `CELL * Q = 1024`, which [`cell_max_slope_sq`] is held to:
/// the limit is in 65536ths, and `1024² = 65536 * 16`.
#[inline]
fn cell_limit_sq(walk: Limit) -> i64 {
    walk.squared_tangent() * 16
}

/// Squared horizontal slope of the steeper triangle in a 2 m cell (over `CELL * Q = 1024`),
/// comparable with [`cell_limit_sq`].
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

/// One column of voxels in a 2 m cell, and where the ground's surface passes through it.
#[derive(Clone, Copy)]
struct Column {
    feet: [Foot; 4],
    /// The column within its cell.
    local: [usize; 2],
    /// Whether only the depths at its cell's corners tell where the ground is, and not the two rows below: a
    /// bore bends the ground in the rows asked about, or the cell is so sheer that its depths are cut off
    /// at what they can hold ([`clamp_depth`]).
    bent: bool,
    /// The lowest row the land leaves open at its middle, and the lowest that its surface cuts, both
    /// without the bores.
    open_from: i32,
    cut_from: i32,
}

impl Column {
    /// The column `at` a place counted from any corner of a cell, in the cell of these feet, whose ground a
    /// bore bends or not.
    fn new(feet: &[Foot; 4], at: [i32; 2], bored: bool) -> Self {
        let local = at.map(|n| n.rem_euclid(CELL) as usize);
        let [x0, z0] = local.map(|n| n as i64);
        // The lowest of the column's four corners, in `Q/4`ths of a voxel, and its middle, in `Q/8`ths.
        let corners = [[0, 0], [1, 0], [0, 1], [1, 1]].map(|[dx, dz]| unbored_corner_g4(feet, x0 + dx, z0 + dz));
        let lowest_g4 = corners.into_iter().fold(i64::MAX, i64::min);
        let ground = feet.map(|f| f.ground);
        let centre_g8 = unbored_center_g8(feet, local[0], local[1]);
        // The first row whose middle is not under the land's middle, and the first whose top is not under
        // the lowest corner.
        let ceil = |height: i64, row: i64| -(-height).div_euclid(row);
        let open_from = ceil(centre_g8 - 4 * Q, 8 * Q);
        let cut_from = (ceil(lowest_g4, 4 * Q) - 1).min(open_from - 1);
        // Up to this rise no depth in a cell that the surface passes through is more than one holds.
        let rise = ground.into_iter().fold(i64::MIN, i64::max) - ground.into_iter().fold(i64::MAX, i64::min);
        let bent = bored || rise > i64::from(i16::MAX) - i64::from(CELL) * Q;
        Self { feet: *feet, local, bent, open_from: open_from as i32, cut_from: cut_from as i32 }
    }

    /// The column `at` a place in the world.
    fn in_world(map: &Map, sq: SquareView<'_>, seed: u64, at: [i32; 2]) -> Self {
        Self::of_feet(&column_feet(map, sq, seed, at), at)
    }

    /// The column at `side` of this one, one of [`SIDES`], which is `at` a place in the world: as [`Self::in_world`] has
    /// it, asking for no foot that this one has.
    fn at_side(&self, map: &Map, sq: SquareView<'_>, seed: u64, at: [i32; 2], side: [i32; 2]) -> Self {
        let own_low = cell_low(at);
        let at = [0, 1].map(|axis| at[axis] + side[axis]);
        if cell_low(at) == own_low {
            return Self::of_feet(&self.feet, at);
        }
        let feet = cell_nodes(at).map(|node| {
            let own = cell_nodes(own_low).into_iter().position(|of| of == node);
            own.map_or_else(|| foot_near(map, sq, seed, node), |n| self.feet[n])
        });
        Self::of_feet(&feet, at)
    }

    /// The column `at` a place in the world, whose cell has these feet.
    fn of_feet(feet: &[Foot; 4], at: [i32; 2]) -> Self {
        Self::new(feet, at, feet.iter().any(|foot| foot.has_bores()))
    }

    /// The cell's depths round the voxel at `y`, and the voxel within the cell.
    fn within_cell(&self, y: i32) -> ([i16; 8], [usize; 3]) {
        let [lx, lz] = self.local;
        (cell_corners_from_feet(&self.feet, y.div_euclid(CELL) * CELL), [lx, y.rem_euclid(CELL) as usize, lz])
    }

    /// Whether the ground fills the voxel at `y`.
    fn filled(&self, y: i32) -> bool {
        if self.bent {
            let (corners, voxel) = self.within_cell(y);
            cell_filled(corners, voxel)
        } else {
            y < self.open_from
        }
    }

    /// Whether the ground's surface cuts the filled voxel at `y`, or lies on it. Next to a bore the
    /// surface is not the land's own: a cell with a bore under it has its whole surface drawn in.
    fn surface_cuts(&self, y: i32) -> bool {
        if self.bent {
            let (corners, voxel) = self.within_cell(y);
            !self.filled(y + 1)
                || (0..8).any(|k| {
                    let corner = [0, 1, 2].map(|axis| 2 * (voxel[axis] as i64 + (k >> axis & 1)));
                    cell_depth(corners, corner) <= 0
                })
        } else {
            y >= self.cut_from
        }
    }
}

/// Whether a block in this cell, or beside it, can own a sliver at its side though the surface does not
/// cut the block. The land must be sheer for it: the whole edge the two share is a voxel and a half
/// over the middle of the sliver's column, so the cell rises three voxels in one. Little but the walls
/// of a tunnel's mouth does. A bore bends the ground as steeply whatever the land does.
fn bares_sides(feet: &[Foot; 4], bored: bool) -> bool {
    let [g00, g10, g01, g11] = feet.map(|f| f.ground);
    bored || [g10 - g00, g11 - g10, g11 - g01, g01 - g00].iter().any(|rise| rise.abs() >= 3 * i64::from(CELL) * Q)
}

/// The sides of a column of voxels, as steps along `x` and `z`.
const SIDES: [[i32; 2]; 4] = [[-1, 0], [1, 0], [0, -1], [0, 1]];

/// The six neighbour offsets in sliver-owner priority order:
/// below, `-x`, `+x`, `-z`, `+z`, above (`look-study`, DESIGN.md, "The ground").
pub const SLIVER_SIDES: [[i32; 3]; 6] = [[0, -1, 0], [-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1], [0, 1, 0]];

/// Exterior level landing and optional single-voxel steps connecting one ground-storey entrance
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
    /// How many strips from the wall are level with the floor: `DOOR_LANDING`, or `PORCH_DEPTH` at a porch.
    pub landing: u8,
    /// Number of strips outward from `wall` (`landing` without a step, up to `MAX_ENTRANCE_STRIPS`).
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
        landing: 0,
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
        strip_bounds(self.outward, self.wall, [self.lat_min, self.lat_max], self.strip_count)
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

    /// What this landing and its steps have in the column `[x, z]` against its natural ground, if they lie there.
    fn column(&self, [x, z]: [i32; 2], col_ground: i32) -> Option<StripColumn> {
        let (s, lat) = strip_of(self.outward, self.wall, x, z);
        if lat < self.lat_min || lat >= self.lat_max || s < 1 || s > i32::from(self.strip_count) {
            return None;
        }
        let idx = (s - 1) as usize;
        let walk_y = self.strip_walk_y[idx];
        let prev_y = if idx == 0 { self.floor_y } else { self.strip_walk_y[idx - 1] };
        let next_y = if idx + 1 < usize::from(self.strip_count) { self.strip_walk_y[idx + 1] } else { walk_y };
        Some(StripColumn {
            walk_y,
            clear_top: walk_y.max(prev_y).max(next_y) + STEP_HEADROOM,
            min_fill: col_ground.max(walk_y - 1 - i32::from(self.foundation_max_depth)),
            slab_block: self.slab_block,
            foundation_block: self.foundation_block,
        })
    }

    /// Samples one world voxel of this landing/step corridor against column natural ground `col_ground`.
    #[must_use]
    pub fn sample(&self, wx: i32, wy: i32, wz: i32, col_ground: i32) -> Option<MorkBlockId> {
        self.column([wx, wz], col_ground)?.at(wy)
    }
}

/// One column of an entrance's landing and steps.
struct StripColumn {
    walk_y: i32,
    clear_top: i32,
    min_fill: i32,
    slab_block: MorkBlockId,
    foundation_block: MorkBlockId,
}

impl StripColumn {
    fn at(&self, y: i32) -> Option<MorkBlockId> {
        if y >= self.walk_y {
            return (y < self.clear_top).then_some(AIR);
        }
        if y == self.walk_y - 1 {
            return Some(self.slab_block);
        }
        (y >= self.min_fill).then_some(self.foundation_block)
    }
}

/// The strips `[s, lat]` of an entrance, out from its wall and along it, that column `(wx, wz)` lies on.
const fn strip_of(outward: Dir, wall: i32, wx: i32, wz: i32) -> (i32, i32) {
    match outward {
        Dir::Pz => (wz - wall, wx),
        Dir::Nz => (wall - wz, wx),
        Dir::Px => (wx - wall, wz),
        Dir::Nx => (wall - wx, wz),
    }
}

/// [`EntranceAccess::strip_bounds_xz`] of an entrance of `strips` strips.
const fn strip_bounds(outward: Dir, wall: i32, [lat_min, lat_max]: [i32; 2], strips: u8) -> ([i32; 2], [i32; 2]) {
    let reach = strips as i32 + STRIP_BEYOND_STEPS;
    match outward {
        Dir::Pz => ([lat_min - 1, wall + 1], [lat_max + 1, wall + 1 + reach]),
        Dir::Nz => ([lat_min - 1, wall - reach], [lat_max + 1, wall]),
        Dir::Px => ([wall + 1, lat_min - 1], [wall + 1 + reach, lat_max + 1]),
        Dir::Nx => ([wall - reach, lat_min - 1], [wall, lat_max + 1]),
    }
}

/// One outside door or gate of a building that stands, as its square keeps it: what its
/// [`EntranceAccess`] holds that its building does not say.
///
/// It rests on two things that the placement does (`PlacementCtx::build_access_one`): every step is one
/// voxel high, and all of a door's steps go the same way, so their number and sign give each strip's
/// walking floor; and a door has its building's floor. The slab and foundation blocks and the
/// foundation's depth are the building's plan's and look's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutsideDoor {
    /// World coordinate of the perimeter wall cell along the outward axis.
    pub wall: i32,
    /// Inclusive lower world coordinate of the opening span along the lateral axis.
    pub lat_min: i32,
    /// How wide the opening is.
    width: u8,
    /// As [`EntranceAccess::landing`].
    pub landing: u8,
    pub outward: Dir,
    /// The steps past the landing, above 0 where they go up and below where they go down.
    steps: i8,
}

const _: () = assert!(size_of::<OutsideDoor>() == 12);
// No plan with a wider opening passes the load.
const _: () = assert!(MAX_BUILDING_FOOTPRINT <= u8::MAX as u16);

impl OutsideDoor {
    /// What room holds where no door is.
    const EMPTY: Self = Self { wall: 0, lat_min: 0, width: 0, landing: 0, outward: Dir::Pz, steps: 0 };

    fn of(access: &EntranceAccess) -> Self {
        let strips = usize::from(access.strip_count);
        let way = (access.strip_walk_y[strips - 1] - access.floor_y).signum();
        Self {
            wall: access.wall,
            lat_min: access.lat_min,
            width: u8::try_from(access.lat_max - access.lat_min).expect("an opening is narrower than its building"),
            landing: access.landing,
            outward: access.outward,
            steps: i8::try_from(way * i32::from(access.strip_count - access.landing)).expect("a door has few steps"),
        }
    }

    /// Exclusive upper world coordinate of the opening span along the lateral axis.
    #[must_use]
    pub const fn lat_max(&self) -> i32 {
        self.lat_min + self.width as i32
    }

    /// Number of strips outward from `wall`, the landing's and one a step.
    #[must_use]
    pub const fn strip_count(&self) -> u8 {
        self.landing + self.steps.unsigned_abs()
    }

    /// As [`EntranceAccess::strip_bounds_xz`].
    #[must_use]
    pub const fn strip_bounds_xz(&self) -> ([i32; 2], [i32; 2]) {
        strip_bounds(self.outward, self.wall, [self.lat_min, self.lat_max()], self.strip_count())
    }

    /// The whole of the door, of the building `placed` that it belongs to.
    #[must_use]
    pub fn access(&self, placed: &PlacedBuilding, lib: &CompiledLibrary) -> EntranceAccess {
        let plan = &lib.plans[usize::from(placed.plan_idx)];
        let look = usize::from(placed.look_idx);
        let floor_y = placed.origin[1];
        let mut strip_walk_y = [floor_y; MAX_ENTRANCE_STRIPS];
        let steps = &mut strip_walk_y[usize::from(self.landing)..usize::from(self.strip_count())];
        for (step, walk) in (1..).zip(steps) {
            *walk += i32::from(self.steps.signum()) * step;
        }
        EntranceAccess {
            outward: self.outward,
            wall: self.wall,
            lat_min: self.lat_min,
            lat_max: self.lat_max(),
            floor_y,
            landing: self.landing,
            strip_count: self.strip_count(),
            strip_walk_y,
            slab_block: plan.look_slab[look],
            foundation_block: plan.look_foundation[look],
            foundation_max_depth: plan.foundation_max_depth,
        }
    }

    /// As [`EntranceAccess::column`], which it is asked only for a column on the door's strips.
    fn column(
        &self,
        placed: &PlacedBuilding,
        lib: &CompiledLibrary,
        [x, z]: [i32; 2],
        col_ground: i32,
    ) -> Option<StripColumn> {
        let (s, lat) = strip_of(self.outward, self.wall, x, z);
        if lat < self.lat_min || lat >= self.lat_max() || s < 1 || s > i32::from(self.strip_count()) {
            return None;
        }
        self.access(placed, lib).column([x, z], col_ground)
    }
}

/// One building's run of entries in a list that its square keeps for all its buildings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub start: u16,
    pub len: u16,
}

impl Span {
    /// The entries of the square's `list` that are this building's.
    #[must_use]
    pub fn of<T>(self, list: &[T]) -> &[T] {
        &list[usize::from(self.start)..][..usize::from(self.len)]
    }
}

/// The accesses of a building that a try is putting up, held on the stack so that square placement
/// allocates nothing inside its loops.
#[derive(Clone, Copy)]
struct AccessList {
    items: [EntranceAccess; MAX_EXTERIOR_ENTRANCES],
    len: u8,
}

impl AccessList {
    const EMPTY: Self = Self { items: [EntranceAccess::EMPTY; MAX_EXTERIOR_ENTRANCES], len: 0 };

    fn push(&mut self, access: EntranceAccess) {
        let idx = usize::from(self.len);
        assert!(idx < MAX_EXTERIOR_ENTRANCES, "entrance access count exceeds MAX_EXTERIOR_ENTRANCES");
        self.items[idx] = access;
        self.len += 1;
    }
}

impl std::ops::Deref for AccessList {
    type Target = [EntranceAccess];

    fn deref(&self) -> &Self::Target {
        &self.items[..usize::from(self.len)]
    }
}

/// One placed building in a built map square: its compact [`PlacedBuilding`], which of the square's
/// outside doors are its own, and the 3D envelope of it with their landings and steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuiltBuilding {
    pub placed: PlacedBuilding,
    /// Its doors in [`SquareView::doors`].
    pub doors: Span,
    /// Inclusive lower world `[x, y, z]` bound covering walls, overhang, max foundation, landings, and steps.
    pub bounds_min: [i32; 3],
    /// Exclusive upper world `[x, y, z]` bound covering roof peak, landings, and steps.
    pub bounds_max: [i32; 3],
}

impl BuiltBuilding {
    /// What room holds where no building is.
    fn empty() -> Self {
        Self::default()
    }

    /// Builds a placed building, its doors put at the end of `doors`, and computes the tight 3D envelope
    /// covering both `placed` and `accesses`: for tests, which keep their doors in a `Vec`.
    #[cfg(test)]
    pub(crate) fn new(placed: PlacedBuilding, accesses: &[EntranceAccess], doors: &mut Vec<OutsideDoor>) -> Self {
        let mut bounds_min = placed.bounds_min();
        let mut bounds_max = placed.bounds_max();
        for access in accesses {
            let amin = access.bounds_min();
            let amax = access.bounds_max();
            for axis in 0..3 {
                bounds_min[axis] = bounds_min[axis].min(amin[axis]);
                bounds_max[axis] = bounds_max[axis].max(amax[axis]);
            }
        }
        let held = doors.len();
        doors.resize(held + accesses.len(), OutsideDoor::EMPTY);
        let span = Self::keep(accesses, &mut Filling::holding(doors, held, "no room left for a test's door"));
        Self { placed, doors: span, bounds_min, bounds_max }
    }

    /// Puts `accesses` at the end of the square's `doors`, and says where they are.
    fn keep(accesses: &[EntranceAccess], doors: &mut Filling<'_, OutsideDoor>) -> Span {
        let index = |n: usize| u16::try_from(n).expect("a square's doors are fewer than 65,536");
        let span = Span { start: index(doors.len()), len: index(accesses.len()) };
        for access in accesses {
            doors.push(OutsideDoor::of(access));
        }
        span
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
    /// column natural ground `col_ground`. `doors` are its square's.
    #[must_use]
    pub fn sample_voxel(
        &self,
        lib: &CompiledLibrary,
        doors: &[OutsideDoor],
        wx: i32,
        wy: i32,
        wz: i32,
        col_ground: i32,
    ) -> Option<Voxel> {
        if !self.contains_column(wx, wz) || wy < self.bounds_min[1] || wy >= self.bounds_max[1] {
            return None;
        }
        let mut rows = [None];
        self.lay_column(lib, doors, [wx, wy, wz], col_ground, &mut rows);
        rows[0]
    }

    /// Lays what this building and its exterior accesses have in a column over `rows`, the voxels from `low` upward,
    /// where nothing but [`Voxel::CLEARED`] is said yet: of all that lie on one another the first that is not cleared
    /// stands, and a cleared voxel stands where none has more to say. Where the building itself has a say its doors
    /// have none. `doors` are its square's.
    fn lay_column(
        &self,
        lib: &CompiledLibrary,
        doors: &[OutsideDoor],
        [x, low, z]: [i32; 3],
        col_ground: i32,
        rows: &mut [Option<Voxel>],
    ) {
        let within = |y: i32| (i64::from(y) - i64::from(low)).clamp(0, rows.len() as i64) as usize;
        let (from, to) = (within(self.bounds_min[1]), within(self.bounds_max[1]));
        let low = low.wrapping_add(from as i32);
        let Some(rows) = rows.get_mut(from..to).filter(|rows| !rows.is_empty()) else { return };
        let say = |row: &mut Option<Voxel>, voxel: Voxel| {
            if row.is_none_or(|said| said == Voxel::CLEARED) {
                *row = Some(voxel);
            }
        };

        let mut said = 0u32;
        debug_assert!(rows.len() <= u32::BITS as usize, "a column is of one chunk");
        if let Some(mut column) = lib.column(&self.placed, [x, z], [low, rows.len() as i32], col_ground) {
            for (y, (at, row)) in (low..).zip(rows.iter_mut().enumerate()) {
                if let Some(voxel) = column.at(y) {
                    said |= 1 << at;
                    say(row, voxel);
                }
            }
        }
        for door in self.doors.of(doors) {
            let Some(strip) = door.column(&self.placed, lib, [x, z], col_ground) else { continue };
            for (y, (at, row)) in (low..).zip(rows.iter_mut().enumerate()) {
                if said >> at & 1 == 0
                    && let Some(block) = strip.at(y)
                {
                    let voxel = if block == AIR { Some(Voxel::CLEARED) } else { Voxel::square(block) };
                    say(row, voxel.expect("a palette's block fits a word"));
                }
            }
        }
    }
}

#[cfg(test)]
use super::map::Past;

/// One built map square held on the heap, for tests: its fixed-size map `List`, what the squares beside it add
/// to the ground next to its border, and its deterministic placed buildings with their outside doors.
#[cfg(test)]
#[derive(Clone, Debug)]
pub struct BuiltSquare {
    pub list: List,
    pub past: Past,
    pub buildings: Vec<BuiltBuilding>,
    /// The outside doors of all of them, each building's in one run ([`BuiltBuilding::doors`]).
    pub doors: Vec<OutsideDoor>,
}

#[cfg(test)]
impl BuiltSquare {
    /// The square, to read.
    #[must_use]
    pub fn view(&self) -> SquareView<'_> {
        SquareView { list: &self.list, past: self.past.roads(), buildings: &self.buildings, doors: &self.doors }
    }

    /// A copy on the heap of the square `view` shows, for tests that keep one or change it.
    pub(crate) fn copy_of(view: SquareView<'_>) -> Self {
        Self {
            list: *view.list,
            past: view.past.to_past(),
            buildings: view.buildings.to_vec(),
            doors: view.doors.to_vec(),
        }
    }
}

/// A built square as every reader takes it, whatever holds it.
#[derive(Clone, Copy, Debug)]
pub struct SquareView<'a> {
    pub list: &'a List,
    pub past: PastRoads<'a>,
    pub buildings: &'a [BuiltBuilding],
    /// The outside doors of all of them, each building's in one run ([`BuiltBuilding::doors`]).
    pub doors: &'a [OutsideDoor],
}

impl SquareView<'_> {
    /// Whether any placed building's 3D envelope (walls, overhang, foundation, landings, or steps)
    /// overlaps chunk `pos`.
    #[must_use]
    pub fn has_building_in_chunk(&self, pos: ChunkPos) -> bool {
        self.buildings.iter().any(|b| b.overlaps_chunk(pos))
    }

    /// The whole of `building`'s doors, for tests that walk them.
    #[cfg(test)]
    pub(crate) fn accesses_of(&self, lib: &CompiledLibrary, building: &BuiltBuilding) -> Vec<EntranceAccess> {
        building.doors.of(self.doors).iter().map(|door| door.access(&building.placed, lib)).collect()
    }
}

/// Decodes a 16-bit [`Voxel`] word and block `table` into its faceted-ground [`Mark`]:
/// - `RampMode::Default` and `RampMode::On(_)` leave natural ground unmarked (`None`).
/// - `RampMode::Off` with a solid block fills the voxel's cube (`Some(Mark::Whole)`).
/// - `RampMode::Off` or `RampMode::Faced(_)` with a block of a shape gives that shape (`Some(Mark::Shaped(_))`).
/// - `RampMode::Off` with a non-solid block (air, ladders, non-solid lamps, etc.) clears natural
///   ground (`Some(Mark::Nothing)`) while leaving the voxel word intact for drawing and climbing.
///
/// Every place that converts stored or edited voxels into `ChunkGround` marks calls this function.
pub fn voxel_mark(voxel: Voxel, table: &MorkBlockTable) -> Option<Mark> {
    match voxel.mode() {
        RampMode::Off | RampMode::Faced(_) => Some(if table.solid(voxel.block()) {
            SolidShape::of(voxel, table).map_or(Mark::Whole, Mark::Shaped)
        } else {
            Mark::Nothing
        }),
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

/// The block of the sliver's `owner`, which the sliver is of. None where that is not held or is air, which a sliver
/// never is: then [`generated_sliver_block`] tells what it is of.
pub fn sliver_block(owner: SliverOwner, block_at: impl FnOnce(VoxelPos) -> Option<MorkBlockId>) -> Option<MorkBlockId> {
    match owner {
        SliverOwner::Owned(at) => block_at(at).filter(|&block| block != AIR),
        SliverOwner::Unloaded(_) => None,
    }
}

/// A voxel beside a sliver whose chunk is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldSide {
    /// Whether the ground fills it, whatever was built or dug there ([`ChunkGround::filled`]).
    pub filled: bool,
    pub block: MorkBlockId,
}

impl HeldSide {
    /// The voxel at `at` of `ground`, whose block `block_at` tells, or `None` where its chunk is not held.
    pub fn of(
        ground: &impl facets::Ground,
        at: VoxelPos,
        block_at: impl FnOnce(VoxelPos) -> Option<MorkBlockId>,
    ) -> Option<Self> {
        let filled = ground.chunk(at.chunk())?.filled(local_xyz(at.index()).into());
        Some(Self { filled, block: block_at(at)? })
    }
}

/// What is held of the voxels beside a sliver.
pub type HeldSides<'a> = dyn Fn(VoxelPos) -> Option<HeldSide> + 'a;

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
    cell_depth(corners, local.map(|n| 2 * (n as i64) + 1)) > 0
}

/// The depth, times `EIGHTHS`, at the place `within` the clamped 8-corner cell `corners`, counted in
/// halves of a voxel from its low corner.
fn cell_depth(corners: [i16; 8], within: [i64; 3]) -> i64 {
    let t = tetra(within);
    let (first, next) = (FIRST[t], NEXT[t]);
    let (a, b, c) = (within[first], within[next], within[3 - first - next]);
    let n0 = i64::from(corners[0]);
    let n1 = i64::from(corners[1 << first]);
    let n2 = i64::from(corners[(1 << first) | (1 << next)]);
    let n3 = i64::from(corners[7]);
    n0 * (EIGHTHS - a) + n1 * (a - b) + n2 * (b - c) + n3 * c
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

/// The foot at `[x, z]`, a node of a cell of the square or of one beside such a cell.
fn foot_near(map: &Map, sq: SquareView<'_>, seed: u64, [x, z]: [i32; 2]) -> Foot {
    sq.past.foot(sq.list, map, seed, i64::from(x), i64::from(z))
}

/// The lowest corner of the cell round the column `at`.
fn cell_low(at: [i32; 2]) -> [i32; 2] {
    at.map(|n| n.div_euclid(CELL) * CELL)
}

/// The nodes of the cell round the column `at`, in the order of its feet.
fn cell_nodes(at: [i32; 2]) -> [[i32; 2]; 4] {
    let [x, z] = cell_low(at);
    [[x, z], [x + CELL, z], [x, z + CELL], [x + CELL, z + CELL]]
}

/// The feet of the cell round the column `at` a place in the square or beside it.
fn column_feet(map: &Map, sq: SquareView<'_>, seed: u64, at: [i32; 2]) -> [Foot; 4] {
    cell_nodes(at).map(|node| foot_near(map, sq, seed, node))
}

fn chunk_feet(map: &Map, sq: SquareView<'_>, seed: u64, pos: ChunkPos) -> [Foot; 25] {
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

/// The feet at the nodes of a chunk's cells and of the cells beside its sides, fetched once for the whole
/// chunk, and what is known of the ground in the rows that its voxels are told by.
struct NearFeet {
    feet: [Foot; Self::A_SIDE * Self::A_SIDE],
    /// Whether a bore bends the ground at the node in those rows. Most tunnels that a foot has a bore of
    /// pass by far off or at another depth.
    bored: [bool; Self::A_SIDE * Self::A_SIDE],
    /// Whether the ground reaches over all those rows at every node.
    buried: bool,
}

impl NearFeet {
    /// The chunk's own nodes, and one past them on every side.
    const A_SIDE: usize = facets::NODES_A_SIDE + 2;

    /// Round the chunk whose lowest voxel is `low` and whose own nodes have the feet `own`, for subsoil
    /// `subsoil_depth` rows deep. `past` gives the foot at a node past the chunk's sides.
    fn around(low: VoxelPos, own: &[Foot; 25], past: impl Fn([i32; 2]) -> Foot, subsoil_depth: i32) -> Self {
        let last = Self::A_SIDE - 1;
        // A voxel's block goes by the skin over it, as far up as the subsoil goes, and that by one row more;
        // and by whether anything lies under a sliver beside it, which for the lowest row is a row less.
        let over = low.y + EDGE as i32 + subsoil_depth + 1;
        let levels = (low.y - CELL..over + CELL).step_by(CELL as usize).map(i64::from);
        let mut near = Self { feet: [own[0]; _], bored: [false; _], buried: true };
        for iz in 0..=last {
            for ix in 0..=last {
                // No cell beside a side has a node past a corner.
                let outer = [ix, iz].map(|i| i == 0 || i == last);
                if outer == [true; 2] {
                    continue;
                }
                let foot = if outer == [false; 2] {
                    own[ix - 1 + facets::NODES_A_SIDE * (iz - 1)]
                } else {
                    past([(low.x, ix), (low.z, iz)].map(|(low, i)| low + (i as i32 - 1) * CELL))
                };
                let i = ix + Self::A_SIDE * iz;
                near.feet[i] = foot;
                near.bored[i] = foot.has_bores() && levels.clone().any(|y| foot.depth(y) < foot.ground - y * Q);
                near.buried &= levels.clone().all(|y| foot.depth(y) > 0);
            }
        }
        near
    }

    /// The feet of the chunk's cell `[cx, cz]`, or of one beside it, and whether a bore bends its ground.
    fn cell(&self, [cx, cz]: [i32; 2]) -> ([Foot; 4], bool) {
        let at = (cx + 1) as usize + Self::A_SIDE * (cz + 1) as usize;
        let nodes = [at, at + 1, at + Self::A_SIDE, at + Self::A_SIDE + 1];
        (nodes.map(|i| self.feet[i]), nodes.iter().any(|&i| self.bored[i]))
    }

    /// Whether the chunk's cell `[cx, cz]`, or one at its sides, [`bares_sides`].
    fn bares_sides(&self, [cx, cz]: [i32; 2]) -> bool {
        [[0, 0], [-1, 0], [1, 0], [0, -1], [0, 1]].iter().any(|[dx, dz]| {
            let (feet, bored) = self.cell([cx + dx, cz + dz]);
            bares_sides(&feet, bored)
        })
    }

    /// The columns at the sides of the chunk's column `[x, z]`, in the order of [`SIDES`].
    fn columns_beside(&self, at: [i32; 2]) -> [Column; 4] {
        SIDES.map(|side| {
            let [x, z] = [0, 1].map(|axis| at[axis] + side[axis]);
            let (feet, bored) = self.cell([x, z].map(|n| n.div_euclid(CELL)));
            Column::new(&feet, [x, z], bored)
        })
    }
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
    fn resolve(&mut self, sq: &SquareView<'_>, map: &Map, x: i32, z: i32) -> Option<OnRoad> {
        match *self {
            Self::Unchecked => {
                let road = sq.past.tread(sq.list, map, i64::from(x), i64::from(z));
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
    sq: SquareView<'a>,
    x: i32,
    z: i32,
    /// The row a building's foundation goes down to in this column.
    foundation_ground: i32,
    seed: u64,
    column: Column,
    /// The columns at its [`SIDES`], once a voxel asks for them.
    beside: Option<[Column; 4]>,
    /// Whether its cell or one at its sides may be one that [`bares_sides`]. Where none is, the columns
    /// beside have no say in what the skin is.
    may_bare_sides: bool,
    /// The row asked last, and how many rows it lies under the skin.
    last: Option<(i32, i32)>,
    tread: TreadCache,
    /// What its ground is made of, once a voxel asks or whoever holds the answer for more columns has given it.
    layers: Option<Layers>,
}

impl<'a> ColumnSampler<'a> {
    fn new(
        wg: &'a MorkWorldgen,
        map: &'a Map,
        sq: SquareView<'a>,
        seed: u64,
        [x, z]: [i32; 2],
        column: Column,
    ) -> Self {
        Self {
            wg,
            map,
            sq,
            x,
            z,
            foundation_ground: cell_low_ground_y(&column.feet),
            seed,
            column,
            beside: None,
            may_bare_sides: true,
            last: None,
            tread: TreadCache::Unchecked,
            layers: None,
        }
    }

    /// Of the column `at` a place in the world, for a voxel or a few that are asked for alone.
    fn alone(wg: &'a MorkWorldgen, map: &'a Map, sq: SquareView<'a>, seed: u64, at: [i32; 2]) -> Self {
        Self::new(wg, map, sq, seed, at, Column::in_world(map, sq, seed, at))
    }

    fn is_bore_cut(&self, y: i32) -> bool {
        self.column.bent && feet_bore_cut(&self.column.feet, y)
    }

    fn columns_beside(&mut self) -> &[Column; 4] {
        let (map, sq, seed, at) = (self.map, self.sq, self.seed, [self.x, self.z]);
        let column = &self.column;
        self.beside.get_or_insert_with(|| SIDES.map(|side| column.at_side(map, sq, seed, at, side)))
    }

    /// Whether the filled voxel at `y` is of the ground's skin: the surface cuts the voxel itself, or a
    /// sliver beside it, which shows the voxel's block when no block lies under it ([`sliver_owner`]).
    fn is_skin(&mut self, y: i32) -> bool {
        self.column.surface_cuts(y)
            || (self.may_bare_sides
                && self.columns_beside().iter().any(|column| !column.filled(y) && !column.filled(y - 1)))
    }

    /// How many rows the filled voxel at `y` lies under the ground's skin, 0 in it, or any number past the
    /// subsoil's depth for one under that. Counted from the skin itself, which on sheer ground reaches far
    /// below the column's middle; round a bore it has gaps, so every row on the way up is asked. A caller
    /// that goes down a column row by row has each asked once.
    fn rows_under_skin(&mut self, y: i32) -> i32 {
        let deepest = self.wg.shape.subsoil_depth + 1;
        let under = if self.is_skin(y) {
            0
        } else if let Some((_, under)) = self.last.filter(|&(row, _)| row == y + 1) {
            under + 1
        } else {
            (1..deepest).find(|up| self.is_skin(y + up)).unwrap_or(deepest)
        };
        self.last = Some((y, under));
        under
    }

    fn layers(&mut self) -> Layers {
        let (map, list, seed, x, z) = (self.map, self.sq.list, self.seed, self.x, self.z);
        *self.layers.get_or_insert_with(|| list.layers(map, seed, x.into(), z.into()))
    }

    /// What a road's tread is of that goes over the column at the voxel at `y`, if one does.
    fn tread_at(&mut self, y: i32) -> Option<MorkBlockId> {
        let road = self.tread.resolve(&self.sq, self.map, self.x, self.z)?;
        (((i64::from(y) + 1) * Q - road.height).abs() <= TREAD_SPREAD * Q).then(|| self.map.roads[road.kind].surface)
    }

    fn natural_block(&mut self, y: i32, open: bool) -> MorkBlockId {
        if open && let Some(tread) = self.tread_at(y) {
            return tread;
        }
        if self.is_bore_cut(y) {
            return self.wg.rock;
        }
        match self.rows_under_skin(y) {
            0 => self.layers().surface,
            under if under <= self.wg.shape.subsoil_depth => self.layers().subsoil,
            _ => self.wg.rock,
        }
    }

    fn sample_natural(&mut self, y: i32) -> Voxel {
        if !self.column.filled(y) {
            return Voxel::default();
        }
        let block = self.natural_block(y, !self.column.filled(y + 1));
        Voxel::bare(block).expect("worldgen block fits in voxel word")
    }

    /// What a building has at `y`, if one has its say there.
    fn built(&self, y: i32) -> Option<Voxel> {
        sample_buildings_at(&self.sq, &self.map.buildings, self.x, y, self.z, self.foundation_ground)
    }

    fn sample(&mut self, y: i32) -> Voxel {
        self.built(y).unwrap_or_else(|| self.sample_natural(y))
    }
}

fn sample_buildings_at(
    sq: &SquareView<'_>,
    lib: &CompiledLibrary,
    wx: i32,
    wy: i32,
    wz: i32,
    col_ground: i32,
) -> Option<Voxel> {
    let mut hit = None;
    for b in sq.buildings {
        if let Some(voxel) = b.sample_voxel(lib, sq.doors, wx, wy, wz, col_ground) {
            if voxel != Voxel::CLEARED {
                return Some(voxel);
            }
            hit = Some(voxel);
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
        match accesses.iter().map(|a| a.strip_count - a.landing).max().unwrap_or(0) {
            0 => self.flat += 1,
            1 => self.one_step += 1,
            2 => self.two_steps += 1,
            _ => self.three_plus_steps += 1,
        }
    }
}

/// Direct-mapped 32×32 sliding-tile cache of 2 m lattice `Foot` samples (64 m × 64 m collision-free
/// window), allocated once per square build so placement loops never allocate on the heap.
const FOOT_CACHE_SIZE: usize = 1024;

type FootSlot = Option<([i32; 2], Foot)>;

struct FootCache<'a> {
    slots: Lent<'a, FootSlot>,
}

#[cfg(any(test, feature = "test-hooks"))]
impl FootCache<'static> {
    fn new() -> Self {
        Self { slots: Lent::heap(FOOT_CACHE_SIZE, None) }
    }
}

impl FootCache<'_> {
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
/// cell may not be steeper than `walk`, and no road bore may cut the vertical band.
fn step_margin_ground_clears(
    c_feet: &[Foot; 4],
    lx: usize,
    lz: usize,
    walk_y: i32,
    max_drop: i32,
    walk: Limit,
) -> bool {
    if cell_max_slope_sq(c_feet.map(|f| f.ground)) > cell_limit_sq(walk) {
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

#[cfg(any(test, feature = "test-hooks"))]
pub mod prices;
mod slots;
pub use slots::{Room, SquareMaker, SquareSlots};
#[cfg(any(test, feature = "test-hooks"))]
mod test_squares;
#[cfg(any(test, feature = "test-hooks"))]
pub use test_squares::TestSquares;

struct PlacementCtx<'a> {
    map: &'a Map,
    /// `map.walk_limit`, which every way to a door is held to.
    walk: Limit,
    seed: u64,
    list: &'a List,
    of: Square,
    sq_min: [i64; 2],
    sq_max: [i64; 2],
    feet_cache: FootCache<'a>,
    stats: PlacementStats,
    /// The accesses as the tries made them, of the buildings that stand, in the order of their doors.
    #[cfg(test)]
    made: Option<Vec<EntranceAccess>>,
}

impl<'a> PlacementCtx<'a> {
    #[cfg(any(test, feature = "test-hooks"))]
    fn new(map: &'a Map, seed: u64, list: &'a List, of: Square) -> Self {
        Self::with_cache(map, seed, list, of, FootCache::new())
    }

    /// As [`Self::new`], with a cache that may have served another square.
    fn with_cache(map: &'a Map, seed: u64, list: &'a List, of: Square, mut feet_cache: FootCache<'a>) -> Self {
        feet_cache.slots.fill(None);
        let sq_min = [of[0] * SQUARE, of[1] * SQUARE];
        let sq_max = [sq_min[0] + SQUARE, sq_min[1] + SQUARE];
        Self {
            map,
            // Squares are made of faceted ground alone (`ServerOptions::new_ground`, the client's
            // `Actors::new_ground_map`), and faceted content is refused without `walk_slope_sq`. A set with a map and
            // faceted off may load with none, and lays no building.
            walk: map.walk_limit.expect("a faceted set names its walk slope"),
            seed,
            list,
            of,
            sq_min,
            sq_max,
            feet_cache,
            stats: PlacementStats::default(),
            #[cfg(test)]
            made: None,
        }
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
        self.feet_cache.get_or_insert(x, z, || {
            square_tally::count(Work::Column, 1);
            list.foot(map, seed, i64::from(x), i64::from(z))
        })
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
        unbored_center_g8(&feet, lx, lz).div_euclid(8)
    }

    fn try_strip_ground_q(&mut self, outward: Dir, wall: i32, lat_min: i32, lat_max: i32, strip: i32) -> Option<i64> {
        let mut sum = 0i64;
        let count = i64::from((lat_max - lat_min).max(1));
        square_tally::count(Work::StripGround, count.unsigned_abs());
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
        square_tally::count(Work::RoadTread, 1);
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

    /// Whether the porch's deck and the chimney can stand on the ground before the walls. The deck keeps to the rule
    /// of a door's landing, with its margin of one voxel on each open side; the ground at a chimney only has to be
    /// within its foundation's reach and unbored. It is all within the ring of cells round the walls that
    /// `check_footprint_nodes` has looked at, so it asks for no column of its own while the cache holds that ring: from
    /// 108 voxels a side on it throws some out, and up to a hundred are asked for again.
    fn outworks_ground_clears(&mut self, placed: &PlacedBuilding, max_drop: i32) -> bool {
        let floor_y = placed.origin[1];
        let areas = self.map.buildings.outwork_areas(placed);
        let walls = Area { min: placed.footprint_min_xz(), max: placed.footprint_max_xz() };
        for (area, margin) in [(areas.deck, 1), (areas.chimney, 0)] {
            let Some(area) = area else { continue };
            let Area { min, max } = area;
            for wz in (min[1] - margin)..(max[1] + margin) {
                for wx in (min[0] - margin)..(max[0] + margin) {
                    let at = [wx, wz];
                    if walls.contains(at) {
                        continue;
                    }
                    let (c_feet, lx, lz) = self.cell_feet_for_voxel(wx, wz);
                    if area.contains(at) && cell_low_ground_y(&c_feet) < floor_y - max_drop {
                        return false;
                    }
                    let clears = if margin > 0 {
                        step_margin_ground_clears(&c_feet, lx, lz, floor_y, max_drop, self.walk)
                    } else {
                        !feet_bore_cuts_range(&c_feet, floor_y - max_drop, floor_y + STANDING_HEADROOM)
                    };
                    if !clears {
                        return false;
                    }
                }
            }
        }
        true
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
                if !step_margin_ground_clears(&c_feet, lx, lz, walk_y, max_step_drop, self.walk) {
                    return false;
                }
                for wy in walk_y..clear_top {
                    square_tally::count(Work::VoxelSample, 1);
                    if self
                        .map
                        .buildings
                        .sample_block(placed, wx, wy, wz, low_g)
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
                if cell_max_slope_sq(c_feet.map(|f| f.ground)) > cell_limit_sq(self.walk) {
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
                    square_tally::count(Work::VoxelSample, 1);
                    if self
                        .map
                        .buildings
                        .sample_block(placed, wx, wy, wz, low_g)
                        .is_some_and(|b| b != AIR && self.map.is_block_solid(b))
                    {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Whole-number door-strip rule (D-276Z5EFVMZJ73CIW): builds the level landing and up to 6 steps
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
        let landing = e.landing() as usize;
        let mut strip_count = landing;
        let mut cur_y = floor_y;

        let before = self.try_strip_ground_q(e.outward, wall, lat_min, lat_max, landing as i32 + 1)?;
        let step_dir = if before > i64::from(cur_y) * Q + Q / 2 {
            1
        } else if before < i64::from(cur_y) * Q - Q / 2 {
            -1
        } else {
            0
        };
        if step_dir != 0 {
            for s in (landing + 1)..=(landing + MAX_ENTRANCE_STEPS) {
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
            landing: landing as u8,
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
    fn fits_square_and_world(&self, cand: &BuiltBuilding, doors: &[OutsideDoor]) -> bool {
        self.fits_bounds_in_square_and_world(cand.bounds_min, cand.bounds_max)
            && cand.doors.of(doors).iter().all(|a| {
                let (smin, smax) = a.strip_bounds_xz();
                self.in_square_box(smin, smax)
            })
    }

    fn clear_of_roads(&self, min_xz: [i32; 2], max_xz: [i32; 2]) -> bool {
        let on_road = |x: i32, z: i32| {
            square_tally::count(Work::RoadClear, 1);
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

    /// A building that stands after all, its doors put at the end of `doors`, which hold those of
    /// `buildings`.
    fn try_place_candidate(
        &mut self,
        buildings: &[BuiltBuilding],
        doors: &mut Filling<'_, OutsideDoor>,
        spec: &VariantSpec,
        origin: [i32; 3],
    ) -> Option<BuiltBuilding> {
        let [ox, oy, oz] = origin;
        let (out_w, out_d) = (i32::from(spec.out_w), i32::from(spec.out_d));
        let placed = self.map.buildings.place(spec, origin);
        let mut bounds_min = placed.bounds_min();
        let mut bounds_max = placed.bounds_max();
        let _try = square_tally::begin_try(|| {
            buildings.iter().any(|other| {
                [0, 2].into_iter().all(|i| {
                    bounds_min[i] < other.bounds_max[i] + BUILDING_GAP
                        && other.bounds_min[i] < bounds_max[i] + BUILDING_GAP
                })
            })
        });
        if !self.fits_bounds_in_square_and_world(bounds_min, bounds_max) {
            return None;
        }
        let max_foot_drop = MAX_FOUNDATION_DROP.min(i32::from(spec.slab_depth) + i32::from(spec.foundation_max_depth));
        square_tally::stage(Stage::Ground);
        if !self.footprint_level_and_foundation(ox, oz, out_w, out_d, oy, max_foot_drop)
            || !self.outworks_ground_clears(&placed, max_foot_drop)
        {
            return None;
        }

        let mut accesses = AccessList::EMPTY;
        for e in &spec.entrances {
            square_tally::stage(Stage::Access);
            let access = self.build_access_one(&placed, spec, e)?;
            square_tally::stage(Stage::Strips);
            let amin = access.bounds_min();
            let amax = access.bounds_max();
            let (smin, smax) = access.strip_bounds_xz();
            // Two entrances on the same building must not collide in their strips or steps.
            for prev in &*accesses {
                square_tally::count(Work::Comparison, 1);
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

        square_tally::stage(Stage::FinalBounds);
        if !self.fits_bounds_in_square_and_world(bounds_min, bounds_max) {
            return None;
        }
        square_tally::stage(Stage::Gap);
        // Check `BUILDING_GAP` and ensure neither candidate nor any existing building intrudes into
        // the other's entrance approach strip.
        let g = i64::from(BUILDING_GAP);
        for other in buildings {
            square_tally::count(Work::Comparison, 1);
            let padded_overlap = i64::from(bounds_min[0]) < i64::from(other.bounds_max[0]) + g
                && i64::from(other.bounds_min[0]) < i64::from(bounds_max[0]) + g
                && i64::from(bounds_min[2]) < i64::from(other.bounds_max[2]) + g
                && i64::from(other.bounds_min[2]) < i64::from(bounds_max[2]) + g;
            if padded_overlap {
                return None;
            }
            square_tally::count(Work::DoorBox, (accesses.len() + usize::from(other.doors.len)) as u64);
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
            if other.doors.of(doors).iter().any(|a| {
                let (smin, smax) = a.strip_bounds_xz();
                boxes_overlap_xz(smin, smax, cb_min, cb_max)
            }) {
                return None;
            }
        }
        square_tally::stage(Stage::Road);
        if !self.clear_of_roads([bounds_min[0], bounds_min[2]], [bounds_max[0], bounds_max[2]]) {
            return None;
        }

        square_tally::stage(Stage::Stood);
        self.stats.record_placed(&accesses);
        #[cfg(test)]
        if let Some(made) = &mut self.made {
            made.extend_from_slice(&accesses);
        }
        let span = BuiltBuilding::keep(&accesses, doors);
        Some(BuiltBuilding { placed, doors: span, bounds_min, bounds_max })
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
        buildings: &mut Filling<'_, BuiltBuilding>,
        doors: &mut Filling<'_, OutsideDoor>,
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
                    square_tally::refused(Refused::OutsidePlace);
                    continue;
                }
                let rough_in_sq = i64::from(ox) - i64::from(spec.envelope_pad[0]) >= self.sq_min[0]
                    && i64::from(ox + out_w) + i64::from(spec.envelope_pad[1]) <= self.sq_max[0]
                    && i64::from(oz) - i64::from(spec.envelope_pad[2]) >= self.sq_min[1]
                    && i64::from(oz + out_d) + i64::from(spec.envelope_pad[3]) <= self.sq_max[1];
                if !rough_in_sq || !self.in_square_voxel(ox + front_before[0], oz + front_before[1]) {
                    square_tally::refused(Refused::OutsideSquare);
                    continue;
                }
                let oy = nearest_even_floor(self.ground_q(ox + front_before[0], oz + front_before[1])) as i32;
                if let Some(cand) = self.try_place_candidate(buildings, doors, &spec, [ox, oy, oz]) {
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

    fn place_lone(
        &mut self,
        buildings: &mut Filling<'_, BuiltBuilding>,
        doors: &mut Filling<'_, OutsideDoor>,
        initial: LoneSpot,
    ) {
        if initial.plan_idx >= self.map.buildings.plan_count() {
            return;
        }
        self.stats.plots_tried += 1;
        let mut try_spot = |ctx: &mut Self, buildings: &[BuiltBuilding], spot: LoneSpot| -> Option<BuiltBuilding> {
            ctx.stats.spots_tried += 1;
            let spec = ctx.map.buildings.pick_variant(spot.plan_idx, spot.variant_seed, None);
            let origin = [spot.at[0] as i32, spot.floor as i32, spot.at[1] as i32];
            ctx.try_place_candidate(buildings, doors, &spec, origin)
        };
        if let Some(cand) = try_spot(self, buildings, initial) {
            buildings.push(cand);
            return;
        }
        for next_spot in (u64::from(initial.spot) + 1)..LONE_SPOTS {
            square_tally::stage(Stage::LoneSpot);
            square_tally::count(Work::LoneTry, 1);
            let alt = self.list.lone_try_spot(self.map, self.seed, initial.plot, initial.kind, next_spot);
            square_tally::stage(Stage::Settle);
            let Some(alt) = alt else {
                square_tally::refused(Refused::LoneSpot);
                continue;
            };
            if let Some(cand) = try_spot(self, buildings, alt) {
                buildings.push(cand);
                return;
            }
        }
        self.stats.given_up += 1;
    }
}

/// The settlement of the square `list` is of, and the buildings its kind asks for.
fn settlement_of<'a>(map: &'a Map, list: &List) -> Option<(PlaceSpot, &'a PlaceBuildings)> {
    let place = list.own_place().filter(|p| !p.crossroads)?;
    Some((place, map.places.as_ref()?.kinds.get(place.kind?)?.buildings.as_ref()?))
}

/// Puts in `buildings` and `doors` the buildings of the square `list` is of, in place of what they held:
/// content-driven settlement buildings followed by lone country buildings, placed strictly in whole numbers
/// (`D-276Z5EFVMZJ73CIW`). The two have room for [`Room::of`] the map, and `feet` is [`FOOT_CACHE_SIZE`] long.
fn place_buildings(
    map: &Map,
    seed: u64,
    list: &List,
    of: Square,
    feet: &mut [FootSlot],
    buildings: &mut Filling<'_, BuiltBuilding>,
    doors: &mut Filling<'_, OutsideDoor>,
) -> PlacementStats {
    buildings.clear();
    doors.clear();
    if map.buildings.plan_count() == 0 {
        return PlacementStats::default();
    }
    let mut ctx = PlacementCtx::with_cache(map, seed, list, of, FootCache { slots: Lent::Block(feet) });
    ctx.place_all(buildings, doors);
    ctx.stats
}

#[cfg(any(test, feature = "test-hooks"))]
/// Deterministic real buildings for one built map square, with their outside doors and the placement's
/// statistics ([`place_buildings`]).
pub(crate) fn build_buildings_with_stats(
    map: &Map,
    seed: u64,
    list: &List,
    of: Square,
) -> (Vec<BuiltBuilding>, Vec<OutsideDoor>, PlacementStats) {
    // Nothing to place: nothing to allocate either, the foot cache least of all.
    if map.buildings.plan_count() == 0 {
        return (Vec::new(), Vec::new(), PlacementStats::default());
    }
    let room = Room::of(map);
    let mut buildings = vec![BuiltBuilding::empty(); room.buildings];
    let mut doors = vec![OutsideDoor::EMPTY; room.doors];
    let mut standing = Filling::new(&mut buildings, "no room left for a building of a square");
    let mut ways = Filling::new(&mut doors, "no room left for a door of a square");
    let stats = place_buildings(map, seed, list, of, &mut FootCache::new().slots, &mut standing, &mut ways);
    // Made to measure: whoever keeps every square it has made keeps no room that nothing is in.
    let (stood, hung) = (standing.len(), ways.len());
    buildings.truncate(stood);
    buildings.shrink_to_fit();
    doors.truncate(hung);
    doors.shrink_to_fit();
    (buildings, doors, stats)
}

impl PlacementCtx<'_> {
    /// Every building of the square.
    fn place_all(&mut self, buildings: &mut Filling<'_, BuiltBuilding>, doors: &mut Filling<'_, OutsideDoor>) {
        let (map, seed, list) = (self.map, self.seed, self.list);
        if let Some((place, cfg)) = settlement_of(map, list) {
            let centre = [place.at[0] as i32, place.at[1] as i32];
            self.place_settlement(buildings, doors, centre, place.level_radius as i32, cfg);
        }
        for idx in 0..list.lone_count() {
            if let Some(lone) = list.lone_at(map, seed, idx) {
                self.place_lone(buildings, doors, lone);
            }
        }
    }
}

#[cfg(any(test, feature = "test-hooks"))]
/// Deterministic real buildings for one built map square, and their outside doors.
fn build_buildings(map: &Map, seed: u64, list: &List, of: Square) -> (Vec<BuiltBuilding>, Vec<OutsideDoor>) {
    let (buildings, doors, _) = build_buildings_with_stats(map, seed, list, of);
    (buildings, doors)
}

/// Computes the 125 (`facets::NODES`) corner depths of chunk `pos` in `Q`ths of a voxel (clamped
/// to `i16`), ordered `x` fastest, then `z`, then `y`.
pub fn chunk_nodes(map: &Map, sq: SquareView<'_>, seed: u64, pos: ChunkPos) -> [i16; facets::NODES] {
    let feet = chunk_feet(map, sq, seed, pos);
    nodes_from_feet(&feet, pos.voxel(0).y)
}

/// A bit for each voxel row of the world's height, from `MIN_Y` up.
pub type WorldRows = [u64; (MAX_Y - MIN_Y) as usize / 64];

/// The rows of each cell column of chunk column (`cx`, `cz`), x fastest, that lie in cells whose 8 corners are all
/// under ground: the cells [`ChunkGround`] has as solid, over the world's height at once and with no chunk made.
pub fn cell_rows(map: &Map, sq: SquareView<'_>, seed: u64, cx: i32, cz: i32) -> [WorldRows; 16] {
    const HEIGHTS: usize = ((MAX_Y - MIN_Y) / CELL) as usize;
    let feet = chunk_feet(map, sq, seed, ChunkPos::new(cx, 0, cz));
    // Whether each node is under ground at each height a cell begins or ends at.
    let mut under = [[false; HEIGHTS + 1]; 25];
    for (under, foot) in under.iter_mut().zip(&feet) {
        if foot.has_bores() {
            for (n, under) in under.iter_mut().enumerate() {
                *under = foot.depth(i64::from(MIN_Y + n as i32 * CELL)) > 0;
            }
        } else {
            // The heights under the ground, without asking each.
            let most = (foot.ground - 1).div_euclid(Q * i64::from(CELL)) - i64::from(MIN_Y / CELL) + 1;
            under[..most.clamp(0, HEIGHTS as i64 + 1) as usize].fill(true);
        }
    }
    let side = facets::NODES_A_SIDE;
    std::array::from_fn(|cell| {
        let first = cell % 4 + side * (cell / 4);
        let corners = [first, first + 1, first + side, first + side + 1];
        let mut rows: WorldRows = [0; _];
        for n in 0..HEIGHTS {
            if corners.iter().all(|&at| under[at][n] && under[at][n + 1]) {
                rows[n / 16] |= 0xf << (n % 16 * 4);
            }
        }
        rows
    })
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

    /// What the buildings have in the chunk's column `[x, low, z]` from its bottom row up, or `None` where none of them
    /// reaches it. As [`sample_buildings_at`] has it, voxel by voxel.
    fn column(
        &self,
        sq: &SquareView<'_>,
        lib: &CompiledLibrary,
        [x, low, z]: [i32; 3],
        col_ground: i32,
    ) -> Option<[Option<Voxel>; EDGE]> {
        let mut rows = None;
        let mut lay = |building: &BuiltBuilding| {
            if building.contains_column(x, z) {
                let rows = rows.get_or_insert([None; EDGE]);
                building.lay_column(lib, sq.doors, [x, low, z], col_ground, rows);
            }
        };
        if self.overflow {
            sq.buildings.iter().for_each(lay);
        } else {
            self.indices[..self.len].iter().for_each(|&idx| lay(&sq.buildings[idx]));
        }
        rows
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

        let foot = [sampler.x, self.low_y, sampler.z];
        let built = chunk_buildings.column(&sampler.sq, &sampler.map.buildings, foot, foundation_ground);

        // From the top down, as the sampler wants it.
        for cy in (0..facets::CHUNK_CELLS).rev() {
            let cell_idx = cx + facets::CHUNK_CELLS * (cz + facets::CHUNK_CELLS * cy);
            let is_open = (open_cells >> cell_idx) & 1 != 0;
            let is_solid = (solid_cells >> cell_idx) & 1 != 0;
            let corners = if is_open || is_solid { [0; 8] } else { self.ground.cell_depths(cell_idx) };

            for ly in (0..facets::CELL_VOXELS).rev() {
                let y = cy * facets::CELL_VOXELS + ly;
                let wy = self.low_y + y as i32;
                let idx = local_index(x, y, z);

                if let Some(voxel) = built.as_ref().and_then(|rows| rows[y]) {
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
    sq: SquareView<'_>,
    seed: u64,
    pos: ChunkPos,
    out: &mut Blocks,
) -> ChunkGround {
    let low = pos.voxel(0);
    let feet = chunk_feet(map, sq, seed, pos);
    let nodes = nodes_from_feet(&feet, low.y);
    let mut ground = ChunkGround::new(nodes);
    let chunk_buildings = ChunkBuildings::collect(sq.buildings, pos);

    if chunk_buildings.is_empty() && ground.open_cells() == u64::MAX {
        out.fill(Voxel::default());
        return ground;
    }

    let past = |node| foot_near(map, sq, seed, node);
    let near = NearFeet::around(low, &feet, past, wg.shape.subsoil_depth);
    if chunk_buildings.is_empty() && near.buried {
        out.fill(Voxel::bare(wg.rock).expect("rock block fits in voxel word"));
        return ground;
    }

    let above_y = i64::from(low.y + (facets::NODES_A_SIDE as i32) * CELL);
    let mut above_nodes = [0i16; 25];
    for (i, foot) in feet.iter().enumerate() {
        above_nodes[i] = clamp_depth(foot.depth(above_y));
    }

    let middle = |x: i32, z: i32, reach: i32| ([x + reach, z + reach].map(i64::from), i64::from(reach));
    let (chunk_middle, half) = middle(low.x, low.z, EDGE as i32 / 2);
    let chunk_layers = sq.list.layers_about(map, seed, chunk_middle, half);

    let mut fill = ChunkFill { table, low_y: low.y, ground: &mut ground, out };
    for cz in 0..facets::CHUNK_CELLS {
        for cx in 0..facets::CHUNK_CELLS {
            let cell = [cx, cz].map(|c| c as i32);
            let (c_feet, bored) = near.cell(cell);
            let bares_sides = near.bares_sides(cell);
            let top_corners = above_cell_corners(&nodes, &above_nodes, cx, cz);
            // Near a border most cells still lie clear of it, and only the columns of the others are asked one by one.
            let (cell_middle, half) = middle(low.x + cell[0] * CELL, low.z + cell[1] * CELL, CELL / 2);
            let layers = sq.list.layers_within(map, seed, chunk_layers, cell_middle, half);

            for lz in 0..facets::CELL_VOXELS {
                let wz = low.z + (cz * facets::CELL_VOXELS + lz) as i32;
                for lx in 0..facets::CELL_VOXELS {
                    let wx = low.x + (cx * facets::CELL_VOXELS + lx) as i32;
                    let column = Column::new(&c_feet, [lx, lz].map(|n| n as i32), bored);
                    let mut sampler = ColumnSampler::new(wg, map, sq, seed, [wx, wz], column);
                    sampler.may_bare_sides = bares_sides;
                    sampler.layers = sq.list.layers_by(seed, layers, [wx, wz].map(i64::from));
                    if bares_sides {
                        sampler.beside = Some(near.columns_beside([wx - low.x, wz - low.z]));
                    }
                    fill.fill_column(&mut sampler, &chunk_buildings, [cx, cz], [lx, lz], top_corners);
                }
            }
        }
    }
    ground
}

/// What the generated ground is of at voxel `at` of the square, whatever was built or dug there: the block that
/// fills it, or in a sliver what the ground's skin is of in that column.
pub fn natural_block_at(wg: &MorkWorldgen, map: &Map, sq: SquareView<'_>, seed: u64, at: VoxelPos) -> MorkBlockId {
    let column = Column::in_world(map, sq, seed, [at.x, at.z]);
    natural_block_in(wg, map, sq, seed, at, column)
}

/// As [`natural_block_at`], of the voxel's `column`.
fn natural_block_in(
    wg: &MorkWorldgen,
    map: &Map,
    sq: SquareView<'_>,
    seed: u64,
    at: VoxelPos,
    column: Column,
) -> MorkBlockId {
    let open = !column.filled(at.y + 1);
    ColumnSampler::new(wg, map, sq, seed, [at.x, at.z], column).natural_block(at.y, open)
}

/// What the sliver at `v` of the square is of where the block of its owner does not say ([`sliver_block`]), the one rule
/// for what is drawn and for what is struck. The voxels beside it are gone through as [`sliver_owner`] does, each as
/// `held` has it or else as it is generated, and the first that the ground fills has its say: with the block it has
/// now if it is held, with the one it was made with if not, a building's too, and with what the ground is of there if
/// that is air. Where the ground goes is generated alone and no edit moves it, so the owner is the same with a voxel held
/// and without. Where nothing owns the sliver, what its own column's skin is of.
///
/// An owner may lie just past the square, where no building stands.
pub fn generated_sliver_block(
    wg: &MorkWorldgen,
    map: &Map,
    sq: SquareView<'_>,
    seed: u64,
    v: VoxelPos,
    held: &HeldSides<'_>,
) -> MorkBlockId {
    // The sliver's own column, once a side asks for it: the columns beside it have feet of the same cell or the next.
    let mut own = None;
    let mut own_column = || *own.get_or_insert_with(|| Column::in_world(map, sq, seed, [v.x, v.z]));
    for [dx, dy, dz] in SLIVER_SIDES {
        let at = VoxelPos::new(v.x + dx, v.y + dy, v.z + dz);
        if !at.chunk().in_world() {
            continue;
        }
        let side = held(at);
        if side.is_some_and(|side| !side.filled) {
            continue;
        }
        if let Some(block) = side.map(|side| side.block).filter(|&block| block != AIR) {
            return block;
        }
        let own = own_column();
        let column = if dy == 0 { own.at_side(map, sq, seed, [v.x, v.z], [dx, dz]) } else { own };
        let mut column = ColumnSampler::new(wg, map, sq, seed, [at.x, at.z], column);
        if side.is_none() && !column.column.filled(at.y) {
            continue;
        }
        if side.is_none()
            && let Some(block) = column.built(at.y).map(Voxel::block).filter(|&block| block != AIR)
        {
            return block;
        }
        let open = !column.column.filled(at.y + 1);
        if dy == 0 {
            // The sliver's own column is open at its row and at the one under it, or the voxel below would own it. That
            // alone makes an owner at its side skin (`ColumnSampler::is_skin`), so it stands for all the columns beside
            // the owner: past a corner of the square one of them lies farther off than the square tells.
            column.beside = Some([own; 4]);
        }
        return column.natural_block(at.y, open);
    }
    natural_block_in(wg, map, sq, seed, v, own_column())
}

/// Samples the generated [`Voxel`] (block and ramp mode) at world voxel `v` inside built square
/// `sq`, matching [`generate_map_chunk`].
pub(crate) fn map_voxel_at(wg: &MorkWorldgen, map: &Map, sq: SquareView<'_>, seed: u64, v: VoxelPos) -> Voxel {
    ColumnSampler::alone(wg, map, sq, seed, [v.x, v.z]).sample(v.y)
}

/// Samples the generated block at world voxel `v` inside built square `sq`, matching
/// [`generate_map_chunk`].
pub fn map_block_at(wg: &MorkWorldgen, map: &Map, sq: SquareView<'_>, seed: u64, v: VoxelPos) -> MorkBlockId {
    map_voxel_at(wg, map, sq, seed, v).block()
}

/// Returns the topmost generated voxel `y` in world column `(x, z)` inside built square `sq` for
/// which `opaque(block)` is true, or `NO_TOP` if none exists.
pub fn map_column_top(
    wg: &MorkWorldgen,
    map: &Map,
    sq: SquareView<'_>,
    seed: u64,
    x: i32,
    z: i32,
    opaque: impl Fn(MorkBlockId) -> bool,
) -> i32 {
    column_top_of(ColumnSampler::alone(wg, map, sq, seed, [x, z]), opaque)
}

/// [`map_column_top`] of `sampler`'s column.
fn column_top_of(mut sampler: ColumnSampler<'_>, opaque: impl Fn(MorkBlockId) -> bool) -> i32 {
    let (x, z) = (sampler.x, sampler.z);
    let building_top = sampler.sq.buildings.iter().filter(|b| b.contains_column(x, z)).map(BuiltBuilding::top_y).max();
    let most = sampler.column.feet.iter().map(|f| f.ground).max().unwrap_or(0);
    let over_y = most.div_euclid(Q) as i32 + 1;
    let start_y = over_y.max(building_top.unwrap_or(MIN_Y - 1));
    topmost_from(&mut sampler, start_y, opaque)
}

/// The topmost voxel of `sampler`'s column at or below `start_y` whose block `is` holds, or `NO_TOP`.
fn topmost_from(sampler: &mut ColumnSampler<'_>, start_y: i32, is: impl Fn(MorkBlockId) -> bool) -> i32 {
    (MIN_Y..=start_y.min(MAX_Y - 1)).rev().find(|&y| is(sampler.sample(y).block())).unwrap_or(NO_TOP)
}

/// The land of world column `(x, z)` that a body may be set on, never a roof: inside a house's walls
/// its ground storey's slab, on its porch the deck, under its roof's overhang the topmost voxel below the
/// lowest roof course whose block `is` holds, `NO_TOP` where its chimney stands, and anywhere else
/// [`map_column_top`]'s answer.
pub(crate) fn map_land_top(
    wg: &MorkWorldgen,
    map: &Map,
    sq: SquareView<'_>,
    seed: u64,
    at: [i32; 2],
    is: impl Fn(MorkBlockId) -> bool,
) -> i32 {
    land_top_of(wg, map, sq, seed, at, &mut None, is)
}

/// The highest [`map_land_top`] of the columns `low..=high`, or `None` where one of them has none. All of them are of
/// one cell, whose feet are worked out once, and not at all where the houses answer for every column.
pub(crate) fn map_cell_land_top(
    wg: &MorkWorldgen,
    map: &Map,
    sq: SquareView<'_>,
    seed: u64,
    [low, high]: [[i32; 2]; 2],
    is: impl Fn(MorkBlockId) -> bool,
) -> Option<i32> {
    debug_assert!(cell_low(low) == cell_low(high), "{low:?} to {high:?} is more than one cell");
    let mut feet = None;
    let mut highest = NO_TOP;
    for z in low[1]..=high[1] {
        for x in low[0]..=high[0] {
            let top = land_top_of(wg, map, sq, seed, [x, z], &mut feet, &is);
            if top == NO_TOP {
                return None;
            }
            highest = highest.max(top);
        }
    }
    (highest != NO_TOP).then_some(highest)
}

/// [`map_land_top`], with `feet` holding those of the column's cell once a column of it has asked.
fn land_top_of(
    wg: &MorkWorldgen,
    map: &Map,
    sq: SquareView<'_>,
    seed: u64,
    [x, z]: [i32; 2],
    feet: &mut Option<[Foot; 4]>,
    is: impl Fn(MorkBlockId) -> bool,
) -> i32 {
    let mut sampler = || {
        let at = [x, z];
        let feet = feet.get_or_insert_with(|| column_feet(map, sq, seed, at));
        ColumnSampler::new(wg, map, sq, seed, at, Column::of_feet(feet, at))
    };
    for placed in sq.buildings.iter().filter(|b| b.contains_column(x, z)).map(|b| &b.placed) {
        let (low, high) = (placed.footprint_min_xz(), placed.footprint_max_xz());
        let within =
            |margin: i32| x >= low[0] - margin && x < high[0] + margin && z >= low[1] - margin && z < high[1] + margin;
        if within(0) {
            return placed.origin[1] - 1;
        }
        let areas = map.buildings.outwork_areas(placed);
        if areas.chimney.is_some_and(|area| area.contains([x, z])) {
            return NO_TOP;
        }
        if areas.deck.is_some_and(|area| area.contains([x, z])) {
            return placed.origin[1] - 1;
        }
        if within(i32::from(placed.overhang)) {
            return topmost_from(&mut sampler(), placed.lowest_roof_world_y() - 1, is);
        }
    }
    column_top_of(sampler(), is)
}

/// The parts of the columns `low..=high` that each cell has, as their lowest and highest column.
pub(crate) fn cell_parts(low: [i32; 2], high: [i32; 2]) -> impl Iterator<Item = [[i32; 2]; 2]> {
    let [first, last] = [low, high].map(cell_low);
    let cells = move |axis: usize| (first[axis]..=last[axis]).step_by(CELL as usize);
    cells(1).flat_map(move |z| {
        cells(0).map(move |x| {
            let cell = [x, z];
            [[0, 1].map(|axis| low[axis].max(cell[axis])), [0, 1].map(|axis| high[axis].min(cell[axis] + CELL - 1))]
        })
    })
}

#[cfg(test)]
mod column_tests;
#[cfg(test)]
mod pinned_tests;
#[cfg(test)]
mod places_tests;
#[cfg(test)]
mod porch_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::{base_blocks, base_shared};
    use crate::movement::facets::DoorWalkTarget;
    use crate::world::chunk::air;
    use crate::world::coords::local_index;
    use crate::world::map::{Builder, square_of, square_of_voxel};
    use std::cell::RefCell;
    use std::collections::{BTreeMap, BTreeSet};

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
        assert_eq!(sliver_block(sliver_owner(&unloaded, v), |_| Some(3)), None);

        // Below is solid -> owned by below.
        let below_solid = AdjacentGround { centre, ground: &open, adj: [None, None, Some(&solid), None, None, None] };
        assert_eq!(sliver_owner(&below_solid, v), SliverOwner::Owned(VoxelPos::new(4, -1, 4)));

        // Below open, -x solid -> owned by -x.
        let vx = VoxelPos::new(0, 0, 4);
        let minus_x =
            AdjacentGround { centre, ground: &open, adj: [Some(&solid), None, Some(&open), None, None, None] };
        assert_eq!(sliver_owner(&minus_x, vx), SliverOwner::Owned(VoxelPos::new(-1, 0, 4)));
        assert_eq!(sliver_block(SliverOwner::Owned(VoxelPos::new(-1, 0, 4)), |_| Some(AIR)), None);
        assert_eq!(sliver_block(SliverOwner::Owned(VoxelPos::new(-1, 0, 4)), |_| Some(3)), Some(3));
    }

    pub(super) const TEST_SEED: u64 = 1_618_033_988_749;

    fn base_squares() -> (MorkWorldgen, MorkBlockTable, TestSquares) {
        let shared = base_shared();
        let mut wg = shared.worldgen();
        wg.faceted = 1;
        let table = base_blocks();
        let map = shared.map().expect("base content has a map");
        (wg, table, TestSquares::new(map, TEST_SEED))
    }

    /// Over the world's height, on slopes and through tunnels, the rows told at once are the cells the chunks have.
    #[test]
    fn cell_rows_are_the_solid_cells_of_the_chunks_over_the_world() {
        let (_, _, squares) = base_squares();
        squares.make([0, 0]);
        let map = squares.map();
        squares.read([0, 0], |sq| {
            let mut columns = vec![[0, 0], [7, 3], [20, 11]];
            // A column a tunnel passes through, where the square has one.
            let bored = (0..32).flat_map(|z| (0..32).map(move |x| [x, z]));
            columns.extend(
                bored
                    .filter(|&[cx, cz]| {
                        chunk_feet(map, sq, TEST_SEED, ChunkPos::new(cx, 0, cz)).iter().any(|f| f.has_bores())
                    })
                    .take(2),
            );
            // The two steepest, where the corners of a cell lie at different heights.
            let steep = |&[cx, cz]: &[i32; 2]| {
                let feet = chunk_feet(map, sq, TEST_SEED, ChunkPos::new(cx, 0, cz));
                let [low, high] = [feet.iter().map(|f| f.ground).min(), feet.iter().map(|f| f.ground).max()];
                high.expect("nodes") - low.expect("nodes")
            };
            let mut all: Vec<[i32; 2]> = (0..32).flat_map(|z| (0..32).map(move |x| [x, z])).collect();
            all.sort_by_key(steep);
            columns.extend(all.into_iter().rev().take(2));
            let mut solid = 0;
            for [cx, cz] in columns {
                let rows = cell_rows(map, sq, TEST_SEED, cx, cz);
                for cy in MIN_Y.div_euclid(EDGE as i32)..MAX_Y.div_euclid(EDGE as i32) {
                    let ground = ChunkGround::new(chunk_nodes(map, sq, TEST_SEED, ChunkPos::new(cx, cy, cz)));
                    for cell in 0..facets::CELLS {
                        let (column, layer) = (cell % 16, cell / 16);
                        let low = (cy * EDGE as i32 - MIN_Y) as usize + layer * facets::CELL_VOXELS;
                        for row in low..low + facets::CELL_VOXELS {
                            let told = rows[column][row / 64] >> (row % 64) & 1;
                            assert_eq!(told, ground.solid_cells() >> cell & 1, "{cx} {cy} {cz} cell {cell} row {row}");
                        }
                        solid += u32::from(ground.solid_cells() >> cell & 1 != 0);
                    }
                }
            }
            assert!(solid > 1000, "the columns hold ground: {solid}");
        });
    }

    #[test]
    fn chunk_nodes_matches_foot_depth_across_chunk_and_square_borders() {
        let (_, _, squares) = base_squares();
        squares.make([0, 0]);
        squares.make([-1, 0]);
        let map = squares.map();

        let origin = ChunkPos::new(0, 0, 0);
        let origin_nodes = squares.read([0, 0], |sq| {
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

        // Intra-square +x, +y, +z chunk borders match bit-for-bit.
        squares.read([0, 0], |sq| {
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
        let minus_x = squares.read([-1, 0], |sq| chunk_nodes(map, sq, TEST_SEED, ChunkPos::new(-1, 0, 0)));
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

        // Square [-1, 2] holds a road tunnel, and its road's own bore says where.
        let tunnel_sq = square_of_voxel(-477, 4204);
        squares.make(tunnel_sq);
        let bore_found = squares.read(tunnel_sq, |sq| {
            for (at, ..) in sq.list.road_spots().filter(|&(.., bored)| bored) {
                for off in [-4, 0, 4] {
                    let (x, z) = (at[0] as i32 + off, at[1] as i32 - off);
                    if square_of_voxel(x, z) != tunnel_sq {
                        continue;
                    }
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
                    let floor_solid =
                        (1..=14).any(|d| map_block_at(&wg, map, sq, TEST_SEED, VoxelPos::new(x, bore_y - d, z)) != AIR);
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
        });
        assert!(bore_found, "expected an open tunnel bore with natural floor and rock roof");

        // Square [-1, 0] holds a village with placed buildings (slab, interior air, and ladders).
        let village_sq = square_of_voxel(-692, 316);
        squares.make(village_sq);
        let mut found_slab = None;
        let mut found_interior = None;
        let mut found_ladder = None;
        for probe_sq in [village_sq, [0, 0], [1, 0], [0, 1], [-1, 1]] {
            squares.make(probe_sq);
            squares.read(probe_sq, |sq| {
                for b in sq.buildings {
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
            });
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
            squares.read(sq_id, |sq| {
                let mut blocks = air();
                let ground = generate_map_chunk(&wg, &table, map, sq, TEST_SEED, v.chunk(), &mut blocks);
                let (lx, ly, lz) = local_xyz(v.index());
                assert_eq!(blocks[v.index()], Voxel::new(expected_block, RampMode::Off).unwrap(), "at {v:?}");
                assert_eq!(ground.mark([lx, ly, lz]), expected_mark, "mark at {v:?}");
            });
        }
    }

    #[test]
    fn a_chunk_of_the_map_is_what_each_reader_of_its_voxels_samples() {
        use crate::world::sky::SkyStore;
        use crate::world::store::ChunkStore;

        let (wg, table, squares) = base_squares();
        let sq = square_of_voxel(-692, 316);
        squares.make(sq);
        let map = squares.map();

        // Pick a surface chunk containing a house or road in `sq` and verify full agreement.
        let mut store = ChunkStore::new(TEST_SEED, wg, &table, 8);
        squares.attach(&mut store, &[sq]);
        let mut sky = SkyStore::new(TEST_SEED, wg, table, 8);
        let mut store_mut = ChunkStore::new(TEST_SEED, wg, &table, 8);
        squares.attach(&mut store_mut, &[sq]);

        squares.read(sq, |built| {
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
        });
    }

    #[test]
    fn new_ground_set_spawns_on_open_road_clear_of_houses() {
        use crate::content::{ServerLocal, SharedContent};

        let folder = mork_test_support::content::compiled("play-new-ground");
        let shared = SharedContent::load(&folder).expect("shared content loads");
        let local = ServerLocal::load(&folder, &shared).expect("server content loads");
        let wg = shared.worldgen();
        assert!(wg.is_faceted(), "new-ground must enable faceted ground");
        let map = shared.map().expect("new-ground keeps the map");
        let table = shared.table();
        let seed = local.server.world.terrain_seed;
        let squares = TestSquares::new(map.clone(), seed);
        let players = &local.server.players;
        // Two zombies a player sees on joining: ahead up the road, within 30 degrees of the default heading, +z.
        let zombie = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie_1");
        assert_eq!(local.mob_spawns.len(), 2, "play-new-ground places two zombies");
        for mob in &local.mob_spawns {
            let (right, ahead) = (mob.x - players.spawn_x, mob.z - players.spawn_z);
            assert_eq!(mob.kind, zombie);
            assert!((16..=64).contains(&ahead) && right.abs() * 7 <= ahead * 4, "a zombie is {right}, {ahead} off");
        }
        assert_ne!(local.mob_spawns[0].z, local.mob_spawns[1].z, "one behind the other along the road");

        // Seat 0 stands on the gravel road about 150 m from the first village, as the set says.
        let village = [-1, 0];
        squares.make(village);
        let at = squares.read(village, |b| b.list.own_place()).expect("a village").at;
        let off = [i64::from(players.spawn_x) - at[0], i64::from(players.spawn_z) - at[1]];
        let away = (off[0] * off[0] + off[1] * off[1]).isqrt();
        assert!((260..=320).contains(&away), "seat 0 is {away} voxels from the village");

        let mut cols = vec![
            ("seat 0", players.spawn_x, players.spawn_z),
            ("seat 1", players.spawn_x + players.spawn_spacing_voxels, players.spawn_z),
        ];
        for mob in &local.mob_spawns {
            cols.push(("mob", mob.x, mob.z));
        }
        for (label, x, z) in cols {
            let sq = square_of_voxel(x, z);
            squares.make(sq);
            squares.read(sq, |built| {
                let in_building = built.buildings.iter().any(|b| {
                    (b.bounds_min[0] - 1..=b.bounds_max[0]).contains(&x)
                        && (b.bounds_min[2] - 1..=b.bounds_max[2]).contains(&z)
                });
                assert!(!in_building, "{label} at ({x}, {z}) overlaps a placed building");
                if label != "seat 1" {
                    let road =
                        built.list.tread(&map, i64::from(x), i64::from(z)).expect("seat 0 and the mobs are on a road");
                    assert_eq!(road.kind, 1, "{label} is on the gravel road");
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
            });
        }
    }

    /// The set `new-ground`, its map's squares, and a store that has none of them yet.
    fn new_ground() -> (Map, MorkBlockTable, TestSquares, crate::world::store::ChunkStore) {
        use crate::content::{ServerLocal, SharedContent};

        let folder = mork_test_support::content::compiled("new-ground");
        let shared = SharedContent::load(&folder).expect("shared content loads");
        let local = ServerLocal::load(&folder, &shared).expect("server content loads");
        let map = shared.map().expect("new-ground keeps the map");
        let table = shared.table();
        let seed = local.server.world.terrain_seed;
        let squares = TestSquares::new(map.clone(), seed);
        let store = crate::world::store::ChunkStore::new(seed, shared.worldgen(), &table, 1);
        (map, table, squares, store)
    }

    /// The first house of the warmed village squares with that roof and at least `storeys` storeys,
    /// whatever plan and place the content gave it.
    fn find_house(map: &Map, squares: &TestSquares, flat: bool, storeys: i32) -> (BuiltBuilding, Vec<EntranceAccess>) {
        let village = square_of_voxel(-692, 316);
        for [dx, dz] in [[0, 0], [0, -1], [1, 0], [0, 1], [-1, 0], [1, -1], [-1, -1], [1, 1], [-1, 1]] {
            let sq = [village[0] + dx, village[1] + dz];
            squares.make(sq);
            let found = squares.read(sq, |built| {
                built
                    .buildings
                    .iter()
                    .find(|b| {
                        let plan = &map.buildings.plans[usize::from(b.placed.plan_idx)];
                        let roof = &plan.layouts[usize::from(b.placed.layout_idx)].roof;
                        matches!(roof, crate::world::buildings::CompiledRoof::Flat { .. }) == flat
                            && i32::from(b.placed.top_y) / plan.storey_height >= storeys
                    })
                    .map(|b| (*b, built.accesses_of(&map.buildings, b)))
            });
            if let Some(house) = found {
                return house;
            }
        }
        panic!("no house with a flat roof {flat} and {storeys} storeys round the village");
    }

    /// Every voxel column of `[low, high)`.
    pub(super) fn columns(low: [i32; 2], high: [i32; 2]) -> impl Iterator<Item = [i32; 2]> {
        (low[1]..high[1]).flat_map(move |z| (low[0]..high[0]).map(move |x| [x, z]))
    }

    /// Fails if a horde's land is ever a roof: inside a house's walls, under its eaves or on its
    /// landing; or if it leaves `seed_top` where no house is.
    #[test]
    fn land_top_is_the_floor_and_the_ground_under_a_roof_and_never_the_roof() {
        let (map, table, squares, mut store) = new_ground();
        let solid = |b| table.solid(b);
        let flat = find_house(&map, &squares, true, 1);
        let pitched = find_house(&map, &squares, false, 2);
        let village = square_of_voxel(-692, 316);
        let tunnel = square_of_voxel(-477, 4204);
        let around = (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| [village[0] + dx, village[1] + dz]));
        squares.attach(&mut store, &around.chain([tunnel]).collect::<Vec<_>>());
        let mut landings_under_eaves = 0;
        for (house, accesses) in [&flat, &pitched] {
            let placed = &house.placed;
            let plan = &map.buildings.plans[usize::from(placed.plan_idx)];
            let (low, high) = (placed.footprint_min_xz(), placed.footprint_max_xz());
            let slab = placed.origin[1] - 1;
            let inside = |[x, z]: [i32; 2]| x >= low[0] && x < high[0] && z >= low[1] && z < high[1];
            for [x, z] in columns(low, high) {
                assert_eq!(store.land_top(x, z, solid), slab, "inside the walls at {x}, {z}");
                let top = store.seed_top(x, z, solid);
                assert!(top >= slab + plan.storey_height, "the roof at {x}, {z} is {top}, the slab {slab}");
            }
            let oh = i32::from(placed.overhang);
            let lowest = placed.lowest_roof_world_y();
            let eaves = columns([low[0] - oh, low[1] - oh], [high[0] + oh, high[1] + oh]).filter(|&at| !inside(at));
            for [x, z] in eaves {
                let land = store.land_top(x, z, solid);
                assert!(land != NO_TOP && land < lowest, "under the eaves at {x}, {z}: {land}, roof {lowest}");
                assert!(store.seed_top(x, z, solid) >= lowest, "no roof over {x}, {z}");
            }
            assert!(!accesses.is_empty(), "a house has an entrance");
            for access in accesses {
                for out in 1..=2 {
                    for lat in access.lat_min..access.lat_max {
                        let [x, z] = match access.outward {
                            Dir::Pz => [lat, access.wall + out],
                            Dir::Nz => [lat, access.wall - out],
                            Dir::Px => [access.wall + out, lat],
                            Dir::Nx => [access.wall - out, lat],
                        };
                        assert_eq!(store.land_top(x, z, solid), access.floor_y - 1, "the landing at {x}, {z}");
                        landings_under_eaves += u32::from(out <= oh);
                    }
                }
            }
        }
        assert!(pitched.0.placed.overhang > 0 && landings_under_eaves > 0, "no landing under eaves was met");

        // Where no house is, the two are equal: natural land, a road and a tunnel's hill.
        let (mut natural, mut road, mut bored) = (0, 0, 0);
        for sq in [village, tunnel] {
            squares.make(sq);
            let side = SQUARE as i32;
            let low = [sq[0] as i32 * side, sq[1] as i32 * side];
            squares.read(sq, |built| {
                for [x, z] in columns(low, [low[0] + side, low[1] + side]).step_by(127) {
                    if built.buildings.iter().any(|b| b.contains_column(x, z)) {
                        continue;
                    }
                    let top = store.seed_top(x, z, solid);
                    assert_eq!(store.land_top(x, z, solid), top, "off every house at {x}, {z}");
                    let (wide_x, wide_z) = (i64::from(x), i64::from(z));
                    if built.list.foot(&map, squares.seed(), wide_x, wide_z).has_bores() {
                        bored += 1;
                    } else if built.list.tread(&map, wide_x, wide_z).is_some() {
                        road += 1;
                    } else {
                        natural += 1;
                    }
                }
            });
        }
        assert!(natural > 0 && road > 0 && bored > 0, "natural {natural}, road {road}, bored {bored}");
    }

    /// Fails where a range of columns round one of `places` is answered other than its columns one by one. Returns
    /// how many of the ranges had a column without land.
    pub(super) fn ranges_answer_as_their_columns(
        store: &crate::world::store::ChunkStore,
        table: &MorkBlockTable,
        places: &[(&str, [i32; 2])],
    ) -> u32 {
        let solid = |b| table.solid(b);
        let mut none = 0;
        for &(name, [px, pz]) in places {
            for [dx, dz] in columns([-5, -5], [3, 3]) {
                for [wide, deep] in [[1, 1], [2, 3], [5, 5], [6, 2]] {
                    let low = [px + dx, pz + dz];
                    let high = [low[0] + wide - 1, low[1] + deep - 1];
                    let each = columns(low, [high[0] + 1, high[1] + 1]).map(|[x, z]| store.land_top(x, z, solid));
                    let want = { each }.try_fold(i32::MIN, |most, top| (top != NO_TOP).then(|| most.max(top)));
                    none += u32::from(want.is_none());
                    assert_eq!(store.land_top_over(low, high, solid), want, "{name}: {low:?} to {high:?}");
                }
            }
        }
        none
    }

    /// Fails if a range of columns is answered other than its columns one by one over natural land, a road, a
    /// tunnel's hill, inside a house, at its wall and under its eaves, in ranges that cross a cell's side and a map
    /// square's side. The porch and the chimney are `porch_tests`'.
    #[test]
    fn a_range_of_columns_has_the_land_that_its_columns_have_one_by_one() {
        let (map, table, squares, mut store) = new_ground();
        let pitched = find_house(&map, &squares, false, 2);
        let village = square_of_voxel(-692, 316);
        let tunnel = square_of_voxel(-477, 4204);
        let around = (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| [village[0] + dx, village[1] + dz]));
        squares.attach(&mut store, &around.chain([tunnel]).collect::<Vec<_>>());
        let side = SQUARE as i32;
        let (mut road, mut bored) = (None, None);
        for sq in [village, tunnel] {
            squares.make(sq);
            squares.read(sq, |built| {
                let low = [sq[0] as i32 * side, sq[1] as i32 * side];
                for [x, z] in columns(low, [low[0] + side, low[1] + side]).step_by(127) {
                    let (wide_x, wide_z) = (i64::from(x), i64::from(z));
                    if built.buildings.iter().any(|b| b.contains_column(x, z)) {
                        continue;
                    }
                    if built.list.foot(&map, squares.seed(), wide_x, wide_z).has_bores() {
                        bored = bored.or(Some([x, z]));
                    } else if built.list.tread(&map, wide_x, wide_z).is_some() {
                        road = road.or(Some([x, z]));
                    }
                }
            });
        }
        let house = &pitched.0.placed;
        let (low, high) = (house.footprint_min_xz(), house.footprint_max_xz());
        // The village's square ends at x = 0 and at z = 0.
        let places = [
            ("natural", [-700, 900]),
            ("road", road.expect("a road")),
            ("tunnel", bored.expect("a bore")),
            ("inside", low),
            ("wall", high),
            ("eaves", [low[0] - i32::from(house.overhang), low[1] - 1]),
            ("square side x", [0, 700]),
            ("square side z", [-700, 0]),
            ("square corner", [0, 0]),
        ];
        ranges_answer_as_their_columns(&store, &table, &places);
    }

    /// The street that the town's frames are timed on (`content/sets/town-street.ts`) is one: a road underfoot,
    /// nothing built on the 100 m that are walked, and houses ahead within the view.
    #[test]
    fn the_town_street_is_a_clear_road_among_houses() {
        use crate::content::{ServerLocal, SharedContent};

        let folder = mork_test_support::content::compiled("trial-town-street-walk");
        let shared = SharedContent::load(&folder).expect("the street's shared content loads");
        let local = ServerLocal::load(&folder, &shared).expect("the street's server content loads");
        let map = shared.map().expect("the street keeps the map");
        let seed = local.server.world.terrain_seed;
        let squares = TestSquares::new(map.clone(), seed);
        let (x, z) = (local.server.players.spawn_x, local.server.players.spawn_z);
        let square = square_of_voxel(x, z);
        squares.make(square);
        squares.read(square, |built| {
            for along in z..z + 180 {
                let shut = built.buildings.iter().any(|b| {
                    (b.bounds_min[0] - 2..b.bounds_max[0] + 2).contains(&x)
                        && (b.bounds_min[2] - 2..b.bounds_max[2] + 2).contains(&along)
                });
                assert!(!shut, "a building stands on the walk at ({x}, {along})");
            }
            // The asphalt road, level, from the player's feet to the walk's end: a road that only crosses the
            // walk would do for none of the runs.
            let mut heights = BTreeSet::new();
            for along in z..=z + 200 {
                let road = built.list.tread(&map, i64::from(x), i64::from(along)).expect("the walk is on a road");
                assert_eq!(road.kind, 0, "the asphalt road at ({x}, {along})");
                heights.insert(road.height);
            }
            assert_eq!(heights.len(), 1, "the road is level: {heights:?}");
            let ahead = built.buildings.iter().filter(|b| {
                let (dx, dz) = (b.bounds_min[0] - x, b.bounds_min[2] - z);
                dz > 0 && dx * dx + dz * dz < 256 * 256
            });
            let ahead = ahead.count();
            assert!(ahead >= 25, "{ahead} houses stand ahead within 128 m");
        });
    }

    /// Four feet of ground without bores, at these heights in voxels.
    fn feet_at(built: SquareView<'_>, map: &Map, heights: [i64; 4]) -> [Foot; 4] {
        let foot = built.list.foot(map, TEST_SEED, 0, 0);
        assert!(!foot.has_bores(), "no tunnel at the world's middle");
        heights.map(|height| {
            let mut foot = foot;
            foot.ground = height * Q;
            foot
        })
    }

    /// A column says of its rows what the depths the mesh is drawn from say, on any land.
    #[test]
    fn a_column_is_as_the_depths_at_its_cells_corners_say_however_steep() {
        let (_, _, squares) = base_squares();
        squares.make([0, 0]);
        let map = squares.map();
        squares.read([0, 0], |built| {
            for rise in [0, 3, 12, 60, 120, 125, 130, 400, 1500] {
                for heights in [[0, 0, rise, rise], [rise, 0, 0, 0], [0, rise, rise, 0], [rise, rise, 0, rise]] {
                    let feet = feet_at(built, map, heights);
                    for local in (0..4).flat_map(|z| (0..4).map(move |x| [x, z])) {
                        let column = Column::new(&feet, local, false);
                        for y in -2..rise as i32 + 2 {
                            let (corners, voxel) = column.within_cell(y);
                            let filled = cell_filled(corners, voxel);
                            assert_eq!(column.filled(y), filled, "row {y} of {local:?} of {heights:?}");
                            let cut = voxel_straddles_surface(corners, voxel[0], voxel[1], voxel[2]);
                            assert!(!filled || column.surface_cuts(y) >= cut, "row {y} of {local:?} of {heights:?}");
                        }
                    }
                }
            }
        });
    }

    /// The land between a cell's corners goes by its two triangles, and the skin with it. On a saddle that
    /// is far from the mean of the four corners, on one diagonal above it and on the other below.
    #[test]
    fn subsoil_lies_right_under_the_skin_of_a_saddle_as_deep_as_anywhere() {
        let (wg, _, squares) = base_squares();
        squares.make([0, 0]);
        let map = squares.map();
        squares.read([0, 0], |built| {
            for heights in [[32, 0, 0, 32], [0, 32, 32, 0], [32, 32, 32, 32]] {
                let feet = feet_at(built, map, heights);
                // The land in 8ths of a voxel, at a place counted in halves of a voxel from the cell's corner.
                let [low, along_x, along_z, far] = heights;
                let land = |x: i64, z: i64| {
                    let sides = if x >= z {
                        (along_x - low) * x + (far - along_x) * z
                    } else {
                        (along_z - low) * z + (far - along_z) * x
                    };
                    low * 8 + sides
                };
                let rows_to = |eighths: i64| -(-eighths).div_euclid(8) as i32;
                // The columns whose neighbours are of the same cell, and so of these feet too.
                for local in [[1, 1], [2, 1], [1, 2], [2, 2]] {
                    let column = Column::new(&feet, local, false);
                    let mut sampler = ColumnSampler::new(&wg, map, built, TEST_SEED, local, column);
                    let beside = |side: [i32; 2]| [0, 1].map(|axis| local[axis] + side[axis]);
                    sampler.beside = Some(SIDES.map(|side| Column::new(&feet, beside(side), false)));
                    let top = (-1..=32).rev().find(|&y| sampler.column.filled(y)).expect("ground");
                    let mut layers: Vec<(MorkBlockId, i32)> = Vec::new();
                    for y in (top - 40..=top).rev() {
                        let block = sampler.natural_block(y, y == top);
                        match layers.last_mut() {
                            Some((last, rows)) if *last == block => *rows += 1,
                            _ => layers.push((block, 1)),
                        }
                    }
                    let [(skin, skin_rows), (under, rows), (last, _)] = layers[..] else {
                        panic!("three layers at {local:?} of {heights:?}, not {layers:?}");
                    };
                    assert_eq!([skin, under, last], [wg.surface, wg.subsoil, wg.rock], "{local:?} of {heights:?}");
                    assert_eq!(rows, wg.shape.subsoil_depth, "rows of subsoil at {local:?} of {heights:?}");

                    // The skin goes down to the lowest corner, or to a row over where a side is bared.
                    let [x, z] = local.map(|n| 2 * i64::from(n));
                    let corner = [[0, 0], [2, 0], [0, 2], [2, 2]].map(|[dx, dz]| rows_to(land(x + dx, z + dz)) - 1);
                    let bared =
                        SIDES.map(|[dx, dz]| rows_to(land(x + 1 + 2 * i64::from(dx), z + 1 + 2 * i64::from(dz)) + 4));
                    let lowest = corner.into_iter().chain(bared).min().expect("corners");
                    assert_eq!(skin_rows, top - lowest + 1, "rows of skin at {local:?} of {heights:?}");
                }
            }
        });
    }

    /// Whether a chunk is all rock is not for its own nodes to tell: where the land falls away right beside
    /// it, the blocks at its side are the ground's skin, however deep the chunk lies under its own land.
    #[test]
    fn a_chunk_beside_a_sheer_fall_is_not_all_rock() {
        let (wg, _, squares) = base_squares();
        squares.make([0, 0]);
        let map = squares.map();
        let low = ChunkPos::new(0, 0, 0).voxel(0);
        squares.read([0, 0], |built| {
            let [land, fallen, _, _] = feet_at(built, map, [24, -600, 0, 0]);
            for (side, falls) in SIDES.into_iter().flat_map(|side| [(side, true), (side, false)]) {
                let past = |node: [i32; 2]| {
                    let out = [0, 1].map(|axis| (node[axis] - 8) * side[axis]);
                    if falls && out.contains(&12) { fallen } else { land }
                };
                let near = NearFeet::around(low, &[land; 25], past, wg.shape.subsoil_depth);
                assert_eq!(near.buried, !falls, "at {side:?}, falling away: {falls}");
                // The middle of the chunk's side, where the block is seen from beside.
                let at: [i32; 2] = side.map(|step| [0, 8, 15][(step + 1) as usize]);
                let (feet, bored) = near.cell(at.map(|n| n.div_euclid(CELL)));
                let column = Column::new(&feet, at, bored);
                let mut sampler = ColumnSampler::new(&wg, map, built, TEST_SEED, at, column);
                sampler.may_bare_sides = near.bares_sides(at.map(|n| n.div_euclid(CELL)));
                sampler.beside = Some(near.columns_beside(at));
                let block = sampler.natural_block(8, false);
                assert_eq!(block, if falls { wg.surface } else { wg.rock }, "at {side:?}, falling away: {falls}");
            }
        });
    }

    /// Deep under sheer ground and under a tunnel a chunk is rock unasked, as it is under any other, and
    /// from there up to the surface each voxel is what it is when it is asked for alone.
    #[test]
    fn chunks_under_sheer_ground_and_tunnels_are_as_their_voxels_asked_alone() {
        let (wg, table, squares) = base_squares();
        squares.make([-1, 2]);
        let map = squares.map();
        let edge = EDGE as i32;
        let ring = |n: i32| (0..edge).flat_map(move |i| [[i, n], [n, i]]);
        let columns: BTreeSet<[i32; 2]> = [0, 5, edge - 1].into_iter().flat_map(ring).collect();
        let (mut buried_sheer, mut buried_bored, mut asked) = (0, 0, 0);
        squares.read([-1, 2], |built| {
            for [cx, cz] in (263..=271).flat_map(|cz| (-28..=-22).map(move |cx| [cx, cz])) {
                let near = |cy: i32| {
                    let pos = ChunkPos::new(cx, cy, cz);
                    let own = chunk_feet(map, built, TEST_SEED, pos);
                    let past = |node| foot_near(map, built, TEST_SEED, node);
                    (pos, NearFeet::around(pos.voxel(0), &own, past, wg.shape.subsoil_depth))
                };
                let (_, any) = near(0);
                let bored = any.feet.iter().any(|foot| foot.has_bores());
                let sheer = (0..4).any(|z| (0..4).any(|x| bares_sides(&any.cell([x, z]).0, false)));
                if !bored && !sheer {
                    continue;
                }
                let grounds = any.feet.map(|foot| foot.ground.div_euclid(Q) as i32);
                let [low, high] = [grounds.iter().min(), grounds.iter().max()].map(|g| *g.expect("nodes"));
                let mut found = false;
                for cy in (low.div_euclid(edge) - 5..=high.div_euclid(edge)).rev() {
                    let (pos, near) = near(cy);
                    let mut chunk = air();
                    generate_map_chunk(&wg, &table, map, built, TEST_SEED, pos, &mut chunk);
                    if near.buried {
                        assert!(chunk.iter().all(|voxel| voxel.block() == wg.rock), "{pos:?} is all rock");
                        found = true;
                    }
                    // Every other column, and of rock unasked every sixth, which a bore or a slope is too wide to slip
                    // through: others in each chunk, so that all of them are asked somewhere.
                    let step = if near.buried { 6 } else { 2 };
                    for &[x, z] in columns.iter().skip((cx + cy + cz).rem_euclid(step) as usize).step_by(step as usize)
                    {
                        for y in 0..edge {
                            let index = local_index(x as usize, y as usize, z as usize);
                            let v = pos.voxel(index);
                            let alone = map_voxel_at(&wg, map, built, TEST_SEED, v);
                            assert_eq!(chunk[index], alone, "{v:?}");
                            asked += 1;
                        }
                    }
                }
                assert!(found, "no chunk under [{cx}, {cz}] is told to be all rock");
                buried_bored += usize::from(bored);
                buried_sheer += usize::from(sheer);
            }
        });
        assert!(buried_sheer > 2 && buried_bored > 10, "{buried_sheer} sheer and {buried_bored} bored, {asked} voxels");
    }

    /// A chunk is filled with rock unasked only where no row of it is subsoil: at the depth where that
    /// begins, and a row over and under it, every voxel is what it is when it is asked for alone. Content
    /// may set the subsoil's depth, and how near the ground such a chunk lies goes by it.
    #[test]
    fn a_chunk_just_deep_enough_to_be_all_rock_is_as_its_voxels_asked_alone() {
        const ENOUGH: usize = 24;
        let (mut wg, table, squares) = base_squares();
        squares.make([0, 0]);
        let map = squares.map();
        let depths = [wg.shape.subsoil_depth, 4, 9];
        // For each depth, and for a chunk whose top row is a row under, at or a row over where the subsoil may reach to.
        let mut seen = [[[0; 2]; 3]; 3];
        squares.read([0, 0], |built| {
            // All over the square, in steps that share no factor with its 64 by 64 chunks.
            for (cx, cz) in (0..64 * 64).map(|i| i * 1_237 % (64 * 64)).map(|i| (i % 64, i / 64)) {
                if seen.as_flattened().iter().all(|chunks| chunks.iter().sum::<usize>() >= ENOUGH) {
                    break;
                }
                let feet = chunk_feet(map, built, TEST_SEED, ChunkPos::new(cx, 0, cz));
                let lowest = feet.iter().map(|foot| foot.ground).min().expect("feet").div_euclid(Q) as i32;
                for (depth, seen) in depths.into_iter().zip(&mut seen) {
                    wg.shape.subsoil_depth = depth;
                    // The low row of a chunk with its top row where the subsoil may just reach to.
                    let deep = lowest - depth - EDGE as i32;
                    let Some(low_y) = (deep - 1..=deep + 1).find(|low_y| low_y.rem_euclid(EDGE as i32) == 0) else {
                        continue;
                    };
                    let seen = &mut seen[(low_y - deep + 1) as usize];
                    if seen.iter().sum::<usize>() >= ENOUGH {
                        continue;
                    }
                    let pos = ChunkPos::new(cx, low_y / EDGE as i32, cz);
                    let mut blocks = air();
                    generate_map_chunk(&wg, &table, map, built, TEST_SEED, pos, &mut blocks);
                    for (i, &voxel) in blocks.iter().enumerate() {
                        // Under the top two rows it is rock either way, and asking takes long.
                        if local_xyz(i).1 >= EDGE - 2 {
                            let alone = map_voxel_at(&wg, map, built, TEST_SEED, pos.voxel(i));
                            assert_eq!(voxel, alone, "{:?}, subsoil {depth} deep", pos.voxel(i));
                        }
                    }
                    seen[usize::from(blocks.iter().any(|voxel| voxel.block() == wg.subsoil))] += 1;
                }
            }
        });
        for rows in seen {
            assert!(rows.iter().all(|chunks| chunks.iter().sum::<usize>() >= ENOUGH), "chunks at each row: {seen:?}");
            let of = [0, 1].map(|kind| rows.iter().map(|chunks| chunks[kind]).sum::<usize>());
            assert!(of.iter().all(|&chunks| chunks > 20), "all rock, and with subsoil: {seen:?}");
        }
    }

    /// Whether a 2 m cell is steeper than a walker takes on the steeper of its two sides.
    fn too_steep_to_walk(feet: &[Foot; 4]) -> bool {
        cell_max_slope_sq(feet.map(|f| f.ground)) > cell_limit_sq(Limit::FIFTY_DEGREES)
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

    /// Why an audit of the ground passes over a voxel of its surface, or a column.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum LeftOut {
        /// It, or the voxel that owns it, is a building's.
        Building,
        /// A road's tread goes over the column.
        Road,
        /// The rock round a tunnel begins in the column before all of its subsoil has room, or beside it.
        Tunnel,
        /// A sliver that only edges join to the rest of the ground.
        NoOwner,
        /// A sliver whose owner is there no more.
        OwnerIsAir,
        /// Of the gentle columns one in five is dug down.
        Spread,
    }

    /// What the ground's skin is of at a voxel.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum Skin {
        Land,
        Road,
        /// The rock round a tunnel.
        Tunnel,
    }

    #[derive(Debug, Default)]
    struct BankAudit {
        walkable_cells: usize,
        steep_cells: usize,
        /// Voxels that the ground's surface goes through; `skin` and `passed_over` say what became of each.
        surface: usize,
        skin: usize,
        skin_over_bore: usize,
        skin_of_another_square: usize,
        /// Slivers whose owner lies in a country with another surface than their own column's, by the owner's.
        skin_over_border: BTreeMap<MorkBlockId, usize>,
        skin_of_road: usize,
        /// Slivers drawn as another block than their own place would say, by what that and their owner's are of.
        skin_of_another: BTreeMap<(Skin, Skin), usize>,
        tunnel_wall: usize,
        tunnel_roof: usize,
        passed_over: BTreeMap<LeftOut, usize>,
        /// Voxels, the ones that own them, and what those are of though the skin is of something else.
        skin_wrong: Vec<(VoxelPos, VoxelPos, MorkBlockId)>,
        /// Slivers, their owners, what those are of, and what was told of the sliver without the owner's chunk.
        told_wrong: Vec<(VoxelPos, VoxelPos, MorkBlockId, MorkBlockId)>,
        columns: usize,
        /// Digs down gentle columns and down steep ones, by the surface of the country.
        gentle_digs: BTreeMap<MorkBlockId, usize>,
        steep_digs: BTreeMap<MorkBlockId, usize>,
        digs_over_bore: usize,
        undug: BTreeMap<LeftOut, usize>,
        layers_wrong: Vec<(VoxelPos, Vec<(MorkBlockId, usize)>)>,
    }

    /// Generated chunks of the map, and what the map says of any column in them.
    struct AuditPatch<'a> {
        wg: &'a MorkWorldgen,
        squares: &'a TestSquares,
        chunks: BTreeMap<ChunkPos, (Box<Blocks>, ChunkGround)>,
        /// The feet of each cell, by its lowest corner, once asked for.
        cells: RefCell<BTreeMap<[i32; 2], [Foot; 4]>>,
    }

    impl facets::Ground for AuditPatch<'_> {
        fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
            self.chunks.get(&at).map(|(_, ground)| ground)
        }
    }

    impl AuditPatch<'_> {
        /// Asks the map square that holds the column `[x, z]`.
        fn ask<R>(&self, [x, z]: [i32; 2], question: impl FnOnce(SquareView<'_>) -> R) -> R {
            self.squares.read(square_of_voxel(x, z), question)
        }

        fn feet(&self, [x, z]: [i32; 2]) -> [Foot; 4] {
            let feet = || self.ask([x, z], |built| column_feet(self.squares.map(), built, self.squares.seed(), [x, z]));
            *self.cells.borrow_mut().entry(cell_low([x, z])).or_insert_with(feet)
        }

        fn block(&self, at: VoxelPos) -> MorkBlockId {
            self.chunks[&at.chunk()].0[at.index()].block()
        }

        fn layers(&self, at: [i32; 2]) -> Layers {
            let [x, z] = at.map(i64::from);
            self.ask(at, |built| built.list.layers(self.squares.map(), self.squares.seed(), x, z))
        }

        /// Whether a building has its say at `at`, whose block there is then not the ground's.
        fn is_built_at(&self, at: VoxelPos) -> bool {
            let low = cell_low_ground_y(&self.feet([at.x, at.z]));
            self.ask([at.x, at.z], |built| {
                sample_buildings_at(&built, &self.squares.map().buildings, at.x, at.y, at.z, low).is_some()
            })
        }

        /// What the ground's skin is of at `at`: a road's tread, the rock round a tunnel, or what its country has
        /// for a surface.
        fn skin_at(&self, at: VoxelPos) -> (Skin, MorkBlockId) {
            let map = self.squares.map();
            let road = self.ask([at.x, at.z], |built| built.list.tread(map, i64::from(at.x), i64::from(at.z)));
            let open = !Column::new(&self.feet([at.x, at.z]), [at.x, at.z], true).filled(at.y + 1);
            let on_road = road
                .filter(|_| open)
                .filter(|road| ((i64::from(at.y) + 1) * Q - road.height).abs() <= TREAD_SPREAD * Q);
            if let Some(road) = on_road {
                (Skin::Road, map.roads[road.kind].surface)
            } else if feet_bore_cut(&self.feet([at.x, at.z]), at.y) {
                (Skin::Tunnel, self.wg.rock)
            } else {
                (Skin::Land, self.layers([at.x, at.z]).surface)
            }
        }

        /// Judges a voxel that the ground's surface goes through: what shows there, its own block or the
        /// one of the voxel that owns it, is what the ground's skin is of there. For a sliver that is also what
        /// is told of it without the chunk of its owner, whatever the owner is.
        fn judge_skin(&self, at: VoxelPos, audit: &mut BankAudit) {
            audit.surface += 1;
            let mut pass_over = |why| *audit.passed_over.entry(why).or_default() += 1;
            if self.is_built_at(at) {
                return pass_over(LeftOut::Building);
            }
            let filled = |v: VoxelPos| self.chunks[&v.chunk()].1.filled(local_xyz(v.index()).into());
            let of = match sliver_owner(self, at) {
                _ if filled(at) => at,
                SliverOwner::Owned(owner) if owner == at => return pass_over(LeftOut::NoOwner),
                SliverOwner::Owned(owner) => owner,
                SliverOwner::Unloaded(needed) => panic!("the audit holds every chunk round {at:?}, not {needed:?}"),
            };
            let id = self.block(of);
            let (kind, wanted) = self.skin_at(of);
            if of != at {
                let told = self.ask([at.x, at.z], |built| {
                    let (map, seed) = (self.squares.map(), self.squares.seed());
                    generated_sliver_block(self.wg, map, built, seed, at, &|_| None)
                });
                if told != if id == AIR { wanted } else { id } {
                    audit.told_wrong.push((at, of, id, told));
                }
                let (own_kind, own) = self.skin_at(at);
                if own != id {
                    *audit.skin_of_another.entry((own_kind, kind)).or_default() += 1;
                }
            }
            if id == AIR {
                return pass_over(LeftOut::OwnerIsAir);
            }
            if self.is_built_at(of) {
                return pass_over(LeftOut::Building);
            }
            if id != wanted {
                audit.skin_wrong.push((at, of, id));
            }
            if of != at && [self.skin_at(at).0, kind] == [Skin::Land; 2] && self.skin_at(at).1 != id {
                *audit.skin_over_border.entry(id).or_default() += 1;
            }
            audit.skin += 1;
            if kind == Skin::Road {
                audit.skin_of_road += 1;
                return;
            }
            let (feet, bored) = (self.feet([of.x, of.z]), kind == Skin::Tunnel);
            let square = |v: VoxelPos| square_of_voxel(v.x, v.z);
            audit.skin_of_another_square += usize::from(square(of) != square(at));
            if !bored {
                audit.skin_over_bore += usize::from(feet.iter().any(|foot| foot.has_bores()));
            } else if !filled(VoxelPos::new(at.x, at.y - 1, at.z)) && filled(VoxelPos::new(at.x, at.y + 1, at.z)) {
                audit.tunnel_roof += 1;
            } else {
                audit.tunnel_wall += 1;
            }
        }

        /// The first row of a tunnel's rock on the way down from `top` in the column, or beside it.
        fn tunnel_under(&self, [x, z]: [i32; 2], top: i32) -> Option<i32> {
            let near = [[0, 0], [-1, 0], [1, 0], [0, -1], [0, 1]].map(|[dx, dz]| self.feet([x + dx, z + dz]));
            let bored = near.iter().flatten().any(|foot| foot.has_bores());
            (MIN_Y..=top).rev().filter(|_| bored).find(|&y| near.iter().any(|feet| feet_bore_cut(feet, y)))
        }

        /// Whether the skin and all the subsoil have room over `row`, wherever in the cells round the column
        /// the land is lowest. The skin goes no deeper than the row under that.
        fn has_room_over(&self, [x, z]: [i32; 2], row: i32) -> bool {
            let near = [[0, 0], [-1, 0], [1, 0], [0, -1], [0, 1]].map(|[dx, dz]| self.feet([x + dx, z + dz]));
            let lowest = near.iter().flatten().map(|foot| foot.ground.div_euclid(Q) as i32).min().expect("feet");
            lowest - 1 - self.wg.shape.subsoil_depth > row
        }

        /// Digs straight down from the top of a column of natural ground: its country's surface first, then as
        /// much of its subsoil as there is to be, then rock, however steep the cell is and whatever lies beside
        /// it. Over a tunnel the dig ends where the tunnel's own rock begins.
        fn judge_dig(&self, [x, z]: [i32; 2], steep: bool, audit: &mut BankAudit) {
            audit.columns += 1;
            let seed = self.squares.seed();
            let map = self.squares.map();
            let (mut layers, top) = (Vec::<(MorkBlockId, usize)>::new(), self.column_top([x, z]));
            let building = self.ask([x, z], |built| built.buildings.iter().any(|b| b.contains_column(x, z)));
            let road = self.ask([x, z], |built| built.list.tread(map, i64::from(x), i64::from(z)).is_some());
            let tunnel = self.tunnel_under([x, z], top);
            let why = if building {
                Some(LeftOut::Building)
            } else if road {
                Some(LeftOut::Road)
            } else {
                tunnel.filter(|&row| !self.has_room_over([x, z], row)).map(|_| LeftOut::Tunnel)
            };
            if let Some(why) = why {
                *audit.undug.entry(why).or_default() += 1;
                return;
            }
            // Down until a layer, the rock if all is well, goes on for longer than any mix-up of them would.
            for y in (tunnel.map_or(MIN_Y, |row| row + 1)..=top).rev() {
                let id = self.ask([x, z], |built| map_block_at(self.wg, map, built, seed, VoxelPos::new(x, y, z)));
                match layers.last_mut() {
                    Some((of, rows)) if *of == id => *rows += 1,
                    _ => layers.push((id, 1)),
                }
                if layers.last().is_some_and(|&(_, rows)| rows >= 24) {
                    break;
                }
            }
            let Layers { surface, subsoil } = self.layers([x, z]);
            let subsoil_rows = self.wg.shape.subsoil_depth as usize;
            if tunnel.is_some() {
                // There may be no other rock between the subsoil and the tunnel's.
                layers.push((self.wg.rock, 1));
                layers.dedup_by_key(|&mut (id, _)| id);
                audit.digs_over_bore += 1;
            }
            let as_wanted = match layers[..] {
                // Rock from the skin down shows no layers.
                [(all, _)] => [surface, subsoil, self.wg.rock] == [all; 3],
                [(skin, _), below, (rock, _)] => {
                    skin == surface && below == (subsoil, subsoil_rows) && rock == self.wg.rock
                }
                _ => false,
            };
            if !as_wanted {
                audit.layers_wrong.push((VoxelPos::new(x, top, z), layers));
            }
            let digs = if steep { &mut audit.steep_digs } else { &mut audit.gentle_digs };
            *digs.entry(surface).or_default() += 1;
        }

        fn column_top(&self, [x, z]: [i32; 2]) -> i32 {
            let (map, seed) = (self.squares.map(), self.squares.seed());
            self.ask([x, z], |built| map_column_top(self.wg, map, built, seed, x, z, |b| b != AIR))
        }
    }

    /// Audits the ground of all chunks of the columns `within`, with the chunks round these generated
    /// too: every voxel that its surface goes through, and a dig down every steep column and every fifth gentle one, so
    /// that each place in a cell and in a chunk comes up.
    fn audit_patch(
        wg: &MorkWorldgen,
        table: &MorkBlockTable,
        squares: &TestSquares,
        within: [std::ops::RangeInclusive<i32>; 2],
        audit: &mut BankAudit,
    ) {
        let (map, seed) = (squares.map(), squares.seed());
        let mut patch = AuditPatch { wg, squares, chunks: BTreeMap::new(), cells: RefCell::default() };
        let [xs, zs] = within;
        let columns = |over: i32| {
            let xs = xs.start() - over..=xs.end() + over;
            (zs.start() - over..=zs.end() + over).flat_map(move |z| xs.clone().map(move |x| (x, z)))
        };
        let mut judged = Vec::new();
        for (cx, cz) in columns(0) {
            let sq = square_of(ChunkPos::new(cx, 0, cz));
            squares.make(sq);
            let [low_x, low_z] = [cx, cz].map(|c| c * EDGE as i32);
            let (mut low, mut high) = (i32::MAX, i32::MIN);
            patch.ask([low_x, low_z], |built| {
                for foot in chunk_feet(map, built, seed, ChunkPos::new(cx, 0, cz)) {
                    let top = foot.ground.div_euclid(Q) as i32;
                    (low, high) = (low.min(top), high.max(top));
                    if foot.has_bores() {
                        low = (top - 128..top).find(|&y| foot.depth(i64::from(y)) <= 0).map_or(low, |y| low.min(y));
                    }
                }
                let edge = EDGE as i32;
                let within = |b: &&BuiltBuilding| {
                    boxes_overlap_xz(
                        [b.bounds_min[0], b.bounds_min[2]],
                        [b.bounds_max[0], b.bounds_max[2]],
                        [low_x, low_z],
                        [low_x + edge, low_z + edge],
                    )
                };
                for building in built.buildings.iter().filter(within) {
                    (low, high) = (low.min(building.bounds_min[1]), high.max(building.top_y()));
                }
            });
            let [low, high] = [low - 1, high + 1].map(|y| y.div_euclid(EDGE as i32));
            judged.extend((low..=high).map(|cy| ChunkPos::new(cx, cy, cz)));
        }
        let [low, high] = [judged.iter().map(|c| c.y).min(), judged.iter().map(|c| c.y).max()];
        for (cx, cz) in columns(1) {
            let sq = square_of(ChunkPos::new(cx, 0, cz));
            squares.make(sq);
            for cy in low.expect("chunks") - 1..=high.expect("chunks") + 1 {
                let pos = ChunkPos::new(cx, cy, cz);
                let mut blocks = air();
                let ground =
                    squares.read(sq, |built| generate_map_chunk(wg, table, map, built, seed, pos, &mut blocks));
                patch.chunks.insert(pos, (blocks, ground));
            }
        }

        for &pos in &judged {
            let ground = &patch.chunks[&pos].1;
            for cell in (0..facets::CELLS).filter(|cell| (ground.solid_cells() | ground.open_cells()) >> cell & 1 == 0)
            {
                let corners = ground.cell_depths(cell);
                let [x, z, y] = [cell % 4, cell / 4 % 4, cell / 16].map(|n| n * facets::CELL_VOXELS);
                let low = pos.voxel(local_index(x, y, z));
                let steep = too_steep_to_walk(&patch.feet([low.x, low.z]));
                *if steep { &mut audit.steep_cells } else { &mut audit.walkable_cells } += 1;
                for [lx, ly, lz] in (0..64).map(|i| [i % 4, i / 16, i / 4 % 4]) {
                    if voxel_straddles_surface(corners, lx, ly, lz) {
                        patch.judge_skin(pos.voxel(local_index(x + lx, y + ly, z + lz)), audit);
                    }
                }
            }
        }
        for (cx, cz) in columns(0) {
            for (dx, dz) in (0..EDGE as i32).flat_map(|z| (0..EDGE as i32).map(move |x| (x, z))) {
                let at = [cx * EDGE as i32 + dx, cz * EDGE as i32 + dz];
                let steep = too_steep_to_walk(&patch.feet(at));
                if steep || (at[0] + 2 * at[1]).rem_euclid(5) == 0 {
                    patch.judge_dig(at, steep, audit);
                } else {
                    audit.columns += 1;
                    *audit.undug.entry(LeftOut::Spread).or_default() += 1;
                }
            }
        }
    }

    #[test]
    fn layers_decide_what_ground_is_of_however_steep_across_three_seeds() {
        let shared = base_shared();
        let table = base_blocks();
        let mut wg = shared.worldgen();
        wg.faceted = 1;
        let map = shared.map().expect("base content has a map");
        let squares = [TEST_SEED, 42, 77_777].map(|seed| TestSquares::new(map.clone(), seed));
        let village = [-1, 0];
        squares[0].make(village);
        let building = squares[0].read(village, |built| {
            let placed = &built.buildings.first().expect("village square [-1, 0] has a placed building").placed;
            [(placed.origin[0], placed.out_w), (placed.origin[2], placed.out_d)]
                .map(|(low, size)| (low + i32::from(size) / 2).div_euclid(EDGE as i32))
        });
        let mut audit = BankAudit::default();
        for (squares, within) in [
            // Hills with a tunnel's mouth, and two more places with banks.
            (&squares[0], [-27..=-23, 264..=270]),
            (&squares[1], [-96..=-92, 366..=370]),
            (&squares[2], [479..=483, 262..=266]),
            (&squares[0], building.map(|c| c..=c)),
            // A bank that goes over the border of two map squares.
            (&squares[1], [-170..=-166, -18561..=-18560]),
            // Slopes over the border of a country of rock and one of grass, and over patches of each in the other, so
            // steep that grass owns a sliver on rock and rock one on grass.
            (&squares[0], [-291..=-290, 297..=298]),
            (&squares[0], [293..=294, -443..=-442]),
            (&squares[0], [312..=314, -433..=-430]),
        ] {
            let before = (audit.steep_cells, audit.skin_of_another_square);
            let over_the_border = *within[1].start() == -18561;
            let label = format!("{within:?}");
            let one_column = within[0].start() == within[0].end();
            audit_patch(&wg, &table, squares, within, &mut audit);
            // Each patch is of its kind still, so that a move of the world is told of here.
            assert!(one_column || audit.steep_cells > before.0, "no bank at {label}");
            assert!(
                !over_the_border || audit.skin_of_another_square > before.1 + 10,
                "no bank over a border at {label}"
            );
        }
        assert_eq!(audit.skin_wrong, [], "the ground's whole skin is of its country's surface, steep or not");
        assert_eq!(audit.told_wrong, [], "a sliver is told as its owner is, held or not");
        assert_eq!(audit.layers_wrong, [], "a dig meets the country's surface, then its subsoil, then rock");

        // Each of them was looked at, or passed over for one of the reasons there are, and not too often.
        let passed_over = |why| audit.passed_over.get(&why).copied().unwrap_or(0);
        let undug = |why| audit.undug.get(&why).copied().unwrap_or(0);
        let digs = |of: &BTreeMap<MorkBlockId, usize>| of.values().sum::<usize>();
        assert_eq!(audit.surface, audit.skin + audit.passed_over.values().sum::<usize>(), "{audit:?}");
        assert_eq!(
            audit.columns,
            digs(&audit.gentle_digs) + digs(&audit.steep_digs) + audit.undug.values().sum::<usize>()
        );
        assert_eq!(audit.columns, (35 + 25 + 25 + 1 + 10 + 4 + 4 + 12) * EDGE * EDGE);
        assert!(audit.skin * 10 > audit.surface * 9, "{audit:?}");
        assert!(passed_over(LeftOut::Building) > 0 && audit.skin_of_road > 1_000, "{audit:?}");
        let of_another = |at, of| audit.skin_of_another.get(&(at, of)).copied().unwrap_or(0);
        assert!(of_another(Skin::Land, Skin::Tunnel) > 0, "{audit:?}");
        assert!(passed_over(LeftOut::NoOwner) * 50 < audit.surface, "{audit:?}");
        assert_eq!(passed_over(LeftOut::OwnerIsAir), 0, "{audit:?}");
        assert!(undug(LeftOut::Building) > 0 && undug(LeftOut::Road) > 0, "{audit:?}");
        assert!(undug(LeftOut::Tunnel) * 3 < audit.columns - undug(LeftOut::Spread), "{audit:?}");

        assert!(audit.walkable_cells > 1_000 && audit.steep_cells > 200, "{audit:?}");
        assert!(digs(&audit.gentle_digs) > 4_000 && digs(&audit.steep_digs) > 100, "{audit:?}");
        for surface in [wg.surface, wg.rock] {
            let of = |counts: &BTreeMap<MorkBlockId, usize>| counts.get(&surface).copied().unwrap_or(0);
            assert!(of(&audit.gentle_digs) > 1_000 && of(&audit.steep_digs) > 100, "{surface}: {audit:?}");
            assert!(of(&audit.skin_over_border) > 0, "{surface}: {audit:?}");
        }
        assert!(audit.digs_over_bore > 1_000, "{audit:?}");
        assert!(audit.tunnel_wall > 1_000 && audit.tunnel_roof > 1_000, "{audit:?}");
        assert!(audit.skin_over_bore > 1_000 && audit.skin_of_another_square > 10, "{audit:?}");
    }

    /// Content's roads lie on level ground a little past their edges, so that nothing beside a sliver there is of
    /// another block. A road that levels nothing has slivers at its edges, owned from either side.
    #[test]
    fn a_sliver_at_the_edge_of_a_road_is_told_as_its_owner_is() {
        let (wg, table, squares) = base_squares();
        let mut map = squares.map().clone();
        map.roads.iter_mut().for_each(|road| road.cut = 1_000);
        let squares = TestSquares::new(map, TEST_SEED);
        let mut audit = BankAudit::default();
        for within in [[-514..=-514, -590..=-588], [-121..=-120, -691..=-690]] {
            audit_patch(&wg, &table, &squares, within, &mut audit);
        }
        assert_eq!((&audit.told_wrong[..], &audit.skin_wrong[..]), (&[][..], &[][..]));
        for sides in [(Skin::Land, Skin::Road), (Skin::Road, Skin::Land)] {
            assert!(audit.skin_of_another.get(&sides).is_some_and(|&slivers| slivers > 20), "{sides:?}: {audit:?}");
        }
    }

    /// Content's gravel is on its roads alone, so that a gravel road shows on every country's ground, and a dig in one
    /// meets what a dig beside it does under the skin.
    #[test]
    fn a_gravel_road_is_one_block_deep_over_the_ground_of_its_country() {
        let (wg, _, squares) = base_squares();
        let map = squares.map();
        let gravel = base_shared().blocks().id("mork.natural-world:gravel").expect("gravel");
        let layers = map.countries.iter().flat_map(|country| [country.layers, country.place_layers]);
        let mut ground = layers.flat_map(|of| [of.surface, of.subsoil]).chain([wg.rock]);
        assert!(ground.all(|block| block != gravel), "a country's ground is of gravel");
        // Its gravel road goes from a country of grass into one of rock.
        let square = [14, -3];
        squares.make(square);
        let mut dug = BTreeMap::<MorkBlockId, usize>::new();
        squares.read(square, |built| {
            let columns = |axis: usize| (0..SQUARE).step_by(16).map(move |n| square[axis] * SQUARE + n);
            for [x, z] in columns(0).flat_map(|x| columns(1).map(move |z| [x, z])) {
                let Some(road) = built.list.tread(map, x, z) else { continue };
                let feet = column_feet(map, built, TEST_SEED, [x as i32, z as i32]);
                if map.roads[road.kind].surface != gravel || feet.iter().any(|foot| foot.has_bores()) {
                    continue;
                }
                let top = map_column_top(&wg, map, built, TEST_SEED, x as i32, z as i32, |block| block != AIR);
                let block = |y| map_block_at(&wg, map, built, TEST_SEED, VoxelPos::new(x as i32, y, z as i32));
                assert_eq!(block(top), gravel, "the tread at {x} {z}");
                let Layers { surface, subsoil } = built.list.layers(map, TEST_SEED, x, z);
                // Where the road slopes, the skin goes a row deeper than its tread.
                let under = if block(top - 1) == surface { 2 } else { 1 };
                for down in under..under + 8 {
                    let wanted = if down - under < wg.shape.subsoil_depth { subsoil } else { wg.rock };
                    assert_eq!(block(top - down), wanted, "{down} rows under the tread at {x} {z}");
                }
                *dug.entry(surface).or_default() += 1;
            }
        });
        assert!([wg.surface, wg.rock].iter().all(|of| dug.get(of).is_some_and(|&digs| digs > 20)), "{dug:?}");
    }

    /// No building of content's stands where the ground beside it is steep. One that did would own slivers with its
    /// walls and its foundation, and leave some without an owner where a doorway is cleared.
    #[test]
    fn a_sliver_beside_a_building_is_told_as_the_building_s_block() {
        let (wg, _, squares) = base_squares();
        let (map, village, hills) = (squares.map(), [-1, 0], [-1, 2]);
        squares.make(village);
        squares.make(hills);
        let some = squares.read(village, |built| {
            let with_doors = |b: &BuiltBuilding| (*b, built.accesses_of(&map.buildings, b));
            built.buildings[..8].iter().map(with_doors).collect::<Vec<_>>()
        });
        let mut built = squares.read(hills, BuiltSquare::copy_of);
        let mut of = [0; 2];
        let corners = (4_230..4_320).step_by(10).flat_map(|z| (-440..-344).step_by(12).map(move |x| [x, z]));
        for ([x, z], (building, accesses)) in corners.zip(some.iter().cycle()) {
            let mut placed = building.placed;
            let ground = column_feet(map, built.view(), TEST_SEED, [x, z])[0].ground.div_euclid(Q) as i32;
            placed.origin = [x, ground, z];
            // Its landings and steps come along, which clear the ground over them.
            let moved = [0, 1, 2].map(|axis| placed.origin[axis] - building.placed.origin[axis]);
            let mut accesses = accesses.clone();
            for access in &mut accesses {
                let (out, along) = if matches!(access.outward, Dir::Px | Dir::Nx) { (0, 2) } else { (2, 0) };
                access.wall += moved[out];
                (access.lat_min, access.lat_max) = (access.lat_min + moved[along], access.lat_max + moved[along]);
                access.floor_y += moved[1];
                access.strip_walk_y.iter_mut().for_each(|y| *y += moved[1]);
            }
            built.doors.clear();
            let building = BuiltBuilding::new(placed, &accesses, &mut built.doors);
            let ([x0, y0, z0], [x1, y1, z1]) = (building.bounds_min, building.bounds_max);
            built.buildings = vec![building];
            let columns = (z0 - 1..=z1).flat_map(|z| (x0 - 1..=x1).map(move |x| [x, z]));
            let slivers = columns.flat_map(|[x, z]| {
                let column = Column::in_world(map, built.view(), TEST_SEED, [x, z]);
                (y0 - 1..=y1)
                    .filter(|&y| !column.filled(y) && column.surface_cuts(y) && holds_ground(&column, y))
                    .map(|y| VoxelPos::new(x, y, z))
                    .collect::<Vec<_>>()
            });
            for v in slivers {
                let sides = SLIVER_SIDES.map(|[dx, dy, dz]| VoxelPos::new(v.x + dx, v.y + dy, v.z + dz));
                let Some(owner) =
                    sides.into_iter().find(|n| Column::in_world(map, built.view(), TEST_SEED, [n.x, n.z]).filled(n.y))
                else {
                    continue;
                };
                let low = cell_low_ground_y(&column_feet(map, built.view(), TEST_SEED, [owner.x, owner.z]));
                let by = sample_buildings_at(&built.view(), &map.buildings, owner.x, owner.y, owner.z, low);
                let Some(by) = by.map(Voxel::block) else { continue };
                let told = generated_sliver_block(&wg, map, built.view(), TEST_SEED, v, &|_| None);
                let ground = natural_block_at(&wg, map, built.view(), TEST_SEED, owner);
                assert_eq!(told, if by == AIR { ground } else { by }, "the sliver at {v:?} of {owner:?}");
                of[usize::from(by == AIR)] += 1;
            }
        }
        assert!(of.iter().all(|&slivers| slivers > 20), "of a building's block, and of one it cleared: {of:?}");
    }

    /// Where the land is so sheer that a block well inside it owns a sliver at its side, the block may lie past a side of
    /// the square and in line with its corner. What it is of is told without the ground past the corner, which the square
    /// does not know, and as the square that it lies in has it.
    #[test]
    fn a_sliver_at_a_square_s_corner_is_told_as_an_owner_deep_in_a_cliff_past_it_is() {
        let (wg, _, squares) = base_squares();
        let mut map = squares.map().clone();
        // Countries end in cliffs, some of which run past a corner of squares.
        (map.start, map.places, map.way, map.lone, map.blend) = (None, None, None, None, 1);
        map.roads.clear();
        map.countries
            .iter_mut()
            .enumerate()
            .for_each(|(i, country)| country.base = if i % 2 == 0 { 900 } else { -900 });
        let squares = TestSquares::new(map, TEST_SEED);
        let map = squares.map();
        // The squares' common corner, the two of them beside the cliff, and the axis that it rises along.
        for (corner, beside, axis) in [
            ([-399, -310], [[0, 0], [0, -1]], 0),
            ([-399, -250], [[-1, 0], [-1, -1]], 0),
            ([-400, -325], [[0, 0], [-1, 0]], 1),
            ([-400, -389], [[0, -1], [-1, -1]], 1),
        ] {
            for past in beside {
                let square = [0, 1].map(|i| corner[i] + past[i]);
                let at = [0, 1].map(|i| (corner[i] * SQUARE + past[i]) as i32);
                let mut of = at;
                of[axis] += if past[axis] == 0 { -1 } else { 1 };
                let theirs = square_of_voxel(of[0], of[1]);
                assert_ne!(theirs, square);
                squares.make(square);
                squares.make(theirs);
                let ask = |square, f: &dyn Fn(SquareView<'_>) -> Vec<MorkBlockId>| squares.read(square, f);
                let rows = squares.read(square, |built| {
                    let [own, owner] = [at, of].map(|at| Column::in_world(map, built, TEST_SEED, at));
                    let bared = |y: &i32| holds_ground(&own, *y) && !own.filled(*y) && !own.filled(y - 1);
                    (-1_000..1_000)
                        .filter(bared)
                        .filter(|&y| owner.filled(y) && !owner.surface_cuts(y))
                        .collect::<Vec<_>>()
                });
                assert!(!rows.is_empty(), "a cliff at {at:?}");
                let wanted = ask(theirs, &|built| {
                    let owner = |&y: &i32| natural_block_at(&wg, map, built, TEST_SEED, VoxelPos::new(of[0], y, of[1]));
                    rows.iter().map(owner).collect()
                });
                for side in [None, Some(HeldSide { filled: true, block: AIR })] {
                    let told = ask(square, &|built| {
                        let tell = |&y: &i32| {
                            let held = |n: VoxelPos| side.filter(|_| [n.x, n.z] == of);
                            generated_sliver_block(&wg, map, built, TEST_SEED, VoxelPos::new(at[0], y, at[1]), &held)
                        };
                        rows.iter().map(tell).collect()
                    });
                    assert_eq!(told, wanted, "{at:?} of {of:?}, held as {side:?}");
                }
            }
        }
    }

    /// Whether the ground reaches into the voxel at `y` of the column.
    fn holds_ground(column: &Column, y: i32) -> bool {
        let (corners, voxel) = column.within_cell(y);
        (0..8).any(|k| cell_depth(corners, [0, 1, 2].map(|axis| 2 * (voxel[axis] as i64 + (k >> axis & 1)))) > 0)
    }

    #[test]
    fn the_ground_s_skin_and_the_rock_round_a_tunnel_are_as_the_feet_of_the_column_say() {
        let shared = base_shared();
        let mut wg = shared.worldgen();
        wg.faceted = 1;
        let map = shared.map().expect("base content has a map");
        let squares = TestSquares::new(map.clone(), TEST_SEED);
        let sq = square_of_voxel(-420, 4259);
        squares.make(sq);
        let reference = |built: SquareView<'_>, v: VoxelPos| -> MorkBlockId {
            if let Some(road) = built.list.tread(&map, i64::from(v.x), i64::from(v.z))
                && !Column::in_world(&map, built, TEST_SEED, [v.x, v.z]).filled(v.y + 1)
                && ((i64::from(v.y) + 1) * Q - road.height).abs() <= TREAD_SPREAD * Q
            {
                return map.roads[road.kind].surface;
            }
            let feet = column_feet(&map, built, TEST_SEED, [v.x, v.z]);
            if feet_bore_cut(&feet, v.y) {
                return wg.rock;
            }
            built.list.layers(&map, TEST_SEED, v.x.into(), v.z.into()).surface
        };
        let (mut unbored_cells, mut bore_cells, mut road_cells) = (0usize, 0usize, 0usize);
        squares.read(sq, |built| {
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
                            let near_bore = c_feet.iter().any(|foot| foot.has_bores());
                            for dy in [-32, -16, -4, 0] {
                                let wy = gy + dy;
                                let v = VoxelPos::new(wx, wy, wz);
                                let cut = feet_bore_cut(&c_feet, wy);
                                if !cut && !Column::new(&c_feet, [wx, wz], near_bore).surface_cuts(wy) {
                                    continue;
                                }
                                assert_eq!(
                                    natural_block_at(&wg, &map, built, TEST_SEED, v),
                                    reference(built, v),
                                    "mismatch at {v:?}"
                                );
                                if !near_bore {
                                    unbored_cells += 1;
                                } else if cut {
                                    bore_cells += 1;
                                }
                                if built.list.tread(&map, i64::from(wx), i64::from(wz)).is_some() {
                                    road_cells += 1;
                                }
                            }
                        }
                    }
                }
            }
        });
        assert!(
            unbored_cells > 100 && bore_cells > 0 && road_cells > 0,
            "coverage unbored={unbored_cells} bore={bore_cells} road={road_cells}"
        );
    }

    /// A chunk at a border of two countries, with patches of each in the other, or at the edge of a farm on rock, is
    /// generated with one answer for all the columns that surely lie in one, by the client, whose map is made from what the server sent, as the server reads each voxel by itself.
    #[test]
    fn a_chunk_at_a_border_is_what_each_voxel_of_it_is_alone() {
        use crate::world::store::ChunkStore;

        let (wg, table, squares) = base_squares();
        let sent = crate::content::SharedContent::from_payload(base_shared().payload()).expect("what the server sent");
        let client = TestSquares::new(sent.map().expect("a map"), TEST_SEED);
        let mut store = ChunkStore::new(TEST_SEED, wg, &table, 1);
        let surface = |at: VoxelPos| {
            let ask = |built: SquareView<'_>| built.list.layers(squares.map(), TEST_SEED, at.x.into(), at.z.into());
            squares.read(square_of(at.chunk()), ask).surface
        };
        let border = [[-294, 9, 298], [-292, 8, 298], [-291, 7, 298], [-290, 7, 297], [294, 7, -442], [309, 5, -435]];
        let farm = [
            [-208, -1, -617],
            [-207, -1, -617],
            [-214, -1, -617],
            [-215, -1, -616],
            [-211, -1, -613],
            [-211, -1, -621],
        ];
        let read = border.iter().chain(&farm).map(|&[x, y, z]| square_of(ChunkPos::new(x, y, z))).collect::<Vec<_>>();
        for &sq in &read {
            squares.make(sq);
        }
        squares.attach(&mut store, &read);
        let country_s = |at: VoxelPos| {
            let nearest = squares.map().nearest_country(TEST_SEED, at.x.into(), at.z.into());
            squares.map().countries[nearest].layers.surface
        };
        let (mut mixed, mut patches) = ([0; 2], [0; 2]);
        for (n, [x, y, z]) in border.into_iter().chain(farm).enumerate() {
            let pos = ChunkPos::new(x, y, z);
            let sq = square_of(pos);
            client.make(sq);
            let mut blocks = air();
            client.read(sq, |built| {
                generate_map_chunk(&wg, &table, client.map(), built, TEST_SEED, pos, &mut blocks);
            });
            let differs = (0..blocks.len()).find(|&i| store.voxel(pos.voxel(i)) != blocks[i]);
            assert_eq!(differs.map(|i| pos.voxel(i)), None, "the first voxel of {pos:?} that differs");
            mixed[n / border.len()] += usize::from([wg.surface, wg.rock].iter().all(|&of| {
                (0..EDGE * EDGE).any(|i| {
                    let at = pos.voxel(i);
                    surface(at) == of
                })
            }));
            if n < border.len() {
                for at in (0..EDGE * EDGE).map(|i| pos.voxel(i)).filter(|&at| surface(at) != country_s(at)) {
                    patches[usize::from(surface(at) == wg.rock)] += 1;
                }
            }
        }
        assert!(
            mixed.iter().all(|&chunks| chunks > 1),
            "chunks that have the border, and the farm's edge, in them: {mixed:?}"
        );
        assert!(
            patches.iter().all(|&columns| columns > 100),
            "columns of grass on rock, and of rock on grass: {patches:?}"
        );
    }

    fn verify_border_chunk_meshes(
        wg: &MorkWorldgen,
        table: &MorkBlockTable,
        map: &Map,
        built: SquareView<'_>,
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
                        volume.lay(neighbour(dx, dy, dz), nb.iter().map(|v| v.bits()), table);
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
        mesher.mesh_faceted(
            &volume,
            g,
            adj,
            |v, held| generated_sliver_block(wg, map, built, TEST_SEED, v, held),
            0,
            &mut fine,
        );
        mesher.mesh_faceted(
            &volume,
            g,
            adj,
            |v, held| generated_sliver_block(wg, map, built, TEST_SEED, v, held),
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
        built: SquareView<'_>,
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
                if !too_steep_to_walk(&c_feet) {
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
                            let above = VoxelPos::new(v.x, v.y + 1, v.z);
                            if chunk_b != AIR
                                && map_block_at(wg, map, built, TEST_SEED, above) == AIR
                                && !feet_bore_cut(&c_feet, v.y)
                                && built.list.tread(map, i64::from(v.x), i64::from(v.z)).is_none()
                            {
                                let surface = built.list.layers(map, TEST_SEED, v.x.into(), v.z.into()).surface;
                                assert_eq!(chunk_b, surface, "the top of a steep border column at {v:?}");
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

        let sq = square_of_voxel(-420, 4259);
        squares.make(sq);
        let mut steep_border_chunks_checked = 0usize;
        squares.read(sq, |built| {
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
        });
        assert!(steep_border_chunks_checked > 0, "expected steep border chunks");

        squares.make([-1, 0]);
        squares.make([0, 0]);
        for (sq_id, pos) in [([-1, 0], ChunkPos::new(-1, 0, 0)), ([0, 0], ChunkPos::new(0, 0, 0))] {
            squares.read(sq_id, |built| {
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
            });
        }
    }

    pub(super) fn find_sample_settlement_squares(map: &Map, seed: u64) -> Vec<Square> {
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

    pub(super) struct ChunkGroundMap(pub(super) BTreeMap<ChunkPos, ChunkGround>);

    impl facets::Ground for ChunkGroundMap {
        fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
            self.0.get(&at)
        }
    }

    pub(super) fn target_from_access(access: &EntranceAccess) -> DoorWalkTarget {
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
        facets::Reach::of(&actors.kinds[&actors.player].habitus, 30, facets::Limit::FIFTY_DEGREES)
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
        let mut cells = facets::Cells::new(facets::Limit::FIFTY_DEGREES);
        let edge = EDGE as i32;

        let mut buildings_checked = 0usize;
        let mut entrances_checked = 0usize;
        let mut total_flat = 0usize;
        let mut total_one_step = 0usize;
        let mut total_two_steps = 0usize;
        let mut total_three_plus_steps = 0usize;
        let mut total_given_up = 0usize;
        let mut sabotage_sample: Option<(i64, u64, Square, BuiltBuilding, Vec<EntranceAccess>, usize)> = None;

        for seed in [TEST_SEED, 42, 77_777] {
            let squares = TestSquares::new(map.clone(), seed);
            let sample_sqs = find_sample_settlement_squares(&map, seed);
            assert!(sample_sqs.len() >= 3, "seed {seed}: expected hamlet, village, and town squares");
            let mut cache = ChunkGroundMap(BTreeMap::new());
            let mut scratch = air();

            for sq in sample_sqs {
                squares.make(sq);
                let built = squares.read(sq, BuiltSquare::copy_of);
                let buildings = &built.buildings;
                let (rebuilt, _, stats) = build_buildings_with_stats(&map, seed, &built.list, sq);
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

                for b in buildings {
                    buildings_checked += 1;
                    let accesses = built.view().accesses_of(&map.buildings, b);
                    assert!(!accesses.is_empty(), "every placed building has at least one exterior entrance");
                    for (acc_idx, access) in accesses.iter().enumerate() {
                        if access.strip_count >= 3 {
                            let (sx, sz) =
                                strip_voxel(access.outward, access.wall, 3, (access.lat_min + access.lat_max) / 2);
                            let c_feet = column_feet(&map, built.view(), seed, [sx, sz]);
                            let [lx, lz] = [sx, sz].map(|n| n.rem_euclid(CELL) as usize);
                            let g8 = unbored_center_g8(&c_feet, lx, lz);
                            let jump_q = (g8.div_euclid(8) - i64::from(access.floor_y) * Q).abs();
                            if jump_q > Q + Q / 4 && sabotage_sample.as_ref().is_none_or(|best| jump_q > best.0) {
                                sabotage_sample = Some((jump_q, seed, sq, *b, accesses.clone(), acc_idx));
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
                                        let chunk_sq = square_of(pos);
                                        squares.make(chunk_sq);
                                        let g = squares.read(chunk_sq, |owner| {
                                            generate_map_chunk(&wg, &table, &map, owner, seed, pos, &mut scratch)
                                        });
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
        let (sab_jump, sab_seed, sab_sq, sab_building, mut sab_accesses, sab_idx) = sabotage_sample
            .expect("sample must include a stepped entrance with unstepped jump > 1.25 voxels for sabotage check");
        sab_accesses[sab_idx].strip_count = 2;
        let sab_target = target_from_access(&sab_accesses[sab_idx]);
        let sab_squares = TestSquares::new(map.clone(), sab_seed);
        sab_squares.make(sab_sq);
        let mut sab_doors = Vec::new();
        let sab_building = BuiltBuilding::new(sab_building.placed, &sab_accesses, &mut sab_doors);
        let sab_built = BuiltSquare {
            buildings: vec![sab_building],
            doors: sab_doors,
            ..sab_squares.read(sab_sq, BuiltSquare::copy_of)
        };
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
                    let chunk_sq = square_of(pos);
                    let g = if chunk_sq == sab_sq {
                        generate_map_chunk(&wg, &table, &map, sab_built.view(), sab_seed, pos, &mut scratch)
                    } else {
                        sab_squares.make(chunk_sq);
                        sab_squares.read(chunk_sq, |owner| {
                            generate_map_chunk(&wg, &table, &map, owner, sab_seed, pos, &mut scratch)
                        })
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
            landing: 2,
            strip_count: 4,
            strip_walk_y: step_walk,
            slab_block: plan.look_slab[look],
            foundation_block: plan.look_foundation[look],
            foundation_max_depth: plan.foundation_max_depth,
        };
        let build_flat_ground = |b: &BuiltBuilding, doors: &[OutsideDoor]| -> ChunkGroundMap {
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
                                        if let Some(vox) = b.sample_voxel(&map.buildings, doors, wx, wy, wz, 10)
                                            && let Some(mark) = voxel_mark(vox, &table)
                                        {
                                            g.set_mark([lx, ly, lz], Some(mark));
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
        let mut doors = Vec::new();
        let with_steps = BuiltBuilding::new(placed, &[stepped_access], &mut doors);
        let g_with = build_flat_ground(&with_steps, &doors);
        assert!(
            facets::door_walkable(&mut cells, &reach, &g_with, &target_from_access(&stepped_access)),
            "1.0 m drop with 2 steps must walk cleanly"
        );
        let mut no_steps_access = stepped_access;
        no_steps_access.strip_count = 2;
        let without_steps = BuiltBuilding::new(placed, &[no_steps_access], &mut doors);
        let g_without = build_flat_ground(&without_steps, &doors);
        assert!(
            !facets::door_walkable(&mut cells, &reach, &g_without, &target_from_access(&no_steps_access)),
            "1.0 m drop with steps removed must fail real-facets walk"
        );
    }

    /// Fails if landing/step clearance allows natural ground higher than 0.5 m (1 voxel) over the
    /// tread or a facet steeper than the walk limit inside the landing, steps, or 1-voxel margin.
    #[test]
    fn step_margin_rejects_high_or_steep_bank_beside_steps() {
        let walk_y = 20;
        let flat = [Foot::unbored(20 * Q); 4];
        assert!(step_margin_ground_clears(&flat, 1, 1, walk_y, MAX_FOUNDATION_DROP, Limit::FIFTY_DEGREES));

        // Natural ground rising by exactly 0.5 m (`+1` voxel) beside the tread is still allowed.
        let one_step_bank = [Foot::unbored(21 * Q); 4];
        assert!(step_margin_ground_clears(&one_step_bank, 1, 1, walk_y, MAX_FOUNDATION_DROP, Limit::FIFTY_DEGREES));

        // Natural ground standing > 0.5 m over the tread is refused even on a flat cell.
        let too_high_bank = [Foot::unbored(21 * Q + 1); 4];
        assert!(!step_margin_ground_clears(&too_high_bank, 1, 1, walk_y, MAX_FOUNDATION_DROP, Limit::FIFTY_DEGREES));

        // A steep (> 50 deg) bank beside the steps is refused even where below `walk_y + 1`.
        let steep_bank = [Foot::unbored(20 * Q), Foot::unbored(15 * Q), Foot::unbored(20 * Q), Foot::unbored(15 * Q)];
        assert!(cell_max_slope_sq(steep_bank.map(|f| f.ground)) > cell_limit_sq(Limit::FIFTY_DEGREES));
        assert!(!step_margin_ground_clears(&steep_bank, 1, 1, walk_y, MAX_FOUNDATION_DROP, Limit::FIFTY_DEGREES));
    }

    /// Fails if chunk generation drops a second building overlapping the same 16x16x16 chunk
    /// (regression against single-building-per-chunk lookup).
    #[test]
    fn several_buildings_in_one_chunk_emit_every_voxel() {
        let (wg, table, squares) = base_squares();
        let map = squares.map();
        squares.make([0, 0]);
        let bare = squares.read([0, 0], BuiltSquare::copy_of);
        let plan_idx = (0..map.buildings.plan_count())
            .min_by_key(|&i| map.buildings.plans[i].base_w * map.buildings.plans[i].base_d)
            .expect("base content has at least one plan");
        let spec_a = map.buildings.pick_variant(plan_idx, 11, Some(0));
        let spec_b = map.buildings.pick_variant(plan_idx, 29, Some(2));

        // Place both buildings so each contributes >= 4 full columns inside chunk (2, 2, 2)
        // (voxels 32..48 on X, Y, Z) while staying horizontally disjoint by >= 4 voxels.
        let ax = (36 - i32::from(spec_a.out_w)) & !1;
        let bx = (ax + i32::from(spec_a.out_w) + 6) & !1;
        let b_a = BuiltBuilding::new(map.buildings.place(&spec_a, [ax, 34, 34]), &[], &mut Vec::new());
        let b_b = BuiltBuilding::new(map.buildings.place(&spec_b, [bx, 34, 34]), &[], &mut Vec::new());
        let shared_chunk = ChunkPos::new(2, 2, 2);
        assert!(b_a.overlaps_chunk(shared_chunk) && b_b.overlaps_chunk(shared_chunk));

        let built = BuiltSquare { buildings: vec![b_a, b_b], ..bare };
        let mut blocks = air();
        let ground = generate_map_chunk(&wg, &table, map, built.view(), TEST_SEED, shared_chunk, &mut blocks);
        let low = shared_chunk.voxel(0);
        let (mut seen_a, mut seen_b) = (0usize, 0usize);

        for idx in 0..blocks.len() {
            let (lx, ly, lz) = local_xyz(idx);
            let v = VoxelPos::new(low.x + lx as i32, low.y + ly as i32, low.z + lz as i32);
            let feet = column_feet(map, built.view(), TEST_SEED, [v.x, v.z]);
            let col_ground = cell_low_ground_y(&feet);
            let hit_a = b_a.sample_voxel(&map.buildings, &[], v.x, v.y, v.z, col_ground);
            let hit_b = b_b.sample_voxel(&map.buildings, &[], v.x, v.y, v.z, col_ground);
            if let Some(expected) = hit_a.or(hit_b) {
                assert_eq!(blocks[idx], expected, "chunk voxel at {v:?}");
                assert_eq!(map_voxel_at(&wg, map, built.view(), TEST_SEED, v), blocks[idx], "map_voxel_at at {v:?}");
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

    /// The ground the generator lays a doorstep onto is walked up, as the content says it: where that is 30 degrees, no
    /// door of a settlement lets out onto steeper ground, though some do where it is 50.
    #[test]
    fn a_doorstep_is_laid_onto_ground_no_steeper_than_the_set_says() {
        let (_, _, squares) = base_squares();
        let thirty = Limit::new(21_846).expect("30 degrees, squared tangent");
        // A hillside square with a few buildings.
        let (seed, sq) = (2, [-3, 2]);
        let mut list = Box::new(List::new());
        Builder::new().build(squares.map(), seed, sq, &mut list);
        let steeper_than_thirty = |walk: Limit| {
            let mut map = squares.map().clone();
            map.walk_limit = Some(walk);
            let mut ctx = PlacementCtx::new(&map, seed, &list, sq);
            ctx.made = Some(Vec::new());
            let room = Room::of(&map);
            let mut buildings = vec![BuiltBuilding::empty(); room.buildings];
            let mut doors = vec![OutsideDoor::EMPTY; room.doors];
            ctx.place_all(
                &mut Filling::new(&mut buildings, "no room left for a building"),
                &mut Filling::new(&mut doors, "no room left for a door"),
            );
            let made = ctx.made.take().expect("asked for");
            assert!(!made.is_empty(), "some doors are laid");
            made.iter()
                .filter(|access| {
                    let (lo, hi) = access.natural_strip_bounds_xz();
                    (lo[1]..hi[1]).any(|z| {
                        (lo[0]..hi[0]).any(|x| {
                            let (feet, ..) = ctx.cell_feet_for_voxel(x, z);
                            cell_max_slope_sq(feet.map(|f| f.ground)) > cell_limit_sq(thirty)
                        })
                    })
                })
                .count()
        };
        assert!(steeper_than_thirty(Limit::FIFTY_DEGREES) > 0, "at 50 degrees some step lands on steeper ground");
        assert_eq!(steeper_than_thirty(thirty), 0, "at 30 degrees none does");
    }

    /// Fails if a door as its square keeps it says less than the try that made it, or a building's run
    /// of them is not its own. The accesses as the tries made them are what each building held before.
    #[test]
    fn a_square_s_doors_give_back_every_access_the_tries_made() {
        let (_, _, squares) = base_squares();
        doors_give_back_their_accesses(squares.map());
    }

    pub(super) fn doors_give_back_their_accesses(map: &Map) {
        let (mut up, mut down, mut level) = (0, 0, 0);
        let (mut builder, mut list) = (Box::new(Builder::new()), Box::new(List::new()));
        let sample_sqs = find_sample_settlement_squares(map, TEST_SEED);
        for seed in 1..=6 {
            for &sq in &sample_sqs {
                builder.build(map, seed, sq, &mut list);
                let mut ctx = PlacementCtx::new(map, seed, &list, sq);
                ctx.made = Some(Vec::new());
                let room = Room::of(map);
                let mut buildings = vec![BuiltBuilding::empty(); room.buildings];
                let mut doors = vec![OutsideDoor::EMPTY; room.doors];
                let mut buildings = Filling::new(&mut buildings, "no room left for a building");
                let mut doors = Filling::new(&mut doors, "no room left for a door");
                ctx.place_all(&mut buildings, &mut doors);
                let mut made = ctx.made.as_deref().expect("asked for");
                let mut next = 0;
                for b in &*buildings {
                    assert_eq!(usize::from(b.doors.start), next, "seed {seed}, {sq:?}: the runs follow one another");
                    next += usize::from(b.doors.len);
                    let (of_it, rest) = made.split_at(usize::from(b.doors.len));
                    made = rest;
                    for (door, access) in b.doors.of(&doors).iter().zip(of_it) {
                        assert_eq!(door.access(&b.placed, &map.buildings), *access, "seed {seed}, {sq:?}");
                        assert_eq!(door.strip_bounds_xz(), access.strip_bounds_xz(), "seed {seed}, {sq:?}");
                        let bottom = access.strip_walk_y[usize::from(access.strip_count) - 1];
                        match bottom.cmp(&access.floor_y) {
                            std::cmp::Ordering::Greater => up += 1,
                            std::cmp::Ordering::Less => down += 1,
                            std::cmp::Ordering::Equal => level += 1,
                        }
                    }
                    let again = BuiltBuilding::new(b.placed, of_it, &mut Vec::new());
                    assert_eq!((again.bounds_min, again.bounds_max), (b.bounds_min, b.bounds_max));
                }
                assert_eq!((next, made.len()), (doors.len(), 0), "seed {seed}, {sq:?}: every door has its building");
            }
        }
        assert!(up > 0 && down > 0 && level > 0, "steps up {up}, down {down}, none {level}");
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
            squares.make(sq);
            squares.read(sq, |built| {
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
                    for access in b.doors.of(built.doors) {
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
            });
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
        let list = squares.read([-1, 0], |built| *built.list);
        let ctx = PlacementCtx::new(map, TEST_SEED, &list, [0, 0]);
        let make_access = |origin: [i32; 3]| {
            let e = &spec.entrances[0];
            EntranceAccess {
                outward: e.outward,
                wall: origin[0] + e.opening_min[0],
                lat_min: origin[2] + e.opening_min[1],
                lat_max: origin[2] + e.opening_max[1],
                floor_y: origin[1],
                landing: 2,
                strip_count: 2,
                strip_walk_y: [origin[1]; MAX_ENTRANCE_STRIPS],
                slab_block: 1,
                foundation_block: 1,
                foundation_max_depth: 8,
            }
        };
        let spill_origin = [((SQUARE - i64::from(spec.out_w) - 4) as i32) & !1, 20, 64];
        let mut doors = Vec::new();
        let spill =
            BuiltBuilding::new(map.buildings.place(&spec, spill_origin), &[make_access(spill_origin)], &mut doors);
        assert!(!ctx.fits_square_and_world(&spill, &doors), "strip spilling past sq_max must be refused");

        let safe_x = ((SQUARE - i64::from(spec.out_w) - i64::from(spec.envelope_pad[1]) - 8) as i32) & !1;
        let safe_origin = [safe_x, 20, 64];
        let safe = BuiltBuilding::new(map.buildings.place(&spec, safe_origin), &[make_access(safe_origin)], &mut doors);
        assert!(ctx.fits_square_and_world(&safe, &doors), "building and strip tucked inside square must fit");
    }

    /// Fails if a lone hut standing 6 voxels from its owning square edge with an outward-facing
    /// door ever queries `List::foot` outside `[sq_min..=sq_max]` or is accepted with a spilling
    /// landing/strip.
    #[test]
    fn lone_hut_at_square_edge_is_refused_without_leaving_square() {
        let (_, _, squares) = base_squares();
        let map = squares.map();
        squares.make([0, 0]);
        let list = squares.read([0, 0], |built| *built.list);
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
                ctx.try_place_candidate(
                    &[],
                    &mut Filling::new(&mut [], "no room left for a door"),
                    &spec,
                    [ox, sample_y, wz]
                )
                .is_none(),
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
            landing: 2,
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
                let b = map.buildings.sample_block(&placed, 0, wy, 0, col_low);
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

        // Case A: planar slope crossing integer voxel 10 inside cell `[0..4]` — the land's middle at
        // `(0, 1)` is 10 while the downhill edge is 9.31 (`cell_low_ground_y == 9`).
        let slope_feet = [
            Foot::unbored(10 * Q + 200),
            Foot::unbored(10 * Q + 200),
            Foot::unbored(9 * Q + 80),
            Foot::unbored(9 * Q + 80),
        ];
        assert_eq!(unbored_center_g8(&slope_feet, 0, 1).div_euclid(8 * Q), 10);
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
            squares.make(sq);
            squares.read(sq, |built| {
                for b in built.buildings {
                    let mut min_g = i64::MAX;
                    let mut max_g = i64::MIN;
                    for wz in (b.bounds_min[2]..b.bounds_max[2]).step_by(2) {
                        for wx in (b.bounds_min[0]..b.bounds_max[0]).step_by(2) {
                            let feet = column_feet(map, built, TEST_SEED, [wx, wz]);
                            let [lx, lz] = [wx, wz].map(|n| n.rem_euclid(CELL) as usize);
                            let g = unbored_center_g8(&feet, lx, lz).div_euclid(8 * Q);
                            min_g = min_g.min(g);
                            max_g = max_g.max(g);
                        }
                    }
                    if max_g > min_g && b.doors.of(built.doors).iter().any(|a| a.strip_count() > 2) && chosen.is_none()
                    {
                        chosen = Some((sq, *b));
                    }
                }
            });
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

        squares.read(sq, |built| {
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
        });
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
            squares.make(sq);
            squares.read(sq, |built| {
                for b in built.buildings {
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
            });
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
                    if lib.sample_block(placed, wx, wy, wz, oy - 1) == Some(target) {
                        hits += 1;
                    }
                }
            }
            Dir::Nx | Dir::Px => {
                let wx = if side == Dir::Nx { ox } else { ox + w - 1 };
                for wz in oz..(oz + d) {
                    if lib.sample_block(placed, wx, wy, wz, oy - 1) == Some(target) {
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
        built: SquareView<'_>,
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
        let mut settle_ctx = PlacementCtx::new(map, TEST_SEED, built.list, sq);
        let room = Room::of(map);
        let mut settle_only = vec![BuiltBuilding::empty(); room.buildings];
        let mut settle_doors = vec![OutsideDoor::EMPTY; room.doors];
        let mut settle_only = Filling::new(&mut settle_only, "no room left for a building");
        let mut settle_doors = Filling::new(&mut settle_doors, "no room left for a door");
        settle_ctx.place_settlement(
            &mut settle_only,
            &mut settle_doors,
            [place.at[0] as i32, place.at[1] as i32],
            place.level_radius as i32,
            cfg,
        );
        assert_eq!(&built.buildings[..settle_only.len()], &*settle_only);

        let road_search = WIDEST + cfg.main_road_reach.max(cfg.plot_step * 2);
        let mut near_road = 0_usize;
        let mut facing_road = 0_usize;
        let mut shops_checked = 0_usize;

        for b in &*settle_only {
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
                b.doors.of(&settle_doors)[0].outward,
                actual,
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

        let squares = TestSquares::new(map, TEST_SEED);
        let map = squares.map();
        for (slot, (label, kind)) in [("village", village_kind), ("town", town_kind)].into_iter().enumerate() {
            let (_, sq) = nearest[slot].expect("expected nearest settlement within [-4..=4]^2");
            squares.make(sq);
            squares.read(sq, |built| {
                check_settlement_road_facing(&shared, map, built, sq, (label, kind), glass_id);
            });
        }
    }
}
