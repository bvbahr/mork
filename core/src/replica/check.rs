//! The never-darker check on the GPU (D-YFHP4XFISQ2KNXGW, D-DN5S2O3ILYK6OQWP,
//! D-3X5JCTHQJTKKMLS6): a check run's picture, read back pixel by pixel as the light each pixel's
//! colour is built from, the point it shows, and on an actor the drawn row and bone, judged
//! against the sim's light found afresh from the replica, never from what the picture drew. Each
//! chunk's neighbourhood, carried light's grid and flashlight's opacity box are rebuilt afresh;
//! under a flashlight an actor's pixel is held where the walk to its part's middle is clear, and
//! published limb-shade records are checked apart. In front of a slant a pixel is also held to be no
//! brighter than the light that reaches it. Only a settled frame is judged, so the replica
//! is what it drew.

// Voxel coordinates of points a view distance from the eye are a few thousand, and a grid's side a
// few dozen: every cast between them, floats and indices is exact, and an index is checked
// non-negative before it is cast.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]

use crate::actors::arena::{Arena, Full};
use crate::actors::position::{MAX_MOVE_METRES, MorkPosition};
use crate::movement::facets::{ChunkGround, Mark};
use crate::session::{BLOCK_ALIGNMENT, LIGHT_SLOTS, NO_SLOT, OPEN_TOPS};
use crate::world::block::Facing;
use crate::world::chunk;
use crate::world::cone::{BEAM_BOX_CHUNKS, BEAM_BOX_WORDS, Beam, BeamChunk, OpacityBox, OpacityBoxWriter, proof_from};
use crate::world::coords::{EDGE, VOXELS_PER_METRE};
use crate::world::light::{
    self, ActorBox, CARRIED_GRID_SIDE, CARRIED_GRID_VOXELS, ColumnTops, Light, LightVolume, MAX_LIGHT, SkyLevels,
    Store, carried_corner, grid_index, perceived, perceived_with,
};
use crate::world::mesh::{face_seen, slant_light, slope_seen};
use crate::world::shape::SolidShape;
use crate::world::{ChunkPos, VoxelPos};

use super::{NO_ENTRY, Replica};

/// How far apart, in voxels along the axes together, two neighbouring pixels of ground may be and still show one surface:
/// farther apart, the one behind is past an edge of the shape.
const ONE_SURFACE: f64 = 1.0;

/// The step in the light of natural ground from which on it is an edge in the picture, in levels. Beside a lamp on a slope
/// the sound picture has steps of up to 0.47, and one with a jagged edge 1.55 and more.
pub const EDGE_LEVELS: f32 = 0.75;

/// How far below the sim's level a pixel may be drawn and pass: float noise between the shader's
/// level and the sim's whole one, as the spike's check allowed.
pub const LEVEL_TOLERANCE: f32 = 0.02;

/// How near a voxel's side, in voxels, a point is too near to say which voxel it shows; and how near
/// a side's plane the eye is to see that side edge-on.
pub const EDGE_MARGIN: f64 = 0.01;

/// What an actor's fragment stage marks its pixel with, a surface inside a
/// voxel: unlike terrain's faces it is not nudged off a voxel's side, so the check judges it at its
/// own point, and under a flashlight where the walk to its part's middle is clear
/// (D-3X5JCTHQJTKKMLS6).
pub const ACTOR_SAMPLE: u32 = 2;

/// What terrain's fragment stage marks its pixel with where the face is meshed coarse: a coarse
/// face is lit by its front cell and by the open voxels of its own cell reached from the face
/// without crossing an opaque block, so it is judged against the brighter open voxel adjoining it.
pub const COARSE_SAMPLE: u32 = 4;

/// What terrain's fragment stage marks its pixel with where it is of a slope inside its
/// voxel: the point it shows is lit as it is, from the voxel it lies in, so it is judged there.
pub const SLOPE_SAMPLE: u32 = 6;

/// What terrain's fragment stage marks its pixel with where it is of a slant's slope that rises toward +z, two
/// more for each quarter turn: the quad says which way its slant rises, so the check never takes another for it.
pub const SLANT_SAMPLE: u32 = 8;

/// What the fragment stage of plants, trees and rocks, marks its pixel with: a surface inside a voxel, lit where it is
/// and walked to by a beam as it is. It has no row or bone, and it is drawn past the held chunks too, so where nothing is
/// held it is judged by what is known without them (`judge_unheld`).
pub const PLANT_SAMPLE: u32 = 16;

/// How many chunks past the view distance, on the ground and from the eye's chunk, a plant's pixel may lie: plants are
/// drawn for each column up to one past it (`client/src/plants_scene.c`), and a crown hangs over the next.
const PLANT_REACH: i32 = 2;

/// What terrain's fragment stage marks its pixel with where it is of a building's trim, which hangs on its
/// blocks and is most of it in a slant's own voxel, over the slope.
pub const TRIM_SAMPLE: u32 = 18;

/// The steps from 0 to 1 that a trim pixel tells its triangle's normal in (`MorkLightSample`).
pub const TRIM_FACING: u32 = 1 << 15;

/// What terrain's fragment stage adds to what it says of natural ground where that leans out: as many as there are blocks.
pub const GROUND_LEANS: u32 = 64;

/// How near a voxel's side, in voxels, rounding leaves in question which voxel a slope's point is in.
const SLOPE_MARGIN: f64 = 1.0 / 1024.0;

/// What a pixel shows, as its mark says (`MorkLightSample::surface`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Surface {
    /// A fine face of terrain, lit from the voxel in front of it.
    Fine,
    /// A face of terrain meshed coarse, lit by its front cell and the open voxels of its own cell
    /// reached from the face without crossing an opaque block.
    Coarse,
    /// A surface inside an actor's voxel.
    Actor,
    /// A surface of terrain inside an open voxel, as a slope off the voxel lattice is.
    Slope,
    /// The slope of a slant that rises the way given, inside the slant's own voxel, which is shut.
    Slant(Facing),
    /// A surface of a plant inside a voxel.
    Plant,
    /// A piece of trim, in an open voxel or in a slant's, which is shut.
    Trim,
}

/// One pixel of a check run's picture: the brightest channel of the light its colour is built
/// from, before the shading by facing, linear, under the frame's light curve; the point it shows, in metres from the
/// eye; when it shows an actor's surface, the drawn row and bone it came from, and when it shows trim, in their place,
/// the unit normal of its triangle, x and z each from -1 in steps of 1 / `TRIM_FACING`, z's twice over and one more where y
/// is negative; and the mark of what it shows: 0 for a
/// fine face, `ACTOR_SAMPLE`, `COARSE_SAMPLE`, `SLOPE_SAMPLE`, `SLANT_SAMPLE` and 2 more for each quarter turn,
/// `PLANT_SAMPLE` or `TRIM_SAMPLE`. The mark is a word of its own: added to the brightness it would cost a dim one its last digits,
/// which a steep light curve has nothing but.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkLightSample {
    pub brightness: f32,
    pub seen: [f32; 3],
    pub actor_row: u32,
    pub actor_bone: u32,
    pub surface: u32,
    /// Where the pixel shows natural ground, its block and one, and `GROUND_LEANS` more where it leans out, otherwise 0.
    pub ground: u32,
    /// The pixel's place in the picture, row by row; a picture's samples are in this order.
    pub place: u32,
}

impl Surface {
    /// What the mark `mark` says; none for one no stage writes.
    fn of(mark: u32) -> Option<Self> {
        match mark {
            0 => Some(Self::Fine),
            ACTOR_SAMPLE => Some(Self::Actor),
            COARSE_SAMPLE => Some(Self::Coarse),
            SLOPE_SAMPLE => Some(Self::Slope),
            PLANT_SAMPLE => Some(Self::Plant),
            TRIM_SAMPLE => Some(Self::Trim),
            _ => {
                let turns = mark.checked_sub(SLANT_SAMPLE).filter(|over| over % 2 == 0)? / 2;
                u8::try_from(turns).ok().and_then(Facing::of_turns).map(Self::Slant)
            }
        }
    }
}

impl MorkLightSample {
    /// What the pixel shows. A frame with a mark that says nothing is refused before this is asked (`within_view`).
    fn shows(&self) -> Surface {
        Surface::of(self.surface).expect("a mark a stage writes")
    }

    /// The unit normal of the triangle of trim it shows; none if its words tell none.
    fn trim_normal(&self) -> Option<[f64; 3]> {
        let of = |steps: u32| f64::from(steps) / f64::from(TRIM_FACING) - 1.0;
        let (x, z) = (of(self.actor_row), of(self.actor_bone / 2));
        let left = 1.0 - x * x - z * z;
        // Rounded, a level one may come out a step or two long.
        let is_unit = left > -4.0 / f64::from(TRIM_FACING);
        is_unit.then(|| [x, if self.actor_bone.is_multiple_of(2) { 1.0 } else { -1.0 } * left.max(0.0).sqrt(), z])
    }

    /// Whether the pixel shows an actor's surface.
    fn is_actor(&self) -> bool {
        self.shows() == Surface::Actor
    }

    /// Whether the pixel shows a voxel's side, lit from a voxel beside it, rather than a surface
    /// inside a voxel, lit where it is.
    fn on_side(&self) -> bool {
        matches!(self.shows(), Surface::Fine | Surface::Coarse)
    }
}

/// The frame a check run's picture was drawn from: where the eye was, the view's
/// `settle_epoch` and `clock_tick`, and how many pixels a row of the picture has, 0 for samples that make no picture, whose
/// places say nothing.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkLightFrame {
    pub eye: MorkPosition,
    pub settle_epoch: u64,
    pub clock_tick: u64,
    pub width: u32,
}

/// What the check found. Unless `settled`, the frame was not judged and the rest is 0 but
/// `unheld_carrier`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkLightCheck {
    pub settled: u8,
    /// 1 when a carrier's or a beam's box was not all held, so its light could not be found afresh
    /// and the settled frame was not judged.
    pub unheld_carrier: u8,
    /// Pixels judged, and of those, ones the sim lights, ones a carried light lights brighter than
    /// the sky and the blocks do, ones a beam lights brighter than all of those, and ones of actors'
    /// surfaces.
    pub judged: u32,
    pub lit: u32,
    pub carried: u32,
    pub beamed: u32,
    pub actors: u32,
    /// Of the judged, the pixels on a face meshed coarse, and of those the ones a beam lights
    /// brighter than the rest.
    pub coarse: u32,
    pub coarse_beamed: u32,
    /// Of the judged, the pixels of plants, of those the ones a beam lights brighter than the rest, and the ones past the
    /// view distance where nothing is held, judged by the open sky, the carried lights and the beams.
    pub plants: u32,
    pub plants_beamed: u32,
    pub plants_unheld: u32,
    /// Pixels of plants in a chunk within the view distance that the server refused as far from the client's player,
    /// judged as those are.
    pub plants_refused: u32,
    /// Pixels not judged, by why: too near a voxel's edge to say which voxel they show, on a side or a slope whose plane
    /// goes through the eye, and showing no voxel that light can be in.
    pub skipped: u32,
    pub skipped_by_edge: u32,
    pub skipped_edge_on: u32,
    pub skipped_shut: u32,
    /// Pixels in a chunk the client does not hold, but for those in `plants_unheld` and
    /// `plants_refused`.
    pub outside: u32,
    /// Pixels drawn as the slope of a slant where no slant lies so, and the voxel of the first. A settled frame rightly
    /// draws none: its meshes are of the blocks held, and a coarse one draws cells, never a slope.
    pub no_slant: u32,
    pub no_slant_voxel: [i32; 3],
    /// Pixels drawn as a fine face that has a cube right before it, and the cube of the first. A settled frame rightly
    /// draws none: a cube covers the whole of each side.
    pub buried: u32,
    pub buried_voxel: [i32; 3],
    /// Pixels drawn darker than the sim by more than `LEVEL_TOLERANCE`, each counted for what it shows too, terrain,
    /// an actor's surface, a plant or trim, and of the plants' the ones a beam lights brighter than the rest.
    pub darker: u32,
    pub darker_terrain: u32,
    pub darker_actors: u32,
    pub darker_plants: u32,
    pub darker_plants_beamed: u32,
    pub darker_trims: u32,
    /// Published limb-shade bits found 0 where a fresh walk to the bone's middle is clear.
    pub bad_records: u32,
    /// The most levels a pixel was drawn below the sim, and the voxel it showed.
    pub worst: f32,
    pub worst_voxel: [i32; 3],
    /// Pixels judged for too much light as well, those of a slant's slope and of a fine face that looks into a slant's
    /// open half, and of those the ones drawn brighter than any light that reaches them by more than `LEVEL_TOLERANCE`.
    pub bounded: u32,
    pub brighter: u32,
    /// Of the bounded, those on a slope, and of these the ones a carried light lights brighter than the sky and the
    /// blocks do.
    pub slopes: u32,
    pub slopes_carried: u32,
    /// Pixels of a fine face over natural ground that shuts the voxel before it, judged by the voxel over that, and of
    /// those the ones a carried light lights brighter than the sky and the blocks do.
    pub strips: u32,
    pub strips_carried: u32,
    /// Pixels of natural ground that leans out, and of those the ones a carried light lights brighter than the sky and the
    /// blocks do.
    pub leans: u32,
    pub leans_carried: u32,
    /// And those on trim.
    pub trims: u32,
    /// The most levels a pixel was drawn above that, and the voxel it showed.
    pub most_over: f32,
    pub over_voxel: [i32; 3],
    /// Pairs of neighbouring pixels of one surface of natural ground, of one block, that neither a carried light nor a beam
    /// may be drawn on, and of those the ones between which the light steps by `EDGE_LEVELS` or more past the level a
    /// voxel that light loses on its way: an edge in the light where the ground has none. Ground a carried light is
    /// blended into is left out, so a run without edges is no proof of a lamp in the hand:
    /// `mesh/tests/faceted/hand_light.rs` holds that.
    pub ground_pairs: u32,
    pub edges: u32,
    /// The most levels past that the light steps by between two of them, and the voxel of the first of the two.
    pub most_step: f32,
    pub step_voxel: [i32; 3],
}

