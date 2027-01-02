//! Chunks of generated ground for the port to Blood, chosen for what is rare in them: of the content's own map, of maps
//! made so that they have what it has not, and of random lawful ones (`maps`). Each is judged after it is made, by what
//! it holds, and `Tally::hold` fails where too few of a kind were met.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "places and counts lie far within every type here"
)]
#![allow(dead_code, reason = "no oracle uses all of it")]

use std::collections::BTreeSet;
use std::error::Error;
use std::rc::Rc;

use mork_core::content::SharedContent;
use mork_core::movement::facets::{ChunkGround, Mark, NODES_A_SIDE};
use mork_core::world::ChunkPos;
use mork_core::world::block::MorkBlockTable;
use mork_core::world::chunk::{Blocks, air};
use mork_core::world::coords::{AREA, EDGE, MAX_CHUNK_XZ, MAX_Y, MIN_Y, VOLUME, VoxelPos, local_index};
use mork_core::world::ground::{SquareView, generate_map_chunk};
use mork_core::world::map::{
    About, Builder, Country, Foot, Layers, List, MAX_CUT, MAX_HALF_WIDTH, MAX_TUNNEL_RISE, MAX_WAY_COST, Past, Q,
    SQUARE, Square, WayCosts,
};
use mork_core::world::shape::SolidShape;
use mork_core::world::voxel::Voxel;
use mork_core::world::worldgen::MorkWorldgen;

#[path = "../maps/mod.rs"]
pub mod maps;

use maps::{Draw, Ground, SEEDS};

/// A cell's edge in voxels.
const CELL: i64 = 4;
/// A chunk's edge, and how many chunks a square has along a side.
const SIDE: i64 = EDGE as i64;
const CHUNKS: i64 = SQUARE / SIDE;
/// How high over its nodes a tread's top lies at the most.
const TREAD_SPREAD: i64 = 3 * Q;

/// What a chunk is counted for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A road's own surface lies in it.
    Road,
    /// The ground's surface goes through a cell of it that is steeper than content lets anyone walk.
    Steep,
    /// A bore empties some of it under the ground.
    Tunnel,
    /// That, and open sky: a bore's mouth, or a cut before one.
    Mouth,
    /// It lies at its square's border.
    Border,
    /// The level parts of two roads overlap on a tread in it.
    Junction,
    /// A bore empties some of it more than 128 voxels under the ground.
    Deep,
    /// A road that only the square beside has shapes a node next to it. Its voxels go by such a node only where the
    /// ground is as sheer as a wall there.
    Past,
    /// It lies in one of the world's outermost squares.
    End,
    /// It is one of the world's top chunks, and not of air alone.
    Top,
    /// It is one of the world's bottom chunks, and not of rock alone.
    Bottom,
    /// Countries whose surfaces and whose subsoils both differ meet in it.
    Countries,
    /// The edge of a place whose ground is another than its country's goes through it.
    Ragged,
    /// It is of a random lawful map.
    Random,
    /// All air, which only its blocks tell: the ground fills a cell beside its surface.
    NearAir,
    /// All rock, which only its blocks tell: the ground does not reach far enough over it or beside it.
    NearRock,
    /// Told to be all air or all rock without being filled.
    Told,
    /// It lies `MAX_CHUNK_XZ` out, where a square has chunks of the world in its first row alone.
    Last,
}

/// The kinds, and how many of 2,400 chunks are each at least; of `Told`, at most.
const WANTED: [(Kind, usize); 18] = [
    (Kind::Road, 200),
    (Kind::Steep, 200),
    (Kind::Tunnel, 200),
    (Kind::Mouth, 50),
    (Kind::Border, 200),
    (Kind::Junction, 50),
    (Kind::Deep, 20),
    (Kind::Past, 10),
    (Kind::End, 50),
    (Kind::Top, 20),
    (Kind::Bottom, 20),
    (Kind::Countries, 100),
    (Kind::Ragged, 100),
    (Kind::Random, 300),
    (Kind::NearAir, 30),
    (Kind::NearRock, 30),
    (Kind::Told, 200),
    (Kind::Last, 20),
];
const KINDS: usize = WANTED.len();
const PER: usize = 2_400;

