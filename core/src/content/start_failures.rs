use serde::Deserialize;

use super::{Content, LocalFile, named_text, validate_entry_key};

/// Why the client could not start, so that it can tell its player. A code the client
/// names, and the words the player reads come from content (`StartFailureContent`), as a join's
/// decline's do: codes are appended, never renumbered, as the client compiles them in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum StartFailure {
    /// The player's key file could not be read, or a key could not be written there: the system's
    /// error, which the output names (`KeyError::Io`).
    KeyUnreadable = 1,
    /// There was no memory for the process block.
    NoMemory = 2,
    /// The core gave an error for the config the client's content asked for.
    ConfigError = 3,
    /// The core did not start, for any other reason.
    CoreNotStarted = 4,
    /// The content cache cannot be written in its folder: no room, no permission (`content::cache`).
    CacheUnusable = 5,
    /// The player's key file holds no key this build reads (`KeyError::Malformed`).
    KeyMalformed = 6,
    /// Others than the player may read the key file, so the key may have been copied
    /// (`KeyError::Exposed`).
    KeyExposed = 7,
    /// The player's folder cannot keep a key private, as its filesystem lets others read any file
    /// made there (`KeyError::NotPrivate`).
    PlayerFolderNotPrivate = 8,
    /// The machine's graphics cannot draw the world, as its OpenGL lacks what the client needs.
    GpuUnfit = 9,
}

impl StartFailure {
    /// Every failure, a function and not a constant because the C header would export the constant.
    pub const fn all() -> [Self; 9] {
        [
            Self::KeyUnreadable,
            Self::NoMemory,
            Self::ConfigError,
            Self::CoreNotStarted,
            Self::CacheUnusable,
            Self::KeyMalformed,
            Self::KeyExposed,
            Self::PlayerFolderNotPrivate,
            Self::GpuUnfit,
        ]
    }
}

/// `start_failures.json`: the text id for each way the game may fail to start, so the client
/// only says which failure it was. Local, as `declines.json` is.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StartFailureContent {
    pub key_unreadable: String,
    pub no_memory: String,
    pub config_error: String,
    pub core_not_started: String,
    pub cache_unusable: String,
    pub key_malformed: String,
    pub key_exposed: String,
    pub player_folder_not_private: String,
    pub gpu_unfit: String,
}

impl StartFailureContent {
    /// The text id for `failure`.
    pub fn text_id(&self, failure: StartFailure) -> &str {
        self.named_text(failure).1
    }

    /// The field that holds the text id for `failure`, and the id; a failure added has none until
    /// this says so.
    fn named_text(&self, failure: StartFailure) -> (&'static str, &str) {
        match failure {
            StartFailure::KeyUnreadable => named_text!(self, key_unreadable),
            StartFailure::NoMemory => named_text!(self, no_memory),
            StartFailure::ConfigError => named_text!(self, config_error),
            StartFailure::CoreNotStarted => named_text!(self, core_not_started),
            StartFailure::CacheUnusable => named_text!(self, cache_unusable),
            StartFailure::KeyMalformed => named_text!(self, key_malformed),
            StartFailure::KeyExposed => named_text!(self, key_exposed),
            StartFailure::PlayerFolderNotPrivate => named_text!(self, player_folder_not_private),
            StartFailure::GpuUnfit => named_text!(self, gpu_unfit),
        }
    }
}

impl Content for StartFailureContent {
    const FILE: &'static str = "start_failures.json";
    type Kind = LocalFile;

    fn validate(&self) -> Result<(), String> {
        StartFailure::all().into_iter().try_for_each(|failure| {
            let (field, text) = self.named_text(failure);
            validate_entry_key(field, text)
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
            key_unreadable: "a:x".to_owned(),
            no_memory: "a:x".to_owned(),
            config_error: "a:x".to_owned(),
            core_not_started: "a:x".to_owned(),
            cache_unusable: text.to_owned(),
            key_malformed: "a:x".to_owned(),
            key_exposed: "a:x".to_owned(),
            player_folder_not_private: "a:x".to_owned(),
            gpu_unfit: "a:x".to_owned(),
        };
        assert!(said("a:x").validate().is_ok());
        assert!(said("Cannot start").validate().is_err_and(|why| why.starts_with("cache_unusable ")));
        let named: Vec<_> = StartFailure::all().into_iter().map(|failure| said("y").named_text(failure).0).collect();
        assert_eq!(
            named,
            [
                "key_unreadable",
                "no_memory",
                "config_error",
                "core_not_started",
                "cache_unusable",
                "key_malformed",
                "key_exposed",
                "player_folder_not_private",
                "gpu_unfit"
            ]
        );
        let keyed: serde_json::Map<String, serde_json::Value> =
            named.into_iter().map(|field| (field.to_owned(), "a:x".into())).collect();
        let parsed = StartFailureContent::parse(&serde_json::Value::Object(keyed).to_string());
        assert!(parsed.is_ok(), "each name is its key in start_failures.json: {parsed:?}");
    }
}
