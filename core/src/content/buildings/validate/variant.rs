use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::super::{Axis, BuildingCapacities, Dir, GableEnd, LetterDef, MAX_BUILDING_DOORS, RoofDef};
use super::outworks::check_outworks;
use super::reach::{BfsScratch, check_reachability};
use super::{CheckError, DoorInstance, ErrorBag, GateOpening, LadderRun, StairFlight, VariantSummary, check_error};
use crate::world::block::{AIR, MorkBlockId, MorkBlockTable};
use crate::world::buildings::{ExpandedVariant, forward_xz, inverse_xz, pitched_roof_low, stretch_anchor};
use crate::world::voxel::Voxel;

pub(super) struct VariantCtx<'a> {
    pub var: &'a ExpandedVariant,
    pub table: &'a MorkBlockTable,
    pub vlabel: String,
    pub pname: &'a str,
}

impl<'a> VariantCtx<'a> {
    #[inline]
    pub fn is_solid(&self, id: MorkBlockId) -> bool {
        id != AIR && self.table.solid(id)
    }

    #[inline]
    pub fn is_opaque(&self, id: MorkBlockId) -> bool {
        id != AIR && self.table.opaque(id)
    }

    #[inline]
    pub fn is_ladder(&self, id: MorkBlockId) -> bool {
        id != AIR && self.table.ladder(id).is_some()
    }

    #[inline]
    pub fn vox(&self, lx: i32, ly: i32, lz: i32) -> MorkBlockId {
        self.var.voxel_at(lx, ly, lz, -self.var.slab_depth).map_or(AIR, Voxel::block)
    }

    pub fn err(&self, code: &'static str, spot: impl Into<String>, message: impl Into<String>) -> CheckError {
        check_error(code, self.pname, &self.vlabel, spot, message)
    }

    pub fn letter_on_storey(&self, s: usize, lx: i32, lz: i32) -> Option<(char, &'a LetterDef)> {
        if lx < 0 || lx >= self.var.out_w || lz < 0 || lz >= self.var.out_d {
            return None;
        }
        let (sx, sz) =
            inverse_xz(lx, lz, self.var.stretched_w, self.var.stretched_d, self.var.key.mirror_x, self.var.key.turn);
        let idx = usize::try_from(sz * self.var.stretched_w + sx).ok()?;
        let ch = *self.var.storeys.get(s)?.get(idx)?;
        self.var.letters.get(&ch).map(|d| (ch, d))
    }

    pub fn letter_on_bulkhead(&self, lx: i32, lz: i32) -> Option<(char, &'a LetterDef)> {
        let bh = self.var.bulkhead.as_ref()?;
        let (sx, sz) =
            inverse_xz(lx, lz, self.var.stretched_w, self.var.stretched_d, self.var.key.mirror_x, self.var.key.turn);
        if sx < bh.x0 || sx >= bh.x0 + bh.w || sz < bh.z0 || sz >= bh.z0 + bh.d {
            return None;
        }
        let idx = usize::try_from((sz - bh.z0) * bh.w + (sx - bh.x0)).ok()?;
        let ch = *bh.grid.get(idx)?;
        self.var.letters.get(&ch).map(|d| (ch, d))
    }
}

pub(super) fn validate_variant_with_scratch(
    var: &ExpandedVariant,
    cap: &BuildingCapacities,
    table: &MorkBlockTable,
    scratch: &mut BfsScratch,
) -> Result<VariantSummary, Vec<CheckError>> {
    let ctx = VariantCtx { var, table, vlabel: var.key.label(), pname: &var.key.plan };
    let mut errors = ErrorBag::new();

    check_perimeter_and_bulkhead(&ctx, &mut errors);
    let (stairs, stair_reserved) = check_stairs(&ctx, &mut errors);
    let (ladders, ladder_reserved) = check_ladders(&ctx, &mut errors);
    let doors = check_all_doors(&ctx, cap, &stair_reserved, &ladder_reserved, &mut errors);
    let gates = collect_gates(&ctx);
    check_exterior_openings(&ctx, &doors, &gates, &mut errors);
    check_roof_geometry(&ctx, &doors, &ladders, &mut errors);
    check_outworks(&ctx, &mut errors);

    if !errors.is_empty() {
        return Err(errors.into_vec());
    }

    let reach = check_reachability(&ctx, &doors, &gates, &stairs, &ladders, scratch, &mut errors);

    if errors.is_empty() {
        Ok(VariantSummary {
            doors,
            stairs,
            ladders,
            gates,
            rooms_checked: reach.rooms_checked,
            zombie_storeys_reached: reach.zombie_storeys_reached,
            player_levels_reached: reach.player_levels_reached,
        })
    } else {
        Err(errors.into_vec())
    }
}

