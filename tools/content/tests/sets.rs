//! A run of the compiler leaves its output root holding the sets it compiled and nothing else of its
//! own, and never touches a folder it did not write. A set is in place only once validated, and two
//! runs at once leave every set whole.

use std::path::{Path, PathBuf};

use mork_content::{Files, compile, compile_sets};
use mork_test_support::Scratch;

/// A set that compiles and validates: the test set as it is.
const VALID: &str = "import 'sets/test.jsonnet'";

/// A scratch folder with `sets/` holding each of `sets`, `(name, source)`, and the path of `out/`.
fn sets_in(scratch: &Scratch, sets: &[(&str, &str)]) -> (PathBuf, PathBuf) {
    let (folder, out) = (scratch.path().join("sets"), scratch.path().join("out"));
    std::fs::create_dir_all(&folder).expect("the sets folder is made");
    for (name, source) in sets {
        write_set(&folder, name, source);
    }
    (folder, out)
}

fn write_set(sets: &Path, name: &str, source: &str) {
    std::fs::write(sets.join(format!("{name}.jsonnet")), source).expect("a set is written");
}

/// The files under `folder` by their `/`-separated path in it, its marker left out.
fn held(folder: &Path) -> Files {
    let mut files = Files::new();
    let mut open = vec![folder.to_path_buf()];
    while let Some(dir) = open.pop() {
        for entry in std::fs::read_dir(&dir).expect("the folder is there") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                open.push(path);
            } else {
                let inside = path.strip_prefix(folder).expect("inside");
                let parts: Vec<_> = inside.components().map(|part| part.as_os_str().to_string_lossy()).collect();
                let name = parts.join("/");
                files.insert(name, std::fs::read_to_string(&path).expect("a file reads"));
            }
        }
    }
    files.remove(".mork-content");
    files
}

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
    let (sets, out) = sets_in(&scratch, &[("kept", VALID), ("gone", VALID)]);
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

#[test]
fn a_set_that_fails_to_validate_or_to_compile_loses_its_folder_and_leaves_none_half_made() {
    let scratch = Scratch::new("content-sets-failed");
    let (sets, out) = sets_in(&scratch, &[("bad", VALID), ("good", VALID)]);
    assert_eq!(compile_sets(&sets, &out, &[&content()]), Ok(2));
    assert_eq!(folders(&out), ["bad", "good"]);

    // An object of files that compiles, but is no content a peer can run.
    write_set(&sets, "bad", "{ 'server.json': { tick_hz: 'fast' } }");
    let why = compile_sets(&sets, &out, &[&content()]).expect_err("a set that fails validation fails the run");
    let named = format!("{} is not put in place: ", out.join("bad").display());
    assert!(why.starts_with(&named), "the error names the set's folder: {why}");
    assert_eq!(folders(&out), ["good"], "no folder answers for the set, and none is half-made");

    write_set(&sets, "bad", VALID);
    assert_eq!(compile_sets(&sets, &out, &[&content()]), Ok(2));
    write_set(&sets, "bad", "{");
    assert!(compile_sets(&sets, &out, &[&content()]).is_err(), "a set that does not evaluate fails the run");
    assert_eq!(folders(&out), ["good"], "no folder answers for the set");
}

#[test]
fn a_half_made_folder_a_stopped_run_left_is_removed() {
    let scratch = Scratch::new("content-sets-leftover");
    let (sets, out) = sets_in(&scratch, &[("kept", VALID)]);
    for (leftover, files) in [("kept.partial", &[".mork-content", "stray"][..]), ("gone.partial", &[".mork-content"])] {
        std::fs::create_dir_all(out.join(leftover)).expect("a leftover folder is made");
        for file in files {
            std::fs::write(out.join(leftover).join(file), "").expect("its file is written");
        }
    }
    assert_eq!(compile_sets(&sets, &out, &[&content()]), Ok(1));
    assert_eq!(folders(&out), ["kept"], "the set's own leftover is remade and placed, a deleted set's pruned");
    let whole = compile(&sets.join("kept.jsonnet"), &[&content()]).expect("compiles");
    assert_eq!(held(&out.join("kept")), whole, "the set holds its files alone");
}

#[test]
fn a_set_named_as_a_half_made_folder_is_refused() {
    let scratch = Scratch::new("content-sets-partial-name");
    let (sets, out) = sets_in(&scratch, &[("x.partial", VALID)]);
    let why = compile_sets(&sets, &out, &[&content()]).expect_err("the set is refused");
    assert!(why.ends_with("a set's name does not end in .partial"), "{why}");
}

#[test]
fn two_runs_at_once_both_succeed_and_leave_every_set_whole() {
    let scratch = Scratch::new("content-sets-race");
    let names = ["one", "three", "two"];
    let (sets, out) = sets_in(&scratch, &names.map(|name| (name, VALID)));
    let runs: Vec<Result<usize, String>> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..8).map(|_| scope.spawn(|| compile_sets(&sets, &out, &[&content()]))).collect();
        runs.into_iter().map(|run| run.join().expect("joins")).collect()
    });
    assert!(runs.iter().all(|run| *run == Ok(3)), "every run succeeds: {runs:?}");
    assert_eq!(folders(&out), names, "every set, and nothing half-made");
    let whole = compile(&sets.join("one.jsonnet"), &[&content()]).expect("compiles");
    for name in names {
        assert_eq!(held(&out.join(name)), whole, "{name} holds its files whole");
    }
}

#[cfg(unix)]
#[test]
fn a_run_on_an_unchanged_set_keeps_its_folder_and_a_changed_one_replaces_it() {
    use std::os::unix::fs::MetadataExt;
    let folder_id = |folder: &Path| std::fs::metadata(folder).expect("the folder is there").ino();
    let scratch = Scratch::new("content-sets-kept");
    let (sets, out) = sets_in(&scratch, &[("kept", VALID)]);
    assert_eq!(compile_sets(&sets, &out, &[&content()]), Ok(1));
    let first = folder_id(&out.join("kept"));
    assert_eq!(compile_sets(&sets, &out, &[&content()]), Ok(1));
    assert_eq!(folder_id(&out.join("kept")), first, "the folder that holds the set's files is kept");

    write_set(&sets, "kept", "(import 'sets/test.jsonnet') + { 'note.txt': 'changed' }");
    assert_eq!(compile_sets(&sets, &out, &[&content()]), Ok(1));
    assert_ne!(folder_id(&out.join("kept")), first, "a changed set is a new folder");
    assert_eq!(std::fs::read_to_string(out.join("kept/note.txt")).expect("the change is in place"), "changed");
}
