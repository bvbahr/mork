//! What a server tells a client about its world before it streams it, and what a client holds to
//! compare it with. The session block is sized from the server's (D-VJ4AJBXXRDPTBKNA), the
//! handshake refuses a client the two disagree for, and the same type is the client's own side of
//! that comparison, so one function judges both.

use std::path::Path;

use crate::content::{
    ActorsContent, AssetsContent, BlocksContent, Content, ContentError, MovementContent, WorldgenContent,
};
use crate::identity::{
    BUILD_ID, Identified, IdentityHasher, MORK_BUILD_ID_BYTES, MorkContentIdentity, STRUCTURAL_SCHEMA,
};
use crate::protocol::{JoinRefusal, PROTOCOL_VERSION};
use crate::world::VoxelWidth;
use crate::world::worldgen::WORLDGEN_VERSION;

/// The most packs an announcement lists.
pub const MORK_MAX_PACKS: usize = 8;

/// The field a pack name sits in: its text, at most 32 bytes, and at least one NUL.
pub const MORK_PACK_NAME_BYTES: usize = 33;

/// A fixed-size record, so that it lives in the core's blocks and crosses the C API as plain data.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkAnnouncement {
    /// The announcing build's stamp name (`identity::BUILD_ID`): its commit, marked when the tree
    /// differed from it, NUL-padded; informational, never compared.
    pub build_id: [u8; MORK_BUILD_ID_BYTES],
    pub protocol_version: u32,
    pub worldgen_version: u32,
    /// How many block ids the world uses: the ids are `0..block_kinds`.
    pub block_kinds: u32,
    /// How many of `packs` are names.
    pub pack_count: u32,
    pub content: MorkContentIdentity,
    /// The packs the world runs, each NUL-padded.
    pub packs: [[u8; MORK_PACK_NAME_BYTES]; MORK_MAX_PACKS],
}

/// The announcement of nothing: what a view shows before a server has announced anything.
impl Default for MorkAnnouncement {
    fn default() -> Self {
        Self {
            build_id: [0; MORK_BUILD_ID_BYTES],
            protocol_version: 0,
            worldgen_version: 0,
            block_kinds: 0,
            pack_count: 0,
            content: MorkContentIdentity::default(),
            packs: [[0; MORK_PACK_NAME_BYTES]; MORK_MAX_PACKS],
        }
    }
}

/// The text a NUL-padded field holds; `None` unless it is printable ASCII, a NUL, and nothing but NULs.
fn padded_text(field: &[u8]) -> Option<&str> {
    let end = field.iter().position(|byte| *byte == 0)?;
    let (text, padding) = field.split_at(end);
    let printable = text.iter().all(u8::is_ascii_graphic);
    (printable && padding.iter().all(|byte| *byte == 0)).then(|| std::str::from_utf8(text).ok()).flatten()
}

impl MorkAnnouncement {
    /// What this build announces, or compares against, with the content in `folder`.
    pub fn of_this_build(folder: &Path) -> Result<Self, ContentError> {
        let assets = AssetsContent::load(folder)?;
        let actors = ActorsContent::load(folder)?;
        let movement = MovementContent::load(folder)?;
        let blocks = BlocksContent::load(folder)?;
        let worldgen = WorldgenContent::load(folder)?;
        let mut structural = IdentityHasher::new();
        structural.u32(STRUCTURAL_SCHEMA);
        blocks.feed_structural(&mut structural);
        worldgen.feed_structural(&mut structural);
        assets.feed_structural(&mut structural);
        actors.feed_structural(&mut structural);
        movement.feed_structural(&mut structural);
        // The full digest continues from the structural one, so it covers everything it does.
        let mut full = structural;
        blocks.feed_tunable(&mut full);
        worldgen.feed_tunable(&mut full);
        assets.feed_tunable(&mut full);
        actors.feed_tunable(&mut full);
        movement.feed_tunable(&mut full);
        let mut packs = [[0; MORK_PACK_NAME_BYTES]; MORK_MAX_PACKS];
        for (field, name) in packs.iter_mut().zip(&assets.packs) {
            field[..name.len()].copy_from_slice(name.as_bytes());
        }
        Ok(Self {
            build_id: BUILD_ID,
            protocol_version: PROTOCOL_VERSION,
            worldgen_version: WORLDGEN_VERSION,
            block_kinds: blocks.table().kinds,
            pack_count: u32::try_from(assets.packs.len()).expect("the content check bounds the packs"),
            content: MorkContentIdentity { structural: structural.finish(), full: full.finish() },
            packs,
        })
    }

    /// What a client of this core with content of `content` is, to hold a server against: the
    /// versions and the build are the code's, so that no caller can speak for the core, and the
    /// palette and the packs are the content's own business, which only the identities compare.
    #[must_use]
    pub fn of_this_core(content: MorkContentIdentity) -> Self {
        Self {
            build_id: BUILD_ID,
            protocol_version: PROTOCOL_VERSION,
            worldgen_version: WORLDGEN_VERSION,
            block_kinds: 0,
            pack_count: 0,
            content,
            packs: [[0; MORK_PACK_NAME_BYTES]; MORK_MAX_PACKS],
        }
    }