/// A square with the roads past it, and what its ground is made of.
pub struct Built {
    pub ground: Rc<Ground>,
    pub worldgen: MorkWorldgen,
    table: Rc<MorkBlockTable>,
    /// Whether the map is a random one.
    random: bool,
    pub seed: u64,
    pub square: Square,
    list: Box<List>,
    past: Past,
}

/// A chunk as the Rust generates it.
pub struct Chunk {
    pub at: ChunkPos,
    pub blocks: Box<Blocks>,
    pub ground: ChunkGround,
    /// Bit `k` is for the kind that is `k`.
    pub kinds: u32,
}

impl Chunk {
    pub const fn is(&self, kind: Kind) -> bool {
        self.kinds >> kind as u32 & 1 == 1
    }
}

impl Built {
    pub fn view(&self) -> SquareView<'_> {
        SquareView { list: &self.list, past: self.past.roads(), buildings: &[], doors: &[] }
    }

    /// Another square of the same ground and seed.
    pub fn beside(&self, builder: &mut Builder, square: Square) -> Self {
        let mut list = Box::new(List::new());
        let past = builder.build_with_past(&self.ground.map, self.seed, square, &mut list);
        let (ground, table) = (Rc::clone(&self.ground), Rc::clone(&self.table));
        Self { ground, worldgen: self.worldgen, table, random: self.random, seed: self.seed, square, list, past }
    }

    fn foot(&self, x: i64, z: i64) -> Foot {
        self.past.roads().foot(&self.list, &self.ground.map, self.seed, x, z)
    }

    /// Whether it is one of the world's outermost squares.
    fn is_at_end(&self) -> bool {
        let end = (1 << 30) / SQUARE;
        self.square.iter().any(|&n| n == -end || n >= end - 1)
    }

    /// The chunk at `at`, and its ground.
    pub fn generate(&self, at: ChunkPos, out: &mut Blocks) -> ChunkGround {
        generate_map_chunk(&self.worldgen, &self.table, &self.ground.map, self.view(), self.seed, at, out)
    }

    fn chunk(&self, at: ChunkPos) -> Chunk {
        let mut blocks = air();
        let ground = self.generate(at, &mut blocks);
        let mut chunk = Chunk { at, blocks, ground, kinds: 0 };
        let mut kinds = self.surface_kinds(&chunk);
        kinds.extend(self.node_kinds(&chunk));
        let holds = |kind: Kind| kinds.contains(&(kind as u32));
        let sides = [at.x, at.z].map(|n| i64::from(n).rem_euclid(CHUNKS));
        let all = |voxel: Voxel| chunk.blocks.iter().all(|&v| v == voxel);
        let rock = Voxel::bare(self.worldgen.rock).expect("the rock is a block");
        let told = holds(Kind::Told);
        let more = [
            (Kind::Border, sides.iter().any(|&n| n == 0 || n == CHUNKS - 1)),
            (Kind::End, self.is_at_end()),
            (Kind::Top, (at.y + 1) * EDGE as i32 == MAX_Y && !all(Voxel::default())),
            (Kind::Bottom, at.y * EDGE as i32 == MIN_Y && !all(rock)),
            (Kind::Random, self.random),
            (Kind::Past, self.is_shaped_from_beside(at)),
            (Kind::NearAir, all(Voxel::default()) && !told),
            (Kind::NearRock, all(rock) && !told),
            (Kind::Last, [at.x, at.z].contains(&(MAX_CHUNK_XZ as i32))),
        ];
        kinds.extend(more.into_iter().filter(|&(_, is)| is).map(|(kind, _)| kind as u32));
        chunk.kinds = kinds.into_iter().fold(0, |bits, kind| bits | 1 << kind);
        chunk
    }

    /// Whether a node next to the chunk is another without the roads that only the squares beside have.
    fn is_shaped_from_beside(&self, at: ChunkPos) -> bool {
        let low = at.voxel(0);
        self.past != Past::default()
            && (0..=4).flat_map(|i| [[-1, i], [5, i], [i, -1], [i, 5]]).any(|[dx, dz]| {
                let [x, z] = [i64::from(low.x) + dx * CELL, i64::from(low.z) + dz * CELL];
                self.foot(x, z) != self.list.foot(&self.ground.map, self.seed, x, z)
            })
    }

    /// What the chunk's columns say of it.
    fn surface_kinds(&self, chunk: &Chunk) -> BTreeSet<u32> {
        let (map, mut kinds) = (&self.ground.map, BTreeSet::new());
        let mut layers = BTreeSet::new();
        for i in 0..AREA {
            let (lx, lz) = (i % EDGE, i / EDGE);
            let low = chunk.at.voxel(local_index(lx, 0, lz));
            let (x, z) = (i64::from(low.x), i64::from(low.z));
            let filled = |ly: usize| chunk.blocks[local_index(lx, ly, lz)] != Voxel::default();
            let Some(top) = (0..EDGE - 1).find(|&ly| filled(ly) && !filled(ly + 1)) else { continue };
            let of = self.list.layers(map, self.seed, x, z);
            layers.insert([of.surface, of.subsoil]);
            let Some(road) = self.past.roads().tread(&self.list, map, x, z) else { continue };
            if ((i64::from(low.y) + top as i64 + 1) * Q - road.height).abs() <= TREAD_SPREAD {
                kinds.insert(Kind::Road as u32);
                // One road alone is as level across as its height.
                if self.foot(x, z).ground != road.height {
                    kinds.insert(Kind::Junction as u32);
                }
            }
        }
        if layers.len() > 1 {
            let low = chunk.at.voxel(0);
            let middle = [low.x, low.z].map(|n| i64::from(n) + SIDE / 2);
            let both_differ = |a: &[u16; 2]| layers.iter().any(|b| a[0] != b[0] && a[1] != b[1]);
            match self.list.layers_about(map, self.seed, middle, SIDE / 2) {
                About::Edge { .. } => _ = kinds.insert(Kind::Ragged as u32),
                _ if layers.iter().any(both_differ) => _ = kinds.insert(Kind::Countries as u32),
                _ => {}
            }
        }
        kinds
    }

    /// What the nodes of the chunk and beside it say of it.
    fn node_kinds(&self, chunk: &Chunk) -> BTreeSet<u32> {
        let mut kinds = BTreeSet::new();
        let low = chunk.at.voxel(0);
        let [low_x, low_y, low_z] = [low.x, low.y, low.z].map(i64::from);
        let side = NODES_A_SIDE as i64;
        let feet: Vec<[Foot; NODES_A_SIDE]> =
            (0..side).map(|z| std::array::from_fn(|x| self.foot(low_x + CELL * x as i64, low_z + CELL * z))).collect();
        let nodes = || feet.iter().flatten().flat_map(|foot| (0..side).map(move |y| (foot, low_y + CELL * y)));
        let is_bored = |&(foot, y): &(&Foot, i64)| foot.ground > y * Q && foot.depth(y) <= 0;
        if nodes().any(|node| is_bored(&node)) {
            kinds.insert(Kind::Tunnel as u32);
            if nodes().any(|(foot, y)| foot.ground <= y * Q) {
                kinds.insert(Kind::Mouth as u32);
            }
            if nodes().any(|node| is_bored(&node) && node.0.ground - node.1 * Q > 128 * Q) {
                kinds.insert(Kind::Deep as u32);
            }
        }
        // As steep as 50 degrees.
        let steep = |a: &Foot, b: &Foot| {
            let (least, most) = (a.ground.min(b.ground), a.ground.max(b.ground));
            most - least > CELL * Q * 6 / 5 && least < (low_y + SIDE) * Q && most > low_y * Q
        };
        let along_x = feet.iter().any(|row| row.windows(2).any(|two| steep(&two[0], &two[1])));
        let along_z = feet.windows(2).any(|rows| (0..NODES_A_SIDE).any(|x| steep(&rows[0][x], &rows[1][x])));
        if along_x || along_z {
            kinds.insert(Kind::Steep as u32);
        }
        let over = low_y + SIDE + i64::from(self.worldgen.shape.subsoil_depth) + 1;
        let is_deep = |foot: Foot| (low_y - CELL..over + CELL).step_by(CELL as usize).all(|y| foot.depth(y) > 0);
        let past = (0..side).flat_map(|i| [[-1, i], [side, i], [i, -1], [i, side]]);
        let is_rock = feet.iter().flatten().all(|&foot| is_deep(foot))
            && past.map(|[x, z]| self.foot(low_x + CELL * x, low_z + CELL * z)).all(is_deep);
        if is_rock || chunk.ground.open_cells() == u64::MAX {
            kinds.insert(Kind::Told as u32);
        }
        kinds
    }

    /// The middles of the square's chunks.
    fn middles(&self) -> impl Iterator<Item = [i64; 2]> {
        let corner = self.square.map(|n| n * SQUARE);
        (0..CHUNKS * CHUNKS)
            .map(move |i| [i % CHUNKS, i / CHUNKS].map(|n| n * SIDE + SIDE / 2))
            .map(move |at| [corner[0] + at[0], corner[1] + at[1]])
    }

    /// The lowest row that a bore empties under the ground of a column.
    fn void(foot: &Foot) -> Option<i64> {
        let top = foot.ground.div_euclid(Q);
        let mut rows = (top - 320..top).step_by(CELL as usize);
        if foot.has_bores() { rows.find(|&y| foot.ground > y * Q && foot.depth(y) <= 0) } else { None }
    }

    /// Whether a bore empties the middle of a chunk, or does as deep as `Kind::Deep` is.
    fn has_void(&self, deep: bool) -> bool {
        let map = &self.ground.map;
        self.middles().filter(|&[x, z]| self.list.tread(map, x, z).is_some()).any(|[x, z]| {
            let foot = self.list.foot(map, self.seed, x, z);
            Self::void(&foot).is_some_and(|y| !deep || foot.ground - y * Q > 128 * Q)
        })
    }

    /// Chunks that may be of each kind, by what the middles of the square's chunks say.
    fn candidates(&self) -> Vec<Vec<ChunkPos>> {
        let map = &self.ground.map;
        let looks: Vec<Look> = self
            .middles()
            .map(|[x, z]| {
                let foot = self.list.foot(map, self.seed, x, z);
                let void = Self::void(&foot);
                let tread = self.list.tread(map, x, z).map(|road| road.height);
                let about = self.list.layers_about(map, self.seed, [x, z], SIDE / 2);
                Look { ground: foot.ground, tread, void, about }
            })
            .collect();
        let mut out = vec![Vec::new(); KINDS];
        for (i, look) in (0..).zip(&looks) {
            let (cx, cz) = (i % CHUNKS, i / CHUNKS);
            let at = |y: i64| {
                let cy = y.div_euclid(SIDE).clamp(i64::from(MIN_Y) / SIDE, i64::from(MAX_Y) / SIDE - 1);
                let [cx, cz] = [self.square[0] * CHUNKS + cx, self.square[1] * CHUNKS + cz];
                ChunkPos::new(cx as i32, cy as i32, cz as i32)
            };
            let mut add = |kind: Kind, y: i64| out[kind as usize].push(at(y));
            let top = look.ground.div_euclid(Q);
            let beside: Vec<&Look> = [[-1, 0], [1, 0], [0, -1], [0, 1]]
                .into_iter()
                .filter(|[dx, dz]| (0..CHUNKS).contains(&(cx + dx)) && (0..CHUNKS).contains(&(cz + dz)))
                .map(|[dx, dz]| &looks[(cx + dx + CHUNKS * (cz + dz)) as usize])
                .collect();
            if let Some(height) = look.tread {
                add(Kind::Road, height.div_euclid(Q) - 1);
                if let Some(void) = beside.iter().find_map(|near| near.void)
                    && look.void.is_none()
                {
                    add(Kind::Mouth, void);
                }
            }
            if let Some(void) = look.void {
                add(Kind::Tunnel, void);
                if top - void > 128 {
                    add(Kind::Deep, void);
                }
                if beside.iter().any(|near| near.tread.is_some() && near.void.is_none()) {
                    add(Kind::Mouth, void);
                }
            }
            let is_cut =
                beside.iter().any(|near| near.tread.is_some_and(|height| (height - look.ground).abs() > 6 * Q));
            if is_cut || beside.iter().any(|near| (near.ground - look.ground).abs() > SIDE * Q) {
                add(Kind::Steep, top);
            }
            if !matches!(look.about, About::One(_)) {
                let low = at(top).voxel(0);
                let of = [[0, 0], [SIDE - 1, 0], [0, SIDE - 1], [SIDE - 1, SIDE - 1]]
                    .map(|[x, z]| self.list.layers(map, self.seed, i64::from(low.x) + x, i64::from(low.z) + z));
                match look.about {
                    About::Edge { .. } if of.iter().any(|&one| one != of[0]) => add(Kind::Ragged, top),
                    About::Unknown
                        if of.iter().any(|one| one.surface != of[0].surface && one.subsoil != of[0].subsoil) =>
                    {
                        add(Kind::Countries, top);
                    }
                    _ => {}
                }
            }
            if [cx, cz].iter().any(|&n| n == 0 || n == CHUNKS - 1) {
                add(Kind::Border, top);
                if self.is_shaped_from_beside(at(top)) {
                    for y in [top - SIDE, top, top + SIDE] {
                        add(Kind::Past, y);
                    }
                }
            }
            if top >= i64::from(MAX_Y) - SIDE {
                add(Kind::Top, top);
            }
            if top < i64::from(MIN_Y) + SIDE {
                add(Kind::Bottom, top);
            }
            if self.random {
                add(Kind::Random, top);
            }
            if self.is_at_end() {
                add(Kind::End, top);
                add(Kind::Last, top);
            }
            add(Kind::NearAir, top + SIDE / 2);
            add(Kind::NearRock, top - SIDE - i64::from(self.worldgen.shape.subsoil_depth));
            add(Kind::Told, if (cx + cz) % 2 == 0 { top + 2 * SIDE } else { top - 4 * SIDE });
        }
        out[Kind::Junction as usize] = self.junctions();
        for of in &mut out {
            of.retain(|at| [at.x, at.z].iter().all(|n| n.unsigned_abs() <= MAX_CHUNK_XZ));
        }
        out[Kind::Last as usize].retain(|at| [at.x, at.z].contains(&(MAX_CHUNK_XZ as i32)));
        out
    }

    /// The chunks round the square's place in which the level parts of two of its roads overlap while their heights
    /// differ already, which only a few voxels out of each fork do.
    fn junctions(&self) -> Vec<ChunkPos> {
        let Some(place) = self.list.own_place() else { return Vec::new() };
        let reach = place.level_radius + 96;
        let along = || (-reach..=reach).step_by(3);
        let at = along().flat_map(|dz| along().map(move |dx| [place.at[0] + dx, place.at[1] + dz]));
        at.filter(|at| at.map(|n| n.div_euclid(SQUARE)) == self.square)
            .filter_map(|[x, z]| {
                let road = self.list.tread(&self.ground.map, x, z)?;
                let at = VoxelPos::new(x as i32, road.height.div_euclid(Q) as i32 - 1, z as i32);
                (self.foot(x, z).ground != road.height).then(|| at.chunk())
            })
            .collect()
    }
}

