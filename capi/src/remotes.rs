//! The players as the client draws them, its own among them: the server's last word on each, and
//! the actor in the table that shows it. The server tells of an actor at tick rate; between its
//! words the actor carries on at the velocity it was last told until the next turn of the floor is due, and
//! through the frame that begins before then, as that word comes no sooner than a frame does; there it stops.
//! What a word corrects is closed on the way, over that time for an actor told in turn, so that a step of the
//! server is never seen as a jump. Its last build is anchored alike: each word says how many ticks ago it took
//! effect, and the table plays it on from there by frame time until the next word. A mob's swing is anchored to
//! the tick it began, which the age gives, and started once: the words that tell it again would only make it jump.
//!
//! The way an actor walks on is asked of the ground the client holds, a part at a time as the carry comes to it
//! (`Carry`): a wall stops it, a step is walked up and past an edge it falls. Ground is built right before a
//! walker, so what was walked ahead of its body is looked at again when a block is put down. One told in the air
//! on foot takes its height from where its word, falling through that ground, has it (`carry_fallen`), or a word
//! told just above the ground would draw it under it until the next. The body itself is where the easing has it,
//! and is held by the ground only on its way down onto it (`come_down`).
//!
//! The player's own actor is told alike, but for two things. Its build plays from its first
//! judgement (`start_own_action`), so the server's word on it is not heard, which would play it
//! again; once the server's `Builds` outcome shows the build did not take effect, the strike is cut
//! short, as the others, who never see it, would have it (`cut_own_action`). Seen from its eyes, it
//! stands each frame where the server last said, as the camera over it does, neither eased nor
//! carried on, but for a step up: the sim lifts a walker up a step at once (D-4DJW22T654YXHX4K),
//! which would jolt the view, so the own actor and the eye with it are drawn lagging below it and
//! rise to it over the content's time (`StepLag`). The others' easing smooths their steps already.
//!
//! Another is not eased where easing would show a move nobody made: one that was put somewhere (`teleported`), and
//! one that missed a turn of the server's and is drawn far from where the word that ends the silence puts it, which
//! would slide it across what it did unheard (`MorkRemoteEasing::snap_m`). Only that word is judged: a move it does
//! not yet show is eased, as after a late word followed at once by the punctual one.
//!
//! A climber's body faces its ladder whichever way it looks. The wire tells that an actor climbs and not which way
//! its ladder faces, so the others' is read from the world held around them (`movement::ladder_seen`), and where it
//! cannot be read their bodies face the look; the player's own is the one the core shows it holding, from its replay
//! of its own steps, so that it turns on a predicted grab before the server's word on it.
//!
//! The others are told by the told set (`told::Told`), not by the frame of a tick: a tick's parts, and the floor's
//! turns between its words, come in any order and a tick apart, so what a frame names is no measure of who is gone.
//! The remote table follows the set (`Remotes::follow`): an actor it holds a word of is drawn, by that word's tick;
//! one the set has let go, departed or expired, is not. Only the player's own actor is the frame's.
//!
//! The entries lie in the session's block (D-VJ4AJBXXRDPTBKNA), one for each slot the server's announcement says its
//! table holds and indexed by it, so that no tick allocates and the footprint counts them.

use mork_core::actors::arena::{Arena, Full};
use mork_core::actors::compose::Action;
use mork_core::actors::motion::Motion;
use mork_core::actors::position::MorkPosition;
use mork_core::actors::rigs::Rigs;
use mork_core::actors::table::{MorkActorHandle, MorkActorLight, Table};
use mork_core::build::BuildKind;
use mork_core::content::{HuntTable, MS_PER_SECOND, MorkHabitus, MorkHabitusTable, MorkRemoteEasing};
use mork_core::movement::facets;
use mork_core::movement::{ActorState, Collider, Ladders, MorkMovementMode, Solids, heading_radians, ladder_seen};
use mork_core::predict::{Crowd, ReplicaTerrain, Terrain};
use mork_core::protocol::{ActorWire, ActorsHeader, Deed, LastDeed};
use mork_core::told::floor_interval;
use mork_core::world::ChunkPos;
use mork_core::world::block::Facing;
use mork_core::world::coords::VOXEL_METRES;
use mork_core::world::light::ActorLight;

use crate::told::ToldActor;

#[cfg(test)]
mod tests;

/// World terrain read by [`Remotes`] for climbing ladders, falling remote actors, and grounded
/// faceted walker placement.
pub trait RemoteTerrain: Solids + Ladders + facets::Ground {
    /// Whether this world uses faceted ground (`MorkWorldgen::is_faceted`).
    fn is_faceted(&self) -> bool {
        false
    }

    /// Drawn faceted ground read exclusively by grounded walker placement; airborne falls and
    /// ladders read [`facets::Ground::chunk`] directly (`ReplicaTerrain`).
    fn drawn_chunk(&self, at: ChunkPos) -> Option<&facets::ChunkGround> {
        facets::Ground::chunk(self, at)
    }
}

/// Exposes only [`RemoteTerrain::drawn_chunk`] as [`facets::Ground`] so grounded walker placement
/// reads drawn ground while falls and ladders stay on `ReplicaTerrain`.
struct DrawnOnly<'a, S: ?Sized>(&'a S);

impl<S: RemoteTerrain + ?Sized> facets::Ground for DrawnOnly<'_, S> {
    fn chunk(&self, at: ChunkPos) -> Option<&facets::ChunkGround> {
        self.0.drawn_chunk(at)
    }
}

impl<C: Crowd> RemoteTerrain for ReplicaTerrain<'_, C> {
    fn is_faceted(&self) -> bool {
        Terrain::is_faceted(self)
    }
}

/// How the drawn actors follow the server's words, from the client's content.
#[derive(Clone, Copy)]
pub struct Easing {
    /// How quickly they close on where the server has them, in a second's fraction.
    blend_per_second: f32,
    /// How long the own actor seen from its eyes takes to rise up a step.
    step_seconds: f32,
    /// How far from its next word a silent actor may be drawn and still be eased there.
    snap_metres: f32,
}

impl Easing {
    pub fn new(easing: MorkRemoteEasing) -> Self {
        let MorkRemoteEasing { blend_per_s, step_ms, snap_m } = easing;
        // Small whole numbers of content, exact in an f32.
        #[allow(clippy::cast_precision_loss)]
        Self {
            blend_per_second: blend_per_s as f32,
            step_seconds: step_ms as f32 / MS_PER_SECOND as f32,
            snap_metres: snap_m as f32,
        }
    }
}

/// How far below where the server has it the player's own actor is drawn, seen from its eyes, while it rises up a
/// step the sim lifted it up at once, and the seconds the rise has left. The lag shrinks as the square of the time
/// left, quick at first and settling at the end, so it falls steadily and is gone when the time is; a step taken
/// before the last is risen adds its own lag and starts the time again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct StepLag {
    metres: f32,
    seconds_left: f32,
}

impl StepLag {
    /// The lag `dt` seconds on.
    fn advance(&mut self, dt: f32) {
        if dt >= self.seconds_left {
            *self = Self::default();
            return;
        }
        let kept = (self.seconds_left - dt) / self.seconds_left;
        self.metres *= kept * kept;
        self.seconds_left -= dt;
    }
}

/// How much farther than its kind's fastest speed carries it an actor may be told to have moved and still be judged
/// to have moved there rather than teleported, in metres: room for the wire's rounding of the positions told, a
/// fraction of a millimetre (`protocol::OFFSET_STEPS_PER_METRE`), not a distance of the game's.
const MOVE_ROUNDING_METRES: f32 = 1e-3;

/// Whether an actor told as `state` is in the air on foot, whose height alone the ground has a say in.
fn airborne(state: &ActorState) -> bool {
    state.mode == MorkMovementMode::Walk && !state.grounded
}

/// Carries `remote.fallen` on by `dt` seconds from the velocity last told, falling as the server's ticks of `tick`
/// seconds take it, through the world `terrain` holds as the core moves a step, for no longer than `limit` seconds from
/// the word.
fn carry_fallen<S: Solids + Ladders>(
    remote: &mut Remote,
    habitus: &MorkHabitus,
    dt: f32,
    [limit, tick]: [f32; 2],
    terrain: &S,
) {
    let step = dt.min(limit - remote.fallen_seconds).max(0.0);
    // The speed half way through the step, half a tick's gravity on: what the ticks add up to, however it is cut.
    let since = remote.fallen_seconds + f32::midpoint(step, tick);
    remote.fallen_seconds += step;
    let [x, y, z] = remote.told.velocity;
    let y = (y - habitus.gravity * since).max(-habitus.terminal_speed);
    let [x, y, z] = [x, y, z].map(|speed| speed * step);
    let from = remote.fallen;
    let collider = Collider::of(habitus, from.chunk, terrain);
    let mut offset = from.offset;
    collider.slide(&mut offset, 0, x);
    collider.slide(&mut offset, 2, z);
    collider.fall(&mut offset, y);
    let to = MorkPosition { chunk: from.chunk, offset: collider.carried(offset) };
    remote.fallen = to.moved([0.0; 3]).unwrap_or(from);
}

