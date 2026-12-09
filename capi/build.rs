//! Takes the C API's digest into the core, as `MORK_API_DIGEST`. `scripts/header.sh` works it out,
//! the checksum of the header it generates, and stamps the header with it; `scripts/build.sh`
//! exports it for the library built beside that header, so the two always carry the same digest.
//! Plain cargo, clippy and test do not stamp: their digest is 0, which no header carries, so a C
//! client linked against such a library gets `MorkResult_DigestMismatch` from its first call.

/// The digest of a library that nobody stamped, which no stamped header carries.
const UNSTAMPED: &str = "0";

fn main() {
    println!("cargo::rerun-if-env-changed=MORK_API_DIGEST");
    let digest = std::env::var("MORK_API_DIGEST").ok().filter(|digest| !digest.is_empty());
    println!("cargo::rustc-env=MORK_API_DIGEST={}", digest.as_deref().unwrap_or(UNSTAMPED));
}
