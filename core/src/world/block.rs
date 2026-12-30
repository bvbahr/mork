//! Block ids and what each block is. Content names the blocks (D-KXNRJ3JUHPPXMNEZ): a block's id
//! is one more than its rank among the loaded names, compared bytewise, and 0 is air, which the
//! mechanism keeps for empty space. `MorkBlockTable` is the palette by id.

use super::light::MAX_LIGHT;
use super::slope::MAX_RUN;
use crate::content::{between, within};

/// A block as the world holds it: an index into the palette (`MorkBlockTable::blocks`) and the
/// client's block colours (`MorkContent::block_colours`), below the palette's `kinds`; 0 is
/// air.
pub type MorkBlockId = u16;

/// Empty space: what light and sight pass through and nothing stands on.
pub const AIR: MorkBlockId = 0;

/// The most block ids a palette holds, air among them: a client draws each with a colour of its
/// own, which the terrain shader holds an array of.
pub const MORK_BLOCK_KINDS: usize = 64;

/// The farthest a wall finish may slide a corner along any axis, in millimetres: packed into 3
/// signed bits in the mesh quad, so every block's slide shares one step size.
pub const MAX_SLIDE_MM: u8 = 70;

/// The widest panel or row span a wall finish may name, in blocks: bounded to one chunk's edge.
pub const MAX_FINISH_SPAN: u8 = 16;

/// The widest panel-to-panel brightness shift a wall finish may name, in percent.
pub const MAX_TONE_PERCENT: u8 = 50;

/// The highest chance a panel may be soiled, in percent.
pub const MAX_DIRT_PERCENT: u8 = 100;

/// `MorkBlock::shape` of a cube.
pub const MORK_SHAPE_CUBE: u8 = 0;

/// `MorkBlock::shape` of a ladder facing 0; the other facings follow, to `MORK_SHAPE_LADDER_LAST`.
pub const MORK_SHAPE_LADDER_FIRST: u8 = 1;

/// `MorkBlock::shape` of a ladder facing 3.
pub const MORK_SHAPE_LADDER_LAST: u8 = 4;

/// `MorkBlock::shape` of a 45° wedge, as a roof is laid of (`world::shape`). The way uphill is in the voxel's word.
pub const MORK_SHAPE_SLANT: u8 = 5;

/// `MorkBlock::shape` of an upright bar in the middle of its voxel.
pub const MORK_SHAPE_POST: u8 = 6;

/// `MorkBlock::shape` of a board against one side of its voxel. Which side is in the voxel's word.
pub const MORK_SHAPE_PANEL: u8 = 7;

/// One of the four ways along the ground, in quarter turns of yaw from +z toward +x: of a ladder the way a climber on
/// it faces, toward its wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facing(u8);

/// cbindgen:ignore
impl Facing {
    pub const COUNT: u8 = 4;

    /// The facing that many quarter turns of yaw from +z, below four.
    pub const fn of_turns(turns: u8) -> Option<Self> {
        if turns < Self::COUNT { Some(Self(turns)) } else { None }
    }

    /// The face it points out of, in `-x, +x, -y, +y, -z, +z` order.
    pub const fn face(self) -> usize {
        let (axis, positive) = self.direction();
        2 * axis + positive as usize
    }

    /// Its quarter turns of yaw from +z.
    pub const fn turns(self) -> u8 {
        self.0
    }

    /// The facing of a block of shape `shape` (`MorkBlock::shape`), if it is a ladder.
    pub const fn of_shape(shape: u8) -> Option<Self> {
        if shape >= MORK_SHAPE_LADDER_FIRST && shape <= MORK_SHAPE_LADDER_LAST {
            Some(Self(shape - MORK_SHAPE_LADDER_FIRST))
        } else {
            None
        }
    }

    /// The shape of a ladder block of this facing (`MorkBlock::shape`).
    pub const fn shape(self) -> u8 {
        MORK_SHAPE_LADDER_FIRST + self.0
    }

    /// The axis the facing lies along, x 0 or z 2, and whether it points the axis's positive way.
    pub const fn direction(self) -> (usize, bool) {
        (if self.0.is_multiple_of(2) { 2 } else { 0 }, self.0 < 2)
    }

    /// The yaw a climber on it faces (`ActorState::yaw`).
    pub const fn yaw(self) -> u16 {
        (self.0 as u16) << (u16::BITS - 2)
    }