/// What the middle of a chunk's columns says.
struct Look {
    ground: i64,
    /// The height of the road there.
    tread: Option<i64>,
    /// A row that a bore empties there.
    void: Option<i64>,
    about: About,
}

/// How many chunks of each kind there are.
#[derive(Default)]
pub struct Tally {
    chunks: usize,
    of: [usize; KINDS],
    squares: usize,
    seeds: BTreeSet<u64>,
    marked: usize,
}

impl Tally {
    fn add(&mut self, built: &Built, new_square: bool, chunk: &Chunk) {
        self.chunks += 1;
        self.marked += usize::from((0..VOLUME).any(|i| chunk.ground.mark(place(i)).is_some()));
        for (k, of) in self.of.iter_mut().enumerate() {
            *of += (chunk.kinds >> k & 1) as usize;
        }
        self.seeds.insert(built.seed);
        self.squares += usize::from(new_square);
    }

    /// How near the kind is to as many as are wanted, in 1024ths.
    fn share(&self, kind: Kind) -> usize {
        self.of[kind as usize] * 1024 / WANTED[kind as usize].1
    }

    /// Fails where a kind has too few, for a recording of as many as they are counted for.
    pub fn hold(&self) -> Result<(), Box<dyn Error>> {
        eprintln!("{} chunks of {} squares and {} seeds", self.chunks, self.squares, self.seeds.len());
        eprintln!("{} of them have a mark from their generation", self.marked);
        for (kind, least) in WANTED {
            eprintln!("  {kind:?}: {}", self.of[kind as usize]);
            let (is, wanted) = (self.of[kind as usize], least * self.chunks / PER);
            if self.chunks >= PER && if kind == Kind::Told { is > wanted } else { is < wanted } {
                return Err(format!("{is} chunks are {kind:?}, where {wanted} are wanted").into());
            }
        }
        if self.marked > 0 || self.chunks >= PER && self.seeds.len() < 5 {
            return Err("a chunk without buildings has a mark, or there are fewer than 5 seeds".into());
        }
        Ok(())
    }
}

