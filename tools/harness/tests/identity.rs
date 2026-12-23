//! The identity as a script's caller reaches it: the harness run as a process, under an environment
//! the unit tests cannot set without `unsafe`.

#[allow(dead_code)] // The folder is used as its path, never by `path`.
#[path = "../../../test-support/src/scratch.rs"]
mod scratch;

use scratch::Scratch;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn git(repo: &Path, args: &[&str]) {
    let status = Command::new("git").arg("-C").arg(repo).args(args).status().expect("git runs");
    assert!(status.success(), "git {args:?}");
}

/// `harness stamp identity` in the checkout, with the environment's variables as given.
fn identity(repo: &Path, env: &[(&str, &Path)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_mork-harness"));
    command.args(["stamp", "identity"]).env("MORK_ROOT", repo);
    for (name, value) in env {
        command.env(name, value);
    }
    command.output().expect("the harness runs")
}

/// Run from a git hook, or under a caller's `GIT_INDEX_FILE`, the identity is still the checkout's
/// own: the same as without it, never one read from the index the caller names.
#[test]
fn the_identity_reads_the_checkouts_own_index_never_one_a_caller_names() {
    let work = Scratch::new("harness-index");
    let repo = work.join("repo");
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    fs::write(repo.join("file"), "one\n").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["-c", "user.name=test", "-c", "user.email=test@test", "commit", "-q", "-m", "first"]);

    let own = identity(&repo, &[]);
    assert!(own.status.success(), "{}", String::from_utf8_lossy(&own.stderr));
    // An index that does not exist, and one that tracks nothing, would each tell other changes.
    let empty = work.join("empty-index");
    git(&repo, &["read-tree", "--empty", "--index-output", empty.to_str().unwrap()]);
    for index in [work.join("no-index"), empty] {
        let named = identity(&repo, &[("GIT_INDEX_FILE", &index)]);
        assert!(named.status.success(), "{}", String::from_utf8_lossy(&named.stderr));
        assert_eq!(named.stdout, own.stdout, "the identity read the index at {}", index.display());
    }
}
