//! Native names prepared once for repeated atomic replacements. `std::fs` converts paths on
//! every operation, allocating for wide names on Windows and long names on Unix. Keep those
//! conversions in startup, not in the checkpoint worker or a live session. For `Publication`,
//! durability (syncing the draft and, where supported, its directory) remains the publisher's
//! responsibility; `WholeFile` syncs both itself.

// The native file calls take terminated names and return owned handles; neither crosses this API.
#![allow(unsafe_code)]

use std::fmt::{self, Write as _};
use std::fs::File;
use std::io::{self, Write as _};
use std::path::Path;

use ring::rand::{SecureRandom, SystemRandom};

use crate::fixed_text::FixedText;

/// A native name's unit.
#[cfg(unix)]
type Unit = u8;
#[cfg(windows)]
type Unit = u16;

/// Removes the file `name` names. `name` ends in its NUL, as every name these take does.
#[cfg(unix)]
fn remove(name: &[Unit]) -> io::Result<()> {
    // SAFETY: the terminated name outlives the call.
    if unsafe { libc::unlink(terminated(name)) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

/// The new file `name` names, which only its owner may read; an error if something is there already.
#[cfg(unix)]
fn create(name: &[Unit]) -> io::Result<File> {
    open(name, libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL)
}

/// Opens what `name` names, again when a signal cuts the call short, as `std` does. A file `flags` has made is
/// its owner's alone.
#[cfg(unix)]
fn open(name: &[Unit], flags: libc::c_int) -> io::Result<File> {
    use std::os::fd::FromRawFd;
    loop {
        // SAFETY: the terminated name outlives the call; the mode is read only where a file is made.
        let fd = unsafe { libc::open(terminated(name), flags | libc::O_CLOEXEC, 0o600_u32) };
        if fd >= 0 {
            // SAFETY: successful open returned a new descriptor, transferred exactly once.
            return Ok(unsafe { File::from_raw_fd(fd) });
        }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
    }
}

#[cfg(unix)]
fn rename(from: &[Unit], to: &[Unit]) -> io::Result<()> {
    // SAFETY: both terminated names outlive the call.
    if unsafe { libc::rename(terminated(from), terminated(to)) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(unix)]
fn terminated(name: &[Unit]) -> *const libc::c_char {
    assert!(name.contains(&0), "a native name ends in its NUL");
    name.as_ptr().cast()
}

#[cfg(windows)]
fn remove(name: &[Unit]) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::DeleteFileW;
    // SAFETY: the terminated wide path outlives the call.
    if unsafe { DeleteFileW(terminated(name)) } != 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

#[cfg(windows)]
fn create(name: &[Unit]) -> io::Result<File> {
    use std::os::windows::io::FromRawHandle;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL};
    // SAFETY: the terminated path outlives the call; the optional security and template
    // arguments are null for the directory's default security and no inherited handle.
    let handle = unsafe {
        CreateFileW(terminated(name), GENERIC_WRITE, 0, null(), CREATE_NEW, FILE_ATTRIBUTE_NORMAL, null_mut())
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: successful CreateFileW returned a new handle, transferred exactly once.
    Ok(unsafe { File::from_raw_handle(handle) })
}

/// Puts `from` at `to`, in place of any file there; never by a copy across volumes.
#[cfg(windows)]
fn rename(from: &[Unit], to: &[Unit]) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MoveFileExW};
    // SAFETY: both terminated paths outlive the call.
    if unsafe { MoveFileExW(terminated(from), terminated(to), MOVEFILE_REPLACE_EXISTING) } != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(windows)]
fn terminated(name: &[Unit]) -> *const u16 {
    assert!(name.contains(&0), "a native name ends in its NUL");
    name.as_ptr()
}

/// `path` in the system's units, without a NUL; refused when it holds one.
#[cfg(unix)]
fn units(path: &Path) -> io::Result<impl Iterator<Item = Unit> + Clone> {
    use std::os::unix::ffi::OsStrExt;
    let bytes = path.as_os_str().as_bytes();
    if bytes.contains(&0) {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    Ok(bytes.iter().copied())
}

#[cfg(windows)]
fn units(path: &Path) -> io::Result<impl Iterator<Item = Unit> + Clone> {
    use std::os::windows::ffi::OsStrExt;
    let wide = path.as_os_str().encode_wide();
    if wide.clone().any(|unit| unit == 0) {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    Ok(wide)
}

struct Name(Box<[Unit]>);

impl Name {
    fn new(path: &Path) -> io::Result<Self> {
        Ok(Self(units(path)?.chain([0]).collect()))
    }

    fn bytes(&self) -> usize {
        size_of_val(&*self.0)
    }
}

/// The two private paths a single publisher owns under its exclusive lock.
pub struct Publication {
    draft: Name,
    committed: Name,
}

impl Publication {
    pub fn new(draft: &Path, committed: &Path) -> io::Result<Self> {
        Ok(Self { draft: Name::new(draft)?, committed: Name::new(committed)? })
    }

    pub fn bytes(&self) -> usize {
        self.draft.bytes() + self.committed.bytes()
    }

    /// Never open an abandoned draft for writing: it might name the same file as the commit.
    pub fn create_draft(&self) -> io::Result<File> {
        match remove(&self.draft.0) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => (),
        }
        create(&self.draft.0)
    }

    /// Replace the committed name directly, without removing it first.
    pub fn replace(&self) -> io::Result<()> {
        rename(&self.draft.0, &self.committed.0)
    }
}

/// What a draft's name adds to its file's: a dot, sixteen digits of a nonce no other draft takes, ".new".
const DRAFT_SUFFIX: usize = 1 + 16 + 4;

/// The most bytes of a path `WholeFile` takes: its draft's name and NUL then fit Linux's longest path.
pub const MOST_WHOLE_PATH_BYTES: usize = 4096 - DRAFT_SUFFIX - 1;

/// Room for the prefix a long Windows path is named with.
const PREFIX_UNITS: usize = 8;

/// A name's units, its draft's suffix and its NUL.
const NAME_UNITS: usize = MOST_WHOLE_PATH_BYTES + PREFIX_UNITS + DRAFT_SUFFIX + 1;

/// A file replaced whole or not at all, by a draft beside it that only its owner may read, its name held
/// inline so that a replacement allocates nothing. It does what `draft::Draft` does, for a writer that may
/// not use the heap.
pub struct WholeFile {
    /// The file's name, zeros from `len` on.
    name: [Unit; NAME_UNITS],
    len: usize,
}

impl WholeFile {
    /// Names the file at `path`; refused when the path is longer than `MOST_WHOLE_PATH_BYTES` or holds a NUL.
    /// It may allocate, so it belongs to startup.
    pub fn new(path: &Path) -> io::Result<Self> {
        let bytes = path.as_os_str().len();
        if bytes > MOST_WHOLE_PATH_BYTES {
            return Err(too_long(bytes));
        }
        #[cfg(windows)]
        let path = &long_form(path)?;
        let mut name = [0; NAME_UNITS];
        let mut len = 0;
        for unit in units(path)? {
            if len == NAME_UNITS - DRAFT_SUFFIX - 1 {
                return Err(too_long(path.as_os_str().len()));
            }
            name[len] = unit;
            len += 1;
        }
        Ok(Self { name, len })
    }

    /// Puts `bytes` at the file in one step, so that a crash, or another process reading, finds the old file
    /// or the new one whole. Each draft has a name no other takes and is made new, so that nothing already at
    /// that name, a link among them, is written through; one not put in place is removed. After an error the file may hold either, since the
    /// folder is synced once the new one is in place. No heap is used.
    pub fn replace(&self, bytes: &[u8]) -> io::Result<()> {
        let draft = self.draft_name()?;
        let mut file = create(&draft)?;
        let written = file.write_all(bytes).and_then(|()| file.sync_all());
        drop(file);
        if let Err(error) = written.and_then(|()| rename(&draft, &self.name)) {
            // Nothing is left to read it from; a file that cannot be removed is only clutter.
            let _ = remove(&draft);
            return Err(error);
        }
        self.sync_folder()
    }

    fn draft_name(&self) -> io::Result<[Unit; NAME_UNITS]> {
        let mut nonce = [0; 8];
        // Not `io::Error::other`, which allocates.
        SystemRandom::new().fill(&mut nonce).map_err(|_| io::Error::from(io::ErrorKind::Other))?;
        let mut draft = self.name;
        let mut suffix = FixedText::<DRAFT_SUFFIX>::new();
        write!(suffix, ".{:016x}.new", u64::from_ne_bytes(nonce)).expect("a fixed text takes any text");
        for (unit, byte) in draft[self.len..].iter_mut().zip(suffix.as_str().bytes()) {
            #[allow(clippy::useless_conversion, reason = "a Windows unit is wider than a byte")]
            let wide = Unit::from(byte);
            *unit = wide;
        }
        Ok(draft)
    }

    #[cfg(unix)]
    fn sync_folder(&self) -> io::Result<()> {
        let mut folder = self.name;
        // The name up to its last separator; the root's own separator, and "." for a bare name.
        let end = if let Some(at) = folder[..self.len].iter().rposition(|&unit| unit == b'/') {
            at.max(1)
        } else {
            folder[0] = b'.';
            1
        };
        folder[end] = 0;
        open(&folder, libc::O_RDONLY)?.sync_all()
    }

    /// Windows has no handle to sync a folder by; NTFS journals the new name.
    #[cfg(windows)]
    #[expect(clippy::unused_self, clippy::unnecessary_wraps, reason = "Unix's has work to do")]
    fn sync_folder(&self) -> io::Result<()> {
        Ok(())
    }
}

impl fmt::Debug for WholeFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WholeFile").field("units", &self.len).finish_non_exhaustive()
    }
}

