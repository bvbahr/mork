use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use super::{
    CHIMNEY_DEPTH, CHIMNEY_OVER_ROOF, PORCH_DEPTH, SALT_LAYOUT, SALT_LOOK, SALT_MIRROR, SALT_STRETCH, SALT_TURN,
    inverse_xz, mix64, pitched_roof_h, pitched_roof_low, stretch_anchor, unstretch_coord,
};
use crate::content::{
    Axis, Band, BlocksContent, BuildingPlan, ChimneyDef, Dir, GableEnd, LayoutDef, LetterDef, LookDef,
    MAX_BUILDING_FOOTPRINT, MAX_BUILDING_HEIGHT, PorchDef, RoofDef, StretchBand,
};
use crate::world::block::{AIR, MORK_SHAPE_SLANT, MorkBlockId};
use crate::world::voxel::{RampMode, Voxel};

/// One selected stretch band repeat count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StretchChoice {
    pub name: String,
    pub axis: Axis,
    pub from: i32,
    pub width: i32,
    pub repeats: i32,
}

/// Complete identity of one expanded building variant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariantKey {
    pub plan: String,
    pub layout: String,
    pub look: String,
    pub stretches: Vec<StretchChoice>,
    pub mirror_x: bool,
    pub turn: u8,
}

impl VariantKey {
    /// Human-readable variant label used in validator diagnostics and test output.
    pub fn label(&self) -> String {
        let mut s = format!("{}/{}", self.layout, self.look);
        for st in &self.stretches {
            let _ = write!(s, "/{}+{}", st.name, st.repeats);
        }
        if self.mirror_x {
            s.push_str("/mir");
        }
        let _ = write!(s, "/t{}", self.turn);
        s
    }
}

/// Stretched bulkhead grid held by [`ExpandedVariant`].
#[derive(Clone, Debug)]
pub struct ExpandedBulkhead {
    pub x0: i32,
    pub z0: i32,
    pub w: i32,
    pub d: i32,
    pub grid: Vec<char>,
}

/// Straightforward reference expansion of one building variant used to cross-check
/// [`super::CompiledLibrary`] bit for bit and to drive traversal tests.
#[derive(Clone, Debug)]
pub struct ExpandedVariant {
    pub key: VariantKey,
    pub base_w: i32,
    pub base_d: i32,
    pub stretched_w: i32,
    pub stretched_d: i32,
    pub out_w: i32,
    pub out_d: i32,
    pub storey_height: i32,
    pub num_storeys: i32,
    pub top_y: i32,
    pub roof_max_y: i32,
    pub overhang: i32,
    pub slab_depth: i32,
    pub foundation_max_depth: i32,
    pub x_bands: Vec<(i32, i32, i32)>,
    pub z_bands: Vec<(i32, i32, i32)>,
    pub role_ids: BTreeMap<String, MorkBlockId>,
    pub ladder_ids: BTreeMap<String, [MorkBlockId; 4]>,
    pub storeys: Vec<Vec<char>>,
    pub bulkhead: Option<ExpandedBulkhead>,
    pub roof: RoofDef,
    /// The blocks that are slants, which only a pitched roof's courses are.
    pub slant_ids: BTreeSet<MorkBlockId>,
    pub letters: BTreeMap<char, LetterDef>,
    pub slab_role: String,
    pub foundation_role: String,
    pub porch: Option<ExpandedPorch>,
    pub chimney: Option<ChimneyDef>,
}

/// The plan's porch, and the columns of its deck along the door's side: the first of them and how many.
#[derive(Clone, Debug)]
pub struct ExpandedPorch {
    pub def: PorchDef,
    pub side: Dir,
    pub from: i32,
    pub width: i32,
}

/// The first run of `letter` in the outer walls of the stretched `grid`, as its side, first column and length.
fn first_outer_run(grid: &[char], (w, d): (i32, i32), letter: &str) -> Option<(Dir, i32, i32)> {
    let is_letter = |sx: i32, sz: i32| letter.starts_with(grid[(sz * w + sx) as usize]);
    [(Dir::Nz, w), (Dir::Pz, w), (Dir::Nx, d), (Dir::Px, d)].into_iter().find_map(|(side, len)| {
        let hit = |&along: &i32| match side {
            Dir::Nz => is_letter(along, 0),
            Dir::Pz => is_letter(along, d - 1),
            Dir::Nx => is_letter(0, along),
            Dir::Px => is_letter(w - 1, along),
        };
        let from = (0..len).find(hit)?;
        Some((side, from, (from..len).take_while(hit).count() as i32))
    })
}

