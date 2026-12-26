use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::super::{Dir, RoofDef};
use super::variant::VariantCtx;
use super::{DoorInstance, ErrorBag, GateOpening, LadderRun, StairFlight};

const MARGIN: i32 = 4;
const F_SOLID: u8 = 1;
const F_LADDER: u8 = 2;
const F_CLEAR: u8 = 4;
const F_STAND: u8 = 8;

/// Reusable flat buffers shared across variants during load validation to avoid repeated allocations.
#[derive(Default)]
pub(super) struct BfsScratch {
    flags: Vec<u8>,
    player_vis: Vec<u32>,
    zombie_vis: Vec<u32>,
    stair_vis: Vec<u32>,
    player_gen: u32,
    zombie_gen: u32,
    stair_gen: u32,
    queue: VecDeque<(i32, i32, i32)>,
}

impl BfsScratch {
    fn prepare(&mut self, total: usize) {
        self.flags.clear();
        self.flags.resize(total, 0);
        if self.player_vis.len() < total {
            self.player_vis.resize(total, 0);
            self.zombie_vis.resize(total, 0);
            self.stair_vis.resize(total, 0);
        }
    }

    fn next_player_gen(&mut self) -> u32 {
        self.player_gen = self.player_gen.wrapping_add(1);
        if self.player_gen == 0 {
            self.player_vis.fill(0);
            self.player_gen = 1;
        }
        self.player_gen
    }

    fn next_zombie_gen(&mut self) -> u32 {
        self.zombie_gen = self.zombie_gen.wrapping_add(1);
        if self.zombie_gen == 0 {
            self.zombie_vis.fill(0);
            self.zombie_gen = 1;
        }
        self.zombie_gen
    }

    fn next_stair_gen(&mut self) -> u32 {
        self.stair_gen = self.stair_gen.wrapping_add(1);
        if self.stair_gen == 0 {
            self.stair_vis.fill(0);
            self.stair_gen = 1;
        }
        self.stair_gen
    }
}

pub(super) struct ReachSummary {
    pub rooms_checked: usize,
    pub zombie_storeys_reached: BTreeSet<i32>,
    pub player_levels_reached: BTreeSet<i32>,
}

#[derive(Clone, Copy)]
struct GridDims {
    min_x: i32,
    max_x: i32,
    min_z: i32,
    max_z: i32,
    max_y: i32,
    gw: usize,
    gd: usize,
    total: usize,
}

impl GridDims {
    fn new(out_w: i32, out_d: i32, roof_max_y: i32) -> Self {
        let min_x = -MARGIN;
        let max_x = out_w + MARGIN;
        let min_z = -MARGIN;
        let max_z = out_d + MARGIN;
        let max_y = roof_max_y + 2;
        let gw = usize::try_from(max_x - min_x).unwrap_or(0);
        let gd = usize::try_from(max_z - min_z).unwrap_or(0);
        let gh = usize::try_from(max_y + 1).unwrap_or(0);
        let total = gw.checked_mul(gd).and_then(|a| a.checked_mul(gh)).unwrap_or(0);
        Self { min_x, max_x, min_z, max_z, max_y, gw, gd, total }
    }

    #[inline]
    fn idx(self, x: i32, y: i32, z: i32) -> usize {
        let yu = usize::try_from(y + 1).unwrap_or(0);
        let zu = usize::try_from(z - self.min_z).unwrap_or(0);
        let xu = usize::try_from(x - self.min_x).unwrap_or(0);
        (yu * self.gd + zu) * self.gw + xu
    }

    #[inline]
    fn in_box(self, x: i32, y: i32, z: i32) -> bool {
        x >= self.min_x && x + 1 < self.max_x && z >= self.min_z && z + 1 < self.max_z && y >= 0 && y + 4 <= self.max_y
    }

    #[inline]
    fn in_grid(self, x: i32, y: i32, z: i32) -> bool {
        x >= self.min_x && x < self.max_x && z >= self.min_z && z < self.max_z && y >= 0 && y < self.max_y
    }
}