/// A sample's place in the check's order: by chunk, so that each neighbourhood is flooded once.
#[derive(Clone, Copy, Debug, Default)]
struct Order {
    chunk: [i32; 3],
    index: u32,
}

/// A frame the check cannot judge: a sample that is no pixel of a picture the core can read, or
/// more of them than the check was made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadSamples;

/// What the check keeps, laid in the process block when the core is started for checks
/// (D-PSG42SGCEEZ762OS), for at most `pixels` samples a frame.
pub struct LightCheck<'a> {
    /// The samples' order, the first of them a frame's.
    order: &'a mut [Order],
    volume: LightVolume<Arena<'a>>,
    actor_box: ActorBox<Arena<'a>>,
    /// The carried lights' levels, voxel by voxel as the flood gives them and not as the client is
    /// given them, flooded afresh, and their grids' lowest corners, the first `carriers` of them a
    /// frame's.
    grids: &'a mut [u8],
    corners: &'a mut [VoxelPos],
    carriers: usize,
    /// One beam's box, built afresh from the chunks held, and the levels the beams give each sample,
    /// by sample, of the frame's.
    box_words: &'a mut [u32],
    beamed: &'a mut [BeamLevels],
}

/// The level the beams give a point on a voxel's side when walked to from in front of the side, which
/// is the eye's, and from behind it; where it is on no side, both are the level at the point itself, or on a slant's slope
/// and on trim where the shader walks to, a hair off it. Then the most they may be drawn at there, unrounded and faded out
/// past the cone's angle, where the check asks it: in front of a slant, on its slope and on trim.
type BeamLevels = [u8; 3];

impl<'a> LightCheck<'a> {
    pub fn in_arena(arena: &Arena<'a>, pixels: u32) -> Result<Self, Full> {
        let Oracle { volume, actor_box, grids, corners, box_words } = Oracle::in_arena(arena)?;
        let order = arena.slice(pixels as usize, Order::default())?;
        let beamed = arena.slice(pixels as usize, [0; 3])?;
        Ok(Self { order, volume, actor_box, grids, corners, carriers: 0, box_words, beamed })
    }

    /// The bytes it takes of a block, at the block alignment: the oracle's, measured, and what grows
    /// with the picture laid past them, counted rather than measured.
    pub fn bytes(pixels: u32) -> usize {
        let oracle = Arena::measure(|arena| Oracle::in_arena(arena).map(drop)).expect("the heap makes any buffer");
        let pixels = pixels as usize;
        oracle
            + (pixels * size_of::<Order>()).next_multiple_of(BLOCK_ALIGNMENT)
            + (pixels * size_of::<BeamLevels>()).next_multiple_of(BLOCK_ALIGNMENT)
    }

    /// The carried level at `v`: the brightest of the grids there.
    fn carried(&self, v: VoxelPos) -> u8 {
        (0..self.carriers).fold(0, |most, carrier| most.max(self.carried_by(carrier, v)))
    }

    /// The level the light of `carrier` alone has at `v`.
    fn carried_by(&self, carrier: usize, v: VoxelPos) -> u8 {
        let corner = self.corners[carrier];
        let at = [v.x - corner.x, v.y - corner.y, v.z - corner.z];
        if !at.iter().all(|d| (0..CARRIED_GRID_SIDE as i32).contains(d)) {
            return 0;
        }
        let [x, y, z] = at.map(|d| d as usize);
        self.grids[carrier * CARRIED_GRID_VOXELS..][grid_index(x, y, z)]
    }

    /// The levels of `carrier`'s light a fine face across `axis` from `front` is blended from: at `front` and round it,
    /// in the layer before the face.
    fn carried_before(&self, carrier: usize, front: VoxelPos, axis: usize) -> Nine {
        std::array::from_fn(|v| {
            std::array::from_fn(|u| {
                let mut at = [front.x, front.y, front.z];
                at[(axis + 1) % 3] += u as i32 - 1;
                at[(axis + 2) % 3] += v as i32 - 1;
                self.carried_by(carrier, VoxelPos::new(at[0], at[1], at[2]))
            })
        })
    }

    /// The least a fine face across `axis` from `front` may be drawn at by carried light: each of its corners has the
    /// brightest of the four voxels that meet there. The shader blends each light's corners by themselves and draws the
    /// brightest blend, so the least is the brightest of the lights' own.
    fn least_carried(&self, front: VoxelPos, axis: usize) -> u8 {
        let least = |carrier: usize| {
            let nine = self.carried_before(carrier, front, axis);
            let corner =
                |u: usize, v: usize| nine[v][u].max(nine[v][u + 1]).max(nine[v + 1][u]).max(nine[v + 1][u + 1]);
            corner(0, 0).min(corner(1, 0)).min(corner(0, 1)).min(corner(1, 1))
        };
        (0..self.carriers).map(least).max().unwrap_or(0)
    }

    /// The least a fine face across `axis` from the slant at `front` may be drawn at, whose light that is, and whether a
    /// carried light or a beam at `beam` is the brightest there (`judge`'s `lit`). The slant's voxel holds no light of its
    /// own: the face has that over the slant and before it, and none where both are shut. Its carried light is blended from
    /// the voxels around, of which only those that light its darkest corner are sure.
    fn least_before_slant(
        &self,
        front: VoxelPos,
        axis: usize,
        beam: u8,
        sky: SkyLevels,
    ) -> Option<(u8, VoxelPos, bool, bool)> {
        let v = self.volume.index_of(front)?;
        let own = slant_light(&self.volume, v).map_or(0, |light| perceived(light, sky));
        let carried = self.least_carried(front, axis);
        let level = own.max(carried);
        Some((level.max(beam), front, carried > own, beam > level))
    }

    /// The most a fine face across `axis` from `front` may be drawn at by carried light.
    fn most_carried(&self, front: VoxelPos, axis: usize) -> u8 {
        let most = |carrier: usize| self.carried_before(carrier, front, axis).into_iter().flatten().max();
        (0..self.carriers).filter_map(most).max().unwrap_or(0)
    }
}

/// A square's nine voxels, three along each side of it.
type Nine = [[u8; 3]; 3];

/// The pieces of a `LightCheck` that do not grow with the picture, laid first.
struct Oracle<'a> {
    volume: LightVolume<Arena<'a>>,
    actor_box: ActorBox<Arena<'a>>,
    grids: &'a mut [u8],
    corners: &'a mut [VoxelPos],
    box_words: &'a mut [u32],
}

impl<'a> Oracle<'a> {
    fn in_arena(arena: &Arena<'a>) -> Result<Self, Full> {
        Ok(Self {
            volume: LightVolume::made_in(arena)?,
            actor_box: ActorBox::made_in(arena)?,
            grids: arena.slice(LIGHT_SLOTS as usize * CARRIED_GRID_VOXELS, 0)?,
            corners: arena.slice(LIGHT_SLOTS as usize, VoxelPos::new(0, 0, 0))?,
            box_words: arena.slice(BEAM_BOX_WORDS, 0)?,
        })
    }
}

/// The point a sample shows, in world voxels.
fn voxel_point(eye: &MorkPosition, seen: [f32; 3]) -> [f64; 3] {
    let per_metre = f64::from(VOXELS_PER_METRE);
    std::array::from_fn(|axis| {
        f64::from(eye.chunk[axis]) * EDGE as f64 + (f64::from(eye.offset[axis]) + f64::from(seen[axis])) * per_metre
    })
}

/// How far the shader nudges a point along its side's normal before it walks to it, in voxels
/// (`client/src/beams.h`).
const SIDE_NUDGE: f64 = 1.0 / 256.0;

/// How far over a point of natural ground a stage looks for the layer it is in, in voxels.
const GROUND_NUDGE: f64 = 1.0 / 256.0;

/// Which side of a voxel's plane the shader walks to a point on it from.
#[derive(Clone, Copy)]
enum Side {
    /// The open voxel in front of it, the eye's.
    Front,
    /// The voxel behind it.
    Behind,
}

/// `sample`'s point with each axis it is on a voxel's side along (within `EDGE_MARGIN`) moved to that
/// side's plane and a `SIDE_NUDGE` into `side`: terrain's side is drawn lit by the beam as seen from
/// the voxel in front of it (and, a coarse side, from behind it too), where a surface inside a voxel
/// is walked to as it is.
fn nudged_into(eye: &MorkPosition, sample: &MorkLightSample, side: Side) -> [f32; 3] {
    let seen = sample.seen;
    if !sample.on_side() {
        return seen;
    }
    let point = voxel_point(eye, seen);
    let per_metre = f64::from(VOXELS_PER_METRE);
    let toward_eye = match side {
        Side::Front => -1.0,
        Side::Behind => 1.0,
    };
    std::array::from_fn(|axis| {
        let plane = point[axis].round();
        if (point[axis] - plane).abs() >= EDGE_MARGIN {
            return seen[axis];
        }
        let nudged = plane + toward_eye * SIDE_NUDGE * f64::from(seen[axis]).signum();
        #[allow(clippy::cast_possible_truncation)] // a few metres from the eye
        let moved = (f64::from(seen[axis]) + (nudged - point[axis]) / per_metre) as f32;
        moved
    })
}

/// The voxels a slope's point may lie in, as near as rounding tells (`SLOPE_MARGIN`); one may come more than once.
fn slope_voxels(point: [f64; 3]) -> impl Iterator<Item = VoxelPos> {
    let low = point.map(|at| (at - SLOPE_MARGIN).floor() as i32);
    let high = point.map(|at| (at + SLOPE_MARGIN).floor() as i32);
    (0..8).map(move |which| {
        let [x, y, z] = std::array::from_fn(|axis| if which >> axis & 1 == 0 { low[axis] } else { high[axis] });
        VoxelPos::new(x, y, z)
    })
}

/// Whether `point` is on the slope of the slant in `voxel` that rises toward `uphill`, as near as rounding tells.
fn on_slant(point: [f64; 3], voxel: VoxelPos, uphill: Facing) -> bool {
    let (axis, positive) = uphill.direction();
    let far = point[axis] - f64::from([voxel.x, voxel.y, voxel.z][axis]);
    let far = if positive { far } else { 1.0 - far };
    (point[1] - f64::from(voxel.y) - far).abs() < 2.0 * SLOPE_MARGIN
}

/// Where the shader walks to for `sample` if it is of a slant's slope: a `SIDE_NUDGE` out along the slope's normal.
fn nudged_off_slant(sample: &MorkLightSample) -> Option<[f32; 3]> {
    let Surface::Slant(uphill) = sample.shows() else { return None };
    let (axis, positive) = uphill.direction();
    let out = (SIDE_NUDGE * std::f64::consts::FRAC_1_SQRT_2 / f64::from(VOXELS_PER_METRE)) as f32;
    let mut seen = sample.seen;
    seen[1] += out;
    seen[axis] += if positive { -out } else { out };
    Some(seen)
}

/// Where the shader walks to for `sample` if it is of trim: a `SIDE_NUDGE` out along its triangle's normal.
fn nudged_off_trim(sample: &MorkLightSample) -> Option<[f32; 3]> {
    let normal = (sample.shows() == Surface::Trim).then(|| sample.trim_normal()).flatten()?;
    let out = SIDE_NUDGE / f64::from(VOXELS_PER_METRE);
    Some(std::array::from_fn(|axis| sample.seen[axis] + (normal[axis] * out) as f32))
}

/// The chunk whose neighbourhood a sample is judged in: a point within `EDGE_MARGIN` of a chunk's
/// face lies on a side there, which shows the open voxel on the eye's side, so it is judged in the
/// chunk on that side of the face, by the way the eye looks along that axis, never in the one behind
/// it, which may not be held; at any angle, as a nudge along the ray would not be at a grazing one.
/// A surface inside a voxel is in the chunk its point is in.
fn front_chunk(eye: &MorkPosition, sample: &MorkLightSample) -> [i32; 3] {
    let (point, seen) = (voxel_point(eye, sample.seen), sample.seen);
    let edge = EDGE as f64;
    std::array::from_fn(|axis| {
        let face = (point[axis] / edge).round();
        if sample.on_side() && (point[axis] - face * edge).abs() < EDGE_MARGIN {
            face as i32 - i32::from(seen[axis] > 0.0)
        } else {
            (point[axis] / edge).floor() as i32
        }
    })
}

/// The level a pixel of linear brightness `brightness` was drawn at, under a light curve of `exponent`
/// over `MAX_LIGHT` levels, as the view gives the shaders (`MorkViewSettings::max_light`).
fn drawn_level(brightness: f32, exponent: f32) -> f32 {
    f32::from(MAX_LIGHT) * brightness.powf(1.0 / exponent)
}

/// The most light a pixel in front of a slant may be drawn in: the brightest corner the mesh's own rule finds there from
/// the sim's light, never the mesh as it was drawn, and the brightest of the carried light that rule lets reach it. A
/// picture draws a blend of those, unrounded.
struct Most<'c, 'a> {
    check: &'c LightCheck<'a>,
    /// The most the beams give it (`BeamLevels`).
    beam: u8,
    sky: SkyLevels,
}

