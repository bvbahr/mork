//! The one load of the content peers share (D-2SMYAVH65PNJUJ37): every `Identified` file, each read,
//! validated and then held to the others, from one payload, whether it came from a content folder
//! or, later, from a server or a cache; the identities are made from what it loaded
//! (`MorkContentIdentity::of`). A shared file is read nowhere else, so no reader can skip a rule
//! between two of them, or leave one out of the identities.
//!
//! The payload is each shared file's compiled text, in `SharedContent`'s field order, each after its
//! length as a little-endian `u32`: the build fixes which files there are and their order, so no
//! name or count is written. Its layout is the protocol's (`protocol::PROTOCOL_SOURCES`).

use std::path::Path;
use std::sync::Arc;

use super::{
    ActorsContent, AssetsContent, BlocksContent, BuildingsContent, Content, ContentError, DollsContent, Identified,
    ItemsContent, MAX_TRIM_LIBRARY_BYTES, TimeContent, ToughnessTable, WorldgenContent, named,
};
use crate::world::block::MorkBlockTable;
use crate::world::buildings::CompiledLibrary;
use crate::world::buildings::trim::TrimLibrary;
use crate::world::map::Map;
use crate::world::plants::PlantRules;
use crate::world::worldgen::MorkWorldgen;

/// The most bytes a payload holds: a bound of the mechanism, room for dozens of building plans
/// (the base set's largest part) and mods' plans beside the blocks, actor kinds and dolls they
/// may name (`MORK_BLOCK_KINDS`, `MORK_MAX_ACTOR_KINDS`). Only a client receives a payload, one
/// at a time. A test holds the base set under a quarter of it.
pub const MAX_SHARED_CONTENT_BYTES: usize = 1024 * 1024;

/// The width of a shared file's length, before its text.
const LENGTH_BYTES: usize = size_of::<u32>();

/// The shared files, in the payload's order.
pub(super) const FILES: [&str; 8] = [
    BlocksContent::FILE,
    WorldgenContent::FILE,
    ActorsContent::FILE,
    AssetsContent::FILE,
    DollsContent::FILE,
    TimeContent::FILE,
    ItemsContent::FILE,
    BuildingsContent::FILE,
];

/// The content a server and its clients share, one field per `Identified` file, every rule between
/// them held. Made only by the one load, so whatever holds one holds content that was judged whole.
/// A type is `Identified` only as one of its fields (`in_load!` below).
#[derive(Clone, Debug, PartialEq)]
pub struct SharedContent {
    pub(crate) blocks: BlocksContent,
    pub(crate) worldgen: WorldgenContent,
    pub(crate) actors: ActorsContent,
    pub(crate) assets: AssetsContent,
    pub(crate) dolls: DollsContent,
    pub(crate) time: TimeContent,
    pub(crate) items: ItemsContent,
    pub(crate) buildings: BuildingsContent,
    /// The bytes it was loaded from, which a server sends and a cache keeps as they are.
    pub(crate) payload: Vec<u8>,
}

in_load!(SharedContent {
    blocks: BlocksContent,
    worldgen: WorldgenContent,
    actors: ActorsContent,
    assets: AssetsContent,
    dolls: DollsContent,
    time: TimeContent,
    items: ItemsContent,
    buildings: BuildingsContent,
});

/// The next shared file of the payload's `rest`, parsed and validated, its errors named by its file.
fn next<T: Identified>(rest: &mut &[u8]) -> Result<T, ContentError> {
    let invalid = |why: String| ContentError::Invalid(format!("{}: {why}", T::FILE));
    let (length, after) =
        rest.split_first_chunk::<LENGTH_BYTES>().ok_or_else(|| invalid("the payload ends before its length".into()))?;
    let length = usize::try_from(u32::from_le_bytes(*length)).expect("a u32 is a usize");
    let Some((text, after)) = after.split_at_checked(length) else {
        return Err(invalid(format!("the payload ends {} bytes into its {length}", after.len())));
    };
    *rest = after;
    let text = std::str::from_utf8(text).map_err(|error| invalid(error.to_string()))?;
    parse(text).map_err(invalid)
}

/// Parses `text` as the shared file `T` and validates it, alone: a step of the one load, private to
/// it, so no other code parses a shared file (a local file's is `Local::parse`).
fn parse<T: Identified>(text: &str) -> Result<T, String> {
    let content: T = named::read(text).map_err(|error| error.to_string())?;
    content.validate()?;
    Ok(content)
}

/// `parse`, for the tests of a shared file's own rules, which judge one file without the others.
#[cfg(test)]
pub(super) fn parse_alone<T: Identified>(text: &str) -> Result<T, String> {
    parse(text)
}