    /// The facing nearest the way `[x, y, z]` points on the level: +z or -z where it points as far along x, and +z
    /// where it points straight up or down.
    pub const fn nearest([x, _, z]: [i32; 3]) -> Self {
        Self(if x.unsigned_abs() > z.unsigned_abs() {
            if x > 0 { 1 } else { 3 }
        } else if z >= 0 {
            0
        } else {
            2
        })
    }

    /// The facing that points the other way.
    #[must_use]
    pub const fn opposite(self) -> Self {
        Self((self.0 + 2) % Self::COUNT)
    }

    /// One voxel its way.
    pub const fn offset(self) -> [i32; 3] {
        let (axis, positive) = self.direction();
        let mut offset = [0; 3];
        offset[axis] = if positive { 1 } else { -1 };
        offset
    }

    /// All four.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..Self::COUNT).filter_map(Self::of_turns)
    }
}

/// What one block is, as content says (`content::BlocksContent`). The flags are 0 or 1, as no
/// `bool` crosses the C API; `MorkBlock::validate` refuses any other value.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkBlock {
    /// 1 when it stops light and hides the faces of the blocks behind it, else 0.
    pub opaque: u8,
    /// The block-light level at the block itself; 0 for none.
    pub emission: u8,
    /// 1 when it stops an actor walking and is what a placed block rests against, else 0.
    pub solid: u8,
    /// `MORK_SHAPE_CUBE`, a ladder's `MORK_SHAPE_LADDER_FIRST` to `MORK_SHAPE_LADDER_LAST`, which is the facing the
    /// climber takes, in quarter turns of yaw from +z, plus one, or `MORK_SHAPE_SLANT`, `MORK_SHAPE_POST` or
    /// `MORK_SHAPE_PANEL`.
    pub shape: u8,
    /// How many cells a one-block rise eases into a slope over this block, and over the block that
    /// is raised on it; 0 for a hard edge (`world::slope`).
    pub ramp_length: u8,
    /// 1 when, as ground, it takes the slopes of its own block alone, else 0 for any raised
    /// block's.
    pub own_slopes: u8,
}

impl MorkBlock {
    /// Whether the voxel's word has to say which way the block lies (`RampMode::Faced`).
    pub const fn is_directed(&self) -> bool {
        matches!(self.shape, MORK_SHAPE_SLANT | MORK_SHAPE_PANEL)
    }

    /// Whether the block is a ladder, whatever its facing.
    pub fn is_ladder(&self) -> bool {
        Facing::of_shape(self.shape).is_some()
    }

    /// Whether the block is a solid that does not fill its voxel (`world::shape`).
    pub const fn is_shaped(&self) -> bool {
        matches!(self.shape, MORK_SHAPE_SLANT | MORK_SHAPE_POST | MORK_SHAPE_PANEL)
    }

    /// Fails with the reason when the block cannot be in a world: a flag that is neither 0 nor 1,
    /// a level past the brightest, light shut inside an opaque block, a shape that is none, a ladder
    /// that is solid or opaque, as the climber has to enter its voxel and light and sight pass through it, a shape of
    /// `world::shape` that is not solid, that stops light where it leaves most of its voxel open or lets it through
    /// where two of its sides are whole, or that has a ramp, or a ramp that is longer than a chunk's mesh holds or is
    /// on a block that is not solid. The cap the loaded actor kinds leave is tighter, and content's to check
    /// (`content::local`). The reason names the block's fields alone; the
    /// caller names the block, by its id or by its content key.
    pub fn validate(&self) -> Result<(), String> {
        let Self { opaque, emission, solid, shape, ramp_length, own_slopes } = *self;
        if opaque > 1 || solid > 1 || own_slopes > 1 {
            return Err(format!(
                "flags are opaque {opaque}, solid {solid} and own_slopes {own_slopes}, where each is 0 or 1"
            ));
        }
        between("emission", emission, 0, MAX_LIGHT)?;
        if opaque != 0 && emission > 0 {
            return Err(format!("emission {emission} would never leave it, as it is opaque"));
        }
        between("shape", shape, MORK_SHAPE_CUBE, MORK_SHAPE_PANEL)?;
        if self.is_ladder() && (opaque != 0 || solid != 0) {
            return Err(format!(
                "a ladder must be neither opaque nor solid, and this is opaque {opaque}, solid {solid}"
            ));
        }
        if self.is_shaped() {
            let stops_light = u8::from(shape == MORK_SHAPE_SLANT);
            if solid == 0 || opaque != stops_light {
                return Err(format!(
                    "a slant must be solid and opaque, and a post or a panel solid and not opaque, and this is shape \
                     {shape}, opaque {opaque}, solid {solid}"
                ));
            }
            if ramp_length > 0 {
                return Err(format!("ramp_length {ramp_length} on a shape, which no slope eases"));
            }
        }
        if ramp_length > 0 && solid == 0 {
            return Err(format!("ramp_length {ramp_length} on a block that is not solid, which no ground lies on"));
        }
        between("ramp_length", ramp_length, 0, MAX_RUN)?;
        Ok(())
    }
}

