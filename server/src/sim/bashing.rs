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
use mork_core::build::expand_dig_faceted;
use mork_core::content::{HuntTable, ServerBashContent, ServerConfig, Toughness, ToughnessTable};
use mork_core::movement::facets::{Ground as FacetGroundTrait, METRE, VOXEL};
use mork_core::movement::{duration_ticks, overlaps_solid};
use mork_core::protocol::Deed;
use mork_core::world::block::{AIR, MorkBlockId};
use mork_core::world::coords::{EDGE, local_xyz};
use mork_core::world::ground::{SliverOwner, sliver_block, sliver_owner};
use mork_core::world::plants::{PlantId, PlantRemovalStore, Pool};
use mork_core::world::voxel::{PLAYER_WORK, Voxel};
use mork_core::world::{ColumnPos, VoxelPos};

use crate::actors::{ActorHandle, Done};
use crate::block::Shared;
use crate::residency::Residency;
use crate::stats::{EditCause, MobState};

use super::damage::{Damage, Hit, PlantDamage};
use super::states::{
    FacetQuery, PlantAhead, Stepped, WallProbe, at_reach, between, in_line_plant_hit, in_line_with_distance,
    plant_ahead_toward_place, plant_lies_forward, plant_lies_toward_place, plants_between_faceted, plants_in,
    probe_ahead_faceted, solids_in, stopped_towards, wall_solids_from_probe,
};
use super::{FacetGround, Sim};

#[cfg(test)]
mod tests;

/// What a hunter's bash swing targets: either a solid voxel or a standing plant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BashTarget {
    Block(VoxelPos),
    Plant(PlantId),
}

/// What the sim holds for the kinds that bash.
pub(super) struct Bashing {
    pub(super) damage: Damage,
    toughness: ToughnessTable,
    breaks_per_tick: u32,
    /// The blocks and standing plants this tick's hits have broken, in the order they did, to be
    /// cleared once the mobs have stepped under the shared `breaks_per_tick` cap; its room is
    /// taken whole at freeze.
    pub(super) due: Vec<BashTarget>,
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
            Damage::bytes(limits.damaged_blocks as usize) + limits.breaks_per_tick as usize * size_of::<BashTarget>()
        })
    }

    /// The blocks or standing plants a tick's hits may break.
    pub(super) fn breaks(content: &ServerConfig, hunt: &HuntTable) -> usize {
        Self::limits(content, hunt).map_or(0, |limits| limits.breaks_per_tick as usize)
    }
}

/// A block or standing plant a hunter might hit, ranked: one a hit can damage before one it
/// cannot, then the one with the least durability left of those damaged, then the one nearest the
/// middle of the body, then by position (blocks before plants on a tie).
#[derive(Clone, Copy)]
struct Candidate {
    hopeless: bool,
    left: u32,
    apart: f32,
    target: BashTarget,
}

impl Candidate {
    fn comes_before(&self, other: &Self) -> bool {
        let key = |target: BashTarget| match target {
            BashTarget::Block(at) => (0u8, at.x, at.y, at.z),
            BashTarget::Plant(id) => (1u8, id.column.x, id.column.z, i32::from(id.cell)),
        };
        (self.hopeless, self.left)
            .cmp(&(other.hopeless, other.left))
            .then_with(|| self.apart.total_cmp(&other.apart))
            .then_with(|| key(self.target).cmp(&key(other.target)))
            .is_lt()
    }
}

/// What [`way_to_hit`] found along the farthest stopped axis toward the remembered place.
enum HitWay {
    Voxel(MorkPosition),
    Faceted { axis: usize, sign: i32, probe: WallProbe },
    Plant(PlantId),
}

