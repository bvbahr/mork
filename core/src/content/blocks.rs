use std::collections::BTreeMap;

use serde::Deserialize;

use super::{Content, PeerShared};
use crate::identity::{Identified, IdentityHasher};
use crate::world::block::{MorkBlockLight, MorkBlockTable, NAMES};

/// `blocks.json`: what each block is to light, keyed by the names the world's ids have
/// (`block::NAMES`). Peer-shared and structural: the server's perception and every client's picture
/// must agree on how lit a place is, and the column tops sky light starts from follow opacity.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct BlocksContent {
    pub blocks: BTreeMap<String, BlockContent>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct BlockContent {
    pub opaque: bool,
    pub emission: u8,
}

impl BlocksContent {
    /// The table by id; the content check has made sure every name is there.
    pub fn table(&self) -> MorkBlockTable {
        let mut table = MorkBlockTable::default();
        for (light, name) in table.blocks.iter_mut().zip(NAMES) {
            let BlockContent { opaque, emission } = self.blocks[name];
            *light = MorkBlockLight { opaque, emission };
        }
        table
    }
}

impl Content for BlocksContent {
    const FILE: &'static str = "blocks.json";
    type Scope = PeerShared;

    fn validate(&self) -> Result<(), String> {
        if let Some(missing) = NAMES.iter().find(|name| !self.blocks.contains_key(**name)) {
            return Err(format!("block {missing} is not given"));
        }
        if let Some(unknown) = self.blocks.keys().find(|name| !NAMES.contains(&name.as_str())) {
            return Err(format!("block {unknown} is not one the world has"));
        }
        self.table().fault().map_or(Ok(()), Err)
    }
}

impl Identified for BlocksContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { blocks: _ } = self;
        // In id order, which the names fed before these already fix.
        for MorkBlockLight { opaque, emission } in self.table().blocks {
            into.u32(u32::from(opaque));
            into.u32(u32::from(emission));
        }
    }

    fn feed_tunable(&self, _into: &mut IdentityHasher) {
        let Self { blocks: _ } = self;
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests_support::shipped;
    use super::*;
    use crate::world::light::MAX_LIGHT;

    #[test]
    fn every_block_the_world_has_is_given_light_it_can_carry() {
        let shipped = std::fs::read_to_string(shipped().join(BlocksContent::FILE)).expect("the shipped blocks");
        let changed = |change: fn(&mut serde_json::Value)| {
            let mut values: serde_json::Value = serde_json::from_str(&shipped).expect("the file is JSON");
            change(&mut values);
            BlocksContent::parse(&values.to_string())
        };
        assert!(changed(|_| {}).is_ok());
        assert!(changed(|v| v["lamp"]["emission"] = MAX_LIGHT.into()).is_ok());
        assert!(changed(|v| v["lamp"]["emission"] = (MAX_LIGHT + 1).into()).is_err());
        assert!(changed(|v| drop(v.as_object_mut().expect("an object").remove("glass"))).is_err());
        assert!(changed(|v| v["marble"] = v["stone"].clone()).is_err());
        assert!(changed(|v| v["stone"]["shiny"] = true.into()).is_err());
        assert!(changed(|v| v["air"]["opaque"] = true.into()).is_err());
        assert!(changed(|v| v["air"]["emission"] = 1.into()).is_err());
        assert!(changed(|v| v["stone"]["emission"] = 1.into()).is_err(), "an opaque emitter");
    }
}
