//! The never-darker check on the GPU (D-YFHP4XFISQ2KNXGW, D-DN5S2O3ILYK6OQWP,
//! D-3X5JCTHQJTKKMLS6): a check run's picture, read back pixel by pixel as the light each pixel's
//! colour is built from, the point it shows, and on an actor the drawn row and bone, judged
//! against the sim's light found afresh from the replica, never from what the picture drew. Each
//! chunk's neighbourhood, carried light's grid and flashlight's opacity box are rebuilt afresh;
//! under a flashlight an actor's pixel is held where the walk to its part's middle is clear, and
//! published limb-shade records are checked apart. Only a settled frame is judged, so the replica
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
use crate::session::{BLOCK_ALIGNMENT, LIGHT_SLOTS, NO_SLOT, OPEN_TOPS};
use crate::world::chunk;
use crate::world::cone::{BEAM_BOX_CHUNKS, BEAM_BOX_WORDS, BeamChunk, OpacityBox, OpacityBoxWriter, proof_from};
use crate::world::coords::{EDGE, VOXELS_PER_METRE};
use crate::world::light::{
    ActorBox, CARRIED_GRID_SIDE, CARRIED_GRID_VOXELS, ColumnTops, LightVolume, MAX_LIGHT, SkyLevels, Store,
    carried_corner, grid_index, perceived, perceived_with,
};
use crate::world::{ChunkPos, VoxelPos};

use super::{NO_ENTRY, Replica};

/// How far below the sim's level a pixel may be drawn and pass: float noise between the shader's
/// level and the sim's whole one, as the spike's check allowed.
pub const LEVEL_TOLERANCE: f32 = 0.02;

/// How near a voxel's side, in voxels, a point is too near to say which voxel it shows; and how near
/// a side's plane the eye is to see that side edge-on.
pub const EDGE_MARGIN: f64 = 0.01;

/// What an actor's fragment stage adds to its brightness, which marks the pixel a surface inside a
/// voxel: unlike terrain's faces it is not nudged off a voxel's side, so the check judges it at its
/// own point, and under a flashlight where the walk to its part's middle is clear
/// (D-3X5JCTHQJTKKMLS6).
pub const ACTOR_SAMPLE: f32 = 2.0;

/// What terrain's fragment stage adds to its brightness where the face is meshed coarse: a coarse
/// face is lit by its front cell and by the open voxels of its own cell reached from the face
/// without crossing an opaque block, so it is judged against the brighter open voxel adjoining it.
pub const COARSE_SAMPLE: f32 = 4.0;

/// What terrain's fragment stage adds to its brightness where the pixel is of a slope inside its
/// voxel: the point it shows is lit as it is, from the voxel it lies in, so it is judged there.
pub const SLOPE_SAMPLE: f32 = 6.0;

/// How near a voxel's side, in voxels, rounding leaves in question which voxel a slope's point is in.
const SLOPE_MARGIN: f64 = 1.0 / 1024.0;

/// What a pixel shows, as the mark added to its brightness says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Surface {
    /// A fine face of terrain, lit from the voxel in front of it.
    Fine,
    /// A face of terrain meshed coarse, lit by its front cell and the open voxels of its own cell
    /// reached from the face without crossing an opaque block.
    Coarse,
    /// A surface inside an actor's voxel.
    Actor,
    /// A surface of terrain inside an open voxel: a slope off the voxel lattice.
    Slope,
}

/// One pixel of a check run's picture: the brightest channel of the light its colour is built
/// from, before the shading by facing, linear, under the frame's light curve, `ACTOR_SAMPLE` more
/// for an actor's surface, `COARSE_SAMPLE` more for a coarse face and `SLOPE_SAMPLE` more for a
/// slope inside its voxel; the point it shows, in metres from the eye; and, when it shows an
/// actor's surface, the drawn row and bone it came from.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkLightSample {
    pub brightness: f32,
    pub seen: [f32; 3],
    pub actor_row: u32,
    pub actor_bone: u32,
}

impl MorkLightSample {
    fn surface(&self) -> Surface {
        if self.brightness >= SLOPE_SAMPLE {
            Surface::Slope
        } else if self.brightness >= COARSE_SAMPLE {
            Surface::Coarse
        } else if self.brightness >= ACTOR_SAMPLE {
            Surface::Actor
        } else {
            Surface::Fine
        }
    }

    /// Whether the pixel shows an actor's surface.
    fn is_actor(&self) -> bool {
        self.surface() == Surface::Actor
    }

    /// Whether the pixel shows a voxel's side, lit from a voxel beside it, rather than a surface
    /// inside a voxel, lit where it is.
    fn on_side(&self) -> bool {
        matches!(self.surface(), Surface::Fine | Surface::Coarse)
    }

