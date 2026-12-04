//! The values the client and the server run on, read from content so a mod or a test changes them
//! without a code edit. Code owns what a value may be at most; content owns what it is. Both
//! sides load through the core, so one validation stands for them, and a server running inside
//! the client (single-player) reads the same files.

use std::path::Path;

use serde::Deserialize;
use serde::de::DeserializeOwned;

/// The fastest tick the tick loop's timer can keep: its resolution is a millisecond.
pub const MAX_TICK_HZ: u32 = 1000;

/// More threads than a machine has cores only costs; this is the most a runtime is ever given.
pub const MAX_THREADS: u32 = 64;

/// A live client acknowledges every tick, and the slowest tick the content allows is a second
/// apart, so a shorter limit could end a session that is alive. Two periods leave room for one
/// ack to be lost.
pub const MIN_IDLE_TIMEOUT_MS: u32 = 2000;

/// A session silent for longer than this is as good as lost, so a longer limit only keeps a dead
/// player's slot: ten minutes is already generous.
pub const MAX_IDLE_TIMEOUT_MS: u32 = 600_000;

/// The largest window edge, in pixels, that a graphics API takes.
pub const MAX_WINDOW_EDGE: u32 = 16384;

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

/// A content file: its name in the content folder, and what makes its values possible. Unknown
/// fields are errors, so a misspelt value is never a silent default.
pub trait Content: DeserializeOwned {
    const FILE: &'static str;

    /// Fails with the reason when a value is outside what the code can run.
    fn validate(&self) -> Result<(), String>;

    fn parse(text: &str) -> Result<Self, String> {
        let content: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        content.validate()?;
        Ok(content)
    }

    fn load(folder: &Path) -> Result<Self, ContentError> {
        let path = folder.join(Self::FILE);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| ContentError::Unreadable(format!("{}: {error}", path.display())))?;
        Self::parse(&text).map_err(|error| ContentError::Invalid(format!("{}: {error}", path.display())))
    }
}

fn between(name: &str, value: u32, least: u32, most: u32) -> Result<(), String> {
    if (least..=most).contains(&value) { Ok(()) } else { Err(format!("{name} {value} is outside {least}..={most}")) }
}

fn within(name: &str, value: u32, most: u32) -> Result<(), String> {
    between(name, value, 1, most)
}

/// `server.json`.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServerContent {
    pub tick_hz: u32,
    /// Where the server listens unless told otherwise.
    pub port: u16,
    /// Threads of the server's async runtime: networking and the tick loop share them.
    pub threads: u32,
    /// How long a session may be silent before the server counts it lost. Live clients are never
    /// silent, as they acknowledge every tick, so this is how fast a vanished one is noticed.
    pub idle_timeout_ms: u32,
}

impl Content for ServerContent {
    const FILE: &'static str = "server.json";

    fn validate(&self) -> Result<(), String> {
        within("tick_hz", self.tick_hz, MAX_TICK_HZ)?;
        within("threads", self.threads, MAX_THREADS)?;
        between("idle_timeout_ms", self.idle_timeout_ms, MIN_IDLE_TIMEOUT_MS, MAX_IDLE_TIMEOUT_MS)
    }
}

/// The window the client opens, in pixels. The world renders at a resolution of its own; this is
/// the surface the UI draws on at native size.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WindowContent {
    pub width: u32,
    pub height: u32,
}

/// What a visit to a server is made of, until there is a game to play.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct VisitContent {
    /// Server ticks a visit listens to before it leaves.
    pub ticks: u32,
    /// How long a visit may take in all before it is given up as hung.
    pub timeout_ms: u32,
}

/// `client.json`.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ClientContent {
    /// Threads of the core's async runtime, the client's networking.
    pub net_threads: u32,
    pub window: WindowContent,
    pub visit: VisitContent,
}

impl Content for ClientContent {
    const FILE: &'static str = "client.json";

    fn validate(&self) -> Result<(), String> {
        within("net_threads", self.net_threads, MAX_THREADS)?;
        within("window.width", self.window.width, MAX_WINDOW_EDGE)?;
        within("window.height", self.window.height, MAX_WINDOW_EDGE)?;
        within("visit.ticks", self.visit.ticks, u32::MAX)?;
        within("visit.timeout_ms", self.visit.timeout_ms, u32::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../content")
    }

    #[test]
    fn the_shipped_content_is_valid() {
        assert!(ServerContent::load(&shipped()).is_ok());
        assert!(ClientContent::load(&shipped()).is_ok());
    }

    #[test]
    fn the_scenario_scripts_content_is_the_shipped_content_but_for_what_it_changes() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/test-content");
        assert!(ServerContent::load(&folder).is_ok());
        let without_changes = |folder: &Path| {
            let text = std::fs::read_to_string(folder.join(ServerContent::FILE)).expect("the file is there");
            let mut values: serde_json::Value = serde_json::from_str(&text).expect("the file is JSON");
            let removed = values.as_object_mut().expect("an object").remove("idle_timeout_ms");
            assert!(removed.is_some(), "{} states the value the scenario changes", folder.display());
            values
        };
        assert_eq!(without_changes(&folder), without_changes(&shipped()), "the copy has drifted");
    }

    #[test]
    fn unknown_fields_and_out_of_range_values_are_errors() {
        let server = |tick_hz: u32, extra: &str| {
            ServerContent::parse(&format!(
                r#"{{"tick_hz": {tick_hz}, "port": 1, "threads": 2, "idle_timeout_ms": 5000 {extra}}}"#
            ))
        };
        assert!(server(20, "").is_ok());
        assert!(server(20, r#", "tickhz": 5"#).is_err());
        assert!(server(0, "").is_err());
        assert!(server(100_000, "").is_err());
        assert!(ServerContent::parse("{}").is_err());
        assert!(ServerContent::parse(r#"{"tick_hz": 20, "port": 1, "threads": 0, "idle_timeout_ms": 5000}"#).is_err());
        assert!(ServerContent::parse(r#"{"tick_hz": 20, "port": 1, "threads": 2, "idle_timeout_ms": 1999}"#).is_err());
        assert!(
            ServerContent::parse(r#"{"tick_hz": 20, "port": 1, "threads": 2, "idle_timeout_ms": 600001}"#).is_err()
        );
    }

    #[test]
    fn a_window_must_have_a_size() {
        let client = |width: u32| {
            ClientContent::parse(&format!(
                r#"{{"net_threads": 1, "window": {{"width": {width}, "height": 720}},
                    "visit": {{"ticks": 20, "timeout_ms": 30000}}}}"#
            ))
        };
        assert!(client(1280).is_ok());
        assert!(client(0).is_err());
        assert!(client(1_000_000).is_err());
    }
}
