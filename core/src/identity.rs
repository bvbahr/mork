//! What a build and its content are called, so a server and a client can tell whether they agree.
//! The build id says which code runs. Content has two identities (D-2SMYAVH65PNJUJ37): the
//! structural one covers what a world's stored data or generation depends on, the full digest
//! covers every value. This is the one place that defines how either is made.

use crate::content::{Content, PeerShared};
use crate::world::hash::{OFFSET_BASIS, fnv1a_step};

/// The field the announcement carries the build id in: its text and at least one NUL, so that a
/// field is never text without an end. A stamp name is 10 characters of commit, a dash and 8 of the
/// tree when the files differ from it.
pub const MORK_BUILD_ID_BYTES: usize = 20;

/// Raise with every change to what `feed_structural` feeds or how it is hashed, so that a build
/// that hashes differently never claims the structural identity of one that hashed the old way.
pub const STRUCTURAL_SCHEMA: u32 = 5;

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

    #[test]
    fn the_build_id_is_a_stamp_name_or_says_it_is_unstamped() {
        let end = BUILD_ID.iter().position(|byte| *byte == 0).expect("an id ends in a NUL");
        let text = std::str::from_utf8(&BUILD_ID[..end]).expect("the id is text");
        assert!(text == "dev" || text.bytes().all(|byte| byte.is_ascii_hexdigit() || byte == b'-'), "{text}");
        assert_ne!(text, "");
    }
}
