//! What the server and the client both hold to about cracks in damaged blocks and plants
//! (slice/bashing, section 6): how many a player is shown, which of two is the nearer, and which side of
//! a plant shows them. The server picks the nearest and a client's full table gives up the farthest, so
//! both rank by one measure.
//!
//! The server never says that a crack is gone, so a client keeps one only while it is told of it again.

use crate::protocol::{CrackWord, DamageWord, PLANT_SIDES, PlantWord};
use crate::world::plants::{CELL, PlantId};
use crate::world::{ChunkPos, ColumnPos, VoxelPos};

/// The most damaged blocks and plants a player is shown.
pub const CRACKS_SHOWN: usize = 64;
/// The server ticks a client keeps a crack it has heard no more of: well past the longest the server
/// lets one wait, so that a few lost datagrams do not make it flicker.
pub const CRACK_TICKS: u64 = 120;

/// What can be damaged. The order is only there to choose between two as far off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DamageAt {
    Block(VoxelPos),
    Plant(PlantId),
}

impl DamageWord {
    pub const fn at(self) -> DamageAt {
        match self {
            Self::Block(word) => DamageAt::Block(word.at),
            Self::Plant(word) => DamageAt::Plant(word.plant),
        }
    }
}

/// What ranks `at` for a player standing in the voxel `from`, the nearer the smaller: the square of the
/// distance in voxels, and the thing itself between two as far off. A plant is taken to stand in the
/// middle of its cell and at the player's own height, since the server knows neither without deriving it.
pub fn nearness(from: VoxelPos, at: DamageAt) -> (u64, DamageAt) {
    let square = |a: i64, b: i64| a.abs_diff(b).saturating_pow(2);
    let (x, y, z) = match at {
        DamageAt::Block(at) => (i64::from(at.x), at.y, i64::from(at.z)),
        DamageAt::Plant(plant) => {
            let [x, z] = plant.world_cell().map(|cell| cell * CELL + CELL / 2);
            (x, from.y, z)
        }
    };
    let across = square(i64::from(from.x), x).saturating_add(square(i64::from(from.z), z));
    (across.saturating_add(square(i64::from(from.y), i64::from(y))), at)
}

/// The turns of a plant about its trunk that its look can say (`Plant::look`), which stand above the
/// bits of its size.
const TURNS: f64 = 1024.0;
const TURN_SHIFT: u32 = 6;

/// The side of a plant of this `look` that faces `toward`, a horizontal direction in the world. Sides
/// are counted in the plant's own frame, before it is turned, as its shape is made: side 0 faces its x
/// axis, and side 2 its z axis. Told as a direction in the world, it would be rounded twice.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "a direction needs no more than f64 holds, and the turns come out as 0 to PLANT_SIDES"
)]
pub fn struck_side(look: u16, toward: [i64; 2]) -> u8 {
    let [x, z] = toward.map(|along| along as f64);
    let turns = z.atan2(x) / std::f64::consts::TAU + f64::from(look >> TURN_SHIFT) / TURNS;
    let sides = f64::from(PLANT_SIDES);
    // Rounding can bring the last half side to all of them, which is the first again.
    (turns * sides).round().rem_euclid(sides) as u8 % PLANT_SIDES
}

/// A cracked block as a client knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crack {
    pub at: VoxelPos,
    pub stage: u8,
}

/// How far on in the server's run a word of damage was true, the later the greater. Within a tick the
/// blows come one after another, and the state all are told of is the one the tick ends in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AsOf {
    tick: u64,
    ended: bool,
}

impl AsOf {
    /// As the tick `tick` left it, which a `Cracks` says.
    pub const fn end_of(tick: u64) -> Self {
        Self { tick, ended: true }
    }

    /// As a blow within the tick `tick` left it, which others of the same tick may have changed: the
    /// answer to the one who struck.
    pub const fn within(tick: u64) -> Self {
        Self { tick, ended: false }
    }
}

