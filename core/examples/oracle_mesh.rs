//! Natural-ground chunks as the Rust lights, meshes and pages them, for the port to Blood: `write FILE CHUNKS` writes
//! the blocks there are, and then neighbourhoods of unmarked generated ground (houses emptied) chosen so every natural
//! ground case occurs at least 100 times in 2,000 chunks, with digests of the emitted quads in order and their pages'
//! headers. It also asserts over 200 non-empty chunks that natural ground from afar (`level = 1` and `level = 2`) is
//! drawn identically to near by (`level = 0`), and reports quad count percentiles. `time CHUNKS PASSES` prints the
//! nanoseconds that a whole mesh job (`begin`, `lay`, `has_faces_faceted`, `flood`, `mesh_faceted`) took in each pass,
//! and a sum of what came out.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "places, counts and digests lie within their types here"
)]

use std::cell::Cell;
use std::collections::BTreeSet;
use std::error::Error;
use std::rc::Rc;
use std::time::Instant;
use std::{env, hint};

use mork_core::movement::facets::{CELL_VOXELS, CELLS, CHUNK_CELLS, ChunkGround, NODES_A_SIDE};
use mork_core::session::{PageKind, page_header, paged};
use mork_core::world::block::{MORK_SHAPE_CUBE, MorkBlock, MorkBlockTable};
use mork_core::world::chunk::{Blocks, SLOT_BYTES, air, store};
use mork_core::world::coords::{AREA, ChunkPos, ColumnPos, EDGE, MAX_CHUNK_XZ, MAX_Y, MIN_Y, VoxelPos, local_index};
use mork_core::world::ground::{
    AdjacentGround, HeldSides, SliverOwner, generated_sliver_block, sliver_block, sliver_owner,
};
use mork_core::world::hash::{OFFSET_BASIS, fnv1a_step};
use mork_core::world::light::{
    CENTRE, ColumnTops, LightVolume, NEIGHBOUR_COLUMNS, NEIGHBOURS, NO_TOP, SIDE, neighbour, neighbour_column_offset,
    neighbour_offset, volume_index,
};
use mork_core::world::map::{Q, Square, square_of, square_of_voxel};
use mork_core::world::mesh::{Mesher, Quad};
use mork_core::world::voxel::RampMode;

mod around;

use around::chosen::maps::{self, Draw, Ground};
use around::chosen::{self, Built};
use around::{
    Edit, LAMPS, Squares, corner, laid_at, lies_along_an_edge, offset_by, set, table, table_numbers, tops_of, word,
};

const USAGE: &str = "usage: oracle_mesh write FILE CHUNKS | time CHUNKS PASSES | stats CHUNKS";
const VOXELS: usize = SIDE * SIDE * SIDE;
const ALL_NEIGHBOURS: u32 = (1 << NEIGHBOURS) - 1;
const ADJ: [[i32; 3]; 6] = [[-1, 0, 0], [1, 0, 0], [0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1]];
const CELL: i64 = CELL_VOXELS as i64;
const FAR_CHECK_TARGET: usize = 200;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.as_slice() {
        [what, first, second] if what == "write" => write(first, second.parse()?),
        [what, first, second] if what == "time" => time(first.parse()?, second.parse()?),
        [what, first] if what == "stats" => stats(first.parse()?),
        _ => Err(USAGE.into()),
    }
}

fn digest(bytes: impl IntoIterator<Item = u8>) -> i64 {
    bytes.into_iter().fold(OFFSET_BASIS, fnv1a_step) as i64
}

fn quads_digest(quads: &[Quad]) -> i64 {
    digest(quads.iter().flat_map(|q| q.0.into_iter().flat_map(u32::to_le_bytes)))
}

fn pages_and_digest(centre: ChunkPos, quads: &[Quad]) -> (usize, i64) {
    let mut count = 0usize;
    let mut hash = OFFSET_BASIS;
    for page in paged(quads) {
        let header = page_header(centre, PageKind::of(page), page);
        for word in header {
            for byte in word.to_le_bytes() {
                hash = fnv1a_step(hash, byte);
            }
        }
        count += 1;
    }
    (count, hash as i64)
}

/// One unmarked natural-ground neighbourhood ready to light and mesh.
struct MeshAround {
    built: Rc<Built>,
    centre: ChunkPos,
    there: u32,
    in_world: u32,
    edits: Vec<Edit>,
    tops: Vec<ColumnTops>,
    slots: Vec<Option<Vec<u8>>>,
    ground: ChunkGround,
    adj: [Option<ChunkGround>; 6],
    two_squares: bool,
    four_squares: bool,
}

impl MeshAround {
    fn begin(&self, volume: &mut LightVolume) {
        volume.begin(self.centre, std::array::from_fn(|c| &self.tops[c]));
    }

    fn lay(&self, volume: &mut LightVolume, table: &MorkBlockTable) {
        for (n, slot) in self.slots.iter().enumerate() {
            if let Some(slot) = slot {
                volume.lay_slot(n, slot, table);
            }
        }
    }

    fn adj_refs(&self) -> [Option<&ChunkGround>; 6] {
        std::array::from_fn(|i| self.adj[i].as_ref())
    }

    fn numbers(&self) -> Vec<i64> {
        let mut out = [self.centre.x, self.centre.y, self.centre.z].map(i64::from).to_vec();
        out.extend([self.there.into(), self.edits.len() as i64]);
        for edit in &self.edits {
            out.extend([edit.low, edit.size].as_flattened().iter().map(|&n| n as i64));
            out.push(edit.word.bits().into());
        }
        out
    }