    pub fn voxel_width(&self) -> Option<VoxelWidth> {
        VoxelWidth::for_kinds(self.block_kinds)
    }

    /// The build id as text.
    pub fn build(&self) -> Option<&str> {
        padded_text(&self.build_id)
    }

    /// The names of the packs the world runs.
    pub fn pack_names(&self) -> impl Iterator<Item = &str> {
        self.packs.iter().take(self.pack_count as usize).filter_map(|field| padded_text(field))
    }

    /// Whether the record holds what a peer may send: text where text goes, nothing past the packs
    /// it counts, and a palette the chunk store can hold. The wire accepts nothing else.
    pub fn is_well_formed(&self) -> bool {
        let count = self.pack_count as usize;
        count <= MORK_MAX_PACKS
            && self.build().is_some()
            && self.voxel_width().is_some()
            && self.packs[..count].iter().all(|field| padded_text(field).is_some_and(|name| !name.is_empty()))
            && self.packs[count..].iter().flatten().all(|byte| *byte == 0)
    }

    /// Why a client that holds `self` cannot play on a server that announces `theirs`; the first
    /// that applies, in the order a peer can still be understood: what the wire means, what the
    /// world is made of, what its values are. The build id is not compared (`identity::BUILD_ID`).
    pub fn disagreement(&self, theirs: &Self) -> Option<JoinRefusal> {
        self.protocol_disagreement(theirs.protocol_version).or({
            if self.worldgen_version != theirs.worldgen_version {
                Some(JoinRefusal::WorldgenVersion)
            } else if self.content.structural != theirs.content.structural {
                Some(JoinRefusal::StructuralContent)
            } else if self.content.full != theirs.content.full {
                Some(JoinRefusal::FullContent)
            } else {
                None
            }
        })
    }