impl Most<'_, '_> {
    /// On the slope of the slant at `voxel` that rises toward `uphill`.
    fn on_slope(&self, voxel: VoxelPos, uphill: Facing) -> f32 {
        let v = self.check.volume.index_of(voxel).expect("the slant is laid");
        let (light, reached) = slope_seen(&self.check.volume, v, uphill);
        let (axis, positive) = uphill.direction();
        let carried = (0..12).filter(|k| reached >> k & 1 == 1).map(|k| {
            let (row, along) = (k / 4 - 1, k % 4 - 2);
            let mut at = [voxel.x, voxel.y + along + 1, voxel.z];
            at[axis] += if positive { along } else { -along };
            at[2 - axis] += row;
            self.check.carried(VoxelPos::new(at[0], at[1], at[2]))
        });
        self.of(light, carried.max().unwrap_or(0))
    }

    /// On a face across `axis` from the slant at `front`, which it looks into.
    fn on_face(&self, front: VoxelPos, axis: usize) -> f32 {
        let v = self.check.volume.index_of(front).expect("the slant is laid");
        self.of(face_seen(&self.check.volume, v, axis), self.check.most_carried(front, axis))
    }

    /// On trim in the voxel given: what any open voxel round it has, or one more up, as a piece is lit from the voxel it
    /// hangs in or the next, and a slate that laps down over the next block from over its own.
    fn on_trim(&self, [x, y, z]: [i32; 3]) -> f32 {
        let volume = &self.check.volume;
        let round = (0..36).map(|n| VoxelPos::new(x + n % 3 - 1, y + n / 9 - 1, z + n / 3 % 3 - 1));
        let open = round.filter_map(|at| volume.index_of(at).filter(|&v| !volume.opaque(v)).map(|v| (at, v)));
        open.map(|(at, v)| self.of(volume.light(v), self.check.carried(at))).fold(f32::from(self.beam), f32::max)
    }

    /// The level of the brightest of `light`, whose sky is drawn unrounded, `carried` and the beams.
    fn of(&self, light: Light, carried: u8) -> f32 {
        let unrounded = |level: u8| f32::from((level + 1).min(MAX_LIGHT));
        let by_sky = if light::sky(light) > 0 {
            let scaled = f32::from(light::sky(light)) * unrounded(self.sky.level) / f32::from(MAX_LIGHT);
            scaled.max(unrounded(self.sky.floor))
        } else {
            0.0
        };
        by_sky.max(f32::from(light::block(light).max(carried).max(self.beam)))
    }
}

/// Whether one of `beams` may be drawn on `sample`'s point, seen from `eye`: whatever is in its way, as the rim of a
/// shadow is drawn to a hair and the sim's walk ends it at a voxel, as far as the soft edge of its cone reaches, and
/// below a level too.
fn in_a_beam(mut beams: impl Iterator<Item = Beam>, eye: &MorkPosition, sample: &MorkLightSample) -> bool {
    let at = eye.moved(sample.seen);
    at.is_some_and(|at| beams.any(|beam| beam.widened().reach(beam.point(&at)).is_some()))
}

/// Finds the steps in the light of natural ground between the pixels of `samples` that lie side by side in the picture
/// (`MorkLightCheck::most_step`), once the carried lights and the beams of the frame are found.
fn find_steps(
    check: &LightCheck,
    out: &mut MorkLightCheck,
    frame: &MorkLightFrame,
    samples: &[MorkLightSample],
    exponent: f32,
    in_a_beam: impl Fn(&MorkLightSample) -> bool,
) {
    let shown = |index: usize| {
        let sample = &samples[index];
        let point = voxel_point(&frame.eye, sample.seen);
        let voxel = point.map(|c| c.floor() as i32);
        // A stage blends the carried light of the voxels about the point, looked at from a hair over it, from the layer
        // under it to the second over it (`ground_level`, client/src/terrain.c).
        // Ground that leans out is looked at from the point itself: a layer more below where the hair crosses into the next.
        let layers = voxel[1] - 1..=(point[1] + GROUND_NUDGE).floor() as i32 + 2;
        let near = |y: i32, n: i32| VoxelPos::new(voxel[0] + n % 3 - 1, y, voxel[2] + n / 3 - 1);
        let shines = |y: i32| (0..9).any(|n| check.carried(near(y, n)) > 0);
        let lit = check.beamed[index] != [0; 3] || in_a_beam(sample) || layers.into_iter().any(shines);
        (!lit).then(|| (point, voxel, drawn_level(sample.brightness, exponent)))
    };
    // Ground of one block is one surface, whichever way it leans.
    let of = |sample: &MorkLightSample| (sample.ground != 0).then(|| (sample.ground - 1) % GROUND_LEANS);
    let mut below = 0;
    for (index, sample) in samples.iter().enumerate() {
        let under = sample.place + frame.width;
        while samples.get(below).is_some_and(|other| other.place < under) {
            below += 1;
        }
        if sample.ground == 0 || frame.width == 0 {
            continue;
        }
        let right = (!(sample.place + 1).is_multiple_of(frame.width)).then_some((index + 1, sample.place + 1));
        for (at, place) in [right, Some((below, under))].into_iter().flatten() {
            if !samples.get(at).is_some_and(|other| other.place == place && of(other) == of(sample)) {
                continue;
            }
            let (Some(one), Some(other)) = (shown(index), shown(at)) else { continue };
            let apart: f64 = one.0.iter().zip(other.0).map(|(a, b)| (a - b).abs()).sum();
            if apart > ONE_SURFACE {
                continue;
            }
            out.ground_pairs += 1;
            let step = (one.2 - other.2).abs() - apart as f32;
            out.edges += u32::from(step >= EDGE_LEVELS);
            if step > out.most_step {
                (out.most_step, out.step_voxel) = (step, one.1);
            }
        }
    }
}

impl Replica {
    /// Judges `samples`, a picture drawn from `frame`, under the sky the sim perceives by at its
    /// tick, `sky`, and the light curve of the core's content, `exponent`: never the picture's word
    /// for either, as a curve said steeper would hide a darker picture. A frame is judged only while
    /// the replica is settled at the epoch it was drawn at, which covers the world and its lights
    /// but not actor poses: actor parts are judged by the newest pumped poses, so a picture must be
    /// judged before actors are pumped again, as the window client does.
    pub fn check_light(
        &self,
        check: &mut LightCheck,
        frame: &MorkLightFrame,
        samples: &[MorkLightSample],
        sky: SkyLevels,
        exponent: f32,
    ) -> Result<MorkLightCheck, BadSamples> {
        // The last pixel's place is the greatest, and the one under it has a place too.
        let placed = samples.last().is_none_or(|last| last.place.checked_add(frame.width).is_some());
        let ordered = frame.width == 0 || placed && samples.is_sorted_by(|a, b| a.place < b.place);
        let fits = samples.len() <= check.order.len() && ordered;
        if !fits || !frame.eye.is_valid() || !samples.iter().all(|sample| self.within_view(&frame.eye, sample)) {
            return Err(BadSamples);
        }
        if self.ending || !self.settled() || frame.settle_epoch != self.settle_epoch {
            return Ok(MorkLightCheck::default());
        }
        let mut out = MorkLightCheck { settled: 1, ..MorkLightCheck::default() };
        let carried = self.flood_carried(check);
        if !carried || !self.light_beams(check, &frame.eye, samples, &mut out)? {
            return Ok(MorkLightCheck { unheld_carrier: 1, ..MorkLightCheck::default() });
        }
        let order = &mut check.order[..samples.len()];
        for (index, (at, sample)) in order.iter_mut().zip(samples).enumerate() {
            *at = Order { chunk: front_chunk(&frame.eye, sample), index: index as u32 };
        }
        order.sort_unstable_by_key(|order| order.chunk);
        let beams = || self.beams().map(|view| view.pose.beam);
        find_steps(check, &mut out, frame, samples, exponent, |sample| in_a_beam(beams(), &frame.eye, sample));
        let mut from = 0;
        while from < samples.len() {
            let chunk = check.order[from].chunk;
            let to = from + check.order[from..samples.len()].iter().take_while(|order| order.chunk == chunk).count();
            let pos = ChunkPos::new(chunk[0], chunk[1], chunk[2]);
            if self.flood_neighbourhood(&mut check.volume, pos) {
                let sim = Sim { check, ground: self.chunk_ground(pos), sky, exponent };
                for at in from..to {
                    let index = check.order[at].index as usize;
                    judge(&sim, &mut out, &frame.eye, samples[index], check.beamed[index]);
                }
            } else {
                let past = self.within.is_some_and(|within| !within.holds(pos));
                let excused = past || self.is_refused_as_far(pos);
                let sim = Sim { check, ground: None, sky, exponent };
                for at in from..to {
                    let index = check.order[at].index as usize;
                    if excused && samples[index].shows() == Surface::Plant {
                        *if past { &mut out.plants_unheld } else { &mut out.plants_refused } += 1;
                        judge_unheld(&sim, &mut out, &frame.eye, samples[index], check.beamed[index]);
                    } else {
                        out.outside += 1;
                    }
                }
            }
            from = to;
        }
        Ok(out)
    }

    /// Whether the server refused the chunk at `pos` as far from the client's player and nothing of it is held. That is a
    /// rightful answer within the view distance too: a client that looks from its player's eyes may be a step ahead of
    /// where the server has the player, and goes without the chunk until its next look or its
    /// next placement (`Replica::answer_refusal`).
    /// Plants are drawn there all the same, as past the view distance. Any other refusal leaves a hole in the world,
    /// which the visit fails for, and so does the check.
    fn is_refused_as_far(&self, pos: ChunkPos) -> bool {
        self.entry_of(pos).map(|index| &self.tables.entries[index]).is_some_and(|entry| {
            entry.resident.is_none() && entry.refused == Some(crate::protocol::Refusal::FarFromPlayer)
        })
    }

    /// Whether `sample` is a pixel the check can read: a light of 0 to 1, an actor's or not, a point
    /// within the view distance of the eye's chunk, one chunk over for the held volume's centre lagging it. A plant's may
    /// be `PLANT_REACH` over, and at any height of the world, as its column is drawn whatever height its ground is at.
    fn within_view(&self, eye: &MorkPosition, sample: &MorkLightSample) -> bool {
        if !(0.0..=1.0).contains(&sample.brightness)
            || Surface::of(sample.surface).is_none()
            || (sample.ground != 0 && sample.shows() != Surface::Slope)
            || !sample.seen.iter().all(|d| d.is_finite() && d.abs() <= MAX_MOVE_METRES)
            || (sample.is_actor() && (sample.actor_row == u32::MAX || sample.actor_bone == u32::MAX))
            || (sample.shows() == Surface::Trim && sample.trim_normal().is_none())
        {
            return false;
        }
        let Some(within) = self.within else { return true };
        let point = voxel_point(eye, sample.seen);
        let at: [i32; 3] = std::array::from_fn(|axis| (point[axis].floor() as i32).div_euclid(EDGE as i32));
        let chunks: [i32; 3] = std::array::from_fn(|axis| (at[axis] - eye.chunk[axis]).abs());
        if sample.shows() == Surface::Plant {
            let reach = within.horizontal + PLANT_REACH;
            return chunks[0] <= reach && chunks[2] <= reach && ChunkPos::new(at[0], at[1], at[2]).in_world();
        }
        chunks[0] <= within.horizontal + 1 && chunks[2] <= within.horizontal + 1 && chunks[1] <= within.vertical + 1
    }

    /// Floods every published carried light's grid afresh from its carrier, as held; false when one
    /// carrier's box is not all held.
    fn flood_carried(&self, check: &mut LightCheck) -> bool {
        let table = self.api.table();
        check.carriers = 0;
        for job in self.carriers() {
            let Some(job) = job else { return false };
            let tops = job.columns.map(|column| if column == NO_SLOT { &OPEN_TOPS } else { self.settled_tops(column) });
            check.actor_box.begin(job.body, tops);
            for (n, source) in job.sources.into_iter().enumerate().filter(|(_, source)| *source != NO_SLOT) {
                let Some(bytes) = self.api.held_chunk(source) else { return false };
                check.actor_box.lay(n, |index| chunk::voxel(bytes, index).block(), table);
            }
            let at = check.carriers * CARRIED_GRID_VOXELS;
            check.actor_box.carried_voxels(job.eye, job.level, &mut check.grids[at..at + CARRIED_GRID_VOXELS]);
            check.corners[check.carriers] = carried_corner(job.eye);
            check.carriers += 1;
        }
        true
    }

