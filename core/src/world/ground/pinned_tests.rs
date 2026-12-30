//! What a client builds of the new ground is what the server has, on every platform and build
//! (D-276Z5EFVMZJ73CIW): finished chunks and the plants of their columns, at spots found by a rule from the map.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use super::*;
use crate::content::SharedContent;
use crate::world::chunk::{Blocks, air};
use crate::world::coords::{ColumnPos, EDGE, local_xyz};
use crate::world::hash::{OFFSET_BASIS, fnv1a_step};
use crate::world::map::{Builder, NODE, SQUARE, Square, square_of, square_of_voxel};
use crate::world::plants::{ColumnPlants, PlantRules, plant_rise, wood_field};
use crate::world::worldgen::WORLDGEN_VERSION;

const SEED: u64 = 5;
/// The side of a chunk, in voxels.
const SIDE: i32 = EDGE as i32;

/// A content set with what of it the chunks and plants of its squares are made from.
struct Ground {
    wg: MorkWorldgen,
    table: MorkBlockTable,
    map: Map,
    rules: PlantRules,
    squares: TestSquares,
    blocks: Vec<String>,
    kinds: Vec<String>,
    villages: usize,
    /// The finished chunks made so far.
    made: RefCell<BTreeMap<ChunkPos, Rc<Finished>>>,
}

/// One finished chunk.
struct Finished {
    blocks: Box<Blocks>,
    ground: ChunkGround,
}

/// What has been met going up one column of voxels.
#[derive(Clone, Copy, Default)]
struct Upward {
    /// Ground, and open air over it.
    under: bool,
    open: bool,
    /// The block of the highest voxel the ground fills.
    top: Option<MorkBlockId>,
}

/// What a spot's chunks and plants hold.
#[derive(Default)]
struct Held {
    digest: Vec<u8>,
    blocks: BTreeSet<String>,
    /// Whether some column of voxels has open air with the ground both under and over it.
    bored: bool,
    /// Along x and along z: whether some sliver's owner is one of the two voxels beside it there, with both
    /// filled, so that the order of those two sides decides.
    between: [bool; 2],
    /// The blocks that are the topmost filled voxel of some column of voxels.
    surfaces: BTreeSet<MorkBlockId>,
    /// The cells that could hold a plant, and the trees that stand in them.
    cells: usize,
    trees: usize,
}

impl Held {
    fn number(&mut self, n: i64) {
        self.digest.extend(n.to_le_bytes());
    }

    /// The name and a NUL after it, so that no two lists of names run together alike.
    fn name(&mut self, name: &str) {
        self.digest.extend(name.bytes().chain([0]));
    }

    fn hash(&self) -> u64 {
        self.digest.iter().copied().fold(OFFSET_BASIS, fnv1a_step)
    }
}

impl Ground {
    fn of(set: &str) -> Self {
        let shared = SharedContent::load(&mork_test_support::content::compiled(set)).expect("the set loads");
        let map = shared.map().expect("the set has a map").clone();
        let content = &shared.worldgen;
        let places = content.map.as_ref().and_then(|map| map.places.as_ref()).expect("the set has places");
        let villages = places.keys().position(|name| name.ends_with(":village")).expect("the set has villages");
        let kinds = content.plants.as_ref().expect("the set has plants").kinds.keys().cloned().collect();
        Self {
            wg: shared.worldgen(),
            table: shared.table(),
            rules: shared.plants().expect("the set resolves its plants"),
            squares: TestSquares::new(map.clone(), SEED),
            blocks: shared.names().into_iter().map(str::to_owned).collect(),
            kinds,
            villages,
            map,
            made: RefCell::default(),
        }
    }

    /// The height of the land at a voxel column, in voxels.
    fn land(&self, [x, z]: [i32; 2]) -> i32 {
        let square = square_of_voxel(x, z);
        self.squares.make(square);
        let q = self.squares.read(square, |built| built.list.foot(&self.map, SEED, x.into(), z.into()).ground);
        i32::try_from(q.div_euclid(Q)).expect("the land is within the world")
    }

    /// Adds the chunks of the chunk column `[cx, cz]` that hold the voxel rows `rows`, and the column's plants.
    fn column(&self, [cx, cz]: [i32; 2], rows: [i32; 2], held: &mut Held) {
        let low = VoxelPos::new(cx * SIDE, rows[0], cz * SIDE).chunk();
        let square = square_of(low);
        self.squares.make(square);
        let mut upward = [Upward::default(); EDGE * EDGE];
        for cy in low.y..=VoxelPos::new(cx * SIDE, rows[1], cz * SIDE).chunk().y {
            self.chunk(ChunkPos::new(cx, cy, cz), &mut upward, held);
        }
        held.surfaces.extend(upward.iter().filter_map(|column| column.top));
        self.squares.read(square, |built| self.plants(built, ColumnPos::new(cx, cz), held));
    }