fn check_perimeter_and_bulkhead(ctx: &VariantCtx<'_>, errors: &mut ErrorBag) {
    let var = ctx.var;
    for s in 0..var.storeys.len() {
        for lz in 0..var.out_d {
            for lx in 0..var.out_w {
                if lx != 0 && lx != var.out_w - 1 && lz != 0 && lz != var.out_d - 1 {
                    continue;
                }
                if let Some((ch, def)) = ctx.letter_on_storey(s, lx, lz) {
                    let ok = match def {
                        LetterDef::Door { .. } | LetterDef::Gate { .. } => true,
                        // The bands rise, so only the first can begin at the floor.
                        LetterDef::Column { bands } => bands.first().is_some_and(|b| b.from == 0),
                        _ => false,
                    };
                    if !ok {
                        errors.push(ctx.err(
                            "C02",
                            format!("storey {s} ({lx},{lz})"),
                            format!(
                                "perimeter cell '{ch}' leaves unframed hole in outer wall (use wall, window, door, or gate)"
                            ),
                        ));
                    }
                }
            }
        }
    }

    if let Some(bh) = &var.bulkhead {
        if bh.x0 < 0 || bh.z0 < 0 || bh.x0 + bh.w > var.stretched_w || bh.z0 + bh.d > var.stretched_d {
            errors.push(ctx.err(
                "C03",
                format!("bulkhead({},{},{}x{})", bh.x0, bh.z0, bh.w, bh.d),
                format!("bulkhead exceeds footprint {}x{}", var.stretched_w, var.stretched_d),
            ));
        } else {
            for bz in 0..bh.d {
                for bx in 0..bh.w {
                    if bx != 0 && bx != bh.w - 1 && bz != 0 && bz != bh.d - 1 {
                        continue;
                    }
                    let (lx, lz) = forward_xz(
                        bh.x0 + bx,
                        bh.z0 + bz,
                        var.stretched_w,
                        var.stretched_d,
                        var.key.mirror_x,
                        var.key.turn,
                    );
                    if !ctx.is_solid(ctx.vox(lx, var.top_y - 1, lz)) {
                        errors.push(ctx.err(
                            "C03",
                            format!("bulkhead wall ({lx},{},{lz})", var.top_y),
                            "bulkhead wall has no solid roof deck underneath (overlaps hatch?)",
                        ));
                    }
                }
            }
        }
    }
}

struct StairTrack<'a> {
    cells: &'a BTreeMap<(i32, i32), (i32, Dir)>,
    accounted: &'a mut BTreeSet<(i32, i32)>,
    reserved: &'a mut BTreeSet<(i32, i32, i32)>,
}

fn check_stair_approach_and_lower(
    ctx: &VariantCtx<'_>,
    storey: i32,
    app: (i32, i32),
    l0: (i32, i32),
    errors: &mut ErrorBag,
) {
    let h = ctx.var.storey_height;
    let base_y = storey * h;
    if !ctx.is_solid(ctx.vox(app.0, base_y - 1, app.1)) {
        errors.push(ctx.err(
            "C04",
            format!("storey {storey} stair approach ({},{})", app.0, app.1),
            "stair approach has no solid floor underneath",
        ));
    }
    for dy in 0..4 {
        if ctx.is_solid(ctx.vox(app.0, base_y + dy, app.1)) {
            errors.push(ctx.err(
                "C04",
                format!("storey {storey} stair approach ({},{},{})", app.0, base_y + dy, app.1),
                "stair approach blocked within 2.0 m headroom",
            ));
            break;
        }
    }

    if !ctx.is_solid(ctx.vox(l0.0, base_y - 1, l0.1)) {
        errors.push(ctx.err(
            "C04",
            format!("storey {storey} stair lower landing ({},{})", l0.0, l0.1),
            "stair lower landing has no solid floor underneath",
        ));
    }
    for dy in 0..h {
        if ctx.is_solid(ctx.vox(l0.0, base_y + dy, l0.1)) {
            errors.push(ctx.err(
                "C04",
                format!("storey {storey} stair lower landing ({},{},{})", l0.0, base_y + dy, l0.1),
                "stair lower landing ceiling/air blocked (dy=5 must stay open for body overhang onto step 2)",
            ));
            break;
        }
    }
}

fn check_stair_column(
    ctx: &VariantCtx<'_>,
    storey: i32,
    ascend: Dir,
    start: (i32, i32),
    track: &mut StairTrack<'_>,
    flight: &mut StairFlight,
    errors: &mut ErrorBag,
) {
    let h = ctx.var.storey_height;
    let base_y = storey * h;
    let (dx, dz) = ascend.delta();
    let (rx, rz) = start;
    let l0 = (rx - dx, rz - dz);
    let app = (rx - 2 * dx, rz - 2 * dz);
    flight.approach.push(app);
    flight.lower_landing.push(l0);
    track.reserved.insert((storey, l0.0, l0.1));
    check_stair_approach_and_lower(ctx, storey, app, l0, errors);

    for r in 1..h {
        // A column of steps that isn't there fails at every one of them, and a full bag keeps none.
        if errors.is_full() {
            return;
        }
        let sp = (rx + (r - 1) * dx, rz + (r - 1) * dz);
        track.reserved.insert((storey, sp.0, sp.1));
        if track.cells.get(&sp) == Some(&(r, ascend)) {
            track.accounted.insert(sp);
            flight.steps.push((sp.0, sp.1, r));
        } else {
            errors.push(ctx.err(
                "C04",
                format!("storey {storey} ({},{})", sp.0, sp.1),
                format!("expected stair step rise={r} ascending {}", ascend.name()),
            ));
        }
        let top_check = (base_y + r + 4).max(base_y + h + 4);
        for ly in (base_y + r)..top_check {
            if ctx.is_solid(ctx.vox(sp.0, ly, sp.1)) {
                errors.push(ctx.err(
                    "C04",
                    format!("storey {storey} stair step {r} ({},{},{})", sp.0, ly, sp.1),
                    format!("insufficient headroom above stair step {r} at y={ly}"),
                ));
                break;
            }
        }
    }

    let u0 = (rx + (h - 1) * dx, rz + (h - 1) * dz);
    let u1 = (rx + h * dx, rz + h * dz);
    flight.upper_landing_a.push(u0);
    flight.upper_landing_b.push(u1);
    track.reserved.insert((storey + 1, u0.0, u0.1));
    track.reserved.insert((storey + 1, u1.0, u1.1));
    for (tag, up) in [("upper landing", u0), ("upper landing depth-2", u1)] {
        if !ctx.is_solid(ctx.vox(up.0, base_y + h - 1, up.1)) {
            errors.push(ctx.err(
                "C04",
                format!("storey {} {tag} ({},{})", storey + 1, up.0, up.1),
                "stair upper landing lacks solid 2-voxel (1.0 m) floor slab",
            ));
        }
        for dy in 0..4 {
            if ctx.is_solid(ctx.vox(up.0, base_y + h + dy, up.1)) {
                errors.push(ctx.err(
                    "C04",
                    format!("storey {} {tag} ({},{},{})", storey + 1, up.0, base_y + h + dy, up.1),
                    "stair upper landing blocked within 2.0 m headroom",
                ));
                break;
            }
        }
    }
}

