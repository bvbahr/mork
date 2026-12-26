use std::collections::{BTreeMap, BTreeSet};

use super::{
    Axis, Band, BuildingCapacities, BuildingPlan, BuildingsContent, LetterDef, MAX_BUILDING_DOORS,
    MAX_BUILDING_FOOTPRINT, MAX_BUILDING_HEIGHT, MAX_BUILDING_LAYOUTS, MAX_BUILDING_LETTERS_PER_PLAN,
    MAX_BUILDING_LOOKS, MAX_BUILDING_OVERHANG, MAX_BUILDING_PLANS, MAX_BUILDING_STOREYS, MAX_BUILDING_TOTAL_STOREYS,
    MAX_BUILDING_VARIANTS_PER_PLAN, MAX_PLACED_BUILDINGS_LIMIT, MAX_STRETCH_BANDS_PER_AXIS, RoofDef,
};
use crate::content::{Content, SharedFile, validate_entry_key};

impl Content for BuildingsContent {
    const FILE: &'static str = "buildings.json";
    type Kind = SharedFile;

    fn validate(&self) -> Result<(), String> {
        validate_self(self)
    }
}

fn check_err(code: &str, plan: &str, variant: &str, spot: &str, message: impl std::fmt::Display) -> String {
    format!("[{code}] {plan} ({variant}) @ {spot}: {message}")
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

fn validate_capacity_limits(cap: &BuildingCapacities) -> Result<(), String> {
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
            return Err(check_err(
                "C01",
                "<set>",
                "load",
                spot,
                format!("declared capacity {declared} exceeds code limit {limit}"),
            ));
        }
    }
    Ok(())
}

fn validate_self(content: &BuildingsContent) -> Result<(), String> {
    let cap = &content.capacities;
    validate_capacity_limits(cap)?;
    if content.plans.is_empty() {
        return Err(check_err("C01", "<set>", "load", "plans", "building set defines no plans"));
    }
    let plans_count = u32::try_from(content.plans.len()).unwrap_or(u32::MAX);
    if plans_count > cap.plans {
        return Err(check_err(
            "C01",
            "<set>",
            "load",
            "capacities.plans",
            format!("{plans_count} plans exceeds declared capacity {}", cap.plans),
        ));
    }
    let total_storeys: usize = content.plans.values().map(|plan| plan.storeys.len()).sum();
    if u32::try_from(total_storeys).unwrap_or(u32::MAX) > cap.storeys {
        return Err(check_err(
            "C01",
            "<set>",
            "load",
            "capacities.storeys",
            format!("{total_storeys} storeys exceeds declared capacity {}", cap.storeys),
        ));
    }
    let total_layouts: usize = content.plans.values().map(|plan| plan.layouts.len()).sum();
    if u32::try_from(total_layouts).unwrap_or(u32::MAX) > cap.layouts {
        return Err(check_err(
            "C01",
            "<set>",
            "load",
            "capacities.layouts",
            format!("{total_layouts} layouts exceeds declared capacity {}", cap.layouts),
        ));
    }
    let total_looks: usize = content.plans.values().map(|plan| plan.looks.len()).sum();
    if u32::try_from(total_looks).unwrap_or(u32::MAX) > cap.looks {
        return Err(check_err(
            "C01",
            "<set>",
            "load",
            "capacities.looks",
            format!("{total_looks} looks exceeds declared capacity {}", cap.looks),
        ));
    }
    for (plan_name, plan) in &content.plans {
        validate_plan_self(plan_name, plan, cap)?;
    }
    Ok(())
}

fn validate_bands(
    plan_name: &str,
    spot: &str,
    bands: &[Band],
    min_from: u8,
    storey_height: u8,
    roles_needed: &mut BTreeSet<String>,
) -> Result<(), String> {
    let mut prev_to = min_from;
    for (index, band) in bands.iter().enumerate() {
        if band.from < min_from || band.from >= band.to || band.to > storey_height {
            return Err(check_err(
                "C02",
                plan_name,
                "static",
                &format!("{spot}.bands[{index}]"),
                format!("band [{}..{}) is outside valid range [{min_from}..{storey_height})", band.from, band.to),
            ));
        }
        if band.from < prev_to {
            return Err(check_err(
                "C02",
                plan_name,
                "static",
                &format!("{spot}.bands[{index}]"),
                format!("band [{}..{}) overlaps or precedes previous end {prev_to}", band.from, band.to),
            ));
        }
        prev_to = band.to;
        roles_needed.insert(band.role.clone());
    }
    Ok(())
}