fn populate_grid(ctx: &VariantCtx<'_>, doors: &[DoorInstance], dims: GridDims, flags: &mut [u8]) {
    for y in -1..dims.max_y {
        for z in dims.min_z..dims.max_z {
            for x in dims.min_x..dims.max_x {
                let f = if y < 0 {
                    F_SOLID
                } else {
                    let bid = ctx.vox(x, y, z);
                    u8::from(ctx.is_solid(bid)) * F_SOLID | u8::from(ctx.is_ladder(bid)) * F_LADDER
                };
                flags[dims.idx(x, y, z)] = f;
            }
        }
    }
    for d in doors {
        for &(lx, lz) in &d.leaf {
            for dy in 0..d.height {
                let y = d.base_y + dy;
                if dims.in_grid(lx, y, lz) {
                    flags[dims.idx(lx, y, lz)] |= F_SOLID;
                }
            }
        }
    }

    for y in 0..(dims.max_y - 4) {
        for z in dims.min_z..(dims.max_z - 1) {
            for x in dims.min_x..(dims.max_x - 1) {
                let mut ok = true;
                'box_chk: for dy in 0..4 {
                    for dz in 0..2 {
                        for dx in 0..2 {
                            if flags[dims.idx(x + dx, y + dy, z + dz)] & F_SOLID != 0 {
                                ok = false;
                                break 'box_chk;
                            }
                        }
                    }
                }
                if !ok {
                    continue;
                }
                let id = dims.idx(x, y, z);
                flags[id] |= F_CLEAR;
                let mut on_y1 = 0_u8;
                let mut on_y2 = 0_u8;
                for dz in 0..2 {
                    for dx in 0..2 {
                        let f1 = flags[dims.idx(x + dx, y - 1, z + dz)];
                        let f0 = flags[dims.idx(x + dx, y, z + dz)];
                        let b1 = (f1 & F_SOLID != 0) || ((f1 & F_LADDER != 0) && (f0 & F_LADDER == 0));
                        if b1 {
                            on_y1 += 1;
                        } else if y >= 1 && flags[dims.idx(x + dx, y - 2, z + dz)] & F_SOLID != 0 {
                            on_y2 += 1;
                        }
                    }
                }
                if on_y1 == 4 || (on_y1 >= 2 && on_y1 + on_y2 == 4) {
                    flags[id] |= F_STAND;
                }
            }
        }
    }
}

fn build_ladder_edges(
    ladders: &[LadderRun],
    h: i32,
    dims: GridDims,
    flags: &[u8],
) -> BTreeMap<(i32, i32, i32), Vec<(i32, i32, i32)>> {
    let clear = |x, y, z| dims.in_box(x, y, z) && flags[dims.idx(x, y, z)] & F_CLEAR != 0;
    let stand = |x, y, z| dims.in_box(x, y, z) && flags[dims.idx(x, y, z)] & F_STAND != 0;
    let mut edges: BTreeMap<(i32, i32, i32), Vec<(i32, i32, i32)>> = BTreeMap::new();

    for lr in ladders {
        let low_y = lr.storey * h;
        let high_y = (lr.storey + 1) * h;
        let union: BTreeSet<(i32, i32)> = lr.cells.iter().chain(lr.hatch.iter()).copied().collect();
        let (Some(min_lx), Some(max_lx), Some(min_lz), Some(max_lz)) = (
            union.iter().map(|p| p.0).min(),
            union.iter().map(|p| p.0).max(),
            union.iter().map(|p| p.1).min(),
            union.iter().map(|p| p.1).max(),
        ) else {
            continue;
        };
        for gz in min_lz..max_lz {
            for gx in min_lx..max_lx {
                let all_in = [(gx, gz), (gx + 1, gz), (gx, gz + 1), (gx + 1, gz + 1)].iter().all(|p| union.contains(p));
                if !all_in {
                    continue;
                }
                let a = (gx, low_y, gz);
                let b = (gx, high_y, gz);
                if stand(a.0, a.1, a.2) && clear(b.0, b.1, b.2) {
                    edges.entry(a).or_default().push(b);
                    edges.entry(b).or_default().push(a);
                    for (ddx, ddz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let mid = (gx + ddx, high_y, gz + ddz);
                        if !clear(mid.0, mid.1, mid.2) {
                            continue;
                        }
                        if stand(mid.0, mid.1, mid.2) {
                            edges.entry(b).or_default().push(mid);
                            edges.entry(mid).or_default().push(b);
                        }
                        let far = (gx + 2 * ddx, high_y, gz + 2 * ddz);
                        if stand(far.0, far.1, far.2) {
                            edges.entry(b).or_default().push(far);
                            edges.entry(far).or_default().push(b);
                        }
                    }
                }
            }
        }
    }
    edges
}

