//! The client's content, handed to C as plain data: the C client never parses content itself, it
//! asks the core, which validates it once (PILLARS.md, "Typed moddability").

use std::ffi::c_char;
use std::path::Path;

use mork_core::announcement::MorkAnnouncement;
use mork_core::content::{ClientContent, Content, ContentError, RefusalContent};
use mork_core::protocol::JoinRefusal;
use mork_core::session::MorkSessionSpec;

// The sizes of the arrays in the core's records, named again here because the header takes
// constants from this crate alone, and as literals. A test holds each to the core's own.
pub const MORK_BUILD_ID_BYTES: usize = 16;
pub const MORK_MAX_PACKS: usize = 8;
pub const MORK_PACK_NAME_BYTES: usize = 32;
pub const MORK_REFUSAL_TEXT_BYTES: usize = 256;

/// How many entries the refusal texts hold: one per `JoinRefusal` code, which start at 1, and the
/// unused entry 0 so that a code indexes its own text. A literal, as the header takes only those;
/// a test holds it to the codes.
pub const MORK_REFUSAL_TEXTS: usize = 5;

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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkSettings {
    /// Goes into `MorkConfig::net_threads`.
    pub net_threads: u32,
    /// Goes into `MorkConfig::worker_threads`.
    pub worker_threads: u32,
    /// What the client asks of a session: the window of chunks it holds and the spare slots.
    pub session: MorkSessionSpec,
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
    pub local: MorkAnnouncement,
    /// What the player is told when a join is refused, indexed by the view's `refusal` code.
    pub refusal_texts: [MorkText; MORK_REFUSAL_TEXTS],
}

impl MorkSettings {
    pub fn load(folder: &Path) -> Result<Self, ContentError> {
        let client = ClientContent::load(folder)?;
        let refusals = RefusalContent::load(folder)?;
        let local = MorkAnnouncement::of_this_build(folder)?;
        Ok(Self::from_content(client, &refusals, &local))
    }

    fn from_content(content: ClientContent, refusals: &RefusalContent, local: &MorkAnnouncement) -> Self {
        let mut refusal_texts = [MorkText::EMPTY; MORK_REFUSAL_TEXTS];
        for refusal in JoinRefusal::all() {
            refusal_texts[usize::from(refusal as u8)] = MorkText::of(refusals.text(refusal));
        }
        Self {
            net_threads: content.net_threads,
            worker_threads: content.worker_threads,
            session: MorkSessionSpec {
                resident_chunks: content.world.resident_chunks,
                spare_slots: content.world.spare_slots,
            },
            window_width: content.window.width,
            window_height: content.window.height,
            visit_ticks: content.visit.ticks,
            visit_timeout_ms: content.visit.timeout_ms,
            visit_centre: content.visit.chunks.centre,
            visit_radius: content.visit.chunks.radius,
            local: *local,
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
        assert!(settings.local.is_well_formed());
    }

    #[test]
    fn the_header_sizes_are_the_cores() {
        assert_eq!(MORK_BUILD_ID_BYTES, mork_core::identity::MORK_BUILD_ID_BYTES);
        assert_eq!(MORK_MAX_PACKS, mork_core::announcement::MORK_MAX_PACKS);
        assert_eq!(MORK_PACK_NAME_BYTES, mork_core::announcement::MORK_PACK_NAME_BYTES);
        assert_eq!(MORK_REFUSAL_TEXT_BYTES, mork_core::content::MORK_REFUSAL_TEXT_BYTES);
    }

    #[test]
    fn every_refusal_code_indexes_its_own_nul_terminated_text() {
        let settings = shipped();
        assert_eq!(MORK_REFUSAL_TEXTS, JoinRefusal::all().len() + 1);
        assert_eq!(settings.refusal_texts[0], MorkText::EMPTY);
        for refusal in JoinRefusal::all() {
            let text = &settings.refusal_texts[usize::from(refusal as u8)];
            let bytes: Vec<u8> = text.chars.iter().map(|char| char.to_ne_bytes()[0]).take_while(|b| *b != 0).collect();
            assert!(!bytes.is_empty() && bytes.len() < MORK_REFUSAL_TEXT_BYTES, "{refusal:?}");
        }
    }
}
