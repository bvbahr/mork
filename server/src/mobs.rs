//! The server's mobs: plain data in fixed tables keyed by actor slot, sized from `capacity.actors`
//! (D-JVZKFAZKHJMQBQBJ, D-PSG42SGCEEZ762OS). Mobs share `ActorTable` and `movement::step` with
//! players; this module holds their kind parameters, brain state, per-tick light cache, verdict
//! table and perception scratch.

use mork_core::actors::position::MorkPosition;
use mork_core::content::KindSight;
use mork_core::movement::MoveInput;
use mork_core::world::cone::Beam;
use mork_core::world::light::ActorBox;
use mork_core::world::perception::{BodyLight, Verdict};
use mork_core::world::{ChunkPos, VoxelPos};

/// Arrival tolerance in metres when walking to a lost target's last seen position.
pub(crate) const LAST_SEEN_ARRIVAL_M: f32 = 0.25;

/// A mob's currently tracked target and when it was last seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Target {
    pub(crate) id: u16,
    pub(crate) incarnation: u8,
    pub(crate) last_seen: MorkPosition,
    pub(crate) ticks_unseen: u64,
}

/// What a mob carries beyond its `Actor` entry: its resolved sight parameters, its give-up
/// duration in ticks, and its hunt brain state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mob {
    pub(crate) sight: KindSight,
    pub(crate) give_up_ticks: u64,
    pub(crate) target: Option<Target>,
}

impl Mob {
    #[cfg_attr(not(test), allow(dead_code))] // used by Sim::spawn_mob in commit 5b
    pub(crate) fn new(sight: KindSight, give_up_s: f32, tick_hz: u32) -> Self {
        Self { sight, give_up_ticks: give_up_ticks(give_up_s, tick_hz), target: None }
    }
}

/// Converts a kind's `give_up_s` to ticks at `tick_hz`, at least one tick.
#[cfg_attr(not(test), allow(dead_code))] // used by Mob::new in commit 5b
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
pub(crate) fn give_up_ticks(give_up_s: f32, tick_hz: u32) -> u64 {
    (give_up_s * tick_hz as f32).round().max(1.0) as u64
}

/// Converts a heading in radians (`0` along +Z, `PI/2` along +X) to a wire `yaw: u16`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn yaw_from_radians(radians: f32) -> u16 {
    let turns = radians.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
    ((turns * 65536.0).round() as u32 & 0xffff) as u16
}

/// Steers a mob from `from` toward `to`: faces `(dx, dz)` and walks forward unless within
/// `stop_dist` (3D distance when `check_3d` is true, horizontal distance otherwise).
pub(crate) fn steer_towards(
    from: &MorkPosition,
    to: &MorkPosition,
    stop_dist: f32,
    check_3d: bool,
    current_yaw: u16,
) -> MoveInput {
    let [dx, dy, dz] = from.to(to);
    let horiz_sq = dx * dx + dz * dz;
    let yaw = if horiz_sq > 1e-8 { yaw_from_radians(dx.atan2(dz)) } else { current_yaw };
    let dist_sq = if check_3d { horiz_sq + dy * dy } else { horiz_sq };
    let forward = if dist_sq <= stop_dist * stop_dist { 0 } else { 127 };
    MoveInput { yaw, forward, ..MoveInput::default() }
}

/// Fixed table of mobs keyed by actor slot, bounded to `capacity.actors - capacity.players`.
pub(crate) struct Mobs {
    slots: Box<[Option<Mob>]>,
    count: usize,
    #[cfg_attr(not(test), allow(dead_code))] // checked by Sim::spawn_mob in commit 5b
    room: usize,
}

impl Mobs {
    pub(crate) fn new(actors: usize, room: usize) -> Self {
        Self { slots: vec![None; actors].into_boxed_slice(), count: 0, room }
    }

    pub(crate) const fn bytes(actors: usize) -> usize {
        actors * size_of::<Option<Mob>>()
    }

    #[allow(dead_code)] // used by Sim::spawn_mob in commit 5b
    pub(crate) fn has_room(&self) -> bool {
        self.count < self.room
    }

    pub(crate) fn count(&self) -> usize {
        self.count
    }

    #[allow(dead_code)] // used by Sim::spawn_mob in commit 5b
    pub(crate) fn insert(&mut self, actor: u16, mob: Mob) {
        let slot = &mut self.slots[usize::from(actor)];
        assert!(self.count < self.room, "mob room exceeded");
        assert!(slot.is_none(), "actor slot {actor} already holds a mob");
        *slot = Some(mob);
        self.count += 1;
    }