/// Where the body would be a voxel on along the stopped axis the remembered place is farther off on, into solid
/// blocks or a standing plant. The wish a step was stopped on has the pack's push in it, so an axis counts only
/// where the place lies that way along it, as far off as a hunter walks to or as the farther off of the two axes:
/// a place near on both is one it has not arrived at.
fn way_to_hit(stepped: &Stepped<'_>, ground: &Residency, mut facet: Option<&mut FacetQuery<'_>>) -> Option<HitWay> {
    let toward = stepped.after.position.to(&stepped.place);
    let enough = stepped.hunt.arrive_m.min(toward[0].abs().max(toward[2].abs()));
    let mut farthest: Option<(f32, HitWay)> = None;
    for (axis, there) in stopped_towards(stepped) {
        let delta_axis = stepped.after.position.to(&there)[axis];
        let off = toward[axis] * delta_axis.signum();
        if !(off > 0.0 && off >= enough && farthest.as_ref().is_none_or(|(held, _)| off > *held)) {
            continue;
        }
        if let Some(facet) = facet.as_deref_mut() {
            let sign = if delta_axis >= 0.0 { 1 } else { -1 };
            let probe = probe_ahead_faceted(facet, stepped.habitus, &stepped.after.position, axis, sign * VOXEL);
            match probe {
                WallProbe::Blocked { plant: None, .. } => {
                    farthest = Some((off, HitWay::Faceted { axis, sign, probe }));
                }
                WallProbe::Blocked { plant: Some(id), .. } if plant_lies_toward_place(id, stepped, &facet.ground) => {
                    farthest = Some((off, HitWay::Plant(id)));
                }
                _ => {}
            }
        } else if overlaps_solid(stepped.habitus, &there, ground) {
            farthest = Some((off, HitWay::Voxel(there)));
        }
    }
    farthest.map(|(_, way)| way)
}

/// Selects the highest-ranked bash candidate across both blocks and standing plants.
struct Picker<'a> {
    ground: &'a Residency,
    lookup_ground: FacetGround<'a>,
    bashing: &'a Bashing,
    plant_damage: Option<&'a PlantDamage>,
    stepped: &'a Stepped<'a>,
    faceted: bool,
    surface: MorkBlockId,
    strength: u32,
    ran: u64,
    best: Option<Candidate>,
}

impl Picker<'_> {
    fn offer_block(&mut self, at: VoxelPos) {
        let block = block_for_toughness(self.ground, self.faceted, self.surface, at);
        let toughness = block.and_then(|b| self.bashing.toughness.get(usize::from(b)).copied().flatten());
        let [x, y, z] = self.stepped.after.position.to(&MorkPosition::of_voxel_centre([at.x, at.y, at.z]));
        let y = y - self.stepped.habitus.height / 2.0;
        let taken = self.bashing.damage.taken(at, self.ran);
        let target = BashTarget::Block(at);
        // One due to break has nothing left, though the table has forgotten it.
        let left = if self.bashing.due.contains(&target) {
            0
        } else {
            toughness.filter(|_| taken > 0).map_or(u32::MAX, |toughness| toughness.durability.saturating_sub(taken))
        };
        let candidate = Candidate {
            hopeless: toughness.is_none_or(|toughness| self.strength <= toughness.threshold),
            left,
            apart: x * x + y * y + z * z,
            target,
        };
        if self.best.is_none_or(|held| candidate.comes_before(&held)) {
            self.best = Some(candidate);
        }
    }

    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "chunk-local distances fit f32")]
    fn offer_plant(&mut self, id: PlantId) {
        let Some(rules) = self.lookup_ground.rules else {
            return;
        };
        let Some(col) = FacetGroundTrait::plant_column(&self.lookup_ground, id.column) else {
            return;
        };
        let Some((_, plant)) = col.iter(id.column).find(|&(found, _)| found == id) else {
            return;
        };
        let kind = rules.kind(plant.kind);
        let toughness = kind.toughness;
        let chunk_u = i64::try_from(EDGE).expect("EDGE fits i64") * i64::from(VOXEL);
        let metre_u = f64::from(METRE);
        let pos = self.stepped.after.position;
        let bx = i64::from(pos.chunk[0]) * chunk_u + (f64::from(pos.offset[0]) * metre_u).round() as i64;
        let by = i64::from(pos.chunk[1]) * chunk_u
            + ((f64::from(pos.offset[1]) + f64::from(self.stepped.habitus.height) * 0.5) * metre_u).round() as i64;
        let bz = i64::from(pos.chunk[2]) * chunk_u + (f64::from(pos.offset[2]) * metre_u).round() as i64;
        let centre = plant.centre_units();
        let base_y = plant.base_y_units(kind);
        let top_y = plant.top_y_units(kind);
        let py = by.clamp(base_y, top_y);
        let inv_m = 1.0_f64 / metre_u;
        let dx = (centre[0] - bx) as f64 * inv_m;
        let dy = (py - by) as f64 * inv_m;
        let dz = (centre[1] - bz) as f64 * inv_m;
        let apart = (dx * dx + dy * dy + dz * dz) as f32;
        let taken = self.plant_damage.map_or(0, |damage| damage.taken(id, self.ran));
        let target = BashTarget::Plant(id);
        let left = if self.bashing.due.contains(&target) {
            0
        } else if taken > 0 {
            toughness.durability.saturating_sub(taken)
        } else {
            u32::MAX
        };
        let candidate = Candidate { hopeless: self.strength <= toughness.threshold, left, apart, target };
        if self.best.is_none_or(|held| candidate.comes_before(&held)) {
            self.best = Some(candidate);
        }
    }
}

