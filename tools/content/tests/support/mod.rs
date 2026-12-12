//! Content made for a test as content is made for a run: an overlay of the test set stating only
//! what it changes (D-4YGMDV6C6WHJW46H), compiled and validated by the tool itself.

use std::path::{Path, PathBuf};

use mork_content::{Set, compile, evaluate_given, place};

/// TypeScript source laying `changes` over the test set.
fn overlay_source(changes: &str) -> String {
    format!(
        "import * as overlay from '../lib/overlay.ts';\n\
         import test from './test.content.ts';\n\
         export default overlay.change(test, {changes});\n"
    )
}

/// The test set with `changes` laid over it by the repository's overlay, compiled into the folder
/// `name` under `into` and validated. `changes` is TypeScript, in which `overlay` names the overlay
/// library, so that an addition says `overlay.added(…)`, and `test` the test set it changes.
#[allow(dead_code)]
pub fn overlaid(into: &Path, name: &str, changes: &str) -> Result<PathBuf, String> {
    let source = overlay_source(changes);
    let folder = into.join(name);
    place(&compile(Set::Given { name, source: &source })?, &folder)?;
    Ok(folder)
}

/// Compiles and validates a batch of overlays of the test set in one evaluator run, so a test with
/// many variants pays one Node start rather than one per variant.
#[allow(dead_code)]
pub fn overlaid_batch(into: &Path, cases: &[(&str, &str)]) -> Vec<Result<PathBuf, String>> {
    let sources: Vec<(&str, String)> = cases.iter().map(|(name, changes)| (*name, overlay_source(changes))).collect();
    let borrowed: Vec<(&str, &str)> = sources.iter().map(|(name, source)| (*name, source.as_str())).collect();
    let evaluated = evaluate_given(&borrowed).expect("evaluator succeeds as a whole");
    cases
        .iter()
        .zip(evaluated)
        .map(|((name, _), files)| {
            let folder = into.join(name);
            place(&files?, &folder)?;
            Ok(folder)
        })
        .collect()
}
