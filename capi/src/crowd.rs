//! The client's own crowd, which a bench or trial sets and ordinary play does not, and which the core scripts itself:
//! humanoids on a jittered grid, or in bands of distance when content frames it so (`world.crowd_bands`), some
//! standing, some walking in circles, some attacking or flinching now and then, every head turned toward the camera.
//! The numbers are the actor spike's, so its runs stay comparable, and the same count, kind and framing always make
//! the same crowd. No client steers an actor: the crowd is the client's own, stood once
//! and scripted in each pump before the table advances (`Actors::pump`), and it is never one of the server's actors,
//! whose rows `Remotes` keeps.

use mork_core::actors::arena::{Arena, Full};
use mork_core::actors::motion::Motion;
use mork_core::actors::position::MorkPosition;
use mork_core::actors::rigs::Rigs;
use mork_core::actors::table::{ActorError, MorkActorHandle, MorkPlacement, Table};
use mork_core::content::{CROWD_WALK_REACH_M, CrowdFraming, MORK_MAX_ACTOR_KINDS};
use mork_core::world::coords::VOXEL_METRES;
use mork_core::world::worldgen::MorkSteppedGround;

#[cfg(test)]
mod tests;

/// Metres between grid neighbours, before jitter.
const SPACING: f32 = 2.6;
/// Metres either way.
const JITTER: f32 = 0.3;
const STANDING_SHARE: f32 = 0.2;
/// Metres a second.
const SPEED: (f32, f32) = (0.2, 1.6);
/// What the crowd's slowest walker goes at, in metres a second: the least that counts as walking.
pub(crate) const SLOWEST_WALK_MPS: f32 = SPEED.0;
/// Metres: the radius of a walker's circle.
const CIRCLE: (f32, f32) = (1.0, 2.2);
// A framed band's ends are left this much short, so that no walker's circle takes it out of its band.
const _: () = assert!(CIRCLE.1 < CROWD_WALK_REACH_M);
/// The turns between one framed actor's bearing and the next, the golden ratio's, so that bearings spread evenly
/// however many there are.
const BEARING_STEP: f32 = 0.618_034;
const ATTACKER_SHARE: f32 = 0.25;
/// Seconds between attacks.
const ATTACK_EVERY: (f32, f32) = (2.2, 4.0);
/// Seconds an attack winds up.
const ATTACK_WINDUP: f32 = 0.4;
const FLINCHER_SHARE: f32 = 0.2;
/// Seconds between flinches.
const FLINCH_EVERY: (f32, f32) = (2.5, 5.0);
/// Seconds the events of one actor are offset by at most, so they do not all fire together.
const PHASE: (f32, f32) = (0.0, 10.0);

const PI: f32 = std::f32::consts::PI;
/// Metres either way of an actor's middle that its feet reach over stepped ground.
const FOOT: f32 = 0.25;

/// A stable stream of uniform numbers in [0, 1), one per actor.
fn uniform(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    let mut x = *state ^ (*state >> 16);
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    // 24 bits, exact in an f32.
    #[allow(clippy::cast_precision_loss)]
    let bits = (x >> 8) as f32;
    bits / 16_777_216.0
}

fn between(state: &mut u32, (low, high): (f32, f32)) -> f32 {
    low + (high - low) * uniform(state)
}

/// `radians` brought into [-pi, pi).
fn wrap_angle(radians: f32) -> f32 {
    radians - 2.0 * PI * ((radians + PI) / (2.0 * PI)).floor()
}

/// Whether an event `every` seconds apart falls in (from, to].
fn fires(every: f32, from: f64, to: f64) -> bool {
    every > 0.0 && (to / f64::from(every)).floor() > (from / f64::from(every)).floor()
}

/// What one actor of the crowd does, drawn once from its index.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Member {
    /// Where it stands from the grid's low corner, in metres.
    at: [f32; 2],
    kind: u32,
    seed: u32,
    heading: f32,
    /// Radians a second; 0 for one that does not turn.
    turn_rate: f32,
    /// Metres a second; 0 for one that stands.
    speed: f32,
    /// Seconds between attacks and between flinches; 0 for never.
    attack_every: f32,
    flinch_every: f32,
    phase: f32,
}

/// What is left to place of a crowd stated by kind: each kind's count not yet drawn.
struct Remaining {
    left: [u32; MORK_MAX_ACTOR_KINDS],
    total: u32,
}

impl Remaining {
    fn new(counts: &[u32]) -> Self {
        let mut left = [0; MORK_MAX_ACTOR_KINDS];
        for (left, count) in left.iter_mut().zip(counts) {
            *left = *count;
        }
        Self { left, total: left.iter().sum() }
    }