    fn build(
        centre: ChunkPos,
        squares: &mut Squares,
        table: &MorkBlockTable,
        out_mask: u32,
        try_lamp: bool,
        lamp_turn: usize,
    ) -> Self {
        let columns = (0..NEIGHBOUR_COLUMNS).map(|c| {
            let [dx, dz] = neighbour_column_offset(c);
            ColumnPos::new(centre.x + dx, centre.z + dz)
        });
        let tops: Vec<_> = columns
            .clone()
            .map(|column| {
                let (x, z) = column.voxel_column(0);
                tops_of(&squares.of(square_of_voxel(x, z)), column, table)
            })
            .collect();
        let in_world =
            (0..NEIGHBOURS).filter(|&n| offset_by(centre, n).in_world()).fold(0_u32, |bits, n| bits | 1 << n);
        let there = in_world & !out_mask;
        let centre_built = squares.of(square_of(centre));

        let mut raw_blocks: Vec<Option<Box<Blocks>>> = vec![None; NEIGHBOURS];
        let mut centre_ground = None;
        let mut adj: [Option<ChunkGround>; 6] = std::array::from_fn(|_| None);
        let centre_n = neighbour(0, 0, 0);
        let adj_ns = ADJ.map(|[dx, dy, dz]| neighbour(dx, dy, dz));

        for (n, raw) in raw_blocks.iter_mut().enumerate() {
            if there >> n & 1 == 0 {
                continue;
            }
            let at = offset_by(centre, n);
            let mut blocks = air();
            let g = squares.of(square_of(at)).generate(at, &mut blocks);
            if n == centre_n {
                centre_ground = Some(g);
            } else if let Some(face) = adj_ns.iter().position(|&an| an == n) {
                adj[face] = Some(g);
            }
            *raw = Some(blocks);
        }
        let ground = centre_ground.expect("centre chunk is always present");

        let edits = if try_lamp { pick_edge_lamp(&raw_blocks, &ground, there, table, lamp_turn) } else { Vec::new() };
        for edit in &edits {
            for axis in 0..3 {
                let a = edit.low[axis] / EDGE;
                let b = (edit.low[axis] + edit.size[axis] - 1) / EDGE;
                assert_eq!(a, b, "edit crosses chunk boundary");
            }
            let d = edit.low.map(|c| (c / EDGE) as i32 - 1);
            assert!(lies_along_an_edge(d), "edit must stay strictly in an edge-only chunk, got {d:?}");
        }

        let slots = raw_blocks
            .into_iter()
            .enumerate()
            .map(|(n, blocks)| {
                blocks.map(|mut blocks| {
                    if !edits.is_empty() {
                        set(&edits, n, &mut blocks);
                    }
                    let mut slot = vec![0; SLOT_BYTES];
                    store(&blocks, &mut slot);
                    slot
                })
            })
            .collect();

        let mut different: Vec<Square> =
            columns.map(|column| column.voxel_column(0)).map(|(x, z)| square_of_voxel(x, z)).collect();
        different.sort_unstable();
        different.dedup();
        Self {
            built: centre_built,
            centre,
            there,
            in_world,
            edits,
            tops,
            slots,
            ground,
            adj,
            two_squares: different.len() == 2,
            four_squares: different.len() == 4,
        }
    }
}

/// Picks a single-voxel lamp edit strictly inside a loaded edge-only chunk (`|dx|+|dy|+|dz| == 2`) that shines through
/// a naturally open bridge voxel in `adj` into a mixed cell of `centre`. Aligning the lamp with a cell midpoint
/// (`4*c + 2`) both lights centre's facets and commonly triggers `blends_too_dark`.
fn pick_edge_lamp(
    raw_blocks: &[Option<Box<Blocks>>],
    ground: &ChunkGround,
    there: u32,
    table: &MorkBlockTable,
    turn: usize,
) -> Vec<Edit> {
    let mixed = !(ground.solid_cells() | ground.open_cells());
    if mixed == 0 {
        return Vec::new();
    }
    let Some(centre_blocks) = raw_blocks[neighbour(0, 0, 0)].as_deref() else {
        return Vec::new();
    };
    let edges: Vec<[i32; 3]> = (0..NEIGHBOURS).map(neighbour_offset).filter(|&d| lies_along_an_edge(d)).collect();
    let is_open = |blocks: &Blocks, p: [usize; 3]| !table.opaque(blocks[local_index(p[0], p[1], p[2])].block());
    // Try preferring a mixed cell right along the edge first, then any open edge voxel.
    for require_mixed_cell in [true, false] {
        for shift in 0..edges.len() {
            let d = edges[(turn + shift) % edges.len()];
            let edge_n = neighbour(d[0], d[1], d[2]);
            if there >> edge_n & 1 == 0 {
                continue;
            }
            let a0 = (0..3).find(|&a| d[a] == 0).expect("one zero axis");
            let a1 = (a0 + 1) % 3;
            let a2 = (a0 + 2) % 3;
            let mut f1_d = [0i32; 3];
            f1_d[a1] = d[a1];
            let mut f2_d = [0i32; 3];
            f2_d[a2] = d[a2];
            let f1 = raw_blocks[neighbour(f1_d[0], f1_d[1], f1_d[2])].as_deref();
            let f2 = raw_blocks[neighbour(f2_d[0], f2_d[1], f2_d[2])].as_deref();
            let c1 = if d[a1] < 0 { 0usize } else { CHUNK_CELLS - 1 };
            let c2 = if d[a2] < 0 { 0usize } else { CHUNK_CELLS - 1 };
            for cs in 0..CHUNK_CELLS {
                let c0 = (turn / 12 + cs) % CHUNK_CELLS;
                let mut cell = [0usize; 3];
                cell[a0] = c0;
                cell[a1] = c1;
                cell[a2] = c2;
                let ci = cell[0] + CHUNK_CELLS * (cell[2] + CHUNK_CELLS * cell[1]);
                if require_mixed_cell && mixed >> ci & 1 == 0 {
                    continue;
                }
                for off in [2usize, 1, 3, 0] {
                    let t = c0 * CELL_VOXELS + off;
                    let mut entry = [0usize; 3];
                    entry[a0] = t;
                    entry[a1] = if d[a1] < 0 { 0 } else { EDGE - 1 };
                    entry[a2] = if d[a2] < 0 { 0 } else { EDGE - 1 };
                    if !is_open(centre_blocks, entry) {
                        continue;
                    }
                    let mut b1 = entry;
                    b1[a1] = if d[a1] < 0 { EDGE - 1 } else { 0 };
                    let mut b2 = entry;
                    b2[a2] = if d[a2] < 0 { EDGE - 1 } else { 0 };
                    let bridge_open = f1.is_some_and(|b| is_open(b, b1)) || f2.is_some_and(|b| is_open(b, b2));
                    if !bridge_open {
                        continue;
                    }
                    let mut low = [0usize; 3];
                    low[a0] = EDGE + t;
                    low[a1] = if d[a1] < 0 { EDGE - 1 } else { 2 * EDGE };
                    low[a2] = if d[a2] < 0 { EDGE - 1 } else { 2 * EDGE };
                    return vec![Edit { low, size: [1, 1, 1], word: word(LAMPS[0].0, RampMode::Default) }];
                }
            }
        }
    }
    Vec::new()
}

