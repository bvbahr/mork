use std::process::Command;
use std::sync::Barrier;

use mork_test_support::Scratch;
use mork_test_support::content::compiled;

use super::*;
use crate::content::shared::FILES;
use crate::content::{Content, WorldgenContent};

/// The bound the tests hold the cache to: the floor `client.json` allows.
const BOUND: u32 = 4;

/// Tells this test binary, run again, which cache to place in as a second process, and how.
const CHILD_CACHE: &str = "MORK_TEST_CONTENT_CACHE";
const CHILD_PLACES: &str = "MORK_TEST_CONTENT_CACHE_PLACES";
const CHILD_CRASHES: &str = "MORK_TEST_CONTENT_CACHE_CRASHES";

/// The test content pack's shared content with worldgen's `overhang` set to `overhang` (1..=64), so
/// that each is content of its own identity.
fn content(overhang: u32) -> SharedContent {
    let folder = compiled("test");
    let mut payload = Vec::new();
    for file in FILES {
        let mut text = std::fs::read_to_string(folder.join(file)).expect("the test content pack is compiled");
        if file == WorldgenContent::FILE {
            assert!(text.contains("\"overhang\": 32"), "the test content pack's overhang is where the tests vary it");
            text = text.replace("\"overhang\": 32", &format!("\"overhang\": {overhang}"));
        }
        payload.extend_from_slice(&u32::try_from(text.len()).expect("a file's length").to_le_bytes());
        payload.extend_from_slice(text.as_bytes());
    }
    SharedContent::from_payload(&payload).expect("the varied content loads")
}

fn server(byte: u8) -> ContentOrigin {
    ContentOrigin::Server(Fingerprint([byte; 32]))
}

/// Notes that must stay empty: what a test of a cache that tidies everything expects, checked when
/// they are dropped, at the end of the call's statement.
struct Quiet(CacheNotes);

fn quiet() -> Quiet {
    Quiet(CacheNotes::default())
}

impl std::ops::Deref for Quiet {
    type Target = CacheNotes;
    fn deref(&self) -> &CacheNotes {
        &self.0
    }
}

impl std::ops::DerefMut for Quiet {
    fn deref_mut(&mut self) -> &mut CacheNotes {
        &mut self.0
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert!(self.0.is_empty(), "the cache noted {}", self.0);
        }
    }
}

/// Marks `scratch`'s `mine` file and waits for its `theirs`: both writers of the two-process test
/// start their placings together.
fn start_line(scratch: &Path, mine: &str, theirs: &str) {
    std::fs::write(scratch.join(mine), b"").expect("the start line is marked");
    let guard = mork_test_support::wall::HangGuard::start();
    while !scratch.join(theirs).exists() {
        guard.check("the other writer to come to the start line");
        std::thread::sleep(Duration::from_millis(1)); // wall: pace
    }
}

/// The files under the cache's content folder, entries and partial ones, by owner folder and name.
fn files(cache: &ContentCache) -> Vec<(String, String)> {
    let mut files = Vec::new();
    let Ok(owners) = std::fs::read_dir(&cache.root) else { return files };
    for owner in owners.flatten() {
        for file in std::fs::read_dir(owner.path()).expect("an owner's folder").flatten() {
            files.push((
                owner.file_name().into_string().expect("a name"),
                file.file_name().into_string().expect("a name"),
            ));
        }
    }
    files.sort();
    files
}

fn entries(cache: &ContentCache) -> usize {
    files(cache).iter().filter(|(_, name)| is_entry(name)).count()
}

fn partials(cache: &ContentCache) -> usize {
    files(cache).iter().filter(|(_, name)| is_partial(name)).count()
}

/// Sets the time of `path` to `ago` before now.
fn age(path: &Path, ago: Duration) {
    let file = OpenOptions::new().write(true).open(path).expect("the file is there");
    file.set_modified(SystemTime::now() - ago).expect("its time is set"); // wall: synthetic
}

/// The `n`th temporary file of `entry` of a process 1, which no test's process is.
fn partial(entry: &Path, n: u64) -> PathBuf {
    let name = entry.file_name().and_then(|name| name.to_str()).expect("a name");
    entry.with_file_name(format!("{name}{PARTIAL_MARK}1-{n}"))
}

