//! The damage blocks have taken and not yet lost. It is held beside the world, as a voxel has no room
//! for it (D-WAOXUGTAMGD2HA2M), in a table that never grows (D-PSG42SGCEEZ762OS), and nothing of it is
//! saved. Every outcome follows from the order of the calls and the ticks they state.
//!
//! The entries are a list in the order of their last hit, so that the ones worn off, and the one a
//! full table gives up, are at its head, and an index by voxel finds one without a scan, which every
//! hit and every choice of a block to hit would otherwise pay over the whole table.
//!
//! How far a block is cracked is kept from its hit, when its durability is known: a client is told of
//! walls that no one stands near, whose block the sim holds no more.

use mork_core::content::Toughness;
use mork_core::cracks::struck_side;
use mork_core::world::VoxelPos;
use mork_core::world::coords::ColumnPos;
use mork_core::world::plants::PlantId;
use mork_core::world::table::{Entry, PosTable, Position};

/// Position keys supported by [`DamageTable`].
pub(crate) trait DamageKey: Position {
    const EMPTY: Self;
    /// What is kept of where its hits came from.
    type Hits: Copy + Default;
}

impl DamageKey for VoxelPos {
    const EMPTY: Self = VoxelPos { x: 0, y: 0, z: 0 };
    type Hits = ();
}

impl DamageKey for PlantId {
    const EMPTY: Self = PlantId { column: ColumnPos::new(0, 0), cell: 0 };
    type Hits = PlantHits;
}

/// Where a plant's hits came from.
#[derive(Clone, Copy, Default)]
pub(crate) struct PlantHits {
    /// The sum of the horizontal directions its hits came from, each `HIT_LENGTH` long.
    from: [i64; 2],
    /// The side it shows its damage on (`struck_side`).
    side: u8,
}

/// How long the direction of one hit is in the sum, so that a hit from near counts as one from afar.
const HIT_LENGTH: f64 = 1024.0;

/// A hit on a plant as its shape has it.
#[derive(Clone, Copy)]
pub(crate) struct PlantBlow {
    pub(crate) strength: u32,
    /// The horizontal way from the plant to whoever hit it, in any unit.
    pub(crate) from: [i64; 2],
    /// The plant's `Plant::look`, which says how it is turned.
    pub(crate) look: u16,
}

/// No node: the end of a list.
const NONE: u32 = u32::MAX;

/// The stages of damage a block shows, each as much of its durability as the next.
const STAGES: u64 = 3;

/// The stage of a block that has `taken` of its `durability` and still stands.
fn stage_of(taken: u32, durability: u32) -> u8 {
    let through = u64::from(taken) * STAGES / u64::from(durability);
    u8::try_from(1 + through).expect("a standing block has taken less than its durability")
}

/// A damaged block or standing plant, or a free place in the table.
#[derive(Clone, Copy)]
struct Node<K: DamageKey> {
    at: K,
    taken: u32,
    /// How far it is damaged, from 1 to `STAGES`.
    stage: u8,
    hits: K::Hits,
    /// The tick of the last hit that did damage.
    last: u64,
    /// The one hit before this one.
    older: u32,
    /// The one hit after this one, or of a free place the next free one.
    newer: u32,
}

/// What came of a hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hit {
    /// The hit was too weak for the target, or nothing damages it.
    Nothing,
    Damaged,
    /// The damage has reached the target's durability; the table has forgotten it.
    Broken,
}

pub(crate) struct DamageTable<K: DamageKey> {
    nodes: Box<[Node<K>]>,
    index: PosTable<u32, Box<[Entry<u32, K>]>, K>,
    oldest: u32,
    newest: u32,
    free: u32,
    /// How many ticks after its last hit an entry is whole again.
    lasts: u64,
    /// The entries forgotten before their time to make room for another.
    dropped: u64,
}

/// Unsaved LRU damage table for blocks.
pub(crate) type Damage = DamageTable<VoxelPos>;

