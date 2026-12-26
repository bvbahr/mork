use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::{Identified, Structural};
use crate::identity::IdentityHasher;

mod validate;

#[cfg(test)]
pub(crate) use validate::{
    DoorInstance, GateOpening, LadderRun, StairFlight, VariantSummary, validate_all, validate_variant,
};

/// Compiled placement stores at most this many stretch bands per axis; a third band on one axis is
/// refused at load so placement stays fixed-size and `Copy`.
pub const MAX_STRETCH_BANDS_PER_AXIS: usize = 2;

/// Hard upper ends enforced in code that no `buildings.json` `capacities` block may raise.
pub const MAX_BUILDING_FOOTPRINT: u16 = 128;
pub const MAX_BUILDING_HEIGHT: u16 = 256;
pub const MAX_BUILDING_STOREYS: u8 = 16;
pub const MAX_BUILDING_PLANS: u32 = 256;
pub const MAX_BUILDING_TOTAL_STOREYS: u32 = MAX_BUILDING_PLANS * MAX_BUILDING_STOREYS as u32;
pub const MAX_BUILDING_LAYOUTS: u32 = 64;
pub const MAX_BUILDING_LOOKS: u32 = 64;
pub const MAX_BUILDING_LETTERS_PER_PLAN: u32 = 64;
pub const MAX_BUILDING_DOORS: u32 = 64;
pub const MAX_BUILDING_VARIANTS_PER_PLAN: u32 = 1024;
pub const MAX_PLACED_BUILDINGS_LIMIT: u32 = 65_536;
pub const MAX_BUILDING_OVERHANG: u8 = 2;
pub const MAX_BUILDING_LIBRARY_BYTES: usize = 1024 * 1024;
pub const MAX_BUILDING_ERRORS: usize = 32;

/// Cardinal horizontal direction in building-local and world coordinates (`+z`, `+x`, `-z`, `-x`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    Pz,
    Px,
    Nz,
    Nx,
}

impl Dir {
    /// Quarter-turn index from `+z` toward `+x` (`0..4`), matching ladder facings.
    pub const fn to_index(self) -> usize {
        match self {
            Self::Pz => 0,
            Self::Px => 1,
            Self::Nz => 2,
            Self::Nx => 3,
        }
    }

    /// Direction for a quarter-turn index modulo 4.
    pub const fn from_index(index: usize) -> Self {
        match index & 3 {
            0 => Self::Pz,
            1 => Self::Px,
            2 => Self::Nz,
            _ => Self::Nx,
        }
    }

    /// Unit horizontal step `(dx, dz)` along this direction.
    pub const fn delta(self) -> (i32, i32) {
        match self {
            Self::Pz => (0, 1),
            Self::Px => (1, 0),
            Self::Nz => (0, -1),
            Self::Nx => (-1, 0),
        }
    }

    #[must_use]
    pub const fn opposite(self) -> Self {
        Self::from_index(self.to_index() + 2)
    }

    pub const fn perpendicular(self, other: Self) -> bool {
        (self.to_index() & 1) != (other.to_index() & 1)
    }

    #[must_use]
    pub const fn mirror_x(self) -> Self {
        match self {
            Self::Px => Self::Nx,
            Self::Nx => Self::Px,
            other => other,
        }
    }

    #[must_use]
    pub const fn turn(self, quarter_turns: u8) -> Self {
        let delta = match quarter_turns & 3 {
            0 => 0,
            1 => 1,
            2 => 2,
            _ => 3,
        };
        Self::from_index(self.to_index() + delta)
    }

    #[must_use]
    pub const fn transform(self, mirror_x: bool, quarter_turns: u8) -> Self {
        let mirrored = if mirror_x { self.mirror_x() } else { self };
        mirrored.turn(quarter_turns)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Pz => "pz",
            Self::Px => "px",
            Self::Nz => "nz",
            Self::Nx => "nx",
        }
    }

    const fn tag(self) -> u32 {
        match self {
            Self::Pz => 0,
            Self::Px => 1,
            Self::Nz => 2,
            Self::Nx => 3,
        }
    }
}

/// Horizontal axis in building-local coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    X,
    Z,
}

impl Axis {
    pub const fn name(self) -> &'static str {
        match self {
            Self::X => "x",
            Self::Z => "z",
        }
    }

    const fn tag(self) -> u32 {
        match self {
            Self::X => 0,
            Self::Z => 1,
        }
    }
}

/// Which gable end of a pitched roof along `ridge_along` (`low` = `0`, `high` = `len - 1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GableEnd {
    Low,
    High,
}

impl GableEnd {
    const fn tag(self) -> u32 {
        match self {
            Self::Low => 0,
            Self::High => 1,
        }
    }
}

/// Vertical block band `[from, to)` inside a storey (`0..storey_height`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Band {
    pub from: u8,
    pub to: u8,
    pub role: String,
}

