//! The trial in which the owner walks the map (task/map-walk, never merged): the look study's world with its ground
//! taken from the map's squares (`crate::world::map`), behind `MORK_LOOK_MAP` in the environment of the server and
//! the client alike. `client/look/play.sh map` is how it is played.
//!
//! The ground is the field at the nodes of the 2 m lattice and linear between them in the six tetrahedra of a cell,
//! since that is what the real generator will make, and a voxel is ground where the field at its middle is above 0.
//! Caves and overhangs are left out. What stands at places and alone is a stand-in from the world's own buildings.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, OnceLock, RwLock};

use crate::content::{BlocksContent, MapContent};
use crate::look_ground::field::{FIRST, NEXT};
use crate::world::block::{AIR, MorkBlockId};
use crate::world::coords::VoxelPos;
use crate::world::map::trial::OnRoad;
use crate::world::map::{Builder, Foot, List, Map, Q, SQUARE, Square};
use crate::world::worldgen::{Building, MorkWorldgen, mix};

/// A lattice cell's edge and the parts of it a voxel's middle is counted in, in voxels and in eighths.
const CELL: i32 = 4;
const EIGHTHS: i64 = 8;
/// A road's tread top lies within this of the road's height, in voxels: the field is a straight line across a
/// cell, and the road is not.
const TREAD_SPREAD: i64 = 3;
/// The widest half of a tread, in voxels.
const WIDEST: i64 = 7;
/// What a building keeps clear of a tread's edge, in voxels.
const CLEAR_OF_TREAD: i64 = 4;
/// The most the ground under a place's building rises and falls, in voxels, so that its door stays at the ground.
const BUILDING_RISE: i32 = 3;
const SALT: u64 = 0x6d61_7077_616c_6b00;

/// `None` where the trial is not asked for, else whether the wider spacing is.
pub fn asked() -> Option<bool> {
    #[allow(clippy::disallowed_methods, reason = "a trial on a branch that is never merged")]
    static ASKED: LazyLock<Option<bool>> =
        LazyLock::new(|| std::env::var_os("MORK_LOOK_MAP").map(|value| value == "wide"));
    *ASKED
}

static MAP: OnceLock<Map> = OnceLock::new();

/// The map the generator takes, once content that has one is loaded and the trial is asked for.
pub fn map() -> Option<&'static Map> {
    MAP.get()
}

/// Takes content's map for the generator, if the trial is asked for.
pub fn install(content: &MapContent, blocks: &BlocksContent) -> Result<(), String> {
    let Some(wide) = asked() else { return Ok(()) };
    let content = if wide { widened(content) } else { content.clone() };
    let map = content.resolve(blocks)?;
    let _ = MAP.set(map);
    Ok(())
}

/// The wider spacing DESIGN-map.md names: places spread farther, stretched more, and more of them.
pub fn widened(content: &MapContent) -> MapContent {
    let mut wide = content.clone();
    let spacing = wide.spacing.as_mut().expect("the map has places");
    (spacing.more, spacing.stretch) = (1200, 16);
    let mut set = |country: &str, place: &str, odds: u32| {
        let name = |name: &str| format!("mork.deadvox.site-generation:{name}");
        let country = wide.countries.get_mut(&name(country)).expect("content has the country");
        *country.sizes.get_mut(&name(place)).expect("content has the size") = odds;
    };
    set("wooded_hills", "farm", 193);
    set("wooded_hills", "village", 47);
    set("gullies", "farm", 92);
    set("gullies", "village", 8);
    set("crags", "farm", 111);
    set("crags", "village", 9);
    set("mountains", "farm", 40);
    wide
}

/// What stands on the ground: a building at a place, or a plain shed where the list has a lone one.
#[derive(Clone, Copy, Debug)]
pub struct House {
    pub min: [i32; 2],
    pub size: [i32; 2],
    /// The floor's voxel: the top voxel of the ground before the door.
    pub base: i32,
    /// Storeys; 0 is a shed with no floor above its ground floor and no shaft.
    pub storeys: i32,
    /// The side a shed's door is on, as the list counts them; a house's faces lower z.
    pub door: u8,
    pub hash: u64,
}

impl House {
    fn holds(&self, x: i32, z: i32) -> bool {
        (self.min[0]..self.min[0] + self.size[0]).contains(&x) && (self.min[1]..self.min[1] + self.size[1]).contains(&z)
    }
}

/// A square's list and what the trial stands in it.
pub struct Built {
    pub list: List,
    pub houses: Vec<House>,
}

type Key = (u64, Square);

