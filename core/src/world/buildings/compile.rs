use std::collections::BTreeMap;

use super::{
    EntranceKind, EntranceList, ExteriorEntrance, PlacedBuilding, SALT_LAYOUT, SALT_LOOK, SALT_MIRROR, SALT_STRETCH,
    SALT_TURN, VariantSpec, forward_xz, inverse_xz, mix64, pitched_roof_h, pitched_roof_low, stretch_anchor,
    unstretch_coord,
};
use crate::content::{
    Axis, BlocksContent, BuildingPlan, BuildingsContent, Dir, GableEnd, LetterDef, MAX_STRETCH_BANDS_PER_AXIS, RoofDef,
};
use crate::world::block::{AIR, MorkBlockId};

/// Compiled loft window ready for fast per-voxel lookup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledLoftWin {
    pub end: GableEnd,
    pub span: [i32; 2],
    pub dy: [i32; 2],
    pub block_per_look: Vec<MorkBlockId>,
    pub sill_per_look: Vec<Option<MorkBlockId>>,
}

/// Compiled bulkhead grid on a flat roof.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledBulkhead {
    pub x: i32,
    pub z: i32,
    pub w: i32,
    pub d: i32,
    pub grid: Vec<u8>,
}

/// Compiled roof geometry for one layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompiledRoof {
    Flat {
        parapet_height: i32,
        parapet_per_look: Vec<MorkBlockId>,
        bulkhead: Option<CompiledBulkhead>,
    },
    Pitched {
        ridge_along: Axis,
        rise: i32,
        run: i32,
        overhang: i32,
        roof_per_look: Vec<MorkBlockId>,
        gable_per_look: Vec<MorkBlockId>,
        eave_per_look: Vec<MorkBlockId>,
        loft_windows: Vec<CompiledLoftWin>,
    },
}

/// Compiled layout (weighted storey stack + roof).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledLayout {
    pub weight: u32,
    pub storey_indices: Vec<usize>,
    pub roof: CompiledRoof,
}

/// Compiled stretch band parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompiledStretch {
    pub axis: Axis,
    pub from: i32,
    pub width: i32,
    pub min_repeats: i32,
    pub max_repeats: i32,
}

/// Compiled single building plan with flat block-id LUTs indexed by `[(look * H + dy) * num_letters + li]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledPlan {
    pub base_w: i32,
    pub base_d: i32,
    pub storey_height: i32,
    pub num_letters: usize,
    pub slab_depth: u8,
    pub foundation_max_depth: u8,
    pub allow_mirror: bool,
    pub front: Dir,
    pub storeys: Vec<Vec<u8>>,
    pub block_lut: Vec<MorkBlockId>,
    pub letter_ladder_facing: Vec<Option<u8>>,
    pub letter_opening: Vec<Option<(EntranceKind, u8)>>,
    pub look_ladder_blocks: Vec<[MorkBlockId; 4]>,
    pub look_slab: Vec<MorkBlockId>,
    pub look_foundation: Vec<MorkBlockId>,
    pub layouts: Vec<CompiledLayout>,
    pub look_weights: Vec<u32>,
    pub stretches: Vec<CompiledStretch>,
}

/// Pre-compiled, zero-allocation-per-voxel library of building plans.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompiledLibrary {
    pub plans: Vec<CompiledPlan>,
    pub plan_names: Vec<String>,
}

/// Zero-allocation summary of a chosen building variant for map lone-building placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VariantFootprint {
    pub plan_idx: u16,
    pub layout_idx: u8,
    pub look_idx: u8,
    pub mirror_x: bool,
    pub turn: u8,
    pub overhang: i8,
    pub out_w: i16,
    pub out_d: i16,
    /// Per-side horizontal extension `[-x, +x, -z, +z]` covering overhang and every exterior
    /// entrance's 1 m (`2`-voxel) approach landing.
    pub envelope_pad: [u8; 4],
    /// Local `(lx, lz)` voxel immediately outside the middle of the chosen front entrance on
    /// `front_outward` (`2` voxels past the opening wall), where ground height before the front
    /// door is read.
    pub front_before: [i16; 2],
    /// Outward `Dir::to_index()` (`0..4`) of the plan's declared `front` side after mirror and turn.
    pub front_outward: u8,
}

fn resolve_cube(plan: &BuildingPlan, look_name: &str, role: &str, blocks: &BlocksContent) -> MorkBlockId {
    plan.looks.get(look_name).and_then(|look| look.blocks.get(role)).and_then(|key| blocks.id(key)).unwrap_or(AIR)
}

fn compile_roof(
    plan: &BuildingPlan,
    roof: &RoofDef,
    look_names: &[&String],
    letter_to_u8: &BTreeMap<char, u8>,
    blocks: &BlocksContent,
) -> CompiledRoof {
    let resolve_all =
        |role: &str| -> Vec<MorkBlockId> { look_names.iter().map(|kn| resolve_cube(plan, kn, role, blocks)).collect() };
    match roof {
        RoofDef::Flat { parapet_height, parapet_role, bulkhead } => {
            let compiled_bh = bulkhead.as_ref().and_then(|bh| {
                let sdef = plan.storeys.get(&bh.storey)?;
                let d = sdef.rows.len() as i32;
                let w = sdef.rows.first().map_or(0, |r| r.chars().count()) as i32;
                let mut grid = Vec::with_capacity((w * d).max(0) as usize);
                for row in &sdef.rows {
                    for ch in row.chars() {
                        grid.push(letter_to_u8.get(&ch).copied().unwrap_or(0));
                    }
                }
                Some(CompiledBulkhead { x: i32::from(bh.x), z: i32::from(bh.z), w, d, grid })
            });
            CompiledRoof::Flat {
                parapet_height: i32::from(*parapet_height),
                parapet_per_look: resolve_all(parapet_role),
                bulkhead: compiled_bh,
            }
        }
        RoofDef::Pitched {
            ridge_along, rise, run, overhang, roof_role, gable_role, eave_role, loft_windows, ..
        } => {
            let wins = loft_windows
                .values()
                .map(|w| CompiledLoftWin {
                    end: w.end,
                    span: [i32::from(w.span[0]), i32::from(w.span[1])],
                    dy: [i32::from(w.dy[0]), i32::from(w.dy[1])],
                    block_per_look: resolve_all(&w.role),
                    sill_per_look: look_names
                        .iter()
                        .map(|kn| {
                            w.sill_role
                                .as_ref()
                                .and_then(|sr| plan.looks[*kn].blocks.get(sr).and_then(|bk| blocks.id(bk)))
                        })
                        .collect(),
                })
                .collect();
            CompiledRoof::Pitched {
                ridge_along: *ridge_along,
                rise: i32::from(*rise),
                run: i32::from(*run),
                overhang: i32::from(*overhang),
                roof_per_look: resolve_all(roof_role),
                gable_per_look: resolve_all(gable_role),
                eave_per_look: resolve_all(eave_role),
                loft_windows: wins,
            }
        }
    }
}