fn run_global_bfs(
    dims: GridDims,
    flags: &[u8],
    ladder_edges: Option<&BTreeMap<(i32, i32, i32), Vec<(i32, i32, i32)>>>,
    vis: &mut [u32],
    stamp: u32,
    queue: &mut VecDeque<(i32, i32, i32)>,
) {
    let clear = |x, y, z| dims.in_box(x, y, z) && flags[dims.idx(x, y, z)] & F_CLEAR != 0;
    let stand = |x, y, z| dims.in_box(x, y, z) && flags[dims.idx(x, y, z)] & F_STAND != 0;
    queue.clear();
    let start = (-3, 0, -3);
    if stand(start.0, start.1, start.2) {
        vis[dims.idx(start.0, start.1, start.2)] = stamp;
        queue.push_back(start);
    }
    while let Some((x, y, z)) = queue.pop_front() {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, nz) = (x + dx, z + dz);
            for dy in [-1, 0, 1] {
                let ny = y + dy;
                if ny < 0 {
                    continue;
                }
                if dy == 1 && !clear(x, y + 1, z) {
                    continue;
                }
                if dy == -1 && !clear(nx, y, nz) {
                    continue;
                }
                if stand(nx, ny, nz) {
                    let id = dims.idx(nx, ny, nz);
                    if vis[id] != stamp {
                        vis[id] = stamp;
                        queue.push_back((nx, ny, nz));
                    }
                }
            }
        }
        if let Some(edges) = ladder_edges
            && let Some(nbrs) = edges.get(&(x, y, z))
        {
            for &(nx, ny, nz) in nbrs {
                let id = dims.idx(nx, ny, nz);
                if vis[id] != stamp {
                    vis[id] = stamp;
                    queue.push_back((nx, ny, nz));
                }
            }
        }
    }
}

