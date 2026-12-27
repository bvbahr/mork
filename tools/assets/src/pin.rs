use std::collections::BTreeMap;
use std::fmt;
use std::path::{Component, Path};

use serde::Deserialize;

use mork_core::actors::manifest::MANIFEST_FILE;
use mork_core::content::{AssetsContent, validate_file_name, validate_release, validate_sha256};

use crate::digest::sha256_hex;

/// A file of a release and the digest (and optional byte length) it must have.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PinnedFile {
    pub file: String,
    pub sha256: String,
    #[serde(default)]
    pub bytes: Option<u64>,
}

/// Where a file of a GitHub release downloads from.
#[must_use]
pub fn release_url(repository: &str, tag: &str, file: &PinnedFile) -> String {
    format!("https://github.com/{repository}/releases/download/{tag}/{}", file.file)
}

/// Pinned UAL source files carried on a GitHub release, verified by byte length and digest.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct UalPin {
    /// `owner/name` on GitHub.
    pub repository: String,
    pub tag: String,
    pub files: BTreeMap<String, PinnedFile>,
}

impl UalPin {
    pub fn load(path: &Path) -> Result<Self, PinError> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| PinError::Unreadable(format!("{}: {error}", path.display())))?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, PinError> {
        let pin: Self = serde_json::from_str(text).map_err(|error| PinError::Invalid(error.to_string()))?;
        pin.validate()?;
        Ok(pin)
    }

    fn validate(&self) -> Result<(), PinError> {
        validate_release(&self.tag).map_err(PinError::Invalid)?;
        if self.files.is_empty() {
            return Err(PinError::Invalid("files must not be empty".to_owned()));
        }
        for (name, file) in &self.files {
            let invalid = |why| PinError::Invalid(format!("{name}: {why}"));
            validate_file_name("file", &file.file).map_err(invalid)?;
            validate_sha256("sha256", &file.sha256).map_err(invalid)?;
            if file.bytes.is_none_or(|n| n == 0) {
                return Err(invalid("bytes must be a positive integer".to_owned()));
            }
        }
        Ok(())
    }

    /// Where a file of the pinned UAL release downloads from.
    #[must_use]
    pub fn url(&self, file: &PinnedFile) -> String {
        release_url(&self.repository, &self.tag, file)
    }
}

/// One file inside a locally baked uncompressed figure pack (`assets/figures.json`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LocalFilePin {
    pub bytes: u64,
    pub sha256: String,
}

/// One locally baked uncompressed figure pack pinned in `assets/figures.json`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LocalPackPin {
    pub files: BTreeMap<String, LocalFilePin>,
    pub sha256: String,
}

/// Computes the canonical pack digest over sorted `path\0bytes\0sha256\n` lines, matching `tools/figures/bake.mjs`.
#[must_use]
pub fn pack_digest(files: &BTreeMap<String, LocalFilePin>) -> String {
    let mut payload = Vec::new();
    for (rel, entry) in files {
        payload.extend_from_slice(rel.as_bytes());
        payload.push(0);
        payload.extend_from_slice(entry.bytes.to_string().as_bytes());
        payload.push(0);
        payload.extend_from_slice(entry.sha256.as_bytes());
        payload.push(b'\n');
    }
    sha256_hex(&payload)
}

fn is_plain_relative_path(relative: &str) -> bool {
    if relative.is_empty() || relative.contains('\\') {
        return false;
    }
    let mut parts = Path::new(relative).components().peekable();
    parts.peek().is_some() && parts.all(|part| matches!(part, Component::Normal(_)))
}

/// Pinned digests of mork's own baked figure packs (`assets/figures.json`).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FiguresPin {
    pub packs: BTreeMap<String, LocalPackPin>,
}

