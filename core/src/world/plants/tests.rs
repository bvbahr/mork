//! Tests for plant placement (`rule.rs.txt`, `DESIGN.md` §2 & §8) and `PlantRemovalStore`
//! (`DESIGN-obstacles.md` §4, H8).
#![allow(clippy::float_arithmetic, clippy::cast_precision_loss)]

use std::collections::BTreeSet;
use std::hint::black_box;

use mork_test_support::{thread_allocations, thread_live_bytes};

use super::*;
use crate::content::SharedContent;
use crate::world::coords::{ColumnPos, MAX_CHUNK_XZ};
use crate::world::hash::{OFFSET_BASIS, fnv1a_step};
use crate::world::map::{Builder, List, Map, NODE, Q, SQUARE, Square, square_of};

const CELLS_PER_SQUARE: i64 = SQUARE / CELL;
const NODES_SIDE: usize = (SQUARE / NODE + 1) as usize;
const FACETS_A_HECTARE: f64 = 5_000.0;
const CELLS_A_HECTARE: f64 = 625.0;
/// The squared rise over `NODE * Q = 1024` at 50 degrees (`93_080 * 16`): a 2 m cell is steeper than one walks, as
/// content has it, when the steeper of its two triangles exceeds this.
const BARE_ROCK_MAX_SQ: i64 = 93_080 * 16;
const COUNTRY_NAMES: [&str; 5] = ["crags", "farmland", "gullies", "mountains", "hills"];
const SEEDS_A: [u64; 8] = [1_618_033_988_749, 5, 6, 7, 8, 9, 10, 11];
const SEEDS_B: [u64; 8] = [101, 102, 103, 104, 105, 106, 107, 108];
const SEEDS_C: [u64; 8] = [201, 202, 203, 204, 205, 206, 207, 208];
const REGIONS: [[i64; 2]; 2] = [[3, 3], [-6, -6]];
/// Conservative 64 m interior inclusion bound on a 4 m cell grid: any point in cell `(rx, rz)` is
/// at most `2 * sqrt(2)` m from its centre, and an outside cell covers `±2` m around its centre, so
/// centre-to-centre EDT `>= 16 + sqrt(2)` cells guarantees every spot in the cell is strictly
/// `>= 64 m` from the half-share boundary (fixing `round-3-check.md` finding 2).
const INTERIOR_64M_CELLS: f64 = 16.0 + std::f64::consts::SQRT_2;

fn new_ground_map_and_rules() -> (Map, PlantRules) {
    let shared = SharedContent::load(&mork_test_support::content::compiled("new-ground"))
        .expect("new-ground content pack loads");
    let map = shared.map().expect("new-ground has a map").clone();
    let rules = shared.plants().expect("new-ground resolves plants");
    (map, rules)
}

#[test]
#[allow(clippy::too_many_lines)]
fn removal_store_enforces_independent_pools_and_zero_alloc_capture() {
    // Non-faceted capacity (0, 0) allocates zero heap bytes.
    assert_eq!(PlantRemovalStore::bytes(0, 0), 0);
    let before = thread_live_bytes();
    let empty = PlantRemovalStore::new(0, 0);
    assert_eq!(thread_live_bytes() - before, 0);
    assert_eq!(empty.mask(ColumnPos::new(0, 0)), 0);
    assert_eq!(empty.version(ColumnPos::new(0, 0)), 0);
    assert!(!empty.can_remove(ColumnPos::new(0, 0), Pool::DigReserve));
    drop(empty);

    // Preallocated store matches declared bytes() exactly.
    let (dig_cap, fell_cap) = (4, 3);
    let before = thread_live_bytes();
    let mut store = PlantRemovalStore::new(dig_cap, fell_cap);
    assert_eq!(
        usize::try_from(thread_live_bytes() - before).expect("live"),
        PlantRemovalStore::bytes(dig_cap, fell_cap)
    );

    // Fill FellingPool completely; new felling column is refused, while DigReserve still succeeds.
    for i in 0..fell_cap as i32 {
        let col = ColumnPos::new(i, 0);
        assert!(store.can_remove(col, Pool::FellingPool));
        let ev = store.remove(PlantId::new(col, 0), Pool::FellingPool).expect("fits").expect("changed");
        assert_eq!((ev.version, ev.mask), (1, 0b0001));
    }
    assert_eq!((store.dig_used(), store.fell_used()), (0, fell_cap));
    let extra_fell = ColumnPos::new(99, 0);
    assert!(!store.can_remove(extra_fell, Pool::FellingPool));
    assert_eq!(store.remove(PlantId::new(extra_fell, 1), Pool::FellingPool), Err(PlantRemovalError::StoreFull));

    // DigReserve remains available even when FellingPool is completely full (H8).
    let dig_col = ColumnPos::new(-5, 12);
    assert!(store.can_remove(dig_col, Pool::DigReserve));
    let ev = store.remove(PlantId::new(dig_col, 2), Pool::DigReserve).expect("dig reserve open").expect("changed");
    assert_eq!((ev.version, ev.mask), (1, 0b0100));
    assert_eq!((store.dig_used(), store.fell_used()), (1, fell_cap));

    // Updating an already-tracked column consumes no extra slot and preserves original pool provenance.
    assert!(store.can_remove(ColumnPos::new(0, 0), Pool::FellingPool));
    let ev2 =
        store.remove(PlantId::new(ColumnPos::new(0, 0), 3), Pool::DigReserve).expect("same col").expect("changed");
    assert_eq!((ev2.version, ev2.mask), (2, 0b1001));
    assert_eq!((store.dig_used(), store.fell_used()), (1, fell_cap));
    assert_eq!(store.entry(ColumnPos::new(0, 0)).expect("entry").pool, Pool::FellingPool);

    // Idempotent repeat returns Ok(None) without bumping version.
    assert_eq!(store.remove(PlantId::new(ColumnPos::new(0, 0), 3), Pool::FellingPool), Ok(None));
    assert_eq!(store.version(ColumnPos::new(0, 0)), 2);

    // Invalid cell / out-of-world column refused.
    assert_eq!(
        store.remove(PlantId::new(ColumnPos::new(0, 0), 4), Pool::DigReserve),
        Err(PlantRemovalError::InvalidCell)
    );
    assert_eq!(
        store.remove(PlantId::new(ColumnPos::new((MAX_CHUNK_XZ + 1) as i32, 0), 0), Pool::DigReserve),
        Err(PlantRemovalError::OutOfWorld)
    );

    // Zero-allocation capture into preallocated Image mirror slice (D-PSG42SGCEEZ762OS).
    let mut mirror = vec![SavedPlantRemoval::EMPTY; dig_cap + fell_cap].into_boxed_slice();
    let allocs = thread_allocations();
    let first = store.capture(&mut mirror);
    let second = store.capture(&mut mirror);
    assert_eq!(thread_allocations(), allocs, "capture() must perform zero heap allocations");
    assert_eq!((first.used, first.refreshed), (fell_cap + 1, fell_cap + 1));
    assert_eq!((second.used, second.refreshed), (fell_cap + 1, 0));

    // Restore checks every malformed invariant and per-pool bound independently.
    let mut restored = PlantRemovalStore::new(1, 1);
    assert_eq!(
        restored.restore(SavedPlantRemoval {
            column: ColumnPos::new((MAX_CHUNK_XZ + 1) as i32, 0),
            version: 1,
            mask: 1,
            pool: Pool::DigReserve,
        }),
        Err(PlantRestoreError::InvalidPosition)
    );
    assert_eq!(
        restored.restore(SavedPlantRemoval {
            column: ColumnPos::new(1, 1),
            version: 1,
            mask: 0,
            pool: Pool::DigReserve
        }),
        Err(PlantRestoreError::InvalidMask)
    );
    assert_eq!(
        restored.restore(SavedPlantRemoval {
            column: ColumnPos::new(1, 1),
            version: 1,
            mask: 0x10,
            pool: Pool::DigReserve,
        }),
        Err(PlantRestoreError::InvalidMask)
    );
    for (version, mask) in [(0_u32, 1_u8), (2, 1), (1, 0b11), (u32::MAX, 1)] {
        assert_eq!(
            restored.restore(SavedPlantRemoval { column: ColumnPos::new(1, 1), version, mask, pool: Pool::DigReserve }),
            Err(PlantRestoreError::InvalidVersion),
            "version {version} must match mask {mask:#06b} popcount"
        );
    }
    restored
        .restore(SavedPlantRemoval { column: ColumnPos::new(1, 1), version: 1, mask: 1, pool: Pool::DigReserve })
        .expect("dig slot 0");
    assert_eq!(
        restored.restore(SavedPlantRemoval {
            column: ColumnPos::new(1, 1),
            version: 1,
            mask: 2,
            pool: Pool::FellingPool
        }),
        Err(PlantRestoreError::DuplicatePosition)
    );
    assert_eq!(
        restored.restore(SavedPlantRemoval {
            column: ColumnPos::new(2, 2),
            version: 1,
            mask: 1,
            pool: Pool::DigReserve
        }),
        Err(PlantRestoreError::DigPoolFull)
    );
    restored
        .restore(SavedPlantRemoval { column: ColumnPos::new(2, 2), version: 1, mask: 1, pool: Pool::FellingPool })
        .expect("felling slot 0");
    assert_eq!(
        restored.restore(SavedPlantRemoval {
            column: ColumnPos::new(3, 3),
            version: 1,
            mask: 1,
            pool: Pool::FellingPool
        }),
        Err(PlantRestoreError::FellingPoolFull)
    );
    // Packed bit validation.
    assert_eq!(Pool::from_packed(0x00), None);
    assert_eq!(Pool::from_packed(0x10), None);
    assert_eq!(Pool::from_packed(0x21), None);
    assert_eq!(Pool::from_packed(0x81), None);
    assert_eq!(Pool::from_packed(0x0f), Some((0x0f, Pool::DigReserve)));
    assert_eq!(Pool::from_packed(0x1f), Some((0x0f, Pool::FellingPool)));
}