/// Meaning of one storey-grid letter over `0..storey_height`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum LetterDef {
    Column { bands: Vec<Band> },
    Door { height: u8, open_toward: Dir, hinge_toward: Dir, role: String, above: Vec<Band> },
    Gate { height: u8, above: Vec<Band> },
    Stair { rise: u8, ascend: Dir, role: String },
    Ladder { facing: Dir, role: String },
}

/// Floor slab directly beneath walking floor `ly = 0`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SlabDef {
    pub depth: u8,
    pub role: String,
}

/// Sub-slab foundation extending downward to natural ground, capped at `max_depth`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FoundationDef {
    pub max_depth: u8,
    pub role: String,
}

/// Repeatable even-aligned slice along one horizontal axis.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StretchBand {
    pub axis: Axis,
    pub from: u16,
    pub width: u16,
    pub min_repeats: u16,
    pub max_repeats: u16,
}

/// Roof bulkhead enclosure reusing a smaller storey grid from `plan.storeys`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BulkheadDef {
    pub x: u16,
    pub z: u16,
    pub storey: String,
}

/// Window punched in one gable end of a pitched roof.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LoftWindowDef {
    pub end: GableEnd,
    pub span: [u16; 2],
    pub dy: [u8; 2],
    pub role: String,
    /// Optional apron role beneath `dy[0]`, written as `null` when absent so an omitted field is refused.
    #[serde(deserialize_with = "Option::deserialize")]
    pub sill_role: Option<String>,
}

/// Roof geometry above `top_y`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum RoofDef {
    Flat {
        parapet_height: u8,
        parapet_role: String,
        /// Optional roof bulkhead, written as `null` when absent so an omitted field is refused.
        #[serde(deserialize_with = "Option::deserialize")]
        bulkhead: Option<BulkheadDef>,
    },
    Pitched {
        ridge_along: Axis,
        rise: u8,
        run: u8,
        overhang: u8,
        roof_role: String,
        gable_role: String,
        eave_role: String,
        accessible: bool,
        loft_windows: BTreeMap<String, LoftWindowDef>,
    },
}

/// One storey plan grid (`rows[z]` from `z = 0` to `D - 1`, char `x` from `0` to `W - 1`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoreyDef {
    pub rows: Vec<String>,
}

/// Weighted storey stack and roof choice.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutDef {
    pub weight: u32,
    pub storeys: Vec<String>,
    pub roof: RoofDef,
}

/// Weighted material mapping from role keys to block entry keys (`<pack>:<name>`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LookDef {
    pub weight: u32,
    pub blocks: BTreeMap<String, String>,
}

/// One moddable building plan definition.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BuildingPlan {
    pub width: u16,
    pub depth: u16,
    pub storey_height: u8,
    pub allow_mirror: bool,
    pub front: Dir,
    pub slab: SlabDef,
    pub foundation: FoundationDef,
    pub stretches: BTreeMap<String, StretchBand>,
    pub letters: BTreeMap<String, LetterDef>,
    pub storeys: BTreeMap<String, StoreyDef>,
    pub layouts: BTreeMap<String, LayoutDef>,
    pub looks: BTreeMap<String, LookDef>,
}

/// Declared load-time bounds sizing the building library and placement arenas (D-PSG42SGCEEZ762OS).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BuildingCapacities {
    pub plans: u32,
    pub storeys: u32,
    pub layouts: u32,
    pub looks: u32,
    pub letters_per_plan: u32,
    pub max_footprint: u16,
    pub max_storeys: u8,
    pub max_doors: u32,
    pub max_variants_per_plan: u32,
    pub max_placed_buildings: u32,
}

/// `buildings.json`: peer-shared building plans and their declared capacities. Wholly structural,
/// because clients generate unedited built chunks identically to the server.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BuildingsContent {
    pub capacities: BuildingCapacities,
    pub plans: BTreeMap<String, BuildingPlan>,
}

fn feed_len(into: &mut IdentityHasher, len: usize) {
    into.u32(u32::try_from(len).expect("a building content list is short"));
}

fn feed_bands(into: &mut IdentityHasher, bands: &[Band]) {
    feed_len(into, bands.len());
    for Band { from, to, role } in bands {
        into.u32(u32::from(*from));
        into.u32(u32::from(*to));
        into.text(role);
    }
}

fn feed_letter(into: &mut IdentityHasher, letter: &LetterDef) {
    match letter {
        LetterDef::Column { bands } => {
            into.u32(0);
            feed_bands(into, bands);
        }
        LetterDef::Door { height, open_toward, hinge_toward, role, above } => {
            into.u32(1);
            into.u32(u32::from(*height));
            into.u32(open_toward.tag());
            into.u32(hinge_toward.tag());
            into.text(role);
            feed_bands(into, above);
        }
        LetterDef::Gate { height, above } => {
            into.u32(2);
            into.u32(u32::from(*height));
            feed_bands(into, above);
        }
        LetterDef::Stair { rise, ascend, role } => {
            into.u32(3);
            into.u32(u32::from(*rise));
            into.u32(ascend.tag());
            into.text(role);
        }
        LetterDef::Ladder { facing, role } => {
            into.u32(4);
            into.u32(facing.tag());
            into.text(role);
        }
    }
}