/// Carries `remote.fallen` on by `dt` seconds through faceted ground `terrain` using exact
/// `facets::Cells` X, Z, Y sweeps. Never falls back to cube collision: cold chunks return `None`
/// from `facets::Ground::chunk` and count as solid so falling remotes stop cleanly above unheld
/// ground instead of sinking through it.
fn carry_fallen_faceted<S: RemoteTerrain>(
    cells: &mut facets::Cells,
    remote: &mut Remote,
    habitus: &MorkHabitus,
    dt: f32,
    [limit, tick]: [f32; 2],
    terrain: &S,
) {
    let step = dt.min(limit - remote.fallen_seconds).max(0.0);
    if step == 0.0 {
        return;
    }
    let since = remote.fallen_seconds + f32::midpoint(step, tick);
    remote.fallen_seconds += step;
    let from = remote.fallen;
    if !from.is_valid() {
        return;
    }
    let [x, y, z] = remote.told.velocity;
    let y = (y - habitus.gravity * since).max(-habitus.terminal_speed);
    let delta_m = [x, y, z].map(|speed| speed * step);
    #[allow(clippy::cast_possible_truncation, reason = "small frame displacement clamped well within i32")]
    let units = |metres: f32| (f64::from(metres) * f64::from(facets::METRE)).round().clamp(-1e9, 1e9) as i32;
    let [dx, dy, dz] = delta_m.map(units);
    let mut feet = facets::feet_of(&from);
    let mut body = facets::BodyBox::new(habitus.radius, habitus.height).at(feet);
    let bounds = facets::Aabb {
        low: [
            body.low[0].saturating_add(dx.min(0)),
            body.low[1].saturating_add(dy.min(0)),
            body.low[2].saturating_add(dz.min(0)),
        ],
        high: [
            body.high[0].saturating_add(dx.max(0)),
            body.high[1].saturating_add(dy.max(0)),
            body.high[2].saturating_add(dz.max(0)),
        ],
    };
    let origin = ChunkPos::new(from.chunk[0], from.chunk[1], from.chunk[2]);
    if cells.gather(terrain, origin, &bounds).is_err() {
        return;
    }
    if dx != 0 {
        let s = cells.sweep(&body, facets::Axis::X, dx);
        feet[0] += s.moved;
        body = body.moved(facets::Axis::X, s.moved);
    }
    if dz != 0 {
        let s = cells.sweep(&body, facets::Axis::Z, dz);
        feet[2] += s.moved;
        body = body.moved(facets::Axis::Z, s.moved);
    }
    if dy != 0 {
        let s = cells.sweep(&body, facets::Axis::Y, dy);
        feet[1] += s.moved;
    }
    remote.fallen = facets::position_of(from.chunk, feet);
}

/// Steepest walkable slope tangent from `Limit::walk()` (`tan²(50°) = 93_080 / 65_536`).
const WALK_SLOPE_TAN: f32 = 1.191_758_5;
/// Vertical slack added to `horiz * WALK_SLOPE_TAN` when anchoring slope probes to `told.position.y`.
const TOLD_ANCHOR_SLACK_M: f32 = 0.15;
/// Maximum vertical offset from `told.position.y` that a continuous-slope probe may chase.
const MAX_TOLD_ANCHOR_M: f32 = 2.0;
/// Vertical slack added to `step_xz * WALK_SLOPE_TAN` when checking frame-to-frame slope continuity.
const STEP_CONTINUITY_SLACK_M: f32 = 0.15;
/// Maximum rate (m/s) at which rendered box height tracks or relaxes (`7.0 cm/frame` at 60 fps,
/// exceeding 50-degree slopes at 3.5 m/s so continuous slopes track with zero lag).
const MAX_GROUND_SPEED: f32 = 4.2;
/// Decay rate (1/s) pulling `ground_correction` back toward zero when no walkable slope supports
/// the actor (doorstep, cliff rim, low roof, cold chunk).
const GROUND_CORR_DECAY_PER_S: f32 = 4.0;
/// Exponential time constant (seconds) for easing the centre-of-body slope lowering in and out
/// on landing, takeoff, and slope transitions.
const SLOPE_DROP_TAU: f32 = 0.10;
/// Maximum rate (m/s) at which `slope_drop` changes (`4.0 cm/frame` at 60 fps); combined with
/// `MAX_GROUND_SPEED` (`7.0 cm/frame`), every grounded 60 Hz frame moves at most `11.0 cm < 12 cm`.
const MAX_DROP_SPEED: f32 = 2.4;
/// Slack (in movement units, ~3.1 cm) allowed above the single-plane drop estimate for slight
/// tetrahedron curvature on a continuous slope, still far below any voxel ledge or pit.
const CONTINUOUS_DROP_SLACK_U: i32 = facets::METRE / 32;

/// Maximum centre-of-body lowering under a walkable faceted slope: `√2 × radius × tan(50°)`.
fn max_centre_drop_units(radius: i32) -> i32 {
    let tan_walk = (93_080.0_f64 / 65_536.0).sqrt();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "bounded non-negative drop <= 1 m")]
    let cap = (f64::from(radius) * std::f64::consts::SQRT_2 * tan_walk).floor() as i32;
    cap.max(0)
}

/// Drop from the uphill corner of a square footprint of half-width `radius` to its centre on a
/// single plane with depth gradient `[gx, gy, gz]` (`gy < 0`).
fn plane_drop_units([gx, gy, gz]: [i32; 3], radius: i32) -> i32 {
    if gy >= 0 {
        return 0;
    }
    let num = (i64::from(gx).abs() + i64::from(gz).abs()) * i64::from(radius);
    let den = i64::from(gy).abs();
    i32::try_from((num + den - 1) / den).unwrap_or(i32::MAX)
}

/// Eases `current` toward `target` over `dt` with exponential time constant `SLOPE_DROP_TAU`,
/// capped at `MAX_DROP_SPEED * dt`.
fn ease_slope_drop(current: f32, target: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        return current;
    }
    let alpha = 1.0 - (-dt / SLOPE_DROP_TAU).exp();
    let step = ((target - current) * alpha).clamp(-MAX_DROP_SPEED * dt, MAX_DROP_SPEED * dt);
    (current + step).max(0.0)
}

/// Continuous walkable natural slope support under a grounded walker: the box's uphill support
/// position (same X/Z as the walker) and how far to lower the rendered row so its middle rests on
/// the natural slanted facet below (`0.0` on flat ground, roofs, ledges, or pit rims).
struct FacetSupport {
    support: MorkPosition,
    target_drop: f32,
}

/// Probes drawn faceted ground (`DrawnOnly(terrain)`) for continuous walkable natural slope
/// support under `probe`'s X/Z near `probe.y`, anchored to `told_pos` and bounded by `max_step`
/// from `prev_box` (when `Some`). Reuses one `Cells::gather` for both the box support and the thin
/// centre sweep. Returns `None` on cubes (doorsteps, roofs), cuts (dug pits, ledges), steep
/// slopes, unheld chunks, ceilings that cannot fit the body, or height discontinuities. Allocates
/// nothing.
fn probe_faceted_walker<S: RemoteTerrain>(
    cells: &mut facets::Cells,
    habitus: &MorkHabitus,
    terrain: &S,
    probe: MorkPosition,
    told_pos: MorkPosition,
    max_told_delta: f32,
    prev_box_and_step: Option<(MorkPosition, f32)>,
) -> Option<FacetSupport> {
    if !probe.is_valid() {
        return None;
    }
    let limit = facets::Limit::walk();
    let feet = facets::feet_of(&probe);
    let body = facets::BodyBox::new(habitus.radius, habitus.height);
    let max_drop_u = max_centre_drop_units(body.radius);
    #[allow(clippy::cast_possible_truncation, reason = "bounded search window <= 2 voxels")]
    let search_u = prev_box_and_step.map_or(facets::VOXEL, |(_, max_step)| {
        ((f64::from(max_step) * f64::from(facets::METRE)).ceil() as i32).clamp(facets::VOXEL / 2, 2 * facets::VOXEL)
    });
    let bounds = facets::Aabb {
        low: [
            feet[0] - body.radius,
            feet[1].saturating_sub(search_u).saturating_sub(max_drop_u),
            feet[2] - body.radius,
        ],
        high: [
            feet[0] + body.radius,
            feet[1].saturating_add(search_u).saturating_add(body.height),
            feet[2] + body.radius,
        ],
    };
    let origin = ChunkPos::new(probe.chunk[0], probe.chunk[1], probe.chunk[2]);
    let drawn = DrawnOnly(terrain);
    if cells.gather(&drawn, origin, &bounds).is_err() {
        return None;
    }

    let slab_at = |y: i32| facets::Aabb {
        low: [feet[0] - body.radius, y, feet[2] - body.radius],
        high: [feet[0] + body.radius, y + 1, feet[2] + body.radius],
    };

    let (support_y, box_face) = if cells.overlaps(&slab_at(feet[1])) {
        // Rising slope: find the lowest open footprint slab above `feet[1]` within `search_u`,
        // never jumping past a ceiling onto a roof, then sweep down onto the slope surface.
        const STEPS: [i32; 6] = [
            facets::VOXEL / 8,
            facets::VOXEL / 4,
            facets::VOXEL / 2,
            facets::VOXEL,
            facets::VOXEL + facets::VOXEL / 2,
            2 * facets::VOXEL,
        ];
        let mut found = None;
        for step_y in STEPS {
            let step = step_y.min(search_u);
            let y_air = feet[1] + step;
            let slab = slab_at(y_air);
            if !cells.overlaps(&slab) {
                let down = cells.sweep(&slab, facets::Axis::Y, -step);
                if let Some(face) = down.met {
                    found = Some((y_air + down.moved, face));
                }
                break;
            }
            if step >= search_u {
                break;
            }
        }
        found?
    } else {
        let down = cells.sweep(&slab_at(feet[1]), facets::Axis::Y, -search_u);
        (feet[1] + down.moved, down.met?)
    };

    // Only walkable natural facets carry continuous slope placement; cubes (doorsteps, roofs),
    // cuts (dug pits, ledges), steep slopes, and unheld chunks wait for the server's word.
    let facets::Face::Facet(box_g) = box_face else {
        return None;
    };
    if !limit.holds(box_g) {
        return None;
    }

    let support = facets::position_of(probe.chunk, [feet[0], support_y, feet[2]]);
    if told_pos.to(&support)[1].abs() > max_told_delta {
        return None;
    }
    if let Some((prev_box, max_step)) = prev_box_and_step
        && prev_box.to(&support)[1].abs() > max_step
    {
        return None;
    }
    if cells.overlaps(&body.at([feet[0], support_y, feet[2]])) {
        return None;
    }

    let target_drop = centre_slope_drop(cells, feet, support_y, box_g, body.radius, max_drop_u);
    Some(FacetSupport { support, target_drop })
}

