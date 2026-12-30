//! What a building wears over its blocks: slates, ridge caps, gutters and boards, and its windows' panes, frames and
//! shutters, worked out once for each layout and stretch of a plan and drawn by the client alone. Nothing of it is
//! solid, sent, saved or hashed.
//!
//! A piece hangs on blocks of the building and is drawn while each of them is still the word its plan gives there, so
//! a hole never grows an eave, and a block put back brings its pieces back. What runs along several blocks is cut to
//! one block a piece, and the end between two of them shows only when the other is gone.
//!
//! From afar the larger pieces are plates: flat faces that come and go with their piece, those of one run joined by up to
//! four where none between them is gone, and in place of a window's glass, bars and frame one dark pane.
//!
//! Places are in the plan stretched but not turned, in 64ths of a voxel, and all of it is integers.

mod chimney;
mod pipe;
mod porch;
mod roof;
mod slab;
#[cfg(test)]
mod tests;
mod windows;

use super::{CompiledLibrary, PlacedBuilding, enumerate_stretches, forward_xz, mix64};
use crate::content::{BlocksContent, BuildingsContent, Dir, TrimLook};
use crate::world::block::{AIR, MorkBlockTable};
use crate::world::coords::{ChunkPos, EDGE, SHIFT, VoxelPos};
use crate::world::light::{LightVolume, Store};
use crate::world::mesh::Quad;
use crate::world::mesh::trim::{CENTRE_REACH, Reach, TrimTriangle};
use crate::world::shape::SolidShape;
use crate::world::voxel::Voxel;
use std::collections::BTreeMap;

/// 64ths of a voxel, the unit of a piece's corners.
pub const VOXEL: i32 = 64;
/// How far a triangle's corners may lie from the least corner of the voxel that draws it, on each axis: 4 voxels
/// less a 64th up, 4 down.
const REACH: i32 = 4 * VOXEL;
/// The most triangles of trim a plan may lay in one chunk, and the most buildings that can meet one.
pub const MAX_PLAN_TRIM: usize = 5120;
pub const MAX_TRIMMED_IN_CHUNK: usize = 9;
/// How many voxels a plan with trim is wide and deep at least. Buildings stand apart and may draw trim a voxel past
/// themselves, so of four in a row the two in the middle would leave the outer ones no room at a chunk.
pub const MIN_TRIMMED_EDGE: i32 = EDGE as i32 / 2 + 1;
const _: () = assert!(2 * MIN_TRIMMED_EDGE + 2 > EDGE as i32 + 2 && MAX_TRIMMED_IN_CHUNK == 3 * 3);

/// Why a plan's trim is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrimRefusal {
    /// All trim together takes so many bytes, over the limit given.
    Memory(usize),
    /// The plan is so few voxels wide or deep.
    Narrow(i32),
    /// It would lay so many triangles in one chunk.
    Crowded(usize),
    /// A piece goes too far from the voxel that draws it, given in the plan as it stands unturned.
    Long([i32; 3]),
}

impl std::fmt::Display for TrimRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Memory(bytes) => write!(f, "the compiled trim reached {bytes} bytes"),
            Self::Narrow(edge) => {
                write!(f, "a building with trim has to be {MIN_TRIMMED_EDGE} blocks wide and deep, this is {edge}")
            }
            Self::Crowded(count) => {
                write!(f, "its trim lays {count} triangles in one chunk, over the limit of {MAX_PLAN_TRIM}")
            }
            Self::Long(at) => write!(
                f,
                "a piece of its trim at {at:?} reaches over 4 blocks from its middle, as a wide chimney's cap does"
            ),
        }
    }
}

/// How many plates of a run are joined into one at most.
const JOINED: usize = 4;
/// The step of tone that plates are drawn in, a board's middle one.
const PLATE_TONE: i8 = 3;

/// The odds of a piece that every house has.
const ALWAYS: [u8; 2] = [0, 100];

type Cell = [i32; 3];
type Point = [i32; 3];

/// What a piece is painted as; a look names a colour for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Paint {
    Slate,
    /// What stands in for a lost slate.
    Mended,
    Boards,
    /// What is seen from below.
    Under,
    Gutter,
    Pane,
    /// A pane with the bars before it, from where those are too narrow to be drawn.
    PaneAfar,
    /// A window's frame and the bars between its panes.
    Frame,
    /// Sills and lintels.
    Stone,
    Shutter,
    /// A porch's roof.
    Tin,
    /// A porch's beam and spars, and what goes on from its posts.
    Timber,
}

impl Paint {
    const COUNT: usize = 12;
    const ALL: [Self; Self::COUNT] = [
        Self::Slate,
        Self::Mended,
        Self::Boards,
        Self::Under,
        Self::Gutter,
        Self::Pane,
        Self::PaneAfar,
        Self::Frame,
        Self::Stone,
        Self::Shutter,
        Self::Tin,
        Self::Timber,
    ];