struct LookLuts {
    block_lut: Vec<MorkBlockId>,
    look_ladder_blocks: Vec<[MorkBlockId; 4]>,
    look_slab: Vec<MorkBlockId>,
    look_foundation: Vec<MorkBlockId>,
    look_weights: Vec<u32>,
}

fn fill_look_luts(
    plan: &BuildingPlan,
    letter_keys: &[char],
    look_names: &[&String],
    blocks: &BlocksContent,
) -> LookLuts {
    let h = usize::from(plan.storey_height);
    let num_letters = letter_keys.len();
    let num_looks = look_names.len();
    let mut block_lut = vec![AIR; num_looks * h * num_letters];
    let mut look_ladder_blocks = vec![[AIR; 4]; num_looks * num_letters];
    let mut look_slab = Vec::with_capacity(num_looks);
    let mut look_foundation = Vec::with_capacity(num_looks);
    let mut look_weights = Vec::with_capacity(num_looks);

    for (ki, kname) in look_names.iter().enumerate() {
        let look = &plan.looks[*kname];
        look_weights.push(look.weight);
        look_slab.push(resolve_cube(plan, kname, &plan.slab.role, blocks));
        look_foundation.push(resolve_cube(plan, kname, &plan.foundation.role, blocks));

        for (li, &ch) in letter_keys.iter().enumerate() {
            let Some(def) = plan.letters.get(&ch.to_string()) else {
                continue;
            };
            match def {
                LetterDef::Column { bands } => {
                    for band in bands {
                        let id = resolve_cube(plan, kname, &band.role, blocks);
                        for dy in usize::from(band.from)..usize::from(band.to).min(h) {
                            block_lut[(ki * h + dy) * num_letters + li] = id;
                        }
                    }
                }
                LetterDef::Door { above, .. } | LetterDef::Gate { above, .. } => {
                    for band in above {
                        let id = resolve_cube(plan, kname, &band.role, blocks);
                        for dy in usize::from(band.from)..usize::from(band.to).min(h) {
                            block_lut[(ki * h + dy) * num_letters + li] = id;
                        }
                    }
                }
                LetterDef::Stair { rise, role, .. } => {
                    let id = resolve_cube(plan, kname, role, blocks);
                    for dy in 0..usize::from(*rise).min(h) {
                        block_lut[(ki * h + dy) * num_letters + li] = id;
                    }
                }
                LetterDef::Ladder { role, .. } => {
                    if let Some(bk) = look.blocks.get(role) {
                        look_ladder_blocks[ki * num_letters + li] = [
                            blocks.facing_id(bk, 0).unwrap_or(AIR),
                            blocks.facing_id(bk, 1).unwrap_or(AIR),
                            blocks.facing_id(bk, 2).unwrap_or(AIR),
                            blocks.facing_id(bk, 3).unwrap_or(AIR),
                        ];
                    }
                }
            }
        }
    }

    LookLuts { block_lut, look_ladder_blocks, look_slab, look_foundation, look_weights }
}

fn compile_plan(plan: &BuildingPlan, blocks: &BlocksContent) -> CompiledPlan {
    let letter_keys: Vec<char> = plan.letters.keys().filter_map(|k| k.chars().next()).collect();
    let letter_to_u8: BTreeMap<char, u8> = letter_keys.iter().enumerate().map(|(i, &c)| (c, i as u8)).collect();
    let num_letters = letter_keys.len();

    let storey_names: Vec<&String> = plan.storeys.keys().collect();
    let storey_to_idx: BTreeMap<&str, usize> = storey_names.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    let mut storeys = Vec::with_capacity(storey_names.len());
    for sname in &storey_names {
        let sdef = &plan.storeys[*sname];
        let cell_count: usize = sdef.rows.iter().map(|row| row.chars().count()).sum();
        let mut grid = Vec::with_capacity(cell_count);
        for row in &sdef.rows {
            for ch in row.chars() {
                grid.push(letter_to_u8.get(&ch).copied().unwrap_or(0));
            }
        }
        storeys.push(grid);
    }

    let mut letter_ladder_facing = vec![None; num_letters];
    let mut letter_opening = vec![None; num_letters];
    for (li, &ch) in letter_keys.iter().enumerate() {
        match plan.letters.get(&ch.to_string()) {
            Some(LetterDef::Ladder { facing, .. }) => {
                letter_ladder_facing[li] = Some(facing.to_index() as u8);
            }
            Some(LetterDef::Door { height, .. }) => {
                letter_opening[li] = Some((EntranceKind::Door, *height));
            }
            Some(LetterDef::Gate { height, .. }) => {
                letter_opening[li] = Some((EntranceKind::Gate, *height));
            }
            _ => {}
        }
    }

    let look_names: Vec<&String> = plan.looks.keys().collect();
    let LookLuts { block_lut, look_ladder_blocks, look_slab, look_foundation, look_weights } =
        fill_look_luts(plan, &letter_keys, &look_names, blocks);

    let layouts = plan
        .layouts
        .values()
        .map(|ldef| CompiledLayout {
            weight: ldef.weight,
            storey_indices: ldef.storeys.iter().map(|s| storey_to_idx.get(s.as_str()).copied().unwrap_or(0)).collect(),
            roof: compile_roof(plan, &ldef.roof, &look_names, &letter_to_u8, blocks),
        })
        .collect();

    let stretches = plan
        .stretches
        .values()
        .map(|b| CompiledStretch {
            axis: b.axis,
            from: i32::from(b.from),
            width: i32::from(b.width),
            min_repeats: i32::from(b.min_repeats),
            max_repeats: i32::from(b.max_repeats),
        })
        .collect();

    CompiledPlan {
        base_w: i32::from(plan.width),
        base_d: i32::from(plan.depth),
        storey_height: i32::from(plan.storey_height),
        num_letters,
        slab_depth: plan.slab.depth,
        foundation_max_depth: plan.foundation.max_depth,
        allow_mirror: plan.allow_mirror,
        front: plan.front,
        storeys,
        block_lut,
        letter_ladder_facing,
        letter_opening,
        look_ladder_blocks,
        look_slab,
        look_foundation,
        layouts,
        look_weights,
        stretches,
    }
}

