//! Who is at the other end of a connection (D-PGXHPDFUMPM7NPDX). Each side holds a keypair of its
//! own and shows it in a certificate it signs itself, and the TLS handshake proves the peer holds
//! the key of the certificate it shows. A key's fingerprint then names it: to a server it is the
//! player, whose character is kept under it; to a client it is the server, which the player trusts
//! on first use and which the client pins to the server's address from then on.
//!
//! A private key leaves its file only for the TLS stack: nothing here prints, logs or returns it.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use rcgen::{CertificateParams, KeyPair, PKCS_ED25519};
use ring::digest::{SHA256, digest};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::server::ParsedCertificate;

use super::tls::SERVER_NAME;

/// What a player's folder holds: their key, and the servers they trust.
pub const PLAYER_KEY: &str = "player.key";
pub const KNOWN_SERVERS: &str = "known_servers";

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

    fn parse(hex: &str) -> Option<Self> {
        if hex.len() != 64 || !hex.is_ascii() {
            return None;
        }
        let mut bytes = [0; 32];
        for (byte, pair) in bytes.iter_mut().zip(hex.as_bytes().chunks(2)) {
            *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
        }
        Some(Self(bytes))
    }
}

/// Lowercase hex, as the pins file holds it.
impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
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
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(path, error) => write!(f, "the key file {} is unusable: {error}", path.display()),
            Self::Malformed(path) => write!(f, "the key file {} holds no key this build reads", path.display()),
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

    /// The keypair in the file at `path`, made there first when there is none. A key is made
    /// readable by its owner only, in a folder made the same, and is written whole or not at all:
    /// a file that is there but unusable is an error, never replaced, since it may be the only
    /// copy of a player's character's name.
    pub fn load_or_create(path: &Path) -> Result<Self, KeyError> {
        let io = |error| KeyError::Io(path.to_path_buf(), error);
        let der = match fs::read(path) {
            Ok(der) => der,
            Err(error) if error.kind() == io::ErrorKind::NotFound => create_key(path).map_err(io)?,
            Err(error) => return Err(io(error)),
        };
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

/// Makes a new Ed25519 key at `path` and returns its PKCS#8 DER. It is written beside the path and
/// renamed into place, so a crash leaves no half a key.
fn create_key(path: &Path) -> io::Result<Vec<u8>> {
    if let Some(folder) = path.parent() {
        create_private_folder(folder)?;
    }
    let der = KeyPair::generate_for(&PKCS_ED25519).map_err(io::Error::other)?.serialize_der();
    write_private(path, &der)?;
    Ok(der)
}

fn create_private_folder(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

/// Writes `bytes` to a file only its owner may read, replacing `path` in one step.
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut beside = path.as_os_str().to_owned();
    beside.push(".new");
    let beside = PathBuf::from(beside);
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file: File = options.open(&beside)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&beside, path)
}

/// What the pins say of a server's key at an address.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Judgement {
    /// The key is the one pinned to the address.
    Pinned,
    /// No key is pinned to the address: the player is asked.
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
/// `<address> <fingerprint>`. It is read at every judgement and written at every pin, so another
/// client process sharing it sees the pins as they are.
pub struct Pins {
    path: PathBuf,
}

impl Pins {
    #[must_use]
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn judge(&self, address: SocketAddr, offered: Fingerprint) -> io::Result<Judgement> {
        Ok(match self.read()?.into_iter().find(|(at, _)| *at == address) {
            None => Judgement::Unknown,
            Some((_, pinned)) if pinned == offered => Judgement::Pinned,
            Some((_, pinned)) => Judgement::Changed { pinned },
        })
    }

    /// Pins `key` to `address`, in place of any key pinned there before.
    pub fn pin(&self, address: SocketAddr, key: Fingerprint) -> io::Result<()> {
        let mut pins = self.read()?;
        pins.retain(|(at, _)| *at != address);
        pins.push((address, key));
        let mut text = Vec::new();
        for (at, key) in &pins {
            writeln!(text, "{at} {key}")?;
        }
        if let Some(folder) = self.path.parent() {
            create_private_folder(folder)?;
        }
        write_private(&self.path, &text)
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
        let path = scratch.path().join(PLAYER_KEY);
        Credential::load_or_create(&path).expect("a key is made");
        let mode = |path: &Path| fs::metadata(path).expect("it exists").permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(scratch.path()), 0o700);
    }

    #[test]
    fn a_damaged_key_is_refused_and_kept() {
        let scratch = Scratch::new("damaged");
        let path = scratch.path().join(PLAYER_KEY);
        fs::create_dir_all(scratch.path()).expect("the folder is made");
        fs::write(&path, b"not a key").expect("the file is written");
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
    fn a_damaged_pins_file_refuses_every_server() {
        let scratch = Scratch::new("damaged-pins");
        let path = scratch.path().join(KNOWN_SERVERS);
        fs::create_dir_all(scratch.path()).expect("the folder is made");
        fs::write(&path, "127.0.0.1:7777 nothex\n").expect("the file is written");
        let here: SocketAddr = "127.0.0.1:7777".parse().expect("an address");
        assert!(Pins::at(path).judge(here, Fingerprint::default()).is_err());
    }
}