    /// The colour a look gives it, by name.
    fn named_in(self, look: &TrimLook) -> &str {
        match self {
            Self::Slate => &look.slate,
            Self::Mended => &look.mended,
            Self::Boards => &look.boards,
            Self::Under => &look.under,
            Self::Gutter => &look.gutter,
            Self::Pane => &look.pane,
            Self::PaneAfar => &look.pane_afar,
            Self::Frame => &look.frame,
            Self::Stone => &look.stone,
            Self::Shutter => &look.shutter,
            Self::Tin => &look.tin,
            Self::Timber => &look.timber,
        }
    }
}

/// Where a piece lies in the run it is cut from: which run, and which block of it.
type Place = (u32, i32);

#[derive(Clone, Copy, Debug)]
struct Triangle {
    corners: [Point; 3],
    paint: Paint,
    /// Steps of tone from its piece's own.
    tone: i8,
    reach: Reach,
    /// The piece whose standing hides it.
    hidden_by: Option<u32>,
}

/// A flat face that stands for a part of a piece from afar.
#[derive(Clone, Copy, Debug)]
struct Plate {
    /// Its corners, counter-clockwise as it is seen: the first two are its end toward the plate before it in its run,
    /// and the last two the other.
    corners: [Point; 4],
    paint: Paint,
    /// Steps of tone from `PLATE_TONE`, of the two triangles of `Plate::HALVES`.
    tones: [i8; 2],
    reach: Reach,
    /// Where it lies in the run of plates it is joined along, if any.
    place: Option<Place>,
    /// Its piece's number.
    piece: u32,
}

impl Plate {
    /// The corners of its two triangles.
    const HALVES: [[usize; 3]; 2] = [[0, 1, 3], [1, 2, 3]];

    /// Whether `next` lies beside it in its run and goes on from its end in the same look.
    fn goes_on_in(&self, next: &Self) -> bool {
        let is_next =
            self.place.zip(next.place).is_some_and(|((run, n), (next_run, next))| run == next_run && next == n + 1);
        is_next
            && (self.corners[3], self.corners[2]) == (next.corners[0], next.corners[1])
            && (self.paint, self.tones, self.reach) == (next.paint, next.tones, next.reach)
    }
}

#[derive(Clone, Copy, Debug)]
struct Piece {
    /// The voxel that draws it.
    home: Cell,
    /// The voxel its distance is told from (`TrimTriangle::centre`).
    centre: Cell,
    /// Its triangles and the blocks it hangs on, as `[from, to)` of the variant's.
    triangles: [u32; 2],
    needs: [u32; 2],
    /// What it is of, a slate or a length of board, which has one tone.
    whole: u32,
    tones: Tones,
    /// Of a hundred houses those that have it, `[from, to)`: a thing's roll, which its pieces share, says which.
    odds: [u8; 2],
    /// Whether it is drawn in place of its home's own faces.
    is_pane: bool,
    /// Whether it shows the cracks of its home, which it then hangs on alone.
    is_cracked: bool,
}

impl Piece {
    /// Whether a house has it that drew `roll` for it.
    fn is_had(&self, roll: u64) -> bool {
        (self.odds[0]..self.odds[1]).contains(&((roll >> 16) % 100).to_le_bytes()[0])
    }
}

/// How a piece's tone is drawn.
#[derive(Clone, Copy, Debug)]
enum Tones {
    /// From the whole range of slates, some of which are mended.
    Slate,
    /// A little about the middle.
    Board,
}

impl Tones {
    /// Whether a thing is mended, and the step of its tone, by its `chance`.
    const fn draw(self, chance: u64) -> (bool, i8) {
        match self {
            Self::Slate => (chance % 100 < 8, 1 + ((chance >> 32) % 5) as i8),
            Self::Board => (false, 3 + ((chance >> 32) % 2) as i8),
        }
    }
}

/// The trim of one layout of a plan with one choice of stretches.
#[derive(Clone, Debug)]
struct Variant {
    plan_idx: u16,
    layout_idx: u8,
    bands: [[(i16, i16, i16); 2]; 2],
    pieces: Vec<Piece>,
    triangles: Vec<Triangle>,
    needs: Vec<Cell>,
    /// Those of a run beside each other, in its order.
    plates: Vec<Plate>,
}

/// A piece as the rules lay it, before its neighbours are known.
struct Laid {
    home: Cell,
    centre: Cell,
    needs: Vec<Cell>,
    place: Option<Place>,
    whole: u32,
    tones: Tones,
    /// How far off the triangles laid next are drawn.
    reach: Reach,
    odds: [u8; 2],
    is_pane: bool,
    is_cracked: bool,
    /// Each with the place of the piece that hides it.
    triangles: Vec<(Triangle, Option<Place>)>,
    /// What is drawn of it from afar, never more than near by.
    plates: Vec<Plate>,
}

impl Laid {
    const fn new(home: Cell, needs: Vec<Cell>, place: Option<Place>, whole: u32, tones: Tones) -> Self {
        Self {
            home,
            centre: home,
            needs,
            place,
            whole,
            tones,
            reach: Reach::All,
            odds: ALWAYS,
            is_pane: false,
            is_cracked: false,
            triangles: Vec::new(),
            plates: Vec::new(),
        }
    }

    /// What [`Variant::memory_bytes`] counts for it.
    const fn memory_bytes(&self) -> usize {
        size_of::<Piece>()
            + self.triangles.len() * size_of::<Triangle>()
            + self.needs.len() * size_of::<Cell>()
            + self.plates.len() * size_of::<Plate>()
    }