fn validate_plan_stretches(
    plan_name: &str,
    plan: &BuildingPlan,
    cap: &BuildingCapacities,
) -> Result<(u64, u64), String> {
    let mut x_bands = Vec::new();
    let mut z_bands = Vec::new();
    let mut max_extra_x = 0_u64;
    let mut max_extra_z = 0_u64;
    for (stretch_name, band) in &plan.stretches {
        let base_dim = match band.axis {
            Axis::X => plan.width,
            Axis::Z => plan.depth,
        };
        if !band.from.is_multiple_of(2) || band.width < 2 || !band.width.is_multiple_of(2) {
            return Err(check_err(
                "C03",
                plan_name,
                "static",
                &format!("stretches.{stretch_name}"),
                format!("stretch from={} width={} must be even with width >= 2", band.from, band.width),
            ));
        }
        let end = u64::from(band.from) + u64::from(band.width);
        if end > u64::from(base_dim) {
            return Err(check_err(
                "C03",
                plan_name,
                "static",
                &format!("stretches.{stretch_name}"),
                format!("stretch [{}..{end}) exceeds base dimension {base_dim}", band.from),
            ));
        }
        if band.min_repeats > band.max_repeats {
            return Err(check_err(
                "C03",
                plan_name,
                "static",
                &format!("stretches.{stretch_name}"),
                format!("min_repeats {} exceeds max_repeats {}", band.min_repeats, band.max_repeats),
            ));
        }
        let extra = u64::from(band.width).saturating_mul(u64::from(band.max_repeats));
        let (target_bands, target_extra) = match band.axis {
            Axis::X => (&mut x_bands, &mut max_extra_x),
            Axis::Z => (&mut z_bands, &mut max_extra_z),
        };
        if target_bands.len() >= MAX_STRETCH_BANDS_PER_AXIS {
            return Err(check_err(
                "C01",
                plan_name,
                "static",
                &format!("stretches.{}", band.axis.name()),
                format!(
                    "axis {} defines more than MAX_STRETCH_BANDS_PER_AXIS ({MAX_STRETCH_BANDS_PER_AXIS}) stretch bands",
                    band.axis.name()
                ),
            ));
        }
        target_bands.push((band.from, band.from + band.width, stretch_name.as_str()));
        *target_extra = target_extra.saturating_add(extra);
    }
    for bands in [&mut x_bands, &mut z_bands] {
        bands.sort_by_key(|entry| entry.0);
        for pair in bands.windows(2) {
            if pair[0].1 > pair[1].0 {
                return Err(check_err(
                    "C03",
                    plan_name,
                    "static",
                    &format!("stretches.{}", pair[1].2),
                    format!("stretch band overlaps {}", pair[0].2),
                ));
            }
        }
    }
    let max_width = u64::from(plan.width).saturating_add(max_extra_x);
    let max_depth = u64::from(plan.depth).saturating_add(max_extra_z);
    let limit = u64::from(cap.max_footprint.min(MAX_BUILDING_FOOTPRINT));
    if max_width > limit || max_depth > limit {
        return Err(check_err(
            "C01",
            plan_name,
            "static",
            "footprint",
            format!("max stretched footprint {max_width}x{max_depth} exceeds max_footprint {limit}"),
        ));
    }
    Ok((max_width, max_depth))
}

