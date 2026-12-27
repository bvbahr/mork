//! The placed manifest, read for what each actor kind is drawn as. A kind's model is named
//! `<asset pack>/<name>` in content (D-X2RP3UPR2HQ62XAI); whether that name is a mob, a doll or a standalone
//! figure, and where its files lie in its asset pack, is the manifest's to say, so mork copies skelly-assets'
//! layout nowhere but in `THINGS_INDEX`, which the manifest does not name. The asset tool looks every kind up
//! here at fetch, and the core again at load from the copy the tool places beside the unpacked asset packs, so
//! a wrong name fails before play and both find a model the one way.
//!
//! Two kinds of supplier make up the placed copy (`merge`): the pinned skelly-assets release, whose manifest
//! is trimmed to the lists read here and in them to the entries of the pinned asset packs (`trim`), megabytes
//! to kilobytes; and the packs mork bakes from `art/`, each with a manifest of its own in the same shape,
//! which may name only its own pack. Only the fields the lookup reads are parsed, in skelly-assets' own names
//! (but `pack`, which is read as `asset_pack`, mork's word for it). Every supplier's manifest is pinned by its
//! digest, so fields skelly-assets adds are skipped rather than refused.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use super::files;
use super::rig::LoadError;
use crate::content::{ActorsContent, Content, DollContent, DollsContent, KindModel, SharedContent};

/// The manifest's file name, in the release and beside the asset packs the asset tool unpacks.
pub const MANIFEST_FILE: &str = "manifest.json";

/// The manifest's `kind` of a model drawn as a mob: one GLB of rigid bones, with its body and clips.
const MOB: &str = "mob";

/// The manifest's `kind` of a standalone figure: one binary GLB holding mesh, rig, clips and metadata.
const FIGURE: &str = "figure";

/// The asset pack's index of its things, which holds each model's anchors: the one file of a doll read
/// from the asset pack's layout rather than from the manifest, which names no model's anchors. It is read
/// for the bust's eyes until skelly-assets exports the eye with the rig (its issue 499).
const THINGS_INDEX: &str = "things/index.json";

/// What the manifest says of the models, dolls and motions a kind can be drawn with.
#[derive(Debug, Deserialize)]
pub struct Manifest {
    pub models: Vec<ModelEntry>,
    pub dolls: Vec<DollEntry>,
    pub motions: Vec<MotionsEntry>,
}

/// A model of the manifest. Paths are under its asset pack's folder.
#[derive(Debug, Deserialize)]
pub struct ModelEntry {
    pub id: String,
    pub kind: String,
    /// The asset pack the model is in, which skelly-assets' manifest calls `pack`.
    #[serde(rename = "pack")]
    pub asset_pack: String,
    /// The model's GLB.
    pub path: String,
    /// A mob's body file.
    pub body: Option<String>,
    /// A mob's clips file.
    pub clips: Option<String>,
}

/// A doll of the release: part models seated on a rig of its own.
#[derive(Debug, Deserialize)]
pub struct DollEntry {
    pub id: String,
    /// The asset pack of the doll's rig and its part models.
    #[serde(rename = "pack")]
    pub asset_pack: String,
    /// The rig file.
    pub rig: String,
    /// Each part's model id, by the part's name in the doll (`bust`, `arm`, `leg`, ...).
    pub models: BTreeMap<String, String>,
}

/// A file of clips that pose the rig it names.
#[derive(Debug, Deserialize)]
pub struct MotionsEntry {
    pub id: String,
    /// The asset pack of the clips and the rig they pose.
    #[serde(rename = "pack")]
    pub asset_pack: String,
    pub path: String,
    pub rig: String,
}

/// What a kind's model is in the release.
#[derive(Clone, Copy, Debug)]
pub enum Drawn<'m> {
    Mob(&'m ModelEntry),
    Figure(&'m ModelEntry),
    Doll(&'m DollEntry),
}

/// Where one standalone figure's GLB is (`Manifest::figure_files`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FigureFiles {
    pub name: String,
    pub mesh: PathBuf,
}

/// Where one mob's files are: as the release's manifest names them (`Manifest::mob_files`),
/// or as the conformance fixtures keep them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MobFiles {
    pub name: String,
    pub body: PathBuf,
    pub clips: PathBuf,
    pub mesh: PathBuf,
}

impl MobFiles {
    /// The kind `name` with all its files in `dir`, as the conformance fixtures keep them.
    pub fn flat(dir: &Path, name: &str) -> Self {
        Self {
            name: name.to_string(),
            body: dir.join(format!("{name}.body.json")),
            clips: dir.join(format!("{name}.clips.json")),
            mesh: dir.join(format!("{name}.glb")),
        }
    }
}

