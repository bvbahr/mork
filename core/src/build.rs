//! Breaking and placing blocks: what an actor may change of the world, as pure functions of the
//! actor, the voxel and what is there. Every actor builds by these rules (D-PEN2IMC2LDAPWBO2), and
//! they let it take any block away; what gives way to a zombie's hits is the server's to say. They
//! live in the core so that the server judges a build by walking the very ray the client aimed along
//! (D-6YBFH3WEBI7SLHEA), and so that a client can predict what the server will make of an action with
//! the code that decides it (slice 9).

use crate::actors::position::MorkPosition;
use crate::content::MorkHabitus;
use crate::movement::facets::ray::{self, CombinedCast, HitKind};
use crate::movement::{ActorState, facets};
use crate::world::block::{AIR, MorkBlockId, MorkBlockTable};
use crate::world::coords::{CHUNK_EDGE_METRES, ChunkPos, ColumnPos, EDGE, VOXEL_METRES, VoxelPos, local_xyz};
use crate::world::ground::{self, SLIVER_SIDES, SliverOwner};
use crate::world::plants::{Plant, PlantId, PlantKind, PlantRules};
use crate::world::voxel::{PLAYER_WORK, Voxel};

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
    /// Strikes a standing plant unarmed on faceted ground.
    StrikePlant { plant: PlantId, look: Look },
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
            Self::Break { .. } | Self::StrikePlant { .. } => BuildKind::Break,
            Self::Place { .. } => BuildKind::Place,
        }
    }

    /// The voxel it changes (for `StrikePlant`, packs `(column.x, cell, column.z)`).
    pub const fn at(&self) -> VoxelPos {
        match *self {
            Self::Break { at, .. } | Self::Place { at, .. } => at,
            Self::StrikePlant { plant, .. } => VoxelPos::new(plant.column.x, plant.cell as i32, plant.column.z),
        }
    }

    /// The standing plant it strikes, if any.
    pub const fn plant(&self) -> Option<PlantId> {
        match *self {
            Self::StrikePlant { plant, .. } => Some(plant),
            Self::Break { .. } | Self::Place { .. } => None,
        }
    }

    /// The look it was aimed along.
    pub const fn look(&self) -> Look {
        match *self {
            Self::Break { look, .. } | Self::Place { look, .. } | Self::StrikePlant { look, .. } => look,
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
    if matches!(build, Build::StrikePlant { .. }) {
        return Err(Denied::Empty);
    }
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
        Build::Break { .. } | Build::Place { .. } | Build::StrikePlant { .. } => Err(unless_too_far(Denied::Unseen)),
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
    /// Inclusive low voxel offset from `hit` of what breaking `hit` takes away (`expand_dig_faceted`),
    /// `[0; 3]` for a single voxel, or greater than `mark_high` on any axis when digging `hit` is
    /// refused and no outline should be drawn.
    pub mark_low: [i8; 3],
    /// Inclusive high voxel offset from `hit` of what breaking `hit` takes away (`expand_dig_faceted`),
    /// `[0; 3]` for a single voxel, or less than `mark_low` on any axis when digging `hit` is refused.
    pub mark_high: [i8; 3],
    /// Whether the aim outline should also draw through intervening ground so a slope does not hide it.
    pub mark_over: bool,
    /// When `Some`, the ray hit a standing plant strictly ahead of any block; `breaking()` yields
    /// `Build::StrikePlant`, and voxel break/place is suppressed.
    pub plant: Option<PlantId>,
}

impl Aim {
    /// The build that breaks or strikes what is aimed at.
    pub const fn breaking(&self) -> Build {
        match self.plant {
            Some(plant) => Build::StrikePlant { plant, look: self.look },
            None => Build::Break { at: self.hit, look: self.look },
        }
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
            return Some(Aim {
                hit: at,
                before,
                side,
                look,
                mark_low: [0; 3],
                mark_high: [0; 3],
                mark_over: false,
                plant: None,
            });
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

/// Whether the faceted open box of an actor of `habitus` at `feet` shares any volume with voxel
/// `at`'s cube, in whole movement units (`2^-20` m; touching does not overlap).
#[must_use]
pub fn stands_in_faceted(habitus: &MorkHabitus, feet: &MorkPosition, at: VoxelPos) -> bool {
    stands_within_faceted(habitus, feet, at, 0.0)
}

/// Whether the faceted open box of an actor of `habitus` at `feet`, grown by `margin` metres on
/// every side, shares any volume with voxel `at`'s cube, in whole movement units (`2^-20` m).
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "bounded margin rounded up to units")]
pub fn stands_within_faceted(habitus: &MorkHabitus, feet: &MorkPosition, at: VoxelPos, margin: f32) -> bool {
    if !margin.is_finite() || !feet.is_valid() {
        return true;
    }
    let margin_m = f64::from(margin.max(0.0));
    let margin_u = (margin_m * f64::from(facets::METRE)).ceil();
    if margin_u >= (i64::MAX / 4) as f64 {
        return true;
    }
    let margin_u = margin_u as i64;
    let body = facets::BodyBox::new(habitus.radius, habitus.height).at(facets::feet_of(feet));
    let base = ChunkPos::new(feet.chunk[0], feet.chunk[1], feet.chunk[2]).voxel(0);
    let base_v = [base.x, base.y, base.z];
    let at_v = [at.x, at.y, at.z];
    let voxel = i64::from(facets::VOXEL);
    (0..3).all(|axis| {
        let low = i64::from(at_v[axis]) - i64::from(base_v[axis]);
        let v_low = low * voxel;
        let v_high = v_low + voxel;
        i64::from(body.low[axis]) - margin_u < v_high && i64::from(body.high[axis]) + margin_u > v_low
    })
}

/// Local `[x, y, z]` coordinates within its chunk for `at`.
fn local_of(at: VoxelPos) -> [usize; 3] {
    let (x, y, z) = local_xyz(at.index());
    [x, y, z]
}

/// Whether `at` is solid on faceted ground (whole mark, or unmarked natural ground whose middle is
/// filled), or `None` when `at`'s chunk or voxel is not held.
fn solid_faceted(
    at: VoxelPos,
    table: &MorkBlockTable,
    ground: &impl facets::Ground,
    voxel: &impl Fn(VoxelPos) -> Option<Voxel>,
) -> Option<bool> {
    let v = voxel(at)?;
    let chunk = ground.chunk(at.chunk())?;
    Some(match ground::voxel_mark(v, table) {
        Some(facets::Mark::Whole) => true,
        Some(facets::Mark::Nothing) => false,
        None => chunk.filled(local_of(at)),
    })
}

/// Whether `at` is an unmarked natural sliver (natural ground enters the voxel, middle is open),
/// or `None` when `at`'s chunk or voxel is not held.
fn unmarked_sliver(
    at: VoxelPos,
    table: &MorkBlockTable,
    ground: &impl facets::Ground,
    voxel: &impl Fn(VoxelPos) -> Option<Voxel>,
) -> Option<bool> {
    let v = voxel(at)?;
    let chunk = ground.chunk(at.chunk())?;
    Some(ground::voxel_mark(v, table).is_none() && chunk.sliver(local_of(at)))
}

/// Raw placement target derived from a faceted ray hit before actor-overlap filtering: the voxel
/// to place into, the outward face side, and the aimed natural voxel that placing would make whole.
struct PlaceTarget {
    at: Option<VoxelPos>,
    side: Option<[i32; 3]>,
    aimed_ground: Option<VoxelPos>,
}

fn target_from_hit(hit: ray::Hit, is_sliver: bool, ground: &impl facets::Ground) -> Result<PlaceTarget, Denied> {
    let side = match hit.kind {
        HitKind::Inside => None,
        HitKind::Face(side) => Some(side),
        HitKind::Facet(grows) => Some(ray::face_of_gradient(grows)),
    };
    if hit.kind == HitKind::Inside {
        return Ok(PlaceTarget { at: None, side: None, aimed_ground: None });
    }
    if is_sliver {
        // Placing against a sliver claims the sliver's own voxel and makes its owner whole.
        let owner = match ground::sliver_owner(ground, hit.voxel) {
            SliverOwner::Owned(owner) => owner,
            SliverOwner::Unloaded(_) => return Err(Denied::NotHeld),
        };
        let aimed_ground = (owner != hit.voxel).then_some(owner);
        return Ok(PlaceTarget { at: Some(hit.voxel), side, aimed_ground });
    }
    let at = match hit.kind {
        HitKind::Inside => None,
        HitKind::Face(_) => hit.before,
        HitKind::Facet(grows) => Some(beside(hit.voxel, ray::face_of_gradient(grows))),
    };
    Ok(PlaceTarget { at, side, aimed_ground: Some(hit.voxel) })
}

/// Outcome of checking whether a voxel is unmarked filled natural ground.
enum NaturalFill {
    Unheld,
    NotNatural,
    Filled(MorkBlockId),
}

/// Whether making `v` whole on a place would turn an unmarked filled ground voxel solid.
fn unmarked_filled(
    v: VoxelPos,
    table: &MorkBlockTable,
    ground: &impl facets::Ground,
    voxel: &impl Fn(VoxelPos) -> Option<Voxel>,
) -> NaturalFill {
    let Some(ev) = voxel(v) else { return NaturalFill::Unheld };
    let Some(chunk) = ground.chunk(v.chunk()) else { return NaturalFill::Unheld };
    if ground::voxel_mark(ev, table).is_none() && chunk.filled(local_of(v)) {
        NaturalFill::Filled(ev.block())
    } else {
        NaturalFill::NotNatural
    }
}

/// What an actor of `habitus` whose feet are at `feet` aims at along `look` on faceted ground
/// (`ground`, with voxel words read by `voxel` and block flags from `table`).
///
/// Returns `None` when nothing solid or faceted is hit within `habitus.reach`, or if the ray
/// enters an unheld chunk before hitting anything. `Aim::before` is `None` when the ray starts
/// inside ground/solid, when the placement voxel is already solid or outside the world, or where
/// placing (including natural ground it makes whole) would overlap the actor's box.
pub fn aim_faceted(
    habitus: &MorkHabitus,
    table: &MorkBlockTable,
    feet: &MorkPosition,
    look: Look,
    ground: &impl facets::Ground,
    voxel: impl Fn(VoxelPos) -> Option<Voxel>,
) -> Option<Aim> {
    let eye = eyes(habitus, feet)?;
    let hit = match ray::cast_with_plants(&eye, look.parts(), habitus.reach, ground, |at| {
        voxel(at).map(|v| ground::voxel_mark(v, table))
    }) {
        CombinedCast::Plant(ph) => {
            return Some(Aim {
                hit: VoxelPos::new(ph.id.column.x, i32::from(ph.id.cell), ph.id.column.z),
                before: None,
                side: None,
                look,
                mark_low: [1; 3],
                mark_high: [0; 3],
                mark_over: false,
                plant: Some(ph.id),
            });
        }
        CombinedCast::Voxel(hit) => hit,
        CombinedCast::Miss | CombinedCast::Unheld(_) | CombinedCast::UnheldPlant => return None,
    };
    let is_sliver = unmarked_sliver(hit.voxel, table, ground, &voxel)?;
    let (raw_before, side, aimed_ground) = if let Ok(target) = target_from_hit(hit, is_sliver, ground) {
        (target.at, target.side, target.aimed_ground)
    } else {
        // Still return the hit (for breaking/outline) even if a sliver's owner chunk is unloaded.
        let side = match hit.kind {
            HitKind::Inside => None,
            HitKind::Face(side) => Some(side),
            HitKind::Facet(grows) => Some(ray::face_of_gradient(grows)),
        };
        (None, side, None)
    };
    let before = raw_before.filter(|&target| {
        if !target.chunk().in_world() || stands_in_faceted(habitus, feet, target) {
            return false;
        }
        if solid_faceted(target, table, ground, &voxel) == Some(true) {
            return false;
        }
        for extra in [aimed_ground, Some(beside(target, [0, -1, 0]))].into_iter().flatten() {
            if extra != target
                && extra.chunk().in_world()
                && matches!(unmarked_filled(extra, table, ground, &voxel), NaturalFill::Filled(_))
                && stands_in_faceted(habitus, feet, extra)
            {
                return false;
            }
        }
        true
    });
    let (mark_low, mark_high, mark_over) = match expand_dig_faceted(hit.voxel, table, ground, &voxel) {
        Ok(plan) => {
            let (mut low, mut high) = ([0i8; 3], [0i8; 3]);
            for edit in plan.iter() {
                let d = [edit.at.x - hit.voxel.x, edit.at.y - hit.voxel.y, edit.at.z - hit.voxel.z];
                for axis in 0..3 {
                    let off = i8::try_from(d[axis]).expect("expanded dig stays within two voxels of hit");
                    low[axis] = low[axis].min(off);
                    high[axis] = high[axis].max(off);
                }
            }
            (low, high, matches!(hit.kind, HitKind::Facet(_)) || plan.len > 1)
        }
        // Refused dig (e.g. an unheld neighbour chunk): empty range suppresses the dig outline.
        Err(_) => ([1; 3], [0; 3], false),
    };
    Some(Aim { hit: hit.voxel, before, side, look, mark_low, mark_high, mark_over, plant: None })
}

impl EditPlan {
    fn push(&mut self, edit: VoxelEdit) {
        let idx = usize::from(self.len);
        debug_assert!(idx < MAX_EDIT_VOXELS, "edit plan exceeded MAX_EDIT_VOXELS");
        if idx < MAX_EDIT_VOXELS && !self.iter().any(|existing| existing.at == edit.at) {
            self.edits[idx] = Some(edit);
            self.len += 1;
        }
    }
}

/// Judges and expands `actor`'s `build` on faceted ground into up to [`MAX_EDIT_VOXELS`] atomic
/// voxel writes (clearing owned slivers on dig; making unmarked natural ground whole on place).
///
/// Both server and client call this pure function so both apply identical edits across chunk
/// borders. `voxel` returns `None` for voxels whose chunk is not held; `actors` yields every actor
/// (including `actor` itself) to test against placement overlap.
pub fn plan_faceted<'a>(
    habitus: &MorkHabitus,
    table: &MorkBlockTable,
    build: Build,
    actor: &ActorState,
    ground: &impl facets::Ground,
    voxel: impl Fn(VoxelPos) -> Option<Voxel>,
    actors: impl Iterator<Item = (&'a MorkHabitus, &'a ActorState)>,
) -> Result<EditPlan, Denied> {
    if matches!(build, Build::StrikePlant { .. }) {
        return Err(Denied::Unseen);
    }
    let at = build.at();
    let unless_too_far = |reason| if reaches(habitus, actor, at) { reason } else { Denied::OutOfReach };

    if let Build::Place { block, .. } = build
        && !table.placeable(block)
    {
        return Err(Denied::Unplaceable);
    }

    let Some(at_solid) = solid_faceted(at, table, ground, &voxel) else {
        return Err(unless_too_far(Denied::NotHeld));
    };
    let Some(at_sliver) = unmarked_sliver(at, table, ground, &voxel) else {
        return Err(unless_too_far(Denied::NotHeld));
    };

    let cast = || {
        let Some(eye) = eyes(habitus, &actor.position) else {
            return CombinedCast::Miss;
        };
        ray::cast_with_plants(&eye, build.look().parts(), habitus.reach, ground, |p| {
            voxel(p).map(|v| ground::voxel_mark(v, table))
        })
    };

    match build {
        Build::Break { .. } => {
            plan_break_faceted(at, at_solid, at_sliver, table, ground, &voxel, cast, &unless_too_far)
        }
        Build::Place { block, .. } => {
            plan_place_faceted(at, block, at_solid, table, ground, &voxel, cast, &unless_too_far, actors)
        }
        Build::StrikePlant { .. } => Err(Denied::Unseen),
    }
}

