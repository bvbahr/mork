//! What a server tells a client about its world before it streams it, and what a client holds to
//! compare it with. The session block is sized from the server's (D-VJ4AJBXXRDPTBKNA), the
//! handshake declines a client the two disagree for, and the same type is the client's own side of
//! that comparison, so one function judges both.

use crate::content::{ExtentContent, MAX_SERVER_ACTORS, MAX_SUBSCRIPTIONS, SharedContent};
use crate::identity::{BuildId, MORK_BUILD_ID_BYTES, MorkContentIdentity};
use crate::protocol::{Decline, MorkDeclineDetail, PROTOCOL_DIGEST};
use crate::world::worldgen::WORLDGEN_VERSION;

/// A fixed-size record, so that it lives in the blocks the client lends the core and crosses the
/// C API as plain data. What the content is made of, its palette and its asset packs, is not in
/// it: the client holds the server's content before it plays (the content stage), and reads it there.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkAnnouncement {
    /// The announcing build's stamp name (`identity::BuildId`): its commit, marked when the tree
    /// differed from it, NUL-padded; informational, never compared. Empty for a client's own record,
    /// which announces nothing.
    pub build_id: [u8; MORK_BUILD_ID_BYTES],
    pub worldgen_version: u32,
    /// Which protocol the build speaks (`protocol::PROTOCOL_DIGEST`); after the `u32`, so that it
    /// starts on its own alignment with no padding before it.
    pub protocol_digest: u64,
    /// The identity of the server's shared content, which the client holds before it joins.
    pub content: MorkContentIdentity,
    /// The actor slots the server's table holds (`capacity.actors`), which the client sizes what it holds of each
    /// slot by (D-VJ4AJBXXRDPTBKNA): no actor the server tells has an id at or past it. 0 for a client's own record,
    /// which has no table.
    pub actors: u32,
    /// How far the server lets a client see, on the ground and up and down, in metres, as its content states it:
    /// the client turns them into chunks by the rule both peers share (`content::reach`), so a client clamped to
    /// them follows exactly what the server lets it. 0 for a client's own record.
    pub view_horizontal_m: u32,
    pub view_vertical_m: u32,
}

