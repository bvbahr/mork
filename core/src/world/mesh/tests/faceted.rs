//! Tests of the zero-alloc faceted-ground mesher (`Mesher::mesh_faceted` and
//! `Mesher::has_faces_faceted`) on hand-crafted scenes: slope, crest with mixed road/turf blocks,
//! dug hole through a chunk border, house wall in a hill, tunnel roof, sliver-only chunk, and
//! coarse buildings.

use std::collections::BTreeMap;

use super::carried_picture::{facet_vertex, vertex};
use super::*;
use crate::movement::facets::{CELL_VOXELS, ChunkGround, NODES, NODES_A_SIDE};
use crate::world::block::{MORK_SHAPE_CUBE, MorkBlock, MorkBlockTable};
use crate::world::coords::{column_index, local_index};
use crate::world::ground::chunk_ground_from;
use crate::world::light::ColumnTops;
use mork_test_support::thread_allocations;

const Q: i32 = 256;
const ADJ: [[i32; 3]; 6] = [[-1, 0, 0], [1, 0, 0], [0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1]];

const GRASS: MorkBlockId = 1;
const STONE: MorkBlockId = 2;
const ROAD: MorkBlockId = 3;
const WALL: MorkBlockId = 4;
const LADDER: MorkBlockId = 5;

fn palette() -> MorkBlockTable {
    let block = |opaque, solid, shape| MorkBlock { opaque, emission: 0, solid, shape, ramp_length: 0, own_slopes: 0 };
    let mut table = MorkBlockTable { kinds: 6, ..MorkBlockTable::default() };
    table.blocks[usize::from(GRASS)] = block(1, 1, MORK_SHAPE_CUBE);
    table.blocks[usize::from(STONE)] = block(1, 1, MORK_SHAPE_CUBE);
    table.blocks[usize::from(ROAD)] = block(1, 1, MORK_SHAPE_CUBE);
    table.blocks[usize::from(WALL)] = block(1, 1, MORK_SHAPE_CUBE);
    table.blocks[usize::from(LADDER)] = block(0, 0, MORK_SHAPE_LADDER_FIRST);
    table
}

/// Evaluates `depth_fn(wx, wy, wz)` (world voxel coordinates) at the 125 cell corners of `chunk`.
fn nodes_from(chunk: ChunkPos, depth_fn: impl Fn(i32, i32, i32) -> i16) -> [i16; NODES] {
    let base = chunk.voxel(0);
    let mut nodes = [0i16; NODES];
    for y in 0..NODES_A_SIDE {
        for z in 0..NODES_A_SIDE {
            for x in 0..NODES_A_SIDE {
                let wx = base.x + (x * CELL_VOXELS) as i32;
                let wy = base.y + (y * CELL_VOXELS) as i32;
                let wz = base.z + (z * CELL_VOXELS) as i32;
                nodes[x + NODES_A_SIDE * (z + NODES_A_SIDE * y)] = depth_fn(wx, wy, wz);
            }
        }
    }
    nodes
}

/// Builds sampled voxels and matching `ChunkGround` for `chunk` from a depth function, surface
/// block chooser, and optional mark/block override per world voxel.
fn make_chunk(
    chunk: ChunkPos,
    table: &MorkBlockTable,
    depth_fn: &impl Fn(i32, i32, i32) -> i16,
    natural_block: &impl Fn(i32, i32, i32) -> MorkBlockId,
    override_voxel: &impl Fn(i32, i32, i32) -> Option<Voxel>,
) -> (chunk::Blocks, ChunkGround) {
    let nodes = nodes_from(chunk, depth_fn);
    let raw = ChunkGround::new(nodes);
    let mut blocks = air();
    let base = chunk.voxel(0);
    for i in 0..VOLUME {
        let (lx, ly, lz) = local_xyz(i);
        let (wx, wy, wz) = (base.x + lx as i32, base.y + ly as i32, base.z + lz as i32);
        blocks[i] = if let Some(v) = override_voxel(wx, wy, wz) {
            v
        } else if raw.filled([lx, ly, lz]) {
            Voxel::new(natural_block(wx, wy, wz), RampMode::Default).expect("fits")
        } else {
            Voxel::default()
        };
    }
    let ground = chunk_ground_from(nodes, &blocks, table);
    (*blocks, ground)
}

/// Decodes every drawn triangle of `quads` (both `Quad::facet` and plain `Quad::new`) into world
/// 1/64-voxel integer coordinates, keeping the exact shader decoding.
#[allow(clippy::float_arithmetic)]
fn world_triangles(chunk: ChunkPos, quads: &[Quad]) -> Vec<[[i32; 3]; 3]> {
    let base = [chunk.x * 16 * 64, chunk.y * 16 * 64, chunk.z * 16 * 64];
    let quant = |p: [f32; 3]| -> [i32; 3] { [0, 1, 2].map(|k| base[k] + (p[k] * 64.0).round() as i32) };
    let mut tris = Vec::new();
    for &q in quads {
        if q.is_ladder() {
            continue;
        }
        if q.is_facet() {
            let v = [0, 1, 2].map(|id| quant(facet_vertex(q, id).place));
            tris.push(v);
        } else {
            // Strip of 4 vertices: triangle (0, 1, 2) and triangle (2, 1, 3) (same winding as OpenGL strip!).
            let v = [0, 1, 2, 3].map(|id| {
                let vert = vertex(q, id, false);
                [
                    base[0] + vert.at[0] as i32 * 4,
                    base[1] + vert.at[1] as i32 * 4 + vert.rise as i32,
                    base[2] + vert.at[2] as i32 * 4,
                ]
            });
            tris.push([v[0], v[1], v[2]]);
            tris.push([v[2], v[1], v[3]]);
        }
    }
    tris
}

