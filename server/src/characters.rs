//! The characters the server keeps, one for each player who has joined it, named by the key the
//! player proved it holds (D-PGXHPDFUMPM7NPDX). A character outlives its sessions: a player who
//! joins again takes up where it left. The table is part of the server's block, so a player new to
//! a server whose table is full is refused. What each character keeps is plain data, apart from
//! which seat plays it, so that saving the table is writing it out.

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

/// Where a character is in the table, for as long as the server runs: characters are never removed.
pub(crate) type CharacterId = usize;

pub(crate) struct Characters {
    kept: Vec<Character>,
    /// The seat that plays each character, by the same index, while one does.
    seats: Vec<Option<usize>>,
}

impl Characters {
    pub(crate) fn new(capacity: usize) -> Self {
        Self { kept: Vec::with_capacity(capacity), seats: Vec::with_capacity(capacity) }
    }

    /// The heap of a table made for `capacity` characters.
    pub(crate) const fn bytes(capacity: usize) -> usize {
        capacity * (size_of::<Character>() + size_of::<Option<usize>>())
    }

    /// The character of `player`, if it has one here.
    pub(crate) fn find(&self, player: Fingerprint) -> Option<CharacterId> {
        self.kept.iter().position(|character| character.player == player)
    }

    /// A new character for `player`, entering as `state`; none when the table is full.
    pub(crate) fn create(&mut self, player: Fingerprint, state: &ActorState) -> Option<CharacterId> {
        if self.kept.len() == self.kept.capacity() {
            return None;
        }
        let mut character = Character { player, position: MorkPosition::default(), yaw: 0, kit: Kit::default() };
        character.keep(state);
        self.kept.push(character);
        self.seats.push(None);
        Some(self.kept.len() - 1)
    }

    pub(crate) fn get(&self, id: CharacterId) -> &Character {
        &self.kept[id]
    }

    /// The seat that plays the character, while one does.
    pub(crate) fn seat(&self, id: CharacterId) -> Option<usize> {
        self.seats[id]
    }

    /// The character is played from `seat`.
    pub(crate) fn take_up(&mut self, id: CharacterId, seat: usize) {
        self.seats[id] = Some(seat);
    }

    /// Keeps where the character's actor was when it left the world.
    pub(crate) fn keep(&mut self, id: CharacterId, state: &ActorState) {
        self.kept[id].keep(state);
    }

    /// No seat plays the character any more: its player may take it up again.
    pub(crate) fn let_go(&mut self, id: CharacterId) {
        self.seats[id] = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(byte: u8) -> Fingerprint {
        Fingerprint([byte; 32])
    }

    fn at(x: i32) -> ActorState {
        ActorState {
            position: MorkPosition { chunk: [x, 0, 0], offset: [0.5; 3] },
            velocity: [1.0, -9.0, 0.0],
            grounded: true,
            yaw: 0x4000,
        }
    }

    #[test]
    fn a_character_is_found_by_its_player_and_enters_where_it_was_kept_at_rest() {
        let mut table = Characters::new(2);
        let id = table.create(player(1), &at(3)).expect("room");
        assert_eq!(table.find(player(1)), Some(id));
        assert_eq!(table.find(player(2)), None);

        table.keep(id, &at(7));
        let entered = table.get(id).state();
        assert_eq!(entered.position, at(7).position);
        assert_eq!(entered.yaw, at(7).yaw);
        assert_eq!(entered.velocity, [0.0; 3], "a character enters at rest");
    }

    #[test]
    fn a_full_table_takes_no_new_player_and_never_grows() {
        let mut table = Characters::new(1);
        assert!(table.create(player(1), &at(0)).is_some());
        assert!(table.create(player(2), &at(0)).is_none());
        assert_eq!(table.kept.capacity(), 1);
    }

    #[test]
    fn a_character_is_played_from_one_seat_until_let_go() {
        let mut table = Characters::new(1);
        let id = table.create(player(1), &at(0)).expect("room");
        assert_eq!(table.seat(id), None);
        table.take_up(id, 3);
        assert_eq!(table.seat(id), Some(3));
        table.let_go(id);
        assert_eq!(table.seat(id), None);
    }
}
