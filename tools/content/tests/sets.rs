//! A run of the compiler leaves its output root holding the sets it compiled and nothing else of its
//! own, and never touches a folder it did not write. A set is in place only once validated, a failure
//! of the evaluator as a whole touches nothing, and two runs at once leave every set whole.

use std::path::Path;
use std::process::Command;

use mork_content::{Files, Set, Sets, compile, compile_private_sets, compile_sets, compile_sets_with_node};
use mork_test_support::Scratch;

/// A set that compiles and validates: the test set as it is.
const VALID: &str = "import test from './test.content.ts'; export default test;";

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
fn a_set_no_longer_in_the_sets_list_loses_its_folder_and_an_unmarked_folder_stays() {
    let scratch = Scratch::new("content-sets");
    let out = scratch.path().join("out");
    let unmarked = out.join("unmarked");
    std::fs::create_dir_all(&unmarked).expect("a folder the tool did not write is made");
    std::fs::write(unmarked.join("file"), "kept").expect("its file is written");

    assert_eq!(compile_sets(&Sets::Given(&[("kept", VALID), ("gone", VALID)]), &out), Ok(2));
    assert_eq!(folders(&out), ["gone", "kept", "unmarked"]);

    assert_eq!(compile_sets(&Sets::Given(&[("kept", VALID)]), &out), Ok(1));
    assert_eq!(folders(&out), ["kept", "unmarked"]);
    assert_eq!(std::fs::read_to_string(unmarked.join("file")).expect("its file is there"), "kept");
}

#[test]
fn a_set_whose_document_is_null_loses_its_folder_while_the_other_sets_are_placed() {
    let scratch = Scratch::new("content-sets-null");
    let out = scratch.path().join("out");
    assert_eq!(compile_sets(&Sets::Given(&[("first", VALID), ("null", VALID)]), &out), Ok(2));
    let first_before = held(&out.join("first"));

    let changed = "import test from './test.content.ts'; export default { ...test, 'note.txt': 'changed' };";
    let why = compile_sets(&Sets::Given(&[("first", changed), ("null", "export default null;")]), &out)
        .expect_err("a null document fails the run");
    assert!(
        why.contains("null is not an object of files"),
        "the set's own invalid document, not the evaluator's: {why}"
    );
    assert_eq!(folders(&out), ["first"], "the null set lost its folder");
    assert_ne!(held(&out.join("first")), first_before, "the set before it was placed");
}

#[test]
fn a_set_that_fails_to_validate_or_fails_in_its_worker_loses_its_folder_and_leaves_none_half_made() {
    let scratch = Scratch::new("content-sets-failed");
    let out = scratch.path().join("out");
    assert_eq!(compile_sets(&Sets::Given(&[("bad", VALID), ("good", VALID)]), &out), Ok(2));
    assert_eq!(folders(&out), ["bad", "good"]);

    // An object of files that compiles, but is no content a peer can run.
    let invalid_content = "export default { 'server.json': { tick_hz: 'fast' } };";
    let why = compile_sets(&Sets::Given(&[("bad", invalid_content), ("good", VALID)]), &out)
        .expect_err("a set that fails validation fails the run");
    let named = format!("{} is not put in place: ", out.join("bad").display());
    assert!(why.starts_with(&named), "the error names the set's folder: {why}");
    assert_eq!(folders(&out), ["good"], "no folder answers for the set, and none is half-made");

    // A set that throws in its Worker loses its folder, leaves later sets with their original
    // content, and skips pruning of stale folders.
    let valid_changed = "import test from './test.content.ts'; export default { ...test, 'note.txt': 'changed' };";
    assert_eq!(compile_sets(&Sets::Given(&[("bad", VALID), ("good", VALID), ("stale", VALID)]), &out), Ok(3));
    let good_before = held(&out.join("good"));
    let stale_before = held(&out.join("stale"));
    let throwing = "throw new Error('boom');";
    let why = compile_sets(&Sets::Given(&[("bad", throwing), ("good", valid_changed)]), &out)
        .expect_err("a set that throws in its Worker fails the run");
    assert!(why.starts_with("content/sets/bad.content.ts (given): "), "error attributed to the failing set: {why}");
    assert_eq!(folders(&out), ["good", "stale"], "failing set withdrawn, stale folder not pruned");
    assert_eq!(held(&out.join("good")), good_before, "later set keeps its original folder untouched");
    assert_eq!(held(&out.join("stale")), stale_before, "stale folder survives unchanged");

    // A set that times out in its Worker is handled the same way and attributed to the set.
    assert_eq!(compile_sets(&Sets::Given(&[("bad", VALID), ("good", VALID), ("stale", VALID)]), &out), Ok(3));
    let hanging = "while (true) {} export default {};";
    let why = compile_sets_with_node(
        &Sets::Given(&[("bad", hanging), ("good", valid_changed)]),
        &out,
        Path::new("node"),
        Some(150),
    )
    .expect_err("a timed-out Worker fails the run");
    assert!(
        why.starts_with("content/sets/bad.content.ts (given): evaluation timed out"),
        "timeout error attributed to the failing set: {why}"
    );
    assert_eq!(folders(&out), ["good", "stale"], "timed-out set withdrawn, stale folder not pruned");
    assert_eq!(held(&out.join("good")), good_before, "later set keeps its original folder untouched");
    assert_eq!(held(&out.join("stale")), stale_before, "stale folder survives unchanged");
}

