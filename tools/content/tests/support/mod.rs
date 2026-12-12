//! Content made for a test as content is made for a run: an overlay of the test set stating only
//! what it changes (D-4YGMDV6C6WHJW46H), compiled and validated by the tool itself.

use std::path::{Path, PathBuf};

use mork_content::{Set, compile, place};

/// The test set with `changes` laid over it by the repository's overlay, compiled into the folder
/// `name` under `into` and validated. `changes` is TypeScript, in which `overlay` names the overlay
/// library, so that an addition says `overlay.added(…)`, and `test` the test set it changes.
pub fn overlaid(into: &Path, name: &str, changes: &str) -> Result<PathBuf, String> {
    let source = format!(
        "import * as overlay from '../lib/overlay.ts';\n\
         import test from './test.content.ts';\n\
         export default overlay.change(test, {changes});\n"
    );
    let folder = into.join(name);
    place(&compile(Set::Given { name, source: &source })?, &folder)?;
    Ok(folder)
}