    /// Finds the level the beams give each sample of `samples`, seen from `eye`, afresh: each
    /// published beam walked from its pose through a box built again from the chunks and tops held,
    /// never the box or the published shade record the picture read. For an actor sample, a beam
    /// asks for the sim's light at the pixel's point whenever the fresh walk to its part's middle
    /// (from the poses the picture was drawn from, D-3X5JCTHQJTKKMLS6) is clear or no snapshot
    /// holds that actor (drawn by per-pixel walk), and asks nothing where that walk is blocked;
    /// published limb-shade records are checked apart into `out.bad_records`. False when a beam's
    /// box is not all held; `BadSamples` when a sample's point cannot be moved to from `eye` or an
    /// actor sample names a row or bone not in the frame's poses.
    fn light_beams(
        &self,
        check: &mut LightCheck,
        eye: &MorkPosition,
        samples: &[MorkLightSample],
        out: &mut MorkLightCheck,
    ) -> Result<bool, BadSamples> {
        let table = self.api.table();
        let levels = &mut check.beamed[..samples.len()];
        levels.fill([0; 3]);
        let snapshot = (self.api.has_shade() && self.shade.has_poses && !self.shade.snap_dirty)
            .then(|| self.api.shade_pose_snapshot(self.shade.active_snap));
        let voxels = VOXELS_PER_METRE as f32;
        for view in self.beams() {
            let Some((sources, columns)) = self.cone_sources_for(view.held.centre) else { return Ok(false) };
            let tops = columns.map(|column| if column == NO_SLOT { &OPEN_TOPS } else { self.settled_tops(column) });
            let faceted = self.is_faceted();
            let mut chunks = [None; BEAM_BOX_CHUNKS];
            for (entry, source) in chunks.iter_mut().zip(sources) {
                if source != NO_SLOT {
                    let Some(bytes) = self.api.held_chunk(source) else { return Ok(false) };
                    *entry = Some(BeamChunk { bytes, ground: self.api.ground(source).filter(|_| faceted) });
                }
            }
            OpacityBoxWriter::build(check.box_words, view.held.centre, tops, &chunks, faceted, table);
            let held = OpacityBox { words: check.box_words, centre: view.held.centre };
            let beam = view.pose.beam;
            let snap_from = snapshot.and_then(|snap| proof_from(beam.frame, &snap.origin));
            for (levels, sample) in levels.iter_mut().zip(samples) {
                if sample.is_actor() {
                    let at = eye.moved(sample.seen).ok_or(BadSamples)?;
                    let required = if let Some(snap) = snapshot {
                        let row = sample.actor_row as usize;
                        let bone = sample.actor_bone as usize;
                        let actor = snap.actors.get(row).ok_or(BadSamples)?;
                        if bone >= actor.bones as usize {
                            return Err(BadSamples);
                        }
                        let middle = snap.middles[row * snap.max_bones + bone];
                        if !middle[1].is_finite() {
                            return Err(BadSamples);
                        }
                        if actor.handle.generation == 0 {
                            held.light_at(&beam, beam.point(&at))
                        } else if let Some(from) = snap_from {
                            let part_mid: [f32; 3] = std::array::from_fn(|axis| from[axis] + middle[axis] * voxels);
                            if held.sees(&beam, part_mid) { held.light_at(&beam, beam.point(&at)) } else { 0 }
                        } else {
                            held.light_at(&beam, beam.point(&at))
                        }
                    } else {
                        held.light_at(&beam, beam.point(&at))
                    };
                    levels[0] = levels[0].max(required);
                    levels[1] = levels[1].max(required);
                    continue;
                }
                let off_piece = nudged_off_slant(sample).or_else(|| nudged_off_trim(sample));
                for (level, side) in levels.iter_mut().zip([Side::Front, Side::Behind]) {
                    let to = off_piece.unwrap_or_else(|| nudged_into(eye, sample, side));
                    let at = eye.moved(to).ok_or(BadSamples)?;
                    *level = (*level).max(held.light_at(&beam, beam.point(&at)));
                }
                let to = off_piece.unwrap_or_else(|| nudged_into(eye, sample, Side::Front));
                let [x, y, z] = voxel_point(eye, to).map(|at| at.floor() as i32);
                if off_piece.is_some()
                    || sample.shows() == Surface::Fine && held.slant_at(VoxelPos::new(x, y, z)).is_some()
                {
                    let at = eye.moved(to).ok_or(BadSamples)?;
                    levels[2] = levels[2].max(held.light_at(&beam.widened(), beam.point(&at)) + 1);
                }
            }
            self.check_shade_records_for_beam(view.slot as usize, &beam, &held, out);
        }
        Ok(true)
    }

    /// Lays and floods the neighbourhood of the chunk at `pos` as held; false when the chunk is not
    /// held, or a column its light depends on has no tops yet.
    fn flood_neighbourhood<S: Store>(&self, volume: &mut LightVolume<S>, pos: ChunkPos) -> bool {
        let Some(entry) = self.entry_of(pos).map(|index| &self.tables.entries[index]) else { return false };
        if entry.resident.is_none()
            || entry.columns.iter().any(|&column| !self.tables.columns[column as usize].is_lit())
        {
            return false;
        }
        volume.begin(pos, entry.columns.map(|column| self.settled_tops(column)));
        let table = self.api.table();
        for (n, &neighbour) in entry.neighbours.iter().enumerate().filter(|(_, n)| **n != NO_ENTRY) {
            let held = self.tables.entries[neighbour as usize].resident;
            if let Some(bytes) = held.and_then(|held| self.api.held_chunk(held.slot)) {
                // Word by word, not as a mesh job does it, whose result this is held against.
                volume.lay(n, chunk::words(bytes), table);
            }
        }
        volume.flood(table);
        true
    }

    /// A column record's tops, while the replica is settled.
    #[allow(unsafe_code)] // read on the API thread while no job is out to write them
    fn settled_tops(&self, column: u32) -> &ColumnTops {
        assert!(!self.pool.has_tasks_out(), "the check reads tops only while settled");
        // SAFETY: no job is out, and none is requested while the reference lives, as `self` is borrowed.
        unsafe { self.api.held_tops(column) }
    }
}

impl MorkLightCheck {
    /// Counts a pixel that is not judged, by `why`, one of the counts of those.
    fn skip(&mut self, why: impl FnOnce(&mut Self) -> &mut u32) {
        self.skipped += 1;
        *why(self) += 1;
    }

    /// Counts a pixel of a slant's slope at `point`, where there is none.
    fn count_no_slant(&mut self, point: [f64; 3]) {
        if self.no_slant == 0 {
            self.no_slant_voxel = point.map(|at| at.floor() as i32);
        }
        self.no_slant += 1;
    }

    /// Counts a pixel of a fine face that has the cube at `voxel` right before it.
    fn count_buried(&mut self, voxel: VoxelPos) {
        if self.buried == 0 {
            self.buried_voxel = [voxel.x, voxel.y, voxel.z];
        }
        self.buried += 1;
    }

    /// Counts a judged pixel, `sample`, held to `shown` and drawn at `drawn`.
    fn hold(&mut self, sample: &MorkLightSample, shown: Shown, drawn: f32) {
        let (level, voxel, by_carried, by_beam) = shown;
        let [coarse, plant, trim] = [Surface::Coarse, Surface::Plant, Surface::Trim].map(|kind| sample.shows() == kind);
        self.judged += 1;
        self.lit += u32::from(level > 0);
        self.carried += u32::from(by_carried);
        self.beamed += u32::from(by_beam);
        self.actors += u32::from(sample.is_actor());
        self.coarse += u32::from(coarse);
        self.coarse_beamed += u32::from(coarse && by_beam);
        self.plants += u32::from(plant);
        self.plants_beamed += u32::from(plant && by_beam);
        let shortfall = f32::from(level) - drawn;
        let darker = shortfall > LEVEL_TOLERANCE;
        self.darker += u32::from(darker);
        self.darker_terrain += u32::from(darker && !plant && !trim && !sample.is_actor());
        self.darker_actors += u32::from(darker && sample.is_actor());
        self.darker_plants += u32::from(darker && plant);
        self.darker_plants_beamed += u32::from(darker && plant && by_beam);
        self.darker_trims += u32::from(darker && trim);
        if shortfall > self.worst {
            self.worst = shortfall;
            self.worst_voxel = [voxel.x, voxel.y, voxel.z];
        }
    }

    /// Counts a pixel that shows `voxel`, drawn `over` levels above the most light that reaches it.
    fn bound(&mut self, over: f32, voxel: VoxelPos) {
        self.bounded += 1;
        self.brighter += u32::from(over > LEVEL_TOLERANCE);
        if over > self.most_over {
            self.most_over = over;
            self.over_voxel = [voxel.x, voxel.y, voxel.z];
        }
    }
}

/// Whether the plane of the side that `sample` shows, on the axis `on` says, or of its slant's slope goes through the eye.
fn edge_on(sample: &MorkLightSample, on: [bool; 3]) -> bool {
    let seen = sample.seen.map(|d| f64::from(d) * f64::from(VOXELS_PER_METRE));
    if let Surface::Slant(uphill) = sample.shows() {
        let (axis, positive) = uphill.direction();
        let along = if positive { seen[axis] } else { -seen[axis] };
        (seen[1] - along).abs() * std::f64::consts::FRAC_1_SQRT_2 < EDGE_MARGIN
    } else {
        (0..3).any(|axis| on[axis] && seen[axis].abs() < EDGE_MARGIN)
    }
}

/// A voxel a pixel may show: the level the sim gives it with its beam, and whether a carried light or the beam is what
/// lights it brightest.
type Shown = (u8, VoxelPos, bool, bool);

/// For a pixel at `point` of a slope that rises `uphill`, the most light that reaches the slants it may lie on and the
/// least lit of them, each by the brighter of the voxels over and before it. `None` where no slant lies so.
fn on_slant_s_slope(
    most: &Most,
    lit: impl Fn((VoxelPos, u8)) -> Option<Shown>,
    point: [f64; 3],
    uphill: Facing,
    beam: u8,
) -> Option<(f32, Shown)> {
    let shape = |voxel: VoxelPos| most.check.volume.index_of(voxel).and_then(|v| most.check.volume.shape(v));
    let slants = || {
        slope_voxels(point)
            .filter(|&voxel| shape(voxel) == Some(SolidShape::Slant(uphill)) && on_slant(point, voxel, uphill))
    };
    let bound = slants().map(|voxel| most.on_slope(voxel, uphill)).reduce(f32::max)?;
    // One shut in over it and before it is seen by a beam from its side at most.
    let least = slants()
        .map(|voxel| {
            let mut before = [voxel.x, voxel.y, voxel.z];
            let (axis, positive) = uphill.direction();
            before[axis] -= if positive { 1 } else { -1 };
            [[voxel.x, voxel.y + 1, voxel.z], before]
                .into_iter()
                .filter_map(|[x, y, z]| lit((VoxelPos::new(x, y, z), beam)))
                .max_by_key(|(level, ..)| *level)
                .unwrap_or((beam, voxel, false, beam > 0))
        })
        .min_by_key(|(level, ..)| *level)?;
    Some((bound, least))
}

/// For a pixel at `point` of trim, the least lit of the voxels it may lie in, a slant's by the voxel over it, or
/// where that is shut the one before it, for what lies on its slope is lit from there. `None` where all are shut
/// otherwise.
fn on_trim(
    shape: impl Fn(VoxelPos) -> Option<SolidShape>,
    lit: impl Fn((VoxelPos, u8)) -> Option<Shown>,
    point: [f64; 3],
    beam: u8,
) -> Option<Shown> {
    slope_voxels(point)
        .filter_map(|voxel| {
            let Some(SolidShape::Slant(uphill)) = shape(voxel) else { return lit((voxel, beam)) };
            let (axis, positive) = uphill.direction();
            let mut before = [voxel.x, voxel.y, voxel.z];
            before[axis] -= if positive { 1 } else { -1 };
            let [x, y, z] = before;
            let over = VoxelPos::new(voxel.x, voxel.y + 1, voxel.z);
            lit((over, beam)).or_else(|| lit((VoxelPos::new(x, y, z), beam)))
        })
        .min_by_key(|(level, ..)| *level)
}

/// What a pixel is judged against: the light of the neighbourhood it lies in, the marks on the faceted ground of that
/// neighbourhood's centre, none in a world of other ground, and the sky and the light curve it is seen by.
struct Sim<'c, 'a> {
    check: &'c LightCheck<'a>,
    ground: Option<&'c ChunkGround>,
    sky: SkyLevels,
    exponent: f32,
}

impl Sim<'_, '_> {
    /// Whether a cube stands at `voxel` of the centre chunk. Natural ground is none, though its voxel is shut: it may
    /// fill that in part only, and the face of a cube beside it shows over it.
    fn cube_at(&self, voxel: VoxelPos) -> bool {
        let volume = &self.check.volume;
        let shut = volume.index_of(voxel).is_some_and(|v| volume.opaque(v) && volume.shape(v).is_none());
        let local = [voxel.x, voxel.y, voxel.z].map(|at| at.rem_euclid(EDGE as i32) as usize);
        shut && self.ground.is_none_or(|ground| ground.mark(local) == Some(Mark::Whole))
    }

    /// The voxel over `voxel` where natural ground of the centre chunk shuts it. The ground may fill it in part only, and
    /// what shows in the rest of it is lit from over it.
    fn over_ground(&self, voxel: VoxelPos) -> Option<VoxelPos> {
        let volume = &self.check.volume;
        let shut = volume.index_of(voxel).is_some_and(|v| volume.opaque(v)) && voxel.chunk() == volume.centre();
        let local = [voxel.x, voxel.y, voxel.z].map(|at| at.rem_euclid(EDGE as i32) as usize);
        (shut && self.ground?.mark(local).is_none()).then(|| VoxelPos::new(voxel.x, voxel.y + 1, voxel.z))
    }
}

