//! What a server tells a client about its world before it streams it, and what a client holds to
//! compare it with. The session block is sized from the server's (D-VJ4AJBXXRDPTBKNA), the
//! handshake declines a client the two disagree for, and the same type is the client's own side of
//! that comparison, so one function judges both.

use crate::content::SharedContent;
use crate::identity::{BUILD_ID, MORK_BUILD_ID_BYTES, MorkContentIdentity};
use crate::protocol::{Decline, MorkDeclineDetail, PROTOCOL_DIGEST};
use crate::world::VoxelWidth;
use crate::world::worldgen::WORLDGEN_VERSION;

/// The most asset packs an announcement lists.
pub const MORK_MAX_ASSET_PACKS: usize = 8;

/// The field an asset pack name sits in: its text, at most 32 bytes, and at least one NUL.
pub const MORK_ASSET_PACK_NAME_BYTES: usize = 33;

/// A fixed-size record, so that it lives in the blocks the client lends the core and crosses the
/// C API as plain data.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkAnnouncement {
    /// The announcing build's stamp name (`identity::BUILD_ID`): its commit, marked when the tree
    /// differed from it, NUL-padded; informational, never compared.
    pub build_id: [u8; MORK_BUILD_ID_BYTES],
    pub worldgen_version: u32,
    /// How many block ids the world uses: the ids are `0..block_kinds`.
    pub block_kinds: u32,
    /// How many of `asset_packs` are names.
    pub asset_pack_count: u32,
    /// Which protocol the build speaks (`protocol::PROTOCOL_DIGEST`); after the `u32`s, so that it
    /// starts on its own alignment with no padding before it.
    pub protocol_digest: u64,
    pub content: MorkContentIdentity,
    /// The asset packs the world runs, each NUL-padded.
    pub asset_packs: [[u8; MORK_ASSET_PACK_NAME_BYTES]; MORK_MAX_ASSET_PACKS],
}

