//! A chunk's mesh, made from its lit neighbourhood into neutral quads: no GPU types, the client
//! picks its own formats (D-WAITJHUJJGGWCIPM). A face is kept between a block and a neighbour that
//! is neither opaque nor the same block, with per-corner sky light, block light and ambient
//! occlusion. A ladder draws no face of its own cube but a panel on its wall and, atop its run, a top
//! (`Mesher::ladders`), and ground that slopes draws what `slopes` says in place of its flat faces.
//! Near by every face is a quad of its own, never merged with a neighbour's: a long merged edge would
//! pass the corners of the smaller quads beside it, and where the rasteriser snaps the two apart a
//! sliver of the clear colour shows between them. From afar, on faceted ground, the faces of what is
//! built are joined, and each joined edge keeps a corner wherever another face has one on it
//! (`facets::joined`); the ground's own facets stay as they are.
//!
//! A corner's light is the brightest of the open voxels in front of the face around that corner,
//! never their average. Every corner of a face is so at least as bright as the voxel in front of
//! it, which is where the sim is to read the face's light, and so is any blend of the corners: a face
//! is never drawn darker than the sim (D-DN5S2O3ILYK6OQWP).

use std::ops::Range;

mod facets;
mod slopes;
pub mod trim;

pub(crate) use facets::{face_seen, slant_light, slope_seen};
pub use slopes::Slopes;

use super::block::{AIR, Facing, MORK_BLOCK_KINDS, MorkBlockId};
use super::chunk;
use super::coords::{ChunkPos, EDGE, VOLUME, VoxelPos, local_xyz};
use super::ground::HeldSides;
use super::light::{CENTRE, Gather, Heap, LightVolume, List, NEIGHBOURS, SIDE, Store, neighbour, volume_index};
use super::slope::{Diagonal, Ground, POINT_ONE, RISE_ONE, Slope};
use super::voxel::Voxel;
use crate::actors::arena::Full;
use crate::movement::facets::ChunkGround;

/// The most quads one voxel is drawn with. Two kinds take all of them, both on faceted ground, where a quad is a
/// triangle: a voxel of natural ground, by two triangles in each of its cell's six tetrahedra and four on each of its
/// six sides that is cut open; and a cube beside such ground, each of whose six faces has its four edges split. Without
/// facets a voxel shows six faces at most.
pub const MAX_VOXEL_QUADS: usize = 36;

/// The most quads a chunk's mesh can have. A coarse mesh has fewer cells than the chunk has voxels, so no more quads, and
/// a face joined from `w * h` voxels' takes `w + h - 1` with every edge split at every voxel, so no more than they do.
///
/// The bound is what the meshers can draw rather than a cap they enforce: a worker's scratch is sized from it once
/// (D-PSG42SGCEEZ762OS), at 16 bytes a quad 2.25 MiB a worker, while a cap would leave holes in a chunk content can
/// build.
pub const MAX_QUADS: usize = VOLUME * MAX_VOXEL_QUADS;

/// One quad (or faceted-ground triangle), packed into four words the client's shader unpacks:
/// - Plain, coarse, ladder and old-slope quads keep words `0..3` and set word `3 = 0`:
///   - `0`: the voxel it is a face of, a coarse cell's low one, x, y and z 4 bits each; the block,
///     6 bits; wall-finish tone (3 bits) and dirt (2 bits); each corner's ambient occlusion, 2 bits
///     each (0 darkest, 3 open); then `ANTI`.
///   - `1`: the field, 28 bits; the face, 3 bits (in `-x, +x, -y, +y, -z, +z` order); then `SLOPED`.
///   - `2`: each corner's light, a byte each (`light::Light`).
///   - `3`: `0` (`FACET` clear).
/// - Faceted-ground triangles set `SLOPED` (`w1` bit 31) and [`Quad::FACET`] (`w3` bit 31, the
///   spare 124th payload bit), keeping `face` in `w1` bits `28..31` for crack UV projection; the
///   remaining 123 bits pack cell (6b), 3 vertices × 3 coords × 9b (81b), block (6b), cut-facet
///   tone (3b) and dirt (2b), 3×8b light (24b), and cut (1b).
///
/// The field is a slope's rises where `SLOPED` is set and `FACET` is clear. Elsewhere it is the
/// steps coarser than every voxel its mesh was made at, 2 bits (0 for every voxel), by which the
/// shader lights a coarse face from the cells a carried light is pooled at; then `LADDER_BIT`,
/// `RUNGS_ALONG_Z_BIT`, `JOINED_LOW_BIT` and `JOINED_HIGH_BIT`, or on a fine ordinary quad 4×6b
/// corner slides and `SLID_BIT`. A slope's rises set those bits too, so the field is read only
/// through `Quad::field`.
///
/// A quad is one cell wide, so its size is its level's, and it lies on the side of its voxel that
/// its face points to, a ladder's panel on the opposite one. Corners go round the face
/// counter-clockwise in its (u, v) plane, u × v along the axis: (0, 0), (w, 0), (w, h), (0, h). The
/// axes are (y, z) for an x face, (z, x) for y and (x, y) for z.
///
/// The slope of a slant and its two cut sides are packed as a sloped top and as risers are, in the slant's own voxel,
/// with `SLANT` set in word 3, and take a finish's tone and dirt as an ordinary face does. The slope says in word 3's
/// low bits which way it rises and which voxels round it light it (`Quad::slope`); a piece of one, cut by the ground,
/// says the same in place of the heights of its second and third corner, which its first and its plane give
/// (`Quad::slope_piece`).
///
/// A piece of a face joined from several voxels', as far chunks draw them (`facets::joined`), sets `SLOPED` and `JOINED`,
/// and is two triangles of one plane that share the edge from its first corner to its third. Its corners go
/// counter-clockwise as it is seen, each by two numbers `0..=16`, 5 bits each: along the plane's own axes, or on a
/// slant's slope along the course and up. Two stand in word 1's low bits and two in word 3's. The block, finish,
/// occlusion and light lie as an ordinary face's do, and in place of the voxel word 0 says in 5 bits where along its
/// axis the plane lies, or a slope's height where its course's uphill axis begins. A slope's, `SLANT` set too, has its
/// slope word in the bits left, 7 above the plane's and 7 in word 1 above the corners.
///
/// Two quads are sloped on ground that slopes, and both are of the open voxel over the ground, in which the slope lies
/// whole, with the ground's block. Each corner stands its rise above that voxel's floor, in
/// `RISE_ONE`ths, 7 bits a corner in the quad's own corner order. A top (`+y`) is the ground's top
/// face lifted, split along its corners 0 and 2, or with `ANTI` along 1 and 3. A riser is the side
/// face toward the voxel across, its two lower corners at 0 and its two upper ones at a lifted
/// edge's rises.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Quad(pub [u32; 4]);

/// The faces a triangle of outward normal `normal` is seen from, a bit each: every side the normal points toward.
fn facings_of(normal: [i32; 3]) -> u32 {
    normal.into_iter().enumerate().fold(0, |mask, (axis, along)| match along.signum() {
        -1 => mask | 1 << (2 * axis),
        1 => mask | 1 << (2 * axis + 1),
        _ => mask,
    })
}

