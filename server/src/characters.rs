//! The characters the server keeps, one for each player who has joined it, named by the key the
//! player proved it holds (D-PGXHPDFUMPM7NPDX). A character outlives its sessions: a player who
//! joins again takes up where it left. The table is part of the server's block, so it cannot grow:
//! a player new to a server whose table is full takes the place of the least played character that
//! no seat plays and that has not been played long enough to be kept for good, and is declined when
//! there is none. Keys cost nothing to make, so without that, keys that join once and go would
//! fill the table and lock every new player out. What each character keeps is plain data, apart
//! from which seat plays it, so that saving the table is writing it out. A character's kit is its row
//! of the kit table beside it, sized from the items content's slots (D-P4LVRTC4GUFM4IHU), so
//! that a character stays of one size whatever a kit holds.

mod play;
use mork_core::actors::position::MorkPosition;
use mork_core::content::SpawnKit;
use mork_core::movement::ActorState;
use mork_core::net::trust::Fingerprint;
pub(crate) use play::Play;

/// What a character has, slot by slot: an item number in each, 0 an empty slot, and the slot it
/// wields; an empty slot wielded is an empty hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Kit<'a> {
    pub(crate) items: &'a [u8],
    pub(crate) wielded_slot: u8,
}

impl Kit<'_> {
    /// The item in the wielded slot, 0 for an empty hand.
    pub(crate) fn wielded(&self) -> u8 {
        self.items[usize::from(self.wielded_slot)]
    }
}

/// What the server keeps of one player between its sessions, besides its kit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Character {
    pub(crate) player: Fingerprint,
    pub(crate) position: MorkPosition,
    /// Which way the character faces, in 65536ths of a turn.
    pub(crate) yaw: u16,
    /// Play over ended sessions, plus the active session in a checkpoint only.
    pub(crate) played: Play,
}

impl Character {
    /// How the character's actor enters the world: where it was left, at rest, so that it lands
    /// rather than carrying a fall across a session it was not in; and walking, so that a movement
    /// mode is asked for again, of a server whose grant may have changed since.
    pub(crate) fn state(&self) -> ActorState {
        ActorState { position: self.position, yaw: self.yaw, ..ActorState::default() }
    }

    /// Whether the character has been played the `keep_after` whole seconds that keep it for good;
    /// a character played exactly that long is kept.
    pub(crate) fn kept_for_good(&self, keep_after: u64) -> bool {
        self.played.seconds >= keep_after
    }

    fn keep(&mut self, state: &ActorState) {
        self.position = state.position;
        self.yaw = state.yaw;
    }
}

/// Where a character is in the table. A character no seat plays may be replaced, and its place
/// given to another player's, unless it is held for its player (`Claim::Held`). An id is kept
/// only by the seat that plays it: a held seat finds its player's by the fingerprint.
pub(crate) type CharacterId = usize;

/// The seat that plays a character, and the tick it took the character up at.
#[derive(Clone, Copy, Debug)]
struct Seated {
    seat: usize,
    since: u64,
}

/// Who has a character, which only one that nobody has may be replaced.
#[derive(Clone, Copy, Debug)]
enum Claim {
    Nobody,
    /// A seat plays it.
    Played(Seated),
    /// A seat is held for its player, who plays nothing while it is.
    Held,
}

/// Where `Characters::create` put a new character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Placed {
    /// In a place no character had.
    Added(CharacterId),
    /// In the place of a character that had not been played long enough to be kept.
    Replaced(CharacterId),
}

/// The kits of the characters, a row for every place in the table, by the same index: each row's
/// items, `slots` of them, and its wielded slot. Made with the table, so it is never full on its own.
struct Kits {
    slots: usize,
    items: Box<[u8]>,
    wielded: Box<[u8]>,
}

impl Kits {
    fn new(capacity: usize, slots: usize) -> Self {
        Self {
            slots,
            items: vec![0; capacity * slots].into_boxed_slice(),
            wielded: vec![0; capacity].into_boxed_slice(),
        }
    }

    fn get(&self, id: CharacterId) -> Kit<'_> {
        Kit { items: &self.items[id * self.slots..][..self.slots], wielded_slot: self.wielded[id] }
    }

    /// Writes the row of `id` whole as `spawn`, its first slot wielded, so nothing of the kit it held survives.
    fn reset(&mut self, id: CharacterId, spawn: &SpawnKit) {
        self.items[id * self.slots..][..self.slots].copy_from_slice(spawn.items());
        self.wielded[id] = 0;
    }

    fn wield(&mut self, id: CharacterId, slot: u8) {
        assert!(usize::from(slot) < self.slots, "slot {slot} is past the kit's {} slots", self.slots);
        self.wielded[id] = slot;
    }
}

