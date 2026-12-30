//! What a building has outside its walls and its roof: a porch's deck with its posts before one door, and a chimney
//! on a gable. Both are worked out from the plan and the placed building voxel by voxel, as its walls are, so a map
//! square keeps nothing of them.

use super::compile::resolve_cube;
use super::{PlacedBuilding, forward_xz, stretch_anchor};
use crate::content::{BlocksContent, BuildingPlan, ChimneyDef, Dir, LayoutDef, PorchDef};
use crate::world::block::MorkBlockId;
use crate::world::voxel::Voxel;

/// How far the level landing before an outside door without a porch reaches out from the wall: 1 m.
pub const DOOR_LANDING: i32 = 2;
/// How far a porch's deck lies out from the wall, which its door's landing does too. Its posts stand in the outer row.
pub const PORCH_DEPTH: i32 = 3;
/// How far a chimney stands out from the wall.
pub const CHIMNEY_DEPTH: i32 = 2;
/// How far a chimney goes over the highest course of the roof.
pub const CHIMNEY_OVER_ROOF: i32 = 2;

/// Stretch bands of one axis as `(from, width, repeats)`.
type Bands<'a> = &'a [(i32, i32, i32)];

/// A run of columns along one outer wall, in the plan stretched but not turned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct WallRun {
    pub side: Dir,
    pub from: i32,
    pub to: i32,
}

impl WallRun {
    /// The columns `from..to` of the plan as it is written, moved by what is stretched before them. No stretch goes
    /// through them.
    fn stretched(side: Dir, [from, to]: [i32; 2], xb: Bands<'_>, zb: Bands<'_>) -> Self {
        let start = stretch_anchor(from, if matches!(side, Dir::Pz | Dir::Nz) { xb } else { zb });
        Self { side, from: start, to: start + to - from }
    }

    /// How far out from the wall column `(sx, sz)` of a plan `w` by `d` lies, and how far along the run.
    const fn place(self, sx: i32, sz: i32, w: i32, d: i32) -> (i32, i32) {
        let (out, along) = match self.side {
            Dir::Pz => (sz - d + 1, sx),
            Dir::Nz => (-sz, sx),
            Dir::Px => (sx - w + 1, sz),
            Dir::Nx => (-sx, sz),
        };
        (out, along - self.from)
    }

    /// The world columns `[min, max)` that the run has before `placed`'s wall, `depth` out.
    fn area(self, placed: &PlacedBuilding, depth: i32) -> Area {
        let (w, d) = (i32::from(placed.stretched_w), i32::from(placed.stretched_d));
        let last = self.to - 1;
        let corners = match self.side {
            Dir::Pz => [(self.from, d), (last, d + depth - 1)],
            Dir::Nz => [(self.from, -depth), (last, -1)],
            Dir::Px => [(w, self.from), (w + depth - 1, last)],
            Dir::Nx => [(-depth, self.from), (-1, last)],
        };
        let [a, b] = corners.map(|(sx, sz)| {
            let (lx, lz) = forward_xz(sx, sz, w, d, placed.mirror_x, placed.turn);
            [placed.origin[0] + lx, placed.origin[2] + lz]
        });
        Area { min: [a[0].min(b[0]), a[1].min(b[1])], max: [a[0].max(b[0]) + 1, a[1].max(b[1]) + 1] }
    }
}

/// World columns `[min, max)`, as `[x, z]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub min: [i32; 2],
    pub max: [i32; 2],
}

impl Area {
    pub fn contains(self, at: [i32; 2]) -> bool {
        (0..2).all(|axis| self.min[axis] <= at[axis] && at[axis] < self.max[axis])
    }
}

/// Where a placed building's porch and chimney stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OutworkAreas {
    pub deck: Option<Area>,
    pub chimney: Option<Area>,
}

/// Where a placed building's porch stands in its plan, stretched but not turned.
pub(super) struct PorchPlace {
    /// The deck's columns.
    pub run: WallRun,
    /// Those of them with a post, counted from its low end, and how many blocks high it is.
    pub posts: Vec<i32>,
    pub high: i32,
}

