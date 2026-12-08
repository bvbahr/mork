use serde::Deserialize;

use super::{Content, Local, PlayerText};
use crate::protocol::Decline;

/// `declines.json`: what a player is told for each way a join is declined, so the words are
/// content and the core only says which decline it was. Local: each side shows its own player its
/// own language, and the words never cross the wire.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DeclineContent {
    pub protocol_version: PlayerText,
    pub worldgen_version: PlayerText,
    pub structural_content: PlayerText,
    pub full_content: PlayerText,
    pub server_full: PlayerText,
}

impl DeclineContent {
    /// The words for `decline`; a decline added to the protocol has none until this says so.
    pub fn text(&self, decline: Decline) -> &PlayerText {
        match decline {
            Decline::ProtocolVersion => &self.protocol_version,
            Decline::WorldgenVersion => &self.worldgen_version,
            Decline::StructuralContent => &self.structural_content,
            Decline::FullContent => &self.full_content,
            Decline::ServerFull => &self.server_full,
        }
    }
}

impl Content for DeclineContent {
    const FILE: &'static str = "declines.json";
    type Scope = Local;

    fn validate(&self) -> Result<(), String> {
        Decline::all().into_iter().try_for_each(|decline| {
            self.text(decline).validate().map_err(|why| format!("the text for {decline:?} is {why}"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decline_texts_may_be_any_language_bounded_in_bytes() {
        let said = |text: &str| DeclineContent {
            protocol_version: PlayerText::from(text),
            worldgen_version: PlayerText::from("x"),
            structural_content: PlayerText::from("x"),
            full_content: PlayerText::from("x"),
            server_full: PlayerText::from("x"),
        };
        assert!(said("Der Server ist älter: 古い").validate().is_ok());
        // 128 two-byte characters are 256 bytes, one more than the client's field holds with its NUL.
        assert!(said(&"ä".repeat(127)).validate().is_ok());
        assert!(said(&"ä".repeat(128)).validate().is_err());
    }
}
