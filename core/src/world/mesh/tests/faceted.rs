//! Tests of the zero-alloc faceted-ground mesher (`Mesher::mesh_faceted` and
//! `Mesher::has_faces_faceted`) on hand-crafted scenes: slope, crest with mixed road/turf blocks,
//! dug hole through a chunk border, house wall in a hill, tunnel roof, sliver-only chunk, and
//! buildings from afar.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use super::carried_picture::{facet_vertex, joined_vertex, vertex};
use super::*;
use crate::actors::position::MorkPosition;
use crate::build::{EditPlan, Look, aim_faceted, expand_dig_faceted, plan_faceted};
use crate::content::tests_support::{base_blocks, base_habitus, base_shared};
use crate::movement::ActorState;
use crate::movement::facets::{CELL_VOXELS, ChunkGround, Ground, NODES, NODES_A_SIDE};
use crate::world::block::{
    MORK_SHAPE_CUBE, MORK_SHAPE_PANEL, MORK_SHAPE_POST, MORK_SHAPE_SLANT, MorkBlock, MorkBlockTable,
};
use crate::world::coords::{column_index, local_index};
use crate::world::ground::{
    HeldSide, HeldSides, SLIVER_SIDES, SliverOwner, SquareView, TestSquares, chunk_ground_from, generate_map_chunk,
    generated_sliver_block, natural_block_at, sliver_owner, voxel_mark,
};
use crate::world::light::ColumnTops;
use crate::world::map::{square_of, square_of_voxel};
use crate::world::worldgen::MorkWorldgen;
use mork_test_support::thread_allocations;

mod from_afar;
mod hand_light;
mod shapes;
mod soft_light;

const Q: i32 = 256;
const ADJ: [[i32; 3]; 6] = [[-1, 0, 0], [1, 0, 0], [0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1]];

const GRASS: MorkBlockId = 1;
const STONE: MorkBlockId = 2;
const ROAD: MorkBlockId = 3;
const WALL: MorkBlockId = 4;
const LADDER: MorkBlockId = 5;
const GLASS: MorkBlockId = 6;
/// Seen through as glass is, and no glass, so that faces between the two show.
const GRILLE: MorkBlockId = 7;
const SLANT: MorkBlockId = 8;
const POST: MorkBlockId = 9;
const PANEL: MorkBlockId = 10;
/// A light one walks through.
const LAMP: MorkBlockId = 11;
/// Its level.
const LAMP_LEVEL: u8 = 13;

fn palette() -> MorkBlockTable {
    let block = |opaque, solid, shape| MorkBlock { opaque, emission: 0, solid, shape, ramp_length: 0, own_slopes: 0 };
    let mut table = MorkBlockTable { kinds: 12, ..MorkBlockTable::default() };
    table.blocks[usize::from(GRASS)] = block(1, 1, MORK_SHAPE_CUBE);
    table.blocks[usize::from(STONE)] = block(1, 1, MORK_SHAPE_CUBE);
    table.blocks[usize::from(ROAD)] = block(1, 1, MORK_SHAPE_CUBE);
    table.blocks[usize::from(WALL)] = block(1, 1, MORK_SHAPE_CUBE);
    table.blocks[usize::from(LADDER)] = block(0, 0, MORK_SHAPE_LADDER_FIRST);
    table.blocks[usize::from(GLASS)] = block(0, 1, MORK_SHAPE_CUBE);
    table.blocks[usize::from(GRILLE)] = block(0, 1, MORK_SHAPE_CUBE);
    table.blocks[usize::from(SLANT)] = block(1, 1, MORK_SHAPE_SLANT);
    table.blocks[usize::from(POST)] = block(0, 1, MORK_SHAPE_POST);
    table.blocks[usize::from(PANEL)] = block(0, 1, MORK_SHAPE_PANEL);
    table.blocks[usize::from(LAMP)] = MorkBlock { emission: LAMP_LEVEL, ..block(0, 0, MORK_SHAPE_CUBE) };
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
        } else if q.is_joined() {
            let v = [0, 1, 2, 3].map(|id| quant(joined_vertex(q, id).place));
            // A triangle alone leaves the other without an area.
            tris.extend(
                [[v[0], v[1], v[2]], [v[2], v[1], v[3]]].into_iter().filter(|[a, b, c]| a != b && b != c && a != c),
            );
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
            out.where_open.push((a, b, way));
        }
    }
    out
}

/// Whether nothing is open between `edges` but cracks under two 64ths of a voxel wide, which the rounding of crossings
/// leaves where the ground passes a corner that near: the middle of each edge lies that near another.
#[allow(clippy::float_arithmetic)]
fn only_hairlines(edges: &[([i32; 3], [i32; 3])]) -> bool {
    let to = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| b[k] - a[k]);
    let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| a[k] * b[k]).sum::<f64>();
    let real = |p: [i32; 3]| p.map(f64::from);
    edges.iter().enumerate().all(|(own, &(a, b))| {
        let middle = [0, 1, 2].map(|k| f64::from(a[k] + b[k]) / 2.0);
        edges.iter().enumerate().any(|(other, &(c, d))| {
            let (c, way) = (real(c), to(real(c), real(d)));
            let along = (dot(to(c, middle), way) / dot(way, way)).clamp(0.0, 1.0);
            let off = to([0, 1, 2].map(|k| c[k] + along * way[k]), middle);
            other != own && dot(off, off) < 4.0
        })
    })
}

struct SceneMesh {
    per_chunk: Vec<(ChunkPos, Vec<Quad>)>,
    tris: Vec<[[i32; 3]; 3]>,
    allocs: u64,
}

/// Meshes `chunks` of the scene as `Land::mesh` does, for a test that looks at it once.
fn mesh_scene(
    chunks: &[ChunkPos],
    depth_fn: &impl Fn(i32, i32, i32) -> i16,
    natural_block: &impl Fn(i32, i32, i32) -> MorkBlockId,
    override_voxel: &impl Fn(i32, i32, i32) -> Option<Voxel>,
    level: usize,
) -> SceneMesh {
    Land::new(depth_fn, natural_block, override_voxel).mesh(chunks, level)
}

/// `make_chunk` of one scene, by where the chunk is.
type MakeChunk<'a> = dyn Fn(ChunkPos, &MorkBlockTable) -> (chunk::Blocks, ChunkGround) + 'a;

/// A chunk of a `Land`.
struct Made {
    blocks: chunk::Blocks,
    ground: ChunkGround,
    /// `blocks` as a slot holds them.
    slot: Vec<u8>,
    /// The highest opaque voxel of each column, of those in this chunk.
    tops: ColumnTops,
}

/// A scene's chunks, by a depth function, surface block chooser and optional mark/block override per world voxel
/// (`make_chunk`). Each is made where it is first asked for and kept, as a test looks at one many times: for the light it
/// works out itself, and in the neighbourhood of every chunk it meshes, at every level.
struct Land<'a> {
    table: MorkBlockTable,
    natural_block: &'a dyn Fn(i32, i32, i32) -> MorkBlockId,
    make: Box<MakeChunk<'a>>,
    made: RefCell<BTreeMap<ChunkPos, Rc<Made>>>,
}

impl<'a> Land<'a> {
    fn new(
        depth_fn: &'a impl Fn(i32, i32, i32) -> i16,
        natural_block: &'a impl Fn(i32, i32, i32) -> MorkBlockId,
        override_voxel: &'a impl Fn(i32, i32, i32) -> Option<Voxel>,
    ) -> Self {
        Self {
            table: palette(),
            natural_block,
            make: Box::new(move |at, table| make_chunk(at, table, depth_fn, natural_block, override_voxel)),
            made: RefCell::default(),
        }
    }

    /// Ground of grass all over.
    fn grass(
        depth_fn: &'a impl Fn(i32, i32, i32) -> i16,
        override_voxel: &'a impl Fn(i32, i32, i32) -> Option<Voxel>,
    ) -> Self {
        Self::new(depth_fn, &|_, _, _| GRASS, override_voxel)
    }

