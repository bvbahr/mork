//! What a build and its content are called, so a server and a client can tell whether they agree.
//! The build id says which code runs. Content has two identities (D-2SMYAVH65PNJUJ37): the
//! structural one covers what a world's stored data or generation depends on, the full digest
//! covers every value. This is the one place that defines how either is made.

use crate::content::{ActorsContent, AssetsContent, BlocksContent, Content, PeerShared, WorldgenContent};
use crate::world::hash::{OFFSET_BASIS, fnv1a_step, source_digest};

/// The field the announcement carries the build id in: its text and at least one NUL, so that a
/// field is never text without an end. A stamp name is 10 characters of commit, a dash and 8 of the
/// tree when the files differ from it.
pub const MORK_BUILD_ID_BYTES: usize = 20;

/// How the structural identity is made: a digest of the source that says which content is
/// structural and how it is hashed, derived by the compiler as `protocol::PROTOCOL_DIGEST` is
/// (D-4Y4EBIKXBMFBDA77), so that nobody assigns it, no two branches can pick the same one, and a
/// build that hashes differently never claims the structural identity of one that hashed the old
/// way. Every byte of these files but carriage returns counts, comments and tests too: a field is declared structural or
/// tunable where its content type is defined (D-2SMYAVH65PNJUJ37), so a content type's file goes in
/// whole, and a change to it that tunes nothing still moves the identity, which refuses rather than
/// misreads.
const STRUCTURAL_SCHEMA_DIGEST: u64 = source_digest(&STRUCTURAL_SOURCES);

/// The source that defines the structural identity: this file, which hashes and composes it, the
/// FNV-1a it is built from, and each content type that is `Identified`.
const STRUCTURAL_SOURCES: [&[u8]; 6] = [
    include_bytes!("identity.rs"),
    include_bytes!("world/hash.rs"),
    include_bytes!("content/actors.rs"),
    include_bytes!("content/assets.rs"),
    include_bytes!("content/blocks.rs"),
    include_bytes!("content/worldgen.rs"),
];

/// The stamp name of the checkout this core was built from, NUL-padded (`build.rs`). Whether a peer's differs is told
/// to the player and kept in diagnostics, never a reason to decline: what a peer must share with
/// this build is already identified and compared on its own (protocol, worldgen, content), and
/// declining on the commit would turn away every client after each unrelated change.
pub const BUILD_ID: [u8; MORK_BUILD_ID_BYTES] = padded(env!("MORK_BUILD_ID").as_bytes());

const fn padded(text: &[u8]) -> [u8; MORK_BUILD_ID_BYTES] {
    assert!(text.len() < MORK_BUILD_ID_BYTES, "the build id outgrew its field");
    let mut id = [0; MORK_BUILD_ID_BYTES];
    let mut at = 0;
    while at < text.len() {
        id[at] = text[at];
        at += 1;
    }
    id
}

/// The two identities of one set of content, compared whole.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkContentIdentity {
    /// What stored data and generation depend on: saves and a content cache, when they come, are
    /// keyed by it.
    pub structural: u64,
    /// Every value, structural and tunable: the handshake compares it.
    pub full: u64,
}

impl MorkContentIdentity {
    /// The identities of the content a world is made of.
    pub fn of(
        blocks: &BlocksContent,
        worldgen: &WorldgenContent,
        assets: &AssetsContent,
        actors: &ActorsContent,
    ) -> Self {
        let mut structural = IdentityHasher::new();
        structural.u64(STRUCTURAL_SCHEMA_DIGEST);
        blocks.feed_structural(&mut structural);
        worldgen.feed_structural(&mut structural);
        assets.feed_structural(&mut structural);
        actors.feed_structural(&mut structural);
        // The full digest continues from the structural one, so it covers everything it does.
        let mut full = structural;
        blocks.feed_tunable(&mut full);
        worldgen.feed_tunable(&mut full);
        assets.feed_tunable(&mut full);
        actors.feed_tunable(&mut full);
        Self { structural: structural.finish(), full: full.finish() }
    }
}

/// An FNV-1a digest of the facts fed to it, each made unambiguous by its length or its width, so
/// two different lists of facts never hash from the same bytes.
#[derive(Clone, Copy, Debug)]
pub struct IdentityHasher(u64);

impl IdentityHasher {
    pub const fn new() -> Self {
        Self(OFFSET_BASIS)
    }

    pub fn u32(&mut self, value: u32) {
        self.raw(&value.to_le_bytes());
    }

    pub fn u64(&mut self, value: u64) {
        self.raw(&value.to_le_bytes());
    }

