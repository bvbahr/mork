//! Who is at the other end of a connection (D-PGXHPDFUMPM7NPDX). Each side holds a keypair of its
//! own and shows it in a certificate it signs itself, and the TLS handshake proves the peer holds
//! the key of the certificate it shows. A key's fingerprint then names it: to a server it is the
//! player, whose character is kept under it; to a client it is the server, which the player trusts
//! on first use and which the client pins to the server's address from then on.
//!
//! A private key leaves its file only for the TLS stack: nothing here prints, logs or returns it.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use rcgen::{CertificateParams, KeyPair, PKCS_ED25519};
use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::server::ParsedCertificate;

use super::tls::SERVER_NAME;

/// What a player's folder holds: their key, and the servers they trust.
pub const PLAYER_KEY: &str = "player.key";
pub const KNOWN_SERVERS: &str = "known_servers";
/// The file a folder of keys and pins is locked by while one process changes what it holds. It
/// stays, as the files it guards are replaced whole. A server's key shares its data folder with the
/// rest of the server's files, so the name says what the lock is for.
pub const FOLDER_LOCK: &str = "keys.lock";

/// The SHA-256 of a public key's `SubjectPublicKeyInfo`: what names a player or a server.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Fingerprint(pub [u8; 32]);

impl Fingerprint {
    /// The fingerprint of the key a certificate shows; `None` for one that does not parse.
    #[must_use]
    pub fn of_certificate(certificate: &CertificateDer<'_>) -> Option<Self> {
        let parsed = ParsedCertificate::try_from(certificate).ok()?;
        let hash = digest(&SHA256, parsed.subject_public_key_info().as_ref());
        Some(Self(hash.as_ref().try_into().expect("SHA-256 is 32 bytes")))
    }

    /// The fingerprint of the key the peer of an established connection proved it holds.
    #[must_use]
    pub fn of_peer(connection: &quinn::Connection) -> Option<Self> {
        let chain = connection.peer_identity()?.downcast::<Vec<CertificateDer<'static>>>().ok()?;
        Self::of_certificate(chain.first()?)
    }

    /// The one text form of a key, wherever a player or an operator reads it or a file keeps it,
    /// so that two are compared as they stand: lowercase hex, in groups of `KEY_GROUP_BYTES` with
    /// a space between, which are compared a group at a time.
    #[must_use]
    pub fn text(&self) -> [u8; KEY_TEXT_LEN] {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        let mut text = [b' '; KEY_TEXT_LEN];
        for (group, bytes) in self.0.chunks(KEY_GROUP_BYTES).enumerate() {
            let at = group * (KEY_GROUP_DIGITS + 1);
            for (digits, byte) in text[at..at + KEY_GROUP_DIGITS].chunks_mut(2).zip(bytes) {
                digits[0] = DIGITS[usize::from(byte >> 4)];
                digits[1] = DIGITS[usize::from(byte & 0xf)];
            }
        }
        text
    }

    /// A key from its text form, and from no other.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let digit = |digit: u8| match digit {
            b'0'..=b'9' => Some(digit - b'0'),
            b'a'..=b'f' => Some(digit - b'a' + 10),
            _ => None,
        };
        let mut groups = text.split(' ');
        let mut bytes = [0; 32];
        for chunk in bytes.chunks_mut(KEY_GROUP_BYTES) {
            let group = groups.next()?.as_bytes();
            if group.len() != KEY_GROUP_DIGITS {
                return None;
            }
            for (byte, pair) in chunk.iter_mut().zip(group.chunks(2)) {
                *byte = digit(pair[0])? << 4 | digit(pair[1])?;
            }
        }
        groups.next().is_none().then_some(Self(bytes))
    }
}

/// How many bytes of a key each group of its text shows.
const KEY_GROUP_BYTES: usize = 4;
const KEY_GROUP_DIGITS: usize = 2 * KEY_GROUP_BYTES;
/// The length of a key's text form.
pub const KEY_TEXT_LEN: usize = size_of::<Fingerprint>() / KEY_GROUP_BYTES * (KEY_GROUP_DIGITS + 1) - 1;