    /// The light's brightness, 0 to 1, whatever surface it is on.
    fn light(&self) -> f32 {
        self.brightness
            - match self.surface() {
                Surface::Fine => 0.0,
                Surface::Coarse => COARSE_SAMPLE,
                Surface::Actor => ACTOR_SAMPLE,
                Surface::Slope => SLOPE_SAMPLE,
            }
    }
}

/// The frame a check run's picture was drawn from: where the eye was, and the view's
/// `settle_epoch` and `clock_tick`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkLightFrame {
    pub eye: MorkPosition,
    pub settle_epoch: u64,
    pub clock_tick: u64,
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
    /// Pixels too near a voxel's edge to say which voxel they show, or showing none that is open.
    pub skipped: u32,
    /// Pixels in a chunk the client does not hold.
    pub outside: u32,
    /// Pixels drawn darker than the sim by more than `LEVEL_TOLERANCE`.
    pub darker: u32,
    /// Published limb-shade bits found 0 where a fresh walk to the bone's middle is clear.
    pub bad_records: u32,
    /// The most levels a pixel was drawn below the sim, and the voxel it showed.
    pub worst: f32,
    pub worst_voxel: [i32; 3],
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
    beamed: &'a mut [BeamSides],
}

/// The level the beams give a point on a voxel's side when walked to from in front of the side, which
/// is the eye's, and from behind it; both are the level at the point itself where it is on no side.
type BeamSides = [u8; 2];

impl<'a> LightCheck<'a> {
    pub fn in_arena(arena: &Arena<'a>, pixels: u32) -> Result<Self, Full> {
        let Oracle { volume, actor_box, grids, corners, box_words } = Oracle::in_arena(arena)?;
        let order = arena.slice(pixels as usize, Order::default())?;
        let beamed = arena.slice(pixels as usize, [0; 2])?;
        Ok(Self { order, volume, actor_box, grids, corners, carriers: 0, box_words, beamed })
    }

    /// The bytes it takes of a block, at the block alignment: the oracle's, measured, and what grows
    /// with the picture laid past them, counted rather than measured.
    pub fn bytes(pixels: u32) -> usize {
        let oracle = Arena::measure(|arena| Oracle::in_arena(arena).map(drop)).expect("the heap makes any buffer");
        let pixels = pixels as usize;
        oracle
            + (pixels * size_of::<Order>()).next_multiple_of(BLOCK_ALIGNMENT)
            + (pixels * size_of::<BeamSides>()).next_multiple_of(BLOCK_ALIGNMENT)
    }

