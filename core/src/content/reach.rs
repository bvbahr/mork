//! How far a box of chunks around a chunk reaches, and what it holds: the sizes both a client and
//! the server take from the same metres of view distance or sim, so that neither side owns the
//! rule.

use crate::world::coords::CHUNK_EDGE_METRES;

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