/// Judges one pixel, `sample` seen from `eye`, against the sim's light where it is: on a voxel's
/// side, the open voxel in front of it, or, for a face meshed coarse, the brighter of the two open ones
/// on either side, as it is lit by its front cell and by the open voxels of its own cell reached from
/// the face without crossing an opaque block (`Mesher::mesh_coarse`);
/// each has the level the beams give it from its side. Inside a voxel, as an actor's surface is, that
/// voxel's; a slope's or a plant's, the least lit open voxel within `SLOPE_MARGIN` of its point; a slope or a fine face in
/// a voxel that natural ground shuts, the voxel over it (`Sim::over_ground`); a slant's slope, the brighter of
/// the open voxels over and before the slant, as it is drawn no darker than either; trim's as a slope's, and in a
/// slant's voxel that of the one over it. A side seen edge-on, its plane
/// through the eye, is skipped: it has no area to draw, and the pixels a rasterizer still gives it carry its corners'
/// values extrapolated, its point and its light alike, anywhere along its line. `beam` is the levels the beams give the
/// point from each side.
///
/// A slant's slope, trim, and a fine face that looks into a slant's open half, is judged for too much light as well
/// (`Most`): light must not reach it through what stands beside it. Where the voxels over and before the slant are both
/// shut, only what comes in by its side can light either, a beam or, on the face, a carried light: it is held to those.
///
/// A pixel that cannot be judged is counted by why (`MorkLightCheck::skipped`). One of a slope where no slant lies so is
/// none of those but a wrong picture (`MorkLightCheck::no_slant`), and so is one of a fine face with a cube right before
/// it (`MorkLightCheck::buried`).
fn judge(sim: &Sim, out: &mut MorkLightCheck, eye: &MorkPosition, sample: MorkLightSample, beam: BeamLevels) {
    let &Sim { check, sky, exponent, .. } = sim;
    let point = voxel_point(eye, sample.seen);
    let near = |at: f64| {
        let part = at - at.floor();
        part < EDGE_MARGIN || part > 1.0 - EDGE_MARGIN
    };
    // A surface inside a voxel is on no side wherever its point lies: it is walked to as it is.
    let on: [bool; 3] = if sample.on_side() { point.map(near) } else { [false; 3] };
    let across = on.iter().filter(|&&on| on).count();
    if across > 1 {
        out.skip(|out| &mut out.skipped_by_edge);
        return;
    }
    if edge_on(&sample, on) {
        out.skip(|out| &mut out.skipped_edge_on);
        return;
    }
    let inside = point.map(|at| at.floor() as i32);
    // Each voxel the point may show, the one in front first, with the level the beams give it: the
    // walk to the point from the side the voxel is on.
    let candidates: [Option<(VoxelPos, u8)>; 2] = match on.iter().position(|&on| on) {
        None => [Some((VoxelPos::new(inside[0], inside[1], inside[2]), beam[0])), None],
        Some(axis) => {
            let plane = point[axis].round() as i32;
            let side = |at: i32, beam: u8| {
                let mut voxel = inside;
                voxel[axis] = at;
                Some((VoxelPos::new(voxel[0], voxel[1], voxel[2]), beam))
            };
            // The eye's side of the plane is the one in front: below it when the point is seen going up.
            if sample.seen[axis] > 0.0 {
                [side(plane - 1, beam[0]), side(plane, beam[1])]
            } else {
                [side(plane, beam[0]), side(plane - 1, beam[1])]
            }
        }
    };
    let coarse = sample.shows() == Surface::Coarse;
    // A fine face is lit from the voxel in front of it alone; a coarse one is lit by its front cell
    // and by the open voxels of its own cell reached from the face without crossing an opaque block,
    // so no darker than the brighter open voxel immediately adjoining either side.
    let reads = if coarse { 2 } else { 1 };
    // The level the sim gives an open voxel, with the beam's `beam`; none for a shut one.
    let lit = |(voxel, beam): (VoxelPos, u8)| {
        let v = check.volume.index_of(voxel)?;
        let (light, carried) = (check.volume.light(v), check.carried(voxel));
        let by_carried = carried > perceived(light, sky);
        let level = perceived_with(light, sky, carried);
        (!check.volume.opaque(v)).then(|| (level.max(beam), voxel, by_carried, beam > level))
    };
    let shape = |voxel: VoxelPos| check.volume.index_of(voxel).and_then(|v| check.volume.shape(v));
    let most = Most { check, beam: beam[2], sky };
    let mut bound = None;
    let shown = match (sample.shows(), candidates[0]) {
        // Where rounding leaves the voxel in question the pixel is held to the least lit of those it may be.
        (Surface::Slope | Surface::Plant, _) => {
            slope_voxels(point).filter_map(|voxel| lit((voxel, beam[0]))).min_by_key(|(level, ..)| *level)
        }
        (Surface::Slant(uphill), _) => {
            let Some((most, least)) = on_slant_s_slope(&most, lit, point, uphill, beam[0]) else {
                out.count_no_slant(point);
                return;
            };
            bound = Some(most);
            Some(least)
        }
        (Surface::Trim, _) => {
            bound = Some(most.on_trim(inside));
            on_trim(shape, lit, point, beam[0])
        }
        (Surface::Fine, Some((front, _))) if matches!(shape(front), Some(SolidShape::Slant(_))) => {
            let axis = on.iter().position(|&on| on).expect("in front of a side");
            bound = Some(most.on_face(front, axis));
            check.least_before_slant(front, axis, beam[0], sky)
        }
        _ => candidates.into_iter().take(reads).flatten().filter_map(lit).max_by_key(|(level, ..)| *level),
    };
    // Natural ground is drawn through the voxels it shuts, and a face may look into one.
    let strip = shown.is_none() && sample.shows() == Surface::Fine;
    let shown = shown.or_else(|| {
        let over = |voxel: VoxelPos| sim.over_ground(voxel).and_then(|over| lit((over, beam[0])));
        match (sample.shows(), candidates[0]) {
            (Surface::Slope, _) => slope_voxels(point).filter_map(over).min_by_key(|(level, ..)| *level),
            (Surface::Fine, Some((front, _))) => over(front),
            _ => None,
        }
    });
    let Some((level, voxel, by_carried, by_beam)) = shown else {
        match candidates[0] {
            Some((front, _)) if sample.shows() == Surface::Fine && sim.cube_at(front) => out.count_buried(front),
            _ => out.skip(|out| &mut out.skipped_shut),
        }
        return;
    };
    out.strips += u32::from(strip);
    out.strips_carried += u32::from(strip && by_carried);
    let leans = sample.ground > GROUND_LEANS;
    out.leans += u32::from(leans);
    out.leans_carried += u32::from(leans && by_carried);
    if let Some(most) = bound {
        out.bound(drawn_level(sample.brightness, exponent) - most, voxel);
        let slope = matches!(sample.shows(), Surface::Slant(_));
        out.slopes += u32::from(slope);
        out.trims += u32::from(sample.shows() == Surface::Trim);
        out.slopes_carried += u32::from(slope && by_carried);
    }
    out.hold(&sample, (level, voxel, by_carried, by_beam), drawn_level(sample.brightness, exponent));
}

