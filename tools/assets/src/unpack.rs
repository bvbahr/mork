//! Unpacking and verification of the combined asset pack inventory (remote skelly-assets archives plus locally
//! baked uncompressed figure packs) and placement of the merged manifest (`mork_core::actors::manifest::merge`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use mork_core::actors::manifest::{self, KindFiles, MANIFEST_FILE, Manifest};
use mork_core::actors::stamp::{STAMP_FILE, Stamp};
use mork_core::content::SharedContent;
use mork_tool_support::placing::{self, Partial};

use crate::cache::{Cache, CacheError};
use crate::digest::sha256_hex;
use crate::pin::{FiguresPin, Inventory, LocalFilePin, LocalPackPin, Pin, pack_digest};

fn io(path: &Path, error: &std::io::Error) -> CacheError {
    CacheError::Io(format!("{}: {error}", path.display()))
}

fn stamp_of(inventory: &Inventory) -> String {
    Stamp { manifest: inventory.skelly.manifest.sha256.clone(), asset_packs: inventory.all_packs() }.text()
}

fn collect_relative_files(root: &Path, dir: &Path, out: &mut BTreeSet<String>) -> Result<(), CacheError> {
    let entries = std::fs::read_dir(dir).map_err(|error| io(dir, &error))?;
    for entry in entries {
        let entry = entry.map_err(|error| io(dir, &error))?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(|error| io(&path, &error))?;
        if file_type.is_dir() {
            collect_relative_files(root, &path, out)?;
        } else if file_type.is_file() {
            let stripped =
                path.strip_prefix(root).map_err(|error| CacheError::Io(format!("{}: {error}", path.display())))?;
            let mut segments = Vec::new();
            for component in stripped.components() {
                let Component::Normal(segment) = component else {
                    return Err(CacheError::Io(format!("{}: unexpected path component", path.display())));
                };
                segments.push(
                    segment.to_str().ok_or_else(|| CacheError::Io(format!("{}: non-UTF-8 path", path.display())))?,
                );
            }
            out.insert(segments.join("/"));
        } else {
            return Err(CacheError::Io(format!("{}: unexpected non-regular entry in figure pack", path.display())));
        }
    }
    Ok(())
}

/// Verifies every file of a locally baked uncompressed pack under `figures_dir/<pack_name>` against its pin
/// (exact file set, byte sizes, file sha256s, and combined pack sha256), returning the verified file bytes.
pub fn verify_local_pack(
    pack_name: &str,
    pack_pin: &LocalPackPin,
    figures_dir: &Path,
) -> Result<BTreeMap<String, Vec<u8>>, CacheError> {
    let pack_dir = figures_dir.join(pack_name);
    if !pack_dir.is_dir() {
        return Err(CacheError::Io(format!(
            "{} is missing: run scripts/figures.sh to bake {pack_name}",
            pack_dir.display()
        )));
    }
    let mut on_disk = BTreeSet::new();
    collect_relative_files(&pack_dir, &pack_dir, &mut on_disk)?;
    let mut verified_bytes = BTreeMap::new();
    let mut observed_pin = BTreeMap::new();
    for (rel, expected) in &pack_pin.files {
        let path = pack_dir.join(rel);
        let bytes = std::fs::read(&path).map_err(|error| io(&path, &error))?;
        let got_len = bytes.len() as u64;
        if got_len != expected.bytes {
            return Err(CacheError::Size {
                file: format!("{pack_name}/{rel}"),
                expected: expected.bytes,
                actual: got_len,
            });
        }
        let got_sha = sha256_hex(&bytes);
        if got_sha != expected.sha256 {
            return Err(CacheError::Digest {
                file: format!("{pack_name}/{rel}"),
                expected: expected.sha256.clone(),
                actual: got_sha,
            });
        }
        observed_pin.insert(rel.clone(), LocalFilePin { bytes: got_len, sha256: got_sha });
        verified_bytes.insert(rel.clone(), bytes);
        on_disk.remove(rel);
    }
    if let Some(extra) = on_disk.into_iter().next() {
        return Err(CacheError::Io(format!("{pack_name}: unexpected unpinned file {extra} in {}", pack_dir.display())));
    }
    let got_pack_sha = pack_digest(&observed_pin);
    if got_pack_sha != pack_pin.sha256 {
        return Err(CacheError::Digest {
            file: pack_name.to_owned(),
            expected: pack_pin.sha256.clone(),
            actual: got_pack_sha,
        });
    }
    Ok(verified_bytes)
}

