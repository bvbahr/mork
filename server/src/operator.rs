//! What an operator does to a stopped server's world by hand. A full table of characters kept for
//! good declines every new player and no automatic eviction frees it (D-U5OHKI2VEOLJ6MUD), so the
//! operator lists the characters and removes one by its full fingerprint. Both run under the
//! world lock like a server, so a running one refuses them, and removal rewrites the whole save
//! through the server's own publication, so every other row and byte of the world stays as it was.

use std::io::{self, ErrorKind};
use std::path::Path;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{ServerConfig, SharedContent};
use mork_core::net::trust::Fingerprint;

use crate::characters::Character;
use crate::storage::{Room, Seeds, WorldFile};

/// A character as the operator sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListedCharacter {
    pub player: Fingerprint,
    /// Whole seconds played.
    pub played_s: u64,
    /// Whether it has been played long enough that no newcomer replaces it.
    pub kept_for_good: bool,
}

/// The saved world in `data`, locked. No saved world is refused before anything is created.
fn open(shared: &SharedContent, content: &ServerConfig, data: &Path) -> io::Result<WorldFile> {
    let missing =
        |what: &str| io::Error::new(ErrorKind::NotFound, format!("There is no {what} in {}.", data.display()));
    if !data.is_dir() {
        return Err(missing("data folder"));
    }
    if !WorldFile::exists(data)? {
        return Err(missing("saved world"));
    }
    let room =
        Room::new(content, shared.items().spawn_kit().slots(), shared.actors().herds(), shared.worldgen().is_faceted());
    let (file, _store, _plants) = WorldFile::open(data, shared, room, || Seeds { terrain: 0, secret: 0 })?;
    if file.created {
        return Err(missing("saved world")); // it was removed since the look above
    }
    Ok(file)
}

fn listed_row(row: &Character, keep_after: u64) -> ListedCharacter {
    ListedCharacter { player: row.player, played_s: row.played.seconds, kept_for_good: row.kept_for_good(keep_after) }
}

fn keep_after(content: &ServerConfig) -> u64 {
    u64::from(content.players.keep_character_after_s)
}

/// The characters of the saved world in `data`, in the order the table keeps them.
///
/// # Errors
/// When a server or another operator holds the world, there is none, or it does not load.
pub fn list_characters(
    shared: &SharedContent,
    content: &ServerConfig,
    data: &Path,
) -> io::Result<Vec<ListedCharacter>> {
    let file = open(shared, content, data)?;
    Ok(file.image.characters.rows.iter().map(|row| listed_row(row, keep_after(content))).collect())
}

/// Removes the character named by `fingerprint`, the text form of a whole fingerprint, from the
/// saved world in `data`: its row and kit go, and nothing else changes. Whoever joins with that key
/// afterwards is a newcomer. A fingerprint that is not whole, or no character has, is refused
/// before anything is written.
///
/// # Errors
/// When the fingerprint is refused, a server or another operator holds the world, there is none,
/// it does not load, or the new save cannot be published.
pub fn remove_character(
    shared: &SharedContent,
    content: &ServerConfig,
    data: &Path,
    fingerprint: &str,
) -> io::Result<ListedCharacter> {
    let player = Fingerprint::parse(fingerprint).ok_or_else(|| {
        io::Error::new(
            ErrorKind::InvalidInput,
            "A character is removed by its whole fingerprint, as `characters list` shows it, in quotes: \
             its text has spaces.",
        )
    })?;
    let mut file = open(shared, content, data)?;
    let characters = &mut file.image.characters;
    let Some(at) = characters.rows.iter().position(|row| row.player == player) else {
        return Err(io::Error::new(ErrorKind::NotFound, format!("The world has no character {player}.")));
    };
    let removed = listed_row(&characters.rows[at], keep_after(content));
    characters.remove(at);
    file.publish()?;
    Ok(removed)
}

