//! Compiles content from Jsonnet into the folders the server and the client read
//! (D-4YGMDV6C6WHJW46H). A set is a Jsonnet file whose fields are the files of one folder: a string
//! is written as it is, anything else as JSON. Every folder is validated through the core's types
//! before anything reads it, so a mistake is the build's error and never a peer's.

use std::collections::BTreeMap;
use std::path::{Component, Path};

use mork_core::announcement::MorkAnnouncement;
use mork_core::content::{
    ActorsContent, AssetsContent, ClientContent, Content, DeclineContent, DollsContent, ServerContent,
    StartFailureContent, UiContent, ViewContent, WorldContent,
};

/// Marks a folder as this tool's output, which is the only kind it replaces.
const MARKER: &str = ".mork-content";

/// The files of a compiled set, by their path in its folder.
pub type Files = BTreeMap<String, String>;

/// Evaluates the set at `set` into its files. The evaluator prints its own errors, with their place
/// in the source.
pub fn compile(set: &Path) -> Result<Files, String> {
    compile_searching(set, &[])
}

/// `compile`, with an import the set's own folder lacks looked for in `folders` too, in order, as
/// Jsonnet's library path: a set written elsewhere names the repository's files without a path of
/// the host's in its source.
pub fn compile_searching(set: &Path, folders: &[&Path]) -> Result<Files, String> {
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

/// Makes `folder` hold `files` and nothing else. A folder that is there must be one this wrote.
pub fn write(files: &Files, folder: &Path) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("{}: {error}", folder.display());
    if folder.exists() {
        if !folder.join(MARKER).is_file() {
            return Err(format!("{} is not compiled content, so it is left as it is", folder.display()));
        }
        std::fs::remove_dir_all(folder).map_err(failed)?;
    }
    std::fs::create_dir_all(folder).map_err(failed)?;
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
    if let Some(model) = actors.models().find(|model| !assets.asset_packs.contains(&model.asset_pack)) {
        return Err(format!(
            "{}: model {}/{} is of an asset pack the assets do not name",
            folder.display(),
            model.asset_pack,
            model.name
        ));
    }
    let world = WorldContent::load(folder).map_err(text)?;
    client.place_block(&world.blocks).map_err(|why| format!("{}: {why}", folder.display()))?;
    client.actor_kind(&actors).map_err(|why| format!("{}: {why}", folder.display()))?;
    actors
        .habitus_table()
        .validate_against_tick(server.tick_hz)
        .map_err(|why| format!("{}: {why}", folder.display()))?;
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
