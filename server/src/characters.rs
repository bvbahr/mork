//! The characters the server keeps, one for each player who has joined it, named by the key the
//! player proved it holds (D-PGXHPDFUMPM7NPDX). A character outlives its sessions: a player who
//! joins again takes up where it left. The table is part of the server's block, so it cannot grow:
//! a player new to a server whose table is full takes the place of the least played character that
//! no seat plays and that has not been played long enough to be kept for good, and is declined when
//! there is none. Keys cost nothing to make, so without that, keys that join once and go would
//! fill the table and lock every new player out. What each character keeps is plain data, apart
//! from which seat plays it, so that saving the table is writing it out.

use mork_core::actors::position::MorkPosition;
use mork_core::movement::ActorState;
use mork_core::net::trust::Fingerprint;

/// What a character holds. Nothing yet: items come with the slice that adds them, and they live
/// here, so that whatever keeps a character keeps them with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Kit {}

/// What the server keeps of one player between its sessions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Character {
    pub(crate) player: Fingerprint,
    pub(crate) position: MorkPosition,
    /// Which way the character faces, in 65536ths of a turn.
    pub(crate) yaw: u16,
    pub(crate) kit: Kit,
    /// Ticks the character has been played, over the sessions that have ended.
    pub(crate) played: u64,
}

impl Character {
    /// How the character's actor enters the world: where it was left, at rest, so that it lands
    /// rather than carrying a fall across a session it was not in.
    pub(crate) fn state(&self) -> ActorState {
        ActorState { position: self.position, yaw: self.yaw, ..ActorState::default() }
    }

    fn keep(&mut self, state: &ActorState) {
        self.position = state.position;
        self.yaw = state.yaw;
    }
}

/// Where a character is in the table. A character no seat plays may be replaced, and its place
/// given to another player's, so an id is held only by the seat that plays it.
pub(crate) type CharacterId = usize;

/// The seat that plays a character, and the tick it took the character up at.
#[derive(Clone, Copy, Debug)]
struct Seated {
    seat: usize,
    since: u64,
}

/// Where `Characters::create` put a new character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Placed {
    /// In a place no character had.
    Added(CharacterId),
    /// In the place of a character that had not been played long enough to be kept.
    Replaced(CharacterId),
}

pub(crate) struct Characters {
    kept: Vec<Character>,
    /// The seat that plays each character, by the same index, while one does.
    seats: Vec<Option<Seated>>,
    /// Ticks of play after which a character is kept for good.
    keep_after: u64,
}

impl Characters {
    pub(crate) fn new(capacity: usize, keep_after_ticks: u64) -> Self {
        Self { kept: Vec::with_capacity(capacity), seats: Vec::with_capacity(capacity), keep_after: keep_after_ticks }
    }

    /// The heap of a table made for `capacity` characters.
    pub(crate) const fn bytes(capacity: usize) -> usize {
        capacity * (size_of::<Character>() + size_of::<Option<Seated>>())
    }

    /// The character of `player`, if it has one here.
    pub(crate) fn find(&self, player: Fingerprint) -> Option<CharacterId> {
        self.kept.iter().position(|character| character.player == player)
    }

    /// A new character for `player`, entering as `state`: in a place of its own while the table
    /// has one, else in the place of the character `replaceable` names; none when there is none.
    pub(crate) fn create(&mut self, player: Fingerprint, state: &ActorState) -> Option<Placed> {
        let mut character =
            Character { player, position: MorkPosition::default(), yaw: 0, kit: Kit::default(), played: 0 };
        character.keep(state);
        if self.kept.len() < self.kept.capacity() {
            self.kept.push(character);
            self.seats.push(None);
            return Some(Placed::Added(self.kept.len() - 1));
        }
        let id = self.replaceable()?;
        self.kept[id] = character;
        Some(Placed::Replaced(id))
    }

    /// The character a player new to a full table takes the place of: of those no seat plays and
    /// played less than the content keeps a character after, the least played, so that the
    /// players who stayed longest keep theirs. One pass over the table, made only for a stranger
    /// that finds it full.
    fn replaceable(&self) -> Option<CharacterId> {
        self.kept
            .iter()
            .zip(&self.seats)
            .enumerate()
            .filter(|(_, (character, seated))| seated.is_none() && character.played < self.keep_after)
            .min_by_key(|(_, (character, _))| character.played)
            .map(|(id, _)| id)
    }

