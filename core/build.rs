//! Stamps the checkout's identity into the core, as `MORK_BUILD_ID`. `scripts/stamp.sh` is the one
//! place that identity is worked out: the commit, marked by the tree of the files as they are when
//! they differ from it, so a build of uncommitted changes is never mistaken for its commit.

use std::path::Path;
use std::process::Command;

/// What a build made outside a git checkout is called: honest, and never mistaken for a commit.
const UNKNOWN: &str = "unknown";

fn identity() -> Option<String> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/stamp.sh");
    let output = Command::new(script).arg("name").output().ok().filter(|output| output.status.success())?;
    let name = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    (!name.is_empty()).then_some(name)
}

fn main() {
    println!("cargo::rustc-env=MORK_BUILD_ID={}", identity().unwrap_or_else(|| UNKNOWN.to_owned()));
    // Any file of the checkout may change the identity, and cargo cannot be told which. A path that
    // is never there makes cargo run this script on every build; the core is compiled again only
    // when what it prints differs, so a build of the same tree costs one run of the script.
    println!("cargo::rerun-if-changed=never-exists-so-that-every-build-asks");
}