fn resolve_roles(
    look: &LookDef,
    blocks: &BlocksContent,
) -> (BTreeMap<String, MorkBlockId>, BTreeMap<String, [MorkBlockId; 4]>) {
    let mut role_ids = BTreeMap::new();
    let mut ladder_ids = BTreeMap::new();
    for (role, block_key) in &look.blocks {
        if let Some(id) = blocks.id(block_key) {
            role_ids.insert(role.clone(), id);
        } else if let Some(pz) = blocks.facing_id(block_key, 0) {
            let ids = [
                pz,
                blocks.facing_id(block_key, 1).unwrap_or(AIR),
                blocks.facing_id(block_key, 2).unwrap_or(AIR),
                blocks.facing_id(block_key, 3).unwrap_or(AIR),
            ];
            role_ids.insert(role.clone(), pz);
            ladder_ids.insert(role.clone(), ids);
        }
    }
    (role_ids, ladder_ids)
}

fn expand_roof_meta(
    plan_name: &str,
    plan: &BuildingPlan,
    roof: &RoofDef,
    top_y: i32,
    sw_sd: (i32, i32),
    x_bands: &[(i32, i32, i32)],
    z_bands: &[(i32, i32, i32)],
) -> Result<(i32, i32, Option<ExpandedBulkhead>), String> {
    let storey_height = i32::from(plan.storey_height);
    match roof {
        RoofDef::Flat { parapet_height, bulkhead, .. } => {
            let mut max_y = top_y + i32::from(*parapet_height);
            let bh = if let Some(b) = bulkhead {
                let sdef = plan
                    .storeys
                    .get(&b.storey)
                    .ok_or_else(|| format!("{plan_name}: bulkhead references unknown storey {}", b.storey))?;
                let bh_d = sdef.rows.len() as i32;
                let bh_w = sdef.rows.first().map_or(0, |r| r.chars().count()) as i32;
                let x0 = stretch_anchor(i32::from(b.x), x_bands);
                let z0 = stretch_anchor(i32::from(b.z), z_bands);
                let mut grid = Vec::with_capacity((bh_w * bh_d).max(0) as usize);
                for row in &sdef.rows {
                    for ch in row.chars() {
                        grid.push(ch);
                    }
                }
                max_y = max_y.max(top_y + storey_height);
                Some(ExpandedBulkhead { x0, z0, w: bh_w, d: bh_d, grid })
            } else {
                None
            };
            Ok((0, max_y, bh))
        }
        RoofDef::Pitched { ridge_along, rise, run, overhang, .. } => {
            let oh = i32::from(*overhang);
            let len_across = match ridge_along {
                Axis::X => sw_sd.1,
                Axis::Z => sw_sd.0,
            };
            let max_k = (len_across - 1) / 2;
            let max_h = pitched_roof_h(top_y, max_k, oh, i32::from(*rise), i32::from(*run));
            Ok((oh, max_h + 1, None))
        }
    }
}

fn expand_storeys(
    plan_name: &str,
    layout_name: &str,
    plan: &BuildingPlan,
    layout: &LayoutDef,
    dims: (i32, i32),
    x_bands: &[(i32, i32, i32)],
    z_bands: &[(i32, i32, i32)],
) -> Result<Vec<Vec<char>>, String> {
    let (stretched_w, stretched_d) = dims;
    let area = usize::try_from(i64::from(stretched_w) * i64::from(stretched_d)).expect("bounded footprint fits usize");
    let mut storeys = Vec::with_capacity(layout.storeys.len());
    for sname in &layout.storeys {
        let sdef = plan
            .storeys
            .get(sname)
            .ok_or_else(|| format!("{plan_name}: layout {layout_name} references unknown storey {sname}"))?;
        let base_rows: Vec<Vec<char>> = sdef.rows.iter().map(|r| r.chars().collect()).collect();
        let mut grid = vec![' '; area];
        for sz in 0..stretched_d {
            let bz = unstretch_coord(sz, z_bands);
            for sx in 0..stretched_w {
                let bx = unstretch_coord(sx, x_bands);
                let ch = base_rows.get(bz as usize).and_then(|r| r.get(bx as usize)).copied().unwrap_or(' ');
                grid[(sz * stretched_w + sx) as usize] = ch;
            }
        }
        storeys.push(grid);
    }
    Ok(storeys)
}