/// Neighbours left out in ordinary land (`in_world == ALL_NEIGHBOURS`): strictly one side, strictly one edge, one
/// whole 9-chunk layer, or a random subset, leaving most neighbourhoods whole.
fn left_out_ordinary(draw: &mut Draw, ordinary_turn: usize) -> u32 {
    let beside = |draw: &mut Draw, count: usize| loop {
        let offset = neighbour_offset(draw.within(0, NEIGHBOURS as i64 - 1) as usize);
        if offset.iter().filter(|&&d| d != 0).count() == count {
            return offset;
        }
    };
    let bit = |[x, y, z]: [i32; 3]| 1_u32 << neighbour(x, y, z);
    match ordinary_turn % 10 {
        1 => bit(beside(draw, 1)),
        3 => bit(beside(draw, 2)),
        5 => {
            let side = beside(draw, 1);
            let in_layer = |n: &usize| (0..3).all(|a| side[a] == 0 || neighbour_offset(*n)[a] == side[a]);
            (0..NEIGHBOURS).filter(in_layer).fold(0_u32, |bits, n| bits | 1 << n)
        }
        8 => draw.within(0, i64::from(ALL_NEIGHBOURS)) as u32 & !(1 << neighbour(0, 0, 0)),
        _ => 0,
    }
}

/// Classifies `centre` on `built` for steepness, tunnel, and mouth (matching `chosen::Built::node_kinds`).
fn ground_flags(built: &Built, centre: ChunkPos) -> (bool, bool, bool) {
    let low = centre.voxel(0);
    let [low_x, low_y, low_z] = [low.x, low.y, low.z].map(i64::from);
    let side = NODES_A_SIDE as i64;
    let view = built.view();
    let feet: Vec<_> = (0..side)
        .map(|z| {
            std::array::from_fn::<_, NODES_A_SIDE, _>(|x| {
                view.past.foot(view.list, &built.ground.map, built.seed, low_x + CELL * x as i64, low_z + CELL * z)
            })
        })
        .collect();
    let nodes = || feet.iter().flatten().flat_map(|foot| (0..side).map(move |y| (foot, low_y + CELL * y)));
    let is_bored = |&(foot, y): &(&mork_core::world::map::Foot, i64)| foot.ground > y * Q && foot.depth(y) <= 0;
    let tunnel = nodes().any(|node| is_bored(&node));
    let mouth = tunnel && nodes().any(|(foot, y)| foot.ground <= y * Q);
    let steep_pair = |a: &mork_core::world::map::Foot, b: &mork_core::world::map::Foot| {
        let (least, most) = (a.ground.min(b.ground), a.ground.max(b.ground));
        most - least > CELL * Q * 6 / 5 && least < (low_y + EDGE as i64) * Q && most > low_y * Q
    };
    let along_x = feet.iter().any(|row| row.windows(2).any(|two| steep_pair(&two[0], &two[1])));
    let along_z = feet.windows(2).any(|rows| (0..NODES_A_SIDE).any(|x| steep_pair(&rows[0][x], &rows[1][x])));
    (along_x || along_z, tunnel, mouth)
}