#[derive(Debug, Default)]
struct SurfaceCheck {
    triangles: usize,
    open: usize,
    twice: usize,
    degenerate: usize,
    where_open: Vec<([i32; 3], [i32; 3], i32)>,
}

/// Checks that `tris` across `chunks` form a closed manifold inside the bounding box `[low, high]`
/// (in 1/64-voxel world units): every interior edge is walked once each way (`open == 0`), no
/// triangle is duplicated (`twice == 0`), and no triangle has zero area (`degenerate == 0`).
fn check_closed(tris: &[[[i32; 3]; 3]], low: [i32; 3], high: [i32; 3]) -> SurfaceCheck {
    let mut walked: BTreeMap<([i32; 3], [i32; 3]), i32> = BTreeMap::new();
    let mut seen: BTreeMap<[[i32; 3]; 3], usize> = BTreeMap::new();
    let mut out = SurfaceCheck { triangles: tris.len(), ..SurfaceCheck::default() };
    for &t in tris {
        let e1 = [0, 1, 2].map(|k| i64::from(t[1][k] - t[0][k]));
        let e2 = [0, 1, 2].map(|k| i64::from(t[2][k] - t[0][k]));
        let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        if n == [0, 0, 0] {
            out.degenerate += 1;
        }
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            *walked.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
        }
        let mut sorted = t;
        sorted.sort_unstable();
        *seen.entry(sorted).or_default() += 1;
    }
    out.twice = seen.values().filter(|&&c| c > 1).count();
    let on_rim = |a: [i32; 3], b: [i32; 3]| {
        (0..3).any(|k| (a[k] == low[k] && b[k] == low[k]) || (a[k] == high[k] && b[k] == high[k]))
    };
    for (&(a, b), &way) in &walked {
        if way != 0 && !on_rim(a, b) {
            out.open += 1;
            if out.where_open.len() < 16 {
                out.where_open.push((a, b, way));
            }
        }
    }
    out
}

struct SceneMesh {
    per_chunk: Vec<(ChunkPos, Vec<Quad>)>,
    tris: Vec<[[i32; 3]; 3]>,
    allocs: u64,
}

/// Meshes a set of chunks `[min_cx..=max_cx]` × `[min_cy..=max_cy]` × `[min_cz..=max_cz]`, checking
/// zero allocations on every `mesh_faceted` call and returning all decoded triangles and quads.
fn mesh_scene(
    chunks: &[ChunkPos],
    depth_fn: &impl Fn(i32, i32, i32) -> i16,
    natural_block: &impl Fn(i32, i32, i32) -> MorkBlockId,
    override_voxel: &impl Fn(i32, i32, i32) -> Option<Voxel>,
    level: usize,
) -> SceneMesh {
    let table = palette();
    let mut map: BTreeMap<ChunkPos, (chunk::Blocks, ChunkGround)> = BTreeMap::new();
    for &c in chunks {
        for dy in -1..=1 {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let p = ChunkPos::new(c.x + dx, c.y + dy, c.z + dz);
                    map.entry(p).or_insert_with(|| make_chunk(p, &table, depth_fn, natural_block, override_voxel));
                }
            }
        }
    }
    let mut col_tops: BTreeMap<(i32, i32), ColumnTops> = BTreeMap::new();
    for (&pos, (blk, _)) in &map {
        let tops = col_tops.entry((pos.x, pos.z)).or_insert([NO_TOP; AREA]);
        let base_y = pos.y * EDGE as i32;
        for y in 0..EDGE {
            for z in 0..EDGE {
                for x in 0..EDGE {
                    if table.opaque(blk[x + EDGE * (z + EDGE * y)].block()) {
                        let wy = base_y + y as i32;
                        let ci = column_index(x, z);
                        if wy > tops[ci] {
                            tops[ci] = wy;
                        }
                    }
                }
            }
        }
    }
    let mut mesher = Mesher::new();
    let mut volume = LightVolume::new();
    let mut quads_buf = List::new(MAX_QUADS, Quad::default());
    let mut slot = vec![0u8; SLOT_BYTES];
    let empty_tops: ColumnTops = [NO_TOP; AREA];
    let mut per_chunk = Vec::new();
    let mut all_tris = Vec::new();
    let mut total_allocs = 0u64;
    for &c in chunks {
        let all_tops: [&ColumnTops; NEIGHBOUR_COLUMNS] = std::array::from_fn(|ci| {
            let [dx, dz] = crate::world::light::neighbour_column_offset(ci);
            col_tops.get(&(c.x + dx, c.z + dz)).unwrap_or(&empty_tops)
        });
        volume.begin(c, all_tops);
        for n in 0..NEIGHBOURS {
            let [dx, dy, dz] = neighbour_offset(n);
            let np = ChunkPos::new(c.x + dx, c.y + dy, c.z + dz);
            if let Some((b, _)) = map.get(&np) {
                store(b, &mut slot);
                volume.lay(n, blocks(&slot), &table);
            }
        }
        volume.flood(&table);
        let ground = &map[&c].1;
        let adj = ADJ.map(|[dx, dy, dz]| map.get(&ChunkPos::new(c.x + dx, c.y + dy, c.z + dz)).map(|(_, g)| g));
        let before = thread_allocations();
        mesher.mesh_faceted(&volume, ground, adj, |v, _| natural_block(v.x, v.y, v.z), level, &mut quads_buf);
        total_allocs += thread_allocations() - before;
        let produced: Vec<Quad> = quads_buf.to_vec();
        all_tris.extend(world_triangles(c, &produced));
        per_chunk.push((c, produced));
    }
    SceneMesh { per_chunk, tris: all_tris, allocs: total_allocs }
}