impl ExpandedVariant {
    /// Expands one concrete variant (`key`) of `plan` against `blocks`.
    pub fn build(key: VariantKey, plan: &BuildingPlan, blocks: &BlocksContent) -> Result<Self, String> {
        let layout =
            plan.layouts.get(&key.layout).ok_or_else(|| format!("{}: missing layout {}", key.plan, key.layout))?;
        let look = plan.looks.get(&key.look).ok_or_else(|| format!("{}: missing look {}", key.plan, key.look))?;

        let mut x_bands: Vec<(i32, i32, i32)> =
            key.stretches.iter().filter(|s| s.axis == Axis::X).map(|s| (s.from, s.width, s.repeats)).collect();
        x_bands.sort_by_key(|b| b.0);
        let mut z_bands: Vec<(i32, i32, i32)> =
            key.stretches.iter().filter(|s| s.axis == Axis::Z).map(|s| (s.from, s.width, s.repeats)).collect();
        z_bands.sort_by_key(|b| b.0);

        let base_w = i64::from(plan.width);
        let base_d = i64::from(plan.depth);
        // The content's first pass bounds every width, repeat count and height, so none of these sums overflows.
        let extra = |bands: &[(i32, i32, i32)]| bands.iter().map(|&(_, w, r)| i64::from(w) * i64::from(r)).sum::<i64>();
        let width_i64 = base_w + extra(&x_bands);
        let depth_i64 = base_d + extra(&z_bands);
        if width_i64 > i64::from(MAX_BUILDING_FOOTPRINT) || depth_i64 > i64::from(MAX_BUILDING_FOOTPRINT) {
            return Err(format!(
                "{}: stretched footprint {width_i64}x{depth_i64} exceeds code limit {MAX_BUILDING_FOOTPRINT}",
                key.plan
            ));
        }
        let storey_height = i32::from(plan.storey_height);
        let num_storeys_64 = i64::try_from(layout.storeys.len()).expect("a few storeys");
        let top_y_64 = num_storeys_64 * i64::from(storey_height);
        if top_y_64 > i64::from(MAX_BUILDING_HEIGHT) {
            return Err(format!(
                "{}: storey stack height {top_y_64} exceeds code limit {MAX_BUILDING_HEIGHT}",
                key.plan
            ));
        }
        let (stretched_w, stretched_d) = (width_i64 as i32, depth_i64 as i32);
        let (out_w, out_d) = if (key.turn & 1) == 0 { (stretched_w, stretched_d) } else { (stretched_d, stretched_w) };
        let (num_storeys, top_y) = (num_storeys_64 as i32, top_y_64 as i32);

        let (overhang, roof_max_y, bulkhead) =
            expand_roof_meta(&key.plan, plan, &layout.roof, top_y, (stretched_w, stretched_d), &x_bands, &z_bands)?;
        let roof_max_y = roof_max_y + if plan.chimney.is_some() { CHIMNEY_OVER_ROOF } else { 0 };
        if roof_max_y > i32::from(MAX_BUILDING_HEIGHT) {
            return Err(format!("{}: total height {roof_max_y} exceeds code limit {MAX_BUILDING_HEIGHT}", key.plan));
        }

        let (role_ids, ladder_ids) = resolve_roles(look, blocks);
        let slant_ids = (look.blocks.values())
            .filter(|&key| blocks.blocks.get(key).is_some_and(|block| block.shape == MORK_SHAPE_SLANT))
            .filter_map(|key| blocks.id(key))
            .collect();
        let mut letters = BTreeMap::new();
        for (k, v) in &plan.letters {
            let mut chars = k.chars();
            if let (Some(c), None) = (chars.next(), chars.next()) {
                letters.insert(c, v.clone());
            }
        }
        let storeys =
            expand_storeys(&key.plan, &key.layout, plan, layout, (stretched_w, stretched_d), &x_bands, &z_bands)?;
        let porch = plan.porch.as_ref().and_then(|def| {
            let (side, from, len) = first_outer_run(storeys.first()?, (stretched_w, stretched_d), &def.door)?;
            let (before, after) = (i32::from(def.before), i32::from(def.after));
            Some(ExpandedPorch { def: def.clone(), side, from: from - before, width: before + len + after })
        });

        Ok(Self {
            key,
            base_w: base_w as i32,
            base_d: base_d as i32,
            stretched_w,
            stretched_d,
            out_w,
            out_d,
            storey_height,
            num_storeys,
            top_y,
            roof_max_y,
            overhang,
            slab_depth: i32::from(plan.slab.depth),
            foundation_max_depth: i32::from(plan.foundation.max_depth),
            x_bands,
            z_bands,
            role_ids,
            ladder_ids,
            storeys,
            bulkhead,
            roof: layout.roof.clone(),
            slant_ids,
            letters,
            slab_role: plan.slab.role.clone(),
            foundation_role: plan.foundation.role.clone(),
            porch,
            chimney: plan.chimney.clone(),
        })
    }