    /// The finished chunk at `pos`, made once.
    fn finished(&self, pos: ChunkPos) -> Rc<Finished> {
        if let Some(finished) = self.made.borrow().get(&pos) {
            return Rc::clone(finished);
        }
        let square = square_of(pos);
        self.squares.make(square);
        let finished = self.squares.read(square, |built| {
            let mut blocks = air();
            let ground = generate_map_chunk(&self.wg, &self.table, &self.map, built, SEED, pos, &mut blocks);
            Rc::new(Finished { blocks, ground })
        });
        self.made.borrow_mut().insert(pos, Rc::clone(&finished));
        finished
    }

    /// Adds every voxel of the finished chunk: its block and mode, its mark, and if it is a sliver, what it is of
    /// and which voxel owns it, asked as a client asks over the chunk and its six neighbours. After them come the
    /// depths that the chunk holds.
    fn chunk(&self, pos: ChunkPos, upward: &mut [Upward; EDGE * EDGE], held: &mut Held) {
        let centre = self.finished(pos);
        let ground = &centre.ground;
        let slivers: Vec<[usize; 3]> = (0..EDGE * EDGE * EDGE)
            .map(|i| {
                let (x, y, z) = local_xyz(i);
                [x, y, z]
            })
            .filter(|&at| ground.sliver(at))
            .collect();
        // The neighbours that some sliver lies against, in the order `AdjacentGround` takes them.
        let around = [(0, 0), (0, EDGE - 1), (1, 0), (1, EDGE - 1), (2, 0), (2, EDGE - 1)].map(|(axis, face)| {
            let mut off = [0; 3];
            off[axis] = if face == 0 { -1 } else { 1 };
            let at = ChunkPos::new(pos.x + off[0], pos.y + off[1], pos.z + off[2]);
            (slivers.iter().any(|sliver| sliver[axis] == face) && at.in_world()).then(|| self.finished(at))
        });
        let adj = around.each_ref().map(|side| side.as_ref().map(|side| &side.ground));
        let adjacent = AdjacentGround { centre: pos, ground, adj };
        let square = square_of(pos);
        self.squares.make(square);
        self.squares.read(square, |built| {
            for y in 0..EDGE {
                for z in 0..EDGE {
                    for x in 0..EDGE {
                        let v = pos.voxel(local_index(x, y, z));
                        let voxel = centre.blocks[local_index(x, y, z)];
                        let name = &self.blocks[usize::from(voxel.block())];
                        held.name(name);
                        held.blocks.insert(name.clone());
                        held.number(Voxel::code_of(voxel.bits()).into());
                        held.number(match ground.mark([x, y, z]) {
                            None => 0,
                            Some(Mark::Nothing) => 1,
                            Some(Mark::Whole) => 2,
                            Some(Mark::Shaped(shape)) => 3 + i64::from(shape.code()),
                        });
                        if ground.sliver([x, y, z]) {
                            let of = generated_sliver_block(&self.wg, &self.map, built, SEED, v, &|_| None);
                            held.name(&self.blocks[usize::from(of)]);
                            let SliverOwner::Owned(owner) = sliver_owner(&adjacent, v) else {
                                panic!("the chunks around {v:?} do not tell who owns its sliver");
                            };
                            let offset = [owner.x - v.x, owner.y - v.y, owner.z - v.z];
                            for n in offset {
                                held.number(n.into());
                            }
                            let filled = |at: VoxelPos| {
                                let chunk = facets::Ground::chunk(&adjacent, at.chunk());
                                let (x, y, z) = local_xyz(at.index());
                                chunk.expect("a neighbour was made").filled([x, y, z])
                            };
                            for (axis, step) in [(0, [1, 0, 0]), (1, [0, 0, 1])] {
                                let beside = [-1, 1].map(|way| step.map(|n| way * n));
                                held.between[axis] |= beside.contains(&offset)
                                    && beside.iter().all(|[x, y, z]| filled(VoxelPos::new(v.x + x, v.y + y, v.z + z)));
                            }
                        } else {
                            held.name("");
                        }
                        let column = &mut upward[x + EDGE * z];
                        if ground.filled([x, y, z]) {
                            held.bored |= column.open;
                            column.under = true;
                            column.top = Some(voxel.block());
                        } else {
                            column.open |= column.under;
                        }
                    }
                }
            }
        });
        ground.nodes().iter().for_each(|&depth| held.number(depth.into()));
    }