/// What was last said of a block or a plant, and as of when.
#[derive(Clone, Copy)]
struct Held {
    word: DamageWord,
    as_of: AsOf,
}

/// The cracks a client has been told of, the first `len` places taken, in no order.
pub struct CrackTable {
    cracks: [Held; CRACKS_SHOWN],
    len: usize,
}

impl Default for CrackTable {
    fn default() -> Self {
        Self::new()
    }
}

impl CrackTable {
    pub const fn new() -> Self {
        let word = DamageWord::Block(CrackWord { at: VoxelPos { x: 0, y: 0, z: 0 }, stage: 0, version: 0 });
        Self { cracks: [Held { word, as_of: AsOf::end_of(0) }; CRACKS_SHOWN], len: 0 }
    }

    /// The cracked blocks.
    pub fn iter(&self) -> impl Iterator<Item = Crack> + '_ {
        self.cracks[..self.len].iter().filter_map(|held| match held.word {
            DamageWord::Block(CrackWord { at, stage, .. }) => Some(Crack { at, stage }),
            DamageWord::Plant(_) => None,
        })
    }

    /// The damage told of `plant`.
    pub fn plant(&self, plant: PlantId) -> Option<PlantWord> {
        self.cracks[..self.len].iter().find_map(|held| match held.word {
            DamageWord::Plant(word) if word.plant == plant => Some(word),
            _ => None,
        })
    }

    /// Takes `word`, said as of `as_of`, for a player in the voxel `from`. One older than what is held of
    /// the same thing says nothing. Into a full table it goes in the place of the farthest, unless it is
    /// the farthest itself. `changed` hears the column of every plant that shows something else after it.
    pub fn take(&mut self, word: DamageWord, as_of: AsOf, from: VoxelPos, mut changed: impl FnMut(ColumnPos)) {
        let new = Held { word, as_of };
        if let Some(held) = self.cracks[..self.len].iter_mut().find(|held| held.word.at() == word.at()) {
            if held.as_of > as_of {
                return;
            }
            let same = held.word == word;
            *held = new;
            if same {
                return;
            }
        } else if self.len < CRACKS_SHOWN {
            self.cracks[self.len] = new;
            self.len += 1;
        } else {
            let farthest = self.cracks.iter_mut().max_by_key(|held| nearness(from, held.word.at()));
            let farthest = farthest.expect("a full table is not empty");
            if nearness(from, word.at()) >= nearness(from, farthest.word.at()) {
                return;
            }
            plant_changed(farthest.word, &mut changed);
            *farthest = new;
        }
        plant_changed(word, &mut changed);
    }

    /// Takes the edit of the block at `at` that made its chunk's version `version`: it drops the crack of
    /// the block, unless that was told at this version or a later one, and so of what the edit made. Such
    /// an edit was heard before and is said again.
    pub fn drop_edited(&mut self, at: VoxelPos, version: u32) {
        self.keep(
            |held| !matches!(held.word, DamageWord::Block(word) if word.at == at && word.version < version),
            |_| {},
        );
    }

    /// Drops the cracks of the blocks of `chunk`.
    pub(crate) fn drop_chunk(&mut self, chunk: ChunkPos) {
        self.keep(|held| !matches!(held.word, DamageWord::Block(word) if word.at.chunk() == chunk), |_| {});
    }

    /// Drops the damage of the plants of `column`.
    pub(crate) fn drop_column(&mut self, column: ColumnPos) {
        self.keep(|held| !matches!(held.word, DamageWord::Plant(word) if word.plant.column == column), |_| {});
    }

    /// Drops what has gone unheard for `CRACK_TICKS` by the server tick `now`. `changed` hears the column
    /// of every plant among it.
    pub fn expire(&mut self, now: u64, changed: impl FnMut(ColumnPos)) {
        self.keep(|held| now.saturating_sub(held.as_of.tick) < CRACK_TICKS, changed);
    }

    fn keep(&mut self, wanted: impl Fn(&Held) -> bool, mut dropped: impl FnMut(ColumnPos)) {
        let mut at = 0;
        while at < self.len {
            if wanted(&self.cracks[at]) {
                at += 1;
            } else {
                plant_changed(self.cracks[at].word, &mut dropped);
                self.len -= 1;
                self.cracks[at] = self.cracks[self.len];
            }
        }
    }
}