fn squares() -> &'static RwLock<HashMap<Key, Arc<Built>>> {
    static SQUARES: LazyLock<RwLock<HashMap<Key, Arc<Built>>>> = LazyLock::new(RwLock::default);
    &SQUARES
}

thread_local! {
    static LAST: RefCell<Option<(Key, Arc<Built>)>> = const { RefCell::new(None) };
    /// The feet of nodes already asked, by seed and node.
    static FEET: RefCell<HashMap<(u64, i32, i32), Foot>> = RefCell::new(HashMap::new());
}

/// The most feet a thread keeps.
const FEET_KEPT: usize = 1 << 17;

/// The square `square` of the world of `seed`, built now if it was not yet.
pub fn square(seed: u64, square: Square) -> Arc<Built> {
    let key = (seed, square);
    if let Some(built) = LAST.with_borrow(|last| last.as_ref().filter(|(of, _)| *of == key).map(|(_, b)| b.clone())) {
        return built;
    }
    let found = squares().read().expect("no builder panicked").get(&key).cloned();
    let built = found.unwrap_or_else(|| {
        let map = map().expect("the map is installed");
        let mut list = Box::new(List::new());
        // Both are large for a worker's stack.
        let mut builder = Box::new(Builder::new());
        builder.build(map, seed, square, &mut list);
        let houses = houses(map, seed, &list, square);
        let built = Arc::new(Built { list: *list, houses });
        squares().write().expect("no builder panicked").entry(key).or_insert(built).clone()
    });
    LAST.with_borrow_mut(|last| *last = Some((key, built.clone())));
    built
}

fn square_of(x: i32, z: i32) -> Square {
    [x, z].map(|n| i64::from(n).div_euclid(SQUARE))
}

/// What a column of nodes has, kept: `built` is a square the node lies in or on the border of.
fn foot(seed: u64, built: &Built, x: i32, z: i32) -> Foot {
    let key = (seed, x, z);
    if let Some(foot) = FEET.with_borrow(|feet| feet.get(&key).copied()) {
        return foot;
    }
    let map = map().expect("the map is installed");
    let foot = built.list.foot(map, seed, x.into(), z.into());
    FEET.with_borrow_mut(|feet| {
        if feet.len() >= FEET_KEPT {
            feet.clear();
        }
        feet.insert(key, foot);
    });
    foot
}

/// The field at the middle of `v`, in 256ths of a voxel times 8: above 0 in the ground. `built` is `v`'s square.
fn field(seed: u64, built: &Built, v: VoxelPos) -> i64 {
    let at = [v.x, v.y, v.z];
    let cell = at.map(|c| c.div_euclid(CELL));
    let within = at.map(|c| i64::from(2 * c.rem_euclid(CELL) + 1));
    let t = tetra(within);
    let (first, next) = (FIRST[t], NEXT[t]);
    let (a, b, c) = (within[first], within[next], within[3 - first - next]);
    let mut node = cell;
    let mut value = 0;
    for (step, weight) in [EIGHTHS - a, a - b, b - c, c].into_iter().enumerate() {
        match step {
            0 => {}
            1 => node[first] += 1,
            2 => node[next] += 1,
            _ => node = cell.map(|c| c + 1),
        }
        if weight != 0 {
            let [x, y, z] = node.map(|n| n * CELL);
            value += weight * foot(seed, built, x, z).depth(y.into());
        }
    }
    value
}

/// Which of a cell's six tetrahedra a place in it lies in, as `crate::look_ground::field::tetra` splits it.
fn tetra(f: [i64; 3]) -> usize {
    if f[0] >= f[1] {
        if f[1] >= f[2] {
            0
        } else if f[0] >= f[2] {
            1
        } else {
            2
        }
    } else if f[0] >= f[2] {
        3
    } else if f[1] >= f[2] {
        4
    } else {
        5
    }
}

/// Whether the ground fills the voxel `v`, buildings aside.
pub fn solid(seed: u64, v: VoxelPos) -> bool {
    field(seed, &square(seed, square_of(v.x, v.z)), v) > 0
}

/// The height of the natural ground over the column, in voxels, straight between the corners of its cell; over a
/// tunnel it is the land's.
fn ground(seed: u64, built: &Built, x: i32, z: i32) -> i64 {
    let low = [x, z].map(|c| c.div_euclid(CELL) * CELL);
    let f = [x, z].map(|c| i64::from(2 * c.rem_euclid(CELL) + 1));
    let at = |dx: i32, dz: i32| foot(seed, built, low[0] + dx * CELL, low[1] + dz * CELL).ground;
    let near = at(0, 0) * (EIGHTHS - f[0]) + at(1, 0) * f[0];
    let far = at(0, 1) * (EIGHTHS - f[0]) + at(1, 1) * f[0];
    (near * (EIGHTHS - f[1]) + far * f[1]).div_euclid(EIGHTHS * EIGHTHS * Q)
}