const BLOCK_SHIFT: u32 = 12;
const BLOCK_MASK: u32 = 0x3f;
const TONE_SHIFT: u32 = 18;
const TONE_MASK: u32 = 7;
const DIRT_SHIFT: u32 = 21;
const DIRT_MASK: u32 = 3;
const AO_SHIFT: u32 = 23;
const SLIDE_SHIFT: u32 = 3;
const SLID_BIT: u32 = 1 << 27;
const FACE_SHIFT: u32 = 28;
const SLOPED: u32 = 1 << 31;
/// Discriminator bit in word 3 distinguishing a faceted-ground triangle from an old `SLOPED` quad.
/// Clear (`0`) on all plain, coarse, ladder, and old-slope quads.
pub const FACET: u32 = 1 << 31;
/// Bit in word 3 of a `SLOPED` quad that is the slope or a cut side of a slant (`world::shape`), which lies in its own
/// voxel, and not in the open one over the ground.
const SLANT: u32 = 1 << 30;
/// Bit in word 3 of a `SLOPED` quad that is a piece of a joined face (`Quad::joined`).
const JOINED: u32 = 1 << 29;
/// The bits of one of a joined quad's numbers, and of one of its corners.
const JOINED_BITS: u32 = 5;
const JOINED_CORNER_BITS: u32 = 2 * JOINED_BITS;
/// Where the two halves of a joined slope's word stand: in word 0 above the plane, in word 1 above the corners.
const JOINED_WORD_HALF: u32 = SLOPE_WORD_BITS / 2;
const JOINED_WORD_SHIFTS: [u32; 2] = [JOINED_BITS, 2 * JOINED_CORNER_BITS];
/// What is added to the height at which the plane of a joined slope meets the start of its uphill axis: from -15, for
/// one that rises along the axis, to 31, for one against it, in the 5 bits.
const JOINED_RISING_OFFSET: i32 = 15;
/// The bits a slope says of itself: which of the voxels round it light it, a bit each (`facets::shapes::slope_reach`),
/// and above them its slant's facing's turns.
const SLOPE_WORD_BITS: u32 = REACHED_BITS + 2;
const REACHED_BITS: u32 = 12;
/// Two bits of the height of a `FACET` quad's second corner that no height sets both of, which say it is a piece of a
/// slant's slope: the other seven and the third corner's low seven hold its slope word.
const SLOPE_PIECE: u16 = 3 << 7;
/// Bit in word 1 of a `FACET` quad marking a dug/clipped cut face on a voxel boundary.
const FACET_CUT: u32 = 1 << 27;
const FACET_TONE_SHIFT: u32 = 25;
const FACET_DIRT_SHIFT: u32 = 28;
/// Mask for a 9-bit cell-relative facet vertex coordinate (`0..=256`, in 1/64-voxel units).
const FACET_COORD_MASK: u32 = (1 << 9) - 1;
const LEVEL_MASK: u32 = 3;
/// Says a sloped top is split along its corners 1 and 3, the model's `Anti`.
const ANTI: u32 = 1 << 31;
const RISE_BITS: u32 = 7;
/// The model's corner (`Slope::rises`) at each of a top's corners.
const TOP_CORNERS: [usize; 4] = [0, 1, 3, 2];

const _: () = assert!(RISE_ONE < 1 << RISE_BITS, "a corner's bits hold a whole voxel's rise");

const _: () = {
    assert!(MORK_BLOCK_KINDS <= BLOCK_MASK as usize + 1, "a quad holds any block's id");
    assert!(BLOCK_MASK == 0x3f);
    assert!(TONE_SHIFT == 18);
    assert!(DIRT_SHIFT == 21);
    assert!(SLIDE_SHIFT == 3);
    assert!(SLID_BIT == 1 << 27);
    assert!(FACET_TONE_SHIFT == 25);
    assert!(FACET_DIRT_SHIFT == 28);
    assert!((BLOCK_MASK << BLOCK_SHIFT) & (TONE_MASK << TONE_SHIFT) == 0);
    assert!((TONE_MASK << TONE_SHIFT) & (DIRT_MASK << DIRT_SHIFT) == 0);
    assert!((DIRT_MASK << DIRT_SHIFT) < (1 << AO_SHIFT));
    assert!(SLIDE_SHIFT + 4 * 6 == 27 && (1u32 << 27) == SLID_BIT);
    assert!(1 << SLOPE_WORD_BITS <= SLANT && SLOPE_WORD_BITS == 14, "two corners' heights hold a slope's word");
    assert!(FACET_TONE_SHIFT + 3 == FACET_DIRT_SHIFT && FACET_DIRT_SHIFT + 2 == 30);
    assert!(EDGE < 1 << JOINED_BITS, "a joined quad's number holds a whole chunk's edge");
    assert!(2 * JOINED_WORD_HALF == SLOPE_WORD_BITS && JOINED_WORD_SHIFTS[0] + JOINED_WORD_HALF == BLOCK_SHIFT);
    assert!(JOINED_WORD_SHIFTS[1] + JOINED_WORD_HALF <= FACE_SHIFT && 1 << (2 * JOINED_CORNER_BITS) <= JOINED);
};

/// Marks a ladder's face, its panel or its run's top, which is paged apart (`session::paged`) for
/// the client's ladders' pipeline: it cuts the rungs, and draws a panel, which lies on its wall's
/// plane, a gap off the wall.
pub(crate) const LADDER_BIT: u32 = 1 << 2;

/// Says a ladder face's rungs lie along z, else along x: across the ladder, which a top's own axes
/// do not tell.
const RUNGS_ALONG_Z_BIT: u32 = 1 << 3;

/// Say a ladder of this face's facing adjoins its voxel across the ladder, toward the lower and the
/// higher coordinate: no rail is drawn on that side, so that ladders side by side read as one wide
/// ladder.
const JOINED_LOW_BIT: u32 = 1 << 4;
const JOINED_HIGH_BIT: u32 = 1 << 5;

/// What a quad's field says it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Face {
        level: usize,
    },
    Ladder {
        rungs_along: usize,
    },
    /// Each corner's rise, in the quad's corner order.
    Slope {
        rises: [u8; 4],
    },
    /// A faceted-ground triangle (`FACET` set in word 3).
    Facet,
    /// A piece of a joined face (`JOINED` set in word 3), of a slant's slope or of whole faces.
    Joined {
        slope: bool,
    },
}

/// Each face's normal axis and the two axes it spans, u × v along the normal.
pub const AXES: [(usize, usize, usize); 3] = [(0, 1, 2), (1, 2, 0), (2, 0, 1)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner {
    pub light: u8,
    pub ao: u8,
}

/// A corner of a piece of a joined face: its two numbers (`Quad`) and its light.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct JoinedCorner {
    at: [usize; 2],
    light: u8,
}

impl Quad {
    fn new(grid: Grid, voxel: [usize; 3], face: usize, block: MorkBlockId, corners: [Corner; 4]) -> Self {
        debug_assert!(u32::from(block) <= BLOCK_MASK, "block out of range: {block}");
        let position = (voxel[0] | voxel[1] << 4 | voxel[2] << 8) as u32;
        let ao = corners.iter().enumerate().fold(0, |ao, (k, c)| ao | u32::from(c.ao) << (2 * k));
        let light = corners.iter().enumerate().fold(0, |light, (k, c)| light | u32::from(c.light) << (8 * k));
        let shape = position | u32::from(block) << BLOCK_SHIFT | ao << AO_SHIFT;
        Self([shape, grid.edge.trailing_zeros() | (face as u32) << FACE_SHIFT, light, 0])
    }

