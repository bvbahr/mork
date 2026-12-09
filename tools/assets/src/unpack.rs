//! The asset packs unpacked into a folder the client loads from, with the release's manifest beside them,
//! trimmed to the pinned asset packs (`mork_core::actors::manifest::trim`): the core reads plain files, so the
//! archives the pin verifies are opened once here, not by every client start, and the core finds every
//! kind's files through the manifest.

use std::path::Path;
use std::process::Command;

use mork_core::actors::manifest::{self, MANIFEST_FILE};
use mork_tool_support::placing::{self, Partial};

use crate::cache::{Cache, CacheError};
use crate::pin::Pin;

/// Names what a folder was unpacked from, so a folder from another pin is never taken for this one.
const STAMP: &str = ".unpacked";

fn io(path: &Path, error: &std::io::Error) -> CacheError {
    CacheError::Io(format!("{}: {error}", path.display()))
}

/// How the folder is laid out, first in its stamp, so a folder this tool laid out otherwise is unpacked again: a
/// change to what is placed beside the asset packs changes this line.
const LAYOUT: &str = "layout: the asset packs, and the manifest trimmed to them\n";

/// What the stamp of a folder unpacked from `pin` says: its layout, the pinned manifest's digest and every asset
/// pack's.
fn stamp_of(pin: &Pin) -> String {
    pin.files().fold(LAYOUT.to_owned(), |stamp, (name, file)| stamp + name + " " + &file.sha256 + "\n")
}

/// Unpacks every asset pack of `pin`, which must already be in `cache` with its manifest, into `dir`, and
/// places the manifest beside them; false when `dir` already holds them. The folder is made beside
/// `dir` and renamed into place, so a reader never sees half of it. An exclusive lock on `<dir>.lock`, held
/// from the stamp's check to the rename, makes a second unpack into the same folder wait for the first and
/// then find the folder stamped, so two never make the same half-made folder at once (`mork_tool_support::placing`).
pub fn unpack(cache: &Cache, pin: &Pin, dir: &Path) -> Result<bool, CacheError> {
    let placing_failed = |error: std::io::Error| CacheError::Io(error.to_string());
    let _lock = placing::lock(dir).map_err(placing_failed)?;
    let stamp = stamp_of(pin);
    if std::fs::read_to_string(dir.join(STAMP)).is_ok_and(|held| held == stamp) {
        return Ok(false);
    }
    let partial = Partial::new(dir).map_err(placing_failed)?;
    for file in pin.asset_packs.values() {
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
    // Read through the cache, which checks the digest, so the placed copy is the pinned one, trimmed to the pinned
    // asset packs; the stamp names the pinned digest.
    let manifest = cache
        .cached(&pin.manifest)?
        .ok_or_else(|| CacheError::Io(format!("{} is not in the cache: fetch first", pin.manifest.file)))?;
    let manifest = String::from_utf8(manifest).map_err(|error| CacheError::Io(format!("{MANIFEST_FILE}: {error}")))?;
    let asset_packs: Vec<&str> = pin.asset_packs.keys().map(String::as_str).collect();
    let trimmed = manifest::trim(&manifest, &asset_packs).map_err(CacheError::Io)?;
    let placed = partial.path().join(MANIFEST_FILE);
    std::fs::write(&placed, trimmed).map_err(|error| io(&placed, &error))?;
    let stamped = partial.path().join(STAMP);
    std::fs::write(&stamped, stamp).map_err(|error| io(&stamped, &error))?;
    partial.place().map_err(placing_failed)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use mork_test_support::Scratch;

    use super::*;
    use crate::digest::sha256_hex;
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
        let file = |name: &str, bytes: &[u8]| PinnedFile { file: name.into(), sha256: sha256_hex(bytes) };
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
        assert!(std::fs::read_to_string(dir.join(STAMP)).expect("stamped").contains(&pin.manifest.sha256));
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
        assert!(std::fs::read_to_string(dir.join(STAMP)).expect("stamped").contains(&pin.manifest.sha256));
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
}