/// The announcement of nothing: what a view shows before a server has announced anything.
impl Default for MorkAnnouncement {
    fn default() -> Self {
        Self {
            build_id: [0; MORK_BUILD_ID_BYTES],
            worldgen_version: 0,
            block_kinds: 0,
            asset_pack_count: 0,
            protocol_digest: 0,
            content: MorkContentIdentity::default(),
            asset_packs: [[0; MORK_ASSET_PACK_NAME_BYTES]; MORK_MAX_ASSET_PACKS],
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
    /// What this build announces, or compares against, with `shared` content; the asset packs in the
    /// order of their names.
    pub fn of_this_build(shared: &SharedContent) -> Self {
        let assets = shared.assets();
        let mut asset_packs = [[0; MORK_ASSET_PACK_NAME_BYTES]; MORK_MAX_ASSET_PACKS];
        for (field, name) in asset_packs.iter_mut().zip(assets.asset_packs.keys()) {
            field[..name.len()].copy_from_slice(name.as_bytes());
        }
        Self {
            build_id: BUILD_ID,
            worldgen_version: WORLDGEN_VERSION,
            block_kinds: shared.table().kinds,
            asset_pack_count: u32::try_from(assets.asset_packs.len())
                .expect("the content check bounds the asset packs"),
            protocol_digest: PROTOCOL_DIGEST,
            content: MorkContentIdentity::of(shared),
            asset_packs,
        }
    }

    /// What a client of this core with content of `content` is, to hold a server against: the
    /// protocol digest, the worldgen version and the build are the code's, so that no caller can
    /// speak for the core, and the palette and the asset packs are the content's own business,
    /// which only the identities compare.
    #[must_use]
    pub fn of_this_core(content: MorkContentIdentity) -> Self {
        Self {
            build_id: BUILD_ID,
            worldgen_version: WORLDGEN_VERSION,
            block_kinds: 0,
            asset_pack_count: 0,
            protocol_digest: PROTOCOL_DIGEST,
            content,
            asset_packs: [[0; MORK_ASSET_PACK_NAME_BYTES]; MORK_MAX_ASSET_PACKS],
        }
    }

    pub fn voxel_width(&self) -> Option<VoxelWidth> {
        VoxelWidth::for_kinds(self.block_kinds)
    }

    /// The build id as text.
    pub fn build(&self) -> Option<&str> {
        padded_text(&self.build_id)
    }

    /// The names of the asset packs the world runs.
    pub fn asset_pack_names(&self) -> impl Iterator<Item = &str> {
        self.asset_packs.iter().take(self.asset_pack_count as usize).filter_map(|field| padded_text(field))
    }

    /// Whether the record holds what a peer may send: text where text goes, nothing past the asset packs
    /// it counts, and a palette the chunk store can hold. The wire accepts nothing else.
    pub fn is_well_formed(&self) -> bool {
        let count = self.asset_pack_count as usize;
        count <= MORK_MAX_ASSET_PACKS
            && self.build().is_some()
            && self.voxel_width().is_some()
            && self.asset_packs[..count].iter().all(|field| padded_text(field).is_some_and(|name| !name.is_empty()))
            && self.asset_packs[count..].iter().flatten().all(|byte| *byte == 0)
    }

    /// Why a client that holds `self` cannot play on a server that announces `server`, with what
    /// differed: the first that applies, in the order a peer can still be understood: what the
    /// wire means, what the world is made of, what its values are. The build id is not compared
    /// (`identity::BUILD_ID`).
    pub fn disagreement(&self, server: &Self) -> Option<(Decline, MorkDeclineDetail)> {
        let client = self;
        Self::protocol_disagreement(client.protocol_digest, server.protocol_digest).or_else(|| {
            let (theirs, ours) = (server.content, client.content);
            if client.worldgen_version != server.worldgen_version {
                let (client, server) = (client.worldgen_version, server.worldgen_version);
                let detail =
                    MorkDeclineDetail::of(format_args!("the worldgen version: client {client}, server {server}"));
                Some((Decline::WorldgenVersion, detail))
            } else if ours.structural != theirs.structural {
                let detail = digests("the content's structural identity", ours.structural, theirs.structural);
                Some((Decline::StructuralContent, detail))
            } else if ours.full != theirs.full {
                Some((Decline::FullContent, digests("the content's full digest", ours.full, theirs.full)))
            } else {
                None
            }
        })
    }

    /// The first check, alone, of the protocol digests a client's hello and a server's
    /// announcement carry: all a server knows of a client before it has answered its hello.
    pub fn protocol_disagreement(client: u64, server: u64) -> Option<(Decline, MorkDeclineDetail)> {
        (client != server).then(|| (Decline::ProtocolDigest, digests("the protocol digest", client, server)))
    }
}

/// The detail of a decline for two digests that differ, the client's and the server's, in the
/// form both sides' logs give a digest in.
fn digests(what: &str, client: u64, server: u64) -> MorkDeclineDetail {
    MorkDeclineDetail::of(format_args!("{what}: client {client:#018x}, server {server:#018x}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> MorkAnnouncement {
        MorkAnnouncement::of_this_build(&crate::content::tests_support::base_shared())
    }

    #[test]
    fn this_builds_announcement_is_well_formed_and_agrees_with_itself() {
        let announcement = base();
        assert!(announcement.is_well_formed());
        assert_eq!(announcement.disagreement(&announcement), None);
        assert!(announcement.asset_pack_names().eq(["skelly.bestiary", "skelly.body"]));
        assert_eq!(announcement.block_kinds, crate::content::tests_support::base_blocks().kinds);
    }

    #[test]
    fn each_disagreement_is_named_in_the_order_a_peer_can_still_be_understood() {
        let ours = base();
        let skewed = |change: fn(&mut MorkAnnouncement)| {
            let mut theirs = ours;
            change(&mut theirs);
            ours.disagreement(&theirs).map(|(reason, _)| reason)
        };
        assert_eq!(skewed(|theirs| theirs.build_id = [b'x'; MORK_BUILD_ID_BYTES]), None, "a build is not compared");
        assert_eq!(skewed(|theirs| theirs.protocol_digest ^= 1), Some(Decline::ProtocolDigest));
        assert_eq!(skewed(|theirs| theirs.worldgen_version += 1), Some(Decline::WorldgenVersion));
        assert_eq!(skewed(|theirs| theirs.content.structural += 1), Some(Decline::StructuralContent));
        assert_eq!(skewed(|theirs| theirs.content.full += 1), Some(Decline::FullContent));
        let everything = |theirs: &mut MorkAnnouncement| {
            theirs.protocol_digest ^= 1;
            theirs.worldgen_version += 1;
            theirs.content.structural += 1;
        };
        assert_eq!(skewed(everything), Some(Decline::ProtocolDigest));
    }

    /// Each disagreement says what differed with both values, the client's first, as both sides
    /// log it (D-WKXBE4UQWRSC7MZS).
    #[test]
    fn each_disagreement_gives_the_client_s_value_and_the_server_s() {
        let client = MorkAnnouncement {
            protocol_digest: 0x0123_4567_89ab_cdef,
            worldgen_version: 3,
            content: MorkContentIdentity { structural: 1, full: 0xffff_ffff_ffff_ffff },
            ..base()
        };
        let detail = |change: fn(&mut MorkAnnouncement)| {
            let mut server = client;
            change(&mut server);
            let (_, detail) = client.disagreement(&server).expect("they disagree");
            detail.text().to_owned()
        };
        assert_eq!(
            detail(|server| server.protocol_digest = 0x10),
            "the protocol digest: client 0x0123456789abcdef, server 0x0000000000000010"
        );
        assert_eq!(detail(|server| server.worldgen_version = 4), "the worldgen version: client 3, server 4");
        assert_eq!(
            detail(|server| server.content.structural = 2),
            "the content's structural identity: client 0x0000000000000001, server 0x0000000000000002"
        );
        assert_eq!(
            detail(|server| server.content.full = 0),
            "the content's full digest: client 0xffffffffffffffff, server 0x0000000000000000"
        );
    }

    #[test]
    fn a_record_no_build_makes_is_not_well_formed() {
        let well = base();
        let broken = |change: fn(&mut MorkAnnouncement)| {
            let mut announcement = well;
            change(&mut announcement);
            announcement.is_well_formed()
        };
        assert!(!broken(|a| a.asset_pack_count = u32::try_from(MORK_MAX_ASSET_PACKS).expect("a few asset packs") + 1));
        assert!(!broken(|a| a.asset_pack_count = 0), "a name past the count");
        assert!(!broken(|a| a.asset_packs[0][0] = 0), "a counted asset pack without a name");
        assert!(!broken(|a| a.asset_packs[0][1] = b' '), "a space is not printable name text");
        assert!(!broken(|a| a.build_id[MORK_BUILD_ID_BYTES - 1] = b'x'), "text after padding");
        assert!(!broken(|a| a.block_kinds = 0));
        assert!(!broken(|a| a.block_kinds = u32::MAX));
    }
}