    #[inline]
    pub fn role_id(&self, role: &str) -> MorkBlockId {
        self.role_ids.get(role).copied().unwrap_or(AIR)
    }

    /// The block of the band that holds `dy`. The bands rise and none overlaps the next, as the static checks hold
    /// them, so it is found without looking at each.
    fn band_id(&self, bands: &[Band], dy: i32) -> MorkBlockId {
        let at = bands.partition_point(|band| i32::from(band.to) <= dy);
        bands.get(at).filter(|band| i32::from(band.from) <= dy).map_or(AIR, |band| self.role_id(&band.role))
    }

    #[inline]
    pub fn eval_letter(&self, ch: char, dy: i32) -> MorkBlockId {
        let Some(def) = self.letters.get(&ch) else {
            return AIR;
        };
        match def {
            LetterDef::Column { bands } => self.band_id(bands, dy),
            LetterDef::Door { height, above, .. } | LetterDef::Gate { height, above } => {
                if dy < i32::from(*height) {
                    AIR
                } else {
                    self.band_id(above, dy)
                }
            }
            LetterDef::Stair { rise, role, .. } => {
                if dy < i32::from(*rise) {
                    self.role_id(role)
                } else {
                    AIR
                }
            }
            LetterDef::Ladder { facing, role } => {
                let f = facing.transform(self.key.mirror_x, self.key.turn);
                self.ladder_ids.get(role).map_or(AIR, |ids| ids[f.to_index()])
            }
        }
    }

    /// Evaluates one voxel's word in world-oriented local coordinates `(lx, ly, lz)` with
    /// `foundation_floor_ly = col_ground - origin_y`.
    pub fn voxel_at(&self, lx: i32, ly: i32, lz: i32, foundation_floor_ly: i32) -> Option<Voxel> {
        let (sx, sz) = inverse_xz(lx, lz, self.stretched_w, self.stretched_d, self.key.mirror_x, self.key.turn);
        let block = self.block_at_stretched(sx, ly, sz, foundation_floor_ly)?;
        let mode = if self.slant_ids.contains(&block) {
            RampMode::Faced(self.toward_ridge(sx, sz).transform(self.key.mirror_x, self.key.turn).into())
        } else {
            RampMode::Off
        };
        Some(Voxel::new(block, mode).expect("a palette's block fits a word"))
    }

    /// The way from a pitched roof's course to its ridge, in the plan.
    fn toward_ridge(&self, sx: i32, sz: i32) -> Dir {
        match &self.roof {
            RoofDef::Pitched { ridge_along: Axis::X, .. } if 2 * sz < self.stretched_d => Dir::Pz,
            RoofDef::Pitched { ridge_along: Axis::X, .. } => Dir::Nz,
            RoofDef::Pitched { ridge_along: Axis::Z, .. } if 2 * sx < self.stretched_w => Dir::Px,
            RoofDef::Pitched { ridge_along: Axis::Z, .. } => Dir::Nx,
            RoofDef::Flat { .. } => panic!("a flat roof with a slant"),
        }
    }

    /// Evaluates one voxel's block in stretched coordinates `(sx, ly, sz)`.
    pub fn block_at_stretched(&self, sx: i32, ly: i32, sz: i32, foundation_floor_ly: i32) -> Option<MorkBlockId> {
        let in_footprint = sx >= 0 && sx < self.stretched_w && sz >= 0 && sz < self.stretched_d;
        if !in_footprint && let Some(block) = self.outworks_at_stretched((sx, ly, sz), foundation_floor_ly) {
            return Some(block);
        }

        if ly < 0 {
            if !in_footprint {
                return None;
            }
            if ly >= -self.slab_depth {
                return Some(self.role_id(&self.slab_role));
            }
            let min_found = -(self.slab_depth + self.foundation_max_depth);
            let target = foundation_floor_ly.max(min_found);
            return (ly >= target).then_some(self.role_id(&self.foundation_role));
        }

        if ly < self.top_y {
            if !in_footprint {
                return None;
            }
            let sidx = (ly / self.storey_height) as usize;
            let dy = ly % self.storey_height;
            let ch = self.storeys[sidx][(sz * self.stretched_w + sx) as usize];
            return Some(self.eval_letter(ch, dy));
        }

        self.roof_block_at_stretched(sx, ly, sz, in_footprint)
    }

