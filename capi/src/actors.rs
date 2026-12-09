//! The actors as the C API holds them: their kinds in a content block the client lends once, and
//! their table in the session block, after the world's slots. Both blocks are the client's memory,
//! measured before it allocates them, and nothing here allocates once they are filled.
//!
//! The content block stands in for slice 5's, which will hold all of the client's loaded content;
//! for now it holds the actor kinds alone.

// The kinds and the table are placed in, and read back from, memory the client owns.
#![allow(unsafe_code)]

use std::path::Path;

use mork_core::actors::arena::Arena;
#[cfg(feature = "test-inputs")]
use mork_core::actors::compose::ActorInput;
use mork_core::actors::manifest::KindFiles;
use mork_core::actors::manifest::Manifest;
use mork_core::actors::motion::Motion;
use mork_core::actors::position::MorkPosition;
use mork_core::actors::rigs::{Kind, Rigs};
use mork_core::actors::stamp::Stamp;
use mork_core::actors::table::{ActorError, MorkActorHandle, MorkActorMesh, MorkActorsView, Table};
use mork_core::announcement::MorkAnnouncement;
use mork_core::content::SharedContent;
use mork_core::identity::MorkContentIdentity;
use mork_core::movement::ActorState;
use mork_core::protocol::ActorWire;
use mork_core::session::{self, BLOCK_ALIGNMENT, MorkSessionSpec};

use crate::remotes::{Easing, Remotes};
use crate::state::MorkResult;

/// A bone's floats in the palette: a row-major 3x4 transform, three RGBA texels. Restated here, as
/// the header lists this crate's constants only.
pub const MORK_FLOATS_PER_BONE: u32 = 12;
/// The longest wind-up an attack may be given, in seconds.
pub const MORK_MAX_WINDUP_SECONDS: f32 = 10.0;
/// The most actor kinds content may name, which a renderer sizes its per-kind state by.
pub const MORK_MAX_ACTOR_KINDS: u32 = 64;
const _: () = assert!(MORK_FLOATS_PER_BONE == mork_core::actors::table::MORK_FLOATS_PER_BONE);
const _: () = assert!(MORK_MAX_ACTOR_KINDS as usize == mork_core::content::MAX_ACTOR_KINDS);
#[allow(clippy::float_cmp)] // the same literal, restated
const _: () = assert!(MORK_MAX_WINDUP_SECONDS == mork_core::actors::table::MORK_MAX_WINDUP_SECONDS);

/// The kinds' files under the unpacked assets, each kind of `shared` looked up in the release's manifest
/// beside them, once the folder's stamp says it holds the asset packs and the manifest `shared` wants.
fn kind_files(shared: &SharedContent, assets_dir: &Path) -> Result<Vec<KindFiles>, String> {
    Stamp::load(assets_dir)?
        .validate_against_assets(shared.assets())
        .map_err(|why| format!("{}: {why}", assets_dir.display()))?;
    Manifest::load(assets_dir)?.kind_files(assets_dir, shared)
}

/// The bytes the content block must have for the content and assets as they are now.
pub fn content_footprint(content_dir: &Path, assets_dir: &Path) -> Result<usize, String> {
    let shared = SharedContent::load(content_dir).map_err(|error| error.to_string())?;
    Rigs::footprint(&kind_files(&shared, assets_dir)?).map_err(|error| error.to_string())
}

impl From<ActorError> for MorkResult {
    fn from(error: ActorError) -> Self {
        match error {
            ActorError::UnknownKind | ActorError::BadArgument => Self::BadArgument,
            ActorError::Full => Self::NoRoom,
            ActorError::StaleHandle => Self::StaleHandle,
        }
    }
}

/// Loaded content: the kinds, and the identity of the content they were loaded from, which is the
/// one a session's world must announce (D-VJ4AJBXXRDPTBKNA).
struct Held {
    identity: MorkContentIdentity,
    rigs: Rigs<'static>,
}

/// The actors of a core: the kinds once content is loaded, and the table while a session with
/// actors is open. Both borrow the content and session blocks, which the client keeps until it is told it may
/// have them back.
pub struct Actors {
    /// How the other players are drawn following the server, from the client's content.
    easing: Easing,
    content: Option<Held>,
    table: Option<Table<'static>>,
    /// The other players the server tells of, drawn in the table.
    remotes: Option<Remotes>,
    /// The generation the next session's table starts at, kept apart from the session block so
    /// that a handle from one session names nothing in the next.
    next_generation: u32,
}

impl Actors {
    pub fn new(easing: Easing) -> Self {
        Self { easing, content: None, table: None, remotes: None, next_generation: 0 }
    }