fn pick_weighted_index<I>(weights: I, hash: u64) -> usize
where
    I: IntoIterator<Item = u32>,
    I::IntoIter: Clone,
{
    let iter = weights.into_iter();
    let mut total = 0_u64;
    let mut last = 0_usize;
    for (idx, w) in iter.clone().enumerate() {
        total += u64::from(w);
        last = idx;
    }
    if total == 0 {
        return 0;
    }
    let target = hash % total;
    let mut acc = 0_u64;
    for (idx, w) in iter.enumerate() {
        acc += u64::from(w);
        if acc > target {
            return idx;
        }
    }
    last
}

fn entrance_of(
    kind: EntranceKind,
    height: u8,
    stretched_outward: Dir,
    span_sxz: ((i32, i32), (i32, i32)),
    grid: OrientedGrid,
) -> ExteriorEntrance {
    let (start_sxz, end_sxz) = span_sxz;
    let (rx0, rz0) = forward_xz(start_sxz.0, start_sxz.1, grid.w, grid.d, grid.mirror_x, grid.turn);
    let (rx1, rz1) = forward_xz(end_sxz.0, end_sxz.1, grid.w, grid.d, grid.mirror_x, grid.turn);
    let opening_min = [rx0.min(rx1), rz0.min(rz1)];
    let opening_max = [rx0.max(rx1) + 1, rz0.max(rz1) + 1];
    let outward = stretched_outward.transform(grid.mirror_x, grid.turn);
    let (approach_min, approach_max) = match outward {
        Dir::Pz => ([opening_min[0], opening_max[1]], [opening_max[0], opening_max[1] + 2]),
        Dir::Nz => ([opening_min[0], opening_min[1] - 2], [opening_max[0], opening_min[1]]),
        Dir::Px => ([opening_max[0], opening_min[1]], [opening_max[0] + 2, opening_max[1]]),
        Dir::Nx => ([opening_min[0] - 2, opening_min[1]], [opening_min[0], opening_max[1]]),
    };
    ExteriorEntrance { kind, outward, height, opening_min, opening_max, approach_min, approach_max }
}

/// Visits every ground-storey perimeter entrance without allocating.
fn visit_edge_entrances(
    plan: &CompiledPlan,
    ground_grid: &[u8],
    xb: &[(i32, i32, i32)],
    zb: &[(i32, i32, i32)],
    grid: OrientedGrid,
    mut visit: impl FnMut(ExteriorEntrance),
) {
    let (sw, sd) = (grid.w, grid.d);
    let opening_at = |sx: i32, sz: i32| -> Option<(EntranceKind, u8)> {
        let bx = if xb.is_empty() { sx } else { unstretch_coord(sx, xb) };
        let bz = if zb.is_empty() { sz } else { unstretch_coord(sz, zb) };
        let li = usize::from(ground_grid[(bz * plan.base_w + bx) as usize]);
        plan.letter_opening[li]
    };

    for (sz, outward) in [(0, Dir::Nz), (sd - 1, Dir::Pz)] {
        let mut sx = 0;
        while sx < sw {
            if let Some((kind, height)) = opening_at(sx, sz) {
                let start = sx;
                while sx + 1 < sw && opening_at(sx + 1, sz) == Some((kind, height)) {
                    sx += 1;
                }
                visit(entrance_of(kind, height, outward, ((start, sz), (sx, sz)), grid));
            }
            sx += 1;
        }
    }

    for (sx, outward) in [(0, Dir::Nx), (sw - 1, Dir::Px)] {
        let mut sz = 0;
        while sz < sd {
            if let Some((kind, height)) = opening_at(sx, sz) {
                let start = sz;
                while sz + 1 < sd && opening_at(sx, sz + 1) == Some((kind, height)) {
                    sz += 1;
                }
                visit(entrance_of(kind, height, outward, ((sx, start), (sx, sz)), grid));
            }
            sz += 1;
        }
    }
}

fn front_before_of(e: &ExteriorEntrance) -> [i16; 2] {
    let mid_x = (e.opening_min[0] + e.opening_max[0]) / 2;
    let mid_z = (e.opening_min[1] + e.opening_max[1]) / 2;
    let [bx, bz] = match e.outward {
        Dir::Nz => [mid_x, e.opening_min[1] - 2],
        Dir::Pz => [mid_x, e.opening_max[1] + 1],
        Dir::Nx => [e.opening_min[0] - 2, mid_z],
        Dir::Px => [e.opening_max[0] + 1, mid_z],
    };
    [bx as i16, bz as i16]
}

fn side_center_before(front_outward: Dir, out_w: i32, out_d: i32) -> [i16; 2] {
    let [bx, bz] = match front_outward {
        Dir::Nz => [out_w / 2, -2],
        Dir::Pz => [out_w / 2, out_d + 1],
        Dir::Nx => [-2, out_d / 2],
        Dir::Px => [out_w + 1, out_d / 2],
    };
    [bx as i16, bz as i16]
}

/// Twice the distance from an oriented entrance's centre to the middle of its side (`out_w` on
/// `Nz`/`Pz`, `out_d` on `Nx`/`Px`), invariant under mirror and turn.
fn entrance_mid_dist2(e: &ExteriorEntrance, out_w: i32, out_d: i32) -> i32 {
    match e.outward {
        Dir::Nz | Dir::Pz => ((e.opening_min[0] + e.opening_max[0]) - out_w).abs(),
        Dir::Nx | Dir::Px => ((e.opening_min[1] + e.opening_max[1]) - out_d).abs(),
    }
}

