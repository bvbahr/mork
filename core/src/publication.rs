//! Native names prepared once for repeated atomic replacements. `std::fs` converts paths on
//! every operation, allocating for wide names on Windows and long names on Unix. Keep those
//! conversions in startup, not in the checkpoint worker. Durability (syncing the draft and,
//! where supported, its directory) remains the publisher's responsibility.

// The native file calls take terminated names and return owned handles; neither crosses this API.
#![allow(unsafe_code)]

use std::fs::File;
use std::io;
use std::path::Path;

#[cfg(unix)]
struct Name(Box<std::ffi::CStr>);

#[cfg(unix)]
impl Name {
    fn new(path: &Path) -> io::Result<Self> {
        use std::os::unix::ffi::OsStrExt;
        Ok(Self(std::ffi::CString::new(path.as_os_str().as_bytes())?.into_boxed_c_str()))
    }

    fn bytes(&self) -> usize {
        self.0.to_bytes_with_nul().len()
    }

    fn remove(&self) -> io::Result<()> {
        // SAFETY: the C string outlives the call.
        if unsafe { libc::unlink(self.0.as_ptr()) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    }

    fn create(&self) -> io::Result<File> {
        use std::os::fd::FromRawFd;
        let flags = libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_CLOEXEC;
        // SAFETY: the C string outlives the call; O_CREAT takes the supplied owner-only mode.
        let fd = unsafe { libc::open(self.0.as_ptr(), flags, 0o600_u32) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: successful open returned a new descriptor, transferred exactly once.
        Ok(unsafe { File::from_raw_fd(fd) })
    }

    fn replace(&self, destination: &Self) -> io::Result<()> {
        // SAFETY: both C strings outlive the call.
        if unsafe { libc::rename(self.0.as_ptr(), destination.0.as_ptr()) } == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
}

#[cfg(windows)]
struct Name(Box<[u16]>);

#[cfg(windows)]
impl Name {
    fn new(path: &Path) -> io::Result<Self> {
        use std::os::windows::ffi::OsStrExt;
        let mut wide: Vec<_> = path.as_os_str().encode_wide().collect();
        if wide.contains(&0) {
            return Err(io::Error::from(io::ErrorKind::InvalidInput));
        }
        wide.push(0);
        Ok(Self(wide.into_boxed_slice()))
    }

    fn bytes(&self) -> usize {
        size_of_val(&*self.0)
    }

    fn remove(&self) -> io::Result<()> {
        use windows_sys::Win32::Storage::FileSystem::DeleteFileW;
        // SAFETY: the terminated wide path outlives the call.
        if unsafe { DeleteFileW(self.0.as_ptr()) } != 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    }

    fn create(&self) -> io::Result<File> {
        use std::os::windows::io::FromRawHandle;
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::Foundation::{GENERIC_WRITE, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::Storage::FileSystem::{CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL};
        // SAFETY: the terminated path outlives the call; the optional security and template
        // arguments are null for the directory's default security and no inherited handle.
        let handle = unsafe {
            CreateFileW(self.0.as_ptr(), GENERIC_WRITE, 0, null(), CREATE_NEW, FILE_ATTRIBUTE_NORMAL, null_mut())
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: successful CreateFileW returned a new handle, transferred exactly once.
        Ok(unsafe { File::from_raw_handle(handle) })
    }

    fn replace(&self, destination: &Self) -> io::Result<()> {
        use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MoveFileExW};
        // SAFETY: both terminated paths outlive the call. No cross-volume copy fallback.
        if unsafe { MoveFileExW(self.0.as_ptr(), destination.0.as_ptr(), MOVEFILE_REPLACE_EXISTING) } != 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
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
        match self.draft.remove() {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => (),
        }
        self.draft.create()
    }

    /// Replace the committed name directly, without removing it first.
    pub fn replace(&self) -> io::Result<()> {
        self.draft.replace(&self.committed)
    }
}
