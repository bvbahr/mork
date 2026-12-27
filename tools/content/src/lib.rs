//! Compiles content from TypeScript into the folders the server and the client read
//! (D-AMIDXHPWYNKEHYTE, D-WCWESEXMPEBP7WGG). A set is a module whose default export is an object whose fields are the files of one folder: a string
//! is written as it is, anything else as JSON. Every folder is validated through the core's types
//! before it is put in place, so a mistake is the build's error and never a peer's (`place`). A run
//! compiles every set and leaves its output root holding those sets alone (`compile_sets`), as a
//! build leaves its variant's folder holding that build's files alone; two runs into one root wait
//! for each other.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use mork_core::content::validate_folder;
use mork_tool_support::placing::{self, Partial};

/// Marks a folder as this tool's output, which is the only kind it replaces.
const MARKER: &str = ".mork-content";

/// Suffix of a content set under `content/sets/`; any other `.ts` file there is a library.
const SUFFIX: &str = ".content.ts";

/// The files of a compiled set, by their path in its folder.
pub type Files = BTreeMap<String, String>;

/// One set to evaluate: either a named set in this checkout's `content/sets`, or a test's set given
/// as `(name, source)` and evaluated at its virtual location in `content/sets`.
#[derive(Clone, Copy)]
pub enum Set<'a> {
    /// A set in the checkout's `content/sets`, by its name without `.content.ts`.
    Checkout(&'a str),
    /// A test's set, evaluated at `content/sets/<name>.content.ts (given)`.
    Given { name: &'a str, source: &'a str },
}

/// The sets `compile_sets` compiles: either every set in this checkout's `content/sets`, or a list
/// of `(name, source)` pairs for tests.
#[derive(Clone, Copy)]
pub enum Sets<'a> {
    /// Every set in this checkout's `content/sets`.
    Checkout,
    /// Sets given by `(name, source)` for tests, evaluated at their virtual location in `content/sets`.
    Given(&'a [(&'a str, &'a str)]),
}

/// The repository root, located from this crate's manifest directory.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// One TypeScript set sent to `tools/content/evaluate.mjs` on stdin.
#[derive(serde::Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum EvalRequest<'a> {
    File { path: String },
    Given { name: &'a str, source: &'a str },
}

/// One JSON result line returned by `tools/content/evaluate.mjs` on stdout.
#[derive(serde::Deserialize)]
struct EvalLine {
    ok: bool,
    /// `None` when the field is absent; a present `null` is `Some(Value::Null)`, a set's own
    /// document, which `value_to_files` refuses.
    #[serde(default, deserialize_with = "present")]
    value: Option<serde_json::Value>,
    error: Option<String>,
}

/// Deserializes a field that is there, `null` included, as `Some`.
fn present<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<serde_json::Value>, D::Error> {
    <serde_json::Value as serde::Deserialize>::deserialize(deserializer).map(Some)
}

/// Evaluates one set into its files.
pub fn compile(set: Set<'_>) -> Result<Files, String> {
    let (name, request) = match set {
        Set::Checkout(name) => {
            let sets_dir = repo_root().join("content/sets");
            if !sets_dir.join(format!("{name}{SUFFIX}")).is_file() {
                return Err(format!("set {name} not found in {}", sets_dir.display()));
            }
            (name, EvalRequest::File { path: format!("content/sets/{name}{SUFFIX}") })
        }
        Set::Given { name, source } => (name, EvalRequest::Given { name, source }),
    };
    let mut results = evaluate(Evaluator::shipped(), &[(name, &request)])?;
    results.pop().ok_or_else(|| "evaluator returned no result".to_string())?
}

