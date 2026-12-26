use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

mod reach;
mod variant;

use super::{
    Axis, Band, BuildingCapacities, BuildingPlan, BuildingsContent, Dir, LetterDef, MAX_BUILDING_DOORS,
    MAX_BUILDING_ERRORS, MAX_BUILDING_FOOTPRINT, MAX_BUILDING_HEIGHT, MAX_BUILDING_LAYOUTS,
    MAX_BUILDING_LETTERS_PER_PLAN, MAX_BUILDING_LIBRARY_BYTES, MAX_BUILDING_LOOKS, MAX_BUILDING_OVERHANG,
    MAX_BUILDING_PLANS, MAX_BUILDING_STOREYS, MAX_BUILDING_TOTAL_STOREYS, MAX_BUILDING_VARIANTS_PER_PLAN,
    MAX_PLACED_BUILDINGS_LIMIT, MAX_STRETCH_BANDS_PER_AXIS, RoofDef, StoreyDef,
};
use crate::content::{BlocksContent, Content, SharedFile, validate_entry_key};
use crate::world::block::MorkBlockTable;
use crate::world::buildings::{CompiledLibrary, ExpandedVariant, VariantKey, enumerate_stretches};
use reach::BfsScratch;

/// One structured validation failure formatted as `[code] <plan> (<variant>) @ <spot>: <message>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CheckError {
    pub code: &'static str,
    pub plan: String,
    pub variant: String,
    pub spot: String,
    pub message: String,
}

impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {} ({}) @ {}: {}", self.code, self.plan, self.variant, self.spot, self.message)
    }
}

pub(super) fn check_error(
    code: &'static str,
    plan: impl Into<String>,
    variant: impl Into<String>,
    spot: impl Into<String>,
    message: impl Into<String>,
) -> CheckError {
    CheckError { code, plan: plan.into(), variant: variant.into(), spot: spot.into(), message: message.into() }
}

/// Bounded fault accumulator capped at [`MAX_BUILDING_ERRORS`] so a malformed file cannot generate
/// unbounded diagnostics or keep scanning once the cap is reached.
pub(super) struct ErrorBag {
    items: Vec<CheckError>,
}

impl ErrorBag {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn push(&mut self, err: CheckError) {
        if self.items.len() < MAX_BUILDING_ERRORS {
            self.items.push(err);
        }
    }

    pub fn extend(&mut self, errs: impl IntoIterator<Item = CheckError>) {
        for err in errs {
            if self.is_full() {
                break;
            }
            self.items.push(err);
        }
    }

    pub fn is_full(&self) -> bool {
        self.items.len() >= MAX_BUILDING_ERRORS
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn first(&self) -> Option<&CheckError> {
        self.items.first()
    }

    pub fn into_vec(self) -> Vec<CheckError> {
        self.items
    }
}

/// Extracted hinged doorway instance in world-oriented local coordinates.
#[derive(Clone, Debug)]
pub(crate) struct DoorInstance {
    pub storey_label: String,
    pub base_y: i32,
    pub height: i32,
    pub cells: [(i32, i32); 2],
    pub open_toward: Dir,
    #[cfg_attr(not(test), allow(dead_code))]
    pub hinge_toward: Dir,
    #[allow(dead_code)]
    pub backing: [(i32, i32); 2],
    pub leaf: [(i32, i32); 2],
    pub exterior: bool,
    pub on_bulkhead: bool,
}

/// Extracted stair flight connecting storey `storey` to `storey + 1`.
#[derive(Clone, Debug)]
pub(crate) struct StairFlight {
    pub storey: i32,
    #[cfg_attr(not(test), allow(dead_code))]
    pub ascend: Dir,
    pub approach: Vec<(i32, i32)>,
    pub lower_landing: Vec<(i32, i32)>,
    pub upper_landing_a: Vec<(i32, i32)>,
    pub upper_landing_b: Vec<(i32, i32)>,
    pub steps: Vec<(i32, i32, i32)>,
}

/// Extracted ladder run and its clear hatch column behind the rungs.
#[derive(Clone, Debug)]
pub(crate) struct LadderRun {
    pub storey: i32,
    #[cfg_attr(not(test), allow(dead_code))]
    pub facing: Dir,
    pub cells: Vec<(i32, i32)>,
    pub hatch: Vec<(i32, i32)>,
}

/// Extracted open gate opening on a perimeter wall.
#[derive(Clone, Debug)]
pub(crate) struct GateOpening {
    pub storey: i32,
    pub height: i32,
    pub cells: Vec<(i32, i32)>,
    pub inward: Dir,
}

/// Extracted geometry and reachability summary for one validated building variant.
#[derive(Clone, Debug)]
pub(crate) struct VariantSummary {
    #[cfg_attr(not(test), allow(dead_code))]
    pub doors: Vec<DoorInstance>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub stairs: Vec<StairFlight>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub ladders: Vec<LadderRun>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub gates: Vec<GateOpening>,
    #[allow(dead_code)]
    pub rooms_checked: usize,
    #[allow(dead_code)]
    pub zombie_storeys_reached: BTreeSet<i32>,
    #[allow(dead_code)]
    pub player_levels_reached: BTreeSet<i32>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum RoleContract {
    Cube,
    SolidCube,
    Ladder,
}

impl Content for BuildingsContent {
    const FILE: &'static str = "buildings.json";
    type Kind = SharedFile;