/// The key's text form.
impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(std::str::from_utf8(&self.text()).expect("a key's text is ASCII"))
    }
}

impl fmt::Debug for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fingerprint({self})")
    }
}

/// Why a key file could not be used. It names the file and never the key.
#[derive(Debug)]
pub enum KeyError {
    /// The file is there but could not be read, or the key could not be written.
    Io(PathBuf, io::Error),
    /// The file holds no key this build reads.
    Malformed(PathBuf),
    /// Others than its owner may read the file, so the key may have been copied: it is not used
    /// until its owner makes it theirs alone, or replaces it.
    Exposed(PathBuf),
    /// A key made in this folder could be read by others than its owner whatever mode it was made
    /// with, as on a filesystem without Unix file modes: no key is made there.
    NotPrivate(PathBuf),
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(path, error) => write!(f, "the key file {} is unusable: {error}", path.display()),
            Self::Malformed(path) => write!(f, "the key file {} holds no key this build reads", path.display()),
            Self::Exposed(path) => write!(
                f,
                "the key file {0} may be read by others than its owner; make it the owner's alone (chmod 600 {0})",
                path.display()
            ),
            Self::NotPrivate(folder) => write!(
                f,
                "the folder {} cannot keep a key private: its filesystem lets others than the owner read \
                 any file made there; keep the key in a folder on a filesystem with Unix file modes",
                folder.display()
            ),
        }
    }
}

impl std::error::Error for KeyError {}

/// A keypair, and the certificate that shows its public key. It has no `Debug`: the key is never
/// printed.
pub struct Credential {
    certificate: CertificateDer<'static>,
    key: PrivatePkcs8KeyDer<'static>,
    fingerprint: Fingerprint,
}

impl Credential {
    /// A new keypair that lives as long as the value: for a test, or a peer that keeps no name.
    #[must_use]
    pub fn generate() -> Self {
        Self::of_key(&KeyPair::generate_for(&PKCS_ED25519).expect("ring generates Ed25519 keys"))
            .expect("a generated key certifies itself")
    }

    /// The keypair in the file at `path`, made there first when there is none. A key is written
    /// whole or not at all, and never over a file that is there: a file that is there but
    /// unusable is an error, since it may be the only copy of a player's character's name. On
    /// Unix a key is made readable by its owner only, in a folder made the same, and one that
    /// others may read is refused, as ssh does; on Windows it has the permissions of its folder.
    pub fn load_or_create(path: &Path) -> Result<Self, KeyError> {
        let io = |error| KeyError::Io(path.to_path_buf(), error);
        let file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                create_key(path)?;
                // Another process may have made the key first: the one in the file is the player's.
                File::open(path).map_err(io)?
            }
            Err(error) => return Err(io(error)),
        };
        let der = read_own(path, file)?;
        let key = KeyPair::try_from(der.as_slice()).map_err(|_| KeyError::Malformed(path.to_path_buf()))?;
        Self::of_key(&key).ok_or_else(|| KeyError::Malformed(path.to_path_buf()))
    }

    fn of_key(key: &KeyPair) -> Option<Self> {
        let certificate = CertificateParams::new(vec![SERVER_NAME.to_string()]).ok()?.self_signed(key).ok()?;
        let certificate = certificate.der().clone();
        let fingerprint = Fingerprint::of_certificate(&certificate)?;
        Some(Self { certificate, key: PrivatePkcs8KeyDer::from(key.serialize_der()), fingerprint })
    }

    #[must_use]
    pub fn fingerprint(&self) -> Fingerprint {
        self.fingerprint
    }

    pub(super) fn certificate(&self) -> CertificateDer<'static> {
        self.certificate.clone()
    }

    pub(super) fn key(&self) -> PrivatePkcs8KeyDer<'static> {
        self.key.clone_key()
    }
}

