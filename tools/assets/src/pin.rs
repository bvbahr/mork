use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::Deserialize;

use mork_core::content::{AssetsContent, validate_file_name, validate_release};

/// A file of the release and the digest it must have.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PinnedFile {
    pub file: String,
    pub sha256: String,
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

fn is_lower_hex(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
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
        if !is_lower_hex(&self.commit, 40) {
            return Err(PinError::Invalid(format!("commit {:?} is not 40 lowercase hex digits", self.commit)));
        }
        // The tag and each file's name become URL segments, and a name a path too, so each must stay
        // one plain component.
        validate_release(&self.tag).map_err(PinError::Invalid)?;
        for (name, file) in self.files() {
            validate_file_name("file", &file.file).map_err(|why| PinError::Invalid(format!("{name}: {why}")))?;
            if !is_lower_hex(&file.sha256, 64) {
                return Err(PinError::Invalid(format!(
                    "{name}: sha256 {:?} is not 64 lowercase hex digits",
                    file.sha256
                )));
            }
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
        format!("https://github.com/{}/releases/download/{}/{}", self.repository, self.tag, file.file)
    }

    /// Fails unless the pin is for the release `content` names and holds exactly the asset packs it wants.
    pub fn agrees_with(&self, content: &AssetsContent) -> Result<(), PinError> {
        if self.tag != content.release {
            return Err(PinError::Disagree(format!(
                "content names release {} but the pin is for {}",
                content.release, self.tag
            )));
        }
        let pinned: Vec<&str> = self.asset_packs.keys().map(String::as_str).collect();
        let mut wanted: Vec<&str> = content.asset_packs.iter().map(String::as_str).collect();
        wanted.sort_unstable();
        wanted.dedup();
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

    fn content(release: &str, asset_packs: &[&str]) -> AssetsContent {
        AssetsContent {
            release: release.into(),
            asset_packs: asset_packs.iter().map(|asset_pack| (*asset_pack).to_owned()).collect(),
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

    #[test]
    fn content_and_pin_must_name_the_same_release_and_asset_packs() {
        let pin = Pin::parse(&pin_text(HEX40, HEX64)).expect("parses");
        assert_eq!(pin.agrees_with(&content("v1", &["a"])), Ok(()));
        assert!(pin.agrees_with(&content("v2", &["a"])).is_err());
        assert!(pin.agrees_with(&content("v1", &["a", "b"])).is_err());
        assert!(pin.agrees_with(&content("v1", &[])).is_err());
    }
}
