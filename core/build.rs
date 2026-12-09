//! Takes the build's identity into the core, as `MORK_BUILD_ID`. The build scripts work it out
//! (the name in `harness stamp identity`, tools/harness: the commit, marked by the tree of the files as they
//! are when they differ from it) and export it, so that the identity of a stamped build is never
//! mistaken for its commit. Plain cargo, clippy and test do not ask: any edit would change the
//! identity and compile the core, and everything above it, again.

/// What a build that nobody stamped is called: honest, and never mistaken for a commit.
const UNSTAMPED: &str = "dev";

fn main() {
    println!("cargo::rerun-if-env-changed=MORK_BUILD_ID");
    let id = std::env::var("MORK_BUILD_ID").ok().filter(|id| !id.is_empty());
    println!("cargo::rustc-env=MORK_BUILD_ID={}", id.as_deref().unwrap_or(UNSTAMPED));
}
