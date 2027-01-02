//! What work on faceted ground costs, and what the two that count it may spend in a tick: the
//! coming-out pass and the reduced tier's round. A chunk has one price for both. The round counts in
//! hundredths of a unit.
//!
//! The unit is about one microsecond on the reference machine at the dear end. A build's figure is the
//! 99th percentile of its kind, timed by itself by the bench case `facets_costs` (thread CPU, the
//! clock's own two readings taken off), rounded up.
//!
//! The parts of a try are not priced so: in a whole server's tick they take 1.7 times (letting down) to 3.9
//! times (the checks) what the bench finds, its clock's readings taken off. Their level is that of the
//! scenario's group `hordes` (`herd-parts`, two runs on 2027-01-02): at these prices a try takes 0.65 µs a
//! unit in the mean on one ground cell and 0.72 on four, and the dearest hundredth of the ticks 1.5 times the
//! mean. So a try on four cells is priced 10 to 13 % too cheap, which stays: the stage's 99th was within its
//! limit with that in it.
//!
//! A part of a try, a chunk and a plant column are each paid before their work is done, and only when what
//! is left of the tick's cap covers them. No clock is read. The old ground counts voxel reads instead
//! (`MAX_READS_PER_TICK`).

use mork_core::content::MAX_BODY_METRES;
use mork_core::movement::facets::CELL_VOXELS;
use mork_core::world::coords::VOXEL_METRES;

/// What a tick may spend: 500 µs, less 47 for the looks and the fold, 5 for gathering the players and
/// the bodies, and a tenth to spare, rounded down.
pub(crate) const TICK_CAP: u32 = 390;

/// Being tried at all: players, bodies and edited chunks near (2.7 µs in the mean).
pub(crate) const TRY: u32 = 4;
/// Finding that what a spot needs is built, which a held try asks again every tick (2.1 µs on one cell,
/// 2.4 on four); the builds themselves come on top.
pub(crate) const READY: u32 = 3;

/// Asking the ground under a body on `cells` ground cells for its height (4.9 µs on one cell, 9.7 on
/// four).
pub(crate) const fn ground(cells: u32) -> u32 {
    6 + 2 * cells
}

/// Letting a body on `cells` ground cells down and, if it stands, registering it (4.6 µs on one cell, 7.5
/// on four).
pub(crate) const fn let_down(cells: u32) -> u32 {
    6 + cells
}

/// Building a chunk that holds part of a house (144.5 and 146.8 µs in two builds on 2026-12-28, with a house
/// worked out a column at a time).
pub(crate) const HOUSE_CHUNK: u32 = 147;
/// Building a chunk without one: natural, road, bore or edited (11.9 µs at the dearest).
pub(crate) const CHUNK: u32 = 12;
/// Building a column of plants (6.3 µs).
pub(crate) const PLANT_COLUMN: u32 = 7;

/// The most chunks and plant columns together that one spot needs: eight and four over a chunk's
/// corner (`facet_tests` holds the step box to it).
pub(crate) const SPOT_BUILDS: u8 = 12;

/// Ticks a try is held before it is given up. A held try builds at least one thing a tick, so only
/// ground that keeps changing under it reaches this.
pub(crate) const HELD_TICKS: u8 = 16;

/// The most ground cells a body of any kind lies on.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, clippy::cast_sign_loss, reason = "a few cells")]
const MOST_CELLS: u32 = {
    let along = (MAX_BODY_METRES / (CELL_VOXELS as f32 * VOXEL_METRES)) as u32 + 1;
    along * along
};

// The dearest build of any kind fits in an empty tick's cap beside one whole try, so every spot gets
// on in every tick that is its own.
const _: () = assert!(TRY + ground(MOST_CELLS) + READY + HOUSE_CHUNK + let_down(MOST_CELLS) <= TICK_CAP);
const _: () = assert!(HELD_TICKS > SPOT_BUILDS);

/// The far round's hundredths of a unit.
pub(crate) const HUNDREDTHS: u32 = 100;

// The far round's prices, in hundredths, fitted on 2026-12-27 to the times of whole rounds on the
// reference machine. A unit comes to at most 0.95 µs at the 99th percentile over them. A chunk and a
// plant column cost the round what they cost the coming-out pass; the fit found 112 µs for a house
// chunk and 12 for one without.
/// A turn at all: the look at its boxes, its heading and its bounds (0.6 µs timed alone).
pub(crate) const FAR_TURN: u32 = 130;
/// A look over a box that finds a square of the map not there (0.1 µs timed alone, a whole turn over it).
/// Priced since the far tier reads the table, by the margin the price before had over its figure: 260 for
/// 2.2 µs.
pub(crate) const FAR_COLD_LOOK: u32 = 12;
/// Readying the chunks about a place of a way and gathering its cells, once for all the places they
/// serve (2.9 µs); and the same for each tick of a fall.
pub(crate) const FAR_LOOK: u32 = 260;
/// The check of a standing body, and a faller's look for a block in it (1.7 µs).
pub(crate) const FAR_CHECK: u32 = 390;
/// A step of a way or a tick of a fall before its sweeps (0.29 µs).
pub(crate) const FAR_STEP: u32 = 65;
/// Each sweep of one (0.24 µs).
pub(crate) const FAR_SWEEP: u32 = 26;

/// What the round may spend in a tick: 1000 µs, less a tenth to spare, less 50 for walking all mobs
/// and an empty round.
pub(crate) const FAR_CAP: u32 = 850 * HUNDREDTHS;
/// The most the tick's pass over edits takes off the cap.
pub(crate) const FAR_TOUCH_MOST: u32 = 150 * HUNDREDTHS;
/// The looks of the pass over edits, a mob's way or body against one edited voxel or removed plant,
/// that are a hundredth of a unit. With as many edits as a tick can note over 504 mobs, 106 voxels and
/// 106 plants make 106,848 looks, which took 100 µs at the median and 140 at the 99th percentile:
/// 1.3 ns a look, so 7 of them are within a hundredth.
pub(crate) const FAR_TOUCH_LOOKS: u64 = 7;

/// The most sweeps one step can make (`MAX_CAPPED_STEP_UNIVERSAL` in core's `facets/cap_tests.rs`).
const FAR_STEP_MOST_SWEEPS: u32 = 801;
// Whatever the pass over edits took, the cap covers a turn, its check, the box of one place and the
// most sweeps a step makes: the mob first in a round always gets its first step.
const _: () =
    assert!(FAR_TURN + FAR_CHECK + FAR_LOOK + FAR_STEP + FAR_STEP_MOST_SWEEPS * FAR_SWEEP <= FAR_CAP - FAR_TOUCH_MOST);