fn check_stair_flight(
    ctx: &VariantCtx<'_>,
    storey: i32,
    ascend: Dir,
    run: &[(i32, i32)],
    track: &mut StairTrack<'_>,
    errors: &mut ErrorBag,
) -> StairFlight {
    let h = usize::try_from(ctx.var.storey_height).unwrap_or(0);
    let mut flight = StairFlight {
        storey,
        ascend,
        approach: Vec::with_capacity(run.len()),
        lower_landing: Vec::with_capacity(run.len()),
        upper_landing_a: Vec::with_capacity(run.len()),
        upper_landing_b: Vec::with_capacity(run.len()),
        steps: Vec::with_capacity(run.len() * h),
    };
    for &start in run {
        check_stair_column(ctx, storey, ascend, start, track, &mut flight, errors);
    }
    flight
}

fn check_stairs(ctx: &VariantCtx<'_>, errors: &mut ErrorBag) -> (Vec<StairFlight>, BTreeSet<(i32, i32, i32)>) {
    let var = ctx.var;
    let mut stairs = Vec::new();
    let mut stair_reserved = BTreeSet::new();

    for s in 0..var.storeys.len() {
        let storey = i32::try_from(s).unwrap_or(0);
        let mut stair_cells: BTreeMap<(i32, i32), (i32, Dir)> = BTreeMap::new();
        for lz in 0..var.out_d {
            for lx in 0..var.out_w {
                if let Some((_, LetterDef::Stair { rise, ascend, .. })) = ctx.letter_on_storey(s, lx, lz) {
                    stair_cells.insert((lx, lz), (i32::from(*rise), ascend.transform(var.key.mirror_x, var.key.turn)));
                }
            }
        }
        if let Some(&(lx, lz)) = stair_cells.keys().next()
            && s + 1 >= var.storeys.len()
        {
            errors.push(ctx.err("C04", format!("storey {s} ({lx},{lz})"), "stair has no upper storey above it"));
            continue;
        }
        let mut accounted = BTreeSet::new();
        let mut visited_r1 = BTreeSet::new();
        let r1_cells: Vec<((i32, i32), Dir)> =
            stair_cells.iter().filter(|(_, (r, _))| *r == 1).map(|(&p, &(_, d))| (p, d)).collect();
        for &(start, ascend) in &r1_cells {
            if errors.is_full() {
                break;
            }
            if !visited_r1.insert(start) {
                continue;
            }
            let perp = Dir::from_index(ascend.to_index() + 1).delta();
            let mut run = vec![start];
            let mut q = VecDeque::from([start]);
            while let Some((cx, cz)) = q.pop_front() {
                for sign in [-1, 1] {
                    let np = (cx + sign * perp.0, cz + sign * perp.1);
                    if stair_cells.get(&np) == Some(&(1, ascend)) && visited_r1.insert(np) {
                        run.push(np);
                        q.push_back(np);
                    }
                }
            }
            run.sort_unstable();
            if run.len() < 2 {
                errors.push(ctx.err(
                    "C04",
                    format!("storey {s} ({},{})", start.0, start.1),
                    format!("stair width {} < 2 voxels (1.0 m minimum)", run.len()),
                ));
            }
            let mut track =
                StairTrack { cells: &stair_cells, accounted: &mut accounted, reserved: &mut stair_reserved };
            stairs.push(check_stair_flight(ctx, storey, ascend, &run, &mut track, errors));
        }
        for (&(lx, lz), &(r, _)) in &stair_cells {
            if !accounted.contains(&(lx, lz)) {
                errors.push(ctx.err(
                    "C04",
                    format!("storey {s} ({lx},{lz})"),
                    format!("orphan or incomplete stair step rise={r}"),
                ));
            }
        }
    }
    (stairs, stair_reserved)
}