/// Whether unit voxel `(lx, ly, lz)` inside a cell with corner depths `d` crosses `depth == 0` (so its natural facet
/// calls `natural_block`). Matches `uniform_cell_block` in `core/src/world/mesh/facets.rs`.
fn voxel_crosses(depths: &[i16; 8], lx: usize, ly: usize, lz: usize) -> bool {
    const FIRST: [usize; 6] = [0, 0, 2, 1, 1, 2];
    const NEXT: [usize; 6] = [1, 2, 0, 0, 2, 1];
    let corner_depth = |pt: [i32; 3]| {
        let tet = (0..6)
            .find(|&tet| {
                let (ax0, ax1, ax2) = (FIRST[tet], NEXT[tet], 3 - FIRST[tet] - NEXT[tet]);
                pt[ax0] >= pt[ax1] && pt[ax1] >= pt[ax2]
            })
            .expect("Kuhn tet");
        let (ax0, ax1, ax2) = (FIRST[tet], NEXT[tet], 3 - FIRST[tet] - NEXT[tet]);
        let (c1, c2) = (1usize << ax0, (1usize << ax0) | (1usize << ax1));
        let mut grad = [0i32; 3];
        grad[ax0] = i32::from(depths[c1]) - i32::from(depths[0]);
        grad[ax1] = i32::from(depths[c2]) - i32::from(depths[c1]);
        grad[ax2] = i32::from(depths[7]) - i32::from(depths[c2]);
        i64::from(depths[0]) * 4
            + i64::from(grad[0]) * i64::from(pt[0])
            + i64::from(grad[1]) * i64::from(pt[1])
            + i64::from(grad[2]) * i64::from(pt[2])
    };
    let (mut any_pos, mut any_nonpos) = (false, false);
    for dy in 0..2 {
        for dz in 0..2 {
            for dx in 0..2 {
                if corner_depth([(lx + dx) as i32, (ly + dy) as i32, (lz + dz) as i32]) > 0 {
                    any_pos = true;
                } else {
                    any_nonpos = true;
                }
            }
        }
    }
    any_pos && any_nonpos
}

/// Counts genuine slivers (surface-crossing voxels with `!filled`) in mixed cells of `around.ground`: owned by a
/// voxel in the same chunk, or owned by a voxel in another chunk.
fn sliver_ownership(around: &MeshAround, volume: &LightVolume) -> (bool, bool) {
    let mixed = !(around.ground.solid_cells() | around.ground.open_cells());
    if mixed == 0 {
        return (false, false);
    }
    let adj_ground = AdjacentGround { centre: around.centre, ground: &around.ground, adj: around.adj_refs() };
    let base = around.centre.voxel(0);
    let read_vol = |pos: VoxelPos| {
        let [rx, ry, rz] = [pos.x - base.x, pos.y - base.y, pos.z - base.z];
        if !(-1..=16).contains(&rx) || !(-1..=16).contains(&ry) || !(-1..=16).contains(&rz) {
            return None;
        }
        Some(volume.id(volume_index(
            (CENTRE as i32 + rx) as usize,
            (CENTRE as i32 + ry) as usize,
            (CENTRE as i32 + rz) as usize,
        )))
    };
    let (mut beside, mut other_chunk) = (false, false);
    for ci in 0..CELLS {
        if mixed >> ci & 1 == 0 {
            continue;
        }
        let d = around.ground.cell_depths(ci);
        let cx = ci % CHUNK_CELLS;
        let cz = ci / CHUNK_CELLS % CHUNK_CELLS;
        let cy = ci / (CHUNK_CELLS * CHUNK_CELLS);
        for ly in 0..CELL_VOXELS {
            for lz in 0..CELL_VOXELS {
                for lx in 0..CELL_VOXELS {
                    let v = [cx * CELL_VOXELS + lx, cy * CELL_VOXELS + ly, cz * CELL_VOXELS + lz];
                    if around.ground.filled(v) || !voxel_crosses(&d, lx, ly, lz) {
                        continue;
                    }
                    let world_v = VoxelPos::new(base.x + v[0] as i32, base.y + v[1] as i32, base.z + v[2] as i32);
                    let owner = sliver_owner(&adj_ground, world_v);
                    if let SliverOwner::Owned(at) = owner
                        && at != world_v
                        && sliver_block(owner, read_vol).is_some()
                    {
                        if at.chunk() == around.centre {
                            beside = true;
                        } else {
                            other_chunk = true;
                        }
                        if beside && other_chunk {
                            return (true, true);
                        }
                    }
                }
            }
        }
    }
    (beside, other_chunk)
}

/// Checks whether any cell in `around` was split ONLY because `blends_too_dark` fired, by comparing geometry against
/// meshing with an evenly lit volume (same voxel IDs, all non-opaque and zero emission, `NO_TOP` tops).
fn split_only_for_light(
    around: &MeshAround,
    real_quads: &[Quad],
    even_table: &MorkBlockTable,
    even_volume: &mut LightVolume,
    mesher: &mut Mesher,
    even_quads: &mut Vec<Quad>,
) -> bool {
    if real_quads.is_empty() {
        return false;
    }
    let no_tops = [NO_TOP; AREA];
    even_volume.begin(around.centre, [&no_tops; NEIGHBOUR_COLUMNS]);
    around.lay(even_volume, even_table);
    let adj = around.adj_refs();
    let built = &around.built;
    let sliver = |v, held: &HeldSides<'_>| {
        generated_sliver_block(&built.worldgen, &built.ground.map, built.view(), built.seed, v, held)
    };
    mesher.mesh_faceted(even_volume, &around.ground, adj, sliver, 0, even_quads);
    if real_quads.len() != even_quads.len() {
        return true;
    }
    real_quads
        .iter()
        .zip(even_quads.iter())
        .any(|(a, b)| a.facet_cell() != b.facet_cell() || a.facet_verts() != b.facet_verts())
}

#[derive(Default, Debug)]
struct Tally {
    chunks: usize,
    seeds: BTreeSet<u64>,
    steep: usize,
    tunnel: usize,
    mouth: usize,
    overhang: usize,
    overhang_any: usize,
    split_for_light: usize,
    sliver_beside: usize,
    sliver_other_chunk: usize,
    sliver_generated: usize,
    border: usize,
    corner: usize,
    no_side: usize,
    no_edge: usize,
    no_layer: usize,
    rim: usize,
    rim_y: usize,
    rim_xz: usize,
    edge_lamp: usize,
    no_face: usize,
    afar_checked: usize,
}