const MINUTE: Duration = Duration::from_secs(60);

#[test]
fn an_entry_is_placed_and_loaded_by_its_identity() {
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    let shared = content(32);
    let identity = cache.place(ContentOrigin::Install, &shared, &mut quiet()).expect("placed");
    assert_eq!(identity, MorkContentIdentity::of(&shared));
    let path = cache.entry_path(ContentOrigin::Install, identity);
    let name = format!("{:016x}.{PROTOCOL_DIGEST:016x}", identity.full);
    assert_eq!(path, scratch.path().join("content").join("install").join(&name));
    assert_eq!(std::fs::read(&path).expect("the entry"), shared.payload(), "an entry is the payload, nothing else");
    let (loaded, origin) = cache.load(identity, None, &mut quiet()).expect("loaded");
    assert_eq!((loaded, origin), (shared, ContentOrigin::Install));
    assert_eq!(files(&cache), [("install".to_owned(), name)], "no temporary file is left");
}

/// What a server can put in the cache is `SharedContent`'s files and no other: a payload is read
/// only by the one load, which parses the shared files and refuses a byte past them.
#[test]
fn an_entry_holds_only_the_shared_files() {
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    let shared = content(32);
    let identity = cache.place(server(1), &shared, &mut quiet()).expect("placed");
    let path = cache.entry_path(server(1), identity);
    let mut longer = shared.payload().to_vec();
    let local = std::fs::read(compiled("test").join("ui.json")).expect("the test content pack's ui.json");
    longer.extend_from_slice(&u32::try_from(local.len()).expect("a length").to_le_bytes());
    longer.extend_from_slice(&local);
    std::fs::write(&path, &longer).expect("written");
    let Err(CacheError::Missing(why)) = cache.load(identity, Some(server(1).fingerprint()), &mut quiet()) else {
        panic!("an entry with a local file after the shared ones loaded");
    };
    assert!(why.contains("bytes follow the shared files"), "{why}");
    assert!(!path.exists(), "an entry that does not load as its key is removed");
}

#[test]
fn an_entry_changed_on_disk_is_removed_at_load() {
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    let identity = cache.place(ContentOrigin::Install, &content(32), &mut quiet()).expect("placed");
    let path = cache.entry_path(ContentOrigin::Install, identity);
    std::fs::write(&path, content(31).payload()).expect("another content's payload written under its name");
    let Err(CacheError::Missing(why)) = cache.load(identity, None, &mut quiet()) else {
        panic!("an entry that is not its key loaded");
    };
    assert!(why.contains("not as its name says"), "{why}");
    assert!(!path.exists());
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("its folder");
    std::fs::write(&path, b"not a payload").expect("written");
    assert!(matches!(cache.load(identity, None, &mut quiet()), Err(CacheError::Missing(_))));
    assert!(!path.exists(), "nor is a malformed one kept");
}

#[test]
fn an_oversized_entry_is_refused_by_its_size() {
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    let identity = cache.place(ContentOrigin::Install, &content(32), &mut quiet()).expect("placed");
    let path = cache.entry_path(ContentOrigin::Install, identity);
    let file = OpenOptions::new().write(true).open(&path).expect("the entry");
    // Sparse past the bound by far: refused by its size, before a byte is read or allocated.
    file.set_len(1 << 40).expect("grown");
    drop(file);
    let Err(CacheError::Missing(why)) = cache.load(identity, None, &mut quiet()) else {
        panic!("an oversized entry loaded");
    };
    assert!(why.contains(&format!("{} bytes are past the {MAX_SHARED_CONTENT_BYTES}", 1u64 << 40)), "{why}");
    assert!(!path.exists());
}