/// The maps and squares by turns.
struct Turns {
    content: Rc<Ground>,
    /// One of the Rust's own tests' (`map/tests/past.rs`): deep cuts that go as far out of their way as they may.
    past: Rc<Ground>,
    /// High hills that roads go straight through, and steep ones which they often start up where they still overlap.
    deep: Rc<Ground>,
    tunnels: Rc<Ground>,
    forks: Rc<Ground>,
    /// The ground as high and as low as it may lie.
    ends: [Rc<Ground>; 2],
    ours: Draw,
    others: Draw,
    builder: Box<Builder>,
    worldgen: MorkWorldgen,
    table: Rc<MorkBlockTable>,
    n: usize,
}

impl Turns {
    fn new() -> Result<Self, Box<dyn Error>> {
        let content = maps::of_content()?;
        let with = |base: i64, octaves: [i64; 4], push: i64, steep: i64| {
            let mut ground = content.clone();
            for country in &mut ground.map.countries {
                (country.base, country.octaves, country.push) = (base, octaves, push);
                // The content's places mostly stand on what is round them, and so show no edge.
                country.place_layers = Layers { surface: country.layers.subsoil, subsoil: country.layers.surface };
            }
            for road in &mut ground.map.roads {
                (road.tunnel, road.rise, road.cut) = (500, MAX_TUNNEL_RISE, MAX_CUT);
            }
            let way = ground.map.way.as_mut().expect("the content has roads");
            (way.steep, way.climb, way.wild) = (steep, 0, 0);
            Rc::new(ground)
        };
        let mut past = content.clone();
        let way = past.map.way.ok_or("the content has no roads")?;
        past.map.way = Some(WayCosts { steep: MAX_WAY_COST, across: 0, turn: 0, bend_reach: 0, ..way });
        for road in &mut past.map.roads {
            (road.half_width, road.rise, road.cut, road.tunnel) = (MAX_HALF_WIDTH, 100, MAX_CUT, 0);
        }
        (past.map.start, past.map.blend) = (None, 1);
        // Its homes lie so that a spire a few hundred voxels wide stands in a plain 2,000 voxels under it.
        let mut low = past.map.countries[1].clone();
        (low.base, low.octaves, low.push) = (-1000, [0; 4], 0);
        let homes = [[0, 0], [5, 0], [-5, 0], [0, 5], [0, -5], [5, 5], [-5, -5], [5, -5]];
        past.map.countries = homes.map(|[a, b]| Country { home: [131 + a, 100 + b], ..low.clone() }).to_vec();
        past.map.countries[0].base = 1000;
        let shared = SharedContent::load(std::env::var("MORK_ORACLE_CONTENT")?.as_ref())?;
        Ok(Self {
            past: Rc::new(past),
            deep: with(100, [0, 240, 30, 0], 0, 0),
            tunnels: with(100, [300, 100, 30, 6], 0, 0),
            forks: with(100, [200, 120, 0, 0], 0, 20),
            ends: [1000, -1000].map(|base| with(base, [4, 2, 1, 0], 2_560, 160)),
            content: Rc::new(content),
            ours: Draw::new(),
            others: Draw::new(),
            builder: Box::new(Builder::new()),
            worldgen: shared.worldgen(),
            table: Rc::new(shared.table()),
            n: 0,
        })
    }