impl Tally {
    fn hold(&self, count: usize) -> Result<(), Box<dyn Error>> {
        eprintln!(
            "{} chunks over {} seeds (afar verified on {} non-empty chunks)",
            self.chunks,
            self.seeds.len(),
            self.afar_checked
        );
        let items = [
            ("steep", self.steep),
            ("tunnel", self.tunnel),
            ("mouth (light falling off)", self.mouth),
            ("overhang (dominant -y)", self.overhang),
            ("split_for_light", self.split_for_light),
            ("sliver_beside", self.sliver_beside),
            ("sliver_other_chunk", self.sliver_other_chunk),
            ("sliver_generated", self.sliver_generated),
            ("border (TwoSquares)", self.border),
            ("corner (FourSquares)", self.corner),
            ("no_side (ordinary)", self.no_side),
            ("no_edge (ordinary)", self.no_edge),
            ("no_layer (ordinary)", self.no_layer),
            ("rim", self.rim),
            ("edge_lamp", self.edge_lamp),
        ];
        for (name, n) in items {
            eprintln!("  {name}: {n}");
        }
        eprintln!("  overhang (any -y tilt): {}", self.overhang_any);
        eprintln!("  rim_y: {}, rim_xz: {}", self.rim_y, self.rim_xz);
        eprintln!("  no_face: {}", self.no_face);

        if count < 2_000 {
            eprintln!("too few chunks ({count} < 2000) to judge full counts");
            return Ok(());
        }
        if self.seeds.len() < 5 {
            return Err(format!("only {} seeds, at least 5 wanted", self.seeds.len()).into());
        }
        if self.afar_checked < FAR_CHECK_TARGET {
            return Err(
                format!("afar checked only {} chunks, at least {FAR_CHECK_TARGET} wanted", self.afar_checked).into()
            );
        }
        let least = 100 * count / 2_000;
        for (name, n) in items {
            if n < least {
                return Err(format!("{n} chunks are {name}, where at least {least} are wanted").into());
            }
        }
        let most_empty = 100 * count / 2_000;
        if self.no_face > most_empty {
            return Err(format!("{} chunks have no face, at most {most_empty} allowed", self.no_face).into());
        }
        Ok(())
    }
}

fn percentiles(label: &str, counts: &mut [usize]) {
    if counts.is_empty() {
        eprintln!("quads ({label}): empty");
        return;
    }
    counts.sort_unstable();
    let n = counts.len();
    let at = |num: usize, den: usize| counts[(n * num / den).min(n - 1)];
    eprintln!(
        "quads ({label}, n={n}): median={}, p99={}, p99.9={}, max={}",
        counts[n / 2],
        at(99, 100),
        at(999, 1000),
        counts[n - 1]
    );
}

fn run_job(
    around: &MeshAround,
    table: &MorkBlockTable,
    volume: &mut LightVolume,
    mesher: &mut Mesher,
    level: usize,
    quads: &mut Vec<Quad>,
) -> usize {
    let calls = Cell::new(0usize);
    around.begin(volume);
    around.lay(volume, table);
    if Mesher::has_faces_faceted(volume, &around.ground) {
        volume.flood(table);
        let adj = around.adj_refs();
        let built = &around.built;
        let sliver = |v, held: &HeldSides<'_>| {
            calls.set(calls.get() + 1);
            generated_sliver_block(&built.worldgen, &built.ground.map, built.view(), built.seed, v, held)
        };
        mesher.mesh_faceted(volume, &around.ground, adj, sliver, level, quads);
    } else {
        quads.clear();
    }
    calls.get()
}

/// The block table for natural ground: `around::table()`, with any non-cube block in `1..=30` (which random maps in
/// `core/examples/maps/mod.rs` draw from) turned into a plain cube, matching `BlocksContent::generated_id`
/// (`core/src/content/blocks.rs`), which refuses ladders and shapes in generated ground.
fn mesh_table() -> Result<MorkBlockTable, Box<dyn Error>> {
    let mut table = table()?;
    for id in 1..=30usize {
        if table.blocks[id].shape != MORK_SHAPE_CUBE {
            table.blocks[id] = MorkBlock { opaque: 1, solid: 1, ..MorkBlock::default() };
        }
    }
    Ok(table)
}
fn make_even_table(table: &MorkBlockTable) -> MorkBlockTable {
    let mut even = *table;
    for block in &mut even.blocks[..even.kinds as usize] {
        block.opaque = 0;
        block.emission = 0;
    }
    even
}

struct Collector<'a, F> {
    count: usize,
    table: &'a MorkBlockTable,
    even_table: MorkBlockTable,
    check_details: bool,
    squares: Squares,
    draw: Draw,
    volume: LightVolume,
    even_volume: LightVolume,
    mesher: Mesher,
    quads: Vec<Quad>,
    far1: Vec<Quad>,
    far2: Vec<Quad>,
    even_quads: Vec<Quad>,
    tally: Tally,
    had: BTreeSet<(usize, u64, [i32; 3])>,
    last_map: Option<Rc<Ground>>,
    last_square: Option<(usize, u64, Square)>,
    ordinary_turn: usize,
    corner_turn: usize,
    lamp_turn: usize,
    max_empty: usize,
    all_counts: Vec<usize>,
    surface_counts: Vec<usize>,
    afar_err: Option<String>,
    each: F,
}