fn check_ladder_run(
    ctx: &VariantCtx<'_>,
    storey: i32,
    facing: Dir,
    run: Vec<(i32, i32)>,
    ladder_reserved: &mut BTreeSet<(i32, i32, i32)>,
    errors: &mut ErrorBag,
) -> LadderRun {
    let h = ctx.var.storey_height;
    let base_y = storey * h;
    let top_y = (storey + 1) * h;
    let (fx, fz) = facing.delta();
    let mut hatch = Vec::with_capacity(run.len());

    for &(lx, lz) in &run {
        let wall = (lx + fx, lz + fz);
        let back = (lx - fx, lz - fz);
        hatch.push(back);
        ladder_reserved.insert((storey, lx, lz));
        ladder_reserved.insert((storey, back.0, back.1));
        ladder_reserved.insert((storey + 1, lx, lz));
        ladder_reserved.insert((storey + 1, back.0, back.1));

        for dy in 0..h {
            let bid = ctx.vox(wall.0, base_y + dy, wall.1);
            if !ctx.is_solid(bid) || !ctx.is_opaque(bid) {
                errors.push(ctx.err(
                    "C05",
                    format!("storey {storey} ladder wall ({},{},{})", wall.0, base_y + dy, wall.1),
                    "ladder has no solid opaque backing wall behind its facing",
                ));
                break;
            }
        }
        for dy in 0..h {
            let bid = ctx.vox(back.0, base_y + dy, back.1);
            if ctx.is_solid(bid) || ctx.is_ladder(bid) {
                errors.push(ctx.err(
                    "C05",
                    format!("storey {storey} ladder hatch ({},{},{})", back.0, base_y + dy, back.1),
                    "ladder hatch behind rung is blocked (must stay clear 0..storey_height)",
                ));
                break;
            }
        }
        for (tag, (cx, cz)) in [("top", (lx, lz)), ("hatch top", back)] {
            for dy in 0..4 {
                if ctx.is_solid(ctx.vox(cx, top_y + dy, cz)) {
                    errors.push(ctx.err(
                        "C05",
                        format!("storey {storey} ladder {tag} ({cx},{},{cz})", top_y + dy),
                        "ladder top is shut or lacks 2.0 m headroom above exit",
                    ));
                    break;
                }
            }
        }
    }

    let opening: BTreeSet<(i32, i32)> = run.iter().chain(hatch.iter()).copied().collect();
    let mut landing_cells = BTreeSet::new();
    for &(ox, oz) in &opening {
        for (ddx, ddz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let cand = (ox + ddx, oz + ddz);
            if opening.contains(&cand) {
                continue;
            }
            if ctx.is_solid(ctx.vox(cand.0, top_y - 1, cand.1))
                && (0..4).all(|dy| !ctx.is_solid(ctx.vox(cand.0, top_y + dy, cand.1)))
            {
                landing_cells.insert(cand);
            }
        }
    }
    if landing_cells.len() < 2
        && let Some(&start) = run.first()
    {
        errors.push(ctx.err(
            "C05",
            format!("storey {storey} ladder top ({},{top_y},{})", start.0, start.1),
            format!("ladder top has {} step-off landing cells (< 2)", landing_cells.len()),
        ));
    }
    LadderRun { storey, facing, cells: run, hatch }
}

fn check_ladders(ctx: &VariantCtx<'_>, errors: &mut ErrorBag) -> (Vec<LadderRun>, BTreeSet<(i32, i32, i32)>) {
    let var = ctx.var;
    let mut ladders = Vec::new();
    let mut ladder_reserved = BTreeSet::new();

    for s in 0..var.storeys.len() {
        let storey = i32::try_from(s).unwrap_or(0);
        let mut lad_cells: BTreeMap<(i32, i32), Dir> = BTreeMap::new();
        for lz in 0..var.out_d {
            for lx in 0..var.out_w {
                if let Some((_, LetterDef::Ladder { facing, .. })) = ctx.letter_on_storey(s, lx, lz) {
                    lad_cells.insert((lx, lz), facing.transform(var.key.mirror_x, var.key.turn));
                }
            }
        }
        let mut visited = BTreeSet::new();
        for (&start, &facing) in &lad_cells {
            if !visited.insert(start) {
                continue;
            }
            let perp = Dir::from_index(facing.to_index() + 1).delta();
            let mut run = vec![start];
            let mut q = VecDeque::from([start]);
            while let Some((cx, cz)) = q.pop_front() {
                for sign in [-1, 1] {
                    let np = (cx + sign * perp.0, cz + sign * perp.1);
                    if lad_cells.get(&np) == Some(&facing) && visited.insert(np) {
                        run.push(np);
                        q.push_back(np);
                    }
                }
            }
            run.sort_unstable();
            if run.len() < 2 {
                errors.push(ctx.err(
                    "C05",
                    format!("storey {s} ({},{})", start.0, start.1),
                    format!("ladder width {} < 2 voxels (1.0 m minimum)", run.len()),
                ));
            }
            if s + 1 == var.storeys.len()
                && let RoofDef::Pitched { accessible: false, .. } = var.roof
            {
                errors.push(ctx.err(
                    "C05",
                    format!("storey {s} ({},{})", start.0, start.1),
                    "ladder leads into a pitched roof marked accessible=false",
                ));
            }
            ladders.push(check_ladder_run(ctx, storey, facing, run, &mut ladder_reserved, errors));
        }
    }
    (ladders, ladder_reserved)
}

struct DoorLayer<'a> {
    label: String,
    storey_idx: i32,
    base_y: i32,
    on_bulkhead: bool,
    stair_reserved: &'a BTreeSet<(i32, i32, i32)>,
    ladder_reserved: &'a BTreeSet<(i32, i32, i32)>,
}

