//! Hunters hitting the block that stops them, or that lies between them and a place above or below, until it breaks
//! (slice/bashing). A hit goes by what its hunter
//! perceived, the place it remembers and the blocks about its body, never by where a player is. The mobs hit in the
//! order they step, by actor id, each hit dealt before the next mob steps, so that a run of the same inputs breaks
//! the same blocks on the same ticks.
//!
//! The blocks a tick's hits break become air only once its last mob has stepped, so that all of them step, look and
//! hit on the same ground: a player's light is worked out once a tick, and a wall gone between two mobs' looks would
//! leave the later one judging the light from before by the walls from after. A block due to break is not hit again.
//!
//! A hit ends a swing that is told from its start, so that the player it hunts can see it coming. The swing holds no
//! hit: what the hit goes by is asked again when it lands, so that nothing done to the hunter or the wall meanwhile
//! needs undoing.
//! A swing that only the tick's cap on breaks holds back lands in the next tick: were it a miss, hunters that swing
//! in step would stay in step, and the last of them would wait as long as those before it have walls to break.

use std::num::NonZeroU64;

use mork_core::actors::position::MorkPosition;
use mork_core::build::{EditPlan, MAX_EDIT_VOXELS, VoxelEdit};
use mork_core::content::{HuntTable, ServerBashContent, ServerConfig, Toughness, ToughnessTable};
use mork_core::movement::facets::{self, VOXEL};
use mork_core::movement::{duration_ticks, overlaps_solid};
use mork_core::protocol::Deed;
use mork_core::world::VoxelPos;
use mork_core::world::block::{AIR, MorkBlockId};
use mork_core::world::coords::local_xyz;
use mork_core::world::ground::{SLIVER_SIDES, SliverOwner, sliver_block, sliver_owner};
use mork_core::world::voxel::{PLAYER_WORK, Voxel};

use crate::actors::{ActorHandle, Done};
use crate::block::Shared;
use crate::residency::Residency;
use crate::stats::{EditCause, MobState};

use super::Sim;
use super::damage::{Damage, Hit};
use super::states::{
    Stepped, WallProbe, at_reach, between, in_line, probe_ahead_faceted, solids_in, stopped_towards,
    wall_solids_from_probe,
};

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

/// What [`way_to_hit`] found along the farthest stopped axis toward the remembered place.
enum HitWay {
    Voxel(MorkPosition),
    Faceted { axis: usize, sign: i32, probe: WallProbe },
}

/// Where the body would be a voxel on along the stopped axis the remembered place is farther off on, into solid
/// blocks. The wish a step was stopped on has the pack's push in it, so an axis counts only where the place lies
/// that way along it, as far off as a hunter walks to or as the farther off of the two axes: a place near on both
/// is one it has not arrived at.
fn way_to_hit(
    stepped: &Stepped<'_>,
    ground: &Residency,
    mut facet_cells: Option<&mut facets::Cells>,
) -> Option<HitWay> {
    let toward = stepped.after.position.to(&stepped.place);
    let enough = stepped.hunt.arrive_m.min(toward[0].abs().max(toward[2].abs()));
    let mut farthest: Option<(f32, HitWay)> = None;
    for (axis, there) in stopped_towards(stepped) {
        let delta_axis = stepped.after.position.to(&there)[axis];
        let off = toward[axis] * delta_axis.signum();
        if !(off > 0.0 && off >= enough && farthest.as_ref().is_none_or(|(held, _)| off > *held)) {
            continue;
        }
        if let Some(cells) = facet_cells.as_deref_mut() {
            let sign = if delta_axis >= 0.0 { 1 } else { -1 };
            let probe =
                probe_ahead_faceted(cells, stepped.habitus, &stepped.after.position, axis, sign * VOXEL, ground);
            if matches!(probe, WallProbe::Blocked { .. }) {
                farthest = Some((off, HitWay::Faceted { axis, sign, probe }));
            }
        } else if overlaps_solid(stepped.habitus, &there, ground) {
            farthest = Some((off, HitWay::Voxel(there)));
        }
    }
    farthest.map(|(_, way)| way)
}

