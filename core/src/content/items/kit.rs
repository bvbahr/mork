use super::ItemsContent;

/// The most slots a kit has: one key each.
pub const MAX_KIT_SLOTS: usize = 9;

/// The most item kinds content may name: an item's number is a byte on the wire, from 1, as 0 is an
/// empty slot.
pub const MORK_MAX_ITEM_KINDS: usize = u8::MAX as usize;

/// The kit a new character starts with, as plain data a server's options hold: item numbers by slot,
/// 0 an empty slot, the first slot wielded. Made only from validated content, so it has
/// `1..=MAX_KIT_SLOTS` slots, each empty or an item's number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpawnKit {
    slots: u8,
    items: [u8; MAX_KIT_SLOTS],
}

impl SpawnKit {
    /// How many slots a kit has (`ItemsContent::kit_slots`).
    pub fn slots(&self) -> usize {
        usize::from(self.slots)
    }

    /// The item number in each slot, by slot.
    pub fn items(&self) -> &[u8] {
        &self.items[..self.slots()]
    }
}

impl ItemsContent {
    /// The spawn kit by item number, its slots past the names it lists empty.
    pub fn spawn_kit(&self) -> SpawnKit {
        let mut items = [0; MAX_KIT_SLOTS];
        for (slot, key) in items.iter_mut().zip(&self.spawn_kit) {
            *slot = self.item_number(key).expect("validation found the spawn kit among the kinds");
        }
        SpawnKit { slots: self.kit_slots, items }
    }
}
