//! How far the slope model reads, and what bounds a ramp's run because of it.
//!
//! A cell's slope depends on the blocks within its run's reach, and everything that stands on or looks at
//! ground reads slopes at the far end of its own reach. So the reads add: a read at the farthest voxel a
//! consumer may reach needs the slope there, and the slope needs a run's more blocks sideways and
//! `READS_ABOVE_GROUND` above, none below. They are counted against the ring a player's step holds on this
//! ground (D-FS4X2H567FP33TL3), which is not widened for them, so what a run may be is what an actor kind's own
//! reads leave of it: they come from its habitus at the server's tick, not from the most any habitus may
//! state. A mob's step waits for less than the ring, only the box it can read (`StepBox`), which carries
//! the longest run the content has, so that the slopes under its farthest reads are held too.
//!
//! Distances are voxels past the faces of the chunk the actor's feet are in, counted as the number of
//! voxels a read enters past a face (a read of the voxel just past it is 1), from feet as far into the
//! chunk as they can be.
//!
//! - movement: the box, moved by a tick. A change of movement mode carries the velocity over, so every
//!   mode's speed counts, on the axes it moves along. Above, a grounded walker also lifts on both
//!   horizontal axes of one tick, and a jump does not stop either. A fall reads below, where a slope
//!   reads nothing.
//! - jump probes: the walk they start with, then boxes lifted as high as the kind's jump rises, never past
//!   the neighbourhood `movement::MAX_JUMP_NEIGHBOURHOOD_M` caps them at.
//! - aim: the reach from the eye, with the voxel it ends in (`build::aim` enters a voxel whose face lies
//!   exactly at the reach).
//!
//! Gameplay sight is not here, as nothing guarantees it held: its range is measured in three
//! dimensions from the eye, validation ties it to the sim's horizontal reach only, and a mob is
//! guaranteed its step's chunks, not a full ring. A slope it needs and does not hold is unheld ground,
//! which sight already takes for opaque (`Residency::opaque`): it depends on availability and
//! binds no cap.

use crate::actors::position::MorkPosition;
use crate::content::{MorkHabitus, STEP_REACH_CHUNKS};
use crate::movement::facets::{self, BodyBox, Room};
use crate::movement::{
    MAX_JUMP_NEIGHBOURHOOD_M, SKIN, fastest_across, fastest_down, fastest_up, jump_apex_y, rows_read, step_seconds,
};
use crate::world::coords::{CHUNK_EDGE_METRES, EDGE, VOXEL_METRES, VOXELS_PER_METRE};
use crate::world::{ChunkPos, ColumnPos};

/// A chunk's edge in voxels.
const CHUNK: u32 = EDGE as u32;

/// How far past the faces of a chunk a consumer reads, or is held, in voxels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beyond {
    /// Past a side face, whichever side.
    pub sideways: u32,
    /// Past the top face.
    pub above: u32,
}

impl Beyond {
    const fn all(voxels: u32) -> Self {
        Self { sideways: voxels, above: voxels }
    }
}

/// What reads the world around an actor, and how far.
#[derive(Clone, Copy, Debug)]
pub struct Consumer {
    pub name: &'static str,
    pub reads: Beyond,
}

/// How far past a face of its own chunk a step holds the world around an actor, in voxels.
#[allow(clippy::cast_sign_loss, reason = "STEP_REACH_CHUNKS is a small positive chunk count")]
const HELD_BEYOND_CHUNK: u32 = STEP_REACH_CHUNKS as u32 * CHUNK;

/// What a player's step on this ground waits for: the chunks within `STEP_REACH_CHUNKS` of the actor's own.
pub const HELD_BY_A_STEP: Beyond = Beyond::all(HELD_BEYOND_CHUNK);

/// The voxels a box enters that reaches `metres` past a face: any part of a voxel is one.
#[allow(
    clippy::float_arithmetic,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a bounded, positive length made voxels"
)]
fn voxels_overlapped(metres: f32) -> u32 {
    (metres * VOXELS_PER_METRE as f32).ceil() as u32
}

