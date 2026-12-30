//! Compiled building plans, deterministic integer variant selection, and per-voxel sampling.
//!
//! All arithmetic here is integer-only so every machine builds the same voxels bit for bit
//! (D-276Z5EFVMZJ73CIW). Placement resolves the variant and its real exterior entrances before
//! picking a world origin (`VariantSpec`), binds an even world origin into a fixed-size `Copy`
//! [`PlacedBuilding`], and samples individual voxels against natural column ground so natural
//! terrain outside the building stays untouched.

mod column;
mod compile;
mod expand;
mod outworks;
#[cfg(test)]
mod outworks_tests;
#[cfg(test)]
mod roof_tests;
#[cfg(test)]
mod tests;
pub mod trim;
#[cfg(test)]
#[allow(clippy::float_arithmetic)]
mod walk_tests;

pub use column::BuildingColumn;
pub use compile::{
    CompiledLayout, CompiledLibrary, CompiledLoftWin, CompiledPlan, CompiledRoof, CompiledStretch, VariantFootprint,
};
pub use expand::{
    ExpandedBulkhead, ExpandedPorch, ExpandedVariant, StretchChoice, VariantKey, enumerate_stretches, pick_from_seed,
    pick_weighted,
};

pub use outworks::{
    Area, CHIMNEY_DEPTH, CHIMNEY_OVER_ROOF, CompiledChimney, CompiledPorch, DOOR_LANDING, OutworkAreas, PORCH_DEPTH,
};

use crate::content::{
    Dir, MAX_BUILDING_DOORS, MAX_BUILDING_FOOTPRINT, MAX_BUILDING_HEIGHT, MAX_BUILDING_LAYOUTS,
    MAX_BUILDING_LETTERS_PER_PLAN, MAX_BUILDING_LOOKS, MAX_BUILDING_OVERHANG, MAX_BUILDING_PLANS,
    MAX_STRETCH_BANDS_PER_AXIS,
};
use crate::world::coords::{ChunkPos, EDGE, SHIFT};

/// Maximum number of ground-storey exterior doors and gates a validated variant can expose.
pub const MAX_EXTERIOR_ENTRANCES: usize = MAX_BUILDING_DOORS as usize;

// Tie every narrowed index and coordinate in `CompiledPlan`, `VariantSpec`, and `PlacedBuilding`
// directly to the Rust hard caps enforced at load (`core/src/content/buildings.rs`).
const _: () = {
    assert!(MAX_BUILDING_PLANS <= u16::MAX as u32);
    assert!(MAX_BUILDING_LAYOUTS <= u8::MAX as u32);
    assert!(MAX_BUILDING_LOOKS <= u8::MAX as u32);
    assert!(MAX_BUILDING_LETTERS_PER_PLAN <= u8::MAX as u32);
    assert!(MAX_BUILDING_FOOTPRINT as u32 <= i16::MAX as u32);
    assert!(MAX_EXTERIOR_ENTRANCES <= u8::MAX as usize);
    assert!(MAX_BUILDING_HEIGHT as u32 <= i16::MAX as u32);
    assert!(MAX_BUILDING_OVERHANG as u32 <= i8::MAX as u32);
    assert!(MAX_STRETCH_BANDS_PER_AXIS <= u8::MAX as usize);
    assert!(size_of::<PlacedBuilding>() == 64);
};

pub const SALT_LAYOUT: u64 = 0x517c_c1b7_2722_0a95;
pub const SALT_LOOK: u64 = 0x94d0_49bb_1331_11eb;
pub const SALT_STRETCH: u64 = 0xbf58_476d_1ce4_e5b9;
pub const SALT_MIRROR: u64 = 0x2545_f491_4f6c_dd1d;
pub const SALT_TURN: u64 = 0x9e37_79b9_7f4a_7c15;

/// Deterministic splitmix64 mixer used for variant choices.
#[inline]
pub const fn mix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Maps a stretched coordinate `sc` along one axis back to base coordinate `bc`.
/// Bands must be sorted by ascending `from` and non-overlapping. Works for negative overhang
/// coordinates too.
#[inline]
pub fn unstretch_coord(sc: i32, bands: &[(i32, i32, i32)]) -> i32 {
    let mut cum_extra = 0;
    for &(from, width, repeats) in bands {
        let extra = width * repeats;
        let band_start = from + cum_extra;
        if sc < band_start {
            return sc - cum_extra;
        }
        let band_end = band_start + width + extra;
        if sc < band_end {
            return from + (sc - band_start) % width;
        }
        cum_extra += extra;
    }
    sc - cum_extra
}