    fn validate(&self) -> Result<(), String> {
        let mut errors = ErrorBag::new();
        validate_global_capacities(self, &mut errors);
        if let Some(first) = errors.first() {
            return Err(first.to_string());
        }
        for (plan_name, plan) in &self.plans {
            validate_plan_static(plan_name, plan, &self.capacities, None, &mut errors);
            if errors.is_full() {
                break;
            }
        }
        if let Some(first) = errors.first() { Err(first.to_string()) } else { Ok(()) }
    }
}

impl BuildingsContent {
    /// Full load-time validation of every building plan against `blocks` (rules C01–C09).
    pub fn validate_against_blocks(&self, blocks: &BlocksContent) -> Result<(), String> {
        validate_all(self, blocks)
            .map(|_| ())
            .map_err(|errors| errors.first().map_or_else(|| "invalid buildings.json".to_owned(), ToString::to_string))
    }
}

/// Counts total seed-selectable variants of `plan` (layouts × looks × stretches × mirrors × 4 turns),
/// saturating on overflow so a malformed stretch spec still fails capacity checks cleanly.
pub(crate) fn count_plan_variants(plan: &BuildingPlan) -> u64 {
    let layouts = u64::try_from(plan.layouts.len()).unwrap_or(u64::MAX);
    let looks = u64::try_from(plan.looks.len()).unwrap_or(u64::MAX);
    let mirrors: u64 = if plan.allow_mirror { 2 } else { 1 };
    let mut total = layouts.saturating_mul(looks).saturating_mul(mirrors).saturating_mul(4);
    for band in plan.stretches.values() {
        let choices = u64::from(band.max_repeats.saturating_sub(band.min_repeats)).saturating_add(1);
        total = total.saturating_mul(choices);
    }
    total
}

/// Validates every plan in `content` against `blocks` (C01–C09), returning the count of
/// seed-selectable variants per plan when valid or up to [`MAX_BUILDING_ERRORS`] collected
/// [`CheckError`]s on failure.
///
/// Hard code caps are checked first before scanning any plan; a plan refused for its shape is not
/// scanned further; compiled library heap usage is bounded to [`MAX_BUILDING_LIBRARY_BYTES`]; and
/// per-variant geometric and reachability checks deduplicate solid/opacity-equivalent looks and D4
/// `(mirror_x, turn)` symmetries.
pub(crate) fn validate_all(
    content: &BuildingsContent,
    blocks: &BlocksContent,
) -> Result<BTreeMap<String, usize>, Vec<CheckError>> {
    let mut errors = ErrorBag::new();
    validate_global_capacities(content, &mut errors);
    if !errors.is_empty() {
        return Err(errors.into_vec());
    }

    let table = blocks.table();
    for (plan_name, plan) in &content.plans {
        validate_plan_static(plan_name, plan, &content.capacities, Some((blocks, &table)), &mut errors);
        if errors.is_full() {
            break;
        }
    }
    if !errors.is_empty() {
        return Err(errors.into_vec());
    }

    if let Err((over_plan, used_bytes)) = CompiledLibrary::try_compile(content, blocks, MAX_BUILDING_LIBRARY_BYTES) {
        errors.push(check_error(
            "C01",
            over_plan,
            "static",
            "library_memory",
            format!("compiled library reached {used_bytes} bytes, exceeding limit {MAX_BUILDING_LIBRARY_BYTES}"),
        ));
        return Err(errors.into_vec());
    }

    let mut scratch = BfsScratch::default();
    let mut variant_counts = BTreeMap::new();
    'plans: for (plan_name, plan) in &content.plans {
        let unique_looks = deduplicate_looks(plan, blocks, &table);
        let stretches = enumerate_stretches(plan);
        for layout_name in plan.layouts.keys() {
            for look_name in &unique_looks {
                for st in &stretches {
                    let key = VariantKey {
                        plan: plan_name.clone(),
                        layout: layout_name.clone(),
                        look: (*look_name).to_owned(),
                        stretches: st.clone(),
                        mirror_x: false,
                        turn: 0,
                    };
                    match ExpandedVariant::build(key, plan, blocks) {
                        Ok(var) => {
                            if let Err(var_errs) =
                                variant::validate_variant_with_scratch(&var, &content.capacities, &table, &mut scratch)
                            {
                                errors.extend(var_errs);
                            }
                        }
                        Err(msg) => errors.push(check_error("C02", plan_name, "expand", "plan", msg)),
                    }
                    if errors.is_full() {
                        break 'plans;
                    }
                }
            }
        }
        variant_counts.insert(plan_name.clone(), usize::try_from(count_plan_variants(plan)).unwrap_or(usize::MAX));
    }

    if errors.is_empty() { Ok(variant_counts) } else { Err(errors.into_vec()) }
}

/// Validates one concrete expanded variant (including arbitrary `mirror_x` and `turn`) and returns
/// its extracted doors, stairs, ladders, gates, and reachability summary.
#[cfg(test)]
pub(crate) fn validate_variant(
    var: &ExpandedVariant,
    cap: &BuildingCapacities,
    table: &MorkBlockTable,
) -> Result<VariantSummary, Vec<CheckError>> {
    let mut scratch = BfsScratch::default();
    variant::validate_variant_with_scratch(var, cap, table, &mut scratch)
}

fn deduplicate_looks<'a>(plan: &'a BuildingPlan, blocks: &BlocksContent, table: &MorkBlockTable) -> Vec<&'a str> {
    let mut seen: BTreeSet<Vec<(String, bool, bool, bool)>> = BTreeSet::new();
    let mut chosen = Vec::new();
    for (look_name, look) in &plan.looks {
        let sig: Vec<(String, bool, bool, bool)> = look
            .blocks
            .iter()
            .map(|(role, block_key)| {
                let id = blocks.id(block_key).or_else(|| blocks.facing_id(block_key, 0)).unwrap_or(0);
                (role.clone(), table.solid(id), table.opaque(id), table.ladder(id).is_some())
            })
            .collect();
        if seen.insert(sig) {
            chosen.push(look_name.as_str());
        }
    }
    chosen
}