/// Unsaved LRU damage table for standing plants, separate from block damage so chopping never
/// evicts siege wall damage (`DESIGN-obstacles.md` §3).
pub(crate) type PlantDamage = DamageTable<PlantId>;

impl<K: DamageKey> DamageTable<K> {
    /// A table of `capacity` damaged entries, allocated now.
    pub(crate) fn new(capacity: usize, lasts: u64) -> Self {
        let capacity_u32 = u32::try_from(capacity).ok().filter(|&places| places > 0 && places < NONE);
        let places = capacity_u32.expect("a damage table holds from 1 entry to under u32::MAX");
        let nodes = (1..=places)
            .map(|next| Node {
                at: K::EMPTY,
                taken: 0,
                stage: 0,
                hits: K::Hits::default(),
                last: 0,
                older: NONE,
                newer: if next < places { next } else { NONE },
            })
            .collect();
        Self { nodes, index: PosTable::new(capacity), oldest: NONE, newest: NONE, free: 0, lasts, dropped: 0 }
    }

    /// The bytes a table of `capacity` damaged entries allocates.
    pub(crate) const fn bytes(capacity: usize) -> usize {
        capacity * size_of::<Node<K>>() + PosTable::<u32, Box<[Entry<u32, K>]>, K>::bytes(capacity)
    }

    /// Deals a hit of `strength` to `at`, of `toughness`, in `tick`. Ticks never go back.
    pub(crate) fn hit(&mut self, at: K, strength: u32, toughness: Option<Toughness>, tick: u64) -> Hit {
        let Some(Toughness { threshold, durability }) = toughness else {
            return Hit::Nothing;
        };
        if strength <= threshold {
            return Hit::Nothing;
        }
        self.wear_off(tick);
        let held = self.index.get(at);
        let taken = held.map_or(0, |node| self.nodes[node as usize].taken).saturating_add(strength);
        if let Some(node) = held {
            self.unlink(node);
        }
        if taken >= durability {
            if let Some(node) = held {
                self.release(node);
            }
            return Hit::Broken;
        }
        let node = held.unwrap_or_else(|| self.take(at));
        self.append(node, taken, stage_of(taken, durability), tick);
        Hit::Damaged
    }

    /// The damage `at` has in `tick`, 0 for a whole one.
    pub(crate) fn taken(&self, at: K, tick: u64) -> u32 {
        self.held(at, tick).map_or(0, |node| node.taken)
    }

    /// The stage `at` shows in `tick`; `None` for a whole one.
    pub(crate) fn stage(&self, at: K, tick: u64) -> Option<u8> {
        self.held(at, tick).map(|node| node.stage)
    }

    /// The keys that have damage in `tick`, in the order of their last hit.
    pub(crate) fn damaged(&self, tick: u64) -> impl Iterator<Item = K> {
        self.live(tick).map(|node| node.at)
    }

    /// The node of `at`, where its damage has not worn off by `tick`.
    fn held(&self, at: K, tick: u64) -> Option<Node<K>> {
        self.index.get(at).map(|node| self.nodes[node as usize]).filter(|node| !self.worn_off(node.last, tick))
    }

    /// The nodes whose damage has not worn off by `tick`, oldest hit first.
    fn live(&self, tick: u64) -> impl Iterator<Item = Node<K>> {
        let first = (self.oldest != NONE).then_some(self.oldest);
        std::iter::successors(first, |&node| {
            let newer = self.nodes[node as usize].newer;
            (newer != NONE).then_some(newer)
        })
        .map(|node| self.nodes[node as usize])
        .filter(move |node| !self.worn_off(node.last, tick))
    }

    /// Forgets the damage at `at`.
    pub(crate) fn clear(&mut self, at: K) {
        if let Some(node) = self.index.get(at) {
            self.unlink(node);
            self.release(node);
        }
    }

    /// The entries forgotten before their time because the table was full.
    pub(crate) fn dropped(&self) -> u64 {
        self.dropped
    }

