use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

use mork_core::folders;

use crate::digest::sha256_hex;
use crate::pin::{Pin, PinnedFile, UalPin};

#[derive(Debug)]
pub enum CacheError {
    Io(String),
    /// A download or a cached file whose byte length is not the pinned one.
    Size {
        file: String,
        expected: u64,
        actual: u64,
    },
    /// A download or a cached file whose bytes are not the pinned ones.
    Digest {
        file: String,
        expected: String,
        actual: String,
    },
    /// `curl` or `git` failed or is missing.
    Tool(String),
    /// The tag points somewhere other than the pinned commit.
    Moved {
        tag: String,
        pinned: String,
        actual: String,
    },
}

impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(why) | Self::Tool(why) => f.write_str(why),
            Self::Size { file, expected, actual } => {
                write!(f, "{file} has {actual} bytes, the pin says {expected}")
            }
            Self::Digest { file, expected, actual } => {
                write!(f, "{file} has sha256 {actual}, the pin says {expected}")
            }
            Self::Moved { tag, pinned, actual } => {
                write!(f, "tag {tag} points at {actual}, the pin says {pinned}")
            }
        }
    }
}

impl std::error::Error for CacheError {}

fn io(path: &Path, error: &std::io::Error) -> CacheError {
    CacheError::Io(format!("{}: {error}", path.display()))
}

/// Verified downloads, keyed by digest: a file's place names its content, so a hit needs no
/// network and a different release never overwrites another's files.
pub struct Cache {
    root: PathBuf,
}

impl Cache {
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// `MORK_CACHE`, else the user's cache of mork's files (`mork_core::folders::cache_folder`); none
    /// when the environment names no place, because a guess inside the working folder would litter
    /// the repo.
    #[must_use]
    pub fn default_root() -> Option<PathBuf> {
        std::env::var_os("MORK_CACHE")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(folders::cache_folder)
    }

    #[must_use]
    pub fn path_of(&self, file: &PinnedFile) -> PathBuf {
        self.root.join(&file.sha256).join(&file.file)
    }

    /// The cached file's bytes, if it is cached and still has its digest.
    pub fn cached(&self, file: &PinnedFile) -> Result<Option<Vec<u8>>, CacheError> {
        let path = self.path_of(file);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(io(&path, &error)),
        };
        verify(file, &bytes)?;
        Ok(Some(bytes))
    }

    /// The pinned file's bytes: from the cache, or from `download` and then cached. Bytes that do
    /// not have the pinned digest are never stored, and a cached file that no longer has it is
    /// fetched again: the cache holds nothing that cannot be regenerated.
    pub fn ensure(
        &self,
        file: &PinnedFile,
        download: impl FnOnce() -> Result<Vec<u8>, CacheError>,
    ) -> Result<Vec<u8>, CacheError> {
        match self.cached(file) {
            Ok(Some(bytes)) => return Ok(bytes),
            Ok(None) | Err(CacheError::Digest { .. } | CacheError::Size { .. }) => {}
            Err(error) => return Err(error),
        }
        let bytes = download()?;
        verify(file, &bytes)?;
        let path = self.path_of(file);
        let folder = path.parent().unwrap_or(&self.root);
        std::fs::create_dir_all(folder).map_err(|error| io(folder, &error))?;
        // Written beside its place under a name of this process's own, and renamed in, so neither
        // a reader nor a second fetcher ever sees half a file.
        let partial = path.with_file_name(format!("{}.{}.partial", file.file, std::process::id()));
        let stored = std::fs::write(&partial, &bytes)
            .map_err(|error| io(&partial, &error))
            .and_then(|()| std::fs::rename(&partial, &path).map_err(|error| io(&path, &error)));
        if stored.is_err() {
            // Best effort: a leftover would only be clutter, and the error already says what failed.
            let _ = std::fs::remove_file(&partial);
        }
        stored?;
        Ok(bytes)
    }
}

fn verify(file: &PinnedFile, bytes: &[u8]) -> Result<(), CacheError> {
    if let Some(expected) = file.bytes {
        let actual = bytes.len() as u64;
        if actual != expected {
            return Err(CacheError::Size { file: file.file.clone(), expected, actual });
        }
    }
    let actual = sha256_hex(bytes);
    if actual == file.sha256 {
        Ok(())
    } else {
        Err(CacheError::Digest { file: file.file.clone(), expected: file.sha256.clone(), actual })
    }
}

