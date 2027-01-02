//! What a chunk is lit and drawn from, for the port to Blood: a chunk of generated ground (`chosen`), its 26 neighbours
//! and the tops of their nine columns, of the squares beside its own too. Into some of them holes, lamps and blocks that
//! fill no cube are set by hand, as generated ground without buildings has none, and of some chunks are left out, as
//! they are not loaded yet.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "places and counts lie far within every type here"
)]
#![allow(dead_code, reason = "no oracle uses all of it")]

use std::error::Error;
use std::ops::Range;
use std::rc::Rc;

use mork_core::content::SharedContent;
use mork_core::world::block::{
    AIR, Facing, MORK_SHAPE_LADDER_FIRST, MORK_SHAPE_PANEL, MORK_SHAPE_POST, MORK_SHAPE_SLANT, MorkBlock,
    MorkBlockTable,
};
use mork_core::world::chunk::{Blocks, SLOT_BYTES, air, store};
use mork_core::world::coords::{AREA, EDGE, column_index, local_index};
use mork_core::world::ground::map_column_top;
use mork_core::world::light::{
    ColumnTops, LightVolume, NEIGHBOUR_COLUMNS, NEIGHBOURS, NO_TOP, SIDE, neighbour, neighbour_column_offset,
    neighbour_offset,
};
use mork_core::world::map::{Builder, SQUARE, Square, square_of, square_of_voxel};
use mork_core::world::shape::SolidShape;
use mork_core::world::voxel::{RampMode, Voxel};
use mork_core::world::{ChunkPos, ColumnPos};

#[path = "../chosen/mod.rs"]
pub mod chosen;

use chosen::Built;
use chosen::maps::Draw;

/// The blocks that random maps may name and content has none of (`maps::Draw::layers`), a few of which let light through,
/// and one of those gives some.
const OPEN_GROUND: [u16; 6] = [16, 17, 20, 22, 25, 27];
const GLOWING_GROUND: u16 = 22;
/// The blocks that are set by hand, which no map names.
pub const LAMPS: [(u16, u8); 3] = [(31, 15), (32, 9), (33, 1)];
const GLASS: u16 = 34;
const SLANT: u16 = 35;
const POST: u16 = 36;
const PANEL: u16 = 37;
const LADDERS: Range<u16> = 38..42;
const STONE: u16 = 42;
const KINDS: u32 = 43;

/// The content's blocks, and those that maps and hands may set beside them.
pub fn table() -> Result<MorkBlockTable, Box<dyn Error>> {
    let mut table = SharedContent::load(std::env::var("MORK_ORACLE_CONTENT")?.as_ref())?.table();
    let cube = MorkBlock { opaque: 1, solid: 1, ..MorkBlock::default() };
    let open = MorkBlock { opaque: 0, ..cube };
    for id in table.kinds as u16..LAMPS[0].0 {
        table.blocks[usize::from(id)] = if OPEN_GROUND.contains(&id) { open } else { cube };
    }
    table.blocks[usize::from(GLOWING_GROUND)].emission = 7;
    for (id, emission) in LAMPS {
        table.blocks[usize::from(id)] = MorkBlock { emission, ..open };
    }
    table.blocks[usize::from(GLASS)] = open;
    table.blocks[usize::from(SLANT)] = MorkBlock { shape: MORK_SHAPE_SLANT, ..cube };
    table.blocks[usize::from(POST)] = MorkBlock { shape: MORK_SHAPE_POST, ..open };
    table.blocks[usize::from(PANEL)] = MorkBlock { shape: MORK_SHAPE_PANEL, ..open };
    for (id, facing) in LADDERS.zip(0..) {
        table.blocks[usize::from(id)] = MorkBlock { shape: MORK_SHAPE_LADDER_FIRST + facing, ..MorkBlock::default() };
    }
    table.blocks[usize::from(STONE)] = cube;
    table.kinds = KINDS;
    for (id, block) in table.blocks.iter().enumerate() {
        block.validate().map_err(|why| format!("block {id}: {why}"))?;
    }
    Ok(table)
}

/// Local `(x, z)` columns sampled in each of a neighbourhood's nine chunk columns for `map_column_top`: both borders
/// and interior, so roads, places and squares' borders are among them.
pub const TOP_SAMPLES: [[usize; 2]; 4] = [[0, 0], [5, 10], [10, 5], [15, 15]];

/// What the sampled columns hit, counted over all neighbourhoods.
#[derive(Default, Debug)]
pub struct Sampled {
    pub road: usize,
    pub place: usize,
    pub border: usize,
    pub differ: usize,
    pub no_top: usize,
}