    /// A flat face of three or four corners, counter-clockwise as it is seen.
    fn face(&mut self, corners: &[Point], paint: Paint, tone: i8) {
        self.end(corners, paint, tone, None);
    }

    /// A plate of the piece as it is now, joined along the run that `place` is in: its corners as `Plate` has them.
    fn plate(&mut self, place: Option<Place>, corners: [Point; 4], paint: Paint, tones: [i8; 2]) {
        self.plates.push(Plate { corners, paint, tones, reach: self.reach, place, piece: 0 });
    }

    /// The same, hidden while the piece at `behind` stands.
    fn end(&mut self, corners: &[Point], paint: Paint, tone: i8, behind: Option<Place>) {
        for i in 2..corners.len() {
            let corners = [corners[0], corners[i - 1], corners[i]];
            self.triangles.push((Triangle { corners, paint, tone, reach: self.reach, hidden_by: None }, behind));
        }
    }
}

/// What the rules lay of one variant, held to the bytes the library still has room for. A piece is counted as it comes,
/// at what the variant will take for it. The first that does not fit fills the pile, which keeps nothing from then on,
/// and the rules stop laying when they see it.
struct Pile {
    laid: Vec<Laid>,
    bytes: usize,
    room: usize,
}

impl Pile {
    const fn new(room: usize) -> Self {
        Self { laid: Vec::new(), bytes: 0, room }
    }

    /// The pieces kept so far, by which the rules number what they lay.
    const fn len(&self) -> usize {
        self.laid.len()
    }

    const fn is_full(&self) -> bool {
        self.bytes > self.room
    }

    fn push(&mut self, piece: Laid) {
        if self.is_full() {
            return;
        }
        debug_assert!(2 * piece.plates.len() <= piece.triangles.len(), "more from afar than near by: {:?}", piece.home);
        self.bytes += piece.memory_bytes();
        if !self.is_full() {
            self.laid.push(piece);
        }
    }

    fn extend(&mut self, pieces: impl IntoIterator<Item = Laid>) {
        pieces.into_iter().for_each(|piece| self.push(piece));
    }
}

/// The building's blocks as the rules ask after them, in its first look, neither turned nor mirrored.
struct House<'a> {
    library: &'a CompiledLibrary,
    table: MorkBlockTable,
    placed: PlacedBuilding,
    /// The plan alone with air for its window panes, if those have trim.
    paneless: Option<&'a CompiledLibrary>,
}

impl House<'_> {
    fn voxel(&self, [x, y, z]: Cell) -> Option<Voxel> {
        // The ground is as low as it may be, and of no account to what stands over the floor.
        self.library.sample_voxel(&self.placed, x, y, z, i32::MIN / 2)
    }

    fn stands(&self, cell: Cell) -> bool {
        self.voxel(cell).is_some_and(|voxel| voxel.block() != AIR)
    }

    fn is_pane(&self, cell: Cell) -> bool {
        // Told by the role and not by the block, which another role may have too, in this look or in another.
        let [x, y, z] = cell;
        self.paneless.is_some_and(|paneless| {
            let alone = PlacedBuilding { plan_idx: 0, ..self.placed };
            let without = paneless.sample_block(&alone, x, y, z, i32::MIN / 2);
            without == Some(AIR) && self.stands(cell)
        })
    }

    /// Whether the building keeps the place open, as its doorways are.
    fn is_open(&self, cell: Cell) -> bool {
        self.voxel(cell).map(Voxel::block) == Some(AIR)
    }

    /// Whether a whole block that no light passes stands there.
    fn is_wall(&self, cell: Cell) -> bool {
        self.voxel(cell)
            .is_some_and(|voxel| self.table.opaque(voxel.block()) && SolidShape::of(voxel, &self.table).is_none())
    }

    /// The outer wall's block at the floor on `side`, `along` it as the plan's own axis runs.
    const fn wall_block(&self, side: Dir, along: i32) -> Cell {
        let (w, d) = (self.placed.stretched_w as i32, self.placed.stretched_d as i32);
        match side {
            Dir::Pz => [along, 0, d - 1],
            Dir::Nz => [along, 0, 0],
            Dir::Px => [w - 1, 0, along],
            Dir::Nx => [0, 0, along],
        }
    }

    /// The outer wall's block at the floor that lies most to the left, as `wall` has it, of the columns `from..to`.
    const fn left_end(&self, wall: Frame, from: i32, to: i32) -> Cell {
        let ends = [self.wall_block(wall.out, from), self.wall_block(wall.out, to - 1)];
        // The columns count along the plan's axis, which runs to the left on two of the sides.
        if Frame::along(wall.right, ends[0]) <= Frame::along(wall.right, ends[1]) { ends[0] } else { ends[1] }
    }

    /// Whether `cell` lies past the outer faces of the walls.
    const fn is_outside(&self, [x, _, z]: Cell) -> bool {
        x < 0 || z < 0 || x >= self.placed.stretched_w as i32 || z >= self.placed.stretched_d as i32
    }
}

/// The frame of a side of the building: `out` of it, and to the `right` as one looks at it from outside.
#[derive(Clone, Copy)]
struct Frame {
    out: Dir,
    right: Dir,
}