impl FiguresPin {
    pub fn load(path: &Path) -> Result<Self, PinError> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| PinError::Unreadable(format!("{}: {error}", path.display())))?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, PinError> {
        let pin: Self = serde_json::from_str(text).map_err(|error| PinError::Invalid(error.to_string()))?;
        pin.validate()?;
        Ok(pin)
    }

    fn validate(&self) -> Result<(), PinError> {
        for (pack_name, pack) in &self.packs {
            validate_file_name("pack", pack_name).map_err(PinError::Invalid)?;
            validate_sha256(&format!("{pack_name}: sha256"), &pack.sha256).map_err(PinError::Invalid)?;
            if pack.files.is_empty() || !pack.files.contains_key(MANIFEST_FILE) {
                return Err(PinError::Invalid(format!("{pack_name}: files must include {MANIFEST_FILE}")));
            }
            for (rel, file) in &pack.files {
                if !is_plain_relative_path(rel) {
                    return Err(PinError::Invalid(format!("{pack_name}: path {rel:?} is not a plain relative path")));
                }
                if file.bytes == 0 {
                    return Err(PinError::Invalid(format!("{pack_name}/{rel}: bytes must be positive")));
                }
                validate_sha256(&format!("{pack_name}/{rel}: sha256"), &file.sha256).map_err(PinError::Invalid)?;
            }
            let expected = pack_digest(&pack.files);
            if pack.sha256 != expected {
                return Err(PinError::Invalid(format!(
                    "{pack_name}: pack sha256 {} does not match files digest {expected}",
                    pack.sha256
                )));
            }
        }
        Ok(())
    }
}

/// Combined pack inventory across skelly's remote release (`assets/skelly-release.json`) and mork's own baked
/// figures (`assets/figures.json`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inventory {
    pub skelly: Pin,
    pub figures: FiguresPin,
}

impl Inventory {
    pub fn load(skelly_path: &Path, figures_path: &Path) -> Result<Self, PinError> {
        let skelly = Pin::load(skelly_path)?;
        let figures = FiguresPin::load(figures_path)?;
        Self::new(skelly, figures)
    }

    pub fn new(skelly: Pin, figures: FiguresPin) -> Result<Self, PinError> {
        for name in figures.packs.keys() {
            if skelly.asset_packs.contains_key(name) {
                return Err(PinError::Invalid(format!(
                    "asset pack {name} appears in both skelly-release.json and figures.json"
                )));
            }
        }
        Ok(Self { skelly, figures })
    }

    /// Every asset pack across both pins with its pinned sha256 digest.
    #[must_use]
    pub fn all_packs(&self) -> BTreeMap<String, String> {
        self.skelly
            .asset_packs
            .iter()
            .map(|(name, file)| (name.clone(), file.sha256.clone()))
            .chain(self.figures.packs.iter().map(|(name, pack)| (name.clone(), pack.sha256.clone())))
            .collect()
    }

    /// Fails unless the combined inventory agrees with `content` on release, skelly manifest, and the full set
    /// of asset packs and their digests.
    pub fn agrees_with(&self, content: &AssetsContent) -> Result<(), PinError> {
        if self.skelly.tag != content.release {
            return Err(PinError::Disagree(format!(
                "content names release {} but the pin is for {}",
                content.release, self.skelly.tag
            )));
        }
        if self.skelly.manifest.sha256 != content.manifest {
            return Err(PinError::Disagree(format!(
                "content names manifest {} but the pin holds {}",
                content.manifest, self.skelly.manifest.sha256
            )));
        }
        let pinned = self.all_packs();
        if pinned != content.asset_packs {
            return Err(PinError::Disagree(format!(
                "content wants asset packs {:?} but the inventory holds {pinned:?}",
                content.asset_packs
            )));
        }
        Ok(())
    }
}

/// One release of skelly-assets, pinned by tag, commit and digests.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    /// `owner/name` on GitHub.
    pub repository: String,
    pub tag: String,
    /// What the tag must point at: a moved tag is the drift this catches.
    pub commit: String,
    pub manifest: PinnedFile,
    pub asset_packs: BTreeMap<String, PinnedFile>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PinError {
    Unreadable(String),
    Invalid(String),
    /// Content and pin name different things.
    Disagree(String),
}