/// Seat-free, dense rows in replacement tie-break order. Only occupied slots travel to disk.
pub(crate) struct SavedCharacters {
    pub(crate) rows: Vec<Character>,
    pub(crate) items: Box<[u8]>,
    pub(crate) hands: Box<[u8]>,
    pub(crate) slots: usize,
}

impl SavedCharacters {
    pub(crate) fn new(capacity: usize, slots: usize) -> Self {
        Self {
            rows: Vec::with_capacity(capacity),
            items: vec![0; capacity * slots].into(),
            hands: vec![0; capacity].into(),
            slots,
        }
    }

    pub(crate) const fn bytes(capacity: usize, slots: usize) -> usize {
        capacity * (size_of::<Character>() + slots + 1)
    }

    /// Drops the row at `at`, the others keeping their order, kits and hands.
    pub(crate) fn remove(&mut self, at: usize) {
        let (slots, rows) = (self.slots, self.rows.len());
        self.rows.remove(at);
        self.items.copy_within((at + 1) * slots..rows * slots, at * slots);
        self.items[(rows - 1) * slots..rows * slots].fill(0);
        self.hands.copy_within(at + 1..rows, at);
        self.hands[rows - 1] = 0;
    }
}

pub(crate) struct Characters {
    kept: Vec<Character>,
    /// Who has each character, by the same index.
    claims: Vec<Claim>,
    /// The ids of the characters in the order of their players' fingerprints, so that a player's
    /// character is found by bisection (D-PSG42SGCEEZ762OS: sized at `new`, never grown). It is
    /// derived from the rows, so a save keeps none of it and a reload rebuilds it.
    index: Vec<CharacterId>,
    kits: Kits,
    /// What a new character's kit is.
    spawn_kit: SpawnKit,
    /// Whole seconds after which a character is kept for good.
    keep_after: u64,
    hz: u32,
}

impl Characters {
    pub(crate) fn new(capacity: usize, keep_after: u64, hz: u32, spawn_kit: SpawnKit) -> Self {
        Self {
            kept: Vec::with_capacity(capacity),
            claims: Vec::with_capacity(capacity),
            index: Vec::with_capacity(capacity),
            kits: Kits::new(capacity, spawn_kit.slots()),
            spawn_kit,
            keep_after,
            hz,
        }
    }

    /// The heap of a table made for `capacity` characters whose kits have `kit_slots` slots: each
    /// character's row of the kit table is a byte a slot and its wielded slot's.
    pub(crate) const fn bytes(capacity: usize, kit_slots: usize) -> usize {
        capacity * (size_of::<Character>() + size_of::<Claim>() + size_of::<CharacterId>() + kit_slots + 1)
    }

    /// Where `player`'s character is in the index, or where it would go, bisecting the index and
    /// calling `compared` for each fingerprint it looks at.
    fn locate(&self, player: Fingerprint, mut compared: impl FnMut()) -> Result<usize, usize> {
        self.index.binary_search_by(|&id| {
            compared();
            self.kept[id].player.0.cmp(&player.0)
        })
    }

    /// The character of `player`, if it has one here.
    pub(crate) fn find(&self, player: Fingerprint) -> Option<CharacterId> {
        self.locate(player, || {}).ok().map(|at| self.index[at])
    }

    /// A new character for `player`, entering as `state` with the spawn kit: in a place of its own
    /// while the table has one, else in the place of the character `replaceable` names, whose kit
    /// goes with it; none when there is none. `player` has no character here yet (`find`).
    pub(crate) fn create(&mut self, player: Fingerprint, state: &ActorState) -> Option<Placed> {
        let mut character = Character { player, position: MorkPosition::default(), yaw: 0, played: Play::ZERO };
        character.keep(state);
        let placed = if self.kept.len() < self.kept.capacity() {
            self.kept.push(character);
            self.claims.push(Claim::Nobody);
            Placed::Added(self.kept.len() - 1)
        } else {
            let id = self.replaceable()?;
            let gone = self.locate(self.kept[id].player, || {}).expect("a character is in the index");
            self.index.remove(gone);
            self.kept[id] = character;
            Placed::Replaced(id)
        };
        let (Placed::Added(id) | Placed::Replaced(id)) = placed;
        let at = self.locate(player, || {}).expect_err("a new character's player has none yet");
        self.index.insert(at, id);
        self.kits.reset(id, &self.spawn_kit);
        Some(placed)
    }

