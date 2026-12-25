//! Which damaged blocks each client is told of, and when (slice/bashing, section 6). A client has a set of
//! `CRACKS_SHOWN` places, chosen anew from the damaged blocks every `CHOICE_TICKS`, and a turn every
//! `TURN_TICKS` that tells up to `CRACKS_A_TURN` of them. Half of a turn's places are kept for blocks told
//! before, or a steady flow of new stages would starve them; the rest go to whoever has waited longest to be
//! told. So a block that stays in the set is told again within 32 ticks, and the last of a full set that is
//! new at once is told 37 ticks after its hit at the latest.
//!
//! All of it goes by the ticks run and the seat, never by a tick's number, which skipped periods keep, so a
//! run of the same inputs tells the same.

use mork_core::cracks::{CRACKS_SHOWN, nearness};
use mork_core::protocol::{CRACKS_A_MESSAGE, CrackWord};
use mork_core::world::{ChunkPos, VoxelPos};

use super::damage::Damage;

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

/// Whether a player in the voxel `from` can be told of a block at `at`.
fn within_offsets(from: VoxelPos, at: VoxelPos) -> bool {
    let (own, its): (ChunkPos, ChunkPos) = (from.chunk(), at.chunk());
    [(own.x, its.x), (own.y, its.y), (own.z, its.z)].iter().all(|&(own, its)| own.abs_diff(its) <= FARTHEST_CHUNKS)
}

/// One block of a client's set.
#[derive(Clone, Copy)]
struct Place {
    at: VoxelPos,
    /// The stage the client was last told, 0 for one never told.
    told: u8,
    /// The tick it was last told on.
    told_at: u64,
    /// The tick it was first seen to show what the client has not been told, while it does.
    new_since: Option<u64>,
}

impl Place {
    const EMPTY: Self = Self { at: VoxelPos { x: 0, y: 0, z: 0 }, told: 0, told_at: 0, new_since: None };

    fn new(at: VoxelPos, ran: u64) -> Self {
        Self { at, new_since: Some(ran), ..Self::EMPTY }
    }
}

/// What one client is told on one tick.
pub(super) struct Telling {
    words: [CrackWord; CRACKS_A_TURN],
    len: usize,
    /// Whether its set was chosen anew.
    pub(super) chose: bool,
}

impl Telling {
    /// The cracks, those of one chunk together.
    pub(super) fn words(&self) -> &[CrackWord] {
        &self.words[..self.len]
    }

