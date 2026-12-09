use super::{ActorsContent, KindModel};
use crate::content::MorkHabitus;

/// The most actor kinds the content block holds: every kind is a draw call a frame.
pub const MORK_MAX_ACTOR_KINDS: usize = 64;

/// Each kind's habitus by the kind's number, and which kind the players are, as plain data that a
/// server's options and a client's content block hold, and C reads. Made only from validated
/// content, so the players' kind is one of the kinds; Rust reads it through its methods.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkHabitusTable {
    /// How many kinds there are; the entries of `habitus` past them are no kind's.
    kinds: u32,
    /// The number of the kind every player is.
    player: u8,
    habitus: [MorkHabitus; MORK_MAX_ACTOR_KINDS],
}

impl MorkHabitusTable {
    /// The habitus of the kind numbered `kind`; `None` for a number no kind has.
    pub fn of(&self, kind: u8) -> Option<&MorkHabitus> {
        self.by_kind().get(usize::from(kind))
    }

    /// Each kind's habitus, by the kind's number.
    fn by_kind(&self) -> &[MorkHabitus] {
        &self.habitus[..usize::try_from(self.kinds).expect("a u32 is a usize")]
    }

    /// The number of the kind every player is.
    pub fn player_kind(&self) -> u8 {
        self.player
    }

    /// The habitus of the players' kind.
    pub fn player(&self) -> &MorkHabitus {
        &self.habitus[usize::from(self.player)]
    }

    /// Fails with the reason when a kind's actors cannot be held to the chunks around them at
    /// `tick_hz` (`MorkHabitus::validate_against_tick`); the first that cannot is named by its number,
    /// as the table holds no keys. Content is validated by key, while it has them
    /// (`ActorsContent::validate_against_tick`): this guards the options a server starts on.
    pub fn validate_against_tick(&self, tick_hz: u32) -> Result<(), String> {
        self.by_kind().iter().enumerate().try_for_each(|(kind, habitus)| {
            habitus.validate_against_tick(tick_hz).map_err(|why| format!("actor kind {kind}: {why}"))
        })
    }
}

impl ActorsContent {
    /// Each kind's model, in the order the kinds are numbered.
    pub fn models(&self) -> impl Iterator<Item = &KindModel> {
        self.kinds.values().map(|kind| &kind.model)
    }

    /// The number of the player's kind.
    pub fn player_kind(&self) -> u8 {
        self.kind_number(&self.player).expect("validation found it among the kinds")
    }

    /// The habitus of the player's kind.
    pub fn player_habitus(&self) -> MorkHabitus {
        self.kinds[&self.player].habitus
    }

    /// Each kind's habitus by its number, and the player's kind.
    pub fn habitus_table(&self) -> MorkHabitusTable {
        let mut habitus = [self.player_habitus(); MORK_MAX_ACTOR_KINDS];
        for (slot, kind) in habitus.iter_mut().zip(self.kinds.values()) {
            *slot = kind.habitus;
        }
        let kinds = u32::try_from(self.kinds.len()).expect("validation bounded the kinds");
        MorkHabitusTable { kinds, player: self.player_kind(), habitus }
    }
}
