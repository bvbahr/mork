//! The client's content cache (slice/cache, DESIGN part 4): shared content kept as the payload of its
//! one load (`SharedContent`), one file per entry, keyed by the full digest and the protocol digest it
//! is laid out for, each server's content apart from every other's. Every content load reads an
//! entry, whatever filled it: the client's own folder, seeded at start, or a server.
//!
//! An entry is `<cache>/content/<owner>/<full digest hex>.<protocol digest hex>`, its owner `install`
//! for the client's own content or the fingerprint of the server that sent it, in 64 lowercase hex
//! digits. It is placed by one rename of a temporary file of its own, so a reader sees an old whole
//! entry, a new whole one, or none, and the cache needs no lock. It is verified at every load and
//! removed when it is no longer its key. The entries of every owner together are held to
//! `client.json`'s `content_cache_entries` by a scan after each placing, which removes the least
//! recently loaded.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use super::{MAX_SHARED_CONTENT_BYTES, SharedContent};
use crate::identity::MorkContentIdentity;
use crate::net::trust::Fingerprint;
use crate::protocol::PROTOCOL_DIGEST;

/// The cache's folder for content, beside the asset tool's downloads, whose names are all 64 hex
/// digits, under the same root.
const CONTENT_FOLDER: &str = "content";

/// The owner folder of the client's own content.
const INSTALL_FOLDER: &str = "install";

/// What a temporary file's name adds to its entry's, before the process id and the counter.
const PARTIAL_MARK: &str = ".partial-";

/// How old a partial file is before it is taken for a crash's leftover: a write takes milliseconds,
/// so a younger one belongs to a placing under way and is left.
const PARTIAL_LEFTOVER_AGE: Duration = Duration::from_hours(1);

/// The digits of a digest in an entry's name: a `u64` in hex.
const DIGEST_DIGITS: usize = 16;

/// Which content an entry is: the client's own, or one server's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentOrigin {
    /// The client's own content folder, read for any join.
    Install,
    /// The server whose key has this fingerprint, read only for a join to it.
    Server(Fingerprint),
}

impl ContentOrigin {
    /// The owner's folder name: `install`, or the fingerprint in 64 lowercase hex digits with no
    /// separator (`Fingerprint::text` is the form for reading, and spaces stay out of paths).
    fn folder(self) -> String {
        match self {
            Self::Install => INSTALL_FOLDER.to_owned(),
            Self::Server(fingerprint) => {
                let mut folder = String::with_capacity(2 * fingerprint.0.len());
                for byte in fingerprint.0 {
                    write!(folder, "{byte:02x}").expect("a String takes what is written");
                }
                folder
            }
        }
    }
}

/// Why the cache did not do what it was asked.
#[derive(Debug, PartialEq, Eq)]
pub enum CacheError {
    /// No entry of the identity is reachable from the origins asked, or the one there was is no
    /// longer its key and was removed.
    Missing(String),
    /// The cache cannot be written: no room, no permission. It names the file and the system's error.
    Unwritable(String),
}