fn validate_capacity_limits(cap: &BuildingCapacities, errors: &mut ErrorBag) {
    let bounds: [(&str, u32, u32); 10] = [
        ("capacities.plans", cap.plans, MAX_BUILDING_PLANS),
        ("capacities.storeys", cap.storeys, MAX_BUILDING_TOTAL_STOREYS),
        ("capacities.layouts", cap.layouts, MAX_BUILDING_LAYOUTS),
        ("capacities.looks", cap.looks, MAX_BUILDING_LOOKS),
        ("capacities.letters_per_plan", cap.letters_per_plan, MAX_BUILDING_LETTERS_PER_PLAN),
        ("capacities.max_footprint", u32::from(cap.max_footprint), u32::from(MAX_BUILDING_FOOTPRINT)),
        ("capacities.max_storeys", u32::from(cap.max_storeys), u32::from(MAX_BUILDING_STOREYS)),
        ("capacities.max_doors", cap.max_doors, MAX_BUILDING_DOORS),
        ("capacities.max_variants_per_plan", cap.max_variants_per_plan, MAX_BUILDING_VARIANTS_PER_PLAN),
        ("capacities.max_placed_buildings", cap.max_placed_buildings, MAX_PLACED_BUILDINGS_LIMIT),
    ];
    for (spot, declared, limit) in bounds {
        if declared > limit {
            errors.push(check_error(
                "C01",
                "<set>",
                "load",
                spot,
                format!("declared capacity {declared} exceeds code limit {limit}"),
            ));
        }
    }
}

fn validate_global_capacities(content: &BuildingsContent, errors: &mut ErrorBag) {
    let cap = &content.capacities;
    validate_capacity_limits(cap, errors);
    if !errors.is_empty() {
        return;
    }
    if content.plans.is_empty() {
        errors.push(check_error("C01", "<set>", "load", "plans", "building set defines no plans"));
    }
    let plans_count = u32::try_from(content.plans.len()).unwrap_or(u32::MAX);
    if plans_count > cap.plans {
        errors.push(check_error(
            "C01",
            "<set>",
            "load",
            "capacities.plans",
            format!("{plans_count} plans exceeds declared capacity {}", cap.plans),
        ));
    }
    let total_storeys: usize = content.plans.values().map(|plan| plan.storeys.len()).sum();
    if u32::try_from(total_storeys).unwrap_or(u32::MAX) > cap.storeys {
        errors.push(check_error(
            "C01",
            "<set>",
            "load",
            "capacities.storeys",
            format!("{total_storeys} storeys exceeds declared capacity {}", cap.storeys),
        ));
    }
    let total_layouts: usize = content.plans.values().map(|plan| plan.layouts.len()).sum();
    if u32::try_from(total_layouts).unwrap_or(u32::MAX) > cap.layouts {
        errors.push(check_error(
            "C01",
            "<set>",
            "load",
            "capacities.layouts",
            format!("{total_layouts} layouts exceeds declared capacity {}", cap.layouts),
        ));
    }
    let total_looks: usize = content.plans.values().map(|plan| plan.looks.len()).sum();
    if u32::try_from(total_looks).unwrap_or(u32::MAX) > cap.looks {
        errors.push(check_error(
            "C01",
            "<set>",
            "load",
            "capacities.looks",
            format!("{total_looks} looks exceeds declared capacity {}", cap.looks),
        ));
    }
}

fn check_bands(
    plan_name: &str,
    spot: &str,
    bands: &[Band],
    min_from: u8,
    storey_height: u8,
    roles_needed: &mut BTreeSet<(String, RoleContract)>,
    errors: &mut ErrorBag,
) {
    let mut prev_to = min_from;
    for (index, band) in bands.iter().enumerate() {
        if band.from < min_from || band.from >= band.to || band.to > storey_height {
            errors.push(check_error(
                "C02",
                plan_name,
                "static",
                format!("{spot}.bands[{index}]"),
                format!("band [{}..{}) is outside valid range [{min_from}..{storey_height})", band.from, band.to),
            ));
        }
        if band.from < prev_to {
            errors.push(check_error(
                "C02",
                plan_name,
                "static",
                format!("{spot}.bands[{index}]"),
                format!("band [{}..{}) overlaps or precedes previous end {prev_to}", band.from, band.to),
            ));
        }
        prev_to = prev_to.max(band.to);
        roles_needed.insert((band.role.clone(), RoleContract::Cube));
    }
}

