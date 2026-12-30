//! What a build and its content are called, so a server and a client can tell whether they agree.
//! The build id says which code runs. Content has two identities (D-2SMYAVH65PNJUJ37): the
//! structural one covers what a world's stored data or generation depends on, the full digest
//! covers every value. This is the one place that defines how either is made, from the one load of
//! the shared content (`content::SharedContent`).

use crate::content::{Identified, SharedContent, Structural};
use crate::world::hash::{OFFSET_BASIS, fnv1a_step, source_digest};

mod build_id;
pub use build_id::*;

/// How the structural identity is made: a digest of the source that says which content is
/// structural and how it is hashed, derived by the compiler as `protocol::PROTOCOL_DIGEST` is
/// (D-4Y4EBIKXBMFBDA77), so that nobody assigns it, no two branches can pick the same one, and a
/// build that hashes differently never claims the structural identity of one that hashed the old
/// way. Every byte of these files but carriage returns counts, comments too: a field is declared structural or
/// tunable where its content type is defined (D-2SMYAVH65PNJUJ37), so a content type's file goes in
/// whole, and a change to it that tunes nothing still moves the identity, which refuses rather than
/// misreads. So that it moves on a change of schema and seldom otherwise, these files hold only
/// schema, declaration and hashing; what is not (validation, helpers, loaders, tests) is in their
/// child modules, which are not sources.
const STRUCTURAL_SCHEMA_DIGEST: u64 = source_digest(&STRUCTURAL_SOURCES);

/// The source that defines the structural identity: this file, which hashes and composes it, the
/// FNV-1a it is built from, and each content type that is `Structural`, with the numbering that says
/// what a stored number means.
const STRUCTURAL_SOURCES: [&[u8]; 7] = [
    include_bytes!("identity.rs"),
    include_bytes!("world/hash.rs"),
    include_bytes!("content/actors.rs"),
    include_bytes!("content/blocks.rs"),
    include_bytes!("content/buildings.rs"),
    include_bytes!("content/items.rs"),
    include_bytes!("content/worldgen.rs"),
];

/// The two identities of one set of content, compared whole.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkContentIdentity {
    /// What stored data and generation depend on: saves are keyed by it, and a client's cache of a
    /// world's data is checked against it.
    pub structural: u64,
    /// Every value, structural and tunable: the handshake compares it, and the content cache is keyed
    /// by it, each server's content apart (`content::cache`). Either identity is a check between
    /// honest peers, not proof against a hostile one: a 64-bit FNV-1a fold (D-SVTMN53MHEW7BS6X).
    pub full: u64,
}

impl MorkContentIdentity {
    /// The identities of the content a world is made of. Every shared file is a field of `shared`,
    /// destructured without `..`, so one added to it does not compile until it is fed here.
    pub fn of(shared: &SharedContent) -> Self {
        // The payload is the files' text, which are identified by their values.
        let SharedContent { blocks, worldgen, actors, assets, dolls, time, items, buildings, payload: _ } = shared;
        let mut structural = IdentityHasher::new();
        structural.u64(STRUCTURAL_SCHEMA_DIGEST);
        blocks.feed_structural(&mut structural);
        worldgen.feed_structural(&mut structural);
        actors.feed_structural(&mut structural);
        items.feed_structural(&mut structural);
        buildings.feed_structural(&mut structural);
        // The full digest continues from the structural one, so it covers everything it does.
        let mut full = structural;
        blocks.feed_tunable(&mut full);
        worldgen.feed_tunable(&mut full);
        actors.feed_tunable(&mut full);
        assets.feed_tunable(&mut full);
        dolls.feed_tunable(&mut full);
        time.feed_tunable(&mut full);
        items.feed_tunable(&mut full);
        buildings.feed_tunable(&mut full);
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

#[cfg(test)]
mod tests;
