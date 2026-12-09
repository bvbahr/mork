//! A run of the compiler leaves its output root holding the sets it compiled and nothing else of its
//! own, and never touches a folder it did not write.

use std::path::{Path, PathBuf};

use mork_content::compile_sets;
use mork_test_support::Scratch;

/// The repository's `content` folder, which the sets import the test set from as their library path.
fn content() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

/// The names of the folders in `out`, sorted.
fn folders(out: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(out)
        .expect("the output root is there")
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_set_no_longer_in_the_sets_folder_loses_its_folder_and_an_unmarked_folder_stays() {
    let scratch = Scratch::new("content-sets");
    let (sets, out) = (scratch.path().join("sets"), scratch.path().join("out"));
    std::fs::create_dir_all(&sets).expect("the sets folder is made");
    for name in ["kept", "gone"] {
        std::fs::write(sets.join(format!("{name}.jsonnet")), "import 'sets/test.jsonnet'").expect("a set is written");
    }
    let unmarked = out.join("unmarked");
    std::fs::create_dir_all(&unmarked).expect("a folder the tool did not write is made");
    std::fs::write(unmarked.join("file"), "kept").expect("its file is written");

    assert_eq!(compile_sets(&sets, &out, &[&content()]), Ok(2));
    assert_eq!(folders(&out), ["gone", "kept", "unmarked"]);

    std::fs::remove_file(sets.join("gone.jsonnet")).expect("a set is deleted");
    assert_eq!(compile_sets(&sets, &out, &[&content()]), Ok(1));
    assert_eq!(folders(&out), ["kept", "unmarked"]);
    assert_eq!(std::fs::read_to_string(unmarked.join("file")).expect("its file is there"), "kept");
}