/// Evaluates a batch of test sets in a single evaluator run, returning each set's result in order.
/// A whole-evaluator failure returns `Err`.
#[cfg(feature = "test-hooks")]
#[doc(hidden)]
pub fn evaluate_given(sets: &[(&str, &str)]) -> Result<Vec<Result<Files, String>>, String> {
    let requests: Vec<EvalRequest<'_>> =
        sets.iter().map(|(name, source)| EvalRequest::Given { name, source }).collect();
    let named: Vec<(&str, &EvalRequest<'_>)> = sets.iter().map(|(name, _)| *name).zip(&requests).collect();
    evaluate(Evaluator::shipped(), &named)
}

/// Compiles every set in `sets` into `out/<set>`, puts each in place once it is validated (`place`),
/// and then removes every folder in `out` this wrote for a set that is not in `sets` any more, so
/// `out` holds the sets of `sets` and nothing else of this tool's. A failure of the evaluator as a
/// whole fails the run and places, withdraws and prunes nothing. A set that fails in its Worker or
/// fails validation fails the run and loses its folder, leaving later sets untouched and pruning
/// nothing. A folder in `out` without the marker is left as it is. The run holds an exclusive lock
/// on `<out>.lock` throughout (`mork_tool_support::placing`). Answers how many sets it compiled.
pub fn compile_sets(sets: &Sets<'_>, out: &Path) -> Result<usize, String> {
    compile_sets_inner(Evaluator::shipped(), Source::Public(*sets), out)
}

/// `compile_sets` for a tree of its own, where the measured view statement `content/measured/<view>.ts`
/// stands in for the shipped one, `content/local/view_distance.ts`, where content/local imports it (a set that
/// imports the shipped statement itself keeps it). A name with no
/// statement fails the run before anything is evaluated or placed.
pub fn compile_measured_sets(view: &str, sets: &Sets<'_>, out: &Path) -> Result<usize, String> {
    let statement = repo_root().join("content/measured").join(format!("{view}.ts"));
    let is_name =
        !view.is_empty() && view.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    if !is_name || !statement.is_file() {
        return Err(format!("no measured view {view}: content/measured/{view}.ts is not a statement"));
    }
    compile_sets_inner(Evaluator { view: Some(view), ..Evaluator::shipped() }, Source::Public(*sets), out)
}

/// Compiles every set in `<game_dir>/sets/*.content.ts` into `out/<set>`, validating each through
/// the core and pruning stale sets from `out`. Refuses a missing or empty `sets/` directory before
/// touching `out` so a misconfigured game folder never wipes prior compiled output.
pub fn compile_private_sets(game_dir: &Path, out: &Path) -> Result<usize, String> {
    let sets_dir = game_dir.join("sets");
    if !sets_dir.is_dir() {
        return Err(format!("no private sets directory at {}", sets_dir.display()));
    }
    let has_sets = read_set_files(&sets_dir, "sets")?;
    if has_sets.is_empty() {
        return Err(format!("no content sets (*{SUFFIX}) found in {}", sets_dir.display()));
    }
    compile_sets_inner(
        Evaluator { private_root: Some(game_dir), ..Evaluator::shipped() },
        Source::Private(game_dir),
        out,
    )
}

/// Internal seam for tests: `compile_sets` with a caller-chosen `node` binary and optional per-Worker
/// timeout in milliseconds.
#[cfg(feature = "test-hooks")]
#[doc(hidden)]
pub fn compile_sets_with_node(
    sets: &Sets<'_>,
    out: &Path,
    node: &Path,
    timeout_ms: Option<u64>,
) -> Result<usize, String> {
    compile_sets_inner(Evaluator { node, timeout_ms, view: None, private_root: None }, Source::Public(*sets), out)
}

/// Where `compile_sets_inner` reads its set list from.
#[derive(Clone, Copy)]
enum Source<'a> {
    Public(Sets<'a>),
    Private(&'a Path),
}

/// Collects every `*.content.ts` file directly inside `sets_dir`, keyed by its set name.
fn read_set_files(sets_dir: &Path, path_prefix: &str) -> Result<BTreeMap<String, EvalRequest<'static>>, String> {
    let failed = |error: std::io::Error| format!("{}: {error}", sets_dir.display());
    let mut requests = BTreeMap::new();
    for entry in std::fs::read_dir(sets_dir).map_err(failed)? {
        let path = entry.map_err(failed)?.path();
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Some(name) = file_name.strip_suffix(SUFFIX) {
            requests.insert(name.to_string(), EvalRequest::File { path: format!("{path_prefix}/{file_name}") });
        }
    }
    Ok(requests)
}

fn compile_sets_inner(evaluator: Evaluator<'_>, source: Source<'_>, out: &Path) -> Result<usize, String> {
    let _lock = placing::lock(out).map_err(|error| error.to_string())?;

    let mut requests: BTreeMap<String, EvalRequest<'_>> = BTreeMap::new();
    match source {
        Source::Public(Sets::Checkout) => {
            requests = read_set_files(&repo_root().join("content/sets"), "content/sets")?;
        }
        Source::Private(game_dir) => {
            let sets_dir = game_dir.join("sets");
            requests = read_set_files(&sets_dir, "sets")?;
            if requests.is_empty() {
                return Err(format!("no content sets (*{SUFFIX}) found in {}", sets_dir.display()));
            }
        }
        Source::Public(Sets::Given(list)) => {
            for (name, source) in list {
                if requests.insert((*name).to_string(), EvalRequest::Given { name, source }).is_some() {
                    return Err(format!("duplicate set name {name}"));
                }
            }
        }
    }

    for name in requests.keys() {
        // Its folder would be another set's half-made one (`place`).
        if Path::new(name).extension().is_some_and(|extension| extension == "partial") {
            return Err(format!("{name}: a set's name does not end in .partial"));
        }
    }

    // Evaluate every set up front in one evaluator run. A failure of the evaluator as a whole fails
    // the run before touching any folder.
    let named: Vec<(&str, &EvalRequest<'_>)> =
        requests.iter().map(|(name, request)| (name.as_str(), request)).collect();
    let outcomes = evaluate(evaluator, &named)?;

    let mut compiled = BTreeSet::new();
    for ((name, _), outcome) in named.iter().zip(outcomes) {
        let folder = out.join(name);
        if let Err(why) = outcome.and_then(|files| place(&files, &folder)) {
            return Err(match withdraw(&folder) {
                Ok(()) => why,
                Err(kept) => format!("{why}; and {kept}"),
            });
        }
        compiled.insert(OsString::from(name));
    }
    prune(out, &compiled)?;
    Ok(named.len())
}

/// How one `evaluate.mjs` run is made: with which `node`, under what per-Worker timeout, whether a
/// measured view statement stands in for the shipped one, and whether a private game folder is active.
#[derive(Clone, Copy)]
struct Evaluator<'a> {
    node: &'a Path,
    timeout_ms: Option<u64>,
    view: Option<&'a str>,
    private_root: Option<&'a Path>,
}

impl Evaluator<'static> {
    /// The shipped tree's: the real `node`, the evaluator's own timeout, the shipped view statement.
    fn shipped() -> Self {
        Self { node: Path::new("node"), timeout_ms: None, view: None, private_root: None }
    }
}