/// A y no ground of the column reaches over.
fn over(seed: u64, built: &Built, x: i32, z: i32) -> i32 {
    let low = [x, z].map(|c| c.div_euclid(CELL) * CELL);
    let most = [(0, 0), (1, 0), (0, 1), (1, 1)]
        .iter()
        .map(|&(dx, dz)| foot(seed, built, low[0] + dx * CELL, low[1] + dz * CELL).ground)
        .max()
        .unwrap_or(0);
    i32::try_from(most.div_euclid(Q)).expect("the ground is in the world") + 1
}

/// The top voxel of the ground of a column.
fn top(seed: u64, built: &Built, x: i32, z: i32) -> i32 {
    let mut y = over(seed, built, x, z);
    while field(seed, built, VoxelPos::new(x, y, z)) <= 0 && y > crate::world::coords::MIN_Y {
        y -= 1;
    }
    y
}

/// `surface_height` for the map's world.
pub fn surface(seed: u64, x: i32, z: i32) -> i32 {
    top(seed, &square(seed, square_of(x, z)), x, z)
}

/// The road whose tread the column lies on, if one does.
pub fn tread(seed: u64, x: i32, z: i32) -> Option<OnRoad> {
    let map = map()?;
    square(seed, square_of(x, z))
        .list
        .nearest_road(x.into(), z.into(), WIDEST)
        .filter(|near| near.away <= map.roads[near.kind].half_width * Q)
}

/// The ground's block at `v`, buildings aside.
pub fn block(worldgen: &MorkWorldgen, seed: u64, v: VoxelPos) -> MorkBlockId {
    let built = square(seed, square_of(v.x, v.z));
    if field(seed, &built, v) <= 0 {
        return AIR;
    }
    let open = field(seed, &built, VoxelPos::new(v.x, v.y + 1, v.z)) <= 0;
    if open
        && let Some(road) = tread(seed, v.x, v.z)
        && ((i64::from(v.y) + 1) * Q - road.height).abs() <= TREAD_SPREAD * Q
    {
        return map().expect("the map is installed").roads[road.kind].surface;
    }
    let depth = ground(seed, &built, v.x, v.z) - i64::from(v.y);
    if open && depth <= 2 {
        worldgen.surface
    } else if (0..=i64::from(worldgen.shape.subsoil_depth)).contains(&depth) {
        worldgen.subsoil
    } else {
        worldgen.rock
    }
}

/// The building that holds the column, if one does.
pub fn building_at(worldgen: &MorkWorldgen, seed: u64, x: i32, z: i32) -> Option<Building> {
    let built = square(seed, square_of(x, z));
    built.houses.iter().find(|house| house.holds(x, z)).map(|house| Building::stand_in(worldgen, house))
}

/// What a place of a level radius is taken for, by the radii content gives.
fn houses(map: &Map, seed: u64, list: &List, of: Square) -> Vec<House> {
    let built = Built { list: *list, houses: Vec::new() };
    let mut houses = Vec::new();
    let places = map.places.as_ref().expect("the map has places");
    if let Some(place) = list.own_place() {
        let [farm, town, village] = [0, 1, 2].map(|kind| places.kinds[kind].level_radius);
        let centre = place.at.map(|c| i32::try_from(c).expect("a place is in the world"));
        let radius = i32::try_from(place.level_radius).expect("a radius is small");
        let draw = |k: i32, salt: u64| mix(seed, SALT + salt, of[0] as i32, k, of[1] as i32);
        let set = Plots { seed, built: &built, centre, radius };
        if place.level_radius == town {
            set.fill(&mut houses, 36, usize::MAX, |k, out| {
                let h = draw(k, 1);
                let tall = if out < radius / 3 { 4 } else { 2 };
                let size = [14 + (h % 12) as i32, 14 + (h >> 8 & 0xff) as i32 % 12];
                (size, tall + (h >> 16) as i32 % 4, h)
            });
        } else if place.level_radius == village {
            set.fill(&mut houses, 36, 11, |k, _| {
                let h = draw(k, 2);
                let size = [12 + (h % 7) as i32, 12 + (h >> 8 & 0xff) as i32 % 5];
                (size, 1 + (h >> 16) as i32 % 2, h)
            });
        } else if place.level_radius == farm {
            set.fill(&mut houses, 24, 2, |k, _| (if k == 0 { [18, 16] } else { [10, 14] }, 0, draw(k, 3)));
            if let Some(house) = houses.first_mut() {
                house.storeys = 2;
            }
        }
    }
    for (k, lone) in list.lone_buildings(map).iter().enumerate() {
        let narrow = |n: i64| i32::try_from(n).expect("a building is in the world");
        let before = lone.before.map(narrow);
        houses.push(House {
            min: lone.at.map(narrow),
            size: lone.sides.map(narrow),
            base: top(seed, &built, before[0], before[1]),
            storeys: 0,
            door: lone.door,
            hash: mix(seed, SALT + 4, of[0] as i32, k as i32, of[1] as i32),
        });
    }
    houses
}