    /// A faceted-ground triangle inside `cell` (`[cx, cy, cz]`, each `0..4`), with three vertices
    /// `verts` in 1/64-voxel cell-relative units (`0..=256`), drawn as `block`, crack projection
    /// `face` (`0..6`), per-vertex packed `lights` (`light::Light`), and `cut` true for a dug cut
    /// face.
    ///
    /// Bit layout (123 payload bits + 5 fixed bits):
    /// - `w0`: `v0` (`x[0..9] | y[9..18] | z[18..27]`), `block[0..5]` (`27..32`).
    /// - `w1`: `v1` (`0..27`), `cut` (`27`), `face` (`28..31`), `SLOPED` (`31`).
    /// - `w2`: `lights[0..3]` (`0..24`), `block[5]` (`24`), cut-facet `tone` (`25..28`) and `dirt` (`28..30`), `cell.z` (`30..32`).
    /// - `w3`: `v2` (`0..27`), `cell.x` (`27..29`), `cell.y` (`29..31`), `FACET` (`31`).
    pub fn facet(
        cell: [usize; 3],
        verts: [[u16; 3]; 3],
        block: MorkBlockId,
        face: usize,
        lights: [u8; 3],
        cut: bool,
    ) -> Self {
        debug_assert!(cell.iter().all(|&c| c < 4), "facet cell out of range: {cell:?}");
        debug_assert!(verts.iter().flatten().all(|&c| c <= 256), "facet coord out of range: {verts:?}");
        debug_assert!(u32::from(block) <= BLOCK_MASK, "facet block out of range: {block}");
        debug_assert!(face < 6, "facet face out of range: {face}");
        let pack = |[x, y, z]: [u16; 3]| u32::from(x) | u32::from(y) << 9 | u32::from(z) << 18;
        let b = u32::from(block);
        let w0 = pack(verts[0]) | (b & 31) << 27;
        let w1 = pack(verts[1]) | (if cut { FACET_CUT } else { 0 }) | ((face as u32 & 7) << FACE_SHIFT) | SLOPED;
        let w2 = u32::from(lights[0])
            | u32::from(lights[1]) << 8
            | u32::from(lights[2]) << 16
            | ((b >> 5) & 1) << 24
            | (cell[2] as u32 & 3) << 30;
        let w3 = pack(verts[2]) | (cell[0] as u32 & 3) << 27 | (cell[1] as u32 & 3) << 29 | FACET;
        Self([w0, w1, w2, w3])
    }

    /// The `4×4×4` cell coordinates `[cx, cy, cz]` (each `0..4`) of a `FACET` quad.
    pub fn facet_cell(self) -> [usize; 3] {
        debug_assert!(self.is_facet());
        [(self.0[3] >> 27 & 3) as usize, (self.0[3] >> 29 & 3) as usize, (self.0[2] >> 30 & 3) as usize]
    }

    /// A piece of the slope of a slant that rises toward `uphill`, `verts` lying on it, lit from the voxels
    /// `reached`: packed as a cut face (`facet`), but for the slope word in place of two corners' heights.
    fn slope_piece(
        cell: [usize; 3],
        verts: [[u16; 3]; 3],
        block: MorkBlockId,
        (uphill, reached): (Facing, u32),
        lights: [u8; 3],
    ) -> Self {
        let word = Self::slope_word(uphill, reached);
        let flat = Self::facet(cell, verts, block, 3, lights, true).0;
        let with_height = |w: u32, height: u32| w & !(FACET_COORD_MASK << 9) | height << 9;
        let second = with_height(flat[1], u32::from(SLOPE_PIECE) | word & 127);
        let piece = Self([flat[0], second, flat[2], with_height(flat[3], word >> 7)]);
        debug_assert_eq!(piece.facet_verts(), verts, "a piece lies on its slant's slope");
        piece
    }

    fn slope_word(uphill: Facing, reached: u32) -> u32 {
        debug_assert!(reached < 1 << REACHED_BITS, "{reached:#x}");
        u32::from(uphill.turns()) << REACHED_BITS | reached
    }

    /// The three cell-relative vertices (`0..=256`, 1/64-voxel units) of a `FACET` quad.
    pub fn facet_verts(self) -> [[u16; 3]; 3] {
        debug_assert!(self.is_facet());
        let unpack = |w: u32| {
            [(w & FACET_COORD_MASK) as u16, (w >> 9 & FACET_COORD_MASK) as u16, (w >> 18 & FACET_COORD_MASK) as u16]
        };
        let mut verts = [unpack(self.0[0]), unpack(self.0[1]), unpack(self.0[3])];
        if verts[1][1] & SLOPE_PIECE == SLOPE_PIECE {
            let turns = verts[2][1] >> (REACHED_BITS - 7) & 3;
            let (axis, positive) = Facing::of_turns(turns as u8).expect("a quarter").direction();
            let [first, rest @ ..] = &mut verts;
            for vert in rest {
                let (from, to) = if positive { (first[axis], vert[axis]) } else { (vert[axis], first[axis]) };
                vert[1] = first[1] + to - from;
            }
        }
        verts
    }

    /// The three packed vertex lights (`sky << 4 | block`) of a `FACET` quad.
    pub fn facet_lights(self) -> [u8; 3] {
        debug_assert!(self.is_facet());
        [self.0[2] as u8, (self.0[2] >> 8) as u8, (self.0[2] >> 16) as u8]
    }

    /// Whether a `FACET` quad is a cut/clipped face on a voxel boundary.
    pub fn facet_cut(self) -> bool {
        debug_assert!(self.is_facet());
        self.0[1] & FACET_CUT != 0
    }

    /// A sloped top in the open voxel `voxel`, over ground of `block`; `corners` holds its corners'
    /// light and occlusion, in the quad's own order.
    pub fn top(voxel: [usize; 3], block: MorkBlockId, slope: Slope, corners: [Corner; 4]) -> Self {
        let anti = if slope.diagonal == Diagonal::Anti { ANTI } else { 0 };
        let flat = Self::new(Grid::FINE, voxel, 3, block, corners);
        Self([flat.0[0] | anti, flat.0[1], flat.0[2], 0]).sloped(TOP_CORNERS.map(|corner| slope.rises[corner]))
    }

    /// The riser of the open voxel `voxel` toward `face`, a side, under a lifted edge whose two
    /// corners stand `rises`, the one lower along the edge first.
    pub fn riser(voxel: [usize; 3], face: usize, block: MorkBlockId, rises: [u8; 2], corners: [Corner; 4]) -> Self {
        // An x face's axes are (y, z), a z face's (x, y).
        let rises = match face / 2 {
            0 => [0, rises[0], rises[1], 0],
            _ => [0, 0, rises[1], rises[0]],
        };
        Self::new(Grid::FINE, voxel, face, block, corners).sloped(rises)
    }

    fn sloped(self, rises: [u8; 4]) -> Self {
        let field = (0..4).fold(0, |field, k| field | u32::from(rises[k]) << (RISE_BITS * k as u32));
        Self([self.0[0], self.0[1] | SLOPED | field, self.0[2], 0])
    }

    /// A riser as a cut side of a slant, `voxel` being the slant's own.
    fn of_slant(self) -> Self {
        debug_assert!(self.is_sloped());
        Self([self.0[0], self.0[1], self.0[2], self.0[3] | SLANT])
    }