fn validate_plan_stretches(
    plan_name: &str,
    plan: &BuildingPlan,
    cap: &BuildingCapacities,
    errors: &mut ErrorBag,
) -> (u64, u64) {
    let mut x_bands = Vec::new();
    let mut z_bands = Vec::new();
    let mut max_extra_x = 0_u64;
    let mut max_extra_z = 0_u64;
    for (stretch_name, band) in &plan.stretches {
        if errors.is_full() {
            return (0, 0);
        }
        let base_dim = match band.axis {
            Axis::X => plan.width,
            Axis::Z => plan.depth,
        };
        if !band.from.is_multiple_of(2) || band.width < 2 || !band.width.is_multiple_of(2) {
            errors.push(check_error(
                "C03",
                plan_name,
                "static",
                format!("stretches.{stretch_name}"),
                format!("stretch from={} width={} must be even with width >= 2", band.from, band.width),
            ));
            return (0, 0);
        }
        let end = u64::from(band.from) + u64::from(band.width);
        if end > u64::from(base_dim) {
            errors.push(check_error(
                "C03",
                plan_name,
                "static",
                format!("stretches.{stretch_name}"),
                format!("stretch [{}..{end}) exceeds base dimension {base_dim}", band.from),
            ));
            return (0, 0);
        }
        if band.min_repeats > band.max_repeats {
            errors.push(check_error(
                "C03",
                plan_name,
                "static",
                format!("stretches.{stretch_name}"),
                format!("min_repeats {} exceeds max_repeats {}", band.min_repeats, band.max_repeats),
            ));
            return (0, 0);
        }
        let extra = u64::from(band.width).saturating_mul(u64::from(band.max_repeats));
        let (target_bands, target_extra) = match band.axis {
            Axis::X => (&mut x_bands, &mut max_extra_x),
            Axis::Z => (&mut z_bands, &mut max_extra_z),
        };
        if target_bands.len() >= MAX_STRETCH_BANDS_PER_AXIS {
            errors.push(check_error(
                "C01",
                plan_name,
                "static",
                format!("stretches.{}", band.axis.name()),
                format!(
                    "axis {} defines more than MAX_STRETCH_BANDS_PER_AXIS ({MAX_STRETCH_BANDS_PER_AXIS}) stretch bands",
                    band.axis.name()
                ),
            ));
            return (0, 0);
        }
        target_bands.push((band.from, band.from.saturating_add(band.width), stretch_name.as_str()));
        *target_extra = target_extra.saturating_add(extra);
    }
    for bands in [&mut x_bands, &mut z_bands] {
        bands.sort_by_key(|entry| entry.0);
        for pair in bands.windows(2) {
            if pair[0].1 > pair[1].0 {
                errors.push(check_error(
                    "C03",
                    plan_name,
                    "static",
                    format!("stretches.{}", pair[1].2),
                    format!("stretch band overlaps {}", pair[0].2),
                ));
                return (0, 0);
            }
        }
    }
    let max_width = u64::from(plan.width).saturating_add(max_extra_x);
    let max_depth = u64::from(plan.depth).saturating_add(max_extra_z);
    let limit = u64::from(cap.max_footprint.min(MAX_BUILDING_FOOTPRINT));
    if max_width > limit || max_depth > limit {
        errors.push(check_error(
            "C01",
            plan_name,
            "static",
            "footprint",
            format!("max stretched footprint {max_width}x{max_depth} exceeds max_footprint {limit}"),
        ));
    }
    (max_width, max_depth)
}

fn validate_letter_def(
    plan_name: &str,
    plan: &BuildingPlan,
    ch: char,
    def: &LetterDef,
    roles_needed: &mut BTreeSet<(String, RoleContract)>,
    errors: &mut ErrorBag,
) {
    match def {
        LetterDef::Column { bands } => {
            check_bands(plan_name, &format!("letters.{ch}"), bands, 0, plan.storey_height, roles_needed, errors);
        }
        LetterDef::Door { height, open_toward, hinge_toward, role, above } => {
            if *height < 4 || !height.is_multiple_of(2) || *height > plan.storey_height {
                errors.push(check_error(
                    "C06",
                    plan_name,
                    "static",
                    format!("letters.{ch}"),
                    format!("door height {height} must be even in 4..={}", plan.storey_height),
                ));
            }
            if !open_toward.perpendicular(*hinge_toward) {
                errors.push(check_error(
                    "C06",
                    plan_name,
                    "static",
                    format!("letters.{ch}"),
                    format!(
                        "door open_toward={} must be perpendicular to hinge_toward={}",
                        open_toward.name(),
                        hinge_toward.name()
                    ),
                ));
            }
            roles_needed.insert((role.clone(), RoleContract::SolidCube));
            check_bands(
                plan_name,
                &format!("letters.{ch}.above"),
                above,
                *height,
                plan.storey_height,
                roles_needed,
                errors,
            );
        }
        LetterDef::Gate { height, above } => {
            if *height < 4 || !height.is_multiple_of(2) || *height > plan.storey_height {
                errors.push(check_error(
                    "C07",
                    plan_name,
                    "static",
                    format!("letters.{ch}"),
                    format!("gate height {height} must be even in 4..={}", plan.storey_height),
                ));
            }
            check_bands(
                plan_name,
                &format!("letters.{ch}.above"),
                above,
                *height,
                plan.storey_height,
                roles_needed,
                errors,
            );
        }
        LetterDef::Stair { rise, role, .. } => {
            if *rise < 1 || *rise >= plan.storey_height {
                errors.push(check_error(
                    "C04",
                    plan_name,
                    "static",
                    format!("letters.{ch}"),
                    format!("stair rise {rise} is outside 1..{}", plan.storey_height),
                ));
            }
            roles_needed.insert((role.clone(), RoleContract::SolidCube));
        }
        LetterDef::Ladder { role, .. } => {
            roles_needed.insert((role.clone(), RoleContract::Ladder));
        }
    }
}