/// The announcement of nothing: what a view shows before a server has announced anything.
impl Default for MorkAnnouncement {
    fn default() -> Self {
        Self {
            build_id: [0; MORK_BUILD_ID_BYTES],
            worldgen_version: 0,
            protocol_digest: 0,
            content: MorkContentIdentity::default(),
            actors: 0,
            view_horizontal_m: 0,
            view_vertical_m: 0,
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
    /// What the server of `build` announces with `shared` content, of no actor slots and no view distance: a server
    /// says its own (`with_actors`, `with_view_distance`).
    pub fn of_this_build(shared: &SharedContent, build: BuildId) -> Self {
        Self {
            build_id: build.field(),
            worldgen_version: WORLDGEN_VERSION,
            protocol_digest: PROTOCOL_DIGEST,
            content: MorkContentIdentity::of(shared),
            actors: 0,
            view_horizontal_m: 0,
            view_vertical_m: 0,
        }
    }

    /// This announcement of a server that lets a client see `view_distance`.
    #[must_use]
    pub const fn with_view_distance(self, view_distance: ExtentContent) -> Self {
        Self { view_horizontal_m: view_distance.horizontal_m, view_vertical_m: view_distance.vertical_m, ..self }
    }

    /// How far the server lets a client see.
    pub const fn view_distance(&self) -> ExtentContent {
        ExtentContent { horizontal_m: self.view_horizontal_m, vertical_m: self.view_vertical_m }
    }

    /// This announcement of a server whose table holds `actors` slots.
    #[must_use]
    pub const fn with_actors(self, actors: u32) -> Self {
        Self { actors, ..self }
    }

    /// What a client of this core is, to hold a server against: the protocol digest and the worldgen
    /// version are the code's, so that no caller can speak for the core. The content is not judged:
    /// the client takes the server's. Nor is the build, so it carries none.
    #[must_use]
    pub fn of_this_core() -> Self {
        Self {
            build_id: [0; MORK_BUILD_ID_BYTES],
            worldgen_version: WORLDGEN_VERSION,
            protocol_digest: PROTOCOL_DIGEST,
            content: MorkContentIdentity::default(),
            actors: 0,
            view_horizontal_m: 0,
            view_vertical_m: 0,
        }
    }

    /// The build id as text.
    pub fn build(&self) -> Option<&str> {
        padded_text(&self.build_id)
    }

    /// Whether the record holds what a peer may send: a build id of text, no more actor slots than a server may
    /// declare, and a view distance a server's content may state, within the world's height and the chunks one
    /// client may follow. The wire accepts nothing else.
    pub fn is_well_formed(&self) -> bool {
        let view_distance = self.view_distance();
        self.build().is_some()
            && self.actors <= MAX_SERVER_ACTORS
            && view_distance.validate().is_ok()
            && view_distance.followed_chunks() <= MAX_SUBSCRIPTIONS
    }

    /// Why a client that holds `self` cannot play on a server that announces `server`, with what
    /// differed: the first that applies, in the order a peer can still be understood: what the
    /// wire means, then what the terrain is. Neither the build id (`identity::BuildId`) nor the
    /// content is compared: the client takes the server's content.
    pub fn disagreement(&self, server: &Self) -> Option<(Decline, MorkDeclineDetail)> {
        let client = self;
        Self::protocol_disagreement(client.protocol_digest, server).or_else(|| {
            (client.worldgen_version != server.worldgen_version).then(|| {
                let (client, server) = (client.worldgen_version, server.worldgen_version);
                let detail =
                    MorkDeclineDetail::of(format_args!("the worldgen version: client {client}, server {server}"));
                (Decline::WorldgenVersion, detail)
            })
        })
    }

    /// The first check, alone, of the protocol digest a client's hello carries against a server's
    /// announcement: all a server knows of a client before it has answered its hello. The detail
    /// names the server's build, as a player whose protocol differs has no other way to learn which
    /// build to play (D-WKXBE4UQWRSC7MZS).
    pub fn protocol_disagreement(client: u64, server: &Self) -> Option<(Decline, MorkDeclineDetail)> {
        let (client_digest, server_digest) = (client, server.protocol_digest);
        (client_digest != server_digest).then(|| {
            // A server's own announcement is well formed (`is_well_formed`), so its build is text.
            let build = server.build().expect("the server's build id is text");
            let detail = MorkDeclineDetail::of(format_args!(
                "the protocol digest: client {client_digest:#018x}, server {server_digest:#018x}, server build {build}"
            ));
            (Decline::ProtocolDigest, detail)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::coords::WORLD_HEIGHT_METRES;

    fn base() -> MorkAnnouncement {
        MorkAnnouncement::of_this_build(&crate::content::tests_support::base_shared(), BuildId::UNSTAMPED)
    }

    #[test]
    fn this_builds_announcement_is_well_formed_and_agrees_with_itself() {
        let announcement = base();
        assert!(announcement.is_well_formed());
        assert_eq!(announcement.disagreement(&announcement), None);
        assert_eq!(MorkAnnouncement::of_this_core().disagreement(&announcement), None);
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
        assert_eq!(skewed(|theirs| theirs.content.structural += 1), None, "the client takes the server's content");
        assert_eq!(skewed(|theirs| theirs.content.full += 1), None, "the client takes the server's content");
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
            detail(|server| {
                server.protocol_digest = 0x10;
                server.build_id = [0; MORK_BUILD_ID_BYTES];
                server.build_id[..9].copy_from_slice(b"abc123-xy");
            }),
            "the protocol digest: client 0x0123456789abcdef, server 0x0000000000000010, server build abc123-xy",
            "the build the player is to get is the server's, not the client's"
        );
        assert_eq!(detail(|server| server.worldgen_version = 4), "the worldgen version: client 3, server 4");
    }

    #[test]
    fn a_record_no_build_makes_is_not_well_formed() {
        let well = base();
        let broken = |change: fn(&mut MorkAnnouncement)| {
            let mut announcement = well;
            change(&mut announcement);
            announcement.is_well_formed()
        };
        assert!(broken(|_| {}));
        assert!(!broken(|a| a.build_id[MORK_BUILD_ID_BYTES - 1] = b'x'), "text after padding");
        assert!(!broken(|a| a.build_id[0] = b'\n'), "a byte that is not printable");
        assert!(broken(|a| a.actors = MAX_SERVER_ACTORS) && !broken(|a| a.actors = MAX_SERVER_ACTORS + 1));
        // 192 by 96 m is 51 by 51 by 25 chunks with the ring, within the 65,536 a client may follow; a metre
        // farther is 53 by 53 by 25, past them.
        let seeing = |horizontal_m, vertical_m| {
            let view_distance = ExtentContent { horizontal_m, vertical_m };
            well.with_view_distance(view_distance).is_well_formed()
        };
        assert!(seeing(0, 0) && seeing(0, WORLD_HEIGHT_METRES));
        assert!(!seeing(WORLD_HEIGHT_METRES + 1, 0) && !seeing(0, WORLD_HEIGHT_METRES + 1), "past the world's height");
        assert!(seeing(192, 96) && !seeing(193, 96), "past the chunks one client may follow");
    }

    #[test]
    fn a_client_s_own_record_announces_no_view_distance() {
        assert_eq!(MorkAnnouncement::of_this_core().view_distance(), ExtentContent { horizontal_m: 0, vertical_m: 0 });
        assert_eq!(base().view_distance(), MorkAnnouncement::of_this_core().view_distance(), "until a server says");
    }
}
