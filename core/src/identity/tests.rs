use std::path::Path;

use mork_test_support::sources::{agree, rust_files};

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
    let at = texts.iter().position(|text| *text == include_bytes!("../content/blocks.rs")).expect("blocks are listed");
    let blocks = std::str::from_utf8(texts[at]).expect("the source is text");
    // Whether a block stops light, fed as structural; the blocks' tests are in a file of their own.
    let opaque = "into.u32(u32::from(*opaque));";
    assert!(blocks.contains(opaque), "the blocks' structural feed");
    let changed = blocks.replacen(opaque, "", 1);
    texts[at] = changed.as_bytes();
    assert_ne!(source_digest(&texts), STRUCTURAL_SCHEMA_DIGEST);

    let crlf = blocks.replace('\n', "\r\n");
    texts[at] = crlf.as_bytes();
    assert_eq!(source_digest(&texts), STRUCTURAL_SCHEMA_DIGEST);
}

/// Asset packs are tuning (D-2SMYAVH65PNJUJ37): `assets.json`'s type is `Identified` and not `Structural`, so
/// its source is no structural source, and an edit to its schema refuses no save.
#[test]
fn an_edit_to_the_assets_schema_moves_no_structural_schema_digest() {
    let assets: &[u8] = include_bytes!("../content/assets.rs");
    assert!(!STRUCTURAL_SOURCES.contains(&assets), "assets.rs is no structural source");
}

/// The structural identity is fed from no source its digest does not cover: the sources are this
/// file, which composes it, the FNV-1a it is built from, and every file with a structural feed.
/// (Which content is shared and read by the one load the compiler holds: `content::Content`.)
#[test]
fn the_structural_sources_are_this_file_the_hash_and_every_structural_feed() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let sources = rust_files(&src);
    assert_eq!(agree(&STRUCTURAL_SOURCES, &sources, &["identity.rs", "world/hash.rs"], &["Structural"]), Ok(()));
}