impl<F: FnMut(&Rc<Built>, bool, bool, MeshAround, &[Quad])> Collector<'_, F> {
    fn done(&self) -> bool {
        self.tally.chunks >= self.count || self.afar_err.is_some()
    }

    fn verify_afar(&mut self, around: &MeshAround) -> bool {
        if self.quads.is_empty() || self.tally.afar_checked >= FAR_CHECK_TARGET {
            return true;
        }
        let adj = around.adj_refs();
        let b = &around.built;
        let sliver =
            |v, held: &HeldSides<'_>| generated_sliver_block(&b.worldgen, &b.ground.map, b.view(), b.seed, v, held);
        self.mesher.mesh_faceted(&self.volume, &around.ground, adj, sliver, 1, &mut self.far1);
        self.mesher.mesh_faceted(&self.volume, &around.ground, adj, sliver, 2, &mut self.far2);
        if self.far1 != self.quads {
            self.afar_err = Some(format!(
                "afar level 1 differed from level 0 at {:?} ({} vs {} quads)",
                around.centre,
                self.far1.len(),
                self.quads.len()
            ));
            return false;
        }
        if self.far2 != self.quads {
            self.afar_err = Some(format!(
                "afar level 2 differed from level 0 at {:?} ({} vs {} quads)",
                around.centre,
                self.far2.len(),
                self.quads.len()
            ));
            return false;
        }
        self.tally.afar_checked += 1;
        true
    }

    fn record_details(&mut self, around: &MeshAround, is_ordinary: bool, sliver_calls: usize) {
        let centre = around.centre;
        let (steep, tunnel, mouth_geo) = ground_flags(&around.built, centre);
        let mut has_fallen_sky = false;
        let mut has_dark_sky = false;
        let mut has_overhang = false;
        let mut has_overhang_any = false;
        let mut max_block = 0u8;
        for q in &self.quads {
            if q.face() == 2 {
                has_overhang = true;
            }
            if q.facings() & (1 << 2) != 0 {
                has_overhang_any = true;
            }
            for l in q.facet_lights() {
                let s = l >> 4;
                let bl = l & 0x0f;
                if (1..=14).contains(&s) {
                    has_fallen_sky = true;
                }
                if s == 0 {
                    has_dark_sky = true;
                }
                if bl > max_block {
                    max_block = bl;
                }
            }
        }
        let (sliver_beside, sliver_other) = sliver_ownership(around, &self.volume);
        let split_dark = split_only_for_light(
            around,
            &self.quads,
            &self.even_table,
            &mut self.even_volume,
            &mut self.mesher,
            &mut self.even_quads,
        );

        let lacks = |n: usize| (around.in_world & !around.there) >> n & 1 == 1;
        let along = |c: usize| move |n: &usize| neighbour_offset(*n).iter().filter(|&&d| d != 0).count() == c;
        let is_layer = |axis: usize, side: i32| (0..NEIGHBOURS).filter(move |&n| neighbour_offset(n)[axis] == side);
        let has_layer = (0..3).any(|a| [-1, 1].into_iter().any(|s| is_layer(a, s).all(lacks)));
        let missing_sides = (0..NEIGHBOURS).filter(along(1)).filter(|n| lacks(*n)).count();
        let missing_edges = (0..NEIGHBOURS).filter(along(2)).filter(|n| lacks(*n)).count();

        let rim_y = !offset_by(centre, 4).in_world() || !offset_by(centre, 22).in_world();
        let rim_xz = [10, 12, 14, 16].into_iter().any(|n| !offset_by(centre, n).in_world());

        // Check that the edge lamp actually lit centre's facets (ignore any glowing ground block in the volume).
        let lamp_vol = around.edits.first().map(|e| volume_index(e.low[0], e.low[1], e.low[2]));
        let has_other_emitter =
            (0..VOXELS).any(|v| Some(v) != lamp_vol && self.table.blocks[usize::from(self.volume.id(v))].emission > 0);
        let lit_by_edge_lamp = !around.edits.is_empty() && !has_other_emitter && max_block > 0;

        self.tally.seeds.insert(around.built.seed);
        self.tally.steep += usize::from(steep);
        self.tally.tunnel += usize::from(tunnel && (has_dark_sky || !mouth_geo));
        self.tally.mouth += usize::from(mouth_geo && has_fallen_sky);
        self.tally.overhang += usize::from(has_overhang);
        self.tally.overhang_any += usize::from(has_overhang_any);
        self.tally.split_for_light += usize::from(split_dark);
        self.tally.sliver_beside += usize::from(sliver_beside);
        self.tally.sliver_other_chunk += usize::from(sliver_other);
        self.tally.sliver_generated += usize::from(sliver_calls > 0);
        self.tally.border += usize::from(around.two_squares);
        self.tally.corner += usize::from(around.four_squares);
        if is_ordinary {
            self.tally.no_side += usize::from(missing_sides == 1 && !has_layer);
            self.tally.no_edge += usize::from(missing_edges == 1 && !has_layer);
            self.tally.no_layer += usize::from(has_layer);
        }
        self.tally.rim += usize::from(rim_y || rim_xz);
        self.tally.rim_y += usize::from(rim_y);
        self.tally.rim_xz += usize::from(rim_xz);
        self.tally.edge_lamp += usize::from(lit_by_edge_lamp);
        self.tally.no_face += usize::from(self.quads.is_empty());

        self.all_counts.push(self.quads.len());
        if !self.quads.is_empty() {
            self.surface_counts.push(self.quads.len());
        }
    }

    fn accept(&mut self, built: &Rc<Built>, centre: ChunkPos, force_non_empty: bool, want_lamp: bool) -> bool {
        if self.done() || !centre.in_world() {
            return false;
        }
        let key = (Rc::as_ptr(&built.ground) as usize, built.seed, [centre.x, centre.y, centre.z]);
        if self.had.contains(&key) {
            return false;
        }
        let in_world =
            (0..NEIGHBOURS).filter(|&n| offset_by(centre, n).in_world()).fold(0_u32, |bits, n| bits | 1 << n);
        let is_ordinary = in_world == ALL_NEIGHBOURS;
        let out_mask = if is_ordinary { left_out_ordinary(&mut self.draw, self.ordinary_turn) } else { 0 };
        let try_lamp = want_lamp || (self.lamp_turn % 3 == 1);
        let around = MeshAround::build(centre, &mut self.squares, self.table, out_mask, try_lamp, self.lamp_turn);
        let sliver_calls = run_job(&around, self.table, &mut self.volume, &mut self.mesher, 0, &mut self.quads);
        if self.quads.is_empty() && (force_non_empty || self.tally.no_face >= self.max_empty) {
            return false;
        }
        self.had.insert(key);
        if is_ordinary {
            self.ordinary_turn += 1;
        }
        self.lamp_turn += 1;

        if self.check_details {
            // Step 7: assert natural ground from afar (level 1 and level 2) is drawn identically to near by (level 0).
            if !self.verify_afar(&around) {
                return false;
            }
            self.record_details(&around, is_ordinary, sliver_calls);
        }

        let new_map = !self.last_map.as_ref().is_some_and(|m| Rc::ptr_eq(m, &around.built.ground));
        let sq_key = (Rc::as_ptr(&around.built.ground) as usize, around.built.seed, around.built.square);
        let new_square = self.last_square != Some(sq_key);
        self.last_map = Some(Rc::clone(&around.built.ground));
        self.last_square = Some(sq_key);
        let built_for_cb = Rc::clone(&around.built);
        self.tally.chunks += 1;
        (self.each)(&built_for_cb, new_map, new_square, around, &self.quads);
        true
    }

    fn visit_chosen(&mut self, built: &Rc<Built>, new_square: bool, chunk: &chosen::Chunk) {
        if self.done() {
            return;
        }
        if new_square {
            self.squares.reset(built);
        }
        if self.tally.chunks % 11 == 10 {
            let ct = self.corner_turn;
            for k in 0..4 {
                let c = corner(built, ct + k, self.table);
                if self.accept(built, c, true, false) {
                    self.corner_turn += 1;
                    break;
                }
            }
        }
        if self.done() {
            return;
        }
        let at = chunk.at;
        self.accept(built, at, false, false);
        if chunk.is(chosen::Kind::Mouth) && !self.done() {
            for [dx, dy, dz] in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, 1, 0], [0, -1, 0]] {
                let near = ChunkPos::new(at.x + dx, at.y + dy, at.z + dz);
                if square_of(near) == built.square && near.in_world() && ground_flags(built, near).2 {
                    self.accept(built, near, true, false);
                }
            }
        }
        self.expand_rim(built, at);
    }

    fn expand_rim(&mut self, built: &Rc<Built>, at: ChunkPos) {
        let is_y_rim = at.y * EDGE as i32 == MIN_Y || (at.y + 1) * EDGE as i32 == MAX_Y;
        let is_xz_rim = at.x.unsigned_abs() == MAX_CHUNK_XZ || at.z.unsigned_abs() == MAX_CHUNK_XZ;
        if !(is_y_rim || is_xz_rim) || self.done() {
            return;
        }
        let dirs: &[[i32; 2]] = if at.x.unsigned_abs() == MAX_CHUNK_XZ {
            &[[0, 1], [0, -1], [0, 2], [0, -2]]
        } else if at.z.unsigned_abs() == MAX_CHUNK_XZ {
            &[[1, 0], [-1, 0], [2, 0], [-2, 0]]
        } else {
            &[[1, 0], [-1, 0], [0, 1], [0, -1]]
        };
        let mut added = 0usize;
        for &[dx, dz] in dirs {
            if added >= 2 || self.done() {
                break;
            }
            let col = ColumnPos::new(at.x + dx, at.z + dz);
            let (vx, vz) = col.voxel_column(0);
            if square_of_voxel(vx, vz) != built.square {
                continue;
            }
            let cy = if is_y_rim {
                at.y
            } else {
                let top = tops_of(built, col, self.table)[EDGE * 8 + 8];
                top.div_euclid(EDGE as i32)
            };
            let cand = ChunkPos::new(col.x, cy, col.z);
            if cand.in_world() && self.accept(built, cand, true, false) {
                added += 1;
            }
        }
    }
}