/// Thin sweep under the body's centre on the already-gathered cells, lowering the rendered row
/// only when both footprint support and centre contact are walkable inclined natural facets on
/// the same continuous stretch of ground.
fn centre_slope_drop(
    cells: &facets::Cells,
    feet: [i32; 3],
    support_y: i32,
    box_g: [i32; 3],
    radius: i32,
    max_drop_u: i32,
) -> f32 {
    if box_g[0] == 0 && box_g[2] == 0 {
        return 0.0;
    }
    let limit = facets::Limit::walk();
    let centre_slab =
        facets::Aabb { low: [feet[0] - 1, support_y, feet[2] - 1], high: [feet[0] + 1, support_y + 1, feet[2] + 1] };
    let mid = cells.sweep(&centre_slab, facets::Axis::Y, -max_drop_u);
    let drop_u = match mid.met {
        Some(facets::Face::Facet(mid_g)) if limit.holds(mid_g) && (mid_g[0] != 0 || mid_g[2] != 0) => {
            let drop_u = -mid.moved;
            let expected = plane_drop_units(box_g, radius)
                .max(plane_drop_units(mid_g, radius))
                .saturating_add(CONTINUOUS_DROP_SLACK_U);
            if drop_u <= expected { drop_u.min(max_drop_u) } else { 0 }
        }
        _ => 0,
    };
    #[allow(clippy::cast_precision_loss, reason = "drop <= 0.6 m, exact to sub-micrometre in f32")]
    let target_drop = drop_u as f32 / facets::METRE as f32;
    target_drop
}

/// Decays a remote's `ground_correction` smoothly toward zero without leaping, keeping the
/// rendered box height within `MAX_GROUND_SPEED * dt` of `prev_box`.
fn decay_ground_correction(remote: &mut Remote, prev_box: MorkPosition, shown: MorkPosition, dt: f32) {
    let decay = 1.0 - (-GROUND_CORR_DECAY_PER_S * dt).exp();
    let desired_box = shown.moved([0.0, remote.ground_correction * (1.0 - decay), 0.0]).unwrap_or(shown);
    let box_step = prev_box.to(&desired_box)[1].clamp(-MAX_GROUND_SPEED * dt, MAX_GROUND_SPEED * dt);
    let new_box = prev_box.moved([0.0, box_step, 0.0]).unwrap_or(desired_box);
    remote.ground_correction = shown.to(&new_box)[1];
}

/// Updates `remote`'s separate eased faceted height correction and centre-of-body slope lowering
/// without altering the carried body-box position `next`.
#[allow(clippy::too_many_arguments)]
fn update_faceted_walker<S: RemoteTerrain>(
    cells: &mut Option<Box<facets::Cells>>,
    remote: &mut Remote,
    habitus: &MorkHabitus,
    terrain: &S,
    here: MorkPosition,
    next: MorkPosition,
    ahead: [f32; 3],
    dt: f32,
) {
    let shown = next.moved(ahead).unwrap_or(next);
    let prev_box = here.moved([0.0, remote.ground_correction, 0.0]).unwrap_or(here);
    let told_delta = remote.told.position.to(&shown);
    let max_told_delta =
        (told_delta[0].hypot(told_delta[2]) * WALK_SLOPE_TAN + TOLD_ANCHOR_SLACK_M).min(MAX_TOLD_ANCHOR_M);
    let step_delta = here.to(&shown);
    let max_step =
        (step_delta[0].hypot(step_delta[2]) * WALK_SLOPE_TAN + STEP_CONTINUITY_SLACK_M).min(2.0 * VOXEL_METRES);
    let anchored_y = remote.told.position.to(&prev_box)[1].clamp(-max_told_delta, max_told_delta);
    let probe_y = remote.told.position.moved([0.0, anchored_y, 0.0]).unwrap_or(prev_box);
    let probe = at_height(shown, probe_y, 0.0);
    let cells = cells.get_or_insert_with(|| Box::new(facets::Cells::new(facets::Limit::walk())));
    if let Some(found) = probe_faceted_walker(
        cells,
        habitus,
        terrain,
        probe,
        remote.told.position,
        max_told_delta,
        Some((prev_box, max_step)),
    ) {
        let box_step = prev_box.to(&found.support)[1].clamp(-MAX_GROUND_SPEED * dt, MAX_GROUND_SPEED * dt);
        let new_box = prev_box.moved([0.0, box_step, 0.0]).unwrap_or(found.support);
        remote.ground_correction = shown.to(&new_box)[1];
        remote.slope_drop = ease_slope_drop(remote.slope_drop, found.target_drop, dt);
    } else {
        decay_ground_correction(remote, prev_box, shown, dt);
        remote.slope_drop = ease_slope_drop(remote.slope_drop, 0.0, dt);
    }
}

/// `body`, at `above` metres over the height of `of`: its place across is kept to the bit.
fn at_height(body: MorkPosition, of: MorkPosition, above: f32) -> MorkPosition {
    let Some(MorkPosition { chunk: [_, chunk, _], offset: [_, offset, _] }) = of.moved([0.0, above, 0.0]) else {
        return body;
    };
    MorkPosition { chunk: [body.chunk[0], chunk, body.chunk[2]], offset: [body.offset[0], offset, body.offset[2]] }
}

/// `next`, for a body of `habitus` on its way down from `here` to `goal`, no lower than a ledge or slope it has yet to
/// leave lets it come where the table's pump has it, `ahead` on: it closes its gap on a straight line, which leads into
/// them. Ground its goal is over as well, or that it is in already, does not hold it: its actor has passed that.
fn come_down<S: Solids + Ladders>(
    habitus: &MorkHabitus,
    terrain: &S,
    [here, next, goal]: [MorkPosition; 3],
    ahead: [f32; 3],
) -> MorkPosition {
    let drop = here.to(&next)[1] + ahead[1];
    if drop >= 0.0 {
        return next;
    }
    let Some(shown) = next.moved(ahead) else { return next };
    let collider = Collider::of(habitus, here.chunk, terrain);
    let across = |to: MorkPosition| {
        let [x, _, z] = here.to(&to);
        [here.offset[0] + x, here.offset[1], here.offset[2] + z]
    };
    // A drop that reaches no other layer of voxels asks the ground nothing, so a walker on the flat costs nothing.
    let mut held = across(shown);
    if !collider.fall(&mut held, drop) || collider.overlaps(across(shown)) {
        return next;
    }
    let mut free = across(goal);
    let under = here.to(&goal)[1] < held[1] - here.offset[1] - VOXEL_METRES;
    if under && collider.fall(&mut free, drop) && free[1] >= held[1] - MOVE_ROUNDING_METRES {
        return next;
    }
    at_height(next, here, held[1] - here.offset[1] - ahead[1])
}

/// The parts of equal time a word's carry is taken through the ground in: the ticks of a floor interval at the tick rate
/// the game ships, so that the way is the server's own steps and cuts no corner into a ledge it leaves.
const STRIDES: usize = 15;

/// One part more than the carry's time has: a frame that begins before its end is carried whole.
const PARTS: usize = STRIDES + 1;

/// What is left, after a floor interval, of the gap a word opens to an actor told in turn: a correction is spread
/// over the time to the next word rather than made at once.
const LEFT_AFTER_A_TURN: f32 = 0.05;

/// How far into a part the carry comes before the part is walked: what the frames' times are out by in adding up, so
/// that one that ends on a part's end asks for no more than it.
const PART_ROUNDING: f32 = 1e-3;

/// The moments of a tick at which entries ask for the part of their way the carry comes to next, each by its slot: the
/// words come on ticks, and the walkers would otherwise all ask in the frame that brings them.
const ASKING_MOMENTS: u16 = 8;

/// The way a word carries its actor until the next turn of the floor is due: metres from where it was told at the end
/// of each part of that time. A part is walked through the ground only once the carry comes to it, or the body does
/// that is ahead of its word, as most words are replaced by the next long before their way's end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Carry {
    ends: [[f32; 3]; PARTS],
    /// Whether the way is walked through the ground, and so takes a step up all at once.
    stepped: bool,
    /// How many of `ends` are filled in, from the first.
    walked: usize,
    /// Where the last of them leaves the walk, in the told chunk, its rise and whether it stands.
    offset: [f32; 3],
    rise: f32,
    grounded: bool,
}

impl Carry {
    /// At the velocity told, for `seconds`, where no ground is held to say otherwise.
    fn straight(state: &ActorState, seconds: f32) -> Self {
        #[allow(clippy::cast_precision_loss)] // a handful of parts
        let at = |part: usize| state.velocity.map(|speed| speed * seconds * (part + 1) as f32 / STRIDES as f32);
        Self { ends: std::array::from_fn(at), walked: PARTS, ..Self::default() }
    }

