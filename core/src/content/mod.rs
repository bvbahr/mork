//! The values the client and the server run on, read from content so a mod or a test changes them
//! without a code edit. Code owns what a value may be at most; content owns what it is. Both
//! sides load through the core, so one validation stands for them, and single-player, which starts
//! the same server as the client's child process (D-B55FU43Y54ZJ5EEM), will read the same files.

use std::path::Path;

use serde::de::DeserializeOwned;

mod actors;
mod assets;
mod blocks;
mod client;
mod declines;
mod dolls;
mod habitus;
mod player_text;
mod reach;
mod server;
mod start_failures;
mod ui;
mod view;
mod worldgen;

pub use actors::*;
pub use assets::*;
pub use blocks::*;
pub use client::*;
pub use declines::*;
pub use dolls::*;
pub use habitus::*;
pub use player_text::*;
pub use reach::ExtentContent;
use reach::{KEPT_RING_METRES, chunks_in_reach, columns_lighting, reach_chunks};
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

/// Fails with the reason when `value` is outside `least..=most`, whether a count or a measure.
pub fn between<T: Copy + PartialOrd + std::fmt::Display>(
    name: &str,
    value: T,
    least: T,
    most: T,
) -> Result<(), String> {
    if (least..=most).contains(&value) { Ok(()) } else { Err(format!("{name} {value} is outside {least}..={most}")) }
}

/// Fails with the reason when `value` is outside `1..=most`: `between` from 1, whether a count or a measure.
pub fn within<T: Copy + PartialOrd + std::fmt::Display + From<u8>>(
    name: &str,
    value: T,
    most: T,
) -> Result<(), String> {
    between(name, value, T::from(1), most)
}

/// Fails with the reason when `value` is outside `least..`: `between` with no upper end, whether a count or a
/// measure. Nothing that is unbounded takes its type's maximum as `between`'s or `within`'s `most`.
pub fn at_least<T: Copy + PartialOrd + std::fmt::Display>(name: &str, value: T, least: T) -> Result<(), String> {
    if value >= least { Ok(()) } else { Err(format!("{name} {value} is outside {least}..")) }
}

/// Whether `name` is one plain path component: ASCII letters, digits, '_', '-' and '.', not starting
/// with '.', so that it never reaches outside the folder or the URL it is placed in.
fn is_plain(name: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.');
    !name.is_empty() && name.chars().all(plain) && !name.starts_with('.')
}

/// Fails with the reason when `name`, the value `what`, is not a plain file name (`is_plain`): a
/// file a content value or a pin names never lies outside the folder it is looked for in.
pub fn validate_file_name(what: &str, name: &str) -> Result<(), String> {
    if is_plain(name) { Ok(()) } else { Err(format!("{what} {name:?} is not a plain file name")) }
}

/// The longest key of a content entry, its content pack and its name together.
pub const MAX_KEY_BYTES: usize = 64;

/// Fails with the reason when `key` does not name an entry as `<content pack>:<name>`
/// (D-KXNRJ3JUHPPXMNEZ): a content pack id of lowercase letters, digits, dots and dashes, and a
/// name of lowercase letters, digits and underscores, so that keys sort alike everywhere and a
/// content pack id is a folder name.
fn validate_entry_key(what: &str, key: &str) -> Result<(), String> {
    let content_pack_char = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-');
    let name_char = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    let keyed = key.split_once(':').is_some_and(|(content_pack, name)| {
        !content_pack.is_empty()
            && !name.is_empty()
            && content_pack.chars().all(content_pack_char)
            && name.chars().all(name_char)
    });
    if keyed && key.len() <= MAX_KEY_BYTES {
        Ok(())
    } else {
        Err(format!("{what} {key:?} is not <content pack>:<name> of at most {MAX_KEY_BYTES} bytes"))
    }
}

/// What the core's own tests read of the base set and of the test content pack.
#[cfg(test)]
pub(crate) mod tests_support {
    use std::sync::OnceLock;

    use super::{ActorsContent, ClientContent, Content, MorkHabitus, MorkPumpLimits, WorldContent};
    use crate::world::block::{MorkBlockId, MorkBlockTable};

    pub fn base() -> std::path::PathBuf {
        mork_test_support::content::compiled("base")
    }

    /// The test content pack's world, which tests of mechanisms run on so that tuning the base set
    /// moves none of them.
    pub fn test_world() -> &'static WorldContent {
        static WORLD: OnceLock<WorldContent> = OnceLock::new();
        WORLD.get_or_init(|| {
            WorldContent::load(&mork_test_support::content::compiled("test"))
                .expect("the test content pack's world loads")
        })
    }

    /// The test content pack's actors.
    pub fn test_actors() -> ActorsContent {
        ActorsContent::load(&mork_test_support::content::compiled("test")).expect("the test content pack's actors load")
    }

    /// The habitus of the test content pack's player.
    pub fn test_habitus() -> MorkHabitus {
        test_actors().player_habitus()
    }

    /// The test content pack's block `name`.
    pub fn test_block(name: &str) -> MorkBlockId {
        test_world().blocks.id(&format!("mork.test:{name}")).expect("the test content pack has the block")
    }

    pub fn base_world() -> WorldContent {
        WorldContent::load(&base()).expect("the base world content loads")
    }

    /// The habitus of the base set's player.
    pub fn base_habitus() -> MorkHabitus {
        ActorsContent::load(&base()).expect("the base actors load").player_habitus()
    }

    pub fn base_blocks() -> MorkBlockTable {
        base_world().table()
    }

    pub fn base_pump() -> MorkPumpLimits {
        ClientContent::load(&base()).expect("the base client content loads").pump
    }
}

#[cfg(test)]
mod tests {
    use super::tests_support::{base, test_habitus};
    use super::*;

    #[test]
    fn the_base_set_is_valid() {
        let ui = UiContent::load(&base()).expect("the base UI content loads");
        assert!(ui.script_source(&base()).is_ok());
        assert!(ServerContent::load(&base()).is_ok());
        assert!(ClientContent::load(&base()).is_ok());
        assert!(ActorsContent::load(&base()).is_ok());
        let world = WorldContent::load(&base());
        assert!(world.is_ok(), "{world:?}");
        let view = ViewContent::load(&base());
        assert!(view.is_ok(), "{view:?}");
    }

    #[test]
    fn every_base_habitus_fits_the_chunks_held_around_an_actor() {
        let base = base();
        let table = ActorsContent::load(&base).expect("the base actors load").habitus_table();
        let server = ServerContent::load(&base).expect("the base server content loads");
        assert!(table.validate_against_tick(server.tick_hz).is_ok());
    }

    #[test]
    fn a_habitus_is_held_to_the_chunks_around_it_and_to_one_that_can_move() {
        let habitus = test_habitus();
        assert!(habitus.validate_against_tick(30).is_ok());
        assert!(habitus.validate_against_tick(1).is_err(), "a tick a second long carries an actor past its chunks");
        let towering = MorkHabitus { height: 3.0, ..habitus };
        assert!(towering.validate().is_ok());
        assert!(MorkHabitus { step_height: 2.0, ..habitus }.validate().is_err(), "a step is below the knees");
        assert!(MorkHabitus { walk_speed: 0.0, ..habitus }.validate().is_err());
        assert!(MorkHabitus { reach: 6.0, ..habitus }.validate().is_ok());
        assert!(MorkHabitus { reach: 7.0, ..habitus }.validate().is_err(), "past the chunks held around it");
        assert!(MorkHabitus { reach: 0.0, ..habitus }.validate().is_err());
    }
}