    /// The carried level at `v`: the brightest of the grids there.
    fn carried(&self, v: VoxelPos) -> u8 {
        let side = CARRIED_GRID_SIDE as i32;
        self.corners[..self.carriers].iter().enumerate().fold(0, |most, (at, corner)| {
            let [x, y, z] = [v.x - corner.x, v.y - corner.y, v.z - corner.z];
            if [x, y, z].iter().all(|&d| (0..side).contains(&d)) {
                let grid = &self.grids[at * CARRIED_GRID_VOXELS..];
                most.max(grid[grid_index(x as usize, y as usize, z as usize)])
            } else {
                most
            }
        })
    }
}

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
        let fits = samples.len() <= check.order.len();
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
        let mut from = 0;
        while from < samples.len() {
            let chunk = check.order[from].chunk;
            let to = from + check.order[from..samples.len()].iter().take_while(|order| order.chunk == chunk).count();
            if self.flood_neighbourhood(&mut check.volume, ChunkPos::new(chunk[0], chunk[1], chunk[2])) {
                for at in from..to {
                    let index = check.order[at].index as usize;
                    judge(check, &mut out, &frame.eye, samples[index], check.beamed[index], sky, exponent);
                }
            } else {
                out.outside += (to - from) as u32;
            }
            from = to;
        }
        Ok(out)
    }

    /// Whether `sample` is a pixel the check can read: a light of 0 to 1, an actor's or not, a point
    /// within the view distance of the eye's chunk, one chunk over for the held volume's centre lagging it.
    fn within_view(&self, eye: &MorkPosition, sample: &MorkLightSample) -> bool {
        if !(0.0..=1.0).contains(&sample.light())
            || !sample.seen.iter().all(|d| d.is_finite() && d.abs() <= MAX_MOVE_METRES)
            || (sample.is_actor() && (sample.actor_row == u32::MAX || sample.actor_bone == u32::MAX))
        {
            return false;
        }
        let Some(within) = self.within else { return true };
        let point = voxel_point(eye, sample.seen);
        let chunks: [i32; 3] = std::array::from_fn(|axis| {
            let at = (point[axis].floor() as i32).div_euclid(EDGE as i32);
            (at - eye.chunk[axis]).abs()
        });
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
        levels.fill([0; 2]);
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
                    *entry = Some(BeamChunk { bytes, ground: faceted.then(|| self.api.ground(source)) });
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
                for (level, side) in levels.iter_mut().zip([Side::Front, Side::Behind]) {
                    let at = eye.moved(nudged_into(eye, sample, side)).ok_or(BadSamples)?;
                    *level = (*level).max(held.light_at(&beam, beam.point(&at)));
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
                volume.lay(n, chunk::blocks(bytes), table);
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

/// Judges one pixel, `sample` seen from `eye`, against the sim's light where it is: on a voxel's
/// side, the open voxel in front of it, or, for a face meshed coarse, the brighter of the two open ones
/// on either side, as it is lit by its front cell and by the open voxels of its own cell reached from
/// the face without crossing an opaque block (`Mesher::mesh_coarse`);
/// each has the level the beams give it from its side. Inside a voxel, as an actor's surface is, that
/// voxel's; a slope's, the least lit open voxel within `SLOPE_MARGIN` of its point. A side seen edge-on, its plane through the eye, is skipped: it has no area to draw, and the pixels a
/// rasterizer still gives it carry its corners' values extrapolated, its point and its light alike,
/// anywhere along its line. `beam` is the levels the beams give the point from each side.
fn judge(
    check: &LightCheck,
    out: &mut MorkLightCheck,
    eye: &MorkPosition,
    sample: MorkLightSample,
    beam: BeamSides,
    sky: SkyLevels,
    exponent: f32,
) {
    let point = voxel_point(eye, sample.seen);
    let near = |at: f64| {
        let part = at - at.floor();
        part < EDGE_MARGIN || part > 1.0 - EDGE_MARGIN
    };
    // A surface inside a voxel is on no side wherever its point lies: it is walked to as it is.
    let on: [bool; 3] = if sample.on_side() { point.map(near) } else { [false; 3] };
    let across = on.iter().filter(|&&on| on).count();
    let edge_on =
        (0..3).any(|axis| on[axis] && f64::from(sample.seen[axis]).abs() * f64::from(VOXELS_PER_METRE) < EDGE_MARGIN);
    if across > 1 || edge_on {
        out.skipped += 1;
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
    let coarse = sample.surface() == Surface::Coarse;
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
    let shown = if sample.surface() == Surface::Slope {
        // A slope lies inside one open voxel. Where rounding leaves that voxel in question the pixel
        // is held to the least lit open one of those it may be.
        let low = point.map(|at| (at - SLOPE_MARGIN).floor() as i32);
        let high = point.map(|at| (at + SLOPE_MARGIN).floor() as i32);
        (0..8)
            .filter_map(|which| {
                let at: [i32; 3] =
                    std::array::from_fn(|axis| if which >> axis & 1 == 0 { low[axis] } else { high[axis] });
                lit((VoxelPos::new(at[0], at[1], at[2]), beam[0]))
            })
            .min_by_key(|(level, ..)| *level)
    } else {
        candidates.into_iter().take(reads).flatten().filter_map(lit).max_by_key(|(level, ..)| *level)
    };
    let Some((level, voxel, by_carried, by_beam)) = shown else {
        out.skipped += 1;
        return;
    };
    out.coarse += u32::from(coarse);
    out.coarse_beamed += u32::from(coarse && by_beam);
    out.judged += 1;
    out.lit += u32::from(level > 0);
    out.carried += u32::from(by_carried);
    out.beamed += u32::from(by_beam);
    out.actors += u32::from(sample.is_actor());
    let shortfall = f32::from(level) - drawn_level(sample.light(), exponent);
    if shortfall > LEVEL_TOLERANCE {
        out.darker += 1;
    }
    if shortfall > out.worst {
        out.worst = shortfall;
        out.worst_voxel = [voxel.x, voxel.y, voxel.z];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::{test_block, test_shared};
    use crate::world::block::AIR;
    use crate::world::coords::{VOLUME, local_xyz};
    use crate::world::light::{NEIGHBOUR_COLUMNS, neighbour};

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
            MorkLightSample { brightness: light + SLOPE_SAMPLE, seen, ..MorkLightSample::default() }
        };
        let judged = |part: [f64; 3], drawn: u8| {
            let mut out = MorkLightCheck::default();
            let sky = SkyLevels { level: 0, floor: 0 };
            judge(&check, &mut out, &eye, sample(part, drawn), [0; 2], sky, CURVE);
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
}
