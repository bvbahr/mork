//! The look study's trial of its ground (U-KZHVP37SBDUUYH37): facets as the world's own shape, a field whose
//! samples are the blocks. A stage on a branch that is never merged, behind `MORK_LOOK_FIELD` in the environment of
//! the server and the client alike. `field` is the ground's depth, `rules` what a dig and a placed block mark,
//! `scenes` the list of them that both sides read, `shape` the polygons the client draws and `paint` their coats and
//! their light.
#![allow(clippy::pedantic, reason = "a study's stage, never merged")]
#![allow(clippy::disallowed_methods, clippy::disallowed_types, reason = "a study's stage, never merged")]

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::world::VoxelPos;
use crate::world::block::{AIR, MorkBlockId};
use crate::world::worldgen::{MorkShape, MorkWorldgen, building_at};

pub mod drawn;
pub mod field;
pub mod paint;
pub mod ramps;
pub mod rules;
pub mod scenes;
pub mod shape;

use field::Field;
use rules::{Act, Mark, Stuff};

/// The local set's terrain seed, which the stage is laid out on.
pub const SEED: u64 = 1_618_033_988_749;

/// A voxel's or a node's place.
pub type Place = [i32; 3];

pub(crate) fn add(a: Place, b: Place) -> Place {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The six neighbours in the order a sliver looks for its owner: below, at -x, +x, -z, +z, above.
pub const SIDES: [Place; 6] = [[0, -1, 0], [-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1], [0, 1, 0]];

/// The field and what was dug and built in it.
pub struct World {
    pub field: Field,
    /// What each act marked, over the generator's buildings.
    pub marks: HashMap<Place, Mark>,
    /// What the rules refused, by the act.
    pub refused: Vec<String>,
}

/// What the stage's buildings are made of, in place of content's blocks: the shape finds them by these.
pub const STAGE: MorkWorldgen = MorkWorldgen {
    surface: 1,
    subsoil: 2,
    rock: 3,
    slab: 4,
    ladder: 5,
    window: 6,
    lamp: 7,
    walls: [8, 9, 0, 0],
    wall_kinds: 2,
    look_walls: [0; crate::world::worldgen::MORK_LOOK_WALL_KINDS],
    shape: MorkShape {
        overhang: 32,
        cave_skin: 8,
        subsoil_depth: 3,
        plot_margin: 8,
        storey: 8,
        foundation: 6,
        door_height: 4,
        roof_wall_rise: 2,
    },
};

impl World {
    pub fn new(field: Field, acts: &[Act]) -> Self {
        let mut world = Self { field, marks: HashMap::new(), refused: Vec::new() };
        for act in acts {
            if let Err(why) = world.apply(act) {
                world.refused.push(format!("{act:?}: {why}"));
            }
        }
        world
    }

    /// What the voxel was marked: by an act, or by the building the generator put there.
    pub fn mark(&self, v: Place) -> Option<Mark> {
        self.marks.get(&v).copied().or_else(|| {
            let block = building_at(&STAGE, SEED, v[0], v[2])?.block(&STAGE, SEED, VoxelPos::new(v[0], v[1], v[2]))?;
            Some(match block {
                b if b == AIR || b == STAGE.ladder => Mark::Nothing,
                b if b == STAGE.slab => Mark::Whole(Stuff::Slab),
                b if b == STAGE.window => Mark::Whole(Stuff::Window),
                b if b == STAGE.lamp => Mark::Whole(Stuff::Lamp),
                b if b == STAGE.walls[0] => Mark::Whole(Stuff::Wall(0)),
                _ => Mark::Whole(Stuff::Wall(1)),
            })
        })
    }

    /// Whether a block holds the voxel: marked whole, or unmarked with ground at its middle.
    pub fn solid(&self, v: Place) -> bool {
        match self.mark(v) {
            Some(Mark::Whole(_)) => true,
            Some(Mark::Nothing) => false,
            None => self.field.filled(v),
        }
    }

    /// Whether the drawn shape fills the point.
    pub fn solid_at(&self, p: [f64; 3]) -> bool {
        match self.mark(p.map(|c| c.floor() as i32)) {
            Some(Mark::Whole(_)) => true,
            Some(Mark::Nothing) => false,
            None => self.field.at(p) > 0.0,
        }
    }

    /// The height of the drawn shape's top at the column, at or below `from`, all in voxels.
    pub fn floor(&self, x: f64, z: f64, from: f64) -> f64 {
        const STEP: f64 = 1.0 / 16.0;
        let mut y = from;
        while !self.solid_at([x, y - STEP, z]) {
            y -= STEP;
            if from - y > 400.0 {
                return y;
            }
        }
        let (mut low, mut high) = (y - STEP, y);
        for _ in 0..20 {
            let mid = (low + high) / 2.0;
            if self.solid_at([x, mid, z]) { low = mid } else { high = mid }
        }
        high
    }

    /// The generated block, of the ids that `worldgen` gives the roles.
    pub fn block(&self, worldgen: &MorkWorldgen, v: VoxelPos) -> MorkBlockId {
        let place = [v.x, v.y, v.z];
        match self.marks.get(&place) {
            Some(Mark::Nothing) => return AIR,
            Some(Mark::Whole(Stuff::Ground)) => return self.ground(worldgen, place),
            Some(Mark::Whole(Stuff::Slab)) => return worldgen.slab,
            Some(Mark::Whole(Stuff::Window)) => return worldgen.window,
            Some(Mark::Whole(Stuff::Lamp)) => return worldgen.lamp,
            Some(Mark::Whole(Stuff::Wall(k))) => return worldgen.walls[*k as usize],
            None => {}
        }
        if let Some(block) = building_at(worldgen, SEED, v.x, v.z).and_then(|b| b.block(worldgen, SEED, v)) {
            return block;
        }
        if self.field.filled(place) { self.ground(worldgen, place) } else { AIR }
    }

    /// The natural block of a voxel whose middle the field fills.
    fn ground(&self, worldgen: &MorkWorldgen, v: Place) -> MorkBlockId {
        match self.field.coat(v) {
            0 => worldgen.surface,
            1 => worldgen.subsoil,
            _ => worldgen.rock,
        }
    }

    /// The highest y that anything stands at in the column.
    pub fn bound(&self, x: i32, z: i32) -> i32 {
        let ground = self.field.surface(x, z) + 12;
        building_at(&STAGE, SEED, x, z).map_or(ground, |b| b.top.max(ground))
    }
}

/// What `MORK_LOOK_FIELD` in the environment asks for: `plain` for the untouched ground, anything else for the scenes.
fn asked() -> Option<&'static str> {
    static ASKED: LazyLock<Option<String>> = LazyLock::new(|| std::env::var("MORK_LOOK_FIELD").ok());
    ASKED.as_deref()
}

pub fn on() -> bool {
    asked().is_some()
}

/// The stage's untouched field, which the generator's buildings are set down on.
pub fn land() -> &'static Field {
    static LAND: LazyLock<Field> = LazyLock::new(|| Field::new(SEED));
    &LAND
}

/// The stage the generator reads.
pub fn stage() -> &'static World {
    static WORLD: LazyLock<World> = LazyLock::new(|| {
        let acts = if asked() == Some("plain") { Vec::new() } else { scenes::acts(land()) };
        World::new(Field::new(SEED), &acts)
    });
    &WORLD
}
