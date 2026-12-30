//! The values the client and the server run on, read from content so a mod or a test changes them
//! without a code edit. Code owns what a value may be at most; content owns what it is. Both
//! sides load through the core, so one validation stands for them, and single-player, which starts
//! the same server as the client's child process (D-B55FU43Y54ZJ5EEM), will read the same files.

use std::path::Path;

use serde::de::DeserializeOwned;

use crate::identity::IdentityHasher;

/// Writes the field witness (`InLoad`) of each field of a load that holds a content file:
/// `in_load!(Load { field: Type, .. })`.
macro_rules! in_load {
    ($load:ty { $($field:ident: $type:ty),+ $(,)? }) => {
        $(impl $crate::content::InLoad for $type {
            type Load = $load;

            fn field(load: &$load, _: $crate::content::sealed::Token) -> &Self {
                &load.$field
            }
        })+
    };
}

mod actors;
mod assets;
mod blocks;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod buildings;
mod cache;
mod client;
mod crowd;
mod declines;
mod dolls;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod habitus;
#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod items;
mod keys;
mod local;
mod named;
mod player_text;
mod reach;
mod server;
mod shared;
mod start_failures;
mod time;
mod ui;
mod view;
mod worldgen;

pub use actors::*;
pub use assets::*;
pub use blocks::*;
pub use buildings::*;
#[cfg(test)]
pub(crate) use buildings::{
    CheckError, DoorInstance, GateOpening, LadderRun, StairFlight, VariantSummary, validate_all, validate_variant,
};
pub use cache::*;
pub use client::*;
pub use crowd::*;
pub use declines::*;
pub use dolls::*;
pub use habitus::*;
pub use items::*;
pub use keys::*;
pub use local::*;
pub use player_text::*;
pub use reach::ExtentContent;
use reach::{KEPT_RING_METRES, columns_lighting, reach_chunks};
pub use server::*;
pub use shared::*;
pub use start_failures::*;
pub use time::*;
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

/// A content file: its name in the content folder, which load reads it, and what makes its values
/// possible. Unknown fields are errors, so a misspelt value is never a silent default.
///
/// The compiler holds every content file to exactly one load: its `Kind` is `LocalFile` or
/// `SharedFile`, either only of a type that is a field of that load (`Local`, `Identified`). A file
/// of no kind, or of a kind but no load's field, does not compile, as the first two of these say
/// (the suite's doc tests). Nor does a file of both kinds: `Local` asks a `LocalFile` and
/// `Identified` a `SharedFile`, and a type has one `Kind`, so a local file is no shared one, as the
/// third says of a valid local file.
///
/// ```compile_fail
/// # use mork_core::content::Content;
/// #[derive(serde::Deserialize)]
/// struct OfNoKind;
/// impl Content for OfNoKind {
///     const FILE: &'static str = "of_no_kind.json";
///     fn validate(&self) -> Result<(), String> { Ok(()) }
/// }
/// ```
///
/// ```compile_fail
/// # use mork_core::content::{Content, LocalFile};
/// #[derive(serde::Deserialize)]
/// struct OfNoLoad;
/// impl Content for OfNoLoad {
///     const FILE: &'static str = "of_no_load.json";
///     type Kind = LocalFile;
///     fn validate(&self) -> Result<(), String> { Ok(()) }
/// }
/// ```
///
/// ```compile_fail
/// # use mork_core::content::{Content, ServerContent, SharedFile};
/// fn of_the_shared_kind<T: Content<Kind = SharedFile>>() {}
/// of_the_shared_kind::<ServerContent>();
/// ```
pub trait Content: DeserializeOwned {
    const FILE: &'static str;

    /// Which load reads it.
    type Kind: FileKind<Self>;

    /// Fails with the reason when a value is outside what the code can run.
    fn validate(&self) -> Result<(), String>;
}

/// The kinds of content file, one per load; no other is.
pub trait FileKind<T>: sealed::Sealed {}

/// A local file, read alone by the peer whose load holds it (`Local`).
pub enum LocalFile {}

/// A shared file, read only through the one load (`Identified`).
pub enum SharedFile {}

impl<T: Local> FileKind<T> for LocalFile {}

impl<T: Identified> FileKind<T> for SharedFile {}

/// A content file as the field of the load that holds it, which `Local` and `Identified` require, so
/// a file is of a kind only as a field of that kind's load. Written by `in_load!` beside each load.
/// Its argument only the content module can make, so a witness is a proof for the compiler and no
/// second way to read a field: a load's fields are read as fields, or through its accessors.
pub trait InLoad {
    type Load;