    /// The way of an actor of `habitus` through `terrain` at the velocity told, none of it walked yet. One that is not
    /// walking on the ground across it, or told in the ground, is carried straight, and the ground is not asked for
    /// it again.
    fn through<S: Solids + Ladders>(habitus: &MorkHabitus, state: &ActorState, seconds: f32, terrain: &S) -> Self {
        let offset = state.position.offset;
        let [x, _, z] = state.velocity;
        let walking = state.mode == MorkMovementMode::Walk && state.grounded && (x != 0.0 || z != 0.0);
        if !walking || Collider::of(habitus, state.position.chunk, terrain).overlaps(offset) {
            return Self::straight(state, seconds);
        }
        let (rise, grounded) = (state.velocity[1], state.grounded);
        Self { offset, rise, grounded, stepped: true, ..Self::default() }
    }

    /// Whether the ground lets the box move straight from `from` to `to` without stopping at a solid voxel (or a
    /// ladder's top on the way down): rising goes before moving across so a body mid-ease up a step clears it, and
    /// falling goes after so one leaving a ledge clears the edge.
    fn clear_slide<S: Solids + Ladders>(collider: &Collider<'_, S>, from: [f32; 3], to: [f32; 3]) -> bool {
        let [dx, dy, dz] = [0, 1, 2].map(|axis| to[axis] - from[axis]);
        let mut at = from;
        if dy > 0.0 && collider.fall(&mut at, dy) {
            return false;
        }
        if !collider.clear_across(at, dx, dz) {
            return false;
        }
        at[0] += dx;
        at[2] += dz;
        !(dy < 0.0 && collider.fall(&mut at, dy))
    }

    /// Drops the parts from the first that ends inside the ground as it is now and has not been passed by a body at
    /// `body`, metres from where the actor was told, with its carry at `part` and `left` of its horizontal gap left
    /// after a carry's time, to be walked again from the one before.
    ///
    /// A filled part is passed when the ground lets the body travel from `body` along the rest of its eased way to a
    /// later clear part without stopping: ground put behind the body draws it nowhere, while a block between where it
    /// is drawn and where it is going stops it, however far off its line it is drawn.
    fn go_back<S: Solids + Ladders>(
        &mut self,
        (terrain, habitus): (&S, &MorkHabitus),
        state: &ActorState,
        seconds: f32,
        body: [f32; 3],
        part: f32,
        left: f32,
    ) {
        if !self.stepped || self.walked == 0 {
            return;
        }
        let collider = Collider::of(habitus, state.position.chunk, terrain);
        let from = state.position.offset;
        let place = |end: [f32; 3]| [0, 1, 2].map(|axis| from[axis] + end[axis]);
        let at_body = place(body);
        let goal = self.at(part);
        let gap = [body[0] - goal[0], 0.0, body[2] - goal[2]];
        let eased = |k: usize| {
            #[allow(clippy::cast_precision_loss)] // a handful of parts
            let ahead = ((k + 1) as f32 / STRIDES as f32 - part).max(0.0);
            let share = left.powf(ahead);
            let end = self.ends[k];
            place([end[0] + gap[0] * share, end[1], end[2] + gap[2] * share])
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
        let start = ((part.max(0.0) * STRIDES as f32 + PART_ROUNDING).floor() as usize).min(self.walked);
        let mut cur = at_body;
        let mut hit = None;
        for k in start..self.walked {
            let next = eased(k);
            if !Self::clear_slide(&collider, cur, next) || (k + 1 < self.walked && collider.overlaps(next)) {
                hit = Some(k);
                break;
            }
            cur = next;
        }
        let last = place(self.ends[self.walked - 1]);
        if hit.is_none() && (!Self::clear_slide(&collider, cur, last) || collider.overlaps(last)) {
            hit = Some(self.walked - 1);
        }
        let Some(hit) = hit else { return };
        let mut first = None;
        for i in (0..self.walked).rev() {
            let end = place(self.ends[i]);
            if collider.overlaps(end) {
                first = Some(i);
            } else if i < hit && Self::clear_slide(&collider, at_body, end) {
                break;
            }
        }
        let Some(first) = first else { return };
        self.walked = first;
        let end = self.end();
        self.offset = place(end);
        (self.rise, self.grounded) = match self.walked.checked_sub(1) {
            None => (state.velocity[1], state.grounded),
            Some(last) => {
                let before = last.checked_sub(1).map_or(0.0, |before| self.ends[before][1]);
                #[allow(clippy::cast_precision_loss)] // a handful of parts
                let rise = ((end[1] - before) * STRIDES as f32 / seconds).min(0.0);
                (rise, rise == 0.0)
            }
        };
    }

    /// Walks the next parts of the way of `state` while `wanted` and there are any, as the ground is now and as the
    /// core walks it: a wall stops it, a step is walked up, and past an edge it falls. With no ground held it goes on
    /// straight.
    fn walk<S: Solids + Ladders>(
        &mut self,
        ground: Option<(&S, &MorkHabitus)>,
        state: &ActorState,
        seconds: f32,
        wanted: impl Fn(&Self) -> bool,
    ) {
        #[allow(clippy::cast_precision_loss)] // a handful of parts
        let dt = seconds / STRIDES as f32;
        let [x, _, z] = state.velocity;
        let from = state.position.offset;
        while self.walked < PARTS && wanted(self) {
            if let Some((terrain, habitus)) = ground {
                let collider = Collider::of(habitus, state.position.chunk, terrain);
                let step = self.grounded.then_some(habitus.step_height);
                collider.walk(&mut self.offset, 0, x * dt, step);
                collider.walk(&mut self.offset, 2, z * dt, step);
                self.rise = (self.rise - habitus.gravity * dt).max(-habitus.terminal_speed);
                let stopped = collider.fall(&mut self.offset, self.rise * dt);
                self.grounded = stopped && self.rise <= 0.0;
                if stopped {
                    self.rise = 0.0;
                }
            } else {
                self.offset = std::array::from_fn(|axis| self.offset[axis] + state.velocity[axis] * dt);
            }
            self.ends[self.walked] = std::array::from_fn(|axis| self.offset[axis] - from[axis]);
            self.walked += 1;
        }
    }

    /// Walks as far as the carry is `part` of its time on.
    fn walk_to<S: Solids + Ladders>(
        &mut self,
        ground: Option<(&S, &MorkHabitus)>,
        state: &ActorState,
        seconds: f32,
        part: f32,
    ) {
        #[allow(clippy::cast_precision_loss)] // a handful of parts
        let parts = (part.max(0.0) * STRIDES as f32).min(PARTS as f32) - PART_ROUNDING;
        #[allow(clippy::cast_precision_loss)] // a handful of parts
        self.walk(ground, state, seconds, |carry| (carry.walked as f32) < parts);
    }

    /// Where the walk has come to, in metres from where the actor was told.
    fn end(&self) -> [f32; 3] {
        self.walked.checked_sub(1).map_or([0.0; 3], |last| self.ends[last])
    }

    /// Metres from where the actor was told, `part` of the carry's time on, one being its end, or where the walk has
    /// come to, if not so far. A step up is taken at the end of its part, so that the way never leads above the ground
    /// on either side of it.
    fn at(&self, part: f32) -> [f32; 3] {
        let Some(last) = self.walked.checked_sub(1) else { return [0.0; 3] };
        #[allow(clippy::cast_precision_loss)] // a handful of parts
        let parts = (part.max(0.0) * STRIDES as f32).min(self.walked as f32);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // from 0 to `PARTS`
        let done = (parts.floor() as usize).min(last);
        #[allow(clippy::cast_precision_loss)] // a handful of parts
        let within = parts - done as f32;
        let from = if done == 0 { [0.0; 3] } else { self.ends[done - 1] };
        let to = self.ends[done];
        let mut at = [0, 1, 2].map(|axis| from[axis] + (to[axis] - from[axis]) * within);
        if self.stepped && to[1] > from[1] && within < 1.0 {
            at[1] = from[1];
        }
        at
    }

    /// Where the body of an actor told as `state`, now at `here`, is put: at `next`, but on an axis the ground cut its
    /// way short along, no farther than the way's end or where it is already. A body ahead of its word closes on the
    /// way while following it, and would otherwise be taken on past the end of one that stops at a wall. `ahead` is how
    /// far the table's pump takes it on after this. The way is walked here as far as the body goes.
    fn held<S: Solids + Ladders>(
        &mut self,
        ground: Option<(&S, &MorkHabitus)>,
        state: &ActorState,
        seconds: f32,
        [here, next]: [MorkPosition; 2],
        ahead: [f32; 3],
    ) -> MorkPosition {
        let (now, at) = (state.position.to(&here), state.position.to(&next));
        let short = |carry: &Self| {
            let end = carry.end();
            // By more than the frames' adding up is out, or a body on its way's end would ask for the next part.
            [0, 2].iter().any(|&axis| {
                let velocity = state.velocity[axis];
                (at[axis] + ahead[axis] - end[axis]) * velocity > MOVE_ROUNDING_METRES * velocity.abs()
            })
        };
        self.walk(ground, state, seconds, short);
        #[allow(clippy::cast_precision_loss)] // a handful of parts
        let seconds = seconds * self.walked as f32 / STRIDES as f32;
        let end = self.end();
        let mut by = [0.0; 3];
        for axis in [0, 2] {
            let (velocity, end, now) = (state.velocity[axis], end[axis], now[axis]);
            if end.abs() + MOVE_ROUNDING_METRES < (velocity * seconds).abs() {
                let bound = if velocity > 0.0 { end.max(now) } else { end.min(now) } - ahead[axis];
                by[axis] = if velocity > 0.0 { bound.min(at[axis]) } else { bound.max(at[axis]) } - at[axis];
            }
        }
        next.moved(by).unwrap_or(next)
    }
}

/// Where easing takes the body of an actor last told as `state`, `age` seconds ago, along the way its word carries it
/// for `seconds`. `None` past the world's numbers.
fn goal(state: &ActorState, carry: &Carry, age: f32, seconds: f32) -> Option<MorkPosition> {
    state.position.moved(carry.at(age / seconds))
}

fn metres_between(from: &MorkPosition, to: &MorkPosition) -> f32 {
    let [x, y, z] = from.to(to);
    x.hypot(y).hypot(z)
}

/// Whether an actor of `habitus`, told at `from` and `seconds` later at `to`, was put there rather than moved: it is
/// farther across than its kind moves, or higher up from the ground than `steps` of its step, one for each tick it
/// had to climb in (the own actor's words come each tick, so it is given one). The own actor's step lag ends on
/// it, and any other actor is drawn there at once, so that the two are told by one rule. How far it moves is its kind's
/// fastest (`highest_speed`), whatever its mode: a flier that lands coasts at its flight's speed until the air slows
/// it. The fastest counts the climb speeds too, which only loosens the test: a teleport it lets through is eased, and
/// none exists yet. The wire carries no mark of a teleport: the words tell where an actor is, not how it came there.
fn teleported(
    habitus: &MorkHabitus,
    from: &ActorState,
    to: &ActorState,
    seconds: f32,
    steps: u64,
    faceted: bool,
) -> bool {
    let [x, rise, z] = from.position.to(&to.position);
    let across =
        if faceted { habitus.highest_speed().max(habitus.terminal_speed / 2.0) } else { habitus.highest_speed() };
    let moved = x.hypot(z) <= across * seconds + MOVE_ROUNDING_METRES;
    let step_rise =
        if faceted && habitus.step_height >= VOXEL_METRES { 2.0 * VOXEL_METRES } else { habitus.step_height };
    #[allow(clippy::cast_precision_loss)]
    let climbable = step_rise * steps as f32;
    !moved || (from.grounded && to.grounded && rise > climbable)
}

#[derive(Clone, Copy)]
struct Remote {
    id: u16,
    incarnation: u8,
    kind: u8,
    handle: MorkActorHandle,
    told: ActorState,
    /// The server tick `told` is of.
    told_tick: u64,
    /// Seconds since `told`.
    age: f32,
    /// The way `told` carries it on.
    carry: Carry,
    /// Where `carry` had it at `age`, kept for the next frame, which closes the gap to there.
    carried: MorkPosition,
    /// Whether its words come in turns: farther apart than half a floor interval.
    in_turn: bool,
    /// Where `told` has been carried to through the ground, for one told in the air on foot.
    fallen: MorkPosition,
    /// Seconds of `told` that `fallen` has been carried.
    fallen_seconds: f32,
    /// The round of `follow` that last found it in the told set.
    followed: u64,
    /// Whether it is the player's own.
    own: bool,
    /// How far below `told` it is drawn from its eyes, if it is the player's own.
    step: StepLag,
    /// Where the player's own is shown once the core predicts it (`Remotes::show_own`); `told` until then. The step
    /// lag and the body's motion follow this pose, not the server's word, which comes after the climb was shown.
    shown: Option<ActorState>,
    /// The server tick the last swing it was told of began, `None` before its first.
    swung: Option<u64>,
    /// Whether it chases, as last told.
    chasing: bool,
    /// The ladder its body faces while it climbs: the player's own, the one it is shown holding; another's, the one
    /// read around it when it was last told. `None` faces the body the way it looks.
    ladder: Option<Facing>,
    /// Separate eased vertical correction (metres) from carried body-box height to continuous
    /// drawn faceted slope support, kept apart from the carried position so non-slope drops and
    /// rises wait for the server's word without snapping.
    ground_correction: f32,
    /// Rendered lowering (metres, >= 0) from the body box's uphill slope support down to the
    /// natural walkable slope plane under the figure's middle, eased in and out over ~0.1 s.
    slope_drop: f32,
}

/// Whose word `Remotes::tell` hears.
#[derive(Clone, Copy)]
#[allow(clippy::large_enum_variant)] // one at a time, on the stack
enum Word {
    /// The player's own: its build is not heard, its step lag follows the move, and its ladder is the one shown.
    Own,
    /// Another's, `age` seconds old, climbing `ladder` as read around it, and carried on as `carry` says.
    Other { age: f32, ladder: Option<Facing>, carry: Carry },
}

impl Remote {
    /// Whether `wire` tells of the actor this entry shows, not of another that was given its id.
    const fn is_the_actor_of(&self, wire: &ActorWire) -> bool {
        self.incarnation == wire.incarnation && self.kind == wire.kind
    }