fn check_door_leaves(
    ctx: &VariantCtx<'_>,
    layer: &DoorLayer<'_>,
    door_meta: (&str, i32),
    leaves: [(i32, i32); 2],
    door_cells: &BTreeMap<(i32, i32), (i32, Dir, Dir)>,
    occupied_leaves: &mut BTreeMap<(i32, i32, i32), String>,
    errors: &mut ErrorBag,
) {
    let (door_tag, dh) = door_meta;
    let var = ctx.var;
    for (tag, lp) in [("leaf L0", leaves[0]), ("leaf L1", leaves[1])] {
        if lp.0 < 0 || lp.0 >= var.out_w || lp.1 < 0 || lp.1 >= var.out_d {
            errors.push(ctx.err(
                "C06",
                format!("{door_tag} {tag} ({},{})", lp.0, lp.1),
                "open door leaf lies outside building footprint",
            ));
            continue;
        }
        if !ctx.is_solid(ctx.vox(lp.0, layer.base_y - 1, lp.1)) {
            errors.push(ctx.err(
                "C06",
                format!("{door_tag} {tag} ({},{},{})", lp.0, layer.base_y, lp.1),
                "open door leaf hangs over open void (no solid floor below)",
            ));
        }
        for dy in 0..dh {
            let bid = ctx.vox(lp.0, layer.base_y + dy, lp.1);
            if ctx.is_solid(bid) || ctx.is_ladder(bid) {
                errors.push(ctx.err(
                    "C06",
                    format!("{door_tag} {tag} ({},{},{})", lp.0, layer.base_y + dy, lp.1),
                    "open door leaf collides with wall, parapet, stair or ladder",
                ));
                break;
            }
        }
        if layer.stair_reserved.contains(&(layer.storey_idx, lp.0, lp.1)) {
            errors.push(ctx.err(
                "C06",
                format!("{door_tag} {tag} ({},{})", lp.0, lp.1),
                "open door leaf intrudes into a stair or stair landing",
            ));
        }
        if layer.ladder_reserved.contains(&(layer.storey_idx, lp.0, lp.1)) {
            errors.push(ctx.err(
                "C06",
                format!("{door_tag} {tag} ({},{})", lp.0, lp.1),
                "open door leaf intrudes into a ladder or ladder hatch",
            ));
        }
        if door_cells.contains_key(&lp) {
            errors.push(ctx.err(
                "C06",
                format!("{door_tag} {tag} ({},{})", lp.0, lp.1),
                "open door leaf overlaps another doorway",
            ));
        }
        if let Some(other) = occupied_leaves.insert((layer.base_y, lp.0, lp.1), door_tag.to_owned()) {
            errors.push(ctx.err(
                "C06",
                format!("{door_tag} {tag} ({},{})", lp.0, lp.1),
                format!("open door leaf collides with {other}"),
            ));
        }
    }
}

fn check_single_door(
    ctx: &VariantCtx<'_>,
    layer: &DoorLayer<'_>,
    cells: [(i32, i32); 2],
    spec: (i32, Dir, Dir),
    door_cells: &BTreeMap<(i32, i32), (i32, Dir, Dir)>,
    occupied_leaves: &mut BTreeMap<(i32, i32, i32), String>,
    errors: &mut ErrorBag,
) -> DoorInstance {
    let [p0, p1] = cells;
    let (dh, open_t, hinge_t) = spec;
    let var = ctx.var;
    let (hx, hz) = hinge_t.delta();
    let (ox, oz) = open_t.delta();
    let w0 = (p0.0 + hx, p0.1 + hz);
    let w1 = (p0.0 + 2 * hx, p0.1 + 2 * hz);
    let l0 = (w0.0 + ox, w0.1 + oz);
    let l1 = (w1.0 + ox, w1.1 + oz);
    let exterior = layer.on_bulkhead || p0.0 == 0 || p0.0 == var.out_w - 1 || p0.1 == 0 || p0.1 == var.out_d - 1;
    let door_tag = format!("{} door({},{})", layer.label, p0.0, p0.1);

    for (tag, wp) in [("backing W0", w0), ("backing W1", w1)] {
        if wp.0 < 0 || wp.0 >= var.out_w || wp.1 < 0 || wp.1 >= var.out_d {
            errors.push(ctx.err(
                "C06",
                format!("{door_tag} {tag} ({},{})", wp.0, wp.1),
                "door backing wall lies outside building footprint",
            ));
            continue;
        }
        if door_cells.contains_key(&wp) {
            errors.push(ctx.err(
                "C06",
                format!("{door_tag} {tag} ({},{})", wp.0, wp.1),
                "door backing wall cannot be another door",
            ));
        }
        for dy in 0..dh {
            let bid = ctx.vox(wp.0, layer.base_y + dy, wp.1);
            if !ctx.is_solid(bid) || !ctx.is_opaque(bid) {
                errors.push(ctx.err(
                    "C06",
                    format!("{door_tag} {tag} ({},{},{})", wp.0, layer.base_y + dy, wp.1),
                    "door hinge backing wall is not solid opaque",
                ));
                break;
            }
        }
    }

    check_door_leaves(ctx, layer, (&door_tag, dh), [l0, l1], door_cells, occupied_leaves, errors);

    for dp in [p0, p1] {
        for sign in [-1, 1] {
            let adj = (dp.0 + sign * ox, dp.1 + sign * oz);
            if adj.0 < 0 || adj.0 >= var.out_w || adj.1 < 0 || adj.1 >= var.out_d {
                continue;
            }
            for dy in 0..dh {
                let bid = ctx.vox(adj.0, layer.base_y + dy, adj.1);
                if ctx.is_solid(bid) || ctx.is_ladder(bid) {
                    errors.push(ctx.err(
                        "C06",
                        format!("{door_tag} approach ({},{},{})", adj.0, layer.base_y + dy, adj.1),
                        "doorway approach is obstructed",
                    ));
                    break;
                }
            }
        }
    }

    DoorInstance {
        storey_label: layer.label.clone(),
        base_y: layer.base_y,
        height: dh,
        cells: [p0, p1],
        open_toward: open_t,
        hinge_toward: hinge_t,
        backing: [w0, w1],
        leaf: [l0, l1],
        exterior,
        on_bulkhead: layer.on_bulkhead,
    }
}

