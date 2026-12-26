//! The world a replay, the judge and the aim read: the replica's, with the entries that write laid
//! over it (`builds`), and the other actors as the newest frame told them. The replica is never
//! written: it is the server's word, and a guess lives in the predictor's table until the server
//! says what became of it (D-X64KZJS6PXJEYSZI).
//!
//! The judge is `build::judge`, the server's own code, run on this world from the pose the server
//! judges from: `told_position` of the player's state at the start of the step that consumes the
//! build (`server/src/sim.rs#Sim::step_player`). Where the client cannot see what the server does,
//! it does not guess: a build whose judging read a voxel the client cannot vouch for, or whose
//! voxel another actor may have moved into since the frame the client saw it in, is not guessed at
//! (`Cause`).

use std::cell::{Cell, RefCell};

use super::builds::{Builds, Cause, State};
use super::{Crowd, Other, Rules, Terrain};
use crate::actors::position::MorkPosition;
use crate::build::{self, Aim, Build, Denied, EditPlan, Look, MAX_EDIT_CHUNKS};
use crate::content::{MAX_PREDICTED_BUILDS, MorkHabitus};
use crate::movement::facets::{self, ChunkGround};
use crate::movement::{ActorState, Ladders, Solids};
use crate::protocol::told_position;
use crate::replica::{ChunkHeld, Collision};
use crate::world::block::{Facing, MorkBlockId};
use crate::world::coords::local_xyz;
use crate::world::ground;
use crate::world::plants::{ColumnPlants, PlantRules};
use crate::world::voxel::Voxel;
use crate::world::{ChunkPos, ColumnPos, VoxelPos};

/// The most distinct chunks that active predicted builds may touch at once: up to
/// [`MAX_EDIT_CHUNKS`] per build across [`MAX_PREDICTED_BUILDS`] entries.
pub const MAX_PATCHED_GROUND_CHUNKS: usize = MAX_PREDICTED_BUILDS as usize * MAX_EDIT_CHUNKS;

/// Owned copies of resident [`ChunkGround`]s touched by active predicted builds, patched with
/// predicted marks before each replay so [`Overlaid`] can lend `&ChunkGround` out through
/// `facets::Ground::chunk`.
///
/// Pre-allocated once when a world opens ([`Self::open`]) so replays never allocate; cleared
/// between replays ([`Self::clear`]) and released on [`Self::close`]. Commit 0 puts the type here;
/// Line C populates it from `Builds` before replay.
#[derive(Clone, Debug, Default)]
pub struct PatchedGrounds {
    entries: Vec<(ChunkPos, ChunkGround)>,
}

impl PatchedGrounds {
    /// An empty table with no allocation.
    pub const fn new() -> Self {
        Self { entries: Vec::new() }
    }

    /// Reserves room for up to `capacity` patched chunks (clamped to
    /// [`MAX_PATCHED_GROUND_CHUNKS`]) when a world opens, clearing prior entries.
    pub fn open(&mut self, capacity: usize) {
        self.entries.clear();
        self.entries.reserve(capacity.min(MAX_PATCHED_GROUND_CHUNKS));
    }

    /// Drops all patched entries and frees storage when a world ends.
    pub fn close(&mut self) {
        self.entries.clear();
        self.entries.shrink_to_fit();
    }

    /// Clears patched entries for the next replay while keeping reserved storage.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns the patched ground for `at`, if any predicted edit touched it.
    pub fn get(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.entries.iter().find(|(pos, _)| *pos == at).map(|(_, ground)| ground)
    }

    /// Clones `base` into the table if `at` is not yet present and returns a mutable reference to
    /// patch marks on, or `None` when reserved capacity is full (never reallocates during play).
    pub fn entry_or_clone(&mut self, at: ChunkPos, base: &ChunkGround) -> Option<&mut ChunkGround> {
        if let Some(idx) = self.entries.iter().position(|(pos, _)| *pos == at) {
            return Some(&mut self.entries[idx].1);
        }
        if self.entries.len() == self.entries.capacity() {
            return None;
        }
        self.entries.push((at, base.clone()));
        self.entries.last_mut().map(|(_, ground)| ground)
    }
}