    fn chunk(&self, at: ChunkPos) -> Rc<Made> {
        let make = || {
            let (blocks, ground) = (self.make)(at, &self.table);
            let mut slot = vec![0; SLOT_BYTES];
            store(&blocks, &mut slot);
            let mut tops = [NO_TOP; AREA];
            for (i, voxel) in blocks.iter().enumerate() {
                if self.table.opaque(voxel.block()) {
                    let (x, y, z) = local_xyz(i);
                    // The layers come from the lowest up.
                    tops[column_index(x, z)] = at.y * EDGE as i32 + y as i32;
                }
            }
            Rc::new(Made { blocks, ground, slot, tops })
        };
        Rc::clone(self.made.borrow_mut().entry(at).or_insert_with(make))
    }

    /// Meshes `chunks`, checking zero allocations on every `mesh_faceted` call and returning all decoded triangles and
    /// quads.
    fn mesh(&self, chunks: &[ChunkPos], level: usize) -> SceneMesh {
        let [scene] = self.mesh_levels(chunks, [level]);
        scene
    }

    /// `mesh` at each of `levels`.
    fn mesh_levels<const LEVELS: usize>(&self, chunks: &[ChunkPos], levels: [usize; LEVELS]) -> [SceneMesh; LEVELS] {
        self.mesh_again((&mut Mesher::new(), &mut LightVolume::new()), chunks, levels)
    }