    /// The kind of the next actor, drawn from `share` of [0, 1) among those left: every kind comes out as often as
    /// it was counted, in an order the draws make.
    fn draw(&mut self, share: f32) -> u32 {
        // The truncation is the draw: a share of those left, rounded down.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
        let mut ticket = ((share * self.total as f32) as u32).min(self.total.saturating_sub(1));
        for (kind, left) in (0..).zip(&mut self.left) {
            if ticket < *left {
                *left -= 1;
                self.total -= 1;
                return kind;
            }
            ticket -= *left;
        }
        unreachable!("a ticket below the actors left falls in one kind's count")
    }
}

impl Member {
    /// The `index`th of a crowd of `columns` a row, of `kind`, or of one of `kinds` kinds when that is `None`. The
    /// kind is drawn either way, so that a crowd of one kind moves as the mixed one of its count.
    fn drawn(index: u32, columns: u32, kinds: u32, kind: Option<u32>) -> Self {
        Self::of_kind(index, columns, |share| {
            // The truncation is the draw: a share of the kinds, rounded down.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
            let drawn = (share * kinds as f32) as u32;
            kind.unwrap_or(drawn)
        })
    }

    /// The `index`th of a crowd of `columns` a row whose kinds are counted: it moves as the mixed crowd's of that
    /// index, and takes its kind from what `remaining` has left.
    fn counted(index: u32, columns: u32, remaining: &mut Remaining) -> Self {
        Self::of_kind(index, columns, |share| remaining.draw(share))
    }

    /// The `index`th of a crowd of `columns` a row, whose kind `pick` makes of the first share its index draws.
    fn of_kind(index: u32, columns: u32, pick: impl FnOnce(f32) -> u32) -> Self {
        let mut state = 0x9e37_79b9_u32.wrapping_mul(index + 1);
        let kind = pick(uniform(&mut state));
        #[allow(clippy::cast_precision_loss)] // grid indices
        let (column, row) = ((index % columns) as f32, (index / columns) as f32);
        let x = (column + 0.5) * SPACING + between(&mut state, (-JITTER, JITTER));
        let z = (row + 0.5) * SPACING + between(&mut state, (-JITTER, JITTER));
        let heading = between(&mut state, (-PI, PI));
        let phase = between(&mut state, PHASE);
        let (mut speed, mut turn_rate) = (0.0, 0.0);
        if uniform(&mut state) >= STANDING_SHARE {
            speed = between(&mut state, SPEED);
            let radius = between(&mut state, CIRCLE);
            turn_rate = (if uniform(&mut state) < 0.5 { -1.0 } else { 1.0 }) * speed / radius;
        }
        let mut every = |share: f32, range: (f32, f32)| {
            if uniform(&mut state) < share { between(&mut state, range) } else { 0.0 }
        };
        let attack_every = every(ATTACKER_SHARE, ATTACK_EVERY);
        let flinch_every = every(FLINCHER_SHARE, FLINCH_EVERY);
        Self { at: [x, z], kind, seed: state, heading, turn_rate, speed, attack_every, flinch_every, phase }
    }
}

/// Where the `index`th of a crowd of `count` framed by `framing` is to stand, [x, z] in metres from where the crowd
/// is stood: its band's nearest first, and within a band those in front, toward +z, before those behind. Each half
/// is spread evenly over its area. It is the centre of a walker's circle, so the arc in front holds the centres and
/// not all of a walk about them.
fn framed_at(framing: &CrowdFraming, count: u32, index: u32) -> [f32; 2] {
    let mut at = index;
    for band in framing.bands(count) {
        if at >= band.count {
            at -= band.count;
            continue;
        }
        let in_front = band.count * framing.front_percent / 100;
        #[allow(clippy::cast_precision_loss)] // a front arc's degrees
        let (at, of, middle, width) = if at < in_front {
            (at, in_front, 0.0, (framing.front_degrees as f32).to_radians())
        } else {
            (at - in_front, band.count - in_front, PI, PI)
        };
        #[allow(clippy::cast_precision_loss)] // a crowd's counts and metres
        let (share, step, near, far) = (
            (at as f32 + 0.5) / of as f32,
            at as f32 + 0.5,
            band.from_m as f32 + CROWD_WALK_REACH_M,
            band.to_m as f32 - CROWD_WALK_REACH_M,
        );
        let radius = (near * near + (far * far - near * near) * share).sqrt();
        let bearing = middle + width * ((step * BEARING_STEP).fract() - 0.5);
        return [radius * bearing.sin(), radius * bearing.cos()];
    }
    unreachable!("the bands of a crowd hold each of its actors")
}