#[test]
fn a_failure_of_the_evaluator_as_a_whole_places_withdraws_and_prunes_nothing() {
    let scratch = Scratch::new("content-sets-whole-failure");
    let out = scratch.path().join("out");
    assert_eq!(compile_sets(&Sets::Given(&[("kept", VALID), ("stale", VALID)]), &out), Ok(2));
    assert_eq!(folders(&out), ["kept", "stale"]);

    // Point the evaluator at a missing binary, with `stale` omitted and `added` new: nothing may be
    // placed, withdrawn or pruned.
    let missing = Path::new("/nonexistent/mork-node-missing");
    let why = compile_sets_with_node(&Sets::Given(&[("added", VALID), ("kept", VALID)]), &out, missing, None)
        .expect_err("missing node fails the run");
    assert!(why.contains("failed to start"), "{why}");
    assert_eq!(folders(&out), ["kept", "stale"], "whole failure leaves every existing folder untouched");
}

#[test]
fn a_half_made_folder_a_stopped_run_left_is_removed() {
    let scratch = Scratch::new("content-sets-leftover");
    let out = scratch.path().join("out");
    for (leftover, files) in [("kept.partial", &[".mork-content", "stray"][..]), ("gone.partial", &[".mork-content"])] {
        std::fs::create_dir_all(out.join(leftover)).expect("a leftover folder is made");
        for file in files {
            std::fs::write(out.join(leftover).join(file), "").expect("its file is written");
        }
    }
    assert_eq!(compile_sets(&Sets::Given(&[("kept", VALID)]), &out), Ok(1));
    assert_eq!(folders(&out), ["kept"], "the set's own leftover is remade and placed, a deleted set's pruned");
    let whole = compile(Set::Given { name: "kept", source: VALID }).expect("compiles");
    assert_eq!(held(&out.join("kept")), whole, "the set holds its files alone");
}

#[test]
fn a_set_named_as_a_half_made_folder_is_refused() {
    let scratch = Scratch::new("content-sets-partial-name");
    let out = scratch.path().join("out");
    let why = compile_sets(&Sets::Given(&[("x.partial", VALID)]), &out).expect_err("the set is refused");
    assert!(why.ends_with("a set's name does not end in .partial"), "{why}");
}

#[test]
fn two_runs_at_once_both_succeed_and_leave_every_set_whole() {
    let scratch = Scratch::new("content-sets-race");
    let out = scratch.path().join("out");
    let names = ["one", "three", "two"];
    let list: Vec<(&str, &str)> = names.iter().map(|name| (*name, VALID)).collect();
    let runs: Vec<Result<usize, String>> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..8).map(|_| scope.spawn(|| compile_sets(&Sets::Given(&list), &out))).collect();
        runs.into_iter().map(|run| run.join().expect("joins")).collect()
    });
    assert!(runs.iter().all(|run| *run == Ok(3)), "every run succeeds: {runs:?}");
    assert_eq!(folders(&out), names, "every set, and nothing half-made");
    let whole = compile(Set::Given { name: "one", source: VALID }).expect("compiles");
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
    let out = scratch.path().join("out");
    assert_eq!(compile_sets(&Sets::Given(&[("kept", VALID)]), &out), Ok(1));
    let first = folder_id(&out.join("kept"));
    assert_eq!(compile_sets(&Sets::Given(&[("kept", VALID)]), &out), Ok(1));
    assert_eq!(folder_id(&out.join("kept")), first, "the folder that holds the set's files is kept");

    let changed = "import test from './test.content.ts'; export default { ...test, 'note.txt': 'changed' };";
    assert_eq!(compile_sets(&Sets::Given(&[("kept", changed)]), &out), Ok(1));
    assert_ne!(folder_id(&out.join("kept")), first, "a changed set is a new folder");
    assert_eq!(std::fs::read_to_string(out.join("kept/note.txt")).expect("the change is in place"), "changed");
}