/// How a wall block's faces are finished: panel size, tone variation, dirt, and corner slide. All
/// zero means no finish; a client uploads the dirt colour and tone spread to the terrain shader
/// once per content load.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkFinish {
    pub panel: [u8; 2],
    pub rows: [u8; 2],
    pub upright: u8,
    pub tone_percent: u8,
    pub dirt_colour: [u8; 3],
    pub dirt_percent: u8,
    pub slide_mm: u8,
    /// What the block's pattern of tone and dirt is drawn from: a hash of its name (`content::blocks`), as its id
    /// moves with every block whose name sorts before it.
    pub seed: u32,
}

impl MorkFinish {
    /// Whether this entry states a finish; an all-zero entry leaves the block unfinished.
    pub const fn is_stated(&self) -> bool {
        self.panel[0] != 0
    }

    /// Fails with the reason when a stated finish cannot apply to `block` or breaks any bound.
    pub fn validate_stated(&self, block: &MorkBlock) -> Result<(), String> {
        if block.opaque == 0 || block.solid == 0 || !matches!(block.shape, MORK_SHAPE_CUBE | MORK_SHAPE_SLANT) {
            return Err("finish requires an opaque solid cube or slant".to_owned());
        }
        let Self { panel, rows, upright, tone_percent, dirt_colour: _, dirt_percent, slide_mm, seed: _ } = *self;
        within("finish.panel[0]", panel[0], MAX_FINISH_SPAN)?;
        within("finish.panel[1]", panel[1], MAX_FINISH_SPAN)?;
        if panel[0] > panel[1] {
            return Err(format!("finish.panel low {} exceeds high {}", panel[0], panel[1]));
        }
        within("finish.rows[0]", rows[0], MAX_FINISH_SPAN)?;
        within("finish.rows[1]", rows[1], MAX_FINISH_SPAN)?;
        if rows[0] > rows[1] {
            return Err(format!("finish.rows low {} exceeds high {}", rows[0], rows[1]));
        }
        if upright > 1 {
            return Err(format!("finish.upright {upright} is neither 0 nor 1"));
        }
        between("finish.tone_percent", tone_percent, 0, MAX_TONE_PERCENT)?;
        between("finish.dirt_percent", dirt_percent, 0, MAX_DIRT_PERCENT)?;
        between("finish.slide_mm", slide_mm, 0, MAX_SLIDE_MM)?;
        Ok(())
    }

    /// Fails with the reason when the entry is neither all-zero nor a valid stated finish for `block`.
    pub fn validate(&self, block: &MorkBlock) -> Result<(), String> {
        if *self == Self::default() {
            return Ok(());
        }
        self.validate_stated(block)
    }
}

/// What every block id is, indexed by id: plain data, so that it crosses the C API from the
/// client's content to the session that lights its chunks.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkBlockTable {
    /// How many ids the palette uses, air included: those past it are no block.
    pub kinds: u32,
    pub blocks: [MorkBlock; MORK_BLOCK_KINDS],
    pub finish: [MorkFinish; MORK_BLOCK_KINDS],
}

/// Air alone: a palette with nothing in it, which nothing loaded has replaced.
impl Default for MorkBlockTable {
    fn default() -> Self {
        Self {
            kinds: 1,
            blocks: [MorkBlock::default(); MORK_BLOCK_KINDS],
            finish: [MorkFinish::default(); MORK_BLOCK_KINDS],
        }
    }
}

impl MorkBlockTable {
    pub fn finish(&self, id: MorkBlockId) -> MorkFinish {
        self.finish[usize::from(id)]
    }

    pub fn opaque(&self, id: MorkBlockId) -> bool {
        self.blocks[usize::from(id)].opaque != 0
    }

    pub fn emission(&self, id: MorkBlockId) -> u8 {
        self.blocks[usize::from(id)].emission
    }