    /// What the table is told of its motion: the pose the player's own is shown at, or the last word's, its body
    /// turned to its ladder. The own is shown ahead of the server's word, so a grab it predicts climbs at once.
    fn motion(&self) -> Motion {
        let state = self.shown.unwrap_or(self.told);
        Motion { chasing: self.chasing, ..Motion::from_state(&ActorState { ladder: self.ladder, ..state }) }
    }

    /// Hears the own actor, of `habitus`, move from `from` to `to` `seconds` after it was there, which the step lag
    /// follows: a step up it walked, on the ground at both ends, no higher than its step and no farther across than
    /// it moves, lags by the rise, for `step_seconds`; a move it could not have made, farther across or higher up
    /// from the ground at once, is a teleport (`teleported`), and ends the lag; any other, a walk, a jump, a flight
    /// or a fall, leaves it as it is, so the view moves with the actor.
    fn hear_step(
        &mut self,
        habitus: &MorkHabitus,
        from: &ActorState,
        to: &ActorState,
        seconds: f32,
        step_seconds: f32,
        faceted: bool,
    ) {
        let rise = from.position.to(&to.position)[1];
        let grounded = from.grounded && to.grounded;
        if teleported(habitus, from, to, seconds, 1, faceted) {
            self.step = StepLag::default();
        } else if grounded && rise > 0.0 {
            self.step = StepLag { metres: self.step.metres + rise, seconds_left: step_seconds };
        }
    }
}

pub struct Remotes<'a> {
    /// The entry of each slot of the server's table, by slot: the actor drawn for it.
    entries: &'a mut [Option<Remote>],
    /// The most actors drawn at once: the table's rows past the crowd's, so that the server's actors never take the
    /// crowd's.
    allowance: usize,
    /// One past the highest slot an entry was made for in the session: the walks over the entries stop there.
    reach: usize,
    /// How many times `follow` ran, which marks the entries the told set still names.
    round: u64,
    easing: Easing,
    /// How each kind walks and flies, which tells a step up from a teleport.
    habitus: MorkHabitusTable,
    /// How each kind hunts, which tells how long a bashing kind's swing winds up.
    hunt: HuntTable,
    /// Seconds a tick of the server takes, which a deed's age is told in.
    tick_seconds: f64,
    /// The floor interval of the server (`told::floor_interval`): how many ticks it issues between one turn of a
    /// member of the floor and the next.
    floor_ticks: u64,
    /// Actors of the frame being read that are yet to arrive.
    expecting: u8,
    /// Header of the frame being read (`tick` dates remote actors' build actions).
    heard: ActorsHeader,
    /// Sequence number of the own build currently swinging while awaiting its server outcome.
    own_build: Option<u32>,
    /// Whether this session's world uses faceted ground (`MorkWorldgen::is_faceted`).
    faceted: bool,
    /// Pre-allocated scratch for faceted `carry_fallen` sweeps; allocated once when `faceted` is enabled.
    cells: Option<Box<facets::Cells>>,
    /// The replica's `placed_epoch` when last told, and whether it has moved since the last `advance`.
    placed_epoch: u64,
    placed: bool,
}

impl<'a> Remotes<'a> {
    /// The entries for a server whose table holds `slots`, laid in `arena`, drawing at most `allowance` of its actors
    /// at once, of the kinds `habitus` and `hunt` tell, from a server ticking at `tick_hz`.
    pub fn new(
        arena: &Arena<'a>,
        slots: usize,
        allowance: usize,
        easing: Easing,
        habitus: &MorkHabitusTable,
        hunt: &HuntTable,
        tick_hz: u32,
    ) -> Result<Self, Full> {
        Ok(Self {
            entries: arena.slice(slots, None)?,
            allowance,
            reach: 0,
            round: 0,
            easing,
            habitus: *habitus,
            hunt: *hunt,
            tick_seconds: 1.0 / f64::from(tick_hz),
            floor_ticks: u64::from(floor_interval(tick_hz)),
            expecting: 0,
            heard: ActorsHeader::default(),
            own_build: None,
            faceted: false,
            cells: None,
            placed_epoch: 0,
            placed: false,
        })
    }

    /// Configures faceted-ground handling for this session and pre-allocates `facets::Cells` once
    /// when `faceted` is true so `follow` and `advance` never allocate.
    pub fn set_faceted(&mut self, faceted: bool) {
        self.faceted = faceted;
        if faceted && self.cells.is_none() {
            self.cells = Some(Box::new(facets::Cells::new(facets::Limit::walk())));
        }
    }