impl fmt::Display for PinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(why) | Self::Invalid(why) | Self::Disagree(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for PinError {}

/// Whether `commit` is a git commit as the pin names it: 40 lowercase hex digits. The pin's own, as no
/// content value names a commit; its digests are held to content's rule (`validate_sha256`).
fn is_commit(commit: &str) -> bool {
    commit.len() == 40 && commit.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

impl Pin {
    pub fn load(path: &Path) -> Result<Self, PinError> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| PinError::Unreadable(format!("{}: {error}", path.display())))?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, PinError> {
        let pin: Self = serde_json::from_str(text).map_err(|error| PinError::Invalid(error.to_string()))?;
        pin.validate()?;
        Ok(pin)
    }

    fn validate(&self) -> Result<(), PinError> {
        if !is_commit(&self.commit) {
            return Err(PinError::Invalid(format!("commit {:?} is not 40 lowercase hex digits", self.commit)));
        }
        // The tag and each file's name become URL segments, and a name a path too, so each must stay
        // one plain component.
        validate_release(&self.tag).map_err(PinError::Invalid)?;
        for (name, file) in self.files() {
            let invalid = |why| PinError::Invalid(format!("{name}: {why}"));
            validate_file_name("file", &file.file).map_err(invalid)?;
            // Content's own rule, as content holds the same digests (`assets.json`).
            validate_sha256("sha256", &file.sha256).map_err(invalid)?;
        }
        Ok(())
    }

    /// Every pinned file, the manifest first, by the name it is reported under.
    pub fn files(&self) -> impl Iterator<Item = (&str, &PinnedFile)> {
        std::iter::once(("manifest", &self.manifest))
            .chain(self.asset_packs.iter().map(|(name, file)| (name.as_str(), file)))
    }

    /// Where a file of the pinned release downloads from.
    #[must_use]
    pub fn url(&self, file: &PinnedFile) -> String {
        release_url(&self.repository, &self.tag, file)
    }

    /// Fails unless the pin is for the release `content` names, with the manifest at the digest it names, and
    /// holds exactly the asset packs it wants, each at the digest it names.
    pub fn agrees_with(&self, content: &AssetsContent) -> Result<(), PinError> {
        if self.tag != content.release {
            return Err(PinError::Disagree(format!(
                "content names release {} but the pin is for {}",
                content.release, self.tag
            )));
        }
        if self.manifest.sha256 != content.manifest {
            return Err(PinError::Disagree(format!(
                "content names manifest {} but the pin holds {}",
                content.manifest, self.manifest.sha256
            )));
        }
        let pinned: BTreeMap<&str, &str> =
            self.asset_packs.iter().map(|(name, file)| (name.as_str(), file.sha256.as_str())).collect();
        let wanted: BTreeMap<&str, &str> =
            content.asset_packs.iter().map(|(name, digest)| (name.as_str(), digest.as_str())).collect();
        if pinned != wanted {
            return Err(PinError::Disagree(format!(
                "content wants asset packs {wanted:?} but the pin holds {pinned:?}"
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use mork_core::content::Content;

    use super::*;

    const HEX64: &str = "4b0e0940543292509597c2b83fe689977fa622d6ab4bcce78cac78af3d344d6b";
    const HEX40: &str = "a06b3d53e6cc1f9006f25e9cb8c5b42f5ead67a4";

    fn pin_text(commit: &str, digest: &str) -> String {
        format!(
            r#"{{"repository":"o/r","tag":"v1","commit":"{commit}",
                "manifest":{{"file":"manifest.json","sha256":"{digest}"}},
                "asset_packs":{{"a":{{"file":"a.tar.gz","sha256":"{digest}"}}}}}}"#
        )
    }

    /// Content of `release` wanting the manifest at `HEX64` and `asset_packs`, each at its digest.
    fn content(release: &str, asset_packs: &[(&str, &str)]) -> AssetsContent {
        AssetsContent {
            release: release.into(),
            manifest: HEX64.to_owned(),
            asset_packs: asset_packs.iter().map(|&(name, digest)| (name.to_owned(), digest.to_owned())).collect(),
        }
    }

    #[test]
    fn a_wellformed_pin_parses() {
        let pin = Pin::parse(&pin_text(HEX40, HEX64)).expect("parses");
        assert_eq!(pin.url(&pin.asset_packs["a"]), "https://github.com/o/r/releases/download/v1/a.tar.gz");
    }

    #[test]
    fn a_file_name_that_could_leave_the_cache_is_refused() {
        for file in ["../a.tar.gz", "a/b", ".", "..", r"a\b", ".hidden", ""] {
            // The names are spliced into JSON text, so a backslash is written escaped.
            let text = pin_text(HEX40, HEX64).replace("a.tar.gz", &file.replace('\\', r"\\"));
            let refused = PinError::Invalid(format!("a: file {file:?} is not a plain file name"));
            assert_eq!(Pin::parse(&text), Err(refused), "{file:?}");
        }
    }

    /// The tag is a URL segment as a file's name is, held to the release's own check.
    #[test]
    fn a_tag_that_is_no_plain_tag_is_refused() {
        for tag in ["..", "v1/x"] {
            let text = pin_text(HEX40, HEX64).replace(r#""tag":"v1""#, &format!(r#""tag":"{tag}""#));
            let refused =
                format!("release {tag:?} is not a plain tag: A-Z, a-z, 0-9, '_', '-' and '.', the first not '.'");
            assert_eq!(Pin::parse(&text), Err(PinError::Invalid(refused)), "{tag:?}");
        }
    }

    #[test]
    fn a_short_or_uppercase_digest_is_refused() {
        let short = PinError::Invalid(r#"manifest: sha256 "abc" is not 64 lowercase hex digits"#.to_owned());
        assert_eq!(Pin::parse(&pin_text(HEX40, "abc")), Err(short));
        assert!(Pin::parse(&pin_text(HEX40, &HEX64.to_uppercase())).is_err());
        let commit = PinError::Invalid(r#"commit "abc" is not 40 lowercase hex digits"#.to_owned());
        assert_eq!(Pin::parse(&pin_text("abc", HEX64)), Err(commit));
    }

    /// The pin and content hold a digest to one rule, `validate_sha256`: what one refuses the other refuses, in
    /// the same words.
    #[test]
    fn the_pin_and_content_refuse_the_same_digests() {
        for digest in
            [HEX64.to_owned(), "abc".to_owned(), HEX64.to_uppercase(), HEX64.replace('b', "g"), HEX64[1..].to_owned()]
        {
            let by_pin = Pin::parse(&pin_text(HEX40, &digest)).err();
            let by_content = content("v1", &[("a", &digest)]).validate().err();
            match (by_pin, by_content) {
                (None, None) => assert_eq!(digest, HEX64),
                (Some(PinError::Invalid(pinned)), Some(contained)) => {
                    let rule = format!("{digest:?} is not 64 lowercase hex digits");
                    assert!(pinned.ends_with(&rule) && contained.ends_with(&rule), "{pinned} / {contained}");
                }
                (pinned, contained) => panic!("{digest:?}: the pin {pinned:?}, content {contained:?}"),
            }
        }
    }

    #[test]
    fn content_and_pin_must_name_the_same_release_manifest_and_asset_packs_at_the_same_digests() {
        let pin = Pin::parse(&pin_text(HEX40, HEX64)).expect("parses");
        assert_eq!(pin.agrees_with(&content("v1", &[("a", HEX64)])), Ok(()));
        assert!(pin.agrees_with(&content("v2", &[("a", HEX64)])).is_err());
        assert!(pin.agrees_with(&content("v1", &[("a", HEX64), ("b", HEX64)])).is_err());
        assert!(pin.agrees_with(&content("v1", &[])).is_err());
        let other = "0".repeat(64);
        let moved = pin.agrees_with(&content("v1", &[("a", &other)])).expect_err("another digest");
        assert!(moved.to_string().contains(&other), "{moved}");
        let manifest = AssetsContent { manifest: other.clone(), ..content("v1", &[("a", HEX64)]) };
        assert_eq!(
            pin.agrees_with(&manifest),
            Err(PinError::Disagree(format!("content names manifest {other} but the pin holds {HEX64}")))
        );
    }

    #[test]
    fn ual_pin_parses_and_validates() {
        let valid = format!(
            r#"{{"repository":"bvbahr/mork","tag":"ual-source-1","files":{{"ual1":{{"file":"UAL1_Standard.glb","sha256":"{HEX64}","bytes":123}}}}}}"#
        );
        let parsed = UalPin::parse(&valid).expect("parses");
        assert_eq!(
            parsed.url(&parsed.files["ual1"]),
            "https://github.com/bvbahr/mork/releases/download/ual-source-1/UAL1_Standard.glb"
        );
        assert!(UalPin::parse(&valid.replace("123", "0")).is_err(), "zero bytes refused");
        assert!(UalPin::parse(&valid.replace(r#","bytes":123"#, "")).is_err(), "missing bytes refused");
        assert!(UalPin::parse(&valid.replace("UAL1_Standard.glb", "../bad.glb")).is_err(), "path traversal refused");
        assert!(UalPin::parse(&valid.replace("ual-source-1", "bad/tag")).is_err(), "bad tag refused");
        assert!(UalPin::parse(r#"{"repository":"o/r","tag":"v1","files":{}}"#).is_err(), "empty files refused");

        let repo_ual = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/ual.json");
        let pin = UalPin::load(&repo_ual).expect("assets/ual.json loads");
        assert_eq!(pin.repository, "bvbahr/mork");
        assert_eq!(pin.tag, "ual-source-1");
        assert!(pin.files.contains_key("ual1") && pin.files.contains_key("ual2"));
    }
}
