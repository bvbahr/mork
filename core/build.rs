//! Stamps the commit this build was made from into the core, as `MORK_BUILD_ID`.

use std::path::PathBuf;
use std::process::Command;

/// What a build made outside a git checkout is called: honest, and never mistaken for a commit.
const UNKNOWN: &str = "unknown";

/// Characters of the commit the stamp keeps; the announcement's field is sized for it.
const COMMIT_CHARS: &str = "--short=12";

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok().filter(|output| output.status.success())?;
    Some(String::from_utf8(output.stdout).ok()?.trim().to_owned())
}

fn main() {
    let commit = git(&["rev-parse", COMMIT_CHARS, "HEAD"]).unwrap_or_else(|| UNKNOWN.to_owned());
    println!("cargo::rustc-env=MORK_BUILD_ID={commit}");
    // A new commit leaves no file of the core changed, but moves the checkout's log of HEAD.
    println!("cargo::rerun-if-changed=build.rs");
    if let Some(log) = git(&["rev-parse", "--path-format=absolute", "--git-path", "logs/HEAD"]) {
        println!("cargo::rerun-if-changed={}", PathBuf::from(log).display());
    }
}