impl Frame {
    const fn facing(out: Dir) -> Self {
        Self { out, right: out.turn(1) }
    }

    const fn along(way: Dir, [x, _, z]: Cell) -> i32 {
        let (dx, dz) = way.delta();
        x * dx + z * dz
    }

    const fn beside(way: Dir, [x, y, z]: Cell, by: i32, up: i32) -> Cell {
        let (dx, dz) = way.delta();
        [x + dx * by, y + up, z + dz * by]
    }

    /// The point `u` to the right and `v` out from the block's inner left corner, `y` over the block's own floor.
    const fn level(self, [cx, cy, cz]: Cell, u: i32, v: i32, y: i32) -> Point {
        let ((rx, rz), (ox, oz)) = (self.right.delta(), self.out.delta());
        let (u, v) = (u - VOXEL / 2, v - VOXEL / 2);
        [cx * VOXEL + VOXEL / 2 + rx * u + ox * v, cy * VOXEL + y, cz * VOXEL + VOXEL / 2 + rz * u + oz * v]
    }
}

/// Chances that come out the same on every machine and for every house of one plan.
struct Chances(u64);

impl Chances {
    fn of(name: [i32; 3]) -> Self {
        Self(name.into_iter().fold(0, |seed, part| mix64(seed ^ u64::from(part.cast_unsigned()))))
    }

    /// One of `from..=to`.
    fn between(&mut self, from: i32, to: i32) -> i32 {
        self.0 = mix64(self.0);
        let choices = u64::from((to - from).unsigned_abs()) + 1;
        from + i32::try_from(self.0 % choices).expect("one of a few")
    }
}

/// Every variant's trim, of the plans that say they have any.
#[derive(Clone, Debug, Default)]
pub struct TrimLibrary {
    variants: Vec<Variant>,
    /// Each plan's looks' colours, by `Paint`.
    colours: Vec<Vec<[u8; Paint::COUNT]>>,
}

impl Variant {
    fn new(placed: &PlacedBuilding, laid: Vec<Laid>) -> Self {
        let numbers: BTreeMap<Place, u32> =
            laid.iter().zip(0..).filter_map(|(piece, n)| piece.place.map(|place| (place, n))).collect();
        let mut out = Self {
            plan_idx: placed.plan_idx,
            layout_idx: placed.layout_idx,
            bands: [placed.x_bands, placed.z_bands],
            pieces: Vec::with_capacity(laid.len()),
            triangles: Vec::with_capacity(laid.iter().map(|piece| piece.triangles.len()).sum()),
            needs: Vec::with_capacity(laid.iter().map(|piece| piece.needs.len()).sum()),
            plates: Vec::with_capacity(laid.iter().map(|piece| piece.plates.len()).sum()),
        };
        let count = |len: usize| u32::try_from(len).expect("a building's trim");
        for piece in laid {
            let from = [count(out.triangles.len()), count(out.needs.len())];
            out.triangles.extend(piece.triangles.into_iter().map(|(triangle, behind)| Triangle {
                hidden_by: behind.and_then(|place| numbers.get(&place).copied()),
                ..triangle
            }));
            out.needs.extend(piece.needs);
            let number = count(out.pieces.len());
            out.plates.extend(piece.plates.into_iter().map(|plate| Plate { piece: number, ..plate }));
            out.pieces.push(Piece {
                home: piece.home,
                centre: piece.centre,
                triangles: [from[0], count(out.triangles.len())],
                needs: [from[1], count(out.needs.len())],
                whole: piece.whole,
                tones: piece.tones,
                odds: piece.odds,
                is_pane: piece.is_pane,
                is_cracked: piece.is_cracked,
            });
        }
        out.plates.sort_by_key(|plate| plate.place);
        out
    }

    /// Whether `placed` is wide enough for trim at all, which is known before any of it is laid.
    fn check_width(placed: &PlacedBuilding) -> Result<(), TrimRefusal> {
        let edge = i32::from(placed.stretched_w.min(placed.stretched_d));
        if edge < MIN_TRIMMED_EDGE { Err(TrimRefusal::Narrow(edge)) } else { Ok(()) }
    }

    /// What of it a page could not hold, or a mesh job.
    fn check(&self, placed: &PlacedBuilding) -> Result<(), TrimRefusal> {
        Self::check_width(placed)?;
        // On x and z either way round, as the building may be turned.
        let is_far = |home: Cell, corner: Point| {
            let [x, y, z] = [0, 1, 2].map(|axis| corner[axis] - home[axis] * VOXEL);
            let holds = |at: i32| (-REACH..REACH).contains(&at);
            !(holds(y) && [x, z].into_iter().all(|at| holds(at) && holds(VOXEL - at)))
        };
        let near = self.pieces.iter().flat_map(|piece| {
            self.triangles_of(piece).iter().flat_map(|triangle| triangle.corners).map(|corner| (piece.home, corner))
        });
        let afar = self
            .plates
            .iter()
            .flat_map(|plate| plate.corners.into_iter().map(|corner| (self.pieces[plate.piece as usize].home, corner)));
        if let Some((home, _)) = near.chain(afar).find(|&(home, corner)| is_far(home, corner)) {
            return Err(TrimRefusal::Long(home));
        }
        match self.most_in_a_chunk() {
            most if most > MAX_PLAN_TRIM => Err(TrimRefusal::Crowded(most)),
            _ => Ok(()),
        }
    }