/// The plots of a place: a grid over its level ground, the nearest to its middle first.
struct Plots<'a> {
    seed: u64,
    built: &'a Built,
    centre: [i32; 2],
    radius: i32,
}

impl Plots<'_> {
    /// Stands up to `most` buildings, one a plot of `step` voxels, `what` giving the next one's sides, storeys
    /// and draw by how many stand and how far out the plot is.
    fn fill(
        &self,
        houses: &mut Vec<House>,
        step: i32,
        most: usize,
        what: impl Fn(i32, i32) -> ([i32; 2], i32, u64),
    ) {
        let reach = self.radius / step + 1;
        let mut plots: Vec<[i32; 2]> =
            (-reach..=reach).flat_map(|z| (-reach..=reach).map(move |x| [x, z])).collect();
        plots.sort_by_key(|&[x, z]| (x * x + z * z, x, z));
        for [px, pz] in plots {
            if houses.len() >= most {
                return;
            }
            let (size, storeys, hash) = what(i32::try_from(houses.len()).expect("few"), (px.abs() + pz.abs()) * step);
            // Where the drawn spot does not do, the plot's others are tried.
            for nudge in 0..5 {
                let [jx, jz] = [(hash >> (20 + 4 * nudge)) as i32 & 7, (hash >> (24 + 4 * nudge)) as i32 & 7];
                let min = [
                    self.centre[0] + px * step - size[0] / 2 + jx - 4 + [0, 8, -8, 0, 0][nudge],
                    self.centre[1] + pz * step - size[1] / 2 + jz - 4 + [0, 0, 0, 8, -8][nudge],
                ];
                if let Some(base) = self.room(houses, min, size) {
                    houses.push(House { min, size, base, storeys, door: 0, hash });
                    break;
                }
            }
        }
    }

    /// The floor of a building at `min` with sides `size`, if it has room there: on the level ground, off every
    /// tread, clear of the others, and on ground that rises little, the door's ground its floor.
    fn room(&self, houses: &[House], [x0, z0]: [i32; 2], [w, d]: [i32; 2]) -> Option<i32> {
        let map = map().expect("the map is installed");
        let [cx, cz] = self.centre;
        let far = |x: i32, z: i32| (x - cx) * (x - cx) + (z - cz) * (z - cz) > self.radius * self.radius;
        if far(x0, z0) || far(x0 + w, z0) || far(x0, z0 + d) || far(x0 + w, z0 + d) {
            return None;
        }
        let meets = |h: &House| {
            x0 < h.min[0] + h.size[0] + 4 && h.min[0] < x0 + w + 4 && z0 < h.min[1] + h.size[1] + 4 && h.min[1] < z0 + d + 4
        };
        if houses.iter().any(meets) {
            return None;
        }
        // Every column of the footprint and of the step before the door.
        let on_road = |x: i32, z: i32| {
            self.built
                .list
                .nearest_road(x.into(), z.into(), WIDEST + CLEAR_OF_TREAD)
                .is_some_and(|near| near.away < (map.roads[near.kind].half_width + CLEAR_OF_TREAD) * Q)
        };
        let spread = |from: i32, len: i32| (0..len).step_by(3).chain([len - 1]).map(move |i| from + i);
        if spread(x0, w).any(|x| spread(z0 - 3, d + 3).any(|z| on_road(x, z))) {
            return None;
        }
        let base = top(self.seed, self.built, x0 + w / 2, z0 - 2);
        let level = spread(x0, w)
            .step_by(2)
            .flat_map(|x| spread(z0 - 2, d + 2).step_by(2).map(move |z| (x, z)))
            .all(|(x, z)| (top(self.seed, self.built, x, z) - base).abs() <= BUILDING_RISE);
        level.then_some(base)
    }
}