fn validate_plan_letters<'a>(
    plan_name: &str,
    plan: &'a BuildingPlan,
    roles_needed: &mut BTreeSet<(String, RoleContract)>,
    errors: &mut ErrorBag,
) -> BTreeMap<char, &'a LetterDef> {
    let mut letter_chars = BTreeMap::new();
    for (key, def) in &plan.letters {
        if errors.is_full() {
            break;
        }
        let mut chars = key.chars();
        let Some(ch) = chars.next() else {
            errors.push(check_error("C02", plan_name, "static", "letters", "empty letter key"));
            continue;
        };
        if chars.next().is_some() || !ch.is_ascii_graphic() {
            errors.push(check_error(
                "C02",
                plan_name,
                "static",
                format!("letters.{key:?}"),
                "letter key must be a single printable ASCII character",
            ));
            continue;
        }
        letter_chars.insert(ch, def);
        validate_letter_def(plan_name, plan, ch, def, roles_needed, errors);
    }
    letter_chars
}

fn validate_flat_roof<'a>(
    plan: &'a BuildingPlan,
    header: (&str, &str, u64),
    flat: (u8, &str, Option<&'a super::BulkheadDef>),
    roles_needed: &mut BTreeSet<(String, RoleContract)>,
    bulkhead_storeys: &mut BTreeSet<&'a str>,
    errors: &mut ErrorBag,
) {
    let (plan_name, layout_name, top_y) = header;
    let (parapet_height, parapet_role, bulkhead) = flat;
    if !parapet_height.is_multiple_of(2) || parapet_height > 4 {
        errors.push(check_error(
            "C09",
            plan_name,
            layout_name,
            "roof.parapet_height",
            format!("parapet_height {parapet_height} must be even and <= 4"),
        ));
    }
    let roof_top = if bulkhead.is_some() {
        top_y.saturating_add(u64::from(plan.storey_height))
    } else {
        top_y.saturating_add(u64::from(parapet_height))
    };
    if roof_top > u64::from(MAX_BUILDING_HEIGHT) {
        errors.push(check_error(
            "C01",
            plan_name,
            layout_name,
            "roof.height",
            format!("building height {roof_top} exceeds code limit {MAX_BUILDING_HEIGHT}"),
        ));
    }
    roles_needed.insert((parapet_role.to_owned(), RoleContract::SolidCube));
    if let Some(bh) = bulkhead {
        if plan.storeys.contains_key(&bh.storey) {
            bulkhead_storeys.insert(bh.storey.as_str());
        } else {
            errors.push(check_error(
                "C02",
                plan_name,
                layout_name,
                "roof.bulkhead",
                format!("unknown bulkhead storey {}", bh.storey),
            ));
        }
        if !bh.x.is_multiple_of(2) || !bh.z.is_multiple_of(2) {
            errors.push(check_error(
                "C03",
                plan_name,
                layout_name,
                "roof.bulkhead",
                format!("bulkhead origin ({},{}) must be even", bh.x, bh.z),
            ));
        }
    }
}

fn validate_pitched_roof(
    plan_name: &str,
    layout_name: &str,
    roof: &RoofDef,
    dims: (u64, u64, u64),
    roles_needed: &mut BTreeSet<(String, RoleContract)>,
    errors: &mut ErrorBag,
) {
    let RoofDef::Pitched { ridge_along, rise, run, overhang, roof_role, gable_role, eave_role, loft_windows, .. } =
        roof
    else {
        return;
    };
    let (top_y, max_w, max_d) = dims;
    if !(1..=4).contains(rise) || !(1..=4).contains(run) {
        errors.push(check_error(
            "C09",
            plan_name,
            layout_name,
            "roof.pitch",
            format!("pitch {rise}/{run} is outside 1..=4"),
        ));
        return;
    }
    if *overhang > MAX_BUILDING_OVERHANG {
        errors.push(check_error(
            "C09",
            plan_name,
            layout_name,
            "roof.overhang",
            format!("overhang {overhang} exceeds {MAX_BUILDING_OVERHANG}"),
        ));
        return;
    }
    if !top_y.is_multiple_of(2) {
        errors.push(check_error(
            "C09",
            plan_name,
            layout_name,
            "roof.lowest_course_y",
            format!("pitched roof lowest course height {top_y} must be even"),
        ));
    } else if rise == run && (top_y + u64::from(*overhang)).is_multiple_of(2) {
        errors.push(check_error(
            "C09",
            plan_name,
            layout_name,
            "roof.overhang",
            format!(
                "1:1 pitched roof lowest course {top_y} + overhang {overhang} must be odd so roof steps align with 1 m coarse slopes"
            ),
        ));
    }
    let len_across = match ridge_along {
        Axis::X => max_d,
        Axis::Z => max_w,
    };
    let max_k = len_across.saturating_sub(1) / 2;
    let peak_top = top_y
        .saturating_add((max_k.saturating_add(u64::from(*overhang))).saturating_mul(u64::from(*rise)) / u64::from(*run))
        .saturating_add(1);
    if peak_top > u64::from(MAX_BUILDING_HEIGHT) {
        errors.push(check_error(
            "C01",
            plan_name,
            layout_name,
            "roof.height",
            format!("pitched roof peak {peak_top} exceeds code limit {MAX_BUILDING_HEIGHT}"),
        ));
    }
    roles_needed.insert((roof_role.clone(), RoleContract::SolidCube));
    roles_needed.insert((gable_role.clone(), RoleContract::SolidCube));
    roles_needed.insert((eave_role.clone(), RoleContract::SolidCube));
    for (win_name, win) in loft_windows {
        roles_needed.insert((win.role.clone(), RoleContract::Cube));
        if let Some(sill) = &win.sill_role {
            roles_needed.insert((sill.clone(), RoleContract::SolidCube));
        }
        if win.span[0] >= win.span[1] || !win.span[0].is_multiple_of(2) || !win.span[1].is_multiple_of(2) {
            errors.push(check_error(
                "C07",
                plan_name,
                layout_name,
                format!("roof.loft_windows.{win_name}.span"),
                format!("loft window span [{}, {}) must be non-empty even", win.span[0], win.span[1]),
            ));
        }
        if win.dy[0] >= win.dy[1] || !win.dy[0].is_multiple_of(2) || !win.dy[1].is_multiple_of(2) {
            errors.push(check_error(
                "C07",
                plan_name,
                layout_name,
                format!("roof.loft_windows.{win_name}.dy"),
                format!("loft window dy [{}, {}) must be non-empty even", win.dy[0], win.dy[1]),
            ));
        }
    }
}