/// Offers line-of-sight or forward-blocking bash targets (blocks and plants) to `picker`.
fn offer_forward_bash_targets(
    stepped: &Stepped<'_>,
    plant_ahead: PlantAhead,
    ground: &Residency,
    faceted: bool,
    mut facet: Option<&mut FacetQuery<'_>>,
    picker: &mut Picker<'_>,
) {
    let line_target = at_reach(stepped)
        .then(|| {
            let vox = in_line_with_distance(stepped.habitus, &stepped.after, &stepped.place, ground, faceted);
            let plt = facet
                .as_deref()
                .and_then(|f| in_line_plant_hit(stepped.habitus, &stepped.after, &stepped.place, &f.ground));
            match (vox, plt) {
                (Some((v, vd)), Some((p, pd))) => {
                    if pd < vd {
                        Some(BashTarget::Plant(p))
                    } else {
                        Some(BashTarget::Block(v))
                    }
                }
                (Some((v, _)), None) => Some(BashTarget::Block(v)),
                (None, Some((p, _))) => Some(BashTarget::Plant(p)),
                (None, None) => None,
            }
        })
        .flatten();
    if let Some(target) = line_target {
        match target {
            BashTarget::Block(at) => picker.offer_block(at),
            BashTarget::Plant(id) => picker.offer_plant(id),
        }
        return;
    }
    if let Some(way) = way_to_hit(stepped, ground, facet.as_deref_mut()) {
        match way {
            HitWay::Voxel(there) => {
                solids_in(stepped.habitus, &there, ground, None, |at| picker.offer_block(at));
            }
            HitWay::Faceted { axis, sign, probe } => {
                if let Some(facet) = facet.as_deref_mut() {
                    wall_solids_from_probe(facet.cells, probe, axis, sign, ground, |at| {
                        picker.offer_block(at);
                    });
                }
            }
            HitWay::Plant(id) => picker.offer_plant(id),
        }
    }
    if let Some(id) = stepped.blocked_plant
        && facet.as_deref().is_some_and(|f| plant_lies_toward_place(id, stepped, &f.ground))
    {
        picker.offer_plant(id);
    }
    if picker.best.is_none_or(|best| best.hopeless)
        && let Some(id) = match plant_ahead {
            PlantAhead::Known(found) => found,
            PlantAhead::Unchecked => facet.as_deref_mut().and_then(|f| plant_ahead_toward_place(f, stepped)),
        }
    {
        picker.offer_plant(id);
    }
    if picker.best.is_none_or(|best| best.hopeless)
        && let Some(id) = stepped.blocked_plant
        && facet.as_deref().is_some_and(|f| plant_lies_forward(id, stepped, &f.ground))
    {
        picker.offer_plant(id);
    }
}