    /// The entries made, by slot.
    fn made(&self) -> impl Iterator<Item = &Remote> {
        self.entries[..self.reach].iter().flatten()
    }

    fn made_mut(&mut self) -> impl Iterator<Item = &mut Remote> {
        self.entries[..self.reach].iter_mut().flatten()
    }

    /// The entry of the player's own actor.
    fn own_remote(&mut self) -> Option<&mut Remote> {
        self.made_mut().find(|remote| remote.own)
    }

    /// A frame of `count` actors begins, saying `header` of the client's inputs; they follow one by one.
    pub fn begin_frame(&mut self, header: ActorsHeader, count: u8) {
        self.expecting = count;
        self.heard = header;
    }

    /// Whether the frame under way has an actor yet to come: one past its count is ignored (`on_actor`).
    pub const fn awaits_actor(&self) -> bool {
        self.expecting > 0
    }

    /// One actor of the frame, the player's own being `own`: of the frame, the player's own alone is heard, its state
    /// returned, and it is drawn as the others. The others are the told set's (`follow`).
    pub fn on_actor(
        &mut self,
        rigs: &Rigs<'_>,
        table: &mut Table<'_>,
        wire: &ActorWire,
        own: u16,
    ) -> Option<ActorState> {
        if self.expecting == 0 {
            return None;
        }
        self.expecting -= 1;
        if wire.id != own {
            return None;
        }
        self.tell(rigs, table, wire, self.heard.tick, Word::Own);
        Some(wire.state)
    }

    /// Draws the others as the told set `told` says, as of its `newest` tick: each actor in it, by the word of its
    /// tick; none that is not, which the server's silence or its departure has let go. The player's own is the frame's,
    /// and stays. An actor's word that is no newer than the one it is drawn by changes nothing. A climber's ladder is
    /// read from `terrain` as its word is heard, where a world is held, a falling actor's word is carried through it by
    /// the word's age, and a falling body put somewhere at once is put at the height that has it.
    pub fn follow<S: RemoteTerrain>(
        &mut self,
        rigs: &Rigs<'_>,
        table: &mut Table<'_>,
        told: &[ToldActor],
        newest: u64,
        own: u16,
        terrain: Option<&S>,
    ) {
        if let Some(terrain) = terrain
            && terrain.is_faceted()
        {
            self.set_faceted(true);
        }
        self.round += 1;
        let tick_seconds = self.tick_seconds;
        let (seconds, tick_length) = (self.carry_seconds(), self.tick_length());
        let faceted = self.faceted;
        for actor in told.iter().filter(|actor| actor.wire.id != own) {
            let wire = &actor.wire;
            let tick = newest - actor.silent;
            // Borrowed, as every told actor's is looked at every frame and an entry holds its whole way.
            let held = self.entries.get(usize::from(wire.id)).and_then(Option::as_ref);
            let is_new = held.is_none_or(|held| !held.is_the_actor_of(wire));
            let newer = is_new || held.is_some_and(|held| tick > held.told_tick);
            if newer {
                // Ticks silent, a few dozen at most.
                #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
                let age = (actor.silent as f64 * tick_seconds) as f32;
                let habitus = self.habitus.of(wire.kind).copied();
                let seen = terrain.zip(habitus.as_ref());
                let ladder = seen.and_then(|(terrain, habitus)| {
                    if faceted {
                        facets::ladder_seen(habitus, &wire.state, terrain)
                    } else {
                        ladder_seen(habitus, &wire.state, terrain)
                    }
                });
                // On facets, only airborne actors are held against the slope; walking actors carry straight between
                // words rather than stepping through cube `Solids`.
                let cube_seen = (!faceted).then_some(seen).flatten();
                let mut carry = cube_seen.map_or_else(
                    || Carry::straight(&wire.state, seconds),
                    |(terrain, habitus)| Carry::through(habitus, &wire.state, seconds, terrain),
                );
                // As far as the word is old, which is where it puts an actor at once.
                carry.walk_to(cube_seen, &wire.state, seconds, age.min(seconds) / seconds);
                let put = self.tell(rigs, table, wire, tick, Word::Other { age, ladder, carry });
                let mut fallen = None;
                if let Some((terrain, habitus)) = seen
                    && airborne(&wire.state)
                    && let Some(Some(remote)) = self.entries.get_mut(usize::from(wire.id))
                {
                    if faceted {
                        let cells =
                            self.cells.get_or_insert_with(|| Box::new(facets::Cells::new(facets::Limit::walk())));
                        carry_fallen_faceted(cells, remote, habitus, age, [seconds, tick_length], terrain);
                    } else {
                        carry_fallen(remote, habitus, age, [seconds, tick_length], terrain);
                    }
                    fallen = Some(remote.fallen);
                }
                if let Some((handle, mut goal)) = put {
                    if let Some(fallen) = fallen {
                        goal = at_height(goal, fallen, 0.0);
                    }
                    // The handle is the table's own, and the position comes of the wire's finite numbers.
                    let _ = table.place(handle, goal);
                }
                if (is_new || put.is_some())
                    && let Some(Some(remote)) = self.entries.get_mut(usize::from(wire.id))
                {
                    remote.ground_correction = 0.0;
                    remote.slope_drop = 0.0;
                    if faceted
                        && fallen.is_none()
                        && wire.state.mode == MorkMovementMode::Walk
                        && wire.state.grounded
                        && let Some((terrain, habitus)) = seen
                    {
                        let anchor = put.map_or(wire.state.position, |(_, goal)| goal);
                        let cells =
                            self.cells.get_or_insert_with(|| Box::new(facets::Cells::new(facets::Limit::walk())));
                        if let Some(found) = probe_faceted_walker(
                            cells,
                            habitus,
                            terrain,
                            anchor,
                            wire.state.position,
                            TOLD_ANCHOR_SLACK_M,
                            None,
                        ) {
                            remote.slope_drop = found.target_drop;
                        }
                    }
                    let _ = table.set_render_y_offset(remote.handle, -remote.slope_drop);
                }
            }
            if let Some(Some(remote)) = self.entries.get_mut(usize::from(wire.id)) {
                remote.followed = self.round;
            }
        }
        let round = self.round;
        for slot in &mut self.entries[..self.reach] {
            if let Some(remote) = slot.as_ref().filter(|remote| remote.followed != round && !remote.own) {
                let _ = table.despawn(remote.handle);
                *slot = None;
            }
        }
    }

    /// The actor of slot `id` is let go, its word having come past the horizon of the one held: whatever is drawn of
    /// it is of an actor that left, even where its incarnation has come round to the same.
    pub fn retire(&mut self, table: &mut Table<'_>, id: u16) {
        if let Some(slot) = self.entries.get_mut(usize::from(id))
            && let Some(remote) = slot.filter(|remote| !remote.own)
        {
            let _ = table.despawn(remote.handle);
            *slot = None;
        }
    }

    /// The player's own actor is shown at `pose`, which `seconds` have passed since the last shown: the core's
    /// prediction of where the server has it by the tick it is stamped for, or the server's word where it
    /// cannot. The step lag follows it (`Remote::hear_step`), so that a climb is lagged once, as it is shown, and its
    /// body turns to the ladder it holds.
    pub fn show_own(&mut self, table: &mut Table<'_>, pose: &ActorState, seconds: f32) {
        let step_seconds = self.easing.step_seconds;
        let faceted = self.faceted;
        let Some(remote) = self.entries[..self.reach].iter_mut().flatten().find(|remote| remote.own) else { return };
        let Some(habitus) = self.habitus.of(remote.kind) else { return };
        let placed = remote.shown.is_none();
        let from = remote.shown.unwrap_or(remote.told);
        remote.hear_step(habitus, &from, pose, seconds, step_seconds, faceted);
        remote.shown = Some(*pose);
        remote.ladder = pose.ladder;
        // The handle is the table's own and the numbers are finite: the wire and the step made them.
        let _ = table.set_motion(remote.handle, remote.motion());
        if placed {
            // The first pose shown since it was put somewhere: it stands there as it faces, not turning to it.
            let _ = table.face_at_once(remote.handle);
        }
    }

    /// The player's own actor in the table, once the server has told of it and it has room there.
    pub fn own(&self) -> Option<MorkActorHandle> {
        self.made().find(|remote| remote.own).map(|remote| remote.handle)
    }

    /// The body drawn for the actor of slot `id`, as a scripted client tells one from another.
    #[cfg(any(test, feature = "test-inputs"))]
    pub fn body_of(&self, id: u16) -> Option<MorkActorHandle> {
        self.entries.get(usize::from(id)).copied().flatten().map(|remote| remote.handle)
    }

    /// Metres the player's own actor is drawn below where the server has it, seen from its eyes, as it rises up a
    /// step: the eye is lowered by as much. The lag the next `advance` places it by.
    pub fn own_step_lag(&self) -> f32 {
        self.made().find(|remote| remote.own).map_or(0.0, |remote| remote.step.metres)
    }

    /// The player's own actor plays a build of `kind` from its start, as judged for the input of
    /// sequence number `seq`.
    pub fn start_own_action(&mut self, table: &mut Table<'_>, kind: BuildKind, seq: u32) {
        if let Some(handle) = self.own() {
            // The handle is the table's own, and the start is a finite time.
            let _ = table.set_action(handle, Some(Action::playing(kind, 0.0)));
            self.own_build = Some(seq);
        }
    }

