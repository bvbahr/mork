//! Folding live mobs back into herds when no player has been within folding reach.
//!
//! Each tick looks at one slice of actor slots (`phase, phase + tick_hz, ...`) in ascending slot
//! order, paced by ticks that ran rather than clock numbers so skipped periods never miss a look.
//! A herding mob found strictly farther sideways than `world.interest.horizontal_m + fold_margin_m`
//! from every player counts consecutive away looks up to `fold_after_s` (never saved) and folds on
//! that look once grounded, keeping its count while in the air.

use mork_core::actors::position::MorkPosition;
use mork_core::content::{MAX_HERDS, ServerHerdsContent};
use mork_core::movement::duration_ticks;
use mork_core::world::coords::CHUNK_EDGE_METRES;

use super::unfold::PlayerPositions;
use super::{Herd, HerdId, HerdPos, HerdStream, Herds, SearchProgress};
use crate::actors::ActorHandle;
use crate::block::Shared;
use crate::mobs::{FoldBlock, Mob, Mobs};
use crate::sim::Sim;

/// Per-tick look and fold counts returned from `Sim::step_fold`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FoldTick {
    pub(super) looked: u32,
    pub(super) folded: u32,
}

/// Horizontal offset `(dx_m, dz_m)` from `from` to `to` in exact `f64` metres, preserving chunk
/// precision anywhere in the world (D-NSOU4ADVCOQXUYOB).
#[allow(clippy::cast_precision_loss, reason = "chunk edge is 8 and chunk deltas are bounded by world width")]
fn horizontal_delta_m(from: &MorkPosition, to: &MorkPosition) -> (f64, f64) {
    const CHUNK_M: f64 = CHUNK_EDGE_METRES as f64;
    let dx = (i64::from(to.chunk[0]) - i64::from(from.chunk[0])) as f64 * CHUNK_M + f64::from(to.offset[0])
        - f64::from(from.offset[0]);
    let dz = (i64::from(to.chunk[2]) - i64::from(from.chunk[2])) as f64 * CHUNK_M + f64::from(to.offset[2])
        - f64::from(from.offset[2]);
    (dx, dz)
}

/// Squared horizontal distance in metres from `from` to `to` if it lies within `radius_m`
/// (inclusive), or `None` if farther. Uses no `sqrt` or `hypot` so ties are exact across hosts,
/// and matches `Interest`'s `f64` chunk math so a mob strictly past `fold_reach` can never join a
/// herd within `unfold_reach`.
pub(super) fn dist_sq_within_m(from: &MorkPosition, to: &MorkPosition, radius_m: u32) -> Option<f64> {
    let (dx, dz) = horizontal_delta_m(from, to);
    let r = f64::from(radius_m);
    if dx.abs() > r || dz.abs() > r {
        return None;
    }
    let dist_sq = dx * dx + dz * dz;
    (dist_sq <= r * r).then_some(dist_sq)
}

/// Whether `from` lies horizontally within `radius_m` (inclusive) of `to`.
pub(super) fn within_join_radius(from: &MorkPosition, to: &MorkPosition, radius_m: u32) -> bool {
    dist_sq_within_m(from, to, radius_m).is_some()
}

/// Live member counts per active herd row and total members across all herds, gathered at most
/// once on a tick that has an eligible folding mob so individual folds never rescan `Mobs`.
struct FoldLedger {
    live_per_row: [u16; MAX_HERDS as usize],
    total_members: u32,
}

impl FoldLedger {
    fn gather(herds: &Herds, mobs: &Mobs) -> Self {
        let mut live_per_row = [0_u16; MAX_HERDS as usize];
        let mut total_live = 0_u32;
        let mut cached: Option<(HerdId, usize)> = None;
        for (_, mob) in mobs.iter() {
            let Some(herd_id) = mob.herd() else { continue };
            let idx = match cached {
                Some((cached_id, cached_idx)) if cached_id == herd_id => cached_idx,
                _ => {
                    let found = herds.row_index(herd_id).expect("live mob references an existing herd line");
                    cached = Some((herd_id, found));
                    found
                }
            };
            live_per_row[idx] += 1;
            total_live += 1;
        }
        Self { live_per_row, total_members: herds.folded_total() + total_live }
    }

    /// Shifts `live_per_row` to stay aligned with `herds.rows` after removing `removed_idx`.
    fn note_removed_row(&mut self, removed_idx: usize, new_len: usize) {
        if removed_idx < new_len {
            self.live_per_row.copy_within((removed_idx + 1)..=new_len, removed_idx);
        }
        self.live_per_row[new_len] = 0;
    }
}

/// Snapshot of one eligible folding mob's identity and position.
#[derive(Clone, Copy)]
struct FoldCandidate {
    handle: ActorHandle,
    kind: u8,
    pos: MorkPosition,
    owner: Option<HerdId>,
}