/// Builds `count` unmarked natural-ground neighbourhoods, verifying afar equality on at least 200 non-empty chunks,
/// asserting all required counts at `count >= 2000`, and handing each accepted neighbourhood to `each`.
fn collect(
    count: usize,
    table: &MorkBlockTable,
    check_details: bool,
    each: impl FnMut(&Rc<Built>, bool, bool, MeshAround, &[Quad]),
) -> Result<(), Box<dyn Error>> {
    let mut state = Collector {
        count,
        table,
        even_table: make_even_table(table),
        check_details,
        squares: Squares::new(),
        draw: Draw::new(),
        volume: LightVolume::new(),
        even_volume: LightVolume::new(),
        mesher: Mesher::new(),
        quads: Vec::new(),
        far1: Vec::new(),
        far2: Vec::new(),
        even_quads: Vec::new(),
        tally: Tally::default(),
        had: BTreeSet::new(),
        last_map: None,
        last_square: None,
        ordinary_turn: 0,
        corner_turn: 0,
        lamp_turn: 0,
        max_empty: (count / 30).min(80),
        all_counts: Vec::with_capacity(count),
        surface_counts: Vec::with_capacity(count),
        afar_err: None,
        each,
    };

    // Pool slightly larger than `count` so skipping excess empty chunks still fills `count` in one deterministic pass.
    let pool = count + count / 3 + 64;
    chosen::chunks(pool, &chosen::RARE, |built, _new_map, new_square, chunk| {
        state.visit_chosen(built, new_square, &chunk);
    })?;

    if let Some(err) = state.afar_err {
        return Err(err.into());
    }
    if state.tally.chunks < count {
        return Err(format!("only collected {} of {count} chunks", state.tally.chunks).into());
    }
    if check_details {
        state.tally.hold(count)?;
        percentiles("near the surface (non-empty)", &mut state.surface_counts);
        percentiles("over all recorded", &mut state.all_counts);
    }
    Ok(())
}