    /// `mesh_levels` on a mesher and in a volume that may have served another scene, as a worker's do.
    fn mesh_again<const LEVELS: usize>(
        &self,
        (mesher, volume): (&mut Mesher, &mut LightVolume),
        chunks: &[ChunkPos],
        levels: [usize; LEVELS],
    ) -> [SceneMesh; LEVELS] {
        let mut around: BTreeMap<ChunkPos, Rc<Made>> = BTreeMap::new();
        for (c, n) in chunks.iter().flat_map(|&c| (0..NEIGHBOURS).map(move |n| (c, n))) {
            let [dx, dy, dz] = neighbour_offset(n);
            let at = ChunkPos::new(c.x + dx, c.y + dy, c.z + dz);
            around.entry(at).or_insert_with(|| self.chunk(at));
        }
        let mut col_tops: BTreeMap<(i32, i32), ColumnTops> = BTreeMap::new();
        for (&at, made) in &around {
            let tops = col_tops.entry((at.x, at.z)).or_insert([NO_TOP; AREA]);
            tops.iter_mut().zip(&made.tops).for_each(|(top, &own)| *top = own.max(*top));
        }
        let mut quads_buf = List::new(MAX_QUADS, Quad::default());
        let mut out = levels.map(|_| SceneMesh { per_chunk: Vec::new(), tris: Vec::new(), allocs: 0 });
        for &c in chunks {
            volume.begin(
                c,
                std::array::from_fn(|ci| {
                    let [dx, dz] = crate::world::light::neighbour_column_offset(ci);
                    &col_tops[&(c.x + dx, c.z + dz)]
                }),
            );
            for n in 0..NEIGHBOURS {
                let [dx, dy, dz] = neighbour_offset(n);
                volume.lay_slot(n, &around[&ChunkPos::new(c.x + dx, c.y + dy, c.z + dz)].slot, &self.table);
            }
            volume.flood(&self.table);
            let ground = &around[&c].ground;
            let adj = ADJ.map(|[dx, dy, dz]| Some(&around[&ChunkPos::new(c.x + dx, c.y + dy, c.z + dz)].ground));
            for (level, scene) in levels.into_iter().zip(&mut out) {
                let before = thread_allocations();
                mesher.mesh_faceted(
                    volume,
                    ground,
                    adj,
                    |v, _| (self.natural_block)(v.x, v.y, v.z),
                    level,
                    &mut quads_buf,
                );
                scene.allocs += thread_allocations() - before;
                let produced: Vec<Quad> = quads_buf.to_vec();
                scene.tris.extend(world_triangles(c, &produced));
                scene.per_chunk.push((c, produced));
            }
        }
        out
    }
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

/// The densest ground there is: a surface through every cell, half its voxels cubes, some dug out, or all but a few
/// cubes one sees through. It takes more than six quads a voxel, fits a worker's list, and none is missing: the
/// surface stays closed.
#[test]
fn the_densest_ground_is_drawn_to_the_last_face() {
    let one = [ChunkPos::new(0, 0, 0)];
    let mix = |x: i32, y: i32, z: i32| {
        let word = (x as u32).wrapping_mul(0x9E37_79B9) ^ (y as u32).wrapping_mul(0x85EB_CA6B) ^ z as u32;
        (word ^ word >> 15).wrapping_mul(0xC2B2_AE35) >> 16
    };
    let mut most = 0;
    for seed in 0..12 {
        let depth = |x: i32, y: i32, z: i32| {
            let size = 1 + (mix(x + seed, y, z) % (Q as u32)) as i16;
            if (x / 4 + y / 4 + z / 4 + seed) % 2 == 0 { size } else { -size }
        };
        let filled = |x: i32, y: i32, z: i32| {
            let (even, dice) = ((x + y + z) & 1 == 0, mix(x, y + seed, z) % 8);
            let block = match seed % 3 {
                0 => even.then_some(WALL),
                1 => even.then_some(if dice < 2 { AIR } else { WALL }),
                _ => (dice > 0).then_some(if even { GLASS } else { GRILLE }),
            };
            block.map(|block| Voxel::new(block, RampMode::Off).expect("fits"))
        };
        let out = mesh_scene(&one, &depth, &|_, _, _| GRASS, &filled, 0);
        assert_eq!(out.allocs, 0, "seed {seed} allocated");
        let quads = &out.per_chunk[0].1;
        // Glass ends open where it meets the ground, so its scenes are not closed.
        if seed % 3 != 2 {
            let open: Vec<_> = check_closed(&out.tris, [0; 3], [16 * 64; 3]).where_open;
            let open: Vec<_> = open.into_iter().map(|(a, b, _)| (a, b)).collect();
            assert!(only_hairlines(&open), "seed {seed}: {open:?}");
        }
        assert!(quads.len() <= MAX_QUADS && paged(quads).count() <= MAX_PAGES_PER_MESH, "seed {seed}");
        assert!(store_alone(quads), "seed {seed}: the mesh's pages fit a session of the bound");
        most = most.max(quads.len());
    }
    assert!(most > 6 * VOLUME, "{most} quads, no more than cubes take");
}

/// A sliver-only chunk (all sampled voxels are air, one corner node > 0) passes
/// `has_faces_faceted`, draws triangles coloured by `surface_at` when the owner chunk is unloaded
/// (`seam-review.md` point 2) or the owner was cleared alone, and picks up the owner's block when the
/// neighbour is loaded.
#[test]
fn a_sliver_only_chunk_has_faces_and_falls_back_to_surface_colour_when_owner_is_unloaded_or_air() {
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
    volume.lay(neighbour(0, 0, 0), words(&slot), &table);
    assert!(Mesher::has_faces_faceted(&volume, &ground), "sliver-only chunk has faces");
    volume.flood(&table);

    // Owner below is unloaded -> fallback to `surface_at` (ROAD), asked for the sliver and told so.
    let mut mesher = Mesher::new();
    let mut quads = Vec::new();
    mesher.mesh_faceted(
        &volume,
        &ground,
        [None; 6],
        |v, held| {
            assert_eq!(v, centre.voxel(0), "surface_at is asked for the sliver's voxel");
            assert_eq!(held(VoxelPos::new(0, 15, 0)), None);
            assert_eq!(held(VoxelPos::new(1, 16, 0)), Some(HeldSide { filled: false, block: AIR }));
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
    volume.lay(neighbour(0, -1, 0), words(&slot), &table);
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

    // Clear the owner and leave the sliver, as no dig does -> fallback again, and nothing is drawn as air.
    let mut below_blocks = below_blocks;
    below_blocks[local_index(0, 15, 0)] = Voxel::new(AIR, RampMode::Off).expect("fits");
    let below_ground = chunk_ground_from([Q as i16; NODES], &below_blocks, &table);
    store(&below_blocks, &mut slot);
    volume.lay(neighbour(0, -1, 0), words(&slot), &table);
    volume.flood(&table);
    adj[2] = Some(&below_ground);
    let cleared = |_: VoxelPos, held: &HeldSides<'_>| {
        assert_eq!(held(VoxelPos::new(0, 15, 0)), Some(HeldSide { filled: true, block: AIR }));
        ROAD
    };
    mesher.mesh_faceted(&volume, &ground, adj, cleared, 0, &mut quads);
    assert!(!quads.is_empty(), "a sliver outlasts its owner");
    assert!(quads.iter().all(|q| q.block() == ROAD), "a cleared owner uses the surface fallback");
}

/// Far meshes (`level > 0`) keep natural facets as they are near by while they join the faces of `Mark::Whole` buildings.
#[test]
fn a_far_faceted_mesh_keeps_natural_facets_and_joins_buildings() {
    let one = [ChunkPos::new(0, 0, 0)];
    let depth = |_x: i32, y: i32, _z: i32| ((4 - y) * Q) as i16;
    let tower = |x: i32, y: i32, z: i32| {
        ((4..12).contains(&x) && (4..12).contains(&z) && (4..12).contains(&y))
            .then(|| Voxel::new(WALL, RampMode::Off).expect("fits"))
    };
    let [fine, far1, far2] = Land::grass(&depth, &tower).mesh_levels(&one, [0, 1, 2]);
    assert_eq!((far1.allocs, far2.allocs), (0, 0), "a far mesh allocates nothing");
    let [fine, far1, far2] = [fine, far1, far2].map(|scene| scene.per_chunk[0].1.clone());
    assert_eq!(far1, far2, "both far levels show one surface");
    let facets = |quads: &[Quad]| quads.iter().copied().filter(|q| q.is_facet()).collect::<Vec<_>>();
    assert_ne!(facets(&fine), []);
    assert_eq!(facets(&fine), facets(&far1), "facets remain at every level");
    let joined = |quads: &[Quad]| quads.iter().filter(|q| q.is_joined()).count();
    let whole = |quads: &[Quad]| quads.iter().filter(|q| q.is_face()).count();
    assert_eq!((joined(&fine), whole(&far1)), (0, 0));
    // The light over the open ground falls off nowhere, and no other face ends on the tower's edges but at its foot.
    assert!(joined(&far1) < whole(&fine) / 4, "{} faces near by, {} from afar", whole(&fine), joined(&far1));
}

/// Ground cut open shows the same sides through glass as it does in the open, near by and at both coarse
/// levels: here a shaft down through the top material into the subsoil, over a corner of a chunk's coarse
/// cells, once left open and once with glass put in.
#[test]
fn ground_behind_glass_shows_its_cut_sides_at_every_level() {
    let one = [ChunkPos::new(0, 0, 0)];
    // The ground reaches a little into the voxels at 8, so the shaft cuts slivers there too.
    let depth = |_x: i32, y: i32, _z: i32| ((8 - y) * Q + 60) as i16;
    let layers = |_x: i32, y: i32, _z: i32| if y == 7 { GRASS } else { STONE };
    let shaft = |filler: MorkBlockId| {
        move |x: i32, y: i32, z: i32| {
            ([x, z] == [8, 8] && (6..=8).contains(&y)).then(|| Voxel::new(filler, RampMode::Off).expect("fits"))
        }
    };
    let ground = |filler: MorkBlockId| {
        let meshes = Land::new(&depth, &layers, &shaft(filler)).mesh_levels(&one, [0, 1, 2]);
        meshes.map(|mesh| -> Vec<Quad> {
            assert_eq!(mesh.allocs, 0, "no level allocates anything");
            mesh.per_chunk[0].1.iter().copied().filter(|q| q.block() != GLASS).collect()
        })
    };
    let drawn = |quads: &[Quad]| {
        let mut drawn: Vec<_> = quads.iter().map(|&q| (world_triangles(one[0], &[q]), q.block())).collect();
        drawn.sort_unstable();
        drawn
    };
    // A little way along a face's normal, outward.
    let outward = |face: usize| -> [i32; 3] {
        std::array::from_fn(|k| if k == face / 2 { if face % 2 == 1 { 8 } else { -8 } } else { 0 })
    };
    // The whole sides of blocks in the shaft, each by its place, the way it faces and its block.
    let at = |x: u32, y: u32, z: u32| x | y << 4 | z << 8;
    let around = |y: u32, block: MorkBlockId| {
        [(at(7, y, 8), 1, block), (at(9, y, 8), 0, block), (at(8, y, 7), 5, block), (at(8, y, 9), 4, block)]
    };
    let mut expected = [around(7, GRASS), around(6, STONE)].concat();
    expected.push((at(8, 5, 8), 3, STONE));
    expected.sort_unstable();
    let [open, glazed] = [AIR, GLASS].map(ground);
    for (level, (open, glazed)) in open.into_iter().zip(glazed).enumerate() {
        for (quads, how) in [(&open, "left open"), (&glazed, "with glass in it")] {
            // By the triangles, as from afar a side may be in several pieces.
            let mut sides: Vec<_> = Vec::new();
            for quad in quads.iter().filter(|q| !q.is_facet()) {
                for corners in world_triangles(one[0], &[*quad]) {
                    let middle = |k: usize| corners.iter().map(|p| p[k]).sum::<i32>() - 3 * outward(quad.face())[k];
                    let [x, y, z] = [0, 1, 2].map(|k| (middle(k) / 3 / 64) as u32);
                    sides.push((at(x, y, z), quad.face(), quad.block()));
                }
            }
            sides.sort_unstable();
            sides.dedup();
            assert_eq!(sides, expected, "the shaft {how}, at level {level}");
        }
        assert_eq!(drawn(&glazed), drawn(&open), "with the slivers round its top, at level {level}");
    }
}

#[test]
fn real_map_tunnel_mouth_and_hill_are_watertight_and_lit() {
    let shared = base_shared();
    let table = base_blocks();
    let mut wg = shared.worldgen();
    wg.faceted = 1;
    let map = shared.map().expect("base shared holds map");
    let squares = TestSquares::new(map.clone(), NEW_GROUND_SEED);
    let sq = square_of_voxel(-420, 4259);
    squares.make(sq);

    // Generate a 5x3x5 chunk grid covering the tunnel portal (-420, 66, 4259) and steep hill.
    let xs = -28..=-23;
    let ys = 3..=6;
    let zs = 264..=270;
    let mut slots = BTreeMap::new();
    let mut grounds = BTreeMap::new();
    let mut tops_map: BTreeMap<(i32, i32), ColumnTops> = BTreeMap::new();
    squares.read(sq, |built| {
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
                    let mut slot = vec![0u8; SLOT_BYTES];
                    store(&blk, &mut slot);
                    slots.insert(pos, slot);
                    grounds.insert(pos, g);
                }
            }
        }
    });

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
                for dy in -1i32..=1 {
                    for dz in -1i32..=1 {
                        for dx in -1i32..=1 {
                            let np = ChunkPos::new(cx + dx, cy + dy, cz + dz);
                            volume.lay_slot(neighbour(dx, dy, dz), &slots[&np], &table);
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

const NEW_GROUND_SEED: u64 = 1_618_033_988_749;

/// Generated chunks of the real map's faceted ground, a chunk wider on every side than the bounds
/// that are meshed.
struct RealPatch<'a> {
    wg: &'a crate::world::worldgen::MorkWorldgen,
    table: &'a MorkBlockTable,
    squares: &'a crate::world::ground::TestSquares,
    bounds: [[i32; 2]; 3],
    chunks: BTreeMap<ChunkPos, (chunk::Blocks, ChunkGround)>,
}

impl Ground for RealPatch<'_> {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.chunks.get(&at).map(|(_, ground)| ground)
    }
}