    /// The character a player new to a full table takes the place of: of those no seat plays or is held for, and
    /// played less than the content keeps a character after, the least played, so that the
    /// players who stayed longest keep theirs. One pass over the table, made only for a stranger
    /// that finds it full.
    fn replaceable(&self) -> Option<CharacterId> {
        self.kept
            .iter()
            .zip(&self.claims)
            .enumerate()
            .filter(|(_, (character, claim))| {
                matches!(claim, Claim::Nobody) && !character.kept_for_good(self.keep_after)
            })
            .min_by_key(|(_, (character, _))| character.played)
            .map(|(id, _)| id)
    }

    pub(crate) fn get(&self, id: CharacterId) -> &Character {
        &self.kept[id]
    }

    /// The character's kit, which it keeps across its sessions.
    pub(crate) fn kit(&self, id: CharacterId) -> Kit<'_> {
        self.kits.get(id)
    }

    /// The character takes its kit's `slot` into the hand, whatever the slot holds: an empty one
    /// empties the hand. The slot is one of the kit's, which the session judged as the input came.
    pub(crate) fn wield(&mut self, id: CharacterId, slot: u8) {
        self.kits.wield(id, slot);
    }

    /// The seat that plays the character, while one does.
    pub(crate) fn seat(&self, id: CharacterId) -> Option<usize> {
        match self.claims[id] {
            Claim::Played(seated) => Some(seated.seat),
            Claim::Nobody | Claim::Held => None,
        }
    }

    /// The character is played from `seat`, from `tick` on.
    pub(crate) fn take_up(&mut self, id: CharacterId, seat: usize, tick: u64) {
        self.claims[id] = Claim::Played(Seated { seat, since: tick });
    }

    /// Keeps a character no seat plays for its player, so that no other takes its place.
    pub(crate) fn hold(&mut self, id: CharacterId) {
        debug_assert!(matches!(self.claims[id], Claim::Nobody), "a character is held once it is let go");
        self.claims[id] = Claim::Held;
    }

    /// Ends the hold of a character whose player did not come back.
    pub(crate) fn end_hold(&mut self, id: CharacterId) {
        debug_assert!(matches!(self.claims[id], Claim::Held), "only a held character's hold ends");
        self.claims[id] = Claim::Nobody;
    }

    /// Keeps where the character's actor was when it left the world.
    pub(crate) fn keep(&mut self, id: CharacterId, state: &ActorState) {
        self.kept[id].keep(state);
    }

    pub(crate) fn capture(&self, out: &mut SavedCharacters, tick: u64, actor: impl Fn(usize) -> Option<ActorState>) {
        out.rows.clear();
        out.rows.extend_from_slice(&self.kept);
        for (row, claim) in out.rows.iter_mut().zip(&self.claims) {
            if let Claim::Played(seated) = claim {
                if let Some(state) = actor(seated.seat) {
                    row.keep(&state);
                }
                row.played = row.played.plus(tick.saturating_sub(seated.since), self.hz);
            }
        }
        out.items.copy_from_slice(&self.kits.items);
        out.hands.copy_from_slice(&self.kits.wielded);
    }

    /// Takes the saved rows, which the codec has judged to hold no player twice, and builds the index.
    pub(crate) fn restore(&mut self, saved: &SavedCharacters) {
        assert_eq!(self.kept.len(), 0);
        self.kept.extend_from_slice(&saved.rows);
        self.claims.resize(self.kept.len(), Claim::Nobody);
        self.index.extend(0..self.kept.len());
        let kept = &self.kept;
        self.index.sort_unstable_by_key(|&id| kept[id].player.0);
        assert!(
            self.index.windows(2).all(|pair| kept[pair[0]].player != kept[pair[1]].player),
            "a saved player has one character"
        );
        self.kits.items.copy_from_slice(&saved.items);
        self.kits.wielded.copy_from_slice(&saved.hands);
    }

    /// No seat plays the character any more, as of `tick`: its player may take it up again, and
    /// the session it ends counts to its play.
    pub(crate) fn let_go(&mut self, id: CharacterId, tick: u64) {
        if let Claim::Played(seated) = self.claims[id] {
            self.claims[id] = Claim::Nobody;
            let character = &mut self.kept[id];
            character.played = character.played.plus(tick.saturating_sub(seated.since), self.hz);
        }
    }
}

#[cfg(test)]
mod tests {
    use mork_core::movement::MorkMovementMode;

    use super::*;

    /// Whole seconds of play after which the tests' characters are kept.
    const KEEP_AFTER: u64 = 100;