    /// The slope of the slant in `voxel` that rises toward `uphill`, lit by carried light from the voxels `reached`
    /// (`facets::shapes::slope_reach`).
    fn slope(voxel: [usize; 3], block: MorkBlockId, uphill: Facing, reached: u32, corners: [Corner; 4]) -> Self {
        let (axis, positive) = uphill.direction();
        // The model's corners are (x, z) (0, 0), (0, 1), (1, 0), (1, 1).
        let rise = |x: bool, z: bool| if (if axis == 0 { x } else { z }) == positive { RISE_ONE as u8 } else { 0 };
        let rises = [rise(false, false), rise(false, true), rise(true, false), rise(true, true)];
        let top = Self::top(voxel, block, Slope { rises, diagonal: Diagonal::Main }, corners).of_slant();
        Self([top.0[0], top.0[1], top.0[2], top.0[3] | Self::slope_word(uphill, reached)])
    }

    /// A piece of a joined face toward `face`, in the plane at `plane` along its axis: two triangles, over the corners
    /// 0, 1, 2 and 0, 2, 3, counter-clockwise as they are seen. For a lone triangle one of the two is empty.
    fn joined(face: usize, plane: usize, block: MorkBlockId, corners: [JoinedCorner; 4]) -> Self {
        debug_assert!(plane <= EDGE, "joined plane out of range: {plane}");
        Self::joined_in(plane as u32, face, block, corners)
    }

    /// The same of the slopes of one course of slants, whose lower edge lies at `foot`: the height, then the place along
    /// the way `uphill` goes. `reached` is what `Quad::slope` takes.
    fn joined_slope(
        foot: [usize; 2],
        block: MorkBlockId,
        (uphill, reached): (Facing, u32),
        corners: [JoinedCorner; 4],
    ) -> Self {
        let [height, along] = foot.map(|at| at as i32);
        let plane = if uphill.direction().1 { height - along + JOINED_RISING_OFFSET } else { height + along };
        debug_assert!((0..1 << JOINED_BITS).contains(&plane), "joined slope out of range: {foot:?}");
        let word = Self::slope_word(uphill, reached);
        let half = (1 << JOINED_WORD_HALF) - 1;
        let [w0, w1, w2, w3] = Self::joined_in(plane as u32, 3, block, corners).0;
        Self([
            w0 | (word & half) << JOINED_WORD_SHIFTS[0],
            w1 | (word >> JOINED_WORD_HALF) << JOINED_WORD_SHIFTS[1],
            w2,
            w3 | SLANT,
        ])
    }

    fn joined_in(plane: u32, face: usize, block: MorkBlockId, corners: [JoinedCorner; 4]) -> Self {
        debug_assert!(
            corners.iter().flat_map(|c| c.at).all(|at| at <= EDGE),
            "joined corner out of range: {corners:?}"
        );
        let at = |k: usize| (corners[k].at[0] | corners[k].at[1] << JOINED_BITS) as u32;
        let pair = |k: usize| at(k) | at(k + 1) << JOINED_CORNER_BITS;
        // Open at every corner: what shades one voxel's corner would shade the whole of a joined face.
        let lit = corners.map(|corner| Corner { light: corner.light, ao: 3 });
        let flat = Self::new(Grid::FINE, [0; 3], face, block, lit).0;
        Self([flat[0] | plane, flat[1] | SLOPED | pair(0), flat[2], pair(2) | JOINED])
    }

    /// Whether the quad is a piece of a joined face.
    pub fn is_joined(self) -> bool {
        matches!(self.field(), Field::Joined { .. })
    }

    /// The corners of a piece of a joined face on the chunk's voxel lattice.
    pub fn joined_corners(self) -> [[usize; 3]; 4] {
        debug_assert!(self.is_joined());
        let plane = (self.0[0] & ((1 << JOINED_BITS) - 1)) as usize;
        std::array::from_fn(|k| {
            let pair = self.0[if k < 2 { 1 } else { 3 }] >> (JOINED_CORNER_BITS * (k as u32 % 2));
            let [a, b] = [0, JOINED_BITS].map(|shift| (pair >> shift) as usize & ((1 << JOINED_BITS) - 1));
            let mut at = [0; 3];
            if let Some((uphill, _)) = self.joined_uphill() {
                let (axis, positive) = uphill.direction();
                at[axis] = if positive { b + JOINED_RISING_OFFSET as usize - plane } else { plane - b };
                at[2 - axis] = a;
                at[1] = b;
            } else {
                let (axis, ua, va) = AXES[self.face() / 2];
                [at[axis], at[ua], at[va]] = [plane, a, b];
            }
            at
        })
    }

    /// Which way the slope of a joined slope's piece rises, and the voxels that light it (`Quad::slope`).
    fn joined_uphill(self) -> Option<(Facing, u32)> {
        let Field::Joined { slope: true } = self.field() else { return None };
        let half = |k: usize| self.0[k] >> JOINED_WORD_SHIFTS[k] & ((1 << JOINED_WORD_HALF) - 1);
        Some(Self::of_slope_word(half(0) | half(1) << JOINED_WORD_HALF))
    }

    /// The way a slope rises and the voxels that light it, by its word.
    fn of_slope_word(word: u32) -> (Facing, u32) {
        let turns = word >> REACHED_BITS & 3;
        (Facing::of_turns(turns as u8).expect("a quarter"), word & ((1 << REACHED_BITS) - 1))
    }

    /// The faces the quad is seen from, a bit each: its own, for a sloped top each side either of
    /// its triangles tilts toward, and for a faceted-ground triangle every direction its outward
    /// normal `(v1 - v0) × (v2 - v0)` points toward.
    pub fn facings(self) -> u32 {
        match self.field() {
            Field::Facet => {
                let [v0, v1, v2] = self.facet_verts().map(|v| v.map(i32::from));
                let e1 = [v1[0] - v0[0], v1[1] - v0[1], v1[2] - v0[2]];
                let e2 = [v2[0] - v0[0], v2[1] - v0[1], v2[2] - v0[2]];
                let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
                facings_of(n)
            }
            Field::Slope { rises } if self.face() == 3 => {
                let own = 1 << self.face();
                let mut model = [0; 4];
                for (corner, rise) in TOP_CORNERS.into_iter().zip(rises) {
                    model[corner] = rise;
                }
                let anti = self.0[0] & ANTI != 0;
                let diagonal = if anti { Diagonal::Anti } else { Diagonal::Main };
                let slope = Slope { rises: model, diagonal };
                // A point inside each triangle.
                let points = if anti { [(0, 0), (POINT_ONE, POINT_ONE)] } else { [(0, POINT_ONE), (POINT_ONE, 0)] };
                points.into_iter().fold(own, |mask, (u, v)| {
                    let [x, _, z] = slope.plane_at(u, v).normal;
                    let toward = |tilt: i32, low: u32| match tilt.signum() {
                        -1 => 1 << low,
                        1 => 1 << (low + 1),
                        _ => 0,
                    };
                    mask | toward(x, 0) | toward(z, 4)
                })
            }
            Field::Joined { slope: true } => {
                let (uphill, _) = self.joined_uphill().expect("a slope's");
                1 << self.face() | 1 << (uphill.face() ^ 1)
            }
            _ => 1 << self.face(),
        }
    }