    pub const fn easing(&self) -> Easing {
        self.easing
    }

    /// Loads the kinds into `block`; a second load before a release is an error.
    ///
    /// # Safety
    /// `block` must be valid for writes of `len` bytes and stay untouched by the client until
    /// `release_content` has succeeded or the core is shut down.
    pub unsafe fn load_content(
        &mut self,
        block: *mut u8,
        len: usize,
        content_dir: &Path,
        assets_dir: &Path,
    ) -> Result<(), (MorkResult, String)> {
        if self.content.is_some() {
            return Err((MorkResult::BadState, "content is already loaded".into()));
        }
        let shared = SharedContent::load(content_dir).map_err(|error| (MorkResult::BadContent, error.to_string()))?;
        let identity = MorkContentIdentity::of(&shared);
        let files = kind_files(&shared, assets_dir).map_err(|why| (MorkResult::BadContent, why))?;
        // SAFETY: from the caller; the block outlives the rigs, which are dropped before it is given back.
        let arena = unsafe { Arena::fill(block, len) }
            .ok_or_else(|| (MorkResult::BadBlock, "the block is null or misaligned".into()))?;
        let rigs = Rigs::load(&arena, &files).map_err(|error| (MorkResult::BadContent, error.to_string()))?;
        self.content = Some(Held { identity, rigs });
        Ok(())
    }

    /// Lets the content block go; an error while a session's table was built for it.
    pub fn release_content(&mut self) -> MorkResult {
        if self.table.is_some() {
            return MorkResult::BadState;
        }
        self.content = None;
        MorkResult::Ok
    }

