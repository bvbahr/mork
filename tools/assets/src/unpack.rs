//! The packs unpacked into a folder the client loads from, with the release's manifest beside them:
//! the core reads plain files, so the archives the pin verifies are opened once here, not by every
//! client start, and the core finds every kind's files through the manifest
//! (`mork_core::actors::manifest`).

use std::path::Path;
use std::process::Command;

use mork_core::actors::manifest::MANIFEST_FILE;

use crate::cache::{Cache, CacheError};
use crate::pin::Pin;

/// Names what a folder was unpacked from, so a folder from another pin is never taken for this one.
const STAMP: &str = ".unpacked";

fn io(path: &Path, error: &std::io::Error) -> CacheError {
    CacheError::Io(format!("{}: {error}", path.display()))
}

/// What the stamp of a folder unpacked from `pin` says: the manifest's digest and every pack's.
fn stamp_of(pin: &Pin) -> String {
    pin.files().fold(String::new(), |stamp, (name, file)| stamp + name + " " + &file.sha256 + "\n")
}

/// Unpacks every pack of `pin`, which must already be in `cache` with its manifest, into `dir`, and
/// places the manifest beside them; false when `dir` already holds them. The folder is made beside
/// `dir` and renamed into place, so a reader never sees half of it.
pub fn unpack(cache: &Cache, pin: &Pin, dir: &Path) -> Result<bool, CacheError> {
    let stamp = stamp_of(pin);
    if std::fs::read_to_string(dir.join(STAMP)).is_ok_and(|held| held == stamp) {
        return Ok(false);
    }
    let partial = dir.with_extension("partial");
    let _ = std::fs::remove_dir_all(&partial);
    std::fs::create_dir_all(&partial).map_err(|error| io(&partial, &error))?;
    for file in pin.packs.values() {
        let archive = cache.path_of(file);
        let status = Command::new("tar")
            .arg("-xzf")
            .arg(&archive)
            .arg("-C")
            .arg(&partial)
            .status()
            .map_err(|error| CacheError::Tool(format!("tar: {error}")))?;
        if !status.success() {
            return Err(CacheError::Tool(format!("tar could not unpack {}: {status}", archive.display())));
        }
    }
    // Read through the cache, which checks the digest, so the placed copy is the pinned one.
    let manifest = cache
        .cached(&pin.manifest)?
        .ok_or_else(|| CacheError::Io(format!("{} is not in the cache: fetch first", pin.manifest.file)))?;
    let placed = partial.join(MANIFEST_FILE);
    std::fs::write(&placed, manifest).map_err(|error| io(&placed, &error))?;
    std::fs::write(partial.join(STAMP), stamp).map_err(|error| io(&partial, &error))?;
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|error| io(dir, &error))?;
    }
    std::fs::rename(&partial, dir).map_err(|error| io(dir, &error))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use super::*;
    use crate::digest::sha256_hex;
    use crate::pin::PinnedFile;

    fn scratch(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("mork-unpack-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("makes the scratch folder");
        root
    }

    /// A pin of one pack holding `p/a.txt` and of `manifest`, both put in a cache under `root`.
    fn pinned(root: &Path, manifest: &[u8]) -> (Cache, Pin) {
        let source = root.join("source");
        std::fs::create_dir_all(source.join("p")).expect("makes the pack");
        std::fs::write(source.join("p/a.txt"), b"a").expect("writes the pack");
        let archive = root.join("p.tar.gz");
        let status = Command::new("tar").arg("-czf").arg(&archive).arg("-C").arg(&source).arg("p").status();
        assert!(status.expect("tar runs").success());
        let pack = std::fs::read(&archive).expect("reads the archive");
        let file = |name: &str, bytes: &[u8]| PinnedFile { file: name.into(), sha256: sha256_hex(bytes) };
        let pin = Pin {
            repository: "o/r".into(),
            tag: "v1".into(),
            commit: "a".repeat(40),
            manifest: file("manifest.json", manifest),
            packs: BTreeMap::from([("p".to_owned(), file("p.tar.gz", &pack))]),
        };
        let cache = Cache::new(root.join("cache"));
        cache.ensure(&pin.manifest, || Ok(manifest.to_vec())).expect("caches the manifest");
        cache.ensure(&pin.packs["p"], || Ok(pack)).expect("caches the pack");
        (cache, pin)
    }

    #[test]
    fn the_pinned_manifest_is_placed_beside_the_packs_and_a_new_one_unpacks_again() {
        let root = scratch("manifest");
        let dir = root.join("assets");
        let (cache, pin) = pinned(&root, b"{\"one\":1}");
        assert!(unpack(&cache, &pin, &dir).expect("unpacks"));
        assert_eq!(std::fs::read(dir.join("p/a.txt")).expect("the pack is unpacked"), b"a");
        let placed = std::fs::read(dir.join(MANIFEST_FILE)).expect("the manifest is placed");
        assert_eq!(sha256_hex(&placed), pin.manifest.sha256);
        assert!(!unpack(&cache, &pin, &dir).expect("is kept"), "the same pin is unpacked once");
        let (cache, pin) = pinned(&root, b"{\"two\":2}");
        assert!(unpack(&cache, &pin, &dir).expect("unpacks again"), "another manifest is another folder");
        assert_eq!(std::fs::read(dir.join(MANIFEST_FILE)).expect("placed"), b"{\"two\":2}");
    }
}