impl Sim {
    /// Goes on with the bashing of the hunter `handle` of `kind` after a step on the tick `tick` that left it in
    /// `state`. One blocked, or under or over its place, and with a block to hit begins a swing a wind-up before it
    /// may hit again. How far the one tick moved it does not count, as the push of its pack moves a held hunter to
    /// and fro. On the tick a swing lands all of that is asked again, and the hit is dealt on the block found then; a
    /// swing that finds none misses, and leaves nothing behind. One whose hit the tick has no room to break a block
    /// for lands in the next tick instead, and no swing begins while it waits.
    pub(super) fn bash(
        &mut self,
        shared: &Shared,
        handle: ActorHandle,
        kind: u8,
        stepped: &Stepped<'_>,
        state: MobState,
        tick: u64,
    ) {
        let Some(bash) = shared.options.hunt_table.bash(kind) else { return };
        if !matches!(state, MobState::Blocked | MobState::UnderOrOver) {
            return;
        }
        let ran = self.ran;
        let tick_hz = shared.options.content.tick_hz;
        let windup = duration_ticks(bash.windup_s, tick_hz);
        let Some(hunt) = self.mobs.get(handle).and_then(|mob| mob.hunt) else { return };
        let lands = hunt.swing_lands.is_some_and(|at| at.get() == ran);
        // Swings so begun are at least an interval apart where they land, whether they hit or miss, and so are their
        // hits: a swing that waits for room takes the next one with it.
        let due_again = ran + windup >= hunt.hit_from;
        if !lands && !due_again {
            return;
        }
        let Some(at) = self.bash_target(stepped, state, bash.strength) else { return };
        if lands && !self.hit(shared, handle, at, bash.strength) {
            if let Some(hunt) = self.mobs.get_mut(handle).and_then(|mob| mob.hunt.as_mut()) {
                hunt.swing_lands = NonZeroU64::new(ran + 1);
                hunt.hit_from += 1;
            }
            return;
        }
        // No swing at a block that is about to be air.
        if due_again && self.bashing.as_ref().is_some_and(|bashing| !bashing.due.contains(&at)) {
            if let Some(hunt) = self.mobs.get_mut(handle).and_then(|mob| mob.hunt.as_mut()) {
                hunt.swing_lands = NonZeroU64::new(ran + windup);
                hunt.hit_from = ran + windup + duration_ticks(bash.interval_s, tick_hz);
            }
            if let Some(actor) = self.actors.get_mut(handle) {
                actor.last_deed = Some(Done { deed: Deed::Bash, tick });
            }
        }
    }

    /// Deals a hit of `strength` by the hunter `handle` on the block at `at`, unless that block is already due to
    /// break. `false` when the hit is not dealt only because it would break one block more than a tick may.
    fn hit(&mut self, shared: &Shared, handle: ActorHandle, at: VoxelPos, strength: u32) -> bool {
        let ran = self.ran;
        let toughness = self.toughness_at(at);
        let Some(bashing) = self.bashing.as_mut() else { return true };
        if bashing.due.contains(&at) {
            return true;
        }
        let breaks = toughness.is_some_and(|Toughness { threshold, durability }| {
            strength > threshold && bashing.damage.taken(at, ran).saturating_add(strength) >= durability
        });
        if breaks && bashing.due.len() >= bashing.breaks_per_tick as usize {
            return false;
        }
        let forgotten = bashing.damage.dropped();
        let hit = bashing.damage.hit(at, strength, toughness, ran);
        shared.stats.bash_damage_forgotten(bashing.damage.dropped() - forgotten);
        if hit == Hit::Broken {
            bashing.due.push(at);
        }
        shared.stats.bash_hit();
        self.laps.bashes.hits += 1;
        // Hits that get somewhere keep its target; the place it remembers stays.
        let target = self.mobs.get_mut(handle).and_then(|mob| mob.hunt.as_mut()?.target.as_mut());
        if let Some(target) = target.filter(|_| hit != Hit::Nothing) {
            target.ticks_unseen = 0;
        }
        true
    }

    /// Makes air of the blocks this tick's hits broke, once every mob has stepped.
    /// On faceted ground, each broken voxel clears its owned unmarked natural slivers atomically
    /// in the same tick (`apply_edit_plan`).
    pub(super) fn break_due(&mut self, shared: &Shared) {
        let due = self.bashing.as_ref().map_or(0, |bashing| bashing.due.len());
        let faceted = self.store.worldgen().is_faceted();
        let cleared = Voxel::new(AIR, PLAYER_WORK).expect("air with off mode fits");
        for next in 0..due {
            let Some(at) = self.bashing.as_ref().map(|bashing| bashing.due[next]) else { return };
            let ok = if faceted {
                let mut plan = EditPlan::default();
                plan.edits[0] = Some(VoxelEdit { at, voxel: cleared });
                let mut len = 1usize;
                for [dx, dy, dz] in SLIVER_SIDES {
                    if len >= MAX_EDIT_VOXELS {
                        break;
                    }
                    let n = VoxelPos::new(at.x.wrapping_add(dx), at.y.wrapping_add(dy), at.z.wrapping_add(dz));
                    if !n.chunk().in_world() {
                        continue;
                    }
                    let Some(chunk) = self.residency.chunk_ground(n.chunk()) else { continue };
                    let (lx, ly, lz) = local_xyz(n.index());
                    if chunk.mark([lx, ly, lz]).is_none()
                        && chunk.sliver([lx, ly, lz])
                        && sliver_owner(&self.residency, n) == SliverOwner::Owned(at)
                    {
                        plan.edits[len] = Some(VoxelEdit { at: n, voxel: cleared });
                        len += 1;
                    }
                }
                plan.len = u8::try_from(len).expect("MAX_EDIT_VOXELS fits u8");
                self.apply_edit_plan(&plan, EditCause::Bash, shared).is_ok()
            } else {
                self.set_voxel(at, AIR, PLAYER_WORK, EditCause::Bash, shared).is_ok()
            };
            if ok {
                self.laps.bashes.breaks += 1;
            } else {
                shared.stats.bash_break_refused();
            }
        }
        if let Some(bashing) = self.bashing.as_mut() {
            bashing.due.clear();
        }
    }

