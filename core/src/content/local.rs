//! The local files each peer reads beside the shared content, each loaded alone and then held to the
//! shared content it runs with, and the whole of a compiled set validated in one call. A peer reads
//! the parts it needs through the same calls `validate_folder` makes, so a rule between files holds
//! at a peer's start as it does in the build, and each file is read once.

use std::path::Path;

use super::sealed::PeerLoad;
use super::{
    ClientContent, ContentError, DeclineContent, Local, MobSpawn, ServerContent, SharedContent, StartFailureContent,
    TextContent, UiContent, ViewContent,
};

impl PeerLoad for ServerLocal {}

impl PeerLoad for ClientLocal {}

impl PeerLoad for ClientUi {}

in_load!(ServerLocal { server: ServerContent });
in_load!(ClientLocal {
    client: ClientContent,
    view: ViewContent,
    declines: DeclineContent,
    start_failures: StartFailureContent,
    text: TextContent
});
in_load!(ClientUi { ui: UiContent });

/// A rule between files of the folder `folder` broken, as a load's error.
fn broken(folder: &Path, why: &str) -> ContentError {
    ContentError::Invalid(format!("{}: {why}", folder.display()))
}

/// The server's local content: it holds the `ServerContent` file, `server.json`, and its resolved
/// mob spawns in sorted-key order.
#[derive(Debug)]
pub struct ServerLocal {
    pub server: ServerContent,
    pub mob_spawns: Vec<MobSpawn>,
    /// The longest run a ramp is drawn with on this server, in cells: what its content was held to,
    /// and what its welcomes tell (`ActorsContent::ramp_cap`).
    pub ramp_cap: u8,
}

impl ServerLocal {
    /// Loads the server's local files from `folder` and holds them to `shared`: every kind's
    /// habitus, hunt and wander fit the server's tick, no block's ramp runs further than the kinds' reads
    /// at that tick leave, every kind's sight fits `sim_reach.horizontal_m`, every mob spawn resolves to
    /// a hunting kind, and navigation is sized where a kind navigates.
    pub fn load(folder: &Path, shared: &SharedContent) -> Result<Self, ContentError> {
        let server = ServerContent::load(folder)?;
        shared.actors().validate_against_tick(server.tick_hz).map_err(|why| broken(folder, &why))?;
        let ramp_cap = shared.actors().ramp_cap(server.tick_hz);
        shared.blocks().validate_against_ramp_cap(&ramp_cap).map_err(|why| broken(folder, &why))?;
        let ramp_cap = ramp_cap.cells;
        shared
            .actors()
            .validate_against_sim_reach(server.world.sim_reach.horizontal_m)
            .map_err(|why| broken(folder, &why))?;
        let mob_spawns = server.resolve_mob_spawns(shared.actors()).map_err(|why| broken(folder, &why))?;
        server.validate_navigation(shared.actors()).map_err(|why| broken(folder, &why))?;
        Ok(Self { server, mob_spawns, ramp_cap })
    }
}

/// The client's settings, including the text its UI will use. It needs no shared content, as the client
/// reads its settings before it holds any: the shared content it runs with, which may be a
/// server's, is held to it when that is loaded (`ClientContent::resolve`).
#[derive(Debug)]
pub struct ClientLocal {
    pub client: ClientContent,
    pub view: ViewContent,
    pub declines: DeclineContent,
    pub start_failures: StartFailureContent,
    pub text: TextContent,
}

impl ClientLocal {
    /// Loads the client's local files from `folder`.
    pub fn load(folder: &Path) -> Result<Self, ContentError> {
        Ok(Self {
            client: ClientContent::load(folder)?,
            view: ViewContent::load(folder)?,
            declines: DeclineContent::load(folder)?,
            start_failures: StartFailureContent::load(folder)?,
            text: TextContent::load(folder)?,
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
/// the one load, each side's local files against it (the client's references resolved in it), and
/// the one rule between two local files of one set, that a client keeps no more chunks than its
/// server lets it follow.
pub fn validate_folder(folder: &Path) -> Result<(), ContentError> {
    let shared = SharedContent::load(folder)?;
    let server = ServerLocal::load(folder, &shared)?;
    let client = ClientLocal::load(folder)?;
    client.client.resolve(&shared).map_err(|why| broken(folder, &why))?;
    ClientUi::load(folder)?;
    client.client.world.validate_against_server(&server.server.world).map_err(|why| broken(folder, &why))
}
