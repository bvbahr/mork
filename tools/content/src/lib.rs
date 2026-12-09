//! Compiles content from Jsonnet into the folders the server and the client read
//! (D-4YGMDV6C6WHJW46H). A set is a Jsonnet file whose fields are the files of one folder: a string
//! is written as it is, anything else as JSON. Every folder is validated through the core's types
//! before it is put in place, so a mistake is the build's error and never a peer's (`place`). A run
//! compiles every set and leaves its output root holding those sets alone (`compile_sets`), as a build
//! leaves its variant's folder holding that build's files alone; two runs into one root wait for each
//! other.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Component, Path};

use mork_core::announcement::MorkAnnouncement;
use mork_core::content::{
    ActorsContent, AssetsContent, ClientContent, Content, DeclineContent, DollsContent, ServerContent,
    StartFailureContent, UiContent, ViewContent, WorldContent,
};
use mork_tool_support::placing::{self, Partial};

/// Marks a folder as this tool's output, which is the only kind it replaces.
const MARKER: &str = ".mork-content";

/// The files of a compiled set, by their path in its folder.
pub type Files = BTreeMap<String, String>;

/// Evaluates the set at `set` into its files, with an import the set's own folder lacks looked for
/// in `folders` too, in order, as Jsonnet's library path: a set written elsewhere names the
/// repository's files without a path of the host's in its source. The evaluator prints its own
/// errors, with their place in the source.
pub fn compile(set: &Path, folders: &[&Path]) -> Result<Files, String> {
    let arena = rsjsonnet_lang::arena::Arena::new();
    let mut session = rsjsonnet_front::Session::new(&arena);
    for folder in folders {
        session.add_search_path(folder.to_path_buf());
    }
    let failed = || format!("{} does not evaluate", set.display());
    let thunk = session.load_real_file(set).ok_or_else(failed)?;
    let value = session.eval_value(&thunk).ok_or_else(failed)?;
    let json = session.manifest_json(&value, false).ok_or_else(failed)?;
    let fields: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&json).map_err(|error| format!("{} is not an object of files: {error}", set.display()))?;
    fields
        .into_iter()
        .map(|(name, value)| {
            let inside = Path::new(&name).components().all(|part| matches!(part, Component::Normal(_)));
            if !inside || name.is_empty() {
                return Err(format!("{}: {name:?} is not a file inside the folder", set.display()));
            }
            let text = match value {
                serde_json::Value::String(text) => text,
                value => serde_json::to_string_pretty(&value).map_err(|error| error.to_string())? + "\n",
            };
            Ok((name, text))
        })
        .collect()
}

/// Compiles every set in the folder `sets` into `out/<set>`, the set's file name without its
/// `.jsonnet`, and puts each in place once it is validated (`place`), and then removes every folder in
/// `out` this wrote for a set that is not in `sets` any more, so `out` holds the sets of `sets` and
/// nothing else of this tool's. A set that fails to compile or to validate fails the run and loses its
/// folder, so no folder answers for it. A folder in `out` without the marker is left as it is. An
/// import a set's own folder lacks is looked for in `folders`, as in `compile`. The run holds an
/// exclusive lock on `<out>.lock` throughout, so a second run into the same `out` waits for it
/// (`mork_tool_support::placing`). Answers how many sets it compiled.
pub fn compile_sets(sets: &Path, out: &Path, folders: &[&Path]) -> Result<usize, String> {
    let _lock = placing::lock(out).map_err(|error| error.to_string())?;
    // An entry that cannot be read fails the run, as in `prune`: skipped, it would prune its set.
    let failed = |error: std::io::Error| format!("{}: {error}", sets.display());
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(sets).map_err(failed)? {
        let path = entry.map_err(failed)?.path();
        if path.extension().is_some_and(|extension| extension == "jsonnet") {
            paths.push(path);
        }
    }
    paths.sort();
    let mut compiled = BTreeSet::new();
    for set in &paths {
        let name = set.file_stem().ok_or_else(|| format!("{} has no name", set.display()))?;
        // Its folder would be another set's half-made one (`place`).
        if Path::new(name).extension().is_some_and(|extension| extension == "partial") {
            return Err(format!("{}: a set's name does not end in .partial", set.display()));
        }
        let folder = out.join(name);
        if let Err(why) = compile(set, folders).and_then(|files| place(&files, &folder)) {
            return Err(match withdraw(&folder) {
                Ok(()) => why,
                Err(kept) => format!("{why}; and {kept}"),
            });
        }
        compiled.insert(name.to_os_string());
    }
    prune(out, &compiled)?;
    Ok(paths.len())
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
/// is there must be one this wrote. One that already holds exactly `files` is validated where it is and
/// kept, so its readers on an unchanged checkout are left alone; otherwise the set is made beside it,
/// in `<folder>.partial` with the marker, validated there and renamed in (`mork_tool_support::placing`),
/// so a set that fails validation is never put in place, and its error names `folder`. The caller is
/// the folder's one maker: `compile_sets` holds its root's lock.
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
            // A set's file names are `/`-separated (`compile`), whatever the host's separator.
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
/// run, the values that depend on one another agree, and its identities can be taken.
pub fn validate(folder: &Path) -> Result<(), String> {
    let text = |error: mork_core::content::ContentError| error.to_string();
    let server = ServerContent::load(folder).map_err(text)?;
    let client = ClientContent::load(folder).map_err(text)?;
    ViewContent::load(folder).map_err(text)?;
    DeclineContent::load(folder).map_err(text)?;
    StartFailureContent::load(folder).map_err(text)?;
    UiContent::load(folder).and_then(|ui| ui.script_source(folder)).map_err(text)?;
    let actors = ActorsContent::load(folder).map_err(text)?;
    DollsContent::load(folder).map_err(text)?.validate_against_actors(&actors)?;
    let assets = AssetsContent::load(folder).map_err(text)?;
    let in_folder = |why: String| format!("{}: {why}", folder.display());
    actors.validate_against_assets(&assets).map_err(in_folder)?;
    let world = WorldContent::load(folder).map_err(text)?;
    client.place_block(&world.blocks).map_err(in_folder)?;
    client.actor_kind(&actors).map_err(in_folder)?;
    actors.validate_against_tick(server.tick_hz).map_err(in_folder)?;
    let (kept, followed) = (&client.world, server.world);
    if kept.resident_chunks() > followed.max_subscriptions() || kept.columns() > followed.max_column_subscriptions() {
        return Err(format!(
            "{}: a client that keeps {} chunks and {} columns would be refused some of them by a server that lets \
             it follow {} and {}",
            folder.display(),
            kept.resident_chunks(),
            kept.columns(),
            followed.max_subscriptions(),
            followed.max_column_subscriptions()
        ));
    }
    MorkAnnouncement::of_this_build(folder).map_err(text)?;
    Ok(())
}