    /// What the porch or the chimney has at a voxel outside the walls.
    fn outworks_at_stretched(&self, (sx, ly, sz): (i32, i32, i32), foundation_floor_ly: i32) -> Option<MorkBlockId> {
        let out_of = |side: Dir| match side {
            Dir::Nz => (-sz, sx),
            Dir::Pz => (sz - self.stretched_d + 1, sx),
            Dir::Nx => (-sx, sz),
            Dir::Px => (sx - self.stretched_w + 1, sz),
        };
        let lowest = foundation_floor_ly.max(-(self.slab_depth + self.foundation_max_depth));
        if let Some(chimney) = &self.chimney {
            let (out, along) = out_of(chimney.side);
            if (1..=CHIMNEY_DEPTH).contains(&out) && ly < self.roof_max_y && (ly >= 0 || ly >= lowest) {
                let [from, to] = self.chimney_span(chimney, ly);
                if along >= from && along < to {
                    return Some(self.role_id(&chimney.role));
                }
            }
        }
        let ExpandedPorch { def, side, from, width } = self.porch.as_ref()?;
        let (out, along) = out_of(*side);
        let column = along - from;
        if !(1..=PORCH_DEPTH).contains(&out) || !(0..*width).contains(&column) || ly >= i32::from(def.height) {
            return None;
        }
        if ly < -1 {
            return (ly >= lowest).then(|| self.role_id(&self.foundation_role));
        }
        if ly == -1 {
            return Some(self.role_id(&def.deck_role));
        }
        let post = out == PORCH_DEPTH && def.posts.iter().any(|&post| i32::from(post) == column);
        Some(if post { self.role_id(&def.post_role) } else { AIR })
    }

    /// The chimney's columns along its wall at height `ly`.
    pub fn chimney_span(&self, chimney: &ChimneyDef, ly: i32) -> [i32; 2] {
        let bands = if matches!(chimney.side, Dir::Pz | Dir::Nz) { &self.x_bands } else { &self.z_bands };
        let from = stretch_anchor(i32::from(chimney.span[0]), bands);
        let to = from + i32::from(chimney.span[1] - chimney.span[0]);
        if ly < i32::from(chimney.shoulder) { [from, to] } else { [from + 1, to - 1] }
    }

    fn roof_block_at_stretched(&self, sx: i32, ly: i32, sz: i32, in_footprint: bool) -> Option<MorkBlockId> {
        match &self.roof {
            RoofDef::Flat { parapet_height, parapet_role, .. } => {
                if !in_footprint {
                    return None;
                }
                if let Some(bh) = &self.bulkhead
                    && sx >= bh.x0
                    && sx < bh.x0 + bh.w
                    && sz >= bh.z0
                    && sz < bh.z0 + bh.d
                    && ly < self.top_y + self.storey_height
                {
                    let ch = bh.grid[((sz - bh.z0) * bh.w + (sx - bh.x0)) as usize];
                    return Some(self.eval_letter(ch, ly - self.top_y));
                }
                if ly < self.top_y + i32::from(*parapet_height)
                    && (sx == 0 || sx == self.stretched_w - 1 || sz == 0 || sz == self.stretched_d - 1)
                {
                    return Some(self.role_id(parapet_role));
                }
                (ly < self.roof_max_y).then_some(AIR)
            }
            RoofDef::Pitched {
                ridge_along,
                rise,
                run,
                overhang,
                roof_role,
                gable_role,
                eave_role,
                loft_windows,
                ..
            } => {
                let (along, across, len_along, len_across, across_bands) = match ridge_along {
                    Axis::X => (sx, sz, self.stretched_w, self.stretched_d, &self.z_bands),
                    Axis::Z => (sz, sx, self.stretched_d, self.stretched_w, &self.x_bands),
                };
                let oh = i32::from(*overhang);
                if along < -oh || along >= len_along + oh || across < -oh || across >= len_across + oh {
                    return None;
                }
                let k = across.min(len_across - 1 - across);
                let h = pitched_roof_h(self.top_y, k, oh, i32::from(*rise), i32::from(*run));
                if ly > h {
                    return None;
                }
                let low = pitched_roof_low(self.top_y, k, oh, i32::from(*rise), i32::from(*run));
                if ly >= low {
                    return Some(self.role_id(roof_role));
                }
                if !in_footprint {
                    return None;
                }
                if k == 0 {
                    return Some(self.role_id(eave_role));
                }
                if along == 0 || along == len_along - 1 {
                    let end = if along == 0 { GableEnd::Low } else { GableEnd::High };
                    let dy_loft = ly - self.top_y;
                    for win in loft_windows.values() {
                        if win.end != end {
                            continue;
                        }
                        let s0 = stretch_anchor(i32::from(win.span[0]), across_bands);
                        let s1 = stretch_anchor(i32::from(win.span[1]), across_bands);
                        if across >= s0 && across < s1 {
                            if dy_loft >= i32::from(win.dy[0]) && dy_loft < i32::from(win.dy[1]) {
                                return Some(self.role_id(&win.role));
                            }
                            if dy_loft < i32::from(win.dy[0])
                                && let Some(sr) = &win.sill_role
                            {
                                return Some(self.role_id(sr));
                            }
                        }
                    }
                    return Some(self.role_id(gable_role));
                }
                Some(AIR)
            }
        }
    }
}