    /// Adds the column's plants, cell by cell, with all that places and draws them.
    fn plants(&self, built: SquareView<'_>, column: ColumnPos, held: &mut Held) {
        for plant in ColumnPlants::of(&self.map, &self.rules, built, SEED, column, 0).plants {
            held.cells += 1;
            let Some(plant) = plant else {
                held.number(0);
                continue;
            };
            let kind = self.rules.kind(plant.kind);
            held.number(1);
            held.name(&self.kinds[usize::from(plant.kind)]);
            held.name(kind.shape.as_str());
            let rise = plant_rise(&self.map, built.list, SEED, &plant);
            for n in [plant.at[0], plant.at[1], plant.height, plant.steep, rise[0], rise[1]] {
                held.number(n);
            }
            held.number(plant.large.into());
            held.number(plant.look.into());
            held.trees += usize::from(kind.tree);
        }
    }

    /// The chunk columns that the voxel columns from `low` to `high` lie in.
    fn columns(low: [i32; 2], high: [i32; 2]) -> impl Iterator<Item = [i32; 2]> {
        let [x, z] = [0, 1].map(|axis| low[axis].div_euclid(SIDE)..=high[axis].div_euclid(SIDE));
        z.flat_map(move |z| x.clone().map(move |x| [x, z]))
    }

    /// The chunks that hold the land of the voxel columns from `low` to `high`, and their plants.
    fn land_chunks(&self, low: [i32; 2], high: [i32; 2]) -> Held {
        let mut held = Held::default();
        for [cx, cz] in Self::columns(low, high) {
            let nodes = (0..=SIDE).step_by(NODE as usize);
            let heights: Vec<i32> = nodes
                .clone()
                .flat_map(|z| nodes.clone().map(move |x| [cx * SIDE + x, cz * SIDE + z]))
                .map(|at| self.land(at))
                .collect();
            let low = *heights.iter().min().expect("a column has nodes");
            let high = *heights.iter().max().expect("a column has nodes");
            self.column([cx, cz], [low - 1, high], &mut held);
        }
        held
    }

    /// Eastward from the start, by the first border between two countries whose open ground differs, the first
    /// spot where the skin changes, patches of one in the other counted: the two countries' blocks there.
    fn border(&self) -> ([i32; 2], [MorkBlockId; 2]) {
        let country = |x: i64| self.map.countries[self.map.nearest_country(SEED, x, 0)].layers.surface;
        let skin = |x: i64| {
            let square = square_of_voxel(i32::try_from(x).expect("near the start"), 0);
            self.squares.make(square);
            self.squares.read(square, |built| built.list.layers(&self.map, SEED, x, 0).surface)
        };
        let step = i64::from(SIDE);
        let near = (1..1 << 16)
            .map(|n| n * step)
            .find(|&x| country(x) != country(x - step))
            .expect("countries of unlike ground lie east of the start");
        let x = (-16..16)
            .map(|n| near + n * step)
            .find(|&x| skin(x) != skin(x - step))
            .expect("the skin changes by the border");
        ([i32::try_from(x).expect("near the start"), 0], [skin(x - step), skin(x)])
    }

    /// The squares ring by ring outward from the start's, each with its list.
    fn outward(&self) -> impl Iterator<Item = (Square, Box<List>)> {
        let mut builder = Box::new(Builder::new());
        (0_i64..32)
            .flat_map(|ring| {
                let side = move || -ring..=ring;
                side().flat_map(move |z| side().map(move |x| [x, z])).filter(move |[x, z]| x.abs().max(z.abs()) == ring)
            })
            .map(move |square| {
                let mut list = Box::new(List::new());
                builder.build(&self.map, SEED, square, &mut list);
                (square, list)
            })
    }

    /// The first mouth of a tunnel whose road runs more along x than along z there, and the first whose road
    /// does not, outward: where the road's middle goes into a bore, and the road's height there.
    fn mouths(&self) -> [([i32; 2], i32); 2] {
        let narrow = |n: i64| i32::try_from(n).expect("near the start");
        let mut found = [None; 2];
        for (square, list) in self.outward() {
            let inside = |at: [i64; 2]| (0..2).all(|axis| at[axis].div_euclid(SQUARE) == square[axis]);
            let spots: Vec<_> = list.road_spots().collect();
            for pair in spots.windows(2) {
                let [(out, _, false), (at, height, true)] = [pair[0], pair[1]] else { continue };
                let run = [0, 1].map(|axis| (at[axis] - out[axis]).abs());
                if run.iter().all(|&off| off <= 4 * i64::from(SIDE)) && inside(out) && inside(at) {
                    let mouth = (at.map(narrow), narrow(height.div_euclid(Q)));
                    found[usize::from(run[1] > run[0])].get_or_insert(mouth);
                }
            }
            if let [Some(x), Some(z)] = found {
                return [x, z];
            }
        }
        panic!("roads go through hills along x and along z");
    }