#[test]
fn each_servers_content_is_kept_apart_and_the_clients_own_serves_any() {
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    let (one, two) = (server(1).fingerprint(), server(2).fingerprint());
    let sent = cache.place(server(1), &content(10), &mut quiet()).expect("placed");
    assert!(matches!(cache.load(sent, Some(two), &mut quiet()), Err(CacheError::Missing(_))), "not another server's");
    assert!(matches!(cache.load(sent, None, &mut quiet()), Err(CacheError::Missing(_))), "not the client's own");
    assert_eq!(cache.load(sent, Some(one), &mut quiet()).expect("its server's").1, server(1));
    let own = cache.place(ContentOrigin::Install, &content(11), &mut quiet()).expect("placed");
    for asked in [None, Some(one), Some(two)] {
        assert_eq!(cache.load(own, asked, &mut quiet()).expect("the client's own").1, ContentOrigin::Install);
    }
    let both = cache.place(server(2), &content(11), &mut quiet()).expect("placed");
    assert_eq!(both, own);
    assert_eq!(cache.load(own, Some(two), &mut quiet()).expect("found").1, ContentOrigin::Install, "install first");
}

/// The bound counts entries of every owner and keeps the most recently loaded; partial files are
/// not counted, and a crash's leftover is removed once it is old.
#[test]
fn the_bound_keeps_the_newest_entries_of_every_owner() {
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    let placed: Vec<(ContentOrigin, MorkContentIdentity)> =
        [(server(1), 1), (server(2), 2), (ContentOrigin::Install, 3)]
            .into_iter()
            .chain([(server(2), 4)])
            .map(|(origin, overhang)| (origin, cache.place(origin, &content(overhang), &mut quiet()).expect("placed")))
            .collect();
    for (minutes, (origin, identity)) in [4, 3, 2, 1].into_iter().zip(&placed) {
        age(&cache.entry_path(*origin, *identity), MINUTE * minutes * 10);
    }
    let entry = cache.entry_path(ContentOrigin::Install, placed[2].1);
    let (young, old) = (partial(&entry, 1), partial(&entry, 2));
    std::fs::write(&young, b"a write under way").expect("written");
    std::fs::write(&old, b"a crash's leftover").expect("written");
    age(&old, PARTIAL_LEFTOVER_AGE + MINUTE);
    // The oldest, the only entry of server 1, is loaded: it is the newest now.
    cache.load(placed[0].1, Some(server(1).fingerprint()), &mut quiet()).expect("loaded");
    cache.place(server(3), &content(5), &mut quiet()).expect("placed");
    assert_eq!(entries(&cache), 4);
    assert!(!cache.entry_path(server(2), placed[1].1).exists(), "the least recently loaded goes");
    assert!(cache.entry_path(server(1), placed[0].1).exists(), "a load refreshes an entry's time");
    assert!(young.exists() && !old.exists());
    cache.place(ContentOrigin::Install, &content(6), &mut quiet()).expect("placed");
    cache.place(ContentOrigin::Install, &content(7), &mut quiet()).expect("placed");
    assert_eq!(entries(&cache), 4);
    let owner = |origin: ContentOrigin| scratch.path().join("content").join(origin.folder());
    assert!(!owner(server(2)).exists(), "an emptied owner's folder goes");
    assert!(owner(server(1)).exists() && owner(server(3)).exists());
}

#[test]
fn more_young_partial_files_than_the_bound_are_left_and_not_counted() {
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    let identity = cache.place(ContentOrigin::Install, &content(1), &mut quiet()).expect("placed");
    let entry = cache.entry_path(ContentOrigin::Install, identity);
    for n in 0..2 * BOUND {
        std::fs::write(partial(&entry, n.into()), b"under way").expect("written");
    }
    for overhang in 2..=6 {
        cache.place(ContentOrigin::Install, &content(overhang), &mut quiet()).expect("placed");
    }
    assert_eq!((entries(&cache), partials(&cache)), (4, 8));
}