    /// The most triangles that lie in one chunk, wherever on the chunks' grid the building stands, and whatever is
    /// broken of it.
    fn most_in_a_chunk(&self) -> usize {
        let of_axis = |axis: usize| self.pieces.iter().map(move |piece| piece.home[axis]);
        let low = [0, 1, 2].map(|axis| of_axis(axis).min().unwrap_or(0));
        let size = [0, 1, 2].map(|axis| of_axis(axis).max().map_or(1, |high| (high - low[axis] + 1) as usize));
        let steps = [1, size[0], size[0] * size[1]];
        let mut sums = vec![0; size[0] * size[1] * size[2]];
        for piece in &self.pieces {
            let at: usize = (0..3).map(|axis| (piece.home[axis] - low[axis]) as usize * steps[axis]).sum();
            sums[at] += (piece.triangles[1] - piece.triangles[0]) as usize;
        }
        // Axis by axis, each place takes in the 15 after it, so at last each holds the sum of the chunk it begins.
        for (step, size) in steps.into_iter().zip(size) {
            for at in 0..sums.len() {
                let left = size - 1 - at / step % size;
                sums[at] = (0..=left.min(EDGE - 1)).map(|by| sums[at + by * step]).sum();
            }
        }
        sums.into_iter().max().unwrap_or(0)
    }

    fn needs_of(&self, piece: &Piece) -> &[Cell] {
        &self.needs[piece.needs[0] as usize..piece.needs[1] as usize]
    }

    fn triangles_of(&self, piece: &Piece) -> &[Triangle] {
        &self.triangles[piece.triangles[0] as usize..piece.triangles[1] as usize]
    }

    fn is_of(&self, placed: &PlacedBuilding) -> bool {
        self.plan_idx == placed.plan_idx
            && self.layout_idx == placed.layout_idx
            && self.bands == [placed.x_bands, placed.z_bands]
    }

    fn memory_bytes(&self) -> usize {
        self.pieces.capacity() * size_of::<Piece>()
            + self.triangles.capacity() * size_of::<Triangle>()
            + self.needs.capacity() * size_of::<Cell>()
            + self.plates.capacity() * size_of::<Plate>()
    }
}

/// Plates of one run that are drawn as one, as far as they are known.
struct Stretch {
    /// The first plate with the last one's far end.
    plate: Plate,
    last: Plate,
    homes: [Cell; JOINED],
    long: usize,
    lights: [u8; 2],
}

impl Stretch {
    const fn new(plate: Plate, home: Cell, lights: [u8; 2]) -> Self {
        Self { plate, last: plate, homes: [home; JOINED], long: 1, lights }
    }

    /// Takes in the plate `next`, drawn from `home` in `lights`, if it goes on from the last one in one light and the
    /// whole still lies within the reach of the voxel that then draws it.
    fn take(&mut self, next: &Plate, home: Cell, lights: [u8; 2], laying: &Laying<'_>) -> bool {
        if self.long == JOINED
            || !self.last.goes_on_in(next)
            || [self.lights[1], lights[0], lights[1]] != [self.lights[0]; 3]
        {
            return false;
        }
        let [a, b, ..] = self.plate.corners;
        let corners = [a, b, next.corners[2], next.corners[3]];
        let mut homes = self.homes;
        homes[self.long] = home;
        let middle = homes[self.long.div_ceil(2)];
        if corners.iter().any(|&corner| laying.place_from(corner, middle).is_none()) {
            return false;
        }
        self.plate.corners = corners;
        (self.last, self.homes, self.long) = (*next, homes, self.long + 1);
        true
    }

    /// The voxel that draws it.
    const fn home(&self) -> Cell {
        self.homes[self.long / 2]
    }
}

/// A placed building's way of laying its plan in the world.
struct Laying<'a> {
    placed: &'a PlacedBuilding,
}

impl Laying<'_> {
    const fn size(&self) -> (i32, i32) {
        (self.placed.stretched_w as i32, self.placed.stretched_d as i32)
    }

    fn cell(&self, [x, y, z]: Cell) -> Cell {
        let (w, d) = self.size();
        let (lx, lz) = forward_xz(x, z, w, d, self.placed.mirror_x, self.placed.turn);
        let [ox, oy, oz] = self.placed.origin;
        [ox + lx, oy + y, oz + lz]
    }

    /// The point from the least corner of the building's own origin's voxel, in 64ths.
    const fn point(&self, [x, y, z]: Point) -> Point {
        let (w, d) = self.size();
        let (w, d) = (w * VOXEL, d * VOXEL);
        let x = if self.placed.mirror_x { w - x } else { x };
        let (x, z) = match self.placed.turn & 3 {
            0 => (x, z),
            1 => (z, w - x),
            2 => (w - x, d - z),
            _ => (d - z, x),
        };
        [x, y, z]
    }

    /// The point as a triangle drawn by the voxel at `home` in the world holds it, if it can.
    fn place_from(&self, corner: Point, home: Cell) -> Option<[u16; 3]> {
        let laid = self.point(corner);
        let [x, y, z] = [0, 1, 2].map(|axis| {
            let at = laid[axis] - (home[axis] - self.placed.origin[axis]) * VOXEL + REACH;
            u16::try_from(at).ok().filter(|&at| i32::from(at) < 2 * REACH)
        });
        Some([x?, y?, z?])
    }
}