fn validate_plan_letters<'a>(
    plan_name: &str,
    plan: &'a BuildingPlan,
    roles_needed: &mut BTreeSet<String>,
) -> Result<BTreeMap<char, &'a LetterDef>, String> {
    let mut letter_chars = BTreeMap::new();
    for (key, def) in &plan.letters {
        let mut chars = key.chars();
        let Some(ch) = chars.next() else {
            return Err(check_err("C02", plan_name, "static", "letters", "empty letter key"));
        };
        if chars.next().is_some() || !ch.is_ascii_graphic() {
            return Err(check_err(
                "C02",
                plan_name,
                "static",
                &format!("letters.{key:?}"),
                "letter key must be a single printable ASCII character",
            ));
        }
        letter_chars.insert(ch, def);
        match def {
            LetterDef::Column { bands } => {
                validate_bands(plan_name, &format!("letters.{ch}"), bands, 0, plan.storey_height, roles_needed)?;
            }
            LetterDef::Door { height, open_toward, hinge_toward, role, above } => {
                if *height < 4 || !height.is_multiple_of(2) || *height > plan.storey_height {
                    return Err(check_err(
                        "C06",
                        plan_name,
                        "static",
                        &format!("letters.{ch}"),
                        format!("door height {height} must be even in 4..={}", plan.storey_height),
                    ));
                }
                if !open_toward.perpendicular(*hinge_toward) {
                    return Err(check_err(
                        "C06",
                        plan_name,
                        "static",
                        &format!("letters.{ch}"),
                        format!(
                            "door open_toward={} must be perpendicular to hinge_toward={}",
                            open_toward.name(),
                            hinge_toward.name()
                        ),
                    ));
                }
                roles_needed.insert(role.clone());
                validate_bands(
                    plan_name,
                    &format!("letters.{ch}.above"),
                    above,
                    *height,
                    plan.storey_height,
                    roles_needed,
                )?;
            }
            LetterDef::Gate { height, above } => {
                if *height < 4 || !height.is_multiple_of(2) || *height > plan.storey_height {
                    return Err(check_err(
                        "C07",
                        plan_name,
                        "static",
                        &format!("letters.{ch}"),
                        format!("gate height {height} must be even in 4..={}", plan.storey_height),
                    ));
                }
                validate_bands(
                    plan_name,
                    &format!("letters.{ch}.above"),
                    above,
                    *height,
                    plan.storey_height,
                    roles_needed,
                )?;
            }
            LetterDef::Stair { rise, role, .. } => {
                if *rise < 1 || *rise >= plan.storey_height {
                    return Err(check_err(
                        "C04",
                        plan_name,
                        "static",
                        &format!("letters.{ch}"),
                        format!("stair rise {rise} is outside 1..{}", plan.storey_height),
                    ));
                }
                roles_needed.insert(role.clone());
            }
            LetterDef::Ladder { role, .. } => {
                roles_needed.insert(role.clone());
            }
        }
    }
    Ok(letter_chars)
}