fn check_level_rooms(
    ctx: &VariantCtx<'_>,
    dims: GridDims,
    level: (i32, &str, bool),
    scratch: &BfsScratch,
    gens: (u32, u32),
    errors: &mut ErrorBag,
) -> usize {
    let (level_y, label, must_reach_zombie) = level;
    let (p_gen, z_gen) = gens;
    let var = ctx.var;
    let mut flat_cells = BTreeSet::new();
    for lz in 1..(var.out_d - 1) {
        for lx in 1..(var.out_w - 1) {
            let all_flat = [(lx, lz), (lx + 1, lz), (lx, lz + 1), (lx + 1, lz + 1)].iter().all(|&(cx, cz)| {
                cx > 0
                    && cx < var.out_w - 1
                    && cz > 0
                    && cz < var.out_d - 1
                    && (scratch.flags[dims.idx(cx, level_y - 1, cz)] & F_SOLID != 0)
                    && (scratch.flags[dims.idx(cx, level_y, cz)] & F_LADDER == 0)
            });
            if all_flat && dims.in_box(lx, level_y, lz) && (scratch.flags[dims.idx(lx, level_y, lz)] & F_CLEAR != 0) {
                flat_cells.insert((lx, lz));
            }
        }
    }

    if flat_cells.is_empty() {
        errors.push(ctx.err(
            "C08",
            label,
            "level has no interior standing room (no 2x2x4 clear space over solid floor)",
        ));
        return 0;
    }

    let mut checked = 0_usize;
    let mut seen = BTreeSet::new();
    for &seed in &flat_cells {
        if !seen.insert(seed) {
            continue;
        }
        let mut comp = vec![seed];
        let mut q = VecDeque::from([seed]);
        while let Some((cx, cz)) = q.pop_front() {
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let np = (cx + dx, cz + dz);
                if flat_cells.contains(&np) && seen.insert(np) {
                    comp.push(np);
                    q.push_back(np);
                }
            }
        }
        checked += 1;
        let p_ok = comp
            .iter()
            .any(|&(cx, cz)| dims.in_grid(cx, level_y, cz) && scratch.player_vis[dims.idx(cx, level_y, cz)] == p_gen);
        if !p_ok {
            errors.push(ctx.err(
                "C08",
                format!("{label} room({},{level_y},{})", seed.0, seed.1),
                format!(
                    "interior room ({} cells) has no two-way path from outside (open door leaves solid)",
                    comp.len()
                ),
            ));
        }
        let z_ok = comp
            .iter()
            .any(|&(cx, cz)| dims.in_grid(cx, level_y, cz) && scratch.zombie_vis[dims.idx(cx, level_y, cz)] == z_gen);
        if must_reach_zombie && !z_ok {
            errors.push(ctx.err(
                "C08",
                format!("{label} room({},{level_y},{})", seed.0, seed.1),
                "ground/stair room unreachable without ladders (blocks zombie horde)",
            ));
        }
    }
    checked
}

fn box_in_zone(set: &BTreeSet<(i32, i32)>, x: i32, z: i32) -> bool {
    [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)].iter().all(|p| set.contains(p))
}

fn corridor_bfs_reaches(
    dims: GridDims,
    y_range: (i32, i32),
    corridor: &BTreeSet<(i32, i32)>,
    low_anchors: &[(i32, i32, i32)],
    high_anchors: &BTreeSet<(i32, i32, i32)>,
    scratch: &mut BfsScratch,
) -> bool {
    let (low_y, high_y) = y_range;
    let stand = |flags: &[u8], x: i32, y: i32, z: i32| -> bool {
        dims.in_box(x, y, z) && flags[dims.idx(x, y, z)] & F_STAND != 0
    };
    let clear = |flags: &[u8], x: i32, y: i32, z: i32| -> bool {
        dims.in_box(x, y, z) && flags[dims.idx(x, y, z)] & F_CLEAR != 0
    };
    let s_gen = scratch.next_stair_gen();
    scratch.queue.clear();
    for &a in low_anchors {
        scratch.stair_vis[dims.idx(a.0, a.1, a.2)] = s_gen;
        scratch.queue.push_back(a);
    }
    while let Some((x, y, z)) = scratch.queue.pop_front() {
        if high_anchors.contains(&(x, y, z)) {
            return true;
        }
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, nz) = (x + dx, z + dz);
            if !box_in_zone(corridor, nx, nz) {
                continue;
            }
            for dy in [-1, 0, 1] {
                let ny = y + dy;
                if ny < low_y || ny > high_y {
                    continue;
                }
                if dy == 1 && !clear(&scratch.flags, x, y + 1, z) {
                    continue;
                }
                if dy == -1 && !clear(&scratch.flags, nx, y, nz) {
                    continue;
                }
                if stand(&scratch.flags, nx, ny, nz) {
                    let id = dims.idx(nx, ny, nz);
                    if scratch.stair_vis[id] != s_gen {
                        scratch.stair_vis[id] = s_gen;
                        scratch.queue.push_back((nx, ny, nz));
                    }
                }
            }
        }
    }
    false
}