/// Judges one pixel of a plant, `sample` seen from `eye`, that lies where nothing is held, past the view distance or in a
/// chunk refused as far from the player, so that
/// the sim's light there can't be found. It is held to what is known all the same: the sky as open as it can be, which is
/// the most the sim could give by it, the carried lights and the level `beam` the beams give the point. Only the light of
/// a block there would be missed.
fn judge_unheld(sim: &Sim, out: &mut MorkLightCheck, eye: &MorkPosition, sample: MorkLightSample, beam: BeamLevels) {
    let open: Light = MAX_LIGHT << 4;
    let by_sky = perceived(open, sim.sky);
    let (carried, voxel) = slope_voxels(voxel_point(eye, sample.seen))
        .map(|voxel| (sim.check.carried(voxel), voxel))
        .min_by_key(|(carried, _)| *carried)
        .expect("a point is in a voxel");
    let level = perceived_with(open, sim.sky, carried);
    let shown = (level.max(beam[0]), voxel, carried > by_sky, beam[0] > level);
    out.hold(&sample, shown, drawn_level(sample.brightness, sim.exponent));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::{shaped_blocks, test_block, test_shared};
    use crate::movement::facets::NODES;
    use crate::world::block::AIR;
    use crate::world::coords::{VOLUME, local_xyz};
    use crate::world::light::{NEIGHBOUR_COLUMNS, neighbour};
    use crate::world::voxel::{RampMode, Voxel};

    /// A side on a chunk's face is judged in the chunk in front of it, from either side, even where
    /// the rasterizer puts its point a hair past the face, into a chunk that may not be held.
    #[test]
    fn a_side_on_a_chunks_face_is_judged_in_the_chunk_in_front_of_it() {
        let face = EDGE as f64;
        // The chunk along x of a point at `point_x`, `along_z` voxels away along z, seen from `eye_x`.
        let seen_from = |eye_x: i32, point_x: f64, along_z: f64| {
            let eye = MorkPosition::of_voxel_centre([eye_x, 5, 5]);
            #[allow(clippy::cast_possible_truncation)] // near the eye
            let metres = |voxels: f64| (voxels / f64::from(VOXELS_PER_METRE)) as f32;
            let seen = [metres(point_x - (f64::from(eye_x) + 0.5)), 0.0, metres(along_z)];
            front_chunk(&eye, &MorkLightSample { brightness: 0.5, seen, ..MorkLightSample::default() })[0]
        };
        assert_eq!(seen_from(10, face + 0.004, 0.0), 0, "seen from below, past the face");
        assert_eq!(seen_from(10, face - 0.004, 0.0), 0);
        assert_eq!(seen_from(EDGE as i32 + 10, face - 0.004, 0.0), 1, "seen from above, past the face");
        assert_eq!(seen_from(EDGE as i32 + 10, face + 0.004, 0.0), 1);
        // A grazing view: the eye half a voxel off the face's plane, the point 200 voxels on.
        assert_eq!(seen_from(EDGE as i32 - 1, face + 0.009, 200.0), 0, "grazing, from below");
        assert_eq!(seen_from(EDGE as i32, face - 0.009, 200.0), 1, "grazing, from above");
    }

    /// A slope's pixel is inside one open voxel, up to its sides: judged there, and by a side within
    /// rounding by the least lit open voxel it may be in, never by the voxel in front of a side.
    #[test]
    fn a_slope_s_pixel_is_judged_in_the_voxel_it_lies_in() {
        const CURVE: f32 = 1.6;
        const AT: [usize; 3] = [4, 4, 4];
        let table = test_shared().table();
        let (lamp, stone) = (test_block("lamp"), test_block("stone"));
        // A lamp three voxels under the voxel judged, so that a step away from it up or across is a
        // level darker, and stone beside it toward -x, which is shut.
        let blocks = (0..VOLUME).map(|i| match local_xyz(i) {
            (x, y, z) if [x, y, z] == [AT[0], AT[1] - 3, AT[2]] => lamp,
            (x, y, z) if [x, y, z] == [AT[0] - 1, AT[1], AT[2]] => stone,
            _ => AIR,
        });
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(1));
        let mut check = LightCheck::in_arena(&block.arena(), 1).expect("the block is the check's size");
        check.volume.begin(ChunkPos::new(0, 0, 0), [&OPEN_TOPS; NEIGHBOUR_COLUMNS]);
        check.volume.lay(neighbour(0, 0, 0), blocks, &table);
        check.volume.flood(&table);
        let level = |d: [i32; 3]| {
            let at: [i32; 3] = std::array::from_fn(|k| AT[k] as i32 + d[k]);
            let v = check.volume.index_of(VoxelPos::new(at[0], at[1], at[2])).expect("near");
            perceived(check.volume.light(v), SkyLevels { level: 0, floor: 0 })
        };
        let (own, above, beside) = (level([0, 0, 0]), level([0, 1, 0]), level([1, 0, 0]));
        assert!(own > above && own > beside && above > 1, "{own} {above} {beside}");

        // Seen from above and to the side of the voxel.
        let eye = MorkPosition::of_voxel_centre([AT[0] as i32 + 3, AT[1] as i32 + 4, AT[2] as i32 + 3]);
        let sample = |part: [f64; 3], drawn: u8| {
            let seen: [f32; 3] = std::array::from_fn(|k| {
                let point = AT[k] as f64 + part[k];
                ((point - voxel_point(&eye, [0.0; 3])[k]) / f64::from(VOXELS_PER_METRE)) as f32
            });
            let light = (f32::from(drawn) / f32::from(MAX_LIGHT)).powf(CURVE);
            MorkLightSample { brightness: light, surface: SLOPE_SAMPLE, seen, ..MorkLightSample::default() }
        };
        let judged = |part: [f64; 3], drawn: u8| {
            let mut out = MorkLightCheck::default();
            let sky = SkyLevels { level: 0, floor: 0 };
            let sim = Sim { check: &check, ground: None, sky, exponent: CURVE };
            judge(&sim, &mut out, &eye, sample(part, drawn), [0; 3]);
            (out.judged, out.skipped, out.darker)
        };
        // Inside; by a ceiling and by a side, nearer than a side's margin but past rounding's; and by
        // two sides at once, where a face's pixel would be skipped.
        for part in [[0.5, 0.5, 0.5], [0.5, 0.995, 0.5], [0.995, 0.5, 0.5], [0.995, 0.995, 0.5]] {
            assert_eq!(judged(part, own), (1, 0, 0), "{part:?} at its voxel's level");
            assert_eq!(judged(part, own - 1), (1, 0, 1), "{part:?} a level darker");
        }
        // Within rounding of the ceiling and of the side: either voxel's, the dimmer.
        for (part, other) in [([0.5, 0.9995, 0.5], above), ([0.9995, 0.5, 0.5], beside)] {
            assert_eq!(judged(part, other), (1, 0, 0), "{part:?} at the dimmer voxel's level");
            assert_eq!(judged(part, other - 1), (1, 0, 1), "{part:?} darker than both");
        }
        // Within rounding of the shut voxel: it is not one the point may be lit from.
        assert_eq!(judged([0.0005, 0.5, 0.5], own), (1, 0, 0));
        assert_eq!(judged([0.0005, 0.5, 0.5], own - 1), (1, 0, 1));
        // And the beams walk to the point as it is, with no nudge off the side it lies by.
        for side in [Side::Front, Side::Behind] {
            let by_a_side = sample([0.995, 0.5, 0.5], own);
            assert_eq!(nudged_into(&eye, &by_a_side, side), by_a_side.seen);
        }
    }

    /// No pair of pixels is one of ground no carried light shines on if a stage may draw either by such a light: from the
    /// voxels three by three about the point, looked at from a hair over it, in its own layer, the one under it and the two
    /// over it (`ground_level`, client/src/terrain.c).
    #[test]
    fn ground_a_carried_light_may_be_drawn_on_is_searched_for_no_edge() {
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(2));
        let mut check = LightCheck::in_arena(&block.arena(), 2).expect("the block is the check's size");
        let eye = MorkPosition::of_voxel_centre([8, 12, 8]);
        let frame = MorkLightFrame { eye, width: 2, ..MorkLightFrame::default() };
        check.corners[0] = VoxelPos::new(0, 0, 0);
        check.carriers = 1;
        // In a voxel, and a hair under the next one.
        for height in [7.85, 7.998] {
            let samples = [0, 1].map(|place| {
                let from = voxel_point(&eye, [0.0; 3]);
                let point = [8.05 + 0.01 * f64::from(place), height, 8.05];
                let seen = std::array::from_fn(|k| ((point[k] - from[k]) / f64::from(VOXELS_PER_METRE)) as f32);
                // One of them leans out.
                let ground = 1 + place * GROUND_LEANS;
                MorkLightSample { surface: SLOPE_SAMPLE, seen, place, ground, ..MorkLightSample::default() }
            });
            // The last layer read is one farther up by the hair; ground that leans out is not looked at from over it.
            let last = if height > 7.99 { 10 } else { 9 };
            for (x, y, z) in (4..12).flat_map(|y| (6..11).flat_map(move |z| (6..11).map(move |x| (x, y, z)))) {
                check.grids[..CARRIED_GRID_VOXELS].fill(0);
                check.grids[grid_index(x, y, z)] = 13;
                let mut out = MorkLightCheck::default();
                find_steps(&check, &mut out, &frame, &samples, 1.6, |_| false);
                let read = (7..10).contains(&x) && (7..10).contains(&z) && (6..=last).contains(&y);
                assert!(!read || out.ground_pairs == 0, "a light at {x} {y} {z} is drawn at {height}");
                let far = !(7..10).contains(&x) || !(7..10).contains(&z) || !(5..=last + 1).contains(&y);
                assert!(!far || out.ground_pairs == 1, "one at {x} {y} {z} is not");
            }
        }
    }

    /// Nor one of ground a beam may be drawn on: where the sim's walk is stopped, at the soft edge of its cone, and where it
    /// gives less than a level.
    #[test]
    fn ground_a_beam_may_be_drawn_on_is_searched_for_no_edge() {
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(2));
        let check = LightCheck::in_arena(&block.arena(), 2).expect("the block is the check's size");
        let eye = MorkPosition::of_voxel_centre([8, 8, 8]);
        let frame = MorkLightFrame { eye, width: 2, ..MorkLightFrame::default() };
        let cone = crate::content::ConeContent { half_angle_degrees: 20, range_m: 8 };
        // It looks along +z.
        let beam = Beam::new(cone, 13, &eye, 0, 0);
        let pairs = |sideways: f32, ahead: f32| {
            let samples = [0, 1].map(|place| {
                let seen = [sideways + 0.001 * place as f32, 0.0, ahead];
                MorkLightSample { surface: SLOPE_SAMPLE, seen, place, ground: 1, ..MorkLightSample::default() }
            });
            let mut out = MorkLightCheck::default();
            // No walk of the sim's gets to them: `check.beamed` is dark.
            find_steps(&check, &mut out, &frame, &samples, 1.6, |sample| {
                in_a_beam(std::iter::once(beam), &frame.eye, sample)
            });
            out.ground_pairs
        };
        let edge = 4.0 * 20.0_f32.to_radians().tan();
        assert_eq!([pairs(0.0, 4.0), pairs(edge + 0.01, 4.0), pairs(0.0, 7.9)], [0; 3], "in it, by it and at its end");
        assert_eq!(
            [pairs(edge + 1.0, 4.0), pairs(0.0, 8.1), pairs(0.0, -1.0)],
            [1; 3],
            "beside it, past it and behind"
        );
    }

    /// A pixel on a slant's slope is held to the brighter of the voxels over and before the slant, whichever way it
    /// rises, and beams walk to it from just off the slope.
    #[test]
    fn a_slant_s_pixel_is_judged_by_the_voxels_over_and_before_it() {
        const CURVE: f32 = 1.6;
        const AT: [i32; 3] = [6, 6, 6];
        let (table, [slant, ..]) = shaped_blocks();
        let lamp = test_block("lamp");
        let sky = SkyLevels { level: 0, floor: 0 };
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(1));
        let mut check = LightCheck::in_arena(&block.arena(), 1).expect("the block is the check's size");
        for (turns, lamp_over) in (0..4).flat_map(|turns| [false, true].map(|over| (turns, over))) {
            let uphill = Facing::of_turns(turns).expect("a quarter");
            let (axis, positive) = uphill.direction();
            let step = if positive { 1 } else { -1 };
            // A lamp three voxels over the slant, or three before it.
            let mut shines = AT;
            if lamp_over {
                shines[1] += 3;
            } else {
                shines[axis] -= 3 * step;
            }
            let mut judged = |own: Voxel, up: f64, drawn: Option<u8>| {
                let words = (0..VOLUME).map(|i| {
                    let (x, y, z) = local_xyz(i);
                    match [x, y, z].map(|c| c as i32) {
                        at if at == shines => lamp,
                        at if at == AT => own.bits(),
                        _ => AIR,
                    }
                });
                check.volume.begin(ChunkPos::new(0, 0, 0), [&OPEN_TOPS; NEIGHBOUR_COLUMNS]);
                check.volume.lay(neighbour(0, 0, 0), words, &table);
                check.volume.flood(&table);
                let level = |at: [i32; 3]| {
                    let v = check.volume.index_of(VoxelPos::new(at[0], at[1], at[2])).expect("near");
                    perceived(check.volume.light(v), sky)
                };
                let mut before = AT;
                before[axis] -= step;
                let (over, before) = (level([AT[0], AT[1] + 1, AT[2]]), level(before));
                assert_eq!(over > before, lamp_over, "{over} over it, {before} before it");
                let eye = MorkPosition::of_voxel_centre([AT[0] + 1, AT[1] + 5, AT[2] + 1]);
                let mut point = AT.map(|c| f64::from(c) + 0.5);
                point[1] = f64::from(AT[1]) + up;
                point[axis] = f64::from(AT[axis]) + if positive { up } else { 1.0 - up };
                let from = voxel_point(&eye, [0.0; 3]);
                let seen = std::array::from_fn(|k| ((point[k] - from[k]) / f64::from(VOXELS_PER_METRE)) as f32);
                let drawn = drawn.map_or(over.max(before), |less| over.max(before) - less);
                let light = (f32::from(drawn) / f32::from(MAX_LIGHT)).powf(CURVE);
                let surface = SLANT_SAMPLE + 2 * u32::from(turns);
                let sample = MorkLightSample { brightness: light, surface, seen, ..MorkLightSample::default() };
                assert_eq!((sample.shows(), surface), (Surface::Slant(uphill), mark_of(uphill)));
                let mut out = MorkLightCheck::default();
                let sim = Sim { check: &check, ground: None, sky, exponent: CURVE };
                judge(&sim, &mut out, &eye, sample, [0; 3]);
                let off = nudged_off_slant(&sample).map(|seen| {
                    let to = voxel_point(&eye, seen);
                    let moved: [f64; 3] = std::array::from_fn(|k| to[k] - point[k]);
                    // Out along the normal: as far up as down the slope's way.
                    (moved[1] * f64::sqrt(2.0), -moved[axis] * f64::from(step) * f64::sqrt(2.0), moved[2 - axis])
                });
                ((out.judged, out.skipped, out.darker), off)
            };
            let sloped = Voxel::new(slant, RampMode::Faced(uphill)).expect("a word");
            for up in [0.0, 0.3, 0.5, 0.9, 1.0] {
                let (said, off) = judged(sloped, up, None);
                assert_eq!(said, (1, 0, 0), "{uphill:?} at {up}: as lit as the brighter");
                let (out, down, across) = off.expect("on the slope");
                for (moved, wanted) in [(out, SIDE_NUDGE), (down, SIDE_NUDGE), (across, 0.0)] {
                    assert!((moved - wanted).abs() < 1e-5, "{uphill:?} at {up}: moved {moved} of {wanted}");
                }
            }
            assert_eq!(judged(sloped, 0.5, Some(1)).0, (1, 0, 1), "{uphill:?}: a level darker");
            let stone = Voxel::square(test_block("stone")).expect("a word");
            assert_eq!(judged(stone, 0.5, None).0, (0, 0, 0), "in a cube: neither judged nor left out");
        }
    }

    /// Trim over a slant lies in the slant's own voxel and is judged by the voxel over it, for too much light as well;
    /// in an open voxel it is judged as a slope is, and in a cube not at all.
    #[test]
    fn trim_s_pixel_is_judged_by_the_voxel_over_its_slant() {
        const CURVE: f32 = 1.6;
        const AT: [i32; 3] = [6, 6, 6];
        let (table, [slant, ..]) = shaped_blocks();
        let sky = SkyLevels { level: 0, floor: 0 };
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(1));
        let mut check = LightCheck::in_arena(&block.arena(), 1).expect("the block is the check's size");
        let sloped = Voxel::new(slant, RampMode::Faced(Facing::of_turns(0).expect("a quarter"))).expect("a word");
        let stone = Voxel::square(test_block("stone")).expect("a word");
        // A lamp three voxels over the block, whose light falls to `over`, and a level less in the block's place.
        let over = |check: &LightCheck, up: i32| {
            let v = check.volume.index_of(VoxelPos::new(AT[0], AT[1] + up, AT[2])).expect("near");
            i32::from(perceived(check.volume.light(v), sky))
        };
        for (own, up) in [(Some(sloped), Some(1)), (None, Some(0)), (Some(stone), None)] {
            let words = (0..VOLUME).map(|i| {
                let (x, y, z) = local_xyz(i);
                match [x, y, z].map(|c| c as i32) {
                    at if at == [AT[0], AT[1] + 3, AT[2]] => test_block("lamp"),
                    at if at == AT => own.map_or(AIR, Voxel::bits),
                    _ => AIR,
                }
            });
            check.volume.begin(ChunkPos::new(0, 0, 0), [&OPEN_TOPS; NEIGHBOUR_COLUMNS]);
            check.volume.lay(neighbour(0, 0, 0), words, &table);
            check.volume.flood(&table);
            let brightest = over(&check, 1);
            let judged = |drawn: i32| {
                let eye = MorkPosition::of_voxel_centre([AT[0] + 1, AT[1] + 5, AT[2] + 1]);
                let from = voxel_point(&eye, [0.0; 3]);
                let point = [0.5, 0.6, 0.5].map(f64::from);
                let seen = std::array::from_fn(|k| {
                    ((f64::from(AT[k]) + point[k] - from[k]) / f64::from(VOXELS_PER_METRE)) as f32
                });
                let light = (drawn as f32 / f32::from(MAX_LIGHT)).powf(CURVE);
                let sample =
                    MorkLightSample { brightness: light, seen, surface: TRIM_SAMPLE, ..MorkLightSample::default() };
                assert_eq!(sample.shows(), Surface::Trim);
                let mut out = MorkLightCheck::default();
                judge(&Sim { check: &check, ground: None, sky, exponent: CURVE }, &mut out, &eye, sample, [0; 3]);
                [out.trims, out.skipped_shut, out.darker_trims, out.brighter]
            };
            let Some(up) = up else {
                assert_eq!(judged(brightest), [0, 1, 0, 0], "in a cube");
                continue;
            };
            let level = over(&check, up);
            assert_eq!(judged(level), [1, 0, 0, 0], "{up}: as lit as the voxel");
            assert_eq!(judged(level - 1), [1, 0, 1, 0], "{up}: a level darker");
            assert_eq!(judged(brightest + 2), [1, 0, 0, 1], "{up}: brighter than any voxel round it");
        }
    }

    fn mark_of(uphill: Facing) -> u32 {
        SLANT_SAMPLE + 2 * u32::from(uphill.turns())
    }

    /// A pixel's brightness for `level` under the curve of `exponent`.
    fn bright(level: f32, exponent: f32) -> f32 {
        (level / f32::from(MAX_LIGHT)).powf(exponent)
    }

    /// A pixel's brightness comes back as the level it was drawn at whatever the pixel shows, down to the dimmest level
    /// and under a steep light curve, whose dim levels leave a brightness nothing but its last digits; and a tenth of a
    /// level less counts as darker, for what the pixel shows.
    #[test]
    fn a_dim_level_under_a_steep_curve_is_read_back_whatever_the_pixel_shows() {
        let slants = (0..4).map(|turns| Facing::of_turns(turns).expect("a quarter"));
        let marks = [
            (0, Surface::Fine),
            (ACTOR_SAMPLE, Surface::Actor),
            (COARSE_SAMPLE, Surface::Coarse),
            (SLOPE_SAMPLE, Surface::Slope),
            (PLANT_SAMPLE, Surface::Plant),
            (TRIM_SAMPLE, Surface::Trim),
        ];
        for (surface, shown) in marks.into_iter().chain(slants.map(|uphill| (mark_of(uphill), Surface::Slant(uphill))))
        {
            for exponent in [1.0, EXPONENT, 2.2, 3.0, 5.25, 8.0] {
                for level in 1..=MAX_LIGHT {
                    let darker = |drawn: f32| {
                        let sample = MorkLightSample {
                            brightness: bright(drawn, exponent),
                            surface,
                            ..MorkLightSample::default()
                        };
                        assert_eq!(sample.shows(), shown);
                        let mut out = MorkLightCheck::default();
                        let voxel = VoxelPos::new(0, 0, 0);
                        out.hold(&sample, (level, voxel, false, false), drawn_level(sample.brightness, exponent));
                        [
                            out.darker,
                            out.darker_terrain,
                            out.darker_actors,
                            out.darker_plants,
                            out.darker_plants_beamed,
                            out.darker_trims,
                        ]
                    };
                    let level = f32::from(level);
                    assert_eq!(darker(level), [0; 6], "{shown:?} at {level} under {exponent}");
                    let [actor, plant, trim] =
                        [Surface::Actor, Surface::Plant, Surface::Trim].map(|kind| u32::from(shown == kind));
                    let counts = [1, 1 - actor - plant - trim, actor, plant, 0, trim];
                    assert_eq!(darker(level - 0.1), counts, "{shown:?} under {level} at {exponent}");
                }
            }
        }
    }

    const NIGHT: SkyLevels = SkyLevels { level: 0, floor: 0 };
    const EXPONENT: f32 = 1.6;

    /// Judges a pixel marked `mark` that shows `point`, seen from `eye` and drawn at `drawn`, among `blocks` and with
    /// `beam` on it: judged, skipped, darker, bounded, brighter.
    fn judged_among(
        check: &mut LightCheck,
        table: &crate::world::block::MorkBlockTable,
        blocks: impl Fn([i32; 3]) -> u16,
        seen: (&MorkPosition, [f64; 3]),
        pixel: (u32, f32),
        beam: BeamLevels,
    ) -> [u32; 5] {
        let out = counted_among(check, table, blocks, seen, pixel, beam);
        [out.judged, out.skipped, out.darker, out.bounded, out.brighter]
    }

    fn counted_among(
        check: &mut LightCheck,
        table: &crate::world::block::MorkBlockTable,
        blocks: impl Fn([i32; 3]) -> u16,
        (eye, point): (&MorkPosition, [f64; 3]),
        (mark, drawn): (u32, f32),
        beam: BeamLevels,
    ) -> MorkLightCheck {
        counted_on(None, check, table, blocks, (eye, point), (mark, drawn), beam)
    }

    /// As `counted_among`, on the faceted ground given if any.
    fn counted_on(
        ground: Option<&ChunkGround>,
        check: &mut LightCheck,
        table: &crate::world::block::MorkBlockTable,
        blocks: impl Fn([i32; 3]) -> u16,
        (eye, point): (&MorkPosition, [f64; 3]),
        (mark, drawn): (u32, f32),
        beam: BeamLevels,
    ) -> MorkLightCheck {
        let words = (0..VOLUME).map(|i| {
            let (x, y, z) = local_xyz(i);
            blocks([x, y, z].map(|c| c as i32))
        });
        check.volume.begin(ChunkPos::new(0, 0, 0), [&OPEN_TOPS; NEIGHBOUR_COLUMNS]);
        check.volume.lay(neighbour(0, 0, 0), words, table);
        check.volume.flood(table);
        let from = voxel_point(eye, [0.0; 3]);
        let seen = std::array::from_fn(|k| ((point[k] - from[k]) / f64::from(VOXELS_PER_METRE)) as f32);
        let sample =
            MorkLightSample { brightness: bright(drawn, EXPONENT), surface: mark, seen, ..MorkLightSample::default() };
        let mut out = MorkLightCheck::default();
        judge(&Sim { check, ground, sky: NIGHT, exponent: EXPONENT }, &mut out, eye, sample, beam);
        assert_eq!(out.brighter > 0, out.most_over > LEVEL_TOLERANCE);
        assert_eq!(out.skipped, out.skipped_by_edge + out.skipped_edge_on + out.skipped_shut);
        assert_eq!(out.slopes, if mark >= SLANT_SAMPLE { out.bounded } else { 0 });
        out
    }

    /// A slope drawn where no slant lies so, as by a mesh of blocks since changed or a slant turned wrong, is a wrong
    /// picture and not a pixel left out: over open air, in a cube and in a slant of another way, or off its own slant's
    /// slope.
    #[test]
    fn a_slope_with_no_slant_of_its_own_is_counted_as_that() {
        const AT: [i32; 3] = [7, 7, 7];
        let (table, [slant, ..]) = shaped_blocks();
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(1));
        let mut check = LightCheck::in_arena(&block.arena(), 1).expect("the block is the check's size");
        let eye = MorkPosition::of_voxel_centre([8, 12, 5]);
        let way = |turns| Facing::of_turns(turns).expect("a quarter");
        let lying = |turns| Voxel::new(slant, RampMode::Faced(way(turns))).expect("a word").bits();
        for (own, up, stray) in [
            (AIR, 0.5, 1),
            (test_block("stone"), 0.5, 1),
            (lying(1), 0.5, 1),
            (lying(2), 0.5, 1),
            (lying(3), 0.5, 1),
            (lying(0), 0.6, 1),
            (lying(0), 0.5, 0),
        ] {
            let blocks = |at: [i32; 3]| if at == AT { own } else { AIR };
            let pixel = (mark_of(way(0)), 0.0);
            let out = counted_among(&mut check, &table, blocks, (&eye, [7.5, 7.0 + up, 7.5]), pixel, [0; 3]);
            assert_eq!([out.no_slant, out.judged, out.skipped], [stray, 1 - stray, 0], "{own:#x} at {up}");
            assert_eq!(out.no_slant_voxel, if stray == 1 { AT } else { [0; 3] });
        }
    }

    /// What is not judged is counted by why: a point by two sides at once, a side whose plane goes through the eye, and
    /// a coarse face with stone on both its sides.
    #[test]
    fn a_pixel_left_out_is_counted_by_why() {
        const AT: [i32; 3] = [7, 7, 7];
        let (table, _) = shaped_blocks();
        let stone = test_block("stone");
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(1));
        let mut check = LightCheck::in_arena(&block.arena(), 1).expect("the block is the check's size");
        let blocks = |at: [i32; 3]| if at == AT || at == [7, 8, 7] { stone } else { AIR };
        let eye = MorkPosition::of_voxel_centre([4, 9, 5]);
        for (point, mark, why) in [
            ([7.0, 7.5, 7.0], 0, [1, 0, 0]),
            ([7.5, 9.5, 7.0], 0, [0, 0, 0]),
            ([4.5, 7.5, 7.5], 0, [0, 0, 0]),
            ([7.5, 7.5, 5.0], 0, [0, 0, 0]),
            ([7.5, 8.0, 7.5], COARSE_SAMPLE, [0, 0, 1]),
        ] {
            let out = counted_among(&mut check, &table, blocks, (&eye, point), (mark, 0.0), [0; 3]);
            let said = [out.skipped_by_edge, out.skipped_edge_on, out.skipped_shut];
            assert_eq!((said, out.judged), (why, u32::from(why == [0; 3])), "{point:?}");
        }
        // The eye half a voxel lower is as high as the top of the stone.
        let mut level = eye;
        level.offset[1] -= 0.5 / VOXELS_PER_METRE as f32;
        let out = counted_among(&mut check, &table, blocks, (&level, [7.5, 9.0, 7.5]), (0, 0.0), [0; 3]);
        assert_eq!([out.skipped_by_edge, out.skipped_edge_on, out.skipped_shut, out.judged], [0, 1, 0, 0]);
    }

    /// A fine face with a cube right before it, as one left of blocks since changed, is a wrong picture and not a pixel
    /// left out. Before natural ground, which may fill its shut voxel in part only, it is held to the voxel over that, and
    /// left out where that is shut too.
    #[test]
    fn a_face_with_a_cube_before_it_is_counted_as_that() {
        const OVER: [i32; 3] = [7, 8, 7];
        let (table, _) = shaped_blocks();
        let stone = test_block("stone");
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(1));
        let mut check = LightCheck::in_arena(&block.arena(), 1).expect("the block is the check's size");
        let eye = MorkPosition::of_voxel_centre([4, 12, 5]);
        let ground = |mark: Option<Mark>| {
            let mut ground = ChunkGround::new([0; NODES]);
            ground.set_mark(OVER.map(|at| at as usize), mark);
            ground
        };
        let (natural, cube) = (ground(None), ground(Some(Mark::Whole)));
        for (ground, over, above, [buried, skipped, judged]) in [
            (None, stone, AIR, [1, 0, 0]),
            (Some(&cube), stone, AIR, [1, 0, 0]),
            (Some(&natural), stone, AIR, [0, 0, 1]),
            (Some(&natural), stone, stone, [0, 1, 0]),
            (Some(&natural), AIR, AIR, [0, 0, 1]),
            (None, AIR, AIR, [0, 0, 1]),
        ] {
            let blocks = |at: [i32; 3]| match at {
                [7, 7, 7] => stone,
                OVER => over,
                [7, 9, 7] => above,
                _ => AIR,
            };
            // On the side between the two, and within the upper one, where no face lies at all.
            for point in [[7.5, 8.0, 7.5], [7.5, 8.5, 7.5]] {
                let out = counted_on(ground, &mut check, &table, blocks, (&eye, point), (0, 0.0), [0; 3]);
                assert_eq!([out.buried, out.skipped_shut, out.judged], [buried, skipped, judged], "{point:?}");
                assert_eq!(out.skipped, skipped);
                assert_eq!(out.buried_voxel, if buried == 1 { OVER } else { [0; 3] });
            }
        }
    }

    /// Natural ground, drawn through the voxels it shuts, is held there to the light of the voxel over it.
    #[test]
    fn ground_in_its_own_shut_voxel_is_held_to_the_voxel_over_it() {
        let (table, _) = shaped_blocks();
        let (stone, lamp) = (test_block("stone"), test_block("lamp"));
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(1));
        let mut check = LightCheck::in_arena(&block.arena(), 1).expect("the block is the check's size");
        let gives = f32::from(table.blocks[usize::from(lamp)].emission);
        let eye = MorkPosition::of_voxel_centre([4, 12, 5]);
        let natural = ChunkGround::new([0; NODES]);
        // Two voxels under the lamp is the voxel over the ground's, and a voxel along the ground is a level darker.
        let blocks = |[x, y, z]: [i32; 3]| match y {
            10 if [x, z] == [7, 7] => lamp,
            ..8 => stone,
            _ => AIR,
        };
        for (at, level) in [([7.5, 7.7, 7.5], gives - 2.0), ([8.5, 7.2, 7.5], gives - 3.0)] {
            for (drawn, darker) in [(level, 0), (level - 1.0, 1)] {
                let pixel = (SLOPE_SAMPLE, drawn);
                let out = counted_on(Some(&natural), &mut check, &table, blocks, (&eye, at), pixel, [0; 3]);
                assert_eq!([out.judged, out.skipped, out.darker], [1, 0, darker], "{at:?} drawn at {drawn}");
            }
        }
        // So is the strip of a block's face over it, which looks into the voxel it shuts.
        let walled = |[x, y, z]: [i32; 3]| if x == 8 && y < 9 { stone } else { blocks([x, y, z]) };
        for (up, strips) in [(7.7, 1), (8.3, 0)] {
            for (drawn, darker) in [(gives - 2.0, 0), (gives - 3.0, 1)] {
                let out =
                    counted_on(Some(&natural), &mut check, &table, walled, (&eye, [8.0, up, 7.5]), (0, drawn), [0; 3]);
                let counts = [out.judged, out.skipped, out.darker, out.strips, out.strips_carried];
                assert_eq!(counts, [1, 0, darker, strips, 0], "at {up}, drawn at {drawn}");
            }
        }
        // Deeper in there is no ground to see, and nothing to hold it to.
        let deep = (SLOPE_SAMPLE, 0.0);
        let out = counted_on(Some(&natural), &mut check, &table, blocks, (&eye, [7.5, 6.5, 7.5]), deep, [0; 3]);
        assert_eq!([out.judged, out.skipped_shut], [0, 1]);
    }

    /// `at` as many voxels uphill, up and along the axis across the slope as `by` says.
    fn off(at: [i32; 3], uphill: Facing, by: [i32; 3]) -> [i32; 3] {
        let (axis, positive) = uphill.direction();
        let mut to = at;
        to[axis] += if positive { by[0] } else { -by[0] };
        to[1] += by[1];
        to[2 - axis] += by[2];
        to
    }

    /// Light behind a wall at a slope's foot must not be drawn on the slope, whichever way it rises: not a lamp's in a
    /// hand, and not a torch's past what the walk gives. Without the wall the same light is right.
    #[test]
    fn a_slant_s_pixel_is_no_brighter_than_what_reaches_it() {
        const AT: [i32; 3] = [7, 7, 7];
        let (table, [slant, ..]) = shaped_blocks();
        let stone = test_block("stone");
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(1));
        let mut check = LightCheck::in_arena(&block.arena(), 1).expect("the block is the check's size");
        for uphill in (0..4).map(|turns| Facing::of_turns(turns).expect("a quarter")) {
            let sloped = Voxel::new(slant, RampMode::Faced(uphill)).expect("a word");
            // The lamp, two voxels off its foot and one down, and the light it gives on its own side of the wall.
            let lamp = off(AT, uphill, [-2, -1, 0]);
            let (axis, positive) = uphill.direction();
            check.carriers = 1;
            check.corners[0] = carried_corner(VoxelPos::new(lamp[0], lamp[1], lamp[2]));
            for walled in [false, true] {
                let level = |at: [i32; 3]| {
                    let along = if positive { at[axis] - AT[axis] } else { AT[axis] - at[axis] };
                    let away: i32 = (0..3).map(|k| (at[k] - lamp[k]).abs()).sum();
                    if at == AT || walled && along >= -1 { 0 } else { (13 - away).max(0) as u8 }
                };
                let corner = check.corners[0];
                for y in 0..CARRIED_GRID_SIDE {
                    for z in 0..CARRIED_GRID_SIDE {
                        for x in 0..CARRIED_GRID_SIDE {
                            let at = [corner.x + x as i32, corner.y + y as i32, corner.z + z as i32];
                            check.grids[grid_index(x, y, z)] = level(at);
                        }
                    }
                }
                let blocks = |at: [i32; 3]| {
                    let foot = off(AT, uphill, [-1, 0, 0])[axis];
                    if at == AT {
                        sloped.bits()
                    } else if walled && at[axis] == foot {
                        stone
                    } else {
                        AIR
                    }
                };
                let above = off(AT, uphill, [-1, 5, 1]);
                let eye = MorkPosition::of_voxel_centre(above);
                let point = AT.map(|c| f64::from(c) + 0.5);
                let mut said = |drawn: f32, beam: BeamLevels| {
                    judged_among(&mut check, &table, blocks, (&eye, point), (mark_of(uphill), drawn), beam)
                };
                if walled {
                    assert_eq!(said(0.9, [0; 3]), [1, 0, 0, 1, 0], "{uphill:?}: dark behind the wall");
                    assert_eq!(said(12.0, [0; 3]), [1, 0, 0, 1, 1], "{uphill:?}: lit through the wall");
                    // A torch's level is drawn unrounded.
                    assert_eq!(said(8.9, [8, 8, 9]), [1, 0, 0, 1, 0], "{uphill:?}: by a torch");
                    assert_eq!(said(9.5, [8, 8, 9]), [1, 0, 0, 1, 1], "{uphill:?}: past the torch");
                } else {
                    assert_eq!(said(11.0, [0; 3]), [1, 0, 0, 1, 0], "{uphill:?}: lit from its foot");
                    assert_eq!(said(9.0, [0; 3])[2], 1, "{uphill:?}: darker than what reaches it");
                }
            }
        }
    }

    /// A slope shut in over it and before it, and a wall that looks into such a slant, can still be lit from the side a
    /// torch shines in by: they are held to its light, no darker and no brighter, and to the dark without it.
    #[test]
    fn a_slant_shut_in_but_for_its_side_is_judged_both_ways() {
        const AT: [i32; 3] = [7, 7, 7];
        let (table, [slant, ..]) = shaped_blocks();
        let stone = test_block("stone");
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(1));
        let mut check = LightCheck::in_arena(&block.arena(), 1).expect("the block is the check's size");
        for uphill in (0..4).map(|turns| Facing::of_turns(turns).expect("a quarter")) {
            let sloped = Voxel::new(slant, RampMode::Faced(uphill)).expect("a word");
            let blocks = |at: [i32; 3]| {
                let shut = [[0, 1, 0], [-1, 0, 0], [0, 0, 1]].map(|by| off(AT, uphill, by));
                if at == AT {
                    sloped.bits()
                } else if shut.contains(&at) {
                    stone
                } else {
                    AIR
                }
            };
            let across = 2 - uphill.direction().0;
            let on_slope = AT.map(|c| f64::from(c) + 0.5);
            let mut on_wall = on_slope;
            on_wall[1] += 0.3;
            on_wall[across] = f64::from(AT[across]) + 1.0;
            // In by the open side.
            let eye = MorkPosition::of_voxel_centre(off(AT, uphill, [-1, 1, -4]));
            for (mark, point) in [(mark_of(uphill), on_slope), (0, on_wall)] {
                let mut said = |drawn: f32, beam: BeamLevels| {
                    judged_among(&mut check, &table, blocks, (&eye, point), (mark, drawn), beam)
                };
                assert_eq!(said(8.5, [8, 8, 9]), [1, 0, 0, 1, 0], "{uphill:?} {mark}: as lit as by the torch");
                assert_eq!(said(6.0, [8, 8, 9]), [1, 0, 1, 1, 0], "{uphill:?} {mark}: darker");
                assert_eq!(said(9.5, [8, 8, 9]), [1, 0, 0, 1, 1], "{uphill:?} {mark}: brighter");
                assert_eq!(said(0.0, [0; 3]), [1, 0, 0, 1, 0], "{uphill:?} {mark}: dark without it");
                assert_eq!(said(2.0, [0; 3]), [1, 0, 0, 1, 1], "{uphill:?} {mark}: lit by nothing");
            }
        }
    }

    /// Two lamps in hands that each light another side of a wall seen past a slant: its middle is held to the brighter
    /// of the two as each is blended there, not to a blend of the brightest of both.
    #[test]
    fn two_lamps_on_a_wall_past_a_slant_are_judged_each_by_itself() {
        const AT: [i32; 3] = [7, 7, 7];
        const LEVEL: u8 = 10;
        let (table, [slant, ..]) = shaped_blocks();
        let stone = test_block("stone");
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(1));
        let mut check = LightCheck::in_arena(&block.arena(), 1).expect("the block is the check's size");
        for uphill in (0..4).map(|turns| Facing::of_turns(turns).expect("a quarter")) {
            let sloped = Voxel::new(slant, RampMode::Faced(uphill)).expect("a word");
            let blocks = |at: [i32; 3]| match at {
                at if at == AT => sloped.bits(),
                at if at == off(AT, uphill, [0, 0, 1]) => stone,
                _ => AIR,
            };
            let across = 2 - uphill.direction().0;
            let mut point = AT.map(|c| f64::from(c) + 0.5);
            point[across] = f64::from(AT[across]) + 1.0;
            let eye = MorkPosition::of_voxel_centre(off(AT, uphill, [-2, 2, -3]));
            // The one lights what lies before the wall down the slope, the other what lies up it.
            check.carriers = 2;
            for (lamp, sign) in [(0, -1), (1, 1)] {
                let corner = carried_corner(VoxelPos::new(AT[0], AT[1], AT[2]));
                check.corners[lamp] = corner;
                let grid = &mut check.grids[lamp * CARRIED_GRID_VOXELS..][..CARRIED_GRID_VOXELS];
                grid.fill(0);
                for up in -1..=1 {
                    let [x, y, z] = off(AT, uphill, [sign, up, 0]);
                    grid[grid_index((x - corner.x) as usize, (y - corner.y) as usize, (z - corner.z) as usize)] = LEVEL;
                }
            }
            let mut said = |drawn: f32| judged_among(&mut check, &table, blocks, (&eye, point), (0, drawn), [0; 3]);
            // At the middle each lamp's own blend, and so the brighter of the two, is half its level.
            assert_eq!(said(f32::from(LEVEL) / 2.0), [1, 0, 0, 1, 0], "{uphill:?}: as the shader draws it");
            assert_eq!(said(f32::from(LEVEL) + 1.1)[4], 1, "{uphill:?}: brighter than either");
        }
    }

    /// One lamp whose light is all round such a wall holds every corner of it, whatever a dimmer one does.
    #[test]
    fn a_lamp_all_round_a_wall_past_a_slant_is_its_least() {
        const AT: [i32; 3] = [7, 7, 7];
        let (table, [slant, ..]) = shaped_blocks();
        let stone = test_block("stone");
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(1));
        let mut check = LightCheck::in_arena(&block.arena(), 1).expect("the block is the check's size");
        let uphill = Facing::of_turns(1).expect("+x");
        let sloped = Voxel::new(slant, RampMode::Faced(uphill)).expect("a word");
        let blocks = |at: [i32; 3]| match at {
            at if at == AT => sloped.bits(),
            at if at == off(AT, uphill, [0, 0, 1]) => stone,
            _ => AIR,
        };
        let point = [7.5, 7.5, 8.0];
        let eye = MorkPosition::of_voxel_centre(off(AT, uphill, [-2, 2, -3]));
        check.carriers = 2;
        for (lamp, level) in [(0, 4), (1, 10)] {
            check.corners[lamp] = carried_corner(VoxelPos::new(AT[0], AT[1], AT[2]));
            check.grids[lamp * CARRIED_GRID_VOXELS..][..CARRIED_GRID_VOXELS].fill(level);
        }
        let mut said = |drawn: f32| judged_among(&mut check, &table, blocks, (&eye, point), (0, drawn), [0; 3]);
        assert_eq!(said(10.0), [1, 0, 0, 1, 0]);
        assert_eq!(said(8.0), [1, 0, 1, 1, 0], "darker than the brighter lamp");
    }

    /// On the ridge of two slants a pixel is judged by the slope it was drawn as, not by the other that meets it there.
    #[test]
    fn a_pixel_on_a_ridge_is_judged_by_its_own_slope() {
        const AT: [i32; 3] = [7, 7, 7];
        let (table, [slant, ..]) = shaped_blocks();
        let lamp = test_block("lamp");
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(1));
        let mut check = LightCheck::in_arena(&block.arena(), 1).expect("the block is the check's size");
        for uphill in (0..4).map(|turns| Facing::of_turns(turns).expect("a quarter")) {
            let other = uphill.opposite();
            let blocks = |at: [i32; 3]| {
                let sloped = |way| Voxel::new(slant, RampMode::Faced(way)).expect("a word").bits();
                match at {
                    at if at == AT => sloped(uphill),
                    at if at == off(AT, uphill, [1, 0, 0]) => sloped(other),
                    at if at == off(AT, uphill, [-3, 0, 0]) => lamp,
                    _ => AIR,
                }
            };
            let (axis, positive) = uphill.direction();
            let mut point = AT.map(|c| f64::from(c) + 0.5);
            point[1] = f64::from(AT[1]) + 1.0;
            point[axis] = f64::from(AT[axis]) + f64::from(u8::from(positive));
            let eye = MorkPosition::of_voxel_centre(off(AT, uphill, [0, 5, 1]));
            let mut darker = |way: Facing, drawn: u8| {
                let pixel = (mark_of(way), f32::from(drawn));
                let said = judged_among(&mut check, &table, blocks, (&eye, point), pixel, [0; 3]);
                assert_eq!((said[0], said[1]), (1, 0), "{way:?}");
                said[2] == 1
            };
            let least = |way: Facing, darker: &mut dyn FnMut(Facing, u8) -> bool| {
                (0..=MAX_LIGHT).find(|&drawn| !darker(way, drawn)).expect("full light is never darker")
            };
            let (own, far) = (least(uphill, &mut darker), least(other, &mut darker));
            assert!(own > far && far > 0, "{uphill:?}: {own} by the lamp, {far} past the ridge");
        }
    }

    /// A slope whose plane goes through the eye has no area to draw: what pixels it still gets are judged by nothing, and
    /// from a voxel over that plane they are.
    #[test]
    fn a_slope_seen_edge_on_is_skipped() {
        const AT: [i32; 3] = [7, 7, 7];
        let (table, [slant, ..]) = shaped_blocks();
        let lamp = test_block("lamp");
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(1));
        let mut check = LightCheck::in_arena(&block.arena(), 1).expect("the block is the check's size");
        for uphill in (0..4).map(|turns| Facing::of_turns(turns).expect("a quarter")) {
            let sloped = Voxel::new(slant, RampMode::Faced(uphill)).expect("a word");
            let blocks = |at: [i32; 3]| match at {
                at if at == AT => sloped.bits(),
                at if at == off(AT, uphill, [0, 4, 0]) => lamp,
                _ => AIR,
            };
            let point = AT.map(|c| f64::from(c) + 0.5);
            for (up, said) in [(-3, [0, 1, 0, 0, 0]), (-2, [1, 0, 1, 1, 0])] {
                let eye = MorkPosition::of_voxel_centre(off(AT, uphill, [-3, up, 1]));
                let drawn = (mark_of(uphill), 0.0);
                assert_eq!(judged_among(&mut check, &table, blocks, (&eye, point), drawn, [0; 3]), said, "{uphill:?}");
            }
        }
    }

    /// A wall beside a slant, seen over its slope, was judged by nothing, the slant's voxel being shut: it is held to the
    /// light over the slant and before it, and to no more than reaches it.
    #[test]
    fn a_wall_seen_past_a_slant_is_judged_both_ways() {
        const AT: [i32; 3] = [7, 7, 7];
        let (table, [slant, ..]) = shaped_blocks();
        let (stone, lamp) = (test_block("stone"), test_block("lamp"));
        let mut block = crate::actors::arena::OwnedBlock::new(LightCheck::bytes(1));
        let mut check = LightCheck::in_arena(&block.arena(), 1).expect("the block is the check's size");
        for uphill in (0..4).map(|turns| Facing::of_turns(turns).expect("a quarter")) {
            let sloped = Voxel::new(slant, RampMode::Faced(uphill)).expect("a word");
            for (wall, side) in [([0, 0, 1], true), ([0, 0, -1], false)] {
                let blocks = |at: [i32; 3]| match at {
                    at if at == AT => sloped.bits(),
                    at if at == off(AT, uphill, wall) => stone,
                    at if at == off(AT, uphill, [0, 4, 0]) => lamp,
                    _ => AIR,
                };
                let across = 2 - uphill.direction().0;
                let mut point = AT.map(|c| f64::from(c) + 0.5);
                point[1] += 0.3;
                point[across] = f64::from(AT[across]) + f64::from(u8::from(side));
                let eye = MorkPosition::of_voxel_centre(off(AT, uphill, [-1, 4, -2 * wall[2]]));
                let mut said = |drawn: f32| judged_among(&mut check, &table, blocks, (&eye, point), (0, drawn), [0; 3]);
                let least = (0..=MAX_LIGHT).find(|&drawn| said(f32::from(drawn))[2] == 0).expect("some level");
                assert!(least > 5, "{uphill:?}: {least}, the lamp's light over the slant");
                assert_eq!(said(f32::from(least)), [1, 0, 0, 1, 0], "{uphill:?}: as lit as over the slant");
                assert_eq!(said(f32::from(least) - 1.0), [1, 0, 1, 1, 0], "{uphill:?}: a level darker");
                assert_eq!(said(f32::from(least) + 1.1), [1, 0, 0, 1, 1], "{uphill:?}: brighter than any of it");
            }
        }
    }
}