fn validate_plan_layouts<'a>(
    plan_name: &str,
    plan: &'a BuildingPlan,
    cap: &BuildingCapacities,
    max_dims: (u64, u64),
    roles_needed: &mut BTreeSet<(String, RoleContract)>,
    errors: &mut ErrorBag,
) -> (BTreeSet<&'a str>, BTreeSet<&'a str>) {
    let mut normal_storeys = BTreeSet::new();
    let mut bulkhead_storeys = BTreeSet::new();
    let max_storeys = usize::from(cap.max_storeys.min(MAX_BUILDING_STOREYS));
    for (layout_name, layout) in &plan.layouts {
        if errors.is_full() {
            break;
        }
        if layout.weight == 0 {
            errors.push(check_error(
                "C01",
                plan_name,
                "static",
                format!("layouts.{layout_name}"),
                "weight must be > 0",
            ));
        }
        if layout.storeys.is_empty() || layout.storeys.len() > max_storeys {
            errors.push(check_error(
                "C01",
                plan_name,
                "static",
                format!("layouts.{layout_name}"),
                format!("{} storeys is outside 1..={max_storeys}", layout.storeys.len()),
            ));
            continue;
        }
        let top_y =
            u64::try_from(layout.storeys.len()).unwrap_or(u64::MAX).saturating_mul(u64::from(plan.storey_height));
        if top_y > u64::from(MAX_BUILDING_HEIGHT) {
            errors.push(check_error(
                "C01",
                plan_name,
                layout_name,
                "height",
                format!("storey stack height {top_y} exceeds code limit {MAX_BUILDING_HEIGHT}"),
            ));
            continue;
        }
        for storey_name in &layout.storeys {
            if plan.storeys.contains_key(storey_name) {
                normal_storeys.insert(storey_name.as_str());
            } else {
                errors.push(check_error(
                    "C02",
                    plan_name,
                    layout_name,
                    format!("storeys.{storey_name}"),
                    "unknown storey key",
                ));
            }
        }
        match &layout.roof {
            RoofDef::Flat { parapet_height, parapet_role, bulkhead } => validate_flat_roof(
                plan,
                (plan_name, layout_name, top_y),
                (*parapet_height, parapet_role.as_str(), bulkhead.as_ref()),
                roles_needed,
                &mut bulkhead_storeys,
                errors,
            ),
            RoofDef::Pitched { .. } => validate_pitched_roof(
                plan_name,
                layout_name,
                &layout.roof,
                (top_y, max_dims.0, max_dims.1),
                roles_needed,
                errors,
            ),
        }
    }
    (normal_storeys, bulkhead_storeys)
}

fn validate_plan_storeys(
    plan_name: &str,
    plan: &BuildingPlan,
    letter_chars: &BTreeMap<char, &LetterDef>,
    normal_storeys: &BTreeSet<&str>,
    bulkhead_storeys: &BTreeSet<&str>,
    errors: &mut ErrorBag,
) {
    for (storey_name, storey) in &plan.storeys {
        if errors.is_full() {
            break;
        }
        let is_bulkhead =
            bulkhead_storeys.contains(storey_name.as_str()) && !normal_storeys.contains(storey_name.as_str());
        let expected_w = if is_bulkhead {
            let bh_d = storey.rows.len();
            let bh_w = storey.rows.first().map_or(0, |row| row.chars().count());
            if bh_w < 4 || !bh_w.is_multiple_of(2) || bh_d < 4 || !bh_d.is_multiple_of(2) {
                errors.push(check_error(
                    "C03",
                    plan_name,
                    "static",
                    format!("storeys.{storey_name}"),
                    format!("bulkhead grid {bh_w}x{bh_d} must be even and >= 4x4"),
                ));
                continue;
            }
            bh_w
        } else {
            if storey.rows.len() != usize::from(plan.depth) {
                errors.push(check_error(
                    "C02",
                    plan_name,
                    "static",
                    format!("storeys.{storey_name}"),
                    format!("row count {} != depth {}", storey.rows.len(), plan.depth),
                ));
                continue;
            }
            usize::from(plan.width)
        };
        for (z, row) in storey.rows.iter().enumerate() {
            let row_width = row.chars().count();
            if row_width != expected_w {
                errors.push(check_error(
                    "C02",
                    plan_name,
                    "static",
                    format!("storeys.{storey_name}[z={z}]"),
                    format!("row width {row_width} != {expected_w}"),
                ));
                continue;
            }
            for (x, ch) in row.chars().enumerate() {
                if !letter_chars.contains_key(&ch) {
                    errors.push(check_error(
                        "C02",
                        plan_name,
                        "static",
                        format!("storeys.{storey_name}[x={x},z={z}]"),
                        format!("unknown letter '{ch}'"),
                    ));
                    if errors.is_full() {
                        return;
                    }
                }
            }
        }
    }
}