#[derive(Clone, Copy)]
struct OrientedGrid {
    w: i32,
    d: i32,
    mirror_x: bool,
    turn: u8,
}

fn scan_edge_entrances(
    plan: &CompiledPlan,
    ground_grid: &[u8],
    xb: &[(i32, i32, i32)],
    zb: &[(i32, i32, i32)],
    grid: OrientedGrid,
) -> EntranceList {
    let (out_w, out_d) = if (grid.turn & 1) == 0 { (grid.w, grid.d) } else { (grid.d, grid.w) };
    let front_outward = plan.front.transform(grid.mirror_x, grid.turn);
    let mut entrances = EntranceList::EMPTY;
    let mut front_best: Option<(usize, i32)> = None;
    visit_edge_entrances(plan, ground_grid, xb, zb, grid, |e| {
        let idx = entrances.len();
        entrances.push(e);
        if e.outward == front_outward {
            let d2 = entrance_mid_dist2(&e, out_w, out_d);
            if front_best.is_none_or(|(_, best)| d2 < best) {
                front_best = Some((idx, d2));
            }
        }
    });
    if let Some((idx, _)) = front_best {
        entrances.swap(0, idx);
    }
    entrances
}

fn roof_envelope(roof: &CompiledRoof, top_y: i32, storey_height: i32, sw: i32, sd: i32) -> (i8, i32) {
    match roof {
        CompiledRoof::Flat { parapet_height, bulkhead, .. } => {
            let mut m = top_y + *parapet_height;
            if bulkhead.is_some() {
                m = m.max(top_y + storey_height);
            }
            (0_i8, m)
        }
        CompiledRoof::Pitched { ridge_along, rise, run, overhang, .. } => {
            let len_across = match ridge_along {
                Axis::X => sd,
                Axis::Z => sw,
            };
            let max_k = (len_across - 1) / 2;
            let max_h = pitched_roof_h(top_y, max_k, *overhang, *rise, *run);
            (*overhang as i8, max_h + 1)
        }
    }
}

fn plan_memory_bytes(p: &CompiledPlan) -> usize {
    let mut bytes = p.storeys.capacity() * size_of::<Vec<u8>>();
    for s in &p.storeys {
        bytes += s.capacity();
    }
    bytes += p.block_lut.capacity() * size_of::<MorkBlockId>();
    bytes += p.letter_ladder_facing.capacity() * size_of::<Option<u8>>();
    bytes += p.letter_opening.capacity() * size_of::<Option<(EntranceKind, u8)>>();
    bytes += p.look_ladder_blocks.capacity() * size_of::<[MorkBlockId; 4]>();
    bytes += (p.look_slab.capacity() + p.look_foundation.capacity()) * size_of::<MorkBlockId>();
    bytes += p.look_weights.capacity() * size_of::<u32>();
    bytes += p.stretches.capacity() * size_of::<CompiledStretch>();
    bytes += p.layouts.capacity() * size_of::<CompiledLayout>();
    for l in &p.layouts {
        bytes += l.storey_indices.capacity() * size_of::<usize>();
        match &l.roof {
            CompiledRoof::Flat { parapet_per_look, bulkhead, .. } => {
                bytes += parapet_per_look.capacity() * size_of::<MorkBlockId>();
                if let Some(bh) = bulkhead {
                    bytes += bh.grid.capacity();
                }
            }
            CompiledRoof::Pitched { roof_per_look, gable_per_look, eave_per_look, loft_windows, .. } => {
                bytes += (roof_per_look.capacity() + gable_per_look.capacity() + eave_per_look.capacity())
                    * size_of::<MorkBlockId>();
                bytes += loft_windows.capacity() * size_of::<CompiledLoftWin>();
                for w in loft_windows {
                    bytes += w.block_per_look.capacity() * size_of::<MorkBlockId>();
                    bytes += w.sill_per_look.capacity() * size_of::<Option<MorkBlockId>>();
                }
            }
        }
    }
    bytes
}

fn envelope_pad_of(overhang: i8, out_w: i32, out_d: i32, entrances: &[ExteriorEntrance]) -> [u8; 4] {
    let oh = overhang.max(0) as u8;
    let mut pad = [oh, oh, oh, oh];
    for e in entrances {
        if e.approach_min[0] < 0 {
            pad[0] = pad[0].max((-e.approach_min[0]) as u8);
        }
        if e.approach_max[0] > out_w {
            pad[1] = pad[1].max((e.approach_max[0] - out_w) as u8);
        }
        if e.approach_min[1] < 0 {
            pad[2] = pad[2].max((-e.approach_min[1]) as u8);
        }
        if e.approach_max[1] > out_d {
            pad[3] = pad[3].max((e.approach_max[1] - out_d) as u8);
        }
    }
    pad
}

#[derive(Clone, Copy)]
struct PickedIndices {
    layout_idx: usize,
    look_idx: usize,
    repeats: [i32; MAX_STRETCH_BANDS_PER_AXIS * 2],
    repeat_count: usize,
    mirror_x: bool,
    turn: u8,
}

fn pick_indices(plan: &CompiledPlan, seed: u64, turn_override: Option<u8>) -> PickedIndices {
    let layout_idx = pick_weighted_index(plan.layouts.iter().map(|l| l.weight), mix64(seed ^ SALT_LAYOUT));
    let look_idx = pick_weighted_index(plan.look_weights.iter().copied(), mix64(seed ^ SALT_LOOK));
    let mut repeats = [0_i32; MAX_STRETCH_BANDS_PER_AXIS * 2];
    let repeat_count = plan.stretches.len().min(repeats.len());
    for (idx, st) in plan.stretches.iter().take(repeat_count).enumerate() {
        let span = (st.max_repeats - st.min_repeats + 1).max(1) as u64;
        repeats[idx] = st.min_repeats + (mix64(seed ^ SALT_STRETCH ^ (idx as u64)) % span) as i32;
    }
    let mirror_x = plan.allow_mirror && (mix64(seed ^ SALT_MIRROR) & 1) == 1;
    let turn = turn_override.unwrap_or_else(|| (mix64(seed ^ SALT_TURN) & 3) as u8) & 3;
    PickedIndices { layout_idx, look_idx, repeats, repeat_count, mirror_x, turn }
}