/// The bytes of the key file `path` open as `file`, which must be its owner's alone: a key others
/// can read may have been copied.
fn read_own(path: &Path, mut file: File) -> Result<Vec<u8>, KeyError> {
    let io = |error| KeyError::Io(path.to_path_buf(), error);
    if !owner_only(&file).map_err(io)? {
        return Err(KeyError::Exposed(path.to_path_buf()));
    }
    let mut der = Vec::new();
    file.read_to_end(&mut der).map_err(io)?;
    Ok(der)
}

/// Whether only its owner may read `file`, as the mode of the file opened says, not one looked up
/// by its path again. On Windows a file has the permissions of its folder, which are the user's to
/// keep.
fn owner_only(file: &File) -> io::Result<bool> {
    #[cfg(unix)]
    let exposed = std::os::unix::fs::PermissionsExt::mode(&file.metadata()?.permissions()) & 0o077 != 0;
    #[cfg(not(unix))]
    let exposed = {
        let _ = file;
        false
    };
    Ok(!exposed)
}

/// Makes a new Ed25519 key at `path`, unless a key is there by then, under the folder's lock: of
/// processes making it at once, one makes it, and the others play as the key it made. A key that
/// the folder would let others read is not made.
fn create_key(path: &Path) -> Result<(), KeyError> {
    let io = |error| KeyError::Io(path.to_path_buf(), error);
    let folder = folder_of(path);
    create_private_folder(folder).map_err(io)?;
    let _held = hold(folder).map_err(io)?;
    if fs::exists(path).map_err(io)? {
        return Ok(());
    }
    let der = KeyPair::generate_for(&PKCS_ED25519).map_err(|error| io(io::Error::other(error)))?.serialize_der();
    let draft = Draft::write(path, &der).map_err(io)?;
    if !owner_only(draft.file()).map_err(io)? {
        return Err(KeyError::NotPrivate(folder.to_path_buf()));
    }
    draft.place().map_err(io)
}

/// The folder a file of keys or pins is in.
fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    }
}

fn create_private_folder(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

/// Holds `folder` for one process's change to the files in it, until the file returned is dropped:
/// another process changing them waits, and then sees the change.
fn hold(folder: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(false);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let file = options.open(folder.join(FOLDER_LOCK))?;
    file.lock()?;
    Ok(file)
}

/// A file written whole and only its owner may read, where the filesystem keeps Unix modes, beside
/// the path it is for. `place` puts it at that path in one step, in place of any file there, so
/// that a crash, or another process reading, finds the old file or the new one whole; dropped
/// unplaced, it is removed. Each draft has a name no other takes, and is made new, so that nothing
/// already at that name, a link among them, is written through. Placing renames, which every
/// filesystem can, unlike a hard link.
struct Draft<'a> {
    file: Option<File>,
    written: PathBuf,
    path: &'a Path,
    placed: bool,
}

impl<'a> Draft<'a> {
    fn write(path: &'a Path, bytes: &[u8]) -> io::Result<Self> {
        let mut nonce = [0; 8];
        SystemRandom::new().fill(&mut nonce).map_err(|_| io::Error::other("the system gave no random bytes"))?;
        let mut written = path.as_os_str().to_owned();
        written.push(format!(".{:016x}.new", u64::from_ne_bytes(nonce)));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let written = PathBuf::from(written);
        let file = options.open(&written)?;
        let draft = Self { file: Some(file), written, path, placed: false };
        let mut file = draft.file();
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(draft)
    }

    fn file(&self) -> &File {
        self.file.as_ref().expect("a draft holds its file until it is placed")
    }

    fn place(mut self) -> io::Result<()> {
        drop(self.file.take());
        fs::rename(&self.written, self.path)?;
        self.placed = true;
        // Windows has no handle to sync a folder by; NTFS journals the new name.
        #[cfg(unix)]
        File::open(folder_of(self.path))?.sync_all()?;
        Ok(())
    }
}

impl Drop for Draft<'_> {
    fn drop(&mut self) {
        if !self.placed {
            drop(self.file.take());
            // Nothing is left to read it from; a file that cannot be removed is only clutter.
            let _ = fs::remove_file(&self.written);
        }
    }
}