/// The replica's world as `terrain` reads it, with the entries of `builds` that write laid over it.
pub(super) struct Overlaid<'a, T> {
    pub terrain: &'a T,
    pub builds: &'a Builds,
}

impl<T: Terrain> Overlaid<'_, T> {
    /// What a prediction may read of the voxel: the replica's word on it with the entries laid over,
    /// and `Unready` wherever the replica's is, since an entry over a chunk not current is no ground.
    pub fn collision(&self, at: VoxelPos) -> Collision {
        match self.terrain.collision(at) {
            Collision::Voxel(voxel) => {
                Collision::Voxel(self.builds.written(at, || self.terrain.heard_version(at.chunk())).unwrap_or(voxel))
            }
            other => other,
        }
    }

    /// The voxel as the server's word and the edits heard make it, with the entries laid over;
    /// `None` where the client holds no chunk of it. What a player aims at.
    pub fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        self.terrain
            .voxel(at)
            .map(|voxel| self.builds.written(at, || self.terrain.heard_version(at.chunk())).unwrap_or(voxel))
    }
}

impl<T: Terrain> Solids for Overlaid<'_, T> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        if self.builds.is_empty() {
            return self.terrain.solid(voxel);
        }
        let at = VoxelPos::new(voxel[0], voxel[1], voxel[2]);
        match self.collision(at) {
            Collision::Voxel(voxel) => self.terrain.table().solid(voxel.block()),
            Collision::Outside => true,
            // Record the gap on `terrain` so the replay gives up over an unready chunk.
            Collision::Unready => self.terrain.solid(voxel),
        }
    }
}

impl<T: Terrain> Ladders for Overlaid<'_, T> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        if self.builds.is_empty() {
            return self.terrain.ladder(voxel);
        }
        match self.collision(VoxelPos::new(voxel[0], voxel[1], voxel[2])) {
            Collision::Voxel(voxel) => self.terrain.table().ladder(voxel.block()),
            Collision::Outside => None,
            Collision::Unready => self.terrain.ladder(voxel),
        }
    }
}

/// Maximum distinct plant columns cached across one prediction replay. Even a full replay window
/// with `+R_PLANT_MAX` border reaches far fewer than 32 columns; fixed inline storage allocates
/// nothing during play (`D-PSG42SGCEEZ762OS`).
const REPLAY_PLANT_CACHE: usize = 32;

/// Per-replay fixed-size cache of [`ColumnPlants`] built from `Terrain::plant_column`. Cleared at
/// the start of every `rebase_faceted` so removals arriving between replays are always seen, and
/// shared between `holds_faceted_box` and [`FacetedOverlaid::plant_column`] so each column is
/// worked out at most once per replay.
pub(super) struct ReplayPlants {
    entries: [(ColumnPos, Option<ColumnPlants>); REPLAY_PLANT_CACHE],
    len: usize,
    cursor: usize,
}

impl ReplayPlants {
    pub const fn new() -> Self {
        Self { entries: [(ColumnPos::new(0, 0), None); REPLAY_PLANT_CACHE], len: 0, cursor: 0 }
    }

    pub fn clear(&mut self) {
        self.len = 0;
        self.cursor = 0;
    }

    pub fn get_or_fetch<T: Terrain>(&mut self, terrain: &T, at: ColumnPos) -> Option<ColumnPlants> {
        if !at.in_chunk_world() {
            return Some(ColumnPlants::EMPTY);
        }
        for &(col, plants) in &self.entries[..self.len] {
            if col == at {
                return plants;
            }
        }
        let plants = terrain.plant_column(at);
        if self.len < REPLAY_PLANT_CACHE {
            self.entries[self.len] = (at, plants);
            self.len += 1;
        } else {
            self.entries[self.cursor] = (at, plants);
            self.cursor = (self.cursor + 1) % REPLAY_PLANT_CACHE;
        }
        plants
    }
}