    /// The quad as a face of a ladder facing `facing`, joined to a ladder across it on the sides
    /// `joined` says, the lower coordinate's first.
    fn of_ladder(self, facing: Facing, joined: [bool; 2]) -> Self {
        let along_z = if rungs_axis(facing) == 2 { RUNGS_ALONG_Z_BIT } else { 0 };
        let low = if joined[0] { JOINED_LOW_BIT } else { 0 };
        let high = if joined[1] { JOINED_HIGH_BIT } else { 0 };
        Self([self.0[0], self.0[1] | LADDER_BIT | along_z | low | high, self.0[2], 0])
    }

    fn field(self) -> Field {
        if self.0[3] & FACET != 0 {
            return Field::Facet;
        }
        let bits = self.0[1];
        if bits & SLOPED != 0 && self.0[3] & JOINED != 0 {
            Field::Joined { slope: self.0[3] & SLANT != 0 }
        } else if bits & SLOPED != 0 {
            let rise = |k| (bits >> (RISE_BITS * k as u32) & ((1 << RISE_BITS) - 1)) as u8;
            Field::Slope { rises: std::array::from_fn(rise) }
        } else if bits & LADDER_BIT != 0 {
            Field::Ladder { rungs_along: if bits & RUNGS_ALONG_Z_BIT != 0 { 2 } else { 0 } }
        } else {
            Field::Face { level: (bits & LEVEL_MASK) as usize }
        }
    }

    /// Whether the quad is an old voxel slope (a top or a riser; false for a slant's and for faceted-ground triangles).
    pub fn is_sloped(self) -> bool {
        matches!(self.field(), Field::Slope { .. }) && self.0[3] & SLANT == 0
    }

    /// Whether the quad is the slope or a cut side of a slant.
    pub fn is_slant(self) -> bool {
        matches!(self.field(), Field::Slope { .. }) && self.0[3] & SLANT != 0
    }

    /// Whether the quad is a cube's whole face.
    pub fn is_face(self) -> bool {
        matches!(self.field(), Field::Face { .. })
    }

    /// Whether the quad takes a finish as a whole face does: a cube's face or a slant's, or such faces joined, not a
    /// slope's of the ground, a ladder's or a triangle.
    pub fn is_built(self) -> bool {
        matches!(self.field(), Field::Face { .. } | Field::Joined { .. }) || self.is_slant()
    }

    /// Whether the quad is a faceted-ground triangle ([`FACET`] set in word 3).
    pub fn is_facet(self) -> bool {
        matches!(self.field(), Field::Facet)
    }

    /// Whether the quad is a ladder's face, which the client draws apart (`session::page_header`).
    pub fn is_ladder(self) -> bool {
        matches!(self.field(), Field::Ladder { .. })
    }

    /// The axis the rungs lie along, if the quad is a ladder's face.
    pub fn rungs_along(self) -> Option<usize> {
        match self.field() {
            Field::Ladder { rungs_along } => Some(rungs_along),
            Field::Face { .. } | Field::Slope { .. } | Field::Facet | Field::Joined { .. } => None,
        }
    }

    /// Corner 0's chunk-local position on the voxel lattice, a sloped top's at its voxel's floor,
    /// which its rise is counted from.
    pub fn origin(self) -> [usize; 3] {
        debug_assert!(!self.is_joined(), "a joined face's piece has corners of its own");
        let bits = self.0[0] as usize;
        let mut origin = [bits & 15, bits >> 4 & 15, bits >> 8 & 15];
        let (axis, positive) = (self.face() / 2, self.face() % 2 == 1);
        let panel = self.is_ladder() && axis != 1;
        let lifted = axis == 1 && matches!(self.field(), Field::Slope { .. });
        if positive != panel && !lifted {
            origin[axis] += self.size().0;
        }
        origin
    }

    /// The least voxel of the block that a whole face is of, chunk-local.
    pub fn voxel(self) -> [usize; 3] {
        debug_assert!(matches!(self.field(), Field::Face { .. }), "a whole face");
        let bits = self.0[0] as usize;
        [bits & 15, bits >> 4 & 15, bits >> 8 & 15]
    }

    pub fn face(self) -> usize {
        (self.0[1] >> FACE_SHIFT & 7) as usize
    }

    pub fn size(self) -> (usize, usize) {
        let edge = 1 << self.level();
        (edge, edge)
    }

    pub fn block(self) -> MorkBlockId {
        if self.is_facet() {
            ((self.0[0] >> 27) | ((self.0[2] >> 24 & 1) << 5)) as MorkBlockId
        } else {
            (self.0[0] >> BLOCK_SHIFT & BLOCK_MASK) as MorkBlockId
        }
    }

    /// Writes tone, dirt and optional per-corner slides onto an ordinary quad. Slides sit in `w1`
    /// where coarse faces and other quad kinds leave them untouched, so only fine ordinary quads
    /// carry them.
    pub fn with_finish(&mut self, tone: u8, dirt: u8, slides: Option<[[i8; 2]; 4]>) {
        debug_assert!(self.is_built(), "finish on a quad that takes none");
        debug_assert!(u32::from(tone) <= TONE_MASK, "tone out of range: {tone}");
        debug_assert!(u32::from(dirt) <= DIRT_MASK, "dirt out of range: {dirt}");
        let clear_w0 = (TONE_MASK << TONE_SHIFT) | (DIRT_MASK << DIRT_SHIFT);
        self.0[0] = (self.0[0] & !clear_w0) | u32::from(tone) << TONE_SHIFT | u32::from(dirt) << DIRT_SHIFT;
        if self.is_slant() || self.is_joined() {
            debug_assert!(slides.is_none(), "slides on a slant or a joined face, whose own bits stand there");
            return;
        }
        let clear_w1 = ((1u32 << 24) - 1) << SLIDE_SHIFT | SLID_BIT;
        self.0[1] &= !clear_w1;
        if let Some(slides) = slides {
            debug_assert_eq!(self.level(), 0, "slides on coarse quad");
            let mut packed = SLID_BIT;
            for (k, [du, dv]) in slides.into_iter().enumerate() {
                debug_assert!((-3..=3).contains(&du) && (-3..=3).contains(&dv), "slide out of range: [{du}, {dv}]");
                let code = (u32::from(du.cast_unsigned()) & 7) | (u32::from(dv.cast_unsigned()) & 7) << 3;
                packed |= code << (SLIDE_SHIFT + 6 * k as u32);
            }
            self.0[1] |= packed;
        }
    }

    /// Writes tone and dirt onto a cut built facet so adjoining wall faces keep their panel look
    /// where faceted ground trims them. Natural facets stay unfinished.
    pub fn with_facet_finish(&mut self, tone: u8, dirt: u8) {
        debug_assert!(self.is_facet() && self.facet_cut(), "facet finish requires a cut facet");
        debug_assert!(u32::from(tone) <= TONE_MASK, "tone out of range: {tone}");
        debug_assert!(u32::from(dirt) <= DIRT_MASK, "dirt out of range: {dirt}");
        let clear_w2 = (TONE_MASK << FACET_TONE_SHIFT) | (DIRT_MASK << FACET_DIRT_SHIFT);
        self.0[2] = (self.0[2] & !clear_w2) | u32::from(tone) << FACET_TONE_SHIFT | u32::from(dirt) << FACET_DIRT_SHIFT;
    }

