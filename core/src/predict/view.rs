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

use std::cell::Cell;

use super::builds::{Builds, Cause};
use super::{Crowd, Other, Rules, Terrain};
use crate::actors::position::MorkPosition;
use crate::build::{self, Aim, Build, Denied, Look};
use crate::content::MorkHabitus;
use crate::movement::{ActorState, Ladders, Solids};
use crate::protocol::told_position;
use crate::replica::Collision;
use crate::world::VoxelPos;
use crate::world::block::{Facing, MorkBlockId};
use crate::world::voxel::Voxel;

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