/// The voxels a line enters that ends `metres` past a face, the one whose face lies at its end among them.
#[allow(
    clippy::float_arithmetic,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a bounded, positive length made voxels"
)]
fn voxels_entered(metres: f32) -> u32 {
    (metres * VOXELS_PER_METRE as f32).floor() as u32 + 1
}

/// How far a tick's step and a mob's jump probe take a body's box from where its feet stand, in metres,
/// the one source of what `consumers` counts and what a `StepBox` holds.
#[derive(Clone, Copy)]
struct BodyReads {
    /// The box to each side, moved by a tick.
    sideways: f32,
    /// The box's top after it has lifted over a ledge along each horizontal axis, which one tick walks one
    /// after the other.
    lifted: f32,
    /// `lifted` and then a tick's rise.
    risen: f32,
    /// The top of the box a jump probe lifts to its apex, before the ring caps it.
    probed: f32,
}

#[allow(clippy::float_arithmetic, reason = "a habitus is in metres and seconds")]
fn body_reads(habitus: &MorkHabitus, tick_hz: u32) -> BodyReads {
    let MorkHabitus { step_height, radius, height, .. } = *habitus;
    let dt = step_seconds(tick_hz);
    let lifted = height + 2.0 * step_height;
    let (rise, _) = jump_apex_y(0.0, MAX_JUMP_NEIGHBOURHOOD_M, habitus, dt);
    BodyReads {
        sideways: radius + fastest_across(habitus) * dt,
        lifted,
        risen: lifted + fastest_up(habitus) * dt,
        probed: rise + height,
    }
}

/// The box around a mob's feet that moving can read, in metres: what its ground has to be held in before
/// it may be stepped. It takes a body of the kind wherever it stands, moving as fast as its habitus lets it
/// (`movement::held_to_speeds`), for the step itself, the jump probe and, for a kind that climbs, the ladder's
/// (obstruction checks read outside it). Where the content has a ramp, the blocks the slope under the farthest
/// voxel is worked out from are in it too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepBox {
    /// To each side.
    pub sideways_m: f32,
    /// Above the feet, apart from a jump probe.
    pub above_m: f32,
    /// Above the feet as a jump probe lifts, which never goes past the neighbourhood
    /// `movement::MAX_JUMP_NEIGHBOURHOOD_M` caps it at.
    pub probe_m: f32,
    /// Below the feet.
    pub below_m: f32,
    /// What a slope under the farthest voxel reads above it.
    pub slope_above_m: f32,
}

#[allow(
    clippy::float_arithmetic,
    clippy::cast_precision_loss,
    reason = "a habitus is in metres and seconds, and the counts are a few voxels"
)]
impl StepBox {
    /// The box of a kind of `habitus` at `tick_hz`, in a content whose longest ramp has `longest_run` cells.
    #[must_use]
    pub fn of(habitus: &MorkHabitus, tick_hz: u32, longest_run: u8) -> Self {
        let dt = step_seconds(tick_hz);
        let reads = body_reads(habitus, tick_hz);
        let mut read = Self {
            sideways_m: reads.sideways,
            above_m: reads.risen,
            probe_m: reads.probed,
            below_m: (fastest_down(habitus) * dt).max(3.0 * SKIN),
            slope_above_m: 0.0,
        };
        if let Some(part) = habitus.climbing() {
            // The panel a grab looks for lies along a line from the eyes; the run that holds the body lies
            // within the part's reach of its sides, and is read a tick's climb of rows up and down, and the
            // row under the feet's.
            let rows = rows_read(part, dt) as f32;
            read.sideways_m = read.sideways_m.max(habitus.radius + part.reach).max(habitus.reach);
            read.above_m = read.above_m.max(habitus.eye_height + habitus.reach).max(rows * VOXEL_METRES);
            read.below_m = read.below_m.max((rows + 1.0) * VOXEL_METRES).max(habitus.reach - habitus.eye_height);
        }
        if longest_run > 0 {
            read.sideways_m += f32::from(longest_run) * VOXEL_METRES;
            read.slope_above_m = READS_ABOVE_GROUND as f32 * VOXEL_METRES;
        }
        read
    }