    fn rigs(&self) -> Option<&Rigs<'static>> {
        self.content.as_ref().map(|held| &held.rigs)
    }

    /// Where the table starts in a session block, and the whole block's size. With held content of
    /// another identity than the announced world's, any session is an error, actors or none: the
    /// client is to release it and load the world's.
    fn session_layout(
        &self,
        spec: &MorkSessionSpec,
        announcement: &MorkAnnouncement,
    ) -> Result<(usize, usize), MorkResult> {
        let world =
            session::footprint(spec, announcement).ok_or(MorkResult::BadArgument)?.next_multiple_of(BLOCK_ALIGNMENT);
        if self.content.as_ref().is_some_and(|held| held.identity != announcement.content) {
            return Err(MorkResult::OtherContent);
        }
        if spec.actors == 0 {
            return Ok((world, world));
        }
        if spec.actors > mork_core::content::MAX_DRAWN_ACTORS {
            return Err(MorkResult::BadArgument);
        }
        let rigs = self.rigs().ok_or(MorkResult::BadState)?;
        let table = Table::footprint(spec.actors, rigs).map_err(|_| MorkResult::BadArgument)?;
        Ok((world, world + table))
    }

    /// The bytes of a session block for `spec`: the world's, then the actors' table.
    pub fn session_footprint(
        &self,
        spec: &MorkSessionSpec,
        announcement: &MorkAnnouncement,
    ) -> Result<usize, MorkResult> {
        self.session_layout(spec, announcement).map(|(_, total)| total)
    }

    /// Checks a session block can take the table, before the world is started in it.
    pub fn check_session(&self, len: usize, spec: &MorkSessionSpec, announcement: &MorkAnnouncement) -> MorkResult {
        match self.session_layout(spec, announcement) {
            Ok((_, total)) if len < total => MorkResult::BadBlock,
            Ok(_) => MorkResult::Ok,
            Err(error) => error,
        }
    }

    /// Places the table in the session block, after the world; `check_session` has accepted it.
    ///
    /// # Safety
    /// As `CoreApi::begin_session`'s block.
    pub unsafe fn begin_session(
        &mut self,
        block: *mut u8,
        len: usize,
        spec: &MorkSessionSpec,
        announcement: &MorkAnnouncement,
    ) {
        if spec.actors == 0 {
            return;
        }
        let (Ok((offset, _)), Some(held)) = (self.session_layout(spec, announcement), self.content.as_ref()) else {
            unreachable!("`check_session` accepted the spec, which needs the rigs");
        };
        let rigs = &held.rigs;
        self.remotes = Some(Remotes::new(spec.actors as usize, self.easing));
        // SAFETY: from the caller; `offset` is inside the block, at the block alignment, and the
        // world's part ends before it.
        let arena = unsafe { Arena::fill(block.add(offset), len - offset) }.expect("a block at the block alignment");
        self.table = Some(
            Table::new(&arena, spec.actors, rigs, self.next_generation)
                .expect("the block was checked to fit the table"),
        );
    }

    /// Drops the table: its block is about to be the client's again.
    pub fn end_session(&mut self) {
        self.remotes = None;
        if let Some(table) = self.table.take() {
            self.next_generation = table.next_generation();
        }
    }

    fn live(&mut self) -> Result<(&Rigs<'static>, &mut Table<'static>), MorkResult> {
        match (&self.content, &mut self.table) {
            (Some(held), Some(table)) => Ok((&held.rigs, table)),
            _ => Err(MorkResult::BadState),
        }
    }

    /// The kinds loaded, and kind `kind`'s mesh, valid while the content is held.
    pub fn mesh(&self, kind: u32) -> Result<MorkActorMesh, MorkResult> {
        let rigs = self.rigs().ok_or(MorkResult::BadState)?;
        rigs.kinds.get(kind as usize).map(Kind::mesh_view).ok_or(MorkResult::BadArgument)
    }

    pub fn kind_count(&self) -> Result<u32, MorkResult> {
        let rigs = self.rigs().ok_or(MorkResult::BadState)?;
        Ok(u32::try_from(rigs.kinds.len()).expect("the content bounds the kinds"))
    }

    pub fn spawn(
        &mut self,
        kind: u32,
        seed: u32,
        at: MorkPosition,
        heading: f32,
    ) -> Result<MorkActorHandle, MorkResult> {
        let (rigs, table) = self.live()?;
        Ok(table.spawn(rigs, kind, seed, at, heading)?)
    }

    pub fn despawn(&mut self, handle: MorkActorHandle) -> MorkResult {
        self.with_table(|table| table.despawn(handle))
    }

    pub fn set_motion(&mut self, handle: MorkActorHandle, motion: Motion) -> MorkResult {
        self.with_table(|table| table.set_motion(handle, motion))
    }

    pub fn start_attack(&mut self, handle: MorkActorHandle, windup_seconds: f32) -> MorkResult {
        self.with_table(|table| table.start_attack(handle, windup_seconds))
    }

    pub fn start_flinch(&mut self, handle: MorkActorHandle) -> MorkResult {
        self.with_table(|table| table.start_flinch(handle))
    }

    pub fn set_head_yaw(&mut self, handle: MorkActorHandle, radians: f32) -> MorkResult {
        self.with_table(|table| table.set_head_yaw(handle, radians))
    }

    pub fn pump(&mut self, dt: f32, camera: MorkPosition) -> MorkResult {
        let remotes = &mut self.remotes;
        match (&self.content, &mut self.table) {
            (Some(held), Some(table)) => {
                if let Some(remotes) = remotes.as_mut().filter(|_| dt.is_finite() && dt >= 0.0) {
                    remotes.advance(table, dt);
                }
                table.pump(&held.rigs, dt, camera).map_or_else(MorkResult::from, |()| MorkResult::Ok)
            }
            _ => MorkResult::BadState,
        }
    }

    /// A frame of `count` actors from the server begins; with no table to show them in, it is let go.
    pub fn on_frame(&mut self, count: u8) {
        if let (Some(remotes), Some(table)) = (&mut self.remotes, &mut self.table) {
            remotes.begin_frame(table, count);
        }
    }

    /// An actor of the frame, `own` being the player's: the player's own state is returned.
    pub fn on_actor(&mut self, wire: &ActorWire, own: u16) -> Option<ActorState> {
        match (&mut self.remotes, &mut self.table, &self.content) {
            (Some(remotes), Some(table), Some(held)) => remotes.on_actor(&held.rigs, table, wire, own),
            _ => (wire.id == own).then_some(wire.state),
        }
    }

    pub fn view(&self) -> Result<MorkActorsView, MorkResult> {
        self.table.as_ref().map(Table::view).ok_or(MorkResult::BadState)
    }

    /// What the last pump composed the actor drawn at `row` from, as the view's rows are ordered: how a
    /// scripted client watches a figure's state, which the C API does not carry.
    #[cfg(feature = "test-inputs")]
    pub fn input_at(&self, row: usize) -> Result<ActorInput, MorkResult> {
        let (Some(held), Some(table)) = (&self.content, &self.table) else { return Err(MorkResult::BadState) };
        let handle = *table.row_handles().get(row).ok_or(MorkResult::BadArgument)?;
        table.input_of(&held.rigs, handle).map_err(MorkResult::from)
    }

    fn with_table(&mut self, call: impl FnOnce(&mut Table<'static>) -> Result<(), ActorError>) -> MorkResult {
        match self.live() {
            Ok((_, table)) => call(table).map_or_else(MorkResult::from, |()| MorkResult::Ok),
            Err(error) => error,
        }
    }
}