impl<'a> RealPatch<'a> {
    fn generate(
        wg: &'a crate::world::worldgen::MorkWorldgen,
        table: &'a MorkBlockTable,
        squares: &'a crate::world::ground::TestSquares,
        bounds: [[i32; 2]; 3],
    ) -> Self {
        let mut patch = Self { wg, table, squares, bounds, chunks: BTreeMap::new() };
        for pos in Self::positions(bounds.map(|[low, high]| [low - 1, high + 1])) {
            let sq = square_of(pos);
            squares.make(sq);
            let made = squares.read(sq, |built| {
                let mut blk = air();
                let g = generate_map_chunk(wg, table, squares.map(), built, squares.seed(), pos, &mut blk);
                (*blk, g)
            });
            patch.chunks.insert(pos, made);
        }
        patch
    }

    fn positions([[x0, x1], [y0, y1], [z0, z1]]: [[i32; 2]; 3]) -> impl Iterator<Item = ChunkPos> {
        (y0..=y1).flat_map(move |y| (z0..=z1).flat_map(move |z| (x0..=x1).map(move |x| ChunkPos::new(x, y, z))))
    }

    fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        self.chunks.get(&at.chunk()).map(|(blocks, _)| blocks[at.index()])
    }

    /// What the generated ground says of a sliver whose owner does not.
    fn told(&self, built: SquareView<'_>, v: VoxelPos, held: &HeldSides<'_>) -> MorkBlockId {
        generated_sliver_block(self.wg, self.squares.map(), built, self.squares.seed(), v, held)
    }

    /// The topmost opaque voxel of the column, as far up as the patch goes.
    fn top(&self, x: i32, z: i32) -> i32 {
        let [low, high] = self.bounds[1].map(|y| y * EDGE as i32);
        (low - EDGE as i32..high + 2 * EDGE as i32)
            .rev()
            .find(|&y| self.voxel(VoxelPos::new(x, y, z)).is_some_and(|v| self.table.opaque(v.block())))
            .unwrap_or(NO_TOP)
    }

    /// Digs the voxel at `at`, with what goes along with it.
    fn dig(&mut self, at: VoxelPos) {
        let plan = expand_dig_faceted(at, self.table, self, |v| self.voxel(v)).expect("held");
        self.apply(plan);
    }

    /// Places `block` against what the player would see from `from` along `look`, if there is room for it,
    /// with what becomes whole along with it.
    fn place(&mut self, block: MorkBlockId, from: VoxelPos, look: Look) {
        let habitus = base_habitus();
        let position = MorkPosition::of_voxel_centre([from.x, from.y, from.z]);
        let voxel = |v| self.voxel(v);
        let aim = aim_faceted(&habitus, self.table, &position, habitus.eye_height, look, self, voxel);
        if let Some(build) = aim.and_then(|aim| aim.placing(block)) {
            let actor = ActorState { position, ..ActorState::default() };
            let plan = plan_faceted(&habitus, self.table, build, &actor, self, voxel, std::iter::empty());
            self.apply(plan.expect("aimed at"));
        }
    }

    fn apply(&mut self, plan: EditPlan) {
        for edit in plan.iter() {
            let (blocks, ground) = self.chunks.get_mut(&edit.at.chunk()).expect("held");
            let (x, y, z) = local_xyz(edit.at.index());
            blocks[edit.at.index()] = edit.voxel;
            ground.set_mark([x, y, z], voxel_mark(edit.voxel, self.table));
        }
    }

    /// Every chunk within the bounds with its mesh at each of `levels`, whose `surface_at` is `guess`.
    fn meshes<const LEVELS: usize>(
        &self,
        levels: [usize; LEVELS],
        guess: impl Fn(SquareView<'_>, VoxelPos, &HeldSides<'_>) -> MorkBlockId,
    ) -> [Vec<(ChunkPos, Vec<Quad>)>; LEVELS] {
        self.meshes_with(levels, guess, |_| true)
    }

    /// The same with only those of the chunks at the sides of each held that `holds` says, by their steps from it.
    fn meshes_with<const LEVELS: usize>(
        &self,
        levels: [usize; LEVELS],
        guess: impl Fn(SquareView<'_>, VoxelPos, &HeldSides<'_>) -> MorkBlockId,
        holds: impl Fn([i32; 3]) -> bool,
    ) -> [Vec<(ChunkPos, Vec<Quad>)>; LEVELS] {
        let mut mesher = Mesher::new();
        let mut volume = LightVolume::new();
        // Each chunk as a slot holds it, and the topmost opaque voxel of each column, as far up as the patch goes.
        let mut slots: BTreeMap<ChunkPos, Vec<u8>> = BTreeMap::new();
        let mut tops: BTreeMap<(i32, i32), ColumnTops> = BTreeMap::new();
        for (&at, (blocks, _)) in &self.chunks {
            store(blocks, slots.entry(at).or_insert_with(|| vec![0; SLOT_BYTES]));
            let tops = tops.entry((at.x, at.z)).or_insert([NO_TOP; AREA]);
            for (i, voxel) in blocks.iter().enumerate() {
                if self.table.opaque(voxel.block()) {
                    let (x, _, z) = local_xyz(i);
                    let top = &mut tops[column_index(x, z)];
                    *top = at.voxel(i).y.max(*top);
                }
            }
        }
        let mut out = levels.map(|_| Vec::new());
        for pos in Self::positions(self.bounds) {
            volume.begin(
                pos,
                std::array::from_fn(|i| {
                    let [dx, dz] = crate::world::light::neighbour_column_offset(i);
                    &tops[&(pos.x + dx, pos.z + dz)]
                }),
            );
            for n in 0..NEIGHBOURS {
                let [dx, dy, dz] = neighbour_offset(n);
                if ADJ.contains(&[dx, dy, dz]) && !holds([dx, dy, dz]) {
                    continue;
                }
                volume.lay_slot(n, &slots[&ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz)], self.table);
            }
            volume.flood(self.table);
            let adj = ADJ.map(|side| {
                let [dx, dy, dz] = side;
                self.chunk(ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz)).filter(|_| holds(side))
            });
            for (level, out) in levels.into_iter().zip(&mut out) {
                let mut quads = Vec::new();
                self.squares.read(square_of(pos), |built| {
                    let ground = &self.chunks[&pos].1;
                    mesher.mesh_faceted(&volume, ground, adj, |v, held| guess(built, v, held), level, &mut quads);
                });
                out.push((pos, quads));
            }
        }
        out
    }
}

fn assert_real_map_patch_watertight(patch: &RealPatch<'_>, label: &str) {
    let mut tris = Vec::new();
    let [meshes] = patch.meshes([0], |built, v, held| patch.told(built, v, held));
    for (pos, quads) in meshes {
        // Non-opaque panes (glass windows, lamps) omit faces hidden by opaque walls by
        // design; every opaque surface (natural ground, roads, walls, roofs, cuts) must
        // form a strictly closed 2-manifold across chunk borders.
        let opaque: Vec<Quad> = quads.iter().copied().filter(|q| patch.table.opaque(q.block())).collect();
        tris.extend(world_triangles(pos, &opaque));
    }
    let chk = check_closed(
        &tris,
        patch.bounds.map(|[low, _]| low * 16 * 64),
        patch.bounds.map(|[_, high]| (high + 1) * 16 * 64),
    );
    assert!(chk.triangles > 0, "{label} emitted no triangles");
    assert_eq!((chk.open, chk.twice, chk.degenerate), (0, 0, 0), "{label} mesh not watertight: {chk:?}");
}

#[test]
fn real_map_spawn_road_slope_and_village_are_watertight() {
    let shared = base_shared();
    let table = base_blocks();
    let mut wg = shared.worldgen();
    wg.faceted = 1;
    let map = shared.map().expect("base shared holds map");
    let squares = TestSquares::new(map.clone(), NEW_GROUND_SEED);

    for (label, bounds) in [
        ("spawn-road", [[-46, -43], [0, 1], [19, 22]]),
        ("village", [[-50, -47], [0, 2], [35, 38]]),
        ("road-on-slope", [[-27, -24], [3, 6], [262, 266]]),
    ] {
        assert_real_map_patch_watertight(&RealPatch::generate(&wg, &table, &squares, bounds), label);
    }
}