/// Where a placed building's chimney stands in its plan, stretched but not turned.
pub(super) struct ChimneyPlace {
    pub run: WallRun,
    pub shoulder: i32,
}

/// A porch in one layout of its plan, whose ground storey says where the door is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledPorch {
    side: Dir,
    /// The doorway's columns along its wall, in the plan as it is written.
    door: [i32; 2],
    before: i32,
    after: i32,
    posts: Vec<i32>,
    height: i32,
    deck_per_look: Vec<MorkBlockId>,
    post_per_look: Vec<MorkBlockId>,
}

impl CompiledPorch {
    pub(super) fn door_run(&self, xb: Bands<'_>, zb: Bands<'_>) -> WallRun {
        WallRun::stretched(self.side, self.door, xb, zb)
    }

    fn deck_run(&self, xb: Bands<'_>, zb: Bands<'_>) -> WallRun {
        let door = self.door_run(xb, zb);
        WallRun { from: door.from - self.before, to: door.to + self.after, ..door }
    }

    pub(super) fn memory_bytes(&self) -> usize {
        self.posts.capacity() * size_of::<i32>()
            + (self.deck_per_look.capacity() + self.post_per_look.capacity()) * size_of::<MorkBlockId>()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledChimney {
    side: Dir,
    span: [i32; 2],
    shoulder: i32,
    block_per_look: Vec<MorkBlockId>,
}

impl CompiledChimney {
    fn run(&self, xb: Bands<'_>, zb: Bands<'_>) -> WallRun {
        WallRun::stretched(self.side, self.span, xb, zb)
    }

    pub(super) const fn memory_bytes(&self) -> usize {
        self.block_per_look.capacity() * size_of::<MorkBlockId>()
    }
}

/// The plan's porch as `layout` has it: at the one door of its letter in the ground storey's outer walls.
pub(super) fn compile_porch(
    plan: &BuildingPlan,
    layout: &LayoutDef,
    look_names: &[&String],
    blocks: &BlocksContent,
) -> Option<CompiledPorch> {
    let PorchDef { door, before, after, posts, height, deck_role, post_role } = plan.porch.as_ref()?;
    let ground = plan.storeys.get(layout.storeys.first()?)?;
    let &(side, from, to) = ground.outer_runs(door).first()?;
    let resolve = |role: &str| look_names.iter().map(|look| resolve_cube(plan, look, role, blocks)).collect();
    Some(CompiledPorch {
        side,
        door: [i32::from(from), i32::from(to)],
        before: i32::from(*before),
        after: i32::from(*after),
        posts: posts.iter().copied().map(i32::from).collect(),
        height: i32::from(*height),
        deck_per_look: resolve(deck_role),
        post_per_look: resolve(post_role),
    })
}

pub(super) fn compile_chimney(
    plan: &BuildingPlan,
    look_names: &[&String],
    blocks: &BlocksContent,
) -> Option<CompiledChimney> {
    let ChimneyDef { side, span, shoulder, role } = plan.chimney.as_ref()?;
    Some(CompiledChimney {
        side: *side,
        span: span.map(i32::from),
        shoulder: i32::from(*shoulder),
        block_per_look: look_names.iter().map(|look| resolve_cube(plan, look, role, blocks)).collect(),
    })
}

/// How far a building's envelope goes past its walls on each side, `[-x, +x, -z, +z]`, for its roof's overhang and
/// its chimney. The porch's part comes with its door's landing.
pub(super) fn bare_pad(chimney: Option<&CompiledChimney>, overhang: i8, mirror_x: bool, turn: u8) -> [u8; 4] {
    let mut pad = [overhang.max(0).unsigned_abs(); 4];
    if let Some(chimney) = chimney {
        let side = match chimney.side.transform(mirror_x, turn) {
            Dir::Nx => 0,
            Dir::Px => 1,
            Dir::Nz => 2,
            Dir::Pz => 3,
        };
        pad[side] = pad[side].max(CHIMNEY_DEPTH as u8);
    }
    pad
}

/// A placed building's porch and chimney, with its look and stretches.
#[derive(Clone, Copy)]
pub(super) struct Outworks<'a> {
    pub porch: Option<&'a CompiledPorch>,
    pub chimney: Option<&'a CompiledChimney>,
    pub placed: &'a PlacedBuilding,
    pub xb: Bands<'a>,
    pub zb: Bands<'a>,
}

impl Outworks<'_> {
    pub fn porch_place(&self) -> Option<PorchPlace> {
        self.porch.map(|porch| PorchPlace {
            run: porch.deck_run(self.xb, self.zb),
            posts: porch.posts.clone(),
            high: porch.height,
        })
    }