/// Maps a base anchor coordinate `bc` (bulkhead corner or loft-window span edge) to stretched
/// coordinates.
#[inline]
pub fn stretch_anchor(bc: i32, bands: &[(i32, i32, i32)]) -> i32 {
    let mut shift = 0;
    for &(from, width, repeats) in bands {
        if bc > from {
            shift += width * repeats;
        }
    }
    bc + shift
}

/// Maps stretched `(sx, sz)` to world-oriented local `(rx, rz)` given stretched dimensions
/// `(w, d)`, `mirror_x`, and quarter-turn `turn`.
#[inline]
pub const fn forward_xz(sx: i32, sz: i32, w: i32, d: i32, mirror_x: bool, turn: u8) -> (i32, i32) {
    let mx = if mirror_x { w - 1 - sx } else { sx };
    let mz = sz;
    match turn & 3 {
        0 => (mx, mz),
        1 => (mz, w - 1 - mx),
        2 => (w - 1 - mx, d - 1 - mz),
        _ => (d - 1 - mz, mx),
    }
}

/// Maps world-oriented local `(rx, rz)` back to stretched `(sx, sz)` given stretched dimensions
/// `(w, d)`, `mirror_x`, and quarter-turn `turn`. Works for negative overhang coordinates too.
#[inline]
pub const fn inverse_xz(rx: i32, rz: i32, w: i32, d: i32, mirror_x: bool, turn: u8) -> (i32, i32) {
    let (mx, mz) = match turn & 3 {
        0 => (rx, rz),
        1 => (w - 1 - rz, rx),
        2 => (w - 1 - rx, d - 1 - rz),
        _ => (rz, d - 1 - rx),
    };
    let sx = if mirror_x { w - 1 - mx } else { mx };
    (sx, mz)
}

/// Inclusive top local `y` of a pitched roof course at inset `k` from the footprint eave.
#[inline]
pub const fn pitched_roof_h(top_y: i32, k: i32, overhang: i32, rise: i32, run: i32) -> i32 {
    top_y + ((k + overhang) * rise) / run
}

/// Inclusive bottom local `y` of a pitched roof course at inset `k`, closing vertical steps on
/// steep pitches (`rise > run`).
#[inline]
pub const fn pitched_roof_low(top_y: i32, k: i32, overhang: i32, rise: i32, run: i32) -> i32 {
    let h = pitched_roof_h(top_y, k, overhang, rise, run);
    if k == -overhang {
        top_y
    } else {
        let prev = pitched_roof_h(top_y, k - 1, overhang, rise, run);
        let next = if prev > top_y { prev + 1 } else { top_y + 1 };
        if next < h { next } else { h }
    }
}

/// Whether an exterior ground-storey opening is a hinged doorway or an open gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntranceKind {
    Door,
    Gate,
}

/// One exterior ground-storey opening in world-oriented local `(lx, lz)` coordinates, resolved
/// before placement picks `(ox, oy, oz)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExteriorEntrance {
    pub kind: EntranceKind,
    /// Outward cardinal direction from the perimeter opening into natural ground.
    pub outward: Dir,
    /// Opening height in voxels above walking floor `ly = 0`.
    pub height: u8,
    /// Inclusive lower `(lx, lz)` of the opening cells on the perimeter wall.
    pub opening_min: [i32; 2],
    /// Exclusive upper `(lx, lz)` of the opening cells on the perimeter wall.
    pub opening_max: [i32; 2],
    /// Inclusive lower `(lx, lz)` of the level landing strictly outside the opening: `DOOR_LANDING` deep, or a
    /// porch's `PORCH_DEPTH`.
    pub approach_min: [i32; 2],
    /// Exclusive upper `(lx, lz)` of the landing.
    pub approach_max: [i32; 2],
}

impl ExteriorEntrance {
    /// How many voxels deep the landing is.
    #[must_use]
    pub const fn landing(&self) -> i32 {
        match self.outward {
            Dir::Pz | Dir::Nz => self.approach_max[1] - self.approach_min[1],
            Dir::Px | Dir::Nx => self.approach_max[0] - self.approach_min[0],
        }
    }