    fn player(byte: u8) -> Fingerprint {
        Fingerprint([byte; 32])
    }

    /// The test content's spawn kit.
    fn spawn_kit() -> SpawnKit {
        crate::block::test_shared().items().spawn_kit()
    }

    /// A table of `capacity` characters with the test content's spawn kit.
    fn new_table(capacity: usize) -> Characters {
        Characters::new(capacity, KEEP_AFTER, 1, spawn_kit())
    }

    /// Gives the character a kit of its own, unlike the spawn kit, as play will once items can move,
    /// and wields its last slot.
    fn change_kit(table: &mut Characters, id: CharacterId) {
        let slots = table.kits.slots;
        for (slot, item) in table.kits.items[id * slots..][..slots].iter_mut().enumerate() {
            *item = u8::try_from(slot).expect("few") + 7;
        }
        table.wield(id, u8::try_from(slots - 1).expect("few"));
        assert_ne!(table.kit(id), Kit { items: spawn_kit().items(), wielded_slot: 0 });
    }

    fn at(x: i32) -> ActorState {
        ActorState {
            position: MorkPosition { chunk: [x, 0, 0], offset: [0.5; 3] },
            velocity: [1.0, -9.0, 0.0],
            grounded: true,
            yaw: 0x4000,
            pitch: 0,
            mode: MorkMovementMode::Fly,
            ..ActorState::default()
        }
    }

    fn added(placed: Option<Placed>) -> CharacterId {
        let Some(Placed::Added(id)) = placed else { panic!("no place of its own: {placed:?}") };
        id
    }

    /// A table of `capacity` characters, each played once for the ticks given, in turn.
    fn played(capacity: usize, ticks: &[u64]) -> Characters {
        let mut table = new_table(capacity);
        for (index, &ticks) in ticks.iter().enumerate() {
            let id = added(table.create(player(u8::try_from(index).expect("few") + 1), &at(0)));
            table.take_up(id, 0, 1000);
            table.let_go(id, 1000 + ticks);
        }
        table
    }

    #[test]
    fn a_character_is_found_by_its_player_and_enters_where_it_was_kept_at_rest() {
        let mut table = new_table(2);
        let id = added(table.create(player(1), &at(3)));
        assert_eq!(table.find(player(1)), Some(id));
        assert_eq!(table.find(player(2)), None);

        table.keep(id, &at(7));
        let entered = table.get(id).state();
        assert_eq!(entered.position, at(7).position);
        assert_eq!(entered.yaw, at(7).yaw);
        assert_eq!(entered.velocity, [0.0; 3], "a character enters at rest");
        assert_eq!(entered.mode, MorkMovementMode::Walk, "and walking, whatever it was granted before");
    }

    #[test]
    fn cuts_project_active_play_once_and_restore_a_non_spawn_kit_unseated() {
        use crate::block::{test_options, test_shared};
        use crate::storage::{Cut, Room, Seeds, WorldFile};
        let options = test_options(|content| content.capacity.characters = 1);
        let room = Room::new(&options.content, spawn_kit().slots(), false, false);
        let folder = mork_test_support::Scratch::new("character-cut");
        let (mut file, mut store, mut plants) =
            WorldFile::open(folder.path(), test_shared(), room, || Seeds { terrain: 1, secret: 2 }).expect("create");
        let mut table = Characters::new(1, KEEP_AFTER, 30, spawn_kit());
        let id = added(table.create(player(1), &at(1)));
        table.take_up(id, 0, 7);
        table.kits.items.swap(0, 1);
        table.wield(id, 1);
        assert_ne!(table.kit(id).items, spawn_kit().items());
        for tick in [8, 24, 36] {
            table.capture(&mut file.image.characters, tick, |_| Some(at(3)));
            file.capture(&mut store, &mut plants, Cut::default());
            file.publish().expect("save");
        }
        drop(file);
        let (file, _, _) = WorldFile::open(folder.path(), test_shared(), room, || unreachable!()).expect("reload");
        let mut loaded = Characters::new(1, KEEP_AFTER, 20, spawn_kit());
        loaded.restore(&file.image.characters);
        assert_eq!(loaded.seat(id), None);
        assert_eq!(loaded.kit(id), table.kit(id));
        assert_eq!(loaded.get(id).position, at(3).position);
        assert_eq!(loaded.get(id).played, Play::ZERO.plus(29, 30));
        table.let_go(id, 36);
        assert_eq!(table.get(id).played, loaded.get(id).played);
    }