    /// The chunks and plants at a mouth, which have a bore, and a sliver whose owner hangs on the order of the two
    /// sides on `axis`, along which the road runs.
    fn at_mouth(&self, ([x, z], road): ([i32; 2], i32), axis: usize) -> Held {
        let mut held = Held::default();
        for at in Self::columns([x - SIDE / 2, z - SIDE / 2], [x + SIDE / 2, z + SIDE / 2]) {
            self.column(at, [road - 1, road + SIDE - 1], &mut held);
        }
        assert!(held.bored, "no bore at the mouth at {x} {road} {z}");
        assert!(held.between[axis], "no sliver at the mouth at {x} {road} {z} has the order of two sides decide");
        held
    }

    /// The porch's deck and the floor of the first house that has one, in the first village outward that does.
    fn porch(&self) -> ([i32; 2], [i32; 2], i32) {
        self.outward()
            .filter(|(_, list)| list.own_place().is_some_and(|place| place.kind == Some(self.villages)))
            .find_map(|(square, _)| {
                self.squares.make(square);
                self.squares.read(square, |built| {
                    built.buildings.iter().find_map(|building| {
                        let deck = self.map.buildings.outwork_areas(&building.placed).deck?;
                        Some((deck.min, deck.max, building.placed.origin[1]))
                    })
                })
            })
            .expect("a village has a house with a porch")
    }

    /// Southward from the start, the first spot where one country has the whole share and its wood is at its
    /// thickest, all round: the spot, and that thickness, out of 256 a cell.
    fn wood(&self) -> ([i32; 2], i64) {
        let step = 4 * i64::from(SIDE);
        let thick = |x: i64, z: i64| {
            let (shares, whole, nearest) = self.map.shares(SEED, x, z);
            let grow = &self.rules.countries[nearest].grow;
            (shares[nearest] == whole && wood_field(SEED, x, z) >= (grow.edge + 8) * Q).then_some(grow.thick)
        };
        let (z, chance) = (1..1 << 16)
            .map(|n| n * step)
            .find_map(|z| {
                let around = [[-step, 0], [step, 0], [0, -step], [0, step]];
                around.iter().all(|[x, dz]| thick(*x, z + dz).is_some()).then(|| thick(0, z))?.map(|chance| (z, chance))
            })
            .expect("a wood lies south of the start");
        ([0, i32::try_from(z).expect("near the start")], chance)
    }
}

/// Chunks of the new ground and the plants of their columns, at a border of countries, two tunnels' mouths, a
/// village's house with a porch, and a wood, each hashed to one pinned value. Blocks and plant kinds are hashed
/// by name (D-KXNRJ3JUHPPXMNEZ).
#[test]
fn the_ground_is_pinned_across_builds() {
    let open = Ground::of("new-ground");

    let ([x, z], surfaces) = open.border();
    let border = open.land_chunks([x - SIDE, z], [x, z]);
    for surface in surfaces {
        let name = &open.blocks[usize::from(surface)];
        assert!(border.surfaces.contains(&surface), "{name} is nowhere the surface at the border at {x} {z}");
    }

    // A road along x and one along z: at each, the owners of some slivers hang on the order of two other sides.
    let [along_x, along_z] = open.mouths();
    let [x_mouth, z_mouth] = [open.at_mouth(along_x, 0), open.at_mouth(along_z, 1)];

    let (wood_at, thickness) = open.wood();
    let wood = open.land_chunks(wood_at, wood_at.map(|c| c + SIDE));
    // Half of what the wood's thickness gives its cells, which trees out in the open do not come near.
    let least = (wood.cells * usize::try_from(thickness).expect("a chance")).div_ceil(512);
    assert!(least > 1 && wood.trees >= least, "{} trees of {least} in the wood at {wood_at:?}", wood.trees);

    // `new-ground` has no porch: this set is it with a house that has one among its villages' plans.
    let built = Ground::of("trial-slate-house");
    let (low, high, floor) = built.porch();
    let mut porch = Held::default();
    for at in Ground::columns(low, high.map(|c| c - 1)) {
        built.column(at, [floor - 1, floor + 4], &mut porch);
    }
    assert!(porch.blocks.contains("mork.building-blocks:wood_post"), "no porch at {low:?}: {:?}", porch.blocks);

    // The version with the pins, so that new pins do not go in without a new number.
    let [border, x_mouth, z_mouth, porch, wood] = [border, x_mouth, z_mouth, porch, wood].map(|held| held.hash());
    let pins = (WORLDGEN_VERSION, border, x_mouth, z_mouth, porch, wood);
    assert_eq!(
        pins,
        (
            9,
            1_836_853_231_433_014_691,
            12_424_223_400_941_943_708,
            4_676_340_348_364_134_335,
            8_342_492_414_393_066_791,
            9_336_181_810_198_057_865
        )
    );
}