/// All five hand-crafted playable-ground scenes (slope + exact depth==0 plane, crest + road edge,
/// dug hole through a chunk border, house wall in a hill, tunnel roof) emit closed, watertight,
/// non-degenerate surfaces with zero heap allocations in `Mesher::mesh_faceted`.
#[test]
fn faceted_ground_scenes_are_closed_watertight_and_zero_alloc() {
    let two_x = [ChunkPos::new(0, 0, 0), ChunkPos::new(1, 0, 0)];
    let one = [ChunkPos::new(0, 0, 0)];
    let no_override = |_, _, _| None;

    // 1. Slope crossing a chunk border, hitting exact depth == 0 along a plane.
    {
        let depth = |x: i32, y: i32, z: i32| ((8 - y) * Q + (x - 16) * (Q / 4) + (z - 8) * (Q / 8)) as i16;
        let out = mesh_scene(&two_x, &depth, &|_, _, _| GRASS, &no_override, 0);
        assert_eq!(out.allocs, 0, "slope allocated");
        assert!(out.per_chunk.iter().all(|(_, q)| !q.is_empty()), "both slope chunks emit facets");
        let chk = check_closed(&out.tris, [0, 0, 0], [32 * 64, 16 * 64, 16 * 64]);
        assert!(chk.triangles > 0);
        assert_eq!((chk.open, chk.twice, chk.degenerate), (0, 0, 0), "slope: {chk:?}");
    }

    // 2. Crest (ridge) with a mixed road/grass strip across cells and chunk border.
    {
        let depth = |x: i32, y: i32, z: i32| {
            let ridge = 11 * Q - (x - 16).abs() * (Q / 2) - (z - 8).abs() * (Q / 4);
            (ridge - y * Q) as i16
        };
        let block = |x: i32, _y: i32, z: i32| if (6..10).contains(&z) && (8..24).contains(&x) { ROAD } else { GRASS };
        let out = mesh_scene(&two_x, &depth, &block, &no_override, 0);
        assert_eq!(out.allocs, 0, "crest allocated");
        let has_road = out.per_chunk.iter().flat_map(|(_, q)| q).any(|q| q.block() == ROAD);
        let has_grass = out.per_chunk.iter().flat_map(|(_, q)| q).any(|q| q.block() == GRASS);
        assert!(has_road && has_grass, "crest shows both road and grass");
        let chk = check_closed(&out.tris, [0, 0, 0], [32 * 64, 16 * 64, 16 * 64]);
        assert_eq!((chk.open, chk.twice, chk.degenerate), (0, 0, 0), "crest: {chk:?}");
    }

    // 3. Dug hole through a chunk border (cutting through x = 14..18 into sloped natural ground).
    {
        let depth = |x: i32, y: i32, _z: i32| ((10 - y) * Q + (x - 16) * (Q / 5)) as i16;
        let dug = |x: i32, y: i32, z: i32| {
            ((14..18).contains(&x) && (5..12).contains(&y) && (6..10).contains(&z))
                .then(|| Voxel::new(AIR, RampMode::Off).expect("fits"))
        };
        let out = mesh_scene(&two_x, &depth, &|_, y, _| if y < 8 { STONE } else { GRASS }, &dug, 0);
        assert_eq!(out.allocs, 0, "dug border allocated");
        let has_cut = out.per_chunk.iter().flat_map(|(_, q)| q).any(|q| q.is_facet() && q.facet_cut());
        assert!(has_cut, "dug hole emits clipped cut faces");
        let chk = check_closed(&out.tris, [0, 0, 0], [32 * 64, 16 * 64, 16 * 64]);
        assert_eq!((chk.open, chk.twice, chk.degenerate), (0, 0, 0), "dug border: {chk:?}");
    }

    // 4. House's wall in a hill (Mark::Whole stone walls/floor + Mark::Nothing interior).
    {
        let depth = |x: i32, y: i32, z: i32| ((6 - y) * Q + x * (Q / 3) + z * (Q / 6)) as i16;
        let house = |x: i32, y: i32, z: i32| {
            if !(5..=11).contains(&x) || !(5..=11).contains(&z) || !(6..=11).contains(&y) {
                return None;
            }
            let shell = x == 5 || x == 11 || z == 5 || z == 11 || y == 6 || y == 11;
            let door = x == 5 && z == 8 && (7..=9).contains(&y);
            if shell && !door {
                Some(Voxel::new(WALL, RampMode::Off).expect("fits"))
            } else {
                Some(Voxel::new(AIR, RampMode::Off).expect("fits"))
            }
        };
        let out = mesh_scene(&one, &depth, &|_, _, _| GRASS, &house, 0);
        assert_eq!(out.allocs, 0, "house in hill allocated");
        assert!(out.per_chunk[0].1.iter().any(|q| q.block() == WALL), "house wall drawn");
        // Exposed `-x` outer brick wall triangles meeting sunlit grass must stay sunlit (never
        // pitch black when the adjacent natural voxel has `filled == true` at its centre).
        let outer_wall_facets: Vec<_> =
            out.per_chunk[0].1.iter().copied().filter(|q| q.block() == WALL && q.is_facet() && q.face() == 0).collect();
        assert!(!outer_wall_facets.is_empty(), "house outer wall emits clipped facets against hill");
        assert!(
            outer_wall_facets.iter().all(|q| q.facet_lights().iter().all(|&l| (l >> 4) > 0)),
            "exposed outer wall vertices meeting sunlit grass must not drop to zero sky light"
        );
        let chk = check_closed(&out.tris, [0, 0, 0], [16 * 64, 16 * 64, 16 * 64]);
        assert_eq!((chk.open, chk.twice, chk.degenerate), (0, 0, 0), "house in hill: {chk:?}");
    }

    // 5. Tunnel's roof (underground bore with downward -y natural facets and floor).
    {
        let depth = |x: i32, y: i32, _z: i32| {
            // Solid everywhere except an elliptical tunnel along z centred at (x=8, y=8).
            let dx = x - 8;
            let dy = y - 8;
            ((dx * dx + dy * dy - 18) * (Q / 6)) as i16
        };
        let out = mesh_scene(&one, &depth, &|_, _, _| STONE, &no_override, 0);
        assert_eq!(out.allocs, 0, "tunnel allocated");
        let has_downward = out.per_chunk[0].1.iter().any(|q| q.is_facet() && (q.facings() & (1 << 2)) != 0);
        assert!(has_downward, "tunnel roof emits downward (-y) facets");
        assert!(
            out.per_chunk[0].1.iter().filter(|q| q.is_facet()).all(|q| q.facet_lights().iter().all(|&l| (l >> 4) == 0)),
            "sealed underground tunnel stays dark (no skylight leak through roof)"
        );
        let chk = check_closed(&out.tris, [0, 0, 0], [16 * 64, 16 * 64, 16 * 64]);
        assert_eq!((chk.open, chk.twice, chk.degenerate), (0, 0, 0), "tunnel roof: {chk:?}");
    }
}