    fn field(load: &Self::Load, _: sealed::Token) -> &Self;
}

/// What only the content module names.
mod sealed {
    /// The kinds of file there are (`FileKind`).
    pub trait Sealed {}

    /// The loads that hold local files (`Local`): `ServerLocal`, `ClientLocal` and `ClientUi`.
    pub trait PeerLoad {}

    /// The argument of a field witness (`InLoad`).
    pub struct Token;

    impl Sealed for super::LocalFile {}

    impl Sealed for super::SharedFile {}
}

/// Content that belongs to the machine or the process that reads it: how many threads to run, how
/// long to wait, what words to show. Peers differ in it without disagreeing about the world, so it
/// enters neither identity, and each file is read alone. Every one is a field of a peer's load
/// (`ServerLocal`, `ClientLocal`, `ClientUi`), which holds it to the shared content where a rule
/// says so: a `LocalFile` that is no such field is not `Local`, and so does not compile.
/// A local file is parsed by its own `parse`; a shared one only by the one load, whose parse is
/// private to it (`shared.rs`), so no other code, in the content module or out of it, can.
pub trait Local: Content<Kind = LocalFile> + InLoad<Load: sealed::PeerLoad> {
    /// Parses `text` as this file and validates it.
    fn parse(text: &str) -> Result<Self, String> {
        let content: Self = named::read(text).map_err(|error| error.to_string())?;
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

impl<T: Content<Kind = LocalFile> + InLoad<Load: sealed::PeerLoad>> Local for T {}

/// Content a server and its clients must share, because a world depends on it: a field of
/// `SharedContent` (`InLoad`), read only through its one load, which feeds every value to
/// the full digest (D-2SMYAVH65PNJUJ37). Each feed destructures its type without `..`, so a field
/// added to it does not compile until it is declared structural or tunable (or, by being left out of
/// both, said to be of no concern to a peer).
pub trait Identified: Content<Kind = SharedFile> + InLoad<Load = SharedContent> {
    /// Feeds every value a peer must share that `Structural::feed_structural` does not.
    fn feed_tunable(&self, into: &mut IdentityHasher);
}

/// Shared content some of whose values a world's stored data or generation depends on, which feed
/// the structural identity as well; a file that says so is a structural source (D-SVTMN53MHEW7BS6X).
pub trait Structural: Identified {
    /// Feeds what a world's stored data or generation depends on.
    fn feed_structural(&self, into: &mut IdentityHasher);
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

/// Fails with the reason when `digest`, the value `what`, is not a SHA-256 as content and the asset
/// pin write it: 64 lowercase hex digits, so one file's digest is one text everywhere it is compared.
pub fn validate_sha256(what: &str, digest: &str) -> Result<(), String> {
    let hex = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    if digest.len() == 64 && digest.bytes().all(hex) {
        Ok(())
    } else {
        Err(format!("{what} {digest:?} is not 64 lowercase hex digits"))
    }
}

/// Fails with the reason when the light colour `colour`, the value `what`, is not of full value: a
/// light's colour changes its hue and never its level, which the picture is held to, so its
/// brightest channel is 255.
fn validate_full_value(what: &str, colour: [u8; 3]) -> Result<(), String> {
    if colour.contains(&u8::MAX) {
        Ok(())
    } else {
        Err(format!("{what} {colour:?} is not of full value: none of its channels is 255"))
    }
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

    use super::{ClientContent, Local, MorkHabitus, MorkPumpLimits, SharedContent};
    use crate::world::block::{
        Facing, MORK_SHAPE_PANEL, MORK_SHAPE_POST, MORK_SHAPE_SLANT, MorkBlock, MorkBlockId, MorkBlockTable,
    };
    use crate::world::voxel::{RampMode, Voxel};

    pub fn base_server() -> super::ServerConfig {
        super::ServerContent::load(&base()).expect("base server content").config()
    }

    pub fn base() -> std::path::PathBuf {
        mork_test_support::content::compiled("base")
    }

    /// The test content pack's shared content, which tests of mechanisms run on so that tuning the
    /// base set moves none of them.
    pub fn test_shared() -> &'static SharedContent {
        static SHARED: OnceLock<SharedContent> = OnceLock::new();
        SHARED.get_or_init(|| {
            SharedContent::load(&mork_test_support::content::compiled("test"))
                .expect("the test content pack's shared content loads")
        })
    }

    /// The test content pack's palette with a slant, a post and a panel after its own blocks, and their ids.
    pub fn shaped_blocks() -> (MorkBlockTable, [MorkBlockId; 3]) {
        with_shapes(test_shared().table())
    }

    /// `table` with a slant, a post and a panel after its own blocks, and their ids.
    pub fn with_shapes(mut table: MorkBlockTable) -> (MorkBlockTable, [MorkBlockId; 3]) {
        let thin =
            MorkBlock { opaque: 0, emission: 0, solid: 1, shape: MORK_SHAPE_POST, ramp_length: 0, own_slopes: 0 };
        let shapes = [
            MorkBlock { opaque: 1, shape: MORK_SHAPE_SLANT, ..thin },
            thin,
            MorkBlock { shape: MORK_SHAPE_PANEL, ..thin },
        ];
        let ids = shapes.map(|block| {
            let id = table.kinds;
            table.blocks[id as usize] = block;
            table.kinds += 1;
            MorkBlockId::try_from(id).expect("a palette is small")
        });
        table.validate().expect("the shapes are blocks");
        (table, ids)
    }

    /// Words of `shaped_blocks` that no world of such ground may hold, written out by hand, so that no test of a way
    /// into a world asks the function that the way asks.
    pub fn illegal_words(faceted: bool) -> Vec<Voxel> {
        let (_, [slant, post, panel]) = shaped_blocks();
        let word = |block, mode| Voxel::new(block, mode).expect("it fits");
        let mut words = vec![word(post, RampMode::Default), word(post, RampMode::On(1))];
        for directed in [slant, panel] {
            words.extend([RampMode::Default, RampMode::Off, RampMode::On(1)].map(|mode| word(directed, mode)));
        }
        for facing in Facing::all() {
            let undirected = [0, test_block("stone"), test_ladder(0), post];
            words.extend(undirected.map(|block| word(block, RampMode::Faced(facing))));
            if !faceted {
                words.extend([slant, panel].map(|block| word(block, RampMode::Faced(facing))));
            }
        }
        if !faceted {
            words.push(word(post, RampMode::Off));
        }
        words
    }

    /// The habitus of the test content pack's player.
    pub fn test_habitus() -> MorkHabitus {
        test_shared().actors.player_habitus()
    }

    /// The test content pack's block `name`.
    pub fn test_block(name: &str) -> MorkBlockId {
        test_shared().blocks.id(&format!("mork.test:{name}")).expect("the test content pack has the block")
    }

    /// The test content pack's ladder facing `facing` quarter turns of yaw from +z.
    pub fn test_ladder(facing: usize) -> MorkBlockId {
        test_shared().blocks.facing_id("mork.test:ladder", facing).expect("the test content pack has a ladder")
    }

    /// The base set's shared content, read once: a test may ask for it for every walk it takes.
    pub fn base_shared() -> SharedContent {
        static SHARED: OnceLock<SharedContent> = OnceLock::new();
        SHARED.get_or_init(|| SharedContent::load(&base()).expect("the base shared content loads")).clone()
    }

    /// The habitus of the base set's player, read once: a test may ask for it at every block it lays.
    pub fn base_habitus() -> MorkHabitus {
        static HABITUS: std::sync::OnceLock<MorkHabitus> = std::sync::OnceLock::new();
        *HABITUS.get_or_init(|| base_shared().actors.player_habitus())
    }

    pub fn base_blocks() -> MorkBlockTable {
        base_shared().table()
    }

    pub fn base_pump() -> MorkPumpLimits {
        ClientContent::load(&base()).expect("the base client content loads").pump
    }
}

#[cfg(test)]
mod tests {
    use super::tests_support::test_habitus;
    use super::*;
    use crate::actors::position::MorkPosition;
    use crate::identity::MorkContentIdentity;

    #[test]
    fn a_habitus_is_held_to_the_chunks_around_it_and_to_one_that_can_move() {
        let habitus = test_habitus();
        assert!(habitus.validate_against_tick(30).is_ok());
        assert!(habitus.validate_against_tick(1).is_err(), "a tick a second long carries an actor past its chunks");
        let weightless = MorkHabitus { gravity: 1e-7, ..habitus };
        assert!(weightless.validate_against_tick(30).is_err_and(|why| why.contains("never falls back")));
        let drifting = |gravity, terminal_speed| {
            MorkHabitus { jump_speed: 0.0, gravity, terminal_speed, ..habitus }.validate_against_tick(30)
        };
        assert!(drifting(1e-3, habitus.terminal_speed).is_ok(), "no jump to fall back, and a fall that moves");
        for (gravity, terminal_speed) in [(1e-4, habitus.terminal_speed), (habitus.gravity, 1e-6)] {
            assert!(
                drifting(gravity, terminal_speed).is_err_and(|why| why.contains("too slow to move")),
                "gravity {gravity} and terminal speed {terminal_speed} leave an actor hanging"
            );
        }
        // At 32 ticks a second this terminal speed moves 2^-22 m in one, half of what parts two offsets from 4 m
        // to 8 m: a tie, which an offset of an even significand, as 6 m, does not move by.
        let tie = (-17.0_f32).exp2();
        let creeping =
            |terminal_speed| MorkHabitus { jump_speed: 0.0, terminal_speed, ..habitus }.validate_against_tick(32);
        assert!(creeping(tie).is_err_and(|why| why.contains("too slow to move")), "a tie");
        assert!(creeping(tie.next_up()).is_ok());
        let edge = |offset: f32| MorkPosition { chunk: [0; 3], offset: [0.0, offset, 0.0] };
        for (terminal_speed, moves) in [(tie, false), (tie.next_up(), true)] {
            let by = -terminal_speed / 32.0;
            // Inside its chunk, and from its floor, carried into the chunk below.
            for offset in [6.0_f32, 0.0] {
                let after = edge(offset + by).moved([0.0; 3]).expect("in the world");
                assert_eq!(after != edge(offset), moves, "from {offset} m at {terminal_speed} m/s");
            }
        }
        let towering = MorkHabitus { height: 3.0, ..habitus };
        assert!(towering.validate().is_ok());
        assert!(MorkHabitus { step_height: 2.0, ..habitus }.validate().is_err(), "a step is below the knees");
        assert!(MorkHabitus { walk_speed: 0.0, ..habitus }.validate().is_err());
        assert!(MorkHabitus { reach: 6.0, ..habitus }.validate().is_ok());
        assert!(MorkHabitus { reach: 7.0, ..habitus }.validate().is_err(), "past the chunks held around it");
        assert!(MorkHabitus { reach: 0.0, ..habitus }.validate().is_err());

        let flight = *habitus.flight().expect("the test player flies");
        let flying = |flight| MorkHabitus { flight, ..habitus };
        assert!(flying(MorkFlight::default()).validate().is_ok(), "a kind may not fly");
        assert!(flying(MorkFlight { speed: 0.0, ..flight }).validate().is_err());
        assert!(flying(MorkFlight { climb_speed: 65.0, ..flight }).validate().is_err());
        assert!(flying(MorkFlight { able: 2, ..flight }).validate().is_err(), "a flag is 0 or 1");
        assert!(flying(MorkFlight { able: 0, ..flight }).validate().is_err(), "no speeds on a kind that may not fly");
        let swift = flying(MorkFlight { speed: 60.0, ..flight });
        assert!(swift.validate_against_tick(30).is_ok());
        assert!(swift.validate_against_tick(10).is_err(), "a flight's tick is held to the chunks around it too");
    }

    #[test]
    fn the_playtest_set_is_the_base_with_its_devtools_off() {
        let base = tests_support::base();
        let playtest = mork_test_support::content::compiled("playtest");
        let identity = |folder: &Path| MorkContentIdentity::of(&SharedContent::load(folder).expect("shared content"));
        assert_eq!(identity(&playtest), identity(&base), "a base client joins a playtest server");

        let mut client = ClientContent::load(&base).expect("the base client content loads");
        client.devtools.enabled = false;
        assert_eq!(ClientContent::load(&playtest).expect("the playtest client content loads"), client);

        let mut server = ServerContent::load(&base).expect("the base server content loads").config();
        server.devtools.grant = DevtoolsGrant::Nobody;
        assert_eq!(ServerContent::load(&playtest).expect("the playtest server content loads").config(), server);
    }

    #[test]
    fn a_sha256_is_64_lowercase_hex_digits() {
        let digest = "4b0e0940543292509597c2b83fe689977fa622d6ab4bcce78cac78af3d344d6b";
        assert_eq!(validate_sha256("manifest", digest), Ok(()));
        for refused in
            ["", "abc", &digest[1..], &format!("{digest}0"), &digest.to_uppercase(), &digest.replace('b', "g")]
        {
            let why = format!("manifest {refused:?} is not 64 lowercase hex digits");
            assert_eq!(validate_sha256("manifest", refused), Err(why), "{refused:?}");
        }
    }
}