/// What a kind is loaded from: a mob's files, or a doll's with the clips its roles play and the eye
/// height of the kind, which the doll's standing eye is checked against.
#[allow(clippy::large_enum_variant)] // one per kind, on the heap for the length of a load
#[derive(Clone, Debug, PartialEq)]
pub enum KindFiles {
    Mob(MobFiles),
    Figure(FigureFiles),
    Doll {
        /// The kind's key in content, which an error about its eye names.
        kind: String,
        files: DollFiles,
        /// The kind's entry of `dolls.json`: the clips its roles play and how its layers are tuned.
        doll_content: DollContent,
        /// Metres above the feet, the kind's habitus's.
        eye_height: f64,
    },
}

/// Where a doll's files are, every path inside the unpacked assets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DollFiles {
    pub name: String,
    pub rig: PathBuf,
    /// Each part's model by its id, with its GLB, in the order of the parts' names.
    pub parts: Vec<PartFile>,
    /// The asset pack's index of things (`THINGS_INDEX`).
    pub things: PathBuf,
    /// The motions files that name the doll's rig, by their id, sorted by it.
    pub motions: Vec<(String, PathBuf)>,
}

/// A part of a doll: the bust, or a limb hung on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartFile {
    /// The part's name in the doll (`bust`, `arm`, `leg`, ...), as skelly-assets' doll record names its limbs.
    pub name: String,
    pub model: String,
    pub mesh: PathBuf,
}

/// `path`, a path of the manifest under `asset_pack`, inside `assets`; a path that would leave its asset pack's
/// folder is refused, though the manifest is pinned, because the core reads the files it names.
fn in_asset_pack(assets: &Path, asset_pack: &str, path: &str) -> Result<PathBuf, String> {
    let plain = |relative: &str| {
        let mut parts = Path::new(relative).components().peekable();
        parts.peek().is_some() && parts.all(|part| matches!(part, Component::Normal(_)))
    };
    if plain(asset_pack) && Path::new(asset_pack).components().count() == 1 && plain(path) {
        Ok(assets.join(asset_pack).join(path))
    } else {
        Err(format!("{MANIFEST_FILE}: {asset_pack}/{path} is not a path inside its asset pack"))
    }
}

/// The lists of the manifest the lookup reads, each of entries that name their asset pack.
const LISTS: [&str; 3] = ["models", "dolls", "motions"];

/// The release's manifest `text` trimmed to `LISTS`, and in them to the entries of `asset_packs`, in the same shape:
/// what the asset tool places beside the asset packs, so a client start parses kilobytes, not the release's megabytes.
pub fn trim(text: &str, asset_packs: &[&str]) -> Result<String, String> {
    let trimmed = trim_lists(text, asset_packs)?;
    serde_json::to_string(&trimmed).map_err(|error| format!("{MANIFEST_FILE}: {error}"))
}

fn trim_lists(text: &str, asset_packs: &[&str]) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let mut whole: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(text).map_err(|error| format!("{MANIFEST_FILE}: {error}"))?;
    let mut trimmed = serde_json::Map::new();
    for list in LISTS {
        let Some(serde_json::Value::Array(entries)) = whole.remove(list) else {
            return Err(format!("{MANIFEST_FILE}: no list {list}"));
        };
        let pinned = |entry: &serde_json::Value| {
            entry["pack"].as_str().is_some_and(|asset_pack| asset_packs.contains(&asset_pack))
        };
        trimmed.insert(list.to_owned(), entries.into_iter().filter(pinned).collect());
    }
    Ok(trimmed)
}