/// The ground passes a wall's or a floor's corner so near that where it crosses the face's diagonal rounds onto the
/// corner. The crossing beside it on the face's edge is then in one line with the first two corners.
#[test]
fn a_crossing_beside_a_rounded_corner_splits_the_edge_it_lies_on() {
    let shared = base_shared();
    let table = base_blocks();
    let mut wg = shared.worldgen();
    wg.faceted = 1;
    let squares = TestSquares::new(shared.map().expect("base shared holds map").clone(), NEW_GROUND_SEED);
    // Chunks at the map's own houses that hold such crossings.
    for at in [
        [-245, 2, 117],
        [-230, 0, -42],
        [-224, 0, -36],
        [-202, 0, 19],
        [-170, 0, 29],
        [-157, 1, 195],
        [-156, -1, 46],
        [-156, 1, 195],
        [-108, -1, -4],
        [-107, -1, -5],
        [-105, 0, 155],
        [-104, 0, 161],
        [-103, 0, 159],
        [-102, 0, 161],
        [-100, 0, 159],
        [-99, 0, 152],
        [-94, 0, 154],
        [-90, 0, 160],
        [-77, 0, -100],
        [-50, 0, 39],
        [-48, 0, 39],
        [-46, -1, -102],
        [-46, -1, -101],
        [-45, -1, -102],
        [-7, 0, -6],
        [1, 0, 108],
        [11, 0, 1],
        [51, -1, 82],
        [61, 0, 123],
        [91, 0, -44],
        [94, 1, 251],
        [99, -1, 190],
        [100, -1, 196],
        [103, 0, -58],
    ] {
        let patch = RealPatch::generate(&wg, &table, &squares, at.map(|at| [at, at]));
        assert_real_map_patch_watertight(&patch, &format!("chunk {at:?}"));
    }
}

/// The voxel whose block the unmarked natural ground at `at` is of: `at` itself where the ground
/// fills it, else the first filled one below, west, east, north, south of or above the sliver. None
/// if the ground there is marked, or a sliver that no block owns.
fn block_of_ground(patch: &RealPatch<'_>, at: VoxelPos) -> Option<VoxelPos> {
    let state = |v: VoxelPos| {
        let (x, y, z) = local_xyz(v.index());
        let ground = &patch.chunks[&v.chunk()].1;
        (ground.filled([x, y, z]), ground.mark([x, y, z]))
    };
    let (filled, mark) = state(at);
    if mark.is_some() {
        return None;
    }
    let beside = [[0, 0, 0], [0, -1, 0], [-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1], [0, 1, 0]];
    beside
        .into_iter()
        .skip(usize::from(!filled))
        .map(|[dx, dy, dz]| VoxelPos::new(at.x + dx, at.y + dy, at.z + dz))
        .find(|&v| state(v).0)
}

/// A line through the world along `axis`, and where it is along the two axes after that, in voxels.
#[derive(Clone, Copy, Debug)]
struct Line {
    axis: usize,
    across: [f64; 2],
}

impl Line {
    fn point(self, along: f64) -> [f64; 3] {
        let mut point = [along; 3];
        for (i, across) in self.across.into_iter().enumerate() {
            point[(self.axis + 1 + i) % 3] = across;
        }
        point
    }
}

/// A side of a block, or a place on the ground's surface, that a line comes through.
#[derive(Clone, Copy, Debug)]
struct Face {
    at: [f64; 3],
    axis: usize,
    /// Whether it looks the way the line goes, not back along it.
    ahead: bool,
    /// How squarely it looks along the line: 1 straight, 0 not at all.
    squarely: f64,
    block: MorkBlockId,
}

#[allow(clippy::float_arithmetic)]
impl Face {
    /// The corners of what is drawn lie on a grid of 64ths, and so a face may be this far off its place, in
    /// voxels, along a line that it looks along well.
    const OFF: f64 = 4.0 / 64.0;

    /// Whether a line shows a face well enough to be asked for it. One of the lines along the three axes
    /// does.
    fn seen_well(&self) -> bool {
        self.squarely > 0.5
    }

    fn is_in(&self, faces: &[Self]) -> bool {
        faces.iter().any(|face| {
            let off = (face.at[self.axis] - self.at[self.axis]).abs();
            off < Self::OFF && face.ahead == self.ahead && face.block == self.block
        })
    }
}

/// What a face is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    /// The ground's own surface.
    Surface,
    /// Ground beside a hole or something one sees through.
    Cut,
    /// A block with a shape of its own, of a house or placed.
    Built,
}

/// A face there is to be, of the block that `voxel` is drawn as: for a sliver, the one of `owner`.
#[derive(Clone, Copy, Debug)]
struct Wanted {
    face: Face,
    side: Side,
    voxel: VoxelPos,
    owner: VoxelPos,
}

struct Triangle {
    block: MorkBlockId,
    corners: [[f64; 3]; 3],
}

/// What is drawn of a patch, as triangles, by the columns of voxels along each axis that they lie in.
struct Drawn(BTreeMap<(usize, [i32; 2]), Vec<Triangle>>);

#[allow(clippy::float_arithmetic)]
impl Drawn {
    fn of(meshes: &[(ChunkPos, Vec<Quad>)]) -> Self {
        let mut out = Self(BTreeMap::new());
        for (chunk, quad) in meshes.iter().flat_map(|(chunk, quads)| quads.iter().map(move |&quad| (*chunk, quad))) {
            for triangle in world_triangles(chunk, &[quad]) {
                let corners = triangle.map(|corner| corner.map(|n| f64::from(n) / 64.0));
                for axis in 0..3 {
                    let [us, vs] = [(axis + 1) % 3, (axis + 2) % 3].map(|k| {
                        let [low, high] = [f64::min, f64::max].map(|most| corners.iter().map(|p| p[k]).reduce(most));
                        low.expect("corners").floor() as i32..=high.expect("corners").floor() as i32
                    });
                    for column in us.flat_map(|u| vs.clone().map(move |v| [u, v])) {
                        out.0.entry((axis, column)).or_default().push(Triangle { block: quad.block(), corners });
                    }
                }
            }
        }
        out
    }

    /// The faces that `line` comes through, but for those too thin for the grid of 64ths to tell which way
    /// they look.
    fn along(&self, line: Line) -> Vec<Face> {
        let axis = line.axis;
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let mut out = Vec::new();
        for &Triangle { block, corners: [a, b, c] } in
            self.0.get(&(axis, line.across.map(|n| n.floor() as i32))).into_iter().flatten()
        {
            let twice =
                |p: [f64; 2], q: [f64; 2], r: [f64; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
            let flat = |p: [f64; 3]| [p[u], p[v]];
            let shares = [[b, c], [c, a], [a, b]]
                .map(|[p, q]| twice(line.across, flat(p), flat(q)) / twice(flat(a), flat(b), flat(c)));
            if !shares.iter().all(|&share| share >= 0.0) {
                continue;
            }
            let side = |p: [f64; 3], q: [f64; 3]| [0, 1, 2].map(|k| q[k] - p[k]);
            let length = |p: [f64; 3]| p.iter().map(|n| n * n).sum::<f64>().sqrt();
            let [ab, ac] = [side(a, b), side(a, c)];
            let normal = [[1, 2], [2, 0], [0, 1]].map(|[m, n]| ab[m] * ac[n] - ab[n] * ac[m]);
            let longest = [ab, ac, side(b, c)].map(length).into_iter().fold(0.0, f64::max);
            if length(normal) / longest > 2.0 / 64.0 {
                let along = (0..3).map(|i| shares[i] * [a, b, c][i][axis]).sum();
                let squarely = normal[axis].abs() / length(normal);
                out.push(Face { at: line.point(along), axis, ahead: normal[axis] > 0.0, squarely, block });
            }
        }
        out
    }
}

/// The depth at `place` within a 2 m cell with the depths `corners`, and how it grows along each axis: of
/// the six tetrahedra that share the cell's long diagonal, by the one that `place` is in.
#[allow(clippy::float_arithmetic)]
fn depth_in_cell(corners: [i16; 8], place: [f64; 3]) -> (f64, [f64; 3]) {
    let mut order = [0, 1, 2];
    order.sort_by(|&a, &b| place[b].total_cmp(&place[a]));
    let (mut corner, mut depth, mut grows) = (0, f64::from(corners[0]), [0.0; 3]);
    for axis in order {
        let next = corner | 1 << axis;
        grows[axis] = (f64::from(corners[next]) - f64::from(corners[corner])) / f64::from(CELL_VOXELS as i32);
        depth += grows[axis] * place[axis];
        corner = next;
    }
    (depth, grows)
}

#[allow(clippy::float_arithmetic)]
impl RealPatch<'_> {
    /// The faces there are to be along lines through every voxel in all three directions.
    fn faces(&self, skin: &impl Fn(VoxelPos) -> MorkBlockId) -> Vec<(Line, Vec<Wanted>)> {
        let mut out = Vec::new();
        for axis in 0..3 {
            let [us, vs] = [1, 2].map(|i| {
                let [low, high] = self.bounds[(axis + i) % 3];
                low * EDGE as i32..(high + 1) * EDGE as i32
            });
            for (u, v) in us.flat_map(|u| vs.clone().map(move |v| (u, v))) {
                let [du, dv] = [[0.3, 0.1], [0.8, 0.6]][(u + v).rem_euclid(2) as usize];
                let line = Line { axis, across: [f64::from(u) + du, f64::from(v) + dv] };
                out.push((line, self.faces_along(line, skin)));
            }
        }
        out
    }