/// Faceted world view pairing [`Overlaid`] with owned patched copies of resident [`ChunkGround`]s
/// so `facets::Ground::chunk` lends `&ChunkGround` with predicted marks applied.
pub(super) struct FacetedOverlaid<'a, T> {
    pub overlaid: Overlaid<'a, T>,
    pub patched: &'a PatchedGrounds,
    /// Optional per-replay plant cache shared with `holds_faceted_box` (`None` outside a replay).
    pub plants: Option<&'a RefCell<ReplayPlants>>,
    /// True for replay and judging (any unready or missing in-world chunk notes a gap);
    /// false for aiming (reads resident chunks directly without requiring `is_current`).
    pub strict_ground: bool,
}

impl<T: Terrain> Solids for FacetedOverlaid<'_, T> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        self.overlaid.solid(voxel)
    }
}

impl<T: Terrain> Ladders for FacetedOverlaid<'_, T> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.overlaid.ladder(voxel)
    }
}

impl<T: Terrain> facets::Ground for FacetedOverlaid<'_, T> {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        if !at.in_world() {
            return None;
        }
        if self.strict_ground && !matches!(self.overlaid.terrain.collision(at.voxel(0)), Collision::Voxel(_)) {
            self.overlaid.terrain.note_gap();
            return None;
        }
        let found = self.patched.get(at).or_else(|| self.overlaid.terrain.chunk_ground(at));
        if found.is_none() && self.strict_ground {
            self.overlaid.terrain.note_gap();
        }
        found
    }

    fn plant_rules(&self) -> Option<&PlantRules> {
        self.overlaid.terrain.plant_rules()
    }

    fn plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
        if !at.in_chunk_world() {
            return Some(ColumnPlants::EMPTY);
        }
        let found = match self.plants {
            Some(cache) => cache.borrow_mut().get_or_fetch(self.overlaid.terrain, at),
            None => self.overlaid.terrain.plant_column(at),
        };
        if found.is_none() && self.strict_ground {
            self.overlaid.terrain.note_gap();
        }
        found
    }
}

/// Rebuilds `patched` from authoritative queued edits not yet baked into resident
/// [`ChunkGround`] marks, then overlays every active predicted edit in `overlaid.builds`.
/// Returns `false` if `patched` ran out of reserved capacity.
pub(super) fn sync_patched<T: Terrain>(
    overlaid: &Overlaid<'_, T>,
    patched: &mut PatchedGrounds,
    strict_ground: bool,
) -> bool {
    patched.clear();
    let table = overlaid.terrain.table();
    let mut apply = |at: VoxelPos| -> bool {
        let voxel = if strict_ground {
            match overlaid.collision(at) {
                Collision::Voxel(v) => Some(v),
                Collision::Outside | Collision::Unready => None,
            }
        } else {
            overlaid.voxel(at)
        };
        let Some(voxel) = voxel else { return true };
        let chunk = at.chunk();
        let Some(base) = overlaid.terrain.chunk_ground(chunk) else { return true };
        let Some(ground) = patched.entry_or_clone(chunk, base) else { return false };
        let (lx, ly, lz) = local_xyz(at.index());
        ground.set_mark([lx, ly, lz], ground::voxel_mark(voxel, table));
        true
    };
    let mut ok = true;
    overlaid.terrain.for_each_queued_edit(!strict_ground, &mut |at| {
        if ok && !apply(at) {
            ok = false;
        }
    });
    if !ok {
        return false;
    }
    for entry in overlaid.builds.iter() {
        if !entry.writes() {
            continue;
        }
        for (i, edit) in entry.plan().iter().enumerate() {
            if !entry.edit_writes(i) {
                continue;
            }
            if overlaid.builds.written(edit.at, || overlaid.terrain.heard_version(edit.at.chunk())).is_none() {
                continue;
            }
            if !apply(edit.at) {
                return false;
            }
        }
    }
    true
}

/// Applies one newly landed predicted edit onto `patched` mid-replay without rebuilding the table.
pub(super) fn patch_edit<T: Terrain>(terrain: &T, patched: &mut PatchedGrounds, at: VoxelPos, voxel: Voxel) -> bool {
    let chunk = at.chunk();
    let Some(base) = terrain.chunk_ground(chunk) else { return true };
    let Some(ground) = patched.entry_or_clone(chunk, base) else { return false };
    let (lx, ly, lz) = local_xyz(at.index());
    ground.set_mark([lx, ly, lz], ground::voxel_mark(voxel, terrain.table()));
    true
}

