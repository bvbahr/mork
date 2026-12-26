//! Seeded trees and loose rocks ("plants") on faceted map ground (`task/woods-and-rocks`), plus
//! the preallocated removal store that keeps felled and dug-out plants gone across saves.
//!
//! All placement arithmetic is integer-only (`D-276Z5EFVMZJ73CIW`) and zero-allocation
//! (`D-PSG42SGCEEZ762OS`). What a kind is (size, shares, toughness) lives in content; how it is
//! placed and stored lives here.

use serde::Deserialize;

use super::coords::{ColumnPos, VoxelPos};
use super::map::Q;
use crate::content::Toughness;
use crate::movement::facets;

mod place;
mod removal;
#[cfg(test)]
mod tests;

pub use place::{column_plants, plant_at_cell, wood_field};
pub use removal::{PlantRemovalError, PlantRemovalStore, PlantRestoreError, Pool, RemovedEvent, SavedPlantRemoval};

/// Maximum distinct plant kinds supported by content and instanced rendering.
pub const MAX_PLANT_KINDS: usize = 16;
/// Small-body collision radius ceiling in millimetres (`<= 0.50 m`, `DESIGN-obstacles.md` §1).
pub const SMALL_PLANT_RADIUS_MM: i32 = 500;
/// Large-body collision radius ceiling in millimetres (`<= 1.50 m`).
pub const LARGE_PLANT_RADIUS_MM: i32 = 1_500;
/// Maximum plant height in millimetres (`32 m`).
pub const MAX_PLANT_HEIGHT_MM: i32 = 32_000;

/// Plant cell side in voxels (4 m). Four cells fit in one 16×16-voxel chunk column.
pub const CELL: i64 = 8;
/// Clearance kept from built structures (roads, places, lone buildings), in voxels (4 m).
pub const CLEAR_OF_BUILT: i64 = 8;
/// Nominal clearance radius of a large plant slot, in voxels (1.5 m).
pub const LARGE_RADIUS: i64 = 3;
/// Nominal clearance radius of a small plant slot, in voxels (0.5 m).
pub const SMALL_RADIUS: i64 = 1;
/// Distance inside a tunnel mouth that still clears plants like an open road, in voxels (12 m).
pub const MOUTH: i64 = 24;
/// Plant cells along one edge of a chunk column (`EDGE / CELL = 2`).
pub const CELLS_PER_COLUMN_SIDE: i64 = 2;
/// Plant cells in one chunk column (`2 × 2 = 4`).
pub const CELLS_PER_COLUMN: usize = 4;

/// Fixed placement salts: part of the world contract (`DESIGN.md` §2).
pub const PLANT_SALT_SPOT: u64 = 900;
pub const PLANT_SALT_KIND: u64 = 901;
pub const PLANT_SALT_WOOD: [u64; 2] = [902, 903];

/// Facet length units per `1/Q` of a voxel (`facets::VOXEL / Q = 524_288 / 256 = 2_048`).
const UNITS_PER_Q: i64 = (facets::VOXEL as i64) / Q;
const _: () = assert!((facets::VOXEL as i64) % Q == 0 && UNITS_PER_Q == 2_048);

std::thread_local! {
    static COLUMN_DERIVATIONS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many times [`ColumnPlants::of`] has run on this thread (used by regression tests checking
/// that steady-state ticks look up cached held columns rather than re-deriving them).
pub fn column_derivations() -> u64 {
    COLUMN_DERIVATIONS.with(std::cell::Cell::get)
}

/// The 16 procedural plant mesh shapes produced by the repository's model pipeline.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlantShape {
    PineLow = 0,
    PineMid = 1,
    PineTall = 2,
    Leaf = 3,
    Dead = 4,
    RockLow = 5,
    RockMid = 6,
    RockHigh = 7,
    Boulder = 8,
    CrookedPine = 9,
    ThinPine = 10,
    Snag = 11,
    StoneLow = 12,
    StoneHigh = 13,
    Block = 14,
    Tor = 15,
}

impl PlantShape {
    pub const COUNT: usize = 16;

    pub const fn index(self) -> u8 {
        self as u8
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PineLow => "pine_low",
            Self::PineMid => "pine_mid",
            Self::PineTall => "pine_tall",
            Self::Leaf => "leaf",
            Self::Dead => "dead",
            Self::RockLow => "rock_low",
            Self::RockMid => "rock_mid",
            Self::RockHigh => "rock_high",
            Self::Boulder => "boulder",
            Self::CrookedPine => "crooked_pine",
            Self::ThinPine => "thin_pine",
            Self::Snag => "snag",
            Self::StoneLow => "stone_low",
            Self::StoneHigh => "stone_high",
            Self::Block => "block",
            Self::Tor => "tor",
        }
    }
}