    pub(crate) fn get(&self, id: CharacterId) -> &Character {
        &self.kept[id]
    }

    /// The seat that plays the character, while one does.
    pub(crate) fn seat(&self, id: CharacterId) -> Option<usize> {
        self.seats[id].map(|seated| seated.seat)
    }

    /// The character is played from `seat`, from `tick` on.
    pub(crate) fn take_up(&mut self, id: CharacterId, seat: usize, tick: u64) {
        self.seats[id] = Some(Seated { seat, since: tick });
    }

    /// Keeps where the character's actor was when it left the world.
    pub(crate) fn keep(&mut self, id: CharacterId, state: &ActorState) {
        self.kept[id].keep(state);
    }

    /// No seat plays the character any more, as of `tick`: its player may take it up again, and
    /// the session it ends counts to its play.
    pub(crate) fn let_go(&mut self, id: CharacterId, tick: u64) {
        if let Some(seated) = self.seats[id].take() {
            let character = &mut self.kept[id];
            character.played = character.played.saturating_add(tick.saturating_sub(seated.since));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ticks of play after which the tests' characters are kept.
    const KEEP_AFTER: u64 = 100;

    fn player(byte: u8) -> Fingerprint {
        Fingerprint([byte; 32])
    }

    fn at(x: i32) -> ActorState {
        ActorState {
            position: MorkPosition { chunk: [x, 0, 0], offset: [0.5; 3] },
            velocity: [1.0, -9.0, 0.0],
            grounded: true,
            yaw: 0x4000,
            pitch: 0,
        }
    }

    fn added(placed: Option<Placed>) -> CharacterId {
        let Some(Placed::Added(id)) = placed else { panic!("no place of its own: {placed:?}") };
        id
    }

    /// A table of `capacity` characters, each played once for the ticks given, in turn.
    fn played(capacity: usize, ticks: &[u64]) -> Characters {
        let mut table = Characters::new(capacity, KEEP_AFTER);
        for (index, &ticks) in ticks.iter().enumerate() {
            let id = added(table.create(player(u8::try_from(index).expect("few") + 1), &at(0)));
            table.take_up(id, 0, 1000);
            table.let_go(id, 1000 + ticks);
        }
        table
    }

    #[test]
    fn a_character_is_found_by_its_player_and_enters_where_it_was_kept_at_rest() {
        let mut table = Characters::new(2, KEEP_AFTER);
        let id = added(table.create(player(1), &at(3)));
        assert_eq!(table.find(player(1)), Some(id));
        assert_eq!(table.find(player(2)), None);

        table.keep(id, &at(7));
        let entered = table.get(id).state();
        assert_eq!(entered.position, at(7).position);
        assert_eq!(entered.yaw, at(7).yaw);
        assert_eq!(entered.velocity, [0.0; 3], "a character enters at rest");
    }

    #[test]
    fn a_character_is_played_from_one_seat_until_let_go_and_counts_its_play() {
        let mut table = Characters::new(1, KEEP_AFTER);
        let id = added(table.create(player(1), &at(0)));
        assert_eq!(table.seat(id), None);
        table.take_up(id, 3, 10);
        assert_eq!(table.seat(id), Some(3));
        table.let_go(id, 25);
        assert_eq!(table.seat(id), None);
        table.take_up(id, 1, 40);
        table.let_go(id, 45);
        assert_eq!(table.get(id).played, 20, "both sessions count");
    }

    #[test]
    fn a_table_filled_by_keys_that_came_and_went_still_takes_a_new_player_in_the_least_played_place() {
        let mut table = played(3, &[5, 1, 9]);
        let placed = table.create(player(9), &at(4)).expect("a place");
        assert_eq!(placed, Placed::Replaced(1));
        assert_eq!(table.find(player(2)), None, "the least played character is gone");
        assert_eq!(table.find(player(9)), Some(1));
        assert_eq!(table.get(1).played, 0, "the new character starts its own play");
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
}