struct ResolvedBands {
    x_bands: [(i16, i16, i16); MAX_STRETCH_BANDS_PER_AXIS],
    z_bands: [(i16, i16, i16); MAX_STRETCH_BANDS_PER_AXIS],
    x_n: usize,
    z_n: usize,
    stretched_w: i32,
    stretched_d: i32,
}

fn resolve_bands(plan: &CompiledPlan, stretch_repeats: &[i32]) -> ResolvedBands {
    let mut x_bands = [(0_i16, 0_i16, 0_i16); MAX_STRETCH_BANDS_PER_AXIS];
    let mut z_bands = [(0_i16, 0_i16, 0_i16); MAX_STRETCH_BANDS_PER_AXIS];
    let mut x_n = 0_usize;
    let mut z_n = 0_usize;
    let mut extra_x = 0_i32;
    let mut extra_z = 0_i32;
    for (idx, st) in plan.stretches.iter().enumerate() {
        let r = stretch_repeats.get(idx).copied().unwrap_or(st.min_repeats);
        match st.axis {
            Axis::X if x_n < MAX_STRETCH_BANDS_PER_AXIS => {
                x_bands[x_n] = (st.from as i16, st.width as i16, r as i16);
                x_n += 1;
                extra_x += st.width * r;
            }
            Axis::Z if z_n < MAX_STRETCH_BANDS_PER_AXIS => {
                z_bands[z_n] = (st.from as i16, st.width as i16, r as i16);
                z_n += 1;
                extra_z += st.width * r;
            }
            _ => {}
        }
    }
    x_bands[..x_n].sort_by_key(|b| b.0);
    z_bands[..z_n].sort_by_key(|b| b.0);
    ResolvedBands { x_bands, z_bands, x_n, z_n, stretched_w: plan.base_w + extra_x, stretched_d: plan.base_d + extra_z }
}

fn update_pad(pad: &mut [u8; 4], out_w: i32, out_d: i32, e: &ExteriorEntrance) {
    if e.approach_min[0] < 0 {
        pad[0] = pad[0].max((-e.approach_min[0]) as u8);
    }
    if e.approach_max[0] > out_w {
        pad[1] = pad[1].max((e.approach_max[0] - out_w) as u8);
    }
    if e.approach_min[1] < 0 {
        pad[2] = pad[2].max((-e.approach_min[1]) as u8);
    }
    if e.approach_max[1] > out_d {
        pad[3] = pad[3].max((e.approach_max[1] - out_d) as u8);
    }
}

fn box_plan(w: i32, d: i32) -> CompiledPlan {
    let storey_height = 6;
    let num_letters = 3; // 0 = '#', 1 = '.', 2 = 'D'
    let mut grid = vec![1_u8; (w * d) as usize];
    for sz in 0..d {
        for sx in 0..w {
            if sx == 0 || sx == w - 1 || sz == 0 || sz == d - 1 {
                grid[(sz * w + sx) as usize] = 0;
            }
        }
    }
    if w >= 4 {
        let mid = w / 2;
        grid[(mid - 1) as usize] = 2;
        grid[mid as usize] = 2;
    } else if w > 0 {
        grid[(w / 2) as usize] = 2;
    }
    let mut block_lut = vec![AIR; storey_height as usize * num_letters];
    for dy in 0..storey_height as usize {
        block_lut[dy * num_letters] = 1;
        if dy >= 4 {
            block_lut[dy * num_letters + 2] = 1;
        }
    }
    CompiledPlan {
        base_w: w,
        base_d: d,
        storey_height,
        num_letters,
        slab_depth: 1,
        foundation_max_depth: 8,
        allow_mirror: false,
        front: Dir::Nz,
        storeys: vec![grid],
        block_lut,
        letter_ladder_facing: vec![None; num_letters],
        letter_opening: vec![None, None, Some((EntranceKind::Door, 4))],
        look_ladder_blocks: vec![[AIR; 4]; num_letters],
        look_slab: vec![1],
        look_foundation: vec![1],
        layouts: vec![CompiledLayout {
            weight: 1,
            storey_indices: vec![0],
            roof: CompiledRoof::Flat { parapet_height: 0, parapet_per_look: vec![1], bulkhead: None },
        }],
        look_weights: vec![1],
        stretches: Vec::new(),
    }
}

impl CompiledLibrary {
    /// Builds a minimal compiled library of single-storey rectangular plans (each with one front
    /// doorway on `-z`), sorted by plan name, for map-internal benchmarks and unit tests.
    pub fn from_box_plans(entries: &[(&str, i32, i32)]) -> Self {
        let mut sorted: Vec<(&str, i32, i32)> = entries.to_vec();
        sorted.sort_by_key(|&(name, _, _)| name);
        let plan_names = sorted.iter().map(|&(name, _, _)| name.to_owned()).collect();
        let plans = sorted.into_iter().map(|(_, w, d)| box_plan(w, d)).collect();
        Self { plans, plan_names }
    }

    /// Compiles every plan in `content` against `blocks`.
    pub fn compile(content: &BuildingsContent, blocks: &BlocksContent) -> Self {
        let mut plans = Vec::with_capacity(content.plans.len());
        let mut plan_names = Vec::with_capacity(content.plans.len());
        for (name, plan) in &content.plans {
            plan_names.push(name.clone());
            plans.push(compile_plan(plan, blocks));
        }
        Self { plans, plan_names }
    }

    /// Compiles plans in order while holding actual allocated bytes to `max_bytes`, stopping with
    /// `(plan_name, allocated_bytes)` as soon as a plan pushes the library over the limit.
    pub fn try_compile(
        content: &BuildingsContent,
        blocks: &BlocksContent,
        max_bytes: usize,
    ) -> Result<Self, (String, usize)> {
        let mut lib = Self {
            plans: Vec::with_capacity(content.plans.len()),
            plan_names: Vec::with_capacity(content.plans.len()),
        };
        for (name, plan) in &content.plans {
            lib.plan_names.push(name.clone());
            lib.plans.push(compile_plan(plan, blocks));
            let used = lib.memory_bytes();
            if used > max_bytes {
                return Err((name.clone(), used));
            }
        }
        Ok(lib)
    }