impl TrimLibrary {
    /// Works out every variant of the plans of `content` that have trim, `library` being compiled of the same, and
    /// stops at the first plan whose trim is refused, or with which all of it takes more than `max_bytes`. A variant is
    /// laid no further than there is room for, so one that does not fit is refused for that, whatever else it is.
    pub fn try_compile(
        content: &BuildingsContent,
        blocks: &BlocksContent,
        library: &CompiledLibrary,
        max_bytes: usize,
    ) -> Result<Self, (String, TrimRefusal)> {
        let mut out = Self { variants: Vec::new(), colours: Vec::with_capacity(library.plan_count()) };
        for (plan_idx, (name, plan)) in content.plans.iter().enumerate() {
            let Some(trim) = &plan.trim else {
                out.colours.push(Vec::new());
                continue;
            };
            let colours = |look: &TrimLook| Paint::ALL.map(|paint| content.trim_colour(paint.named_in(look)));
            out.colours.push(plan.looks.values().filter_map(|look| look.trim.as_ref()).map(colours).collect());
            let paneless =
                trim.windows.as_ref().map(|role| CompiledLibrary::compile_without_role(name, plan, role, blocks));
            for (layout_idx, stretches) in
                (0..plan.layouts.len()).flat_map(|n| enumerate_stretches(plan).into_iter().map(move |s| (n, s)))
            {
                let repeats: Vec<i32> = stretches.iter().map(|stretch| stretch.repeats).collect();
                let spec = library.build_variant(plan_idx, layout_idx, 0, &repeats, false, 0);
                let placed = library.place(&spec, [0; 3]);
                let house = House { library, table: blocks.table(), placed, paneless: paneless.as_ref() };
                Variant::check_width(&house.placed).map_err(|refusal| (name.clone(), refusal))?;
                let before = out.memory_bytes();
                let mut pile = Pile::new(max_bytes.saturating_sub(before));
                if trim.roof {
                    roof::lay(&house, &mut pile);
                }
                windows::lay(&house, trim.doors, &mut pile);
                porch::lay(&house, &mut pile);
                chimney::lay(&house, &mut pile);
                if pile.is_full() {
                    return Err((name.clone(), TrimRefusal::Memory(before + pile.bytes)));
                }
                let variant = Variant::new(&house.placed, pile.laid);
                let checked = variant.check(&house.placed);
                out.variants.push(variant);
                let used = out.memory_bytes();
                let within = if used > max_bytes { Err(TrimRefusal::Memory(used)) } else { Ok(()) };
                checked.and(within).map_err(|refusal| (name.clone(), refusal))?;
            }
        }
        Ok(out)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.variants.is_empty()
    }

    #[must_use]
    pub fn memory_bytes(&self) -> usize {
        self.variants.capacity() * size_of::<Variant>()
            + self.variants.iter().map(Variant::memory_bytes).sum::<usize>()
            + self.colours.capacity() * size_of::<Vec<[u8; Paint::COUNT]>>()
            + self.colours.iter().map(|looks| looks.capacity() * size_of::<[u8; Paint::COUNT]>()).sum::<usize>()
    }

    fn variant(&self, placed: &PlacedBuilding) -> Option<&Variant> {
        self.variants.iter().find(|variant| variant.is_of(placed))
    }

    /// The trim of `placed` that the chunk at `pos` may draw; none where it has none, or does not come near.
    #[must_use]
    pub fn near<'a>(&'a self, placed: &'a PlacedBuilding, pos: ChunkPos) -> Option<TrimNear<'a>> {
        // Some pieces are drawn from the voxel next to the building's own.
        let (low, high) = (placed.bounds_min_i64(), placed.bounds_max_i64());
        let edge = EDGE as i64;
        let meets = [pos.x, pos.y, pos.z].into_iter().zip(low.into_iter().zip(high)).all(|(at, (low, high))| {
            let at = i64::from(at) << SHIFT;
            low - 1 < at + edge && high + 1 > at
        });
        if !meets {
            return None;
        }
        let variant = self.variant(placed)?;
        let trim = TrimNear { variant, laying: Laying { placed }, colours: self.colours_of(placed), pos };
        let has_any = trim.homed().next().is_some();
        has_any.then_some(trim)
    }

    fn colours_of(&self, placed: &PlacedBuilding) -> [u8; Paint::COUNT] {
        self.colours[usize::from(placed.plan_idx)][usize::from(placed.look_idx)]
    }
}

/// The trim of one building that one chunk may draw.
pub struct TrimNear<'a> {
    variant: &'a Variant,
    laying: Laying<'a>,
    colours: [u8; Paint::COUNT],
    pos: ChunkPos,
}

