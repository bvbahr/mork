//! Which damaged blocks and plants each client is told of, and when (slice/bashing, section 6). A client has a set of
//! `CRACKS_SHOWN` places, chosen anew from what is damaged every `CHOICE_TICKS`, and a turn every
//! `TURN_TICKS` that tells up to `CRACKS_A_TURN` of them. Half of a turn's places are kept for what was told
//! before, or a steady flow of new stages would starve them; the rest go to whoever has waited longest to be
//! told. So a block or a plant that stays in the set is told again within 32 ticks, and the last of a full set that is
//! new at once is told 37 ticks after its hit at the latest.
//!
//! All of it goes by the ticks run and the seat, never by a tick's number, which skipped periods keep, so a
//! run of the same inputs tells the same.

use mork_core::cracks::{CRACKS_SHOWN, DamageAt, nearness};
use mork_core::protocol::{CRACKS_A_MESSAGE, CrackWord, DamageWord, PlantWord};
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

use super::damage::{Damage, PlantDamage};

/// The most cracks one turn tells: those one datagram carries.
pub(super) const CRACKS_A_TURN: usize = CRACKS_A_MESSAGE;
/// The places of a turn kept for blocks told before, where that many wait.
const KEPT_FOR_TOLD: usize = CRACKS_A_TURN / 2;
/// How often a client's set is chosen anew, in ticks.
const CHOICE_TICKS: u64 = 8;
/// How often a client has a turn, in ticks.
const TURN_TICKS: u64 = 2;
const _: () = assert!(CHOICE_TICKS.is_multiple_of(TURN_TICKS), "what is chosen is told of in the same tick");
/// The most chunks a block's chunk may be from the player's own on each axis: an offset is a signed byte.
const FARTHEST_CHUNKS: u32 = i8::MAX as u32;

/// Whether the set of the client in `seat` is chosen anew on the tick `ran` ticks into the run.
pub(super) fn chooses(seat: u64, ran: u64) -> bool {
    ran % CHOICE_TICKS == seat % CHOICE_TICKS
}

/// Whether the client in `seat` has its turn then: every tick on which its set is chosen is one.
pub(super) fn has_turn(seat: u64, ran: u64) -> bool {
    (ran + seat).is_multiple_of(TURN_TICKS)
}

/// Whether a player in the voxel `from` can be told of what is at `at`.
fn within_offsets(from: VoxelPos, at: DamageAt) -> bool {
    let own: ChunkPos = from.chunk();
    let (its, level) = match at {
        DamageAt::Block(at) => (at.chunk().column(), at.chunk().y),
        DamageAt::Plant(plant) => (plant.column, own.y),
    };
    [(own.x, its.x), (own.y, level), (own.z, its.z)].iter().all(|&(own, its)| own.abs_diff(its) <= FARTHEST_CHUNKS)
}

/// What the sim knows to be damaged: blocks where a kind bashes, plants where they grow.
#[derive(Clone, Copy)]
pub(super) struct Damaged<'a> {
    pub(super) blocks: Option<&'a Damage>,
    pub(super) plants: Option<&'a PlantDamage>,
}

impl Damaged<'_> {
    /// All that has damage on the tick `ran`.
    fn all(&self, ran: u64) -> impl Iterator<Item = DamageAt> {
        let blocks = self.blocks.into_iter().flat_map(move |blocks| blocks.damaged(ran)).map(DamageAt::Block);
        blocks.chain(self.plants.into_iter().flat_map(move |plants| plants.damaged(ran)).map(DamageAt::Plant))
    }

    /// What `at` shows on the tick `ran`; `None` for what is whole.
    fn shown(&self, at: DamageAt, ran: u64) -> Option<Shown> {
        match at {
            DamageAt::Block(at) => Some(Shown { stage: self.blocks?.stage(at, ran)?, side: 0 }),
            DamageAt::Plant(at) => {
                let plants = self.plants?;
                Some(Shown { stage: plants.stage(at, ran)?, side: plants.side(at, ran)? })
            }
        }
    }
}

/// What a client follows, and so can be told of.
pub(super) struct Follows<C, D> {
    pub(super) chunk: C,
    pub(super) column: D,
}

impl<C: Fn(ChunkPos) -> bool, D: Fn(ColumnPos) -> bool> Follows<C, D> {
    fn holds(&self, at: DamageAt) -> bool {
        match at {
            DamageAt::Block(at) => (self.chunk)(at.chunk()),
            DamageAt::Plant(plant) => (self.column)(plant.column),
        }
    }
}