fn validate_flat_roof<'a>(
    plan_name: &str,
    plan: &'a BuildingPlan,
    layout_name: &str,
    flat: (u8, &str, Option<&'a super::BulkheadDef>),
    top_y: u64,
    roles_needed: &mut BTreeSet<String>,
    bulkhead_storeys: &mut BTreeSet<&'a str>,
) -> Result<(), String> {
    let (parapet_height, parapet_role, bulkhead) = flat;
    if !parapet_height.is_multiple_of(2) || parapet_height > 4 {
        return Err(check_err(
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
        return Err(check_err(
            "C01",
            plan_name,
            layout_name,
            "roof.height",
            format!("building height {roof_top} exceeds code limit {MAX_BUILDING_HEIGHT}"),
        ));
    }
    roles_needed.insert(parapet_role.to_owned());
    if let Some(bh) = bulkhead {
        if !plan.storeys.contains_key(&bh.storey) {
            return Err(check_err(
                "C02",
                plan_name,
                layout_name,
                "roof.bulkhead",
                format!("unknown bulkhead storey {}", bh.storey),
            ));
        }
        bulkhead_storeys.insert(bh.storey.as_str());
        if !bh.x.is_multiple_of(2) || !bh.z.is_multiple_of(2) {
            return Err(check_err(
                "C03",
                plan_name,
                layout_name,
                "roof.bulkhead",
                format!("bulkhead origin ({},{}) must be even", bh.x, bh.z),
            ));
        }
    }
    Ok(())
}

fn validate_pitched_roof(
    plan_name: &str,
    layout_name: &str,
    pitched: (Axis, u8, u8, u8),
    roles: (&str, &str, &str),
    loft_windows: &BTreeMap<String, super::LoftWindowDef>,
    dims: (u64, u64, u64),
    roles_needed: &mut BTreeSet<String>,
) -> Result<(), String> {
    let (ridge_along, rise, run, overhang) = pitched;
    let (roof_role, gable_role, eave_role) = roles;
    let (top_y, max_w, max_d) = dims;
    if !(1..=4).contains(&rise) || !(1..=4).contains(&run) {
        return Err(check_err(
            "C09",
            plan_name,
            layout_name,
            "roof.pitch",
            format!("pitch {rise}/{run} is outside 1..=4"),
        ));
    }
    if overhang > MAX_BUILDING_OVERHANG {
        return Err(check_err(
            "C09",
            plan_name,
            layout_name,
            "roof.overhang",
            format!("overhang {overhang} exceeds {MAX_BUILDING_OVERHANG}"),
        ));
    }
    let len_across = match ridge_along {
        Axis::X => max_d,
        Axis::Z => max_w,
    };
    let max_k = len_across.saturating_sub(1) / 2;
    let peak_top = top_y
        .saturating_add((max_k.saturating_add(u64::from(overhang))).saturating_mul(u64::from(rise)) / u64::from(run))
        .saturating_add(1);
    if peak_top > u64::from(MAX_BUILDING_HEIGHT) {
        return Err(check_err(
            "C01",
            plan_name,
            layout_name,
            "roof.height",
            format!("pitched roof peak {peak_top} exceeds code limit {MAX_BUILDING_HEIGHT}"),
        ));
    }
    roles_needed.insert(roof_role.to_owned());
    roles_needed.insert(gable_role.to_owned());
    roles_needed.insert(eave_role.to_owned());
    for (win_name, win) in loft_windows {
        roles_needed.insert(win.role.clone());
        if let Some(sill) = &win.sill_role {
            roles_needed.insert(sill.clone());
        }
        if win.span[0] >= win.span[1] || !win.span[0].is_multiple_of(2) || !win.span[1].is_multiple_of(2) {
            return Err(check_err(
                "C07",
                plan_name,
                layout_name,
                &format!("roof.loft_windows.{win_name}.span"),
                format!("loft window span [{}, {}) must be non-empty even", win.span[0], win.span[1]),
            ));
        }
        if win.dy[0] >= win.dy[1] || !win.dy[0].is_multiple_of(2) || !win.dy[1].is_multiple_of(2) {
            return Err(check_err(
                "C07",
                plan_name,
                layout_name,
                &format!("roof.loft_windows.{win_name}.dy"),
                format!("loft window dy [{}, {}) must be non-empty even", win.dy[0], win.dy[1]),
            ));
        }
    }
    Ok(())
}

fn validate_layout_roof<'a>(
    plan_name: &str,
    plan: &'a BuildingPlan,
    layout_name: &str,
    roof: &'a RoofDef,
    dims: (u64, u64, u64),
    roles_needed: &mut BTreeSet<String>,
    bulkhead_storeys: &mut BTreeSet<&'a str>,
) -> Result<(), String> {
    match roof {
        RoofDef::Flat { parapet_height, parapet_role, bulkhead } => validate_flat_roof(
            plan_name,
            plan,
            layout_name,
            (*parapet_height, parapet_role.as_str(), bulkhead.as_ref()),
            dims.0,
            roles_needed,
            bulkhead_storeys,
        ),
        RoofDef::Pitched {
            ridge_along, rise, run, overhang, roof_role, gable_role, eave_role, loft_windows, ..
        } => validate_pitched_roof(
            plan_name,
            layout_name,
            (*ridge_along, *rise, *run, *overhang),
            (roof_role.as_str(), gable_role.as_str(), eave_role.as_str()),
            loft_windows,
            dims,
            roles_needed,
        ),
    }
}

fn validate_plan_layouts<'a>(
    plan_name: &str,
    plan: &'a BuildingPlan,
    cap: &BuildingCapacities,
    max_dims: (u64, u64),
    roles_needed: &mut BTreeSet<String>,
) -> Result<(BTreeSet<&'a str>, BTreeSet<&'a str>), String> {
    let mut normal_storeys = BTreeSet::new();
    let mut bulkhead_storeys = BTreeSet::new();
    for (layout_name, layout) in &plan.layouts {
        if layout.weight == 0 {
            return Err(check_err("C01", plan_name, "static", &format!("layouts.{layout_name}"), "weight must be > 0"));
        }
        let max_storeys = usize::from(cap.max_storeys.min(MAX_BUILDING_STOREYS));
        if layout.storeys.is_empty() || layout.storeys.len() > max_storeys {
            return Err(check_err(
                "C01",
                plan_name,
                "static",
                &format!("layouts.{layout_name}"),
                format!("{} storeys is outside 1..={max_storeys}", layout.storeys.len()),
            ));
        }
        let top_y =
            u64::try_from(layout.storeys.len()).unwrap_or(u64::MAX).saturating_mul(u64::from(plan.storey_height));
        if top_y > u64::from(MAX_BUILDING_HEIGHT) {
            return Err(check_err(
                "C01",
                plan_name,
                layout_name,
                "height",
                format!("storey stack height {top_y} exceeds code limit {MAX_BUILDING_HEIGHT}"),
            ));
        }
        for storey_name in &layout.storeys {
            if !plan.storeys.contains_key(storey_name) {
                return Err(check_err(
                    "C02",
                    plan_name,
                    layout_name,
                    &format!("storeys.{storey_name}"),
                    "unknown storey key",
                ));
            }
            normal_storeys.insert(storey_name.as_str());
        }
        validate_layout_roof(
            plan_name,
            plan,
            layout_name,
            &layout.roof,
            (top_y, max_dims.0, max_dims.1),
            roles_needed,
            &mut bulkhead_storeys,
        )?;
    }
    Ok((normal_storeys, bulkhead_storeys))
}

