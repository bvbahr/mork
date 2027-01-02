//! Each place of `content/sets/places.ts`, held against the map it names.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::test_squares::TestSquares;
use super::*;
use crate::content::{ServerLocal, SharedContent};
use crate::world::coords::{AREA, ChunkPos, ColumnPos, EDGE};
use crate::world::light::{LightVolume, neighbour, sky};
use crate::world::map::{Square, square_of_voxel};
use crate::world::plants::ColumnPlants;

/// Air over the ground of a roofed place, in voxels: what a zombie and a player stand in.
const HEADROOM: i32 = 4;
/// How far about a roofed place the roof reaches too, in voxels, so that it is inside and not at a mouth.
const ROOF_ABOUT: i32 = 2;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    spawn: [i32; 2],
    ground: i32,
    sky: Sky,
    #[serde(default)]
    dark: bool,
    under: Under,
    level: Option<Level>,
    door: Option<Door>,
    wall: Option<Wall>,
    even: Option<Even>,
    #[serde(default)]
    tops: Vec<NamedColumn>,
    #[serde(default)]
    faces: Vec<Face>,
    full_chunks: Option<FullChunks>,
    lookout: Option<Lookout>,
    homes: Option<Homes>,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Sky {
    Open,
    Roofed,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Under {
    Road,
    Natural,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Level {
    metres: i32,
    within_voxels: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Door {
    wall: i32,
    lateral: i32,
    facing: Facing,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wall {
    voxel: [i32; 3],
    facing: Facing,
    block: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Even {
    from: [i32; 2],
    to: [i32; 2],
    within_voxels: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NamedColumn {
    at: [i32; 2],
    top: i32,
    block: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Face {
    from: [i32; 3],
    to: [i32; 3],
    facing: Facing,
    blocks: Vec<String>,
    open_voxels: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FullChunks {
    from: [i32; 2],
    wide: i32,
    deep: i32,
    at_least: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lookout {
    metres: i32,
    top: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Homes {
    at: Vec<[i32; 2]>,
    circle_metres: i32,
    no_building_metres: i32,
}

#[derive(Clone, Copy, Deserialize)]
enum Facing {
    #[serde(rename = "+x")]
    Px,
    #[serde(rename = "-x")]
    Nx,
    #[serde(rename = "+z")]
    Pz,
    #[serde(rename = "-z")]
    Nz,
}

impl Facing {
    fn out(self) -> (Dir, [i32; 2]) {
        match self {
            Self::Px => (Dir::Px, [1, 0]),
            Self::Nx => (Dir::Nx, [-1, 0]),
            Self::Pz => (Dir::Pz, [0, 1]),
            Self::Nz => (Dir::Nz, [0, -1]),
        }
    }
}

struct Held {
    shared: SharedContent,
    map: Map,
    seed: u64,
    squares: TestSquares,
}

impl Held {
    fn read<R>(&self, x: i32, z: i32, f: impl FnOnce(SquareView<'_>) -> R) -> R {
        let square = square_of_voxel(x, z);
        self.squares.make(square);
        self.squares.read(square, f)
    }

    fn block(&self, [x, y, z]: [i32; 3]) -> MorkBlockId {
        let worldgen = self.shared.worldgen();
        self.read(x, z, |built| map_block_at(&worldgen, &self.map, built, self.seed, VoxelPos::new(x, y, z)))
    }

    fn solid(&self, voxel: [i32; 3]) -> bool {
        self.shared.table().solid(self.block(voxel))
    }

    fn top(&self, x: i32, z: i32) -> i32 {
        let (worldgen, table) = (self.shared.worldgen(), self.shared.table());
        self.read(x, z, |built| {
            map_column_top(&worldgen, &self.map, built, self.seed, x, z, |block| table.solid(block))
        })
    }

    /// Whether a road's tread goes over the column, at whatever height.
    fn road(&self, x: i32, z: i32) -> bool {
        self.read(x, z, |built| built.list.tread(&self.map, i64::from(x), i64::from(z)).is_some())
    }

    /// Whether a road is laid on the column at the voxel at `y`: one that goes over or under it lays nothing there.
    fn road_at(&self, x: i32, y: i32, z: i32) -> bool {
        let surface = self.read(x, z, |built| {
            let road = built.list.tread(&self.map, i64::from(x), i64::from(z))?;
            let near = ((i64::from(y) + 1) * Q - road.height).abs() <= TREAD_SPREAD * Q;
            near.then(|| self.map.roads[road.kind].surface)
        });
        surface == Some(self.block([x, y, z]))
    }

    /// The most sky light in the open voxels of `HEADROOM` over `ground`, at `[x, z]` and `ROOF_ABOUT` about it, by
    /// the light the game lights a chunk with.
    fn sky_light(&self, [x, z]: [i32; 2], ground: i32) -> u8 {
        let edge = i32::try_from(EDGE).expect("a chunk's edge");
        let centre = VoxelPos::new(x, ground + 1, z).chunk();
        let (worldgen, table) = (self.shared.worldgen(), self.shared.table());
        let tops: Vec<[i32; AREA]> = (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| ColumnPos::new(centre.x + dx, centre.z + dz)))
            .map(|column| {
                std::array::from_fn(|index| {
                    let (x, z) = column.voxel_column(index);
                    self.read(x, z, |built| {
                        map_column_top(&worldgen, &self.map, built, self.seed, x, z, |block| table.opaque(block))
                    })
                })
            })
            .collect();
        let mut volume = LightVolume::new();
        volume.begin(centre, std::array::from_fn(|column| &tops[column]));
        for (dy, dz, dx) in (-1..=1).flat_map(|dy| (-1..=1).flat_map(move |dz| (-1..=1).map(move |dx| (dy, dz, dx)))) {
            let base = ChunkPos::new(centre.x + dx, centre.y + dy, centre.z + dz);
            let words = (0..edge * edge * edge).map(|at| {
                let [lx, lz, ly] = [at % edge, at / edge % edge, at / (edge * edge)];
                self.block([base.x * edge + lx, base.y * edge + ly, base.z * edge + lz])
            });
            volume.lay(neighbour(dx, dy, dz), words, &table);
        }
        volume.flood(&table);
        (1..=HEADROOM)
            .flat_map(|up| {
                (-ROOF_ABOUT..=ROOF_ABOUT).flat_map(move |dz| (-ROOF_ABOUT..=ROOF_ABOUT).map(move |dx| (dx, up, dz)))
            })
            .filter_map(|(dx, up, dz)| volume.index_of(VoxelPos::new(x + dx, ground + up, z + dz)))
            .filter(|&voxel| !volume.opaque(voxel))
            .map(|voxel| sky(volume.light(voxel)))
            .max()
            .unwrap_or(0)
    }

    fn building(&self, x: i32, z: i32) -> bool {
        self.read(x, z, |built| built.buildings.iter().any(|building| building.contains_column(x, z)))
    }

    /// What of `place`'s promises the map does not keep.
    fn broken(&self, place: &Place) -> Vec<String> {
        let mut broken = Vec::new();
        let [x, z] = place.spawn;
        let top = self.top(x, z);
        match place.sky {
            Sky::Open if top != place.ground => {
                broken.push(format!("open ground at {}, the top is {top}", place.ground));
            }
            Sky::Roofed => {
                let stands = self.solid([x, place.ground, z])
                    && (1..=HEADROOM).all(|up| !self.solid([x, place.ground + up, z]))
                    && (-ROOF_ABOUT..=ROOF_ABOUT).all(|dz| {
                        (-ROOF_ABOUT..=ROOF_ABOUT).all(|dx| self.top(x + dx, z + dz) > place.ground + HEADROOM)
                    });
                if !stands {
                    broken.push(format!("a floor at {} under a roof, the top is {top}", place.ground));
                }
            }
            Sky::Open => {}
        }
        match place.under {
            Under::Road if !self.road_at(x, place.ground, z) => broken.push(format!("no road at {}", place.ground)),
            Under::Natural if self.road(x, z) => broken.push("a road".to_owned()),
            Under::Road | Under::Natural => {}
        }
        if place.dark {
            let lit = self.sky_light(place.spawn, place.ground);
            if lit > 0 {
                broken.push(format!("dark, but sky light {lit} reaches it"));
            }
        }
        if self.building(x, z) {
            broken.push("a building at the spawn".to_owned());
        }
        if let Some(level) = &place.level {
            // Voxels are half a metre, so the square reaches as many voxels each way as it is metres wide.
            let half = level.metres;
            let (mut low, mut high, mut built, mut roads) = (i32::MAX, i32::MIN, 0, 0);
            for z in z - half..z + half {
                for x in x - half..x + half {
                    let top = self.top(x, z);
                    (low, high) = (low.min(top), high.max(top));
                    built += usize::from(self.building(x, z));
                    roads += usize::from(self.road(x, z));
                }
            }
            if high - low > level.within_voxels {
                broken.push(format!(
                    "level within {} over {} m, it spans {}",
                    level.within_voxels,
                    level.metres,
                    high - low
                ));
            }
            if built > 0 || (place.under == Under::Natural && roads > 0) {
                broken.push(format!("{built} columns of buildings and {roads} of road in its {} m", level.metres));
            }
        }
        if let Some(door) = &place.door {
            let (outward, _) = door.facing.out();
            let there = self.read(x, z, |built| {
                built.doors.iter().any(|at| at.wall == door.wall && at.lat_min == door.lateral && at.outward == outward)
            });
            if !there {
                broken.push(format!("no door at wall {}, lateral {}", door.wall, door.lateral));
            }
        }
        if let Some(wall) = &place.wall {
            let (_, [out_x, out_z]) = wall.facing.out();
            let [wx, wy, wz] = wall.voxel;
            let named = self.shared.blocks().id(&wall.block);
            if Some(self.block(wall.voxel)) != named || self.solid([wx + out_x, wy, wz + out_z]) {
                broken.push(format!("no open face of {} at {:?}", wall.block, wall.voxel));
            }
        }
        broken.extend(self.broken_about(place));
        broken
    }

    /// And of its promises about ground and walls away from its spawn.
    fn broken_about(&self, place: &Place) -> Vec<String> {
        let mut broken = Vec::new();
        broken.extend(place.even.iter().filter_map(|even| self.uneven(even)));
        for named in &place.tops {
            let [x, z] = named.at;
            let top = self.top(x, z);
            if top != named.top {
                broken.push(format!("the top of {:?} at {}, it is {top}", named.at, named.top));
            } else if let Some(block) = &named.block
                && self.shared.blocks().id(block) != Some(self.block([x, top, z]))
            {
                broken.push(format!("no {block} at {:?}", named.at));
            }
        }
        broken.extend(place.faces.iter().flat_map(|face| self.broken_face(face)));
        if let Some(full) = &place.full_chunks {
            let count = self.full_chunks(full);
            if count < full.at_least {
                broken.push(format!("{} chunks with ground in their top voxel, {count} have", full.at_least));
            }
        }
        if let Some(lookout) = &place.lookout {
            let highest = self.highest(place.spawn, lookout.metres);
            if highest > lookout.top {
                broken.push(format!("nothing over {} within {} m, {highest} is", lookout.top, lookout.metres));
            }
        }
        if let Some(homes) = &place.homes {
            broken.extend(homes.at.iter().flat_map(|&home| self.broken_home(place.spawn, home, homes)));
        }
        broken
    }

    fn plants(&self, low: [i32; 2], high: [i32; 2]) -> usize {
        let Some(rules) = self.shared.plants() else { return 0 };
        let edge = i32::try_from(EDGE).expect("a chunk's edge");
        let chunk = |at: i32| at.div_euclid(edge);
        (chunk(low[1])..=chunk(high[1]))
            .flat_map(|cz| (chunk(low[0])..=chunk(high[0])).map(move |cx| ColumnPos::new(cx, cz)))
            .flat_map(|column| {
                self.read(column.x * edge, column.z * edge, |built| {
                    ColumnPlants::of(&self.map, &rules, built, self.seed, column, 0).plants
                })
            })
            .flatten()
            .filter(|plant| {
                let at = plant.at.map(|at| at.div_euclid(Q));
                (0..2).all(|axis| (i64::from(low[axis])..=i64::from(high[axis])).contains(&at[axis]))
            })
            .count()
    }

    fn uneven(&self, even: &Even) -> Option<String> {
        let (mut low, mut high, mut built) = (i32::MAX, i32::MIN, 0);
        for z in even.from[1]..=even.to[1] {
            for x in even.from[0]..=even.to[0] {
                let top = self.top(x, z);
                (low, high) = (low.min(top), high.max(top));
                built += usize::from(self.building(x, z));
            }
        }
        let plants = self.plants(even.from, even.to);
        // A rectangle with its corners the wrong way round holds nothing and promises nothing.
        let holds = low <= high && high - low <= even.within_voxels && built == 0 && plants == 0;
        (!holds).then(|| {
            format!(
                "even within {} from {:?} to {:?}: it goes from {low} to {high}, with {built} columns of buildings and \
                 {plants} plants",
                even.within_voxels, even.from, even.to
            )
        })
    }

    fn broken_face(&self, face: &Face) -> Vec<String> {
        let (_, [out_x, out_z]) = face.facing.out();
        let named: Vec<Option<MorkBlockId>> = face.blocks.iter().map(|block| self.shared.blocks().id(block)).collect();
        let (mut others, mut shut, mut seen) = (0, 0, vec![false; named.len()]);
        for y in face.from[1]..=face.to[1] {
            for z in face.from[2]..=face.to[2] {
                for x in face.from[0]..=face.to[0] {
                    let block = Some(self.block([x, y, z]));
                    match named.iter().position(|&named| named == block) {
                        Some(at) => seen[at] = true,
                        None => others += 1,
                    }
                    let open = |ahead| !self.solid([x + ahead * out_x, y, z + ahead * out_z]);
                    shut += usize::from(!(1..=face.open_voxels).all(open));
                }
            }
        }
        let mut broken = Vec::new();
        if others > 0 || shut > 0 {
            broken.push(format!(
                "an open face from {:?} to {:?}: {others} voxels are of other blocks, {shut} have something before them",
                face.from, face.to
            ));
        }
        broken.extend(
            face.blocks
                .iter()
                .zip(seen)
                .filter(|&(_, seen)| !seen)
                .map(|(block, _)| format!("{block} in the face from {:?} to {:?}, there is none", face.from, face.to)),
        );
        broken
    }

    fn full_chunks(&self, full: &FullChunks) -> usize {
        let edge = i32::try_from(EDGE).expect("a chunk's edge");
        (0..full.deep)
            .flat_map(|cz| (0..full.wide).map(move |cx| [full.from[0] + cx * edge, full.from[1] + cz * edge]))
            .filter(|&[x, z]| {
                (0..edge * edge).any(|at| {
                    let (x, z) = (x + at % edge, z + at / edge);
                    self.top(x, z).rem_euclid(edge) == edge - 1 && !self.building(x, z)
                })
            })
            .count()
    }

    fn highest(&self, [x, z]: [i32; 2], metres: i32) -> i32 {
        // Voxels are half a metre.
        let half = 2 * metres;
        (z - half..=z + half)
            .flat_map(|z| (x - half..=x + half).map(move |x| (x, z)))
            .map(|(x, z)| self.top(x, z))
            .max()
            .expect("a square")
    }

    fn broken_home(&self, spawn: [i32; 2], home: [i32; 2], homes: &Homes) -> Vec<String> {
        let mut broken = Vec::new();
        // Voxels are half a metre.
        let reach = 2 * homes.circle_metres;
        let (mut steps, mut built) = (0, 0);
        for z in spawn[1].min(home[1]) - reach..=spawn[1].max(home[1]) + reach {
            for x in spawn[0].min(home[0]) - reach..=spawn[0].max(home[0]) + reach {
                let top = self.top(x, z);
                let step = (self.top(x + 1, z) - top).abs().max((self.top(x, z + 1) - top).abs());
                steps += usize::from(step > 1);
                built += usize::from(self.building(x, z));
            }
        }
        if steps > 0 || built > 0 {
            broken.push(format!("a way to {home:?}: {steps} steps are too high, {built} columns are of buildings"));
        }
        let far = 2 * homes.no_building_metres;
        // No square of the map is smaller than twice as far, so those of the four corners are all there are.
        let corners = [[-far, -far], [far, -far], [-far, far], [far, far]].map(|[x, z]| [home[0] + x, home[1] + z]);
        let squares: BTreeMap<Square, [i32; 2]> = corners.map(|at| (square_of_voxel(at[0], at[1]), at)).into();
        let near = squares
            .values()
            .map(|&[x, z]| {
                self.read(x, z, |built| {
                    let past = |building: &BuiltBuilding, axis: usize, at: i32| {
                        (building.bounds_min[axis] - at).max(at - building.bounds_max[axis]).max(0)
                    };
                    let near = |building: &&BuiltBuilding| {
                        past(building, 0, home[0]).pow(2) + past(building, 2, home[1]).pow(2) < far.pow(2)
                    };
                    built.buildings.iter().filter(near).count()
                })
            })
            .sum::<usize>();
        if near > 0 {
            broken.push(format!("no building within {} m of {home:?}, {near} are", homes.no_building_metres));
        }
        broken
    }
}

#[test]
fn every_place_keeps_what_it_promises() {
    let folder = mork_test_support::content::compiled("places");
    let shared = SharedContent::load(&folder).expect("the set loads");
    let seed = ServerLocal::load(&folder, &shared).expect("the set loads").server.world.terrain_seed;
    let map = shared.map().expect("a map");
    let text = std::fs::read_to_string(folder.join("places.json")).expect("the set holds the places");
    let places: BTreeMap<String, Place> = serde_json::from_str(&text).expect("places");
    assert!(!places.is_empty());
    let held = Held { squares: TestSquares::new(map.clone(), seed), shared, map, seed };
    let broken: Vec<String> = places
        .iter()
        .flat_map(|(name, place)| held.broken(place).into_iter().map(move |why| format!("place {name}: {why}")))
        .collect();
    assert!(broken.is_empty(), "{broken:#?}");
}