#[test]
fn two_placings_of_one_key_write_two_temporary_files() {
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    let entry = cache.entry_path(ContentOrigin::Install, MorkContentIdentity::of(&content(1)));
    let folder = entry.parent().expect("a folder");
    let (first, _held) = create_partial(folder, &entry).expect("a temporary file");
    let (second, _also) = create_partial(folder, &entry).expect("another");
    assert_ne!(first, second);
    let pid = std::process::id().to_string();
    for partial in [&first, &second] {
        let name = partial.file_name().and_then(|name| name.to_str()).expect("a name");
        assert!(is_partial(name) && name.contains(&format!("{PARTIAL_MARK}{pid}-")), "{name}");
    }
    // Names some writer holds already are passed by, not shared: the next few of the counter's, which
    // the tests at work beside this one may take some of.
    let next = PARTIALS.load(Ordering::Relaxed);
    let entry_name = entry.file_name().and_then(|name| name.to_str()).expect("a name");
    let taken: Vec<PathBuf> =
        (next..next + 16).map(|n| folder.join(format!("{entry_name}{PARTIAL_MARK}{pid}-{n}"))).collect();
    for path in &taken {
        std::fs::write(path, b"another writer's").expect("written");
    }
    let (third, _third) = create_partial(folder, &entry).expect("a third");
    assert!(!taken.contains(&third));
    for path in &taken {
        assert_eq!(std::fs::read(path).expect("left"), b"another writer's");
    }
}

/// A prune beside a placing may take its owner's folder at any step: between the `mkdir` of the making and
/// its look at what it met, which `create_dir_all` answers with "File exists" and no folder there, and
/// between the making and the file, once for each other placing's scan. The maker here does each in turn.
#[test]
fn a_folder_a_prune_takes_from_a_placing_is_made_again() {
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    let entry = cache.entry_path(ContentOrigin::Install, MorkContentIdentity::of(&content(1)));
    let folder = entry.parent().expect("a folder");
    let mut makings = 0;
    let made = create_partial_making(folder, &entry, |folder| {
        makings += 1;
        match makings {
            1 => Err(ErrorKind::AlreadyExists.into()),
            2..=8 => std::fs::create_dir_all(folder).and_then(|()| std::fs::remove_dir(folder)),
            _ => std::fs::create_dir_all(folder),
        }
    });
    let (partial, _file) = made.expect("a temporary file");
    assert!(partial.exists());
    assert_eq!(makings, 9);
}

/// A folder that cannot be made fails the placing: one with a file in its place, and one every making
/// finds in the way and never there, which is tried no more than `MAX_FOLDER_TRIES` times.
#[test]
fn a_folder_that_cannot_be_made_is_reported() {
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    let shared = content(1);
    let entry = cache.entry_path(ContentOrigin::Install, MorkContentIdentity::of(&shared));
    let folder = entry.parent().expect("a folder");
    let mut makings = 0;
    let made = create_partial_making(folder, &entry, |_| {
        makings += 1;
        Err(ErrorKind::AlreadyExists.into())
    });
    let Err(CacheError::Unwritable(why)) = made else { panic!("{made:?}") };
    assert!(why.starts_with(&folder.display().to_string()), "{why}");
    assert_eq!(makings, MAX_FOLDER_TRIES);
    std::fs::create_dir_all(&cache.root).expect("the cache's folder");
    std::fs::write(folder, b"in the way").expect("a file where the folder goes");
    let placed = cache.place(ContentOrigin::Install, &shared, &mut quiet());
    let Err(CacheError::Unwritable(why)) = placed else { panic!("{placed:?}") };
    assert!(why.starts_with(&folder.display().to_string()), "{why}");
}

/// Every placing leaves a whole entry, every entry left loads, and placings at work together
/// leave the bound plus one for each other placing at most (scans that saw the folder differently may
/// also have let go of more); the next alone brings it to the bound.
fn check_after_overlapping(cache: &ContentCache, overlapping: usize) {
    assert_eq!(partials(cache), 0, "every placing removed or renamed its own temporary file");
    let bound = usize::try_from(BOUND).expect("a usize");
    let left = entries(cache);
    assert!((1..=bound + overlapping - 1).contains(&left), "{left} entries");
    for (owner, name) in files(cache) {
        let path = cache.root.join(&owner).join(&name);
        let payload = std::fs::read(&path).expect("an entry");
        let shared = SharedContent::from_payload(&payload).expect("every entry left is whole");
        assert_eq!(entry_name(MorkContentIdentity::of(&shared)), name);
    }
    cache.place(ContentOrigin::Install, &content(64), &mut quiet()).expect("placed");
    assert_eq!(entries(cache), (left + 1).min(bound), "the next placing alone holds the bound");
}