    /// The box of a kind stepping on faceted ground at `tick_hz`, sized from `reach.most`,
    /// `reach.ray` and climbing rungs so every chunk `facets::step_jumping_actor` or
    /// `facets::step_actor` can read is held before the mob steps.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, reason = "reach is a few metres in 2^-20 m units")]
    pub fn of_faceted(reach: &facets::Reach, tick_hz: u32) -> Self {
        let habitus = reach.habitus();
        let body = BodyBox::new(habitus.radius, habitus.height);
        let Room { side, below, above } = reach.most;
        let mut side_u = body.radius + side[0].max(side[1]);
        let mut below_u = below;
        let mut above_u = body.height + above;
        if let Some(ray) = reach.ray {
            side_u = side_u.max(ray.sideways);
            below_u = below_u.max(ray.below);
            above_u = above_u.max(body.height + ray.above);
        }
        if let Some(part) = habitus.climbing() {
            let dt = step_seconds(tick_hz);
            let reach_u = (part.reach * facets::METRE as f32).ceil() as i32;
            let rows = rows_read(part, dt);
            // Match `facets::Reach::rung_bounds` (+2 grid units for slide rounding).
            side_u = side_u.max(body.radius + reach_u);
            below_u = below_u.max(reach_u.max((rows + 1) * facets::VOXEL + 2));
            above_u = above_u.max((body.height + reach_u).max((rows + 1) * facets::VOXEL));
        }
        // +1 grid unit covers the 0.5-unit snap when `feet_of` rounds `offset` onto the grid.
        let to_metres = |units: i32| units.saturating_add(1) as f32 / facets::METRE as f32;
        Self {
            sideways_m: to_metres(side_u),
            above_m: to_metres(above_u),
            probe_m: 0.0,
            below_m: to_metres(below_u),
            slope_above_m: 0.0,
        }
    }

    /// The lowest and the highest corner of the box of feet standing at `offset` within their chunk, in
    /// metres from that chunk's low corner.
    #[must_use]
    pub fn corners(&self, offset: [f32; 3]) -> ([f32; 3], [f32; 3]) {
        let [x, y, z] = offset;
        let probed = (y + self.probe_m).min(MAX_JUMP_NEIGHBOURHOOD_M - SKIN);
        let top = (y + self.above_m).max(probed) + self.slope_above_m;
        // A skin past the low sides, as a ray that ends on a face there enters the voxel behind it.
        let side = self.sideways_m + SKIN;
        ([x - side, y - self.below_m - SKIN, z - side], [x + self.sideways_m, top, z + self.sideways_m])
    }

    /// The lowest and the highest chunk, each inclusive, the box of a mob standing at `position` lies in.
    /// The tallest and fastest kinds content lets load read into the second chunk above their own, past the
    /// ring a player's step holds, so a mob of one waits for that chunk too.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, reason = "a few chunks either way of the body's own")]
    pub fn chunks(&self, position: &MorkPosition) -> (ChunkPos, ChunkPos) {
        let (low, high) = self.corners(position.offset);
        let chunk = |corner: [f32; 3]| {
            let [x, y, z] = std::array::from_fn(|axis| {
                position.chunk[axis] + (corner[axis] / CHUNK_EDGE_METRES as f32).floor() as i32
            });
            ChunkPos::new(x, y, z)
        };
        (chunk(low), chunk(high))
    }

    /// The lowest and highest chunk columns, each inclusive, whose standing plants may reach a
    /// body stepping at `position`: `sideways_m` widened by `facets::R_PLANT_MAX` (`1.5 m`) on x
    /// and z without widening [`Self::chunks`].
    #[must_use]
    #[allow(clippy::cast_possible_truncation, reason = "a few columns either way of the body's own")]
    pub fn plant_columns(&self, position: &MorkPosition) -> (ColumnPos, ColumnPos) {
        let extra = facets::R_PLANT_MAX as f32 / facets::METRE as f32;
        let [x, _, z] = position.offset;
        let low_side = self.sideways_m + SKIN + extra;
        let high_side = self.sideways_m + extra;
        let col = |axis: usize, edge_m: f32| position.chunk[axis] + (edge_m / CHUNK_EDGE_METRES as f32).floor() as i32;
        (
            ColumnPos::new(col(0, x - low_side), col(2, z - low_side)),
            ColumnPos::new(col(0, x + high_side), col(2, z + high_side)),
        )
    }
}