/// A sliver-only chunk (all sampled voxels are air, one corner node > 0) passes
/// `has_faces_faceted`, draws triangles coloured by `surface_at` when the owner chunk is unloaded
/// (`seam-review.md` point 2), and picks up the owner's block when the neighbour is loaded.
#[test]
fn a_sliver_only_chunk_has_faces_and_falls_back_to_surface_colour_when_owner_is_unloaded() {
    let table = palette();
    let centre = ChunkPos::new(0, 1, 0);
    // Only the bottom-corner node (0, 0, 0) has small positive depth: a tiny sliver enters voxel
    // (0, 0, 0) without filling its middle, so every sampled voxel of `centre` is AIR.
    let mut nodes = [-Q as i16; NODES];
    nodes[0] = 24;
    let ground = ChunkGround::new(nodes);
    assert!(ground.holds_ground([0, 0, 0]) && !ground.filled([0, 0, 0]), "strictly a sliver");
    assert!((0..VOLUME).all(|i| !ground.filled([local_xyz(i).0, local_xyz(i).1, local_xyz(i).2])));

    let tops: ColumnTops = [NO_TOP; AREA];
    let mut volume = LightVolume::new();
    volume.begin(centre, [&tops; NEIGHBOUR_COLUMNS]);
    let empty = air();
    let mut slot = vec![0u8; SLOT_BYTES];
    store(&empty, &mut slot);
    volume.lay(neighbour(0, 0, 0), blocks(&slot), &table);
    assert!(Mesher::has_faces_faceted(&volume, &ground), "sliver-only chunk has faces");
    volume.flood(&table);

    // Owner below is unloaded -> fallback to `surface_at` (ROAD), receiving the cell's 8 corners.
    let mut mesher = Mesher::new();
    let mut quads = Vec::new();
    let expected_d = ground.cell_depths(0);
    mesher.mesh_faceted(
        &volume,
        &ground,
        [None; 6],
        |_, d| {
            assert_eq!(*d, expected_d, "surface_at receives the cell's 8 corner depths");
            ROAD
        },
        0,
        &mut quads,
    );
    assert!(!quads.is_empty(), "sliver-only chunk must emit triangles");
    assert!(quads.iter().all(|q| q.block() == ROAD), "unloaded owner uses column surface fallback");

    // Load the chunk below (`-y`, index 2 in `adj`), filled with STONE -> sliver takes STONE and
    // must NOT invoke `surface_at` at all!
    let below_ground = ChunkGround::new([Q as i16; NODES]);
    let below_blocks = [Voxel::new(STONE, RampMode::Default).expect("fits"); VOLUME];
    store(&below_blocks, &mut slot);
    volume.lay(neighbour(0, -1, 0), blocks(&slot), &table);
    volume.flood(&table);
    let mut adj = [None; 6];
    adj[2] = Some(&below_ground);
    mesher.mesh_faceted(
        &volume,
        &ground,
        adj,
        |_, _| panic!("sliver fallback must not run when owner supplies a block"),
        0,
        &mut quads,
    );
    assert!(!quads.is_empty(), "loaded owner sliver emits triangles");
    assert!(quads.iter().all(|q| q.block() == STONE), "loaded owner supplies its block");
}