/// Tells `changed` the column of what `word` is about, where that is a plant.
fn plant_changed(word: DamageWord, changed: &mut impl FnMut(ColumnPos)) {
    if let DamageWord::Plant(word) = word {
        changed(word.plant.column);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: VoxelPos = VoxelPos { x: 0, y: 0, z: 0 };

    fn word(x: i32, stage: u8) -> DamageWord {
        DamageWord::Block(CrackWord { at: VoxelPos { x, y: 0, z: 0 }, stage, version: 0 })
    }

    fn stage(table: &CrackTable, x: i32) -> Option<u8> {
        table.iter().find(|crack| crack.at.x == x).map(|crack| crack.stage)
    }

    #[test]
    fn a_crack_unheard_for_120_ticks_is_gone_and_not_at_119() {
        let mut table = CrackTable::new();
        table.take(word(1, 1), AsOf::end_of(1000), HOME, |_| {});
        table.take(word(2, 1), AsOf::end_of(1001), HOME, |_| {});
        table.expire(1119, |_| {});
        assert_eq!((stage(&table, 1), stage(&table, 2)), (Some(1), Some(1)), "119 ticks on");
        table.expire(1120, |_| {});
        assert_eq!((stage(&table, 1), stage(&table, 2)), (None, Some(1)), "120 ticks on");
    }

    #[test]
    fn an_older_word_than_the_one_held_says_nothing() {
        let mut table = CrackTable::new();
        table.take(word(1, 2), AsOf::end_of(10), HOME, |_| {});
        table.take(word(1, 1), AsOf::end_of(9), HOME, |_| {});
        assert_eq!(stage(&table, 1), Some(2));
        table.take(word(1, 3), AsOf::end_of(10), HOME, |_| {});
        assert_eq!(stage(&table, 1), Some(3), "one of the same tick is not older");
    }

    #[test]
    fn a_blows_answer_and_the_word_to_all_leave_the_later_state_whichever_comes_first() {
        let answer = |tick, stage| (AsOf::within(tick), word(1, stage));
        let to_all = |tick, stage| (AsOf::end_of(tick), word(1, stage));
        for (older, newer, why) in [
            (answer(10, 1), to_all(12, 2), "someone struck after the player"),
            (to_all(10, 1), answer(12, 2), "the player struck after someone"),
            (answer(10, 1), to_all(10, 2), "someone struck after the player in the same tick"),
        ] {
            for heard in [[older, newer], [newer, older], [older, older], [newer, newer]] {
                let mut table = CrackTable::new();
                for (as_of, word) in heard {
                    table.take(word, as_of, HOME, |_| {});
                }
                let latest = if heard.contains(&newer) { 2 } else { 1 };
                assert_eq!(stage(&table, 1), Some(latest), "{why}: {heard:?}");
            }
        }
    }

    #[test]
    fn a_full_table_gives_up_its_farthest_for_a_nearer_one() {
        let mut table = CrackTable::new();
        for x in 1..=64 {
            table.take(word(x * 2, 1), AsOf::end_of(1), HOME, |_| {});
        }
        table.take(word(200, 1), AsOf::end_of(2), HOME, |_| {});
        assert_eq!((table.iter().count(), stage(&table, 200)), (64, None), "the farthest is the new one");
        table.take(word(3, 1), AsOf::end_of(2), HOME, |_| {});
        assert_eq!((table.iter().count(), stage(&table, 3), stage(&table, 128)), (64, Some(1), None));
        // As far off as the farthest held: the position says which stays.
        table.take(word(-126, 1), AsOf::end_of(2), HOME, |_| {});
        assert_eq!((stage(&table, -126), stage(&table, 126)), (Some(1), None));
    }

    fn plant_word(x: i32, cell: u8, stage: u8, side: u8) -> DamageWord {
        DamageWord::Plant(PlantWord { plant: PlantId::new(ColumnPos::new(x, 0), cell), stage, side })
    }

    #[test]
    fn a_plant_says_its_column_changed_only_when_it_shows_something_else() {
        let mut table = CrackTable::new();
        let take = |table: &mut CrackTable, word, tick| {
            let mut changed = Vec::new();
            table.take(word, AsOf::end_of(tick), HOME, |column| changed.push(column.x));
            changed
        };
        assert_eq!(take(&mut table, plant_word(1, 2, 1, 5), 10), [1], "new");
        assert_eq!(take(&mut table, plant_word(1, 2, 1, 5), 12), [0_i32; 0], "told again");
        assert_eq!(take(&mut table, plant_word(1, 2, 2, 4), 11), [0_i32; 0], "an older word");
        assert_eq!(take(&mut table, plant_word(1, 2, 2, 4), 14), [1], "a new stage and side");
        let word = table.plant(PlantId::new(ColumnPos::new(1, 0), 2)).expect("held");
        assert_eq!((word.stage, word.side), (2, 4));
        assert_eq!(table.plant(PlantId::new(ColumnPos::new(1, 0), 1)), None, "its neighbour is whole");
        assert_eq!(table.iter().count(), 0, "it is no block");

        let mut gone = Vec::new();
        table.expire(14 + CRACK_TICKS - 1, |column| gone.push(column.x));
        assert_eq!(gone.len(), 0, "not yet");
        table.expire(14 + CRACK_TICKS, |column| gone.push(column.x));
        assert_eq!(gone, [1], "unheard of");
    }

    #[test]
    fn blocks_and_plants_share_the_places_and_the_farthest_of_either_gives_way() {
        let mut table = CrackTable::new();
        // The middle of cell 0 of the column 4 east is 68 voxels off.
        table.take(plant_word(4, 0, 1, 0), AsOf::end_of(1), HOME, |_| {});
        for x in 1..=63 {
            table.take(word(x, 1), AsOf::end_of(1), HOME, |_| {});
        }
        let mut changed = Vec::new();
        table.take(word(80, 1), AsOf::end_of(2), HOME, |column| changed.push(column.x));
        assert!(changed.is_empty(), "a farther block does not take a plant's place");
        table.take(word(64, 1), AsOf::end_of(2), HOME, |column| changed.push(column.x));
        assert_eq!(changed, [4], "a nearer one does");
        table.take(plant_word(0, 0, 2, 0), AsOf::end_of(2), HOME, |column| changed.push(column.x));
        assert_eq!((changed, stage(&table, 64), stage(&table, 63)), (vec![4, 0], None, Some(1)));
    }

    #[test]
    fn a_side_is_told_in_the_plants_own_turned_frame() {
        let east = [100, 0];
        assert_eq!([[100, 0], [70, 70], [0, 100], [-100, 0], [0, -100]].map(|at| struck_side(0, at)), [0, 1, 2, 4, 6]);
        // Each eighth of a turn of the plant moves the side that faces east on by one, whatever its size.
        for eighth in 0..8_u16 {
            let look = (eighth * 128) << 6 | 63;
            assert_eq!(struck_side(look, east), u8::try_from(eighth).expect("few"));
        }
        // To a side belongs what lies within a sixteenth of a turn of it, around the whole turn.
        assert_eq!([63, 65, 959, 961].map(|turn: u16| struck_side(turn << 6, east)), [0, 1, 7, 0]);
    }
}