    #[allow(dead_code)] // used by Sim::despawn_mob in commit 5b
    pub(crate) fn remove(&mut self, actor: u16) -> bool {
        let Some(slot) = self.slots.get_mut(usize::from(actor)) else {
            return false;
        };
        if slot.take().is_some() {
            self.count -= 1;
            true
        } else {
            false
        }
    }

    #[allow(dead_code)] // used by Sim::despawn_mob and perception in commit 5b
    pub(crate) fn is_mob(&self, actor: u16) -> bool {
        self.slots.get(usize::from(actor)).is_some_and(Option::is_some)
    }

    pub(crate) fn get(&self, actor: u16) -> Option<&Mob> {
        self.slots.get(usize::from(actor))?.as_ref()
    }

    pub(crate) fn get_mut(&mut self, actor: u16) -> Option<&mut Mob> {
        self.slots.get_mut(usize::from(actor))?.as_mut()
    }
}

/// One target's cached `BodyLight` for a single tick, keyed by actor slot.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct CachedLight {
    pub(crate) tick: u64,
    pub(crate) incarnation: u8,
    pub(crate) available: bool,
    pub(crate) light: BodyLight,
}

/// Per-tick light cache of `capacity.actors` entries so each target's light is computed at most
/// once per tick regardless of how many mobs evaluate it.
pub(crate) struct LightCache {
    entries: Box<[CachedLight]>,
}

impl LightCache {
    pub(crate) fn new(actors: usize) -> Self {
        Self { entries: vec![CachedLight::default(); actors].into_boxed_slice() }
    }

    pub(crate) const fn bytes(actors: usize) -> usize {
        actors * size_of::<CachedLight>()
    }

    pub(crate) fn slot(&mut self, actor: u16) -> &mut CachedLight {
        &mut self.entries[usize::from(actor)]
    }
}

/// One viewer-target pair's recorded perception verdict from the tick it was last evaluated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct VerdictEntry {
    pub(crate) tick: u64,
    pub(crate) viewer_incarnation: u8,
    pub(crate) target_incarnation: u8,
    pub(crate) verdict: Verdict,
    pub(crate) lit_voxels: u16,
}

impl Default for VerdictEntry {
    fn default() -> Self {
        Self { tick: 0, viewer_incarnation: 0, target_incarnation: 0, verdict: Verdict::Unavailable, lit_voxels: 0 }
    }
}

/// Fixed `capacity.actors` × `capacity.actors` table of perception verdicts.
pub(crate) struct Verdicts {
    stride: usize,
    entries: Box<[VerdictEntry]>,
}

impl Verdicts {
    pub(crate) fn new(actors: usize) -> Self {
        Self { stride: actors, entries: vec![VerdictEntry::default(); actors * actors].into_boxed_slice() }
    }

    pub(crate) const fn bytes(actors: usize) -> usize {
        actors * actors * size_of::<VerdictEntry>()
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record(
        &mut self,
        viewer: u16,
        viewer_incarnation: u8,
        target: u16,
        target_incarnation: u8,
        tick: u64,
        verdict: Verdict,
        lit_voxels: u16,
    ) {
        let index = usize::from(viewer) * self.stride + usize::from(target);
        self.entries[index] = VerdictEntry { tick, viewer_incarnation, target_incarnation, verdict, lit_voxels };
    }

    #[allow(dead_code)] // used by Sim::perception in commit 5b
    pub(crate) fn get(&self, viewer: u16, target: u16) -> VerdictEntry {
        let index = usize::from(viewer) * self.stride + usize::from(target);
        self.entries[index]
    }
}

const EMPTY_BEAM: Beam = Beam {
    frame: ChunkPos::new(0, 0, 0),
    eye: [0.0; 3],
    look: [0.0, 0.0, 1.0],
    cos_half_angle: 1.0,
    range: 0.0,
    level: 0,
};

/// Pre-allocated perception scratch reused for every target evaluated on a tick.
pub(crate) struct PerceptionScratch {
    pub(crate) actor_box: ActorBox,
    pub(crate) point_lights: Box<[(VoxelPos, u8)]>,
    pub(crate) beams: Box<[Beam]>,
}

impl PerceptionScratch {
    pub(crate) fn new(actors: usize) -> Self {
        Self {
            actor_box: ActorBox::new(),
            point_lights: vec![(VoxelPos::new(0, 0, 0), 0); actors].into_boxed_slice(),
            beams: vec![EMPTY_BEAM; actors].into_boxed_slice(),
        }
    }

    pub(crate) const fn heap_bytes(actors: usize) -> usize {
        ActorBox::heap_bytes() + actors * (size_of::<(VoxelPos, u8)>() + size_of::<Beam>())
    }
}