/// Coarse meshes (`level > 0`) keep natural facets at cell resolution while coarsening
/// `Mark::Whole` buildings into coarse cubes.
#[test]
fn coarse_faceted_mesh_keeps_natural_facets_and_coarsens_buildings() {
    let one = [ChunkPos::new(0, 0, 0)];
    let depth = |_x: i32, y: i32, _z: i32| ((4 - y) * Q) as i16;
    let tower = |x: i32, y: i32, z: i32| {
        ((4..12).contains(&x) && (4..12).contains(&z) && (4..12).contains(&y))
            .then(|| Voxel::new(WALL, RampMode::Off).expect("fits"))
    };
    let fine = mesh_scene(&one, &depth, &|_, _, _| GRASS, &tower, 0);
    let coarse1 = mesh_scene(&one, &depth, &|_, _, _| GRASS, &tower, 1);
    let coarse2 = mesh_scene(&one, &depth, &|_, _, _| GRASS, &tower, 2);
    assert_eq!((coarse1.allocs, coarse2.allocs), (0, 0), "coarse mesh allocates nothing");
    let wall_quads = |q: &[Quad]| q.iter().filter(|q| q.block() == WALL).count();
    let facet_quads = |q: &[Quad]| q.iter().filter(|q| q.is_facet()).count();
    assert!(
        facet_quads(&coarse1.per_chunk[0].1) > 0 && facet_quads(&coarse2.per_chunk[0].1) > 0,
        "facets remain at every level"
    );
    assert!(coarse1.per_chunk[0].1.iter().any(|q| q.level() == 1), "level 1 emits level-1 coarse cubes");
    assert!(coarse2.per_chunk[0].1.iter().any(|q| q.level() == 2), "level 2 emits level-2 coarse cubes");
    assert!(
        wall_quads(&coarse2.per_chunk[0].1) < wall_quads(&coarse1.per_chunk[0].1)
            && wall_quads(&coarse1.per_chunk[0].1) < wall_quads(&fine.per_chunk[0].1),
        "coarse levels shrink building quad count: fine={} l1={} l2={}",
        wall_quads(&fine.per_chunk[0].1),
        wall_quads(&coarse1.per_chunk[0].1),
        wall_quads(&coarse2.per_chunk[0].1)
    );
}