fn feed_roof(into: &mut IdentityHasher, roof: &RoofDef) {
    match roof {
        RoofDef::Flat { parapet_height, parapet_role, bulkhead } => {
            into.u32(0);
            into.u32(u32::from(*parapet_height));
            into.text(parapet_role);
            match bulkhead {
                None => into.u32(0),
                Some(BulkheadDef { x, z, storey }) => {
                    into.u32(1);
                    into.u32(u32::from(*x));
                    into.u32(u32::from(*z));
                    into.text(storey);
                }
            }
        }
        RoofDef::Pitched {
            ridge_along,
            rise,
            run,
            overhang,
            roof_role,
            gable_role,
            eave_role,
            accessible,
            loft_windows,
        } => {
            into.u32(1);
            into.u32(ridge_along.tag());
            into.u32(u32::from(*rise));
            into.u32(u32::from(*run));
            into.u32(u32::from(*overhang));
            into.text(roof_role);
            into.text(gable_role);
            into.text(eave_role);
            into.u32(u32::from(*accessible));
            feed_len(into, loft_windows.len());
            for (name, LoftWindowDef { end, span, dy, role, sill_role }) in loft_windows {
                into.text(name);
                into.u32(end.tag());
                into.u32(u32::from(span[0]));
                into.u32(u32::from(span[1]));
                into.u32(u32::from(dy[0]));
                into.u32(u32::from(dy[1]));
                into.text(role);
                match sill_role {
                    None => into.u32(0),
                    Some(sill) => {
                        into.u32(1);
                        into.text(sill);
                    }
                }
            }
        }
    }
}

fn feed_plan(into: &mut IdentityHasher, plan: &BuildingPlan) {
    let BuildingPlan {
        width,
        depth,
        storey_height,
        allow_mirror,
        front,
        slab: SlabDef { depth: slab_depth, role: slab_role },
        foundation: FoundationDef { max_depth: foundation_max_depth, role: foundation_role },
        stretches,
        letters,
        storeys,
        layouts,
        looks,
    } = plan;
    into.u32(u32::from(*width));
    into.u32(u32::from(*depth));
    into.u32(u32::from(*storey_height));
    into.u32(u32::from(*allow_mirror));
    into.u32(front.tag());
    into.u32(u32::from(*slab_depth));
    into.text(slab_role);
    into.u32(u32::from(*foundation_max_depth));
    into.text(foundation_role);

    feed_len(into, stretches.len());
    for (name, StretchBand { axis, from, width: band_width, min_repeats, max_repeats }) in stretches {
        into.text(name);
        into.u32(axis.tag());
        into.u32(u32::from(*from));
        into.u32(u32::from(*band_width));
        into.u32(u32::from(*min_repeats));
        into.u32(u32::from(*max_repeats));
    }

    feed_len(into, letters.len());
    for (key, letter) in letters {
        into.text(key);
        feed_letter(into, letter);
    }

    feed_len(into, storeys.len());
    for (name, StoreyDef { rows }) in storeys {
        into.text(name);
        into.texts(rows.iter().map(String::as_str));
    }

    feed_len(into, layouts.len());
    for (name, LayoutDef { weight, storeys: layout_storeys, roof }) in layouts {
        into.text(name);
        into.u32(*weight);
        into.texts(layout_storeys.iter().map(String::as_str));
        feed_roof(into, roof);
    }

    feed_len(into, looks.len());
    for (name, LookDef { weight, blocks }) in looks {
        into.text(name);
        into.u32(*weight);
        feed_len(into, blocks.len());
        for (role, block) in blocks {
            into.text(role);
            into.text(block);
        }
    }
}

impl Structural for BuildingsContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self {
            capacities:
                BuildingCapacities {
                    plans: cap_plans,
                    storeys: cap_storeys,
                    layouts: cap_layouts,
                    looks: cap_looks,
                    letters_per_plan,
                    max_footprint,
                    max_storeys,
                    max_doors,
                    max_variants_per_plan,
                    max_placed_buildings,
                },
            plans,
        } = self;
        for cap in [
            *cap_plans,
            *cap_storeys,
            *cap_layouts,
            *cap_looks,
            *letters_per_plan,
            u32::from(*max_footprint),
            u32::from(*max_storeys),
            *max_doors,
            *max_variants_per_plan,
            *max_placed_buildings,
        ] {
            into.u32(cap);
        }
        feed_len(into, plans.len());
        for (name, plan) in plans {
            into.text(name);
            feed_plan(into, plan);
        }
    }
}

impl Identified for BuildingsContent {
    fn feed_tunable(&self, _: &mut IdentityHasher) {}
}

#[cfg(test)]
mod negatives_tests;
#[cfg(test)]
mod tests;