    fn build(&mut self, ground: &Rc<Ground>, random: bool, (seed, square): (u64, Square)) -> Built {
        let mut list = Box::new(List::new());
        let past = self.builder.build_with_past(&ground.map, seed, square, &mut list);
        let mut worldgen = self.worldgen;
        (worldgen.rock, worldgen.shape.subsoil_depth) = (ground.rock, ground.subsoil_depth);
        Built { ground: Rc::clone(ground), worldgen, table: Rc::clone(&self.table), random, seed, square, list, past }
    }

    /// The next square that has some of the kind, which few have.
    fn seek(&mut self, ground: &Rc<Ground>, kind: Kind) -> Built {
        loop {
            let n = self.ours.within(0, 255) as usize;
            let at = self.ours.square(n);
            let built = self.build(ground, false, at);
            let has = match kind {
                Kind::Junction => !built.junctions().is_empty(),
                _ => built.has_void(kind == Kind::Deep),
            };
            if has {
                return built;
            }
        }
    }

    /// The next square, and the kind it was chosen for.
    fn next(&mut self) -> (Built, Option<Kind>) {
        let (n, round) = (self.n % 10, self.n / 10);
        self.n += 1;
        match n {
            1 | 6 => {
                let (ground, at) = (Rc::new(self.others.ground()), self.others.square(self.n));
                (self.build(&ground, true, at), None)
            }
            2 => (self.seek(&Rc::clone(&self.tunnels), Kind::Tunnel), Some(Kind::Mouth)),
            5 => (self.seek(&Rc::clone(&self.deep), Kind::Deep), Some(Kind::Deep)),
            8 => (self.seek(&Rc::clone(&self.forks), Kind::Junction), Some(Kind::Junction)),
            // The Rust's own tests know of one such square in some hundred thousand.
            9 if round < 20 => {
                (self.build(&Rc::clone(&self.past), false, (5, [526, 1374 + round as i64 % 2])), Some(Kind::Past))
            }
            4 | 9 => {
                let at = self.ours.square(round);
                (self.build(&Rc::clone(&self.ends[round % 2]), false, at), Some(Kind::Ragged))
            }
            _ => {
                let at = self.ours.square(round * 4 + n / 3);
                (self.build(&Rc::clone(&self.content), false, at), None)
            }
        }
    }
}

