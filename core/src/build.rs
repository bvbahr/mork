//! Breaking and placing blocks: what an actor may change of the world, as pure functions of the
//! actor, the voxel and what is there. Every actor builds by these rules (D-PEN2IMC2LDAPWBO2) and
//! may break anything (D-T5XZ24HUDQ6WR2KP). They live in the core so that the server judges a build
//! by walking the very ray the client aimed along (D-6YBFH3WEBI7SLHEA), and so that a client can
//! predict what the server will make of an action with the code that decides it (slice 9).

use crate::actors::position::MorkPosition;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, facets};
use crate::world::block::{AIR, MorkBlockId, MorkBlockTable};
use crate::world::coords::{VOXEL_METRES, VoxelPos};
use crate::world::voxel::Voxel;

const HALF_VOXEL: f32 = VOXEL_METRES / 2.0;

/// The length a look's direction is scaled to before it is rounded: the most an i16 holds.
#[allow(clippy::cast_lossless)] // `f32::from` is not const
const LOOK_SCALE: f32 = i16::MAX as f32;

/// The way an actor looks as it aims, in whole numbers, as a build carries it. The client aims
/// along the look it sends and the server judges along the look it receives, each from where the
/// actors frame told the client the actor stands (`protocol::told_position`), so that from one
/// position the two walk one ray to the bit: what is made of the parts is only arithmetic IEEE
/// rounds exactly, which no platform's trigonometry enters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look([i16; 3]);

impl Look {
    /// The look nearest `direction`, of any length but none.
    pub fn along(direction: [f32; 3]) -> Option<Self> {
        let length = direction.iter().map(|part| part * part).sum::<f32>().sqrt();
        if !(length.is_finite() && length > 0.0) {
            return None;
        }
        // A part of a unit vector, scaled, is within an i16's range.
        #[allow(clippy::cast_possible_truncation)]
        Self::new(direction.map(|part| (part / length * LOOK_SCALE).round() as i16))
    }

    /// The look of `parts`; `None` when they point nowhere.
    pub fn new(parts: [i16; 3]) -> Option<Self> {
        (parts != [0; 3]).then_some(Self(parts))
    }

    pub const fn parts(self) -> [i16; 3] {
        self.0
    }

    /// The direction of the look, of the length its parts make.
    pub fn direction(self) -> [f32; 3] {
        self.0.map(f32::from)
    }
}

/// What an actor wants of one voxel at one tick, and the look it aimed along. The two are told
/// apart by what the actor does and not by the block named, so that what a break leaves is the
/// rules' to say, whatever blocks the content has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    /// Takes away the block at `at`.
    Break { at: VoxelPos, look: Look },
    /// Puts `block` at `at`, where there is none.
    Place { at: VoxelPos, block: MorkBlockId, look: Look },
}

/// What a build does, without where: what an actor's last build is told to others as (`protocol::ActorWire`),
/// and which clip its figure plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildKind {
    Break,
    Place,
}

impl Build {
    /// What it does.
    pub const fn kind(&self) -> BuildKind {
        match self {
            Self::Break { .. } => BuildKind::Break,
            Self::Place { .. } => BuildKind::Place,
        }
    }

    /// The voxel it changes.
    pub const fn at(&self) -> VoxelPos {
        match *self {
            Self::Break { at, .. } | Self::Place { at, .. } => at,
        }
    }