fn write(file: &str, count: usize) -> Result<(), Box<dyn Error>> {
    let table = mesh_table()?;
    let mut out = table_numbers(&table);
    collect(count, &table, true, |built, new_map, new_square, around, quads| {
        out.extend([new_map, new_square].map(i64::from));
        if new_map {
            out.extend(built.ground.numbers());
        }
        if new_square {
            out.extend([built.seed as i64, built.square[0], built.square[1]]);
        }
        out.extend(around.numbers());
        let (pages, headers_hash) = pages_and_digest(around.centre, quads);
        out.extend([quads.len() as i64, quads_digest(quads), pages as i64, headers_hash]);
    })?;
    maps::write(file, out)
}

fn fold_result(mut sum: u64, quads: &[Quad], volume: &LightVolume) -> u64 {
    sum = sum.wrapping_add(quads.len() as u64);
    if quads.is_empty() {
        for v in [VOXELS / 2, VOXELS / 3, usize::try_from(sum % VOXELS as u64).unwrap_or(0)] {
            sum = sum.wrapping_add(laid_at(volume, v) + (u64::from(volume.light(v)) << 24));
        }
    } else {
        for q in quads {
            let w =
                u64::from(q.0[0]) ^ (u64::from(q.0[1]) << 16) ^ (u64::from(q.0[2]) << 32) ^ (u64::from(q.0[3]) << 48);
            sum = sum.wrapping_add(w);
        }
    }
    sum
}

fn time(count: usize, passes: usize) -> Result<(), Box<dyn Error>> {
    let table = mesh_table()?;
    let mut all = Vec::with_capacity(count);
    collect(count, &table, false, |_, _, _, around, _| all.push(around))?;
    let (mut volume, mut mesher, mut quads, mut sum) =
        (LightVolume::new(), Mesher::new(), Vec::with_capacity(4096), 0_u64);
    let mut samples = Vec::with_capacity(count * passes);
    for _ in 0..passes {
        for around in &all {
            let start = Instant::now();
            let around = hint::black_box(around);
            around.begin(&mut volume);
            around.lay(&mut volume, &table);
            if Mesher::has_faces_faceted(&volume, &around.ground) {
                volume.flood(&table);
                let adj = around.adj_refs();
                let built = &around.built;
                let sliver = |v, held: &HeldSides<'_>| {
                    generated_sliver_block(&built.worldgen, &built.ground.map, built.view(), built.seed, v, held)
                };
                mesher.mesh_faceted(&volume, &around.ground, adj, sliver, 0, &mut quads);
            } else {
                quads.clear();
            }
            samples.push(start.elapsed().as_nanos());
            sum = fold_result(sum, &quads, &volume);
        }
    }
    for sample in samples {
        println!("{sample}");
    }
    println!("sum {sum}");
    Ok(())
}

/// Measures quad counts on real-map columns over full 3D vertical spans (`top_cy - 6..=top_cy + 6`, matching a
/// player's vertical view window) across distinct squares/seeds so loading can size its rooms for both surface chunks
/// and the full 3D view volume.
fn stats(columns_target: usize) -> Result<(), Box<dyn Error>> {
    let table = mesh_table()?;
    let mut squares = Squares::new();
    let mut volume = LightVolume::new();
    let mut mesher = Mesher::new();
    let mut quads = Vec::new();
    let mut surface = Vec::new();
    let mut all = Vec::new();
    let mut seen_cols: BTreeSet<(usize, u64, i32, i32)> = BTreeSet::new();
    let mut done_cols = 0usize;
    let pool = columns_target * 2 + 32;
    chosen::chunks(pool, &[], |built, _new_map, new_square, chunk| {
        if done_cols >= columns_target {
            return;
        }
        if new_square {
            squares.reset(built);
        }
        let col = chunk.at.column();
        let key = (Rc::as_ptr(&built.ground) as usize, built.seed, col.x, col.z);
        if !seen_cols.insert(key) {
            return;
        }
        done_cols += 1;
        let tops = tops_of(built, col, &table);
        let top = tops[EDGE * 8 + 8];
        let base_cy = if top == NO_TOP { chunk.at.y } else { top.div_euclid(EDGE as i32) };
        for dy in -6..=6 {
            let at = ChunkPos::new(col.x, base_cy + dy, col.z);
            if !at.in_world() {
                continue;
            }
            let around = MeshAround::build(at, &mut squares, &table, 0, false, 0);
            run_job(&around, &table, &mut volume, &mut mesher, 0, &mut quads);
            all.push(quads.len());
            if !quads.is_empty() {
                surface.push(quads.len());
            }
        }
    })?;
    eprintln!("real-map 3D columns ({done_cols} columns, +/-6 chunks vertically):");
    percentiles("near the surface (quads > 0)", &mut surface);
    percentiles("over all chunks in view column", &mut all);
    Ok(())
}
