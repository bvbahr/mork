//! The workspace's Rust sources, read by the tests that hold a rule the compiler cannot: which file
//! defines what, and who calls what.

use std::path::{Path, PathBuf};

/// The folders a source walk never enters: build output, the repository's own records and other
/// checkouts nested in this one.
const NOT_SOURCES: [&str; 4] = ["target", ".git", ".claude", ".work"];

/// Every `.rs` file under `folder`, in no order.
pub fn rust_files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut open = vec![folder.to_path_buf()];
    while let Some(dir) = open.pop() {
        for entry in std::fs::read_dir(&dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display())) {
            let path = entry.expect("an entry reads").path();
            if path.is_dir() {
                if !path.file_name().is_some_and(|name| NOT_SOURCES.iter().any(|skipped| name == *skipped)) {
                    open.push(path);
                }
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }
    found
}

/// Whether `path` is test code as a whole: a file named `tests.rs`, or one in a folder named `tests`.
pub fn is_test_file(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == "tests.rs") || path.components().any(|part| part.as_os_str() == "tests")
}

/// `text` without the items marked `#[cfg(test)]`: an item ends at its `;` or with the braces it
/// opens closed, so a brace in a string or a comment inside one can cut it wrong.
pub fn without_test_items(text: &str) -> String {
    const MARK: &str = "#[cfg(test)]";
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(MARK) {
        kept.push_str(&rest[..at]);
        let item = &rest[at + MARK.len()..];
        let end = match (item.find(';'), item.find('{')) {
            (Some(semicolon), Some(brace)) if semicolon < brace => semicolon + 1,
            (Some(semicolon), None) => semicolon + 1,
            (_, Some(brace)) => {
                let mut depth = 0_usize;
                let closed = item[brace..].char_indices().find(|&(_, char)| {
                    match char {
                        '{' => depth += 1,
                        '}' => depth -= 1,
                        _ => {}
                    }
                    depth == 0
                });
                brace + closed.map_or(item.len() - brace, |(at, _)| at + 1)
            }
            (None, None) => item.len(),
        };
        rest = &item[end..];
    }
    kept.push_str(rest);
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_marked_for_tests_is_left_out_whole() {
        let text = "a\n#[cfg(test)]\nmod tests;\nb\n#[cfg(test)]\nmod inline { fn f() { g() } }\nc";
        assert_eq!(without_test_items(text), "a\n\nb\n\nc");
        assert!(is_test_file(Path::new("core/tests/doll.rs")) && is_test_file(Path::new("core/src/x/tests.rs")));
        assert!(!is_test_file(Path::new("core/src/content/shared.rs")));
    }
}