/// Enumerates every stretch repeat combination for `plan` in ASCII key order. The content's first pass keeps them to
/// [`crate::content::MAX_BUILDING_VARIANTS_PER_PLAN`] at most.
pub fn enumerate_stretches(plan: &BuildingPlan) -> Vec<Vec<StretchChoice>> {
    let entries: Vec<(&String, &StretchBand)> = plan.stretches.iter().collect();
    let mut out = vec![Vec::new()];
    for (name, band) in entries {
        let mut next = Vec::new();
        for prefix in &out {
            for r in band.min_repeats..=band.max_repeats {
                let mut v = prefix.clone();
                v.push(StretchChoice {
                    name: name.clone(),
                    axis: band.axis,
                    from: i32::from(band.from),
                    width: i32::from(band.width),
                    repeats: i32::from(r),
                });
                next.push(v);
            }
        }
        out = next;
    }
    out
}

/// Deterministic weighted pick over a `BTreeMap` in ASCII bytewise order.
pub fn pick_weighted<T>(map: &BTreeMap<String, T>, weight_of: impl Fn(&T) -> u32, hash: u64) -> Option<(&str, &T)> {
    let total: u64 = map.values().map(|v| u64::from(weight_of(v))).sum();
    if total == 0 {
        return map.iter().next().map(|(k, v)| (k.as_str(), v));
    }
    let target = hash % total;
    let mut acc = 0_u64;
    for (k, v) in map {
        acc += u64::from(weight_of(v));
        if acc > target {
            return Some((k.as_str(), v));
        }
    }
    map.iter().next_back().map(|(k, v)| (k.as_str(), v))
}

/// Picks and expands a variant deterministically from `seed` and optional `turn_override`.
pub fn pick_from_seed(
    plan_name: &str,
    plan: &BuildingPlan,
    seed: u64,
    turn_override: Option<u8>,
    blocks: &BlocksContent,
) -> Result<ExpandedVariant, String> {
    let (layout_name, _): (&str, &LayoutDef) = pick_weighted(&plan.layouts, |l| l.weight, mix64(seed ^ SALT_LAYOUT))
        .ok_or_else(|| format!("{plan_name}: no layouts"))?;
    let (look_name, _): (&str, &LookDef) = pick_weighted(&plan.looks, |l| l.weight, mix64(seed ^ SALT_LOOK))
        .ok_or_else(|| format!("{plan_name}: no looks"))?;
    let mut stretches = Vec::with_capacity(plan.stretches.len());
    for (idx, (name, band)) in plan.stretches.iter().enumerate() {
        let span = u64::from(band.max_repeats - band.min_repeats) + 1;
        let r = u64::from(band.min_repeats) + (mix64(seed ^ SALT_STRETCH ^ (idx as u64)) % span);
        stretches.push(StretchChoice {
            name: name.clone(),
            axis: band.axis,
            from: i32::from(band.from),
            width: i32::from(band.width),
            repeats: r as i32,
        });
    }
    let mirror_x = plan.allow_mirror && (mix64(seed ^ SALT_MIRROR) & 1) == 1;
    let turn = turn_override.unwrap_or_else(|| (mix64(seed ^ SALT_TURN) & 3) as u8) & 3;
    let key = VariantKey {
        plan: plan_name.to_owned(),
        layout: layout_name.to_owned(),
        look: look_name.to_owned(),
        stretches,
        mirror_x,
        turn,
    };
    ExpandedVariant::build(key, plan, blocks)
}