/// Placings at the bound together, from threads of one process.
#[test]
fn placings_together_from_threads_leave_whole_entries_within_the_bound() {
    const THREADS: u32 = 8;
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    for overhang in 1..=BOUND {
        cache.place(ContentOrigin::Install, &content(overhang), &mut quiet()).expect("placed");
    }
    let contents: Vec<SharedContent> = (0..THREADS).map(|n| content(10 + n)).collect();
    let start = Barrier::new(contents.len());
    std::thread::scope(|scope| {
        for (n, shared) in contents.iter().enumerate() {
            let (cache, start) = (&cache, &start);
            scope.spawn(move || {
                start.wait();
                let origin = server(u8::try_from(n % 3).expect("a byte"));
                cache.place(origin, shared, &mut quiet()).expect("placed");
            });
        }
    });
    check_after_overlapping(&cache, contents.len());
}

/// The second process of the tests below: places what it is told in the cache it is told, or
/// creates a temporary file and dies there, as a crash leaves one.
fn child() -> bool {
    let Some(root) = std::env::var_os(CHILD_CACHE) else { return false };
    let cache = ContentCache::new(Path::new(&root), BOUND);
    if let Some(places) = std::env::var_os(CHILD_PLACES) {
        let first: u32 = places.to_str().and_then(|n| n.parse().ok()).expect("a number");
        start_line(Path::new(&root), "child-ready", "parent-ready");
        for overhang in first..first + 8 {
            cache.place(server(9), &content(overhang), &mut quiet()).expect("placed");
        }
    }
    if std::env::var_os(CHILD_CRASHES).is_some() {
        let entry = cache.entry_path(ContentOrigin::Install, MorkContentIdentity::of(&content(1)));
        let (_partial, mut file) = create_partial(entry.parent().expect("a folder"), &entry).expect("a file");
        file.write_all(&content(1).payload()[..100]).expect("written");
        std::process::abort();
    }
    true
}

fn second_process(test: &str, scratch: &Scratch, setting: (&str, &str)) -> std::process::Child {
    Command::new(std::env::current_exe().expect("this test binary"))
        .args(["--exact", &format!("content::cache::tests::{test}"), "--nocapture"])
        .env(CHILD_CACHE, scratch.path())
        .env(setting.0, setting.1)
        .spawn()
        .expect("the second process starts")
}

/// Placings at the bound together, from two processes.
#[test]
fn placings_together_from_two_processes_leave_whole_entries_within_the_bound() {
    if child() {
        return;
    }
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    for overhang in 1..=BOUND {
        cache.place(ContentOrigin::Install, &content(overhang), &mut quiet()).expect("placed");
    }
    let mut other = second_process(
        "placings_together_from_two_processes_leave_whole_entries_within_the_bound",
        &scratch,
        (CHILD_PLACES, "20"),
    );
    start_line(scratch.path(), "parent-ready", "child-ready");
    for overhang in 30..38 {
        cache.place(server(8), &content(overhang), &mut quiet()).expect("placed");
    }
    assert!(other.wait().expect("the second process ends").success());
    check_after_overlapping(&cache, 2);
}

/// The bound's one exception: a writer that dies mid-write leaves its partial file, which is left
/// while young, as a write under way would be, and removed once it is an hour old.
#[test]
fn partial_files_of_killed_writers_are_left_while_young_and_removed_when_old() {
    if child() {
        return;
    }
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    for _ in 0..2 {
        let status = second_process(
            "partial_files_of_killed_writers_are_left_while_young_and_removed_when_old",
            &scratch,
            (CHILD_CRASHES, "1"),
        )
        .wait()
        .expect("the writer ends");
        assert!(!status.success(), "the writer died mid-write");
    }
    let left: Vec<PathBuf> = files(&cache).into_iter().map(|(owner, name)| cache.root.join(owner).join(name)).collect();
    assert_eq!(left.len(), 2, "{left:?}");
    age(&left[0], PARTIAL_LEFTOVER_AGE + MINUTE);
    for overhang in 2..=7 {
        cache.place(ContentOrigin::Install, &content(overhang), &mut quiet()).expect("placed");
    }
    assert!(!left[0].exists() && left[1].exists());
    assert_eq!((entries(&cache), partials(&cache)), (4, 1));
}