    fn worn_off(&self, last: u64, tick: u64) -> bool {
        tick.saturating_sub(last) >= self.lasts
    }

    fn wear_off(&mut self, tick: u64) {
        while self.oldest != NONE && self.worn_off(self.nodes[self.oldest as usize].last, tick) {
            let node = self.oldest;
            self.unlink(node);
            self.release(node);
        }
    }

    /// A node for `at`, which has none: a free one, else that hit longest ago.
    fn take(&mut self, at: K) -> u32 {
        if self.free == NONE {
            let node = self.oldest;
            self.unlink(node);
            self.release(node);
            self.dropped += 1;
        }
        let node = self.free;
        self.free = self.nodes[node as usize].newer;
        (self.nodes[node as usize].at, self.nodes[node as usize].hits) = (at, K::Hits::default());
        self.index.insert(at, node).expect("the index holds as many as there are nodes");
        node
    }

    /// Frees a node that is out of the list.
    fn release(&mut self, node: u32) {
        self.index.remove(self.nodes[node as usize].at);
        self.nodes[node as usize].newer = self.free;
        self.free = node;
    }

    fn unlink(&mut self, node: u32) {
        let Node { older, newer, .. } = self.nodes[node as usize];
        match older {
            NONE => self.oldest = newer,
            _ => self.nodes[older as usize].newer = newer,
        }
        match newer {
            NONE => self.newest = older,
            _ => self.nodes[newer as usize].older = older,
        }
    }

    /// Puts a node that is out of the list at its newest end.
    fn append(&mut self, node: u32, taken: u32, stage: u8, tick: u64) {
        let older = self.newest;
        let entry = &mut self.nodes[node as usize];
        (entry.taken, entry.stage, entry.last, entry.older, entry.newer) = (taken, stage, tick, older, NONE);
        match older {
            NONE => self.oldest = node,
            _ => self.nodes[older as usize].newer = node,
        }
        self.newest = node;
    }
}

impl DamageTable<VoxelPos> {
    /// The damage the blocks from `low` to `high`, both among them, have between them in `tick`.
    pub(crate) fn taken_within(&self, low: VoxelPos, high: VoxelPos, tick: u64) -> u64 {
        self.live(tick)
            .filter(|node| {
                let VoxelPos { x, y, z } = node.at;
                (low.x..=high.x).contains(&x) && (low.y..=high.y).contains(&y) && (low.z..=high.z).contains(&z)
            })
            .map(|node| u64::from(node.taken))
            .sum()
    }
}

