//! Trial town generator for `task/town-cost` (U-WB2EKVRLZREYLTEB): lays the eight building kinds
//! from the buildings design (`plans.rs`) on flat ground with walkable streets, without heap
//! allocations so workers and point readers evaluate any voxel or chunk deterministically.

use serde::Deserialize;

use super::{MorkWorldgen, SALT_TOWN, mix, surface_height};
use crate::content::between;
use crate::world::block::{AIR, MorkBlockId};
use crate::world::coords::{MIN_Y, VoxelPos};

/// Town mode off: normal worldgen untouched.
pub const TOWN_OFF: u32 = 0;
/// Flat ground with streets and yards, no buildings (A/B empty-ground control).
pub const TOWN_FLAT: u32 = 1;
/// Full 72-building town within 128 m of the origin.
pub const TOWN_FULL: u32 = 2;
/// Half-density town: 36 buildings (checkerboard half of every kind, keeping the tall roof block).
pub const TOWN_HALF: u32 = 3;

/// Ground surface voxel y inside the town plateau (standing feet at y = 0.0 m).
pub const TOWN_FLOOR_Y: i32 = -1;
/// Half-width of the flat town plateau in voxels (144 m each way from origin).
pub const FLAT_REACH: i32 = 288;
/// Half-width where the transition back to natural terrain ends in voxels (176 m).
pub const BLEND_END: i32 = 352;
/// Grid pitch per building cell in voxels (20 m).
pub const CELL_VOXELS: i32 = 40;
/// Street paving half-width from each cell boundary in voxels (4 m each side -> 8 m streets).
const STREET_HALF: i32 = 8;
/// Extent of paved street grid in voxels (110 m each way, past the outer buildings).
const STREET_EXTENT: i32 = 220;
/// Foundation depth below `TOWN_FLOOR_Y` in voxels.
const FOUNDATION_MIN_Y: i32 = -4;

/// Trial town settings resolved into `MorkWorldgen` from `worldgen.json`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MorkTownTrial {
    /// 0 off, 1 flat empty ground, 2 full 72-building town, 3 half 36-building town.
    #[serde(default)]
    pub mode: u32,
    /// When > 0, chunks strictly beyond this Chebyshev chunk distance from the view centre are
    /// meshed exterior-only (rooms below column tops sealed before lighting and meshing).
    #[serde(default)]
    pub exterior_beyond_chunks: u32,
}

impl MorkTownTrial {
    pub const fn is_active(&self) -> bool {
        self.mode != TOWN_OFF
    }

