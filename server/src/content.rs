//! The server's values, read from content so a mod or a test changes them without a code edit.
//! Code owns what a value may be at most; content owns what it is.

use std::path::Path;

use serde::Deserialize;

/// The fastest tick the tick loop's timer can keep: its resolution is a millisecond.
pub const MAX_TICK_HZ: u32 = 1000;

const FILE: &str = "server.json";

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServerContent {
    pub tick_hz: u32,
    /// Where the server listens unless told otherwise.
    pub port: u16,
}

#[derive(Debug)]
pub enum ContentError {
    Unreadable(String),
    Invalid(String),
}

impl std::fmt::Display for ContentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(why) | Self::Invalid(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for ContentError {}

impl ServerContent {
    /// Reads `server.json` from a content folder.
    pub fn load(folder: &Path) -> Result<Self, ContentError> {
        let path = folder.join(FILE);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| ContentError::Unreadable(format!("{}: {error}", path.display())))?;
        Self::parse(&text).map_err(|error| ContentError::Invalid(format!("{}: {error}", path.display())))
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let content: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if !(1..=MAX_TICK_HZ).contains(&content.tick_hz) {
            return Err(format!("tick_hz {} is outside 1..={MAX_TICK_HZ}", content.tick_hz));
        }
        Ok(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_content_is_valid() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../content");
        assert!(ServerContent::load(&folder).is_ok());
    }

    #[test]
    fn unknown_fields_and_out_of_range_values_are_errors() {
        assert!(ServerContent::parse(r#"{"tick_hz": 20, "port": 1}"#).is_ok());
        assert!(ServerContent::parse(r#"{"tick_hz": 20, "port": 1, "tickhz": 5}"#).is_err());
        assert!(ServerContent::parse(r#"{"tick_hz": 0, "port": 1}"#).is_err());
        assert!(ServerContent::parse(r#"{"tick_hz": 100000, "port": 1}"#).is_err());
        assert!(ServerContent::parse("{}").is_err());
    }
}
