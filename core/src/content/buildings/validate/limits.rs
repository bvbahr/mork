//! The first pass over a parsed `buildings.json`, which a client gets from a server it doesn't know: every map, list
//! and text, every coordinate, size and repeat, and the work of checking the whole file has its greatest value here.
//! Nothing looks further at a file that the pass refuses, so the checks after it may count on these bounds.
//!
//! The pass takes each struct and enum of the format apart without `..`, so that a new field doesn't compile until it
//! says what bounds it. It is linear in the parsed file and allocates nothing but the one refusal.

use std::fmt;

use super::super::{
    Axis, BuildingCapacities, BuildingPlan, BuildingsContent, ChimneyDef, FoundationDef, LayoutDef, LetterDef,
    LoftWindowDef, LookDef, MAX_BUILDING_BANDS, MAX_BUILDING_CHECK_VOXELS, MAX_BUILDING_DOORS, MAX_BUILDING_FOOTPRINT,
    MAX_BUILDING_HEIGHT, MAX_BUILDING_LAYOUTS, MAX_BUILDING_LETTERS_PER_PLAN, MAX_BUILDING_LOFT_HEIGHT,
    MAX_BUILDING_LOFT_WINDOWS, MAX_BUILDING_LOOKS, MAX_BUILDING_NAME_BYTES, MAX_BUILDING_PLANS, MAX_BUILDING_ROLES,
    MAX_BUILDING_STOREY_HEIGHT, MAX_BUILDING_STOREYS, MAX_BUILDING_STRETCH_BANDS, MAX_BUILDING_STRETCH_REPEATS,
    MAX_BUILDING_TOTAL_STOREYS, MAX_BUILDING_VARIANTS_PER_PLAN, MAX_PLACED_BUILDINGS_LIMIT, MAX_PORCH_WIDTH, PorchDef,
    RoofDef, SlabDef, StoreyDef, StretchBand, TrimDef, TrimLook,
};
use super::reach::MARGIN;
use super::{CheckError, check_error, count_plan_variants};
use crate::world::buildings::{CHIMNEY_OVER_ROOF, pitched_roof_h};
use crate::world::mesh::trim::TRIM_COLOURS;

/// How far round a building a walk of it goes.
const WALK_MARGIN: u32 = MARGIN.unsigned_abs();

/// The code of every refusal of this pass.
pub(super) const CODE: &str = "C00";

/// The most bytes of a name that a refusal shows, so that a refusal is never as long as what it refuses.
const SHOWN_NAME_BYTES: usize = 32;