    pub fn tone(self) -> u8 {
        if self.is_facet() {
            if self.facet_cut() { (self.0[2] >> FACET_TONE_SHIFT & TONE_MASK) as u8 } else { 0 }
        } else if self.is_sloped() || self.is_ladder() {
            0
        } else {
            (self.0[0] >> TONE_SHIFT & TONE_MASK) as u8
        }
    }

    pub fn dirt(self) -> u8 {
        if self.is_facet() {
            if self.facet_cut() { (self.0[2] >> FACET_DIRT_SHIFT & DIRT_MASK) as u8 } else { 0 }
        } else if self.is_sloped() || self.is_ladder() {
            0
        } else {
            (self.0[0] >> DIRT_SHIFT & DIRT_MASK) as u8
        }
    }

    pub fn is_slid(self) -> bool {
        matches!(self.field(), Field::Face { .. }) && self.0[1] & SLID_BIT != 0
    }

    pub fn slide(self, k: usize) -> [i8; 2] {
        debug_assert!(k < 4);
        if !self.is_slid() {
            return [0, 0];
        }
        let code = self.0[1] >> (SLIDE_SHIFT + 6 * k as u32);
        let signed3 = |bits: u32| (((bits & 7) as i8) << 5) >> 5;
        [signed3(code), signed3(code >> 3)]
    }

    /// The steps coarser than every voxel its mesh was made at (`Mesher::mesh_coarse`), 0 for every voxel.
    pub fn level(self) -> usize {
        match self.field() {
            Field::Face { level } => level,
            Field::Ladder { .. } | Field::Slope { .. } | Field::Facet | Field::Joined { .. } => 0,
        }
    }

    pub fn corner(self, k: usize) -> Corner {
        Corner { light: (self.0[2] >> (8 * k)) as u8, ao: (self.0[0] >> (AO_SHIFT + 2 * k as u32) & 3) as u8 }
    }
}

/// The ground as a mesh job holds it: the slots of the chunk and its neighbours. The slopes read
/// this and not the lit volume, which shows a chunk that is not held as air.
pub struct JobGround<'a> {
    centre: ChunkPos,
    /// Each neighbour's slot, by `light::neighbour`, the chunk's own included.
    slots: [Option<&'a [u8]>; NEIGHBOURS],
}

impl<'a> JobGround<'a> {
    pub fn new(centre: ChunkPos, slots: [Option<&'a [u8]>; NEIGHBOURS]) -> Self {
        Self { centre, slots }
    }
}

impl Ground for JobGround<'_> {
    fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        let chunk = at.chunk();
        let [dx, dy, dz] = [chunk.x - self.centre.x, chunk.y - self.centre.y, chunk.z - self.centre.z];
        if [dx, dy, dz].iter().any(|d| !(-1..=1).contains(d)) {
            return None;
        }
        self.slots[neighbour(dx, dy, dz)].map(|slot| chunk::voxel(slot, at.index()))
    }
}

/// What meshing keeps between chunks, made once so that meshing allocates nothing.
pub struct Mesher<S: Store = Heap> {
    /// A coarse mesh's cells: the chunk's own and those around them.
    cells: List<Cell, S>,
    /// The faces of faceted ground's far mesh that are to be joined.
    faces: facets::Faces<S>,
}

/// How many steps coarser than every voxel a chunk can be meshed, each doubling a cell's edge.
pub const COARSE_LEVELS: usize = 2;

/// The most cells a coarse mesh is made of: the finest coarse level's, and the ones around them.
const MAX_CELLS: usize = (EDGE / 2 + 2).pow(3);

impl Default for Mesher {
    fn default() -> Self {
        Self::new()
    }
}

/// The volume index step along each axis.
const STEP: [isize; 3] = [1, (SIDE * SIDE) as isize, SIDE as isize];

/// Whether the face of `voxel`'s cube towards `front` is seen: a ladder has none.
fn shows<S: Store>(volume: &LightVolume<S>, voxel: usize, front: usize) -> bool {
    let block = volume.id(voxel);
    block != AIR && volume.ladder(voxel).is_none() && !volume.opaque(front) && volume.id(front) != block
}

/// The axis a ladder's rungs lie along: across it, level.
fn rungs_axis(facing: Facing) -> usize {
    match facing.direction() {
        (2, _) => 0,
        _ => 2,
    }
}