/// What the client's judge made of a faceted build.
pub(super) struct FacetedVerdict {
    pub result: Result<EditPlan, Denied>,
    pub cause: Option<Cause>,
}

/// Judges `build` on faceted ground by [`build::plan_faceted`], as the server will when the
/// player's state at the start of its step is `own`, `stale_ticks` after the newest frame.
pub(super) fn judge_faceted<T: Terrain + Crowd>(
    view: &FacetedOverlaid<'_, T>,
    rules: &Rules<'_>,
    build: Build,
    own: &ActorState,
    stale_ticks: u64,
) -> FacetedVerdict {
    let terrain = view.overlaid.terrain;
    terrain.clear_gap();
    let unready = Cell::new(false);
    let read = |at: VoxelPos| match view.overlaid.collision(at) {
        Collision::Voxel(voxel) => Some(voxel),
        Collision::Outside => None,
        Collision::Unready => {
            unready.set(true);
            None
        }
    };
    let told = ActorState { position: told_position(&own.position), ..*own };
    let standing =
        std::iter::once((rules.habitus, own)).chain(terrain.others().map(|other| (other.habitus, other.state)));
    let result = build::plan_faceted(rules.habitus, terrain.table(), build, &told, view, read, standing);
    let cause = if unready.get() || terrain.gap() {
        Some(Cause::Unready)
    } else if let Some(crowd) = crowded_faceted(terrain, rules, build, &result, stale_ticks) {
        Some(crowd)
    } else if let Ok(plan) = &result {
        // Count every distinct chunk needing a shown slot across earlier writing builds (including
        // earlier builds judged in this replay before `sync_overlays` runs) together with `plan`.
        let mut chunks = [ChunkPos::new(0, 0, 0); MAX_PATCHED_GROUND_CHUNKS];
        let mut count = 0usize;
        let mut overflow = false;
        let mut push = |chunk: ChunkPos| {
            if !chunks[..count].contains(&chunk) {
                if count < chunks.len() {
                    chunks[count] = chunk;
                    count += 1;
                } else {
                    overflow = true;
                }
            }
        };
        for entry in view.overlaid.builds.iter() {
            if !entry.writes() {
                continue;
            }
            if let State::Landed { version } = entry.state
                && matches!(terrain.chunk_held(entry.chunk()), ChunkHeld::Resident(rv) if rv >= version)
            {
                continue;
            }
            for (i, edit) in entry.plan().iter().enumerate() {
                if entry.edit_writes(i) {
                    push(edit.at.chunk());
                }
            }
        }
        for edit in plan.iter() {
            push(edit.at.chunk());
        }
        (overflow || !terrain.has_shown_slots(&chunks[..count])).then_some(Cause::NoSlot)
    } else {
        None
    };
    FacetedVerdict { result, cause }
}

/// Cardinal neighbour offsets for conservative bystander crowding checks when a faceted place was
/// denied as `Occupied` on a made-whole neighbouring ground voxel.
const CROWD_SIDES: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

fn crowded_faceted<T: Terrain + Crowd>(
    terrain: &T,
    rules: &Rules<'_>,
    build: Build,
    result: &Result<EditPlan, Denied>,
    stale_ticks: u64,
) -> Option<Cause> {
    let Build::Place { at, .. } = build else { return None };
    if terrain.told_incomplete() {
        return Some(Cause::FullFrame);
    }
    let near = |other: Other<'_>| {
        #[allow(clippy::cast_precision_loss)]
        let seconds =
            stale_ticks.saturating_add(other.silent_ticks).min(u64::from(u16::MAX)) as f32 * rules.step_seconds;
        // On facets a fall can slide sideways at up to half terminal_speed (DESIGN.md section 10).
        let speed = other.habitus.highest_speed().max(other.habitus.terminal_speed / 2.0);
        let margin = speed * seconds;
        match result {
            Ok(plan) => plan
                .iter()
                .any(|edit| build::stands_within_faceted(other.habitus, &other.state.position, edit.at, margin)),
            Err(Denied::Occupied) => {
                build::stands_within_faceted(other.habitus, &other.state.position, at, margin)
                    || CROWD_SIDES.iter().any(|&[dx, dy, dz]| {
                        let n = VoxelPos::new(at.x.wrapping_add(dx), at.y.wrapping_add(dy), at.z.wrapping_add(dz));
                        build::stands_within_faceted(other.habitus, &other.state.position, n, margin)
                    })
            }
            Err(_) => build::stands_within_faceted(other.habitus, &other.state.position, at, margin),
        }
    };
    terrain.others().any(near).then_some(Cause::Crowded)
}