#[test]
fn real_map_tunnel_mouth_and_hill_are_watertight_and_lit() {
    use crate::content::tests_support::{base_blocks, base_shared};
    use crate::world::ground::{MapSquares, generate_map_chunk};

    const NEW_GROUND_SEED: u64 = 1_618_033_988_749;
    let shared = base_shared();
    let table = base_blocks();
    let mut wg = shared.worldgen();
    wg.faceted = 1;
    let map = shared.map().expect("base shared holds map");
    let squares = MapSquares::new(map.clone(), NEW_GROUND_SEED);
    let sq = MapSquares::square_of_voxel(-420, 4259);
    squares.warm(sq);

    // Generate a 5x3x5 chunk grid covering the tunnel portal (-420, 66, 4259) and steep hill.
    let xs = -28..=-23;
    let ys = 3..=6;
    let zs = 264..=270;
    let mut chunks = BTreeMap::new();
    let mut grounds = BTreeMap::new();
    let mut tops_map: BTreeMap<(i32, i32), ColumnTops> = BTreeMap::new();
    squares
        .with_square(sq, |built| {
            for cy in ys.clone() {
                for cz in zs.clone() {
                    for cx in xs.clone() {
                        let pos = ChunkPos::new(cx, cy, cz);
                        let mut blk = air();
                        let g = generate_map_chunk(&wg, &table, &map, built, NEW_GROUND_SEED, pos, &mut blk);
                        let entry = tops_map.entry((cx, cz)).or_insert([NO_TOP; AREA]);
                        for i in 0..VOLUME {
                            let (lx, ly, lz) = local_xyz(i);
                            if table.opaque(blk[i].block()) {
                                let wy = cy * 16 + ly as i32;
                                let ci = column_index(lx, lz);
                                entry[ci] = entry[ci].max(wy);
                            }
                        }
                        chunks.insert(pos, blk);
                        grounds.insert(pos, g);
                    }
                }
            }
        })
        .expect("warm");

    let mut tris = Vec::new();
    let mut dark_outdoor = 0usize;
    let mut mesher = Mesher::new();
    let mut volume = LightVolume::new();
    let mut quads = Vec::new();
    for cy in 4..=5 {
        for cz in 265..=269 {
            for cx in -27..=-24 {
                let pos = ChunkPos::new(cx, cy, cz);
                let mut col_tops = [[NO_TOP; AREA]; NEIGHBOUR_COLUMNS];
                for dz in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let ci = ((dz + 1) * 3 + (dx + 1)) as usize;
                        col_tops[ci] = tops_map[&(cx + dx, cz + dz)];
                    }
                }
                let top_refs: [&ColumnTops; NEIGHBOUR_COLUMNS] = std::array::from_fn(|i| &col_tops[i]);
                volume.begin(pos, top_refs);
                let mut slot = vec![0u8; SLOT_BYTES];
                for dy in -1i32..=1 {
                    for dz in -1i32..=1 {
                        for dx in -1i32..=1 {
                            let np = ChunkPos::new(cx + dx, cy + dy, cz + dz);
                            store(&chunks[&np], &mut slot);
                            volume.lay(neighbour(dx, dy, dz), blocks(&slot), &table);
                        }
                    }
                }
                volume.flood(&table);
                let adj: [Option<&ChunkGround>; 6] = std::array::from_fn(|f| {
                    let np = ChunkPos::new(cx + ADJ[f][0], cy + ADJ[f][1], cz + ADJ[f][2]);
                    grounds.get(&np)
                });
                mesher.mesh_faceted(&volume, &grounds[&pos], adj, |_, _| wg.surface, 0, &mut quads);
                for &q in &quads {
                    if q.is_facet() {
                        let lights = [0, 1, 2].map(|id| facet_vertex(q, id).light[0]);
                        let max_sky = lights.into_iter().max().unwrap_or(0);
                        let min_sky = lights.into_iter().min().unwrap_or(0);
                        if max_sky >= 12 && min_sky == 0 {
                            dark_outdoor += 1;
                        }
                    }
                }
                tris.extend(world_triangles(pos, &quads));
            }
        }
    }
    let chk =
        check_closed(&tris, [-27 * 16 * 64, 4 * 16 * 64, 265 * 16 * 64], [-23 * 16 * 64, 6 * 16 * 64, 270 * 16 * 64]);
    assert_eq!(
        (chk.open, chk.twice, chk.degenerate, dark_outdoor),
        (0, 0, 0, 0),
        "real tunnel+hill mesh: {chk:?}, dark_outdoor={dark_outdoor}"
    );
}