    /// The faces there are to be along `line` within the bounds, told from the ground's depths and the
    /// blocks alone: wherever something begins that one sees into, the block before it shows its side.
    fn faces_along(&self, line: Line, skin: &impl Fn(VoxelPos) -> MorkBlockId) -> Vec<Wanted> {
        /// What fills the line up to `to`, all in one voxel.
        struct Piece {
            to: f64,
            block: MorkBlockId,
            /// Of unmarked ground, how squarely its surface looks along the line.
            natural: Option<f64>,
            voxel: VoxelPos,
            owner: VoxelPos,
        }
        let [low, high] = [self.bounds[line.axis][0], self.bounds[line.axis][1] + 1].map(|c| c * EDGE as i32);
        let mut pieces: Vec<Piece> = Vec::new();
        for n in low - 1..=high {
            let [x, y, z] = line.point(f64::from(n)).map(|n| n.floor() as i32);
            let voxel = VoxelPos::new(x, y, z);
            let (blocks, ground) = &self.chunks[&voxel.chunk()];
            let (lx, ly, lz) = local_xyz(voxel.index());
            let end = f64::from(n + 1);
            if ground.mark([lx, ly, lz]).is_some() {
                let block = blocks[voxel.index()].block();
                pieces.push(Piece { to: end, block, natural: None, voxel, owner: voxel });
                continue;
            }
            if !ground.holds_ground([lx, ly, lz]) {
                pieces.push(Piece { to: end, block: AIR, natural: Some(0.0), voxel, owner: voxel });
                continue;
            }
            let owner = block_of_ground(self, voxel);
            let block = owner.map_or_else(|| skin(voxel), |of| self.voxel(of).expect("held").block());
            let owner = owner.unwrap_or(voxel);
            let corners = ground.cell_depths(lx / 4 + 4 * (lz / 4 + 4 * (ly / 4)));
            let cell = [x, y, z].map(|n| f64::from(n.div_euclid(CELL_VOXELS as i32) * CELL_VOXELS as i32));
            let depth_at = |along: f64| {
                let point = line.point(along);
                depth_in_cell(corners, [0, 1, 2].map(|k| point[k] - cell[k]))
            };
            // The line goes from one tetrahedron into the next where it is as far along as across.
            let mut stops = [0, 1].map(|i| {
                let across = line.across[i] - cell[(line.axis + 1 + i) % 3];
                (cell[line.axis] + across).clamp(f64::from(n), end)
            });
            stops.sort_by(f64::total_cmp);
            let mut from = f64::from(n);
            for to in stops.into_iter().chain([end]) {
                if to <= from {
                    continue;
                }
                let grows = depth_at(f64::midpoint(from, to)).1;
                let squarely = grows[line.axis].abs() / grows.iter().map(|g| g * g).sum::<f64>().sqrt();
                let [first, last] = [from, to].map(|along| depth_at(along).0);
                let mut push = |to, inside| {
                    let block = if inside { block } else { AIR };
                    pieces.push(Piece { to, block, natural: Some(squarely), voxel, owner });
                };
                if first.min(last) < 0.0 && first.max(last) > 0.0 {
                    push(from + (to - from) * first / (first - last), first > 0.0);
                }
                push(to, first.max(last) > 0.0 && last >= 0.0);
                from = to;
            }
        }
        let mut out = Vec::new();
        for [before, after] in pieces.array_windows() {
            let at = line.point(before.to);
            for (of, beside, ahead) in [(before, after, true), (after, before, false)] {
                let along = [of.voxel.x, of.voxel.y, of.voxel.z][line.axis];
                if !(low..high).contains(&along)
                    || of.block == AIR
                    || self.table.opaque(beside.block)
                    || of.block == beside.block
                {
                    continue;
                }
                // Only the surface leans. The side of a block, and of ground beside a hole, is square.
                let (side, squarely) = match (of.natural, beside.natural) {
                    (Some(squarely), Some(_)) => (Side::Surface, squarely),
                    (Some(_), None) => (Side::Cut, 1.0),
                    (None, _) => (Side::Built, 1.0),
                };
                let face = Face { at, axis: line.axis, ahead, squarely, block: of.block };
                out.push(Wanted { face, side, voxel: of.voxel, owner: of.owner });
            }
        }
        out
    }
}

/// How much [`judge_drawn`] has found drawn as it is, by kinds of place that all have to come up, and what
/// it hasn't.
#[derive(Debug, Default)]
struct Judged {
    /// On the ground's surface, by the axis it was seen along.
    surface: [usize; 3],
    /// On slivers whose owner lies across a border of 2 m cells, and of chunks.
    of_another_cell: usize,
    of_another_chunk: usize,
    /// On the ground's sides in holes and behind what one sees through, and on whole blocks, by block.
    cut: BTreeMap<MorkBlockId, usize>,
    built: BTreeMap<MorkBlockId, usize>,
    /// There, but not drawn; and drawn, but not there.
    missing: Vec<Wanted>,
    too_many: Vec<Face>,
}

/// Compares what is drawn of `patch` in `meshes` with the faces there are to be, `wanted`, both ways.
#[allow(clippy::float_arithmetic)]
fn judge_drawn(
    patch: &RealPatch<'_>,
    wanted: &[(Line, Vec<Wanted>)],
    meshes: &[(ChunkPos, Vec<Quad>)],
    skin: &impl Fn(VoxelPos) -> MorkBlockId,
) -> Judged {
    let drawn = Drawn::of(meshes);
    let mut judged = Judged::default();
    for (line, wanted) in wanted {
        // Where two faces meet, what is drawn may be of the other: a line just beside this one tells.
        let beside = [[-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]]
            .map(|off| Line { across: [0, 1].map(|i| line.across[i] + off[i] * 1.5 / 64.0), ..*line });
        let seen = drawn.along(*line);
        for one in wanted.iter().filter(|wanted| wanted.face.seen_well()) {
            if !one.face.is_in(&seen) && !beside.iter().any(|&line| one.face.is_in(&drawn.along(line))) {
                judged.missing.push(*one);
                continue;
            }
            let cell = |v: VoxelPos| [v.x, v.z].map(|n| n.div_euclid(CELL_VOXELS as i32));
            judged.of_another_cell += usize::from(cell(one.owner) != cell(one.voxel));
            judged.of_another_chunk += usize::from(one.owner.chunk() != one.voxel.chunk());
            match one.side {
                Side::Surface => judged.surface[line.axis] += 1,
                Side::Cut => *judged.cut.entry(one.face.block).or_default() += 1,
                Side::Built => *judged.built.entry(one.face.block).or_default() += 1,
            }
        }
        for face in seen.iter().filter(|face| face.seen_well()) {
            let is_there = |wanted: &[Wanted]| wanted.iter().any(|wanted| face.is_in(&[wanted.face]));
            if !is_there(wanted) && !beside.iter().any(|&line| is_there(&patch.faces_along(line, skin))) {
                judged.too_many.push(*face);
            }
        }
    }
    judged
}