/// One resolved kind of tree or rock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlantKind {
    pub shape: PlantShape,
    pub radius_mm: i32,
    pub height_mm: i32,
    pub tree: bool,
    pub toughness: Toughness,
}

impl PlantKind {
    /// Solid cylinder radius in `movement::facets` length units (`1 m = facets::METRE = 2^20`).
    pub const fn radius_units(self) -> i32 {
        ((self.radius_mm as i64 * facets::METRE as i64 + 500) / 1000) as i32
    }

    /// Solid body height above the ground spot in `movement::facets` length units.
    pub const fn height_units(self) -> i32 {
        ((self.height_mm as i64 * facets::METRE as i64 + 500) / 1000) as i32
    }

    /// Whether actors may stand on the top face (rocks yes, trees no).
    pub const fn flat_top(self) -> bool {
        !self.tree
    }
}

/// Growth densities and treeline parameters for one country (all chances out of 256).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grow {
    pub edge: i64,
    pub thick: i64,
    pub lone: i64,
    pub rock: i64,
    pub steep: i64,
    pub dead: i64,
    /// Height band `[from, to)` in voxels over which trees thin to zero, or `None` for no cutoff.
    pub treeline: Option<[i64; 2]>,
}

/// Fixed-capacity cumulative weight table over an 8-bit draw (`0..256`), preserving content order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeightTable {
    entries: [(i64, u8); MAX_PLANT_KINDS],
    len: u8,
}

impl WeightTable {
    pub const EMPTY: Self = Self { entries: [(0, 0); MAX_PLANT_KINDS], len: 0 };

    pub fn from_cumulative(pairs: &[(i64, u8)]) -> Self {
        assert!(pairs.len() <= MAX_PLANT_KINDS, "weight table exceeds MAX_PLANT_KINDS");
        let mut entries = [(0, 0); MAX_PLANT_KINDS];
        for (slot, &pair) in entries.iter_mut().zip(pairs) {
            *slot = pair;
        }
        Self { entries, len: pairs.len() as u8 }
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub fn pick(&self, draw: i64) -> u8 {
        debug_assert!(self.len > 0, "cannot pick from an empty plant weight table");
        let slice = &self.entries[..usize::from(self.len)];
        slice.iter().find(|&&(below, _)| draw < below).unwrap_or(&slice[slice.len() - 1]).1
    }
}

/// Resolved growth numbers and weighted kind lists for one country.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountryPlants {
    pub grow: Grow,
    /// Live tree pick tables: index 0 = small slot, index 1 = large slot.
    pub trees: [WeightTable; 2],
    /// Dead tree kind index (used when `grow.dead > 0`).
    pub dead: u8,
    /// Rock pick tables: index 0 = small slot, index 1 = large slot.
    pub rocks: [WeightTable; 2],
}

/// Resolved plant rules from shared content: generic kinds plus per-country tables in
/// `Map::countries` order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlantRules {
    pub kinds: Vec<PlantKind>,
    pub countries: Vec<CountryPlants>,
}

impl PlantRules {
    #[inline]
    pub fn kind(&self, id: u8) -> &PlantKind {
        &self.kinds[usize::from(id)]
    }
}

/// Stable identity of one plant in a world (`DESIGN-obstacles.md` §4): its owning chunk column and
/// cell index (`oz * 2 + ox` in `0..4`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlantId {
    pub column: ColumnPos,
    pub cell: u8,
}

impl PlantId {
    pub const fn new(column: ColumnPos, cell: u8) -> Self {
        Self { column, cell }
    }

    /// Cell coordinates `[cx, cz]` in the world's 4 m plant grid.
    pub const fn world_cell(self) -> [i64; 2] {
        let ox = (self.cell & 1) as i64;
        let oz = ((self.cell >> 1) & 1) as i64;
        [self.column.x as i64 * CELLS_PER_COLUMN_SIDE + ox, self.column.z as i64 * CELLS_PER_COLUMN_SIDE + oz]
    }
}