/// The chunks asked of one square at the most.
const A_SQUARE: usize = 8;

/// A square of the content's map, or where `low` of the one whose ground is as low as it may lie, and chunks of it.
pub struct Rare {
    low: bool,
    seed: u64,
    square: Square,
    chunks: &'static [[i32; 3]],
}

/// Chunks that show a mistake which few others do. They come first where a recording of few is to have them.
pub const RARE: [Rare; 3] = [
    // A place's edge runs so near its side that the middle half of the chunk says nothing of it.
    Rare { low: false, seed: SEEDS[5], square: [524_287, 167_095], chunks: &[[67_108_837, 7, 21_388_192]] },
    // Walls whose blocks are bared from beside alone: from x - 1, x + 1 and z - 1, and from z + 1.
    Rare { low: true, seed: SEEDS[3], square: [-4, -9], chunks: &[[-385, -63, -1_061], [-456, -63, -1_142]] },
    // The world's last row of chunks (`Kind::Last`).
    Rare { low: true, seed: SEEDS[5], square: [524_288, -195_154], chunks: &[[67_108_864, -63, -24_979_657]] },
];

/// Hands `each` as many chunks as `count` says, those of `first` before the others, each with its square, whether the
/// square is another than the last one's and whether its map is. Always the same for the same content.
pub fn chunks(
    count: usize,
    first: &[Rare],
    mut each: impl FnMut(&Rc<Built>, bool, bool, Chunk),
) -> Result<Tally, Box<dyn Error>> {
    let (mut turns, mut draw, mut tally) = (Turns::new()?, Draw::new(), Tally::default());
    let (mut had, mut last) = (BTreeSet::new(), None);
    let mut take = |tally: &mut Tally, built: &Rc<Built>, new_square: bool, chunk: Chunk| {
        tally.add(built, new_square, &chunk);
        let new_map = !last.as_ref().is_some_and(|last| Rc::ptr_eq(last, &built.ground));
        each(built, new_map, new_square, chunk);
        last = Some(Rc::clone(&built.ground));
    };
    for rare in first {
        let ground = Rc::clone(if rare.low { &turns.ends[1] } else { &turns.content });
        let built = Rc::new(turns.build(&ground, false, (rare.seed, rare.square)));
        for (n, &[x, y, z]) in rare.chunks.iter().enumerate() {
            if tally.chunks < count {
                had.insert((Rc::as_ptr(&built.ground) as usize, built.seed, [x, y, z]));
                take(&mut tally, &built, n == 0, built.chunk(ChunkPos::new(x, y, z)));
            }
        }
    }
    // Few chunks are of more squares, so that they too have most of what there is.
    let a_square = (count / 12).clamp(1, A_SQUARE);
    while tally.chunks < count {
        let (built, chosen_for) = turns.next();
        let built = Rc::new(built);
        let candidates = built.candidates();
        let (mut new_square, mut taken, mut sought) = (true, 0, [1; KINDS]);
        if let Some(kind) = chosen_for {
            sought[kind as usize] = 0;
        }
        for _ in 0..2 * A_SQUARE {
            if taken == a_square || tally.chunks == count {
                break;
            }
            // By turns what the square may have, first the kind there is the least of.
            let kinds = WANTED.iter().map(|&(kind, _)| kind);
            let Some(kind) = kinds
                .filter(|&kind| !candidates[kind as usize].is_empty())
                .min_by_key(|&kind| sought[kind as usize] * (1 + tally.share(kind)))
            else {
                break;
            };
            sought[kind as usize] += 1;
            let of = &candidates[kind as usize];
            let at = of[draw.within(0, of.len() as i64 - 1) as usize];
            let chunk = built.chunk(at);
            // There are to be few of them, whatever else they are.
            let most = WANTED[Kind::Told as usize].1 * count / PER;
            let is_enough = chunk.is(Kind::Told) && tally.of[Kind::Told as usize] >= most;
            if is_enough || !had.insert((Rc::as_ptr(&built.ground) as usize, built.seed, [at.x, at.y, at.z])) {
                continue;
            }
            taken += 1;
            take(&mut tally, &built, new_square, chunk);
            new_square = false;
        }
    }
    Ok(tally)
}

