use serde::Deserialize;

use crate::content::{Identified, Structural};
use crate::identity::IdentityHasher;
use crate::world::worldgen::{MorkShape, MorkSteppedGround};

mod map;
mod plants;
mod resolve;
mod validate;

pub use map::*;
pub use plants::*;

/// `worldgen.json`: which block fills each of worldgen's roles, the numbers its shapes are
/// sized by (D-4E4CXEBLW34HYYGO), and the map. Peer-shared and wholly structural: a client generates
/// the chunks nobody has edited, so its terrain must be the server's.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WorldgenContent {
    pub roles: RolesContent,
    pub shape: MorkShape,
    /// A bench's ground (`MorkSteppedGround`); none when left out.
    #[serde(default)]
    pub stepped: MorkSteppedGround,
    /// Whether this set uses map-driven faceted ground (requires `map`); off by default.
    #[serde(default)]
    pub faceted: bool,
    /// The steepest natural ground that is walked up, on faceted ground: the squared tangent of its slope in 65536ths,
    /// which content works out from degrees (`walkSlope`, content/lib/slope.ts). One for the world and every kind of
    /// body. A faceted set must name it; a set without faceted ground may leave it out, and nothing asks it there.
    #[serde(default)]
    pub walk_slope_sq: Option<u32>,
    pub map: Option<MapContent>,
    /// Trees and rocks placed on faceted map ground; optional and inactive unless `faceted` is set.
    #[serde(default)]
    pub plants: Option<PlantsContent>,
}

/// Each role names a block by its key; one block may fill several.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RolesContent {
    pub surface: String,
    pub subsoil: String,
    pub rock: String,
    pub slab: String,
    /// The key of a ladder entry, which has no id of its own: worldgen places its +z facing.
    pub ladder: String,
    pub window: String,
    pub lamp: String,
    pub walls: Vec<String>,
}

impl RolesContent {
    /// The roles that name one block each, by the role's name.
    fn single(&self) -> [(&'static str, &str); 6] {
        let Self { surface, subsoil, rock, slab, ladder: _, window, lamp, walls: _ } = self;
        [("surface", surface), ("subsoil", subsoil), ("rock", rock), ("slab", slab), ("window", window), ("lamp", lamp)]
    }
}

impl Structural for WorldgenContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { roles, shape, stepped, faceted, walk_slope_sq, map, plants } = self;
        let MorkSteppedGround { x, z, reach, floor, tile, flat_x, flat_z, flat_reach } = *stepped;
        for number in [x, z, reach, floor, tile, flat_x, flat_z, flat_reach] {
            into.u32(number.cast_unsigned());
        }
        into.u32(u32::from(*faceted));
        // Only a faceted world's ground is walked by it; a set without one is the same set with or without the value.
        if *faceted {
            into.u32(walk_slope_sq.unwrap_or(0));
        }
        into.u32(u32::from(map.is_some()));
        if let Some(map) = map {
            map.feed(into);
        }
        roles.single().iter().for_each(|(_, name)| into.text(name));
        into.text(&roles.ladder);
        into.texts(roles.walls.iter().map(String::as_str));
        let MorkShape {
            overhang,
            cave_skin,
            subsoil_depth,
            plot_margin,
            storey,
            foundation,
            door_height,
            roof_wall_rise,
        } = *shape;
        for number in [overhang, cave_skin, subsoil_depth, plot_margin, storey, foundation, door_height, roof_wall_rise]
        {
            into.u32(number.cast_unsigned());
        }
        if *faceted {
            into.u32(u32::from(plants.is_some()));
            if let Some(plants) = plants {
                plants.feed_structural(into);
            }
        }
    }
}

impl Identified for WorldgenContent {
    fn feed_tunable(&self, into: &mut IdentityHasher) {
        if self.faceted
            && let Some(plants) = &self.plants
        {
            plants.feed_tunable(into);
        }
    }
}

#[cfg(test)]
pub(in crate::content) mod tests;