    /// A value as its exact bits, so that two values differ in the identity when they differ at all.
    pub fn f32(&mut self, value: f32) {
        self.u32(value.to_bits());
    }

    pub fn text(&mut self, text: &str) {
        self.u32(u32::try_from(text.len()).expect("a content text is short"));
        self.raw(text.as_bytes());
    }

    pub fn texts<'a>(&mut self, texts: impl ExactSizeIterator<Item = &'a str>) {
        self.u32(u32::try_from(texts.len()).expect("a content list is short"));
        for text in texts {
            self.text(text);
        }
    }

    fn raw(&mut self, bytes: &[u8]) {
        self.0 = bytes.iter().fold(self.0, |hash, byte| fnv1a_step(hash, *byte));
    }

    pub const fn finish(&self) -> u64 {
        self.0
    }
}

impl Default for IdentityHasher {
    fn default() -> Self {
        Self::new()
    }
}

/// Content that takes part in the identities. Each side destructures the type without `..`, so a
/// field added to it does not compile until it is declared structural or tunable (or, by being left
/// out of both, said to be of no concern to a peer). Only content a peer must share can be
/// identified: the bound is the rule, and `content::Local` says which content is not.
pub trait Identified: Content<Scope = PeerShared> {
    /// Feeds what a world's stored data or generation depends on.
    fn feed_structural(&self, into: &mut IdentityHasher);
    /// Feeds every other value a peer must share.
    fn feed_tunable(&self, into: &mut IdentityHasher);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_told_from_its_neighbours() {
        let hash = |texts: &[&str]| {
            let mut hasher = IdentityHasher::new();
            hasher.texts(texts.iter().copied());
            hasher.finish()
        };
        assert_ne!(hash(&["ab", "c"]), hash(&["a", "bc"]));
        assert_ne!(hash(&["a"]), hash(&["a", ""]));
        assert_eq!(hash(&["a", "b"]), hash(&["a", "b"]));
    }

    /// A content type declared otherwise in its source is another schema, while how a checkout ends
    /// its lines is not.
    #[test]
    fn a_changed_structural_declaration_changes_the_schema_digest() {
        let mut texts = STRUCTURAL_SOURCES;
        let blocks = std::str::from_utf8(texts[4]).expect("the source is text");
        // Whether a block stops light, fed as structural before this test's own quotation of it.
        let opaque = "into.u32(u32::from(*opaque));";
        let these_tests = blocks.find("mod tests").expect("the blocks' tests");
        assert!(blocks.find(opaque).is_some_and(|at| at < these_tests), "the blocks' structural feed");
        let changed = blocks.replacen(opaque, "", 1);
        texts[4] = changed.as_bytes();
        assert_ne!(source_digest(&texts), STRUCTURAL_SCHEMA_DIGEST);

        let crlf = blocks.replace('\n', "\r\n");
        texts[4] = crlf.as_bytes();
        assert_eq!(source_digest(&texts), STRUCTURAL_SCHEMA_DIGEST);
    }

    /// A structural feed in a file the sources do not list would feed the structural identity from
    /// source its digest does not cover.
    #[test]
    fn every_structural_feed_is_in_the_structural_sources() {
        fn files(folder: &std::path::Path, into: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(folder).expect("the source folder reads") {
                let path = entry.expect("an entry reads").path();
                if path.is_dir() {
                    files(&path, into);
                } else if path.extension().is_some_and(|extension| extension == "rs") {
                    into.push(path);
                }
            }
        }
        let mut sources = Vec::new();
        files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut sources);
        let feeding: Vec<_> = sources
            .iter()
            .filter(|path| std::fs::read_to_string(path).expect("a source reads").contains("feed_structural"))
            .collect();
        // Every source but the FNV-1a feeds or composes the structural identity.
        assert!(feeding.len() >= STRUCTURAL_SOURCES.len() - 1, "the files that feed it: {feeding:?}");
        for path in feeding {
            let text = std::fs::read(path).expect("a source reads");
            assert!(STRUCTURAL_SOURCES.contains(&text.as_slice()), "{} is not a structural source", path.display());
        }
    }

    #[test]
    fn the_build_id_is_a_stamp_name_or_says_it_is_unstamped() {
        let end = BUILD_ID.iter().position(|byte| *byte == 0).expect("an id ends in a NUL");
        let text = std::str::from_utf8(&BUILD_ID[..end]).expect("the id is text");
        assert!(text == "dev" || text.bytes().all(|byte| byte.is_ascii_hexdigit() || byte == b'-'), "{text}");
        assert_ne!(text, "");
    }
}