/// Evaluates a batch of sets in one `evaluate.mjs` run, converting each succeeding document into its
/// `Files` map. Returns `Err` only on a whole-evaluator failure; each set's own error is an inner `Err`.
fn evaluate(evaluator: Evaluator<'_>, sets: &[(&str, &EvalRequest<'_>)]) -> Result<Vec<Result<Files, String>>, String> {
    if sets.is_empty() {
        return Ok(Vec::new());
    }
    let requests: Vec<&EvalRequest<'_>> = sets.iter().map(|(_, request)| *request).collect();
    let outcomes = run_evaluator(evaluator, &requests)?;
    Ok(sets
        .iter()
        .zip(outcomes)
        .map(|((name, _), outcome)| outcome.and_then(|value| value_to_files(name, value)))
        .collect())
}

/// Runs `tools/content/evaluate.mjs` with `requests` on stdin and parses one result line per set.
/// Returns `Err` only on a failure of the evaluator as a whole, always attaching any stderr from
/// Node; a per-set error is an inner `Err`.
fn run_evaluator(
    Evaluator { node, timeout_ms, view, private_root }: Evaluator<'_>,
    requests: &[&EvalRequest<'_>],
) -> Result<Vec<Result<serde_json::Value, String>>, String> {
    let repo = repo_root();
    let script = repo.join("tools/content/evaluate.mjs");
    let mut cmd = Command::new(node);
    cmd.arg("--disallow-code-generation-from-strings")
        .arg("--disable-warning=ExperimentalWarning")
        .arg(&script)
        .arg(&repo);
    if let Some(ms) = timeout_ms {
        cmd.arg("--timeout-ms").arg(ms.to_string());
    }
    if let Some(view) = view {
        cmd.arg("--view").arg(view);
    }
    if let Some(private_root) = private_root {
        cmd.arg("--private-root").arg(private_root);
    }
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|error| format!("failed to start {}: {error}", node.display()))?;
    let payload = serde_json::to_string(requests).map_err(|error| format!("failed to encode requests: {error}"))?;
    let write_err = child.stdin.take().and_then(|mut stdin| stdin.write_all(payload.as_bytes()).err());

    let output = child.wait_with_output().map_err(|error| format!("failed waiting for evaluator: {error}"))?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    let with_stderr = |message: String| -> String {
        let detail = stderr.trim();
        if detail.is_empty() { message } else { format!("{message}: {detail}") }
    };

    if !output.status.success() {
        return Err(with_stderr(format!("content evaluator failed ({})", output.status)));
    }
    if let Some(error) = write_err {
        return Err(with_stderr(format!("failed to write to evaluator stdin: {error}")));
    }

    let stdout = String::from_utf8(output.stdout)
        .map_err(|error| with_stderr(format!("content evaluator stdout was not valid UTF-8: {error}")))?;
    let lines: Vec<&str> = stdout.lines().collect();
    if lines.len() != requests.len() {
        return Err(with_stderr(format!(
            "content evaluator returned {} lines for {} sets",
            lines.len(),
            requests.len(),
        )));
    }

    let mut results = Vec::with_capacity(lines.len());
    for (index, line) in lines.into_iter().enumerate() {
        let parsed: EvalLine = serde_json::from_str(line)
            .map_err(|error| with_stderr(format!("content evaluator line {index} was not valid JSON: {error}")))?;
        if parsed.ok {
            let value =
                parsed.value.ok_or_else(|| with_stderr(format!("content evaluator line {index} missing `value`")))?;
            results.push(Ok(value));
        } else {
            let error = parsed
                .error
                .ok_or_else(|| with_stderr(format!("content evaluator line {index} missing string `error`")))?;
            results.push(Err(error));
        }
    }
    Ok(results)
}

