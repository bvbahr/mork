//! Breaking and placing blocks: what an actor may change of the world, as pure functions of the
//! actor, the voxel and what is there. Every actor builds by these rules (D-PEN2IMC2LDAPWBO2) and
//! may break anything (D-T5XZ24HUDQ6WR2KP). They live in the core so that a client aims with the
//! reach and the line of sight the server judges by (D-6YBFH3WEBI7SLHEA), and can predict what the
//! server will make of an action with the code that decides it (slice 9).

use crate::actors::position::MorkPosition;
use crate::content::MovementContent;
use crate::movement::ActorState;
use crate::world::block::{AIR, BlockId, KINDS, is_solid};
use crate::world::coords::{VOXEL_METRES, VoxelPos};

const HALF_VOXEL: f32 = VOXEL_METRES / 2.0;

/// What an actor wants of one voxel at one tick. The two are told apart by what the actor does and
/// not by the block named, so that what a break leaves is the rules' to say, whatever blocks the
/// content has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    /// Takes away the block at `at`.
    Break { at: VoxelPos },
    /// Puts `block` at `at`, where there is none.
    Place { at: VoxelPos, block: BlockId },
}

impl Build {
    /// The voxel it changes.
    pub const fn at(&self) -> VoxelPos {
        match *self {
            Self::Break { at } | Self::Place { at, .. } => at,
        }
    }
}

/// Why a build changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denied {
    /// The block is none an actor places: none the world has, or one that fills no voxel.
    Unplaceable,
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
    /// Nothing solid is beside the voxel for a placed block to rest against.
    Floating,
    /// No line of sight from the actor's eyes meets the block to break, or the face to place
    /// against, before anything else: an honest client could not have aimed at it.
    Unseen,
}

impl Denied {
    /// Every reason, a function and not a constant so that it names its count where it is used.
    pub const fn all() -> [Self; 8] {
        [
            Self::Unplaceable,
            Self::OutOfReach,
            Self::NotHeld,
            Self::Empty,
            Self::Taken,
            Self::Occupied,
            Self::Floating,
            Self::Unseen,
        ]
    }

    /// Where this reason sits among `all()`, for a table with one entry for each.
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// Whether an actor may place `block`: one the world has, that fills its voxel.
pub fn placeable(block: BlockId) -> bool {
    u32::from(block) < KINDS && is_solid(block)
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

/// Where the eyes of an actor whose feet are at `feet` are; `None` past the world's last chunk.
pub fn eyes(movement: &MovementContent, feet: &MorkPosition) -> Option<MorkPosition> {
    feet.moved([0.0, movement.eye_height, 0.0])
}

/// What an actor whose feet are at `feet` aims at, looking along `direction` from its eyes as far
/// as it reaches, in a world whose voxels `block` reads: the aim a client builds by.
pub fn aim_from(
    movement: &MovementContent,
    feet: &MorkPosition,
    direction: [f32; 3],
    block: impl Fn(VoxelPos) -> Option<BlockId>,
) -> Option<Aim> {
    aim(&eyes(movement, feet)?, direction, movement.reach, block)
}

/// The block `actor`'s `build` leaves in its voxel, or why it changes nothing, in a world whose
/// voxels `block` reads, `None` for one that is not held, and where the `actors` stand, the actor
/// itself among them. Every rule of building is here; the line of sight comes last, as the only
/// one that walks the world.
pub fn judge<'a>(
    movement: &MovementContent,
    build: Build,
    actor: &ActorState,
    block: impl Fn(VoxelPos) -> Option<BlockId>,
    mut actors: impl Iterator<Item = &'a ActorState>,
) -> Result<BlockId, Denied> {
    let at = build.at();
    if let Build::Place { block, .. } = build
        && !placeable(block)
    {
        return Err(Denied::Unplaceable);
    }
    if !reaches(movement, actor, at) {
        return Err(Denied::OutOfReach);
    }
    let current = block(at).ok_or(Denied::NotHeld)?;
    let eye = eyes(movement, &actor.position).ok_or(Denied::OutOfReach)?;
    match build {
        Build::Break { .. } if !is_solid(current) => Err(Denied::Empty),
        Build::Break { .. } if !sees(&eye, at, &block) => Err(Denied::Unseen),
        Build::Break { .. } => Ok(AIR),
        Build::Place { .. } if is_solid(current) => Err(Denied::Taken),
        Build::Place { .. } if actors.any(|other| stands_in(movement, other, at)) => Err(Denied::Occupied),
        Build::Place { .. } if !Face::ALL.iter().any(|face| block(face.beyond(at)).is_some_and(is_solid)) => {
            Err(Denied::Floating)
        }
        Build::Place { .. } if !sees_support(&eye, at, &block) => Err(Denied::Unseen),
        Build::Place { block, .. } => Ok(block),
    }
}

/// One of a voxel's six faces: the one that looks along `axis`, the way `side` says (1 or -1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Face {
    axis: usize,
    side: i32,
}

