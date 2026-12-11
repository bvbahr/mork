use std::collections::BTreeMap;

use serde::Deserialize;

use crate::content::{Identified, Structural};
use crate::identity::IdentityHasher;

mod kit;
mod validate;

pub use kit::*;

/// `items.json`: the kinds of item there are, how many slots a kit has, and the kit a new character
/// starts with (DESIGN part 2 of slice/night). Items are numbered by their rank among the keys from 1
/// (D-KXNRJ3JUHPPXMNEZ), 0 being an empty slot, so a kit is item numbers in slots: the names and
/// `kit_slots` are structural, as a kept kit is read by them (D-2SMYAVH65PNJUJ37); a light's values
/// and the spawn kit, which decides only what a new character gets, are tuning.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ItemsContent {
    /// Keyed `<content pack>:<name>`, at most `MORK_MAX_ITEM_KINDS`.
    pub kinds: BTreeMap<String, ItemContent>,
    /// How many slots a kit has, `1..=MAX_KIT_SLOTS`.
    pub kit_slots: u8,
    /// The kinds a new character's kit starts with, by key, in slot order: at most `kit_slots`, the
    /// slots past them empty, the first wielded. One value of the file, so ordered (D-KXNRJ3JUHPPXMNEZ).
    pub spawn_kit: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ItemContent {
    /// The light the item gives while it is wielded: a carried light, or `null` for none, written
    /// either way, as a light left unsaid is a mistake and not a default.
    #[serde(deserialize_with = "Option::deserialize")]
    pub light: Option<LightContent>,
}

/// A carried light: the engine's shapes, the item's values.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LightContent {
    pub shape: LightShape,
    /// `1..=MAX_LIGHT`, at the carrier's eye, falling as block light does.
    pub level: u8,
    /// Of full value, as a day phase's light colour: its brightest channel is 255, so it changes the
    /// hue and never the level the picture is held to.
    pub colour: [u8; 3],
}

/// The shapes a carried light takes, in the engine's words (D-3POLEMZNRYHNLS6C).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LightShape {
    /// Light in every direction from the carrier's eye, flooding as an emitting block's does.
    Point,
    /// Light from the carrier's eye along its look, in a straight line to what it reaches
    /// (`world::cone`).
    Cone(ConeContent),
}

/// A cone light's spread and reach.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ConeContent {
    /// The angle between the look and the cone's edge, `1..=MAX_CONE_HALF_ANGLE_DEGREES`.
    pub half_angle_degrees: u8,
    /// How far the light reaches, where it has fallen to 0, `1..=MAX_CONE_RANGE_M`.
    pub range_m: u8,
}

impl ItemsContent {
    /// The number of the kind keyed `key`, its rank among the keys from 1; `None` when no kind has it.
    pub fn item_number(&self, key: &str) -> Option<u8> {
        let at = self.kinds.keys().position(|kind| kind == key)?;
        Some(u8::try_from(at + 1).expect("an item number is at most MORK_MAX_ITEM_KINDS"))
    }

    /// The light of the item numbered `wielded`, as an actor record tells it: `None` for an empty
    /// hand, an item without light, and a number past the kinds held, which the wire lets through
    /// unchecked (any byte decodes) and is taken as an empty hand.
    pub fn wielded_light(&self, wielded: u8) -> Option<LightContent> {
        let rank = usize::from(wielded).checked_sub(1)?;
        self.kinds.values().nth(rank)?.light
    }

    /// `wielded_light` of every number an actor record can tell, frozen into a table a client holds
    /// in its content block, where no map can live.
    pub fn wielded_lights(&self) -> WieldedLights {
        WieldedLights(std::array::from_fn(|wielded| {
            self.wielded_light(u8::try_from(wielded).expect("one entry for each byte"))
        }))
    }
}

/// How many numbers an actor record can tell as wielded: every byte.
const WIELDED_NUMBERS: usize = u8::MAX as usize + 1;

/// The light of each number an actor record can tell as wielded, as `ItemsContent::wielded_light`
/// gives it: every byte has an entry, so no number read off the wire is out of its range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WieldedLights([Option<LightContent>; WIELDED_NUMBERS]);

impl WieldedLights {
    /// The light of the item numbered `wielded`; `None` for none.
    pub fn of(&self, wielded: u8) -> Option<LightContent> {
        self.0[usize::from(wielded)]
    }
}

impl Structural for ItemsContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { kinds, kit_slots, spawn_kit: _ } = self;
        // A kind is told by its number, which its key gives; a kept kit is that many slots of them.
        into.texts(kinds.keys().map(String::as_str));
        into.u32(u32::from(*kit_slots));
    }
}

impl Identified for ItemsContent {
    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { kinds, kit_slots: _, spawn_kit } = self;
        into.texts(spawn_kit.iter().map(String::as_str));
        for kind in kinds.values() {
            let ItemContent { light } = kind;
            into.u32(u32::from(light.is_some()));
            if let Some(LightContent { shape, level, colour }) = light {
                match shape {
                    LightShape::Point => into.u32(0),
                    LightShape::Cone(ConeContent { half_angle_degrees, range_m }) => {
                        into.u32(1);
                        into.u32(u32::from(*half_angle_degrees));
                        into.u32(u32::from(*range_m));
                    }
                }
                into.u32(u32::from(*level));
                for channel in colour {
                    into.u32(u32::from(*channel));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