/// Verifies continuous bidirectional `2×2×4` traversal strictly inside one stair flight's own
/// corridor (`approach ∪ lower_landing ∪ steps ∪ upper_landing_a ∪ upper_landing_b`), with open
/// door leaves solid and without ladders, so an alternate working stair cannot mask a broken flight.
fn check_stair_flight_continuous(
    ctx: &VariantCtx<'_>,
    st: &StairFlight,
    dims: GridDims,
    z_gen: u32,
    scratch: &mut BfsScratch,
    errors: &mut ErrorBag,
) {
    let h = ctx.var.storey_height;
    let low_y = st.storey * h;
    let high_y = (st.storey + 1) * h;

    let low_zone: BTreeSet<(i32, i32)> = st.approach.iter().chain(st.lower_landing.iter()).copied().collect();
    let high_zone: BTreeSet<(i32, i32)> = st.upper_landing_a.iter().chain(st.upper_landing_b.iter()).copied().collect();
    let mut corridor: BTreeSet<(i32, i32)> = low_zone.union(&high_zone).copied().collect();
    for &(sx, sz, _) in &st.steps {
        corridor.insert((sx, sz));
    }

    let stand = |x: i32, y: i32, z: i32| dims.in_box(x, y, z) && scratch.flags[dims.idx(x, y, z)] & F_STAND != 0;
    let low_anchors: Vec<(i32, i32, i32)> = low_zone
        .iter()
        .filter(|&&(x, z)| {
            box_in_zone(&low_zone, x, z) && stand(x, low_y, z) && scratch.zombie_vis[dims.idx(x, low_y, z)] == z_gen
        })
        .map(|&(x, z)| (x, low_y, z))
        .collect();
    let high_anchors: BTreeSet<(i32, i32, i32)> = high_zone
        .iter()
        .filter(|&&(x, z)| {
            box_in_zone(&high_zone, x, z) && stand(x, high_y, z) && scratch.zombie_vis[dims.idx(x, high_y, z)] == z_gen
        })
        .map(|&(x, z)| (x, high_y, z))
        .collect();

    let traversed = !low_anchors.is_empty()
        && !high_anchors.is_empty()
        && corridor_bfs_reaches(dims, (low_y, high_y), &corridor, &low_anchors, &high_anchors, scratch);

    if !traversed {
        let spot_x = st.lower_landing.iter().map(|p| p.0).min().unwrap_or(0);
        let spot_z = st.lower_landing.iter().map(|p| p.1).min().unwrap_or(0);
        errors.push(ctx.err(
            "C08",
            format!("storey {} stair({spot_x},{spot_z})", st.storey),
            format!(
                "continuous stair flight traversal failed (low_anchors={}, high_anchors={}, continuous={traversed})",
                low_anchors.len(),
                high_anchors.len()
            ),
        ));
    }
}

struct Portals<'a> {
    doors: &'a [DoorInstance],
    gates: &'a [GateOpening],
    ladders: &'a [LadderRun],
}

