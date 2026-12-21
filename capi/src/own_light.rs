//! What the player's own carried light is drawn by. The view and the walk are shown ahead of the server's word, and
//! a light left to that word trails them by the link, so it is a pure time shift of the server's: each part known
//! ahead of the word replaces the word's own, and nothing older of the server's is mixed in.

use mork_core::actors::position::MorkPosition;
use mork_core::movement::{ActorState, MoveInput};

/// The parts of the own light known ahead of the server's word, each `None` until there is one.
#[derive(Clone, Copy, Debug)]
pub struct OwnLight {
    /// The yaw and pitch of the last frame's walk.
    look: Option<(u16, i16)>,
    /// Where the player was last shown.
    place: Option<MorkPosition>,
}

impl OwnLight {
    /// Nothing known ahead: the light is the server's. No associated constant, which cbindgen would put in the C
    /// header.
    pub const fn new() -> Self {
        Self { look: None, place: None }
    }

    /// The frame looks as `input` does, whether or not an input is sent with it.
    pub fn looked(&mut self, input: &MoveInput) {
        self.look = Some((input.yaw, input.pitch));
    }

    pub fn shown(&mut self, place: MorkPosition) {
        self.place = Some(place);
    }

    /// The pose to light the player from, `told` being the server's. All of it is the server's while `barred`: the
    /// server has put the player somewhere its own actor has not been heard from.
    pub fn pose(&self, told: &ActorState, barred: bool) -> ActorState {
        if barred {
            return *told;
        }
        let (yaw, pitch) = self.look.unwrap_or((told.yaw, told.pitch));
        ActorState { position: self.place.unwrap_or(told.position), yaw, pitch, ..*told }
    }
}