/// Puts the character of `player` in the stopped world in `data` at the voxel `at`, through the
/// server's own publication: for a measurement whose players stand kilometres apart, which no
/// session could walk or fly them to in a run's time. No operator's command.
///
/// # Errors
/// When a server holds the world, there is none, it does not load, it has no such character, or
/// the new save cannot be published.
#[doc(hidden)]
pub fn place_character(
    shared: &SharedContent,
    content: &ServerConfig,
    data: &Path,
    player: Fingerprint,
    at: [i32; 3],
) -> io::Result<()> {
    let mut file = open(shared, content, data)?;
    let Some(row) = file.image.characters.rows.iter_mut().find(|row| row.player == player) else {
        return Err(io::Error::new(ErrorKind::NotFound, format!("The world has no character {player}.")));
    };
    row.position = MorkPosition::of_voxel_centre(at);
    file.publish().map(drop)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use mork_core::movement::ActorState;
    use mork_core::world::block::AIR;
    use mork_core::world::store::generated_chunk;
    use mork_core::world::voxel::{RampMode, Voxel};
    use mork_core::world::{ChunkPos, VoxelPos};
    use mork_test_support::Scratch;

    use super::*;
    use crate::block::{test_block, test_options, test_shared};
    use crate::characters::{Characters, Kit, Placed, Play};
    use crate::storage::{COMMITTED, Cut, DRAFT, SavedMob};

    /// A place the full world's one edited chunk is at.
    const EDITED: VoxelPos = VoxelPos::new(33, 100, -1);

    /// The tests' LAN-sized table.
    const CAPACITY: u32 = 256;
    const KEEP_AFTER: u32 = 600;

    fn content() -> ServerConfig {
        test_options(|content| {
            content.capacity.characters = CAPACITY;
            content.players.keep_character_after_s = KEEP_AFTER;
        })
        .content
    }

    fn player(n: u32) -> Fingerprint {
        let mut bytes = [0; 32];
        bytes[..4].copy_from_slice(&n.to_be_bytes());
        Fingerprint(bytes)
    }

    fn state(x: i32) -> ActorState {
        ActorState { position: MorkPosition::of_voxel_centre([x, 100, 8]), yaw: 5, ..ActorState::default() }
    }

    fn table(content: &ServerConfig) -> Characters {
        Characters::new(CAPACITY as usize, u64::from(KEEP_AFTER), content.tick_hz, test_shared().items().spawn_kit())
    }

    /// The kit character `n` has in `full_world`: items and wielded slot unlike those of the rows
    /// beside it, so that a shift of the kit table by a row is seen.
    fn kit_of(n: u32) -> (Vec<u8>, u8) {
        let slots = test_shared().items().spawn_kit().slots();
        let kinds = test_shared().items().kinds.len();
        let items = (0..slots).map(|slot| u8::try_from((n as usize + slot) % (kinds + 1)).expect("few")).collect();
        (items, u8::try_from(n as usize % slots).expect("few"))
    }

    /// A saved world whose table is full of characters played `KEEP_AFTER` seconds, each with a
    /// position and kit of its own, besides an edited chunk and a mob; and the table as it stood.
    fn full_world(folder: &Path, content: &ServerConfig) -> Characters {
        let room = Room::new(content, test_shared().items().spawn_kit().slots(), test_shared().actors().herds(), false);
        let (mut file, mut store, mut plants) =
            WorldFile::open(folder, test_shared(), room, || Seeds { terrain: 3, secret: 4 }).expect("create");
        let (at, terrain, worldgen) = (EDITED, store.terrain_seed(), *store.worldgen());
        let solid = test_block("stone");
        let changed = if store.voxel(at).block() == solid { AIR } else { solid };
        store
            .edit(at, changed, RampMode::Default, |out| {
                out.copy_from_slice(&*generated_chunk(&worldgen, terrain, at.chunk()));
            })
            .expect("room")
            .expect("changed");
        let mut table = table(content);
        for n in 0..CAPACITY {
            let id = match table.create(player(n), &state(i32::try_from(n).expect("few"))) {
                Some(Placed::Added(id)) => id,
                other => panic!("a place of its own: {other:?}"),
            };
            table.take_up(id, 0, 0);
            table.let_go(id, u64::from(KEEP_AFTER) * u64::from(content.tick_hz));
        }
        table.capture(&mut file.image.characters, 0, |_| None);
        let saved = &mut file.image.characters;
        for n in 0..CAPACITY {
            let (items, hand) = kit_of(n);
            saved.items[n as usize * saved.slots..][..saved.slots].copy_from_slice(&items);
            saved.hands[n as usize] = hand;
        }
        let kind = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
        file.image.mobs.push(SavedMob { kind, state: state(3), herd: None });
        file.capture(&mut store, &mut plants, Cut { game_ms: 77, stopped_at: Some(5) });
        file.publish().expect("save");
        table
    }

    /// What a world holds besides its characters.
    #[derive(Debug, PartialEq)]
    struct TheRest {
        /// Position, version and blocks of each edited chunk.
        chunks: Vec<(ChunkPos, u32, Vec<Voxel>)>,
        mobs: Vec<SavedMob>,
        cut: Cut,
        seeds: (u64, u64),
    }

    fn the_rest(folder: &Path, content: &ServerConfig) -> TheRest {
        let room = Room::new(content, test_shared().items().spawn_kit().slots(), test_shared().actors().herds(), false);
        let (file, _, _) = WorldFile::open(folder, test_shared(), room, || unreachable!()).expect("open");
        TheRest {
            chunks: file.image.edited().iter().map(|chunk| (chunk.pos, chunk.version, chunk.blocks.to_vec())).collect(),
            mobs: file.image.mobs.clone(),
            cut: file.cut(),
            seeds: (file.seeds().terrain, file.seeds().secret),
        }
    }

    /// The table a restart builds from the saved world.
    fn reload(folder: &Path, content: &ServerConfig) -> Characters {
        let room = Room::new(content, test_shared().items().spawn_kit().slots(), test_shared().actors().herds(), false);
        let (file, _, _) = WorldFile::open(folder, test_shared(), room, || unreachable!()).expect("reload");
        let mut table = table(content);
        table.restore(&file.image.characters);
        table
    }

    fn untouched(folder: &Path) -> impl Fn() + '_ {
        let saved = fs::read(folder.join(COMMITTED)).expect("save");
        move || {
            assert_eq!(fs::read(folder.join(COMMITTED)).expect("save"), saved, "the save is as it was");
            assert!(!folder.join(DRAFT).exists(), "no draft was begun");
        }
    }

    #[test]
    fn a_full_table_declines_a_stranger_until_the_operator_removes_a_character_by_its_fingerprint() {
        let content = content();
        let folder = Scratch::new("operator-removal");
        let before = full_world(folder.path(), &content);
        let listing = list_characters(test_shared(), &content, folder.path()).expect("listing");
        assert_eq!(listing.len(), CAPACITY as usize);
        assert!(listing.iter().all(|row| row.kept_for_good && row.played_s == u64::from(KEEP_AFTER)));
        assert_eq!(listing[7].player, player(7), "in the table's order");

        let mut full = reload(folder.path(), &content);
        assert_eq!(full.create(player(1000), &state(0)), None, "kept characters leave no room");

        let removed =
            remove_character(test_shared(), &content, folder.path(), &player(7).to_string()).expect("removed");
        assert_eq!(removed, listing[7]);
        let mut after = reload(folder.path(), &content);
        assert_eq!(after.find(player(7)), None);
        for n in (0..CAPACITY).filter(|&n| n != 7) {
            let (was, is) = (before.find(player(n)).expect("was"), after.find(player(n)).expect("survives"));
            assert_eq!(after.get(is), before.get(was), "character {n}");
            let (items, hand) = kit_of(n);
            assert_eq!(after.kit(is), Kit { items: &items, wielded_slot: hand }, "the kit of character {n}");
        }
        let list = list_characters(test_shared(), &content, folder.path()).expect("listing");
        assert_eq!(list.len(), CAPACITY as usize - 1);
        assert_eq!(list[..7], listing[..7], "the others keep their order");
        assert_eq!(list[7..], listing[8..]);

        let placed = after.create(player(1000), &state(9));
        let Some(Placed::Added(id)) = placed else { panic!("the freed place: {placed:?}") };
        assert_eq!(after.get(id).played, Play::ZERO, "the newcomer inherits no play");
        assert_eq!(after.kit(id).items, test_shared().items().spawn_kit().items(), "nor kit");
        after.take_up(id, 0, 0);
        assert_eq!(
            after.create(player(1001), &state(0)),
            None,
            "the table is full again of characters none may replace"
        );
    }

    #[test]
    fn a_save_is_rewritten_whole_but_for_the_removed_row() {
        let content = content();
        let folder = Scratch::new("operator-whole");
        full_world(folder.path(), &content);
        let before = the_rest(folder.path(), &content);
        assert_eq!((before.chunks.len(), before.mobs.len(), before.seeds), (1, 1, (3, 4)), "there is more to keep");
        remove_character(test_shared(), &content, folder.path(), &player(0).to_string()).expect("removed");
        assert_eq!(the_rest(folder.path(), &content), before, "chunks, mobs, clock and seeds stay");
    }

    #[test]
    fn a_wrong_or_partial_fingerprint_is_refused_without_a_write() {
        let content = content();
        let folder = Scratch::new("operator-refusal");
        full_world(folder.path(), &content);
        let unchanged = untouched(folder.path());
        let whole = player(7).to_string();
        let stranger = player(900).to_string();
        for text in [&whole[..whole.len() - 1], &whole[..8], "", &stranger] {
            let refused = remove_character(test_shared(), &content, folder.path(), text).expect_err(text);
            assert!(matches!(refused.kind(), ErrorKind::InvalidInput | ErrorKind::NotFound), "{text}: {refused}");
            unchanged();
        }
        assert_eq!(list_characters(test_shared(), &content, folder.path()).expect("listing").len(), 256);
    }

    #[test]
    fn a_world_a_server_holds_refuses_the_operator_without_a_write() {
        let content = content();
        let folder = Scratch::new("operator-locked");
        full_world(folder.path(), &content);
        let unchanged = untouched(folder.path());
        let room =
            Room::new(&content, test_shared().items().spawn_kit().slots(), test_shared().actors().herds(), false);
        let (held, _, _) = WorldFile::open(folder.path(), test_shared(), room, || unreachable!()).expect("the server");
        let whole = player(7).to_string();
        let refused = remove_character(test_shared(), &content, folder.path(), &whole).expect_err("held");
        assert!(refused.to_string().contains("Stop any other world owner first"), "{refused}");
        assert!(list_characters(test_shared(), &content, folder.path()).is_err());
        unchanged();
        drop(held);
        remove_character(test_shared(), &content, folder.path(), &whole).expect("released");
    }

    #[test]
    fn no_saved_world_is_refused_rather_than_created() {
        let content = content();
        let folder = Scratch::new("operator-empty");
        let refused = list_characters(test_shared(), &content, folder.path()).expect_err("no world");
        assert_eq!(refused.kind(), ErrorKind::NotFound);
        let left: Vec<_> = fs::read_dir(folder.path()).expect("folder").collect();
        assert!(left.is_empty(), "no lock, draft or save is left: {left:?}");
        let gone = folder.path().join("gone");
        let refused = list_characters(test_shared(), &content, &gone).expect_err("no folder");
        assert_eq!(refused.kind(), ErrorKind::NotFound);
        assert!(!gone.exists());
    }

    #[test]
    fn character_removal_carries_the_herd_table_next_id_and_mob_herds_intact() {
        use crate::block::{herding_test_options, herding_test_shared};
        use crate::sim::herds::{Herd, HerdId, HerdPos, SearchProgress};
        use std::num::NonZeroU32;

        let shared = herding_test_shared();
        let content = herding_test_options(|content| {
            content.capacity.characters = 4;
            content.players.keep_character_after_s = KEEP_AFTER;
            let herds = content.world.herds.as_mut().expect("herds");
            herds.max_herds = 4;
            herds.max_per_herd = 20;
            herds.max_members = 40;
        })
        .content;
        let folder = Scratch::new("operator-herds");
        let room = Room::new(&content, shared.items().spawn_kit().slots(), shared.actors().herds(), false);
        let (mut file, mut store, mut plants) =
            WorldFile::open(folder.path(), shared, room, || Seeds { terrain: 11, secret: 22 }).expect("create");
        let mut chars = Characters::new(4, u64::from(KEEP_AFTER), content.tick_hz, shared.items().spawn_kit());
        chars.create(player(1), &state(1)).expect("p1");
        chars.create(player(2), &state(2)).expect("p2");
        chars.capture(&mut file.image.characters, 0, |_| None);

        let hunter = shared.actors().kind_number("mork.test:hunter").expect("hunter");
        let steerer = shared.actors().kind_number("mork.test:steerer").expect("steerer");
        let id1 = HerdId::new(NonZeroU32::new(5).expect("non-zero"));
        let id2 = HerdId::new(NonZeroU32::new(12).expect("non-zero"));
        let expected_herds = vec![
            Herd {
                place: HerdPos { x: 1_111_111, z: -2_222_222 },
                home: HerdPos { x: 3_333_333, z: -4_444_444 },
                goal: HerdPos { x: 5_555_555, z: -6_666_666 },
                id: id1,
                trips: 9,
                rest_ticks: 123,
                wait_ticks: 456,
                search: SearchProgress { spot: 78, turn: 9 },
                quiet_ticks: 321,
                folded: 14,
                kind: hunter,
            },
            Herd {
                place: HerdPos { x: -7_777_777, z: 8_888_888 },
                home: HerdPos { x: -9_999_999, z: 10_101_010 },
                goal: HerdPos { x: 11_111_111, z: -12_121_212 },
                id: id2,
                trips: 4,
                rest_ticks: 55,
                wait_ticks: 66,
                search: SearchProgress { spot: 7, turn: 8 },
                quiet_ticks: 99,
                folded: 6,
                kind: steerer,
            },
        ];
        file.image.herds.next_id = NonZeroU32::new(77).expect("non-zero");
        file.image.herds.last_served = Some(id1);
        file.image.herds.rows.extend_from_slice(&expected_herds);
        let expected_mobs = vec![
            SavedMob { kind: hunter, state: state(10), herd: Some(id1) },
            SavedMob { kind: steerer, state: state(14), herd: None },
        ];
        file.image.mobs.extend_from_slice(&expected_mobs);
        file.capture(&mut store, &mut plants, Cut { game_ms: 88, stopped_at: Some(9) });
        file.publish().expect("save");
        drop((file, store, plants));

        remove_character(shared, &content, folder.path(), &player(1).to_string()).expect("remove");

        let (reopened, _, _) = WorldFile::open(folder.path(), shared, room, || unreachable!()).expect("reopen");
        assert_eq!(reopened.image.characters.rows.len(), 1);
        assert_eq!(reopened.image.characters.rows[0].player, player(2));
        assert_eq!(reopened.image.herds.next_id.get(), 77);
        assert_eq!(reopened.image.herds.last_served, Some(id1));
        assert_eq!(reopened.image.herds.rows, expected_herds);
        assert_eq!(reopened.image.mobs, expected_mobs);
    }
}