impl SharedContent {
    /// Parses and validates each shared file of `payload`, then holds them to each other: worldgen's
    /// roles name blocks, every kind's model is in an asset pack the assets list, and every doll
    /// entry names a kind.
    pub fn from_payload(payload: &[u8]) -> Result<Self, ContentError> {
        if payload.len() > MAX_SHARED_CONTENT_BYTES {
            return Err(ContentError::Invalid(format!(
                "shared content of {} bytes is past the {MAX_SHARED_CONTENT_BYTES} a payload holds",
                payload.len()
            )));
        }
        let mut rest = payload;
        let blocks: BlocksContent = next(&mut rest)?;
        let worldgen: WorldgenContent = next(&mut rest)?;
        let actors: ActorsContent = next(&mut rest)?;
        let assets: AssetsContent = next(&mut rest)?;
        let dolls: DollsContent = next(&mut rest)?;
        let time: TimeContent = next(&mut rest)?;
        let items: ItemsContent = next(&mut rest)?;
        let buildings: BuildingsContent = next(&mut rest)?;
        if !rest.is_empty() {
            return Err(ContentError::Invalid(format!("{} bytes follow the shared files", rest.len())));
        }
        let rule =
            |file: &str, held: Result<(), String>| held.map_err(|why| ContentError::Invalid(format!("{file}: {why}")));
        let generating = worldgen
            .resolve(&blocks)
            .map_err(|why| ContentError::Invalid(format!("{}: {why}", WorldgenContent::FILE)))?;
        let (roles, walk) = (generating.layers(), generating.walk_limit());
        rule(ActorsContent::FILE, actors.validate_against_assets(&assets))?;
        rule(DollsContent::FILE, dolls.validate_against_actors(&actors))?;
        rule(BuildingsContent::FILE, buildings.validate_against_blocks(&blocks))?;
        if !worldgen.faceted {
            rule(BuildingsContent::FILE, buildings.validate_square(&blocks))?;
        }
        let library = Arc::new(CompiledLibrary::compile(&buildings, &blocks));
        rule(
            WorldgenContent::FILE,
            worldgen.map.iter().try_for_each(|map| map.resolve(&blocks, Arc::clone(&library), roles, walk).map(|_| ())),
        )?;
        Ok(Self { blocks, worldgen, actors, assets, dolls, time, items, buildings, payload: payload.to_vec() })
    }

    /// Reads the shared files of the content folder `folder` into a payload, and loads that
    /// (`from_payload`).
    pub fn load(folder: &Path) -> Result<Self, ContentError> {
        let mut payload = Vec::new();
        for file in FILES {
            let path = folder.join(file);
            let text = std::fs::read(&path)
                .map_err(|error| ContentError::Unreadable(format!("{}: {error}", path.display())))?;
            if payload.len() + LENGTH_BYTES + text.len() > MAX_SHARED_CONTENT_BYTES {
                return Err(ContentError::Invalid(format!(
                    "{}: the shared files are past the {MAX_SHARED_CONTENT_BYTES} bytes a payload holds",
                    folder.display()
                )));
            }
            let length = u32::try_from(text.len()).expect("the payload's bound is a u32");
            payload.extend_from_slice(&length.to_le_bytes());
            payload.extend_from_slice(&text);
        }
        Self::from_payload(&payload).map_err(|error| ContentError::Invalid(format!("{}: {error}", folder.display())))
    }

    /// The bytes it was loaded from, which `from_payload` loads again as this.
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    pub fn blocks(&self) -> &BlocksContent {
        &self.blocks
    }

    pub fn actors(&self) -> &ActorsContent {
        &self.actors
    }

    pub fn assets(&self) -> &AssetsContent {
        &self.assets
    }

    pub fn dolls(&self) -> &DollsContent {
        &self.dolls
    }

    pub fn time(&self) -> &TimeContent {
        &self.time
    }

    pub fn items(&self) -> &ItemsContent {
        &self.items
    }

    pub fn buildings(&self) -> &BuildingsContent {
        &self.buildings
    }

    /// What the houses of `library`, compiled of this content (`map`), wear over their blocks.
    pub fn trim(&self, library: &CompiledLibrary) -> TrimLibrary {
        TrimLibrary::try_compile(&self.buildings, &self.blocks, library, MAX_TRIM_LIBRARY_BYTES)
            .expect("the one load compiled it")
    }

    /// The palette by id.
    pub fn table(&self) -> MorkBlockTable {
        self.blocks.table()
    }

    /// Each block's toughness by id.
    pub fn toughness(&self) -> ToughnessTable {
        self.blocks.toughness_table()
    }

    /// Worldgen's roles as block ids, and its shape: what generating is handed.
    pub fn worldgen(&self) -> MorkWorldgen {
        self.worldgen.resolve(&self.blocks).expect("the one load resolved worldgen's roles")
    }

    /// The map content asks for, its surfaces as block ids and building plans compiled, or `None`
    /// where it has none.
    pub fn map(&self) -> Option<Map> {
        let map = self.worldgen.map.as_ref()?;
        let library = Arc::new(CompiledLibrary::compile(&self.buildings, &self.blocks));
        let worldgen = self.worldgen();
        let resolved = map.resolve(&self.blocks, library, worldgen.layers(), worldgen.walk_limit());
        Some(resolved.expect("the one load resolved the map"))
    }

    /// Whether this world has standing plants (`worldgen.faceted` with `map` and `plants`).
    pub fn has_plants(&self) -> bool {
        self.worldgen.faceted && self.worldgen.map.is_some() && self.worldgen.plants.is_some()
    }

    /// The resolved plant rules content asks for, or `None` when non-faceted or omitted.
    pub fn plants(&self) -> Option<PlantRules> {
        if !self.worldgen.faceted {
            return None;
        }
        let map = self.worldgen.map.as_ref()?;
        let plants = self.worldgen.plants.as_ref()?;
        Some(plants.resolve(map))
    }

    /// Every block's name by id, air's first.
    pub fn names(&self) -> Vec<&str> {
        std::iter::once("air").chain(self.blocks.in_id_order().map(|(name, _)| name)).collect()
    }
}

#[cfg(test)]
mod tests;