/// Converts a set's evaluated JSON object into its `Files` map.
fn value_to_files(name: &str, value: serde_json::Value) -> Result<Files, String> {
    let serde_json::Value::Object(fields) = value else {
        return Err(format!("{name} is not an object of files"));
    };
    fields
        .into_iter()
        .map(|(file_name, value)| {
            let inside = Path::new(&file_name).components().all(|part| matches!(part, Component::Normal(_)));
            if !inside || file_name.is_empty() {
                return Err(format!("{name}: {file_name:?} is not a file inside the folder"));
            }
            let text = match value {
                serde_json::Value::String(text) => text,
                value => serde_json::to_string_pretty(&value).map_err(|error| error.to_string())? + "\n",
            };
            Ok((file_name, text))
        })
        .collect()
}

/// Removes `folder` when it is one this wrote, so a set that failed leaves none to answer for it.
fn withdraw(folder: &Path) -> Result<(), String> {
    if folder.join(MARKER).is_file() {
        std::fs::remove_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    }
    Ok(())
}

/// Removes every folder in `out` carrying the marker whose name is not in `compiled`. A set's
/// half-made folder lies in `out` too and carries the marker (`place`), so one a stopped run left is
/// removed here; one it left before writing the marker stays until its set's next run remakes it.
fn prune(out: &Path, compiled: &BTreeSet<OsString>) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("{}: {error}", out.display());
    let listed = match std::fs::read_dir(out) {
        Ok(listed) => listed,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(failed(error)),
    };
    for entry in listed {
        let entry = entry.map_err(failed)?;
        if !compiled.contains(&entry.file_name()) {
            withdraw(&entry.path())?;
        }
    }
    Ok(())
}