    const EMPTY: Self = Self {
        kind: EntranceKind::Door,
        outward: Dir::Nz,
        height: 0,
        opening_min: [0, 0],
        opening_max: [0, 0],
        approach_min: [0, 0],
        approach_max: [0, 0],
    };
}

/// Fixed-capacity stack list of ground-storey exterior entrances in canonical plan-space order,
/// avoiding heap allocations when resolving candidate building variants.
#[derive(Clone, Copy)]
pub struct EntranceList {
    items: [ExteriorEntrance; MAX_EXTERIOR_ENTRANCES],
    len: u8,
}

impl EntranceList {
    pub const EMPTY: Self = Self { items: [ExteriorEntrance::EMPTY; MAX_EXTERIOR_ENTRANCES], len: 0 };

    pub fn push(&mut self, entrance: ExteriorEntrance) {
        let idx = usize::from(self.len);
        assert!(idx < MAX_EXTERIOR_ENTRANCES, "exterior entrance count exceeds MAX_EXTERIOR_ENTRANCES");
        self.items[idx] = entrance;
        self.len += 1;
    }

    pub fn swap(&mut self, a: usize, b: usize) {
        let len = usize::from(self.len);
        assert!(a < len && b < len, "entrance swap index out of bounds");
        self.items.swap(a, b);
    }

    pub fn as_slice(&self) -> &[ExteriorEntrance] {
        &self.items[..usize::from(self.len)]
    }
}

impl std::ops::Deref for EntranceList {
    type Target = [ExteriorEntrance];

    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}

impl<'a> IntoIterator for &'a EntranceList {
    type Item = &'a ExteriorEntrance;
    type IntoIter = std::slice::Iter<'a, ExteriorEntrance>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

impl PartialEq for EntranceList {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl Eq for EntranceList {}

impl std::fmt::Debug for EntranceList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

/// Seed-selected building variant resolved before placement chooses an even world origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VariantSpec {
    pub plan_idx: u16,
    pub layout_idx: u8,
    pub look_idx: u8,
    pub mirror_x: bool,
    pub turn: u8,
    pub overhang: i8,
    pub x_band_count: u8,
    pub z_band_count: u8,
    pub slab_depth: u8,
    pub foundation_max_depth: u8,
    pub stretched_w: i16,
    pub stretched_d: i16,
    pub out_w: i16,
    pub out_d: i16,
    pub top_y: i16,
    /// Lowest roof course local `y` (`top_y` for both flat roof deck and pitched roof eave course).
    pub lowest_roof_y: i16,
    /// Exclusive upper local `y` of the building's roof envelope, or of its chimney.
    pub roof_max_y: i16,
    pub x_bands: [(i16, i16, i16); MAX_STRETCH_BANDS_PER_AXIS],
    pub z_bands: [(i16, i16, i16); MAX_STRETCH_BANDS_PER_AXIS],
    /// Per-side horizontal extension `[-x, +x, -z, +z]` beyond `[0..out_w) × [0..out_d)` covering
    /// the roof's overhang, a chimney, and every exterior entrance's landing, a porch's deck among them.
    pub envelope_pad: [u8; 4],
    /// World-oriented outward direction of the plan's declared `front` side.
    pub front_outward: Dir,
    /// Local `(lx, lz)` voxel 2 voxels outside the chosen front entrance on `front_outward`
    /// (nearest to the middle of that side when it has several entrances).
    pub front_before: [i16; 2],
    /// Real ground-storey exterior doors and gates with world-oriented local `(lx, lz)`
    /// coordinates; `entrances[0]` is always the chosen front entrance on `front_outward`.
    pub entrances: EntranceList,
}

/// Fixed-size (64-byte) `Copy` placed building instance bound to an even world origin `(ox, oy, oz)`
/// where `oy` is the ground walking floor (one voxel above the top of the slab).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlacedBuilding {
    pub origin: [i32; 3],
    pub x_bands: [(i16, i16, i16); MAX_STRETCH_BANDS_PER_AXIS],
    pub z_bands: [(i16, i16, i16); MAX_STRETCH_BANDS_PER_AXIS],
    pub plan_idx: u16,
    pub stretched_w: i16,
    pub stretched_d: i16,
    pub out_w: i16,
    pub out_d: i16,
    pub top_y: i16,
    pub roof_max_y: i16,
    pub layout_idx: u8,
    pub look_idx: u8,
    pub mirror_x: bool,
    pub turn: u8,
    pub overhang: i8,
    pub x_band_count: u8,
    pub z_band_count: u8,
    pub slab_depth: u8,
    pub foundation_max_depth: u8,
    /// Per-side horizontal extension `[-x, +x, -z, +z]` covering overhang, chimney and outer-door approaches.
    pub envelope_pad: [u8; 4],
}