/// How something damaged looks: its stage, and of a plant the side. A block has none, and says 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Shown {
    stage: u8,
    side: u8,
}

/// One block or plant of a client's set.
#[derive(Clone, Copy)]
struct Place {
    at: DamageAt,
    /// What the client was last told it shows, `None` for one never told.
    told: Option<Shown>,
    /// The tick it was last told on.
    told_at: u64,
    /// The tick it was first seen to show what the client has not been told, while it does.
    new_since: Option<u64>,
}

impl Place {
    const EMPTY: Self =
        Self { at: DamageAt::Block(VoxelPos { x: 0, y: 0, z: 0 }), told: None, told_at: 0, new_since: None };

    fn new(at: DamageAt, ran: u64) -> Self {
        Self { at, new_since: Some(ran), ..Self::EMPTY }
    }
}

/// What one client is told on one tick.
pub(super) struct Telling {
    words: [DamageWord; CRACKS_A_TURN],
    len: usize,
    /// Whether its set was chosen anew.
    pub(super) chose: bool,
}

impl Telling {
    /// The cracks as a `Cracks` has them: blocks before plants, those of one chunk or column together.
    pub(super) fn words(&self) -> &[DamageWord] {
        &self.words[..self.len]
    }

    /// The chunks and columns they are of.
    pub(super) fn chunks(&self) -> usize {
        self.words().chunk_by(|a, b| run_of(*a) == run_of(*b)).count()
    }
}

/// Where the run of a word stands among those of a `Cracks`: the blocks' first, by chunk, then the
/// plants', by column.
fn run_of(word: DamageWord) -> (bool, [i32; 3]) {
    match word {
        DamageWord::Block(word) => {
            let chunk = word.at.chunk();
            (false, [chunk.x, chunk.y, chunk.z])
        }
        DamageWord::Plant(word) => (true, [word.plant.column.x, 0, word.plant.column.z]),
    }
}

/// The places of one client's set, the first `len` of them taken, in no order.
pub(super) struct CrackSet {
    places: [Place; CRACKS_SHOWN],
    len: usize,
}

impl CrackSet {
    pub(super) const fn new() -> Self {
        Self { places: [Place::EMPTY; CRACKS_SHOWN], len: 0 }
    }

    pub(super) fn clear(&mut self) {
        self.len = 0;
    }

    /// The tick `ran` of the client in `seat`, whose player is in the voxel `from`: its set chosen anew
    /// and its turn taken where it is the time for either. It is told of `damaged` things in the chunks
    /// and columns it `follows`, a block with its chunk's `version` as of now.
    pub(super) fn tell(
        &mut self,
        (seat, ran): (u64, u64),
        from: VoxelPos,
        damaged: Damaged,
        follows: &Follows<impl Fn(ChunkPos) -> bool, impl Fn(ColumnPos) -> bool>,
        version: impl Fn(ChunkPos) -> u32,
    ) -> Telling {
        let empty = DamageWord::Block(CrackWord { at: from, stage: 0, version: 0 });
        let mut telling = Telling { words: [empty; CRACKS_A_TURN], len: 0, chose: chooses(seat, ran) };
        if telling.chose {
            self.choose(from, damaged.all(ran).filter(|&at| follows.holds(at)), ran);
        }
        if !has_turn(seat, ran) {
            return telling;
        }
        let mut told = [(DamageAt::Block(from), Shown { stage: 0, side: 0 }); CRACKS_A_TURN];
        let shown = |at| damaged.shown(at, ran).filter(|_| follows.holds(at));
        telling.len = self.turn(from, ran, shown, &mut told);
        for (word, &(at, Shown { stage, side })) in telling.words.iter_mut().zip(&told[..telling.len]) {
            *word = match at {
                DamageAt::Block(at) => DamageWord::Block(CrackWord { at, stage, version: version(at.chunk()) }),
                DamageAt::Plant(plant) => DamageWord::Plant(PlantWord { plant, stage, side }),
            };
        }
        telling.words[..telling.len].sort_unstable_by_key(|&word| run_of(word));
        telling
    }