/// Whether `plant`'s solid cylinder has any point within `habitus.reach` metres of `eye`.
#[allow(clippy::cast_precision_loss, reason = "chunk-local facet offsets fit cleanly in f64")]
fn reaches_plant(habitus: &MorkHabitus, eye: &MorkPosition, plant: Plant, kind: &PlantKind) -> bool {
    let inv_metre = 1.0_f64 / f64::from(facets::METRE);
    let chunk_u = i64::try_from(EDGE).expect("EDGE fits i64") * i64::from(facets::VOXEL);
    let origin_u = eye.chunk.map(|c| i64::from(c) * chunk_u);
    let [plant_x, plant_z] = plant.centre_units();
    let pcx = (plant_x - origin_u[0]) as f64 * inv_metre;
    let pcz = (plant_z - origin_u[2]) as f64 * inv_metre;
    let base_y = (plant.base_y_units(kind) - origin_u[1]) as f64 * inv_metre;
    let top_y = (plant.top_y_units(kind) - origin_u[1]) as f64 * inv_metre;
    let radius = f64::from(kind.radius_units()) * inv_metre;
    let dx = f64::from(eye.offset[0]) - pcx;
    let dz = f64::from(eye.offset[2]) - pcz;
    let horiz = (dx.hypot(dz) - radius).max(0.0);
    let ey = f64::from(eye.offset[1]);
    let vert = if ey < base_y {
        base_y - ey
    } else if ey > top_y {
        ey - top_y
    } else {
        0.0
    };
    let reach = f64::from(habitus.reach);
    horiz * horiz + vert * vert <= reach * reach
}