    #[test]
    fn a_character_is_played_from_one_seat_until_let_go_and_counts_its_play() {
        let mut table = new_table(1);
        let id = added(table.create(player(1), &at(0)));
        assert_eq!(table.seat(id), None);
        table.take_up(id, 3, 10);
        assert_eq!(table.seat(id), Some(3));
        table.let_go(id, 25);
        assert_eq!(table.seat(id), None);
        table.take_up(id, 1, 40);
        table.let_go(id, 45);
        assert_eq!(table.get(id).played.seconds, 20, "both sessions count");
    }

    #[test]
    fn a_new_character_has_the_spawn_kit_with_its_first_slot_wielded() {
        let spawn = spawn_kit();
        assert!(spawn.items()[0] != 0, "the test content's spawn kit wields an item first");
        let mut table = new_table(2);
        let id = added(table.create(player(1), &at(0)));
        assert_eq!(table.kit(id), Kit { items: spawn.items(), wielded_slot: 0 });
        assert_eq!(table.kit(id).wielded(), spawn.items()[0]);
    }

    #[test]
    fn a_character_wields_what_the_slot_it_takes_holds_and_an_empty_slot_empties_its_hand() {
        let spawn = spawn_kit();
        let empty = spawn.items().iter().position(|&item| item == 0).expect("the test content's kit has an empty slot");
        let mut table = new_table(1);
        let id = added(table.create(player(1), &at(0)));
        for (slot, &item) in spawn.items().iter().enumerate() {
            table.wield(id, u8::try_from(slot).expect("few"));
            assert_eq!(table.kit(id).wielded(), item, "slot {slot}");
        }
        table.wield(id, u8::try_from(empty).expect("few"));
        assert_eq!(table.kit(id).wielded(), 0);
    }

    #[test]
    fn a_character_taken_up_again_keeps_its_kit_and_its_hand() {
        let mut table = new_table(1);
        let id = added(table.create(player(1), &at(0)));
        table.take_up(id, 0, 10);
        change_kit(&mut table, id);
        let changed = (table.kit(id).items.to_vec(), table.kit(id).wielded_slot);
        table.keep(id, &at(4));
        table.let_go(id, 20);
        assert_eq!(table.find(player(1)), Some(id));
        table.take_up(id, 0, 30);
        assert_eq!((table.kit(id).items.to_vec(), table.kit(id).wielded_slot), changed);
    }

    #[test]
    fn a_character_put_in_the_place_of_another_starts_with_the_spawn_kit_and_its_first_slot_wielded() {
        let mut table = played(1, &[0]);
        change_kit(&mut table, 0);
        assert_eq!(table.create(player(9), &at(0)), Some(Placed::Replaced(0)));
        assert_eq!(table.kit(0), Kit { items: spawn_kit().items(), wielded_slot: 0 }, "nothing of the kit survives");
    }

    #[test]
    fn a_table_filled_by_keys_that_came_and_went_still_takes_a_new_player_in_the_least_played_place() {
        let mut table = played(3, &[5, 1, 9]);
        let placed = table.create(player(9), &at(4)).expect("a place");
        assert_eq!(placed, Placed::Replaced(1));
        assert_eq!(table.find(player(2)), None, "the least played character is gone");
        assert_eq!(table.find(player(9)), Some(1));
        assert_eq!(table.get(1).played, Play::ZERO, "the new character starts its own play");
        assert_eq!(table.kept.capacity(), 3, "the table never grows");
    }

    #[test]
    fn a_character_played_past_the_threshold_is_never_replaced() {
        let mut table = played(2, &[KEEP_AFTER, KEEP_AFTER + 50]);
        assert_eq!(table.create(player(9), &at(0)), None);
        assert!(table.find(player(1)).is_some() && table.find(player(2)).is_some());
    }

    #[test]
    fn a_character_a_seat_plays_is_never_replaced() {
        let mut table = played(2, &[0, 0]);
        table.take_up(0, 0, 2000);
        table.take_up(1, 1, 2000);
        assert_eq!(table.create(player(9), &at(0)), None);
        table.let_go(1, 2001);
        assert_eq!(table.create(player(9), &at(0)), Some(Placed::Replaced(1)), "the one let go may be");
        assert_eq!(table.seat(0), Some(0), "the one still played is kept");
    }

    /// A table whose rows hold `plays`, in order, as a restart finds them: unseated, at `hz`.
    fn restored(hz: u32, plays: &[Play]) -> Characters {
        let mut saved = SavedCharacters::new(plays.len(), spawn_kit().slots());
        for (index, &played) in plays.iter().enumerate() {
            let player = player(u8::try_from(index).expect("few") + 1);
            saved.rows.push(Character { player, position: MorkPosition::default(), yaw: 0, played });
        }
        let mut table = Characters::new(plays.len(), KEEP_AFTER, hz, spawn_kit());
        table.restore(&saved);
        table
    }