    /// The server said the build of `seq` landed: if it is the strike currently playing, let it play on.
    pub fn keep_own_action(&mut self, seq: u32) {
        if self.own_build == Some(seq) {
            self.own_build = None;
        }
    }

    /// The server said builds in `first..=last` did not take effect: if the own strike currently playing
    /// belongs to one of them, cut it short so it fades out.
    pub fn cut_own_action(&mut self, table: &mut Table<'_>, first: u32, last: u32) {
        if self.own_build.is_some_and(|seq| seq >= first && seq <= last) {
            self.own_build = None;
            if let Some(handle) = self.own() {
                // The handle is the table's own.
                let _ = table.cut_action(handle);
            }
        }
    }

    /// The server put the player's own actor somewhere or faced it, so that what the player was doing is of a place it
    /// has left: its build that plays from the click, waiting to be told whether it took effect, is dropped and
    /// its strike cut short, a step it was rising is let go, and its body faces as it is put, not turning from a ladder
    /// it held.
    pub fn reset_own(&mut self, table: &mut Table<'_>) {
        let striking = self.own_build.take().is_some();
        if let Some(remote) = self.own_remote() {
            remote.step = StepLag::default();
            remote.shown = None;
            remote.ladder = None;
            // The handle is the table's own, and the numbers are the wire's.
            let _ = table.set_motion(remote.handle, remote.motion());
            let _ = table.face_at_once(remote.handle);
            if striking {
                // The handle is the table's own.
                let _ = table.cut_action(remote.handle);
            }
        }
    }

    /// The entry of the actor `wire` tells of, made if it has none. `None` for one that is left
    /// undrawn: of a kind the client does not have, past the allowance, or with no room in the table.
    fn entry_for(&mut self, rigs: &Rigs<'_>, table: &mut Table<'_>, wire: &ActorWire, tick: u64) -> Option<usize> {
        let at = usize::from(wire.id);
        let held = *self.entries.get(at)?;
        if held.is_some_and(|held| held.is_the_actor_of(wire)) {
            return Some(at);
        }
        if let Some(held) = held {
            // The slot was let go and given to another, which words lost or reordered may have hidden.
            let _ = table.despawn(held.handle);
            self.entries[at] = None;
        }
        if self.entries[..self.reach].iter().flatten().count() >= self.allowance {
            return None;
        }
        let heading = heading_radians(wire.state.yaw);
        let handle = table.spawn(rigs, u32::from(wire.kind), u32::from(wire.id), wire.state.position, heading).ok()?;
        let (id, incarnation, kind) = (wire.id, wire.incarnation, wire.kind);
        let (told, step, shown, chasing, ladder) = (wire.state, StepLag::default(), None, wire.chasing, None);
        self.entries[at] = Some(Remote {
            id,
            incarnation,
            kind,
            handle,
            told,
            told_tick: tick,
            age: 0.0,
            carry: Carry::default(),
            carried: wire.state.position,
            in_turn: false,
            fallen: wire.state.position,
            fallen_seconds: 0.0,
            followed: 0,
            own: false,
            step,
            shown,
            swung: None,
            chasing,
            ladder,
            ground_correction: 0.0,
            slope_drop: 0.0,
        });
        self.reach = self.reach.max(at + 1);
        Some(at)
    }

    /// What `wire` tells of its actor, as of `tick`, in the `word` of whose it is. Returns the body of another's
    /// actor and where the word puts it at once, if it does, for the caller to put there.
    fn tell(
        &mut self,
        rigs: &Rigs<'_>,
        table: &mut Table<'_>,
        wire: &ActorWire,
        tick: u64,
        word: Word,
    ) -> Option<(MorkActorHandle, MorkPosition)> {
        let at = self.entry_for(rigs, table, wire, tick)?;
        let (tick_seconds, step_seconds) = (self.tick_seconds, self.easing.step_seconds);
        let carry_seconds = self.carry_seconds();
        let remote = self.entries[at].as_mut().expect("`entry_for` made the entry");
        // Server ticks between this actor's own last word and this one, not the age of either's arrival: an actor
        // that is told rarely (every dozens of ticks, by the sender's refresh) moves the whole while.
        let elapsed = tick.saturating_sub(remote.told_tick);
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let seconds = (elapsed as f64 * tick_seconds) as f32;
        let from = remote.told;
        let own = matches!(word, Word::Own);
        let (age, carry) = match word {
            Word::Own => (0.0, Carry::straight(&wire.state, carry_seconds)),
            Word::Other { age, ladder, carry } => {
                remote.ladder = ladder;
                (age, carry)
            }
        };
        let mut put = None;
        let faceted = self.faceted;
        // A word older than its carry stands at its end.
        let carried_for = age.min(carry_seconds);
        let goal = goal(&wire.state, &carry, carried_for, carry_seconds).unwrap_or(wire.state.position);
        match (self.habitus.of(wire.kind), own) {
            // The climb was shown as the core predicted it, which the step lag follows (`show_own`).
            (Some(_), true) if remote.shown.is_some() => {}
            (Some(habitus), true) => remote.hear_step(habitus, &from, &wire.state, seconds, step_seconds, faceted),
            (Some(habitus), false) => {
                remote.step = StepLag::default();
                // A turn of the floor's missed leaves two intervals between the words on either side of it. Words
                // carry the number of their period, and the server numbers a period it skips: punctual turns lie that
                // much farther apart, which passes for a missed one only when a whole interval is skipped. An actor
                // just moved to the floor may have its first turn sooner, and missing that one is not told apart.
                // Only the word that ends the gap is judged: after a late word, the punctual one is eased.
                let missed = elapsed >= 2 * self.floor_ticks;
                let far = missed
                    && table
                        .position_of(remote.handle)
                        .is_ok_and(|drawn| metres_between(&drawn, &goal) > self.easing.snap_metres);
                if far || teleported(habitus, &from, &wire.state, seconds, elapsed.max(1), faceted) {
                    put = Some((remote.handle, goal));
                }
            }
            (None, _) => remote.step = StepLag::default(),
        }
        remote.told = wire.state;
        remote.told_tick = tick;
        remote.own = own;
        remote.chasing = wire.chasing;
        remote.age = carried_for;
        remote.carry = carry;
        remote.carried = goal;
        remote.in_turn = elapsed * 2 > self.floor_ticks;
        remote.fallen = wire.state.position;
        remote.fallen_seconds = 0.0;
        // The handle is the table's own and the numbers are finite: the wire decoded them.
        let _ = table.set_motion(remote.handle, remote.motion());
        if own {
            return put;
        }
        // A build whose age saturated is long past, and plays nothing; the word's own age is on it.
        let action = wire.last_deed.and_then(|last: LastDeed| {
            let Deed::Build(kind) = last.deed else { return None };
            Some(Action::playing(kind, f64::from(last.ticks()?) * tick_seconds + f64::from(age)))
        });
        let _ = table.set_action(remote.handle, action);
        // A swing is played once, from as far in as its age puts it; one whose age saturated is long past.
        if let Some(last @ LastDeed { deed: Deed::Bash, .. }) = wire.last_deed
            && let Some(ticks) = last.ticks()
            && let Some(bash) = self.hunt.bash(wire.kind)
        {
            let began = tick.saturating_sub(u64::from(ticks));
            if remote.swung != Some(began) {
                remote.swung = Some(began);
                let elapsed = f64::from(ticks) * tick_seconds + f64::from(age);
                // The handle is the table's own, and the content's wind-up and the age are finite.
                let _ = table.play_attack(remote.handle, bash.windup_s, elapsed);
            }
        }
        let _ = table.set_wielded(remote.handle, wire.wielded);
        put
    }

    /// Each actor drawn is drawn by the light its body stands in, as `light_of` gives it for an actor's id and
    /// incarnation, and by the slotless default while none is found.
    pub fn light(&self, table: &mut Table<'_>, light_of: impl Fn(u16, u8) -> Option<ActorLight>) {
        for remote in self.made() {
            let light =
                light_of(remote.id, remote.incarnation).map_or(MorkActorLight::slotless(), MorkActorLight::from);
            // The handle is the table's own, and a light found is within the levels.
            let _ = table.set_light(remote.handle, light);
        }
    }

    /// Blocks have been put down as often as `epoch` says. When that has moved, what has been walked ahead of the bodies
    /// is looked at again in the next frame. A block that goes leaves at most two ticks of the way out of date.
    pub fn placed_at(&mut self, epoch: u64) {
        self.placed |= std::mem::replace(&mut self.placed_epoch, epoch) != epoch;
    }

    /// How long a silent actor is carried on at its last velocity: until its next turn of the floor is due. Past that
    /// its word is lost, or the server or the actor gone, and walking on would only walk it away from where it is.
    fn carry_seconds(&self) -> f32 {
        #[allow(clippy::cast_precision_loss)] // a floor interval is a few dozen ticks
        let ticks = self.floor_ticks as f32;
        ticks * self.tick_length()
    }

    /// Seconds a tick of the server takes.
    fn tick_length(&self) -> f32 {
        #[allow(clippy::cast_possible_truncation)] // a fraction of a second
        let seconds = self.tick_seconds as f32;
        seconds
    }