/// Whether any plant standing in `column` could lie within `habitus.reach` metres of `eye` on the
/// level plane, using the largest cylinder radius among `rules.kinds`. Checked before looking up
/// `column` so a distant `StrikePlant` cannot queue map squares for arbitrary columns.
#[allow(clippy::cast_precision_loss, reason = "chunk-local column deltas fit cleanly in f64")]
fn reaches_plant_column(habitus: &MorkHabitus, eye: &MorkPosition, column: ColumnPos, rules: &PlantRules) -> bool {
    let max_radius = rules.kinds.iter().map(|kind| kind.radius_units()).max().unwrap_or(0);
    let limit = f64::from(habitus.reach) + f64::from(max_radius) / f64::from(facets::METRE);
    if !(limit.is_finite() && limit >= 0.0) {
        return false;
    }
    let edge = f64::from(CHUNK_EDGE_METRES);
    let min_x = (i64::from(column.x) - i64::from(eye.chunk[0])) as f64 * edge;
    let max_x = min_x + edge;
    let min_z = (i64::from(column.z) - i64::from(eye.chunk[2])) as f64 * edge;
    let max_z = min_z + edge;
    let ex = f64::from(eye.offset[0]);
    let ez = f64::from(eye.offset[2]);
    let dx = if ex < min_x {
        min_x - ex
    } else if ex > max_x {
        ex - max_x
    } else {
        0.0
    };
    let dz = if ez < min_z {
        min_z - ez
    } else if ez > max_z {
        ez - max_z
    } else {
        0.0
    };
    dx <= limit && dz <= limit && dx * dx + dz * dz <= limit * limit
}

/// Validates an unarmed strike against standing plant `plant` along `look` on faceted ground,
/// returning the standing [`Plant`] when the ray meets it first within `habitus.reach`.
pub fn judge_strike_plant(
    habitus: &MorkHabitus,
    table: &MorkBlockTable,
    plant: PlantId,
    look: Look,
    actor: &ActorState,
    ground: &impl facets::Ground,
    voxel: impl Fn(VoxelPos) -> Option<Voxel>,
) -> Result<Plant, Denied> {
    let Some(rules) = ground.plant_rules() else {
        return Err(Denied::Empty);
    };
    let Some(eye) = eyes(habitus, &actor.position) else {
        return Err(Denied::OutOfReach);
    };
    if !reaches_plant_column(habitus, &eye, plant.column, rules) {
        return Err(Denied::OutOfReach);
    }
    let Some(col) = ground.plant_column(plant.column) else {
        return Err(Denied::NotHeld);
    };
    let Some((_, found)) = col.iter(plant.column).find(|&(id, _)| id == plant) else {
        return Err(Denied::Empty);
    };
    let kind = rules.kind(found.kind);
    let unless_too_far = |reason| if reaches_plant(habitus, &eye, found, kind) { reason } else { Denied::OutOfReach };
    match ray::cast_with_plants(&eye, look.parts(), habitus.reach, ground, |p| {
        voxel(p).map(|v| ground::voxel_mark(v, table))
    }) {
        CombinedCast::Plant(hit) if hit.id == plant => Ok(found),
        CombinedCast::Unheld(_) | CombinedCast::UnheldPlant => Err(unless_too_far(Denied::NotHeld)),
        CombinedCast::Voxel(_) | CombinedCast::Plant(_) | CombinedCast::Miss => Err(unless_too_far(Denied::Unseen)),
    }
}

