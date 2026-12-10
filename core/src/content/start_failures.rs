use serde::Deserialize;

use super::{Content, LocalFile, named_text, validate_player_text};

/// Why the client could not start its core, so that it can tell its player. A code the client
/// names, and the words the player reads come from content (`StartFailureContent`), as a join's
/// decline's do: codes are appended, never renumbered, as the client compiles them in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum StartFailure {
    /// The player's key cannot be used: it could not be read or made, or others may read it.
    KeyUnusable = 1,
    /// There was no memory for the process block.
    NoMemory = 2,
    /// The core gave an error for the config the client's content asked for.
    ConfigError = 3,
    /// The core did not start, for any other reason.
    CoreNotStarted = 4,
    /// The content cache cannot be written in its folder: no room, no permission (`content::cache`).
    CacheUnusable = 5,
}

impl StartFailure {
    /// Every failure, a function and not a constant because the C header would export the constant.
    pub const fn all() -> [Self; 5] {
        [Self::KeyUnusable, Self::NoMemory, Self::ConfigError, Self::CoreNotStarted, Self::CacheUnusable]
    }
}

/// `start_failures.json`: what a player is told for each way the game may fail to start, and what
/// they can do about it, so the words are content and the client only says which failure it was.
/// Local, as `declines.json` is.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StartFailureContent {
    pub key_unusable: String,
    pub no_memory: String,
    pub config_error: String,
    pub core_not_started: String,
    pub cache_unusable: String,
}

impl StartFailureContent {
    /// The words for `failure`.
    pub fn text(&self, failure: StartFailure) -> &str {
        self.named_text(failure).1
    }

    /// The field that holds the words for `failure`, and the words; a failure added has none until
    /// this says so.
    fn named_text(&self, failure: StartFailure) -> (&'static str, &str) {
        match failure {
            StartFailure::KeyUnusable => named_text!(self, key_unusable),
            StartFailure::NoMemory => named_text!(self, no_memory),
            StartFailure::ConfigError => named_text!(self, config_error),
            StartFailure::CoreNotStarted => named_text!(self, core_not_started),
            StartFailure::CacheUnusable => named_text!(self, cache_unusable),
        }
    }
}

impl Content for StartFailureContent {
    const FILE: &'static str = "start_failures.json";
    type Kind = LocalFile;

    fn validate(&self) -> Result<(), String> {
        StartFailure::all().into_iter().try_for_each(|failure| {
            let (field, text) = self.named_text(failure);
            validate_player_text(field, text)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Local;
    use super::*;

    #[test]
    fn start_failure_texts_are_held_as_decline_texts_are() {
        let said = |text: &str| StartFailureContent {
            key_unusable: "x".to_owned(),
            no_memory: "x".to_owned(),
            config_error: "x".to_owned(),
            core_not_started: "x".to_owned(),
            cache_unusable: text.to_owned(),
        };
        assert!(said("Das Spiel startete nicht: 古い").validate().is_ok());
        assert!(said("").validate().is_err_and(|why| why.starts_with("the text for cache_unusable ")));
        assert!(said("two\nlines").validate().is_err());
        assert!(said(&"ä".repeat(128)).validate().is_err());
        let named: Vec<_> = StartFailure::all().into_iter().map(|failure| said("y").named_text(failure).0).collect();
        assert_eq!(named, ["key_unusable", "no_memory", "config_error", "core_not_started", "cache_unusable"]);
        let keyed: serde_json::Map<String, serde_json::Value> =
            named.into_iter().map(|field| (field.to_owned(), "x".into())).collect();
        let parsed = StartFailureContent::parse(&serde_json::Value::Object(keyed).to_string());
        assert!(parsed.is_ok(), "each name is its key in start_failures.json: {parsed:?}");
    }
}