fn check_door_layer<'a>(
    ctx: &VariantCtx<'a>,
    layer: &DoorLayer<'_>,
    lookup: &dyn Fn(i32, i32) -> Option<(char, &'a LetterDef)>,
    doors: &mut Vec<DoorInstance>,
    occupied_leaves: &mut BTreeMap<(i32, i32, i32), String>,
    errors: &mut ErrorBag,
) {
    let var = ctx.var;
    let mut door_cells: BTreeMap<(i32, i32), (i32, Dir, Dir)> = BTreeMap::new();
    for lz in 0..var.out_d {
        for lx in 0..var.out_w {
            if let Some((_, LetterDef::Door { height, open_toward, hinge_toward, .. })) = lookup(lx, lz) {
                door_cells.insert(
                    (lx, lz),
                    (
                        i32::from(*height),
                        open_toward.transform(var.key.mirror_x, var.key.turn),
                        hinge_toward.transform(var.key.mirror_x, var.key.turn),
                    ),
                );
            }
        }
    }
    let mut visited = BTreeSet::new();
    for (&start, &spec) in &door_cells {
        if !visited.insert(start) {
            continue;
        }
        let mut group = vec![start];
        let mut q = VecDeque::from([start]);
        while let Some((cx, cz)) = q.pop_front() {
            for (ddx, ddz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let np = (cx + ddx, cz + ddz);
                if door_cells.get(&np) == Some(&spec) && visited.insert(np) {
                    group.push(np);
                    q.push_back(np);
                }
            }
        }
        if group.len() != 2 {
            errors.push(ctx.err(
                "C06",
                format!("{} ({},{})", layer.label, start.0, start.1),
                format!("doorway must be exactly 2 contiguous voxels, found {}", group.len()),
            ));
            continue;
        }
        let (a, b) = (group[0], group[1]);
        let (hx, hz) = spec.2.delta();
        let (p0, p1) = if (a.0 - b.0, a.1 - b.1) == (hx, hz) {
            (a, b)
        } else if (b.0 - a.0, b.1 - a.1) == (hx, hz) {
            (b, a)
        } else {
            errors.push(ctx.err(
                "C06",
                format!("{} ({},{})", layer.label, a.0, a.1),
                format!("doorway cells not aligned along hinge_toward={}", spec.2.name()),
            ));
            continue;
        };
        doors.push(check_single_door(ctx, layer, [p0, p1], spec, &door_cells, occupied_leaves, errors));
    }
}

fn check_all_doors(
    ctx: &VariantCtx<'_>,
    cap: &BuildingCapacities,
    stair_reserved: &BTreeSet<(i32, i32, i32)>,
    ladder_reserved: &BTreeSet<(i32, i32, i32)>,
    errors: &mut ErrorBag,
) -> Vec<DoorInstance> {
    let var = ctx.var;
    let mut doors = Vec::new();
    let mut occupied_leaves = BTreeMap::new();
    for s in 0..var.storeys.len() {
        let storey_idx = i32::try_from(s).unwrap_or(0);
        let layer = DoorLayer {
            label: format!("storey {s}"),
            storey_idx,
            base_y: storey_idx * var.storey_height,
            on_bulkhead: false,
            stair_reserved,
            ladder_reserved,
        };
        check_door_layer(
            ctx,
            &layer,
            &|lx, lz| ctx.letter_on_storey(s, lx, lz),
            &mut doors,
            &mut occupied_leaves,
            errors,
        );
    }
    if var.bulkhead.is_some() {
        let layer = DoorLayer {
            label: "bulkhead".to_owned(),
            storey_idx: var.num_storeys,
            base_y: var.top_y,
            on_bulkhead: true,
            stair_reserved,
            ladder_reserved,
        };
        check_door_layer(
            ctx,
            &layer,
            &|lx, lz| ctx.letter_on_bulkhead(lx, lz),
            &mut doors,
            &mut occupied_leaves,
            errors,
        );
    }
    let door_limit = cap.max_doors.min(MAX_BUILDING_DOORS);
    if u32::try_from(doors.len()).unwrap_or(u32::MAX) > door_limit {
        errors.push(ctx.err("C01", "doors", format!("{} doors exceeds max_doors limit {door_limit}", doors.len())));
    }
    doors
}