    #[test]
    fn a_flush_projects_play_a_leave_commits_it_and_a_takeover_counts_on_from_there() {
        let mut table = Characters::new(2, KEEP_AFTER, 30, spawn_kit());
        let mut flushed = SavedCharacters::new(2, spawn_kit().slots());
        let id = added(table.create(player(1), &at(0)));
        table.take_up(id, 0, 10);
        for tick in [11, 25, 25, 39] {
            table.capture(&mut flushed, tick, |_| None);
            assert_eq!(flushed.rows[0].played, Play::ZERO.plus(tick - 10, 30), "flush at {tick}");
            assert_eq!(table.get(id).played, Play::ZERO, "a flush leaves the live row as it was");
        }
        table.let_go(id, 39);
        let once = Play::ZERO.plus(29, 30);
        assert_eq!(table.get(id).played, once, "the leave counts the session once");
        table.let_go(id, 100);
        table.capture(&mut flushed, 100, |_| None);
        assert_eq!((table.get(id).played, flushed.rows[0].played), (once, once), "nothing counts while unseated");

        table.take_up(id, 1, 50);
        table.capture(&mut flushed, 60, |_| None);
        assert_eq!(flushed.rows[0].played, once.plus(10, 30), "a takeover counts on from the leave");
        table.let_go(id, 80);
        assert_eq!(table.get(id).played, Play::ZERO.plus(29 + 30, 30));
    }

    /// One server's session of `ticks` at `hz`, flushed through a save and a reload: the play the
    /// character holds afterwards.
    fn flushed_session(folder: &std::path::Path, hz: u32, ticks: u64) -> Play {
        use crate::block::{test_options, test_shared};
        use crate::storage::{Cut, Room, Seeds, WorldFile};
        let options = test_options(|content| content.capacity.characters = 1);
        let room = Room::new(&options.content, spawn_kit().slots(), false, false);
        let (mut file, mut store, mut plants) =
            WorldFile::open(folder, test_shared(), room, || Seeds { terrain: 1, secret: 2 }).expect("open");
        let mut table = Characters::new(1, KEEP_AFTER, hz, spawn_kit());
        if file.image.characters.rows.is_empty() {
            table.create(player(1), &at(0)).expect("a place");
        } else {
            table.restore(&file.image.characters);
        }
        table.take_up(0, 0, 0);
        table.capture(&mut file.image.characters, ticks, |_| None);
        file.capture(&mut store, &mut plants, Cut::default());
        file.publish().expect("save");
        file.image.characters.rows[0].played
    }

    #[test]
    fn play_round_trips_between_tick_rates_without_loss() {
        let folder = mork_test_support::Scratch::new("play-rates");
        let mut sixtieths = 0;
        for round in 0..8 {
            // 29 ticks at 30 Hz are 58/60 of a second; 7 at 20 Hz are 21/60: no rate's whole ticks fall on the other's.
            for (hz, ticks, weight) in [(30, 29, 58), (20, 7, 21)] {
                sixtieths += weight;
                let played = flushed_session(folder.path(), hz, ticks);
                assert_eq!(played, Play::ZERO.plus(sixtieths, 60), "round {round} at {hz} Hz");
            }
        }
        assert_eq!(sixtieths, 8 * 79);
    }

    #[test]
    fn newcomers_replace_the_least_played_in_table_order_and_keep_whoever_reached_the_threshold() {
        let (below_30, below_60) = (Play::ZERO.plus(100 * 30 - 1, 30), Play::ZERO.plus(100 * 60 - 2, 60));
        assert_eq!(below_30, below_60, "the same play, made at two rates");
        let mut table = restored(
            30,
            &[
                Play::ZERO.plus(100 * 30, 30),     // exactly at the threshold: kept
                below_30,                          // 99 s and 29/30: not yet
                below_60,                          // a tie with it, later in the table
                Play::ZERO.plus(100 * 30 + 1, 30), // just above
                Play::ZERO.plus(40 * 20 + 7, 20),  // far below
            ],
        );
        let mut replaced = Vec::new();
        for (newcomer, seat) in (10_u8..).zip(0..) {
            let Some(Placed::Replaced(id)) = table.create(player(newcomer), &at(0)) else { break };
            table.take_up(id, seat, 0);
            replaced.push(id);
        }
        assert_eq!(replaced, [4, 1, 2], "least played first, a tie to the earlier row");
        assert_eq!(table.create(player(99), &at(0)), None, "what is left reached the threshold");
        assert!(table.find(player(1)).is_some() && table.find(player(4)).is_some());
    }

