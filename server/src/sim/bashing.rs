//! Hunters hitting the block that stops them, until it breaks (slice/bashing). A hit goes by what its hunter
//! perceived, the place it remembers and the blocks about its body, never by where a player is. The mobs hit in the
//! order they step, by actor id, each hit dealt before the next mob steps, so that a run of the same inputs breaks
//! the same blocks on the same ticks.
//!
//! The blocks a tick's hits break become air only once its last mob has stepped, so that all of them step, look and
//! hit on the same ground: a player's light is worked out once a tick, and a wall gone between two mobs' looks would
//! leave the later one judging the light from before by the walls from after. A block due to break is not hit again.

use mork_core::actors::position::MorkPosition;
use mork_core::content::{HuntTable, ServerBashContent, ServerConfig, Toughness, ToughnessTable};
use mork_core::movement::{duration_ticks, overlaps_solid};
use mork_core::world::VoxelPos;
use mork_core::world::block::AIR;
use mork_core::world::voxel::PLAYER_WORK;

use crate::actors::ActorHandle;
use crate::block::Shared;
use crate::mobs::LAST_SEEN_ARRIVAL_M;
use crate::residency::Residency;
use crate::stats::{EditCause, MobState};

use super::Sim;
use super::damage::{Damage, Hit};
use super::states::{Stepped, at_reach, in_line, solids_in, stopped_towards};

#[cfg(test)]
mod tests;

/// What the sim holds for the kinds that bash.
pub(super) struct Bashing {
    pub(super) damage: Damage,
    toughness: ToughnessTable,
    breaks_per_tick: u32,
    /// The blocks this tick's hits have broken, in the order they did, to become air once the mobs have stepped;
    /// its room is taken whole at freeze.
    due: Vec<VoxelPos>,
}

impl Bashing {
    /// What `content` states for the kinds that bash, where a kind of `hunt` does: a server with none holds and
    /// spends nothing for it.
    pub(super) fn limits(content: &ServerConfig, hunt: &HuntTable) -> Option<ServerBashContent> {
        hunt.bashes().then(|| content.world.bash.expect("the load requires world.bash where a kind bashes"))
    }

    pub(super) fn of(content: &ServerConfig, hunt: &HuntTable, toughness: &ToughnessTable) -> Option<Self> {
        Self::limits(content, hunt).map(|limits| Self {
            damage: Damage::new(
                limits.damaged_blocks as usize,
                u64::from(limits.damage_lasts_s) * u64::from(content.tick_hz),
            ),
            toughness: *toughness,
            breaks_per_tick: limits.breaks_per_tick,
            due: Vec::with_capacity(limits.breaks_per_tick as usize),
        })
    }

    pub(super) fn bytes(content: &ServerConfig, hunt: &HuntTable) -> usize {
        Self::limits(content, hunt).map_or(0, |limits| {
            Damage::bytes(limits.damaged_blocks as usize) + limits.breaks_per_tick as usize * size_of::<VoxelPos>()
        })
    }

    /// The blocks a tick's hits may break.
    pub(super) fn breaks(content: &ServerConfig, hunt: &HuntTable) -> usize {
        Self::limits(content, hunt).map_or(0, |limits| limits.breaks_per_tick as usize)
    }
}

/// A block a hunter might hit, ranked: one a hit can damage before one it cannot, then the one with the least
/// durability left of those damaged, then the one nearest the middle of the body, then by position.
#[derive(Clone, Copy)]
struct Candidate {
    hopeless: bool,
    left: u32,
    apart: f32,
    at: VoxelPos,
}

impl Candidate {
    fn comes_before(&self, other: &Self) -> bool {
        let at = |of: &Self| [of.at.x, of.at.y, of.at.z];
        (self.hopeless, self.left)
            .cmp(&(other.hopeless, other.left))
            .then_with(|| self.apart.total_cmp(&other.apart))
            .then_with(|| at(self).cmp(&at(other)))
            .is_lt()
    }
}

/// Where the body would be a voxel on along the stopped axis the remembered place is farther off on, into solid
/// blocks. The wish a step was stopped on has the pack's push in it, so an axis counts only where the place lies
/// that way along it, as far off as a hunter walks to or as the farther off of the two axes: a place near on both
/// is one it has not arrived at.
fn way_to_hit(stepped: &Stepped<'_>, ground: &Residency) -> Option<MorkPosition> {
    let toward = stepped.after.position.to(&stepped.place);
    let enough = LAST_SEEN_ARRIVAL_M.min(toward[0].abs().max(toward[2].abs()));
    let mut farthest: Option<(f32, MorkPosition)> = None;
    for (axis, there) in stopped_towards(stepped) {
        let off = toward[axis] * stepped.after.position.to(&there)[axis].signum();
        if off > 0.0
            && off >= enough
            && overlaps_solid(stepped.habitus, &there, ground)
            && farthest.is_none_or(|(held, _)| off > held)
        {
            farthest = Some((off, there));
        }
    }
    farthest.map(|(_, there)| there)
}