    /// `MorkBlock::shape`.
    pub fn shape(&self, id: MorkBlockId) -> u8 {
        self.blocks[usize::from(id)].shape
    }

    /// Whether the block is a solid that does not fill its voxel; an id past the palette is no block.
    pub fn is_shaped(&self, id: MorkBlockId) -> bool {
        self.knows(id) && self.blocks[usize::from(id)].is_shaped()
    }

    /// The facing of the block if it is a ladder; an id past the palette is no block and no ladder.
    pub fn ladder(&self, id: MorkBlockId) -> Option<Facing> {
        self.knows(id).then(|| Facing::of_shape(self.shape(id))).flatten()
    }

    /// Whether the block stops an actor; an id past the palette is no block and stops nothing.
    pub fn solid(&self, id: MorkBlockId) -> bool {
        self.knows(id) && self.blocks[usize::from(id)].solid != 0
    }

    /// Whether `id` is one of the palette's blocks, air included.
    pub fn knows(&self, id: MorkBlockId) -> bool {
        u32::from(id) < self.kinds
    }

    /// Whether a player may place the block: one of the palette's, and one that is something to
    /// stand on and rest others against, which air is not. Whether the world's ground takes it `build::may_place` says.
    pub fn placeable(&self, id: MorkBlockId) -> bool {
        id != AIR && self.solid(id)
    }

