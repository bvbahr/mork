//! Breaking and placing blocks: what an actor may change of the world, as pure functions of the
//! actor, the voxel and what is there. Every actor builds by these rules (D-PEN2IMC2LDAPWBO2) and
//! may break anything (D-T5XZ24HUDQ6WR2KP). They live in the core so that a client aims with the
//! reach the server judges by, and can predict what the server will make of an action with the code
//! that decides it (slice 9).

use crate::actors::position::MorkPosition;
use crate::content::MovementContent;
use crate::movement::ActorState;
use crate::world::block::{AIR, BlockId, KINDS, is_solid};
use crate::world::coords::{VOXEL_METRES, VoxelPos};

const HALF_VOXEL: f32 = VOXEL_METRES / 2.0;

/// What an actor wants of one voxel at one tick: that it hold `block`. A block that is not solid
/// breaks what is there; a solid one is placed where there is nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Build {
    pub at: VoxelPos,
    pub block: BlockId,
}

impl Build {
    /// Breaks what is at `at`.
    pub const fn breaking(at: VoxelPos) -> Self {
        Self { at, block: AIR }
    }

    /// Places `block` at `at`.
    pub const fn placing(at: VoxelPos, block: BlockId) -> Self {
        Self { at, block }
    }
}

/// Why a build changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denied {
    /// The block is none the world has.
    UnknownBlock,
    /// The voxel is farther from the actor's eyes than it reaches.
    OutOfReach,
    /// The voxel's chunk is not held, so what is there cannot be judged.
    NotHeld,
    /// There is nothing to break.
    Empty,
    /// Something is there already, where a block was to be placed.
    Taken,
    /// An actor stands where the block was to be placed.
    Occupied,
}

/// From where `actor` stands to the middle of the voxel, in metres.
fn to_centre(actor: &ActorState, at: VoxelPos) -> [f32; 3] {
    actor.position.to(&MorkPosition::of_voxel_centre([at.x, at.y, at.z]))
}

/// Whether the nearest point of the voxel is within the actor's reach of its eyes.
pub fn reaches(movement: &MovementContent, actor: &ActorState, at: VoxelPos) -> bool {
    let [x, y, z] = to_centre(actor, at);
    let gap = [x, y - movement.eye_height, z].map(|centre| (centre.abs() - HALF_VOXEL).max(0.0));
    gap.iter().map(|gap| gap * gap).sum::<f32>() <= movement.reach * movement.reach
}

/// Whether the actor's box and the voxel share any room.
pub fn stands_in(movement: &MovementContent, actor: &ActorState, at: VoxelPos) -> bool {
    let [x, y, z] = to_centre(actor, at);
    let across = movement.radius + HALF_VOXEL;
    x.abs() < across && z.abs() < across && y + HALF_VOXEL > 0.0 && y - HALF_VOXEL < movement.height
}

/// Whether `actor` may make `build` of a voxel that holds `current`, `None` when its chunk is not
/// held, in a world where the `actors` stand, the actor itself among them.
pub fn judge<'a>(
    movement: &MovementContent,
    build: Build,
    actor: &ActorState,
    current: Option<BlockId>,
    mut actors: impl Iterator<Item = &'a ActorState>,
) -> Result<(), Denied> {
    if u32::from(build.block) >= KINDS {
        return Err(Denied::UnknownBlock);
    }
    if !reaches(movement, actor, build.at) {
        return Err(Denied::OutOfReach);
    }
    let current = current.ok_or(Denied::NotHeld)?;
    if !is_solid(build.block) {
        return if is_solid(current) { Ok(()) } else { Err(Denied::Empty) };
    }
    if is_solid(current) {
        return Err(Denied::Taken);
    }
    if actors.any(|other| stands_in(movement, other, build.at)) {
        return Err(Denied::Occupied);
    }
    Ok(())
}

/// What a line of sight ends at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aim {
    /// The first voxel on the line that holds a block: what a break takes.
    pub hit: VoxelPos,
    /// The voxel the line left to enter it, where a block placed against the face seen would go;
    /// `None` when the line starts inside the block.
    pub before: Option<VoxelPos>,
}