fn validate_plan_looks(
    plan_name: &str,
    plan: &BuildingPlan,
    roles_needed: &BTreeSet<(String, RoleContract)>,
    block_ctx: Option<(&BlocksContent, &MorkBlockTable)>,
    errors: &mut ErrorBag,
) {
    for (look_name, look) in &plan.looks {
        let variant = format!("look:{look_name}");
        for (role, contract) in roles_needed {
            if errors.is_full() {
                return;
            }
            let spot = format!("looks.{look_name}.blocks.{role}");
            let Some(block_key) = look.blocks.get(role) else {
                errors.push(check_error(
                    "C02",
                    plan_name,
                    &variant,
                    spot,
                    format!("role '{role}' is used by plan but missing from look '{look_name}'"),
                ));
                continue;
            };
            if let Err(why) = validate_entry_key(&format!("building role {role}'s block"), block_key) {
                errors.push(check_error("C02", plan_name, &variant, spot, why));
                continue;
            }
            let Some((blocks, table)) = block_ctx else {
                continue;
            };
            match contract {
                RoleContract::Ladder => {
                    for facing in 0..4 {
                        let Some(id) = blocks.facing_id(block_key, facing) else {
                            errors.push(check_error(
                                "C02",
                                plan_name,
                                &variant,
                                spot,
                                format!("ladder role '{role}' -> '{block_key}' is missing ladder facing {facing}"),
                            ));
                            break;
                        };
                        if table.solid(id) || table.opaque(id) || table.ladder(id).is_none() {
                            errors.push(check_error(
                                "C02",
                                plan_name,
                                &variant,
                                spot,
                                format!("ladder role '{role}' -> '{block_key}' facing {facing} must be a non-solid non-opaque ladder"),
                            ));
                            break;
                        }
                    }
                }
                RoleContract::Cube | RoleContract::SolidCube => {
                    let Some(id) = blocks.id(block_key) else {
                        errors.push(check_error(
                            "C02",
                            plan_name,
                            &variant,
                            spot,
                            format!("role '{role}' -> '{block_key}' is not a known cube block"),
                        ));
                        continue;
                    };
                    if table.ladder(id).is_some() {
                        errors.push(check_error(
                            "C02",
                            plan_name,
                            &variant,
                            spot,
                            format!("cube role '{role}' -> '{block_key}' cannot be a ladder"),
                        ));
                    } else if *contract == RoleContract::SolidCube && !table.solid(id) {
                        errors.push(check_error(
                            "C02",
                            plan_name,
                            &variant,
                            spot,
                            format!("structural role '{role}' -> '{block_key}' must be solid"),
                        ));
                    }
                }
            }
        }
    }
}

fn validate_plan_stretch_features(
    plan_name: &str,
    plan: &BuildingPlan,
    letter_chars: &BTreeMap<char, &LetterDef>,
    normal_storeys: &BTreeSet<&str>,
    errors: &mut ErrorBag,
) {
    for (stretch_name, band) in &plan.stretches {
        let range = usize::from(band.from)..usize::from(band.from.saturating_add(band.width));
        for storey_name in normal_storeys {
            let storey = &plan.storeys[*storey_name];
            for (z, row) in storey.rows.iter().enumerate() {
                for (x, ch) in row.chars().enumerate() {
                    let in_band = match band.axis {
                        Axis::X => range.contains(&x),
                        Axis::Z => range.contains(&z),
                    };
                    if in_band
                        && matches!(
                            letter_chars.get(&ch),
                            Some(LetterDef::Door { .. } | LetterDef::Stair { .. } | LetterDef::Ladder { .. })
                        )
                    {
                        errors.push(check_error(
                            "C03",
                            plan_name,
                            "static",
                            format!("stretches.{stretch_name}@{storey_name}[x={x},z={z}]"),
                            format!("stretch band intersects non-stretchable feature '{ch}'"),
                        ));
                        if errors.is_full() {
                            return;
                        }
                    }
                }
            }
        }
    }
}

