//! The stamp the asset tool writes beside the asset packs it unpacks, naming what the folder was unpacked
//! from: its layout, the manifest's digest and each asset pack's. Its format is defined here, once, for the
//! tool that writes it and the content load that reads it. The load holds the folder to the content's
//! `assets.json` through it, so a folder that lacks a wanted asset pack, or holds one or the manifest at
//! another digest, fails the load by name before the manifest or any asset file is read, without hashing the
//! unpacked files:
//! the archives' digests, which the tool verified, already say what they hold.

use std::collections::BTreeMap;
use std::path::Path;

use super::files;
use crate::content::AssetsContent;

/// The stamp's file name in the folder of unpacked asset packs.
pub const STAMP_FILE: &str = ".unpacked";

/// How the folder is laid out, the stamp's first line, so a folder laid out otherwise is unpacked again and
/// never read: a change to what is placed beside the asset packs changes this line.
const LAYOUT: &str = "layout: the asset packs, and the manifest trimmed to them";

/// The manifest's line's name, the stamp's second.
const MANIFEST: &str = "manifest";

/// What a folder of unpacked asset packs was unpacked from: the archives' digests, as the pin names them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    /// The manifest's digest.
    pub manifest: String,
    /// Each asset pack's digest, by its name.
    pub asset_packs: BTreeMap<String, String>,
}

impl Stamp {
    /// The stamp's text: the layout, the manifest's line, then a line per asset pack in the order of their
    /// names, each a name and a digest.
    #[must_use]
    pub fn text(&self) -> String {
        let lines = std::iter::once((MANIFEST, &self.manifest))
            .chain(self.asset_packs.iter().map(|(name, digest)| (name.as_str(), digest)));
        lines.fold(format!("{LAYOUT}\n"), |text, (name, digest)| text + name + " " + digest + "\n")
    }