/// What the pins say of a server's key at an address.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Judgement {
    /// The key is the one pinned to the address.
    Pinned,
    /// No key is pinned to the address: the player is asked, unless the client's launcher vouches
    /// for the key.
    Unknown,
    /// Another key is pinned to the address: the server is refused.
    Changed { pinned: Fingerprint },
}

/// What the player is asked, or told, of a server's key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// No key is pinned to the server's address: whether to trust the one it offers is the
    /// player's to say.
    Asked,
    /// The server's key is not the one pinned to its address, so it is refused.
    Changed,
    /// The player would not trust the server's key.
    Refused,
}

/// The keys a verdict is about: the one the server proved it holds, and the one pinned to its
/// address when there is one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Offer {
    pub offered: Fingerprint,
    pub pinned: Option<Fingerprint>,
}

/// The servers a player trusts: one key pinned to each address, in a text file of lines
/// `<address> <fingerprint>`. It is read at every judgement and written at every change, so another
/// client process sharing it sees the pins as they are.
pub struct Pins {
    path: PathBuf,
}

impl Pins {
    #[must_use]
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    /// The file, which the player mends by hand when it is damaged.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn judge(&self, address: SocketAddr, offered: Fingerprint) -> io::Result<Judgement> {
        Ok(match self.read()?.into_iter().find(|(at, _)| *at == address) {
            None => Judgement::Unknown,
            Some((_, pinned)) if pinned == offered => Judgement::Pinned,
            Some((_, pinned)) => Judgement::Changed { pinned },
        })
    }

    /// Pins `key` to `address`, in place of any key pinned there before. Another client process
    /// changing the pins at the same time waits for this one, and keeps its change.
    pub fn pin(&self, address: SocketAddr, key: Fingerprint) -> io::Result<()> {
        let folder = folder_of(&self.path);
        create_private_folder(folder)?;
        let _held = hold(folder)?;
        let mut pins = self.read()?;
        pins.retain(|(at, _)| *at != address);
        pins.push((address, key));
        self.write(&pins)
    }

    /// Forgets the key pinned to `address`, so that the server there is judged as on first use;
    /// false when none was. Waits for, and keeps, another process's change as `pin` does.
    pub fn forget(&self, address: SocketAddr) -> io::Result<bool> {
        let folder = folder_of(&self.path);
        if !fs::exists(folder)? {
            return Ok(false);
        }
        let _held = hold(folder)?;
        let mut pins = self.read()?;
        let known = pins.len();
        pins.retain(|(at, _)| *at != address);
        if pins.len() == known {
            return Ok(false);
        }
        self.write(&pins)?;
        Ok(true)
    }

    /// Replaces the file with `pins`, under the folder's lock.
    fn write(&self, pins: &[(SocketAddr, Fingerprint)]) -> io::Result<()> {
        let mut text = Vec::new();
        for (at, key) in pins {
            writeln!(text, "{at} {key}")?;
        }
        Draft::write(&self.path, &text)?.place()
    }

    /// Every pin; none when there is no file yet. A line that does not read fails the whole
    /// file, so a damaged file refuses servers rather than forgetting them.
    fn read(&self) -> io::Result<Vec<(SocketAddr, Fingerprint)>> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        text.lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                let (address, key) = line.split_once(' ').ok_or_else(|| malformed(&self.path))?;
                let address = address.parse().map_err(|_| malformed(&self.path))?;
                let key = Fingerprint::parse(key.trim()).ok_or_else(|| malformed(&self.path))?;
                Ok((address, key))
            })
            .collect()
    }
}

fn malformed(path: &Path) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("{} holds a line that is not a pin", path.display()))
}

#[cfg(test)]
mod tests {
    use mork_test_support::Scratch;

    use super::*;

