//! Trees and loose rocks on the map (task/woods-and-rocks, a trial never merged): which cells of 4 m hold a
//! plant, where and of what kind, from the seed, the countries and one square's list, in whole numbers to the bit.
//! The generator to come has to give the same plants for the same seed.

use super::noise;
use super::{List, Map, NODE, Q, SQUARE};

/// A cell's side, in voxels.
pub const CELL: i64 = 8;
/// What a body keeps off a road's tread, a place's level ground and a lone building's walls, and the radii of the
/// two sizes of bodies, in voxels.
pub(super) const CLEAR_OF_BUILT: i64 = 8;
pub(super) const LARGE_RADIUS: i64 = 3;
const SMALL_RADIUS: i64 = 1;
/// Within this far of its mouths a tunnel counts as road, in voxels.
const MOUTH: i64 = 24;
/// The salts of the cell's two draws and of the wood's two noises.
const SPOT: u64 = 900;
const KIND: u64 = 901;
const WOOD: [u64; 2] = [902, 903];

/// What grows and lies in one country. `edge` is the wood's threshold of 255, `thick` and `lone` a tree's chance of
/// 256 inside and outside, `rock` a rock's on level ground and `steep` what steep ground adds, `dead` the share of
/// trees that are dead, `line` the height in voxels where trees begin to thin out, none standing 60 higher.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grow {
    pub edge: i64,
    pub thick: i64,
    pub lone: i64,
    pub rock: i64,
    pub steep: i64,
    pub dead: i64,
    pub line: i64,
}

/// What one country's plants are picked from by the cell's `kind` draw of 256: each kind with the draw it takes
/// all below.
pub type Weights = &'static [(i64, PlantKind)];

/// One country's lists: of live trees and of rocks, in small cells and in large, and its dead tree.
#[derive(Clone, Copy)]
pub struct Lists {
    pub trees: [Weights; 2],
    pub dead: PlantKind,
    pub rocks: [Weights; 2],
}

/// The countries' numbers and lists, both in the order of the countries' names. It stands for content.
#[derive(Clone, Copy)]
pub struct Woods {
    pub grow: [Grow; 5],
    pub lists: [Lists; 5],
    /// Round 3: independent `dead` bits, rocks/dead/treeline belong to the nearest country (only wood cover blends),
    /// and rocks ramp from 8° to 25° instead of 12° to 30°.
    pub mended: bool,
    /// Round 3: offset country lookup by a cell-local ±15 m draw to soften border transitions.
    pub jitter: bool,
}

mod content {
    use super::PlantKind::{self, *};
    use super::{Lists, Weights};

    const LEAF: [Weights; 2] = [&[(256, Leaf)], &[(256, Leaf)]];
    const PINES: [Weights; 2] = [&[(201, PineMid), (256, PineLow)], &[(256, PineTall)]];
    const ROCKS: [Weights; 2] = [&[(128, RockMid), (256, RockLow)], &[(128, Boulder), (256, RockHigh)]];
    /// Small rocks that stand over the grass tufts, and no great blocks: those are the crags' and mountains'.
    const STONES: [Weights; 2] = [&[(128, StoneLow), (256, StoneHigh)], &[(128, Boulder), (256, RockHigh)]];

    const fn lists(trees: [Weights; 2], dead: PlantKind, rocks: [Weights; 2]) -> Lists {
        Lists { trees, dead, rocks }
    }

    /// The first round's: one list of rocks for all, and pines but in farmland.
    pub const FIRST: [Lists; 5] = [
        lists(PINES, Dead, ROCKS),
        lists(LEAF, Dead, ROCKS),
        lists(PINES, Dead, ROCKS),
        lists(PINES, Dead, ROCKS),
        lists(PINES, Dead, ROCKS),
    ];