impl Sim {
    /// Keeps for the herd gauges whether the mob `handle` names, standing at `pos`, is far from its herd's place.
    /// Both move without a word of it, so this is as of a mob's last look and not of the tick.
    pub(crate) fn look_from_herd(&mut self, handle: ActorHandle, pos: &MorkPosition) {
        let Some(herd) = self.mobs.get(handle).and_then(Mob::herd) else { return };
        let herds = self.herds.as_ref().expect("a mob has a herd only where there are herds");
        let place = herds.get(herd).expect("live mob references an existing herd line").place.to_position();
        let far = !within_join_radius(pos, &place, herds.limits.join_radius_m);
        self.mobs.set_far(handle, far);
    }

    /// Looks at this tick's slice of actor slots and folds eligible herding mobs sequentially in
    /// ascending slot order before herds unfold.
    pub(super) fn step_fold(
        &mut self,
        shared: &Shared,
        players: &PlayerPositions,
        limits: ServerHerdsContent,
    ) -> FoldTick {
        let tick_hz = shared.options.content.tick_hz;
        let phase = {
            let herds = self.herds.as_mut().expect("herds present");
            let current = herds.look_phase;
            herds.look_phase = (current + 1) % tick_hz;
            current
        };
        if self.mobs.count() == 0 {
            return FoldTick::default();
        }
        let horizontal_m = shared.options.content.world.interest.horizontal_m;
        #[allow(clippy::cast_precision_loss, reason = "interest + fold_margin_m fits exact f32")]
        let fold_reach = (horizontal_m + limits.fold_margin_m) as f32;
        let herd_table = &shared.options.herd_table;
        let capacity = self.actors.capacity();
        let stride = tick_hz as usize;
        let mut ledger: Option<FoldLedger> = None;
        let mut out = FoldTick::default();

        let mut slot = phase as usize;
        while slot < capacity {
            let id = u16::try_from(slot).expect("actor id fits");
            slot += stride;
            let Some((handle, actor)) = self.actors.occupant(id) else {
                continue;
            };
            let kind = actor.kind;
            let pos = actor.state.position;
            let grounded = actor.state.grounded;
            if self.mobs.get(handle).is_none() {
                continue;
            }
            self.look_from_herd(handle, &pos);
            if herd_table.of(kind).is_none() {
                continue;
            }
            out.looked += 1;
            let mob = self.mobs.get_mut(handle).expect("looked at above");
            let owner = mob.herd();
            let away = !players.any_within(&pos, fold_reach);
            mob.away_looks = if away { mob.away_looks.saturating_add(1).min(limits.fold_after_s) } else { 0 };
            // In the air waits until landed with its count kept; it is not blocked by table room.
            if !away || !grounded || mob.away_looks < limits.fold_after_s {
                self.mobs.set_fold_block(handle, None);
                continue;
            }
            let candidate = FoldCandidate { handle, kind, pos, owner };
            let ledger = ledger
                .get_or_insert_with(|| FoldLedger::gather(self.herds.as_ref().expect("herds present"), &self.mobs));
            if self.try_fold_mob(shared, candidate, limits, ledger) {
                out.folded += 1;
            }
        }
        out
    }