/// Expands a dig of `at` on faceted ground into up to [`MAX_EDIT_VOXELS`] atomic clears: `at` in
/// slot 0, its solid owner when `at` is an unmarked natural sliver, and every owned unmarked
/// neighbour sliver of the dug voxel.
///
/// Both player digs ([`plan_faceted`]) and mob bashing call this so both apply one dig rule.
/// `voxel` returns `None` for voxels whose chunk is not held. Returns `Err(Denied::NotHeld)`
/// whenever `at`, its owner, or any in-world neighbour needed to resolve sliver ownership is not
/// held, refusing the entire dig.
pub fn expand_dig_faceted(
    at: VoxelPos,
    table: &MorkBlockTable,
    ground: &impl facets::Ground,
    voxel: impl Fn(VoxelPos) -> Option<Voxel>,
) -> Result<EditPlan, Denied> {
    let at_sliver = unmarked_sliver(at, table, ground, &voxel).ok_or(Denied::NotHeld)?;
    let dug = if at_sliver {
        match ground::sliver_owner(ground, at) {
            SliverOwner::Owned(owner) => match solid_faceted(owner, table, ground, &voxel) {
                Some(true) => owner,
                Some(false) => at,
                None => return Err(Denied::NotHeld),
            },
            SliverOwner::Unloaded(_) => return Err(Denied::NotHeld),
        }
    } else {
        at
    };

    let cleared = Voxel::new(AIR, PLAYER_WORK).expect("air fits");
    let mut plan = EditPlan::default();
    // Always place `at` in slot 0 so the primary chunk's edit is first, then the owner (if `at`
    // was a sliver) and every owned neighbour sliver of `dug`.
    plan.push(VoxelEdit { at, voxel: cleared });
    plan.push(VoxelEdit { at: dug, voxel: cleared });
    let Some(dug_chunk) = ground.chunk(dug.chunk()) else {
        return Err(Denied::NotHeld);
    };
    if dug_chunk.filled(local_of(dug)) {
        for side in SLIVER_SIDES {
            let n = beside(dug, side);
            if !n.chunk().in_world() {
                continue;
            }
            let Some(is_sliver) = unmarked_sliver(n, table, ground, &voxel) else {
                return Err(Denied::NotHeld);
            };
            if is_sliver {
                match ground::sliver_owner(ground, n) {
                    SliverOwner::Owned(owner) if owner == dug => {
                        plan.push(VoxelEdit { at: n, voxel: cleared });
                    }
                    SliverOwner::Owned(_) => {}
                    SliverOwner::Unloaded(_) => return Err(Denied::NotHeld),
                }
            }
        }
    }
    Ok(plan)
}

#[allow(clippy::too_many_arguments)]
fn plan_break_faceted(
    at: VoxelPos,
    at_solid: bool,
    at_sliver: bool,
    table: &MorkBlockTable,
    ground: &impl facets::Ground,
    voxel: &impl Fn(VoxelPos) -> Option<Voxel>,
    cast: impl FnOnce() -> CombinedCast,
    unless_too_far: &impl Fn(Denied) -> Denied,
) -> Result<EditPlan, Denied> {
    if !at_solid && !at_sliver {
        return Err(Denied::Empty);
    }
    match cast() {
        CombinedCast::Unheld(_) | CombinedCast::UnheldPlant => return Err(unless_too_far(Denied::NotHeld)),
        CombinedCast::Voxel(hit) if hit.voxel == at => {}
        CombinedCast::Miss | CombinedCast::Voxel(_) | CombinedCast::Plant(_) => {
            return Err(unless_too_far(Denied::Unseen));
        }
    }
    expand_dig_faceted(at, table, ground, voxel)
}