    pub fn chimney_place(&self) -> Option<ChimneyPlace> {
        self.chimney.map(|chimney| ChimneyPlace { run: chimney.run(self.xb, self.zb), shoulder: chimney.shoulder })
    }

    pub fn areas(&self) -> OutworkAreas {
        OutworkAreas {
            deck: self.porch.map(|porch| porch.deck_run(self.xb, self.zb).area(self.placed, PORCH_DEPTH)),
            chimney: self.chimney.map(|chimney| chimney.run(self.xb, self.zb).area(self.placed, CHIMNEY_DEPTH)),
        }
    }

    /// What they have in the column `[sx, sz]`, one outside the walls in the plan stretched but not turned. From
    /// `lowest` up the space under the building's floor is filled.
    pub fn column(&self, [sx, sz]: [i32; 2], lowest: i32, foundation: MorkBlockId) -> Option<OutworksColumn> {
        let (w, d) = (i32::from(self.placed.stretched_w), i32::from(self.placed.stretched_d));
        let look = usize::from(self.placed.look_idx);
        let block = |id| Voxel::square(id).expect("a palette's block fits a word");
        let place = |run: WallRun, depth: i32| {
            let (out, along) = run.place(sx, sz, w, d);
            ((1..=depth).contains(&out) && (0..run.to - run.from).contains(&along)).then_some((out, along))
        };
        let chimney = self.chimney.and_then(|chimney| {
            let run = chimney.run(self.xb, self.zb);
            let (_, along) = place(run, CHIMNEY_DEPTH)?;
            // Over its shoulder it is a column narrower at both ends.
            let at_end = along == 0 || along == run.to - run.from - 1;
            let to = if at_end { chimney.shoulder } else { i32::MAX };
            Some(ChimneyColumn { from: lowest.min(0), to, block: block(chimney.block_per_look[look]) })
        });
        let porch = self.porch.and_then(|porch| {
            let (out, along) = place(porch.deck_run(self.xb, self.zb), PORCH_DEPTH)?;
            let is_post = out == PORCH_DEPTH && porch.posts.contains(&along);
            Some(PorchColumn {
                lowest,
                foundation: block(foundation),
                deck: block(porch.deck_per_look[look]),
                on_deck: if is_post { block(porch.post_per_look[look]) } else { Voxel::CLEARED },
                height: porch.height,
            })
        });
        (chimney.is_some() || porch.is_some()).then_some(OutworksColumn { chimney, porch })
    }
}

/// What a building's porch and chimney have in one column, by rows counted from its floor.
#[derive(Clone, Copy)]
pub(super) struct OutworksColumn {
    chimney: Option<ChimneyColumn>,
    porch: Option<PorchColumn>,
}

#[derive(Clone, Copy)]
struct ChimneyColumn {
    from: i32,
    to: i32,
    block: Voxel,
}

#[derive(Clone, Copy)]
struct PorchColumn {
    lowest: i32,
    foundation: Voxel,
    deck: Voxel,
    /// A post, or between a deck's posts the ground cleared, as it may stand a voxel over the floor.
    on_deck: Voxel,
    height: i32,
}

impl OutworksColumn {
    pub fn at(&self, row: i32) -> Option<Voxel> {
        if let Some(chimney) = self.chimney.filter(|chimney| (chimney.from..chimney.to).contains(&row)) {
            return Some(chimney.block);
        }
        let porch = self.porch.filter(|porch| row < porch.height)?;
        match row {
            ..-1 => (row >= porch.lowest).then_some(porch.foundation),
            -1 => Some(porch.deck),
            _ => Some(porch.on_deck),
        }
    }
}
