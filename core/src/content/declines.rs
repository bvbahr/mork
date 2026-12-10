use serde::Deserialize;

use super::{Content, LocalFile, named_text, validate_player_text};
use crate::protocol::Decline;

/// `declines.json`: what a player is told for each way a join is declined, so the words are
/// content and the core only says which decline it was. Local: each side shows its own player its
/// own language, and the words never cross the wire.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DeclineContent {
    pub protocol_digest: String,
    pub worldgen_version: String,
    pub server_full: String,
    pub asset_pack_missing: String,
    pub content_unusable: String,
    pub content_mismatch: String,
}

impl DeclineContent {
    /// The words for `decline`.
    pub fn text(&self, decline: Decline) -> &str {
        self.named_text(decline).1
    }

    /// The field that holds the words for `decline`, and the words; a decline added to the
    /// protocol has none until this says so.
    fn named_text(&self, decline: Decline) -> (&'static str, &str) {
        match decline {
            Decline::ProtocolDigest => named_text!(self, protocol_digest),
            Decline::WorldgenVersion => named_text!(self, worldgen_version),
            Decline::ServerFull => named_text!(self, server_full),
            Decline::AssetPackMissing => named_text!(self, asset_pack_missing),
            Decline::ContentUnusable => named_text!(self, content_unusable),
            Decline::ContentMismatch => named_text!(self, content_mismatch),
        }
    }
}

impl Content for DeclineContent {
    const FILE: &'static str = "declines.json";
    type Kind = LocalFile;

    fn validate(&self) -> Result<(), String> {
        Decline::all().into_iter().try_for_each(|decline| {
            let (field, text) = self.named_text(decline);
            validate_player_text(field, text)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Local, MORK_TEXT_BYTES};
    use super::*;

    #[test]
    fn decline_texts_may_be_any_language_bounded_in_bytes() {
        let said = |text: &str| DeclineContent {
            protocol_digest: text.to_owned(),
            worldgen_version: "x".to_owned(),
            server_full: "x".to_owned(),
            asset_pack_missing: "x".to_owned(),
            content_unusable: "x".to_owned(),
            content_mismatch: "x".to_owned(),
        };
        assert!(said("Der Server ist älter: 古い").validate().is_ok());
        // 128 two-byte characters are 256 bytes, one more than the client's field holds with its NUL.
        assert!(said(&"ä".repeat(127)).validate().is_ok());
        assert!(said(&"ä".repeat(128)).validate().is_err_and(|why| why.starts_with("the text for protocol_digest ")));
    }

    /// A decline's words are named by the field of `declines.json` the author edits, not by the
    /// protocol's name for the decline.
    #[test]
    fn a_decline_text_is_named_by_its_field() {
        let full = DeclineContent {
            protocol_digest: "a".to_owned(),
            worldgen_version: "b".to_owned(),
            asset_pack_missing: "e".to_owned(),
            content_unusable: "f".to_owned(),
            content_mismatch: "g".to_owned(),
            server_full: String::new(),
        };
        let fields: Vec<_> = Decline::all().into_iter().map(|decline| full.named_text(decline)).collect();
        assert_eq!(
            fields,
            [
                ("protocol_digest", "a"),
                ("worldgen_version", "b"),
                ("server_full", ""),
                ("asset_pack_missing", "e"),
                ("content_unusable", "f"),
                ("content_mismatch", "g")
            ]
        );
        let empty =
            format!("the text for server_full is not 1..{MORK_TEXT_BYTES} bytes of text without control characters");
        assert_eq!(full.validate(), Err(empty));
        let keyed: serde_json::Map<String, serde_json::Value> =
            Decline::all().into_iter().map(|decline| (full.named_text(decline).0.to_owned(), "x".into())).collect();
        let parsed = DeclineContent::parse(&serde_json::Value::Object(keyed).to_string());
        assert!(parsed.is_ok(), "each name is its key in declines.json: {parsed:?}");
        for decline in Decline::all() {
            assert_eq!(decline.name(), full.named_text(decline).0, "a log names a decline by its field");
        }
    }
}