#[test]
fn compile_private_sets_handles_two_games_reused_names_empty_sets_partial_and_pruning() {
    let scratch = Scratch::new("content-sets-private");
    let alpha = scratch.path().join("alpha");
    let beta = scratch.path().join("beta");
    let out_alpha = scratch.path().join("out/alpha");
    let out_beta = scratch.path().join("out/beta");
    for dir in [alpha.join("sets"), alpha.join("packs"), alpha.join("notes"), beta.join("sets")] {
        std::fs::create_dir_all(&dir).expect("create game dir");
    }

    // Unstrippable throw-away TS outside `{packs,sets,lib}` must be ignored.
    std::fs::write(alpha.join("notes/scratch.ts"), "export enum Broken { X }\n").expect("write notes");

    // Valid private set reusing public entrypoint name `base`, plus a second set `extra`.
    let alpha_base = "\
import test from './test.content.ts';
import { change } from '../lib/overlay.ts';
export default change(test, { 'server.json': { idle_timeout_ms: 4200 } });
";
    let alpha_extra = "\
import test from './test.content.ts';
import { change } from '../lib/overlay.ts';
export default change(test, { 'server.json': { idle_timeout_ms: 4300 } });
";
    let beta_main = "\
import test from './test.content.ts';
import { change } from '../lib/overlay.ts';
export default change(test, { 'server.json': { idle_timeout_ms: 5100 } });
";
    std::fs::write(alpha.join("sets/base.content.ts"), alpha_base).expect("write alpha base");
    std::fs::write(alpha.join("sets/extra.content.ts"), alpha_extra).expect("write alpha extra");
    std::fs::write(beta.join("sets/main.content.ts"), beta_main).expect("write beta main");

    // An unmarked folder in out_alpha stays untouched across compiles and prunes.
    let unmarked = out_alpha.join("unmarked");
    std::fs::create_dir_all(&unmarked).expect("create unmarked");
    std::fs::write(unmarked.join("keep"), "kept").expect("write unmarked file");

    assert_eq!(compile_private_sets(&alpha, &out_alpha), Ok(2));
    assert_eq!(compile_private_sets(&beta, &out_beta), Ok(1));
    assert_eq!(folders(&out_alpha), ["base", "extra", "unmarked"]);
    assert_eq!(folders(&out_beta), ["main"]);

    let alpha_server: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out_alpha.join("base/server.json")).unwrap()).unwrap();
    let beta_server: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out_beta.join("main/server.json")).unwrap()).unwrap();
    assert_eq!(alpha_server["idle_timeout_ms"], 4200);
    assert_eq!(beta_server["idle_timeout_ms"], 5100);

    // Removing a private set prunes its compiled folder while keeping unmarked folders.
    std::fs::remove_file(alpha.join("sets/extra.content.ts")).expect("remove extra");
    assert_eq!(compile_private_sets(&alpha, &out_alpha), Ok(1));
    assert_eq!(folders(&out_alpha), ["base", "unmarked"]);

    // `.partial` set names are refused without removing existing compiled sets.
    std::fs::write(alpha.join("sets/bad.partial.content.ts"), alpha_base).expect("write partial set");
    let why = compile_private_sets(&alpha, &out_alpha).expect_err(".partial set refused");
    assert!(why.ends_with("a set's name does not end in .partial"), "{why}");
    std::fs::remove_file(alpha.join("sets/bad.partial.content.ts")).expect("remove partial set");

    // Empty `sets/` is refused without touching existing compiled output.
    std::fs::remove_file(alpha.join("sets/base.content.ts")).expect("remove last set");
    let why = compile_private_sets(&alpha, &out_alpha).expect_err("empty sets refused");
    assert!(why.contains("no content sets"), "{why}");
    assert_eq!(folders(&out_alpha), ["base", "unmarked"], "empty sets does not prune existing output");

    // Missing `sets/` directory is refused before creating output.
    let missing_game = scratch.path().join("gamma");
    let out_gamma = scratch.path().join("out/gamma");
    let why = compile_private_sets(&missing_game, &out_gamma).expect_err("missing game refused");
    assert!(why.contains("no private sets directory"), "{why}");
    assert!(!out_gamma.exists(), "missing game leaves no output dir");

    // CLI `--private <game-dir> <out>` compiles and reports the count; bad flags exit 2.
    let cli_out = scratch.path().join("out/beta-cli");
    let output = Command::new(env!("CARGO_BIN_EXE_mork-content"))
        .args(["--private", beta.to_str().unwrap(), cli_out.to_str().unwrap()])
        .output()
        .expect("run mork-content --private");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("compiled 1 content sets into"), "{stdout}");
    assert_eq!(folders(&cli_out), ["main"]);

    let bad = Command::new(env!("CARGO_BIN_EXE_mork-content"))
        .args(["--private", beta.to_str().unwrap()])
        .output()
        .expect("run bad usage");
    assert_eq!(bad.status.code(), Some(2));
}