/// Everything that reads slopes at the far end of its own reach and is guaranteed what it reads, as far
/// as an actor of `habitus` takes each at `tick_hz`.
#[allow(clippy::float_arithmetic, reason = "a habitus is in metres and seconds")]
pub fn consumers(habitus: &MorkHabitus, tick_hz: u32) -> [Consumer; 3] {
    let MorkHabitus { eye_height, reach, .. } = *habitus;
    let reads = body_reads(habitus, tick_hz);
    let sideways = voxels_overlapped(reads.sideways);
    let neighbourhood_top = voxels_overlapped(MAX_JUMP_NEIGHBOURHOOD_M) - CHUNK;
    let probed = voxels_overlapped(reads.probed).min(neighbourhood_top);

    [
        Consumer { name: "movement", reads: Beyond { sideways, above: voxels_overlapped(reads.risen) } },
        Consumer {
            name: "jump probes",
            reads: Beyond { sideways, above: probed.max(voxels_overlapped(reads.lifted)) },
        },
        Consumer {
            name: "aim",
            reads: Beyond { sideways: voxels_entered(reach), above: voxels_entered(eye_height + reach) },
        },
    ]
}

/// The longest run the loaded actor kinds leave a ramp, in cells, and whose read binds it
/// (`ActorsContent::ramp_cap`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RampCap<'a> {
    pub cells: u8,
    /// The key of the kind that leaves the least, the first by key where several do.
    pub kind: &'a str,
    /// What the kind reads that far (`consumers`).
    pub consumer: &'static str,
}

/// The longest run an actor of `habitus` leaves at `tick_hz`, in cells, so that the slope under the
/// farthest voxel it reads needs nothing it is not held, and the consumer that leaves the least, the
/// first of those that do.
pub fn run_allowed(habitus: &MorkHabitus, tick_hz: u32) -> (u8, &'static str) {
    let allowed = consumers(habitus, tick_hz).map(|consumer| {
        let run = run_that_fits(HELD_BY_A_STEP, consumer.reads);
        (u8::try_from(run).expect("a run is at most MAX_RUN"), consumer.name)
    });
    allowed.into_iter().min_by_key(|&(run, _)| run).expect("there are consumers")
}

/// How many voxels above a ground cell its slope reads: the open air over it, the raised block
/// beside it, and the open air over that.
pub const READS_ABOVE_GROUND: u32 = 2;

/// The cells past its own for which a chunk's mesh keeps a slope's reads in reach, one: a normal
/// smoothed over the columns around a corner reads the rises a cell out. Today's mesh works out
/// slopes for its own voxels only and needs nothing for it; kept, so that smoothing later shortens
/// no ramp.
pub const NORMAL_RING: u32 = 1;

/// How far past its faces a chunk's mesh reads: its 26 neighbours (`Replica::touch`), one chunk.
pub const MESH_READS_BEYOND_CHUNK: u32 = CHUNK;

/// The longest a run may be for a chunk's mesh to hold what its slopes and their normals' ring
/// read, in cells: what the mechanism bounds a block to, whatever the loaded actor kinds leave
/// (`run_allowed`).
pub const MAX_RUN: u8 = {
    let run = MESH_READS_BEYOND_CHUNK - NORMAL_RING;
    assert!(run <= u8::MAX as u32);
    run as u8
};

/// The longest run that leaves the slope under a consumer's farthest read known, in cells, given what
/// is `held` and what it `reads`: the run's cells beside the voxel must be held beyond the read, and
/// `READS_ABOVE_GROUND` above it. 0 where nothing fits, and no more than `MAX_RUN`.
pub(super) const fn run_that_fits(held: Beyond, reads: Beyond) -> u32 {
    let room_above = held.above.saturating_sub(reads.above);
    if room_above < READS_ABOVE_GROUND {
        return 0;
    }
    let room_beside = held.sideways.saturating_sub(reads.sideways);
    if room_beside < MAX_RUN as u32 { room_beside } else { MAX_RUN as u32 }
}