    /// What the block at `at` takes to damage, as the sim holds it. On faceted ground, an unmarked
    /// natural sliver carries its owner's threshold and durability (falling back to the world's
    /// surface block for an orphan sliver, and `None` when the owner's chunk is not held).
    fn toughness_at(&self, at: VoxelPos) -> Option<Toughness> {
        let block = block_for_toughness(
            &self.residency,
            self.store.worldgen().is_faceted(),
            self.store.worldgen().surface,
            at,
        )?;
        self.bashing.as_ref()?.toughness.get(usize::from(block)).copied().flatten()
    }

    /// The block a hunter in `state`, stopped as `stepped` was, hits with hits of `strength`. One a block in its body
    /// holds hits the blocks its body overlaps. One under or over its place hits what lies `between`. Any other within
    /// reach of a player in sight, with a block on the line to it, hits that block and no other: nothing but the line
    /// has to open, as the hunter is then at its player, and a damaged block at its side would outrank the whole one
    /// between them. With none there, as where its feet or its head are stopped, and beyond reach, it hits among the
    /// solid blocks its body would enter a voxel on along the stopped axis its goal is farther off on.
    fn bash_target(&mut self, stepped: &Stepped<'_>, state: MobState, strength: u32) -> Option<VoxelPos> {
        let faceted = self.store.worldgen().is_faceted();
        let surface = self.store.worldgen().surface;
        let ground = &self.residency;
        let bashing = self.bashing.as_ref()?;
        let ran = self.ran;
        let mut best: Option<Candidate> = None;
        let mut offer = |at: VoxelPos| {
            let block = block_for_toughness(ground, faceted, surface, at);
            let toughness = block.and_then(|b| bashing.toughness.get(usize::from(b)).copied().flatten());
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
        let facet_cells = faceted.then_some(&mut self.facet_cells);
        if stepped.held {
            solids_in(stepped.habitus, &stepped.after.position, ground, facet_cells, &mut offer);
        } else if state == MobState::UnderOrOver {
            let offer = |[x, y, z]: [i32; 3]| offer(VoxelPos::new(x, y, z));
            between(stepped.habitus, &stepped.after.position, &stepped.place, ground, facet_cells, offer);
        } else if let Some(at) = at_reach(stepped)
            .then(|| in_line(stepped.habitus, &stepped.after, &stepped.place, ground, faceted))
            .flatten()
        {
            offer(at);
        } else if let Some(way) = way_to_hit(stepped, ground, faceted.then_some(&mut self.facet_cells)) {
            match way {
                HitWay::Voxel(there) => solids_in(stepped.habitus, &there, ground, None, &mut offer),
                HitWay::Faceted { axis, sign, probe } => {
                    wall_solids_from_probe(&mut self.facet_cells, probe, axis, sign, ground, &mut offer);
                }
            }
        }
        best.map(|candidate| candidate.at)
    }
}

/// Resolves the block id whose toughness applies to `at`. For an unmarked natural sliver on faceted
/// ground, uses the owning voxel's block (falling back to `surface` when the owner is air/orphan,
/// and returning `None` when the owner's chunk is not held).
fn block_for_toughness(ground: &Residency, faceted: bool, surface: MorkBlockId, at: VoxelPos) -> Option<MorkBlockId> {
    let voxel = ground.voxel(at)?;
    if !faceted {
        return Some(voxel.block());
    }
    let chunk = ground.chunk_ground(at.chunk())?;
    let (lx, ly, lz) = local_xyz(at.index());
    if chunk.mark([lx, ly, lz]).is_none() && chunk.sliver([lx, ly, lz]) {
        return match sliver_owner(ground, at) {
            SliverOwner::Owned(owner) => {
                Some(sliver_block(SliverOwner::Owned(owner), |p| ground.voxel(p).map(Voxel::block), surface))
            }
            SliverOwner::Unloaded(_) => None,
        };
    }
    Some(voxel.block())
}