impl Member {
    /// The member standing about `centre` rather than on the grid: a walker's circle is centred there.
    fn framed(mut self, centre: [f32; 2]) -> Self {
        let radius = if self.speed > 0.0 { self.speed / self.turn_rate } else { 0.0 };
        self.at = [centre[0] - radius * self.heading.cos(), centre[1] + radius * self.heading.sin()];
        self
    }
}

/// An actor of the crowd, in the table.
#[derive(Clone, Copy, Debug, Default)]
struct Placed {
    handle: MorkActorHandle,
    member: Member,
}

/// The crowd's room in the session block, and where its actors are once stood, and what they do. Its room is the
/// client's own crowd (`MorkSessionSpec::actors`), laid with the table (`Actors::lay`), so that standing and
/// scripting it allocate nothing (D-VJ4AJBXXRDPTBKNA).
pub struct Crowd<'a> {
    room: &'a mut [Placed],
    /// How many of the room's actors stand: none until the crowd is stood, which it is once.
    stood: Option<usize>,
    time: f64,
}

impl<'a> Crowd<'a> {
    /// Room in `arena` for a crowd of `count` actors.
    pub fn new(arena: &Arena<'a>, count: u32) -> Result<Self, Full> {
        Ok(Self { room: arena.slice(count as usize, Placed::default())?, stood: None, time: 0.0 })
    }

    /// Stands `count` actors on a grid whose low corner is `corner`, or in `framing`'s bands about it, all of `kind`,
    /// or of mixed kinds when that is `None`, and returns the grid's side, or the bands' width, in metres. A crowd already stood is a `BadState`. An unknown kind is an
    /// `UnknownKind`, more actors than the room holds a `Full` before any is spawned, more than the table has free a
    /// `Full` with every one spawned taken back; a corner that would place one off the world is a `BadArgument`, and
    /// leaves no actor of the crowd in the table.
    pub fn stand(
        &mut self,
        table: &mut Table<'_>,
        rigs: &Rigs<'_>,
        count: u32,
        kind: Option<u32>,
        corner: &MorkPosition,
        framing: Option<&CrowdFraming>,
    ) -> Result<f32, CrowdError> {
        let kinds = u32::try_from(rigs.kinds.len()).map_err(|_| ActorError::BadArgument)?;
        if kind.is_some_and(|kind| kind >= kinds) {
            return Err(ActorError::UnknownKind.into());
        }
        let member = |index, columns| Member::drawn(index, columns, kinds, kind);
        self.stand_members(table, rigs, count, corner, framing, member)
    }

    /// Stands a crowd of `counts[kind]` actors of each kind on a grid whose low corner is `corner`, or in `framing`'s
    /// bands about it, in a placement that is the same for the same counts, and returns the grid's side, or the bands'
    /// width, in metres. A count for a kind the rigs do not
    /// have is an `UnknownKind`; the rest is as `stand`.
    pub fn stand_counts(
        &mut self,
        table: &mut Table<'_>,
        rigs: &Rigs<'_>,
        counts: &[u32],
        corner: &MorkPosition,
        framing: Option<&CrowdFraming>,
    ) -> Result<f32, CrowdError> {
        if counts.iter().skip(rigs.kinds.len()).any(|&count| count > 0) {
            return Err(ActorError::UnknownKind.into());
        }
        let count = counts.iter().try_fold(0_u32, |sum, &count| sum.checked_add(count)).ok_or(ActorError::Full)?;
        let mut remaining = Remaining::new(counts);
        let member = |index, columns| Member::counted(index, columns, &mut remaining);
        self.stand_members(table, rigs, count, corner, framing, member)
    }

    /// Stands `count` actors on a grid whose low corner is `corner`, or in `framing`'s bands about it, each as
    /// `member_of` draws the one of its index and the grid's width in actors, and returns the grid's side, or the
    /// bands' width, in metres.
    fn stand_members(
        &mut self,
        table: &mut Table<'_>,
        rigs: &Rigs<'_>,
        count: u32,
        corner: &MorkPosition,
        framing: Option<&CrowdFraming>,
        mut member_of: impl FnMut(u32, u32) -> Member,
    ) -> Result<f32, CrowdError> {
        if self.stood.is_some() {
            return Err(CrowdError::Stood);
        }
        let wanted = usize::try_from(count).map_err(|_| ActorError::Full)?;
        if wanted > self.room.len() {
            return Err(ActorError::Full.into());
        }
        let columns = count.isqrt() + u32::from(count.isqrt().pow(2) < count);
        #[allow(clippy::cast_precision_loss)] // a grid's side, or a crowd's metres
        let side = framing.map_or(columns as f32 * SPACING, |framing| 2.0 * framing.reach_m() as f32);
        for (done, (index, placed)) in (0..count).zip(&mut *self.room).enumerate() {
            let mut member = member_of(index, columns);
            if let Some(framing) = framing {
                member = member.framed(framed_at(framing, count, index));
            }
            let spawned = corner
                .moved([member.at[0], 0.0, member.at[1]])
                .ok_or(ActorError::BadArgument)
                .and_then(|at| table.spawn(rigs, member.kind, member.seed, at, member.heading));
            match spawned {
                Ok(handle) => *placed = Placed { handle, member },
                Err(error) => {
                    // Nothing else spawns or despawns meanwhile, so the crowd's handles so far are live.
                    for placed in &self.room[..done] {
                        let _ = table.despawn(placed.handle);
                    }
                    return Err(error.into());
                }
            }
        }
        self.room[..wanted].sort_unstable_by_key(|placed| placed.handle.slot);
        self.stood = Some(wanted);
        Ok(side)
    }