/// One voxel's laid fields packed into a number, so timed loops read every list they fill without changing what is timed.
pub fn laid_at(volume: &LightVolume, v: usize) -> u64 {
    let shape = volume.ladder(v).map_or(0, |facing| 16 + facing.turns()) + volume.shape(v).map_or(0, SolidShape::code);
    u64::from(volume.id(v)) + (u64::from(volume.opaque(v)) << 16) + (u64::from(shape) << 17)
}

/// The blocks as `core.recorded.around` reads them: how many, and of each whether it is opaque and solid, what light it
/// gives and its shape.
pub fn table_numbers(table: &MorkBlockTable) -> Vec<i64> {
    let blocks = table.blocks[..table.kinds as usize].iter();
    let of = |block: &MorkBlock| [block.opaque, block.solid, block.emission, block.shape].map(i64::from);
    std::iter::once(i64::from(table.kinds)).chain(blocks.flat_map(of)).collect()
}

/// Voxels set by hand: a box of one word, by its lowest corner in the volume and its size.
pub struct Edit {
    pub low: [usize; 3],
    pub size: [usize; 3],
    pub word: Voxel,
}

impl Edit {
    fn holds(&self, at: [usize; 3]) -> bool {
        (0..3).all(|axis| (self.low[axis]..self.low[axis] + self.size[axis]).contains(&at[axis]))
    }
}

/// What the neighbourhood has of its own, beside what its ground is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Chunks beyond one side of the centre's square, or beyond a corner of it.
    TwoSquares,
    FourSquares,
    /// It lacks a chunk beside one of the centre's sides, one along an edge, or a whole layer, though the world has it.
    NoSide,
    NoEdge,
    NoLayer,
    /// The world ends within it, over or under it, or beside it.
    RimY,
    RimXz,
    /// A lamp lies in it, in chunks that touch the centre along an edge only, or in any.
    EdgeLamp,
    Lamp,
    /// Columns in it have no opaque voxel.
    NoTop,
}

/// The kinds, and how many of 1,000 neighbourhoods are each at least.
const WANTED: [(Kind, usize); 10] = [
    (Kind::TwoSquares, 100),
    (Kind::FourSquares, 50),
    (Kind::NoSide, 50),
    (Kind::NoEdge, 50),
    (Kind::NoLayer, 50),
    (Kind::RimY, 20),
    (Kind::RimXz, 10),
    (Kind::EdgeLamp, 200),
    (Kind::Lamp, 200),
    (Kind::NoTop, 10),
];

pub struct Around {
    pub centre: ChunkPos,
    /// What its centre was chosen for (`chosen::Kind`), a bit each; nothing where it is a square's corner.
    pub chosen: u32,
    /// The same of `Kind`.
    pub kinds: u32,
    /// Bit `n` is set where chunk `n` is there.
    pub there: u32,
    pub edits: Vec<Edit>,
    pub tops: Vec<ColumnTops>,
    /// The topmost solid voxel of each sampled column (`TOP_SAMPLES` in each of the nine chunk columns).
    pub solid_tops: Vec<i32>,
    /// What those sampled columns hit in this neighbourhood.
    pub sampled: Sampled,
    /// Chunks as they are stored.
    pub slots: Vec<Option<Vec<u8>>>,
}

impl Around {
    pub const fn is(&self, kind: Kind) -> bool {
        self.kinds >> kind as u32 & 1 == 1
    }

    pub fn begin(&self, volume: &mut LightVolume) {
        volume.begin(self.centre, std::array::from_fn(|c| &self.tops[c]));
    }

    pub fn lay(&self, volume: &mut LightVolume, table: &MorkBlockTable) {
        for (n, slot) in self.slots.iter().enumerate() {
            if let Some(slot) = slot {
                volume.lay_slot(n, slot, table);
            }
        }
    }

    /// As `core.recorded.around` reads it; before it stands its ground and its square, where these are new.
    pub fn numbers(&self) -> Vec<i64> {
        let mut out = [self.centre.x, self.centre.y, self.centre.z].map(i64::from).to_vec();
        out.extend([self.there.into(), self.edits.len() as i64]);
        for edit in &self.edits {
            out.extend([edit.low, edit.size].as_flattened().iter().map(|&n| n as i64));
            out.push(edit.word.bits().into());
        }
        out
    }
}

/// Squares that are built already, of one ground and seed.
pub struct Squares {
    builder: Box<Builder>,
    built: Vec<Rc<Built>>,
}

impl Squares {
    pub fn new() -> Self {
        Self { builder: Box::new(Builder::new()), built: Vec::new() }
    }

