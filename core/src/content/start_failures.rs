use serde::Deserialize;

use super::{Content, Local, PlayerText};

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
}

impl StartFailure {
    /// Every failure, a function and not a constant because the C header would export the constant.
    pub const fn all() -> [Self; 4] {
        [Self::KeyUnusable, Self::NoMemory, Self::ConfigError, Self::CoreNotStarted]
    }
}

/// `start_failures.json`: what a player is told for each way the game may fail to start, and what
/// they can do about it, so the words are content and the client only says which failure it was.
/// Local, as `declines.json` is.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StartFailureContent {
    pub key_unusable: PlayerText,
    pub no_memory: PlayerText,
    pub config_error: PlayerText,
    pub core_not_started: PlayerText,
}

impl StartFailureContent {
    /// The words for `failure`; a failure added has none until this says so.
    pub fn text(&self, failure: StartFailure) -> &PlayerText {
        match failure {
            StartFailure::KeyUnusable => &self.key_unusable,
            StartFailure::NoMemory => &self.no_memory,
            StartFailure::ConfigError => &self.config_error,
            StartFailure::CoreNotStarted => &self.core_not_started,
        }
    }
}

impl Content for StartFailureContent {
    const FILE: &'static str = "start_failures.json";
    type Scope = Local;

    fn validate(&self) -> Result<(), String> {
        StartFailure::all().into_iter().try_for_each(|failure| {
            self.text(failure).validate().map_err(|why| format!("the text for {failure:?} is {why}"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_failure_texts_are_held_as_decline_texts_are() {
        let said = |text: &str| StartFailureContent {
            key_unusable: PlayerText::from("x"),
            no_memory: PlayerText::from("x"),
            config_error: PlayerText::from("x"),
            core_not_started: PlayerText::from(text),
        };
        assert!(said("Das Spiel startete nicht: 古い").validate().is_ok());
        assert!(said("").validate().is_err());
        assert!(said("two\nlines").validate().is_err());
        assert!(said(&"ä".repeat(128)).validate().is_err());
    }
}