    /// Fails with the reason when the table cannot make a world: a palette of no kinds or of more
    /// than the code holds, a block that cannot be in one (`MorkBlock::validate`), named by its id, or air that
    /// is not what light, sight and actors pass through, which the mesher, the column tops and
    /// movement take it to be.
    pub fn validate(&self) -> Result<(), String> {
        let kinds = usize::try_from(self.kinds).unwrap_or(usize::MAX);
        within("kinds", kinds, MORK_BLOCK_KINDS)?;
        if self.blocks[usize::from(AIR)] != MorkBlock::default() {
            return Err("air must be neither opaque, emitting nor solid".to_owned());
        }
        if self.finish[usize::from(AIR)] != MorkFinish::default() {
            return Err("air cannot have a finish".to_owned());
        }
        self.blocks[..kinds].iter().zip(&self.finish[..kinds]).enumerate().try_for_each(|(id, (block, finish))| {
            block.validate().and_then(|()| finish.validate(block)).map_err(|why| format!("block {id}: {why}"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A palette of air and one stone, which `change` alters.
    fn with_stone(change: impl Fn(&mut MorkBlock)) -> Result<(), String> {
        let mut table = MorkBlockTable { kinds: 2, ..MorkBlockTable::default() };
        table.blocks[1] =
            MorkBlock { opaque: 1, emission: 0, solid: 1, shape: MORK_SHAPE_CUBE, ramp_length: 0, own_slopes: 0 };
        change(&mut table.blocks[1]);
        table.validate()
    }

    #[test]
    fn a_palette_counts_its_kinds_from_one_to_what_the_code_holds() {
        for kinds in [0, MORK_BLOCK_KINDS + 1] {
            let table = MorkBlockTable { kinds: u32::try_from(kinds).expect("a u32"), ..MorkBlockTable::default() };
            assert_eq!(table.validate(), Err(format!("kinds {kinds} is outside 1..={MORK_BLOCK_KINDS}")));
        }
    }

    #[test]
    fn a_block_that_cannot_be_is_named_by_its_id() {
        assert_eq!(with_stone(|_| {}), Ok(()));
        let faults: [fn(&mut MorkBlock); 3] = [
            |stone| stone.solid = 2,
            |stone| {
                stone.opaque = 0;
                stone.emission = MAX_LIGHT + 1;
            },
            |stone| stone.emission = 1,
        ];
        for fault in faults {
            let refused = with_stone(fault).expect_err("a block that cannot be");
            assert!(refused.starts_with("block 1: "), "the block is named by its id: {refused}");
        }
        let brighter = with_stone(|stone| {
            stone.opaque = 0;
            stone.emission = MAX_LIGHT + 1;
        });
        assert_eq!(brighter, Err(format!("block 1: emission {} is outside 0..={MAX_LIGHT}", MAX_LIGHT + 1)));
    }

    #[test]
    fn a_ramp_is_a_solid_blocks_and_no_longer_than_a_mesh_holds() {
        let longest = MAX_RUN;
        assert_eq!(with_stone(|stone| stone.ramp_length = longest), Ok(()));
        assert_eq!(with_stone(|stone| stone.own_slopes = 1), Ok(()));
        let past = longest + 1;
        assert_eq!(
            with_stone(|stone| stone.ramp_length = past),
            Err(format!("block 1: ramp_length {past} is outside 0..={longest}"))
        );
        let loose = with_stone(|stone| {
            stone.solid = 0;
            stone.opaque = 0;
            stone.ramp_length = 1;
        });
        assert!(loose.expect_err("a ramp on a block that is not solid").contains("not solid"));
        assert!(with_stone(|stone| stone.own_slopes = 2).is_err(), "a flag is 0 or 1");
    }

    #[test]
    fn a_shape_is_solid_without_a_ramp_and_stops_light_only_as_a_slant() {
        for (shape, opaque) in [(MORK_SHAPE_SLANT, 1), (MORK_SHAPE_POST, 0), (MORK_SHAPE_PANEL, 0)] {
            let shaped = |change: fn(&mut MorkBlock)| {
                with_stone(|stone| {
                    (stone.shape, stone.opaque) = (shape, opaque);
                    change(stone);
                })
            };
            assert_eq!(shaped(|_| {}), Ok(()));
            let faults: [fn(&mut MorkBlock); 3] =
                [|stone| stone.solid = 0, |stone| stone.opaque ^= 1, |stone| stone.ramp_length = 1];
            for fault in faults {
                assert!(shaped(fault).is_err_and(|why| why.starts_with("block 1: ")), "shape {shape}");
            }
        }
        assert!(with_stone(|stone| stone.shape = MORK_SHAPE_PANEL + 1).is_err());
    }

    #[test]
    fn a_finish_is_either_all_zero_or_within_its_bounds_on_an_opaque_solid_cube() {
        let valid = MorkFinish {
            panel: [1, 2],
            rows: [1, 1],
            upright: 0,
            tone_percent: 17,
            dirt_colour: [84, 64, 58],
            dirt_percent: 25,
            slide_mm: 30,
            seed: 1,
        };
        let check = |block: MorkBlock, finish: MorkFinish| {
            let mut table = MorkBlockTable { kinds: 2, ..MorkBlockTable::default() };
            table.blocks[1] = block;
            table.finish[1] = finish;
            table.validate()
        };
        let cube =
            MorkBlock { opaque: 1, emission: 0, solid: 1, shape: MORK_SHAPE_CUBE, ramp_length: 0, own_slopes: 0 };
        assert_eq!(check(cube, MorkFinish::default()), Ok(()));
        assert_eq!(check(cube, valid), Ok(()));
        assert!(valid.is_stated() && !MorkFinish::default().is_stated());

        // Half-zero entries (panel[0] == 0 with another field nonzero) are refused.
        let half_zero = MorkFinish { slide_mm: 10, ..MorkFinish::default() };
        assert!(!half_zero.is_stated());
        assert!(check(cube, half_zero).expect_err("half-zero").contains("finish.panel[0]"));

        // Air cannot carry a finish.
        let mut bad_air = MorkBlockTable::default();
        bad_air.finish[usize::from(AIR)] = valid;
        assert_eq!(bad_air.validate(), Err("air cannot have a finish".to_owned()));

        // Non-opaque, non-solid, or ladder blocks cannot carry a finish.
        for block in [
            MorkBlock { opaque: 0, ..cube },
            MorkBlock { solid: 0, ..cube },
            MorkBlock { opaque: 0, solid: 0, shape: MORK_SHAPE_LADDER_FIRST, ..cube },
        ] {
            assert_eq!(check(block, valid), Err("block 1: finish requires an opaque solid cube or slant".to_owned()));
        }

        // Every numeric bound and ordering check.
        for bad in [
            MorkFinish { panel: [0, 2], ..valid },
            MorkFinish { panel: [1, MAX_FINISH_SPAN + 1], ..valid },
            MorkFinish { panel: [3, 2], ..valid },
            MorkFinish { rows: [0, 1], ..valid },
            MorkFinish { rows: [1, MAX_FINISH_SPAN + 1], ..valid },
            MorkFinish { rows: [2, 1], ..valid },
            MorkFinish { upright: 2, ..valid },
            MorkFinish { tone_percent: MAX_TONE_PERCENT + 1, ..valid },
            MorkFinish { dirt_percent: MAX_DIRT_PERCENT + 1, ..valid },
            MorkFinish { slide_mm: MAX_SLIDE_MM + 1, ..valid },
        ] {
            assert!(check(cube, bad).is_err(), "{bad:?}");
        }
    }
}