impl Face {
    const ALL: [Self; 6] = [
        Self { axis: 0, side: 1 },
        Self { axis: 0, side: -1 },
        Self { axis: 1, side: 1 },
        Self { axis: 1, side: -1 },
        Self { axis: 2, side: 1 },
        Self { axis: 2, side: -1 },
    ];

    /// The voxel this face of `voxel` looks onto.
    fn beyond(self, voxel: VoxelPos) -> VoxelPos {
        let mut at = [voxel.x, voxel.y, voxel.z];
        at[self.axis] = at[self.axis].wrapping_add(self.side);
        VoxelPos::new(at[0], at[1], at[2])
    }

    const fn opposite(self) -> Self {
        Self { axis: self.axis, side: -self.side }
    }

    #[allow(clippy::cast_precision_loss)] // 1 or -1
    const fn sign(self) -> f32 {
        self.side as f32
    }
}

/// The faces of `voxel` that `eye` is in front of, which are the only ones it can see.
fn facing(eye: &MorkPosition, voxel: VoxelPos) -> impl Iterator<Item = Face> {
    let from_centre = MorkPosition::of_voxel_centre([voxel.x, voxel.y, voxel.z]).to(eye);
    Face::ALL.into_iter().filter(move |face| from_centre[face.axis] * face.sign() > HALF_VOXEL)
}

/// Where on a face lines of sight are aimed, in halves of a voxel from its middle along its other
/// two axes: the middle first, then near its edges and corners, so that a face seen only in part
/// is still seen. The server does not know the line the client aimed along, nor where exactly the
/// player stood when it did, so it asks whether any honest aim could have met the face.
const SIGHTS: [[f32; 2]; 9] =
    [[0.0, 0.0], [-0.8, -0.8], [-0.8, 0.0], [-0.8, 0.8], [0.0, -0.8], [0.0, 0.8], [0.8, -0.8], [0.8, 0.0], [0.8, 0.8]];

/// Whether a line of sight from `eye` toward some point of `face` of `voxel` ends as `ends` says.
/// Each line is walked only as far as its point and a voxel past it: how far the actor reaches is
/// `reaches`' to say, and this only whether what is reached is in sight.
fn sighted(
    eye: &MorkPosition,
    voxel: VoxelPos,
    face: Face,
    block: &impl Fn(VoxelPos) -> Option<BlockId>,
    ends: impl Fn(Aim) -> bool,
) -> bool {
    let centre = MorkPosition::of_voxel_centre([voxel.x, voxel.y, voxel.z]);
    let across = [(face.axis + 1) % 3, (face.axis + 2) % 3];
    SIGHTS.iter().any(|sight| {
        let mut offset = [0.0; 3];
        offset[face.axis] = face.sign() * HALF_VOXEL;
        offset[across[0]] = sight[0] * HALF_VOXEL;
        offset[across[1]] = sight[1] * HALF_VOXEL;
        centre.moved(offset).is_some_and(|point| {
            let line = eye.to(&point);
            let length = line.iter().map(|part| part * part).sum::<f32>().sqrt();
            aim(eye, line, length + VOXEL_METRES, block).is_some_and(&ends)
        })
    })
}

/// Whether `eye` sees the block at `at`: a line of sight meets it before any other, or the eye is
/// inside it.
fn sees(eye: &MorkPosition, at: VoxelPos, block: &impl Fn(VoxelPos) -> Option<BlockId>) -> bool {
    eye.voxel() == [at.x, at.y, at.z] || facing(eye, at).any(|face| sighted(eye, at, face, block, |aim| aim.hit == at))
}