/// What a player looking along `look` from the eyes of an actor of `habitus` whose feet are at
/// `feet` aims at on faceted ground in `view`.
pub(super) fn aim_faceted<T: Terrain>(
    view: &FacetedOverlaid<'_, T>,
    habitus: &MorkHabitus,
    look: Look,
    feet: &MorkPosition,
) -> Option<Aim> {
    build::aim_faceted(habitus, view.overlaid.terrain.table(), feet, look, view, |at| view.overlaid.voxel(at))
}

/// What the client's judge made of a build.
pub(super) struct Verdict {
    /// What the server's rules say, in the world the client has.
    pub result: Result<MorkBlockId, Denied>,
    /// Why that is not to be taken for a guess, if it is not.
    pub cause: Option<Cause>,
}

/// Judges `build` by the server's rules, as the server will when the player's state at the start of its
/// step is `own`, `stale_ticks` after the newest frame the others were seen in.
pub(super) fn judge<T: Terrain + Crowd>(
    view: &Overlaid<'_, T>,
    rules: &Rules<'_>,
    build: Build,
    own: &ActorState,
    stale_ticks: u64,
) -> Verdict {
    let unready = Cell::new(false);
    let read = |at: VoxelPos| match view.collision(at) {
        Collision::Voxel(voxel) => Some(voxel.block()),
        // The world's edge is no voxel the server holds either.
        Collision::Outside => None,
        Collision::Unready => {
            unready.set(true);
            None
        }
    };
    // From where the server is told the player stands, with the others as the frame told them, and the
    // player's own box where it is.
    let told = ActorState { position: told_position(&own.position), ..*own };
    let standing =
        std::iter::once((rules.habitus, own)).chain(view.terrain.others().map(|other| (other.habitus, other.state)));
    let result = build::judge(rules.habitus, view.terrain.table(), build, &told, read, standing);
    let cause = if unready.get() {
        Some(Cause::Unready)
    } else if let Some(crowd) = crowded(view.terrain, rules, build, stale_ticks) {
        Some(crowd)
    } else if result.is_ok() && !view.terrain.has_shown_slot(build.at().chunk()) {
        Some(Cause::NoSlot)
    } else {
        None
    };
    Verdict { result, cause }
}

/// Why a placing may not be what the server will judge it for want of knowing who is where: the client
/// sees each of the others as the server last told of it, its own `silent_ticks` and the `stale_ticks`
/// of the newest tick heard before, and anyone may have moved as far as the kind's highest speed carries
/// it since. A told set that may have left an actor out is not known at all.
fn crowded<T: Terrain + Crowd>(terrain: &T, rules: &Rules<'_>, build: Build, stale_ticks: u64) -> Option<Cause> {
    let Build::Place { at, .. } = build else { return None };
    if terrain.told_incomplete() {
        return Some(Cause::FullFrame);
    }
    let near = |other: Other<'_>| {
        // A few ticks, a few hundred at the most: exact in an f32.
        #[allow(clippy::cast_precision_loss)]
        let seconds =
            stale_ticks.saturating_add(other.silent_ticks).min(u64::from(u16::MAX)) as f32 * rules.step_seconds;
        build::stands_within(other.habitus, &other.state.position, at, other.habitus.highest_speed() * seconds)
    };
    terrain.others().any(near).then_some(Cause::Crowded)
}

/// What a player looking along `look` from the eyes of an actor of `habitus` whose feet are at `feet`
/// aims at, in the world `view` shows.
pub(super) fn aim<T: Terrain>(
    view: &Overlaid<'_, T>,
    habitus: &MorkHabitus,
    look: Look,
    feet: &MorkPosition,
) -> Option<Aim> {
    build::aim_from(habitus, view.terrain.table(), feet, look, |at| view.voxel(at).map(Voxel::block))
}