    /// The look it was aimed along.
    pub const fn look(&self) -> Look {
        match *self {
            Self::Break { look, .. } | Self::Place { look, .. } => look,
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
    /// The look the build was aimed along does not meet the block to break, or the face of the one
    /// a placed block would rest against, before anything else.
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

/// From `feet` to the middle of the voxel, in metres.
fn to_centre(feet: &MorkPosition, at: VoxelPos) -> [f32; 3] {
    feet.to(&MorkPosition::of_voxel_centre([at.x, at.y, at.z]))
}

/// Whether the nearest point of the voxel is within the reach of the eyes of an actor of `habitus`.
pub fn reaches(habitus: &MorkHabitus, actor: &ActorState, at: VoxelPos) -> bool {
    let [x, y, z] = to_centre(&actor.position, at);
    let gap = [x, y - habitus.eye_height, z].map(|centre| (centre.abs() - HALF_VOXEL).max(0.0));
    gap.iter().map(|gap| gap * gap).sum::<f32>() <= habitus.reach * habitus.reach
}

/// Whether the box of an actor of `habitus` whose feet are at `feet` and the voxel share any room.
pub fn stands_in(habitus: &MorkHabitus, feet: &MorkPosition, at: VoxelPos) -> bool {
    stands_within(habitus, feet, at, 0.0)
}

/// Whether the voxel and the box of an actor of `habitus` whose feet are at `feet`, grown by `margin`
/// metres on every side, share any room: where the actor may stand or may have stood within a time
/// that carries it `margin` metres, which is what a client that sees it only as it was told asks.
pub fn stands_within(habitus: &MorkHabitus, feet: &MorkPosition, at: VoxelPos, margin: f32) -> bool {
    let [x, y, z] = to_centre(feet, at);
    let across = habitus.radius + HALF_VOXEL + margin;
    x.abs() < across && z.abs() < across && y + HALF_VOXEL + margin > 0.0 && y - HALF_VOXEL - margin < habitus.height
}

/// Where the eyes of an actor of `habitus` whose feet are at `feet` are; `None` past the world's last
/// chunk.
pub fn eyes(habitus: &MorkHabitus, feet: &MorkPosition) -> Option<MorkPosition> {
    feet.moved([0.0, habitus.eye_height, 0.0])
}

/// What an actor of `habitus` whose feet are at `feet` aims at, looking along `look` from its eyes as
/// far as it reaches, in a world whose voxels `block` reads and `table` says what they are: the
/// aim a client builds by and the server judges a build by. It offers no voxel to place in where
/// the actor stands, which the rules refuse a block.
pub fn aim_from(
    habitus: &MorkHabitus,
    table: &MorkBlockTable,
    feet: &MorkPosition,
    look: Look,
    block: impl Fn(VoxelPos) -> Option<MorkBlockId>,
) -> Option<Aim> {
    let aimed = aim(&eyes(habitus, feet)?, look, habitus.reach, table, block)?;
    Some(Aim { before: aimed.before.filter(|&at| !stands_in(habitus, feet, at)), ..aimed })
}

/// The voxels that share a face with one, as offsets from it.
const SIDES: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

/// The block `actor`'s `build` leaves in its voxel, `actor` being of `habitus`, or why it changes
/// nothing, in a world whose voxels `block` reads, `None` for one that is not held, and `table`
/// says what they are, and where the `actors` stand, each with its habitus, the actor itself among
/// them. Every rule of building is here. What is in the voxel is judged first, and then whether the
/// actor's aim along the build's look meets it, which is the one walk of the world, and which
/// decides alone whether the actor reaches it.
pub fn judge<'a>(
    habitus: &MorkHabitus,
    table: &MorkBlockTable,
    build: Build,
    actor: &ActorState,
    block: impl Fn(VoxelPos) -> Option<MorkBlockId>,
    mut actors: impl Iterator<Item = (&'a MorkHabitus, &'a ActorState)>,
) -> Result<MorkBlockId, Denied> {
    let at = build.at();
    // A voxel past the actor's reach is out of it, whatever else would be said of it.
    let unless_too_far = |reason| if reaches(habitus, actor, at) { reason } else { Denied::OutOfReach };
    if let Build::Place { block, .. } = build
        && !table.placeable(block)
    {
        return Err(Denied::Unplaceable);
    }
    let is_solid = |id| table.solid(id);
    let current = block(at).ok_or_else(|| unless_too_far(Denied::NotHeld))?;
    let aimed = || aim_from(habitus, table, &actor.position, build.look(), &block);
    match build {
        Build::Break { .. } if !is_solid(current) => Err(Denied::Empty),
        Build::Break { .. } if aimed().is_some_and(|aim| aim.hit == at) => Ok(AIR),
        Build::Place { .. } if is_solid(current) => Err(Denied::Taken),
        Build::Place { .. } if actors.any(|(habitus, other)| stands_in(habitus, &other.position, at)) => {
            Err(Denied::Occupied)
        }
        Build::Place { .. } if !SIDES.iter().any(|side| block(beside(at, *side)).is_some_and(is_solid)) => {
            Err(Denied::Floating)
        }
        Build::Place { block, .. } if aimed().is_some_and(|aim| aim.before == Some(at)) => Ok(block),
        Build::Break { .. } | Build::Place { .. } => Err(unless_too_far(Denied::Unseen)),
    }
}

/// The voxel `side` away from `at`.
fn beside(at: VoxelPos, [x, y, z]: [i32; 3]) -> VoxelPos {
    VoxelPos::new(at.x.wrapping_add(x), at.y.wrapping_add(y), at.z.wrapping_add(z))
}

/// What a line of sight ends at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aim {
    /// The first voxel on the line that holds a block: what a break takes.
    pub hit: VoxelPos,
    /// The voxel the line left to enter it, where a block placed against the face seen would go;
    /// `None` when the line starts inside the block, or, for an actor's aim, where it stands.
    pub before: Option<VoxelPos>,
    /// The way the side of the block that the line entered by faces, one voxel out of it: the side a
    /// block would be placed against, room for one or not; `None` when the line starts inside the block.
    pub side: Option<[i32; 3]>,
    /// The look the line was walked along, which a build aimed by it carries.
    pub look: Look,
}

impl Aim {
    /// The build that breaks what is aimed at.
    pub const fn breaking(&self) -> Build {
        Build::Break { at: self.hit, look: self.look }
    }