    /// Chooses the set anew, for a player in the voxel `from`, on the tick `ran` ticks into the run: of
    /// `damaged`, the ones the client can be told of that are nearest. One that stays keeps what it was
    /// last told.
    pub(super) fn choose(&mut self, from: VoxelPos, damaged: impl Iterator<Item = DamageAt>, ran: u64) {
        // The nearest so far, the nearer first.
        let mut nearest = [(0, Place::EMPTY.at); CRACKS_SHOWN];
        let mut len = 0;
        for at in damaged.filter(|&at| within_offsets(from, at)) {
            let rank = nearness(from, at);
            if len == CRACKS_SHOWN && rank >= nearest[len - 1] {
                continue;
            }
            let place = nearest[..len].partition_point(|&held| held < rank);
            len = (len + 1).min(CRACKS_SHOWN);
            nearest.copy_within(place..len - 1, place + 1);
            nearest[place] = rank;
        }
        let mut chosen = [Place::EMPTY; CRACKS_SHOWN];
        for (place, &(_, at)) in chosen.iter_mut().zip(&nearest[..len]) {
            let kept = self.places[..self.len].iter().find(|kept| kept.at == at);
            *place = kept.copied().unwrap_or_else(|| Place::new(at, ran));
        }
        (self.places, self.len) = (chosen, len);
    }

    /// One turn of the client, whose player is in the voxel `from`, on the tick `ran` ticks into the run:
    /// writes the cracks to tell into `out`, each with what it shows now, and returns how many. `shown_by`
    /// says what a thing of the set shows, `None` for one the client is no longer to be told of; that one
    /// leaves the set, as one the player has moved too far from does, and is not counted as told.
    pub(super) fn turn(
        &mut self,
        from: VoxelPos,
        ran: u64,
        mut shown_by: impl FnMut(DamageAt) -> Option<Shown>,
        out: &mut [(DamageAt, Shown); CRACKS_A_TURN],
    ) -> usize {
        let mut looks = [Shown { stage: 0, side: 0 }; CRACKS_SHOWN];
        let mut at = 0;
        while at < self.len {
            let place = &mut self.places[at];
            if let Some(shown) = shown_by(place.at).filter(|_| within_offsets(from, place.at)) {
                looks[at] = shown;
                place.new_since = (Some(shown) != place.told).then(|| place.new_since.unwrap_or(ran));
                at += 1;
            } else {
                self.len -= 1;
                self.places[at] = self.places[self.len];
            }
        }
        let places = &self.places[..self.len];
        let rank = |place: usize| nearness(from, places[place].at);
        let mut before = [0; CRACKS_SHOWN];
        let before = gather(&mut before, places, |place| place.told.is_some());
        before.sort_unstable_by_key(|&place| (places[place].told_at, rank(place)));
        let mut new = [0; CRACKS_SHOWN];
        let new = gather(&mut new, places, |place| place.new_since.is_some());
        new.sort_unstable_by_key(|&place| (places[place].new_since, rank(place)));

        let kept = before.iter().take(KEPT_FOR_TOLD);
        let mut taken = [false; CRACKS_SHOWN];
        let mut count = 0;
        for &place in kept.chain(new.iter()).chain(before.iter()) {
            if count == CRACKS_A_TURN {
                break;
            }
            if !std::mem::replace(&mut taken[place], true) {
                out[count] = (self.places[place].at, looks[place]);
                let told = &mut self.places[place];
                (told.told, told.told_at, told.new_since) = (Some(looks[place]), ran, None);
                count += 1;
            }
        }
        count
    }
}