    /// A fingerprint of no pattern a sorted table could lean on.
    fn scattered(n: u32) -> Fingerprint {
        let mut state = u64::from(n).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut bytes = [0; 32];
        for byte in &mut bytes {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *byte = state.to_le_bytes()[4];
        }
        Fingerprint(bytes)
    }

    /// Every character found where a scan of the rows finds it, for the players of `probes` and
    /// of every row, and found in at most `most` comparisons.
    fn assert_agrees_with_a_scan(table: &Characters, probes: impl Iterator<Item = Fingerprint>, most: u32) {
        assert_eq!(table.index.len(), table.kept.len());
        assert!(table.index.windows(2).all(|pair| table.kept[pair[0]].player.0 < table.kept[pair[1]].player.0));
        let rows = table.kept.iter().map(|character| character.player);
        let mut worst = 0;
        for probe in rows.chain(probes) {
            let (mut compared, scanned) = (0, table.kept.iter().position(|character| character.player == probe));
            let located = table.locate(probe, || compared += 1).ok().map(|at| table.index[at]);
            assert_eq!(located, scanned, "{probe}");
            assert_eq!(table.find(probe), scanned);
            assert!(compared <= most, "{compared} comparisons for a table of {}", table.kept.len());
            worst = worst.max(compared);
        }
        assert!(worst + 1 >= most, "a table of {} rows is bisected, not skipped: worst {worst}", table.kept.len());
    }

    #[test]
    fn the_index_agrees_with_a_scan_at_the_most_characters_through_mutations_and_a_reload() {
        use crate::block::{test_options, test_shared};
        use crate::storage::{Cut, Room, Seeds, WorldFile};
        use mork_core::content::MAX_CHARACTERS;
        let capacity = MAX_CHARACTERS as usize;
        let most = capacity.ilog2() + 1;
        let strangers = || (0..300).map(|n| scattered(1_000_000 + n));
        let mut table = Characters::new(capacity, KEEP_AFTER, 20, spawn_kit());
        for n in 0..capacity {
            let id = added(table.create(scattered(u32::try_from(n).expect("few")), &at(0)));
            let ticks = 20 * (n as u64 % 150); // a third of the table is kept for good
            table.take_up(id, 0, 0);
            table.let_go(id, ticks);
        }
        assert_eq!(table.create(scattered(u32::MAX), &at(0)), Some(Placed::Replaced(0)), "full, and with a place");
        assert_agrees_with_a_scan(&table, strangers(), most);

        // Replacements, one seated each, then some released and others replaced in their turn.
        let mut seats = Vec::new();
        for (n, stranger) in strangers().enumerate() {
            let Some(Placed::Replaced(id)) = table.create(stranger, &at(1)) else { panic!("a place for {n}") };
            table.take_up(id, 0, 0);
            seats.push(id);
        }
        for &id in seats.iter().step_by(2) {
            table.let_go(id, 5);
        }
        table.take_up(seats[0], 1, 5);
        assert_agrees_with_a_scan(&table, strangers(), most);
        assert!(strangers().all(|stranger| table.find(stranger).is_some()), "every newcomer is found");

        let options = test_options(|content| content.capacity.characters = MAX_CHARACTERS);
        let room = Room::new(&options.content, spawn_kit().slots(), false, false);
        let folder = mork_test_support::Scratch::new("index-reload");
        let (mut file, mut store, mut plants) =
            WorldFile::open(folder.path(), test_shared(), room, || Seeds { terrain: 1, secret: 2 }).expect("create");
        table.capture(&mut file.image.characters, 7, |_| None);
        let played = |id: CharacterId| file.image.characters.rows[id].played;
        assert_eq!(played(seats[0]), Play::ZERO.plus(7, 20), "five ticks let go and two since, each counted once");
        assert_eq!(played(seats[1]), Play::ZERO.plus(7, 20), "seven ticks seated throughout");
        file.capture(&mut store, &mut plants, Cut::default());
        file.publish().expect("save");
        drop(file);
        let (file, _, _) = WorldFile::open(folder.path(), test_shared(), room, || unreachable!()).expect("reload");
        let mut loaded = Characters::new(capacity, KEEP_AFTER, 20, spawn_kit());
        loaded.restore(&file.image.characters);
        assert_agrees_with_a_scan(&loaded, strangers(), most);
        for stranger in strangers() {
            let id = loaded.find(stranger).expect("kept across the reload");
            assert_eq!(loaded.get(id).player, stranger);
        }
        assert!(matches!(loaded.create(scattered(2_000_000), &at(0)), Some(Placed::Replaced(_))));
        assert_agrees_with_a_scan(&loaded, strangers(), most);
    }