#[allow(clippy::too_many_arguments)]
fn plan_place_faceted<'a>(
    at: VoxelPos,
    block: MorkBlockId,
    at_solid: bool,
    table: &MorkBlockTable,
    ground: &impl facets::Ground,
    voxel: &impl Fn(VoxelPos) -> Option<Voxel>,
    cast: impl FnOnce() -> CombinedCast,
    unless_too_far: &impl Fn(Denied) -> Denied,
    mut actors: impl Iterator<Item = (&'a MorkHabitus, &'a ActorState)>,
) -> Result<EditPlan, Denied> {
    if at_solid {
        return Err(Denied::Taken);
    }
    let mut any_solid_neighbour = false;
    let mut any_unheld_neighbour = false;
    for side in SIDES {
        let n = beside(at, side);
        if !n.chunk().in_world() {
            continue;
        }
        match solid_faceted(n, table, ground, voxel) {
            Some(true) => any_solid_neighbour = true,
            Some(false) => {}
            None => any_unheld_neighbour = true,
        }
    }
    if !any_solid_neighbour {
        return Err(if any_unheld_neighbour { Denied::NotHeld } else { Denied::Floating });
    }

    let hit = match cast() {
        CombinedCast::Unheld(_) | CombinedCast::UnheldPlant => return Err(unless_too_far(Denied::NotHeld)),
        CombinedCast::Miss | CombinedCast::Plant(_) => return Err(unless_too_far(Denied::Unseen)),
        CombinedCast::Voxel(hit) => hit,
    };
    let hit_sliver = unmarked_sliver(hit.voxel, table, ground, voxel).ok_or(Denied::NotHeld)?;
    let target = target_from_hit(hit, hit_sliver, ground)?;
    if target.at != Some(at) {
        return Err(unless_too_far(Denied::Unseen));
    }

    let mut plan = EditPlan::default();
    let placed = Voxel::new(block, PLAYER_WORK).expect("placeable fits");
    plan.push(VoxelEdit { at, voxel: placed });
    for extra in [target.aimed_ground, Some(beside(at, [0, -1, 0]))].into_iter().flatten() {
        if extra == at || !extra.chunk().in_world() {
            continue;
        }
        match unmarked_filled(extra, table, ground, voxel) {
            NaturalFill::Unheld => return Err(Denied::NotHeld),
            NaturalFill::NotNatural => {}
            NaturalFill::Filled(existing) => {
                let whole_block = if table.solid(existing) { existing } else { block };
                let whole = Voxel::new(whole_block, PLAYER_WORK).expect("solid fits");
                plan.push(VoxelEdit { at: extra, voxel: whole });
            }
        }
    }

    if actors.any(|(other_habitus, other)| {
        plan.iter().any(|edit| stands_in_faceted(other_habitus, &other.position, edit.at))
    }) {
        return Err(Denied::Occupied);
    }
    Ok(plan)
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
            Aim {
                hit: voxel([0, 3, 5]),
                before: Some(voxel([0, 3, 4])),
                side: Some([0, 0, -1]),
                look: z,
                mark_low: [0; 3],
                mark_high: [0; 3],
                mark_over: false,
                plant: None,
            }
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
        assert_eq!(
            inside,
            Aim {
                hit: voxel([0, 3, 0]),
                before: None,
                side: None,
                look: z,
                mark_low: [0; 3],
                mark_high: [0; 3],
                mark_over: false,
                plant: None,
            }
        );
    }

    mod faceted {
        use std::collections::BTreeMap;

        use super::*;
        use crate::movement::facets::{CELL_VOXELS, ChunkGround, NODES, NODES_A_SIDE};
        use crate::world::ColumnPos;
        use crate::world::chunk::{Blocks, air};

        struct TestGround {
            chunks: BTreeMap<ChunkPos, (ChunkGround, Box<Blocks>)>,
            table: MorkBlockTable,
            rules: Option<crate::world::plants::PlantRules>,
            plants: BTreeMap<ColumnPos, crate::world::plants::ColumnPlants>,
            cold_plants: std::collections::BTreeSet<ColumnPos>,
        }

        impl TestGround {
            fn new(table: &MorkBlockTable) -> Self {
                Self {
                    chunks: BTreeMap::new(),
                    table: *table,
                    rules: None,
                    plants: BTreeMap::new(),
                    cold_plants: std::collections::BTreeSet::new(),
                }
            }

            fn add_chunk(&mut self, pos: ChunkPos, ground_block: MorkBlockId, depth_fn: impl Fn(i32, i32, i32) -> i32) {
                let mut nodes = [0_i16; NODES];
                let base = pos.voxel(0);
                for y in 0..NODES_A_SIDE {
                    for z in 0..NODES_A_SIDE {
                        for x in 0..NODES_A_SIDE {
                            let wx = base.x + i32::try_from(x * CELL_VOXELS).expect("node fits i32");
                            let wy = base.y + i32::try_from(y * CELL_VOXELS).expect("node fits i32");
                            let wz = base.z + i32::try_from(z * CELL_VOXELS).expect("node fits i32");
                            nodes[x + NODES_A_SIDE * (z + NODES_A_SIDE * y)] =
                                i16::try_from(depth_fn(wx, wy, wz)).expect("depth fits i16");
                        }
                    }
                }
                let cg = ChunkGround::new(nodes);
                let mut blocks = air();
                for idx in 0..blocks.len() {
                    let (lx, ly, lz) = local_xyz(idx);
                    if cg.filled([lx, ly, lz]) {
                        blocks[idx] = Voxel::bare(ground_block).expect("fits");
                    }
                }
                let cg = ground::chunk_ground_from(nodes, &blocks, &self.table);
                self.chunks.insert(pos, (cg, blocks));
            }

            fn set_voxel(&mut self, at: VoxelPos, v: Voxel) {
                let (cg, blocks) = self.chunks.get_mut(&at.chunk()).expect("chunk held");
                blocks[at.index()] = v;
                let (lx, ly, lz) = local_xyz(at.index());
                cg.set_mark([lx, ly, lz], ground::voxel_mark(v, &self.table));
            }

            fn apply(&mut self, plan: &EditPlan) {
                for edit in plan.iter() {
                    self.set_voxel(edit.at, edit.voxel);
                }
            }

            fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
                self.chunks.get(&at.chunk()).map(|(_, blocks)| blocks[at.index()])
            }
        }

        impl facets::Ground for TestGround {
            fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
                self.chunks.get(&at).map(|(cg, _)| cg)
            }

            fn plant_rules(&self) -> Option<&crate::world::plants::PlantRules> {
                self.rules.as_ref()
            }

            fn plant_column(&self, at: ColumnPos) -> Option<crate::world::plants::ColumnPlants> {
                if self.cold_plants.contains(&at) {
                    return None;
                }
                Some(self.plants.get(&at).copied().unwrap_or(crate::world::plants::ColumnPlants::EMPTY))
            }
        }

        fn stone() -> MorkBlockId {
            test_block("stone")
        }

        #[test]
        fn dig_clears_owned_slivers_across_chunk_border_and_leaves_others() {
            let tbl = table();
            let mut world = TestGround::new(&tbl);
            // Vertical-ish wall slanted slightly across x = 15..16: surface at x = 15.8 -> x=15 is filled,
            // x=16 has depth > 0 on its low face (x=16.0 -> depth = -0.2? Make surface at x = 16.2!).
            // Better: floor at y = 2.2 (depth = (2.2 - y)*256), plus a chunk border at x = 15/16 and y = 0/-1:
            // Make surface at y = 0.2 -> voxel y = -1 (chunk y = -1) is filled, voxel y = 0 (chunk y = 0) is a sliver
            // owned by [x, -1, z]! Also make a ridge at x = 15.2 for -x/+x border sliver:
            // Plane: depth = (0.2 - y)*256 inside chunks (0, 0, 0) and (0, -1, 0).
            let c_top = ChunkPos::new(0, 0, 0);
            let c_bot = ChunkPos::new(0, -1, 0);
            let depth = |_x: i32, y: i32, _z: i32| 256 * -y + 51; // zero at y = 0.2 voxels
            world.add_chunk(c_top, stone(), depth);
            world.add_chunk(c_bot, stone(), depth);

            let sliver = VoxelPos::new(4, 0, 4);
            let owner = VoxelPos::new(4, -1, 4);
            let neighbour_sliver = VoxelPos::new(5, 0, 4);
            assert!(world.chunks[&c_top].0.sliver(local_of(sliver)));
            assert!(world.chunks[&c_bot].0.filled(local_of(owner)));
            assert_eq!(ground::sliver_owner(&world, sliver), SliverOwner::Owned(owner));

            // Stand at [4, 2, 4] (feet at y = 1.0 m = 2 voxels), look straight down -> hits sliver [4, 0, 4].
            let h = habitus();
            let actor = standing_at([4, 2, 4]);
            let down = look([0.0, -1.0, 0.0]);
            let aimed = aim_faceted(&h, &tbl, &actor.position, down, &world, |p| world.voxel(p)).expect("hits sliver");
            assert_eq!(aimed.hit, sliver);
            assert_eq!(aimed.before, Some(sliver));

            // Digging aimed at the sliver clears BOTH the sliver (chunk 0) and its owner (chunk -1),
            // leaving neighbour_sliver (owned by [5, -1, 4]) untouched.
            let plan = plan_faceted(
                &h,
                &tbl,
                aimed.breaking(),
                &actor,
                &world,
                |p| world.voxel(p),
                std::iter::once((&h, &actor)),
            )
            .expect("dig succeeds");
            let cleared = Voxel::new(AIR, PLAYER_WORK).unwrap();
            let edits: Vec<VoxelEdit> = plan.iter().collect();
            assert_eq!(edits, vec![VoxelEdit { at: sliver, voxel: cleared }, VoxelEdit { at: owner, voxel: cleared }]);
            assert!(!edits.iter().any(|e| e.at == neighbour_sliver));

            // Missing the owner's chunk refuses the dig with NotHeld identically on both sides.
            let mut missing = TestGround::new(&tbl);
            missing.add_chunk(c_top, stone(), depth);
            let err = plan_faceted(
                &h,
                &tbl,
                aimed.breaking(),
                &actor,
                &missing,
                |p| missing.voxel(p),
                std::iter::once((&h, &actor)),
            );
            assert_eq!(err, Err(Denied::NotHeld));
            assert_eq!(expand_dig_faceted(sliver, &tbl, &missing, |p| missing.voxel(p)), Err(Denied::NotHeld));

            // Missing an in-world neighbour chunk of a filled owner refuses `expand_dig_faceted`.
            let mut missing_above = TestGround::new(&tbl);
            missing_above.add_chunk(c_bot, stone(), depth);
            assert_eq!(
                expand_dig_faceted(owner, &tbl, &missing_above, |p| missing_above.voxel(p)),
                Err(Denied::NotHeld)
            );
        }

        #[test]
        fn dig_aimed_at_sliver_whose_owner_is_already_dug_clears_only_the_sliver() {
            let tbl = table();
            let mut world = TestGround::new(&tbl);
            let c_top = ChunkPos::new(0, 0, 0);
            let c_bot = ChunkPos::new(0, -1, 0);
            let depth = |_x: i32, y: i32, _z: i32| 256 * -y + 51;
            world.add_chunk(c_top, stone(), depth);
            world.add_chunk(c_bot, stone(), depth);

            let sliver = VoxelPos::new(4, 0, 4);
            let owner = VoxelPos::new(4, -1, 4);
            let cleared = Voxel::new(AIR, PLAYER_WORK).unwrap();
            world.set_voxel(owner, cleared);

            let h = habitus();
            let actor = standing_at([4, 2, 4]);
            let aimed =
                aim_faceted(&h, &tbl, &actor.position, look([0.0, -1.0, 0.0]), &world, |p| world.voxel(p)).unwrap();
            assert_eq!(aimed.hit, sliver);
            let plan = plan_faceted(
                &h,
                &tbl,
                aimed.breaking(),
                &actor,
                &world,
                |p| world.voxel(p),
                std::iter::once((&h, &actor)),
            )
            .expect("remaining sliver is still diggable");
            assert_eq!(plan.iter().collect::<Vec<_>>(), vec![VoxelEdit { at: sliver, voxel: cleared }]);
        }

        #[test]
        fn place_on_sliver_replaces_sliver_and_makes_owner_whole_across_border() {
            let tbl = table();
            let mut world = TestGround::new(&tbl);
            let c_top = ChunkPos::new(0, 0, 0);
            let c_bot = ChunkPos::new(0, -1, 0);
            let depth = |_x: i32, y: i32, _z: i32| 256 * -y + 51;
            world.add_chunk(c_top, stone(), depth);
            world.add_chunk(c_bot, stone(), depth);

            let sliver = VoxelPos::new(6, 0, 4);
            let owner = VoxelPos::new(6, -1, 4);
            let h = habitus();
            let actor = standing_at([2, 1, 4]); // standing clear of x=6
            let eye = eyes(&h, &actor.position).unwrap();
            let aim_pt = MorkPosition::of_voxel_centre([6, 0, 4]).moved([0.0, -0.2, 0.0]).unwrap();
            let dir = look(eye.to(&aim_pt));

            let aimed = aim_faceted(&h, &tbl, &actor.position, dir, &world, |p| world.voxel(p)).expect("hits sliver");
            assert_eq!(aimed.hit, sliver);
            assert_eq!(aimed.before, Some(sliver));
            let build = aimed.placing(brick()).expect("room to place");

            let plan = plan_faceted(&h, &tbl, build, &actor, &world, |p| world.voxel(p), std::iter::once((&h, &actor)))
                .expect("place succeeds");
            let edits: Vec<VoxelEdit> = plan.iter().collect();
            assert_eq!(
                edits,
                vec![
                    VoxelEdit { at: sliver, voxel: Voxel::new(brick(), PLAYER_WORK).unwrap() },
                    VoxelEdit { at: owner, voxel: Voxel::new(stone(), PLAYER_WORK).unwrap() },
                ]
            );
        }

        #[test]
        fn place_against_slope_and_cut_face_makes_natural_ground_whole_and_checks_actor_overlap() {
            let tbl = table();
            let mut world = TestGround::new(&tbl);
            let c0 = ChunkPos::new(0, 0, 0);
            // Gentle slope: y = 3.7 + 0.25*(x - 4): at x = 6.5, y = 4.325 (inside voxel y = 4, middle 4.5 > 4.325 ->
            // wait: make y = 4.7 at x = 6.5 so voxel [6, 4, 4] has filled middle!).
            // depth = (4.7 + 0.25*(x - 6) - y) * 256
            let depth = |x: i32, y: i32, _z: i32| 256 * (4 - y) + 179 + 64 * (x - 6);
            world.add_chunk(c0, stone(), depth);

            let ground_v = VoxelPos::new(6, 4, 4);
            assert!(world.chunks[&c0].0.filled(local_of(ground_v)));
            let above_v = VoxelPos::new(6, 5, 4);
            assert!(!world.chunks[&c0].0.filled(local_of(above_v)));

            // Stand at [2, 5, 4] and aim at [6, 4, 4]'s sloped top facet.
            let h = habitus();
            let actor = standing_at([2, 5, 4]);
            let eye = eyes(&h, &actor.position).unwrap();
            let target_pt = MorkPosition::of_voxel_centre([6, 4, 4]).moved([0.0, 0.1, 0.0]).unwrap();
            let dir = look(eye.to(&target_pt));
            let aimed = aim_faceted(&h, &tbl, &actor.position, dir, &world, |p| world.voxel(p)).expect("hits slope");
            assert_eq!(aimed.hit, ground_v);
            assert_eq!(aimed.before, Some(above_v));
            assert_eq!(aimed.side, Some([0, 1, 0]));

            // Place against the slope's top facet when clear: marks both `above_v` and `ground_v` whole.
            let build = aimed.placing(brick()).expect("actor itself is clear");
            let plan = plan_faceted(&h, &tbl, build, &actor, &world, |p| world.voxel(p), std::iter::once((&h, &actor)))
                .expect("clear place succeeds");
            assert_eq!(
                plan.iter().collect::<Vec<_>>(),
                vec![
                    VoxelEdit { at: above_v, voxel: Voxel::new(brick(), PLAYER_WORK).unwrap() },
                    VoxelEdit { at: ground_v, voxel: Voxel::new(stone(), PLAYER_WORK).unwrap() },
                ]
            );

            // Digging a pit at [5, 4, 4] and [4, 4, 4] exposes the vertical cut face of unmarked [6, 4, 4].
            world.set_voxel(VoxelPos::new(5, 4, 4), Voxel::new(AIR, PLAYER_WORK).unwrap());
            world.set_voxel(VoxelPos::new(4, 4, 4), Voxel::new(AIR, PLAYER_WORK).unwrap());
            let in_pit = ActorState {
                position: MorkPosition { chunk: [0, 0, 0], offset: [1.75, 0.6, 2.25] }, // eyes at x=3.5, y=4.4, z=4.5
                ..ActorState::default()
            };
            let cut_aim = aim_faceted(&h, &tbl, &in_pit.position, look([1.0, 0.0, 0.0]), &world, |p| world.voxel(p))
                .expect("hits cut face");
            assert_eq!(cut_aim.hit, ground_v);
            assert_eq!(cut_aim.before, Some(VoxelPos::new(5, 4, 4)));
            assert_eq!(cut_aim.side, Some([-1, 0, 0]));
            let cut_build = cut_aim.placing(brick()).unwrap();

            // Another actor standing on the slope inside `ground_v` ([6, 4, 4], x in [3.0, 3.5), y in [2.0, 2.5))
            // is completely clear of `[5, 4, 4]` (x < 3.0), yet placing at `[5, 4, 4]` would make `ground_v`
            // whole under their feet -> must be refused as Occupied!
            let on_slope = ActorState {
                position: MorkPosition { chunk: [0, 0, 0], offset: [3.35, 2.35, 2.25] },
                ..ActorState::default()
            };
            assert!(stands_in_faceted(&h, &on_slope.position, ground_v));
            assert!(!stands_in_faceted(&h, &on_slope.position, VoxelPos::new(5, 4, 4)));
            let occupied = plan_faceted(
                &h,
                &tbl,
                cut_build,
                &in_pit,
                &world,
                |p| world.voxel(p),
                [(&h, &in_pit), (&h, &on_slope)].into_iter(),
            );
            assert_eq!(occupied, Err(Denied::Occupied), "made-whole ground under another actor's feet is refused");

            // Without the bystander on the slope, placing against the cut face succeeds and marks
            // `[5, 4, 4]` (placed), `ground_v` (aimed natural ground), and `[5, 3, 4]` (natural ground below).
            let cut_plan =
                plan_faceted(&h, &tbl, cut_build, &in_pit, &world, |p| world.voxel(p), std::iter::once((&h, &in_pit)))
                    .expect("placing against cut face succeeds");
            assert_eq!(
                cut_plan.iter().collect::<Vec<_>>(),
                vec![
                    VoxelEdit { at: VoxelPos::new(5, 4, 4), voxel: Voxel::new(brick(), PLAYER_WORK).unwrap() },
                    VoxelEdit { at: ground_v, voxel: Voxel::new(stone(), PLAYER_WORK).unwrap() },
                    VoxelEdit { at: VoxelPos::new(5, 3, 4), voxel: Voxel::new(stone(), PLAYER_WORK).unwrap() },
                ]
            );
            world.apply(&cut_plan);
        }

        #[test]
        fn honest_faceted_aims_always_succeed_under_plan_faceted() {
            let tbl = table();
            let mut world = TestGround::new(&tbl);
            // 2x2x2 chunks around origin with a gentle sloped hill and a dug hole.
            let depth = |x: i32, y: i32, z: i32| 256 * (2 - y) + 70 * (x - 4) - 45 * (z - 4) + 50;
            for cx in -1..=0 {
                for cy in -1..=0 {
                    for cz in -1..=0 {
                        world.add_chunk(ChunkPos::new(cx, cy, cz), stone(), depth);
                    }
                }
            }
            world.set_voxel(VoxelPos::new(0, 2, 2), Voxel::new(AIR, PLAYER_WORK).unwrap());
            world.set_voxel(VoxelPos::new(2, 3, 2), Voxel::new(brick(), PLAYER_WORK).unwrap());

            let h = habitus();
            let actor = standing_at([-2, 3, -2]);
            let mut hits = 0;
            for ix in -5..=5_i16 {
                for iy in -8..=1_i16 {
                    let dir = look([0.2 * f32::from(ix), 0.2 * f32::from(iy), 1.0]);
                    let Some(aimed) = aim_faceted(&h, &tbl, &actor.position, dir, &world, |p| world.voxel(p)) else {
                        continue;
                    };
                    hits += 1;
                    let break_plan = plan_faceted(
                        &h,
                        &tbl,
                        aimed.breaking(),
                        &actor,
                        &world,
                        |p| world.voxel(p),
                        std::iter::once((&h, &actor)),
                    );
                    assert!(break_plan.is_ok(), "break failed for {aimed:?}: {break_plan:?}");
                    if let Some(place) = aimed.placing(brick()) {
                        let place_plan = plan_faceted(
                            &h,
                            &tbl,
                            place,
                            &actor,
                            &world,
                            |p| world.voxel(p),
                            std::iter::once((&h, &actor)),
                        );
                        assert!(place_plan.is_ok(), "place failed for {aimed:?}: {place_plan:?}");
                    }
                }
            }
            assert!(hits > 15, "only {hits} faceted aims hit");
        }

        #[test]
        fn aim_outline_follows_expand_dig_faceted_on_slopes_slivers_cuts_and_walls() {
            let tbl = table();
            let mut world = TestGround::new(&tbl);
            let c0 = ChunkPos::new(0, 0, 0);
            // Gentle slope where voxel [6, 3, 4] is filled and owns a top sliver at [6, 4, 4]:
            // depth = (4.25 + 0.15*(x - 6) - y) * 256 (at x=6..7, y=4..5: bottom depth > 0, mid < 0).
            let depth = |x: i32, y: i32, _z: i32| 256 * (4 - y) + 64 + 40 * (x - 6);
            world.add_chunk(c0, stone(), depth);

            let owner = VoxelPos::new(6, 3, 4);
            let sliver = VoxelPos::new(6, 4, 4);
            assert!(world.chunks[&c0].0.filled(local_of(owner)));
            assert!(world.chunks[&c0].0.sliver(local_of(sliver)));
            assert_eq!(ground::sliver_owner(&world, sliver), SliverOwner::Owned(owner));

            let h = habitus();
            // 1. Aiming at the sliver on the slope spans [owner, sliver] and draws over ground.
            let actor = standing_at([4, 5, 4]);
            let eye = eyes(&h, &actor.position).unwrap();
            let on_sliver = MorkPosition::of_voxel_centre([6, 4, 4]).moved([0.0, -0.2, 0.0]).unwrap();
            let aimed_sliver =
                aim_faceted(&h, &tbl, &actor.position, look(eye.to(&on_sliver)), &world, |p| world.voxel(p))
                    .expect("hits sliver");
            assert_eq!(aimed_sliver.hit, sliver);
            let plan = expand_dig_faceted(sliver, &tbl, &world, |p| world.voxel(p)).unwrap();
            assert!(plan.len >= 2, "sliver dig takes owner too");
            assert_eq!(aimed_sliver.mark_low, [0, -1, 0], "includes owner below sliver");
            assert_eq!(aimed_sliver.mark_high, [0, 0, 0]);
            assert!(aimed_sliver.mark_over, "slope outline draws over ground");

            // 2. A house wall (Mark::Whole) standing in open air keeps the single-block depth-tested box.
            let wall = VoxelPos::new(5, 5, 4);
            world.set_voxel(wall, Voxel::new(brick(), PLAYER_WORK).unwrap());
            let wall_aim = aim_faceted(
                &h,
                &tbl,
                &actor.position,
                look(eye.to(&MorkPosition::of_voxel_centre([5, 5, 4]))),
                &world,
                |p| world.voxel(p),
            )
            .expect("hits house wall");
            assert_eq!(wall_aim.hit, wall);
            assert_eq!(wall_aim.mark_low, [0, 0, 0]);
            assert_eq!(wall_aim.mark_high, [0, 0, 0]);
            assert!(!wall_aim.mark_over, "wall keeps plain depth-tested box");

            // 3. Digging a pit into solid ground exposes a vertical cut face with no slivers -> plain 1-block box.
            world.set_voxel(VoxelPos::new(4, 2, 4), Voxel::new(AIR, PLAYER_WORK).unwrap());
            world.set_voxel(VoxelPos::new(5, 2, 4), Voxel::new(AIR, PLAYER_WORK).unwrap());
            let pit_actor = ActorState {
                position: MorkPosition { chunk: [0, 0, 0], offset: [2.25, 0.0, 2.25] }, // eyes at x=4.5, y=3.2? wait
                ..ActorState::default()
            };
            // Place eyes directly inside [4, 2, 4] looking +x at [6, 2, 4]'s vertical cut face (y=2 is deep underground, no slivers).
            let deep_eye_feet = MorkPosition::of_voxel_centre([4, 2, 4]).moved([0.0, -h.eye_height, 0.0]).unwrap();
            let _ = pit_actor;
            let cut_aim = aim_faceted(&h, &tbl, &deep_eye_feet, look([1.0, 0.0, 0.0]), &world, |p| world.voxel(p))
                .expect("hits vertical cut");
            assert_eq!(cut_aim.hit, VoxelPos::new(6, 2, 4));
            assert_eq!(cut_aim.mark_low, [0, 0, 0]);
            assert_eq!(cut_aim.mark_high, [0, 0, 0]);
            assert!(!cut_aim.mark_over, "deep cut without slivers keeps plain box");

            // 4. Digging next to `owner` ([5, 3, 4]) exposes `owner`'s cut face while `owner` still owns `sliver`:
            //    hitting `owner`'s cut face follows `expand_dig_faceted` and includes `sliver` above it.
            world.set_voxel(VoxelPos::new(5, 3, 4), Voxel::new(AIR, PLAYER_WORK).unwrap());
            let owner_eye_feet = MorkPosition::of_voxel_centre([5, 3, 4]).moved([0.0, -h.eye_height, 0.0]).unwrap();
            let owner_cut = aim_faceted(&h, &tbl, &owner_eye_feet, look([1.0, 0.0, 0.0]), &world, |p| world.voxel(p))
                .expect("hits owner cut face");
            assert_eq!(owner_cut.hit, owner);
            assert_eq!(owner_cut.mark_low, [0, 0, 0]);
            assert_eq!(owner_cut.mark_high, [0, 1, 0], "cut face owning a sliver includes that sliver");
            assert!(owner_cut.mark_over, "expanded cut draws over ground so sliver isn't hidden");

            // 5. Refused dig (neighbour chunk (1, 0, 0) is unheld while aiming at filled border voxel
            //    [15, 2, 4]): `expand_dig_faceted` returns `Err(NotHeld)` and `aim_faceted` emits an
            //    empty mark range (`mark_high < mark_low`, `!mark_over`) so nothing is outlined.
            world.set_voxel(VoxelPos::new(14, 2, 4), Voxel::new(AIR, PLAYER_WORK).unwrap());
            let border = VoxelPos::new(15, 2, 4);
            assert_eq!(
                expand_dig_faceted(border, &tbl, &world, |p| world.voxel(p)),
                Err(Denied::NotHeld),
                "digging a filled border voxel without its neighbour chunk is refused",
            );
            let border_eye_feet = MorkPosition::of_voxel_centre([14, 2, 4]).moved([0.0, -h.eye_height, 0.0]).unwrap();
            let refused_aim =
                aim_faceted(&h, &tbl, &border_eye_feet, look([1.0, 0.0, 0.0]), &world, |p| world.voxel(p))
                    .expect("still hits border voxel");
            assert_eq!(refused_aim.hit, border);
            assert!(
                (0..3).all(|axis| refused_aim.mark_high[axis] < refused_aim.mark_low[axis]),
                "refused dig emits an empty mark range: low={:?} high={:?}",
                refused_aim.mark_low,
                refused_aim.mark_high,
            );
            assert!(!refused_aim.mark_over, "refused dig does not draw over ground");
        }

        #[test]
        fn nearer_trunk_blocks_voxel_aim_and_plan_and_judge_strike_plant() {
            use crate::content::Toughness;
            use crate::world::map::Q;
            use crate::world::plants::{ColumnPlants, Plant, PlantId, PlantKind, PlantRules, PlantShape};

            let tbl = table();
            let mut world = TestGround::new(&tbl);
            let c0 = ChunkPos::new(0, 0, 0);
            // Flat floor at y = 2 voxels (1.0 m): y <= 1 filled, y >= 2 air.
            world.add_chunk(c0, stone(), |_x, y, _z| 256 * (2 - y));
            world.rules = Some(PlantRules {
                kinds: vec![PlantKind {
                    shape: PlantShape::PineLow,
                    radius_mm: 300,
                    height_mm: 6_000,
                    tree: true,
                    toughness: Toughness { threshold: 6, durability: 80 },
                }],
                countries: Vec::new(),
            });

            let h = habitus();
            let actor = standing_at([2, 2, 4]); // feet at x = 1.25 m, y = 1.0 m, z = 2.25 m
            let eye = eyes(&h, &actor.position).unwrap();
            #[allow(clippy::cast_possible_truncation, reason = "small test coordinates")]
            let eye_y_vox = (eye.offset[1] / 0.5).floor() as i32;
            let wall = VoxelPos::new(7, eye_y_vox, 4); // x = 3.5..4.0 m (2.25 m ahead of eye)
            world.set_voxel(wall, Voxel::new(brick(), PLAYER_WORK).unwrap());

            #[allow(clippy::cast_possible_truncation, reason = "small test coordinates")]
            let m_to_q = |m: f64| (m * f64::from(2 * i32::from(Q as u16))).round() as i64;
            let trunk_col = ColumnPos::new(0, 0);
            let trunk_id = PlantId::new(trunk_col, 1);
            let trunk = Plant {
                at: [m_to_q(2.3), m_to_q(2.25)], // front face at x = 2.0 m (0.75 m ahead of eye)
                height: m_to_q(1.0),
                steep: 0,
                kind: 0,
                large: false,
                look: 0,
            };
            let mut col_plants = ColumnPlants::EMPTY;
            col_plants.plants[usize::from(trunk_id.cell)] = Some(trunk);
            world.plants.insert(trunk_col, col_plants);

            let dir = look([1.0, 0.0, 0.0]);

            // 1. Aiming at the wall behind the trunk hits the trunk instead, with no voxel outline.
            let aimed =
                aim_faceted(&h, &tbl, &actor.position, dir, &world, |p| world.voxel(p)).expect("aims at nearer trunk");
            assert_eq!(aimed.plant, Some(trunk_id));
            assert_eq!(aimed.before, None);
            assert_eq!(aimed.side, None);
            assert!(
                (0..3).all(|axis| aimed.mark_high[axis] < aimed.mark_low[axis]),
                "plant aim emits an empty voxel outline"
            );
            assert_eq!(aimed.breaking(), Build::StrikePlant { plant: trunk_id, look: aimed.look });

            // 2. Nearer trunk blocks breaking and placing against the wall behind it.
            let break_behind = Build::Break { at: wall, look: dir };
            assert_eq!(
                plan_faceted(&h, &tbl, break_behind, &actor, &world, |p| world.voxel(p), std::iter::once((&h, &actor))),
                Err(Denied::Unseen),
                "nearer trunk must block voxel break behind it"
            );
            let place_behind = Build::Place { at: VoxelPos::new(6, eye_y_vox, 4), block: brick(), look: dir };
            assert_eq!(
                plan_faceted(&h, &tbl, place_behind, &actor, &world, |p| world.voxel(p), std::iter::once((&h, &actor))),
                Err(Denied::Unseen),
                "nearer trunk must block voxel place behind it"
            );

            // 3. `judge_strike_plant` admits clear strike, rejects nearer voxel, out-of-reach, removed, and cold column.
            assert_eq!(
                judge_strike_plant(&h, &tbl, trunk_id, dir, &actor, &world, |p| world.voxel(p)),
                Ok(trunk),
                "clear strike on standing trunk succeeds"
            );

            // Nearer voxel at x = 1.5..2.0 m (in front of trunk at x = 2.0 m) blocks the strike.
            let front = VoxelPos::new(3, eye_y_vox, 4);
            world.set_voxel(front, Voxel::new(brick(), PLAYER_WORK).unwrap());
            assert_eq!(
                judge_strike_plant(&h, &tbl, trunk_id, dir, &actor, &world, |p| world.voxel(p)),
                Err(Denied::Unseen),
                "nearer voxel must block plant strike"
            );
            world.set_voxel(front, Voxel::new(AIR, PLAYER_WORK).unwrap());

            // Actor far away cannot reach the trunk.
            let far = standing_at([14, 2, 14]);
            assert_eq!(
                judge_strike_plant(&h, &tbl, trunk_id, look([-1.0, 0.0, -1.0]), &far, &world, |p| world.voxel(p)),
                Err(Denied::OutOfReach),
                "distant trunk is out of reach"
            );

            // Cold plant column returns NotHeld.
            world.cold_plants.insert(trunk_col);
            assert_eq!(
                judge_strike_plant(&h, &tbl, trunk_id, dir, &actor, &world, |p| world.voxel(p)),
                Err(Denied::NotHeld),
                "unheld plant column returns NotHeld"
            );
            world.cold_plants.remove(&trunk_col);

            // Removed plant returns Empty.
            world.plants.insert(trunk_col, ColumnPlants::EMPTY);
            assert_eq!(
                judge_strike_plant(&h, &tbl, trunk_id, dir, &actor, &world, |p| world.voxel(p)),
                Err(Denied::Empty),
                "removed plant returns Empty"
            );
        }
    }
}