    pub fn validate(&self) -> Result<(), String> {
        between("mode", self.mode, TOWN_OFF, TOWN_HALF)?;
        between("exterior_beyond_chunks", self.exterior_beyond_chunks, 0, 64)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildingKind {
    Hut,
    House1,
    House2,
    Barn,
    Shop,
    Block3,
    Block4,
    Block5,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RoofKind {
    FlatParapet,
    GableRidgeX,
    GableRidgeZ,
}

#[derive(Clone, Copy)]
struct Bulkhead {
    x0: i32,
    z0: i32,
    plan: &'static [&'static str],
}

struct PlanDef {
    floors: &'static [&'static [&'static str]],
    stretch: Option<(usize, usize, usize)>,
    roof: RoofKind,
    gable_loft_window: bool,
    bulkhead: Option<Bulkhead>,
    ladder_face: u8,
}

const HUT_F0: &[&str] = &[
    "########",
    "#      #",
    "#      w",
    "#      w",
    "#      #",
    "#      #",
    "#      #",
    "##DD####",
];
const HUT_FLOORS: &[&[&str]] = &[HUT_F0];

const HOUSE1_F0: &[&str] = &[
    "##ww##DD########",
    "#        +     #",
    "#        +     w",
    "#        +     w",
    "w        d     #",
    "w        d   oL#",
    "#        +   oL#",
    "#        +     #",
    "#        ++++++#",
    "#              #",
    "#              #",
    "##ww##DD##ww####",
];
const HOUSE1_FLOORS: &[&[&str]] = &[HOUSE1_F0];

const HOUSE2_F0: &[&str] = &[
    "##ww##DD########",
    "#        +     #",
    "#        +     w",
    "#55      +     w",
    "#44      d     #",
    "#33      d     #",
    "#22      +     #",
    "#11      +     #",
    "w..      ++++++#",
    "w              #",
    "#              #",
    "##ww##DD##ww####",
];
const HOUSE2_F1: &[&str] = &[
    "##ww##ww########",
    "#        +     #",
    "#        +     w",
    "#uu      +     w",
    "#uu      d     #",
    "#uu      d     #",
    "#uu      +     #",
    "#uu      +     #",
    "wuu      ++++++#",
    "w              #",
    "#              #",
    "##ww##ww##ww####",
];
const HOUSE2_FLOORS: &[&[&str]] = &[HOUSE2_F0, HOUSE2_F1];

const BARN_F0: &[&str] = &[
    "######GGGGGG########",
    "#...........  LL   #",
    "#...........  oo   #",
    "#...........       #",
    "w...........       w",
    "w...........       w",
    "#...........       #",
    "#...........       #",
    "#...........       #",
    "#...........       #",
    "w...........       w",
    "w...........       w",
    "#...........       #",
    "#...........       #",
    "#...........       #",
    "######GGGGGG########",
];
const BARN_FLOORS: &[&[&str]] = &[BARN_F0];

const SHOP_F0: &[&str] = &[
    "##DD################",
    "#                  #",
    "#                oL#",
    "#                oL#",
    "#                  #",
    "#                  #",
    "#+++++++++++++dd+++#",
    "#                  #",
    "#                  #",
    "#                  #",
    "w                  w",
    "w                  w",
    "#                  #",
    "#                  #",
    "#                  #",
    "##wwww##DD##wwww####",
];
const SHOP_FLOORS: &[&[&str]] = &[SHOP_F0];
const BULKHEAD_PLAN: &[&str] = &[
    "######",
    "#    #",
    "#    #",
    "#    #",
    "#    #",
    "##DD##",
];

const BLOCK_GROUND: &[&str] = &[
    "##ww##ww##DD####ww##ww##",
    "#       +      +       #",
    "w       +      +       w",
    "w       +      +       w",
    "#       d      d       #",
    "#       d      d       #",
    "w       +      +       w",
    "w       +      +       w",
    "#       +      +       #",
    "#       + 55   +       #",
    "#++++++++ 44   ++++++++#",
    "#       + 33   +       #",
    "w       + 22   +       w",
    "w       + 11   +       w",
    "#       + ..   +       #",
    "#       d      d       #",
    "w       d      d       w",
    "w       +      +       w",
    "#       +      +       #",
    "##ww##ww##DD####ww##ww##",
];
const BLOCK_STAIR_SOUTH: &[&str] = &[
    "##ww##ww##ww####ww##ww##",
    "#       +      +       #",
    "w       +      +       w",
    "w       +      +       w",
    "#       d      d       #",
    "#       d      d       #",
    "w       +      +       w",
    "w       +      +       w",
    "#       +   .. +       #",
    "#       + uu11 +       #",
    "#++++++++ uu22 ++++++++#",
    "#       + uu33 +       #",
    "w       + uu44 +       w",
    "w       + uu55 +       w",
    "#       + uu   +       #",
    "#       d      d       #",
    "w       d      d       w",
    "w       +      +       w",
    "#       +      +       #",
    "##ww##ww##ww####ww##ww##",
];
const BLOCK_STAIR_NORTH_UPPER: &[&str] = &[
    "##ww##ww##ww####ww##ww##",
    "#       +      +       #",
    "w       +      +       w",
    "w       +      +       w",
    "#       d      d       #",
    "#       d      d       #",
    "w       +      +       w",
    "w       +      +       w",
    "#       +   uu +       #",
    "#       + 55uu +       #",
    "#++++++++ 44uu ++++++++#",
    "#       + 33uu +       #",
    "w       + 22uu +       w",
    "w       + 11uu +       w",
    "#       + ..   +       #",
    "#       d      d       #",
    "w       d      d       w",
    "w       +      +       w",
    "#       +      +       #",
    "##ww##ww##ww####ww##ww##",
];
const BLOCK_LADDER_AFTER_NORTH: &[&str] = &[
    "##ww##ww##ww####ww##ww##",
    "#       +      +       #",
    "w       +      +       w",
    "w       +      +       w",
    "#       d      d       #",
    "#       d      d       #",
    "w       +    oL+       w",
    "w       +    oL+       w",
    "#       +      +       #",
    "#       + uu   +       #",
    "#++++++++ uu   ++++++++#",
    "#       + uu   +       #",
    "w       + uu   +       w",
    "w       + uu   +       w",
    "#       + uu   +       #",
    "#       d      d       #",
    "w       d      d       w",
    "w       +      +       w",
    "#       +      +       #",
    "##ww##ww##ww####ww##ww##",
];
const BLOCK_LADDER_AFTER_SOUTH: &[&str] = &[
    "##ww##ww##ww####ww##ww##",
    "#       +      +       #",
    "w       +      +       w",
    "w       +      +       w",
    "#       d      d       #",
    "#       d      d       #",
    "w       +    oL+       w",
    "w       +    oL+       w",
    "#       +   uu +       #",
    "#       +   uu +       #",
    "#++++++++   uu ++++++++#",
    "#       +   uu +       #",
    "w       +   uu +       w",
    "w       +   uu +       w",
    "#       +      +       #",
    "#       d      d       #",
    "w       d      d       w",
    "w       +      +       w",
    "#       +      +       #",
    "##ww##ww##ww####ww##ww##",
];
const BLOCK_LADDER_TOP: &[&str] = &[
    "##ww##ww##ww####ww##ww##",
    "#       +      +       #",
    "w       +    oL+       w",
    "w       +    oL+       w",
    "#       d      d       #",
    "#       d      d       #",
    "w       +      +       w",
    "w       +      +       w",
    "#       +      +       #",
    "#       +      +       #",
    "#++++++++      ++++++++#",
    "#       +      +       #",
    "w       +      +       w",
    "w       +      +       w",
    "#       +      +       #",
    "#       d      d       #",
    "w       d      d       w",
    "w       +      +       w",
    "#       +      +       #",
    "##ww##ww##ww####ww##ww##",
];

const BLOCK3_FLOORS: &[&[&str]] = &[BLOCK_GROUND, BLOCK_LADDER_AFTER_NORTH, BLOCK_LADDER_TOP];
const BLOCK4_FLOORS: &[&[&str]] =
    &[BLOCK_GROUND, BLOCK_STAIR_SOUTH, BLOCK_LADDER_AFTER_SOUTH, BLOCK_LADDER_TOP];
const BLOCK5_FLOORS: &[&[&str]] = &[
    BLOCK_GROUND,
    BLOCK_STAIR_SOUTH,
    BLOCK_STAIR_NORTH_UPPER,
    BLOCK_LADDER_AFTER_NORTH,
    BLOCK_LADDER_TOP,
];

const PLAN_HUT: PlanDef = PlanDef {
    floors: HUT_FLOORS,
    stretch: None,
    roof: RoofKind::GableRidgeX,
    gable_loft_window: false,
    bulkhead: None,
    ladder_face: 1,
};
const PLAN_HOUSE1: PlanDef = PlanDef {
    floors: HOUSE1_FLOORS,
    stretch: Some((4, 5, 2)),
    roof: RoofKind::GableRidgeX,
    gable_loft_window: true,
    bulkhead: None,
    ladder_face: 1,
};
const PLAN_HOUSE2: PlanDef = PlanDef {
    floors: HOUSE2_FLOORS,
    stretch: Some((4, 5, 2)),
    roof: RoofKind::GableRidgeX,
    gable_loft_window: false,
    bulkhead: None,
    ladder_face: 1,
};
const PLAN_BARN: PlanDef = PlanDef {
    floors: BARN_FLOORS,
    stretch: None,
    roof: RoofKind::GableRidgeZ,
    gable_loft_window: false,
    bulkhead: None,
    ladder_face: 2,
};
const PLAN_SHOP: PlanDef = PlanDef {
    floors: SHOP_FLOORS,
    stretch: None,
    roof: RoofKind::FlatParapet,
    gable_loft_window: false,
    bulkhead: Some(Bulkhead { x0: 14, z0: 0, plan: BULKHEAD_PLAN }),
    ladder_face: 1,
};
const BLOCK_BULKHEAD: Option<Bulkhead> = Some(Bulkhead { x0: 10, z0: 0, plan: BULKHEAD_PLAN });
const PLAN_BLOCK3: PlanDef = PlanDef {
    floors: BLOCK3_FLOORS,
    stretch: None,
    roof: RoofKind::FlatParapet,
    gable_loft_window: false,
    bulkhead: BLOCK_BULKHEAD,
    ladder_face: 1,
};
const PLAN_BLOCK4: PlanDef = PlanDef {
    floors: BLOCK4_FLOORS,
    stretch: None,
    roof: RoofKind::FlatParapet,
    gable_loft_window: false,
    bulkhead: BLOCK_BULKHEAD,
    ladder_face: 1,
};
const PLAN_BLOCK5: PlanDef = PlanDef {
    floors: BLOCK5_FLOORS,
    stretch: None,
    roof: RoofKind::FlatParapet,
    gable_loft_window: false,
    bulkhead: BLOCK_BULKHEAD,
    ladder_face: 1,
};

const fn plan_of(kind: BuildingKind) -> &'static PlanDef {
    match kind {
        BuildingKind::Hut => &PLAN_HUT,
        BuildingKind::House1 => &PLAN_HOUSE1,
        BuildingKind::House2 => &PLAN_HOUSE2,
        BuildingKind::Barn => &PLAN_BARN,
        BuildingKind::Shop => &PLAN_SHOP,
        BuildingKind::Block3 => &PLAN_BLOCK3,
        BuildingKind::Block4 => &PLAN_BLOCK4,
        BuildingKind::Block5 => &PLAN_BLOCK5,
    }
}

/// Which building kind occupies cell `(gx, gz)` in the 72-building town, or `None` outside it.
/// Cells sit at `gx, gz in -5..=4` with centres at `((2*gx+1)*10, (2*gz+1)*10)` m, so `(0, 0)`
/// is the crossroads of the Main Avenue (`x = 0`) and Cross Street (`z = 0`).
pub const fn cell_kind(gx: i32, gz: i32) -> Option<BuildingKind> {
    if gx < -5 || gx > 4 || gz < -5 || gz > 4 {
        return None;
    }
    let ox = (2 * gx + 1).abs();
    let oz = (2 * gz + 1).abs();
    let r2 = ox * ox + oz * oz;
    match (ox, oz, r2) {
        (1, 1, _) => Some(BuildingKind::Block5),
        (1, 3, _) => Some(BuildingKind::Block4),
        (3, 1, _) => Some(BuildingKind::Block3),
        (3, 3, _) | (1, 5, _) | (5, 1, _) => Some(BuildingKind::Shop),
        (3, 5, _) | (5, 3, _) | (5, 5, _) | (1, 7, _) => Some(BuildingKind::House2),
        (7, 1, _) | (3, 7, _) | (7, 3, _) | (5, 7, _) | (7, 5, _) => Some(BuildingKind::House1),
        (1, 9, _) => Some(BuildingKind::Barn),
        (9, 1, _) => Some(BuildingKind::Hut),
        // Four cells along the Main Avenue ends complete 72 buildings within 103 m of the origin;
        // two barns on the west side and two huts on the east keep exact parity in half mode.
        (3, 9, _) => {
            if gx < 0 {
                Some(BuildingKind::Barn)
            } else {
                Some(BuildingKind::Hut)
            }
        }
        _ => None,
    }
}

/// A placed town building in world voxels, computed in O(1) from `(gx, gz)` and `seed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedBuilding {
    pub kind: BuildingKind,
    pub gx: i32,
    pub gz: i32,
    pub min_x: i32,
    pub min_z: i32,
    /// Exclusive.
    pub max_x: i32,
    /// Exclusive.
    pub max_z: i32,
    /// Highest voxel y occupied by the building (inclusive).
    pub top: i32,
    raw_w: i32,
    raw_d: i32,
    stretch_n: usize,
    mirror: bool,
    turn: u8,
    wall: MorkBlockId,
    roof: MorkBlockId,
}

const fn mirror_facing(f: u8) -> u8 {
    match f {
        1 => 3,
        3 => 1,
        other => other,
    }
}

const fn turn_facing(f: u8, turn: u8) -> u8 {
    (f + turn) % 4
}

/// Maps transformed local `(rx, rz)` back to stretched plan coordinates `(lx, lz)`.
const fn inv_transform_xz(rx: i32, rz: i32, raw_w: i32, raw_d: i32, mirror: bool, turn: u8) -> (i32, i32) {
    let (mx, mz) = match turn % 4 {
        0 => (rx, rz),
        1 => (raw_w - 1 - rz, rx),
        2 => (raw_w - 1 - rx, raw_d - 1 - rz),
        _ => (rz, raw_d - 1 - rx),
    };
    let lx = if mirror { raw_w - 1 - mx } else { mx };
    (lx, mz)
}

const fn unstretch_col(lx: usize, stretch: Option<(usize, usize, usize)>, count: usize) -> usize {
    let Some((c0, c1, _)) = stretch else { return lx };
    if count == 0 || lx <= c1 {
        return lx;
    }
    let span = c1 - c0 + 1;
    let added = count * span;
    if lx <= c1 + added {
        c0 + (lx - (c1 + 1)) % span
    } else {
        lx - added
    }
}

/// The building in cell `(gx, gz)`, if active in `worldgen.town.mode`.
pub fn cell_building(worldgen: &MorkWorldgen, seed: u64, gx: i32, gz: i32) -> Option<PlacedBuilding> {
    match worldgen.town.mode {
        TOWN_FULL => {}
        TOWN_HALF => {
            if (gx + gz).rem_euclid(2) != 0 {
                return None;
            }
        }
        _ => return None,
    }
    let kind = cell_kind(gx, gz)?;
    let def = plan_of(kind);
    let h = mix(seed, SALT_TOWN, gx, 0, gz);

    let stretch_n = match def.stretch {
        Some((_, _, max_r)) => (h as usize) % (max_r + 1),
        None => 0,
    };
    let base_w = def.floors[0][0].len();
    let stretch_add = match def.stretch {
        Some((c0, c1, _)) => stretch_n * (c1 - c0 + 1),
        None => 0,
    };
    let raw_w = (base_w + stretch_add) as i32;
    let raw_d = def.floors[0].len() as i32;

    // Keep the tall core block at (0, 0) fixed (doors onto Main Avenue, open SW roof for the roof
    // camera). Orient other core blocks and shops to face their nearest avenue so the Main Avenue
    // stays 10 m wide throughout the core.
    let ox = (2 * gx + 1).abs();
    let oz = (2 * gz + 1).abs();
    let (turn, mirror) = match kind {
        BuildingKind::Block5 if gx == 0 && gz == 0 => (3u8, false),
        BuildingKind::Block5 | BuildingKind::Block4 => (if gx < 0 { 1 } else { 3 }, ((h >> 4) & 1) != 0),
        BuildingKind::Block3 => (if gz < 0 { 0 } else { 2 }, ((h >> 4) & 1) != 0),
        BuildingKind::Shop => {
            let t = if ox <= oz {
                if gx < 0 { 1 } else { 3 }
            } else if gz < 0 {
                0
            } else {
                2
            };
            (t, ((h >> 4) & 1) != 0)
        }
        _ => (((h >> 2) & 3) as u8, ((h >> 4) & 1) != 0),
    };

    let (tw, td) = if turn % 2 == 0 { (raw_w, raw_d) } else { (raw_d, raw_w) };
    // Even world voxel origin inside the 40x40 cell, centred.
    let cell_x0 = gx * CELL_VOXELS;
    let cell_z0 = gz * CELL_VOXELS;
    let min_x = cell_x0 + (((CELL_VOXELS - tw) / 2) & !1);
    let min_z = cell_z0 + (((CELL_VOXELS - td) / 2) & !1);

    let storeys = def.floors.len() as i32;
    let top_wall_y = storeys * 6;
    let roof_top = match def.roof {
        RoofKind::FlatParapet => top_wall_y + if def.bulkhead.is_some() { 5 } else { 1 },
        RoofKind::GableRidgeX => top_wall_y + (raw_d - 1) / 2 + 1,
        RoofKind::GableRidgeZ => top_wall_y + (raw_w - 1) / 2 + 1,
    };

    let kinds = (worldgen.wall_kinds as usize).max(1);
    let wall = worldgen.walls[((h >> 8) as usize) % kinds];
    // Give pitched roofs a contrasting material: terracotta brick over concrete walls, slate rock
    // over brick walls.
    let roof = if kinds >= 2 && wall != worldgen.walls[0] { worldgen.walls[0] } else { worldgen.rock };

    Some(PlacedBuilding {
        kind,
        gx,
        gz,
        min_x,
        min_z,
        max_x: min_x + tw,
        max_z: min_z + td,
        top: roof_top,
        raw_w,
        raw_d,
        stretch_n,
        mirror,
        turn,
        wall,
        roof,
    })
}

/// The placed town building covering world column `(x, z)`, if any.
pub fn building_at(worldgen: &MorkWorldgen, seed: u64, x: i32, z: i32) -> Option<PlacedBuilding> {
    let gx = x.div_euclid(CELL_VOXELS);
    let gz = z.div_euclid(CELL_VOXELS);
    cell_building(worldgen, seed, gx, gz).filter(|b| b.contains_column(x, z))
}

impl PlacedBuilding {
    pub const fn contains_column(&self, x: i32, z: i32) -> bool {
        x >= self.min_x && x < self.max_x && z >= self.min_z && z < self.max_z
    }