impl DamageTable<PlantId> {
    /// Deals `blow` to the plant `at` as `hit` does. The side it shows its damage on is the one most of
    /// its hits came from, and is settled only as its stage grows: its shape changes then in any case,
    /// and a wound that wandered about the trunk between two hits would look broken.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "a direction needs no more than f64 holds, and is taken no longer than HIT_LENGTH"
    )]
    pub(crate) fn hit_from(&mut self, at: PlantId, blow: PlantBlow, toughness: Option<Toughness>, tick: u64) -> Hit {
        let stage_before = self.stage(at, tick);
        let hit = self.hit(at, blow.strength, toughness, tick);
        if hit == Hit::Damaged {
            let node = self.index.get(at).expect("what was damaged is held");
            let node = &mut self.nodes[node as usize];
            let [x, z] = blow.from.map(|along| along as f64);
            let length = x.hypot(z);
            if length > 0.0 {
                for (sum, along) in node.hits.from.iter_mut().zip([x, z]) {
                    *sum += (along / length * HIT_LENGTH) as i64;
                }
            }
            if stage_before != Some(node.stage) {
                node.hits.side = struck_side(blow.look, node.hits.from);
            }
        }
        hit
    }

    /// The side `at` shows its damage on in `tick`; `None` for a whole one.
    pub(crate) fn side(&self, at: PlantId, tick: u64) -> Option<u8> {
        self.held(at, tick).map(|node| node.hits.side)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WALL: Option<Toughness> = Some(Toughness { threshold: 4, durability: 100 });
    const LASTS: u64 = 60;

    fn at(x: i32) -> VoxelPos {
        VoxelPos { x, y: 2, z: -x }
    }

    #[test]
    fn damage_within_a_box_is_what_the_blocks_in_it_took_and_still_have() {
        let mut damage = Damage::new(4, LASTS);
        let low_to_high = |damage: &Damage, tick| {
            damage.taken_within(VoxelPos { x: 1, y: 2, z: -2 }, VoxelPos { x: 2, y: 2, z: -1 }, tick)
        };
        assert_eq!(low_to_high(&damage, 0), 0);
        for (x, tick) in [(1, 0), (2, 10), (3, 10)] {
            assert_eq!(damage.hit(at(x), 10, WALL, tick), Hit::Damaged);
        }
        assert_eq!(low_to_high(&damage, 10), 20, "the third lies outside");
        assert_eq!(low_to_high(&damage, LASTS), 10, "the first has worn off");
    }

    #[test]
    fn a_hit_damages_only_above_the_threshold_and_hits_add_up_until_the_block_breaks() {
        let mut damage = Damage::new(4, LASTS);
        assert_eq!(damage.hit(at(1), 3, WALL, 0), Hit::Nothing);
        for tick in 0..1000 {
            assert_eq!(damage.hit(at(1), 4, WALL, tick), Hit::Nothing, "equal does nothing, however often");
        }
        assert_eq!(damage.taken(at(1), 1000), 0);
        assert_eq!(damage.hit(at(1), 5, WALL, 1000), Hit::Damaged, "one above does its whole strength");
        assert_eq!(damage.hit(at(1), 90, WALL, 1000), Hit::Damaged, "another attacker's adds to it");
        assert_eq!(damage.taken(at(1), 1000), 95);
        assert_eq!(damage.taken(at(2), 1000), 0, "and to no other block's");
        assert_eq!(damage.hit(at(1), 5, WALL, 1001), Hit::Broken, "damage that reaches the durability breaks");
        assert_eq!(damage.taken(at(1), 1001), 0);
        assert_eq!(damage.hit(at(3), u32::MAX, WALL, 1001), Hit::Broken, "at once, from whole");
        assert_eq!(damage.hit(at(4), u32::MAX, None, 1001), Hit::Nothing, "nothing damages it");
        assert_eq!(damage.taken(at(4), 1001), 0);
    }

    #[test]
    fn damage_lasts_its_time_from_the_last_hit_that_did_any_and_clear_forgets_it() {
        let mut damage = Damage::new(4, LASTS);
        damage.hit(at(1), 10, WALL, 100);
        assert_eq!(damage.taken(at(1), 100 + LASTS - 1), 10);
        assert_eq!(damage.taken(at(1), 100 + LASTS), 0);
        assert_eq!(damage.hit(at(1), 10, WALL, 100 + LASTS), Hit::Damaged);
        assert_eq!(damage.taken(at(1), 100 + LASTS), 10, "what wore off is not added to");

        damage.hit(at(1), 10, WALL, 200);
        assert_eq!(damage.taken(at(1), 200 + LASTS - 1), 20, "a hit renews all of it");
        damage.hit(at(1), 4, WALL, 230);
        assert_eq!(damage.taken(at(1), 200 + LASTS), 0, "a hit that does nothing renews nothing");

        damage.hit(at(2), 10, WALL, 300);
        damage.clear(at(2));
        damage.clear(at(3));
        assert_eq!(damage.taken(at(2), 300), 0);
        damage.hit(at(2), 10, WALL, 301);
        assert_eq!(damage.taken(at(2), 301), 10);
    }

    #[test]
    fn a_block_shows_the_third_of_its_durability_it_has_taken() {
        let mut damage = Damage::new(4, LASTS);
        let stage = |damage: &mut Damage, x, strength, durability| {
            let toughness = Some(Toughness { threshold: 0, durability });
            assert_eq!(damage.hit(at(x), strength, toughness, 0), Hit::Damaged);
            damage.stage(at(x), 0)
        };
        // Thirds of 30 are 10 and 20; each block's hits add up.
        for (strength, shown) in [(1, 1), (8, 1), (1, 2), (9, 2), (1, 3), (9, 3)] {
            assert_eq!(stage(&mut damage, 1, strength, 30), Some(shown), "after {strength} more");
        }
        // Where the thirds are no whole numbers, 10's are 3.33 and 6.67.
        for (x, taken, shown) in [(2, 3, 1), (3, 4, 2), (4, 7, 3)] {
            assert_eq!(stage(&mut damage, x, taken, 10), Some(shown), "{taken} of 10");
        }
        // At the largest numbers, one below the durability.
        damage.clear(at(1));
        assert_eq!(stage(&mut damage, 1, u32::MAX - 1, u32::MAX), Some(3));
        assert_eq!(damage.stage(at(1), LASTS), None, "what wore off shows nothing");
        assert_eq!(damage.stage(at(9), 0), None, "nor does a whole block");
    }

    #[test]
    fn a_full_table_drops_the_block_hit_longest_ago_and_counts_it() {
        let mut damage = Damage::new(3, LASTS);
        let held = |damage: &Damage, tick| [1, 2, 3, 4, 5, 6].map(|x| damage.taken(at(x), tick) > 0);
        for x in 1..=3 {
            damage.hit(at(x), 10, WALL, 0);
        }
        damage.hit(at(1), 10, WALL, 1);
        damage.hit(at(4), 10, WALL, 2);
        assert_eq!(held(&damage, 2), [true, false, true, true, false, false], "the second is now the oldest");
        assert_eq!(damage.dropped(), 1);

        // A block cleared from the middle leaves a place, and the order of the rest.
        damage.clear(at(1));
        damage.hit(at(5), 10, WALL, 3);
        assert_eq!(damage.dropped(), 1, "there was room");
        damage.hit(at(6), 10, WALL, 4);
        assert_eq!(held(&damage, 4), [false, false, false, true, true, true]);
        assert_eq!(damage.dropped(), 2);

        // What has worn off makes room without being counted.
        for x in 1..=3 {
            damage.hit(at(x), 10, WALL, 4 + LASTS);
        }
        assert_eq!(held(&damage, 4 + LASTS), [true, true, true, false, false, false]);
        assert_eq!(damage.dropped(), 2);
    }

    #[test]
    fn a_plant_shows_the_side_most_hits_came_from_and_turns_only_as_its_stage_grows() {
        const TREE: Option<Toughness> = Some(Toughness { threshold: 0, durability: 90 });
        const EAST: [i64; 2] = [5, 0];
        const NORTH: [i64; 2] = [0, 9000];
        let mut damage = PlantDamage::new(2, LASTS);
        let id = PlantId::new(ColumnPos::new(-3, 7), 2);
        let hit = |damage: &mut PlantDamage, from, tick| {
            let blow = PlantBlow { strength: 10, from, look: 0 };
            assert_eq!(damage.hit_from(id, blow, TREE, tick), Hit::Damaged);
            (damage.stage(id, tick).expect("damaged"), damage.side(id, tick).expect("damaged"))
        };
        assert_eq!(hit(&mut damage, EAST, 0), (1, 0));
        assert_eq!(hit(&mut damage, NORTH, 1), (1, 0), "the stage is the same");
        // Two of three from the north, one long way off: each counts as much, at 63 degrees.
        assert_eq!(hit(&mut damage, NORTH, 2), (2, 1));
        for _ in 0..2 {
            assert_eq!(hit(&mut damage, NORTH, 3), (2, 1));
        }
        assert_eq!(hit(&mut damage, NORTH, 4), (3, 2));
        // Worn off, it starts anew.
        assert_eq!(hit(&mut damage, EAST, 4 + LASTS), (1, 0));
        assert_eq!(damage.side(id, 4 + 2 * LASTS), None);
    }
}