    /// The stamp `text` holds; fails unless it is one `text` writes.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        if lines.next() != Some(LAYOUT) {
            return Err("the folder is laid out otherwise: unpack it again".to_owned());
        }
        let mut named = lines.map(|line| {
            line.split_once(' ')
                .filter(|(name, digest)| !name.is_empty() && !digest.is_empty())
                .ok_or_else(|| format!("{line:?} is not a name and a digest"))
        });
        let manifest = match named.next().transpose()? {
            Some((MANIFEST, digest)) => digest.to_owned(),
            _ => return Err(format!("the line after the layout is not the {MANIFEST}'s")),
        };
        let mut asset_packs = BTreeMap::new();
        for line in named {
            let (name, digest) = line?;
            if asset_packs.insert(name.to_owned(), digest.to_owned()).is_some() {
                return Err(format!("asset pack {name} is stamped twice"));
            }
        }
        let stamp = Self { manifest, asset_packs };
        // Lines out of order, or not ended as written, are another tool's.
        if stamp.text() == text { Ok(stamp) } else { Err("it is not written as the asset tool writes one".to_owned()) }
    }

    /// The stamp of the folder `assets`.
    pub fn load(assets: &Path) -> Result<Self, String> {
        let path = assets.join(STAMP_FILE);
        let text = files::text(&path).map_err(|error| error.to_string())?;
        Self::parse(&text).map_err(|why| format!("{}: {why}", path.display()))
    }

    /// Fails, naming the asset pack and the digest `assets` wants of it, unless the folder holds every
    /// asset pack `assets` wants and the manifest, each at the digest it names. Asset packs it holds besides
    /// are no concern of this content. The caller names the folder.
    pub fn validate_against_assets(&self, assets: &AssetsContent) -> Result<(), String> {
        if self.manifest != assets.manifest {
            return Err(format!("the manifest is unpacked at {}, not at {}", self.manifest, assets.manifest));
        }
        assets.asset_packs.iter().try_for_each(|(name, wanted)| match self.asset_packs.get(name) {
            None => Err(format!("asset pack {name} at {wanted} is not unpacked")),
            Some(held) if held != wanted => Err(format!("asset pack {name} is unpacked at {held}, not at {wanted}")),
            Some(_) => Ok(()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "4b0e0940543292509597c2b83fe689977fa622d6ab4bcce78cac78af3d344d6b";
    const TWO: &str = "a03bed24a2ed09379f9e3eb29822051da6c6455afcad62ae4136fb26ac9e1663";

    fn stamp(asset_packs: &[(&str, &str)]) -> Stamp {
        let asset_packs = asset_packs.iter().map(|&(name, digest)| (name.to_owned(), digest.to_owned())).collect();
        Stamp { manifest: ONE.to_owned(), asset_packs }
    }

    fn wanting(asset_packs: &[(&str, &str)]) -> AssetsContent {
        let Stamp { manifest, asset_packs } = stamp(asset_packs);
        AssetsContent { release: "v1".to_owned(), manifest, asset_packs }
    }

    /// The harness may not depend on this crate, so its one spelling of `STAMP_FILE`, the name its runs look for
    /// unpacked assets by (`tools/harness/src/layout.rs`), is held to it here, and moves with it.
    #[test]
    fn the_harness_looks_for_the_stamp_by_its_name() {
        let layout = include_str!("../../../tools/harness/src/layout.rs");
        let spelled = format!(r#"pub const UNPACKED_STAMP: &str = "{STAMP_FILE}";"#);
        assert!(layout.contains(&spelled), "the harness's layout.rs names the stamp otherwise than {spelled}");
        assert_eq!(layout.matches(STAMP_FILE).count(), 1, "the harness's layout.rs spells the stamp's name once");
    }

    /// The text the asset tool wrote before the format moved into the core, so a folder unpacked then is kept.
    #[test]
    fn a_stamp_is_written_as_the_asset_tool_wrote_it_and_parses_back() {
        let held = stamp(&[("p", TWO), ("a", ONE)]);
        let text = format!("{LAYOUT}\nmanifest {ONE}\na {ONE}\np {TWO}\n");
        assert_eq!(held.text(), text);
        assert_eq!(Stamp::parse(&text), Ok(held));
    }

    #[test]
    fn a_stamp_of_another_layout_or_shape_is_refused() {
        let text = stamp(&[("a", ONE)]).text();
        let refused = |text: &str| Stamp::parse(text).expect_err(text);
        assert_eq!(
            refused(&text.replacen("layout:", "layout 2:", 1)),
            "the folder is laid out otherwise: unpack it again"
        );
        assert_eq!(refused(""), "the folder is laid out otherwise: unpack it again");
        assert_eq!(refused(&format!("{LAYOUT}\na {ONE}\n")), "the line after the layout is not the manifest's");
        assert_eq!(refused(&format!("{text}a {TWO}\n")), "asset pack a is stamped twice");
        assert_eq!(refused(&format!("{text}b\n")), r#""b" is not a name and a digest"#);
        let written = "it is not written as the asset tool writes one";
        assert_eq!(refused(&format!("{LAYOUT}\nmanifest {ONE}\nb {ONE}\na {ONE}\n")), written, "out of order");
        assert_eq!(refused(text.trim_end()), written, "not ended as written");
    }

    #[test]
    fn a_folder_holds_what_content_wants_with_any_more_besides() {
        let held = stamp(&[("a", ONE), ("b", TWO)]);
        assert_eq!(held.validate_against_assets(&wanting(&[("a", ONE), ("b", TWO)])), Ok(()));
        assert_eq!(held.validate_against_assets(&wanting(&[("b", TWO)])), Ok(()), "an asset pack unpacked besides");
        assert_eq!(held.validate_against_assets(&wanting(&[])), Ok(()));
    }

    /// The three ways a folder falls short of content, each naming the asset pack and the digest content wants.
    #[test]
    fn a_missing_asset_pack_one_at_another_digest_and_another_manifest_are_named_with_their_digests() {
        let held = stamp(&[("a", ONE)]);
        assert_eq!(
            held.validate_against_assets(&wanting(&[("a", ONE), ("b", TWO)])),
            Err(format!("asset pack b at {TWO} is not unpacked"))
        );
        assert_eq!(
            held.validate_against_assets(&wanting(&[("a", TWO)])),
            Err(format!("asset pack a is unpacked at {ONE}, not at {TWO}"))
        );
        let other_manifest = AssetsContent { manifest: TWO.to_owned(), ..wanting(&[("a", ONE)]) };
        assert_eq!(
            held.validate_against_assets(&other_manifest),
            Err(format!("the manifest is unpacked at {ONE}, not at {TWO}"))
        );
    }
}