/// Downloads `url` with curl.
pub fn download_url(url: &str) -> Result<Vec<u8>, CacheError> {
    let output = Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--location", "--retry", "3", "--max-time", "300", url])
        .output()
        .map_err(|error| CacheError::Tool(format!("curl: {error}")))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(CacheError::Tool(format!("downloading {url}: {}", String::from_utf8_lossy(&output.stderr).trim())))
    }
}

/// Downloads `file` of the pinned release with curl.
pub fn download(pin: &Pin, file: &PinnedFile) -> Result<Vec<u8>, CacheError> {
    download_url(&pin.url(file))
}

/// Downloads `file` of the pinned UAL release with curl.
pub fn download_ual(pin: &UalPin, file: &PinnedFile) -> Result<Vec<u8>, CacheError> {
    download_url(&pin.url(file))
}

/// Ensures every file named by `pin` is cached and verified by byte length and digest, returning each
/// file's cached path keyed by its name in `pin`.
pub fn ensure_ual(
    cache: &Cache,
    pin: &UalPin,
    mut fetch: impl FnMut(&PinnedFile) -> Result<Vec<u8>, CacheError>,
) -> Result<BTreeMap<String, PathBuf>, CacheError> {
    let mut paths = BTreeMap::new();
    for (name, file) in &pin.files {
        cache.ensure(file, || fetch(file))?;
        paths.insert(name.clone(), cache.path_of(file));
    }
    Ok(paths)
}