fn build_square(map: &Map, seed: u64, square: Square) -> Box<crate::world::ground::BuiltSquare> {
    let mut list = Box::new(List::new());
    let mut builder = Box::new(Builder::new());
    let past = builder.build_with_past(map, seed, square, &mut list);
    let (buildings, doors, _) = crate::world::ground::build_buildings_with_stats(map, seed, &list, square);
    Box::new(crate::world::ground::BuiltSquare { list: *list, past, buildings, doors })
}

fn hash_plant(mut h: u64, p: Plant) -> u64 {
    for word in [p.at[0], p.at[1], p.height, p.steep] {
        for b in word.to_le_bytes() {
            h = fnv1a_step(h, b);
        }
    }
    h = fnv1a_step(h, p.kind);
    h = fnv1a_step(h, u8::from(p.large));
    for b in p.look.to_le_bytes() {
        h = fnv1a_step(h, b);
    }
    h
}

#[test]
fn column_plants_matches_cell_by_cell_respects_masks_allocates_nothing_and_is_hash_pinned() {
    let (map, rules) = new_ground_map_and_rules();
    let seed = SEEDS_A[0];
    let square = [3, 3];
    let built = build_square(&map, seed, square);

    let cols_per_sq = (SQUARE / 16) as i32;
    let base_col_x = (square[0] as i32) * cols_per_sq;
    let base_col_z = (square[1] as i32) * cols_per_sq;

    let mut hash = OFFSET_BASIS;
    let mut count = 0usize;
    let mut checked_mask = false;
    let allocs = thread_allocations();
    for cz in 0..cols_per_sq {
        for cx in 0..cols_per_sq {
            let col = ColumnPos::new(base_col_x + cx, base_col_z + cz);
            let cp = ColumnPlants::of(&map, &rules, built.view(), seed, col, 0);
            for cell_idx in 0..CELLS_PER_COLUMN {
                let id = PlantId::new(col, cell_idx as u8);
                let single = plant_at_cell(&map, &rules, built.view(), seed, id.world_cell());
                assert_eq!(cp.plants[cell_idx], single, "mismatch at {id:?}");
                if let Some(p) = cp.plants[cell_idx] {
                    count += 1;
                    hash = hash_plant(hash, p);
                    let sv = p.support_voxel();
                    assert_eq!(sv.x.div_euclid(16), col.x, "support_voxel.x outside column {col:?}");
                    assert_eq!(sv.z.div_euclid(16), col.z, "support_voxel.z outside column {col:?}");
                    assert_eq!(sv.y, (p.height - 1).div_euclid(Q) as i32);
                }
            }
            if !checked_mask && cp.count() >= 2 {
                for mask in 1..=15u8 {
                    let masked = ColumnPlants::of(&map, &rules, built.view(), seed, col, mask);
                    for bit in 0..CELLS_PER_COLUMN {
                        let expected = if (mask & (1u8 << bit)) != 0 { None } else { cp.plants[bit] };
                        assert_eq!(masked.plants[bit], expected);
                    }
                }
                checked_mask = true;
            }
        }
    }
    assert_eq!(thread_allocations(), allocs, "ColumnPlants::of must not allocate");
    assert!(checked_mask);
    // Pinned contract across builds and platforms (`rule.rs.txt`, seed 1618033988749, square [3, 3]).
    assert_eq!((count, hash), (4012, 14_329_202_441_231_293_032));
}

// --- Shared §8 measurement helpers (exact EDT, conservative 64 m interior, seams, hiding) ---