fn check_gate_portals(
    ctx: &VariantCtx<'_>,
    dims: GridDims,
    gates: &[GateOpening],
    scratch: &BfsScratch,
    z_gen: u32,
    errors: &mut ErrorBag,
) {
    let h = ctx.var.storey_height;
    let stand = |x, y, z| dims.in_box(x, y, z) && scratch.flags[dims.idx(x, y, z)] & F_STAND != 0;
    let z_has = |x, y, z| dims.in_grid(x, y, z) && scratch.zombie_vis[dims.idx(x, y, z)] == z_gen;
    let gate_lane_ok =
        |out_p: (i32, i32, i32), mid_o: (i32, i32, i32), mid_i: (i32, i32, i32), in_p: (i32, i32, i32)| {
            stand(out_p.0, out_p.1, out_p.2)
                && stand(mid_o.0, mid_o.1, mid_o.2)
                && stand(mid_i.0, mid_i.1, mid_i.2)
                && stand(in_p.0, in_p.1, in_p.2)
                && z_has(out_p.0, out_p.1, out_p.2)
                && z_has(in_p.0, in_p.1, in_p.2)
        };
    for g in gates {
        let y = g.storey * h;
        let min_x = g.cells.iter().map(|c| c.0).min().unwrap_or(0);
        let max_x = g.cells.iter().map(|c| c.0).max().unwrap_or(0);
        let min_z = g.cells.iter().map(|c| c.1).min().unwrap_or(0);
        let max_z = g.cells.iter().map(|c| c.1).max().unwrap_or(0);
        // Count the 2-voxel interior and exterior clearances symmetrically from the gate wall
        // across all four sides (Pz/Nz/Px/Nx) for every 2-voxel lane along the gate width.
        let ok = match g.inward {
            Dir::Pz => {
                min_x < max_x
                    && (min_x..max_x).all(|bx| {
                        gate_lane_ok((bx, y, min_z - 2), (bx, y, min_z - 1), (bx, y, min_z), (bx, y, min_z + 1))
                    })
            }
            Dir::Nz => {
                min_x < max_x
                    && (min_x..max_x).all(|bx| {
                        gate_lane_ok((bx, y, min_z + 1), (bx, y, min_z), (bx, y, min_z - 1), (bx, y, min_z - 2))
                    })
            }
            Dir::Px => {
                min_z < max_z
                    && (min_z..max_z).all(|bz| {
                        gate_lane_ok((min_x - 2, y, bz), (min_x - 1, y, bz), (min_x, y, bz), (min_x + 1, y, bz))
                    })
            }
            Dir::Nx => {
                min_z < max_z
                    && (min_z..max_z).all(|bz| {
                        gate_lane_ok((min_x + 1, y, bz), (min_x, y, bz), (min_x - 1, y, bz), (min_x - 2, y, bz))
                    })
            }
        };
        if !ok {
            errors.push(ctx.err(
                "C08",
                format!("storey {} gate({min_x},{min_z})", g.storey),
                "isolated gate traversal failed (2-voxel clearance outside and inside wall must stay open)",
            ));
        }
    }
}

fn check_portals(
    ctx: &VariantCtx<'_>,
    dims: GridDims,
    portals: Portals<'_>,
    scratch: &BfsScratch,
    gens: (u32, u32),
    errors: &mut ErrorBag,
) {
    let (p_gen, z_gen) = gens;
    let h = ctx.var.storey_height;
    let stand = |x, y, z| dims.in_box(x, y, z) && scratch.flags[dims.idx(x, y, z)] & F_STAND != 0;
    let p_has = |x, y, z| dims.in_grid(x, y, z) && scratch.player_vis[dims.idx(x, y, z)] == p_gen;

    for d in portals.doors {
        let (ox, oz) = d.open_toward.delta();
        let min_x_d = d.cells[0].0.min(d.cells[1].0);
        let min_z_d = d.cells[0].1.min(d.cells[1].1);
        let side_neg = if ox == 1 {
            (min_x_d - 1, d.base_y, min_z_d)
        } else if ox == -1 {
            (min_x_d, d.base_y, min_z_d)
        } else if oz == 1 {
            (min_x_d, d.base_y, min_z_d - 1)
        } else {
            (min_x_d, d.base_y, min_z_d)
        };
        let a = (side_neg.0 - ox, d.base_y, side_neg.2 - oz);
        let b = (side_neg.0 + ox, d.base_y, side_neg.2 + oz);
        let pass_direct = stand(a.0, a.1, a.2) && stand(side_neg.0, side_neg.1, side_neg.2) && stand(b.0, b.1, b.2);
        let connected = p_has(a.0, a.1, a.2) && p_has(b.0, b.1, b.2);
        if !pass_direct || !connected {
            errors.push(ctx.err(
                "C08",
                format!("{} door({},{})", d.storey_label, d.cells[0].0, d.cells[0].1),
                format!(
                    "isolated door traversal failed (direct={pass_direct}, connected={connected}) with open leaf solid"
                ),
            ));
        }
    }

    check_gate_portals(ctx, dims, portals.gates, scratch, z_gen, errors);

    for lr in portals.ladders {
        let low_y = lr.storey * h;
        let high_y = (lr.storey + 1) * h;
        let union: BTreeSet<(i32, i32)> = lr.cells.iter().chain(lr.hatch.iter()).copied().collect();
        let min_lx = union.iter().map(|p| p.0).min().unwrap_or(0);
        let min_lz = union.iter().map(|p| p.1).min().unwrap_or(0);
        let low_ok = p_has(min_lx, low_y, min_lz);
        let high_ok = p_has(min_lx, high_y, min_lz);
        if !(low_ok && high_ok) {
            errors.push(ctx.err(
                "C08",
                format!("storey {} ladder({min_lx},{min_lz})", lr.storey),
                format!("isolated ladder+hatch traversal failed (low_ok={low_ok}, high_ok={high_ok})"),
            ));
        }
    }
}

