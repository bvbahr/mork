//! Each place of `content/sets/places.ts`, held against the map it names.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::test_squares::TestSquares;
use super::*;
use crate::content::{ServerLocal, SharedContent};
use crate::world::coords::{AREA, ChunkPos, ColumnPos, EDGE};
use crate::world::light::{LightVolume, neighbour, sky};
use crate::world::map::square_of_voxel;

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