impl Sim {
    /// Goes on with the bashing of the hunter `handle` of `kind` after a step on the tick `tick` that left it in
    /// `state`. One blocked, or under or over its place, and with a block to hit begins a swing a wind-up before it
    /// may hit again. How far the one tick moved it does not count, as the push of its pack moves a held hunter to
    /// and fro. On the tick a swing lands all of that is asked again, and the hit is dealt on the block found then; a
    /// swing that finds none misses, and leaves nothing behind. One whose hit the tick has no room to break a block
    /// for lands in the next tick instead, and no swing begins while it waits.
    #[allow(clippy::too_many_arguments, reason = "disjoint sim context and per-step bash state")]
    pub(super) fn bash(
        &mut self,
        shared: &Shared,
        handle: ActorHandle,
        kind: u8,
        stepped: &Stepped<'_>,
        state: MobState,
        plant_ahead: PlantAhead,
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
        let Some(target) = self.bash_target(stepped, state, plant_ahead, bash.strength) else { return };
        if lands && !self.hit(shared, handle, target, bash.strength) {
            if let Some(hunt) = self.mobs.get_mut(handle).and_then(|mob| mob.hunt.as_mut()) {
                hunt.swing_lands = NonZeroU64::new(ran + 1);
                hunt.hit_from += 1;
            }
            return;
        }
        // No swing at a block or plant that is about to be cleared.
        if due_again && self.bashing.as_ref().is_some_and(|bashing| !bashing.due.contains(&target)) {
            if let Some(hunt) = self.mobs.get_mut(handle).and_then(|mob| mob.hunt.as_mut()) {
                hunt.swing_lands = NonZeroU64::new(ran + windup);
                hunt.hit_from = ran + windup + duration_ticks(bash.interval_s, tick_hz);
            }
            if let Some(actor) = self.actors.get_mut(handle) {
                actor.last_deed = Some(Done { deed: Deed::Bash, tick });
            }
        }
    }

    /// Deals a hit of `strength` by the hunter `handle` on `target`, unless `target` is already
    /// due to break. `false` when the hit is not dealt only because it would break one target more
    /// than a tick may (`breaks_per_tick`).
    pub(super) fn hit(&mut self, shared: &Shared, handle: ActorHandle, target: BashTarget, strength: u32) -> bool {
        let ran = self.ran;
        let hit = match target {
            BashTarget::Block(at) => {
                let toughness = self.toughness_at(at);
                let Some(bashing) = self.bashing.as_mut() else { return true };
                if bashing.due.contains(&target) {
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
                    bashing.due.push(target);
                }
                hit
            }
            BashTarget::Plant(id) => {
                let toughness = self.standing_plant(id).map(|(_, kind)| kind.toughness);
                let (Some(bashing), Some(plant_damage)) = (self.bashing.as_mut(), self.plant_damage.as_mut()) else {
                    return true;
                };
                if bashing.due.contains(&target) {
                    return true;
                }
                let breaks = toughness.is_some_and(|Toughness { threshold, durability }| {
                    strength > threshold && plant_damage.taken(id, ran).saturating_add(strength) >= durability
                });
                if breaks && !has_felling_room(&self.plant_removals, &bashing.due, id.column) {
                    shared.stats.bash_break_refused();
                    Hit::Nothing
                } else {
                    if breaks && bashing.due.len() >= bashing.breaks_per_tick as usize {
                        return false;
                    }
                    let forgotten = plant_damage.dropped();
                    let hit = plant_damage.hit(id, strength, toughness, ran);
                    shared.stats.bash_damage_forgotten(plant_damage.dropped() - forgotten);
                    if hit == Hit::Broken {
                        bashing.due.push(target);
                    }
                    hit
                }
            }
        };
        shared.stats.bash_hit();
        self.laps.note_bash_hit();
        // Hits that get somewhere keep its target; the place it remembers stays.
        let mob_target = self.mobs.get_mut(handle).and_then(|mob| mob.hunt.as_mut()?.target.as_mut());
        if let Some(mob_target) = mob_target.filter(|_| hit != Hit::Nothing) {
            mob_target.ticks_unseen = 0;
        }
        true
    }