impl TrimNear<'_> {
    /// The pieces that lie in the chunk, with the voxel each is drawn from.
    fn homed(&self) -> impl Iterator<Item = (&Piece, Cell)> {
        self.variant.pieces.iter().filter_map(|piece| {
            let home = self.laying.cell(piece.home);
            self.is_homed(home).then_some((piece, home))
        })
    }

    fn is_homed(&self, [x, y, z]: Cell) -> bool {
        VoxelPos::new(x, y, z).chunk() == self.pos
    }

    /// Whether each block `piece` hangs on is still the word its plan gives there.
    fn stands<S: Store>(
        &self,
        library: &CompiledLibrary,
        volume: &LightVolume<S>,
        table: &MorkBlockTable,
        piece: &Piece,
    ) -> bool {
        self.variant.needs_of(piece).iter().all(|&need| {
            let [x, y, z] = self.laying.cell(need);
            let planned = library.sample_voxel(self.laying.placed, x, y, z, i32::MIN / 2);
            planned
                .zip(volume.index_of(VoxelPos::new(x, y, z)))
                .is_some_and(|(planned, at)| volume.is_laid(at, planned, table))
        })
    }

    /// Lays its triangles into `put`, as `volume`, which is the chunk's and flooded, has the blocks and the light, and
    /// the faces that a pane takes the place of into `bared`.
    pub fn draw<S: Store>(
        &self,
        library: &CompiledLibrary,
        volume: &LightVolume<S>,
        table: &MorkBlockTable,
        bared: &mut Bared,
        mut put: impl FnMut(Quad),
    ) {
        for (piece, home) in self.homed().filter(|(piece, _)| self.stands(library, volume, table, piece)) {
            let roll = self.roll(piece);
            if !piece.is_had(roll) {
                continue;
            }
            let (is_mended, own_tone) = piece.tones.draw(roll);
            let centre = self.laying.cell(piece.centre);
            // Of an opening wider than its bits hold, the parts past them go by themselves.
            let centre = [0, 1, 2].map(|axis| (centre[axis] - home[axis]).clamp(-CENTRE_REACH, CENTRE_REACH - 1) as i8);
            for triangle in self.variant.triangles_of(piece) {
                let hides = |other: u32| self.stands(library, volume, table, &self.variant.pieces[other as usize]);
                if triangle.hidden_by.is_some_and(hides) {
                    continue;
                }
                let paint = if is_mended && triangle.paint == Paint::Slate { Paint::Mended } else { triangle.paint };
                let laid = self.triangle(triangle.corners, home, paint, own_tone + triangle.tone, triangle.reach);
                let mut packed = TrimTriangle { is_cracked: piece.is_cracked, centre, ..laid };
                packed.light = light_on(volume, home, &packed);
                if piece.is_pane {
                    bared.add(&packed);
                }
                put(packed.pack());
            }
        }
    }

    /// The same from afar: the plates of the pieces, each stretch of a run without a gap joined by up to `JOINED` where
    /// one light lies on all of it, so that it is lit as its plates are.
    pub fn draw_afar<S: Store>(
        &self,
        library: &CompiledLibrary,
        volume: &LightVolume<S>,
        table: &MorkBlockTable,
        bared: &mut Bared,
        mut put: impl FnMut(Quad),
    ) {
        let halves = |plate: &Plate, home: Cell| {
            let [first, second] = Plate::HALVES.map(|half| half.map(|corner| plate.corners[corner]));
            [(first, plate.tones[0]), (second, plate.tones[1])]
                .map(|(corners, tone)| self.triangle(corners, home, plate.paint, PLATE_TONE + tone, plate.reach))
        };
        let mut draw = |stretch: Stretch| {
            for (half, light) in halves(&stretch.plate, stretch.home()).into_iter().zip(stretch.lights) {
                put(TrimTriangle { light, ..half }.pack());
            }
        };
        let mut held: Option<Stretch> = None;
        for plate in &self.variant.plates {
            let piece = &self.variant.pieces[plate.piece as usize];
            let home = self.laying.cell(piece.home);
            if !self.is_homed(home) || !self.stands(library, volume, table, piece) || !piece.is_had(self.roll(piece)) {
                continue;
            }
            let own = halves(plate, home);
            if piece.is_pane {
                bared.add(&own[0]);
            }
            let lights = own.map(|half| light_on(volume, home, &half));
            if held.as_mut().is_some_and(|stretch| stretch.take(plate, home, lights, &self.laying)) {
                continue;
            }
            if let Some(stretch) = held.replace(Stretch::new(*plate, home, lights)) {
                draw(stretch);
            }
        }
        if let Some(stretch) = held {
            draw(stretch);
        }
    }

    /// The triangle with its corners at `corners` in the plan, as the voxel at `home` in the world draws it, unlit.
    fn triangle(&self, corners: [Point; 3], home: Cell, paint: Paint, tone: i8, reach: Reach) -> TrimTriangle {
        let mut corners = corners.map(|corner| self.laying.place_from(corner, home).expect("within a piece's reach"));
        if self.laying.placed.mirror_x {
            corners.swap(1, 2);
        }
        TrimTriangle {
            corners,
            cell: home.map(|at| (at & (EDGE as i32 - 1)) as u8),
            colour: self.colours[paint as usize],
            tone: tone.clamp(0, 7).unsigned_abs(),
            light: 0,
            is_cracked: false,
            reach,
            centre: [0; 3],
        }
    }

    /// The chance this house drew for the thing `piece` is of.
    fn roll(&self, piece: &Piece) -> u64 {
        let origin = self.laying.placed.origin;
        let house = origin.into_iter().fold(0, |seed, at| mix64(seed ^ u64::from(at.cast_unsigned())));
        mix64(house ^ u64::from(piece.whole))
    }
}