impl PlacedBuilding {
    /// Inclusive lower world voxel bound in wide `i64` (overhang, outer-door approaches, and max foundation).
    pub const fn bounds_min_i64(&self) -> [i64; 3] {
        let max_below = self.slab_depth as i64 + self.foundation_max_depth as i64;
        [
            self.origin[0] as i64 - self.envelope_pad[0] as i64,
            self.origin[1] as i64 - max_below,
            self.origin[2] as i64 - self.envelope_pad[2] as i64,
        ]
    }

    /// Exclusive upper world voxel bound in wide `i64` (overhang, outer-door approaches, and roof peak).
    pub const fn bounds_max_i64(&self) -> [i64; 3] {
        [
            self.origin[0] as i64 + self.out_w as i64 + self.envelope_pad[1] as i64,
            self.origin[1] as i64 + self.roof_max_y as i64,
            self.origin[2] as i64 + self.out_d as i64 + self.envelope_pad[3] as i64,
        ]
    }

    /// Inclusive lower world voxel bound of the building envelope (including overhang, outer-door
    /// approaches, and max foundation).
    pub const fn bounds_min(&self) -> [i32; 3] {
        let max_below = self.slab_depth as i32 + self.foundation_max_depth as i32;
        [
            self.origin[0].saturating_sub(self.envelope_pad[0] as i32),
            self.origin[1].saturating_sub(max_below),
            self.origin[2].saturating_sub(self.envelope_pad[2] as i32),
        ]
    }

    /// Exclusive upper world voxel bound of the building envelope (including overhang, outer-door
    /// approaches, and roof peak).
    pub const fn bounds_max(&self) -> [i32; 3] {
        [
            self.origin[0].saturating_add(self.out_w as i32).saturating_add(self.envelope_pad[1] as i32),
            self.origin[1].saturating_add(self.roof_max_y as i32),
            self.origin[2].saturating_add(self.out_d as i32).saturating_add(self.envelope_pad[3] as i32),
        ]
    }

    /// Inclusive lower world `(x, z)` of the wall footprint (excluding roof overhang and approaches).
    pub const fn footprint_min_xz(&self) -> [i32; 2] {
        [self.origin[0], self.origin[2]]
    }

    /// Exclusive upper world `(x, z)` of the wall footprint (excluding roof overhang and approaches).
    pub const fn footprint_max_xz(&self) -> [i32; 2] {
        [self.origin[0].saturating_add(self.out_w as i32), self.origin[2].saturating_add(self.out_d as i32)]
    }

    /// World `y` of the lowest roof course (`origin[1] + top_y`).
    pub const fn lowest_roof_world_y(&self) -> i32 {
        self.origin[1].saturating_add(self.top_y as i32)
    }

    /// Whether the building's horizontal envelope (including overhang and outer-door approaches)
    /// overlaps `[min_x, max_x) × [min_z, max_z)`.
    pub const fn overlaps_xz(&self, min_x: i32, max_x: i32, min_z: i32, max_z: i32) -> bool {
        let bmin = self.bounds_min_i64();
        let bmax = self.bounds_max_i64();
        bmin[0] < max_x as i64 && bmax[0] > min_x as i64 && bmin[2] < max_z as i64 && bmax[2] > min_z as i64
    }

    /// Whether the building's 3D envelope (including overhang, outer-door approaches, roof, and
    /// max foundation) overlaps `pos`.
    pub const fn overlaps_chunk(&self, pos: ChunkPos) -> bool {
        let x0 = (pos.x as i64) << SHIFT;
        let y0 = (pos.y as i64) << SHIFT;
        let z0 = (pos.z as i64) << SHIFT;
        let edge = EDGE as i64;
        let bmin = self.bounds_min_i64();
        let bmax = self.bounds_max_i64();
        bmin[0] < x0 + edge
            && bmax[0] > x0
            && bmin[1] < y0 + edge
            && bmax[1] > y0
            && bmin[2] < z0 + edge
            && bmax[2] > z0
    }
}