    /// Applies the folding destination rules (own herd, nearest with room, new line, or stay live)
    /// in one act; returns `true` if `candidate` folded.
    fn try_fold_mob(
        &mut self,
        shared: &Shared,
        candidate: FoldCandidate,
        limits: ServerHerdsContent,
        ledger: &mut FoldLedger,
    ) -> bool {
        let own_idx = candidate.owner.map(|id| {
            self.herds
                .as_ref()
                .expect("herds present")
                .row_index(id)
                .expect("live mob references an existing herd line")
        });
        let old_live_after = own_idx.map(|idx| {
            debug_assert!(ledger.live_per_row[idx] > 0, "live mob must be counted in its herd");
            u32::from(ledger.live_per_row[idx] - 1)
        });
        let own_empties = own_idx.is_some_and(|idx| {
            self.herds.as_ref().expect("herds present").rows[idx].folded == 0 && old_live_after == Some(0)
        });

        // 1. Own herd, if within `join_radius_m`; always has room since the line counts it already.
        if let Some(idx) = own_idx {
            let own_place = self.herds.as_ref().expect("herds present").rows[idx].place.to_position();
            if dist_sq_within_m(&candidate.pos, &own_place, limits.join_radius_m).is_some() {
                {
                    let herds = self.herds.as_mut().expect("herds present");
                    herds.rows[idx].folded += 1;
                    herds.reset_unfold(idx);
                    herds.folds.own += 1;
                }
                self.despawn_mob_checked(candidate.handle, old_live_after).expect("folding mob despawns");
                ledger.live_per_row[idx] -= 1;
                return true;
            }
        }

        // An unherded mob needs room in `max_members` before taking either rule 2 or rule 3.
        if candidate.owner.is_none() && ledger.total_members >= limits.max_members {
            self.mobs.set_fold_block(candidate.handle, Some(FoldBlock::NoRoom));
            return false;
        }

        // 2. Nearest herd of the same kind within `join_radius_m` whose folded + live count fits
        //    `max_per_herd`; strict `<` keeps the earlier row on an exact tie.
        if let Some(target_idx) = self.find_nearest_joinable(candidate, own_idx, limits, ledger) {
            // Increment target before despawning so removing an emptied old line cannot shift
            // `target_idx`.
            {
                let herds = self.herds.as_mut().expect("herds present");
                herds.rows[target_idx].folded += 1;
                herds.reset_unfold(target_idx);
                herds.folds.near += 1;
            }
            self.despawn_and_update_ledger(candidate.handle, own_idx, old_live_after, own_empties, ledger);
            return true;
        }

        // 3. A new line of its own if one is free (including a line this very move empties).
        let can_open_line =
            self.herds.as_ref().expect("herds present").rows.len() < limits.max_herds as usize || own_empties;
        if can_open_line {
            let place = HerdPos::from_position(&candidate.pos);
            let home = own_idx.map_or(place, |idx| self.herds.as_ref().expect("herds present").rows[idx].home);
            // Despawn first so an emptied old line frees its row before inserting into a full table.
            self.despawn_and_update_ledger(candidate.handle, own_idx, old_live_after, own_empties, ledger);
            self.open_folded_line(shared, candidate.kind, place, home, ledger);
            return true;
        }

        // 4. Nowhere: stay live, count for want of a line, and retry on the next look.
        self.mobs.set_fold_block(candidate.handle, Some(FoldBlock::NoLine));
        false
    }

    fn find_nearest_joinable(
        &self,
        candidate: FoldCandidate,
        own_idx: Option<usize>,
        limits: ServerHerdsContent,
        ledger: &FoldLedger,
    ) -> Option<usize> {
        let herds = self.herds.as_ref().expect("herds present");
        let mut best: Option<(usize, f64)> = None;
        for (idx, row) in herds.rows.iter().enumerate() {
            if row.kind != candidate.kind || Some(idx) == own_idx {
                continue;
            }
            if u32::from(row.folded) + u32::from(ledger.live_per_row[idx]) >= limits.max_per_herd {
                continue;
            }
            let Some(dist_sq) = dist_sq_within_m(&candidate.pos, &row.place.to_position(), limits.join_radius_m) else {
                continue;
            };
            if best.is_none_or(|(_, best_sq)| dist_sq < best_sq) {
                best = Some((idx, dist_sq));
            }
        }
        best.map(|(idx, _)| idx)
    }

    fn despawn_and_update_ledger(
        &mut self,
        handle: ActorHandle,
        own_idx: Option<usize>,
        old_live_after: Option<u32>,
        own_empties: bool,
        ledger: &mut FoldLedger,
    ) {
        self.despawn_mob_checked(handle, old_live_after).expect("folding mob despawns");
        match own_idx {
            Some(idx) if own_empties => {
                let new_len = self.herds.as_ref().expect("herds present").rows.len();
                ledger.note_removed_row(idx, new_len);
            }
            Some(idx) => ledger.live_per_row[idx] -= 1,
            None => ledger.total_members += 1,
        }
    }

    fn open_folded_line(&mut self, shared: &Shared, kind: u8, place: HerdPos, home: HerdPos, ledger: &mut FoldLedger) {
        let options = &shared.options;
        let kind_herd = options.herd_table.of(kind).expect("folding mob kind has herd");
        let tick_hz = options.content.tick_hz;
        let rest_min = u32::try_from(duration_ticks(kind_herd.rest_min_s, tick_hz)).expect("bounded rest");
        let rest_max =
            u32::try_from(duration_ticks(kind_herd.rest_max_s, tick_hz)).expect("bounded rest").max(rest_min);
        let herds = self.herds.as_mut().expect("herds present");
        let id = herds.take_next_id();
        let mut stream = HerdStream::for_herd(options.secret_seed, id, 0);
        let rest_ticks =
            u32::try_from(stream.range_u64(u64::from(rest_min), u64::from(rest_max))).expect("bounded rest");
        let new_idx = herds.rows.len();
        herds.insert(Herd {
            place,
            home,
            goal: place,
            id,
            trips: 0,
            rest_ticks,
            wait_ticks: 0,
            search: SearchProgress::ZERO,
            quiet_ticks: 0,
            folded: 1,
            kind,
        });
        herds.folds.new_line += 1;
        ledger.live_per_row[new_idx] = 0;
    }
}
