use serde::Deserialize;

use crate::content::{Identified, Structural};
use crate::identity::IdentityHasher;
use crate::world::worldgen::MorkShape;

mod map;
mod resolve;
mod validate;

pub use map::*;

/// `worldgen.json`: which block fills each of worldgen's roles, the numbers its shapes are
/// sized by (D-4E4CXEBLW34HYYGO), and the map. Peer-shared and wholly structural: a client generates
/// the chunks nobody has edited, so its terrain must be the server's.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WorldgenContent {
    pub roles: RolesContent,
    pub shape: MorkShape,
    pub map: Option<MapContent>,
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
        let Self { roles, shape, map } = self;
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
    }
}

impl Identified for WorldgenContent {
    fn feed_tunable(&self, _: &mut IdentityHasher) {}
}

#[cfg(test)]
mod tests;