/// The faces of a chunk's blocks that are not drawn, as panes stand in their place: both of a block that lie as its
/// pane does.
#[derive(Default)]
pub struct Bared {
    any: bool,
    /// Those across x and those across z, a bit for each voxel along x.
    voxels: [Rows; 2],
}

struct Rows([u16; EDGE * EDGE]);

impl Default for Rows {
    fn default() -> Self {
        Self([0; EDGE * EDGE])
    }
}

impl Bared {
    fn add(&mut self, pane: &TrimTriangle) {
        let [x, y, z] = pane.cell.map(usize::from);
        self.voxels[usize::from(pane.normal()[0] == 0)].0[y * EDGE + z] |= 1 << x;
        self.any = true;
    }

    #[must_use]
    pub const fn any(&self) -> bool {
        self.any
    }

    #[must_use]
    pub fn hides(&self, quad: Quad) -> bool {
        let axis = quad.face() / 2;
        if axis == 1 || !quad.is_face() {
            return false;
        }
        let [x, y, z] = quad.voxel();
        self.voxels[axis / 2].0[y * EDGE + z] >> x & 1 == 1
    }
}

/// The light `triangle` is drawn in: the brightest of the sky's and of the lamps' where it hangs (`light_at`) and in
/// the open voxels it lies in, told by its corners, its sides' middles and its own: it is never drawn darker than
/// what it stands in.
fn light_on<S: Store>(volume: &LightVolume<S>, home: Cell, triangle: &TrimTriangle) -> u8 {
    // Each point is a mean of the corners, weighted in parts of WEIGHT, just out of the triangle the way it faces.
    const WEIGHT: i32 = 1024;
    // A piece may reach over a voxel's side by a 64th or two, so its corners are looked at close to.
    const LAST: i32 = WEIGHT - 2;
    const HALF: i32 = WEIGHT / 2 - 1;
    const THIRD: i32 = WEIGHT / 3;
    let normal = triangle.normal();
    let [a, b, c] = triangle.corners.map(|corner| corner.map(i32::from));
    let point = |weights: [i32; 3]| {
        let at = [0, 1, 2].map(|axis| weights[0] * a[axis] + weights[1] * b[axis] + weights[2] * c[axis]);
        [0, 1, 2].map(|axis| {
            let out = at[axis] + normal[axis].signum() * WEIGHT / 8;
            home[axis] + (out - REACH * WEIGHT).div_euclid(VOXEL * WEIGHT)
        })
    };
    let is_underside = is_underside(normal);
    let points = [
        [LAST, 1, 1],
        [1, LAST, 1],
        [1, 1, LAST],
        [HALF, HALF, 2],
        [HALF, 2, HALF],
        [2, HALF, HALF],
        [THIRD, THIRD, WEIGHT - 2 * THIRD],
    ];
    let brightest = |a: u8, b: u8| (a >> 4).max(b >> 4) << 4 | (a & 15).max(b & 15);
    points.into_iter().map(point).fold(light_at(volume, home, normal), |light, [x, y, z]| {
        // What laps over the next block's slant lies in a shut voxel, and is lit from over it.
        let open = |y| volume.index_of(VoxelPos::new(x, y, z)).filter(|&at| !volume.opaque(at));
        let seen = open(y).or_else(|| if is_underside { None } else { open(y + 1) });
        seen.map_or(light, |at| brightest(light, volume.light(at)))
    })
}

/// Whether a triangle faces down more than any piece's lip or end does, which lie on a slope.
fn is_underside(normal: [i32; 3]) -> bool {
    -normal[1] > 2 * normal[0].abs().max(normal[2].abs())
}

/// The light where a triangle hangs: its home voxel's, or where that is shut the next one's out along the way it
/// faces, up before level, and last, but for an underside, the one over its home, as slates side by side leave each
/// other's ends no open voxel level with them.
fn light_at<S: Store>(volume: &LightVolume<S>, home: Cell, normal: [i32; 3]) -> u8 {
    let at = |[x, y, z]: Cell| volume.index_of(VoxelPos::new(x, y, z)).expect("a chunk's shell is in its volume");
    let own = at(home);
    if !volume.opaque(own) {
        return volume.light(own);
    }
    let mut ways = [1, 0, 2];
    ways.sort_by_key(|&axis: &usize| std::cmp::Reverse(normal[axis].abs()));
    let outward = ways.into_iter().filter(|&axis| normal[axis] != 0).map(|axis| {
        let mut next = home;
        next[axis] += normal[axis].signum();
        at(next)
    });
    let over = (!is_underside(normal)).then(|| at([home[0], home[1] + 1, home[2]]));
    outward.into_iter().chain(over).find(|&next| !volume.opaque(next)).map_or(0, |next| volume.light(next))
}