impl std::fmt::Display for CacheError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(why) | Self::Unwritable(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for CacheError {}

/// A note of something the cache could not tidy (a file it could not remove, an entry whose time it
/// could not set), for the client's log; the call it came from still did what it was asked.
pub type CacheNote<'a> = &'a mut dyn FnMut(&str);

/// The content cache in the folder `<cache>/content`, held to `entries` entries.
#[derive(Clone, Debug)]
pub struct ContentCache {
    root: PathBuf,
    entries: u32,
}

/// The counter that makes each of this process's temporary files its own.
static PARTIALS: AtomicU64 = AtomicU64::new(0);

impl ContentCache {
    /// The cache under the user's cache folder `cache`, holding at most `entries` entries
    /// (`ClientContent::content_cache_entries`, validated there).
    pub fn new(cache: &Path, entries: u32) -> Self {
        Self { root: cache.join(CONTENT_FOLDER), entries }
    }

    /// Where the entry of `identity` from `origin` is.
    pub fn entry_path(&self, origin: ContentOrigin, identity: MorkContentIdentity) -> PathBuf {
        self.root.join(origin.folder()).join(entry_name(identity))
    }

    /// Places `shared`, which the one load verified, as the entry of its identity from `origin`,
    /// replacing one there, then holds the cache to its bound. Returns the identity.
    pub fn place(
        &self,
        origin: ContentOrigin,
        shared: &SharedContent,
        note: CacheNote<'_>,
    ) -> Result<MorkContentIdentity, CacheError> {
        let identity = MorkContentIdentity::of(shared);
        let entry = self.entry_path(origin, identity);
        let folder = entry.parent().expect("an entry is in its owner's folder");
        let (partial, mut file) = create_partial(folder, &entry)?;
        // Not synced: an entry a power cut left short is refused at its next load, which verifies it.
        let written = file.write_all(shared.payload());
        drop(file);
        if let Err(error) = written.and_then(|()| std::fs::rename(&partial, &entry)) {
            remove(&partial, note);
            return Err(unwritable(&entry, &error));
        }
        self.prune(note);
        Ok(identity)
    }

    /// Loads the entry of `identity` from `install`, else from `server`'s, and no other server's,
    /// and says which it was. An entry past `MAX_SHARED_CONTENT_BYTES`, or that no longer loads as
    /// its key, is removed and passed over. The entry loaded is marked as loaded now, for the bound.
    pub fn load(
        &self,
        identity: MorkContentIdentity,
        server: Option<Fingerprint>,
        note: CacheNote<'_>,
    ) -> Result<(SharedContent, ContentOrigin), CacheError> {
        let origins = [Some(ContentOrigin::Install), server.map(ContentOrigin::Server)];
        let mut refused = None;
        for origin in origins.into_iter().flatten() {
            let path = self.entry_path(origin, identity);
            match load_entry(&path, identity) {
                Ok((shared, file)) => {
                    if let Err(error) = file.set_modified(SystemTime::now()) {
                        note(&format!("{}: its time could not be set: {error}", path.display()));
                    }
                    return Ok((shared, origin));
                }
                Err(Entry::Absent) => {}
                Err(Entry::Refused(why)) => {
                    remove(&path, note);
                    refused = Some(why);
                }
            }
        }
        let asked = match server {
            Some(server) => format!("install or server {}", ContentOrigin::Server(server).folder()),
            None => INSTALL_FOLDER.to_owned(),
        };
        Err(CacheError::Missing(refused.unwrap_or_else(|| {
            format!("the content cache in {} holds no entry {} from {asked}", self.root.display(), entry_name(identity))
        })))
    }

    /// Holds the entries of every owner to the bound by one scan: the newest `entries` by
    /// modification time are kept in a heap of that many, and each that falls out of it, older than
    /// all kept, is removed at once. A partial file is not counted; one past `PARTIAL_LEFTOVER_AGE`
    /// is removed. An owner's folder the scan leaves empty is removed after it. With no other placing at work
    /// it leaves at most `entries`; placings that overlap may leave one more for each other one,
    /// which the next placing alone removes.
    fn prune(&self, note: CacheNote<'_>) {
        let bound = usize::try_from(self.entries).expect("the bound is a usize");
        let mut newest: BinaryHeap<Reverse<(SystemTime, PathBuf)>> = BinaryHeap::with_capacity(bound + 1);
        let owners = match std::fs::read_dir(&self.root) {
            Ok(owners) => owners,
            Err(error) => {
                note(&format!("{}: not scanned: {error}", self.root.display()));
                return;
            }
        };
        let now = SystemTime::now();
        for owner in owners.flatten() {
            let folder = owner.path();
            let Ok(files) = std::fs::read_dir(&folder) else { continue };
            for file in files.flatten() {
                let name = file.file_name();
                let Some(name) = name.to_str() else { continue };
                let Ok(modified) = file.metadata().and_then(|metadata| metadata.modified()) else { continue };
                if is_partial(name) {
                    let age = now.duration_since(modified).unwrap_or_default();
                    if age > PARTIAL_LEFTOVER_AGE {
                        remove(&file.path(), note);
                    }
                } else if is_entry(name) {
                    newest.push(Reverse((modified, file.path())));
                    if newest.len() > bound {
                        let Reverse((_, oldest)) = newest.pop().expect("the heap is past its bound");
                        remove(&oldest, note);
                    }
                }
            }
        }
        drop(newest);
        // Once every entry the scan let go is gone, so a folder emptied by the last is seen empty.
        for owner in std::fs::read_dir(&self.root).into_iter().flatten().flatten() {
            let folder = owner.path();
            match std::fs::remove_dir(&folder) {
                Err(error) if !matches!(error.kind(), ErrorKind::DirectoryNotEmpty | ErrorKind::NotFound) => {
                    note(&format!("{}: not removed: {error}", folder.display()));
                }
                _ => {}
            }
        }
    }
}

/// An entry's name: its full digest, then the protocol digest it is laid out for, so that two builds
/// on one cache never read each other's layout.
fn entry_name(identity: MorkContentIdentity) -> String {
    format!("{:016x}.{PROTOCOL_DIGEST:016x}", identity.full)
}

/// Whether `name` is an entry's, of any protocol: two digests in hex.
fn is_entry(name: &str) -> bool {
    let digest = |part: &str| part.len() == DIGEST_DIGITS && part.bytes().all(|byte| byte.is_ascii_hexdigit());
    name.split_once('.').is_some_and(|(full, protocol)| digest(full) && digest(protocol))
}

fn is_partial(name: &str) -> bool {
    name.split_once(PARTIAL_MARK).is_some_and(|(entry, _)| is_entry(entry))
}

/// A temporary file of this placing's own beside `entry`, created exclusively, so no two writers,
/// in one process or in two, ever share one: a name that exists is passed by for the next. Its
/// folder is made when it is not there, as when another placing's scan removed it as empty.
fn create_partial(folder: &Path, entry: &Path) -> Result<(PathBuf, File), CacheError> {
    let mut folders_made = 0;
    loop {
        let n = PARTIALS.fetch_add(1, Ordering::Relaxed);
        let mut name = entry.file_name().expect("an entry has a name").to_owned();
        name.push(format!("{PARTIAL_MARK}{}-{n}", std::process::id()));
        let partial = folder.join(name);
        match OpenOptions::new().write(true).create_new(true).open(&partial) {
            Ok(file) => return Ok((partial, file)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) if error.kind() == ErrorKind::NotFound && folders_made < MAX_FOLDERS_MADE => {
                std::fs::create_dir_all(folder).map_err(|error| unwritable(folder, &error))?;
                folders_made += 1;
            }
            Err(error) => return Err(unwritable(&partial, &error)),
        }
    }
}

/// How often a placing makes its owner's folder before it gives up: once, and again for each time
/// another placing's scan removed it, empty, between the making and the file.
const MAX_FOLDERS_MADE: u32 = 4;

/// Why an entry was not loaded.
enum Entry {
    /// There is none.
    Absent,
    /// There is one, which is too large, unreadable or not its key: it is to be removed.
    Refused(String),
}

/// Loads the entry at `path` as `identity`'s: its size first, from its metadata, refused past
/// `MAX_SHARED_CONTENT_BYTES` before anything is allocated; then at most that many bytes and one
/// more, so a file that grew since is refused too; then the one load, and the identity compared.
/// Returns the file as well, opened to be written, so its time can be set.
fn load_entry(path: &Path, identity: MorkContentIdentity) -> Result<(SharedContent, File), Entry> {
    let refused = |why: String| Entry::Refused(format!("{}: {why}", path.display()));
    let mut file = match OpenOptions::new().read(true).write(true).open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Err(Entry::Absent),
        Err(error) => return Err(refused(error.to_string())),
    };
    let bytes = file.metadata().map_err(|error| refused(error.to_string()))?.len();
    let bound = u64::try_from(MAX_SHARED_CONTENT_BYTES).expect("the payload's bound is a u64");
    if bytes > bound {
        return Err(refused(format!("{bytes} bytes are past the {MAX_SHARED_CONTENT_BYTES} an entry holds")));
    }
    let mut payload = Vec::with_capacity(usize::try_from(bytes).expect("within the payload's bound"));
    (&mut file).take(bound + 1).read_to_end(&mut payload).map_err(|error| refused(error.to_string()))?;
    let shared = SharedContent::from_payload(&payload).map_err(|error| refused(error.to_string()))?;
    let loaded = MorkContentIdentity::of(&shared);
    if loaded != identity {
        return Err(refused(format!("it loads as content {:016x}, not as its name says", loaded.full)));
    }
    Ok((shared, file))
}

/// Removes `path`, noting a failure; one already gone is not one.
fn remove(path: &Path, note: CacheNote<'_>) {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            note(&format!("{}: not removed: {error}", path.display()));
        }
        _ => {}
    }
}

fn unwritable(path: &Path, error: &std::io::Error) -> CacheError {
    CacheError::Unwritable(format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests;
