//! How far the slope model reads, and what bounds a ramp's run because of it.
//!
//! A cell's slope depends on the blocks within its run's reach, and everything that stands on or looks at
//! ground reads slopes at the far end of its own reach. So the reads add: a read at the farthest voxel a
//! consumer may reach needs the slope there, and the slope needs a run's more blocks sideways and
//! `READS_ABOVE_GROUND` above, none below. They add against the ring a step already holds
//! (D-4CXQJOFPTWSCCYRH), which is not widened for them, so what a run may be is what an actor kind's own
//! reads leave of it: they come from its habitus at the server's tick, not from the most any habitus may
//! state.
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

use crate::content::{MorkHabitus, STEP_REACH_CHUNKS};
use crate::movement::{MAX_JUMP_NEIGHBOURHOOD_M, fastest_across, fastest_up, jump_apex_y, step_seconds};
use crate::world::coords::{EDGE, VOXELS_PER_METRE};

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

/// What a step waits for: the chunks within `STEP_REACH_CHUNKS` of the actor's own.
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

/// Everything that reads slopes at the far end of its own reach and is guaranteed what it reads, as far
/// as an actor of `habitus` takes each at `tick_hz`.
#[allow(clippy::float_arithmetic, reason = "a habitus is in metres and seconds")]
pub fn consumers(habitus: &MorkHabitus, tick_hz: u32) -> [Consumer; 3] {
    let MorkHabitus { step_height, radius, height, eye_height, reach, .. } = *habitus;
    let dt = step_seconds(tick_hz);
    let (across, up) = (fastest_across(habitus), fastest_up(habitus));
    let sideways = voxels_overlapped(radius + across * dt);
    let lifted = height + 2.0 * step_height;

    let (rise, _) = jump_apex_y(0.0, MAX_JUMP_NEIGHBOURHOOD_M, habitus, dt);
    let neighbourhood_top = voxels_overlapped(MAX_JUMP_NEIGHBOURHOOD_M) - CHUNK;
    let probed = voxels_overlapped(rise + height).min(neighbourhood_top);

    [
        Consumer { name: "movement", reads: Beyond { sideways, above: voxels_overlapped(lifted + up * dt) } },
        Consumer { name: "jump probes", reads: Beyond { sideways, above: probed.max(voxels_overlapped(lifted)) } },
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