fn edt_1d(f: &[f64], out: &mut [f64], v: &mut [usize], z: &mut [f64]) {
    let n = f.len();
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    for q in 1..n {
        let mut s;
        loop {
            let r = v[k];
            let qf = q as f64;
            let rf = r as f64;
            s = ((f[q] + qf * qf) - (f[r] + rf * rf)) / (2.0 * (qf - rf));
            if s > z[k] || k == 0 {
                break;
            }
            k -= 1;
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }
    k = 0;
    for (q, slot) in out.iter_mut().enumerate().take(n) {
        let qf = q as f64;
        while z[k + 1] < qf {
            k += 1;
        }
        let d = qf - v[k] as f64;
        *slot = d * d + f[v[k]];
    }
}

/// Exact 2D Euclidean distance (in cells) from each cell to the nearest cell where `inside` is false.
fn edt_2d(side: usize, inside: &[bool]) -> Vec<f64> {
    const INF: f64 = 1e12;
    let mut g = vec![0.0f64; side * side];
    let mut col_in = vec![0.0f64; side];
    let mut col_out = vec![0.0f64; side];
    let mut v = vec![0usize; side];
    let mut z = vec![0.0f64; side + 1];
    for x in 0..side {
        for y in 0..side {
            col_in[y] = if inside[y * side + x] { INF } else { 0.0 };
        }
        edt_1d(&col_in, &mut col_out, &mut v, &mut z);
        for y in 0..side {
            g[y * side + x] = col_out[y];
        }
    }
    let mut out = vec![0.0f64; side * side];
    for y in 0..side {
        let row = &g[y * side..(y + 1) * side];
        edt_1d(row, &mut out[y * side..(y + 1) * side], &mut v, &mut z);
    }
    for d in &mut out {
        *d = d.sqrt();
    }
    out
}

struct BuiltSquare {
    seed: u64,
    square: Square,
    built: Box<crate::world::ground::BuiltSquare>,
    nodes: Vec<i64>,
}

impl BuiltSquare {
    fn new(map: &Map, seed: u64, square: Square) -> Self {
        Self { seed, square, built: build_square(map, seed, square), nodes: Vec::new() }
    }

    /// With the ground at every node of the square, which takes longer to fetch than the square to build.
    fn with_nodes(mut self, map: &Map) -> Self {
        let Self { seed, square, ref built, .. } = self;
        let mut nodes = vec![0i64; NODES_SIDE * NODES_SIDE];
        let vx0 = square[0] * SQUARE;
        let vz0 = square[1] * SQUARE;
        for lz in 0..NODES_SIDE {
            let vz = vz0 + lz as i64 * NODE;
            for lx in 0..NODES_SIDE {
                let vx = vx0 + lx as i64 * NODE;
                nodes[lz * NODES_SIDE + lx] = built.list.foot(map, seed, vx, vz).ground;
            }
        }
        self.nodes = nodes;
        self
    }

    #[inline]
    fn node_ground(&self, nx: i64, nz: i64) -> i64 {
        let lx = ((nx - self.square[0] * SQUARE) / NODE) as usize;
        let lz = ((nz - self.square[1] * SQUARE) / NODE) as usize;
        self.nodes[lz * NODES_SIDE + lx]
    }

    /// True if the 2 m cell containing voxel `(vx, vz)` is painted bare rock (`CellSlope::Rock`,
    /// steeper than 50° on either of its two triangles).
    #[inline]
    fn cell_is_bare_rock(&self, at: [i64; 2]) -> bool {
        let nx = at[0].div_euclid(NODE * Q) * NODE;
        let nz = at[1].div_euclid(NODE * Q) * NODE;
        let g00 = self.node_ground(nx, nz);
        let g10 = self.node_ground(nx + NODE, nz);
        let g01 = self.node_ground(nx, nz + NODE);
        let g11 = self.node_ground(nx + NODE, nz + NODE);
        let sq = |east: i64, south: i64| east * east + south * south;
        let max_sq = sq(g10 - g00, g11 - g10).max(sq(g11 - g01, g01 - g00));
        max_sq > BARE_ROCK_MAX_SQ
    }
}

/// Verifies seams at `PLOT_MARGIN = 12` over a `grid_side × grid_side` block of squares:
/// - genuine cross-square plant pairs (min 2.0 m small, 4.0 m large)
/// - cross-square wall clearance & adjoining-list `yields_spot`
/// - deduplicated unique border-strip cells (`2,032`/square) matching forward vs reverse & `ColumnPlants::of` vs `plant_at_cell`.
#[derive(Default)]
struct SeamCounts {
    cross_pairs: u64,
    too_close: u64,
    min_small_q: i64,
    min_large_q: i64,
    seam_plants: u64,
    cross_wall_checks: u64,
    min_wall_clear_q: i64,
    wall_violations: u64,
    adj_list_violations: u64,
    unique_border_cells: u64,
    border_comparisons: u64,
    order_or_col_diffs: u64,
}

#[allow(clippy::too_many_lines)]
fn check_seams(map: &Map, rules: &PlantRules, squares: &[BuiltSquare], grid_side: usize, out: &mut SeamCounts) {
    if out.min_small_q == 0 {
        out.min_small_q = i64::MAX;
        out.min_large_q = i64::MAX;
        out.min_wall_clear_q = i64::MAX;
    }
    let idx = |gx: usize, gz: usize| gz * grid_side + gx;
    let seed = squares[0].seed;

    // 1. Border-strip deduplicated cell check: 2 cells deep along all 4 sides of each square.
    for sq in squares {
        let mut unique = BTreeSet::new();
        let mut border_cols = Vec::new();
        let cols_side = (SQUARE / 16) as i32;
        let c0x = (sq.square[0] as i32) * cols_side;
        let c0z = (sq.square[1] as i32) * cols_side;
        for i in 0..cols_side {
            border_cols.push(ColumnPos::new(c0x + i, c0z));
            border_cols.push(ColumnPos::new(c0x + i, c0z + cols_side - 1));
            border_cols.push(ColumnPos::new(c0x, c0z + i));
            border_cols.push(ColumnPos::new(c0x + cols_side - 1, c0z + i));
        }
        // Forward order via ColumnPlants::of vs single-cell plant_at_cell.
        let mut fwd = Vec::with_capacity(border_cols.len());
        for &col in &border_cols {
            let cp = ColumnPlants::of(map, rules, sq.built.view(), seed, col, 0);
            for cell_idx in 0..CELLS_PER_COLUMN {
                let cell = PlantId::new(col, cell_idx as u8).world_cell();
                let single = plant_at_cell(map, rules, sq.built.view(), seed, cell);
                out.border_comparisons += 1;
                if unique.insert(cell) {
                    out.unique_border_cells += 1;
                }
                if cp.plants[cell_idx] != single {
                    out.order_or_col_diffs += 1;
                }
            }
            fwd.push(cp);
        }
        // Reverse order check.
        for (i, &col) in border_cols.iter().enumerate().rev() {
            let cp = ColumnPlants::of(map, rules, sq.built.view(), seed, col, 0);
            if cp != fwd[i] {
                out.order_or_col_diffs += 1;
            }
        }
    }

    // 2. Internal square seams: cross-square near plant pairs + adjoining list/wall clearance.
    let check_pair = |a: &BuiltSquare, b: &BuiltSquare, vertical: bool, out: &mut SeamCounts| {
        let a_low = a.square.map(|n| n * CELLS_PER_SQUARE);
        let b_low = b.square.map(|n| n * CELLS_PER_SQUARE);
        // Plants within 4 cells (16 m) of the shared seam in `a` and `b`.
        let mut edge_a = Vec::new();
        let mut edge_b = Vec::new();
        for along in 0..CELLS_PER_SQUARE {
            for depth in 0..4_i64 {
                let ca = if vertical {
                    [a_low[0] + CELLS_PER_SQUARE - 1 - depth, a_low[1] + along]
                } else {
                    [a_low[0] + along, a_low[1] + CELLS_PER_SQUARE - 1 - depth]
                };
                if let Some(p) = plant_at_cell(map, rules, a.built.view(), seed, ca) {
                    edge_a.push((ca, p));
                }
                let cb =
                    if vertical { [b_low[0] + depth, b_low[1] + along] } else { [b_low[0] + along, b_low[1] + depth] };
                if let Some(p) = plant_at_cell(map, rules, b.built.view(), seed, cb) {
                    edge_b.push((cb, p));
                }
            }
        }
        // Check cross-square plant pairs (cells adjacent across the seam, depth == 0).
        for &(ca, pa) in &edge_a {
            let is_border_a = if vertical {
                ca[0] == a_low[0] + CELLS_PER_SQUARE - 1
            } else {
                ca[1] == a_low[1] + CELLS_PER_SQUARE - 1
            };
            if !is_border_a {
                continue;
            }
            for &(cb, pb) in &edge_b {
                if (ca[0] - cb[0]).abs() <= 1 && (ca[1] - cb[1]).abs() <= 1 {
                    out.cross_pairs += 1;
                    let dx = pa.at[0] - pb.at[0];
                    let dz = pa.at[1] - pb.at[1];
                    let d = (dx * dx + dz * dz).isqrt();
                    let min_req = if pa.large || pb.large { 8 * Q } else { 4 * Q };
                    if pa.large || pb.large {
                        out.min_large_q = out.min_large_q.min(d);
                    } else {
                        out.min_small_q = out.min_small_q.min(d);
                    }
                    if d < min_req {
                        out.too_close += 1;
                    }
                }
            }
        }
        // Check adjoining square's list (`yields_spot`) and cross-square lone building walls for all seam plants.
        for (plants, other) in [(&edge_a, b), (&edge_b, a)] {
            let other_lones: Vec<_> = other.built.list.lone_buildings(map, seed).collect();
            for &(_, p) in plants {
                out.seam_plants += 1;
                let keep = (CLEAR_OF_BUILT + if p.large { LARGE_RADIUS } else { SMALL_RADIUS }) * Q;
                if other.built.list.yields_spot(map, seed, p.at, keep, MOUTH * Q) {
                    out.adj_list_violations += 1;
                }
                for lone in &other_lones {
                    let fp = map.buildings.pick_variant_footprint(lone.plan_idx, lone.variant_seed);
                    let sides = [i64::from(fp.out_w), i64::from(fp.out_d)];
                    let [bx, bz] = [0, 1].map(|i| {
                        let low = lone.at[i] * Q;
                        (low - p.at[i]).max(p.at[i] - (low + sides[i] * Q)).max(0)
                    });
                    let dist = (bx * bx + bz * bz).isqrt();
                    if dist < 64 * Q {
                        out.cross_wall_checks += 1;
                        out.min_wall_clear_q = out.min_wall_clear_q.min(dist);
                        if dist < keep {
                            out.wall_violations += 1;
                        }
                    }
                }
            }
        }
    };

    for gz in 0..grid_side {
        for gx in 0..grid_side {
            if gx + 1 < grid_side {
                check_pair(&squares[idx(gx, gz)], &squares[idx(gx + 1, gz)], true, out);
            }
            if gz + 1 < grid_side {
                check_pair(&squares[idx(gx, gz)], &squares[idx(gx, gz + 1)], false, out);
            }
        }
    }
}

struct RegionData {
    /// Conservative EDT in cells inside each country's half-share contour (`shares[c] * 2 >= whole`).
    dist_half: [Vec<f64>; 5],
    /// Signed distance in metres across crags/hills border (pure: no 3rd country within 48 m).
    ch_signed_pure: Vec<f64>,
    /// Signed distance in metres across ALL crags/hills borders (3rd countries NOT excluded).
    ch_signed_all: Vec<f64>,
}

#[derive(Default)]
struct BorderStats {
    /// 8 m strips from -32 m (hills) to +32 m (crags), ALL ground >= 25° (INCLUDING >= 50°).
    pure_facets: [u64; 8],
    pure_lrock: [u64; 8],
    all_facets: [u64; 8],
    all_lrock: [u64; 8],
}

impl BorderStats {
    fn summary(&self, pure: bool) -> ([f64; 8], f64, f64, f64, usize) {
        let (facets, rocks) =
            if pure { (&self.pure_facets, &self.pure_lrock) } else { (&self.all_facets, &self.all_lrock) };
        let mut rates = [0.0; 8];
        for i in 0..8 {
            rates[i] = rocks[i] as f64 / (facets[i].max(1) as f64 / FACETS_A_HECTARE);
        }
        let diff = rates[7] - rates[0];
        let mut max_step = 0.0f64;
        let mut max_at = 0usize;
        for i in 0..7 {
            let step = (rates[i + 1] - rates[i]).abs();
            if step > max_step {
                max_step = step;
                max_at = i;
            }
        }
        let pct = 100.0 * max_step / diff.max(0.01);
        (rates, diff, max_step, pct, max_at)
    }
}

/// The `grid_side × grid_side` block of squares from `origin` on.
fn build_squares(map: &Map, seed: u64, origin: [i64; 2], grid_side: i64) -> Vec<BuiltSquare> {
    (0..grid_side)
        .flat_map(|dz| (0..grid_side).map(move |dx| [origin[0] + dx, origin[1] + dz]))
        .map(|square| BuiltSquare::new(map, seed, square))
        .collect()
}

/// How far each cell of a region lies from its countries' borders. With its squares, whose nodes are fetched, `border`
/// gets the steep facets beside them counted too.
fn build_region(
    map: &Map,
    seed: u64,
    origin: [i64; 2],
    grid_side: usize,
    halo_cells: usize,
    border: Option<(&[BuiltSquare], &mut BorderStats)>,
) -> RegionData {
    let side = grid_side * CELLS_PER_SQUARE as usize;
    let pside = side + 2 * halo_cells;
    let low_cell = origin.map(|n| n * CELLS_PER_SQUARE);

    let mut half_masks = vec![vec![false; pside * pside]; 5];
    let mut not_crag = vec![false; pside * pside];
    let mut not_hill = vec![false; pside * pside];
    let mut not_other = vec![false; pside * pside];
    for py in 0..pside {
        let cz = low_cell[1] + py as i64 - halo_cells as i64;
        let vz = cz * CELL + CELL / 2;
        for px in 0..pside {
            let cx = low_cell[0] + px as i64 - halo_cells as i64;
            let vx = cx * CELL + CELL / 2;
            let (sh, wh, n0) = map.shares(seed, vx, vz);
            let idx = py * pside + px;
            for c in 0..5 {
                half_masks[c][idx] = sh[c] * 2 >= wh;
            }
            not_crag[idx] = n0 != 0;
            not_hill[idx] = n0 != 4;
            not_other[idx] = n0 == 0 || n0 == 4;
        }
    }
    let dist_pad: Vec<Vec<f64>> = (0..5).map(|c| edt_2d(pside, &half_masks[c])).collect();
    let edt_to_crag = edt_2d(pside, &not_crag);
    let edt_to_hill = edt_2d(pside, &not_hill);
    let edt_to_other = edt_2d(pside, &not_other);

    let mut dist_half: [Vec<f64>; 5] = std::array::from_fn(|_| vec![0.0; side * side]);
    let mut ch_signed_pure = vec![f64::NAN; side * side];
    let mut ch_signed_all = vec![f64::NAN; side * side];
    for rz in 0..side {
        for rx in 0..side {
            let pidx = (rz + halo_cells) * pside + (rx + halo_cells);
            let ridx = rz * side + rx;
            for c in 0..5 {
                dist_half[c][ridx] = dist_pad[c][pidx];
            }
            // Count only cells whose nearest other country is hills (for crags) or crags (for
            // hills), so crags/farmland or hills/gullies borders never pollute the transition.
            let signed = if !not_crag[pidx] && edt_to_hill[pidx] <= 12.0 && edt_to_hill[pidx] < edt_to_other[pidx] {
                Some((edt_to_hill[pidx] - 0.5).max(0.0) * 4.0)
            } else if !not_hill[pidx] && edt_to_crag[pidx] <= 12.0 && edt_to_crag[pidx] < edt_to_other[pidx] {
                Some(-((edt_to_crag[pidx] - 0.5).max(0.0) * 4.0))
            } else {
                None
            };
            if let Some(ds) = signed {
                ch_signed_all[ridx] = ds;
                if edt_to_other[pidx] >= 12.0 {
                    ch_signed_pure[ridx] = ds;
                }
            }
        }
    }

    // Count ALL facets >= 25° (INCLUDING >= 50° where rocks are zero, fixing round-3-check.md).
    let nodes_per_sq = SQUARE / NODE;
    let Some((squares, border)) = border else {
        return RegionData { dist_half, ch_signed_pure, ch_signed_all };
    };
    for sq in squares {
        let sq_origin = sq.square.map(|n| n * SQUARE);
        for nz in 0..nodes_per_sq {
            let vz0 = sq_origin[1] + nz * NODE;
            for nx in 0..nodes_per_sq {
                let vx0 = sq_origin[0] + nx * NODE;
                let a = sq.node_ground(vx0, vz0);
                let b1 = sq.node_ground(vx0 + NODE, vz0);
                let b2 = sq.node_ground(vx0, vz0 + NODE);
                let c_h = sq.node_ground(vx0 + NODE, vz0 + NODE);
                for (fx, fz, b) in [(vx0 + 3, vz0 + 1, b1), (vx0 + 1, vz0 + 3, b2)] {
                    let (u, v) = (b - a, c_h - b);
                    let st = (u * u + v * v).isqrt();
                    if st >= 477 {
                        let rcx = (fx.div_euclid(CELL) - low_cell[0]) as usize;
                        let rcz = (fz.div_euclid(CELL) - low_cell[1]) as usize;
                        let ridx = rcz * side + rcx;
                        for (signed_map, bins) in
                            [(&ch_signed_pure, &mut border.pure_facets), (&ch_signed_all, &mut border.all_facets)]
                        {
                            let ds = signed_map[ridx];
                            if !ds.is_nan() && (-32.0..32.0).contains(&ds) {
                                let bin = ((ds + 32.0) / 8.0).floor() as usize;
                                if bin < 8 {
                                    bins[bin] += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    RegionData { dist_half, ch_signed_pure, ch_signed_all }
}

/// Checks whether a point `(x_m, z_m)` in metres lies inside `country` and inside its wood,
/// using floored voxel coordinates (`(m * 2.0).floor() as i64`) so negative ground matches positive.
fn in_country_wood(map: &Map, rules: &PlantRules, seed: u64, x_m: f64, z_m: f64, country: usize) -> bool {
    let vx = (x_m * 2.0).floor() as i64;
    let vz = (z_m * 2.0).floor() as i64;
    let (shares, whole, nearest) = map.shares(seed, vx, vz);
    if nearest != country {
        return false;
    }
    let edge = shares.iter().zip(&rules.countries).map(|(&s, c)| s * c.grow.edge).sum::<i64>() / whole;
    wood_field(seed, vx, vz) >= edge * Q + 128 * 8
}

/// Exact horizontal ray-vs-cylinder occlusion on level ground for 27 target points (3 across 0.4 m
/// × 9 heights 0.1..1.75 m) from eye height 1.6 m against solid bodies (`PlantKind::radius_mm`, `height_mm`).
fn cylinder_wholly_hidden(
    plants: &[Option<Plant>],
    low_cell: [i64; 2],
    side: i64,
    rules: &PlantRules,
    eye: [f64; 2],
    person: [f64; 2],
) -> Option<bool> {
    let along = [person[0] - eye[0], person[1] - eye[1]];
    let long = along[0].hypot(along[1]);
    let side_dir = [-along[1] / long, along[0] / long];
    let lo_x = ((eye[0].min(person[0]) - 2.5) / 4.0).floor() as i64;
    let hi_x = ((eye[0].max(person[0]) + 2.5) / 4.0).ceil() as i64;
    let lo_z = ((eye[1].min(person[1]) - 2.5) / 4.0).floor() as i64;
    let hi_z = ((eye[1].max(person[1]) + 2.5) / 4.0).ceil() as i64;

    let mut bodies = Vec::new();
    for cz in lo_z..=hi_z {
        for cx in lo_x..=hi_x {
            let dx = cx - low_cell[0];
            let dz = cz - low_cell[1];
            if dx < 0 || dz < 0 || dx >= side || dz >= side {
                continue;
            }
            let Some(p) = plants[(dz * side + dx) as usize] else { continue };
            let k = rules.kind(p.kind);
            let r = f64::from(k.radius_mm) / 1000.0;
            let h = f64::from(k.height_mm) / 1000.0;
            let px = p.at[0] as f64 / 512.0;
            let pz = p.at[1] as f64 / 512.0;
            if (px - eye[0]).hypot(pz - eye[1]) < r + 0.3 || (px - person[0]).hypot(pz - person[1]) < r + 0.3 {
                return None;
            }
            bodies.push((px, pz, r, h));
        }
    }
    if bodies.is_empty() {
        return Some(false);
    }

    let ray_hits = |from: [f64; 3], to: [f64; 3]| -> bool {
        let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let a = d[0] * d[0] + d[2] * d[2];
        if a < 1e-12 {
            return false;
        }
        for &(px, pz, r, h) in &bodies {
            let fx = from[0] - px;
            let fz = from[2] - pz;
            let b = 2.0 * (fx * d[0] + fz * d[2]);
            let c = fx * fx + fz * fz - r * r;
            let disc = b * b - 4.0 * a * c;
            if disc < 0.0 {
                continue;
            }
            let root = disc.sqrt();
            let t0 = ((-b - root) / (2.0 * a)).max(0.0);
            let t1 = ((-b + root) / (2.0 * a)).min(1.0);
            if t0 <= t1 {
                let y0 = from[1] + d[1] * t0;
                let y1 = from[1] + d[1] * t1;
                if y0.min(y1) <= h && y0.max(y1) >= 0.0 {
                    return true;
                }
            }
        }
        false
    };

    let from = [eye[0], 1.6, eye[1]];
    for across in [-0.2, 0.0, 0.2] {
        for step in 0..9 {
            let h = 0.1 + 1.65 * f64::from(step) / 8.0;
            let to = [person[0] + side_dir[0] * across, h, person[1] + side_dir[1] * across];
            if !ray_hits(from, to) {
                return Some(false);
            }
        }
    }
    Some(true)
}

/// Fast Commit-1 proof test run on every `cargo nextest run`: verifies seams at `PLOT_MARGIN = 12`
/// (including negative coordinates), conservative `>= 64 m` border spill against rock-only control
/// + weighted 15% crag spill self-test, and floored hiding endpoint coordinates.
#[test]
fn seams_margin_12_border_spill_self_test_and_floored_endpoints() {
    let (map, rules) = new_ground_map_and_rules();
    let seed = SEEDS_A[0];

    // 1. Seams on both positive [3, 3]..[4, 4] and negative [-2, -2]..[-1, -1] 2x2 blocks.
    let mut seams = SeamCounts::default();
    let [far, start] = [[3, 3], [-2, -2]].map(|origin| build_squares(&map, seed, origin, 2));
    for squares in [&far, &start] {
        check_seams(&map, &rules, squares, 2, &mut seams);
    }
    assert!(seams.cross_pairs >= 200, "too few cross-square pairs: {}", seams.cross_pairs);
    assert_eq!(seams.too_close, 0, "cross-square plants too close");
    assert!(seams.min_small_q >= 4 * Q);
    assert!(seams.min_large_q >= 8 * Q);
    assert_eq!(seams.wall_violations, 0, "cross-square wall clearance violation");
    assert_eq!(seams.adj_list_violations, 0, "adjoining square list yield violation");
    assert_eq!(seams.order_or_col_diffs, 0, "forward/reverse or column/cell mismatch");
    assert_eq!(seams.unique_border_cells, 8 * 2_032, "2032 unique border-strip cells per square");
    assert_eq!(seams.border_comparisons, 8 * 2_048, "2048 border comparisons per square (4 corner cols twice)");

    // 2. Conservative >= 64 m interior hills spill vs rock-only control AND weighted 15% crag spill self-test.
    // Use 2x2 region at [-6, -6] on seed 5 + [3, 3] on seed 7 (both have large hills interior).
    let mut ctrl_rules = rules.clone();
    let hills = rules.countries[4].grow;
    let crags = rules.countries[0].grow;
    for c in &mut ctrl_rules.countries {
        c.grow.rock = hills.rock;
        c.grow.steep = hills.steep;
    }
    // Exact weighted 15% crag spill into hills: (85 * hills + 15 * crags + 50) / 100.
    let mut synth_rules = rules.clone();
    let synth_rock = (85 * hills.rock + 15 * crags.rock + 50) / 100;
    let synth_steep = (85 * hills.steep + 15 * crags.steep + 50) / 100;
    for c in &mut synth_rules.countries {
        c.grow.rock = synth_rock;
        c.grow.steep = synth_steep;
    }

    let (mut h64_cells, mut actual_r, mut ctrl_r, mut synth_r) = (0u64, 0u64, 0u64, 0u64);
    for (origin, squares) in [([3, 3], far), ([-6, -6], build_squares(&map, seed, [-6, -6], 2))] {
        let reg = build_region(&map, seed, origin, 2, 24, None);
        let side = 2 * CELLS_PER_SQUARE as usize;
        let low_cell = origin.map(|n| n * CELLS_PER_SQUARE);
        for sq in &squares {
            let sq_low = sq.square.map(|n| n * CELLS_PER_SQUARE);
            for dz in 0..CELLS_PER_SQUARE {
                for dx in 0..CELLS_PER_SQUARE {
                    let cell = [sq_low[0] + dx, sq_low[1] + dz];
                    let ridx = (cell[1] - low_cell[1]) as usize * side + (cell[0] - low_cell[0]) as usize;
                    if reg.dist_half[4][ridx] < INTERIOR_64M_CELLS {
                        continue;
                    }
                    h64_cells += 1;
                    let is_rock = |p: Option<Plant>| u64::from(p.is_some_and(|p| !rules.kind(p.kind).tree));
                    actual_r += is_rock(plant_at_cell(&map, &rules, sq.built.view(), seed, cell));
                    ctrl_r += is_rock(plant_at_cell(&map, &ctrl_rules, sq.built.view(), seed, cell));
                    synth_r += is_rock(plant_at_cell(&map, &synth_rules, sq.built.view(), seed, cell));
                }
            }
        }
    }
    assert!(h64_cells > 10_000 && ctrl_r > 20, "insufficient hills interior sample: {h64_cells} cells, {ctrl_r} rocks");
    let actual_excess = (actual_r as f64 - ctrl_r as f64) / ctrl_r as f64;
    let synth_excess = (synth_r as f64 - ctrl_r as f64) / ctrl_r as f64;
    assert!(actual_excess <= 0.10, "hills interior rock spill {:.1}% exceeds +10% mark", actual_excess * 100.0);
    assert!(
        synth_excess > 0.10,
        "self-test failed: weighted 15% crag spill measured only {:.1}% (must exceed +10%)",
        synth_excess * 100.0
    );

    // 3. Negative-coordinate floored voxel check for level-ground hiding endpoints.
    let neg_x_m = -123.25_f64;
    assert_eq!((neg_x_m * 2.0).floor() as i64, -247, "floor(-246.5) must be -247, not truncated -246");
    let _ = in_country_wood(&map, &rules, seed, neg_x_m, -456.75, 4);
}

struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn f64(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn under(&mut self, n: usize) -> usize {
        (self.next() as usize) % n
    }
}

/// Full `DESIGN.md` §8 proof suite across 151 km² (144 squares, Set A) plus two disjoint 151 km²
/// seed sets (Sets B & C) for border-step spread, bare-rock 2 m cell tree count, and warm
/// `ColumnPlants::of` timing.
#[test]
#[ignore = "a measurement, run by hand: cargo test --release -p mork-core world::plants::tests::full_section_8_proof_and_timing -- --ignored --nocapture"]
#[allow(
    clippy::too_many_lines,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "manual §8 proof and column timing measurement"
)]
fn full_section_8_proof_and_timing() {
    let (map, rules) = new_ground_map_and_rules();

    // Prepare rock-only hills control & weighted 15% synthetic crag spill rules.
    let hills = rules.countries[4].grow;
    let crags = rules.countries[0].grow;
    let mut ctrl_rules = rules.clone();
    let mut synth_rules = rules.clone();
    let synth_rock = (85 * hills.rock + 15 * crags.rock + 50) / 100;
    let synth_steep = (85 * hills.steep + 15 * crags.steep + 50) / 100;
    for c in &mut ctrl_rules.countries {
        c.grow.rock = hills.rock;
        c.grow.steep = hills.steep;
    }
    for c in &mut synth_rules.countries {
        c.grow.rock = synth_rock;
        c.grow.steep = synth_steep;
    }

    // --- 1. Run Sets A, B, C for border step (>=25° INCLUDING >=50°) and collect full Set A stats ---
    let mut set_pure_pcts = [0.0f64; 3];
    let mut set_all_pcts = [0.0f64; 3];

    let mut seams = SeamCounts::default();
    let mut h64_cells = [0u64; 2]; // [0]=all >=64m, [1]=>=64m & crag share > 0
    let mut h64_act = [[0u64; 2]; 2]; // [small/large][all/beside_crag]
    let mut h64_ctrl = [[0u64; 2]; 2];
    let mut h64_synth = [[0u64; 2]; 2];

    let mut int_trees = [0u64; 5];
    let mut int_dead = [0u64; 5];
    let mut int_live_s = [[0u64; MAX_PLANT_KINDS]; 5];
    let mut int_live_l = [[0u64; MAX_PLANT_KINDS]; 5];

    let mut total_trees = [0u64; 5];
    let mut bare_rock_trees = [0u64; 5];

    let mut hiding_hidden = [[0u64; 3]; 5];
    let mut hiding_tested = [[0u64; 3]; 5];
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);

    for (set_idx, (label, seeds)) in
        [("Set A (1618033988749, 5..=11)", SEEDS_A), ("Set B (101..=108)", SEEDS_B), ("Set C (201..=208)", SEEDS_C)]
            .into_iter()
            .enumerate()
    {
        let mut border = BorderStats::default();
        for &seed in &seeds {
            for &origin in &REGIONS {
                let squares: Vec<_> =
                    build_squares(&map, seed, origin, 3).into_iter().map(|square| square.with_nodes(&map)).collect();
                let reg = build_region(&map, seed, origin, 3, 24, Some((&squares, &mut border)));
                let side = 3 * CELLS_PER_SQUARE as usize;
                let low_cell = origin.map(|n| n * CELLS_PER_SQUARE);
                let mut reg_cells = if set_idx == 0 { vec![None; side * side] } else { Vec::new() };
                let mut wood_spots: [Vec<(i64, i64)>; 5] = Default::default();

                if set_idx == 0 {
                    check_seams(&map, &rules, &squares, 3, &mut seams);
                }

                for sq in &squares {
                    let sq_low = sq.square.map(|n| n * CELLS_PER_SQUARE);
                    for dz in 0..CELLS_PER_SQUARE {
                        for dx in 0..CELLS_PER_SQUARE {
                            let cell = [sq_low[0] + dx, sq_low[1] + dz];
                            let ridx = (cell[1] - low_cell[1]) as usize * side + (cell[0] - low_cell[0]) as usize;
                            let placed = plant_at_cell(&map, &rules, sq.built.view(), seed, cell);

                            if let Some(p) = placed {
                                let k = rules.kind(p.kind);
                                if !k.tree && p.large && p.steep >= 477 {
                                    // Border strip large rocks on ALL >= 25° ground (steep >= 477; >=50° has 0 rocks).
                                    for (signed_map, bins) in [
                                        (&reg.ch_signed_pure, &mut border.pure_lrock),
                                        (&reg.ch_signed_all, &mut border.all_lrock),
                                    ] {
                                        let ds = signed_map[ridx];
                                        if !ds.is_nan() && (-32.0..32.0).contains(&ds) {
                                            let bin = ((ds + 32.0) / 8.0).floor() as usize;
                                            if bin < 8 {
                                                bins[bin] += 1;
                                            }
                                        }
                                    }
                                }
                            }

                            if set_idx != 0 {
                                continue;
                            }
                            reg_cells[ridx] = placed;

                            let [cx, cz] = [cell[0] * CELL + CELL / 2, cell[1] * CELL + CELL / 2];
                            let (sh, wh, c) = map.shares(seed, cx, cz);
                            let in64 = reg.dist_half[c][ridx] >= INTERIOR_64M_CELLS;

                            if let Some(p) = placed {
                                let k = rules.kind(p.kind);
                                if k.tree {
                                    let [pvx, pvz] = p.at.map(|v| v.div_euclid(Q));
                                    let pc = map.nearest_country(seed, pvx, pvz);
                                    total_trees[pc] += 1;
                                    if sq.cell_is_bare_rock(p.at) {
                                        bare_rock_trees[pc] += 1;
                                    }
                                    if in64 {
                                        int_trees[c] += 1;
                                        if p.kind == rules.countries[c].dead {
                                            int_dead[c] += 1;
                                        } else if p.large {
                                            int_live_l[c][usize::from(p.kind)] += 1;
                                        } else {
                                            int_live_s[c][usize::from(p.kind)] += 1;
                                        }
                                    }
                                }
                            }

                            // Candidate cells for level-ground hiding (inside wood).
                            let edge =
                                sh.iter().zip(&rules.countries).map(|(&s, cp)| s * cp.grow.edge).sum::<i64>() / wh;
                            if wood_field(seed, cx, cz) >= edge * Q + 128 * 8 {
                                wood_spots[c].push((cell[0], cell[1]));
                            }

                            // Conservative >= 64 m hills spill check + synthetic 15% self-test.
                            if c == 4 && in64 {
                                let tally = |p: Option<Plant>, out: &mut [[u64; 2]; 2], beside: bool| {
                                    if let Some(p) = p
                                        && !rules.kind(p.kind).tree
                                    {
                                        let sz = usize::from(p.large);
                                        out[sz][0] += 1;
                                        if beside {
                                            out[sz][1] += 1;
                                        }
                                    }
                                };
                                let beside = sh[0] > 0;
                                h64_cells[0] += 1;
                                if beside {
                                    h64_cells[1] += 1;
                                }
                                tally(placed, &mut h64_act, beside);
                                tally(
                                    plant_at_cell(&map, &ctrl_rules, sq.built.view(), seed, cell),
                                    &mut h64_ctrl,
                                    beside,
                                );
                                tally(
                                    plant_at_cell(&map, &synth_rules, sq.built.view(), seed, cell),
                                    &mut h64_synth,
                                    beside,
                                );
                            }
                        }
                    }
                }

                // Level-ground hiding for Set A (both positive and negative regions), checking BOTH
                // viewer and target at floored voxel coordinates inside the meant country and wood.
                if set_idx == 0 {
                    let dists = [15.0, 25.0, 40.0];
                    for c in 0..5 {
                        if wood_spots[c].is_empty() {
                            continue;
                        }
                        for (di, &dist) in dists.iter().enumerate() {
                            let target_per_reg = 100_u64; // 16 regions × ~100 ≈ 1,600 pairs per country & distance
                            let mut tries = 0;
                            let mut got = 0;
                            while got < target_per_reg && tries < target_per_reg * 20 {
                                tries += 1;
                                let (cx, cz) = wood_spots[c][dice.under(wood_spots[c].len())];
                                let eye = [(cx as f64 + dice.f64()) * 4.0, (cz as f64 + dice.f64()) * 4.0];
                                if !in_country_wood(&map, &rules, seed, eye[0], eye[1], c) {
                                    continue;
                                }
                                let ang = dice.f64() * std::f64::consts::TAU;
                                let person = [eye[0] + dist * ang.cos(), eye[1] + dist * ang.sin()];
                                if !in_country_wood(&map, &rules, seed, person[0], person[1], c) {
                                    continue;
                                }
                                if let Some(hidden) =
                                    cylinder_wholly_hidden(&reg_cells, low_cell, side as i64, &rules, eye, person)
                                {
                                    hiding_tested[c][di] += 1;
                                    if hidden {
                                        hiding_hidden[c][di] += 1;
                                    }
                                    got += 1;
                                }
                            }
                        }
                    }
                }
            }
        }

        let (prates, pdiff, pmax, ppct, pat) = border.summary(true);
        let (arates, adiff, amax, apct, aat) = border.summary(false);
        set_pure_pcts[set_idx] = ppct;
        set_all_pcts[set_idx] = apct;
        println!("\n=== Border step {label} (>=25° INCLUDING >=50°) ===");
        println!(
            "  Pure crags/hills (no 3rd country <=48 m): diff={pdiff:.1} max_step={pmax:.1} ({ppct:.1}% at {pat}->{}) [mark <=50%]",
            pat + 1
        );
        for (i, r) in prates.iter().enumerate() {
            println!(
                "    [{:3},{:3}) m: {:5.1}/ha ({:4} rocks / {:5.2} ha)",
                -32 + i as i64 * 8,
                -24 + i as i64 * 8,
                r,
                border.pure_lrock[i],
                border.pure_facets[i] as f64 / FACETS_A_HECTARE
            );
        }
        println!(
            "  All crags/hills (3rd countries included): diff={adiff:.1} max_step={amax:.1} ({apct:.1}% at {aat}->{}) [mark <=50%]",
            aat + 1
        );
        for (i, r) in arates.iter().enumerate() {
            println!(
                "    [{:3},{:3}) m: {:5.1}/ha ({:4} rocks / {:5.2} ha)",
                -32 + i as i64 * 8,
                -24 + i as i64 * 8,
                r,
                border.all_lrock[i],
                border.all_facets[i] as f64 / FACETS_A_HECTARE
            );
        }
    }

    let pure_min = set_pure_pcts.iter().copied().fold(f64::INFINITY, f64::min);
    let pure_max = set_pure_pcts.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let pure_mean = set_pure_pcts.iter().sum::<f64>() / 3.0;
    let all_min = set_all_pcts.iter().copied().fold(f64::INFINITY, f64::min);
    let all_max = set_all_pcts.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let all_mean = set_all_pcts.iter().sum::<f64>() / 3.0;
    println!(
        "\nBorder step 3-set spread (>=25° incl >=50°): pure={set_pure_pcts:.1?} (mean {pure_mean:.1}%, range {pure_min:.1}..{pure_max:.1}%); all={set_all_pcts:.1?} (mean {all_mean:.1}%, range {all_min:.1}..{all_max:.1}%)"
    );
    assert!(
        pure_max <= 50.0,
        "pure crags/hills border step exceeded 50% mark: sets={set_pure_pcts:.1?}, mean={pure_mean:.1}%, max={pure_max:.1}%"
    );
    assert!(
        all_max <= 50.0,
        "all crags/hills border step exceeded 50% mark: sets={set_all_pcts:.1?}, mean={all_mean:.1}%, max={all_max:.1}%"
    );

    // --- 2. Border spill report ---
    println!("\n=== Border spill (>=64 m to boundary, conservative EDT >= {INTERIOR_64M_CELLS:.3} cells) ===");
    for (i, label) in [(0, "all hills >=64 m"), (1, "hills >=64 m beside crags")] {
        let ha = h64_cells[i] as f64 / CELLS_A_HECTARE;
        let ex_s = 100.0 * (h64_act[0][i] as f64 - h64_ctrl[0][i] as f64) / h64_ctrl[0][i].max(1) as f64;
        let ex_l = 100.0 * (h64_act[1][i] as f64 - h64_ctrl[1][i] as f64) / h64_ctrl[1][i].max(1) as f64;
        let syn_s = 100.0 * (h64_synth[0][i] as f64 - h64_ctrl[0][i] as f64) / h64_ctrl[0][i].max(1) as f64;
        let syn_l = 100.0 * (h64_synth[1][i] as f64 - h64_ctrl[1][i] as f64) / h64_ctrl[1][i].max(1) as f64;
        println!(
            "  {label} ({ha:.1} ha): small {:.2}/ha ({ex_s:+.1}%), large {:.2}/ha ({ex_l:+.1}%) [mark <=+10%] | 15% synth: small {syn_s:+.1}%, large {syn_l:+.1}%",
            h64_act[0][i] as f64 / ha.max(1e-6),
            h64_act[1][i] as f64 / ha.max(1e-6),
        );
        assert!(ex_s <= 10.0 && ex_l <= 10.0, "{label}: spill exceeded +10%");
        assert!(syn_s > 10.0 && syn_l > 10.0, "{label}: 15% synthetic spill not caught");
    }

    // --- 3. Interior kind shares report (every country printed, <= 3.0 pp mark) ---
    println!("\n=== Interior kind shares (>=64 m to boundary) [mark <=3.0 pp] ===");
    let mut max_pp = 0.0f64;
    for c in 0..5 {
        let dead_actual = 100.0 * int_dead[c] as f64 / int_trees[c].max(1) as f64;
        let dead_want = 100.0 * rules.countries[c].grow.dead as f64 / 256.0;
        let dead_diff = (dead_actual - dead_want).abs();
        max_pp = max_pp.max(dead_diff);
        let small_live_tot: u64 = int_live_s[c].iter().sum();
        let large_live_tot: u64 = int_live_l[c].iter().sum();
        println!(
            "  {} (trees={}, live_s={}, live_l={}): dead={:.2}% vs want {:.2}% ({:+.2} pp)",
            COUNTRY_NAMES[c],
            int_trees[c],
            small_live_tot,
            large_live_tot,
            dead_actual,
            dead_want,
            dead_actual - dead_want
        );
        for (sz, tot, counts) in [("small", small_live_tot, &int_live_s[c]), ("large", large_live_tot, &int_live_l[c])]
        {
            let table = &rules.countries[c].trees[usize::from(sz == "large")];
            let mut want_hits = [0u32; MAX_PLANT_KINDS];
            for draw in 0..256 {
                want_hits[usize::from(table.pick(draw))] += 1;
            }
            for k in 0..rules.kinds.len() {
                if want_hits[k] > 0 || counts[k] > 0 {
                    let act = 100.0 * counts[k] as f64 / tot.max(1) as f64;
                    let want = 100.0 * f64::from(want_hits[k]) / 256.0;
                    let diff = (act - want).abs();
                    max_pp = max_pp.max(diff);
                    println!(
                        "    {sz} {}: {:.2}% vs want {:.2}% ({:+.2} pp, n={})",
                        rules.kinds[k].shape.as_str(),
                        act,
                        want,
                        act - want,
                        counts[k]
                    );
                }
            }
        }
    }
    println!("  Max interior kind share delta: {max_pp:.2} pp [mark <=3.0 pp]");
    assert!(max_pp <= 3.0, "interior kind share delta {max_pp:.2} pp exceeds 3.0 pp");

    // --- 4. Level-ground hiding report (floored endpoints, cylinder solid bodies) ---
    println!("\n=== Level-ground hiding (27-pt cylinder solid bodies, floored endpoints, + and - regions) ===");
    for c in [1, 4, 2, 0, 3] {
        println!(
            "  {:10}: 15m={:4.1}% (n={})  25m={:4.1}% (n={})  40m={:4.1}% (n={})",
            COUNTRY_NAMES[c],
            100.0 * hiding_hidden[c][0] as f64 / hiding_tested[c][0].max(1) as f64,
            hiding_tested[c][0],
            100.0 * hiding_hidden[c][1] as f64 / hiding_tested[c][1].max(1) as f64,
            hiding_tested[c][1],
            100.0 * hiding_hidden[c][2] as f64 / hiding_tested[c][2].max(1) as f64,
            hiding_tested[c][2],
        );
    }

    // --- 5. Seams at PLOT_MARGIN = 12 report ---
    println!("\n=== Seams at PLOT_MARGIN = 12 (144 squares, Set A) ===");
    println!(
        "  cross_pairs={} too_close={} min_small={:.2}m min_large={:.2}m seam_plants={} cross_walls={} min_wall={:.2}m wall_viol={} adj_viol={} unique_border_cells={} comparisons={} diffs={}",
        seams.cross_pairs,
        seams.too_close,
        seams.min_small_q as f64 / 512.0,
        seams.min_large_q as f64 / 512.0,
        seams.seam_plants,
        seams.cross_wall_checks,
        seams.min_wall_clear_q as f64 / 512.0,
        seams.wall_violations,
        seams.adj_list_violations,
        seams.unique_border_cells,
        seams.border_comparisons,
        seams.order_or_col_diffs,
    );
    assert_eq!(seams.too_close, 0);
    assert_eq!(seams.wall_violations, 0);
    assert_eq!(seams.adj_list_violations, 0);
    assert_eq!(seams.order_or_col_diffs, 0);
    assert_eq!(seams.unique_border_cells, 144 * 2_032);

    // --- 6. Trees standing in > 50° bare-rock 2 m cells ---
    let all_trees: u64 = total_trees.iter().sum();
    let all_bare: u64 = bare_rock_trees.iter().sum();
    println!("\n=== Trees standing in >50° bare-rock 2 m cells (CellSlope::Rock, Set A 151 km²) ===");
    println!("  Total: {all_bare} / {all_trees} ({:.4}%)", 100.0 * all_bare as f64 / all_trees.max(1) as f64);
    for c in 0..5 {
        println!(
            "  {:10}: {:6} / {:7} ({:.4}%)",
            COUNTRY_NAMES[c],
            bare_rock_trees[c],
            total_trees[c],
            100.0 * bare_rock_trees[c] as f64 / total_trees[c].max(1) as f64
        );
    }

    // --- 7. Warm ColumnPlants::of timing (no upper-bound assertion) ---
    let seed = SEEDS_A[0];
    let square = [3, 3];
    let built = build_square(&map, seed, square);
    let cols_per_sq = (SQUARE / 16) as i32;
    let base_col_x = (square[0] as i32) * cols_per_sq;
    let base_col_z = (square[1] as i32) * cols_per_sq;
    let iters = 4usize;
    let total_cols = iters * (cols_per_sq as usize) * (cols_per_sq as usize);
    crate::clock::start();
    let start_ns = crate::clock::now_ns(); // wall: measure
    let mut checksum = 0usize;
    for _ in 0..iters {
        for cz in 0..cols_per_sq {
            for cx in 0..cols_per_sq {
                let col = ColumnPos::new(base_col_x + cx, base_col_z + cz);
                checksum = checksum
                    .wrapping_add(black_box(ColumnPlants::of(&map, &rules, built.view(), seed, col, 0)).count());
            }
        }
    }
    let elapsed_ns = crate::clock::now_ns().saturating_sub(start_ns); // wall: measure
    let total_ms = elapsed_ns as f64 / 1e6;
    let us_per_col = (elapsed_ns as f64 / 1e3) / total_cols as f64;
    println!("\n=== ColumnPlants::of warm timing ===");
    println!("  {total_cols} columns in {total_ms:.2} ms => {us_per_col:.3} µs/column (checksum={checksum})");
}

#[test]
#[allow(clippy::too_many_lines)]
fn buildings_clear_of_plants_and_rocks_across_eight_seeds() {
    use std::sync::Arc;

    use crate::content::Dir;
    use crate::world::ground::TestSquares;

    const VOXEL_MM: i64 = 500;
    const ENTRANCE_CLEAR_MM: i64 = 1_500;

    let shared = SharedContent::load(&mork_test_support::content::compiled("new-ground"))
        .expect("new-ground content pack loads");
    let map = Arc::new(shared.map().expect("new-ground has a map"));
    let rules = shared.plants().expect("new-ground resolves plants");
    let place_names = shared.worldgen.map.as_ref().and_then(|m| m.places.as_ref()).expect("new-ground places");
    let village_kind = place_names.keys().position(|k| k.ends_with(":village")).expect("village kind");
    let town_kind = place_names.keys().position(|k| k.ends_with(":town")).expect("town kind");

    let mut villages_checked = 0usize;
    let mut towns_checked = 0usize;
    let mut buildings_checked = 0usize;
    let mut settlement_buildings = 0usize;
    let mut lone_buildings = 0usize;
    let mut lone_fallback_buildings = 0usize;
    let mut entrances_checked = 0usize;
    let mut plants_checked = 0usize;
    let mut plants_near_lone = 0usize;
    let mut plants_near_fallback = 0usize;

    let mut trunk_overlaps = 0usize;
    let mut crown_overlaps = 0usize;
    let mut crown_over_roof_clear = 0usize;
    let mut rock_overlaps = 0usize;
    let mut entrance_too_close_trunk = 0usize;
    let mut entrance_too_close_rock = 0usize;
    let mut cross_sq_violations = 0usize;
    let mut settlement_violations = 0usize;
    let mut lone_initial_violations = 0usize;
    let mut lone_fallback_violations = 0usize;
    let mut samples: Vec<String> = Vec::new();

    for &seed in &SEEDS_A {
        let squares = TestSquares::new(Arc::clone(&map), seed);
        let mut builder = Box::new(Builder::new());
        let mut list = Box::new(List::new());
        let mut chosen_sqs: Vec<Square> = Vec::new();
        let mut seed_villages = 0usize;
        let mut seed_towns = 0usize;
        let mut seed_lone_sqs = 0usize;

        for ring in 0..=6_i64 {
            for sz in -ring..=ring {
                for sx in -ring..=ring {
                    if ring > 0 && sx.abs() != ring && sz.abs() != ring {
                        continue;
                    }
                    let sq = [sx, sz];
                    builder.build(&map, seed, sq, &mut list);
                    let own_kind = list.own_place().filter(|p| !p.crossroads).and_then(|p| p.kind);
                    let mut take = false;
                    if own_kind == Some(village_kind) && seed_villages < 2 {
                        seed_villages += 1;
                        take = true;
                    } else if own_kind == Some(town_kind) && seed_towns < 1 {
                        seed_towns += 1;
                        take = true;
                    } else if list.lone_count() >= 4 && seed_lone_sqs < 6 {
                        seed_lone_sqs += 1;
                        take = true;
                    }
                    if take {
                        chosen_sqs.push(sq);
                    }
                }
            }
            if seed_villages >= 2 && seed_towns >= 1 && seed_lone_sqs >= 6 {
                break;
            }
        }
        assert!(seed_villages >= 1, "seed {seed}: expected at least one village");
        assert!(seed_towns >= 1, "seed {seed}: expected at least one town");
        assert!(seed_lone_sqs >= 1, "seed {seed}: expected lone-house squares");
        villages_checked += seed_villages;
        towns_checked += seed_towns;

        for &sq in &chosen_sqs {
            squares.make(sq);
            let (built_buildings, built_doors) = squares.read(sq, |b| (b.buildings.to_vec(), b.doors.to_vec()));
            let initial_lones: Vec<[i32; 2]> = squares
                .read(sq, |b| b.list.lone_buildings(&map, seed).map(|l| [l.at[0] as i32, l.at[1] as i32]).collect());
            let own_place = squares.read(sq, |b| b.list.own_place());

            for b in &built_buildings {
                buildings_checked += 1;
                let is_settlement = own_place.is_some_and(|p| {
                    let dx = i64::from(b.placed.origin[0]) - p.at[0];
                    let dz = i64::from(b.placed.origin[2]) - p.at[1];
                    dx * dx + dz * dz <= (p.level_radius + 32) * (p.level_radius + 32)
                });
                let is_lone_initial =
                    initial_lones.iter().any(|&at| at[0] == b.placed.origin[0] && at[1] == b.placed.origin[2]);
                if is_settlement {
                    settlement_buildings += 1;
                } else {
                    lone_buildings += 1;
                    if !is_lone_initial {
                        lone_fallback_buildings += 1;
                    }
                }
                entrances_checked += usize::from(b.doors.len);

                let bmin = b.bounds_min.map(|v| i64::from(v) * VOXEL_MM * Q);
                let bmax = b.bounds_max.map(|v| i64::from(v) * VOXEL_MM * Q);

                let pad = 16_i32; // 8 m horizontal search band around every building bound
                let col_lo_x = (b.bounds_min[0] - pad).div_euclid(16);
                let col_hi_x = (b.bounds_max[0] + pad).div_euclid(16);
                let col_lo_z = (b.bounds_min[2] - pad).div_euclid(16);
                let col_hi_z = (b.bounds_max[2] + pad).div_euclid(16);

                for cz in col_lo_z..=col_hi_z {
                    for cx in col_lo_x..=col_hi_x {
                        let col = ColumnPos::new(cx, cz);
                        let psq = square_of(col.key());
                        squares.make(psq);
                        let cp = squares.read(psq, |pb| ColumnPlants::of(&map, &rules, pb, seed, col, 0));
                        for (_, p) in cp.iter(col) {
                            plants_checked += 1;
                            plants_near_lone += usize::from(!is_settlement);
                            plants_near_fallback += usize::from(!is_settlement && !is_lone_initial);
                            let kind = rules.kind(p.kind);
                            let env = kind.shape.envelope();
                            let px = p.at[0] * VOXEL_MM;
                            let pz = p.at[1] * VOXEL_MM;
                            let py = p.height * VOXEL_MM;
                            let body_r = i64::from(kind.radius_mm.max(env.body_radius_mm)) * Q;
                            let y_lo = py + i64::from(env.min_y_mm) * Q;
                            let y_hi = py + i64::from(env.max_y_mm.max(kind.height_mm)) * Q;

                            let box_overlaps = |rx: i64, ly: i64, hy: i64| {
                                px - rx < bmax[0]
                                    && px + rx > bmin[0]
                                    && pz - rx < bmax[2]
                                    && pz + rx > bmin[2]
                                    && ly < bmax[1]
                                    && hy > bmin[1]
                            };

                            let mut violated = false;
                            if box_overlaps(body_r, y_lo, y_hi) {
                                if kind.tree {
                                    trunk_overlaps += 1;
                                } else {
                                    rock_overlaps += 1;
                                }
                                violated = true;
                            }
                            if env.crown_radius_mm > 0 {
                                let crown_r = i64::from(env.crown_radius_mm) * Q;
                                let crown_min_y_mm =
                                    (i64::from(env.crown_min_y_mm) * place::MIN_PLANT_SCALE_PERCENT).div_euclid(100);
                                let crown_lo = py + crown_min_y_mm * Q;
                                let crown_xz = px - crown_r < bmax[0]
                                    && px + crown_r > bmin[0]
                                    && pz - crown_r < bmax[2]
                                    && pz + crown_r > bmin[2];
                                if crown_xz {
                                    if crown_lo < bmax[1] && y_hi > bmin[1] {
                                        crown_overlaps += 1;
                                        violated = true;
                                    } else if crown_lo >= bmax[1] {
                                        crown_over_roof_clear += 1;
                                    }
                                }
                            }

                            // Entrance 1.5 m clearance: check whether the trunk/rock body stands within
                            // 1.5 m before the outer edge of any exterior entrance's landing/steps.
                            let mut ent_hit = false;
                            let ent_margin = ENTRANCE_CLEAR_MM * Q + body_r;
                            for acc in b.doors.of(&built_doors) {
                                let count = i64::from(acc.strip_count());
                                let lat_lo = i64::from(acc.lat_min) * VOXEL_MM * Q;
                                let lat_hi = i64::from(acc.lat_max()) * VOXEL_MM * Q;
                                let (out_d, lat_d) = match acc.outward {
                                    Dir::Pz => {
                                        let edge = (i64::from(acc.wall) + 1 + count) * VOXEL_MM * Q;
                                        let d_out = pz - edge;
                                        let d_lat = (lat_lo - px).max(px - lat_hi).max(0);
                                        (d_out, d_lat)
                                    }
                                    Dir::Nz => {
                                        let edge = (i64::from(acc.wall) - count) * VOXEL_MM * Q;
                                        let d_out = edge - pz;
                                        let d_lat = (lat_lo - px).max(px - lat_hi).max(0);
                                        (d_out, d_lat)
                                    }
                                    Dir::Px => {
                                        let edge = (i64::from(acc.wall) + 1 + count) * VOXEL_MM * Q;
                                        let d_out = px - edge;
                                        let d_lat = (lat_lo - pz).max(pz - lat_hi).max(0);
                                        (d_out, d_lat)
                                    }
                                    Dir::Nx => {
                                        let edge = (i64::from(acc.wall) - count) * VOXEL_MM * Q;
                                        let d_out = edge - px;
                                        let d_lat = (lat_lo - pz).max(pz - lat_hi).max(0);
                                        (d_out, d_lat)
                                    }
                                };
                                // Outward half-plane (`out_d >= -body_r`) within `1.5 m + body_r` of outer step edge.
                                if out_d >= -body_r && out_d < ent_margin && lat_d < ent_margin {
                                    let o = out_d.max(0);
                                    let d2 = i128::from(o) * i128::from(o) + i128::from(lat_d) * i128::from(lat_d);
                                    let lim = i128::from(ent_margin);
                                    if d2 < lim * lim {
                                        ent_hit = true;
                                        break;
                                    }
                                }
                            }
                            if ent_hit {
                                if kind.tree {
                                    entrance_too_close_trunk += 1;
                                } else {
                                    entrance_too_close_rock += 1;
                                }
                                violated = true;
                            }
                            if violated {
                                if psq != sq {
                                    cross_sq_violations += 1;
                                }
                                if is_settlement {
                                    settlement_violations += 1;
                                } else if is_lone_initial {
                                    lone_initial_violations += 1;
                                } else {
                                    lone_fallback_violations += 1;
                                }
                                if samples.len() < 12 {
                                    samples.push(format!(
                                        "seed={seed} sq={sq:?} psq={psq:?} {} shape={} plant_vox=({:.1},{:.1},{:.1}) bmin={:?} bmax={:?}",
                                        if is_settlement { "settle" } else if is_lone_initial { "lone-init" } else { "lone-fallback" },
                                        kind.shape.as_str(),
                                        p.at[0] as f64 / Q as f64,
                                        p.height as f64 / Q as f64,
                                        p.at[1] as f64 / Q as f64,
                                        b.bounds_min,
                                        b.bounds_max,
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    println!(
        "\n=== 8-seed building-plant clearance audit ===\n\
         villages={villages_checked} towns={towns_checked} buildings={buildings_checked} \
         (settlement={settlement_buildings}, lone={lone_buildings}, lone_fallback={lone_fallback_buildings}) \
         entrances={entrances_checked} nearby_plants={plants_checked} \
         (near_lone={plants_near_lone}, near_lone_fallback={plants_near_fallback})\n\
         trunk_overlaps={trunk_overlaps} crown_overlaps={crown_overlaps} rock_overlaps={rock_overlaps} \
         crown_over_roof_clear={crown_over_roof_clear}\n\
         entrance_too_close_trunk={entrance_too_close_trunk} entrance_too_close_rock={entrance_too_close_rock}\n\
         by_source: settlement={settlement_violations} lone_initial={lone_initial_violations} \
         lone_fallback={lone_fallback_violations} cross_sq={cross_sq_violations}"
    );
    for s in &samples {
        println!("  sample: {s}");
    }

    // About half of what there is, so that the audit cannot run dry: lone houses, those moved from their first place,
    // entrances, and plants near the houses.
    assert!(lone_buildings > 650, "{lone_buildings} lone houses");
    assert!(lone_fallback_buildings > 140, "{lone_fallback_buildings} houses moved from their first place");
    assert!(entrances_checked > 1_800, "{entrances_checked} entrances");
    assert!(plants_near_lone > 2_800, "{plants_near_lone} plants near lone houses");
    assert!(plants_near_fallback > 800, "{plants_near_fallback} plants near houses moved from their first place");

    assert_eq!(trunk_overlaps, 0, "trunk box overlaps building bounds");
    assert_eq!(crown_overlaps, 0, "crown box overlaps building bounds");
    assert_eq!(rock_overlaps, 0, "rock box overlaps building bounds");
    assert_eq!(entrance_too_close_trunk, 0, "tree trunk within 1.5 m before entrance");
    assert_eq!(entrance_too_close_rock, 0, "rock within 1.5 m before entrance");

    // Direct boundary checks on `building_yields_plant`:
    // 1. Crown hanging over a roof edge is allowed only when its bottom clears `bounds_max[1]`.
    // 2. Trunk or rock within 1.5 m before an entrance is rejected, and allowed just beyond.
    let (sample_building, doors, acc) = {
        let sqs = TestSquares::new(Arc::clone(&map), SEEDS_A[0]);
        let sq = [3, 3];
        sqs.make(sq);
        sqs.read(sq, |b| {
            let found = b.buildings.iter().find(|bb| bb.doors.len > 0)?;
            Some((*found, b.doors.to_vec(), b.accesses_of(&map.buildings, found)[0]))
        })
        .expect("building with entrance")
    };
    let pine_tall = rules.kinds.iter().find(|k| k.shape == PlantShape::PineTall).expect("pine_tall kind");
    let boulder = rules.kinds.iter().find(|k| k.shape == PlantShape::Boulder).expect("boulder kind");
    let env = pine_tall.shape.envelope();
    // Place trunk 2.0 m outside `bounds_max[0]` (> 0.35 m trunk and > 1.85 m entrance clearance,
    // < 2.962 m crown) so only the crown reaches horizontally over the roof edge.
    let over_x = (i64::from(sample_building.bounds_max[0]) + 4) * Q;
    let over_z = (i64::from(sample_building.bounds_min[2] + sample_building.bounds_max[2]) / 2) * Q;
    // Crown bottom at roof peak under the smallest drawing scale (88%): allowed (even the
    // smallest drawn tree's crown overhangs the roof without going through it).
    let roof_y_mm = i64::from(sample_building.bounds_max[1]) * VOXEL_MM;
    let min_scale_crown_mm = (i64::from(env.crown_min_y_mm) * place::MIN_PLANT_SCALE_PERCENT).div_euclid(100);
    let clear_h = ((roof_y_mm - min_scale_crown_mm) * Q + VOXEL_MM - 1) / VOXEL_MM;
    assert!(
        !place::building_yields_plant(
            std::slice::from_ref(&sample_building),
            &doors,
            [over_x, over_z],
            clear_h,
            pine_tall
        ),
        "crown whose smallest-scale bottom starts at/above bounds_max[1] may overhang the roof edge"
    );
    // Lower by 1 voxel so crown enters the roof envelope: rejected.
    assert!(
        place::building_yields_plant(
            std::slice::from_ref(&sample_building),
            &doors,
            [over_x, over_z],
            clear_h - Q,
            pine_tall
        ),
        "crown intersecting the roof envelope must be rejected"
    );
    // Scale-1 crown bottom clears roof peak, but smallest-scale (88%) crown dips below it: rejected.
    let scale1_clear_h = ((roof_y_mm - i64::from(env.crown_min_y_mm)) * Q + VOXEL_MM - 1) / VOXEL_MM;
    assert!(
        place::building_yields_plant(
            std::slice::from_ref(&sample_building),
            &doors,
            [over_x, over_z],
            scale1_clear_h,
            pine_tall,
        ),
        "smallest-scale (88%) crown dipping below bounds_max[1] must be rejected even when scale-1 clears"
    );
    // A shape with `crown_radius_mm > 0` must enforce crown clearance even when `kind.tree` is false.
    let mut non_tree_pine = *pine_tall;
    non_tree_pine.tree = false;
    assert!(
        place::building_yields_plant(
            std::slice::from_ref(&sample_building),
            &doors,
            [over_x, over_z],
            scale1_clear_h,
            &non_tree_pine,
        ),
        "crown clearance must depend on crown_radius_mm > 0, not kind.tree"
    );
    // Entrance 1.5 m clearance boundary for a boulder (radius 1.5 m => centre margin 3.0 m = 6 voxels).
    let count = i64::from(acc.strip_count);
    let mid_lat = (i64::from(acc.lat_min) + i64::from(acc.lat_max)) * Q / 2;
    let (near_at, far_at) = match acc.outward {
        Dir::Pz => (
            [mid_lat, (i64::from(acc.wall) + 1 + count) * Q + 6 * Q - 1],
            [mid_lat, (i64::from(acc.wall) + 1 + count) * Q + 6 * Q],
        ),
        Dir::Nz => (
            [mid_lat, (i64::from(acc.wall) - count) * Q - 6 * Q + 1],
            [mid_lat, (i64::from(acc.wall) - count) * Q - 6 * Q],
        ),
        Dir::Px => (
            [(i64::from(acc.wall) + 1 + count) * Q + 6 * Q - 1, mid_lat],
            [(i64::from(acc.wall) + 1 + count) * Q + 6 * Q, mid_lat],
        ),
        Dir::Nx => (
            [(i64::from(acc.wall) - count) * Q - 6 * Q + 1, mid_lat],
            [(i64::from(acc.wall) - count) * Q - 6 * Q, mid_lat],
        ),
    };
    let ent_y = i64::from(acc.floor_y) * Q;
    assert!(
        place::building_yields_plant(std::slice::from_ref(&sample_building), &doors, near_at, ent_y, boulder),
        "rock within 1.5 m before entrance must be rejected"
    );
    assert!(
        !place::building_yields_plant(std::slice::from_ref(&sample_building), &doors, far_at, ent_y, boulder),
        "rock at exact 1.5 m edge outside entrance and bounds must be allowed"
    );
}