/// Trims the release manifest `base_text` to `base_packs`, merges each own pack's `(pack_name, manifest_text)`
/// from `own_packs`, enforces pack isolation (every entry in an own pack's manifest must name that pack), and
/// enforces authority across the merged manifest (no duplicate `(pack, id)` among models or dolls, no entry
/// listed as both a model and a doll, and no duplicate `(pack, rig, id)` among motions).
pub fn merge(base_text: &str, base_packs: &[&str], own_packs: &[(&str, &str)]) -> Result<String, String> {
    let mut merged = trim_lists(base_text, base_packs)?;
    let mut seen_own = BTreeSet::new();
    for &(pack_name, pack_text) in own_packs {
        if base_packs.contains(&pack_name) {
            return Err(format!("{MANIFEST_FILE}: own pack {pack_name} collides with a base pack"));
        }
        if !seen_own.insert(pack_name) {
            return Err(format!("{MANIFEST_FILE}: own pack {pack_name} is listed more than once"));
        }
        let mut own: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(pack_text).map_err(|error| format!("{pack_name}/{MANIFEST_FILE}: {error}"))?;
        for list in LISTS {
            let Some(serde_json::Value::Array(entries)) = own.remove(list) else {
                return Err(format!("{pack_name}/{MANIFEST_FILE}: no list {list}"));
            };
            let target = merged.get_mut(list).and_then(serde_json::Value::as_array_mut).expect("trimmed list");
            for entry in entries {
                let claimed = entry.get("pack").and_then(serde_json::Value::as_str);
                if claimed != Some(pack_name) {
                    return Err(format!(
                        "{pack_name}/{MANIFEST_FILE}: {list} entry claims pack {claimed:?}, expected {pack_name:?}"
                    ));
                }
                target.push(entry);
            }
        }
    }

    let field_str = |list: &str, entry: &serde_json::Value, field: &str| -> Result<String, String> {
        entry
            .get(field)
            .and_then(serde_json::Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| format!("{MANIFEST_FILE}: {list} entry misses string field {field}"))
    };
    let mut seen_models = BTreeSet::new();
    for entry in merged["models"].as_array().expect("models") {
        let key = (field_str("models", entry, "pack")?, field_str("models", entry, "id")?);
        if !seen_models.insert(key.clone()) {
            return Err(format!("{MANIFEST_FILE}: duplicate model {}/{}", key.0, key.1));
        }
    }
    let mut seen_dolls = BTreeSet::new();
    for entry in merged["dolls"].as_array().expect("dolls") {
        let key = (field_str("dolls", entry, "pack")?, field_str("dolls", entry, "id")?);
        if !seen_dolls.insert(key.clone()) {
            return Err(format!("{MANIFEST_FILE}: duplicate doll {}/{}", key.0, key.1));
        }
        if seen_models.contains(&key) {
            return Err(format!("{MANIFEST_FILE}: {}/{} is listed as both a model and a doll", key.0, key.1));
        }
    }
    let mut seen_motions = BTreeSet::new();
    for entry in merged["motions"].as_array().expect("motions") {
        let pack = field_str("motions", entry, "pack")?;
        let id = field_str("motions", entry, "id")?;
        let rig = entry.get("rig").and_then(serde_json::Value::as_str).unwrap_or("").to_owned();
        if !seen_motions.insert((pack.clone(), rig.clone(), id.clone())) {
            return Err(format!("{MANIFEST_FILE}: duplicate motions {pack}/{rig}/{id}"));
        }
    }

    serde_json::to_string(&merged).map_err(|error| format!("{MANIFEST_FILE}: {error}"))
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| format!("{MANIFEST_FILE}: {error}"))
    }

    /// The manifest the asset tool placed beside the asset packs it unpacked into `assets`.
    pub fn load(assets: &Path) -> Result<Self, String> {
        let path = assets.join(MANIFEST_FILE);
        let text = files::text(&path).map_err(|error| error.to_string())?;
        files::json(&path, &text).map_err(|error| error.to_string())
    }

    /// What `model` is: the one mob or doll of the release with its asset pack and name, the identity
    /// `doll_files` finds a doll's parts by, so the manifest's order never picks among entries. That the
    /// assets list its asset pack is the shared content's rule (`ActorsContent::validate_against_assets`). A
    /// model the release does not have, or has only in other asset packs, is the shared content's fault
    /// (`LoadError::Unusable`); one the manifest lists more than once, as both or twice as either, the
    /// manifest's (`Broken`), since which entry is drawn would be a guess.
    pub fn resolve(&self, model: &KindModel) -> Result<Drawn<'_>, LoadError> {
        let named = |asset_pack: &str, id: &str| asset_pack == model.asset_pack && id == model.name;
        let mobs: Vec<_> =
            self.models.iter().filter(|entry| entry.kind == MOB && named(&entry.asset_pack, &entry.id)).collect();
        let figures: Vec<_> =
            self.models.iter().filter(|entry| entry.kind == FIGURE && named(&entry.asset_pack, &entry.id)).collect();
        let dolls: Vec<_> = self.dolls.iter().filter(|entry| named(&entry.asset_pack, &entry.id)).collect();
        let listed_more_than_once = |what: &str, times: usize| {
            Err(LoadError::Broken(format!(
                "{MANIFEST_FILE}: model {model} is listed {times} times as a {what} of the release"
            )))
        };
        match (mobs.as_slice(), figures.as_slice(), dolls.as_slice()) {
            ([mob], [], []) => Ok(Drawn::Mob(mob)),
            ([], [figure], []) => Ok(Drawn::Figure(figure)),
            ([], [], [doll]) => Ok(Drawn::Doll(doll)),
            ([], [], []) => Err(LoadError::unusable(self.elsewhere(model))),
            ([_, ..], [], [_, ..]) => Err(LoadError::Broken(format!(
                "{MANIFEST_FILE}: model {model} is both a mob and a doll of the release"
            ))),
            (mobs, [], []) => listed_more_than_once(MOB, mobs.len()),
            ([], figures, []) => listed_more_than_once(FIGURE, figures.len()),
            ([], [], dolls) => listed_more_than_once("doll", dolls.len()),
            _ => Err(LoadError::Broken(format!(
                "{MANIFEST_FILE}: model {model} is listed as more than one kind of actor of the release"
            ))),
        }
    }

    /// Why `model`, of no mob, figure or doll in its asset pack, is not found: the asset packs that have a
    /// mob, figure or doll of its name, sorted, or that none does.
    fn elsewhere(&self, model: &KindModel) -> String {
        let mobs_and_figures = self
            .models
            .iter()
            .filter(|entry| entry.kind == MOB || entry.kind == FIGURE)
            .map(|entry| (&entry.asset_pack, &entry.id));
        let dolls = self.dolls.iter().map(|entry| (&entry.asset_pack, &entry.id));
        let asset_packs: BTreeSet<&str> = mobs_and_figures
            .chain(dolls)
            .filter(|(_, id)| **id == model.name)
            .map(|(asset_pack, _)| asset_pack.as_str())
            .collect();
        let asset_packs: Vec<_> = asset_packs.into_iter().collect();
        let not_in = &model.asset_pack;
        match asset_packs.as_slice() {
            [] => format!("{MANIFEST_FILE}: model {model} is none of a mob, a figure or a doll of the release"),
            [one] => format!("model {model} is in asset pack {one} of the release, not in {not_in}"),
            several => {
                format!("model {model} is in asset packs {} of the release, not in {not_in}", several.join(", "))
            }
        }
    }

    /// What each kind of `shared` is drawn as, in the order the kinds are numbered, the first that is not
    /// found named with its model; whether `dolls.json` covers the dolls: a doll has its entry and a mob
    /// or figure none; and that no doll bashes, as a doll shows no swing. Which kinds are dolls is the
    /// manifest's to say, so this is the one place it is judged, for the asset tool's fetch and the client's
    /// load alike. A `dolls.json` that does not cover the release's dolls, or a doll that bashes, is the shared
    /// content's fault (`LoadError::Unusable`); a model's fault is as `resolve` says.
    pub fn kinds<'a>(&'a self, shared: &SharedContent) -> Result<Vec<Drawn<'a>>, LoadError> {
        let dolls = &shared.dolls().kinds;
        shared
            .actors()
            .kinds
            .iter()
            .map(|(key, kind)| {
                let drawn =
                    self.resolve(&kind.model).map_err(|error| error.prefixed(format_args!("actor kind {key}")))?;
                let unusable = |why: String| Err(LoadError::unusable(format!("{}: {why}", DollsContent::FILE)));
                if matches!(drawn, Drawn::Doll(_)) && kind.bash.is_some() {
                    return Err(LoadError::unusable(format!(
                        "{}: actor kind {key} has bash, and its model {} is a doll, which shows no swing",
                        ActorsContent::FILE,
                        kind.model
                    )));
                }
                match (&drawn, dolls.contains_key(key)) {
                    (Drawn::Mob(_) | Drawn::Figure(_), true) => unusable(format!("actor kind {key} is not a doll")),
                    (Drawn::Doll(_), false) => unusable(format!("doll kind {key} has no entry")),
                    _ => Ok(drawn),
                }
            })
            .collect()
    }

    /// What each kind of `shared` is loaded from inside the unpacked `assets`, in the order the kinds are
    /// numbered: a mob's files, a standalone figure's GLB, or a doll's with its role map and its kind's eye
    /// height. Each kind's fault is as `kinds` says; an entry of the manifest that does not say where its files
    /// are is the manifest's (`LoadError::Broken`).
    pub fn kind_files(&self, assets: &Path, shared: &SharedContent) -> Result<Vec<KindFiles>, LoadError> {
        let drawn = self.kinds(shared)?;
        shared
            .actors()
            .kinds
            .iter()
            .zip(drawn)
            .map(|((key, kind), drawn)| match drawn {
                Drawn::Mob(mob) => self.mob_files(assets, mob).map(KindFiles::Mob),
                Drawn::Figure(figure) => self.figure_files(assets, figure).map(KindFiles::Figure),
                Drawn::Doll(doll) => Ok(KindFiles::Doll {
                    kind: key.clone(),
                    files: self.doll_files(assets, doll)?,
                    doll_content: shared.dolls().kinds[key].clone(),
                    eye_height: f64::from(kind.habitus.eye_height),
                }),
            })
            .collect::<Result<_, String>>()
            .map_err(LoadError::Broken)
    }

    /// A standalone figure's GLB inside the unpacked `assets`.
    pub fn figure_files(&self, assets: &Path, figure: &ModelEntry) -> Result<FigureFiles, String> {
        Ok(FigureFiles { name: figure.id.clone(), mesh: in_asset_pack(assets, &figure.asset_pack, &figure.path)? })
    }

    /// A mob's files inside the unpacked `assets`.
    pub fn mob_files(&self, assets: &Path, mob: &ModelEntry) -> Result<MobFiles, String> {
        let (Some(body), Some(clips)) = (&mob.body, &mob.clips) else {
            return Err(format!("{MANIFEST_FILE}: mob {} names no body or no clips", mob.id));
        };
        Ok(MobFiles {
            name: mob.id.clone(),
            body: in_asset_pack(assets, &mob.asset_pack, body)?,
            clips: in_asset_pack(assets, &mob.asset_pack, clips)?,
            mesh: in_asset_pack(assets, &mob.asset_pack, &mob.path)?,
        })
    }

    /// A doll's files inside the unpacked `assets`: its rig, each part model the manifest names in the
    /// doll's asset pack, and every motions file of that asset pack that names the doll's rig, sorted by id.
    /// Each is found by asset pack and id, as `resolve` finds a model, so the manifest's order never picks
    /// among entries: a part model or a motions id the asset pack lists more than once is refused, since
    /// which entry is drawn would be a guess.
    pub fn doll_files(&self, assets: &Path, doll: &DollEntry) -> Result<DollFiles, String> {
        let pack = &doll.asset_pack;
        let parts = doll
            .models
            .iter()
            .map(|(name, id)| {
                let models: Vec<_> =
                    self.models.iter().filter(|model| model.id == *id && model.asset_pack == *pack).collect();
                let model = match models.as_slice() {
                    [model] => model,
                    [] => {
                        return Err(format!(
                            "{MANIFEST_FILE}: doll {} has a {name} {id}, which is no model of asset pack {pack}",
                            doll.id
                        ));
                    }
                    several => {
                        return Err(format!(
                            "{MANIFEST_FILE}: doll {} has a {name} {id}, which asset pack {pack} lists {} times",
                            doll.id,
                            several.len()
                        ));
                    }
                };
                Ok(PartFile { name: name.clone(), model: id.clone(), mesh: in_asset_pack(assets, pack, &model.path)? })
            })
            .collect::<Result<_, String>>()?;
        let mut motions: Vec<&MotionsEntry> =
            self.motions.iter().filter(|motions| motions.asset_pack == *pack && motions.rig == doll.rig).collect();
        motions.sort_by(|one, other| one.id.cmp(&other.id));
        if let Some(id) = motions.windows(2).find(|pair| pair[0].id == pair[1].id).map(|pair| &pair[0].id) {
            let times = motions.iter().filter(|motions| motions.id == *id).count();
            return Err(format!(
                "{MANIFEST_FILE}: doll {}'s rig {} has motions {id}, which asset pack {pack} lists {times} times",
                doll.id, doll.rig
            ));
        }
        let motions = motions
            .into_iter()
            .map(|motions| Ok((motions.id.clone(), in_asset_pack(assets, pack, &motions.path)?)))
            .collect::<Result<_, String>>()?;
        Ok(DollFiles {
            name: doll.id.clone(),
            rig: in_asset_pack(assets, pack, &doll.rig)?,
            parts,
            things: in_asset_pack(assets, pack, THINGS_INDEX)?,
            motions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A manifest of a mob and an item in `p`, a doll in `q` with its motions, a name that is both a mob and
    /// a doll, a name that is a mob in `p` and another in `q`, and a mob listed twice; and in `s` a doll whose
    /// part model is listed twice, and one whose rig has a motions id listed twice.
    const MANIFEST: &str = r#"{
        "models": [
            {"id": "shambler", "kind": "mob", "pack": "p", "path": "a/shambler.glb", "body": "b.json", "clips": "c.json"},
            {"id": "bust", "kind": "item", "pack": "q", "path": "a/bust.glb"},
            {"id": "twin", "kind": "mob", "pack": "p", "path": "a/twin.glb", "body": "b.json", "clips": "c.json"},
            {"id": "faraway", "kind": "mob", "pack": "p", "path": "../../etc/passwd", "body": "b.json", "clips": "c.json"},
            {"id": "wanderer", "kind": "mob", "pack": "p", "path": "a/wanderer.p.glb", "body": "b.json", "clips": "c.json"},
            {"id": "wanderer", "kind": "mob", "pack": "q", "path": "a/wanderer.q.glb", "body": "b.json", "clips": "c.json"},
            {"id": "dupe", "kind": "mob", "pack": "p", "path": "a/dupe.glb", "body": "b.json", "clips": "c.json"},
            {"id": "dupe", "kind": "mob", "pack": "p", "path": "a/dupe.glb", "body": "b.json", "clips": "c.json"},
            {"id": "head", "kind": "item", "pack": "s", "path": "a/head.1.glb"},
            {"id": "head", "kind": "item", "pack": "s", "path": "a/head.2.glb"},
            {"id": "golem", "kind": "figure", "pack": "p", "path": "a/golem.glb"}
        ],
        "dolls": [
            {"id": "player", "pack": "q", "rig": "m/rig.json", "models": {"bust": "bust"}},
            {"id": "twin", "pack": "p", "rig": "r.json", "models": {}},
            {"id": "partless", "pack": "q", "rig": "m/rig.json", "models": {"bust": "shambler"}},
            {"id": "two_headed", "pack": "s", "rig": "r.json", "models": {"bust": "head"}},
            {"id": "rehearsed", "pack": "s", "rig": "t.json", "models": {}}
        ],
        "motions": [
            {"id": "walking", "pack": "q", "path": "m/walking.json", "rig": "m/rig.json"},
            {"id": "other", "pack": "q", "path": "m/other.json", "rig": "m/other.rig.json"},
            {"id": "walking", "pack": "s", "path": "m/walking.1.json", "rig": "t.json"},
            {"id": "walking", "pack": "s", "path": "m/walking.2.json", "rig": "t.json"}
        ]
    }"#;

    fn model(text: &str) -> KindModel {
        KindModel::try_from(text.to_owned()).expect("<asset pack>/<name>")
    }

    #[test]
    fn a_mob_and_a_doll_are_found_in_their_asset_pack() {
        let manifest = Manifest::parse(MANIFEST).expect("parses");
        assert!(matches!(manifest.resolve(&model("p/shambler")), Ok(Drawn::Mob(mob)) if mob.path == "a/shambler.glb"));
        assert!(matches!(manifest.resolve(&model("q/player")), Ok(Drawn::Doll(doll)) if doll.rig == "m/rig.json"));
    }

    #[test]
    fn a_name_in_neither_list_in_both_or_in_another_asset_pack_is_refused_by_name() {
        let manifest = Manifest::parse(MANIFEST).expect("parses");
        let refused = |name: &str| manifest.resolve(&model(name)).expect_err(name);
        let unusable = |name: &str| match refused(name) {
            LoadError::Unusable { why, .. } => why,
            broken @ LoadError::Broken(_) => panic!("{name}: the content's fault, not the manifest's: {broken}"),
        };
        assert!(unusable("p/ghost").contains("manifest.json: model p/ghost is none of a mob, a figure or a doll"));
        assert!(
            unusable("q/bust").contains("manifest.json: model q/bust is none of a mob, a figure or a doll"),
            "an item is not a mob"
        );
        assert!(unusable("p/player").contains("is in asset pack q of the release, not in p"));
        assert!(unusable("r/wanderer").contains("is in asset packs p, q of the release, not in r"));
        let broken = |name: &str| match refused(name) {
            LoadError::Broken(why) => why,
            unusable @ LoadError::Unusable { .. } => {
                panic!("{name}: the manifest's fault, not the content's: {unusable}")
            }
        };
        assert_eq!(broken("p/twin"), "manifest.json: model p/twin is both a mob and a doll of the release");
        assert_eq!(broken("p/dupe"), "manifest.json: model p/dupe is listed 2 times as a mob of the release");
    }

    /// Each model's outcome, an entry's files, a doll's with its parts and motions, or the refusal, so two
    /// manifests can be compared.
    fn outcomes(manifest: &Manifest) -> Vec<String> {
        let names = [
            "p/shambler",
            "q/player",
            "p/wanderer",
            "q/wanderer",
            "r/wanderer",
            "p/player",
            "p/twin",
            "p/dupe",
            "s/two_headed",
            "s/rehearsed",
            "p/golem",
        ];
        let outcome = |name: &str| match manifest.resolve(&model(name)) {
            Ok(Drawn::Mob(mob)) => format!("mob {}/{} at {}", mob.asset_pack, mob.id, mob.path),
            Ok(Drawn::Figure(figure)) => format!("figure {}/{} at {}", figure.asset_pack, figure.id, figure.path),
            Ok(Drawn::Doll(doll)) => {
                format!("doll {}/{}: {:?}", doll.asset_pack, doll.id, manifest.doll_files(Path::new("/assets"), doll))
            }
            Err(error) => error.to_string(),
        };
        names.into_iter().map(outcome).collect()
    }

    #[test]
    fn a_model_is_its_asset_packs_entry_whatever_the_manifests_order() {
        let manifest = Manifest::parse(MANIFEST).expect("parses");
        let found = outcomes(&manifest);
        assert_eq!(found[2..4], ["mob p/wanderer at a/wanderer.p.glb", "mob q/wanderer at a/wanderer.q.glb"]);
        let mut reversed = Manifest::parse(MANIFEST).expect("parses");
        reversed.models.reverse();
        reversed.dolls.reverse();
        reversed.motions.reverse();
        assert_eq!(outcomes(&reversed), found);
    }

    #[test]
    fn a_mob_and_a_doll_resolve_to_their_files_inside_their_asset_pack() {
        let manifest = Manifest::parse(MANIFEST).expect("parses");
        let assets = Path::new("/assets");
        let Drawn::Mob(mob) = manifest.resolve(&model("p/shambler")).expect("a mob") else {
            panic!("shambler is a mob");
        };
        let files = manifest.mob_files(assets, mob).expect("its files");
        assert_eq!(
            (files.body, files.clips, files.mesh),
            (assets.join("p/b.json"), assets.join("p/c.json"), assets.join("p/a/shambler.glb"))
        );
        let faraway = manifest.models.iter().find(|model| model.id == "faraway").expect("listed");
        assert!(manifest.mob_files(assets, faraway).expect_err("outside").contains("not a path inside its asset pack"));

        let Drawn::Doll(doll) = manifest.resolve(&model("q/player")).expect("a doll") else {
            panic!("player is a doll");
        };
        let files = manifest.doll_files(assets, doll).expect("its files");
        assert_eq!(files.rig, assets.join("q/m/rig.json"));
        assert_eq!(
            files.parts,
            [PartFile { name: "bust".into(), model: "bust".into(), mesh: assets.join("q/a/bust.glb") }]
        );
        assert_eq!(files.motions, [("walking".to_owned(), assets.join("q/m/walking.json"))], "only its rig's");
        assert_eq!(files.things, assets.join("q").join(THINGS_INDEX));
        let partless = manifest.dolls.iter().find(|doll| doll.id == "partless").expect("listed");
        let refused = manifest.doll_files(assets, partless).expect_err("a part of another asset pack");
        assert!(refused.contains("doll partless has a bust shambler, which is no model of asset pack q"), "{refused}");
    }

    #[test]
    fn a_dolls_part_model_or_motions_id_listed_twice_in_its_asset_pack_is_refused() {
        let manifest = Manifest::parse(MANIFEST).expect("parses");
        let refused = |name: &str| {
            let Ok(Drawn::Doll(doll)) = manifest.resolve(&model(name)) else {
                panic!("{name} is a doll");
            };
            manifest.doll_files(Path::new("/assets"), doll).expect_err(name)
        };
        assert_eq!(
            refused("s/two_headed"),
            "manifest.json: doll two_headed has a bust head, which asset pack s lists 2 times"
        );
        assert_eq!(
            refused("s/rehearsed"),
            "manifest.json: doll rehearsed's rig t.json has motions walking, which asset pack s lists 2 times"
        );
    }

    /// The test set's shared content with its first kind a mob, `p/shambler`, and every other a doll,
    /// `q/player`, each with its entry in `dolls.json`; and the first kind's key.
    fn a_mob_and_dolls() -> (SharedContent, String) {
        let mut shared = crate::content::tests_support::test_shared().clone();
        let entry = crate::content::tests_support::base_shared().dolls.kinds.into_values().next().expect("a base doll");
        let mob = shared.actors.kinds.keys().next().expect("a kind").clone();
        for (key, kind) in &mut shared.actors.kinds {
            if *key == mob {
                kind.model = model("p/shambler");
            } else {
                kind.model = model("q/player");
                shared.dolls.kinds.insert(key.clone(), entry.clone());
            }
        }
        (shared, mob)
    }

    #[test]
    fn a_kind_whose_model_is_not_found_is_named_with_its_key() {
        let manifest = Manifest::parse(MANIFEST).expect("parses");
        let (mut shared, key) = a_mob_and_dolls();
        assert_eq!(manifest.kinds(&shared).expect("all found").len(), shared.actors.kinds.len());
        shared.actors.kinds.get_mut(&key).expect("the kind").model = model("p/ghost");
        let refused = manifest.kinds(&shared).expect_err("a model in neither list");
        assert_eq!(
            refused.why(),
            format!(
                "actor kind {key}: manifest.json: model p/ghost is none of a mob, a figure or a doll of the release"
            )
        );
    }

    #[test]
    fn a_mob_with_a_dolls_entry_and_a_doll_without_one_are_refused() {
        let manifest = Manifest::parse(MANIFEST).expect("parses");
        let (shared, mob) = a_mob_and_dolls();
        let doll = shared.actors.kinds.keys().nth(1).expect("the test set has two kinds").clone();
        let mut entry_for_a_mob = shared.clone();
        let entry = shared.dolls.kinds[&doll].clone();
        entry_for_a_mob.dolls.kinds.insert(mob.clone(), entry);
        let refused = manifest.kinds(&entry_for_a_mob).expect_err("a mob with an entry");
        assert_eq!(refused.why(), format!("dolls.json: actor kind {mob} is not a doll"));
        let mut no_entry = shared;
        no_entry.dolls.kinds.remove(&doll);
        let refused = manifest.kinds(&no_entry).expect_err("a doll without one");
        assert_eq!(refused.why(), format!("dolls.json: doll kind {doll} has no entry"));
    }

    #[test]
    fn a_kind_that_bashes_and_is_drawn_as_a_doll_is_refused() {
        let manifest = Manifest::parse(MANIFEST).expect("parses");
        let (mut shared, mob) = a_mob_and_dolls();
        let bash = Some(crate::content::BashContent { strength: 1, interval_s: 1.0, windup_s: 0.5 });
        shared.actors.kinds.get_mut(&mob).expect("the mob").bash = bash;
        assert!(manifest.kinds(&shared).is_ok(), "a mob shows its swing");
        let doll = shared.actors.kinds.keys().nth(1).expect("the test set has two kinds").clone();
        shared.actors.kinds.get_mut(&doll).expect("the doll").bash = bash;
        let refused = manifest.kinds(&shared).expect_err("a doll that bashes");
        assert_eq!(
            refused.why(),
            format!("actors.json: actor kind {doll} has bash, and its model q/player is a doll, which shows no swing")
        );
    }

    #[test]
    fn the_placed_manifest_keeps_the_pinned_asset_packs_entries_of_the_lists_read() {
        let release = r#"{"_doc": "...", "vehicles": [{"id": "cart", "pack": "q"}],
            "models": [{"id": "a", "pack": "p", "extra": 1}, {"id": "b", "pack": "r"}],
            "dolls": [{"id": "d", "pack": "q"}], "motions": [{"id": "m", "pack": "r"}]}"#;
        let trimmed: serde_json::Value =
            serde_json::from_str(&trim(release, &["p", "q"]).expect("trims")).expect("JSON");
        assert_eq!(
            trimmed,
            serde_json::json!({"models": [{"id": "a", "pack": "p", "extra": 1}], "dolls": [{"id": "d", "pack": "q"}], "motions": []})
        );
        assert!(trim(r#"{"models": [], "dolls": []}"#, &["p"]).expect_err("no motions").contains("no list motions"));
    }

    #[test]
    fn merge_enforces_authority_and_pack_isolation() {
        let base = r#"{
            "models": [
                {"id": "shambler", "kind": "mob", "pack": "skelly.bestiary", "path": "a/s.glb", "body": "b.json", "clips": "c.json"},
                {"id": "other", "kind": "mob", "pack": "unpinned", "path": "a/o.glb", "body": "b.json", "clips": "c.json"}
            ],
            "dolls": [{"id": "player", "pack": "skelly.body", "rig": "r.json", "models": {}}],
            "motions": [{"id": "walk", "pack": "skelly.body", "path": "m.json", "rig": "r.json"}]
        }"#;
        let own = r#"{
            "models": [{"id": "zombie_1", "kind": "figure", "pack": "mork.figures", "path": "assets/models/actors/zombie_1.glb"}],
            "dolls": [],
            "motions": []
        }"#;
        let merged_text = merge(base, &["skelly.bestiary", "skelly.body"], &[("mork.figures", own)]).expect("merges");
        let parsed = Manifest::parse(&merged_text).expect("merged manifest parses");
        assert!(matches!(parsed.resolve(&model("skelly.bestiary/shambler")), Ok(Drawn::Mob(_))));
        assert!(matches!(parsed.resolve(&model("mork.figures/zombie_1")), Ok(Drawn::Figure(_))));
        assert!(matches!(parsed.resolve(&model("skelly.body/player")), Ok(Drawn::Doll(_))));
        assert!(parsed.resolve(&model("unpinned/other")).is_err(), "unpinned base pack stays trimmed");

        // Pack isolation: an own pack cannot claim entries for another pack.
        let foreign = r#"{"models": [{"id": "hijack", "kind": "figure", "pack": "skelly.bestiary", "path": "x.glb"}], "dolls": [], "motions": []}"#;
        let err = merge(base, &["skelly.bestiary"], &[("mork.figures", foreign)]).expect_err("foreign pack");
        assert!(err.contains("claims pack Some(\"skelly.bestiary\")"), "{err}");

        // Colliding pack names and duplicate own pack names are refused.
        assert!(
            merge(base, &["skelly.bestiary"], &[("skelly.bestiary", own)])
                .expect_err("collides with base")
                .contains("collides with a base pack")
        );
        assert!(
            merge(base, &["skelly.bestiary"], &[("mork.figures", own), ("mork.figures", own)])
                .expect_err("duplicate own pack")
                .contains("listed more than once")
        );

        // Authority: duplicate model id, model+doll clash, and duplicate motions id are refused.
        let dup_model = r#"{
            "models": [
                {"id": "zombie_1", "kind": "figure", "pack": "mork.figures", "path": "a.glb"},
                {"id": "zombie_1", "kind": "figure", "pack": "mork.figures", "path": "b.glb"}
            ],
            "dolls": [], "motions": []
        }"#;
        assert!(
            merge(base, &["skelly.bestiary"], &[("mork.figures", dup_model)])
                .expect_err("dup model")
                .contains("duplicate model mork.figures/zombie_1")
        );
        let model_and_doll = r#"{
            "models": [{"id": "twin", "kind": "figure", "pack": "mork.figures", "path": "a.glb"}],
            "dolls": [{"id": "twin", "pack": "mork.figures", "rig": "r.json", "models": {}}],
            "motions": []
        }"#;
        assert!(
            merge(base, &["skelly.bestiary"], &[("mork.figures", model_and_doll)])
                .expect_err("model and doll")
                .contains("mork.figures/twin is listed as both a model and a doll")
        );
        let dup_motions = r#"{
            "models": [], "dolls": [],
            "motions": [
                {"id": "walk", "pack": "mork.figures", "path": "a.json", "rig": "r.json"},
                {"id": "walk", "pack": "mork.figures", "path": "b.json", "rig": "r.json"}
            ]
        }"#;
        assert!(
            merge(base, &["skelly.bestiary"], &[("mork.figures", dup_motions)])
                .expect_err("dup motions")
                .contains("duplicate motions mork.figures/r.json/walk")
        );
    }
}