    pub fn plan_count(&self) -> usize {
        self.plans.len()
    }

    pub fn plan_name(&self, plan_idx: usize) -> Option<&str> {
        self.plan_names.get(plan_idx).map(String::as_str)
    }

    pub fn plan_index(&self, name: &str) -> Option<usize> {
        self.plan_names.binary_search_by(|candidate| candidate.as_str().cmp(name)).ok()
    }

    /// Total heap and struct bytes actually allocated (by `capacity()`) across the compiled library.
    pub fn memory_bytes(&self) -> usize {
        size_of::<Self>()
            + self.plans.capacity() * size_of::<CompiledPlan>()
            + self.plan_names.capacity() * size_of::<String>()
            + self.plan_names.iter().map(String::capacity).sum::<usize>()
            + self.plans.iter().map(plan_memory_bytes).sum::<usize>()
    }

    /// Resolves a concrete [`VariantSpec`] from explicit indices and stretch repeat counts (in plan
    /// stretch-key order), shared by [`Self::pick_variant`] and deterministic walk tests.
    pub fn build_variant(
        &self,
        plan_idx: usize,
        layout_idx: usize,
        look_idx: usize,
        stretch_repeats: &[i32],
        mirror_x: bool,
        turn: u8,
    ) -> VariantSpec {
        let plan = &self.plans[plan_idx];
        let bands = resolve_bands(plan, stretch_repeats);
        let turn = turn & 3;
        let mirror_x = plan.allow_mirror && mirror_x;
        let (out_w, out_d) = if (turn & 1) == 0 {
            (bands.stretched_w, bands.stretched_d)
        } else {
            (bands.stretched_d, bands.stretched_w)
        };

        let layout = &plan.layouts[layout_idx];
        let top_y = layout.storey_indices.len() as i32 * plan.storey_height;
        let (overhang, roof_max_y) =
            roof_envelope(&layout.roof, top_y, plan.storey_height, bands.stretched_w, bands.stretched_d);

        let xb_buf = [
            (i32::from(bands.x_bands[0].0), i32::from(bands.x_bands[0].1), i32::from(bands.x_bands[0].2)),
            (i32::from(bands.x_bands[1].0), i32::from(bands.x_bands[1].1), i32::from(bands.x_bands[1].2)),
        ];
        let zb_buf = [
            (i32::from(bands.z_bands[0].0), i32::from(bands.z_bands[0].1), i32::from(bands.z_bands[0].2)),
            (i32::from(bands.z_bands[1].0), i32::from(bands.z_bands[1].1), i32::from(bands.z_bands[1].2)),
        ];
        let grid = OrientedGrid { w: bands.stretched_w, d: bands.stretched_d, mirror_x, turn };
        let front_outward = plan.front.transform(mirror_x, turn);
        let entrances = layout.storey_indices.first().map_or(EntranceList::EMPTY, |&ground_idx| {
            scan_edge_entrances(plan, &plan.storeys[ground_idx], &xb_buf[..bands.x_n], &zb_buf[..bands.z_n], grid)
        });
        let front_before = entrances
            .first()
            .filter(|e| e.outward == front_outward)
            .map_or_else(|| side_center_before(front_outward, out_w, out_d), front_before_of);
        let envelope_pad = envelope_pad_of(overhang, out_w, out_d, &entrances);

        VariantSpec {
            plan_idx: plan_idx as u16,
            layout_idx: layout_idx as u8,
            look_idx: look_idx as u8,
            mirror_x,
            turn,
            overhang,
            x_band_count: bands.x_n as u8,
            z_band_count: bands.z_n as u8,
            slab_depth: plan.slab_depth,
            foundation_max_depth: plan.foundation_max_depth,
            stretched_w: bands.stretched_w as i16,
            stretched_d: bands.stretched_d as i16,
            out_w: out_w as i16,
            out_d: out_d as i16,
            top_y: top_y as i16,
            lowest_roof_y: top_y as i16,
            roof_max_y: roof_max_y as i16,
            x_bands: bands.x_bands,
            z_bands: bands.z_bands,
            envelope_pad,
            front_outward,
            front_before,
            entrances,
        }
    }

    /// Zero-allocation variant summary matching [`Self::pick_variant`] bit-for-bit, used by
    /// `world::map::lone` under the zero-allocation square build rule.
    pub fn pick_variant_footprint(&self, plan_idx: usize, seed: u64) -> VariantFootprint {
        let plan = &self.plans[plan_idx];
        let picked = pick_indices(plan, seed, None);
        let bands = resolve_bands(plan, &picked.repeats[..picked.repeat_count]);
        let (out_w, out_d) = if (picked.turn & 1) == 0 {
            (bands.stretched_w, bands.stretched_d)
        } else {
            (bands.stretched_d, bands.stretched_w)
        };
        let layout = &plan.layouts[picked.layout_idx];
        let top_y = layout.storey_indices.len() as i32 * plan.storey_height;
        let (overhang, _) =
            roof_envelope(&layout.roof, top_y, plan.storey_height, bands.stretched_w, bands.stretched_d);
        let oh = overhang.max(0) as u8;
        let mut pad = [oh, oh, oh, oh];
        let front_outward = plan.front.transform(picked.mirror_x, picked.turn);
        let mut front_best: Option<(ExteriorEntrance, i32)> = None;

        if let Some(&ground_idx) = layout.storey_indices.first() {
            let xb_buf = [
                (i32::from(bands.x_bands[0].0), i32::from(bands.x_bands[0].1), i32::from(bands.x_bands[0].2)),
                (i32::from(bands.x_bands[1].0), i32::from(bands.x_bands[1].1), i32::from(bands.x_bands[1].2)),
            ];
            let zb_buf = [
                (i32::from(bands.z_bands[0].0), i32::from(bands.z_bands[0].1), i32::from(bands.z_bands[0].2)),
                (i32::from(bands.z_bands[1].0), i32::from(bands.z_bands[1].1), i32::from(bands.z_bands[1].2)),
            ];
            let grid = OrientedGrid {
                w: bands.stretched_w,
                d: bands.stretched_d,
                mirror_x: picked.mirror_x,
                turn: picked.turn,
            };
            visit_edge_entrances(
                plan,
                &plan.storeys[ground_idx],
                &xb_buf[..bands.x_n],
                &zb_buf[..bands.z_n],
                grid,
                |e| {
                    update_pad(&mut pad, out_w, out_d, &e);
                    if e.outward == front_outward {
                        let d2 = entrance_mid_dist2(&e, out_w, out_d);
                        if front_best.is_none_or(|(_, best)| d2 < best) {
                            front_best = Some((e, d2));
                        }
                    }
                },
            );
        }
        let front_before = front_best
            .map_or_else(|| side_center_before(front_outward, out_w, out_d), |(e, _)| front_before_of(&e));
        VariantFootprint {
            plan_idx: plan_idx as u16,
            layout_idx: picked.layout_idx as u8,
            look_idx: picked.look_idx as u8,
            mirror_x: picked.mirror_x,
            turn: picked.turn,
            overhang,
            out_w: out_w as i16,
            out_d: out_d as i16,
            envelope_pad: pad,
            front_before,
            front_outward: front_outward.to_index() as u8,
        }
    }