/// The corners of a face seen from the open voxel `front`, the face's square spanning the volume
/// steps `du` and `dv`.
fn corners<S: Store>(volume: &LightVolume<S>, front: usize, (du, dv): (isize, isize)) -> [Corner; 4] {
    let at = |v: usize, step: isize| v.wrapping_add_signed(step);
    let corner = |(cu, cv): (isize, isize)| {
        let (side_u, side_v) = (at(front, cu * du), at(front, cv * dv));
        let diagonal = at(side_u, cv * dv);
        let (ou, ov, od) = (volume.opaque(side_u), volume.opaque(side_v), volume.opaque(diagonal));
        let ao = if ou && ov { 0 } else { 3 - u8::from(ou) - u8::from(ov) - u8::from(od) };
        // The diagonal is seen round an open side only.
        let seen = [(side_u, !ou), (side_v, !ov), (diagonal, !(od || ou && ov))];
        let light = seen
            .into_iter()
            .filter(|(_, open)| *open)
            .fold(volume.light(front), |light, (q, _)| brighter(light, volume.light(q)));
        Corner { light, ao }
    };
    [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(corner)
}

impl Mesher {
    pub fn new() -> Self {
        Self::made_in(&Heap).expect("the heap makes any buffer")
    }

    /// Whether the centre chunk of `volume`, laid, has any face to draw: most chunks of a view
    /// distance are all air or buried, and need no light. A slope inside the chunk lies over ground
    /// whose top it shows, so only one on the floor draws where no block does.
    pub fn has_faces<S: Store>(volume: &LightVolume<S>, slopes: &Slopes<S>) -> bool {
        slopes.on_floor()
            || (0..VOLUME).any(|i| {
                let (x, y, z) = local_xyz(i);
                let voxel = volume_index(CENTRE + x, CENTRE + y, CENTRE + z);
                // A ladder always draws its panel.
                volume.ladder(voxel).is_some()
                    || STEP.iter().any(|&step| {
                        shows(volume, voxel, voxel.wrapping_add_signed(step))
                            || shows(volume, voxel, voxel.wrapping_sub_signed(step))
                    })
            })
    }
    /// Whether the centre chunk of `volume` on faceted ground `ground` may emit any triangle or
    /// face (including sliver-only chunks whose sampled voxels are all air).
    ///
    /// Commit 0 stub: conservative check over mixed/marked cells and exposed faces; Line B2 may
    /// tighten it.
    pub fn has_faces_faceted<S: Store>(volume: &LightVolume<S>, ground: &ChunkGround) -> bool {
        let uniform_solid = ground.solid_cells() == u64::MAX;
        let uniform_open = ground.open_cells() == u64::MAX;
        if !(uniform_solid || uniform_open) {
            return true;
        }
        let any_mark =
            (0..crate::movement::facets::CELLS).any(|cell| ground.dug_mask(cell) != 0 || ground.whole_mask(cell) != 0);
        any_mark
            || (0..VOLUME).any(|i| {
                let (x, y, z) = local_xyz(i);
                let voxel = volume_index(CENTRE + x, CENTRE + y, CENTRE + z);
                volume.ladder(voxel).is_some()
                    || STEP.iter().any(|&step| {
                        shows(volume, voxel, voxel.wrapping_add_signed(step))
                            || shows(volume, voxel, voxel.wrapping_sub_signed(step))
                    })
            })
    }
}

impl<S: Store> Mesher<S> {
    pub fn made_in(store: &S) -> Result<Self, Full> {
        let blank = Cell { block: AIR, uniform: true, full: true, light: 0 };
        Ok(Self { cells: List::made_in(store, MAX_CELLS, blank)?, faces: facets::Faces::made_in(store)? })
    }

    /// Meshes the centre chunk of `volume`, lit, on faceted ground `ground` (with its six
    /// face-adjacent neighbours `adj` in `-x, +x, -y, +y, -z, +z` order) into `out`, which it
    /// clears first. Natural ground is drawn as the block it is of, a sliver as its owner's;
    /// `surface_at(sliver, held)` is asked only for a sliver that no block owns, or air, or none in a chunk held.
    ///
    /// `level` is `0` for every face on its own, or `1..=COARSE_LEVELS` for the same surface from
    /// afar, both levels alike: its whole faces and slopes joined, and without ladders and panels
    /// (`facets::joined`).
    pub fn mesh_faceted(
        &mut self,
        volume: &LightVolume<S>,
        ground: &ChunkGround,
        adj: [Option<&ChunkGround>; 6],
        surface_at: impl Fn(VoxelPos, &HeldSides<'_>) -> MorkBlockId,
        level: usize,
        out: &mut impl Gather<Quad>,
    ) {
        facets::mesh(self, volume, ground, adj, surface_at, (level > 0).then_some(&|_| false), out);
    }

    /// The same from afar, without the faces that `is_bared`, which something else is drawn in place of. It is asked
    /// before they are joined.
    pub fn mesh_faceted_afar(
        &mut self,
        volume: &LightVolume<S>,
        ground: &ChunkGround,
        adj: [Option<&ChunkGround>; 6],
        surface_at: impl Fn(VoxelPos, &HeldSides<'_>) -> MorkBlockId,
        is_bared: impl Fn(Quad) -> bool,
        out: &mut impl Gather<Quad>,
    ) {
        facets::mesh(self, volume, ground, adj, surface_at, Some(&is_bared), out);
    }

    /// Meshes the centre chunk of `volume`, lit, with its `slopes`, derived for that chunk, into
    /// `out`, which it clears first. A sloped top goes with the faces up and a riser with those of
    /// its own facing, which keeps a page's runs to few facings. Its ladders' faces come last, after
    /// every other quad, so that they page apart (`session::paged`).
    pub fn mesh(&mut self, volume: &LightVolume<S>, slopes: &Slopes<S>, out: &mut impl Gather<Quad>) {
        out.clear();
        for (axis, ua, va) in AXES {
            for positive in [false, true] {
                for layer in 0..EDGE {
                    Self::slice(volume, slopes, (axis, ua, va), positive, layer, out);
                }
            }
        }
        Self::ladders(volume, out);
    }

    /// The centre chunk's ladders. Each draws a panel where the face of the wall it faces would be,
    /// seen from the ladder's own voxel, so that it is lit and shaded as that face is. A run's top,
    /// the voxel with no ladder of its facing above it, also draws its top face, which shows where it
    /// bears a walker. Each face asks its own voxel's row for ladders to join, so columns of unlike
    /// heights join where both stand.
    fn ladders(volume: &LightVolume<S>, out: &mut impl Gather<Quad>) {
        for i in 0..VOLUME {
            let (x, y, z) = local_xyz(i);
            let voxel = volume_index(CENTRE + x, CENTRE + y, CENTRE + z);
            let Some(facing) = volume.ladder(voxel) else {
                continue;
            };
            let block = volume.id(voxel);
            let (axis, toward_wall) = facing.direction();
            let (_, ua, va) = AXES[axis];
            let face = 2 * axis + usize::from(!toward_wall);
            let lit = corners(volume, voxel, (STEP[ua], STEP[va]));
            let across = STEP[rungs_axis(facing)];
            let joined = [-across, across].map(|step| volume.ladder(voxel.wrapping_add_signed(step)) == Some(facing));
            out.push(Quad::new(Grid::FINE, [x, y, z], face, block, lit).of_ladder(facing, joined));
            let above = voxel.wrapping_add_signed(STEP[1]);
            if volume.ladder(above) != Some(facing) && !volume.opaque(above) {
                let (axis, ua, va) = AXES[1];
                let lit = corners(volume, above, (STEP[ua], STEP[va]));
                out.push(Quad::new(Grid::FINE, [x, y, z], 2 * axis + 1, block, lit).of_ladder(facing, joined));
            }
        }
    }

    fn slice(
        volume: &LightVolume<S>,
        slopes: &Slopes<S>,
        (axis, ua, va): (usize, usize, usize),
        positive: bool,
        layer: usize,
        out: &mut impl Gather<Quad>,
    ) {
        let face = 2 * axis + usize::from(positive);
        let normal = if positive { STEP[axis] } else { -STEP[axis] };
        // Asked once, so that a chunk with no slope pays nothing a face.
        let any_slope = slopes.any();
        for v in 0..EDGE {
            for u in 0..EDGE {
                let mut c = [CENTRE; 3];
                c[axis] += layer;
                c[ua] += u;
                c[va] += v;
                let voxel = volume_index(c[0], c[1], c[2]);
                let front = voxel.wrapping_add_signed(normal);
                let at = || Grid::FINE.cell_low(axis, layer, (ua, u), (va, v));
                if !shows(volume, voxel, front) {
                    if any_slope {
                        slopes.draw(volume, at(), voxel, face, out);
                    }
                    continue;
                }
                if any_slope && slopes.hides(at(), face) {
                    continue;
                }
                let lit = corners(volume, front, (STEP[ua], STEP[va]));
                out.push(Quad::new(Grid::FINE, at(), face, volume.id(voxel), lit));
            }
        }
    }

    /// Meshes the centre chunk of `volume`, lit, into `out`, which it clears first, `level` steps
    /// coarser than every voxel: for terrain too far off for its voxels to be told apart, at a
    /// fraction of the quads.
    ///
    /// A cell that holds any block but a ladder is drawn whole, so what is drawn holds every voxel
    /// that is there save ladders, which are too thin to tell apart this far off. A face towards another chunk is left out only where that chunk's voxels against it
    /// hide all of it, whatever that chunk is meshed as. Together they leave no gap between two
    /// chunks meshed at any two levels: where one shows a face, the other is drawn at least as far.
    ///
    /// A face is as bright as the brightest open voxel in front of it or reached from that face
    /// into its cell without crossing an opaque block, so a solid roof or wall inside a cell hides
    /// the light behind it while every exposed face the cell stands for stays at least as bright
    /// as the sim.
    pub fn mesh_coarse(&mut self, volume: &LightVolume<S>, level: usize, out: &mut impl Gather<Quad>) {
        assert!((1..=COARSE_LEVELS).contains(&level), "level {level} is not a coarse one");
        out.clear();
        let grid = Grid::coarse(level);
        self.cells.clear();
        let around = grid.cells + 2;
        // Along an axis: the chunk's own cells, between the one layer of voxels that the chunks
        // before and after it lay against it, which is all of them that a face of this chunk meets.
        let span = |cell: usize| match cell {
            0 => CENTRE - 1..CENTRE,
            last if last == around - 1 => CENTRE + EDGE..CENTRE + EDGE + 1,
            own => CENTRE + (own - 1) * grid.edge..CENTRE + own * grid.edge,
        };
        for (y, z, x) in (0..around).flat_map(|y| (0..around).flat_map(move |z| (0..around).map(move |x| (y, z, x)))) {
            self.cells.push(Cell::of(volume, [span(x), span(y), span(z)]));
        }
        for (axis, ua, va) in AXES {
            for positive in [false, true] {
                for layer in 0..grid.cells {
                    self.coarse_slice(volume, grid, (axis, ua, va), positive, layer, out);
                }
            }
        }
    }

    fn coarse_slice(
        &mut self,
        volume: &LightVolume<S>,
        grid: Grid,
        (axis, ua, va): (usize, usize, usize),
        positive: bool,
        layer: usize,
        out: &mut impl Gather<Quad>,
    ) {
        let face = 2 * axis + usize::from(positive);
        let around = grid.cells + 2;
        let step = [1, around * around, around].map(usize::cast_signed);
        let normal = if positive { step[axis] } else { -step[axis] };
        let (du, dv) = (step[ua], step[va]);
        // The cell in front of the chunk's first or last layer is another chunk's.
        let front_is_outside = layer == if positive { grid.cells - 1 } else { 0 };
        for v in 0..grid.cells {
            for u in 0..grid.cells {
                let mut c = [1; 3];
                c[axis] += layer;
                c[ua] += u;
                c[va] += v;
                let own_at = c[0] + around * (c[2] + around * c[1]);
                let front_at = own_at.wrapping_add_signed(normal);
                let (own, front) = (self.cells[own_at], self.cells[front_at]);
                let hidden = if front_is_outside { front.hides(own.block) } else { front.block != AIR };
                if own.block == AIR || hidden {
                    continue;
                }
                let mut lit = front.light;
                if !own.full && brighter(own.light, lit) != lit {
                    let cell = [c[0] - 1, c[1] - 1, c[2] - 1];
                    lit = brighter(lit, face_light(volume, grid, cell, (axis, ua, va), positive));
                }
                let corner = |(cu, cv): (isize, isize)| {
                    let side_u = self.cells[front_at.wrapping_add_signed(cu * du)];
                    let side_v = self.cells[front_at.wrapping_add_signed(cv * dv)];
                    let diagonal = self.cells[front_at.wrapping_add_signed(cu * du + cv * dv)];
                    let (ou, ov, od) = (side_u.block != AIR, side_v.block != AIR, diagonal.block != AIR);
                    let ao = if ou && ov { 0 } else { 3 - u8::from(ou) - u8::from(ov) - u8::from(od) };
                    let seen = [(side_u, !ou), (side_v, !ov), (diagonal, !(od || ou && ov))];
                    let light =
                        seen.into_iter().filter(|(_, open)| *open).fold(lit, |light, (q, _)| brighter(light, q.light));
                    Corner { light, ao }
                };
                let corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(corner);
                let at = grid.cell_low(axis, layer, (ua, u), (va, v));
                out.push(Quad::new(grid, at, face, own.block, corners));
            }
        }
    }
}

/// The brighter of two lights, sky and block light each on its own.
fn brighter(a: u8, b: u8) -> u8 {
    (a & 0x0f).max(b & 0x0f) | (a & 0xf0).max(b & 0xf0)
}

/// The brightest light among the open voxels of the centre chunk's coarse cell `cell` reached from
/// its face along `(axis, positive)` without crossing an opaque voxel: stops at the first opaque
/// block in each column so a solid roof or wall inside the cell hides the light behind it.
fn face_light<S: Store>(
    volume: &LightVolume<S>,
    grid: Grid,
    cell: [usize; 3],
    (axis, ua, va): (usize, usize, usize),
    positive: bool,
) -> u8 {
    let base = cell.map(|i| CENTRE + i * grid.edge);
    let mut light = 0;
    for dv in 0..grid.edge {
        for du in 0..grid.edge {
            let mut at = base;
            at[ua] += du;
            at[va] += dv;
            for depth in 0..grid.edge {
                at[axis] = base[axis] + if positive { grid.edge - 1 - depth } else { depth };
                let voxel = volume_index(at[0], at[1], at[2]);
                if volume.opaque(voxel) {
                    break;
                }
                light = brighter(light, volume.light(voxel));
            }
        }
    }
    light
}

/// What a chunk is meshed on: its voxels, or cells of several.
#[derive(Clone, Copy)]
struct Grid {
    /// A cell's edge, in voxels.
    edge: usize,
    /// How many cells lie along the chunk's edge.
    cells: usize,
}

impl Grid {
    const FINE: Self = Self { edge: 1, cells: EDGE };

    const fn coarse(level: usize) -> Self {
        Self { edge: 1 << level, cells: EDGE >> level }
    }

    /// The low voxel of the cell at `layer` along `axis` and at `u` and `v` along the two axes a
    /// face across it spans.
    fn cell_low(self, axis: usize, layer: usize, (ua, u): (usize, usize), (va, v): (usize, usize)) -> [usize; 3] {
        let mut low = [0; 3];
        low[axis] = layer * self.edge;
        low[ua] = u * self.edge;
        low[va] = v * self.edge;
        low
    }
}

/// A cell of a coarse mesh: a cube of voxels drawn as one block.
#[derive(Clone, Copy)]
struct Cell {
    /// The block the cell is drawn as: its topmost opaque one, which is what is seen of far ground
    /// from above, else its topmost one; `AIR` when it holds none. A ladder counts as air: a panel
    /// too far off to tell is no wall to draw, and as it is never opaque no cover is lost.
    block: MorkBlockId,
    /// Every voxel of the cell is that block.
    uniform: bool,
    /// Every voxel of the cell is opaque.
    full: bool,
    /// The brightest light among the voxels of the cell that light passes.
    light: u8,
}

impl Cell {
    /// The cell of the volume's voxels within `spans`, along x, y and z.
    fn of<S: Store>(volume: &LightVolume<S>, [xs, ys, zs]: [Range<usize>; 3]) -> Self {
        let first = volume.id(volume_index(xs.start, ys.start, zs.start));
        let mut cell = Self { block: AIR, uniform: true, full: true, light: 0 };
        let mut topmost_opaque = None;
        let mut topmost = None;
        for (y, z, x) in ys.rev().flat_map(|y| {
            zs.clone().flat_map({
                let xs = &xs;
                move |z| xs.clone().map(move |x| (y, z, x))
            })
        }) {
            let voxel = volume_index(x, y, z);
            let block = if volume.ladder(voxel).is_some() { AIR } else { volume.id(voxel) };
            let opaque = volume.opaque(voxel);
            cell.uniform &= block == first;
            cell.full &= opaque;
            if !opaque {
                cell.light = brighter(cell.light, volume.light(voxel));
            }
            if block != AIR {
                topmost = topmost.or(Some(block));
                topmost_opaque = topmost_opaque.or(opaque.then_some(block));
            }
        }
        cell.block = topmost_opaque.or(topmost).unwrap_or(AIR);
        cell
    }

    /// Whether the cell, voxels of another chunk, hides all of a face of `block` laid against it:
    /// those voxels are what that chunk draws, or less than it draws.
    fn hides(self, block: MorkBlockId) -> bool {
        self.full || self.uniform && self.block == block
    }
}

#[cfg(test)]
mod tests;