/// Verifies every locally baked figure pack in `figures` under `figures_dir`.
pub fn verify_local_packs(
    figures: &FiguresPin,
    figures_dir: &Path,
) -> Result<BTreeMap<String, BTreeMap<String, Vec<u8>>>, CacheError> {
    let mut out = BTreeMap::new();
    for (pack_name, pack_pin) in &figures.packs {
        out.insert(pack_name.clone(), verify_local_pack(pack_name, pack_pin, figures_dir)?);
    }
    Ok(out)
}

/// Builds the merged manifest placed beside unpacked packs: skelly's cached manifest trimmed to its pinned packs,
/// merged with each verified local figure pack's `manifest.json` (`mork_core::actors::manifest::merge`).
pub fn build_merged_manifest(
    cache: &Cache,
    inventory: &Inventory,
    local_packs: &BTreeMap<String, BTreeMap<String, Vec<u8>>>,
) -> Result<String, CacheError> {
    let manifest_bytes = cache.cached(&inventory.skelly.manifest)?.ok_or_else(|| {
        CacheError::Io(format!("{} is not in the cache: fetch first", inventory.skelly.manifest.file))
    })?;
    let base_text =
        String::from_utf8(manifest_bytes).map_err(|error| CacheError::Io(format!("{MANIFEST_FILE}: {error}")))?;
    let base_packs: Vec<&str> = inventory.skelly.asset_packs.keys().map(String::as_str).collect();
    let mut own_owned: Vec<(&str, String)> = Vec::with_capacity(local_packs.len());
    for (pack_name, files) in local_packs {
        let bytes =
            files.get(MANIFEST_FILE).ok_or_else(|| CacheError::Io(format!("{pack_name}: missing {MANIFEST_FILE}")))?;
        let text = String::from_utf8(bytes.clone())
            .map_err(|error| CacheError::Io(format!("{pack_name}/{MANIFEST_FILE}: {error}")))?;
        own_owned.push((pack_name.as_str(), text));
    }
    let own_refs: Vec<(&str, &str)> = own_owned.iter().map(|(pack, text)| (*pack, text.as_str())).collect();
    manifest::merge(&base_text, &base_packs, &own_refs).map_err(CacheError::Io)
}