    /// Deterministically resolves a variant (layout, look, stretches, mirror, turn, turned bounds,
    /// overhang, and exterior entrances) from `seed` before placement picks `(ox, oy, oz)`.
    pub fn pick_variant(&self, plan_idx: usize, seed: u64, turn_override: Option<u8>) -> VariantSpec {
        let plan = &self.plans[plan_idx];
        let picked = pick_indices(plan, seed, turn_override);
        self.build_variant(
            plan_idx,
            picked.layout_idx,
            picked.look_idx,
            &picked.repeats[..picked.repeat_count],
            picked.mirror_x,
            picked.turn,
        )
    }

    /// Deterministically resolves a variant whose declared `front` side faces `front_dir` (when
    /// `Some`), falling back to the seed's own turn when `front_dir` is `None`.
    pub fn pick_variant_facing(&self, plan_idx: usize, seed: u64, front_dir: Option<Dir>) -> VariantSpec {
        let Some(want) = front_dir else {
            return self.pick_variant(plan_idx, seed, None);
        };
        let plan = &self.plans[plan_idx];
        let mirror_x = plan.allow_mirror && (mix64(seed ^ SALT_MIRROR) & 1) == 1;
        let base_dir = plan.front.transform(mirror_x, 0);
        let turn = ((want.to_index() + 4 - base_dir.to_index()) & 3) as u8;
        self.pick_variant(plan_idx, seed, Some(turn))
    }

    /// World-oriented outward direction of a placed building's declared `front` side.
    #[must_use]
    pub fn front_outward(&self, placed: &PlacedBuilding) -> Dir {
        self.plans[usize::from(placed.plan_idx)].front.transform(placed.mirror_x, placed.turn)
    }

    /// Binds a resolved [`VariantSpec`] to an even world origin `(ox, oy, oz)` where `oy` is the
    /// ground walking floor (one voxel above the top of the slab).
    pub fn place(&self, spec: &VariantSpec, even_origin: [i32; 3]) -> PlacedBuilding {
        debug_assert!(
            even_origin[0] % 2 == 0 && even_origin[1] % 2 == 0 && even_origin[2] % 2 == 0,
            "building origin must be even on every axis, got {even_origin:?}"
        );
        let _ = &self.plans[usize::from(spec.plan_idx)];
        PlacedBuilding {
            origin: even_origin,
            x_bands: spec.x_bands,
            z_bands: spec.z_bands,
            plan_idx: spec.plan_idx,
            stretched_w: spec.stretched_w,
            stretched_d: spec.stretched_d,
            out_w: spec.out_w,
            out_d: spec.out_d,
            top_y: spec.top_y,
            roof_max_y: spec.roof_max_y,
            layout_idx: spec.layout_idx,
            look_idx: spec.look_idx,
            mirror_x: spec.mirror_x,
            turn: spec.turn,
            overhang: spec.overhang,
            x_band_count: spec.x_band_count,
            z_band_count: spec.z_band_count,
            slab_depth: spec.slab_depth,
            foundation_max_depth: spec.foundation_max_depth,
            envelope_pad: spec.envelope_pad,
        }
    }