    /// The build that places `block` against what is aimed at, where there is room for it.
    pub fn placing(&self, block: MorkBlockId) -> Option<Build> {
        self.before.map(|at| Build::Place { at, block, look: self.look })
    }
}

/// The first block within `reach` metres of `from` along `look`, in a world whose voxels `block`
/// reads, `None` for one that is not held, and `table` says what they are: a block that stops an
/// actor stops the line. Nothing is aimed at past a voxel that is not held.
pub fn aim(
    from: &MorkPosition,
    look: Look,
    reach: f32,
    table: &MorkBlockTable,
    block: impl Fn(VoxelPos) -> Option<MorkBlockId>,
) -> Option<Aim> {
    let direction = look.direction();
    let length = direction.iter().map(|part| part * part).sum::<f32>().sqrt();
    if !(reach.is_finite() && from.is_valid()) {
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
    let (mut before, mut side) = (None, None);
    loop {
        let at = VoxelPos::new(voxel[0], voxel[1], voxel[2]);
        if table.solid(block(at)?) {
            return Some(Aim { hit: at, before, side, look });
        }
        let axis = (0..3).min_by(|&a, &b| next[a].total_cmp(&next[b])).expect("three axes");
        if next[axis] > reach {
            return None;
        }
        voxel[axis] = voxel[axis].wrapping_add(step[axis]);
        next[axis] += apart[axis];
        before = Some(at);
        side = Some(std::array::from_fn(|along| if along == axis { -step[axis] } else { 0 }));
    }
}

/// The most voxels one faceted build may change: the primary target plus up to 6 owned slivers on
/// a dig, or the placed block plus up to 2 unmarked filled voxels made whole on a place.
pub const MAX_EDIT_VOXELS: usize = 7;

/// The most distinct chunks one faceted build may touch: a voxel and its 6 face neighbours span at
/// most 4 chunks (its own plus at most one along each axis).
pub const MAX_EDIT_CHUNKS: usize = 4;

/// One voxel mutation emitted by [`plan_faceted`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoxelEdit {
    pub at: VoxelPos,
    pub voxel: Voxel,
}

/// Deterministic multi-voxel plan produced by [`plan_faceted`]: the first `len` slots of `edits`
/// hold `Some(VoxelEdit)` (at most [`MAX_EDIT_VOXELS`], spanning at most [`MAX_EDIT_CHUNKS`]
/// chunks); the remaining slots are `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditPlan {
    pub edits: [Option<VoxelEdit>; MAX_EDIT_VOXELS],
    pub len: u8,
}

impl EditPlan {
    /// Iterates the planned edits in order.
    pub fn iter(&self) -> impl Iterator<Item = VoxelEdit> + '_ {
        self.edits[..usize::from(self.len)].iter().flatten().copied()
    }

    /// Whether the plan contains no edits.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// What an actor of `habitus` whose feet are at `feet` aims at along `look` on faceted ground
/// (`ground`, with voxel words read by `voxel` and block flags from `table`).
///
/// Returns `None` when nothing solid or faceted is hit within `habitus.reach`, or if the ray
/// enters an unheld chunk before hitting anything. `Aim::before` is `None` when the ray starts
/// inside ground/solid or where `before` overlaps the actor's box.
///
/// Commit 0 stub: leaves out facet ray intersection and returns `None`; Line C replaces it.
pub fn aim_faceted(
    _habitus: &MorkHabitus,
    _table: &MorkBlockTable,
    _feet: &MorkPosition,
    _look: Look,
    _ground: &impl facets::Ground,
    _voxel: impl Fn(VoxelPos) -> Option<Voxel>,
) -> Option<Aim> {
    None
}