fn collect_gates(ctx: &VariantCtx<'_>) -> Vec<GateOpening> {
    let var = ctx.var;
    let mut gates = Vec::new();
    for s in 0..var.storeys.len() {
        let storey = i32::try_from(s).unwrap_or(0);
        let mut gate_cells: BTreeMap<(i32, i32), i32> = BTreeMap::new();
        for lz in 0..var.out_d {
            for lx in 0..var.out_w {
                if let Some((_, LetterDef::Gate { height, .. })) = ctx.letter_on_storey(s, lx, lz) {
                    gate_cells.insert((lx, lz), i32::from(*height));
                }
            }
        }
        let mut visited = BTreeSet::new();
        for (&start, &gh) in &gate_cells {
            if !visited.insert(start) {
                continue;
            }
            let mut group = vec![start];
            let mut q = VecDeque::from([start]);
            while let Some((cx, cz)) = q.pop_front() {
                for (ddx, ddz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let np = (cx + ddx, cz + ddz);
                    if gate_cells.get(&np) == Some(&gh) && visited.insert(np) {
                        group.push(np);
                        q.push_back(np);
                    }
                }
            }
            group.sort_unstable();
            let inward = if start.1 == 0 {
                Dir::Pz
            } else if start.1 == var.out_d - 1 {
                Dir::Nz
            } else if start.0 == 0 {
                Dir::Px
            } else {
                Dir::Nx
            };
            gates.push(GateOpening { storey, height: gh, cells: group, inward });
        }
    }
    gates
}

fn check_coarse_opening(
    ctx: &VariantCtx<'_>,
    kind: &str,
    cells: &[(i32, i32)],
    y0: i32,
    y1: i32,
    errors: &mut ErrorBag,
) {
    let Some(&first) = cells.first() else {
        return;
    };
    let xs: BTreeSet<i32> = cells.iter().map(|c| c.0).collect();
    let zs: BTreeSet<i32> = cells.iter().map(|c| c.1).collect();
    let (span_min, span_max) = if xs.len() == 1
        && let (Some(&lo), Some(&hi)) = (zs.first(), zs.last())
    {
        (lo, hi + 1)
    } else if zs.len() == 1
        && let (Some(&lo), Some(&hi)) = (xs.first(), xs.last())
    {
        (lo, hi + 1)
    } else {
        errors.push(ctx.err(
            "C07",
            format!("{kind}({},{})", first.0, first.1),
            "exterior opening is not a straight line along one wall",
        ));
        return;
    };
    if span_min % 2 != 0 || (span_max - span_min) % 2 != 0 || (span_max - span_min) < 2 {
        errors.push(ctx.err(
            "C07",
            format!("{kind}({},{})", first.0, first.1),
            format!("exterior opening horizontal span [{span_min}..{span_max}) is not even-aligned"),
        ));
    }
    if y0 % 2 != 0 || y1 % 2 != 0 {
        errors.push(ctx.err(
            "C07",
            format!("{kind}({},{}) y=[{y0}..{y1})", first.0, first.1),
            "exterior opening vertical span is not even-aligned",
        ));
    }
    let mut checked_cells = BTreeSet::new();
    for &(lx, lz) in cells {
        for ly in y0..y1 {
            let (cx, cy, cz) = (lx & !1, ly & !1, lz & !1);
            if !checked_cells.insert((cx, cy, cz)) {
                continue;
            }
            let mut opaque_hit = None;
            for dy in 0..2 {
                for dz in 0..2 {
                    for dx in 0..2 {
                        if ctx.is_opaque(ctx.vox(cx + dx, cy + dy, cz + dz)) {
                            opaque_hit = Some((cx + dx, cy + dy, cz + dz));
                        }
                    }
                }
            }
            if let Some((ox, oy, oz)) = opaque_hit {
                errors.push(ctx.err(
                    "C07",
                    format!("{kind}({lx},{ly},{lz}) cell[{cx}..,{cy}..,{cz}..]"),
                    format!("1 m far cell would fill opening because opaque voxel sits at ({ox},{oy},{oz})"),
                ));
            }
        }
    }
}

fn check_exterior_openings(ctx: &VariantCtx<'_>, doors: &[DoorInstance], gates: &[GateOpening], errors: &mut ErrorBag) {
    let var = ctx.var;
    let h = var.storey_height;
    let ground_exterior =
        doors.iter().filter(|d| d.exterior && d.base_y == 0).count() + gates.iter().filter(|g| g.storey == 0).count();
    if ground_exterior > MAX_BUILDING_DOORS as usize {
        errors.push(ctx.err(
            "C01",
            "exterior openings",
            format!("{ground_exterior} ground-storey exterior openings exceeds limit {MAX_BUILDING_DOORS}"),
        ));
    }
    for d in doors {
        if d.exterior {
            check_coarse_opening(ctx, "door", &d.cells, d.base_y, d.base_y + d.height, errors);
        }
    }
    for g in gates {
        check_coarse_opening(ctx, "gate", &g.cells, g.storey * h, g.storey * h + g.height, errors);
    }
    for s in 0..var.storeys.len() {
        let base_y = i32::try_from(s).unwrap_or(0) * h;
        let mut win_cells: BTreeMap<(i32, i32), (i32, i32)> = BTreeMap::new();
        for lz in 0..var.out_d {
            for lx in 0..var.out_w {
                if lx != 0 && lx != var.out_w - 1 && lz != 0 && lz != var.out_d - 1 {
                    continue;
                }
                if let Some((_, LetterDef::Column { bands })) = ctx.letter_on_storey(s, lx, lz) {
                    for b in bands {
                        let bid = var.role_id(&b.role);
                        if bid != AIR && !ctx.is_opaque(bid) && !ctx.is_ladder(bid) {
                            win_cells.insert((lx, lz), (base_y + i32::from(b.from), base_y + i32::from(b.to)));
                        }
                    }
                }
            }
        }
        let mut visited = BTreeSet::new();
        for (&start, &(y0, y1)) in &win_cells {
            if !visited.insert(start) {
                continue;
            }
            let mut group = vec![start];
            let mut q = VecDeque::from([start]);
            while let Some((cx, cz)) = q.pop_front() {
                for (ddx, ddz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let np = (cx + ddx, cz + ddz);
                    if win_cells.get(&np) == Some(&(y0, y1)) && visited.insert(np) {
                        group.push(np);
                        q.push_back(np);
                    }
                }
            }
            group.sort_unstable();
            check_coarse_opening(ctx, "window", &group, y0, y1, errors);
        }
    }
}