    /// The first check, alone: all a server knows of a client before it has answered its hello.
    pub fn protocol_disagreement(&self, theirs: u32) -> Option<JoinRefusal> {
        (self.protocol_version != theirs).then_some(JoinRefusal::ProtocolVersion)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> MorkAnnouncement {
        MorkAnnouncement::of_this_build(&crate::content::tests_support::shipped())
            .expect("the shipped content announces")
    }

    #[test]
    fn this_builds_announcement_is_well_formed_and_agrees_with_itself() {
        let announcement = shipped();
        assert!(announcement.is_well_formed());
        assert_eq!(announcement.disagreement(&announcement), None);
        assert!(announcement.pack_names().eq(["skelly.bestiary"]));
        let blocks = BlocksContent::load(&crate::content::tests_support::shipped()).expect("the shipped blocks load");
        assert_eq!(announcement.block_kinds, blocks.table().kinds);
    }

    #[test]
    fn each_disagreement_is_named_in_the_order_a_peer_can_still_be_understood() {
        let ours = shipped();
        let skewed = |change: fn(&mut MorkAnnouncement)| {
            let mut theirs = ours;
            change(&mut theirs);
            ours.disagreement(&theirs)
        };
        assert_eq!(skewed(|theirs| theirs.build_id = [b'x'; MORK_BUILD_ID_BYTES]), None, "a build is not compared");
        assert_eq!(skewed(|theirs| theirs.protocol_version += 1), Some(JoinRefusal::ProtocolVersion));
        assert_eq!(skewed(|theirs| theirs.worldgen_version += 1), Some(JoinRefusal::WorldgenVersion));
        assert_eq!(skewed(|theirs| theirs.content.structural += 1), Some(JoinRefusal::StructuralContent));
        assert_eq!(skewed(|theirs| theirs.content.full += 1), Some(JoinRefusal::FullContent));
        let everything = |theirs: &mut MorkAnnouncement| {
            theirs.protocol_version += 1;
            theirs.worldgen_version += 1;
            theirs.content.structural += 1;
        };
        assert_eq!(skewed(everything), Some(JoinRefusal::ProtocolVersion));
    }

    #[test]
    fn tuning_keeps_the_structural_identity_and_a_change_of_structure_moves_it() {
        /// A scratch folder that goes when the test ends, by a panic too.
        struct Scratch(std::path::PathBuf);
        impl Drop for Scratch {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        let shipped_folder = crate::content::tests_support::shipped();
        let shipped = shipped();
        let scratch = Scratch(std::env::temp_dir().join(format!("mork-announcement-{}", std::process::id())));
        let folder = &scratch.0;
        std::fs::create_dir_all(folder).expect("a scratch folder");
        for file in [ActorsContent::FILE, MovementContent::FILE, BlocksContent::FILE, WorldgenContent::FILE] {
            std::fs::copy(shipped_folder.join(file), folder.join(file)).expect("the shipped file");
        }
        let announce = |file: &str, text: &str| {
            std::fs::write(folder.join(file), text).expect("the scratch file");
            MorkAnnouncement::of_this_build(folder).expect("the content announces")
        };
        let assets = |text| announce(AssetsContent::FILE, text);
        let retuned = assets(r#"{"release": "v9", "packs": ["skelly.bestiary"], "models": ["shambler"]}"#);
        assert_eq!(retuned.content.structural, shipped.content.structural);
        assert_ne!(retuned.content.full, shipped.content.full);
        let extended =
            assets(r#"{"release": "v0.16.0", "packs": ["skelly.bestiary", "more"], "models": ["shambler"]}"#);
        assert_ne!(extended.content.structural, shipped.content.structural);
        assert!(extended.pack_names().eq(["skelly.bestiary", "more"]));

        let movement = std::fs::read_to_string(shipped_folder.join(MovementContent::FILE)).expect("shipped movement");
        let faster = announce(MovementContent::FILE, &movement.replace("\"walk_speed\": 5.0", "\"walk_speed\": 6.0"));
        assert_ne!(faster.content.full, shipped.content.full, "a peer that predicts with a speed must share it");

        assets(&std::fs::read_to_string(shipped_folder.join(AssetsContent::FILE)).expect("the shipped assets"));
        let shipped_json = |file: &str| -> serde_json::Value {
            serde_json::from_str(&std::fs::read_to_string(shipped_folder.join(file)).expect("read"))
                .expect("the shipped file is JSON")
        };
        let actors = ActorsContent::load(&shipped_folder).expect("the shipped actors load");
        // A kind first by key renumbers every kind after it; a model is what a kind is drawn as.
        let mut renumbered = shipped_json(ActorsContent::FILE);
        renumbered["kinds"]["a.first:kind"] = serde_json::json!({"model": "shambler"});
        let mut redrawn = shipped_json(ActorsContent::FILE);
        redrawn["kinds"][&actors.player]["model"] = "bogling".into();
        for changed in [renumbered, redrawn] {
            let changed = announce(ActorsContent::FILE, &changed.to_string());
            assert_ne!(changed.content.structural, shipped.content.structural);
        }
        announce(ActorsContent::FILE, &shipped_json(ActorsContent::FILE).to_string());
        let blocks = shipped_json(BlocksContent::FILE);
        let (lamp, _) = blocks.as_object().expect("keyed").iter().find(|(_, b)| b["emission"] != 0).expect("a lamp");
        // Tuning (D-4LRBHAGACUTIZZP6): what a block emits, whether it stops an actor, its colour.
        for (field, value) in
            [("emission", 13.into()), ("solid", false.into()), ("colour", serde_json::json!([1, 2, 3]))]
        {
            let mut tuned = blocks.clone();
            tuned[lamp][field] = value;
            let tuned = announce(BlocksContent::FILE, &tuned.to_string());
            assert_eq!(tuned.content.structural, shipped.content.structural, "{field} is tuning");
            assert_ne!(tuned.content.full, shipped.content.full, "{field} is content a peer shares");
        }
        let mut shaded = blocks.clone();
        shaded[lamp]["opaque"] = true.into();
        shaded[lamp]["emission"] = 0.into();
        let shaded = announce(BlocksContent::FILE, &shaded.to_string());
        assert_ne!(shaded.content.structural, shipped.content.structural, "where sky light starts is structural");
        let mut added = blocks.clone();
        added["mork.test:marble"] = blocks[lamp].clone();
        let added = announce(BlocksContent::FILE, &added.to_string());
        assert_ne!(added.content.structural, shipped.content.structural, "a new block renumbers the palette");
        assert_eq!(added.block_kinds, shipped.block_kinds + 1);

        announce(BlocksContent::FILE, &blocks.to_string());
        let mut worldgen = shipped_json(WorldgenContent::FILE);
        worldgen["shape"]["storey"] = 9.into();
        let taller = announce(WorldgenContent::FILE, &worldgen.to_string());
        assert_ne!(taller.content.structural, shipped.content.structural, "terrain is structural");
    }

    #[test]
    fn a_record_no_build_makes_is_not_well_formed() {
        let well = shipped();
        let broken = |change: fn(&mut MorkAnnouncement)| {
            let mut announcement = well;
            change(&mut announcement);
            announcement.is_well_formed()
        };
        assert!(!broken(|a| a.pack_count = u32::try_from(MORK_MAX_PACKS).expect("a few packs") + 1));
        assert!(!broken(|a| a.pack_count = 0), "a name past the count");
        assert!(!broken(|a| a.packs[0][0] = 0), "a counted pack without a name");
        assert!(!broken(|a| a.packs[0][1] = b' '), "a space is not printable name text");
        assert!(!broken(|a| a.build_id[MORK_BUILD_ID_BYTES - 1] = b'x'), "text after padding");
        assert!(!broken(|a| a.block_kinds = 0));
        assert!(!broken(|a| a.block_kinds = u32::MAX));
    }
}