    /// Applies the blocks and standing plants this tick's hits broke, once every mob has stepped.
    /// On faceted ground, each broken voxel expands by [`expand_dig_faceted`] and refuses the
    /// whole dig whenever a needed chunk is missing; broken plants charge [`Pool::FellingPool`].
    pub(super) fn break_due(&mut self, shared: &Shared) {
        let due = self.bashing.as_ref().map_or(0, |bashing| bashing.due.len());
        let faceted = self.store.worldgen().is_faceted();
        for next in 0..due {
            let Some(target) = self.bashing.as_ref().map(|bashing| bashing.due[next]) else { return };
            match target {
                BashTarget::Block(at) => {
                    let ok = if faceted {
                        expand_dig_faceted(at, &shared.options.blocks, &self.residency, |p| self.residency.voxel(p))
                            .is_ok_and(|plan| self.apply_edit_plan(&plan, EditCause::Bash, shared).is_ok())
                    } else {
                        self.set_voxel(at, AIR, PLAYER_WORK, EditCause::Bash, shared).is_ok()
                    };
                    if ok {
                        self.laps.note_bash_break();
                    } else {
                        shared.stats.bash_break_refused();
                    }
                }
                BashTarget::Plant(id) => {
                    let Some((plant, _)) = self.standing_plant(id) else {
                        continue;
                    };
                    match self.remove_plant(id, plant, Pool::FellingPool, shared) {
                        Ok(Some(_)) => self.laps.note_bash_break(),
                        Ok(None) => {}
                        Err(_) => shared.stats.bash_break_refused(),
                    }
                }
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

    /// The block or standing plant a hunter in `state`, stopped as `stepped` was, hits with hits
    /// of `strength`. One a block or plant in its body holds hits what its body overlaps. One
    /// under or over its place hits what lies `between` (including any plant supporting the
    /// target's feet). Any other within reach of a player in sight, with a block or plant on the
    /// line to it, hits the nearest target on that line and no other. Otherwise it hits among the
    /// solid blocks or forward-lying plants that stop its way toward the remembered place.
    fn bash_target(
        &mut self,
        stepped: &Stepped<'_>,
        state: MobState,
        plant_ahead: PlantAhead,
        strength: u32,
    ) -> Option<BashTarget> {
        let faceted = self.store.worldgen().is_faceted();
        let surface = self.store.worldgen().surface;
        let ground = &self.residency;
        let bashing = self.bashing.as_ref()?;
        let ran = self.ran;
        let facet_ground = FacetGround::new(&self.residency, &self.store, self.plants.as_deref(), &self.plant_removals);
        let lookup_ground =
            FacetGround::new(&self.residency, &self.store, self.plants.as_deref(), &self.plant_removals);
        let mut picker = Picker {
            ground,
            lookup_ground,
            bashing,
            plant_damage: self.plant_damage.as_ref(),
            stepped,
            faceted,
            surface,
            strength,
            ran,
            best: None,
        };
        let mut facet_query = FacetQuery { cells: &mut self.facet_cells, ground: facet_ground };
        let mut facet = faceted.then_some(&mut facet_query);
        if stepped.held {
            solids_in(stepped.habitus, &stepped.after.position, ground, facet.as_deref_mut(), |at| {
                picker.offer_block(at);
            });
            if let Some(facet) = facet.as_deref_mut() {
                plants_in(stepped.habitus, &stepped.after.position, facet, |id| picker.offer_plant(id));
            }
        } else if state == MobState::UnderOrOver {
            between(
                stepped.habitus,
                &stepped.after.position,
                &stepped.place,
                ground,
                facet.as_deref_mut(),
                |[x, y, z]| {
                    picker.offer_block(VoxelPos::new(x, y, z));
                },
            );
            if let Some(facet) = facet.as_deref_mut() {
                plants_between_faceted(facet, stepped.habitus, &stepped.after.position, &stepped.place, |id| {
                    picker.offer_plant(id);
                });
            }
        } else {
            offer_forward_bash_targets(stepped, plant_ahead, ground, faceted, facet, &mut picker);
        }
        picker.best.map(|candidate| candidate.target)
    }
}

/// Whether [`Pool::FellingPool`] has room to record a removal in `column`, counting distinct
/// untracked plant columns already queued in `due` this tick.
fn has_felling_room(removals: &PlantRemovalStore, due: &[BashTarget], column: ColumnPos) -> bool {
    if !column.in_chunk_world() {
        return false;
    }
    if removals.entry(column).is_some()
        || due.iter().any(|target| matches!(target, BashTarget::Plant(p) if p.column == column))
    {
        return true;
    }
    let mut pending_new = 0usize;
    for (i, target) in due.iter().enumerate() {
        let BashTarget::Plant(p) = *target else { continue };
        if removals.entry(p.column).is_some() {
            continue;
        }
        if due[..i].iter().any(|prev| matches!(prev, BashTarget::Plant(q) if q.column == p.column)) {
            continue;
        }
        pending_new += 1;
    }
    removals.fell_used().saturating_add(pending_new) < removals.fell_cap()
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
