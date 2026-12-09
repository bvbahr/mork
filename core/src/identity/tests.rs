use std::path::{Path, PathBuf};

use mork_test_support::sources::{is_test_file, rust_files, without_test_items};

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
    // Whether a block stops light, fed as structural; the blocks' tests are in a file of their own.
    let opaque = "into.u32(u32::from(*opaque));";
    assert!(blocks.contains(opaque), "the blocks' structural feed");
    let changed = blocks.replacen(opaque, "", 1);
    texts[4] = changed.as_bytes();
    assert_ne!(source_digest(&texts), STRUCTURAL_SCHEMA_DIGEST);

    let crlf = blocks.replace('\n', "\r\n");
    texts[4] = crlf.as_bytes();
    assert_eq!(source_digest(&texts), STRUCTURAL_SCHEMA_DIGEST);
}

/// The core's sources, each with its text, but this file, which names what the tests look for.
fn core_sources() -> Vec<(PathBuf, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let this_file = src.join("identity").join("tests.rs");
    rust_files(&src)
        .into_iter()
        .filter(|path| *path != this_file)
        .map(|path| {
            let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            (path, text)
        })
        .collect()
}

/// The types `impl <name> for` is written for in `text`, outside its tests, which may quote it.
fn implementing(text: &str, name: &str) -> Vec<String> {
    let mark = format!("impl {name} for ");
    let code = without_test_items(text);
    code.match_indices(&mark)
        .map(|(at, _)| {
            let rest = &code[at + mark.len()..];
            rest.split(|char: char| !char.is_alphanumeric() && char != '_').next().expect("a type's name").to_owned()
        })
        .collect()
}

/// A structural feed in a file the sources do not list would feed the structural identity from
/// source its digest does not cover.
#[test]
fn every_structural_feed_is_in_the_structural_sources() {
    let feeding: Vec<_> =
        core_sources().into_iter().filter(|(_, text)| !implementing(text, "Structural").is_empty()).collect();
    // Every source but this one, which composes the identity, and the FNV-1a holds a structural feed.
    assert_eq!(feeding.len(), STRUCTURAL_SOURCES.len() - 2, "the files that feed it");
    for (path, text) in feeding {
        assert!(STRUCTURAL_SOURCES.contains(&text.as_bytes()), "{} is not a structural source", path.display());
    }
}

/// The compiler holds that every field of `SharedContent` is fed and every file has its kind; what it
/// cannot hold is that a shared or local file is read at all, which being a field of a load does.
#[test]
fn every_shared_file_is_a_field_of_the_one_load_and_every_local_one_of_a_peers_load() {
    let sources = core_sources();
    let text_of = |file: &str| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/content").join(file);
        sources.iter().find(|(source, _)| *source == path).map(|(_, text)| text.as_str()).expect("a source")
    };
    let (shared, local) = (text_of("shared.rs"), text_of("local.rs"));
    let (mut identified, mut locals) = (0, 0);
    for (path, text) in &sources {
        for kind in implementing(text, "Identified") {
            assert!(shared.contains(&format!(": {kind},")), "{kind} ({}) is no field of SharedContent", path.display());
            identified += 1;
        }
        for kind in implementing(text, "Local") {
            assert!(local.contains(&format!(": {kind},")), "{kind} ({}) is no field of a peer's load", path.display());
            locals += 1;
        }
    }
    assert_eq!((identified, locals), (5, 6), "the shared and the local files");
}

/// `Content::parse` is public, so that a shared file is parsed only by the one load is held here:
/// outside it, no code but tests parses one.
#[test]
fn no_code_but_the_one_load_parses_a_shared_file() {
    let shared_types: Vec<String> =
        core_sources().iter().flat_map(|(_, text)| implementing(text, "Identified")).collect();
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let the_one_load = workspace.join("core/src/content/shared.rs");
    for path in rust_files(&workspace) {
        let relative = path.strip_prefix(&workspace).expect("inside the workspace");
        if path == the_one_load || is_test_file(relative) {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let code = without_test_items(&text);
        for kind in &shared_types {
            assert!(!code.contains(&format!("{kind}::parse(")), "{} parses {kind}", relative.display());
        }
    }
}
