//! The local files each peer reads beside the shared content, each loaded alone and then held to the
//! shared content it runs with, and the whole of a compiled set validated in one call. A peer reads
//! the parts it needs through the same calls `validate_folder` makes, so a rule between files holds
//! at a peer's start as it does in the build, and each file is read once.

use std::path::Path;

use super::sealed::PeerLoad;
use super::{
    ClientContent, ContentError, DeclineContent, Local, ServerContent, SharedContent, StartFailureContent, UiContent,
    ViewContent,
};
use crate::world::block::MorkBlockId;

impl PeerLoad for ServerLocal {}

impl PeerLoad for ClientLocal {}

impl PeerLoad for ClientUi {}

in_load!(ServerLocal { server: ServerContent });
in_load!(ClientLocal {
    client: ClientContent,
    view: ViewContent,
    declines: DeclineContent,
    start_failures: StartFailureContent
});
in_load!(ClientUi { ui: UiContent });

/// A rule between files of the folder `folder` broken, as a load's error.
fn broken(folder: &Path, why: &str) -> ContentError {
    ContentError::Invalid(format!("{}: {why}", folder.display()))
}

/// The server's local content: it holds the `ServerContent` file, `server.json`.
#[derive(Debug)]
pub struct ServerLocal {
    pub server: ServerContent,
}

impl ServerLocal {
    /// Loads the server's local files from `folder` and holds them to `shared`: every kind's
    /// habitus fits the server's tick (`ActorsContent::validate_against_tick`).
    pub fn load(folder: &Path, shared: &SharedContent) -> Result<Self, ContentError> {
        let server = ServerContent::load(folder)?;
        shared.actors().validate_against_tick(server.tick_hz).map_err(|why| broken(folder, &why))?;
        Ok(Self { server })
    }
}

/// The client's local content but its UI: it holds the `ClientContent`, `ViewContent`,
/// `DeclineContent` and `StartFailureContent` files, and the client's references resolved against
/// the shared content.
#[derive(Debug)]
pub struct ClientLocal {
    pub client: ClientContent,
    pub view: ViewContent,
    pub declines: DeclineContent,
    pub start_failures: StartFailureContent,
    /// The block the player places (`ClientContent::place_block`).
    pub place_block: MorkBlockId,
    /// The kind the client's crowd is, `None` for a mix (`ClientContent::actor_kind`).
    pub actor_kind: Option<u8>,
}

impl ClientLocal {
    /// Loads the client's local files from `folder` and holds them to `shared`: the block the player
    /// places is a placeable block of it, and the crowd's kind one of its kinds.
    pub fn load(folder: &Path, shared: &SharedContent) -> Result<Self, ContentError> {
        let client = ClientContent::load(folder)?;
        let place_block = client.place_block(shared.blocks()).map_err(|why| broken(folder, &why))?;
        let actor_kind = client.actor_kind(shared.actors()).map_err(|why| broken(folder, &why))?;
        Ok(Self {
            client,
            view: ViewContent::load(folder)?,
            declines: DeclineContent::load(folder)?,
            start_failures: StartFailureContent::load(folder)?,
            place_block,
            actor_kind,
        })
    }
}

/// The client's UI: the `UiContent` file, `ui.json`, and the text of the script it names. A load of
/// its own, as the client loads its UI by a call of its own, which needs no shared content.
#[derive(Debug)]
pub struct ClientUi {
    pub ui: UiContent,
    /// The script's text, one the client can hand to Luau (`UiContent::script_source`).
    pub script: Vec<u8>,
}

impl ClientUi {
    /// Loads the client's UI from `folder`.
    pub fn load(folder: &Path) -> Result<Self, ContentError> {
        let ui = UiContent::load(folder)?;
        let script = ui.script_source(folder)?;
        Ok(Self { ui, script })
    }
}

/// Whether the compiled set in `folder` is content both peers can run: the shared content through
/// the one load, each side's local files against it, and the one rule between two local files of
/// one set, that a client keeps no more chunks than its server lets it follow.
pub fn validate_folder(folder: &Path) -> Result<(), ContentError> {
    let shared = SharedContent::load(folder)?;
    let server = ServerLocal::load(folder, &shared)?;
    let client = ClientLocal::load(folder, &shared)?;
    ClientUi::load(folder)?;
    client.client.world.validate_against_server(&server.server.world).map_err(|why| broken(folder, &why))
}