fn list_tar_files(pack: &str, archive: &Path, out: &mut BTreeSet<PathBuf>) -> Result<(), CacheError> {
    let output = Command::new("tar")
        .arg("-tzf")
        .arg(archive)
        .output()
        .map_err(|error| CacheError::Tool(format!("tar: {error}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(CacheError::Tool(format!("tar could not list {}: {}: {stderr}", archive.display(), output.status)));
    }
    let listing = String::from_utf8(output.stdout)
        .map_err(|error| CacheError::Tool(format!("tar listing of {} is not UTF-8: {error}", archive.display())))?;
    for line in listing.lines() {
        let trimmed = line.strip_prefix("./").unwrap_or(line);
        if trimmed.is_empty() || trimmed == "." {
            continue;
        }
        let path = Path::new(trimmed);
        let mut parts = path.components();
        let owns = matches!(parts.next(), Some(Component::Normal(first)) if first == pack)
            && parts.all(|part| matches!(part, Component::Normal(_)));
        if !owns {
            return Err(CacheError::Io(format!(
                "asset pack {pack} archive {} holds entry outside {pack}/: {line}",
                archive.display()
            )));
        }
        if !trimmed.ends_with('/') {
            out.insert(path.to_path_buf());
        }
    }
    Ok(())
}

/// Checks every actor kind of `shared` against the merged manifest (`build_merged_manifest`), and checks that
/// every file each kind resolves to (a figure's GLB, a mob's body/clips/mesh, or a doll's rig/parts/things/motions)
/// is present in its pack before anything is unpacked.
pub fn verify_kind_files(
    cache: &Cache,
    inventory: &Inventory,
    local_packs: &BTreeMap<String, BTreeMap<String, Vec<u8>>>,
    shared: &SharedContent,
) -> Result<(), CacheError> {
    let merged_text = build_merged_manifest(cache, inventory, local_packs)?;
    let manifest = Manifest::parse(&merged_text).map_err(CacheError::Io)?;
    let resolved = manifest.kind_files(Path::new(""), shared).map_err(|error| CacheError::Io(error.to_string()))?;

    let mut present = BTreeSet::new();
    for (pack_name, files) in local_packs {
        for rel in files.keys() {
            present.insert(Path::new(pack_name).join(rel));
        }
    }
    for (pack_name, file) in &inventory.skelly.asset_packs {
        let archive = cache.path_of(file);
        list_tar_files(pack_name, &archive, &mut present)?;
    }

    for (kind_key, kind_files) in shared.actors().kinds.keys().zip(resolved) {
        let mut needed: Vec<PathBuf> = Vec::new();
        match kind_files {
            KindFiles::Mob(mob) => needed.extend([mob.body, mob.clips, mob.mesh]),
            KindFiles::Figure(figure) => needed.push(figure.mesh),
            KindFiles::Doll { files, .. } => {
                needed.push(files.rig);
                needed.push(files.things);
                needed.extend(files.parts.into_iter().map(|part| part.mesh));
                needed.extend(files.motions.into_iter().map(|(_, path)| path));
            }
        }
        for path in needed {
            if !present.contains(&path) {
                return Err(CacheError::Io(format!("actor kind {kind_key}: pack lacks {}", path.display())));
            }
        }
    }
    Ok(())
}

/// Unpacks every remote asset pack of `inventory` from `cache`, verifies and copies every locally baked figure
/// pack from `figures_dir`, places the merged manifest beside them, and stamps `dir`; returns `false` when `dir`
/// already holds this exact inventory's stamp.
pub fn unpack_inventory(
    cache: &Cache,
    inventory: &Inventory,
    figures_dir: &Path,
    dir: &Path,
) -> Result<bool, CacheError> {
    let placing_failed = |error: std::io::Error| CacheError::Io(error.to_string());
    let _lock = placing::lock(dir).map_err(placing_failed)?;
    let stamp = stamp_of(inventory);
    if std::fs::read_to_string(dir.join(STAMP_FILE)).is_ok_and(|held| held == stamp) {
        return Ok(false);
    }
    let local_packs = verify_local_packs(&inventory.figures, figures_dir)?;
    let merged = build_merged_manifest(cache, inventory, &local_packs)?;
    let partial = Partial::new(dir).map_err(placing_failed)?;
    for file in inventory.skelly.asset_packs.values() {
        let archive = cache.path_of(file);
        let status = Command::new("tar")
            .arg("-xzf")
            .arg(&archive)
            .arg("-C")
            .arg(partial.path())
            .status()
            .map_err(|error| CacheError::Tool(format!("tar: {error}")))?;
        if !status.success() {
            return Err(CacheError::Tool(format!("tar could not unpack {}: {status}", archive.display())));
        }
    }
    for (pack_name, files) in &local_packs {
        for (rel, bytes) in files {
            let dst = partial.path().join(pack_name).join(rel);
            if let Some(parent) = dst.parent() {
                std::fs::create_dir_all(parent).map_err(|error| io(parent, &error))?;
            }
            std::fs::write(&dst, bytes).map_err(|error| io(&dst, &error))?;
        }
    }
    let placed = partial.path().join(MANIFEST_FILE);
    std::fs::write(&placed, merged).map_err(|error| io(&placed, &error))?;
    let stamped = partial.path().join(STAMP_FILE);
    std::fs::write(&stamped, stamp).map_err(|error| io(&stamped, &error))?;
    partial.place().map_err(placing_failed)?;
    Ok(true)
}

/// Unpacks a remote-only `Pin` (no local figure packs).
pub fn unpack(cache: &Cache, pin: &Pin, dir: &Path) -> Result<bool, CacheError> {
    let inventory = Inventory { skelly: pin.clone(), figures: FiguresPin::default() };
    unpack_inventory(cache, &inventory, Path::new(""), dir)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use mork_core::content::KindModel;
    use mork_test_support::Scratch;

    use super::*;
    use crate::pin::PinnedFile;

    /// A pin of one asset pack holding `p/a.txt` and of `manifest`, both put in a cache under `root`.
    fn pinned(root: &Path, manifest: &[u8]) -> (Cache, Pin) {
        let source = root.join("source");
        std::fs::create_dir_all(source.join("p")).expect("makes the asset pack");
        std::fs::write(source.join("p/a.txt"), b"a").expect("writes the asset pack");
        let archive = root.join("p.tar.gz");
        let status = Command::new("tar").arg("-czf").arg(&archive).arg("-C").arg(&source).arg("p").status();
        assert!(status.expect("tar runs").success());
        let asset_pack = std::fs::read(&archive).expect("reads the archive");
        let file = |name: &str, bytes: &[u8]| PinnedFile { file: name.into(), sha256: sha256_hex(bytes), bytes: None };
        let pin = Pin {
            repository: "o/r".into(),
            tag: "v1".into(),
            commit: "a".repeat(40),
            manifest: file("manifest.json", manifest),
            asset_packs: BTreeMap::from([("p".to_owned(), file("p.tar.gz", &asset_pack))]),
        };
        let cache = Cache::new(root.join("cache"));
        cache.ensure(&pin.manifest, || Ok(manifest.to_vec())).expect("caches the manifest");
        cache.ensure(&pin.asset_packs["p"], || Ok(asset_pack)).expect("caches the asset pack");
        (cache, pin)
    }

    /// A release manifest with an entry of the pinned asset pack `p` and one of another asset pack in each list read.
    fn release_manifest(id: &str) -> String {
        let entry = |asset_pack: &str| format!(r#"{{"id": "{id}", "pack": "{asset_pack}"}}"#);
        let (pinned, other) = (entry("p"), entry("x"));
        format!(
            r#"{{"_doc": "the release", "models": [{pinned}, {other}], "dolls": [{other}], "motions": [{pinned}]}}"#
        )
    }

    #[test]
    fn the_pinned_manifest_is_placed_trimmed_beside_the_packs_and_a_new_one_unpacks_again() {
        let root = Scratch::new("unpack-manifest");
        let dir = root.path().join("assets");
        let (cache, pin) = pinned(root.path(), release_manifest("one").as_bytes());
        assert!(unpack(&cache, &pin, &dir).expect("unpacks"));
        assert_eq!(std::fs::read(dir.join("p/a.txt")).expect("the asset pack is unpacked"), b"a");
        let placed = std::fs::read_to_string(dir.join(MANIFEST_FILE)).expect("the manifest is placed");
        let pinned_one = serde_json::json!([{"id": "one", "pack": "p"}]);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&placed).expect("JSON"),
            serde_json::json!({"models": pinned_one, "dolls": [], "motions": pinned_one}),
            "the pinned manifest's lists, with the pinned asset pack's entries alone"
        );
        assert!(std::fs::read_to_string(dir.join(STAMP_FILE)).expect("stamped").contains(&pin.manifest.sha256));
        assert!(!unpack(&cache, &pin, &dir).expect("is kept"), "the same pin is unpacked once");
        let (cache, pin) = pinned(root.path(), release_manifest("two").as_bytes());
        assert!(unpack(&cache, &pin, &dir).expect("unpacks again"), "another manifest is another folder");
        assert!(std::fs::read_to_string(dir.join(MANIFEST_FILE)).expect("placed").contains("\"two\""));
    }

    #[test]
    fn two_unpacks_into_one_folder_at_once_unpack_it_once_and_leave_it_whole() {
        let root = Scratch::new("unpack-race");
        let dir = root.path().join("assets");
        let (cache, pin) = pinned(root.path(), release_manifest("one").as_bytes());
        let unpacked: Vec<bool> = std::thread::scope(|scope| {
            let unpacks: Vec<_> = (0..4).map(|_| scope.spawn(|| unpack(&cache, &pin, &dir))).collect();
            unpacks.into_iter().map(|unpack| unpack.join().expect("joins").expect("unpacks")).collect()
        });
        assert_eq!(unpacked.iter().filter(|&&made| made).count(), 1, "one unpacks, the others find it stamped");
        assert_eq!(std::fs::read(dir.join("p/a.txt")).expect("the asset pack is whole"), b"a");
        assert!(std::fs::read_to_string(dir.join(STAMP_FILE)).expect("stamped").contains(&pin.manifest.sha256));
        assert!(!dir.with_added_extension("partial").exists(), "no half-made folder is left");
    }

    #[test]
    fn a_dotted_folder_is_locked_and_made_beside_by_its_whole_name() {
        let root = Scratch::new("unpack-dotted");
        let dir = root.path().join("art.v2");
        let sibling = root.path().join("art.partial");
        std::fs::create_dir_all(&sibling).expect("makes a sibling named by the stem");
        std::fs::write(sibling.join("kept"), b"kept").expect("writes into it");
        let (cache, pin) = pinned(root.path(), release_manifest("one").as_bytes());
        assert!(unpack(&cache, &pin, &dir).expect("unpacks"));
        assert_eq!(std::fs::read(dir.join("p/a.txt")).expect("the asset pack is unpacked"), b"a");
        assert_eq!(std::fs::read(sibling.join("kept")).expect("the sibling is left alone"), b"kept");
        assert!(root.path().join("art.v2.lock").is_file(), "the lock is named by the whole name");
        assert!(!root.path().join("art.lock").exists(), "no lock is named by the stem");
        assert!(!root.path().join("art.v2.partial").exists(), "no half-made folder is left");
    }

    fn write_local_pack(figures_dir: &Path, pack: &str, files: &[(&str, &[u8])]) -> FiguresPin {
        let pack_dir = figures_dir.join(pack);
        let _ = std::fs::remove_dir_all(&pack_dir);
        let mut pinned_files = BTreeMap::new();
        for &(rel, bytes) in files {
            let path = pack_dir.join(rel);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
            std::fs::write(&path, bytes).expect("write");
            pinned_files.insert(rel.to_owned(), LocalFilePin { bytes: bytes.len() as u64, sha256: sha256_hex(bytes) });
        }
        let sha256 = pack_digest(&pinned_files);
        FiguresPin { packs: BTreeMap::from([(pack.to_owned(), LocalPackPin { files: pinned_files, sha256 })]) }
    }

    fn build_skelly_fixture(root: &Path) -> (Cache, Pin) {
        let source = root.join("source");
        std::fs::create_dir_all(source.join("p/actors")).expect("mkdir p");
        std::fs::write(source.join("p/actors/mob.body.json"), b"{}").expect("body");
        std::fs::write(source.join("p/actors/mob.clips.json"), b"{}").expect("clips");
        std::fs::write(source.join("p/actors/mob.glb"), b"mob").expect("glb");
        let archive = root.join("p.tar.gz");
        assert!(
            Command::new("tar")
                .arg("-czf")
                .arg(&archive)
                .arg("-C")
                .arg(&source)
                .arg("p")
                .status()
                .expect("tar")
                .success()
        );
        let archive_bytes = std::fs::read(&archive).expect("read tar");
        let skelly_manifest = br#"{
            "models": [{"id": "mob", "kind": "mob", "pack": "p", "path": "actors/mob.glb", "body": "actors/mob.body.json", "clips": "actors/mob.clips.json"}],
            "dolls": [],
            "motions": []
        }"#;
        let file = |name: &str, bytes: &[u8]| PinnedFile { file: name.into(), sha256: sha256_hex(bytes), bytes: None };
        let skelly = Pin {
            repository: "o/r".into(),
            tag: "v1".into(),
            commit: "a".repeat(40),
            manifest: file("manifest.json", skelly_manifest),
            asset_packs: BTreeMap::from([("p".to_owned(), file("p.tar.gz", &archive_bytes))]),
        };
        let cache = Cache::new(root.join("cache"));
        cache.ensure(&skelly.manifest, || Ok(skelly_manifest.to_vec())).expect("cache manifest");
        cache.ensure(&skelly.asset_packs["p"], || Ok(archive_bytes)).expect("cache p");
        (cache, skelly)
    }

    fn build_content_fixture(root: &Path, inventory: &Inventory) -> SharedContent {
        let content_dir = root.join("content");
        std::fs::create_dir_all(&content_dir).expect("mkdir content");
        for entry in std::fs::read_dir(mork_test_support::content::compiled("test")).expect("read test content") {
            let entry = entry.expect("entry");
            if entry.file_type().expect("type").is_file() {
                std::fs::copy(entry.path(), content_dir.join(entry.file_name())).expect("copy content file");
            }
        }
        let mut actors: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(content_dir.join("actors.json")).expect("actors"))
                .expect("actors json");
        let kinds = actors["kinds"].as_object_mut().expect("kinds map");
        let keys: Vec<String> = kinds.keys().cloned().collect();
        for (idx, key) in keys.iter().enumerate() {
            let model = if idx == 0 { "p/mob" } else { "mork.figures/hero" };
            kinds.get_mut(key).expect("kind")["model"] = serde_json::Value::String(model.to_owned());
        }
        std::fs::write(content_dir.join("actors.json"), serde_json::to_string(&actors).expect("ser actors"))
            .expect("write actors");
        std::fs::write(content_dir.join("dolls.json"), r#"{"kinds":{}}"#).expect("write dolls");
        let assets_json = serde_json::json!({
            "release": "v1",
            "manifest": inventory.skelly.manifest.sha256,
            "asset_packs": inventory.all_packs(),
        });
        std::fs::write(content_dir.join("assets.json"), serde_json::to_string(&assets_json).expect("ser assets"))
            .expect("write assets");
        SharedContent::load(&content_dir).expect("modified test content loads")
    }

    #[test]
    fn combined_inventory_fetch_and_stamp_invalidation() {
        let root = Scratch::new("combined-inventory");
        let (cache, skelly) = build_skelly_fixture(root.path());

        let figures_dir = root.path().join("figures");
        let fig_manifest = br#"{"dolls":[],"models":[{"id":"hero","kind":"figure","pack":"mork.figures","path":"assets/hero.glb"}],"motions":[]}"#;
        let figures = write_local_pack(
            &figures_dir,
            "mork.figures",
            &[("manifest.json", fig_manifest), ("assets/hero.glb", b"glb-v1")],
        );
        let inventory = Inventory::new(skelly.clone(), figures).expect("combined inventory");
        let shared = build_content_fixture(root.path(), &inventory);
        inventory.agrees_with(shared.assets()).expect("inventory agrees with content");

        // Fetch verification passes against merged manifest and verifies every kind's files exist in its pack.
        let verified = verify_local_packs(&inventory.figures, &figures_dir).expect("verify local packs");
        verify_kind_files(&cache, &inventory, &verified, &shared).expect("all kind files exist");

        // A figure manifest naming a GLB absent from its pack is refused by name at fetch time.
        let broken_manifest = br#"{"dolls":[],"models":[{"id":"hero","kind":"figure","pack":"mork.figures","path":"assets/missing.glb"}],"motions":[]}"#;
        let broken_figures = write_local_pack(&figures_dir, "mork.figures", &[("manifest.json", broken_manifest)]);
        let broken_inv = Inventory::new(skelly.clone(), broken_figures).expect("inventory");
        let broken_verified = verify_local_packs(&broken_inv.figures, &figures_dir).expect("local pin valid");
        let err =
            verify_kind_files(&cache, &broken_inv, &broken_verified, &shared).expect_err("missing GLB must be refused");
        assert!(err.to_string().contains("pack lacks mork.figures/assets/missing.glb"), "{err}");

        // A manifest path using a backslash does not match a slash-separated file as opened on Unix.
        #[cfg(unix)]
        {
            let slash_manifest = br#"{"dolls":[],"models":[{"id":"hero","kind":"figure","pack":"mork.figures","path":"assets\\hero.glb"}],"motions":[]}"#;
            let slash_figures = write_local_pack(
                &figures_dir,
                "mork.figures",
                &[("manifest.json", slash_manifest), ("assets/hero.glb", b"glb-v1")],
            );
            let slash_inv = Inventory::new(skelly.clone(), slash_figures).expect("inventory");
            let slash_verified = verify_local_packs(&slash_inv.figures, &figures_dir).expect("local pin valid");
            let err = verify_kind_files(&cache, &slash_inv, &slash_verified, &shared)
                .expect_err("backslash path must not match slash path on Unix");
            assert!(err.to_string().contains(r"pack lacks mork.figures/assets\hero.glb"), "{err}");
        }

        // A remote archive pinned for pack `p` must not hold entries outside `p/` (even supplying a missing file of another pack).
        {
            let rogue_src = root.path().join("rogue-source");
            std::fs::create_dir_all(rogue_src.join("p/actors")).expect("mkdir p");
            std::fs::create_dir_all(rogue_src.join("mork.figures/assets")).expect("mkdir rogue pack");
            std::fs::write(rogue_src.join("p/actors/mob.body.json"), b"{}").expect("body");
            std::fs::write(rogue_src.join("p/actors/mob.clips.json"), b"{}").expect("clips");
            std::fs::write(rogue_src.join("p/actors/mob.glb"), b"mob").expect("glb");
            std::fs::write(rogue_src.join("mork.figures/assets/missing.glb"), b"spoof").expect("spoof");
            let rogue_archive = root.path().join("p-rogue.tar.gz");
            assert!(
                Command::new("tar")
                    .arg("-czf")
                    .arg(&rogue_archive)
                    .arg("-C")
                    .arg(&rogue_src)
                    .arg("p")
                    .arg("mork.figures")
                    .status()
                    .expect("tar")
                    .success()
            );
            let rogue_bytes = std::fs::read(&rogue_archive).expect("read rogue tar");
            let mut rogue_skelly = skelly.clone();
            let rogue_pin = PinnedFile { file: "p-rogue.tar.gz".into(), sha256: sha256_hex(&rogue_bytes), bytes: None };
            cache.ensure(&rogue_pin, || Ok(rogue_bytes)).expect("cache rogue");
            rogue_skelly.asset_packs.insert("p".to_owned(), rogue_pin);
            let rogue_figures = write_local_pack(&figures_dir, "mork.figures", &[("manifest.json", broken_manifest)]);
            let rogue_inv = Inventory::new(rogue_skelly, rogue_figures).expect("rogue inventory");
            let rogue_verified = verify_local_packs(&rogue_inv.figures, &figures_dir).expect("local pin valid");
            let err = verify_kind_files(&cache, &rogue_inv, &rogue_verified, &shared)
                .expect_err("archive entry outside its own pack must be refused");
            assert!(err.to_string().contains("outside p/"), "{err}");
        }

        // Restore good pack, verify modified byte on disk is refused, then unpack and test stamp invalidation.
        let figures_v1 = write_local_pack(
            &figures_dir,
            "mork.figures",
            &[("manifest.json", fig_manifest), ("assets/hero.glb", b"glb-v1")],
        );
        let inv_v1 = Inventory::new(skelly.clone(), figures_v1).expect("inv v1");
        std::fs::write(figures_dir.join("mork.figures/assets/hero.glb"), b"glb-XX").expect("tamper");
        assert!(
            matches!(verify_local_packs(&inv_v1.figures, &figures_dir), Err(CacheError::Digest { .. })),
            "tampered figure byte must be refused"
        );
        std::fs::write(figures_dir.join("mork.figures/assets/hero.glb"), b"glb-v1").expect("restore");

        let unpacked = root.path().join("assets");
        assert!(unpack_inventory(&cache, &inv_v1, &figures_dir, &unpacked).expect("unpacks v1"));
        assert_eq!(std::fs::read(unpacked.join("mork.figures/assets/hero.glb")).expect("copied"), b"glb-v1");
        assert!(
            Manifest::load(&unpacked)
                .expect("merged manifest loads")
                .resolve(&KindModel::try_from("mork.figures/hero".to_owned()).expect("model"))
                .is_ok()
        );
        assert!(!unpack_inventory(&cache, &inv_v1, &figures_dir, &unpacked).expect("kept when unchanged"));

        // Changing a figure byte and updating its pin invalidates the stamp and unpacks anew.
        let figures_v2 = write_local_pack(
            &figures_dir,
            "mork.figures",
            &[("manifest.json", fig_manifest), ("assets/hero.glb", b"glb-v2-longer")],
        );
        let inv_v2 = Inventory::new(skelly, figures_v2).expect("inv v2");
        assert!(unpack_inventory(&cache, &inv_v2, &figures_dir, &unpacked).expect("re-unpacks on figure change"));
        assert_eq!(std::fs::read(unpacked.join("mork.figures/assets/hero.glb")).expect("updated"), b"glb-v2-longer");
    }
}
