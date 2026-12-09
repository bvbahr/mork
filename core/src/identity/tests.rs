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
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut sources = Vec::new();
    files(&src, &mut sources);
    // This file names the feed it looks for, and feeds nothing.
    let this_file = src.join("identity").join("tests.rs");
    let feeding: Vec<_> = sources
        .iter()
        .filter(|path| **path != this_file)
        .filter(|path| std::fs::read_to_string(path).expect("a source reads").contains("feed_structural"))
        .collect();
    // Every source but the FNV-1a feeds or composes the structural identity.
    assert!(feeding.len() >= STRUCTURAL_SOURCES.len() - 1, "the files that feed it: {feeding:?}");
    for path in feeding {
        let text = std::fs::read(path).expect("a source reads");
        assert!(STRUCTURAL_SOURCES.contains(&text.as_slice()), "{} is not a structural source", path.display());
    }
}