pub(super) fn check_reachability(
    ctx: &VariantCtx<'_>,
    doors: &[DoorInstance],
    gates: &[GateOpening],
    stairs: &[StairFlight],
    ladders: &[LadderRun],
    scratch: &mut BfsScratch,
    errors: &mut ErrorBag,
) -> ReachSummary {
    let var = ctx.var;
    let h = var.storey_height;
    let dims = GridDims::new(var.out_w, var.out_d, var.roof_max_y);
    scratch.prepare(dims.total);
    populate_grid(ctx, doors, dims, &mut scratch.flags);

    let ladder_edges = build_ladder_edges(ladders, h, dims, &scratch.flags);
    let p_gen = scratch.next_player_gen();
    run_global_bfs(dims, &scratch.flags, Some(&ladder_edges), &mut scratch.player_vis, p_gen, &mut scratch.queue);
    let z_gen = scratch.next_zombie_gen();
    run_global_bfs(dims, &scratch.flags, None, &mut scratch.zombie_vis, z_gen, &mut scratch.queue);

    let mut rooms_checked = 0_usize;
    for s in 0..var.storeys.len() {
        let storey = i32::try_from(s).unwrap_or(0);
        let has_stair_below = s > 0 && stairs.iter().any(|st| st.storey == storey - 1);
        rooms_checked += check_level_rooms(
            ctx,
            dims,
            (storey * h, &format!("storey {s}"), s == 0 || has_stair_below),
            scratch,
            (p_gen, z_gen),
            errors,
        );
    }
    match &var.roof {
        RoofDef::Pitched { accessible: true, .. } => {
            rooms_checked += check_level_rooms(ctx, dims, (var.top_y, "loft", false), scratch, (p_gen, z_gen), errors);
        }
        RoofDef::Flat { bulkhead: Some(_), .. } => {
            rooms_checked +=
                check_level_rooms(ctx, dims, (var.top_y, "flat_roof", false), scratch, (p_gen, z_gen), errors);
        }
        _ => {}
    }

    check_portals(ctx, dims, Portals { doors, gates, ladders }, scratch, (p_gen, z_gen), errors);
    for st in stairs {
        check_stair_flight_continuous(ctx, st, dims, z_gen, scratch, errors);
    }

    let mut zombie_storeys_reached = BTreeSet::new();
    let mut player_levels_reached = BTreeSet::new();
    for s in 0..=var.num_storeys {
        let y = s * h;
        if y >= dims.max_y {
            continue;
        }
        'scan: for lz in 1..(var.out_d - 1) {
            for lx in 1..(var.out_w - 1) {
                let id = dims.idx(lx, y, lz);
                if scratch.zombie_vis[id] == z_gen {
                    zombie_storeys_reached.insert(s);
                }
                if scratch.player_vis[id] == p_gen {
                    player_levels_reached.insert(s);
                }
                if zombie_storeys_reached.contains(&s) && player_levels_reached.contains(&s) {
                    break 'scan;
                }
            }
        }
    }

    ReachSummary { rooms_checked, zombie_storeys_reached, player_levels_reached }
}