fn too_long(bytes: usize) -> io::Error {
    let why = format!("its path is {bytes} bytes, and the most is {MOST_WHOLE_PATH_BYTES}");
    io::Error::new(io::ErrorKind::InvalidFilename, why)
}

/// `path` as the system takes it however long it is, as `std::fs` passes it: a path near `MAX_PATH` or past
/// it is made absolute and prefixed to be read verbatim.
#[cfg(windows)]
fn long_form(path: &Path) -> io::Result<std::path::PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    // `MAX_PATH` less the room a folder's short names are owed.
    if path.as_os_str().len() + DRAFT_SUFFIX < 248 {
        return Ok(path.to_owned());
    }
    let absolute: Vec<u16> = std::path::absolute(path)?.as_os_str().encode_wide().collect();
    let starts = |prefix: &str| absolute.iter().copied().take(prefix.len()).eq(prefix.encode_utf16());
    let (prefix, skipped) = match () {
        () if starts(r"\\?\") || starts(r"\\.\") => ("", 0),
        () if starts(r"\\") => (r"\\?\UNC\", 2),
        () => (r"\\?\", 0),
    };
    let long: Vec<u16> = prefix.encode_utf16().chain(absolute.into_iter().skip(skipped)).collect();
    Ok(OsString::from_wide(&long).into())
}

/// Writes `error` to `out` in the words its `Display` has, which allocates for a system error.
pub fn say_error(error: &io::Error, out: &mut dyn fmt::Write) -> fmt::Result {
    match error.raw_os_error() {
        Some(code) => {
            say_system(code, out)?;
            write!(out, " (os error {code})")
        }
        None => write!(out, "{error}"),
    }
}

/// The system's words for its error `code`.
#[cfg(unix)]
fn say_system(code: i32, out: &mut dyn fmt::Write) -> fmt::Result {
    // As `std` sizes it.
    let mut words = [0_u8; 128];
    // SAFETY: the buffer is writable for the length said, and `strerror_r` ends what it writes with a NUL.
    let failed = unsafe { libc::strerror_r(code, words.as_mut_ptr().cast(), words.len()) };
    assert!(failed >= 0, "strerror_r failure");
    let words = std::ffi::CStr::from_bytes_until_nul(&words).map_or(&[][..], std::ffi::CStr::to_bytes);
    for chunk in words.utf8_chunks() {
        out.write_str(chunk.valid())?;
        if !chunk.invalid().is_empty() {
            out.write_char(char::REPLACEMENT_CHARACTER)?;
        }
    }
    Ok(())
}

#[cfg(windows)]
fn say_system(code: i32, out: &mut dyn fmt::Write) -> fmt::Result {
    use std::ptr::null;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Diagnostics::Debug::{
        FORMAT_MESSAGE_FROM_SYSTEM, FORMAT_MESSAGE_IGNORE_INSERTS, FormatMessageW,
    };
    const WORDS: u32 = 2048;
    let mut words = [0_u16; WORDS as usize];
    let flags = FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS;
    // SAFETY: the buffer is writable for the length said, and no inserts are read.
    let len = unsafe { FormatMessageW(flags, null(), code.cast_unsigned(), 0, words.as_mut_ptr(), WORDS, null()) };
    if len == 0 {
        // SAFETY: reads the calling thread's own last error.
        let why = unsafe { GetLastError() };
        return write!(out, "OS Error {code} (FormatMessageW() returned error {why})");
    }
    // The system ends its words with a line break.
    let end = words[..len as usize]
        .iter()
        .rposition(|&unit| !char::from_u32(unit.into()).is_some_and(char::is_whitespace))
        .map_or(0, |at| at + 1);
    for char in char::decode_utf16(words[..end].iter().copied()) {
        out.write_char(char.unwrap_or(char::REPLACEMENT_CHARACTER))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use mork_test_support::{Scratch, thread_allocations};

    use super::*;

    #[test]
    fn a_whole_file_is_replaced_for_its_owner_alone_leaving_no_draft_and_no_heap() {
        let scratch = Scratch::new("whole-file");
        fs::create_dir_all(scratch.path()).expect("the folder is made");
        let path = scratch.path().join("file");
        let file = WholeFile::new(&path).expect("named");
        let before = thread_allocations();
        file.replace(b"first").expect("written");
        file.replace(b"second").expect("replaced");
        assert_eq!(thread_allocations() - before, 0);
        assert_eq!(fs::read(&path).expect("there"), b"second");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(fs::metadata(&path).expect("there").permissions().mode() & 0o777, 0o600);
        }
        assert_eq!(fs::read_dir(scratch.path()).expect("the folder reads").count(), 1, "no draft stays");

        fs::remove_file(&path).expect("removed");
        fs::create_dir_all(path.join("in-the-way")).expect("made");
        let before = thread_allocations();
        assert!(file.replace(b"third").is_err());
        assert_eq!(thread_allocations() - before, 0);
        assert_eq!(fs::read_dir(scratch.path()).expect("the folder reads").count(), 1, "no draft stays");
    }

    /// Longer than Windows takes a path by without its verbatim prefix.
    #[test]
    fn a_long_path_is_replaced_as_a_short_one_is() {
        let scratch = Scratch::new("whole-file-long");
        let folder = scratch.path().join("a".repeat(120)).join("b".repeat(120)).join("c".repeat(120));
        fs::create_dir_all(&folder).expect("the folders are made");
        let path = folder.join("file");
        let file = WholeFile::new(&path).expect("named");
        file.replace(b"first").expect("written");
        file.replace(b"second").expect("replaced");
        assert_eq!(fs::read(&path).expect("there"), b"second");
    }

    #[test]
    fn a_path_past_the_bound_is_refused_and_one_at_it_is_taken() {
        // Absolute, as Windows holds a long path in full.
        let root = std::env::temp_dir().into_os_string().into_string().expect("text");
        let at = format!("{root}{}{}", std::path::MAIN_SEPARATOR, "a".repeat(MOST_WHOLE_PATH_BYTES - root.len() - 1));
        assert!(WholeFile::new(Path::new(&at)).is_ok());
        let error = WholeFile::new(Path::new(&format!("{at}a"))).expect_err("too long");
        assert_eq!(error.kind(), io::ErrorKind::InvalidFilename);
    }

    #[test]
    fn an_error_is_said_in_its_own_words_without_the_heap() {
        let missing = Path::new("no/such/folder/file");
        let system = File::open(missing).expect_err("nothing is there");
        for error in [system, io::Error::from(io::ErrorKind::WriteZero), io::Error::from_raw_os_error(9999)] {
            let mut said = FixedText::<256>::new();
            let before = thread_allocations();
            say_error(&error, &mut said).expect("written");
            assert_eq!(thread_allocations() - before, 0);
            assert_eq!(said.as_str(), error.to_string());
        }
    }
}