fn assert_real_map_patch_watertight(
    wg: &crate::world::worldgen::MorkWorldgen,
    table: &MorkBlockTable,
    map: &crate::world::map::Map,
    squares: &crate::world::ground::MapSquares,
    label: &str,
    [[x0, x1], [y0, y1], [z0, z1]]: [[i32; 2]; 3],
) {
    use crate::world::ground::{MapSquares, cell_surface_block, generate_map_chunk};

    const NEW_GROUND_SEED: u64 = 1_618_033_988_749;
    let mut mesher = Mesher::new();
    let mut volume = LightVolume::new();
    let mut quads = Vec::new();
    let mut slot = vec![0u8; SLOT_BYTES];
    let mut chunks = BTreeMap::new();
    let mut grounds = BTreeMap::new();
    let mut tops_map: BTreeMap<(i32, i32), ColumnTops> = BTreeMap::new();
    for cy in (y0 - 1)..=(y1 + 1) {
        for cz in (z0 - 1)..=(z1 + 1) {
            for cx in (x0 - 1)..=(x1 + 1) {
                let pos = ChunkPos::new(cx, cy, cz);
                let sq = MapSquares::square_of_voxel(cx * 16, cz * 16);
                squares.warm(sq);
                let (blk, g) = squares
                    .with_square(sq, |built| {
                        let mut blk = air();
                        let g = generate_map_chunk(wg, table, map, built, NEW_GROUND_SEED, pos, &mut blk);
                        (blk, g)
                    })
                    .expect("warm");
                let entry = tops_map.entry((cx, cz)).or_insert([NO_TOP; AREA]);
                for i in 0..VOLUME {
                    let (lx, ly, lz) = local_xyz(i);
                    if table.opaque(blk[i].block()) {
                        let wy = cy * 16 + ly as i32;
                        let ci = column_index(lx, lz);
                        entry[ci] = entry[ci].max(wy);
                    }
                }
                chunks.insert(pos, blk);
                grounds.insert(pos, g);
            }
        }
    }
    let mut tris = Vec::new();
    for cy in y0..=y1 {
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                let pos = ChunkPos::new(cx, cy, cz);
                let mut col_tops = [[NO_TOP; AREA]; NEIGHBOUR_COLUMNS];
                for dz in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let ci = ((dz + 1) * 3 + (dx + 1)) as usize;
                        col_tops[ci] = tops_map[&(cx + dx, cz + dz)];
                    }
                }
                let top_refs: [&ColumnTops; NEIGHBOUR_COLUMNS] = std::array::from_fn(|i| &col_tops[i]);
                volume.begin(pos, top_refs);
                for dy in -1i32..=1 {
                    for dz in -1i32..=1 {
                        for dx in -1i32..=1 {
                            let np = ChunkPos::new(cx + dx, cy + dy, cz + dz);
                            store(&chunks[&np], &mut slot);
                            volume.lay(neighbour(dx, dy, dz), blocks(&slot), table);
                        }
                    }
                }
                volume.flood(table);
                let adj: [Option<&ChunkGround>; 6] = std::array::from_fn(|f| {
                    let np = ChunkPos::new(cx + ADJ[f][0], cy + ADJ[f][1], cz + ADJ[f][2]);
                    grounds.get(&np)
                });
                let sq = MapSquares::square_of(pos);
                squares
                    .with_square(sq, |built| {
                        mesher.mesh_faceted(
                            &volume,
                            &grounds[&pos],
                            adj,
                            |v, d| cell_surface_block(wg, map, built, NEW_GROUND_SEED, v, d),
                            0,
                            &mut quads,
                        );
                    })
                    .expect("warm");
                // Non-opaque panes (glass windows, lamps) omit faces hidden by opaque walls by
                // design; every opaque surface (natural ground, roads, walls, roofs, cuts) must
                // form a strictly closed 2-manifold across chunk borders.
                let opaque: Vec<Quad> = quads.iter().copied().filter(|q| table.opaque(q.block())).collect();
                tris.extend(world_triangles(pos, &opaque));
            }
        }
    }
    let chk = check_closed(
        &tris,
        [x0 * 16 * 64, y0 * 16 * 64, z0 * 16 * 64],
        [(x1 + 1) * 16 * 64, (y1 + 1) * 16 * 64, (z1 + 1) * 16 * 64],
    );
    assert!(chk.triangles > 0, "{label} emitted no triangles");
    assert_eq!((chk.open, chk.twice, chk.degenerate), (0, 0, 0), "{label} mesh not watertight: {chk:?}");
}

#[test]
fn real_map_spawn_road_slope_and_village_are_watertight() {
    use crate::content::tests_support::{base_blocks, base_shared};
    use crate::world::ground::MapSquares;

    const NEW_GROUND_SEED: u64 = 1_618_033_988_749;
    let shared = base_shared();
    let table = base_blocks();
    let mut wg = shared.worldgen();
    wg.faceted = 1;
    let map = shared.map().expect("base shared holds map");
    let squares = MapSquares::new(map.clone(), NEW_GROUND_SEED);

    for (label, bounds) in [
        ("spawn-road", [[-46, -43], [0, 1], [19, 22]]),
        ("village", [[-50, -47], [0, 2], [35, 38]]),
        ("road-on-slope", [[-27, -24], [3, 6], [262, 266]]),
    ] {
        assert_real_map_patch_watertight(&wg, &table, &map, &squares, label, bounds);
    }
}

