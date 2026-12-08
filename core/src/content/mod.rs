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
mod habitus;
mod player_text;
mod refusals;
mod server;
mod start_failures;
mod ui;
mod view;
mod worldgen;

pub use actors::*;
pub use assets::*;
pub use blocks::*;
pub use client::*;
pub use habitus::*;
pub use player_text::*;
pub use refusals::*;
pub use server::*;
pub use start_failures::*;
pub use ui::*;
pub use view::*;
pub use worldgen::*;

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

/// The longest key of a content entry, its pack and its name together.
pub const MAX_KEY_BYTES: usize = 64;

/// Whether `key` names an entry as `pack:name` (D-KXNRJ3JUHPPXMNEZ): a pack id of lowercase
/// letters, digits, dots and dashes, and a name of lowercase letters, digits and underscores, so
/// that keys sort alike everywhere and a pack id is a folder name.
fn entry_key(what: &str, key: &str) -> Result<(), String> {
    let pack_char = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-');
    let name_char = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    let keyed = key.split_once(':').is_some_and(|(pack, name)| {
        !pack.is_empty() && !name.is_empty() && pack.chars().all(pack_char) && name.chars().all(name_char)
    });
    if keyed && key.len() <= MAX_KEY_BYTES {
        Ok(())
    } else {
        Err(format!("{what} {key:?} is not pack:name of at most {MAX_KEY_BYTES} bytes"))
    }
}

/// What the core's own tests read of the shipped content and of the test pack.
#[cfg(test)]
pub(crate) mod tests_support {
    use std::sync::OnceLock;

    use super::{ActorsContent, ClientContent, Content, MorkHabitus, MorkPumpLimits, WorldContent};
    use crate::world::block::{MorkBlockId, MorkBlockTable};

    pub fn shipped() -> std::path::PathBuf {
        mork_test_support::content::compiled("base")
    }

    /// The test pack's world, which tests of mechanisms run on so that tuning the shipped content
    /// moves none of them.
    pub fn test_world() -> &'static WorldContent {
        static WORLD: OnceLock<WorldContent> = OnceLock::new();
        WORLD.get_or_init(|| {
            WorldContent::load(&mork_test_support::content::compiled("test")).expect("the test pack's world loads")
        })
    }

    /// The test pack's actors.
    pub fn test_actors() -> ActorsContent {
        ActorsContent::load(&mork_test_support::content::compiled("test")).expect("the test pack's actors load")
    }

    /// The habitus of the test pack's player.
    pub fn test_habitus() -> MorkHabitus {
        test_actors().player_habitus()
    }

    /// The test pack's block `name`.
    pub fn test_block(name: &str) -> MorkBlockId {
        test_world().blocks.id(&format!("mork.test:{name}")).expect("the test pack has the block")
    }

    pub fn shipped_world() -> WorldContent {
        WorldContent::load(&shipped()).expect("the shipped world content loads")
    }

    pub fn shipped_blocks() -> MorkBlockTable {
        shipped_world().table()
    }

    pub fn shipped_pump() -> MorkPumpLimits {
        ClientContent::load(&shipped()).expect("the shipped client content loads").pump
    }
}

#[cfg(test)]
mod tests {
    use super::tests_support::{shipped, test_habitus};
    use super::*;

    #[test]
    fn the_shipped_content_is_valid() {
        let ui = UiContent::load(&shipped()).expect("the shipped UI content loads");
        assert!(ui.script_source(&shipped()).is_ok());
        assert!(ServerContent::load(&shipped()).is_ok());
        assert!(ClientContent::load(&shipped()).is_ok());
        assert!(ActorsContent::load(&shipped()).is_ok());
        let world = WorldContent::load(&shipped());
        assert!(world.is_ok(), "{world:?}");
        let view = ViewContent::load(&shipped());
        assert!(view.is_ok(), "{view:?}");
    }

    #[test]
    fn every_shipped_habitus_fits_the_chunks_held_around_an_actor() {
        let shipped = shipped();
        let table = ActorsContent::load(&shipped).expect("the shipped actors load").habitus_table();
        let server = ServerContent::load(&shipped).expect("the shipped server content loads");
        assert!(table.check_for_tick(server.tick_hz).is_ok());
    }

    #[test]
    fn a_habitus_is_held_to_the_chunks_around_it_and_to_one_that_can_move() {
        let habitus = test_habitus();
        assert!(habitus.check_for_tick(30).is_ok());
        assert!(habitus.check_for_tick(1).is_err(), "a tick a second long carries an actor past its chunks");
        let towering = MorkHabitus { height: 3.0, ..habitus };
        assert!(towering.validate().is_ok());
        assert!(MorkHabitus { step_height: 2.0, ..habitus }.validate().is_err(), "a step is below the knees");
        assert!(MorkHabitus { walk_speed: 0.0, ..habitus }.validate().is_err());
        assert!(MorkHabitus { reach: 6.0, ..habitus }.validate().is_ok());
        assert!(MorkHabitus { reach: 7.0, ..habitus }.validate().is_err(), "past the chunks held around it");
        assert!(MorkHabitus { reach: 0.0, ..habitus }.validate().is_err());
    }

    #[test]
    fn the_server_lets_a_client_follow_everything_the_client_keeps() {
        let server = ServerContent::load(&shipped()).expect("the shipped server content loads").world;
        let client = ClientContent::load(&shipped()).expect("the shipped client content loads").world;
        assert!(
            client.resident_chunks() <= server.max_subscriptions()
                && client.columns() <= server.max_column_subscriptions(),
            "a client that keeps {} chunks and {} columns would be refused some of them by a server that lets it \
             follow {} and {}",
            client.resident_chunks(),
            client.columns(),
            server.max_subscriptions(),
            server.max_column_subscriptions()
        );
    }
}