    /// Samples one world voxel `(wx, wy, wz)` of `pb` against natural ground top `col_ground`.
    ///
    /// Returns `Some(block)` for built blocks, `Some(AIR)` for cleared interior/loft/roof air, and
    /// `None` strictly outside the building envelope (above the roof, under eaves outside the wall
    /// footprint, below `col_ground` or foundation cap, or outside the horizontal envelope) so
    /// terrain outside the building stays untouched.
    pub fn sample_voxel(&self, pb: &PlacedBuilding, wx: i32, wy: i32, wz: i32, col_ground: i32) -> Option<MorkBlockId> {
        let rel_x = i64::from(wx) - i64::from(pb.origin[0]);
        let rel_y = i64::from(wy) - i64::from(pb.origin[1]);
        let rel_z = i64::from(wz) - i64::from(pb.origin[2]);
        let oh = i64::from(pb.overhang);
        if rel_x < -oh || rel_x >= i64::from(pb.out_w) + oh || rel_z < -oh || rel_z >= i64::from(pb.out_d) + oh {
            return None;
        }
        let min_found = -(i64::from(pb.slab_depth) + i64::from(pb.foundation_max_depth));
        if rel_y < min_found || rel_y >= i64::from(pb.roof_max_y) {
            return None;
        }
        let lx = rel_x as i32;
        let ly = rel_y as i32;
        let lz = rel_z as i32;

        let plan = &self.plans[usize::from(pb.plan_idx)];
        let layout = &plan.layouts[usize::from(pb.layout_idx)];
        let look = usize::from(pb.look_idx);
        let sw = i32::from(pb.stretched_w);
        let sd = i32::from(pb.stretched_d);
        let (sx, sz) = inverse_xz(lx, lz, sw, sd, pb.mirror_x, pb.turn);
        let in_footprint = sx >= 0 && sx < sw && sz >= 0 && sz < sd;

        // 1. Below ground floor: slab and sub-slab foundation keyed to natural ground.
        if ly < 0 {
            if !in_footprint {
                return None;
            }
            if ly >= -i32::from(pb.slab_depth) {
                return Some(plan.look_slab[look]);
            }
            let target = (i64::from(col_ground) - i64::from(pb.origin[1])).max(min_found);
            return (rel_y >= target).then_some(plan.look_foundation[look]);
        }

        let xb_buf = [
            (i32::from(pb.x_bands[0].0), i32::from(pb.x_bands[0].1), i32::from(pb.x_bands[0].2)),
            (i32::from(pb.x_bands[1].0), i32::from(pb.x_bands[1].1), i32::from(pb.x_bands[1].2)),
        ];
        let zb_buf = [
            (i32::from(pb.z_bands[0].0), i32::from(pb.z_bands[0].1), i32::from(pb.z_bands[0].2)),
            (i32::from(pb.z_bands[1].0), i32::from(pb.z_bands[1].1), i32::from(pb.z_bands[1].2)),
        ];
        let xb = &xb_buf[..usize::from(pb.x_band_count)];
        let zb = &zb_buf[..usize::from(pb.z_band_count)];

        // 2. Storeys (`0 <= ly < top_y`).
        let top_y = i32::from(pb.top_y);
        if ly < top_y {
            if !in_footprint {
                return None;
            }
            let bx = if xb.is_empty() { sx } else { unstretch_coord(sx, xb) };
            let bz = if zb.is_empty() { sz } else { unstretch_coord(sz, zb) };
            let sidx = layout.storey_indices[(ly / plan.storey_height) as usize];
            let dy = (ly % plan.storey_height) as usize;
            let li = usize::from(plan.storeys[sidx][(bz * plan.base_w + bx) as usize]);
            return Some(eval_letter_block(plan, look, li, dy, pb.mirror_x, pb.turn));
        }

        // 3. Roof (`top_y <= ly < roof_max_y`).
        sample_roof(plan, layout, pb, (sx, ly, sz), in_footprint, xb, zb)
    }
}

#[inline]
fn eval_letter_block(plan: &CompiledPlan, look: usize, li: usize, dy: usize, mirror_x: bool, turn: u8) -> MorkBlockId {
    if let Some(base_f) = plan.letter_ladder_facing[li] {
        let rf = Dir::from_index(usize::from(base_f)).transform(mirror_x, turn).to_index();
        plan.look_ladder_blocks[look * plan.num_letters + li][rf]
    } else {
        let h_u = plan.storey_height as usize;
        plan.block_lut[(look * h_u + dy) * plan.num_letters + li]
    }
}

fn sample_roof(
    plan: &CompiledPlan,
    layout: &CompiledLayout,
    pb: &PlacedBuilding,
    sxyz: (i32, i32, i32),
    in_footprint: bool,
    xb: &[(i32, i32, i32)],
    zb: &[(i32, i32, i32)],
) -> Option<MorkBlockId> {
    let (sx, ly, sz) = sxyz;
    let look = usize::from(pb.look_idx);
    let sw = i32::from(pb.stretched_w);
    let sd = i32::from(pb.stretched_d);
    let top_y = i32::from(pb.top_y);

    match &layout.roof {
        CompiledRoof::Flat { parapet_height, parapet_per_look, bulkhead } => {
            if !in_footprint {
                return None;
            }
            if let Some(bh) = bulkhead {
                let bh_x = if xb.is_empty() { bh.x } else { stretch_anchor(bh.x, xb) };
                let bh_z = if zb.is_empty() { bh.z } else { stretch_anchor(bh.z, zb) };
                if sx >= bh_x && sx < bh_x + bh.w && sz >= bh_z && sz < bh_z + bh.d && ly < top_y + plan.storey_height {
                    let li = usize::from(bh.grid[((sz - bh_z) * bh.w + (sx - bh_x)) as usize]);
                    let dy = (ly - top_y) as usize;
                    return Some(eval_letter_block(plan, look, li, dy, pb.mirror_x, pb.turn));
                }
            }
            if ly < top_y + *parapet_height && (sx == 0 || sx == sw - 1 || sz == 0 || sz == sd - 1) {
                return Some(parapet_per_look[look]);
            }
            Some(AIR)
        }
        CompiledRoof::Pitched {
            ridge_along,
            rise,
            run,
            overhang,
            roof_per_look,
            gable_per_look,
            eave_per_look,
            loft_windows,
        } => {
            let (along, across, len_along, len_across, across_b) = match ridge_along {
                Axis::X => (sx, sz, sw, sd, zb),
                Axis::Z => (sz, sx, sd, sw, xb),
            };
            if along < -*overhang
                || along >= len_along + *overhang
                || across < -*overhang
                || across >= len_across + *overhang
            {
                return None;
            }
            let k = across.min(len_across - 1 - across);
            let rh = pitched_roof_h(top_y, k, *overhang, *rise, *run);
            if ly > rh {
                return None;
            }
            let rlow = pitched_roof_low(top_y, k, *overhang, *rise, *run);
            if ly >= rlow {
                return Some(roof_per_look[look]);
            }
            if !in_footprint {
                return None;
            }
            if k == 0 {
                return Some(eave_per_look[look]);
            }
            if along == 0 || along == len_along - 1 {
                let end = if along == 0 { GableEnd::Low } else { GableEnd::High };
                let dy_loft = ly - top_y;
                for w in loft_windows {
                    if w.end != end {
                        continue;
                    }
                    let s0 = if across_b.is_empty() { w.span[0] } else { stretch_anchor(w.span[0], across_b) };
                    let s1 = if across_b.is_empty() { w.span[1] } else { stretch_anchor(w.span[1], across_b) };
                    if across >= s0 && across < s1 {
                        if dy_loft >= w.dy[0] && dy_loft < w.dy[1] {
                            return Some(w.block_per_look[look]);
                        }
                        if dy_loft < w.dy[0]
                            && let Some(sill) = w.sill_per_look[look]
                        {
                            return Some(sill);
                        }
                    }
                }
                return Some(gable_per_look[look]);
            }
            Some(AIR)
        }
    }
}