/// Ladders beside and under slanted natural ground emit their panels cleanly onto `PAGE_LADDERS`
/// (last), join across chunk borders, suppress top faces buried inside unmarked natural slivers,
/// emit open top faces, and allocate nothing on the meshing hot path.
#[test]
fn ladders_beside_slanted_ground_join_suppress_buried_tops_and_stay_last_zero_alloc() {
    let table = palette();
    let c0 = ChunkPos::new(0, 0, 0);
    let c1 = ChunkPos::new(1, 0, 0);
    // Natural ground rises steeply in +y as z increases, covering [15, 5, 6] completely across its
    // bottom face y=5 while leaving [14, 5, 6] open air (and [15, 5, 6] is a sliver: bottom y=5
    // has depth > 0, mid y=5.5 has depth <= 0!).
    // depth(x, y, z) = (5 - y) * 256 + 100 + (x - 14) * 120 - 128
    // At x=14..15, y=5: corners at y=5 are (-28, +92) -> mixed (not all > 0), mid at (14.5, 5.5) = -96 <= 0.
    // At x=15..16, y=5: corners at y=5 are (+92, +212) -> ALL > 0! Mid at (15.5, 5.5) = +24 > 0 (filled).
    // Make mid at (15.5, 5.5) <= 0 so [15, 5, 6] is specifically an UNMARKED SLIVER (sampled AIR, !opaque)
    // whose bottom face at y=5 has ALL 4 corners depth > 0!
    // depth = (5 - y) * 256 + 60 + (x - 15) * 40:
    //   at x=15..16, y=5: corners are (+60, +100) -> all > 0; mid (15.5, 5.5) = -128 + 60 + 20 = -48 <= 0 (SLIVER!).
    //   at x=14..15, y=5: corners are (+20, +60) -> all > 0 too.
    // Instead vary in z so ladder at (15, 4, 5) has open sky above while ladder at (15, 4, 6) has
    // a sliver ceiling covering y=5!
    // Let's use a 1-chunk depth function: depth = (5 - y) * 256 + 40 + (z - 6) * 200:
    //   at z=6..7, y=5: z=6 -> +40, z=7 -> +240 -> ALL 4 corners of y=5 are > 0!
    //                   mid (y=5.5, z=6.5) -> -128 + 40 + 100 = +12 (slightly filled). Use (z - 6) * 80:
    //                   z=6 -> +40, z=7 -> +120 -> ALL 4 corners > 0; mid (y=5.5, z=6.5) = -128 + 40 + 40 = -48 <= 0 (SLIVER!)
    //   at z=3..4, y=5: z=3 -> -200, z=4 -> -120 -> ALL 4 corners < 0 (OPEN SKY!).
    let depth = |_x: i32, y: i32, z: i32| ((5 - y) * Q + 40 + (z - 6) * 80) as i16;
    let ladder_vox = Voxel::new(LADDER, RampMode::Off).unwrap();
    let wall_vox = Voxel::new(WALL, RampMode::Off).unwrap();

    // Two joined ladders at x=15 (chunk 0) and x=16 (chunk 1), both at y=4:
    // - at z=3 (open above, against wall at z=4) -> emits panel + top face, joined across chunk border!
    // - at z=6 (buried under unmarked natural sliver at [15, 5, 6]) -> emits panel, NO buried top face!
    let overrides = |wx: i32, wy: i32, wz: i32| -> Option<Voxel> {
        if (wx == 15 || wx == 16) && wy == 4 && (wz == 3 || wz == 6) {
            return Some(ladder_vox);
        }
        if (wx == 15 || wx == 16) && wy == 4 && wz == 4 {
            return Some(wall_vox);
        }
        None
    };

    let (b0, g0) = make_chunk(c0, &table, &depth, &|_, _, _| GRASS, &overrides);
    let (b1, g1) = make_chunk(c1, &table, &depth, &|_, _, _| GRASS, &overrides);
    assert!(g0.sliver([15, 5, 6]), "[15, 5, 6] must be an unmarked natural sliver");
    assert_eq!(b0[local_index(15, 5, 6)].block(), AIR, "sliver above ladder is sampled as AIR (!opaque)");

    let mut volume = LightVolume::new();
    let tops = [NO_TOP; AREA];
    volume.begin(c0, [&tops; NEIGHBOUR_COLUMNS]);
    let mut slot0 = vec![0u8; SLOT_BYTES];
    let mut slot1 = vec![0u8; SLOT_BYTES];
    store(&b0, &mut slot0);
    store(&b1, &mut slot1);
    volume.lay(neighbour(0, 0, 0), blocks(&slot0), &table);
    volume.lay(neighbour(1, 0, 0), blocks(&slot1), &table);
    volume.flood(&table);

    let mut mesher = Mesher::new();
    let mut quads = Vec::with_capacity(MAX_QUADS);
    let adj = [None, Some(&g1), None, None, None, None];
    let allocs_before = thread_allocations();
    mesher.mesh_faceted(&volume, &g0, adj, |_, _| GRASS, 0, &mut quads);
    let allocs_after = thread_allocations();
    assert_eq!(allocs_after, allocs_before, "mesh_faceted with ladders allocates nothing");

    // All ladder quads appear strictly at the tail of `quads` (required by `session::paged`).
    let first_ladder = quads.iter().position(|q| q.is_ladder()).expect("ladders emitted");
    assert!(quads[first_ladder..].iter().all(|q| q.is_ladder()), "all ladder quads must be contiguous at the end");

    let ladders: Vec<Quad> = quads[first_ladder..].to_vec();
    let at_open: Vec<Quad> = ladders
        .iter()
        .copied()
        .filter(|q| ((q.0[0] & 15) == 15) && ((q.0[0] >> 4 & 15) == 4) && ((q.0[0] >> 8 & 15) == 3))
        .collect();
    let at_sliver: Vec<Quad> = ladders
        .iter()
        .copied()
        .filter(|q| ((q.0[0] & 15) == 15) && ((q.0[0] >> 4 & 15) == 4) && ((q.0[0] >> 8 & 15) == 6))
        .collect();

    assert_eq!(at_open.len(), 2, "open-top ladder emits panel + top face");
    assert!(at_open.iter().any(|q| q.face() == 3), "open-top ladder has +y top face");
    assert_eq!(at_sliver.len(), 1, "ladder under natural sliver suppresses buried top face");
    assert_ne!(at_sliver[0].face(), 3, "only side panel emitted under natural sliver");
}