/// A removal that fails, here in an owner folder made read-only, leaves the file, is noted with its
/// path, and does not fail the placing.
#[cfg(unix)]
#[test]
fn a_removal_that_fails_is_noted_and_the_placing_kept() {
    use std::os::unix::fs::PermissionsExt;

    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    let oldest = cache.place(server(1), &content(1), &mut quiet()).expect("placed");
    let path = cache.entry_path(server(1), oldest);
    age(&path, MINUTE);
    for overhang in 2..=BOUND {
        cache.place(ContentOrigin::Install, &content(overhang), &mut quiet()).expect("placed");
    }
    let folder = path.parent().expect("its owner's folder").to_owned();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).expect("made read-only");
    let mut notes = CacheNotes::default();
    let placed = cache.place(ContentOrigin::Install, &content(10), &mut notes);
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).expect("made writable");
    let placed = placed.expect("the placing is kept");
    assert!(cache.entry_path(ContentOrigin::Install, placed).exists());
    assert!(path.exists(), "the file the system would not let go is left");
    assert!(
        notes.iter().any(|note| note.contains(&path.display().to_string()) && note.contains("not removed")),
        "{notes}"
    );
}

/// Owner folders made read-only, or unreadable to the scan.
#[cfg(unix)]
fn set_mode(folder: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode)).expect("its mode set");
}

/// More removals that fail than a call keeps notes of: the call notes `MAX_CACHE_NOTES` of them, each
/// with its path, says that it stopped tidying there, and tries no more, so no failure it met goes
/// untold; the placing is kept.
#[cfg(unix)]
#[test]
fn more_failures_than_the_notes_hold_stop_the_tidy_and_say_so() {
    let scratch = Scratch::new("content-cache");
    let roomy = ContentCache::new(scratch.path(), 64);
    let stuck = u32::try_from(MAX_CACHE_NOTES).expect("a few") + 4;
    for overhang in 1..=stuck {
        let placed = roomy.place(server(1), &content(overhang), &mut quiet()).expect("placed");
        age(&roomy.entry_path(server(1), placed), MINUTE);
    }
    let folder = roomy.root.join(server(1).folder());
    set_mode(&folder, 0o555);
    let mut notes = CacheNotes::default();
    let placed = ContentCache::new(scratch.path(), BOUND).place(ContentOrigin::Install, &content(40), &mut notes);
    set_mode(&folder, 0o755);
    placed.expect("the placing is kept");
    assert_eq!(notes.iter().count(), MAX_CACHE_NOTES, "{notes}");
    let folder = folder.display().to_string();
    assert!(notes.iter().all(|note| note.starts_with(&folder) && note.contains(": not removed: ")), "{notes}");
    assert!(notes.to_string().ends_with(STOPPED), "{notes}");
    assert_eq!(entries(&roomy), usize::try_from(stuck).expect("a few") + 1, "nothing was removed");
}

/// More owner folders the scan cannot read than a call keeps notes of: it notes `MAX_CACHE_NOTES` of
/// them, says it stopped there, and reads no further folder.
#[cfg(unix)]
#[test]
fn more_unreadable_folders_than_the_notes_hold_stop_the_scan_and_say_so() {
    let scratch = Scratch::new("content-cache");
    let roomy = ContentCache::new(scratch.path(), 64);
    let owners = u8::try_from(MAX_CACHE_NOTES).expect("a few") + 3;
    for owner in 1..=owners {
        roomy.place(server(owner), &content(u32::from(owner)), &mut quiet()).expect("placed");
    }
    let folders: Vec<PathBuf> = (1..=owners).map(|owner| roomy.root.join(server(owner).folder())).collect();
    for folder in &folders {
        set_mode(folder, 0o000);
    }
    let mut notes = CacheNotes::default();
    let placed = ContentCache::new(scratch.path(), BOUND).place(ContentOrigin::Install, &content(40), &mut notes);
    for folder in &folders {
        set_mode(folder, 0o755);
    }
    placed.expect("the placing is kept");
    assert_eq!(notes.iter().count(), MAX_CACHE_NOTES, "{notes}");
    assert!(notes.iter().all(|note| note.contains(": not scanned: ")), "{notes}");
    assert!(notes.to_string().ends_with(STOPPED), "{notes}");
}