    pub fn reset(&mut self, built: &Rc<Built>) {
        self.built = vec![Rc::clone(built)];
    }

    pub fn of(&mut self, square: Square) -> Rc<Built> {
        if let Some(built) = self.built.iter().find(|built| built.square == square) {
            return Rc::clone(built);
        }
        let built = Rc::new(self.built[0].beside(&mut self.builder, square));
        self.built.push(Rc::clone(&built));
        built
    }
}

pub fn tops_of(built: &Built, column: ColumnPos, table: &MorkBlockTable) -> ColumnTops {
    let mut tops = [NO_TOP; AREA];
    for (index, top) in tops.iter_mut().enumerate() {
        let (x, z) = column.voxel_column(index);
        *top =
            map_column_top(&built.worldgen, &built.ground.map, built.view(), built.seed, x, z, |id| table.opaque(id));
    }
    tops
}

/// The chunk at the corner of a square that the ground's surface goes through.
pub fn corner(built: &Built, turn: usize, table: &MorkBlockTable) -> ChunkPos {
    let chunks = SQUARE / EDGE as i64;
    let [x, z] = [turn & 1, turn >> 1 & 1].map(|far| far as i64 * (chunks - 1));
    let column = ColumnPos::new((built.square[0] * chunks + x) as i32, (built.square[1] * chunks + z) as i32);
    let top = tops_of(built, column, table)[column_index(8, 8)];
    ChunkPos::new(column.x, top.div_euclid(EDGE as i32), column.z)
}

pub fn word(block: u16, mode: RampMode) -> Voxel {
    Voxel::new(block, mode).expect("a word")
}

/// A hole, and a lamp in it.
fn lamp(draw: &mut Draw) -> [Edit; 2] {
    let size = [0; 3].map(|_| draw.within(1, 6) as usize);
    let hole = std::array::from_fn(|axis| draw.within(0, (SIDE - size[axis]) as i64) as usize);
    let at = std::array::from_fn(|axis| hole[axis] + draw.within(0, size[axis] as i64 - 1) as usize);
    let (block, _) = LAMPS[draw.within(0, 2) as usize];
    [
        Edit { low: hole, size, word: word(AIR, RampMode::Off) },
        Edit { low: at, size: [1; 3], word: word(block, RampMode::Default) },
    ]
}

/// What is set in the chunks by hand: nothing in every other one, in one of four lamps in a chunk that touches the centre
/// along an edge only, and in one of four all that there is, anywhere.
fn edits(draw: &mut Draw, turn: usize) -> Vec<Edit> {
    let mut out = Vec::new();
    match turn % 4 {
        1 => {
            let edges: Vec<_> = (0..NEIGHBOURS).map(neighbour_offset).filter(|d| lies_along_an_edge(*d)).collect();
            let offset = edges[draw.within(0, edges.len() as i64 - 1) as usize];
            // The hole goes through the edge into the centre, or the ground would mostly shut the lamp in.
            let own = [0; 3].map(|_| draw.within(1, 5) as usize);
            let far = [0; 3].map(|_| draw.within(1, 5) as usize);
            let along = draw.within(0, 6) as usize;
            let low = std::array::from_fn(|axis| match offset[axis] {
                -1 => EDGE - far[axis],
                0 => EDGE + along,
                _ => 2 * EDGE - own[axis],
            });
            let size = std::array::from_fn(|axis| own[axis] + far[axis]);
            let at = std::array::from_fn(|axis| match offset[axis] {
                -1 => EDGE - 1,
                0 => EDGE + along,
                _ => 2 * EDGE,
            });
            out.push(Edit { low, size, word: word(AIR, RampMode::Off) });
            out.push(Edit { low: at, size: [1; 3], word: word(LAMPS[turn / 4 % 2].0, RampMode::Default) });
        }
        3 => {
            let shaft = [draw.within(0, 44) as usize, draw.within(0, 20) as usize, draw.within(0, 44) as usize];
            out.push(Edit { low: shaft, size: [3, 28, 2], word: word(AIR, RampMode::Off) });
            let roof = [draw.within(0, 20) as usize, draw.within(0, 47) as usize, draw.within(0, 20) as usize];
            out.push(Edit { low: roof, size: [27, 1, 24], word: word(STONE, RampMode::On(3)) });
            for _ in 0..3 {
                out.extend(lamp(draw));
            }
            for n in 0..12 {
                let facing = Facing::all().nth(draw.within(0, 3) as usize).expect("four ways");
                let word = match n % 4 {
                    0 => word(SLANT, RampMode::Faced(facing)),
                    1 => word(PANEL, RampMode::Faced(facing)),
                    2 => word(POST, RampMode::Off),
                    _ if n < 8 => word(LADDERS.start + u16::from(facing.turns()), RampMode::Default),
                    _ => word(GLASS, RampMode::Default),
                };
                let low = [0; 3].map(|_| draw.within(0, 45) as usize);
                out.push(Edit { low, size: [0; 3].map(|_| draw.within(1, 3) as usize), word });
            }
        }
        _ => {}
    }
    out
}