    /// Block placed by this building at `v` (assumed inside its column footprint), or `None` below
    /// its foundation where ground takes over.
    pub fn block(&self, worldgen: &MorkWorldgen, v: VoxelPos) -> Option<MorkBlockId> {
        if v.y < FOUNDATION_MIN_Y {
            return None;
        }
        if v.y <= TOWN_FLOOR_Y {
            return Some(worldgen.rock);
        }
        if v.y > self.top {
            return Some(AIR);
        }

        let def = plan_of(self.kind);
        let (lx, lz) = inv_transform_xz(v.x - self.min_x, v.z - self.min_z, self.raw_w, self.raw_d, self.mirror, self.turn);
        let storeys = def.floors.len() as i32;
        let top_wall_y = storeys * 6;

        if v.y < top_wall_y {
            let storey = (v.y / 6) as usize;
            let dy = v.y % 6;
            let orig_x = unstretch_col(lx as usize, def.stretch, self.stretch_n);
            let ch = def.floors[storey][lz as usize].as_bytes()[orig_x];
            let block = match ch {
                b'#' => self.wall,
                b'w' => {
                    if (2..4).contains(&dy) {
                        worldgen.window
                    } else {
                        self.wall
                    }
                }
                // Doorways stand open for this trial.
                b'D' => {
                    if dy < 4 {
                        AIR
                    } else {
                        self.wall
                    }
                }
                b'G' | b'.' | b'o' => AIR,
                b'+' => worldgen.slab,
                b'd' => {
                    if dy < 4 {
                        AIR
                    } else {
                        worldgen.slab
                    }
                }
                b' ' | b'u' => {
                    if dy < 5 {
                        AIR
                    } else {
                        worldgen.slab
                    }
                }
                b'L' => {
                    let lf = turn_facing(if self.mirror { mirror_facing(def.ladder_face) } else { def.ladder_face }, self.turn);
                    worldgen.ladders[usize::from(lf & 3)]
                }
                b'1'..=b'5' => {
                    let h = i32::from(ch - b'0');
                    if dy < h { worldgen.slab } else { AIR }
                }
                _ => AIR,
            };
            return Some(block);
        }

        let dy = v.y - top_wall_y;
        let block = match def.roof {
            RoofKind::FlatParapet => {
                // Bulkhead overwrites parapet where they meet (matching plans.rs draw order).
                if let Some(bh) = def.bulkhead {
                    let bh_d = bh.plan.len() as i32;
                    let bh_w = bh.plan[0].len() as i32;
                    let bx = lx - bh.x0;
                    let bz = lz - bh.z0;
                    if bx >= 0 && bx < bh_w && bz >= 0 && bz < bh_d && dy < 6 {
                        let ch = bh.plan[bz as usize].as_bytes()[bx as usize];
                        return Some(match ch {
                            b'#' => self.wall,
                            b'D' => {
                                if dy < 4 {
                                    AIR
                                } else {
                                    self.wall
                                }
                            }
                            b' ' => {
                                if dy < 5 {
                                    AIR
                                } else {
                                    worldgen.slab
                                }
                            }
                            _ => AIR,
                        });
                    }
                }
                if dy < 2 && (lx == 0 || lx == self.raw_w - 1 || lz == 0 || lz == self.raw_d - 1) {
                    self.wall
                } else {
                    AIR
                }
            }
            RoofKind::GableRidgeX => {
                let k = lz.min(self.raw_d - 1 - lz);
                if dy == k || dy == k + 1 {
                    self.roof
                } else if dy < k && (lx == 0 || lx == self.raw_w - 1) {
                    let is_win = def.gable_loft_window && lx == 0 && (4..=5).contains(&lz) && (2..=3).contains(&dy);
                    if is_win { worldgen.window } else { self.wall }
                } else {
                    AIR
                }
            }
            RoofKind::GableRidgeZ => {
                let k = lx.min(self.raw_w - 1 - lx);
                if dy == k || dy == k + 1 {
                    self.roof
                } else if dy < k && (lz == 0 || lz == self.raw_d - 1) {
                    self.wall
                } else {
                    AIR
                }
            }
        };
        Some(block)
    }
}

/// Whether normal plot buildings are suppressed on plot `(px, pz)` because it touches the town
/// plateau or its blend ring.
pub const fn suppresses_plot(worldgen: &MorkWorldgen, px: i32, pz: i32) -> bool {
    worldgen.town.is_active() && px >= -3 && px <= 2 && pz >= -3 && pz <= 2
}

/// Whether column `(x, z)` lies inside the town plateau or its blend ring to natural terrain.
pub const fn in_zone(worldgen: &MorkWorldgen, x: i32, z: i32) -> bool {
    worldgen.town.is_active() && x.abs() < BLEND_END && z.abs() < BLEND_END
}

/// Ground surface height inside the town zone: flat `TOWN_FLOOR_Y` inside `FLAT_REACH`, linearly
/// blended to `natural_surface` across `FLAT_REACH..BLEND_END`.
fn zone_surface(x: i32, z: i32, natural_surface: i32) -> i32 {
    let d = x.abs().max(z.abs());
    if d <= FLAT_REACH {
        TOWN_FLOOR_Y
    } else {
        let span = BLEND_END - FLAT_REACH;
        let t = d - FLAT_REACH;
        TOWN_FLOOR_Y + (natural_surface - TOWN_FLOOR_Y) * t / span
    }
}

/// Whether column `(x, z)` is paved street on the flat town plateau.
const fn is_street(x: i32, z: i32) -> bool {
    if x.abs() > STREET_EXTENT || z.abs() > STREET_EXTENT {
        return false;
    }
    let rx = x.rem_euclid(CELL_VOXELS);
    let rz = z.rem_euclid(CELL_VOXELS);
    rx < STREET_HALF || rx >= CELL_VOXELS - STREET_HALF || rz < STREET_HALF || rz >= CELL_VOXELS - STREET_HALF
}

/// Ground block at `v` inside the town zone (assuming no building covers `v`).
fn zone_ground(worldgen: &MorkWorldgen, v: VoxelPos, surface: i32) -> MorkBlockId {
    if v.y > surface {
        return AIR;
    }
    let depth = surface - v.y;
    if depth == 0 {
        if v.x.abs().max(v.z.abs()) <= FLAT_REACH && is_street(v.x, v.z) {
            worldgen.slab
        } else {
            worldgen.surface
        }
    } else if depth <= worldgen.shape.subsoil_depth {
        worldgen.subsoil
    } else {
        worldgen.rock
    }
}

/// Block at `v` inside the town zone given a pre-looked-up `building` and `surface` height.
pub fn block_in_column(
    worldgen: &MorkWorldgen,
    v: VoxelPos,
    surface: i32,
    building: Option<PlacedBuilding>,
) -> MorkBlockId {
    if let Some(block) = building.and_then(|b| b.block(worldgen, v)) {
        return block;
    }
    zone_ground(worldgen, v, surface)
}

/// Block at `v` if `v` lies in an active town zone, else `None` (caller runs normal worldgen).
pub fn block_at(worldgen: &MorkWorldgen, seed: u64, v: VoxelPos) -> Option<MorkBlockId> {
    if !in_zone(worldgen, v.x, v.z) {
        return None;
    }
    let building = building_at(worldgen, seed, v.x, v.z);
    let d = v.x.abs().max(v.z.abs());
    let surface = if d <= FLAT_REACH { TOWN_FLOOR_Y } else { zone_surface(v.x, v.z, surface_height(seed, v.x, v.z)) };
    Some(block_in_column(worldgen, v, surface, building))
}

/// Upper bound on generated non-air y in column `(x, z)` inside the town zone, or `None` outside.
pub fn column_bound(worldgen: &MorkWorldgen, seed: u64, x: i32, z: i32) -> Option<i32> {
    if !in_zone(worldgen, x, z) {
        return None;
    }
    let d = x.abs().max(z.abs());
    let surface = if d <= FLAT_REACH { TOWN_FLOOR_Y } else { zone_surface(x, z, surface_height(seed, x, z)) };
    let btop = building_at(worldgen, seed, x, z).map_or(MIN_Y, |b| b.top);
    Some(surface.max(btop))
}

/// Town surface height for `Columns::fill`, avoiding natural-terrain noise inside `FLAT_REACH`.
pub fn column_surface(seed: u64, x: i32, z: i32) -> i32 {
    if x.abs().max(z.abs()) <= FLAT_REACH {
        TOWN_FLOOR_Y
    } else {
        zone_surface(x, z, surface_height(seed, x, z))
    }
}

/// Every building placed in the town for `worldgen` and `seed`.
pub fn all_buildings(worldgen: &MorkWorldgen, seed: u64) -> Vec<PlacedBuilding> {
    let mut out = Vec::new();
    for gz in -5..=4 {
        for gx in -5..=4 {
            if let Some(b) = cell_building(worldgen, seed, gx, gz) {
                out.push(b);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::base_shared;
    use crate::world::chunk::air;
    use crate::world::coords::{ChunkPos, EDGE, SHIFT, local_index};
    use crate::world::worldgen::{Generator, PointReader, block_at as world_block_at, column_top};

    fn town_worldgen(mode: u32) -> MorkWorldgen {
        let base = base_shared().worldgen();
        MorkWorldgen { town: MorkTownTrial { mode, exterior_beyond_chunks: 0 }, ..base }
    }

    #[test]
    fn full_town_has_72_non_overlapping_buildings_within_128m_and_half_has_36() {
        let full = town_worldgen(TOWN_FULL);
        let half = town_worldgen(TOWN_HALF);
        let flat = town_worldgen(TOWN_FLAT);
        let seed = 1_618_033_988_749u64;

        let bs = all_buildings(&full, seed);
        assert_eq!(bs.len(), 72, "full town must have 72 buildings");
        assert_eq!(all_buildings(&half, seed).len(), 36, "half town must have 36 buildings");
        assert_eq!(all_buildings(&flat, seed).len(), 0, "flat control must have 0 buildings");

        // Every building sits on even voxels and its farthest corner is within 128 m (256 voxels).
        for b in &bs {
            assert_eq!(b.min_x.rem_euclid(2), 0, "even min_x for {b:?}");
            assert_eq!(b.min_z.rem_euclid(2), 0, "even min_z for {b:?}");
            for &(cx, cz) in &[
                (b.min_x, b.min_z),
                (b.max_x, b.min_z),
                (b.min_x, b.max_z),
                (b.max_x, b.max_z),
            ] {
                let dist_m = ((cx as f64 * 0.5).powi(2) + (cz as f64 * 0.5).powi(2)).sqrt();
                assert!(dist_m <= 128.0, "building corner ({cx},{cz}) is {dist_m:.1} m > 128 m");
            }
        }

        // No pair overlaps, and every pair keeps at least an 8 m (16-voxel) street gap.
        for (i, a) in bs.iter().enumerate() {
            for b in &bs[i + 1..] {
                let overlap_x = a.min_x < b.max_x && b.min_x < a.max_x;
                let overlap_z = a.min_z < b.max_z && b.min_z < a.max_z;
                assert!(!(overlap_x && overlap_z), "buildings overlap: {a:?} vs {b:?}");
                let dx = (a.min_x - b.max_x).max(b.min_x - a.max_x).max(0);
                let dz = (a.min_z - b.max_z).max(b.min_z - a.max_z).max(0);
                assert!(dx.max(dz) >= 16, "street gap < 8 m between {a:?} and {b:?}: dx={dx}, dz={dz}");
            }
        }

        // Core has 3-, 4- and 5-storey blocks; (0, 0) block_5 exists in both full and half.
        assert!(bs.iter().any(|b| b.kind == BuildingKind::Block3));
        assert!(bs.iter().any(|b| b.kind == BuildingKind::Block4));
        assert!(bs.iter().any(|b| b.kind == BuildingKind::Block5 && b.gx == 0 && b.gz == 0));
        assert!(all_buildings(&half, seed).iter().any(|b| b.kind == BuildingKind::Block5 && b.gx == 0 && b.gz == 0));

        // Main Avenue along x = -6..=6 (-3..+3 m), z = -220..=220 (-110..+110 m) is completely clear
        // and paved at y = -1.
        for z in -220..=220 {
            for x in -6..=6 {
                assert_eq!(world_block_at(&full, seed, VoxelPos::new(x, -1, z)), full.slab);
                for y in 0..8 {
                    assert_eq!(world_block_at(&full, seed, VoxelPos::new(x, y, z)), AIR, "street blocked at ({x},{y},{z})");
                }
            }
        }
    }

    #[test]
    fn every_ladder_in_the_town_backs_onto_a_solid_wall() {
        let shared = base_shared();
        let table = shared.table();
        let full = town_worldgen(TOWN_FULL);
        let seed = 1_618_033_988_749u64;
        let mut ladders_found = 0usize;

        for b in all_buildings(&full, seed) {
            for y in 0..=b.top {
                for z in b.min_z..b.max_z {
                    for x in b.min_x..b.max_x {
                        let v = VoxelPos::new(x, y, z);
                        let id = world_block_at(&full, seed, v);
                        if let Some(facing) = table.ladder(id) {
                            ladders_found += 1;
                            let (axis, pos) = facing.direction();
                            let step = if pos { 1 } else { -1 };
                            let behind = match axis {
                                0 => VoxelPos::new(x + step, y, z),
                                _ => VoxelPos::new(x, y, z + step),
                            };
                            let back_id = world_block_at(&full, seed, behind);
                            assert!(
                                table.solid(back_id),
                                "ladder at {v:?} facing {facing:?} in {b:?} has non-solid backing {back_id} at {behind:?}"
                            );
                        }
                    }
                }
            }
        }
        assert!(ladders_found > 500, "expected hundreds of ladder voxels across 72 buildings, found {ladders_found}");
    }

    #[test]
    fn town_is_deterministic_across_chunk_order_and_paths() {
        let shared = base_shared();
        let table = shared.table();
        let full = town_worldgen(TOWN_FULL);
        let seed = 42u64;

        // Sample chunks spanning core blocks, outer houses, streets, blend boundary and outside.
        let chunks = [
            ChunkPos::new(0, 0, 0),
            ChunkPos::new(1, 0, 1),
            ChunkPos::new(1, 1, 1),
            ChunkPos::new(1, 2, 1),
            ChunkPos::new(-1, -1, -1),
            ChunkPos::new(0, 0, -4),
            ChunkPos::new(-6, 0, -6),
            ChunkPos::new(18, 0, 0),
            ChunkPos::new(22, 0, 0),
            ChunkPos::new(-20, 0, 15),
        ];

        let mut gen_fwd = Generator::new();
        let mut gen_rev = Generator::new();
        let mut reader = PointReader::new(full, seed);
        let mut out_fwd = air();
        let mut out_rev = air();

        let mut fwd_results = Vec::new();
        for &pos in &chunks {
            gen_fwd.generate_chunk(&full, seed, pos, &mut out_fwd);
            fwd_results.push(out_fwd.clone());
        }
        for (i, &pos) in chunks.iter().enumerate().rev() {
            gen_rev.generate_chunk(&full, seed, pos, &mut out_rev);
            assert_eq!(out_rev, fwd_results[i], "chunk {pos:?} differed by query order");
            for y in 0..EDGE {
                for z in 0..EDGE {
                    for x in 0..EDGE {
                        let idx = local_index(x, y, z);
                        let v = pos.voxel(idx);
                        let from_chunk = out_rev[idx].block();
                        assert_eq!(from_chunk, world_block_at(&full, seed, v), "chunk vs block_at at {v:?}");
                        assert_eq!(from_chunk, reader.block(v), "chunk vs PointReader at {v:?}");
                    }
                }
            }
        }

        // Column tops agree with voxel-by-voxel `column_top` across town and blend zone.
        let mut scratch = air();
        for &(cx, cz) in &[(0, 0), (1, 1), (-3, 2), (18, 0), (22, 0)] {
            let tops = gen_fwd.column_tops(&full, seed, cx, cz, &table, &mut scratch);
            let (x0, z0) = (cx << SHIFT, cz << SHIFT);
            for z in 0..EDGE {
                for x in 0..EDGE {
                    let expected = column_top(&full, seed, x0 + x as i32, z0 + z as i32, |id| table.opaque(id));
                    assert_eq!(tops[x + EDGE * z], expected, "column_tops mismatch at ({}, {})", x0 + x as i32, z0 + z as i32);
                }
            }
        }
    }

    #[test]
    fn exterior_only_seals_building_rooms_and_keeps_outer_shell() {
        use crate::world::light::{LightVolume, NEIGHBOUR_COLUMNS, NEIGHBOURS, neighbour_column_offset, neighbour_offset};
        use crate::world::mesh::{Mesher, Slopes};

        let shared = base_shared();
        let table = shared.table();
        let full = town_worldgen(TOWN_FULL);
        let seed = 42u64;
        // Chunk (1, 0, 1) spans voxels 16..32 in x and z, 0..16 in y: cuts directly through
        // core block_5 at (8..32, 8..32), holding both exterior walls/windows and multi-storey rooms.
        let pos = ChunkPos::new(1, 0, 1);

        let mut generator = Generator::new();
        let mut scratch = air();
        let tops: Vec<_> = (0..NEIGHBOUR_COLUMNS)
            .map(|c| {
                let [dx, dz] = neighbour_column_offset(c);
                generator.column_tops(&full, seed, pos.x + dx, pos.z + dz, &table, &mut scratch)
            })
            .collect();
        let top_refs: [_; NEIGHBOUR_COLUMNS] = std::array::from_fn(|c| &tops[c]);

        let mut chunks_data = Vec::with_capacity(NEIGHBOURS);
        for n in 0..NEIGHBOURS {
            let [dx, dy, dz] = neighbour_offset(n);
            let mut blocks = air();
            generator.generate_chunk(&full, seed, ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz), &mut blocks);
            chunks_data.push(blocks);
        }

        let mesh_quads = |seal: bool, level: usize| -> Vec<crate::world::mesh::Quad> {
            let mut vol = LightVolume::new();
            vol.begin(pos, top_refs);
            for (n, blocks) in chunks_data.iter().enumerate() {
                vol.lay(n, blocks.iter().map(|v| v.block()), &table);
            }
            if seal {
                vol.seal_below_tops(full.slab, &table);
            }
            vol.flood(&table);
            let mut mesher = Mesher::new();
            let slopes = Slopes::default();
            let mut quads = Vec::new();
            if level == 0 {
                mesher.mesh(&vol, &slopes, &mut quads);
            } else {
                mesher.mesh_coarse(&vol, level, &mut quads);
            }
            quads
        };

        for level in 0..=2 {
            let full_q = mesh_quads(false, level);
            let ext_q = mesh_quads(true, level);
            assert!(!ext_q.is_empty(), "level {level} exterior-only should keep outer walls");
            assert!(
                ext_q.len() * 2 < full_q.len(),
                "level {level} exterior-only ({}) should drop over half of full-room quads ({})",
                ext_q.len(),
                full_q.len()
            );
            if level == 0 {
                assert!(ext_q.iter().all(|q| !q.is_ladder()), "interior ladders sealed in exterior-only");
                assert!(ext_q.iter().any(|q| q.block() == full.window), "exterior glass windows kept");
            }
        }
    }
}