/// The ground of a chunk is drawn the same before the chunks at its sides have come as after: at the edges of roads
/// and in and round tunnels, where a sliver is often of another block than its own place would say, on both sides. Its
/// light does change when they come, and with that which cells are split, so what is held against each other is how much
/// each cell shows of each block, each way.
#[test]
fn ground_is_drawn_as_the_same_blocks_with_the_chunks_beside_it_held_and_absent() {
    /// What rounding may move the edges of a cell by, as twice an area in 1/64 voxels: a side of a cell has 131,072.
    const HAIRLINE: i64 = 1024;
    let shared = base_shared();
    let table = base_blocks();
    let mut wg = shared.worldgen();
    wg.faceted = 1;
    let squares = TestSquares::new(shared.map().expect("base shared holds map"), NEW_GROUND_SEED);
    let (mut told, mut unlike) = (0, 0);
    for bounds in
        [[[-953, -949], [2, 2], [-1233, -1231]], [[-27, -25], [4, 5], [268, 270]], [[-46, -44], [0, 1], [19, 22]]]
    {
        let patch = RealPatch::generate(&wg, &table, &squares, bounds);
        let ground = |holds: bool, guess: &dyn Fn(SquareView<'_>, VoxelPos, &HeldSides<'_>) -> MorkBlockId| {
            let [meshes] = patch.meshes_with([0], guess, |_| holds);
            meshes
                .into_iter()
                .flat_map(|(pos, quads)| {
                    let mut areas: BTreeMap<_, [i64; 3]> = BTreeMap::new();
                    for quad in quads.iter().filter(|quad| quad.is_facet()) {
                        let [a, b, c] = quad.facet_verts().map(|v| v.map(i64::from));
                        let [p, q] = [b, c].map(|v| [0, 1, 2].map(|k| v[k] - a[k]));
                        let area = areas.entry((pos, quad.facet_cell(), quad.block())).or_default();
                        for (k, area) in area.iter_mut().enumerate() {
                            let (u, v) = ((k + 1) % 3, (k + 2) % 3);
                            *area += p[u] * q[v] - p[v] * q[u];
                        }
                    }
                    areas
                })
                .collect::<BTreeMap<_, _>>()
        };
        let asked = std::cell::RefCell::new(Vec::new());
        let absent = ground(false, &|built, v, held| {
            let block = patch.told(built, v, held);
            if SLIVER_SIDES.iter().any(|[dx, dy, dz]| held(VoxelPos::new(v.x + dx, v.y + dy, v.z + dz)).is_none()) {
                let own = natural_block_at(&wg, squares.map(), built, squares.seed(), v);
                asked.borrow_mut().push(block != own);
            }
            block
        });
        let held = ground(true, &|built, v, held| patch.told(built, v, held));
        for (at, area) in &absent {
            let off = held.get(at).map(|held| (0..3).map(|k| (held[k] - area[k]).abs()).max());
            assert!(off.flatten().is_some_and(|off| off < HAIRLINE), "{at:?}: {area:?}, {:?}", held.get(at));
        }
        assert_eq!(absent.len(), held.len(), "{bounds:?}");
        told += asked.borrow().len();
        unlike += asked.borrow().iter().filter(|&&unlike| unlike).count();
    }
    assert!(told > 200 && unlike > 1, "{told} slivers were told of, {unlike} as another block than their place is of");
}

/// A sliver whose owner is held is drawn as the block that has now, though a voxel before it in the order is not held:
/// that one is empty by nature, and is known to be.
#[test]
fn a_sliver_of_an_edited_owner_is_drawn_as_that_with_the_chunk_under_it_held_and_absent() {
    let shared = base_shared();
    let table = base_blocks();
    let mut wg = shared.worldgen();
    wg.faceted = 1;
    let squares = TestSquares::new(shared.map().expect("base shared holds map"), NEW_GROUND_SEED);
    let laid = squares.map().roads[0].surface;
    let mut patch = RealPatch::generate(&wg, &table, &squares, [[-27, -24], [3, 6], [264, 268]]);
    let floor = RealPatch::positions(patch.bounds).flat_map(|pos| {
        (0..EDGE * EDGE).map(move |i| pos.voxel(i)).inspect(|v| assert_eq!(v.index() / (EDGE * EDGE), 0))
    });
    let mut owners = Vec::new();
    for v in floor {
        let ground = &patch.chunks[&v.chunk()].1;
        let local = local_xyz(v.index()).into();
        if ground.mark(local).is_none()
            && ground.sliver(local)
            && let SliverOwner::Owned(owner) = sliver_owner(&patch, v)
            && owner.y == v.y
            && patch.voxel(owner).is_some_and(|voxel| voxel.block() != laid && voxel.block() != AIR)
        {
            owners.push(owner);
        }
    }
    let laid_faces = |patch: &RealPatch<'_>, holds_under: bool| {
        let told = |built: SquareView<'_>, v: VoxelPos, held: &HeldSides<'_>| patch.told(built, v, held);
        let [meshes] = patch.meshes_with([0], told, |side| holds_under || side != [0, -1, 0]);
        let faces = |quads: Vec<Quad>| {
            quads
                .iter()
                .filter(|quad| quad.is_facet() && quad.block() == laid)
                .map(|quad| quad.facet_verts())
                .collect::<Vec<_>>()
        };
        meshes.into_iter().map(|(pos, quads)| (pos, faces(quads))).collect::<Vec<_>>()
    };
    let faces_of = |meshes: &[(ChunkPos, Vec<_>)]| meshes.iter().map(|(_, faces)| faces.len()).sum::<usize>();
    let before = faces_of(&laid_faces(&patch, true));
    for &at in &owners {
        let (blocks, _) = patch.chunks.get_mut(&at.chunk()).expect("held");
        blocks[at.index()] = Voxel::bare(laid).expect("fits");
    }
    let held = laid_faces(&patch, true);
    assert_eq!(laid_faces(&patch, false), held);
    assert!(owners.len() > 20 && faces_of(&held) > before + 20, "{} owners, {before} faces before", owners.len());
}

/// The drawn faces of a patch near by and at the two steps farther out, none missing and none too many.
fn judge_each(wg: &MorkWorldgen, patch: &RealPatch<'_>) -> [Judged; 3] {
    let squares = patch.squares;
    let skin = |v: VoxelPos| {
        let ask = |built: SquareView<'_>| natural_block_at(wg, squares.map(), built, squares.seed(), v);
        squares.read(square_of(v.chunk()), ask)
    };
    let wanted = patch.faces(&skin);
    let guess = |_: SquareView<'_>, v: VoxelPos, _: &HeldSides<'_>| {
        let holds_ground = patch.chunks[&v.chunk()].1.holds_ground(local_xyz(v.index()).into());
        let of = block_of_ground(patch, v).filter(|_| holds_ground);
        assert_eq!(of, None, "{v:?} was guessed at, though the block it is of is known");
        skin(v)
    };
    let meshes = patch.meshes([0, 1, 2], guess);
    [0, 1, 2].map(|level| {
        let judged = judge_drawn(patch, &wanted, &meshes[level], &skin);
        let (missing, too_many) = (&judged.missing, &judged.too_many);
        assert!(
            missing.is_empty() && too_many.is_empty(),
            "at level {level}, {} missing, first {:?}, {} too many, first {:?}",
            missing.len(),
            missing.first(),
            too_many.len(),
            too_many.first()
        );
        judged
    })
}

