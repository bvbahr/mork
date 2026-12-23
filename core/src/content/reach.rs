//! How far a box of chunks around a chunk reaches, and what it holds: the sizes both a client and
//! the server take from the same metres of view distance or the sim's reach, so that neither side
//! owns the rule. An actor's interest is stated in the same shape but is a box of metres, never
//! rounded to chunks.

use serde::Deserialize;

use super::between;
use crate::world::coords::{CHUNK_EDGE_METRES, WORLD_HEIGHT_METRES};

/// How far a box reaches each way, in metres, as content states it: the view distance and the sim's
/// reach, which are covered by whole chunks (`chunks`), and an actor's interest, which is a box of
/// metres around the actor's position and is never rounded to chunks.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ExtentContent {
    /// On the ground, in metres.
    pub horizontal_m: u32,
    /// Up and down, in metres.
    pub vertical_m: u32,
}

impl ExtentContent {
    /// This extent, no farther on either axis than `bound`.
    #[must_use]
    pub fn within(self, bound: Self) -> Self {
        Self {
            horizontal_m: self.horizontal_m.min(bound.horizontal_m),
            vertical_m: self.vertical_m.min(bound.vertical_m),
        }
    }

    /// Fails with the reason when a way reaches past the world's height.
    pub fn validate(&self) -> Result<(), String> {
        between("horizontal_m", self.horizontal_m, 0, WORLD_HEIGHT_METRES)?;
        between("vertical_m", self.vertical_m, 0, WORLD_HEIGHT_METRES)
    }

    /// The chunks a client seeing this far follows: the box of whole chunks around its own and the
    /// ring it keeps around that, at least nine.
    pub fn followed_chunks(self) -> u32 {
        chunks_in_reach(self.horizontal_m.saturating_add(KEPT_RING_METRES), self.vertical_m)
    }

    /// How many whole chunks cover the box around a chunk, that chunk included: a count for the view
    /// distance and the sim's reach, which hold whole chunks, and never for interest.
    pub(super) fn chunks(self) -> u32 {
        chunks_in_reach(self.horizontal_m, self.vertical_m)
    }
}

/// How many whole chunks cover `metres`: what a box reaching that far goes each way from a chunk.
pub(super) const fn reach_chunks(metres: u32) -> u32 {
    metres.div_ceil(CHUNK_EDGE_METRES)
}

/// The ring of chunks around the view distance, on the ground, that a client keeps and the server
/// lets it follow (D-KFVSEX4SLQPSYIIH): a player pacing over a chunk's border finds what it stepped
/// away from still held, instead of letting a face of the view distance go and asking for it again
/// at each step. Up and down a player crosses borders seldom enough that the room is not worth it
/// there.
pub(super) const KEPT_RING_METRES: u32 = CHUNK_EDGE_METRES;

/// The chunks in a box that reaches `horizontal_m` and `vertical_m` metres each way around a chunk,
/// its own included.
pub(super) fn chunks_in_reach(horizontal_m: u32, vertical_m: u32) -> u32 {
    let (across, tall) = (2 * u64::from(reach_chunks(horizontal_m)) + 1, 2 * u64::from(reach_chunks(vertical_m)) + 1);
    u32::try_from(across * across * tall).unwrap_or(u32::MAX)
}

/// The chunk columns a box of chunks reaching `horizontal_m` metres each way is lit from: its own
/// and the ring around them.
pub(super) fn columns_lighting(horizontal_m: u32) -> u32 {
    let across = 2 * (u64::from(reach_chunks(horizontal_m)) + 1) + 1;
    u32::try_from(across * across).unwrap_or(u32::MAX)
}