/// `text`, cut at a character's boundary to what a refusal shows.
fn shown(text: &str) -> &str {
    let mut end = text.len().min(SHOWN_NAME_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Where the pass is, as the names that lead there. None is copied unless the file is refused.
#[derive(Clone, Copy)]
pub(super) struct At<'a> {
    pub plan: &'a str,
    /// The layout or letter that the part belongs to, or nothing.
    under: &'a str,
    part: &'a str,
    name: &'a str,
    field: &'a str,
}

impl<'a> At<'a> {
    pub const fn plan(plan: &'a str) -> Self {
        Self { plan, under: "", part: "", name: "", field: "" }
    }

    const fn part(self, part: &'a str, name: &'a str) -> Self {
        Self { part, name, ..self }
    }

    const fn field(self, field: &'a str) -> Self {
        Self { field, ..self }
    }

    pub fn refuse(self, why: fmt::Arguments<'_>) -> CheckError {
        let mut spot = String::new();
        for piece in [shown(self.under), self.part, shown(self.name), self.field] {
            if !piece.is_empty() {
                if !spot.is_empty() {
                    spot.push('.');
                }
                spot.push_str(piece);
            }
        }
        check_error(CODE, shown(self.plan), "limits", spot, why.to_string())
    }

    /// Refuses a number of things over `most`.
    fn count(self, count: usize, most: u32) -> Result<(), CheckError> {
        if u32::try_from(count).is_ok_and(|count| count <= most) {
            return Ok(());
        }
        Err(self.refuse(format_args!("{count} of them, over the limit of {most}")))
    }

    /// Refuses a coordinate, size or repeat over `most`.
    fn value(self, value: impl Into<u32>, most: impl Into<u32>) -> Result<(), CheckError> {
        let (value, most) = (value.into(), most.into());
        if value <= most { Ok(()) } else { Err(self.refuse(format_args!("{value} is over the limit of {most}"))) }
    }

    /// Refuses a name over the longest a name may be.
    fn text(self, text: &str) -> Result<(), CheckError> {
        if text.len() <= MAX_BUILDING_NAME_BYTES {
            return Ok(());
        }
        let why = format_args!("'{}...' is {} bytes long, over {MAX_BUILDING_NAME_BYTES}", shown(text), text.len());
        Err(self.refuse(why))
    }
}

/// The first fault of `content` against the format's limits.
pub(in crate::content::buildings) fn check_limits(content: &BuildingsContent) -> Result<(), CheckError> {
    let BuildingsContent { capacities, plans, trim_colours } = content;
    check_capacities(capacities)?;

    let set = At::plan("<set>");
    set.part("plans", "").count(plans.len(), MAX_BUILDING_PLANS)?;
    let colours = u32::try_from(TRIM_COLOURS).expect("a triangle tells few colours apart");
    set.part("trim_colours", "").count(trim_colours.len(), colours)?;
    // A colour is three bytes, of which any value is a colour.
    for name in trim_colours.keys() {
        set.part("trim_colours", name).text(name)?;
    }

    let (mut storeys, mut layouts, mut looks) = (0_usize, 0_usize, 0_usize);
    for (name, plan) in plans {
        At::plan(name).part("key", "").text(name)?;
        check_plan(name, plan)?;
        storeys += plan.storeys.len();
        layouts += plan.layouts.len();
        looks += plan.looks.len();
    }
    set.part("storeys", "").count(storeys, MAX_BUILDING_TOTAL_STOREYS)?;
    set.part("layouts", "").count(layouts, MAX_BUILDING_LAYOUTS)?;
    set.part("looks", "").count(looks, MAX_BUILDING_LOOKS)?;

    let voxels = check_voxels(content);
    if voxels > MAX_BUILDING_CHECK_VOXELS {
        let why =
            format_args!("checking the file walks {voxels} voxels, over the limit of {MAX_BUILDING_CHECK_VOXELS}");
        return Err(set.part("check", "").refuse(why));
    }
    Ok(())
}

/// The voxels that the checks of the whole file walk at most, by its numbers alone, after its counts and sizes have
/// passed. Every look is counted, though looks that block and hide alike are walked once; every variant counts as long
/// and deep as its longest stretches make it; and a plan with trim counts once more, as its trim is laid over each.
pub(in crate::content::buildings) fn check_voxels(content: &BuildingsContent) -> u64 {
    content.plans.values().map(plan_voxels).sum()
}

fn plan_voxels(plan: &BuildingPlan) -> u64 {
    let (mut width, mut depth, mut stretched) = (u32::from(plan.width), u32::from(plan.depth), 1_u64);
    for band in plan.stretches.values() {
        let most = u32::from(band.width) * u32::from(band.max_repeats);
        match band.axis {
            Axis::X => width += most,
            Axis::Z => depth += most,
        }
        // A band with more repeats at least than at most is refused later.
        stretched *= u64::from(band.max_repeats.saturating_sub(band.min_repeats)) + 1;
    }
    // A wider plan is refused before it is walked.
    let footprint = u32::from(MAX_BUILDING_FOOTPRINT);
    let (width, depth) = (width.min(footprint), depth.min(footprint));
    let area = u64::from(width + 2 * WALK_MARGIN) * u64::from(depth + 2 * WALK_MARGIN);
    let heights: u64 = plan.layouts.values().map(|layout| walked_height(plan, layout, width, depth)).sum();
    let looks = u64::try_from(plan.looks.len()).expect("a few looks") + u64::from(plan.trim.is_some());
    area * heights * stretched * looks
}

/// How many levels a walk of `layout` of a plan `width` by `depth` goes over.
fn walked_height(plan: &BuildingPlan, layout: &LayoutDef, width: u32, depth: u32) -> u64 {
    let signed = |length: u32| i32::try_from(length).expect("a footprint's length");
    let top = signed(u32::try_from(layout.storeys.len()).expect("a few storeys")) * i32::from(plan.storey_height);
    let roof_top = match &layout.roof {
        RoofDef::Flat { parapet_height, bulkhead, .. } => {
            let over = bulkhead.as_ref().map_or(0, |_| plan.storey_height).max(*parapet_height);
            top + i32::from(over)
        }
        RoofDef::Pitched { ridge_along, rise, run, overhang, .. } => {
            let across = signed(match ridge_along {
                Axis::X => depth,
                Axis::Z => width,
            });
            // A run of nothing is refused later.
            let (rise, run) = (i32::from(*rise), i32::from((*run).max(1)));
            pitched_roof_h(top, (across - 1) / 2, i32::from(*overhang), rise, run) + 1
        }
    };
    let chimney = if plan.chimney.is_some() { CHIMNEY_OVER_ROOF } else { 0 };
    // A higher building is refused before it is walked; the walk adds a level under it and two over it.
    let height = (roof_top + chimney).min(i32::from(MAX_BUILDING_HEIGHT)) + 3;
    u64::try_from(height).expect("a height is over the ground")
}

/// The declared capacities stay under the limits of the code.
fn check_capacities(capacities: &BuildingCapacities) -> Result<(), CheckError> {
    let &BuildingCapacities {
        plans,
        storeys,
        layouts,
        looks,
        letters_per_plan,
        max_footprint,
        max_storeys,
        max_doors,
        max_variants_per_plan,
        max_placed_buildings,
    } = capacities;
    for (field, declared, most) in [
        ("plans", plans, MAX_BUILDING_PLANS),
        ("storeys", storeys, MAX_BUILDING_TOTAL_STOREYS),
        ("layouts", layouts, MAX_BUILDING_LAYOUTS),
        ("looks", looks, MAX_BUILDING_LOOKS),
        ("letters_per_plan", letters_per_plan, MAX_BUILDING_LETTERS_PER_PLAN),
        ("max_footprint", u32::from(max_footprint), u32::from(MAX_BUILDING_FOOTPRINT)),
        ("max_storeys", u32::from(max_storeys), u32::from(MAX_BUILDING_STOREYS)),
        ("max_doors", max_doors, MAX_BUILDING_DOORS),
        ("max_variants_per_plan", max_variants_per_plan, MAX_BUILDING_VARIANTS_PER_PLAN),
        ("max_placed_buildings", max_placed_buildings, MAX_PLACED_BUILDINGS_LIMIT),
    ] {
        At::plan("<set>").part("capacities", field).value(declared, most)?;
    }
    Ok(())
}

fn check_plan(plan_name: &str, plan: &BuildingPlan) -> Result<(), CheckError> {
    let BuildingPlan {
        width,
        depth,
        storey_height,
        // A flag and a direction have no size.
        allow_mirror: _,
        front: _,
        slab,
        foundation,
        stretches,
        letters,
        storeys,
        layouts,
        looks,
        porch,
        chimney,
        trim,
    } = plan;
    let at = At::plan(plan_name);
    at.field("width").value(*width, MAX_BUILDING_FOOTPRINT)?;
    at.field("depth").value(*depth, MAX_BUILDING_FOOTPRINT)?;
    at.field("storey_height").value(*storey_height, MAX_BUILDING_STOREY_HEIGHT)?;

    let SlabDef { depth: slab_depth, role } = slab;
    at.part("slab", "").field("role").text(role)?;
    let FoundationDef { max_depth, role } = foundation;
    at.part("foundation", "").field("role").text(role)?;
    // Each is a byte, and the two together reach no further down than the highest building reaches up.
    let below = u16::from(*slab_depth) + u16::from(*max_depth);
    if below > MAX_BUILDING_HEIGHT {
        let why = format_args!("slab and foundation go {below} deep, over the limit of {MAX_BUILDING_HEIGHT}");
        return Err(at.part("foundation", "").field("max_depth").refuse(why));
    }

    check_stretches(at, stretches)?;

    at.part("letters", "").count(letters.len(), MAX_BUILDING_LETTERS_PER_PLAN)?;
    for (key, letter) in letters {
        at.part("letters", key).text(key)?;
        check_letter(at.part("letters", key), letter)?;
    }

    // How many grids there are is counted over the whole file.
    for (name, StoreyDef { rows }) in storeys {
        let storey = at.part("storeys", name);
        storey.text(name)?;
        storey.field("rows").count(rows.len(), u32::from(MAX_BUILDING_FOOTPRINT))?;
        // A letter is one byte, so a row of the widest plan is that many bytes.
        for row in rows {
            storey.field("row").count(row.len(), u32::from(MAX_BUILDING_FOOTPRINT))?;
        }
    }

    at.part("layouts", "").count(layouts.len(), MAX_BUILDING_LAYOUTS)?;
    for (name, layout) in layouts {
        check_layout(at, name, layout)?;
    }

    at.part("looks", "").count(looks.len(), MAX_BUILDING_LOOKS)?;
    for (name, look) in looks {
        check_look(at, name, look)?;
    }

    check_outworks(at, porch.as_ref(), chimney.as_ref())?;
    if let Some(TrimDef { roof: _, windows, doors: _ }) = trim
        && let Some(role) = windows
    {
        at.part("trim", "").field("windows").text(role)?;
    }

    // Each factor is bounded above, so the product fits.
    let variants = count_plan_variants(plan);
    if variants > u64::from(MAX_BUILDING_VARIANTS_PER_PLAN) {
        let why = format_args!("{variants} variants, over the limit of {MAX_BUILDING_VARIANTS_PER_PLAN}");
        return Err(at.part("variants", "").refuse(why));
    }
    Ok(())
}

fn check_stretches(at: At<'_>, stretches: &std::collections::BTreeMap<String, StretchBand>) -> Result<(), CheckError> {
    at.part("stretches", "").count(stretches.len(), MAX_BUILDING_STRETCH_BANDS)?;
    for (name, band) in stretches {
        let &StretchBand { axis: _, from, width, min_repeats, max_repeats } = band;
        let stretch = at.part("stretches", name);
        stretch.text(name)?;
        stretch.field("from").value(from, MAX_BUILDING_FOOTPRINT)?;
        stretch.field("width").value(width, MAX_BUILDING_FOOTPRINT)?;
        stretch.field("min_repeats").value(min_repeats, MAX_BUILDING_STRETCH_REPEATS)?;
        stretch.field("max_repeats").value(max_repeats, MAX_BUILDING_STRETCH_REPEATS)?;
    }
    Ok(())
}

fn check_bands(at: At<'_>, bands: &[super::super::Band]) -> Result<(), CheckError> {
    at.count(bands.len(), MAX_BUILDING_BANDS)?;
    for super::super::Band { from, to, role } in bands {
        at.value(*from, MAX_BUILDING_STOREY_HEIGHT)?;
        at.value(*to, MAX_BUILDING_STOREY_HEIGHT)?;
        at.text(role)?;
    }
    Ok(())
}

fn check_letter(at: At<'_>, letter: &LetterDef) -> Result<(), CheckError> {
    match letter {
        LetterDef::Column { bands } => check_bands(at.field("bands"), bands),
        LetterDef::Door { height, open_toward: _, hinge_toward: _, role, above } => {
            at.field("height").value(*height, MAX_BUILDING_STOREY_HEIGHT)?;
            at.field("role").text(role)?;
            check_bands(at.field("above"), above)
        }
        LetterDef::Gate { height, above } => {
            at.field("height").value(*height, MAX_BUILDING_STOREY_HEIGHT)?;
            check_bands(at.field("above"), above)
        }
        LetterDef::Stair { rise, ascend: _, role } => {
            at.field("rise").value(*rise, MAX_BUILDING_STOREY_HEIGHT)?;
            at.field("role").text(role)
        }
        LetterDef::Ladder { facing: _, role } => at.field("role").text(role),
    }
}

fn check_layout(at: At<'_>, layout_name: &str, layout: &LayoutDef) -> Result<(), CheckError> {
    // A weight of any size is summed in 64 bits.
    let LayoutDef { weight: _, storeys, roof } = layout;
    let layout_at = at.part("layouts", layout_name);
    layout_at.text(layout_name)?;
    layout_at.field("storeys").count(storeys.len(), u32::from(MAX_BUILDING_STOREYS))?;
    for storey in storeys {
        layout_at.field("storeys").text(storey)?;
    }
    check_roof(At { under: layout_name, ..at.part("roof", "") }, roof)
}

fn check_roof(at: At<'_>, roof: &RoofDef) -> Result<(), CheckError> {
    match roof {
        RoofDef::Flat { parapet_height, parapet_role, bulkhead } => {
            at.field("parapet_height").value(*parapet_height, MAX_BUILDING_STOREY_HEIGHT)?;
            at.field("parapet_role").text(parapet_role)?;
            if let Some(super::super::BulkheadDef { x, z, storey }) = bulkhead {
                at.field("bulkhead.x").value(*x, MAX_BUILDING_FOOTPRINT)?;
                at.field("bulkhead.z").value(*z, MAX_BUILDING_FOOTPRINT)?;
                at.field("bulkhead.storey").text(storey)?;
            }
            Ok(())
        }
        RoofDef::Pitched {
            ridge_along: _,
            rise,
            run,
            overhang,
            roof_role,
            gable_role,
            eave_role,
            accessible: _,
            loft_windows,
        } => {
            at.field("rise").value(*rise, MAX_BUILDING_STOREY_HEIGHT)?;
            at.field("run").value(*run, MAX_BUILDING_STOREY_HEIGHT)?;
            at.field("overhang").value(*overhang, MAX_BUILDING_FOOTPRINT)?;
            at.field("roof_role").text(roof_role)?;
            at.field("gable_role").text(gable_role)?;
            at.field("eave_role").text(eave_role)?;
            at.field("loft_windows").count(loft_windows.len(), MAX_BUILDING_LOFT_WINDOWS)?;
            for (name, window) in loft_windows {
                check_loft_window(At { part: "loft_windows", name, ..at }, name, window)?;
            }
            Ok(())
        }
    }
}

fn check_loft_window(at: At<'_>, name: &str, window: &LoftWindowDef) -> Result<(), CheckError> {
    let LoftWindowDef { end: _, span, dy, role, sill_role } = window;
    at.text(name)?;
    for &along in span {
        at.field("span").value(along, MAX_BUILDING_FOOTPRINT)?;
    }
    for &up in dy {
        at.field("dy").value(up, MAX_BUILDING_LOFT_HEIGHT)?;
    }
    at.field("role").text(role)?;
    sill_role.as_ref().map_or(Ok(()), |sill| at.field("sill_role").text(sill))
}

fn check_look(at: At<'_>, look_name: &str, look: &LookDef) -> Result<(), CheckError> {
    // A weight of any size is summed in 64 bits.
    let LookDef { weight: _, blocks, trim } = look;
    let look_at = at.part("looks", look_name);
    look_at.text(look_name)?;
    look_at.field("blocks").count(blocks.len(), MAX_BUILDING_ROLES)?;
    for (role, block) in blocks {
        look_at.field("blocks").text(role)?;
        look_at.field("blocks").text(block)?;
    }
    if let Some(trim) = trim {
        let TrimLook { slate, mended, boards, under, gutter, pane, pane_afar, frame, stone, shutter, tin, timber } =
            trim;
        for colour in [slate, mended, boards, under, gutter, pane, pane_afar, frame, stone, shutter, tin, timber] {
            look_at.field("trim").text(colour)?;
        }
    }
    Ok(())
}

fn check_outworks(at: At<'_>, porch: Option<&PorchDef>, chimney: Option<&ChimneyDef>) -> Result<(), CheckError> {
    if let Some(PorchDef { door, before, after, posts, height, deck_role, post_role }) = porch {
        let porch = at.part("porch", "");
        porch.field("door").text(door)?;
        porch.field("before").value(*before, MAX_PORCH_WIDTH)?;
        porch.field("after").value(*after, MAX_PORCH_WIDTH)?;
        porch.field("posts").count(posts.len(), u32::from(MAX_PORCH_WIDTH))?;
        for &post in posts {
            porch.field("posts").value(post, MAX_PORCH_WIDTH)?;
        }
        porch.field("height").value(*height, MAX_BUILDING_STOREY_HEIGHT)?;
        porch.field("deck_role").text(deck_role)?;
        porch.field("post_role").text(post_role)?;
    }
    if let Some(ChimneyDef { side: _, span, shoulder, role }) = chimney {
        let chimney = at.part("chimney", "");
        for &along in span {
            chimney.field("span").value(along, MAX_BUILDING_FOOTPRINT)?;
        }
        chimney.field("shoulder").value(*shoulder, MAX_BUILDING_HEIGHT)?;
        chimney.field("role").text(role)?;
    }
    Ok(())
}