    #[test]
    fn a_key_is_made_once_and_read_back_the_same() {
        let scratch = Scratch::new("key");
        let path = scratch.path().join("nested").join(PLAYER_KEY);
        let made = Credential::load_or_create(&path).expect("a key is made");
        let read = Credential::load_or_create(&path).expect("the key is read");
        assert_eq!(made.fingerprint(), read.fingerprint());
        assert_ne!(made.fingerprint(), Credential::generate().fingerprint());
    }

    #[cfg(unix)]
    #[test]
    fn a_key_is_its_owners_alone() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = Scratch::new("mode");
        let folder = scratch.path().join("player");
        let path = folder.join(PLAYER_KEY);
        Credential::load_or_create(&path).expect("a key is made");
        let mode = |path: &Path| fs::metadata(path).expect("it exists").permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(&folder), 0o700);
    }

    #[cfg(unix)]
    #[test]
    fn a_key_others_may_read_is_refused_and_kept() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = Scratch::new("exposed");
        let path = scratch.path().join(PLAYER_KEY);
        let made = Credential::load_or_create(&path).expect("a key is made").fingerprint();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).expect("the mode is set");
        let error = Credential::load_or_create(&path).err().expect("it is refused");
        assert!(matches!(error, KeyError::Exposed(_)));
        assert!(error.to_string().contains("chmod 600"), "the error says how to make it the owner's alone");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("the mode is set");
        assert_eq!(Credential::load_or_create(&path).expect("it is used again").fingerprint(), made);
    }

    /// Runs `each` on as many threads at once as there are of `of`, and returns what each gave.
    fn at_once<T: Sync, R: Send>(of: &[T], each: impl Fn(&T) -> R + Sync) -> Vec<R> {
        let barrier = std::sync::Barrier::new(of.len());
        std::thread::scope(|scope| {
            let running: Vec<_> = of
                .iter()
                .map(|item| {
                    let (barrier, each) = (&barrier, &each);
                    scope.spawn(move || {
                        barrier.wait();
                        each(item)
                    })
                })
                .collect();
            running.into_iter().map(|thread| thread.join().expect("no thread panics")).collect()
        })
    }

    #[test]
    fn processes_that_make_a_key_at_once_all_play_as_the_one_kept() {
        let scratch = Scratch::new("race");
        let path = scratch.path().join(PLAYER_KEY);
        let made = at_once(&[(); 8], |()| Credential::load_or_create(&path).expect("a key").fingerprint());
        let kept = Credential::load_or_create(&path).expect("the key is read").fingerprint();
        assert!(made.iter().all(|made| *made == kept), "a process plays as a key that is not the one kept");
        let mut left: Vec<_> = fs::read_dir(scratch.path())
            .expect("the folder reads")
            .map(|entry| entry.expect("an entry").file_name())
            .collect();
        left.sort();
        assert_eq!(left, [FOLDER_LOCK, PLAYER_KEY], "a key written and not kept is left behind");
    }

    #[test]
    fn processes_that_pin_at_once_keep_every_pin() {
        let scratch = Scratch::new("pin-race");
        let pins = Pins::at(scratch.path().join(KNOWN_SERVERS));
        let ports: Vec<u16> = (7000..7008).collect();
        let address = |port: u16| SocketAddr::from(([127, 0, 0, 1], port));
        at_once(&ports, |&port| pins.pin(address(port), Fingerprint([port.to_le_bytes()[0]; 32])).expect("pinned"));
        for port in ports {
            let key = Fingerprint([port.to_le_bytes()[0]; 32]);
            assert_eq!(pins.judge(address(port), key).expect("read"), Judgement::Pinned, "a pin was lost");
        }
    }

    #[test]
    fn a_damaged_key_is_refused_and_kept() {
        let scratch = Scratch::new("damaged");
        let path = scratch.path().join(PLAYER_KEY);
        fs::create_dir_all(scratch.path()).expect("the folder is made");
        Draft::write(&path, b"not a key").and_then(Draft::place).expect("the file is written");
        let error = Credential::load_or_create(&path).err().expect("it is refused");
        assert!(matches!(error, KeyError::Malformed(_)));
        assert_eq!(fs::read(&path).expect("it is kept"), b"not a key");
    }

    #[test]
    fn pins_judge_unknown_pinned_and_changed() {
        let scratch = Scratch::new("pins");
        let pins = Pins::at(scratch.path().join(KNOWN_SERVERS));
        let here: SocketAddr = "127.0.0.1:7777".parse().expect("an address");
        let there: SocketAddr = "[::1]:7777".parse().expect("an address");
        let (one, two) = (Fingerprint([1; 32]), Fingerprint([2; 32]));
        assert_eq!(pins.judge(here, one).expect("no file reads as no pins"), Judgement::Unknown);
        pins.pin(here, one).expect("pinned");
        pins.pin(there, two).expect("pinned");
        assert_eq!(pins.judge(here, one).expect("read"), Judgement::Pinned);
        assert_eq!(pins.judge(here, two).expect("read"), Judgement::Changed { pinned: one });
        pins.pin(here, two).expect("pinned again");
        assert_eq!(pins.judge(here, two).expect("read"), Judgement::Pinned);
        assert_eq!(pins.judge(there, two).expect("read"), Judgement::Pinned);
    }

    #[test]
    fn a_server_forgotten_is_judged_as_on_first_use_and_the_others_stay() {
        let scratch = Scratch::new("forget");
        let pins = Pins::at(scratch.path().join("player").join(KNOWN_SERVERS));
        let here: SocketAddr = "127.0.0.1:7777".parse().expect("an address");
        let there: SocketAddr = "127.0.0.1:7778".parse().expect("an address");
        let (one, two) = (Fingerprint([1; 32]), Fingerprint([2; 32]));
        assert!(!pins.forget(here).expect("no folder holds no pin"), "nothing was pinned to forget");
        pins.pin(here, one).expect("pinned");
        pins.pin(there, two).expect("pinned");
        assert!(pins.forget(here).expect("forgotten"));
        assert_eq!(pins.judge(here, two).expect("read"), Judgement::Unknown, "a changed key is asked about afresh");
        assert_eq!(pins.judge(there, two).expect("read"), Judgement::Pinned, "another server stays pinned");
        assert!(!pins.forget(here).expect("read"), "a server forgotten is forgotten once");
    }

    #[test]
    fn a_draft_dropped_unplaced_leaves_nothing() {
        let scratch = Scratch::new("draft");
        fs::create_dir_all(scratch.path()).expect("the folder is made");
        let path = scratch.path().join(KNOWN_SERVERS);
        drop(Draft::write(&path, b"half").expect("written"));
        assert_eq!(fs::read_dir(scratch.path()).expect("the folder reads").count(), 0);
    }

    #[test]
    fn a_key_reads_back_from_its_text_and_from_nothing_else() {
        let key = Fingerprint(std::array::from_fn(|at| u8::try_from(at * 8).expect("small")));
        let text = key.to_string();
        assert_eq!(text.len(), KEY_TEXT_LEN);
        assert_eq!(&text[..18], "00081018 20283038 ");
        assert_eq!(Fingerprint::parse(&text), Some(key));
        let not = |text: &str| assert_eq!(Fingerprint::parse(text), None, "{text:?} read as a key");
        not(&text.replace(' ', ""));
        not(&text.to_uppercase());
        not(&text.replacen("00", "+0", 1));
        not(&format!("{text} "));
        not(&text[..KEY_TEXT_LEN - 9]);
    }

    #[test]
    fn a_damaged_pins_file_refuses_every_server() {
        let scratch = Scratch::new("damaged-pins");
        let path = scratch.path().join(KNOWN_SERVERS);
        fs::create_dir_all(scratch.path()).expect("the folder is made");
        fs::write(&path, "127.0.0.1:7777 nothex\n").expect("the file is written");
        let here: SocketAddr = "127.0.0.1:7777".parse().expect("an address");
        assert!(Pins::at(path).judge(here, Fingerprint::default()).is_err());
    }
}