fn check_pitched_loft_windows(
    ctx: &VariantCtx<'_>,
    ridge_along: Axis,
    pitch: (u8, u8, u8),
    loft_windows: &BTreeMap<String, crate::content::LoftWindowDef>,
    errors: &mut ErrorBag,
) {
    let (rise, run, overhang) = pitch;
    let var = ctx.var;
    let (len_along, len_across, across_bands) = match ridge_along {
        Axis::X => (var.stretched_w, var.stretched_d, &var.z_bands),
        Axis::Z => (var.stretched_d, var.stretched_w, &var.x_bands),
    };
    for (wname, win) in loft_windows {
        let s0 = stretch_anchor(i32::from(win.span[0]), across_bands);
        let s1 = stretch_anchor(i32::from(win.span[1]), across_bands);
        if s0 < 2 || s1 > len_across - 2 {
            errors.push(ctx.err(
                "C09",
                format!("loft_windows.{wname}"),
                format!("loft window span [{s0}..{s1}) too close to eave walls (0..{len_across})"),
            ));
            continue;
        }
        let along = match win.end {
            GableEnd::Low => 0,
            GableEnd::High => len_along - 1,
        };
        let mut window_ok = true;
        let mut w_cells = Vec::new();
        for across in s0..s1 {
            let k = across.min(len_across - 1 - across);
            let rlow = pitched_roof_low(var.top_y, k, i32::from(overhang), i32::from(rise), i32::from(run));
            if var.top_y + i32::from(win.dy[1]) > rlow {
                window_ok = false;
                errors.push(ctx.err(
                    "C09",
                    format!("loft_windows.{wname} across={across}"),
                    format!(
                        "loft window top {} exceeds roof underside {rlow} at k={k}",
                        var.top_y + i32::from(win.dy[1])
                    ),
                ));
            }
            let (sx, sz) = match ridge_along {
                Axis::X => (along, across),
                Axis::Z => (across, along),
            };
            w_cells.push(forward_xz(sx, sz, var.stretched_w, var.stretched_d, var.key.mirror_x, var.key.turn));
        }
        if window_ok {
            check_coarse_opening(
                ctx,
                "loft_window",
                &w_cells,
                var.top_y + i32::from(win.dy[0]),
                var.top_y + i32::from(win.dy[1]),
                errors,
            );
        }
    }
}

fn check_roof_geometry(ctx: &VariantCtx<'_>, doors: &[DoorInstance], ladders: &[LadderRun], errors: &mut ErrorBag) {
    let var = ctx.var;
    match &var.roof {
        RoofDef::Pitched { ridge_along, rise, run, overhang, accessible, loft_windows, .. } => {
            if var.top_y % 2 != 0 {
                errors.push(ctx.err(
                    "C09",
                    "roof.lowest_course_y",
                    format!("pitched roof lowest course height {} must be even", var.top_y),
                ));
            } else if rise == run && (var.top_y + i32::from(*overhang)) % 2 == 0 {
                errors.push(ctx.err(
                    "C09",
                    "roof.overhang",
                    format!(
                        "1:1 pitched roof lowest course {} + overhang {overhang} must be odd so roof steps align with 1 m coarse slopes",
                        var.top_y
                    ),
                ));
            }
            check_pitched_loft_windows(ctx, *ridge_along, (*rise, *run, *overhang), loft_windows, errors);
            if *accessible && !ladders.iter().any(|l| l.storey == var.num_storeys - 1) {
                errors.push(ctx.err(
                    "C09",
                    "roof.accessible",
                    "pitched roof marked accessible=true has no top-storey ladder reaching it",
                ));
            }
        }
        RoofDef::Flat { bulkhead, .. } => {
            if bulkhead.is_some() {
                if !ladders.iter().any(|l| l.storey == var.num_storeys - 1) {
                    errors.push(ctx.err(
                        "C09",
                        "roof.bulkhead",
                        "flat roof bulkhead has no top-storey ladder reaching it",
                    ));
                }
                if !doors.iter().any(|d| d.on_bulkhead) {
                    errors.push(ctx.err(
                        "C09",
                        "roof.bulkhead",
                        "flat roof bulkhead has no roof door opening onto the flat roof",
                    ));
                }
            }
        }
    }
}