    pub const SECOND: [Lists; 5] = [
        // Crags: great blocks, and few pines, none tall.
        lists(
            [&[(128, PineLow), (256, PineMid)], &[(256, PineMid)]],
            Dead,
            [&[(128, StoneLow), (256, StoneHigh)], &[(150, Block), (256, Tor)]],
        ),
        lists(LEAF, Dead, STONES),
        lists(PINES, Dead, STONES),
        // Mountains: low, thin, crooked and dead trees, and rocks of every size.
        lists(
            [&[(150, Crook), (256, Spire)], &[(150, Crook), (256, Spire)]],
            Snag,
            [&[(85, RockLow), (170, StoneLow), (256, StoneHigh)], &[(128, Block), (256, RockHigh)]],
        ),
        lists(PINES, Dead, STONES),
    ];
    /// Round 3: independent `dead` bits, so each live tree list's weights are its actual live shares (matched to
    /// what stood in the second round >= 64 m inside each country).
    pub const THIRD: [Lists; 5] = [
        // Crags: great blocks, and few pines, none tall (live small ~35% low, ~65% mid).
        lists(
            [&[(90, PineLow), (256, PineMid)], &[(256, PineMid)]],
            Dead,
            [&[(128, StoneLow), (256, StoneHigh)], &[(150, Block), (256, Tor)]],
        ),
        lists(LEAF, Dead, STONES),
        // Gullies: live small ~37% mid, ~63% low; live large tall pine.
        lists([&[(95, PineMid), (256, PineLow)], &[(256, PineTall)]], Dead, STONES),
        // Mountains: live ~19% crooked pine, ~81% thin pine (both sizes), dead snag.
        lists(
            [&[(49, Crook), (256, Spire)], &[(49, Crook), (256, Spire)]],
            Snag,
            [&[(85, RockLow), (170, StoneLow), (256, StoneHigh)], &[(128, Block), (256, RockHigh)]],
        ),
        // Wooded hills: live small ~76% mid, ~24% low; live large tall pine.
        lists([&[(194, PineMid), (256, PineLow)], &[(256, PineTall)]], Dead, STONES),
    ];
}

/// The first round of the trial's.
pub const FIRST_WOODS: Woods = Woods {
    grow: [
        /* crags */ Grow { edge: 152, thick: 150, lone: 10, rock: 5, steep: 40, dead: 60, line: 2000 },
        /* farmland */ Grow { edge: 178, thick: 200, lone: 1, rock: 0, steep: 4, dead: 20, line: 2000 },
        /* gullies */ Grow { edge: 164, thick: 90, lone: 8, rock: 3, steep: 20, dead: 200, line: 2000 },
        /* mountains */ Grow { edge: 146, thick: 170, lone: 6, rock: 6, steep: 55, dead: 50, line: 170 },
        /* wooded_hills */ Grow { edge: 112, thick: 235, lone: 6, rock: 1, steep: 12, dead: 25, line: 2000 },
    ],
    lists: content::FIRST,
    mended: false,
    jitter: false,
};

/// The second round's.
pub const WOODS: Woods = Woods {
    grow: [
        /* crags */ Grow { edge: 188, thick: 110, lone: 2, rock: 150, steep: 80, dead: 50, line: 2000 },
        /* farmland */ Grow { edge: 178, thick: 200, lone: 1, rock: 0, steep: 4, dead: 20, line: 2000 },
        /* gullies */ Grow { edge: 164, thick: 90, lone: 8, rock: 3, steep: 20, dead: 200, line: 2000 },
        /* mountains */ Grow { edge: 146, thick: 130, lone: 10, rock: 34, steep: 90, dead: 160, line: 170 },
        /* wooded_hills */ Grow { edge: 112, thick: 235, lone: 6, rock: 1, steep: 12, dead: 25, line: 2000 },
    ],
    lists: content::SECOND,
    mended: false,
    jitter: false,
};

/// The third round's: rocks where it is steep, no border spill, ±15 m border jitter, independent `dead` bits
/// preserving round-2 shares, mountains rocks restored (~96/18), no lifted crowns.
pub const ROUND3_WOODS: Woods = Woods {
    grow: [
        /* crags */ Grow { edge: 188, thick: 110, lone: 2, rock: 24, steep: 232, dead: 62, line: 2000 },
        /* farmland */ Grow { edge: 178, thick: 200, lone: 1, rock: 0, steep: 4, dead: 22, line: 2000 },
        /* gullies */ Grow { edge: 164, thick: 90, lone: 8, rock: 3, steep: 20, dead: 166, line: 2000 },
        /* mountains */ Grow { edge: 146, thick: 130, lone: 10, rock: 26, steep: 72, dead: 126, line: 170 },
        /* wooded_hills */ Grow { edge: 112, thick: 235, lone: 6, rock: 1, steep: 12, dead: 31, line: 2000 },
    ],
    lists: content::THIRD,
    mended: true,
    jitter: true,
};

