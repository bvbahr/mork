use serde::Deserialize;

use super::{Content, Local, check_player_text};
use crate::protocol::JoinRefusal;

/// `refusals.json`: what a player is told for each way a join is refused, so the words are
/// content and the core only says which refusal it was. Local: each side shows its own player its
/// own language, and the words never cross the wire.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RefusalContent {
    pub protocol_version: String,
    pub worldgen_version: String,
    pub structural_content: String,
    pub full_content: String,
    pub server_full: String,
}

impl RefusalContent {
    /// The words for `refusal`; a refusal added to the protocol has none until this says so.
    pub fn text(&self, refusal: JoinRefusal) -> &str {
        match refusal {
            JoinRefusal::ProtocolVersion => &self.protocol_version,
            JoinRefusal::WorldgenVersion => &self.worldgen_version,
            JoinRefusal::StructuralContent => &self.structural_content,
            JoinRefusal::FullContent => &self.full_content,
            JoinRefusal::ServerFull => &self.server_full,
        }
    }
}

impl Content for RefusalContent {
    const FILE: &'static str = "refusals.json";
    type Scope = Local;

    fn validate(&self) -> Result<(), String> {
        JoinRefusal::all().into_iter().try_for_each(|refusal| check_player_text(refusal, self.text(refusal)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusal_texts_may_be_any_language_bounded_in_bytes() {
        let said = |text: &str| RefusalContent {
            protocol_version: text.to_owned(),
            worldgen_version: "x".to_owned(),
            structural_content: "x".to_owned(),
            full_content: "x".to_owned(),
            server_full: "x".to_owned(),
        };
        assert!(said("Der Server ist älter: 古い").validate().is_ok());
        // 128 two-byte characters are 256 bytes, one more than the client's field holds with its NUL.
        assert!(said(&"ä".repeat(127)).validate().is_ok());
        assert!(said(&"ä".repeat(128)).validate().is_err());
    }
}