pub fn lies_along_an_edge(offset: [i32; 3]) -> bool {
    offset.iter().filter(|&&d| d != 0).count() == 2
}

/// The chunks that are left out, though the world has them: none in most.
fn left_out(draw: &mut Draw, turn: usize) -> u32 {
    let beside = |draw: &mut Draw, count: usize| loop {
        let offset = neighbour_offset(draw.within(0, NEIGHBOURS as i64 - 1) as usize);
        if offset.iter().filter(|&&d| d != 0).count() == count {
            return offset;
        }
    };
    let bit = |[x, y, z]: [i32; 3]| 1 << neighbour(x, y, z);
    match turn % 11 {
        2 => bit(beside(draw, 1)),
        4 => bit(beside(draw, 2)),
        7 => {
            let side = beside(draw, 1);
            let in_layer = |n: &usize| (0..3).all(|a| side[a] == 0 || neighbour_offset(*n)[a] == side[a]);
            (0..NEIGHBOURS).filter(in_layer).fold(0, |bits, n| bits | 1 << n)
        }
        9 => draw.within(0, (1 << NEIGHBOURS) - 1) as u32 & !(1 << neighbour(0, 0, 0)),
        _ => 0,
    }
}

pub fn offset_by(centre: ChunkPos, n: usize) -> ChunkPos {
    let [dx, dy, dz] = neighbour_offset(n);
    ChunkPos::new(centre.x + dx, centre.y + dy, centre.z + dz)
}