    /// Eases every actor toward where its last word puts it now, along the way it carries it, over `dt` seconds; the
    /// player's own, when it is seen `from_its_eyes`, goes where the server last said, lagging below it by its step
    /// lag, as the eye does over it this frame, and the lag then falls by `dt`. Where the world `terrain` is held, the
    /// height of another falling closes on where its word has it through that world, as that moves this frame.
    ///
    /// Another's body moves as its carry does, and closes what is left of its gap on the way: an actor told in turn
    /// over the time to its next word, one told more often as quickly as the content says.
    pub fn advance<S: RemoteTerrain>(
        &mut self,
        table: &mut Table<'_>,
        dt: f32,
        from_its_eyes: bool,
        terrain: Option<&S>,
    ) {
        if let Some(terrain) = terrain
            && terrain.is_faceted()
        {
            self.set_faceted(true);
        }
        let placed = std::mem::take(&mut self.placed);
        let ease = 1.0 - (-self.easing.blend_per_second * dt).exp();
        let carry_seconds = self.carry_seconds();
        let tick = self.tick_length();
        let turn = 1.0 - LEFT_AFTER_A_TURN.powf(dt / carry_seconds);
        let fast_left = (-self.easing.blend_per_second * carry_seconds).exp();
        let faceted = self.faceted;
        for remote in self.entries[..self.reach].iter_mut().flatten() {
            // A frame that begins before the carry's end is carried whole, by a part of the way at most; a beginning
            // short of the end by what the frames' times are out by in adding up is at it.
            #[allow(clippy::cast_precision_loss)] // a handful of parts
            let (out_by, longest) = (PART_ROUNDING / STRIDES as f32, PARTS as f32 / STRIDES as f32);
            let was_age = remote.age;
            if remote.age < carry_seconds * (1.0 - out_by) {
                remote.age = (remote.age + dt).min(carry_seconds * longest);
            }
            if remote.own && from_its_eyes {
                advance_own_first_person(table, remote, dt);
                continue;
            }
            remote.step.advance(dt);
            // What is shown is the pose at the horizon already: it is not carried on by its velocity.
            let shown = remote.shown.map(|shown| shown.position);
            let ground = terrain.zip(self.habitus.of(remote.kind));
            let cube_ground = (!faceted).then_some(ground).flatten();
            // Up to a tick before the carry comes there: none the body needs is missing.
            let early = (f32::from(remote.id % ASKING_MOMENTS) + 0.5) / f32::from(ASKING_MOMENTS) * tick;
            // None is asked early past the carry's end, which only a frame across it goes beyond.
            let asked = (remote.age + early).min(carry_seconds.max(remote.age));
            if placed
                && let Some(ground) = cube_ground
                && let Ok(body) = table.position_of(remote.handle)
            {
                let left = if remote.in_turn && !remote.own { LEFT_AFTER_A_TURN } else { fast_left };
                remote.carry.go_back(
                    ground,
                    &remote.told,
                    carry_seconds,
                    remote.told.position.to(&body),
                    was_age / carry_seconds,
                    left,
                );
            }
            remote.carry.walk_to(cube_ground, &remote.told, carry_seconds, asked / carry_seconds);
            let Some(goal) = shown.or_else(|| goal(&remote.told, &remote.carry, remote.age, carry_seconds)) else {
                continue;
            };
            let was = std::mem::replace(&mut remote.carried, goal);
            let Ok(here) = table.position_of(remote.handle) else { continue };
            // What is closed is the gap from where the carry had the body a frame ago; its move since is followed whole.
            let from = (!remote.own && shown.is_none()).then_some(was);
            let [x, y, z] = here.to(&from.unwrap_or(goal));
            let across = if remote.in_turn && !remote.own && !airborne(&remote.told) { turn } else { ease };
            let mut by = [x * across, y * if y > 0.0 { across } else { ease }, z * across];
            if let Some(from) = from {
                let [x, y, z] = from.to(&goal);
                // A walker's climb is eased, as its goal takes a step all at once; a fall is followed.
                let y = if remote.told.mode == MorkMovementMode::Walk { y.min(0.0) } else { y };
                // The table's pump carries the body on by its velocity after this, so it is put that far short.
                let [vx, vy, vz] = remote.told.velocity.map(|speed| speed * dt);
                by = [by[0] + x - vx, by[1] + y - vy, by[2] + z - vz];
            }
            // A gap past the world's numbers cannot be eased: the actor goes there. A teleport was placed when heard.
            let mut next = here.moved(by).unwrap_or(goal);
            let ahead = remote.told.velocity.map(|speed| speed * dt);
            if from.is_some() {
                next = remote.carry.held(cube_ground, &remote.told, carry_seconds, [here, next], ahead);
            }
            let mut next = match ground {
                Some((terrain, habitus)) if !remote.own && airborne(&remote.told) => advance_airborne_remote(
                    &mut self.cells,
                    remote,
                    habitus,
                    terrain,
                    faceted,
                    [here, next],
                    [dt, ease, carry_seconds, tick],
                ),
                _ => next,
            };
            if from.is_some()
                && remote.told.mode == MorkMovementMode::Walk
                && let Some((terrain, habitus)) = cube_ground
            {
                next = come_down(habitus, terrain, [here, next, goal], ahead);
            }
            let _ = table.place(remote.handle, next);
            if faceted {
                update_faceted_render_offset(
                    &mut self.cells,
                    remote,
                    ground,
                    from.is_some(),
                    [here, next, goal],
                    ahead,
                    dt,
                );
                let _ = table.set_render_y_offset(remote.handle, remote.ground_correction - remote.slope_drop);
            }
        }
    }
}

/// Places the own actor from its first-person eyes with any slope render offset cleared.
fn advance_own_first_person(table: &mut Table<'_>, remote: &mut Remote, dt: f32) {
    // A lag that would take it out of the world's numbers, which a few steps' never does, is not drawn.
    let pose = remote.shown.unwrap_or(remote.told).position;
    let lagging = pose.moved([0.0, -remote.step.metres, 0.0]);
    let _ = table.place(remote.handle, lagging.unwrap_or(pose));
    remote.ground_correction = 0.0;
    remote.slope_drop = 0.0;
    let _ = table.set_render_y_offset(remote.handle, 0.0);
    remote.step.advance(dt);
}

/// Carries an airborne remote's fall against authoritative ground (`ReplicaTerrain`) and eases
/// any prior faceted height correction and slope drop out without jumping.
fn advance_airborne_remote<S: RemoteTerrain>(
    cells: &mut Option<Box<facets::Cells>>,
    remote: &mut Remote,
    habitus: &MorkHabitus,
    terrain: &S,
    faceted: bool,
    [here, next]: [MorkPosition; 2],
    [dt, ease, carry_seconds, tick]: [f32; 4],
) -> MorkPosition {
    let (before, gap) = (remote.fallen, remote.fallen.to(&here)[1]);
    let gap_visual = gap + remote.ground_correction;
    if faceted {
        let cells = cells.get_or_insert_with(|| Box::new(facets::Cells::new(facets::Limit::walk())));
        carry_fallen_faceted(cells, remote, habitus, dt, [carry_seconds, tick], terrain);
    } else {
        carry_fallen(remote, habitus, dt, [carry_seconds, tick], terrain);
    }
    let fell_y = before.to(&remote.fallen)[1];
    let mut over = gap * (1.0 - ease);
    if gap < 0.0 {
        // Under `fallen` it never goes down, or what is left of the gap takes it through the floor.
        over = over.max((gap - fell_y).min(0.0));
    }
    if faceted {
        let mut over_visual = gap_visual * (1.0 - ease);
        if gap_visual < 0.0 {
            over_visual = over_visual.max((gap_visual - fell_y).min(0.0));
        }
        remote.ground_correction = over_visual - over;
        remote.slope_drop = ease_slope_drop(remote.slope_drop, 0.0, dt);
    }
    // The table's pump carries the body on by its velocity after this, so it is put that far short.
    at_height(next, remote.fallen, over - remote.told.velocity[1] * dt)
}

/// Updates `remote`'s separate faceted height correction and slope-lowering render offset for one
/// frame, sparing airborne remotes (already updated in the falling branch) and keeping carried
/// body boxes unchanged.
fn update_faceted_render_offset<S: RemoteTerrain>(
    cells: &mut Option<Box<facets::Cells>>,
    remote: &mut Remote,
    ground: Option<(&S, &MorkHabitus)>,
    walking_carry: bool,
    [here, next, goal]: [MorkPosition; 3],
    ahead: [f32; 3],
    dt: f32,
) {
    if walking_carry
        && remote.told.mode == MorkMovementMode::Walk
        && remote.told.grounded
        && let Some((terrain, habitus)) = ground
    {
        update_faceted_walker(cells, remote, habitus, terrain, here, next, ahead, dt);
    } else if remote.own {
        remote.ground_correction = 0.0;
        let own_state = remote.shown.unwrap_or(remote.told);
        let target_drop = if own_state.mode == MorkMovementMode::Walk
            && own_state.grounded
            && let Some((terrain, habitus)) = ground
        {
            let cells = cells.get_or_insert_with(|| Box::new(facets::Cells::new(facets::Limit::walk())));
            probe_faceted_walker(cells, habitus, terrain, goal, goal, TOLD_ANCHOR_SLACK_M, None)
                .map_or(0.0, |found| found.target_drop)
        } else {
            0.0
        };
        remote.slope_drop = ease_slope_drop(remote.slope_drop, target_drop, dt);
    } else if !airborne(&remote.told) && (remote.ground_correction != 0.0 || remote.slope_drop != 0.0) {
        let shown = next.moved(ahead).unwrap_or(next);
        let prev_box = here.moved([0.0, remote.ground_correction, 0.0]).unwrap_or(here);
        decay_ground_correction(remote, prev_box, shown, dt);
        remote.slope_drop = ease_slope_drop(remote.slope_drop, 0.0, dt);
    }
}