fn validate_plan_storeys(
    plan_name: &str,
    plan: &BuildingPlan,
    letter_chars: &BTreeMap<char, &LetterDef>,
    normal_storeys: &BTreeSet<&str>,
    bulkhead_storeys: &BTreeSet<&str>,
) -> Result<(), String> {
    for (storey_name, storey) in &plan.storeys {
        let is_bulkhead =
            bulkhead_storeys.contains(storey_name.as_str()) && !normal_storeys.contains(storey_name.as_str());
        let expected_w = if is_bulkhead {
            let bh_d = storey.rows.len();
            let bh_w = storey.rows.first().map_or(0, |row| row.chars().count());
            if bh_w < 4 || !bh_w.is_multiple_of(2) || bh_d < 4 || !bh_d.is_multiple_of(2) {
                return Err(check_err(
                    "C03",
                    plan_name,
                    "static",
                    &format!("storeys.{storey_name}"),
                    format!("bulkhead grid {bh_w}x{bh_d} must be even and >= 4x4"),
                ));
            }
            bh_w
        } else {
            if storey.rows.len() != usize::from(plan.depth) {
                return Err(check_err(
                    "C02",
                    plan_name,
                    "static",
                    &format!("storeys.{storey_name}"),
                    format!("row count {} != depth {}", storey.rows.len(), plan.depth),
                ));
            }
            usize::from(plan.width)
        };
        for (z, row) in storey.rows.iter().enumerate() {
            let row_width = row.chars().count();
            if row_width != expected_w {
                return Err(check_err(
                    "C02",
                    plan_name,
                    "static",
                    &format!("storeys.{storey_name}[z={z}]"),
                    format!("row width {row_width} != {expected_w}"),
                ));
            }
            for (x, ch) in row.chars().enumerate() {
                if !letter_chars.contains_key(&ch) {
                    return Err(check_err(
                        "C02",
                        plan_name,
                        "static",
                        &format!("storeys.{storey_name}[x={x},z={z}]"),
                        format!("unknown letter '{ch}'"),
                    ));
                }
            }
        }
    }
    Ok(())
}