/// One standing plant placed in a 4 m cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plant {
    /// World horizontal centre in `Q`ths (256ths) of a voxel.
    pub at: [i64; 2],
    /// Natural ground height at `at` on the spot's facet, in `Q`ths of a voxel.
    pub height: i64,
    /// Steepness of the spot's facet in 1024ths (`((b - a)^2 + (c - b)^2).isqrt()`).
    pub steep: i64,
    /// Kind index into [`PlantRules::kinds`].
    pub kind: u8,
    /// Whether drawn in a large slot (1 in 8).
    pub large: bool,
    /// Deterministic turn and minor visual scale variation; changes no body.
    pub look: u16,
}

impl Plant {
    /// The single voxel directly supporting this plant's ground spot (`DESIGN-obstacles.md` §4),
    /// natural sliver included. Always lies inside the owning `ColumnPos`.
    #[inline]
    pub const fn support_voxel(self) -> VoxelPos {
        VoxelPos::new(
            self.at[0].div_euclid(Q) as i32,
            (self.height - 1).div_euclid(Q) as i32,
            self.at[1].div_euclid(Q) as i32,
        )
    }

    /// Horizontal centre `[x, z]` in `movement::facets` length units (`1 m = facets::METRE = 2^20`).
    #[inline]
    pub const fn centre_units(self) -> [i64; 2] {
        [self.at[0] * UNITS_PER_Q, self.at[1] * UNITS_PER_Q]
    }

    /// Ground height at `at` in `movement::facets` length units.
    #[inline]
    pub const fn ground_y_units(self) -> i64 {
        self.height * UNITS_PER_Q
    }

    /// Bottom of the solid cylinder in `movement::facets` length units, including the downhill
    /// slope skirt `height - (r_p * steep / 1024) - VOXEL / 2` (`DESIGN-obstacles.md` §1).
    #[inline]
    pub const fn base_y_units(self, kind: &PlantKind) -> i64 {
        let skirt = (kind.radius_units() as i64 * self.steep) / 1024 + (facets::VOXEL as i64) / 2;
        self.ground_y_units() - skirt
    }

    /// Top of the solid cylinder in `movement::facets` length units.
    #[inline]
    pub const fn top_y_units(self, kind: &PlantKind) -> i64 {
        self.ground_y_units() + kind.height_units() as i64
    }
}

/// The at most four standing plants owned by one 8×8 m chunk column (`oz * 2 + ox`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColumnPlants {
    pub plants: [Option<Plant>; CELLS_PER_COLUMN],
}

impl ColumnPlants {
    pub const EMPTY: Self = Self { plants: [None; CELLS_PER_COLUMN] };

    /// Derives the standing plants of `column` from `list` (which must belong to `column`'s map
    /// square) and `removed_mask` (bits `0..4` mark removed cells).
    pub fn of(
        map: &super::map::Map,
        rules: &PlantRules,
        list: &super::map::List,
        seed: u64,
        column: ColumnPos,
        removed_mask: u8,
    ) -> Self {
        COLUMN_DERIVATIONS.with(|count| count.set(count.get().wrapping_add(1)));
        column_plants(map, rules, list, seed, column, removed_mask)
    }

    /// Yields `(PlantId, Plant)` for every standing plant in this column, in cell order `0..4`.
    pub fn iter(&self, column: ColumnPos) -> impl Iterator<Item = (PlantId, Plant)> + '_ {
        self.plants
            .iter()
            .enumerate()
            .filter_map(move |(cell, plant)| plant.map(|p| (PlantId::new(column, cell as u8), p)))
    }

    /// How many plants are standing in this column.
    pub fn count(&self) -> usize {
        self.plants.iter().filter(|p| p.is_some()).count()
    }

    /// 4-bit mask with bit `cell` set for every standing plant in this column.
    #[inline]
    pub const fn standing_mask(&self) -> u8 {
        let mut mask = 0u8;
        let mut cell = 0usize;
        while cell < CELLS_PER_COLUMN {
            if self.plants[cell].is_some() {
                mask |= 1u8 << cell;
            }
            cell += 1;
        }
        mask
    }

    /// Returns a copy with every cell whose bit is set in `removed_mask` cleared to `None`.
    #[inline]
    #[must_use]
    pub const fn without_mask(mut self, removed_mask: u8) -> Self {
        if removed_mask == 0 {
            return self;
        }
        let mut cell = 0usize;
        while cell < CELLS_PER_COLUMN {
            if (removed_mask & (1u8 << cell)) != 0 {
                self.plants[cell] = None;
            }
            cell += 1;
        }
        self
    }
}