/// The first block within `reach` metres of `from` along `direction`, in a world whose voxels
/// `block` reads, `None` for one that is not held. Nothing is aimed at past a voxel that is not
/// held, or along a direction that is none.
pub fn aim(
    from: &MorkPosition,
    direction: [f32; 3],
    reach: f32,
    block: impl Fn(VoxelPos) -> Option<BlockId>,
) -> Option<Aim> {
    let length = direction.iter().map(|part| part * part).sum::<f32>().sqrt();
    if !(length.is_finite() && length > 0.0 && reach.is_finite() && from.is_valid()) {
        return None;
    }
    let mut voxel = from.voxel();
    // How far along the line, in metres, the next voxel face across each axis is, and how far apart
    // the faces across that axis are: the line visits the voxels in the order it crosses them.
    let (mut next, mut apart, mut step) = ([f32::INFINITY; 3], [f32::INFINITY; 3], [0; 3]);
    for axis in 0..3 {
        let along = direction[axis] / length;
        if along != 0.0 {
            let within = (from.offset[axis] / VOXEL_METRES).fract();
            let ahead = if along > 0.0 { 1.0 - within } else { within };
            (next[axis], apart[axis], step[axis]) =
                (ahead * VOXEL_METRES / along.abs(), VOXEL_METRES / along.abs(), if along > 0.0 { 1 } else { -1 });
        }
    }
    let mut before = None;
    loop {
        let at = VoxelPos::new(voxel[0], voxel[1], voxel[2]);
        if is_solid(block(at)?) {
            return Some(Aim { hit: at, before });
        }
        let axis = (0..3).min_by(|&a, &b| next[a].total_cmp(&next[b])).expect("three axes");
        if next[axis] > reach {
            return None;
        }
        voxel[axis] = voxel[axis].wrapping_add(step[axis]);
        next[axis] += apart[axis];
        before = Some(at);
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::content::Content;
    use crate::world::block::{AIR, BRICK, STONE};

    fn movement() -> MovementContent {
        let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../content");
        MovementContent { reach: 4.0, ..MovementContent::load(&shipped).expect("the shipped movement loads") }
    }

    /// An actor standing on the low corner of the voxel `feet`.
    fn standing_at(feet: [i32; 3]) -> ActorState {
        let centre = MorkPosition::of_voxel_centre(feet);
        ActorState { position: centre.moved([-HALF_VOXEL; 3]).expect("near"), ..ActorState::default() }
    }

    fn judged(build: Build, current: Option<BlockId>, others: &[ActorState]) -> Result<(), Denied> {
        let actor = standing_at([0, 0, 0]);
        judge(&movement(), build, &actor, current, std::iter::once(&actor).chain(others))
    }

    #[test]
    fn a_block_within_reach_breaks_and_one_past_it_does_not() {
        // The eyes are 1.6 m up, in the fourth voxel; the reach is 4 m, eight voxels, to a voxel's near face.
        let level = |z| Build { at: VoxelPos::new(0, 3, z), block: AIR };
        assert_eq!(judged(level(8), Some(STONE), &[]), Ok(()));
        assert_eq!(judged(level(9), Some(STONE), &[]), Err(Denied::OutOfReach));
        assert_eq!(judged(level(-8), Some(STONE), &[]), Ok(()), "behind as well as ahead");
        let below = |y| Build { at: VoxelPos::new(0, y, 0), block: AIR };
        assert_eq!(judged(below(-5), Some(STONE), &[]), Ok(()), "measured from the eyes: 1.6 m and 2.4 below the feet");
        assert_eq!(judged(below(-6), Some(STONE), &[]), Err(Denied::OutOfReach));
    }

    #[test]
    fn a_reach_holds_across_a_chunk_border() {
        let actor = standing_at([15, 0, -1]);
        let reached = |x, z| reaches(&movement(), &actor, VoxelPos::new(x, 3, z));
        assert!(reached(23, -1) && !reached(24, -1));
        assert!(reached(15, -10) && !reached(15, -11));
    }

    #[test]
    fn breaking_wants_a_block_and_placing_wants_room() {
        let near = VoxelPos::new(0, 3, 4);
        assert_eq!(judged(Build { at: near, block: AIR }, Some(AIR), &[]), Err(Denied::Empty));
        assert_eq!(judged(Build { at: near, block: BRICK }, Some(AIR), &[]), Ok(()));
        assert_eq!(judged(Build { at: near, block: BRICK }, Some(STONE), &[]), Err(Denied::Taken));
        assert_eq!(judged(Build { at: near, block: BRICK }, None, &[]), Err(Denied::NotHeld));
        let unknown = BlockId::try_from(KINDS).expect("few kinds");
        assert_eq!(judged(Build { at: near, block: unknown }, Some(AIR), &[]), Err(Denied::UnknownBlock));
    }

    #[test]
    fn no_block_is_placed_where_an_actor_stands() {
        let place = |x, y, z| Build { at: VoxelPos::new(x, y, z), block: BRICK };
        // The actor's own box: 0.3 m each side of the voxel corner it stands on, 1.8 m tall.
        assert_eq!(judged(place(0, 0, 0), Some(AIR), &[]), Err(Denied::Occupied));
        assert_eq!(judged(place(-1, 3, -1), Some(AIR), &[]), Err(Denied::Occupied), "its head, the other side");
        assert_eq!(judged(place(0, 4, 0), Some(AIR), &[]), Ok(()), "above its head");
        assert_eq!(judged(place(0, -1, 0), Some(AIR), &[]), Ok(()), "what it stands on");
        assert_eq!(judged(place(1, 0, 0), Some(AIR), &[]), Ok(()), "beside it");
        let other = standing_at([0, 0, 4]);
        assert_eq!(judged(place(0, 1, 4), Some(AIR), &[other]), Err(Denied::Occupied), "another actor's box");
        assert_eq!(judged(Build { at: VoxelPos::new(0, 1, 4), block: AIR }, Some(STONE), &[other]), Ok(()));
    }

    /// A world that is air but for the voxels named.
    fn world(solid: &[[i32; 3]]) -> impl Fn(VoxelPos) -> Option<BlockId> {
        move |at| Some(if solid.contains(&[at.x, at.y, at.z]) { STONE } else { AIR })
    }

    #[test]
    fn a_line_of_sight_ends_at_the_first_block_and_names_the_voxel_before_it() {
        let eye = MorkPosition::of_voxel_centre([0, 3, 0]);
        let ahead = aim(&eye, [0.0, 0.0, 1.0], 4.0, world(&[[0, 3, 5], [0, 3, 6]])).expect("a block ahead");
        assert_eq!(ahead, Aim { hit: VoxelPos::new(0, 3, 5), before: Some(VoxelPos::new(0, 3, 4)) });
        let down = aim(&eye, [0.0, -2.0, 0.0], 4.0, world(&[[0, -1, 0]])).expect("the ground");
        assert_eq!(down, Aim { hit: VoxelPos::new(0, -1, 0), before: Some(VoxelPos::new(0, 0, 0)) });
        // Along a diagonal the voxel before is the one the line entered through a face from.
        let across = aim(&eye, [1.0, 0.0, 0.9], 4.0, world(&[[2, 3, 2]])).expect("a block across");
        assert_eq!(across.hit, VoxelPos::new(2, 3, 2));
        assert_eq!(across.before, Some(VoxelPos::new(2, 3, 1)));
    }

    #[test]
    fn a_line_of_sight_reaches_as_far_as_the_actor_does_and_no_farther() {
        // From a voxel's middle, the near face of the eighth voxel on is 3.75 m off and the ninth's 4.25.
        let eye = MorkPosition::of_voxel_centre([0, 3, 0]);
        assert!(aim(&eye, [0.0, 0.0, -1.0], 4.0, world(&[[0, 3, -8]])).is_some());
        assert_eq!(aim(&eye, [0.0, 0.0, -1.0], 4.0, world(&[[0, 3, -9]])), None);
        assert_eq!(aim(&eye, [0.0, 1.0, 0.0], 4.0, world(&[])), None, "nothing there");
    }

    #[test]
    fn what_a_line_of_sight_hits_is_within_the_reach_the_server_judges_by() {
        let actor = standing_at([0, 0, 0]);
        let movement = movement();
        let eye = actor.position.moved([0.0, movement.eye_height, 0.0]).expect("near");
        let wall: Vec<[i32; 3]> = (-12..=12).flat_map(|x| (-12..=12).map(move |y| [x, y, 7])).collect();
        for (x, y) in [(0.0, 0.0), (0.4, 0.2), (-0.9, 0.5), (0.7, -0.6), (1.2, 0.1)] {
            if let Some(aimed) = aim(&eye, [x, y, 1.0], movement.reach, world(&wall)) {
                assert!(reaches(&movement, &actor, aimed.hit), "the block hit along ({x}, {y}, 1)");
                assert!(reaches(&movement, &actor, aimed.before.expect("seen from outside")));
            }
        }
        assert!(aim(&eye, [0.0, 0.0, 1.0], movement.reach, world(&wall)).is_some());
        assert_eq!(aim(&eye, [1.2, 0.1, 1.0], movement.reach, world(&wall)), None, "too far along the slant");
    }

    #[test]
    fn a_line_of_sight_stops_at_what_is_not_held_and_starts_inside_a_block_it_stands_in() {
        let eye = MorkPosition::of_voxel_centre([0, 3, 0]);
        let unheld = |at: VoxelPos| (at.z < 2).then_some(AIR);
        assert_eq!(aim(&eye, [0.0, 0.0, 1.0], 4.0, unheld), None);
        let inside = aim(&eye, [0.0, 0.0, 1.0], 4.0, world(&[[0, 3, 0]])).expect("the block it is in");
        assert_eq!(inside, Aim { hit: VoxelPos::new(0, 3, 0), before: None });
        assert_eq!(aim(&eye, [0.0; 3], 4.0, world(&[[0, 3, 1]])), None, "no direction");
        assert_eq!(aim(&eye, [0.0, f32::NAN, 1.0], 4.0, world(&[[0, 3, 1]])), None);
    }
}