/// Round 3 without border jitter, for comparing hard vs softened country crossings.
pub const ROUND3_HARD: Woods = Woods { jitter: false, ..ROUND3_WOODS };

/// The trial's kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PlantKind {
    PineLow,
    PineMid,
    PineTall,
    Leaf,
    Dead,
    RockLow,
    RockMid,
    RockHigh,
    Boulder,
    Crook,
    Spire,
    Snag,
    StoneLow,
    StoneHigh,
    Block,
    Tor,
}

pub const PLANT_KINDS: usize = 16;

impl PlantKind {
    pub fn is_tree(self) -> bool {
        matches!(
            self,
            Self::PineLow
                | Self::PineMid
                | Self::PineTall
                | Self::Leaf
                | Self::Dead
                | Self::Crook
                | Self::Spire
                | Self::Snag
        )
    }
}

/// The kind a list gives for a draw of 256.
fn pick(list: Weights, draw: i64) -> PlantKind {
    list.iter().find(|(below, _)| draw < *below).unwrap_or(&list[list.len() - 1]).1
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plant {
    /// The middle's spot, in 256ths of a voxel of the world.
    pub at: [i64; 2],
    /// The height of the ground at the spot, on the facet it lies on, in 256ths of a voxel.
    pub height: i64,
    pub kind: PlantKind,
    pub large: bool,
    /// Bits for the turn and the few hundredths of size a model varies by; they change no body.
    pub look: u16,
}

#[derive(Clone, Copy)]
struct Drawn {
    at: [i64; 2],
    large: bool,
    /// Large before small, then the drawn number, then the cell's x, then its z.
    rank: (u64, i64, i64),
    want: i64,
    kind: i64,
    /// Independent 8-bit draw for whether a tree is dead (round 3).
    dead: i64,
    /// Symmetric local offset in whole voxels (-30..=+30, step 4 = -15..=+15 m) for country lookup (round 3).
    shift: [i64; 2],
    look: u16,
}

fn drawn(seed: u64, cell: [i64; 2]) -> Drawn {
    let h = noise::draw(seed, SPOT, cell);
    let k = noise::draw(seed, KIND, cell);
    let large = (k >> 40) % 8 == 0;
    let shift = |bits: u64| ((bits & 15) as i64 * 2 - 15) * 2;
    Drawn {
        at: [cell[0] * CELL * Q + (h & 2047) as i64, cell[1] * CELL * Q + (h >> 11 & 2047) as i64],
        large,
        rank: ((u64::from(large) << 40) | (h >> 24 & 0xff_ffff_ffff), cell[0], cell[1]),
        want: (k & 65535) as i64,
        kind: (k >> 16 & 255) as i64,
        dead: (k >> 24 & 255) as i64,
        shift: [shift(k >> 32), shift(k >> 36)],
        look: (k >> 48) as u16,
    }
}

/// The cell's draw, if no neighbour of higher rank has its spot too near.
fn stands_free(seed: u64, cell: [i64; 2]) -> Option<Drawn> {
    let me = drawn(seed, cell);
    for dz in -1..=1 {
        for dx in -1..=1 {
            if (dx, dz) == (0, 0) {
                continue;
            }
            let other = drawn(seed, [cell[0] + dx, cell[1] + dz]);
            let least = if me.large || other.large { 8 * Q } else { 4 * Q };
            let off = [other.at[0] - me.at[0], other.at[1] - me.at[1]];
            if other.rank > me.rank && off[0] * off[0] + off[1] * off[1] < least * least {
                return None;
            }
        }
    }
    Some(me)
}

/// The slow noise the woods are cut from, in 0..=65280, at a spot in voxels.
pub fn wood(seed: u64, x: i64, z: i64) -> i64 {
    (2 * noise::value(seed, WOOD[0], x, z, 8) + noise::value(seed, WOOD[1], x, z, 6)) / 3
}

/// The share left of 256 as `v` goes from `from` to `to`: all of it below, none above.
fn fade(v: i64, from: i64, to: i64) -> i64 {
    (to - v).clamp(0, to - from) * 256 / (to - from)
}

impl Map {
    /// A tree's chance of 256 before slope and height at a spot in voxels, and the numbers there, blended by the
    /// countries' shares.
    pub fn grows(&self, seed: u64, numbers: &[Grow; 5], x: i64, z: i64) -> (i64, Grow) {
        let (shares, whole, _) = self.shares(seed, x, z);
        let blend = |of: fn(&Grow) -> i64| {
            shares.iter().zip(numbers).map(|(&share, grow)| share * of(grow)).sum::<i64>() / whole
        };
        let g = Grow {
            edge: blend(|g| g.edge),
            thick: blend(|g| g.thick),
            lone: blend(|g| g.lone),
            rock: blend(|g| g.rock),
            steep: blend(|g| g.steep),
            dead: blend(|g| g.dead),
            line: blend(|g| g.line),
        };
        let ramp = ((wood(seed, x, z) - g.edge * Q) * 256 / (8 * Q)).clamp(0, 256);
        (g.lone + (g.thick - g.lone) * ramp / 256, g)
    }

    /// Round 3: wood cover (`edge`, `thick`, `lone`) blends by country shares at `(x, z)`; rocks, dead share,
    /// treeline and lists come from the nearest country at `(x, z)` plus optional local voxel `shift`.
    pub fn grows_mended(
        &self,
        seed: u64,
        numbers: &[Grow; 5],
        x: i64,
        z: i64,
        shift: Option<[i64; 2]>,
    ) -> (i64, Grow, usize) {
        let (shares, whole, nearest0) = self.shares(seed, x, z);
        let nearest = match shift {
            Some([sx, sz]) => self.nearest_country(seed, x + sx, z + sz),
            None => nearest0,
        };
        let blend = |of: fn(&Grow) -> i64| {
            shares.iter().zip(numbers).map(|(&share, grow)| share * of(grow)).sum::<i64>() / whole
        };
        let mut g = numbers[nearest];
        g.edge = blend(|g| g.edge);
        g.thick = blend(|g| g.thick);
        g.lone = blend(|g| g.lone);
        let ramp = ((wood(seed, x, z) - g.edge * Q) * 256 / (8 * Q)).clamp(0, 256);
        (g.lone + (g.thick - g.lone) * ramp / 256, g, nearest)
    }
}

/// The height and the steepness, in 256ths of a voxel and 1024ths, of the facet of the ground the spot `at` lies
/// on: a lattice cell is cut from its lowest corner to its highest.
pub fn facet(list: &List, map: &Map, seed: u64, at: [i64; 2]) -> (i64, i64) {
    let [nx, nz] = at.map(|at| at.div_euclid(NODE * Q) * NODE);
    let [f, g] = at.map(|at| at.rem_euclid(NODE * Q));
    let node = |dx: i64, dz: i64| list.foot(map, seed, nx + dx * NODE, nz + dz * NODE).ground;
    let (a, c) = (node(0, 0), node(1, 1));
    let (b, first, second) = if f >= g { (node(1, 0), f, g) } else { (node(0, 1), g, f) };
    let (u, v) = (b - a, c - b);
    (a + (u * first + v * second).div_euclid(NODE * Q), (u * u + v * v).isqrt())
}

/// How much higher than at the spot `at` the ground is at most within `reach` of it, both in 256ths of a voxel:
/// what a tree on a slope lifts its crown by. Points outside the list's square are taken at its edge.
pub fn rise(list: &List, map: &Map, seed: u64, at: [i64; 2], reach: i64) -> i64 {
    const WAYS: [[i64; 2]; 8] =
        [[256, 0], [181, 181], [0, 256], [-181, 181], [-256, 0], [-181, -181], [0, -256], [181, -181]];
    let low = list.square.map(|n| n * SQUARE * Q);
    let height = |spot: [i64; 2]| {
        facet(list, map, seed, [0, 1].map(|i| spot[i].clamp(low[i], low[i] + SQUARE * Q - 1))).0
    };
    let foot = height(at);
    let mut most = 0;
    for way in WAYS {
        for share in [1, 2] {
            most = most.max(height([0, 1].map(|i| at[i] + way[i] * reach * share / 512)) - foot);
        }
    }
    most
}

impl List {
    /// Whether a body at `at` (in 256ths of a voxel) of size `large` yields to a place, road or lone building.
    pub fn yields_spot(&self, map: &Map, at: [i64; 2], large: bool) -> bool {
        let keep = (CLEAR_OF_BUILT + if large { LARGE_RADIUS } else { SMALL_RADIUS }) * Q;
        let spot = [0, 1].map(|i| at[i] - self.square[i] * SQUARE * Q);
        let on_place = self.places[..self.place_count].iter().any(|place| {
            let [dx, dz] = [0, 1].map(|i| spot[i] - i64::from(place.at[i]));
            let off = i64::from(place.level_radius) * Q + keep;
            dx * dx + dz * dz < off * off
        });
        let on_road = self.roads[..self.road_count].iter().any(|road| {
            road.near(spot).is_some_and(|near| {
                near.away < map.roads[usize::from(road.kind)].half_width * Q + keep
                    && road.within(road.abreast(spot)) <= MOUTH * Q
            })
        });
        let by_walls = map.lone.as_ref().is_some_and(|kinds| {
            self.lone[..self.lone_count].iter().any(|lone| {
                let [w, d] = kinds.sides[usize::from(lone.kind)];
                let sides = if lone.turned { [d, w] } else { [w, d] };
                let [dx, dz] = [0, 1].map(|i| {
                    let low = i64::from(lone.at[i]) * Q;
                    (low - spot[i]).max(spot[i] - (low + sides[i] * Q)).max(0)
                });
                dx * dx + dz * dz < keep * keep
            })
        });
        on_place || on_road || by_walls
    }

    /// Whether the body of `drawn` yields to a place, a road or a lone building of the list.
    fn yields(&self, map: &Map, drawn: &Drawn) -> bool {
        self.yields_spot(map, drawn.at, drawn.large)
    }

    /// The plant of `cell`, a number along x and along z in the world's cells, which lies in the list's square.
    pub fn plant(&self, map: &Map, seed: u64, woods: &Woods, cell: [i64; 2]) -> Option<Plant> {
        self.plant_with_rocks(map, seed, woods, cell, None)
    }

    /// Same as `plant`, with an optional `(rock, steep)` override for border-spill controls using identical draws,
    /// terrain and tree competition.
    pub fn plant_with_rocks(
        &self,
        map: &Map,
        seed: u64,
        woods: &Woods,
        cell: [i64; 2],
        rock_override: Option<(i64, i64)>,
    ) -> Option<Plant> {
        let me = stands_free(seed, cell)?;
        let [x, z] = me.at.map(|at| at.div_euclid(Q));
        let (tree, mut g, nearest) = if woods.mended {
            let shift = if woods.jitter { Some(me.shift) } else { None };
            map.grows_mended(seed, &woods.grow, x, z, shift)
        } else {
            let (tree, g) = map.grows(seed, &woods.grow, x, z);
            (tree, g, map.country(seed, x, z).nearest)
        };
        if let Some((rock, steep)) = rock_override {
            g.rock = rock;
            g.steep = steep;
        }
        let (height, steep) = facet(self, map, seed, me.at);
        // In 1024ths, 8, 12, 25, 30, 40 and 50 degrees are 144, 218, 477, 591, 859 and 1220.
        let tree = tree * fade(steep, 477, 859) * fade(height, g.line * Q, (g.line + 60) * Q) / 256;
        let (rock_from, rock_to) = if woods.mended { (144, 477) } else { (218, 591) };
        let rocks = if steep >= 1220 { 0 } else { g.rock * 256 + g.steep * (256 - fade(steep, rock_from, rock_to)) };
        let rocks = rocks * (65536 - tree) / 65536;
        if me.want >= tree + rocks || self.yields(map, &me) {
            return None;
        }
        let lists = &woods.lists[nearest];
        let size = usize::from(me.large);
        let dead_draw = if woods.mended { me.dead } else { me.kind };
        let kind = if me.want >= tree {
            pick(lists.rocks[size], me.kind)
        } else if dead_draw < g.dead {
            lists.dead
        } else {
            pick(lists.trees[size], me.kind)
        };
        Some(Plant { at: me.at, height, kind, large: me.large, look: me.look })
    }

    /// Whether `cell` passes `stands_free` (used to count climate draws per column).
    pub fn cell_survives_free(seed: u64, cell: [i64; 2]) -> bool {
        stands_free(seed, cell).is_some()
    }

    /// The plants of the column of 16 voxels `column`, which lies in the list's square: one for each of its four
    /// cells.
    pub fn column_plants(&self, map: &Map, seed: u64, woods: &Woods, column: [i64; 2]) -> [Option<Plant>; 4] {
        [0, 1, 2, 3].map(|i| self.plant(map, seed, woods, [column[0] * 2 + i % 2, column[1] * 2 + i / 2]))
    }
}