/// The place in its chunk of the voxel that `index` counts.
pub fn place(index: usize) -> [usize; 3] {
    let (x, y, z) = mork_core::world::coords::local_xyz(index);
    [x, y, z]
}

/// The codes that a mark is recorded as: 0 for none, 1 for nothing, 2 for whole, and 2 more than its code for a shape.
pub fn mark_of(code: u8) -> Option<Mark> {
    match code {
        0 => None,
        1 => Some(Mark::Nothing),
        2 => Some(Mark::Whole),
        _ => Some(Mark::Shaped(SolidShape::of_code(code - 2).expect("a shape's code"))),
    }
}

/// Marks to set by hand, as no building is generated yet: the voxel's index and the mark's code. Every kind of mark is
/// among those of each twelve chunks at each of the eight corners, and some are set where one is already.
pub fn marks(draw: &mut Draw, n: usize) -> Vec<(usize, u8)> {
    let shapes = SolidShape::all().count();
    let codes = 3 + shapes;
    let corner = |k: usize| local_index((k & 1) * (EDGE - 1), (k >> 1 & 1) * (EDGE - 1), (k >> 2) * (EDGE - 1));
    let mut out: Vec<_> = (0..8).map(|k| (corner(k), ((n + k) % codes) as u8)).collect();
    for i in 0..40 {
        let at = if i % 4 == 3 { out[draw.within(0, out.len() as i64 - 1) as usize].0 } else { draw_index(draw) };
        out.push((at, draw.within(0, codes as i64 - 1) as u8));
    }
    out
}

fn draw_index(draw: &mut Draw) -> usize {
    draw.within(0, VOLUME as i64 - 1) as usize
}