/// Whether `eye` sees a face of a solid block beside `at` that looks onto `at`: a face a block
/// placed at `at` rests against, met through `at` itself.
fn sees_support(eye: &MorkPosition, at: VoxelPos, block: &impl Fn(VoxelPos) -> Option<BlockId>) -> bool {
    Face::ALL.iter().any(|toward| {
        let (support, face) = (toward.beyond(at), toward.opposite());
        facing(eye, support).any(|seen| seen == face)
            && sighted(eye, support, face, block, |aim| aim.hit == support && aim.before == Some(at))
    })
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
    use crate::world::block::{BRICK, STONE};

    fn movement() -> MovementContent {
        let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../content");
        MovementContent { reach: 4.0, ..MovementContent::load(&shipped).expect("the shipped movement loads") }
    }

    /// An actor standing on the low corner of the voxel `feet`.
    fn standing_at(feet: [i32; 3]) -> ActorState {
        let centre = MorkPosition::of_voxel_centre(feet);
        ActorState { position: centre.moved([-HALF_VOXEL; 3]).expect("near"), ..ActorState::default() }
    }

    /// A world that is air but for the voxels named.
    fn world(solid: &[[i32; 3]]) -> impl Fn(VoxelPos) -> Option<BlockId> {
        move |at| Some(if solid.contains(&[at.x, at.y, at.z]) { STONE } else { AIR })
    }

    /// What the actor standing at the origin makes of `build` in a world of air but for `solid`.
    fn judged(build: Build, solid: &[[i32; 3]], others: &[ActorState]) -> Result<BlockId, Denied> {
        let actor = standing_at([0, 0, 0]);
        judge(&movement(), build, &actor, world(solid), std::iter::once(&actor).chain(others))
    }

    fn breaking(x: i32, y: i32, z: i32) -> Build {
        Build::Break { at: VoxelPos::new(x, y, z) }
    }

    fn placing(x: i32, y: i32, z: i32) -> Build {
        Build::Place { at: VoxelPos::new(x, y, z), block: BRICK }
    }

    #[test]
    fn a_block_within_reach_breaks_and_one_past_it_does_not() {
        // The eyes are 1.6 m up, in the fourth voxel; the reach is 4 m, eight voxels, to a voxel's near face.
        assert_eq!(judged(breaking(0, 3, 8), &[[0, 3, 8]], &[]), Ok(AIR));
        assert_eq!(judged(breaking(0, 3, 9), &[[0, 3, 9]], &[]), Err(Denied::OutOfReach));
        assert_eq!(judged(breaking(0, 3, -8), &[[0, 3, -8]], &[]), Ok(AIR), "behind as well as ahead");
        // Measured from the eyes: 1.6 m and 2.4 below the feet.
        assert_eq!(judged(breaking(0, -5, 0), &[[0, -5, 0]], &[]), Ok(AIR));
        assert_eq!(judged(breaking(0, -6, 0), &[[0, -6, 0]], &[]), Err(Denied::OutOfReach));
    }

    #[test]
    fn a_reach_holds_across_a_chunk_border() {
        let actor = standing_at([15, 0, -1]);
        let reached = |x, z| reaches(&movement(), &actor, VoxelPos::new(x, 3, z));
        assert!(reached(23, -1) && !reached(24, -1));
        assert!(reached(15, -10) && !reached(15, -11));
    }

    #[test]
    fn breaking_wants_a_block_and_placing_wants_room_and_a_block_it_can_place() {
        let (ahead, wall) = ([0, 3, 4], [0, 3, 5]);
        assert_eq!(judged(breaking(0, 3, 4), &[], &[]), Err(Denied::Empty));
        assert_eq!(judged(breaking(0, 3, 4), &[ahead], &[]), Ok(AIR));
        assert_eq!(judged(placing(0, 3, 4), &[wall], &[]), Ok(BRICK));
        assert_eq!(judged(placing(0, 3, 4), &[ahead, wall], &[]), Err(Denied::Taken));
        let actor = standing_at([0, 0, 0]);
        let unheld = judge(&movement(), placing(0, 3, 4), &actor, |_| None, std::iter::once(&actor));
        assert_eq!(unheld, Err(Denied::NotHeld));
        for block in [AIR, BlockId::try_from(KINDS).expect("few kinds")] {
            let at = VoxelPos::new(0, 3, 4);
            assert_eq!(judged(Build::Place { at, block }, &[wall], &[]), Err(Denied::Unplaceable), "block {block}");
        }
    }

    #[test]
    fn no_block_is_placed_where_an_actor_stands() {
        // The actor's own box: 0.3 m each side of the voxel corner it stands on, 1.8 m tall.
        assert_eq!(judged(placing(0, 0, 0), &[[0, -1, 0]], &[]), Err(Denied::Occupied));
        assert_eq!(judged(placing(-1, 3, -1), &[[-1, 3, -2]], &[]), Err(Denied::Occupied), "its head, the other side");
        assert_eq!(judged(placing(0, 4, 0), &[[0, 5, 0]], &[]), Ok(BRICK), "above its head");
        assert_eq!(judged(placing(0, -1, 0), &[[0, -2, 0]], &[]), Ok(BRICK), "what it stands on");
        assert_eq!(judged(placing(1, 0, 0), &[[1, -1, 0]], &[]), Ok(BRICK), "beside it");
        let other = standing_at([0, 0, 4]);
        assert_eq!(judged(placing(0, 1, 4), &[[0, 0, 4]], &[other]), Err(Denied::Occupied), "another actor's box");
        assert_eq!(judged(breaking(0, 1, 4), &[[0, 1, 4]], &[other]), Ok(AIR));
    }

    #[test]
    fn a_block_behind_another_is_not_broken() {
        let with = |solid: &[[i32; 3]], also: [i32; 3]| [solid, &[also]].concat();
        assert_eq!(judged(breaking(0, 3, 6), &[[0, 3, 6], [0, 3, 5]], &[]), Err(Denied::Unseen));
        // A wall two columns wide hides the block behind its far end, on both faces turned to the eyes.
        let wall = [[0, 2, 5], [0, 3, 5], [0, 4, 5], [1, 2, 5], [1, 3, 5], [1, 4, 5]];
        assert_eq!(judged(breaking(1, 3, 6), &with(&wall, [1, 3, 6]), &[]), Err(Denied::Unseen));
        // With only its far column standing, the block behind it is seen on its side, past the wall's end.
        assert_eq!(judged(breaking(1, 3, 6), &with(&wall[3..], [1, 3, 6]), &[]), Ok(AIR));
        // Seen over a block in front of it, on its top alone.
        assert_eq!(judged(breaking(0, 1, 3), &[[0, 1, 2], [-1, 1, 2], [0, 1, 3]], &[]), Ok(AIR));
    }

    #[test]
    fn a_block_the_eyes_are_inside_is_broken() {
        assert_eq!(judged(breaking(0, 3, 0), &[[0, 3, 0], [0, 3, 1]], &[]), Ok(AIR));
    }

    #[test]
    fn a_placed_block_rests_on_a_face_in_sight() {
        assert_eq!(judged(placing(0, 3, 4), &[], &[]), Err(Denied::Floating));
        assert_eq!(judged(placing(0, 3, 4), &[[0, 3, 5]], &[]), Ok(BRICK), "against the face ahead");
        assert_eq!(judged(placing(0, 3, 4), &[[0, 2, 4]], &[]), Ok(BRICK), "on the block below, whose top is seen");
        // The face it would rest against looks away from the eyes.
        assert_eq!(judged(placing(0, 3, 4), &[[0, 3, 3]], &[]), Err(Denied::Unseen));
        // The face looks at the eyes, but a block between hides it.
        assert_eq!(judged(placing(0, 3, 4), &[[0, 3, 5], [0, 3, 2], [0, 2, 2], [0, 4, 2]], &[]), Err(Denied::Unseen));
    }

    #[test]
    fn every_denial_has_its_own_place_in_a_table() {
        for (at, denied) in Denied::all().into_iter().enumerate() {
            assert_eq!(denied.index(), at);
        }
    }

    #[test]
    fn what_an_honest_aim_builds_the_rules_allow() {
        let actor = standing_at([0, 0, 0]);
        let movement = movement();
        // A floor, and a wall with a hole in it: whatever the eyes meet they may break or build against.
        let mut solid: Vec<[i32; 3]> = (-8..=8).flat_map(|x| (-8..=8).map(move |z| [x, -1, z])).collect();
        solid.extend((-8..=8).flat_map(|x| (0..=8).map(move |y| [x, y, 5])).filter(|&at| at != [1, 3, 5]));
        let looks = (-6..=6_i16).flat_map(|x| (-6..=3_i16).map(move |y| [0.2 * f32::from(x), 0.2 * f32::from(y), 1.0]));
        let mut aimed = 0;
        for direction in looks.chain([[0.3, -1.0, 0.1], [-0.5, -1.0, -0.4], [0.0, -1.0, 0.0]]) {
            let Some(hit) = aim_from(&movement, &actor.position, direction, world(&solid)) else { continue };
            aimed += 1;
            let judged = |build| judge(&movement, build, &actor, world(&solid), std::iter::once(&actor));
            assert_eq!(judged(Build::Break { at: hit.hit }), Ok(AIR), "breaking along {direction:?}");
            let place = Build::Place { at: hit.before.expect("seen from outside"), block: BRICK };
            assert!(matches!(judged(place), Ok(BRICK) | Err(Denied::Occupied)), "placing along {direction:?}");
        }
        assert!(aimed > 40, "only {aimed} aims met a block");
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
        let wall: Vec<[i32; 3]> = (-12..=12).flat_map(|x| (-12..=12).map(move |y| [x, y, 7])).collect();
        for (x, y) in [(0.0, 0.0), (0.4, 0.2), (-0.9, 0.5), (0.7, -0.6), (1.2, 0.1)] {
            if let Some(aimed) = aim_from(&movement, &actor.position, [x, y, 1.0], world(&wall)) {
                assert!(reaches(&movement, &actor, aimed.hit), "the block hit along ({x}, {y}, 1)");
                assert!(reaches(&movement, &actor, aimed.before.expect("seen from outside")));
            }
        }
        assert!(aim_from(&movement, &actor.position, [0.0, 0.0, 1.0], world(&wall)).is_some());
        assert_eq!(
            aim_from(&movement, &actor.position, [1.2, 0.1, 1.0], world(&wall)),
            None,
            "too far along the slant"
        );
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