    /// Whether no actor stands: before the crowd is stood, or when it was stood of none.
    pub fn is_empty(&self) -> bool {
        self.actors().is_empty()
    }

    /// The actors that stand.
    fn actors(&self) -> &[Placed] {
        &self.room[..self.stood.unwrap_or(0)]
    }

    /// Whether the actor is one of the crowd's: the table also holds the server's, who are not the crowd's to turn.
    pub(crate) fn is_ours(&self, handle: MorkActorHandle) -> bool {
        let actors = self.actors();
        actors
            .binary_search_by_key(&handle.slot, |placed| placed.handle.slot)
            .is_ok_and(|at| actors[at].handle.generation == handle.generation)
    }

    /// Puts the actor at `at`, if it is one of the crowd's and on `ground`, on top of the highest of it under its
    /// feet; any other stays as high as it was (`Table::pump_standing`).
    pub(crate) fn stand_on(&self, ground: &MorkSteppedGround, handle: MorkActorHandle, at: &mut MorkPosition) {
        if !self.is_ours(handle) {
            return;
        }
        let under = [-FOOT, FOOT]
            .into_iter()
            .flat_map(|x| [-FOOT, FOOT].map(|z| [x, z]))
            .filter_map(|[x, z]| at.moved([x, 0.0, z]))
            .filter_map(|foot| ground.top(foot.voxel()[0], foot.voxel()[2]))
            .max();
        let Some(top) = under else { return };
        // The feet stand on the voxel's upper face.
        let feet = MorkPosition::of_voxel_centre([0, top + 1, 0]);
        (at.chunk[1], at.offset[1]) = (feet.chunk[1], feet.offset[1] - VOXEL_METRES / 2.0);
    }

    /// Tells every actor what to do over the next `dt` seconds, from where the last pump placed them.
    pub fn script(&mut self, table: &mut Table<'_>, dt: f32) -> Result<(), ActorError> {
        let now = self.time;
        let next = now + f64::from(dt);
        self.time = next;
        #[allow(clippy::cast_possible_truncation)] // the circles' angle is wrapped in f32
        let turned = next as f32;
        for Placed { handle, member } in self.actors() {
            let heading = wrap_angle(member.heading + member.turn_rate * turned);
            let motion =
                Motion::walking(member.speed, heading, member.attack_every > 0.0).ok_or(ActorError::BadArgument)?;
            table.set_motion(*handle, motion)?;
            let (from, to) = (now + f64::from(member.phase), next + f64::from(member.phase));
            if fires(member.attack_every, from, to) {
                table.start_attack(*handle, ATTACK_WINDUP)?;
            }
            if fires(member.flinch_every, from, to) {
                table.start_flinch(*handle)?;
            }
        }
        // Heads toward the camera, which sits at the origin of the placements. The table clamps and rate-limits
        // the turn as the body allows. Turning a head moves no row, so the rows are read as they are turned.
        for row in 0..table.rows() {
            let (handle, placement) = (table.row_handles()[row], table.placements()[row]);
            if self.is_ours(handle) {
                table.set_head_yaw(handle, glance(&placement))?;
            }
        }
        Ok(())
    }
}

/// Why the crowd could not be stood.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrowdError {
    /// The session's crowd stands already.
    Stood,
    Actor(ActorError),
}

impl From<ActorError> for CrowdError {
    fn from(error: ActorError) -> Self {
        Self::Actor(error)
    }
}

/// How far from its heading an actor's head turns to face the camera.
fn glance(placement: &MorkPlacement) -> f32 {
    let bearing = (-placement.offset[0]).atan2(-placement.offset[2]);
    wrap_angle(bearing - placement.yaw)
}
