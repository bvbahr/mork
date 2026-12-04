//! The client's content, handed to C as plain data: the C client never parses content itself, it
//! asks the core, which validates it once (PILLARS.md, "Typed moddability").

use std::ffi::c_char;
use std::path::Path;

use mork_core::announcement::MorkAnnouncement;
use mork_core::content::{ClientContent, Content, ContentError, MS_PER_SECOND, MovementContent, RefusalContent};
use mork_core::identity::MorkContentIdentity;
use mork_core::protocol::JoinRefusal;
use mork_core::session::MorkSessionSpec;

use crate::state::MorkRefusal;

// The sizes of the arrays in the core's records, named again here because the header takes
// constants from this crate alone, and as literals. The assertions below hold each to the core's.
pub const MORK_BUILD_ID_BYTES: usize = 20;
pub const MORK_MAX_PACKS: usize = 8;
pub const MORK_PACK_NAME_BYTES: usize = 33;
pub const MORK_REFUSAL_TEXT_BYTES: usize = 256;

/// How many entries the refusal texts hold: one per refusal code, which start at 1, and the
/// entry 0 of `MorkRefusal::None`, so that a code indexes its own text.
pub const MORK_REFUSAL_TEXTS: usize = 6;

const _: () = {
    assert!(MORK_BUILD_ID_BYTES == mork_core::identity::MORK_BUILD_ID_BYTES);
    assert!(MORK_MAX_PACKS == mork_core::announcement::MORK_MAX_PACKS);
    assert!(MORK_PACK_NAME_BYTES == mork_core::announcement::MORK_PACK_NAME_BYTES);
    assert!(MORK_REFUSAL_TEXT_BYTES == mork_core::content::MORK_REFUSAL_TEXT_BYTES);
    assert!(MORK_REFUSAL_TEXTS == JoinRefusal::all().len() + 1);
};

/// A text the client shows the player, NUL-terminated.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkText {
    pub chars: [c_char; MORK_REFUSAL_TEXT_BYTES],
}

impl MorkText {
    const EMPTY: Self = Self { chars: [0; MORK_REFUSAL_TEXT_BYTES] };

    /// `text` and its NUL; the content check has bounded it to fit.
    fn of(text: &str) -> Self {
        let mut chars = [0; MORK_REFUSAL_TEXT_BYTES];
        for (char, byte) in chars.iter_mut().zip(text.bytes()) {
            *char = c_char::from_ne_bytes([byte]);
        }
        Self { chars }
    }
}

/// What the client needs from its content before it can open a window or a connection.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkSettings {
    /// Goes into `MorkConfig::net_threads`.
    pub net_threads: u32,
    /// Goes into `MorkConfig::worker_threads`.
    pub worker_threads: u32,
    /// What the client asks of a session: the window of chunks it holds, the spare slots and the
    /// actors it draws.
    pub session: MorkSessionSpec,
    /// The room for other players' actors the session's table needs besides its own actors, for a
    /// client that draws them: the client adds it to `session.actors`.
    pub remote_actors: u32,
    /// How the other players' actors follow the server: goes into `MorkConfig`.
    pub remote_blend_per_second: u32,
    pub remote_carry_ms: u32,
    /// How fast a held turn key turns the player, in turns a second.
    pub turn_rate: f32,
    /// How high above its feet the player's eyes are, in metres.
    pub eye_height_m: f32,
    pub window_width: u32,
    pub window_height: u32,
    /// Server ticks a visit listens to, and how long it may wait beyond the time they take.
    pub visit_ticks: u32,
    pub visit_timeout_ms: u32,
    /// The cube of chunks a visit holds: its centre, in chunk coordinates, and the chunks on each
    /// side of it. The content check has made sure it fits the session and the world.
    pub visit_centre: [i32; 3],
    pub visit_radius: u32,
    /// What this client is: goes into `MorkConfig::local`.
    pub local: MorkContentIdentity,
    /// What the player is told when a join is refused, indexed by the view's `refusal` code.
    pub refusal_texts: [MorkText; MORK_REFUSAL_TEXTS],
}

impl MorkSettings {
    pub fn load(folder: &Path) -> Result<Self, ContentError> {
        let client = ClientContent::load(folder)?;
        let refusals = RefusalContent::load(folder)?;
        let local = MorkAnnouncement::of_this_build(folder)?.content;
        let eye_height_m = MovementContent::load(folder)?.eye_height;
        Ok(Self::from_content(client, &refusals, local, eye_height_m))
    }

    fn from_content(
        content: ClientContent,
        refusals: &RefusalContent,
        local: MorkContentIdentity,
        eye_height_m: f32,
    ) -> Self {
        let mut refusal_texts = [MorkText::EMPTY; MORK_REFUSAL_TEXTS];
        for refusal in JoinRefusal::all() {
            refusal_texts[MorkRefusal::from(refusal) as usize] = MorkText::of(refusals.text(refusal));
        }
        Self {
            net_threads: content.net_threads,
            worker_threads: content.worker_threads,
            session: MorkSessionSpec {
                resident_chunks: content.world.resident_chunks,
                spare_slots: content.world.spare_slots,
                actors: content.world.actors,
            },
            remote_actors: content.world.remote_actors,
            remote_blend_per_second: content.world.remote_blend_per_second,
            remote_carry_ms: content.world.remote_carry_ms,
            // A time of at least 100 ms, which an f32 holds exactly.
            #[allow(clippy::cast_precision_loss)]
            turn_rate: MS_PER_SECOND as f32 / content.controls.full_turn_ms as f32,
            eye_height_m,
            window_width: content.window.width,
            window_height: content.window.height,
            visit_ticks: content.visit.ticks,
            visit_timeout_ms: content.visit.timeout_ms,
            visit_centre: content.visit.chunks.centre,
            visit_radius: content.visit.chunks.radius,
            local,
            refusal_texts,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> MorkSettings {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../content");
        MorkSettings::load(&folder).expect("the shipped client content loads")
    }

    #[test]
    fn the_shipped_content_becomes_settings() {
        let settings = shipped();
        assert!(settings.net_threads >= 1 && settings.window_width > 0 && settings.window_height > 0);
        assert_ne!(settings.local, MorkContentIdentity::default());
    }

    #[test]
    fn a_text_in_another_language_reaches_the_client_as_its_utf8_bytes() {
        let text = MorkText::of("älter: 古い");
        let bytes: Vec<u8> = text.chars.iter().map(|char| char.to_ne_bytes()[0]).take_while(|b| *b != 0).collect();
        assert_eq!(bytes, "älter: 古い".as_bytes());
    }

    #[test]
    fn every_refusal_code_indexes_its_own_nul_terminated_text() {
        let settings = shipped();
        assert_eq!(settings.refusal_texts[0], MorkText::EMPTY);
        for refusal in JoinRefusal::all() {
            let text = &settings.refusal_texts[MorkRefusal::from(refusal) as usize];
            let bytes: Vec<u8> = text.chars.iter().map(|char| char.to_ne_bytes()[0]).take_while(|b| *b != 0).collect();
            assert!(!bytes.is_empty() && bytes.len() < MORK_REFUSAL_TEXT_BYTES, "{refusal:?}");
        }
    }
}