fn of(
    centre: ChunkPos,
    chosen: u32,
    squares: &mut Squares,
    table: &MorkBlockTable,
    edits: Vec<Edit>,
    out: u32,
) -> Around {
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
    let mut sampled = Sampled::default();
    let mut solid_tops = Vec::with_capacity(NEIGHBOUR_COLUMNS * TOP_SAMPLES.len());
    for (c, column) in columns.clone().enumerate() {
        let (x0, z0) = column.voxel_column(0);
        let built = squares.of(square_of_voxel(x0, z0));
        let view = built.view();
        for [lx, lz] in TOP_SAMPLES {
            let index = column_index(lx, lz);
            let (x, z) = column.voxel_column(index);
            let solid =
                map_column_top(&built.worldgen, &built.ground.map, view, built.seed, x, z, |id| table.solid(id));
            let opaque = tops[c][index];
            solid_tops.push(solid);
            sampled.road += usize::from(view.past.tread(view.list, &built.ground.map, x.into(), z.into()).is_some());
            sampled.place += usize::from(view.list.own_place().is_some_and(|place| {
                place.kind.is_some()
                    && (i64::from(x) - place.at[0]).pow(2) + (i64::from(z) - place.at[1]).pow(2)
                        <= place.level_radius.pow(2)
            }));
            sampled.border += usize::from(
                [x, z].into_iter().any(|n| matches!(i64::from(n).rem_euclid(SQUARE), r if r == 0 || r == SQUARE - 1)),
            );
            sampled.differ += usize::from(solid != opaque);
            sampled.no_top += usize::from(opaque == NO_TOP || solid == NO_TOP);
        }
    }
    let in_world = (0..NEIGHBOURS).filter(|&n| offset_by(centre, n).in_world()).fold(0_u32, |bits, n| bits | 1 << n);
    let there = in_world & !out;
    let slots = (0..NEIGHBOURS)
        .map(|n| {
            (there >> n & 1 == 1).then(|| {
                let at = offset_by(centre, n);
                let mut blocks = air();
                squares.of(square_of(at)).generate(at, &mut blocks);
                set(&edits, n, &mut blocks);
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
    let lacks = |n: usize| (in_world & !there) >> n & 1 == 1;
    let lamps: Vec<[i32; 3]> = edits
        .iter()
        .filter(|edit| LAMPS.iter().any(|&(id, _)| id == edit.word.block()))
        .map(|edit| edit.low.map(|n| (n / EDGE) as i32 - 1))
        .collect();
    let along = |count: usize| move |n: &usize| neighbour_offset(*n).iter().filter(|&&d| d != 0).count() == count;
    let is_layer = |axis: usize, side: i32| (0..NEIGHBOURS).filter(move |&n| neighbour_offset(n)[axis] == side);
    let kinds = [
        (Kind::TwoSquares, different.len() == 2),
        (Kind::FourSquares, different.len() == 4),
        (Kind::NoSide, (0..NEIGHBOURS).filter(along(1)).any(lacks)),
        (Kind::NoEdge, (0..NEIGHBOURS).filter(along(2)).any(lacks)),
        (Kind::NoLayer, (0..3).any(|axis| [-1, 1].into_iter().any(|side| is_layer(axis, side).all(lacks)))),
        (Kind::RimY, !offset_by(centre, 4).in_world() || !offset_by(centre, 22).in_world()),
        (Kind::RimXz, [10, 12, 14, 16].into_iter().any(|n| !offset_by(centre, n).in_world())),
        (Kind::EdgeLamp, !lamps.is_empty() && lamps.iter().all(|&offset| lies_along_an_edge(offset))),
        (Kind::Lamp, !lamps.is_empty()),
        (Kind::NoTop, tops.iter().any(|tops| tops.contains(&NO_TOP))),
    ];
    let kinds = kinds.into_iter().filter(|&(_, is)| is).fold(0, |bits, (kind, _)| bits | 1 << kind as u32);
    Around { centre, chosen, kinds, there, edits, tops, solid_tops, sampled, slots }
}

/// Sets what the edits say of chunk `n`, the later over the earlier.
pub fn set(edits: &[Edit], n: usize, blocks: &mut Blocks) {
    let corner = neighbour_offset(n).map(|d| (d + 1) as usize * EDGE);
    for edit in edits {
        for y in 0..EDGE {
            for z in 0..EDGE {
                for x in 0..EDGE {
                    if edit.holds([corner[0] + x, corner[1] + y, corner[2] + z]) {
                        blocks[local_index(x, y, z)] = edit.word;
                    }
                }
            }
        }
    }
}

/// Hands `each` the neighbourhoods of `count` chunks, each with its square, whether the map is another than the last
/// one's and whether the square is. Always the same for the same content.
pub fn neighbourhoods(
    count: usize,
    table: &MorkBlockTable,
    mut each: impl FnMut(&Rc<Built>, bool, bool, Around),
) -> Result<(), Box<dyn Error>> {
    let mut squares = Squares { builder: Box::new(Builder::new()), built: Vec::new() };
    let (mut draw, mut n, mut of_kind, mut sampled) = (Draw::new(), 0, [0; WANTED.len()], Sampled::default());
    chosen::chunks(count, &chosen::RARE, |built, new_map, new_square, chunk| {
        if new_square {
            squares.built = vec![Rc::clone(built)];
        }
        // A chunk at a square's corner is met by chance once in thousands.
        let is_corner = n % 12 == 11 && corner(built, n / 12, table).in_world();
        let (centre, chosen) = if is_corner { (corner(built, n / 12, table), 0) } else { (chunk.at, chunk.kinds) };
        let edits = edits(&mut draw, n);
        let out = left_out(&mut draw, n);
        let around = of(centre, chosen, &mut squares, table, edits, out);
        for (count, (kind, _)) in of_kind.iter_mut().zip(WANTED) {
            *count += usize::from(around.is(kind));
        }
        sampled.road += around.sampled.road;
        sampled.place += around.sampled.place;
        sampled.border += around.sampled.border;
        sampled.differ += around.sampled.differ;
        sampled.no_top += around.sampled.no_top;
        each(built, new_map, new_square, around);
        n += 1;
    })?
    .hold()?;
    eprintln!("{n} neighbourhoods");
    for ((kind, least), is) in WANTED.into_iter().zip(of_kind) {
        eprintln!("  {kind:?}: {is}");
        if n >= 1_000 && is < least * n / 1_000 {
            return Err(format!("{is} neighbourhoods are {kind:?}, where {} are wanted", least * n / 1_000).into());
        }
    }
    eprintln!("sampled columns: {sampled:?}");
    if n >= 1_000 {
        for (name, is, least) in [
            ("road", sampled.road, 50),
            ("place", sampled.place, 50),
            ("border", sampled.border, 50),
            ("differ", sampled.differ, 50),
            ("no_top", sampled.no_top, 10),
        ] {
            let wanted = least * n / 1_000;
            if is < wanted {
                return Err(format!("{is} sampled columns are {name}, where {wanted} are wanted").into());
            }
        }
    }
    Ok(())
}