impl Sim {
    /// Deals the hit the hunter `handle` of `kind` is due after a step that left it in `state`, if any: one blocked and
    /// due to hit again. How far the one tick moved it does not count, as the push of its pack moves a held hunter to
    /// and fro. A hit on a block already due to break, or one that would break a block more than a tick may, is not
    /// dealt, and not remembered.
    pub(super) fn bash(
        &mut self,
        shared: &Shared,
        handle: ActorHandle,
        kind: u8,
        stepped: &Stepped<'_>,
        state: MobState,
    ) {
        let Some(bash) = shared.options.hunt_table.bash(kind) else { return };
        if state != MobState::Blocked {
            return;
        }
        let ran = self.ran;
        if self.mobs.get(handle).and_then(|mob| mob.hunt).is_none_or(|hunt| ran < hunt.hit_from) {
            return;
        }
        let Some(at) = self.bash_target(stepped, bash.strength) else { return };
        let toughness = self.toughness_at(at);
        let Some(bashing) = self.bashing.as_mut() else { return };
        let breaks = toughness.is_some_and(|Toughness { threshold, durability }| {
            bash.strength > threshold && bashing.damage.taken(at, ran).saturating_add(bash.strength) >= durability
        });
        if bashing.due.contains(&at) || (breaks && bashing.due.len() >= bashing.breaks_per_tick as usize) {
            return;
        }
        let forgotten = bashing.damage.dropped();
        let hit = bashing.damage.hit(at, bash.strength, toughness, ran);
        shared.stats.bash_damage_forgotten(bashing.damage.dropped() - forgotten);
        if hit == Hit::Broken {
            bashing.due.push(at);
        }
        shared.stats.bash_hit();
        self.laps.bashes.hits += 1;
        if let Some(hunt) = self.mobs.get_mut(handle).and_then(|mob| mob.hunt.as_mut()) {
            hunt.hit_from = ran + duration_ticks(bash.interval_s, shared.options.content.tick_hz);
            // Hits that get somewhere keep its target; the place it remembers stays.
            if let Some(target) = hunt.target.as_mut().filter(|_| hit != Hit::Nothing) {
                target.ticks_unseen = 0;
            }
        }
    }

    /// Makes air of the blocks this tick's hits broke, once every mob has stepped.
    pub(super) fn break_due(&mut self, shared: &Shared) {
        let due = self.bashing.as_ref().map_or(0, |bashing| bashing.due.len());
        for next in 0..due {
            let Some(at) = self.bashing.as_ref().map(|bashing| bashing.due[next]) else { return };
            if self.set_voxel(at, AIR, PLAYER_WORK, EditCause::Bash, shared).is_err() {
                shared.stats.bash_break_refused();
            } else {
                self.laps.bashes.breaks += 1;
            }
        }
        if let Some(bashing) = self.bashing.as_mut() {
            bashing.due.clear();
        }
    }

    /// What the block at `at` takes to damage, as the sim holds it.
    fn toughness_at(&self, at: VoxelPos) -> Option<Toughness> {
        let block = self.residency.voxel(at)?.block();
        self.bashing.as_ref()?.toughness.get(usize::from(block)).copied().flatten()
    }

    /// The block a hunter stopped as `stepped` was hits, with hits of `strength`. One a block in its body holds hits
    /// the blocks its body overlaps. Any other within reach of a player in sight, with a block on the line to it, hits
    /// that block and no other: nothing but the line has to open, as the hunter is then at its player, and a damaged
    /// block at its side would outrank the whole one between them. With none there, as where its feet or its head are
    /// stopped, and beyond reach, it hits among the solid blocks its body would enter a voxel on along the stopped
    /// axis its goal is farther off on.
    fn bash_target(&self, stepped: &Stepped<'_>, strength: u32) -> Option<VoxelPos> {
        let ground = &self.residency;
        let bashing = self.bashing.as_ref()?;
        let ran = self.ran;
        let mut best: Option<Candidate> = None;
        let mut offer = |at: VoxelPos| {
            let toughness = self.toughness_at(at);
            let [x, y, z] = stepped.after.position.to(&MorkPosition::of_voxel_centre([at.x, at.y, at.z]));
            let y = y - stepped.habitus.height / 2.0;
            let taken = bashing.damage.taken(at, ran);
            // One due to break has nothing left, though the table has forgotten it.
            let left = if bashing.due.contains(&at) {
                0
            } else {
                toughness.filter(|_| taken > 0).map_or(u32::MAX, |toughness| toughness.durability.saturating_sub(taken))
            };
            let candidate = Candidate {
                hopeless: toughness.is_none_or(|toughness| strength <= toughness.threshold),
                left,
                apart: x * x + y * y + z * z,
                at,
            };
            if best.is_none_or(|held| candidate.comes_before(&held)) {
                best = Some(candidate);
            }
        };
        if stepped.held {
            solids_in(stepped.habitus, &stepped.after.position, ground, &mut offer);
        } else if let Some(at) =
            at_reach(stepped).then(|| in_line(stepped.habitus, &stepped.after, &stepped.place, ground)).flatten()
        {
            offer(at);
        } else if let Some(there) = way_to_hit(stepped, ground) {
            solids_in(stepped.habitus, &there, ground, &mut offer);
        }
        best.map(|candidate| candidate.at)
    }
}