/// Makes `folder` hold `files` and nothing else, once they are validated (`validate`). A folder that
/// is there must be one this wrote. One that already holds exactly `files` is validated where it is
/// and kept, so its readers on an unchanged checkout are left alone; otherwise the set is made
/// beside it, in `<folder>.partial` with the marker, validated there and renamed in
/// (`mork_tool_support::placing`), so a set that fails validation is never put in place, and its
/// error names `folder`. The caller is the folder's one maker: `compile_sets` holds its root's lock.
pub fn place(files: &Files, folder: &Path) -> Result<(), String> {
    if folder.exists() && !folder.join(MARKER).is_file() {
        return Err(format!("{} is not compiled content, so it is left as it is", folder.display()));
    }
    if holds(folder, files) {
        return validate(folder);
    }
    let partial = Partial::new(folder).map_err(|error| error.to_string())?;
    write(files, partial.path())?;
    validate(partial.path()).map_err(|why| format!("{} is not put in place: {why}", folder.display()))?;
    partial.place().map_err(|error| error.to_string())
}

/// Whether `folder` holds the marker and `files`, each as it is, and no other file.
fn holds(folder: &Path, files: &Files) -> bool {
    let mut held = Files::new();
    let mut open = vec![folder.to_path_buf()];
    while let Some(dir) = open.pop() {
        let Ok(listed) = std::fs::read_dir(&dir) else { return false };
        for entry in listed {
            let Ok(path) = entry.map(|entry| entry.path()) else { return false };
            if path.is_dir() {
                open.push(path);
                continue;
            }
            let (Ok(name), Ok(text)) = (path.strip_prefix(folder), std::fs::read_to_string(&path)) else {
                return false;
            };
            // A set's file names are `/`-separated (`value_to_files`), whatever the host's separator.
            let name = name.components().map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
            held.insert(name, text);
        }
    }
    held.remove(MARKER).is_some_and(|marker| marker.is_empty()) && held == *files
}

/// Writes `files` and the marker into the empty `folder`.
fn write(files: &Files, folder: &Path) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("{}: {error}", folder.display());
    std::fs::write(folder.join(MARKER), "").map_err(failed)?;
    for (name, text) in files {
        let path = folder.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(failed)?;
        }
        std::fs::write(&path, text).map_err(failed)?;
    }
    Ok(())
}

/// Whether `folder` is content both peers can run: every file loads and holds values the code can
/// run, and the values that depend on one another agree, judged by the core's own loads
/// (`mork_core::content::validate_folder`).
pub fn validate(folder: &Path) -> Result<(), String> {
    validate_folder(folder).map_err(|error| error.to_string())
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use mork_test_support::Scratch;

    use super::*;

    fn fake_node(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("write script");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        path
    }

    #[test]
    fn a_failed_stdin_write_keeps_stderr() {
        let scratch = Scratch::new("content-eval-early-exit");
        // Exits successfully without reading, so the failed write is the only failure to report.
        let node = fake_node(scratch.path(), "early.sh", "echo 'early-exit-diagnostic' >&2; exit 0");
        // Larger than a pipe buffer so stdin.write_all hits EPIPE once the child has exited.
        let large = " ".repeat(512 * 1024);
        let req = EvalRequest::Given { name: "big", source: &large };
        let err = run_evaluator(Evaluator { node: &node, ..Evaluator::shipped() }, &[&req])
            .expect_err("a failed write fails");
        assert!(err.contains("failed to write to evaluator stdin"), "{err}");
        assert!(err.contains("early-exit-diagnostic"), "stderr lost on a failed write: {err}");
    }

    #[test]
    fn invalid_protocol_line_keeps_stderr() {
        let scratch = Scratch::new("content-eval-bad-json");
        let node = fake_node(
            scratch.path(),
            "badjson.sh",
            "cat > /dev/null; echo 'protocol-stderr-diagnostic' >&2; echo 'not-json'",
        );
        let req = EvalRequest::Given { name: "one", source: "export default {};" };
        let err =
            run_evaluator(Evaluator { node: &node, ..Evaluator::shipped() }, &[&req]).expect_err("invalid JSON fails");
        assert!(err.contains("was not valid JSON"), "{err}");
        assert!(err.contains("protocol-stderr-diagnostic"), "stderr lost on invalid JSON line: {err}");
    }
}