/// A folder the scan cannot read, or whose files' times it cannot read, is noted with its path and the
/// system's error and passed over; the placing is kept, and the cache may then hold more than its bound.
#[cfg(unix)]
#[test]
fn a_folder_or_time_the_scan_cannot_read_is_noted_and_passed_over() {
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    let hidden = cache.place(server(1), &content(1), &mut quiet()).expect("placed");
    let timeless = cache.place(server(2), &content(2), &mut quiet()).expect("placed");
    let (unreadable, unsearchable) = (cache.root.join(server(1).folder()), cache.root.join(server(2).folder()));
    // No listing at all; a listing whose files cannot be looked at.
    set_mode(&unreadable, 0o000);
    set_mode(&unsearchable, 0o444);
    let mut notes = CacheNotes::default();
    let placed = cache.place(ContentOrigin::Install, &content(3), &mut notes);
    set_mode(&unreadable, 0o755);
    set_mode(&unsearchable, 0o755);
    placed.expect("the placing is kept");
    let timeless = cache.entry_path(server(2), timeless).display().to_string();
    let unreadable = unreadable.display().to_string();
    assert!(notes.iter().any(|note| note.starts_with(&format!("{unreadable}: not scanned: "))), "{notes}");
    assert!(notes.iter().any(|note| note.starts_with(&format!("{timeless}: its time not read: "))), "{notes}");
    assert!(cache.entry_path(server(1), hidden).exists());
}

/// An entry refused at load that cannot be removed fails the load as missing, and the failure to
/// remove it is noted with it, not lost.
#[cfg(unix)]
#[test]
fn a_refused_entry_that_stays_is_noted_beside_the_loads_failure() {
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    let identity = cache.place(ContentOrigin::Install, &content(1), &mut quiet()).expect("placed");
    let path = cache.entry_path(ContentOrigin::Install, identity);
    std::fs::write(&path, b"not content").expect("changed on disk");
    let folder = path.parent().expect("its owner's folder").to_owned();
    set_mode(&folder, 0o555);
    let mut notes = CacheNotes::default();
    let loaded = cache.load(identity, None, &mut notes);
    set_mode(&folder, 0o755);
    assert!(matches!(loaded, Err(CacheError::Missing(_))), "{loaded:?}");
    let path = path.display().to_string();
    assert!(notes.iter().any(|note| note.starts_with(&format!("{path}: not removed: "))), "{notes}");
}

/// A placing that fails removes its own temporary file and no other writer's: here its rename meets a
/// folder where the entry should be.
#[test]
fn a_placing_that_fails_removes_its_own_partial_and_leaves_another_writers() {
    let scratch = Scratch::new("content-cache");
    let cache = ContentCache::new(scratch.path(), BOUND);
    let shared = content(1);
    let entry = cache.entry_path(ContentOrigin::Install, MorkContentIdentity::of(&shared));
    std::fs::create_dir_all(entry.join("in the way")).expect("a folder where the entry goes");
    let theirs = partial(&entry, u64::MAX);
    std::fs::write(&theirs, b"another writer's").expect("written");
    let placed = cache.place(ContentOrigin::Install, &shared, &mut quiet());
    let Err(CacheError::Unwritable(why)) = placed else { panic!("{placed:?}") };
    assert!(why.starts_with(&entry.display().to_string()), "{why}");
    assert!(theirs.exists(), "the other writer's file is left");
    assert_eq!(partials(&cache), 1, "its own is gone");
}

impl ContentOrigin {
    fn fingerprint(self) -> Fingerprint {
        match self {
            Self::Server(fingerprint) => fingerprint,
            Self::Install => panic!("the client's own content has no server"),
        }
    }
}