fn validate_plan_shape(
    plan_name: &str,
    plan: &BuildingPlan,
    cap: &BuildingCapacities,
    errors: &mut ErrorBag,
) -> Option<(u64, u64)> {
    let start = errors.len();
    if let Err(why) = validate_entry_key("building plan", plan_name) {
        errors.push(check_error("C01", plan_name, "static", "key", why));
    }
    if plan.layouts.is_empty() {
        errors.push(check_error("C01", plan_name, "static", "layouts", "plan has no layouts"));
    }
    if plan.looks.is_empty() {
        errors.push(check_error("C01", plan_name, "static", "looks", "plan has no looks"));
    }
    if plan.storeys.is_empty() {
        errors.push(check_error("C01", plan_name, "static", "storeys", "plan has no storeys"));
    }
    let letter_limit = cap.letters_per_plan.min(MAX_BUILDING_LETTERS_PER_PLAN);
    if u32::try_from(plan.letters.len()).unwrap_or(u32::MAX) > letter_limit {
        errors.push(check_error(
            "C01",
            plan_name,
            "static",
            "letters",
            format!("{} letters exceeds limit {letter_limit}", plan.letters.len()),
        ));
    }
    for (look_name, look) in &plan.looks {
        if look.weight == 0 {
            errors.push(check_error("C01", plan_name, "static", format!("looks.{look_name}"), "weight must be > 0"));
        }
    }
    let variant_limit = u64::from(cap.max_variants_per_plan.min(MAX_BUILDING_VARIANTS_PER_PLAN));
    let variants = count_plan_variants(plan);
    if variants > variant_limit {
        errors.push(check_error(
            "C01",
            plan_name,
            "static",
            "variants",
            format!("{variants} variants exceeds max_variants_per_plan {variant_limit}"),
        ));
    }
    if plan.width < 4 || !plan.width.is_multiple_of(2) {
        errors.push(check_error(
            "C03",
            plan_name,
            "static",
            "width",
            format!("width {} must be even and >= 4", plan.width),
        ));
    }
    if plan.depth < 4 || !plan.depth.is_multiple_of(2) {
        errors.push(check_error(
            "C03",
            plan_name,
            "static",
            "depth",
            format!("depth {} must be even and >= 4", plan.depth),
        ));
    }
    if plan.storey_height < 6 || !plan.storey_height.is_multiple_of(2) {
        errors.push(check_error(
            "C03",
            plan_name,
            "static",
            "storey_height",
            format!("storey_height {} must be even and >= 6", plan.storey_height),
        ));
    }
    if plan.slab.depth < 1 {
        errors.push(check_error("C03", plan_name, "static", "slab.depth", "slab.depth must be >= 1"));
    }
    let below_depth = u16::from(plan.slab.depth) + u16::from(plan.foundation.max_depth);
    if below_depth > MAX_BUILDING_HEIGHT {
        errors.push(check_error(
            "C01",
            plan_name,
            "static",
            "foundation.max_depth",
            format!("slab+foundation depth {below_depth} exceeds code height limit {MAX_BUILDING_HEIGHT}"),
        ));
    }
    if errors.len() > start {
        return None;
    }

    let max_dims = validate_plan_stretches(plan_name, plan, cap, errors);
    (errors.len() == start).then_some(max_dims)
}

fn storey_has_entrance_on_side(
    storey: &StoreyDef,
    width: usize,
    depth: usize,
    side: Dir,
    letter_chars: &BTreeMap<char, &LetterDef>,
) -> bool {
    let is_entrance =
        |ch: char| matches!(letter_chars.get(&ch), Some(LetterDef::Door { .. } | LetterDef::Gate { .. }));
    match side {
        Dir::Nz => storey.rows[0].chars().any(is_entrance),
        Dir::Pz => storey.rows[depth - 1].chars().any(is_entrance),
        Dir::Nx => storey.rows.iter().any(|row| row.chars().next().is_some_and(is_entrance)),
        Dir::Px => storey.rows.iter().any(|row| row.chars().nth(width - 1).is_some_and(is_entrance)),
    }
}

fn validate_plan_front(
    plan_name: &str,
    plan: &BuildingPlan,
    letter_chars: &BTreeMap<char, &LetterDef>,
    errors: &mut ErrorBag,
) {
    let width = usize::from(plan.width);
    let depth = usize::from(plan.depth);
    let mut checked_storeys = BTreeSet::new();
    for (layout_name, layout) in &plan.layouts {
        if errors.is_full() {
            return;
        }
        let Some(ground_name) = layout.storeys.first() else {
            continue;
        };
        if !checked_storeys.insert(ground_name.as_str()) {
            continue;
        }
        let Some(ground) = plan.storeys.get(ground_name) else {
            continue;
        };
        if !storey_has_entrance_on_side(ground, width, depth, plan.front, letter_chars) {
            errors.push(check_error(
                "C02",
                plan_name,
                "static",
                "front",
                format!(
                    "front side '{}' has no exterior door or gate on layout '{layout_name}' ground storey '{ground_name}'",
                    plan.front.name()
                ),
            ));
        }
    }
}

fn validate_plan_static(
    plan_name: &str,
    plan: &BuildingPlan,
    cap: &BuildingCapacities,
    block_ctx: Option<(&BlocksContent, &MorkBlockTable)>,
    errors: &mut ErrorBag,
) {
    let Some(max_dims) = validate_plan_shape(plan_name, plan, cap, errors) else {
        return;
    };

    let mut roles_needed = BTreeSet::new();
    roles_needed.insert((plan.slab.role.clone(), RoleContract::SolidCube));
    roles_needed.insert((plan.foundation.role.clone(), RoleContract::SolidCube));

    let start = errors.len();
    let letter_chars = validate_plan_letters(plan_name, plan, &mut roles_needed, errors);
    if errors.len() > start {
        return;
    }
    let (normal_storeys, bulkhead_storeys) =
        validate_plan_layouts(plan_name, plan, cap, max_dims, &mut roles_needed, errors);
    if errors.len() > start {
        return;
    }
    validate_plan_storeys(plan_name, plan, &letter_chars, &normal_storeys, &bulkhead_storeys, errors);
    if errors.len() > start {
        return;
    }
    validate_plan_front(plan_name, plan, &letter_chars, errors);
    if errors.len() > start {
        return;
    }
    validate_plan_looks(plan_name, plan, &roles_needed, block_ctx, errors);
    if errors.len() > start {
        return;
    }
    validate_plan_stretch_features(plan_name, plan, &letter_chars, &normal_storeys, errors);
}
