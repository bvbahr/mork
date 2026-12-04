//! What a build and its content are called, so a server and a client can tell whether they agree.
//! The build id says which code runs. Content has two identities (D-2SMYAVH65PNJUJ37): the
//! structural one covers what a world's stored data or generation depends on, the full digest
//! covers every value. This is the one place that defines how either is made.

use crate::world::hash::{OFFSET_BASIS, fnv1a_step};

/// The longest build id: the field the announcement carries it in.
pub const MORK_BUILD_ID_BYTES: usize = 16;

/// The commit this core was built from, NUL-padded (`build.rs`). Whether a peer's differs is told
/// to the player and kept in diagnostics, never a reason to refuse: what a peer must share with
/// this build is already versioned and compared on its own (protocol, worldgen, content), and a
/// refusal on the commit would turn away every client after each unrelated change.
pub const BUILD_ID: [u8; MORK_BUILD_ID_BYTES] = padded(env!("MORK_BUILD_ID").as_bytes());

const fn padded(text: &[u8]) -> [u8; MORK_BUILD_ID_BYTES] {
    assert!(text.len() <= MORK_BUILD_ID_BYTES, "the build id outgrew its field");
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
    /// What stored data and generation depend on: saves and the content cache are keyed by it.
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
/// out of both, said to be of no concern to a peer).
pub trait Identified {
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
    fn the_build_id_is_a_commit_or_says_it_is_unknown() {
        let end = BUILD_ID.iter().position(|byte| *byte == 0).unwrap_or(MORK_BUILD_ID_BYTES);
        let text = std::str::from_utf8(&BUILD_ID[..end]).expect("the id is text");
        assert!(text == "unknown" || text.bytes().all(|byte| byte.is_ascii_hexdigit()), "{text}");
        assert_ne!(text, "");
    }
}
