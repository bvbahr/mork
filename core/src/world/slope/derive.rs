//! Deriving the slope over one cell of ground from the blocks around it (D-4DJW22T654YXHX4K keeps
//! hard edges stepped; skelly's ADR 0013 is the model's source).
//!
//! The rises are worked out per corner, not per cell, so that every cell around a corner reads one
//! height there and no crack opens between them. A corner stands `1 - d / run` of a block above flat
//! ground, `d` being its distance in cells to the nearest raised column, and `run` the shortest of
//! the raised column's run, the ground's, and the stretch of flat ground between the raised column
//! and the nearest column that bears no ramp. All of it is integer arithmetic, with the roundings
//! stated where they are made, so every build agrees on every corner.

use super::reach::MAX_RUN;
use super::{Diagonal, Ground, RISE_ONE, Ramps, Slope, Unknown};
use crate::world::block::{AIR, MorkBlockId};
use crate::world::coords::VoxelPos;
use crate::world::voxel::{RampMode, Voxel};

/// Distances are kept in these to a cell: fine enough that the rise they set is rounded once, at its
/// own precision, not twice.
const CELL: u32 = 1024;
/// `RISE_ONE` as the unsigned the arithmetic below works in.
const ONE: u32 = RISE_ONE.unsigned_abs();
/// The widest the columns the derivation reads are across: a cell and `MAX_RUN` of them each way.
const SIDE: usize = 2 * MAX_RUN as usize + 1;

/// Whose slopes a stretch of flat ground takes: any raised block's, or only those of one block.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Takes {
    Any,
    Own(MorkBlockId),
}

/// What a column is to the ground at one level.
#[derive(Clone, Copy)]
enum Column {
    /// Flat ground: solid with open air above, or under a block that is neither solid nor air, as a
    /// ladder is, which holds it hard. A `run` of 0 is a hard edge.
    Flat { run: u8, takes: Takes },
    /// A column exactly one block higher: solid, with one more solid block above it and open air
    /// over that. Its `run` is that of the block on top.
    Raised { run: u8, block: MorkBlockId },
    /// A drop, a wall of two blocks or more, or a block that is not solid.
    Bare,
    /// The blocks that say what it is are not all held.
    Unheld,
}

impl Column {
    /// Whether the column bears a ramp: flat ground or a raised column with a run, the columns a slope
    /// is made of. Every other column ends a stretch of flat ground.
    const fn bears(self) -> bool {
        matches!(self, Self::Flat { run, .. } | Self::Raised { run, .. } if run > 0)
    }

    /// Whether the column is ground that may slope.
    const fn eases(self) -> bool {
        matches!(self, Self::Flat { run, .. } if run > 0)
    }
}

/// The one block whose slopes may lift a point, from the ground that touches it.
#[derive(Clone, Copy)]
enum Source {
    Any,
    Own(MorkBlockId),
    /// Ground touching the point takes the slopes of two different blocks, so neither lifts it.
    Neither,
}

impl Source {
    /// The source once ground that takes `takes` touches the point as well.
    const fn meeting(self, takes: Takes) -> Self {
        match (self, takes) {
            (source, Takes::Any) => source,
            (Self::Any, Takes::Own(block)) => Self::Own(block),
            (Self::Own(held), Takes::Own(block)) if held == block => self,
            _ => Self::Neither,
        }
    }

    const fn admits(self, block: MorkBlockId) -> bool {
        match self {
            Self::Any => true,
            Self::Own(held) => held == block,
            Self::Neither => false,
        }
    }
}

/// The columns around a cell of ground at its level, by offset from the cell, as far as a run can
/// reach.
struct Window {
    columns: [[Column; SIDE]; SIDE],
    reach: i32,
    /// None of them is `Unheld`.
    held: bool,
    /// One of them is a raised column with a run, without which no corner has anything to rise to.
    raised: bool,
}

/// A thread that derives a slope holds a window on its stack, a mesh worker's among them.
const _: () = assert!(size_of::<Window>() <= 6 * SIDE * SIDE + 8);

impl Window {
    fn at(&self, [dx, dz]: [i32; 2]) -> Column {
        let at = |d: i32| usize::try_from(d + self.reach).expect("an offset inside the window");
        self.columns[at(dz)][at(dx)]
    }
}