    /// The chunks they are of.
    pub(super) fn chunks(&self) -> usize {
        self.words().chunk_by(|a, b| a.at.chunk() == b.at.chunk()).count()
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
    /// and its turn taken where it is the time for either. It is told of blocks of the chunks it
    /// `follows`, each with its chunk's `version` as of now.
    pub(super) fn tell(
        &mut self,
        (seat, ran): (u64, u64),
        from: VoxelPos,
        damage: &Damage,
        follows: impl Fn(ChunkPos) -> bool,
        version: impl Fn(ChunkPos) -> u32,
    ) -> Telling {
        let empty = CrackWord { at: from, stage: 0, version: 0 };
        let mut telling = Telling { words: [empty; CRACKS_A_TURN], len: 0, chose: chooses(seat, ran) };
        if telling.chose {
            self.choose(from, damage.damaged(ran).filter(|at| follows(at.chunk())), ran);
        }
        if !has_turn(seat, ran) {
            return telling;
        }
        let mut told = [(from, 0); CRACKS_A_TURN];
        let stage_of = |at: VoxelPos| damage.stage(at, ran).filter(|_| follows(at.chunk()));
        telling.len = self.turn(from, ran, stage_of, &mut told);
        for (word, &(at, stage)) in telling.words.iter_mut().zip(&told[..telling.len]) {
            *word = CrackWord { at, stage, version: version(at.chunk()) };
        }
        telling.words[..telling.len].sort_unstable_by_key(|word| {
            let chunk = word.at.chunk();
            (chunk.x, chunk.y, chunk.z)
        });
        telling
    }

    /// Chooses the set anew, for a player in the voxel `from`, on the tick `ran` ticks into the run: of
    /// `damaged`, the blocks the client can be told of that are nearest. One that stays keeps what it was
    /// last told.
    pub(super) fn choose(&mut self, from: VoxelPos, damaged: impl Iterator<Item = VoxelPos>, ran: u64) {
        // The nearest so far, the nearer first.
        let mut nearest = [(0, [0; 3]); CRACKS_SHOWN];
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
        for (place, &(_, [x, y, z])) in chosen.iter_mut().zip(&nearest[..len]) {
            let at = VoxelPos { x, y, z };
            let kept = self.places[..self.len].iter().find(|kept| kept.at == at);
            *place = kept.copied().unwrap_or_else(|| Place::new(at, ran));
        }
        (self.places, self.len) = (chosen, len);
    }

    /// One turn of the client, whose player is in the voxel `from`, on the tick `ran` ticks into the run:
    /// writes the cracks to tell into `out`, each with its stage of now, and returns how many. `stage_of`
    /// says the stage a block of the set shows, `None` for one the client is no longer to be told of; that
    /// block leaves the set, as one the player has moved too far from does, and is not counted as told.
    pub(super) fn turn(
        &mut self,
        from: VoxelPos,
        ran: u64,
        mut stage_of: impl FnMut(VoxelPos) -> Option<u8>,
        out: &mut [(VoxelPos, u8); CRACKS_A_TURN],
    ) -> usize {
        let mut stages = [0; CRACKS_SHOWN];
        let mut at = 0;
        while at < self.len {
            let place = &mut self.places[at];
            if let Some(stage) = stage_of(place.at).filter(|_| within_offsets(from, place.at)) {
                stages[at] = stage;
                place.new_since = (stage != place.told).then(|| place.new_since.unwrap_or(ran));
                at += 1;
            } else {
                self.len -= 1;
                self.places[at] = self.places[self.len];
            }
        }
        let places = &self.places[..self.len];
        let rank = |place: usize| nearness(from, places[place].at);
        let mut before = [0; CRACKS_SHOWN];
        let before = gather(&mut before, places, |place| place.told > 0);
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
                out[count] = (self.places[place].at, stages[place]);
                let told = &mut self.places[place];
                (told.told, told.told_at, told.new_since) = (stages[place], ran, None);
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
    use mork_core::cracks::CrackTable;

    use super::*;

    const HOME: VoxelPos = VoxelPos { x: 8, y: 8, z: 8 };

    /// The blocks of a client's world by their stage, each a voxel of its own.
    type Blocks = BTreeMap<[i32; 3], u8>;

    fn voxel([x, y, z]: [i32; 3]) -> VoxelPos {
        VoxelPos { x, y, z }
    }

    /// The tick of the client in `seat`, its set chosen and its turn taken where it is the time for either:
    /// what it is told.
    fn tick(client: &mut CrackSet, seat: u64, ran: u64, blocks: &Blocks) -> Vec<([i32; 3], u8)> {
        if chooses(seat, ran) {
            client.choose(HOME, blocks.keys().map(|&at| voxel(at)), ran);
        }
        if !has_turn(seat, ran) {
            return Vec::new();
        }
        let mut out = [(HOME, 0); CRACKS_A_TURN];
        let count = client.turn(HOME, ran, |at| blocks.get(&[at.x, at.y, at.z]).copied(), &mut out);
        out[..count].iter().map(|&(at, stage)| ([at.x, at.y, at.z], stage)).collect()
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
        set.choose(HOME, damage.damaged(now).filter(|&at| followed(at)), now);
        let mut plain: Vec<(u64, [i32; 3])> = (0..729)
            .map(cube)
            .filter(|&at| followed(at) && damage.stage(at, now).is_some())
            .map(|at| nearness(HOME, at))
            .collect();
        plain.sort_unstable();
        plain.truncate(CRACKS_SHOWN);
        let chosen: Vec<_> = set.places[..set.len].iter().map(|place| nearness(HOME, place.at)).collect();
        assert_eq!(chosen, plain);
        let farthest = plain.last().expect("a full set").0;
        let left_out =
            |why: &dyn Fn(VoxelPos) -> bool| (0..729).map(cube).any(|at| why(at) && nearness(HOME, at).0 < farthest);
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
                    client.take(CrackWord { at: voxel(at), stage, version: 0 }, ran, HOME);
                }
            }
            client.expire(ran);
            let held: Vec<_> = client.iter().map(|crack| crack.at).collect();
            let ours = |at: &VoxelPos| set.places[..set.len].iter().any(|place| place.at == *at);
            for at in before.iter().filter(|at| !held.contains(at)) {
                assert!(!ours(at), "tick {ran}: the client lost a block of its set");
                crowded_out += u32::from(blocks.contains_key(&[at.x, at.y, at.z]));
            }
            if ran >= 140 {
                assert!(
                    set.places[..set.len].iter().all(|place| held.contains(&place.at)),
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
        let [near, far] = [127, 128].map(|chunks| voxel([chunks * 16, 8, 8]));
        let mut set = CrackSet::new();
        let mut out = [(HOME, 0); CRACKS_A_TURN];
        set.choose(from, [near, far].into_iter(), 0);
        assert_eq!(set.turn(from, 0, |_| Some(1), &mut out), 1, "one is in reach");
        assert_eq!(out[0], (near, 1));
        // The player steps a chunk back between the choice and its turn, and on again after.
        set.choose(from, [near].into_iter(), 8);
        let back = voxel([-1, 8, 8]);
        assert_eq!(set.turn(back, 8, |_| Some(2), &mut out), 0, "no longer in reach when told");
        assert_eq!(set.turn(from, 10, |_| Some(2), &mut out), 0, "it has left the set");
        set.choose(from, [near].into_iter(), 16);
        assert_eq!(set.turn(from, 16, |_| Some(2), &mut out), 1, "and is chosen anew");
    }
}