/// Fails unless the pinned tag still points at the pinned commit on the remote.
pub fn verify_tag(pin: &Pin) -> Result<(), CacheError> {
    let url = format!("https://github.com/{}.git", pin.repository);
    let tag = format!("refs/tags/{}", pin.tag);
    let output = Command::new("git")
        .args(["ls-remote", &url, &tag, &format!("{tag}^{{}}")])
        .output()
        .map_err(|error| CacheError::Tool(format!("git: {error}")))?;
    if !output.status.success() {
        return Err(CacheError::Tool(format!(
            "git ls-remote {url}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let listing = String::from_utf8_lossy(&output.stdout);
    let actual =
        commit_of_tag(&listing, &tag).ok_or_else(|| CacheError::Tool(format!("{url} has no tag {}", pin.tag)))?;
    if actual == pin.commit {
        Ok(())
    } else {
        Err(CacheError::Moved { tag: pin.tag.clone(), pinned: pin.commit.clone(), actual })
    }
}

/// The commit a tag names in `git ls-remote` output: the peeled entry of an annotated tag, else the tag's own.
fn commit_of_tag(listing: &str, tag: &str) -> Option<String> {
    let peeled = format!("{tag}^{{}}");
    let find = |reference: &str| {
        listing.lines().find_map(|line| {
            let (commit, name) = line.split_once('\t')?;
            (name == reference).then(|| commit.to_owned())
        })
    };
    find(&peeled).or_else(|| find(tag))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mork_test_support::Scratch;

    fn file_with(bytes: &[u8]) -> PinnedFile {
        PinnedFile { file: "f.bin".into(), sha256: sha256_hex(bytes), bytes: None }
    }

    /// A folder of the test's own, and in it a cache whose root is not there yet.
    fn scratch(name: &str) -> (Scratch, Cache) {
        let folder = Scratch::new(&format!("assets-{name}"));
        let cache = Cache::new(folder.join("cache"));
        (folder, cache)
    }

    #[test]
    fn a_download_is_verified_stored_by_digest_and_not_fetched_twice() {
        let (_folder, cache) = scratch("hit");
        let file = file_with(b"payload");
        let first = cache.ensure(&file, || Ok(b"payload".to_vec())).expect("downloads");
        assert_eq!(first, b"payload");
        assert!(cache.path_of(&file).starts_with(cache.root.join(&file.sha256)));
        let second = cache.ensure(&file, || panic!("the cache should answer")).expect("hits");
        assert_eq!(second, b"payload");
    }

    #[test]
    fn a_download_with_the_wrong_digest_is_refused_and_not_stored() {
        let (_folder, cache) = scratch("bad");
        let file = file_with(b"payload");
        let result = cache.ensure(&file, || Ok(b"tampered".to_vec()));
        assert!(matches!(result, Err(CacheError::Digest { .. })));
        assert_eq!(cache.cached(&file).expect("reads"), None);
    }

    #[test]
    fn a_cached_file_that_changed_on_disk_is_caught_and_fetched_again() {
        let (_folder, cache) = scratch("rot");
        let file = file_with(b"payload");
        cache.ensure(&file, || Ok(b"payload".to_vec())).expect("downloads");
        std::fs::write(cache.path_of(&file), b"rotten").expect("writes");
        assert!(matches!(cache.cached(&file), Err(CacheError::Digest { .. })));
        assert_eq!(cache.ensure(&file, || Ok(b"payload".to_vec())).expect("repairs"), b"payload");
        assert_eq!(cache.cached(&file).expect("reads"), Some(b"payload".to_vec()));
    }

    #[test]
    fn an_annotated_tag_is_read_through_its_peeled_commit() {
        let listing = "1111\trefs/tags/v1\n2222\trefs/tags/v1^{}\n";
        assert_eq!(commit_of_tag(listing, "refs/tags/v1").as_deref(), Some("2222"));
        assert_eq!(commit_of_tag("3333\trefs/tags/v1\n", "refs/tags/v1").as_deref(), Some("3333"));
        assert_eq!(commit_of_tag("", "refs/tags/v1"), None);
    }

    #[test]
    fn ual_cache_verifies_and_refuses_corrupt() {
        let (_folder, cache) = scratch("ual");
        let a_bytes = b"ual-one-payload";
        let b_bytes = b"ual-two-payload!";
        let pin = UalPin {
            repository: "bvbahr/mork".into(),
            tag: "ual-source-1".into(),
            files: BTreeMap::from([
                (
                    "ual1".into(),
                    PinnedFile {
                        file: "UAL1.glb".into(),
                        sha256: sha256_hex(a_bytes),
                        bytes: Some(a_bytes.len() as u64),
                    },
                ),
                (
                    "ual2".into(),
                    PinnedFile {
                        file: "UAL2.glb".into(),
                        sha256: sha256_hex(b_bytes),
                        bytes: Some(b_bytes.len() as u64),
                    },
                ),
            ]),
        };

        // Wrong byte length download is refused and not stored.
        let bad_size = ensure_ual(&cache, &pin, |_| Ok(b"short".to_vec())).expect_err("wrong size");
        assert!(matches!(bad_size, CacheError::Size { expected: 15, actual: 5, .. }), "{bad_size}");
        assert_eq!(cache.cached(&pin.files["ual1"]).expect("reads"), None);

        // Same-length wrong-digest download is refused and not stored.
        let bad_digest = ensure_ual(&cache, &pin, |_| Ok(b"ual-one-CORRUPT".to_vec())).expect_err("wrong digest");
        assert!(matches!(bad_digest, CacheError::Digest { .. }), "{bad_digest}");
        assert_eq!(cache.cached(&pin.files["ual1"]).expect("reads"), None);

        // Valid download caches both and returns verified paths; second call hits cache without fetching.
        let mut calls = 0usize;
        let paths = ensure_ual(&cache, &pin, |file| {
            calls += 1;
            Ok(if file.file == "UAL1.glb" { a_bytes.to_vec() } else { b_bytes.to_vec() })
        })
        .expect("downloads");
        assert_eq!(calls, 2);
        assert_eq!(paths["ual1"], cache.path_of(&pin.files["ual1"]));
        assert_eq!(paths["ual2"], cache.path_of(&pin.files["ual2"]));
        let hit = ensure_ual(&cache, &pin, |_| panic!("cache hit must not fetch")).expect("cache hit");
        assert_eq!(hit, paths);

        // Corrupted cached file (wrong size and wrong digest) is caught on read and repaired on ensure.
        std::fs::write(&paths["ual1"], b"trunc").expect("corrupts size");
        assert!(matches!(cache.cached(&pin.files["ual1"]), Err(CacheError::Size { .. })));
        std::fs::write(&paths["ual2"], b"ual-two-CORRUPT!").expect("corrupts digest");
        assert!(matches!(cache.cached(&pin.files["ual2"]), Err(CacheError::Digest { .. })));
        let repaired = ensure_ual(&cache, &pin, |file| {
            Ok(if file.file == "UAL1.glb" { a_bytes.to_vec() } else { b_bytes.to_vec() })
        })
        .expect("repairs both");
        assert_eq!(repaired, paths);
        assert_eq!(cache.cached(&pin.files["ual1"]).expect("reads"), Some(a_bytes.to_vec()));
        assert_eq!(cache.cached(&pin.files["ual2"]).expect("reads"), Some(b_bytes.to_vec()));
    }
}