fn validate_plan_looks_and_stretch_features(
    plan_name: &str,
    plan: &BuildingPlan,
    letter_chars: &BTreeMap<char, &LetterDef>,
    roles_needed: &BTreeSet<String>,
    normal_storeys: &BTreeSet<&str>,
) -> Result<(), String> {
    for (look_name, look) in &plan.looks {
        for role in roles_needed {
            let Some(block_key) = look.blocks.get(role) else {
                return Err(check_err(
                    "C02",
                    plan_name,
                    &format!("look:{look_name}"),
                    &format!("looks.{look_name}.blocks.{role}"),
                    format!("role '{role}' is used by plan but missing from look '{look_name}'"),
                ));
            };
            if let Err(why) = validate_entry_key(&format!("building role {role}'s block"), block_key) {
                return Err(check_err(
                    "C02",
                    plan_name,
                    &format!("look:{look_name}"),
                    &format!("looks.{look_name}.blocks.{role}"),
                    why,
                ));
            }
        }
    }

    for (stretch_name, band) in &plan.stretches {
        let range = usize::from(band.from)..usize::from(band.from + band.width);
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
                        return Err(check_err(
                            "C03",
                            plan_name,
                            "static",
                            &format!("stretches.{stretch_name}@{storey_name}[x={x},z={z}]"),
                            format!("stretch band intersects non-stretchable feature '{ch}'"),
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

fn validate_plan_self(plan_name: &str, plan: &BuildingPlan, cap: &BuildingCapacities) -> Result<(), String> {
    if let Err(why) = validate_entry_key("building plan", plan_name) {
        return Err(check_err("C01", plan_name, "static", "key", why));
    }
    if plan.layouts.is_empty() {
        return Err(check_err("C01", plan_name, "static", "layouts", "plan has no layouts"));
    }
    if plan.looks.is_empty() {
        return Err(check_err("C01", plan_name, "static", "looks", "plan has no looks"));
    }
    if plan.storeys.is_empty() {
        return Err(check_err("C01", plan_name, "static", "storeys", "plan has no storeys"));
    }
    if u32::try_from(plan.letters.len()).unwrap_or(u32::MAX) > cap.letters_per_plan {
        return Err(check_err(
            "C01",
            plan_name,
            "static",
            "letters",
            format!("{} letters exceeds capacity {}", plan.letters.len(), cap.letters_per_plan),
        ));
    }
    for (look_name, look) in &plan.looks {
        if look.weight == 0 {
            return Err(check_err("C01", plan_name, "static", &format!("looks.{look_name}"), "weight must be > 0"));
        }
    }
    let variants = count_plan_variants(plan);
    if variants > u64::from(cap.max_variants_per_plan) {
        return Err(check_err(
            "C01",
            plan_name,
            "static",
            "variants",
            format!("{variants} variants exceeds max_variants_per_plan {}", cap.max_variants_per_plan),
        ));
    }
    if plan.width < 4 || !plan.width.is_multiple_of(2) {
        return Err(check_err(
            "C03",
            plan_name,
            "static",
            "width",
            format!("width {} must be even and >= 4", plan.width),
        ));
    }
    if plan.depth < 4 || !plan.depth.is_multiple_of(2) {
        return Err(check_err(
            "C03",
            plan_name,
            "static",
            "depth",
            format!("depth {} must be even and >= 4", plan.depth),
        ));
    }
    if plan.storey_height < 6 || !plan.storey_height.is_multiple_of(2) {
        return Err(check_err(
            "C03",
            plan_name,
            "static",
            "storey_height",
            format!("storey_height {} must be even and >= 6", plan.storey_height),
        ));
    }
    if plan.slab.depth < 1 {
        return Err(check_err("C03", plan_name, "static", "slab.depth", "slab.depth must be >= 1"));
    }
    if u16::from(plan.slab.depth) + u16::from(plan.foundation.max_depth) > MAX_BUILDING_HEIGHT {
        return Err(check_err(
            "C01",
            plan_name,
            "static",
            "foundation.max_depth",
            format!(
                "slab+foundation depth {} exceeds code height limit {MAX_BUILDING_HEIGHT}",
                u16::from(plan.slab.depth) + u16::from(plan.foundation.max_depth)
            ),
        ));
    }

    let max_dims = validate_plan_stretches(plan_name, plan, cap)?;

    let mut roles_needed = BTreeSet::new();
    roles_needed.insert(plan.slab.role.clone());
    roles_needed.insert(plan.foundation.role.clone());
    let letter_chars = validate_plan_letters(plan_name, plan, &mut roles_needed)?;
    let (normal_storeys, bulkhead_storeys) = validate_plan_layouts(plan_name, plan, cap, max_dims, &mut roles_needed)?;
    validate_plan_storeys(plan_name, plan, &letter_chars, &normal_storeys, &bulkhead_storeys)?;
    validate_plan_looks_and_stretch_features(plan_name, plan, &letter_chars, &roles_needed, &normal_storeys)
}