/// Digs shafts down through all the layers of a patch, over corners of chunks and over borders of cells, and puts walls
/// and windows on the bottom of every other one, and on the ground and against slopes beside the rest, which stay open.
/// Which half stays open changes from chunk to chunk, and what the other is built on with from row to row. How often
/// nothing, a wall and a window has come to stand on the bottom, for each of the six places in a chunk.
fn dig_and_build(patch: &mut RealPatch<'_>, [wall, window]: [MorkBlockId; 2]) -> [[usize; 3]; 6] {
    let offsets = [[0, 0], [-1, 0], [0, -1], [-1, -1], [7, 8], [8, 8]];
    let shafts: Vec<(usize, [i32; 2], [i32; 2])> = RealPatch::positions([patch.bounds[0], [0, 0], patch.bounds[2]])
        .flat_map(|ChunkPos { x, z, .. }| {
            let at = move |[dx, dz]: [i32; 2]| [x * EDGE as i32 + dx, z * EDGE as i32 + dz];
            offsets.into_iter().enumerate().map(move |(n, offset)| (n, [x, z], at(offset)))
        })
        .collect();
    for &(_, _, [x, z]) in &shafts {
        for _ in 0..7 {
            patch.dig(VoxelPos::new(x, patch.top(x, z), z));
        }
    }

    let bottoms: Vec<i32> = shafts.iter().map(|&(_, _, [x, z])| patch.top(x, z)).collect();
    for &(n, [cx, cz], [x, z]) in &shafts {
        let nth = n as i32;
        let block = if (nth / 2 + cz).rem_euclid(2) == 0 { wall } else { window };
        let slanting = [[1.0, -1.0, 0.0], [0.0, -1.0, -1.0]][(nth / 2 + cz.div_euclid(2)).rem_euclid(2) as usize];
        let down = [0.0, -1.0, 0.0];
        let [x, z] = if (nth + cx + cz).rem_euclid(2) == 0 { [x, z] } else { [x + 3, z + 3] };
        for look in [down, down, slanting] {
            let from = VoxelPos::new(x, patch.top(x, z) + 3, z);
            patch.place(block, from, Look::along(look).expect("a direction"));
        }
    }
    let mut seen = [[0; 3]; 6];
    for (&(n, _, [x, z]), bottom) in shafts.iter().zip(bottoms) {
        let on = patch.voxel(VoxelPos::new(x, bottom + 1, z)).expect("held").block();
        let which = [AIR, wall, window].iter().position(|&block| block == on).expect("one of the three");
        seen[n][which] += 1;
    }
    seen
}

/// What is drawn is what is there, no face too few and none too many, and of the block that is there: on
/// gentle and steep land, over the borders of cells and chunks, in holes, on and beside what is placed,
/// near by and far away. With every chunk round it held, the only thing guessed is what a sliver is of that
/// no block owns: a corner of ground that only edges join to the rest.
#[test]
fn natural_ground_is_drawn_as_the_block_it_is_near_and_far_dug_or_built_on() {
    let shared = base_shared();
    let table = base_blocks();
    let mut wg = shared.worldgen();
    wg.faceted = 1;
    let squares = TestSquares::new(shared.map().expect("base shared holds map"), NEW_GROUND_SEED);
    let mut patch = RealPatch::generate(&wg, &table, &squares, [[-27, -24], [3, 6], [265, 269]]);

    let judge = |patch: &RealPatch<'_>| {
        judge_each(&wg, patch).map(|judged| {
            assert!(judged.surface.iter().all(|&n| n > 1_000), "{judged:?}");
            assert!(judged.of_another_cell > 100 && judged.of_another_chunk > 100, "{judged:?}");
            judged
        })
    };

    let layers = [wg.surface, wg.subsoil, wg.rock];
    // A bank that goes over the border of two map squares, as nothing has touched it.
    let squares = TestSquares::new(squares.map().clone(), 77_777);
    judge(&RealPatch::generate(&wg, &table, &squares, [[-590, -586], [7, 9], [-1921, -1920]]));

    // One look at the patch sees its ground as it is by nature, dug and built on.
    let placed =
        |opaque| (1..=255).find(|&id| table.placeable(id) && table.opaque(id) == opaque && !layers.contains(&id));
    let [wall, window] = [true, false].map(|opaque| placed(opaque).expect("the base set has one"));
    let seen = dig_and_build(&mut patch, [wall, window]);
    assert!(seen.as_flattened().iter().all(|&shafts| shafts > 2), "open, with a wall and with a window: {seen:?}");
    let judged = judge(&patch);
    for judged in &judged {
        assert!(layers.iter().all(|layer| judged.cut.get(layer).is_some_and(|&n| n > 100)), "{judged:?}");
        assert!([wall, window].iter().all(|block| judged.built.get(block).is_some_and(|&n| n > 100)), "{judged:?}");
    }
}

/// The same where the ground changes: at the border of two countries, on patches of each in the other, and at the edge
/// of a farm on rock, with holes over both; what lies between the holes is as nothing has touched it.
#[test]
fn ground_is_drawn_as_the_block_it_is_where_it_changes() {
    let shared = base_shared();
    let table = base_blocks();
    let mut wg = shared.worldgen();
    wg.faceted = 1;
    let squares = TestSquares::new(shared.map().expect("base shared holds map"), NEW_GROUND_SEED);
    // A slope that goes over the border of a country of rock and one of grass, within chunks and at their edges, with
    // patches of each in the other.
    let mut border = RealPatch::generate(&wg, &table, &squares, [[-291, -289], [7, 8], [297, 299]]);
    let surface = |x: i32, z: i32| {
        let ask = |built: SquareView<'_>| built.list.layers(squares.map(), NEW_GROUND_SEED, x.into(), z.into());
        squares.read(square_of_voxel(x, z), ask).surface
    };
    let along = |edge: i32| (297 * 16..300 * 16).any(|z| surface(edge * 16 - 1, z) != surface(edge * 16, z));
    assert!([-290, -289].into_iter().any(along), "a country ends at a chunk's edge there");

    let layers = [wg.surface, wg.subsoil, wg.rock];
    // Holes over the edges of those patches: of columns with one of the other ground beside, some of them in each
    // country.
    let country_s = |x: i32, z: i32| {
        let map = squares.map();
        map.countries[map.nearest_country(NEW_GROUND_SEED, x.into(), z.into())].layers.surface
    };
    let (mut at_edges, mut dug) = ([0; 2], [0; 2]);
    for (x, z) in (297 * 16..300 * 16).flat_map(|z| (-291 * 16..-288 * 16).map(move |x| (x, z))) {
        let of = surface(x, z);
        if of != country_s(x, z) && (surface(x + 1, z) != of || surface(x, z + 1) != of || surface(x - 1, z) != of) {
            let of_rock = usize::from(of == wg.rock);
            at_edges[of_rock] += 1;
            if at_edges[of_rock] % 2 != 0 {
                continue;
            }
            dug[of_rock] += 1;
            for _ in 0..3 {
                border.dig(VoxelPos::new(x, border.top(x, z), z));
            }
        }
    }
    assert!(dug.iter().all(|&holes| holes > 3), "holes at the edge of grass on rock, and of rock on grass: {dug:?}");
    for judged in judge_each(&wg, &border) {
        assert!(judged.surface.iter().all(|&n| n > 50) && judged.of_another_chunk > 50, "{judged:?}");
        assert!(layers.iter().all(|layer| judged.cut.contains_key(layer)), "{judged:?}");
    }

    // The edge of a farm on rock, whose ground is another than the land's, and holes over it.
    let mut farm = RealPatch::generate(&wg, &table, &squares, [[-209, -206], [-2, 0], [-618, -616]]);
    let row = -9857;
    let holes = (-3332..-3300).step_by(3);
    let over = |of| holes.clone().any(|x| surface(x, row) == of);
    assert!(over(wg.surface) && over(wg.rock), "the holes go over the farm's edge");
    let drawn = |judged: &Judged| judged.surface.iter().sum::<usize>() > 1_000 && judged.of_another_chunk > 50;
    for x in holes {
        for _ in 0..3 {
            farm.dig(VoxelPos::new(x, farm.top(x, row), row));
        }
    }
    for judged in judge_each(&wg, &farm) {
        assert!(drawn(&judged) && layers.iter().all(|layer| judged.cut.contains_key(layer)), "{judged:?}");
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
    volume.lay(neighbour(0, 0, 0), words(&slot0), &table);
    volume.lay(neighbour(1, 0, 0), words(&slot1), &table);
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