    /// A full table churned between saves, as the sim does it: strangers replace the least played,
    /// seats take characters up and let them go, kits change, and every cut captures, encodes and
    /// publishes. The table and the saved rows are their declared sizes, and nothing past their
    /// making allocates: not the index's removals and insertions, not the capture, not the write.
    #[test]
    fn a_full_table_churned_across_repeated_saves_allocates_nothing_and_reloads_as_it_was() {
        use crate::block::{test_options, test_shared};
        use crate::storage::{Cut, Room, Seeds, WorldFile};
        use mork_test_support::{Scratch, thread_allocations, thread_live_bytes};
        const CAPACITY: usize = 64;
        const CUTS: u64 = 5;
        const NEWCOMERS: u32 = 24;
        let (kit, slots) = (spawn_kit(), spawn_kit().slots());
        let most = CAPACITY.ilog2() + 1;
        let before = thread_live_bytes();
        let mut table = Characters::new(CAPACITY, KEEP_AFTER, 20, kit);
        let made = usize::try_from(thread_live_bytes() - before).expect("allocated");
        assert_eq!(made, Characters::bytes(CAPACITY, slots), "the table is the size it declares");
        let before = thread_live_bytes();
        let saved = SavedCharacters::new(CAPACITY, slots);
        let made = usize::try_from(thread_live_bytes() - before).expect("allocated");
        assert_eq!(made, SavedCharacters::bytes(CAPACITY, slots), "its saved rows are the size they declare");
        drop(saved);

        let options = test_options(|content| content.capacity.characters = u32::try_from(CAPACITY).expect("few"));
        let room = Room::new(&options.content, slots, false, false);
        let folder = Scratch::new("character-churn");
        let (mut file, mut store, mut plants) =
            WorldFile::open(folder.path(), test_shared(), room, || Seeds { terrain: 1, secret: 2 }).expect("create");
        for n in 0..CAPACITY {
            let id = added(table.create(scattered(u32::try_from(n).expect("few")), &at(0)));
            table.take_up(id, 0, 0);
            table.let_go(id, 20 * (n as u64 % 7)); // a few seconds each, far from kept for good
        }
        let mut seated = Vec::with_capacity(NEWCOMERS as usize);
        let (allocations, live) = (thread_allocations(), thread_live_bytes());
        let mut tick = 100;
        for cut in 0..CUTS {
            for id in seated.drain(..) {
                table.let_go(id, tick);
            }
            for newcomer in 0..NEWCOMERS {
                let player = scattered(1_000 + u32::try_from(cut).expect("few") * NEWCOMERS + newcomer);
                let Some(Placed::Replaced(id)) = table.create(player, &at(1)) else { panic!("a place for {player}") };
                table.take_up(id, usize::try_from(newcomer).expect("few"), tick);
                table.wield(id, 1);
                seated.push(id);
            }
            tick += 40;
            table.capture(&mut file.image.characters, tick, |_| Some(at(2)));
            file.capture(&mut store, &mut plants, Cut { game_ms: tick, stopped_at: None });
            file.publish().expect("save");
        }
        for id in seated.drain(..) {
            table.let_go(id, tick);
        }
        assert_eq!(thread_allocations(), allocations, "churn and cuts allocate nothing");
        assert_eq!(thread_live_bytes(), live);
        assert_agrees_with_a_scan(&table, (0..300).map(|n| scattered(10_000 + n)), most);
        table.capture(&mut file.image.characters, tick, |_| None);
        file.capture(&mut store, &mut plants, Cut::default());
        file.publish().expect("last save");
        drop(file);
        let (file, _, _) = WorldFile::open(folder.path(), test_shared(), room, || unreachable!()).expect("reload");
        let mut loaded = Characters::new(CAPACITY, KEEP_AFTER, 20, kit);
        loaded.restore(&file.image.characters);
        assert_eq!(loaded.kept, table.kept, "every row, in order, as it was");
        assert_eq!(loaded.kits.items, table.kits.items);
        assert_eq!(loaded.kits.wielded, table.kits.wielded);
        assert_agrees_with_a_scan(&loaded, (0..300).map(|n| scattered(10_000 + n)), most);
    }
}