/// The columns whose cells touch a point `at` half cells along an axis: two on a cell's edge, one inside.
fn touching(at: i32) -> std::ops::RangeInclusive<i32> {
    let column = at.div_euclid(2);
    (if at.rem_euclid(2) == 0 { column - 1 } else { column })..=column
}

/// The gap in half cells, along one axis, from a point `at` half cells along it to the column
/// `column` cells along it; 0 where the point is on or in it.
fn gap(at: i32, column: i32) -> u32 {
    (2 * column - at).max(at - 2 * column - 2).max(0).unsigned_abs()
}

/// `sqrt(squared)` half cells, as `CELL` units to a cell, rounded to the nearest with a half
/// rounding up.
fn distance(squared: u32) -> u32 {
    let scaled = u64::from(squared) * u64::from(CELL / 2).pow(2);
    // floor(sqrt(x) + 1/2) is floor((floor(sqrt(4x)) + 1) / 2), the ceiling of half of floor(sqrt(4x)).
    u32::try_from((scaled * 4).isqrt().div_ceil(2)).expect("a distance inside the window")
}

impl<G: Ground> Ramps<'_, G> {
    /// A cell's run: the player's mark on it where there is one, else its block's, and none where the
    /// air over it carries an off mark and the cell has none of its own (`RampMode`). Neither is
    /// drawn longer than the longest.
    fn run(&self, cell: Voxel, above: Voxel) -> u8 {
        let run = match (cell.mode(), above.mode()) {
            (RampMode::Off | RampMode::Faced(_), _) | (RampMode::Default, RampMode::Off | RampMode::Faced(_)) => 0,
            (RampMode::On(run), _) => run,
            (RampMode::Default, _) => self.table.blocks[usize::from(cell.block())].ramp_length,
        };
        run.min(self.longest)
    }

    fn read(&self, at: VoxelPos) -> Result<Voxel, Unknown> {
        self.ground.voxel(at).ok_or(Unknown)
    }

    /// What the column at `x`, `z` is to the ground at level `y`, read from its own blocks alone, so
    /// that a roof far above it changes nothing.
    fn classify(&self, x: i32, y: i32, z: i32) -> Result<Column, Unknown> {
        let cell = self.read(VoxelPos::new(x, y, z))?;
        if !self.table.solid(cell.block()) {
            return Ok(Column::Bare);
        }
        let above = self.read(VoxelPos::new(x, y + 1, z))?;
        if above.block() == AIR {
            let own = self.table.blocks[usize::from(cell.block())].own_slopes != 0;
            let takes = if own { Takes::Own(cell.block()) } else { Takes::Any };
            return Ok(Column::Flat { run: self.run(cell, above), takes });
        }
        if !self.table.solid(above.block()) {
            return Ok(Column::Flat { run: 0, takes: Takes::Any });
        }
        let over = self.read(VoxelPos::new(x, y + 2, z))?;
        Ok(if self.table.solid(over.block()) {
            Column::Bare
        } else {
            Column::Raised { run: self.run(above, over), block: above.block() }
        })
    }

    fn window(&self, ground: VoxelPos) -> Window {
        let reach = i32::from(self.longest);
        let mut window = Window { columns: [[Column::Bare; SIDE]; SIDE], reach, held: true, raised: false };
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let column = self.classify(ground.x + dx, ground.y, ground.z + dz).unwrap_or(Column::Unheld);
                let at = |d: i32| usize::try_from(d + reach).expect("an offset inside the window");
                window.columns[at(dz)][at(dx)] = column;
                window.held &= !matches!(column, Column::Unheld);
                window.raised |= matches!(column, Column::Raised { run: 1.., .. });
            }
        }
        window
    }

    /// How far the point at `at` half cells from the cell's low corner stands above flat ground, in
    /// `RISE_ONE` to a block.
    fn rise_at(&self, window: &Window, at: [i32; 2]) -> u8 {
        let mut ground: Option<u8> = None;
        let mut source = Source::Any;
        for dz in touching(at[1]) {
            for dx in touching(at[0]) {
                if let Column::Flat { run, takes } = window.at([dx, dz]) {
                    ground = Some(ground.map_or(run, |held| held.min(run)));
                    source = source.meeting(takes);
                }
            }
        }
        // A corner that touches hard ground stays on it, and one that touches no ground has none to rise on.
        let Some(ground @ 1..) = ground else { return 0 };
        if matches!(source, Source::Neither) {
            return 0;
        }
        // The squared gap to the nearest raised column of the source that runs `n` cells, and to the
        // nearest column that bears no ramp.
        let mut raised = [u32::MAX; MAX_RUN as usize + 1];
        let mut bare = u32::MAX;
        // Only a column nearer than the ground's run can bear on the corner. One of those not held
        // leaves the corner down, and as they are the same for every cell at the corner, so do all.
        let bearing = (2 * u32::from(ground)).pow(2);
        let mut across = [0; SIDE];
        let across = &mut across[..=2 * usize::from(self.longest)];
        for (gap_x, dx) in across.iter_mut().zip(-window.reach..) {
            *gap_x = gap(at[0], dx).pow(2);
        }
        for (row, dz) in window.columns.iter().zip(-window.reach..=window.reach) {
            let gap_z = gap(at[1], dz).pow(2);
            for (&column, &gap_x) in row.iter().zip(&*across) {
                let squared = gap_x + gap_z;
                match column {
                    Column::Unheld if squared < bearing => return 0,
                    Column::Unheld => {}
                    Column::Raised { run, block } if run > 0 => {
                        if source.admits(block) {
                            raised[usize::from(run)] = raised[usize::from(run)].min(squared);
                        }
                    }
                    column if !column.bears() => bare = bare.min(squared),
                    _ => {}
                }
            }
        }
        // Now `raised[n]` is the nearest of those that run `n` cells or more.
        let longest = usize::from(self.longest);
        for n in (1..longest).rev() {
            raised[n] = raised[n].min(raised[n + 1]);
        }
        let nearest = raised[1];
        if nearest == u32::MAX {
            return 0;
        }
        if nearest == 0 {
            return u8::try_from(ONE).expect("a rise fits a byte");
        }
        // The stretch of flat ground from the raised column to the nearest that bears no ramp, which a
        // slope that would run past it is shortened to, so that a narrow terrace meets the ramp below it flush.
        let bare = if bare == u32::MAX { u32::MAX } else { distance(bare) };
        let limit = (u32::from(ground) * CELL).min(distance(nearest).saturating_add(bare));
        let mut highest = 0;
        for (n, &squared) in (1..).zip(&raised[1..=longest]) {
            if squared == u32::MAX {
                break;
            }
            let run = (n * CELL).min(limit);
            let from = distance(squared);
            if from < run {
                // 1 - from / run, in `ONE` to a block, rounded to the nearest with a half rounding up.
                highest = highest.max((2 * ONE * (run - from) + run) / (2 * run));
            }
        }
        u8::try_from(highest).expect("a rise fits a byte")
    }

    /// The slope over the ground cell at `at`, if it is flat ground that bears one and a corner of it
    /// stands above its top; `None` for a cell that stays square.
    pub fn slope(&self, at: VoxelPos) -> Result<Option<Slope>, Unknown> {
        if !self.classify(at.x, at.y, at.z)?.eases() {
            return Ok(None);
        }
        let window = self.window(at);
        if !window.held {
            return Err(Unknown);
        }
        Ok(self.shape(&window))
    }

    /// `slope` as it is drawn, which has to answer where ground is not held: there a corner that
    /// needs it stays down, for every cell at the corner, so that no edge between two of them opens
    /// while the ground is away. `None` also for a cell that is not held itself.
    pub fn slope_by_corner(&self, at: VoxelPos) -> Option<Slope> {
        if !self.classify(at.x, at.y, at.z).is_ok_and(Column::eases) {
            return None;
        }
        self.shape(&self.window(at))
    }

    /// The slope the columns of `window` make over its middle cell, which is ground that eases.
    fn shape(&self, window: &Window) -> Option<Slope> {
        if !window.raised {
            return None;
        }
        let corner = |u: i32, v: i32| self.rise_at(window, [2 * u, 2 * v]);
        let rises = [corner(0, 0), corner(0, 1), corner(1, 0), corner(1, 1)];
        if rises == [0; 4] {
            return None;
        }
        // The diagonal whose chord ends nearest the surface's own height at the cell's middle keeps a
        // ridge's crest and a valley's floor.
        let middle = i32::from(self.rise_at(window, [1, 1]));
        let chord = |a: u8, b: u8| (i32::from(a) + i32::from(b) - 2 * middle).abs();
        let diagonal =
            if chord(rises[0], rises[3]) <= chord(rises[1], rises[2]) { Diagonal::Main } else { Diagonal::Anti };
        Some(Slope { rises, diagonal })
    }
}