/// Judges and expands `actor`'s `build` on faceted ground into up to [`MAX_EDIT_VOXELS`] atomic
/// voxel writes (clearing owned slivers on dig; making unmarked natural ground whole on place).
///
/// Both server and client call this pure function so both apply identical edits across chunk
/// borders. `voxel` returns `None` for voxels whose chunk is not held; `actors` yields every actor
/// (including `actor` itself) to test against placement overlap.
///
/// Commit 0 stub: leaves out faceted rules and returns `Err(Denied::Unseen)`; Line C replaces it.
pub fn plan_faceted<'a>(
    _habitus: &MorkHabitus,
    _table: &MorkBlockTable,
    _build: Build,
    _actor: &ActorState,
    _ground: &impl facets::Ground,
    _voxel: impl Fn(VoxelPos) -> Option<Voxel>,
    _actors: impl Iterator<Item = (&'a MorkHabitus, &'a ActorState)>,
) -> Result<EditPlan, Denied> {
    Err(Denied::Unseen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::{test_block, test_habitus, test_shared};

    fn table() -> MorkBlockTable {
        test_shared().table()
    }

    fn brick() -> MorkBlockId {
        test_block("brick")
    }

    /// The test content pack's player, reaching 4 m.
    fn habitus() -> MorkHabitus {
        MorkHabitus { reach: 4.0, ..test_habitus() }
    }

    /// The test content pack's crawler, shorter than the player.
    fn crawler() -> MorkHabitus {
        test_shared().actors.kinds["mork.test:crawler"].habitus
    }

    /// An actor standing on the low corner of the voxel `feet`.
    fn standing_at(feet: [i32; 3]) -> ActorState {
        let centre = MorkPosition::of_voxel_centre(feet);
        ActorState { position: centre.moved([-HALF_VOXEL; 3]).expect("near"), ..ActorState::default() }
    }

    /// A world that is air but for the voxels named.
    fn world(solid: &[[i32; 3]]) -> impl Fn(VoxelPos) -> Option<MorkBlockId> {
        move |at| Some(if solid.contains(&[at.x, at.y, at.z]) { test_block("stone") } else { AIR })
    }

    fn look(direction: [f32; 3]) -> Look {
        Look::along(direction).expect("a direction")
    }

    fn voxel([x, y, z]: [i32; 3]) -> VoxelPos {
        VoxelPos::new(x, y, z)
    }

    /// The look from the eyes of the actor standing at the origin toward the point `towards` of the
    /// way from the middle of the voxel `from` to the middle of `to`.
    fn toward(from: [i32; 3], to: [i32; 3], towards: f32) -> Look {
        let eye = eyes(&habitus(), &standing_at([0, 0, 0]).position).expect("in the world");
        let (from, to) = (MorkPosition::of_voxel_centre(from), MorkPosition::of_voxel_centre(to));
        let point = from.moved(from.to(&to).map(|part| part * towards)).expect("near");
        look(eye.to(&point))
    }

    /// A break of `at`, aimed at its middle.
    fn breaking(at: [i32; 3]) -> Build {
        Build::Break { at: voxel(at), look: toward(at, at, 0.0) }
    }

    /// A break of `at`, aimed along `direction`.
    fn breaking_along(at: [i32; 3], direction: [f32; 3]) -> Build {
        Build::Break { at: voxel(at), look: look(direction) }
    }

    /// A placing at `at`, aimed just inside the middle of the face of `against` that looks onto it.
    fn placing(at: [i32; 3], against: [i32; 3]) -> Build {
        Build::Place { at: voxel(at), block: brick(), look: toward(against, at, 0.49) }
    }

    /// What the actor standing at the origin makes of `build` in a world of air but for `solid`,
    /// with the `others` standing where they do, each of its habitus.
    fn judged(build: Build, solid: &[[i32; 3]], others: &[(MorkHabitus, ActorState)]) -> Result<MorkBlockId, Denied> {
        let (habitus, actor) = (habitus(), standing_at([0, 0, 0]));
        let standing =
            std::iter::once((&habitus, &actor)).chain(others.iter().map(|(habitus, state)| (habitus, state)));
        judge(&habitus, &table(), build, &actor, world(solid), standing)
    }

    #[test]
    fn a_look_points_as_its_direction_does_and_none_points_nowhere() {
        for direction in [[0.0, 0.0, 1.0], [-0.89, 0.15, 2.75], [1e-3, -1.0, 0.0], [3.0, 4.0, -12.0]] {
            let length = direction.iter().map(|part| part * part).sum::<f32>().sqrt();
            let made = look(direction);
            let made_length = made.direction().iter().map(|part| part * part).sum::<f32>().sqrt();
            for (part, made) in direction.iter().zip(made.direction()) {
                assert!((part / length - made / made_length).abs() < 1e-4, "{direction:?} as {made:?}");
            }
            assert_eq!(Look::new(made.parts()), Some(made), "what a wire carries is the look sent");
        }
        assert_eq!(Look::along([0.0; 3]), None);
        assert_eq!(Look::along([f32::NAN, 0.0, 1.0]), None);
        assert_eq!(Look::along([f32::INFINITY, 0.0, 1.0]), None);
        assert_eq!(Look::new([0; 3]), None);
    }

    #[test]
    fn a_block_within_reach_breaks_and_one_past_it_does_not() {
        // The eyes are 1.6 m up, in the fourth voxel; the reach is 4 m, eight voxels, to a voxel's near face.
        assert_eq!(judged(breaking_along([0, 3, 8], [0.0, 0.0, 1.0]), &[[0, 3, 8]], &[]), Ok(AIR));
        assert_eq!(judged(breaking_along([0, 3, 9], [0.0, 0.0, 1.0]), &[[0, 3, 9]], &[]), Err(Denied::OutOfReach));
        let behind = breaking_along([0, 3, -8], [0.0, 0.0, -1.0]);
        assert_eq!(judged(behind, &[[0, 3, -8]], &[]), Ok(AIR), "behind as well as ahead");
        // Measured from the eyes: 1.6 m and 2.4 below the feet.
        assert_eq!(judged(breaking_along([0, -5, 0], [0.0, -1.0, 0.0]), &[[0, -5, 0]], &[]), Ok(AIR));
        let below = breaking_along([0, -6, 0], [0.0, -1.0, 0.0]);
        assert_eq!(judged(below, &[[0, -6, 0]], &[]), Err(Denied::OutOfReach));
    }

    #[test]
    fn a_reach_holds_across_a_chunk_border() {
        let actor = standing_at([15, 0, -1]);
        let reached = |x, z| reaches(&habitus(), &actor, VoxelPos::new(x, 3, z));
        assert!(reached(23, -1) && !reached(24, -1));
        assert!(reached(15, -10) && !reached(15, -11));
    }

    #[test]
    fn breaking_wants_a_block_and_placing_wants_room_and_a_block_it_can_place() {
        let (ahead, wall) = ([0, 3, 4], [0, 3, 5]);
        assert_eq!(judged(breaking(ahead), &[], &[]), Err(Denied::Empty));
        assert_eq!(judged(breaking(ahead), &[ahead], &[]), Ok(AIR));
        assert_eq!(judged(placing(ahead, wall), &[wall], &[]), Ok(brick()));
        assert_eq!(judged(placing(ahead, wall), &[ahead, wall], &[]), Err(Denied::Taken));
        let actor = standing_at([0, 0, 0]);
        let habitus = habitus();
        let unheld =
            judge(&habitus, &table(), placing(ahead, wall), &actor, |_| None, std::iter::once((&habitus, &actor)));
        assert_eq!(unheld, Err(Denied::NotHeld));
        let far =
            judge(&habitus, &table(), breaking([0, 3, 40]), &actor, |_| None, std::iter::once((&habitus, &actor)));
        assert_eq!(far, Err(Denied::OutOfReach), "held or not, a voxel past the reach is out of it");
        let past = MorkBlockId::try_from(table().kinds).expect("few kinds");
        for block in [AIR, test_block("mist"), past] {
            let place = Build::Place { at: voxel(ahead), block, look: placing(ahead, wall).look() };
            assert_eq!(judged(place, &[wall], &[]), Err(Denied::Unplaceable), "block {block}");
        }
    }

    #[test]
    fn no_block_is_placed_where_an_actor_stands() {
        // The actor's own box: 0.3 m each side of the voxel corner it stands on, 1.8 m tall.
        assert_eq!(judged(placing([0, 0, 0], [0, -1, 0]), &[[0, -1, 0]], &[]), Err(Denied::Occupied));
        let head = placing([-1, 3, -1], [-1, 3, -2]);
        assert_eq!(judged(head, &[[-1, 3, -2]], &[]), Err(Denied::Occupied), "its head, the other side");
        assert_eq!(judged(placing([0, 4, 0], [0, 5, 0]), &[[0, 5, 0]], &[]), Ok(brick()), "above its head");
        assert_eq!(judged(placing([0, -1, 0], [0, -2, 0]), &[[0, -2, 0]], &[]), Ok(brick()), "what it stands on");
        assert_eq!(judged(placing([1, 0, 0], [1, -1, 0]), &[[1, -1, 0]], &[]), Ok(brick()), "beside it");
        let other = (habitus(), standing_at([0, 0, 4]));
        let on_other = placing([0, 1, 4], [0, 0, 4]);
        assert_eq!(judged(on_other, &[[0, 0, 4]], &[other]), Err(Denied::Occupied), "another actor's box");
        assert_eq!(judged(breaking([0, 1, 4]), &[[0, 1, 4]], &[other]), Ok(AIR));
        // Each actor's box is its own kind's: over a crawler's head is where a player's would be.
        let over = placing([0, 2, 4], [0, 2, 5]);
        assert_eq!(judged(over, &[[0, 2, 5]], &[(habitus(), other.1)]), Err(Denied::Occupied));
        assert_eq!(judged(over, &[[0, 2, 5]], &[(crawler(), other.1)]), Ok(brick()), "over a crawler's head");
    }

    #[test]
    fn a_box_grown_by_a_margin_shares_room_with_a_voxel_the_box_alone_does_not() {
        // The test player's box is 0.3 m each side of the voxel corner it stands on, 1.8 m tall.
        let (habitus, feet) = (habitus(), standing_at([0, 0, 0]).position);
        let beside = |x: i32| voxel([x, 1, 0]);
        assert!(stands_in(&habitus, &feet, beside(0)));
        assert!(!stands_in(&habitus, &feet, beside(1)), "the voxel next to it is clear of the box");
        assert_eq!(stands_within(&habitus, &feet, beside(1), 0.0), stands_in(&habitus, &feet, beside(1)));
        assert!(!stands_within(&habitus, &feet, beside(1), 0.1), "a tenth of a metre falls short of it");
        assert!(stands_within(&habitus, &feet, beside(1), 0.3), "a third of a metre reaches it");
        assert!(!stands_within(&habitus, &feet, beside(3), 0.3), "and no further");
        assert!(stands_within(&habitus, &feet, beside(3), 1.3), "a metre and a third does");
        // Along z as along x.
        assert!(!stands_within(&habitus, &feet, voxel([0, 1, 1]), 0.1), "a tenth of a metre falls short along z");
        assert!(stands_within(&habitus, &feet, voxel([0, 1, 1]), 0.3), "a third of a metre reaches along z");
        // Above the head, and below the feet, the box grows as it does across.
        let above = |y: i32| voxel([0, y, 0]);
        assert!(!stands_in(&habitus, &feet, above(4)), "above its head");
        assert!(stands_within(&habitus, &feet, above(4), 0.5));
        assert!(!stands_in(&habitus, &feet, above(-1)), "below its feet");
        assert!(stands_within(&habitus, &feet, above(-1), 0.5));
    }

    #[test]
    fn an_aim_offers_no_room_to_place_where_the_actor_stands() {
        let actor = standing_at([0, 0, 0]);
        let down = aim_from(&habitus(), &table(), &actor.position, look([0.0, -1.0, 0.0]), world(&[[0, -1, 0]]));
        let down = down.expect("the ground");
        assert_eq!((down.hit, down.before), (voxel([0, -1, 0]), None));
        assert_eq!(down.placing(brick()), None);
        let floor: Vec<[i32; 3]> = (0..8).map(|z| [0, -1, z]).collect();
        let ahead = aim_from(&habitus(), &table(), &actor.position, look([0.0, -1.0, 2.0]), world(&floor));
        assert_eq!(ahead.and_then(|aim| aim.before), Some(voxel([0, 0, 6])), "clear of its box");
    }

    #[test]
    fn a_block_is_broken_along_a_look_that_meets_it_first() {
        assert_eq!(judged(breaking([0, 3, 6]), &[[0, 3, 6], [0, 3, 5]], &[]), Err(Denied::Unseen));
        // A wall two columns wide hides the block behind its far end.
        let wall = [[0, 2, 5], [0, 3, 5], [0, 4, 5], [1, 2, 5], [1, 3, 5], [1, 4, 5]];
        let behind = [1, 3, 6];
        let with = |solid: &[[i32; 3]]| [solid, &[behind]].concat();
        assert_eq!(judged(breaking(behind), &with(&wall), &[]), Err(Denied::Unseen));
        // With only its far column standing, a look past the wall's end meets the block's side, and
        // one at the block's middle still meets the wall.
        let past_the_end = Build::Break { at: voxel(behind), look: toward([0, 3, 6], behind, 0.52) };
        assert_eq!(judged(past_the_end, &with(&wall[3..]), &[]), Ok(AIR));
        assert_eq!(judged(breaking(behind), &with(&wall[3..]), &[]), Err(Denied::Unseen));
        // Met over a block in front of it, on its top alone.
        let over = Build::Break { at: voxel([0, 1, 3]), look: toward([0, 1, 3], [0, 2, 3], 0.4) };
        assert_eq!(judged(over, &[[0, 1, 2], [-1, 1, 2], [0, 1, 3]], &[]), Ok(AIR));
        // A look that meets another block than the one named.
        let elsewhere = breaking_along([0, 3, 4], [1.0, 0.0, 0.0]);
        assert_eq!(judged(elsewhere, &[[0, 3, 4], [2, 3, 0]], &[]), Err(Denied::Unseen));
    }

    #[test]
    fn a_block_the_eyes_are_inside_is_broken() {
        assert_eq!(judged(breaking([0, 3, 0]), &[[0, 3, 0], [0, 3, 1]], &[]), Ok(AIR));
    }

    #[test]
    fn a_placed_block_rests_on_the_face_its_look_meets() {
        let (at, ahead) = ([0, 3, 4], [0, 3, 5]);
        assert_eq!(judged(placing(at, ahead), &[], &[]), Err(Denied::Floating));
        assert_eq!(judged(placing(at, ahead), &[ahead], &[]), Ok(brick()), "against the face ahead");
        assert_eq!(judged(placing(at, [0, 2, 4]), &[[0, 2, 4]], &[]), Ok(brick()), "on the block below, its top met");
        // The face it would rest against looks away from the eyes.
        assert_eq!(judged(placing(at, [0, 3, 3]), &[[0, 3, 3]], &[]), Err(Denied::Unseen));
        // The face looks at the eyes, but a block between hides it.
        let between = [ahead, [0, 3, 2], [0, 2, 2], [0, 4, 2]];
        assert_eq!(judged(placing(at, ahead), &between, &[]), Err(Denied::Unseen));
        // A look that meets the block beside it on another face.
        let up = Build::Place { at: voxel(at), block: brick(), look: look([0.0, 1.0, 0.0]) };
        assert_eq!(judged(up, &[ahead, [0, 5, 0]], &[]), Err(Denied::Unseen));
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
        let habitus = habitus();
        // A floor, and a wall with a hole in it: whatever the eyes meet they may break or build against.
        let mut solid: Vec<[i32; 3]> = (-8..=8).flat_map(|x| (-8..=8).map(move |z| [x, -1, z])).collect();
        solid.extend((-8..=8).flat_map(|x| (0..=8).map(move |y| [x, y, 5])).filter(|&at| at != [1, 3, 5]));
        let looks = (-6..=6_i16).flat_map(|x| (-6..=3_i16).map(move |y| [0.2 * f32::from(x), 0.2 * f32::from(y), 1.0]));
        let mut aimed = 0;
        for direction in looks.chain([[0.3, -1.0, 0.1], [-0.5, -1.0, -0.4], [0.0, -1.0, 0.0]]) {
            let Some(hit) = aim_from(&habitus, &table(), &actor.position, look(direction), world(&solid)) else {
                continue;
            };
            aimed += 1;
            let judged =
                |build| judge(&habitus, &table(), build, &actor, world(&solid), std::iter::once((&habitus, &actor)));
            assert_eq!(judged(hit.breaking()), Ok(AIR), "breaking along {direction:?}");
            if let Some(place) = hit.placing(brick()) {
                assert_eq!(judged(place), Ok(brick()), "placing along {direction:?}");
            }
        }
        assert!(aimed > 40, "only {aimed} aims met a block");
    }

    #[test]
    fn a_face_seen_in_a_strip_is_aimed_at_and_built_against() {
        // A sampled line of sight missed this block's face, which the look meets past the nearer one.
        let habitus = habitus();
        let feet = MorkPosition::of_voxel_centre([0, 0, 0]).moved([0.15, -HALF_VOXEL, 0.0]).expect("near");
        let actor = ActorState { position: feet, ..ActorState::default() };
        let solid = [[-1, 3, 6], [0, 3, 3]];
        let aimed = aim_from(&habitus, &table(), &feet, look([-0.89, 0.15, 2.75]), world(&solid)).expect("a block");
        assert_eq!(aimed.hit, voxel([-1, 3, 6]));
        let judged =
            |build| judge(&habitus, &table(), build, &actor, world(&solid), std::iter::once((&habitus, &actor)));
        assert_eq!(judged(aimed.breaking()), Ok(AIR));
        assert_eq!(judged(aimed.placing(brick()).expect("room")), Ok(brick()));
    }

    #[test]
    fn a_line_of_sight_ends_at_the_first_block_and_names_the_voxel_before_it() {
        let eye = MorkPosition::of_voxel_centre([0, 3, 0]);
        let z = look([0.0, 0.0, 1.0]);
        let ahead = aim(&eye, z, 4.0, &table(), world(&[[0, 3, 5], [0, 3, 6]])).expect("a block ahead");
        assert_eq!(
            ahead,
            Aim { hit: voxel([0, 3, 5]), before: Some(voxel([0, 3, 4])), side: Some([0, 0, -1]), look: z }
        );
        let down = aim(&eye, look([0.0, -2.0, 0.0]), 4.0, &table(), world(&[[0, -1, 0]])).expect("the ground");
        assert_eq!((down.hit, down.before), (voxel([0, -1, 0]), Some(voxel([0, 0, 0]))));
        // Along a diagonal the voxel before is the one the line entered through a face from.
        let across = aim(&eye, look([1.0, 0.0, 0.9]), 4.0, &table(), world(&[[2, 3, 2]])).expect("a block across");
        assert_eq!((across.hit, across.before), (voxel([2, 3, 2]), Some(voxel([2, 3, 1]))));
    }

    #[test]
    fn a_line_of_sight_names_the_side_it_enters_a_block_by() {
        let eye = MorkPosition::of_voxel_centre([0, 3, 0]);
        for side in SIDES {
            // Slanted, so that the line crosses faces of the other axes on its way.
            let direction = side.map(|out| if out == 0 { 0.3 } else { -f32::from(i8::try_from(out).expect("a unit")) });
            let wall = |at: VoxelPos| {
                let from_eye = [at.x, at.y - 3, at.z];
                let beyond: i32 = from_eye.iter().zip(side).map(|(from, out)| -from * out).sum();
                Some(if beyond >= 3 { brick() } else { AIR })
            };
            let aimed = aim(&eye, look(direction), 4.0, &table(), wall).expect("the wall");
            assert_eq!(aimed.side, Some(side));
            assert_eq!(aimed.before, Some(beside(aimed.hit, side)));
        }
        // The ground under the actor's own feet has its side, though no room for a block.
        let feet = MorkPosition::of_voxel_centre([0, 0, 0]).moved([0.0, -HALF_VOXEL, 0.0]).expect("near");
        let under = aim_from(&habitus(), &table(), &feet, look([0.0, -1.0, 0.0]), world(&[[0, -1, 0]]));
        let under = under.expect("the ground");
        assert_eq!((under.before, under.side), (None, Some([0, 1, 0])));
    }

    #[test]
    fn a_line_of_sight_reaches_as_far_as_the_actor_does_and_no_farther() {
        // From a voxel's middle, the near face of the eighth voxel on is 3.75 m off and the ninth's 4.25.
        let eye = MorkPosition::of_voxel_centre([0, 3, 0]);
        let back = look([0.0, 0.0, -1.0]);
        assert!(aim(&eye, back, 4.0, &table(), world(&[[0, 3, -8]])).is_some());
        assert_eq!(aim(&eye, back, 4.0, &table(), world(&[[0, 3, -9]])), None);
        assert_eq!(aim(&eye, look([0.0, 1.0, 0.0]), 4.0, &table(), world(&[])), None, "nothing there");
    }

    #[test]
    fn what_a_line_of_sight_hits_is_within_the_reach_the_server_judges_by() {
        let actor = standing_at([0, 0, 0]);
        let habitus = habitus();
        let wall: Vec<[i32; 3]> = (-12..=12).flat_map(|x| (-12..=12).map(move |y| [x, y, 7])).collect();
        for (x, y) in [(0.0, 0.0), (0.4, 0.2), (-0.9, 0.5), (0.7, -0.6), (1.2, 0.1)] {
            if let Some(aimed) = aim_from(&habitus, &table(), &actor.position, look([x, y, 1.0]), world(&wall)) {
                assert!(reaches(&habitus, &actor, aimed.hit), "the block hit along ({x}, {y}, 1)");
                assert!(reaches(&habitus, &actor, aimed.before.expect("seen from outside")));
            }
        }
        assert!(aim_from(&habitus, &table(), &actor.position, look([0.0, 0.0, 1.0]), world(&wall)).is_some());
        let slant = aim_from(&habitus, &table(), &actor.position, look([1.2, 0.1, 1.0]), world(&wall));
        assert_eq!(slant, None, "too far along the slant");
    }

    #[test]
    fn a_line_of_sight_stops_at_what_is_not_held_and_starts_inside_a_block_it_stands_in() {
        let eye = MorkPosition::of_voxel_centre([0, 3, 0]);
        let z = look([0.0, 0.0, 1.0]);
        let unheld = |at: VoxelPos| (at.z < 2).then_some(AIR);
        assert_eq!(aim(&eye, z, 4.0, &table(), unheld), None);
        let inside = aim(&eye, z, 4.0, &table(), world(&[[0, 3, 0]])).expect("the block it is in");
        assert_eq!(inside, Aim { hit: voxel([0, 3, 0]), before: None, side: None, look: z });
    }
}
