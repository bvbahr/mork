//! Content made for a test as content is made for a run: an overlay of the test set stating only
//! what it changes (D-4YGMDV6C6WHJW46H), compiled and validated by the tool itself.

use std::path::{Path, PathBuf};

use mork_content::{compile_searching, validate, write};

/// The repository's `content` folder, which a test's set imports from as its library path, so that
/// no path of the host's is written into Jsonnet source.
fn content() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

/// The test set with `changes` laid over it by the repository's overlay, compiled into the folder
/// `name` under `into` and validated. `changes` is Jsonnet, in which `overlay` names the overlay
/// library, so that an addition says `overlay.new(…)`, and `test` the test set it changes.
pub fn overlaid(into: &Path, name: &str, changes: &str) -> Result<PathBuf, String> {
    let set = into.join(format!("{name}.jsonnet"));
    let source = format!(
        "local overlay = import 'lib/overlay.libsonnet';\nlocal test = import 'sets/test.jsonnet';\n\
         overlay.change(test, {changes})"
    );
    std::fs::write(&set, source).map_err(|error| error.to_string())?;
    let folder = into.join(name);
    write(&compile_searching(&set, &[&content()])?, &folder)?;
    validate(&folder)?;
    Ok(folder)
}
