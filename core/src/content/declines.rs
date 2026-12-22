use serde::Deserialize;

use super::{Content, LocalFile, named_text, validate_entry_key};
use crate::protocol::Decline;

/// `declines.json`: the text id for each way a join is declined. Local: each side shows its
/// own player its own language, and the words never cross the wire.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DeclineContent {
    pub protocol_digest: String,
    pub worldgen_version: String,
    pub server_full: String,
    pub asset_pack_missing: String,
    pub content_unusable: String,
    pub content_mismatch: String,
    pub too_many_actors: String,
    pub no_view_distance_fits: String,
}

impl DeclineContent {
    /// The text id for `decline`.
    pub fn text_id(&self, decline: Decline) -> &str {
        self.named_text(decline).1
    }

    /// The field that holds the text id for `decline`, and the id; a decline added to the
    /// protocol has none until this says so.
    fn named_text(&self, decline: Decline) -> (&'static str, &str) {
        match decline {
            Decline::ProtocolDigest => named_text!(self, protocol_digest),
            Decline::WorldgenVersion => named_text!(self, worldgen_version),
            Decline::ServerFull => named_text!(self, server_full),
            Decline::AssetPackMissing => named_text!(self, asset_pack_missing),
            Decline::ContentUnusable => named_text!(self, content_unusable),
            Decline::ContentMismatch => named_text!(self, content_mismatch),
            Decline::TooManyActors => named_text!(self, too_many_actors),
            Decline::NoViewDistanceFits => named_text!(self, no_view_distance_fits),
        }
    }
}

impl Content for DeclineContent {
    const FILE: &'static str = "declines.json";
    type Kind = LocalFile;

    fn validate(&self) -> Result<(), String> {
        Decline::all().into_iter().try_for_each(|decline| {
            let (field, text) = self.named_text(decline);
            validate_entry_key(field, text)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Local;
    use super::*;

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
            too_many_actors: "h".to_owned(),
            no_view_distance_fits: "i".to_owned(),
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
                ("content_mismatch", "g"),
                ("too_many_actors", "h"),
                ("no_view_distance_fits", "i")
            ]
        );
        assert!(full.validate().is_err_and(|why| why.starts_with("protocol_digest")));
        let keyed: serde_json::Map<String, serde_json::Value> =
            Decline::all().into_iter().map(|decline| (full.named_text(decline).0.to_owned(), "a:x".into())).collect();
        let parsed = DeclineContent::parse(&serde_json::Value::Object(keyed).to_string());
        assert!(parsed.is_ok(), "each name is its key in declines.json: {parsed:?}");
        for decline in Decline::all() {
            assert_eq!(decline.name(), full.named_text(decline).0, "a log names a decline by its field");
        }
    }
}
