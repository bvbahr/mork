//! The values the client and the server run on, read from content so a mod or a test changes them
//! without a code edit. Code owns what a value may be at most; content owns what it is. Both
//! sides load through the core, so one validation stands for them, and a server running inside
//! the client (single-player) reads the same files.

use std::path::Path;

use serde::de::DeserializeOwned;

mod actors;
mod assets;
mod blocks;
mod client;
mod movement;
mod refusals;
mod server;
mod ui;
mod view;

pub use actors::*;
pub use assets::*;
pub use blocks::*;
pub use client::*;
pub use movement::*;
pub use refusals::*;
pub use server::*;
pub use ui::*;
pub use view::*;

/// More threads than a machine has cores only costs; this is the most a runtime is ever given.
pub const MAX_THREADS: u32 = 64;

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

/// Whether a peer must hold the same content file: `PeerShared` or `Local`. Every content type
/// names one, so a new file cannot be added without deciding whether it takes part in the
/// handshake's identities (`identity::Identified` is only for `PeerShared`).
pub trait Scope {}

/// Content the server and its clients must agree on, because a world depends on it.
pub enum PeerShared {}

/// Content that belongs to the machine or the process that reads it: how many threads to run, how
/// long to wait, what words to show. Peers differ in it without disagreeing about the world.
pub enum Local {}

impl Scope for PeerShared {}
impl Scope for Local {}

/// A content file: its name in the content folder, and what makes its values possible. Unknown
/// fields are errors, so a misspelt value is never a silent default.
pub trait Content: DeserializeOwned {
    const FILE: &'static str;
    type Scope: Scope;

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

/// What the core's own tests read of the shipped content.
#[cfg(test)]
pub(crate) mod tests_support {
    use super::{BlocksContent, Content};
    use crate::world::block::MorkBlockTable;

    pub fn shipped() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../content")
    }

    pub fn shipped_blocks() -> MorkBlockTable {
        BlocksContent::load(&shipped()).expect("the shipped blocks load").table()
    }
}

#[cfg(test)]
mod tests {
    use super::tests_support::shipped;
    use super::*;

    #[test]
    fn the_shipped_content_is_valid() {
        let ui = UiContent::load(&shipped()).expect("the shipped UI content loads");
        assert!(ui.script_source(&shipped()).is_ok());
        assert!(ServerContent::load(&shipped()).is_ok());
        assert!(ClientContent::load(&shipped()).is_ok());
        assert!(ActorsContent::load(&shipped()).is_ok());
        assert!(BlocksContent::load(&shipped()).is_ok());
        let view = ViewContent::load(&shipped());
        assert!(view.is_ok(), "{view:?}");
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
        for file in [AssetsContent::FILE, BlocksContent::FILE, ActorsContent::FILE, MovementContent::FILE] {
            let read = |folder: &Path| std::fs::read_to_string(folder.join(file)).expect("the file is there");
            assert_eq!(read(&folder), read(&shipped()), "the copy of {file} has drifted");
        }
    }

    #[test]
    fn the_shipped_movement_fits_the_chunks_held_around_an_actor() {
        let shipped = shipped();
        let movement = MovementContent::load(&shipped).expect("the shipped movement loads");
        let server = ServerContent::load(&shipped).expect("the shipped server content loads");
        assert!(movement.check_for_tick(server.tick_hz).is_ok());
        assert!(movement.check_for_tick(1).is_err(), "a tick a second long carries an actor past its chunks");
        let towering = MovementContent { height: 3.0, ..movement };
        assert!(towering.validate().is_ok());
        assert!(MovementContent { step_height: 2.0, ..movement }.validate().is_err(), "a step is below the knees");
        assert!(MovementContent { walk_speed: 0.0, ..movement }.validate().is_err());
        assert!(MovementContent { reach: 6.0, ..movement }.validate().is_ok());
        assert!(MovementContent { reach: 7.0, ..movement }.validate().is_err(), "past the chunks held around it");
        assert!(MovementContent { reach: 0.0, ..movement }.validate().is_err());
    }

    #[test]
    fn the_server_lets_a_client_follow_every_column_the_client_keeps() {
        let server = ServerContent::load(&shipped()).expect("the shipped server content loads");
        let client = ClientContent::load(&shipped()).expect("the shipped client content loads");
        assert!(
            client.world.columns <= server.world.max_column_subscriptions(),
            "a client that keeps {} columns would be refused some of them by a server that lets it follow {}",
            client.world.columns,
            server.world.max_column_subscriptions()
        );
    }
}