/// The numbers of the places of `places` that `wanted` picks, written into `into`.
fn gather<'a>(
    into: &'a mut [usize; CRACKS_SHOWN],
    places: &[Place],
    wanted: impl Fn(&Place) -> bool,
) -> &'a mut [usize] {
    let mut len = 0;
    for (number, _) in places.iter().enumerate().filter(|&(_, place)| wanted(place)) {
        into[len] = number;
        len += 1;
    }
    &mut into[..len]
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use mork_core::content::Toughness;
    use mork_core::cracks::{AsOf, CrackTable};
    use mork_core::world::plants::PlantId;

    use super::super::damage::PlantBlow;
    use super::*;

    const HOME: VoxelPos = VoxelPos { x: 8, y: 8, z: 8 };

    /// The blocks of a client's world by their stage, each a voxel of its own.
    type Blocks = BTreeMap<[i32; 3], u8>;

    fn voxel([x, y, z]: [i32; 3]) -> VoxelPos {
        VoxelPos { x, y, z }
    }

    fn block(at: [i32; 3]) -> DamageAt {
        DamageAt::Block(voxel(at))
    }

    fn voxel_of(at: DamageAt) -> VoxelPos {
        let DamageAt::Block(at) = at else { panic!("{at:?} is no block") };
        at
    }

    /// A block's look at `stage`.
    fn at_stage(stage: u8) -> Shown {
        Shown { stage, side: 0 }
    }

    /// The tick of the client in `seat`, its set chosen and its turn taken where it is the time for either:
    /// what it is told.
    fn tick(client: &mut CrackSet, seat: u64, ran: u64, blocks: &Blocks) -> Vec<([i32; 3], u8)> {
        if chooses(seat, ran) {
            client.choose(HOME, blocks.keys().map(|&at| block(at)), ran);
        }
        if !has_turn(seat, ran) {
            return Vec::new();
        }
        let mut out = [(DamageAt::Block(HOME), at_stage(0)); CRACKS_A_TURN];
        let shown = |at| {
            let VoxelPos { x, y, z } = voxel_of(at);
            blocks.get(&[x, y, z]).copied().map(at_stage)
        };
        let count = client.turn(HOME, ran, shown, &mut out);
        let told = out[..count].iter().map(|&(at, shown)| (voxel_of(at), shown.stage));
        told.map(|(at, stage)| ([at.x, at.y, at.z], stage)).collect()
    }

    /// `count` blocks in a row from `from` voxels off along x, all at stage 1.
    fn row(from: i32, count: i32) -> impl Iterator<Item = ([i32; 3], u8)> {
        (0..count).map(move |n| ([HOME.x + from + n, HOME.y, HOME.z], 1))
    }

    #[test]
    fn a_block_told_before_is_told_again_within_32_ticks_whatever_else_has_a_new_stage() {
        for seat in 0..8 {
            let mut blocks: Blocks = row(1, 64).collect();
            let mut set = CrackSet::new();
            let mut told = BTreeMap::new();
            let mut longest = 0;
            for ran in 0..600 {
                // Half of them show a new stage at every turn, the other half never.
                if has_turn(seat, ran) {
                    for (at, stage) in &mut blocks {
                        if at[0] % 2 == 0 {
                            *stage = *stage % 3 + 1;
                        }
                    }
                }
                let turn = tick(&mut set, seat, ran, &blocks);
                assert!(!has_turn(seat, ran) || ran < 8 || turn.len() == CRACKS_A_TURN, "a turn is full: {turn:?}");
                for (at, stage) in turn {
                    assert_eq!(stage, blocks[&at], "told at its stage of now");
                    if let Some(before) = told.insert(at, ran) {
                        longest = longest.max(ran - before);
                    }
                }
            }
            assert_eq!(told.len(), 64, "all were told");
            let oldest = told.values().min().expect("told");
            assert!(*oldest >= 599 - 32, "and none was left out at the end: {oldest}");
            assert!(longest <= 32, "seat {seat}: a block waited {longest} ticks between two words");
        }
    }

    #[test]
    fn the_last_of_a_full_set_hit_in_one_tick_is_told_37_ticks_after_at_the_latest() {
        let blocks: Blocks = row(1, 64).collect();
        for seat in 0..64 {
            for hit in 100..108 {
                let mut set = CrackSet::new();
                let mut told = Blocks::new();
                let mut ran = hit;
                while told.len() < blocks.len() {
                    told.extend(tick(&mut set, seat, ran, &blocks));
                    assert!(ran <= hit + 37, "seat {seat}, hit at {hit}: {} told after 37 ticks", told.len());
                    ran += 1;
                }
            }
        }
    }

    #[test]
    fn nearer_new_blocks_that_keep_coming_do_not_delay_an_older_one() {
        let older: Blocks = row(100, 40).collect();
        let mut blocks = older.clone();
        let mut set = CrackSet::new();
        let mut told = Blocks::new();
        let mut newcomers = 0;
        for ran in 0..64 {
            // A nearer one joins at each choice after the first.
            if chooses(0, ran) && ran > 0 {
                newcomers += 1;
                blocks.insert([HOME.x + newcomers, HOME.y, HOME.z], 1);
            }
            let turn = tick(&mut set, 0, ran, &blocks);
            let new_told = turn.iter().any(|(at, _)| !older.contains_key(at));
            told.extend(turn);
            if new_told {
                assert!(older.keys().all(|at| told.contains_key(at)), "a newcomer went before an older one");
                return;
            }
        }
        panic!("no newcomer was told");
    }

    #[test]
    fn the_set_is_the_nearest_of_what_can_be_told_as_a_plain_sort_has_it() {
        const WALL: Option<Toughness> = Some(Toughness { threshold: 0, durability: 100 });
        const LASTS: u64 = 60;
        let mut damage = Damage::new(2048, LASTS);
        // A cube about the player, so that many are as far off as each other, hit in an order that is not by
        // distance. Those of the first hits have worn off by the tick of the choice.
        let cube = |n: i32| voxel([HOME.x + n % 9 - 4, HOME.y + n / 9 % 9 - 4, HOME.z + n / 81 - 4]);
        for n in 0..729 {
            let at = cube(n * 100 % 729);
            damage.hit(at, 1, WALL, u64::from(at.x.rem_euclid(5) == 0));
        }
        let followed = |at: VoxelPos| at.y.rem_euclid(4) != 0;
        let now = LASTS;
        let mut set = CrackSet::new();
        set.choose(HOME, damage.damaged(now).filter(|&at| followed(at)).map(DamageAt::Block), now);
        let mut plain: Vec<(u64, DamageAt)> = (0..729)
            .map(cube)
            .filter(|&at| followed(at) && damage.stage(at, now).is_some())
            .map(|at| nearness(HOME, DamageAt::Block(at)))
            .collect();
        plain.sort_unstable();
        plain.truncate(CRACKS_SHOWN);
        let chosen: Vec<_> = set.places[..set.len].iter().map(|place| nearness(HOME, place.at)).collect();
        assert_eq!(chosen, plain);
        let farthest = plain.last().expect("a full set").0;
        let left_out = |why: &dyn Fn(VoxelPos) -> bool| {
            (0..729).map(cube).any(|at| why(at) && nearness(HOME, DamageAt::Block(at)).0 < farthest)
        };
        assert!(left_out(&|at| !followed(at)), "a nearer block of a chunk not followed was there to leave out");
        assert!(left_out(&|at| followed(at) && damage.stage(at, now).is_none()), "and a nearer one worn off");
        let ties = plain.windows(2).filter(|pair| pair[0].0 == pair[1].0).count();
        assert!(ties > 8, "positions broke ties: {ties}");
    }

    #[test]
    fn two_lost_turns_as_nearer_blocks_come_and_others_break_lose_the_client_none_of_its_set() {
        let mut blocks: Blocks = row(10, 64).collect();
        let mut set = CrackSet::new();
        let mut client = CrackTable::new();
        let (mut lost, mut crowded_out) = (0, 0);
        for ran in 0..200 {
            if ran == 96 {
                // Eight break, their edits heard, and sixteen nearer are hit: the eight farthest leave the set.
                for at in row(10, 8).map(|(at, _)| at) {
                    blocks.remove(&at);
                    client.drop_edited(voxel(at), 1);
                }
                blocks.extend(row(-16, 16));
            }
            let before: Vec<_> = client.iter().map(|crack| crack.at).collect();
            let turn = tick(&mut set, 0, ran, &blocks);
            if has_turn(0, ran) && (96..100).contains(&ran) {
                lost += 1;
            } else {
                for (at, stage) in turn {
                    let word = DamageWord::Block(CrackWord { at: voxel(at), stage, version: 0 });
                    client.take(word, AsOf::end_of(ran), HOME, |_| {});
                }
            }
            client.expire(ran, |_| {});
            let held: Vec<_> = client.iter().map(|crack| crack.at).collect();
            let ours = |at: &VoxelPos| set.places[..set.len].iter().any(|place| place.at == DamageAt::Block(*at));
            for at in before.iter().filter(|at| !held.contains(at)) {
                assert!(!ours(at), "tick {ran}: the client lost a block of its set");
                crowded_out += u32::from(blocks.contains_key(&[at.x, at.y, at.z]));
            }
            if ran >= 140 {
                assert!(
                    set.places[..set.len].iter().all(|place| held.contains(&voxel_of(place.at))),
                    "tick {ran}: all of the set"
                );
            }
        }
        assert_eq!(lost, 2, "two turns went unheard");
        assert!(crowded_out > 0, "the client's full table gave some up for nearer ones");
    }

    #[test]
    fn a_block_too_far_for_an_offset_is_neither_chosen_nor_counted_as_told() {
        // The player in the last voxel of its chunk along x, and blocks 127 and 128 chunks on.
        let from = voxel([15, 8, 8]);
        let [near, far] = [127, 128].map(|chunks| block([chunks * 16, 8, 8]));
        let mut set = CrackSet::new();
        let mut out = [(DamageAt::Block(HOME), at_stage(0)); CRACKS_A_TURN];
        set.choose(from, [near, far].into_iter(), 0);
        assert_eq!(set.turn(from, 0, |_| Some(at_stage(1)), &mut out), 1, "one is in reach");
        assert_eq!(out[0], (near, at_stage(1)));
        // The player steps a chunk back between the choice and its turn, and on again after.
        set.choose(from, [near].into_iter(), 8);
        let back = voxel([-1, 8, 8]);
        assert_eq!(set.turn(back, 8, |_| Some(at_stage(2)), &mut out), 0, "no longer in reach when told");
        assert_eq!(set.turn(from, 10, |_| Some(at_stage(2)), &mut out), 0, "it has left the set");
        set.choose(from, [near].into_iter(), 16);
        assert_eq!(set.turn(from, 16, |_| Some(at_stage(2)), &mut out), 1, "and is chosen anew");
    }

    #[test]
    fn plants_are_told_with_their_side_after_the_blocks_and_only_in_columns_followed() {
        const TOUGH: Option<Toughness> = Some(Toughness { threshold: 0, durability: 30 });
        let (mut blocks, mut plants) = (Damage::new(8, 60), PlantDamage::new(8, 60));
        let plant = |x, cell| PlantId::new(ColumnPos::new(x, 0), cell);
        let east = |strength| PlantBlow { strength, from: [1, 0], look: 0 };
        plants.hit_from(plant(1, 3), east(5), TOUGH, 0);
        plants.hit_from(plant(1, 0), PlantBlow { from: [0, 1], ..east(15) }, TOUGH, 0);
        plants.hit_from(plant(2, 0), east(5), TOUGH, 0);
        blocks.hit(voxel([40, 8, 8]), 25, TOUGH, 0);
        let told = |set: &mut CrackSet, ran, with_blocks: bool| {
            let damaged = Damaged { blocks: with_blocks.then_some(&blocks), plants: Some(&plants) };
            let follows = Follows { chunk: |_| true, column: |column: ColumnPos| column.x != 2 };
            let telling = set.tell((0, ran), HOME, damaged, &follows, |_| 4);
            (telling.words().to_vec(), telling.chunks())
        };
        let word = |cell, stage, side| DamageWord::Plant(PlantWord { plant: plant(1, cell), stage, side });
        let in_order = |mut words: Vec<DamageWord>| {
            words.sort_by_key(|word| word.at());
            words
        };
        let (words, chunks) = told(&mut CrackSet::new(), 0, true);
        assert_eq!(words[0], DamageWord::Block(CrackWord { at: voxel([40, 8, 8]), stage: 3, version: 4 }));
        assert_eq!(in_order(words[1..].to_vec()), [word(0, 2, 2), word(3, 1, 0)]);
        assert_eq!(chunks, 2, "a chunk and a column");
        // Where nothing bashes, the plants are told all the same.
        let (words, _) = told(&mut CrackSet::new(), 0, false);
        assert_eq!(in_order(words), [word(0, 2, 2), word(3, 1, 0)]);
    }

    #[test]
    fn a_plant_that_turns_its_damage_is_new_again_before_its_time() {
        let mut set = CrackSet::new();
        let mut out = [(DamageAt::Block(HOME), at_stage(0)); CRACKS_A_TURN];
        let plants: Vec<_> = (0..12).map(|x| DamageAt::Plant(PlantId::new(ColumnPos::new(x, 0), 0))).collect();
        set.choose(HOME, plants.iter().copied(), 0);
        let side = |turned: Option<DamageAt>| move |at| Some(Shown { stage: 1, side: u8::from(turned == Some(at)) });
        for ran in [0, 2] {
            set.turn(HOME, ran, side(None), &mut out);
        }
        // Of the last four told, which would wait for two more turns.
        let last = out[7].0;
        let count = set.turn(HOME, 4, side(Some(last)), &mut out);
        assert!(out[..count].contains(&(last, Shown { stage: 1, side: 1 })), "{:?}", &out[..count]);
    }
}
