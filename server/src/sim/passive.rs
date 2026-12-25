//! Mobs of a kind that does not hunt: each mechanism content may leave out is absent from the mob, which does
//! nothing that mechanism would have done.
use mork_core::content::{
    HearingContent, KindContent, MobSpawn, MobSpawnContent, ServerLocal, SightContent, WanderContent,
};
use mork_core::world::coords::VOXEL_METRES;
use mork_test_support::Scratch;

use super::tests::*;
use super::*;
use crate::block::{Block, test_options, test_shared};
use crate::mobs::{Mob, WanderPhase};
use crate::storage::{Cut, Room, Seeds, WorldFile};

/// The test kind with a body and no mechanism, which each course gives what it needs.
const CRAWLER: &str = "mork.test:crawler";
const HUNTER: &str = "mork.test:hunter";
const NAVIGATOR: &str = "mork.test:navigator";

const RADIUS_M: f32 = 4.0;
/// Ticks in which a mob that wanders has paused and walked.
const WANDERS_WITHIN: u32 = 600;

fn wander() -> WanderContent {
    WanderContent { pace_m_per_s: 0.8, pause_min_s: 1.0, pause_max_s: 2.0, radius_m: RADIUS_M }
}

fn wanderers(options: &mut crate::ServerOptions) {
    customize_kinds(options, [(CRAWLER, |kind: &mut KindContent| kind.wander = Some(wander()))]);
}

fn number(key: &str) -> u8 {
    test_shared().actors().kind_number(key).expect("a test kind")
}

/// Spawns a mob of `key` as the sim's own spawn does, `dx`, `dz` metres from the arena's centre.
#[allow(clippy::cast_possible_truncation)] // metres within the arena
fn spawn(arena: &mut Arena, key: &str, dx: f32, dz: f32) -> ActorHandle {
    let voxel = |at: i32, metres: f32| at + (metres / VOXEL_METRES).round() as i32;
    let (x, z) = (voxel(arena.centre.0, dx), voxel(arena.centre.1, dz));
    arena.sim.spawn_mob(&arena.shared, number(key), x, z, 0.0).expect("the kind may be a mob").handle
}

fn mob(arena: &Arena, handle: ActorHandle) -> Mob {
    *arena.sim.mobs.get(handle).expect("a mob")
}

fn state(arena: &Arena, handle: ActorHandle) -> ActorState {
    arena.sim.actors.get(handle).expect("an actor").state
}

fn flat_metres(from: &MorkPosition, to: &MorkPosition) -> f32 {
    let [x, _, z] = from.to(to);
    x.hypot(z)
}

/// Steps until `handle` is more than `metres` from `from` over the ground, which it must be in time.
fn walks_off(arena: &mut Arena, handle: ActorHandle, from: MorkPosition, metres: f32) {
    for _ in 0..WANDERS_WITHIN {
        arena.step_tick();
        if flat_metres(&from, &state(arena, handle).position) > metres {
            return;
        }
    }
    panic!("the mob did not walk off");
}

#[test]
fn a_kind_that_only_wanders_is_spawned_wanders_and_does_no_perception_work() {
    let mut arena = Arena::open_with(wanderers);
    let player = arena.add_player(0, 3.0, 0.0);
    arena.settle();
    let handle = spawn(&mut arena, CRAWLER, -2.0, 0.0);
    let made = mob(&arena, handle);
    assert!(made.sight.is_none() && made.hunt.is_none() && made.wander.is_some(), "{made:?}");
    let home = state(&arena, handle).position;
    let before = arena.stats();

    let (mut walked, mut farthest) = (false, 0.0_f32);
    for _ in 0..WANDERS_WITHIN {
        arena.step_tick();
        let mob = mob(&arena, handle);
        walked |= matches!(mob.wander.expect("it wanders").phase, WanderPhase::Walking { .. });
        farthest = farthest.max(flat_metres(&home, &state(&arena, handle).position));
        assert_eq!((mob.target(), arena.headed(handle)), (None, false));
    }
    assert!(walked && farthest > 0.5, "it walked: {farthest} m");
    assert!(farthest <= RADIUS_M, "it kept to its radius: {farthest} m");

    let after = arena.stats();
    assert_eq!(after.hunt, before.hunt, "no hunt tick and no target lit");
    assert_eq!((after.world_light_floods, after.world_light_reuses), (0, 0));
    assert_eq!((after.mobs_hunting, after.mobs_woken_by_hearing), (0, 0));
    assert_eq!(arena.sim.perception(handle, player).state, PerceptionState::NotEvaluated);
}

/// The wanderer takes the slot before the hunter's, so the sim steps it first; in the run without it, it is gone
/// before the hunter is spawned, which therefore has the same handle.
#[test]
fn a_hunter_beside_a_wanderer_hunts_as_it_does_without_it() {
    let run = |beside: bool| {
        let mut arena = Arena::open_with(wanderers);
        let player = arena.add_player(0, 6.0, 0.0);
        arena.settle();
        let wanderer = spawn(&mut arena, CRAWLER, 0.0, 4.0);
        if !beside {
            arena.sim.despawn_mob(wanderer).expect("it was there");
        }
        let hunter = spawn(&mut arena, HUNTER, -4.0, 0.0);
        assert!(wanderer.id < hunter.id);
        let trace: Vec<_> = (0..100)
            .map(|_| {
                arena.step_tick();
                let stats = arena.stats();
                let told = (state(&arena, hunter), mob(&arena, hunter).target(), state(&arena, player));
                (told, stats.hunt, stats.mobs_hunting, stats.world_light_floods, stats.world_light_reuses)
            })
            .collect();
        (hunter, trace)
    };
    let (alone, beside) = (run(false), run(true));
    let last = alone.1.last().expect("ticks");
    assert!(last.1.perception_lights > 0 && last.2 > 0, "the hunter looked and chased");
    assert_eq!(beside, alone);
}

/// The world file at `folder` and the arena of the world in it, a new world's floor laid.
fn open_world(folder: &std::path::Path, options: &crate::ServerOptions, spawns: &[MobSpawn]) -> (WorldFile, Arena) {
    let room = Room::new(&options.content, options.spawn_kit.slots(), options.herd_table.any());
    let (file, store) = WorldFile::open(folder, test_shared(), room, || Seeds {
        terrain: options.content.world.terrain_seed,
        secret: options.secret_seed,
    })
    .expect("open");
    let block =
        Block::from_world(options, &[], spawns, &[], store, (!file.created).then_some(&file.image)).expect("block");
    let mut arena = Arena::on(options, block);
    if file.created {
        arena.edit_floor();
    }
    (file, arena)
}

fn save(mut file: WorldFile, mut arena: Arena) {
    arena.sim.capture(&mut file, 0, Cut::default());
    file.publish().expect("save");
}

fn only_mob(arena: &Arena) -> ActorHandle {
    assert_eq!(arena.sim.mobs.count(), 1);
    let mobs = arena.sim.actors.iter().map(|(handle, _)| handle);
    mobs.into_iter().find(|handle| arena.sim.mobs.is_mob(handle.id)).expect("a mob")
}

fn options_with(customize: impl FnOnce(&mut crate::ServerOptions)) -> crate::ServerOptions {
    let mut options = test_options(|content| content.players.spawn_spacing_voxels = 0);
    customize(&mut options);
    options
}

#[test]
fn a_wanderer_saved_and_loaded_wanders_on() {
    let folder = Scratch::new("passive-saved");
    let options = options_with(wanderers);
    let (file, mut arena) = open_world(folder.path(), &options, &[]);
    let player = arena.add_player(0, 3.0, 0.0);
    arena.settle();
    let handle = spawn(&mut arena, CRAWLER, -2.0, 0.0);
    let spawned_at = state(&arena, handle).position;
    walks_off(&mut arena, handle, spawned_at, 0.5);
    arena.sim.actors.despawn(player);
    arena.sim.clients[0].actor = None;
    let saved = state(&arena, handle);
    save(file, arena);

    let (_file, mut arena) = open_world(folder.path(), &options, &[]);
    let handle = only_mob(&arena);
    let loaded = mob(&arena, handle);
    assert!(loaded.sight.is_none() && loaded.hunt.is_none() && loaded.wander.is_some(), "{loaded:?}");
    assert_eq!(state(&arena, handle), saved);
    arena.add_player(0, 3.0, 0.0);
    arena.settle();
    walks_off(&mut arena, handle, saved.position, 0.5);
}

#[test]
fn a_wanderer_in_the_air_beyond_held_ground_falls_and_comes_back_to_the_full_tier() {
    let mut arena = Arena::open_with(wanderers);
    let player = arena.add_player(0, 0.0, 0.0);
    arena.settle();
    let handle = spawn(&mut arena, CRAWLER, 2.0, 0.0);
    let floor = state(&arena, handle).position;
    arena.sim.actors.despawn(player);
    arena.sim.clients[0].actor = None;
    let raised = &mut arena.sim.actors.get_mut(handle).expect("an actor").state;
    (raised.position, raised.grounded) = (floor.moved([0.0, 3.0, 0.0]).expect("in the world"), false);

    let mut fell = false;
    for _ in 0..WANDERS_WITHIN {
        arena.step_tick();
        fell |= matches!(mob(&arena, handle).tier, Tier::Falling(_));
        if fell && state(&arena, handle).grounded {
            break;
        }
    }
    let landed = state(&arena, handle);
    assert!(fell && landed.grounded, "it fell in the reduced tier: {landed:?}");
    assert!(floor.to(&landed.position)[1].abs() < 0.01, "onto the floor: {landed:?}");
    assert!(arena.stats().mob_falls > 0);
    arena.step_tick();
    assert!(matches!(mob(&arena, handle).tier, Tier::Standing { .. }), "no player, so it stands");

    let promotions = arena.stats().mob_promotions;
    arena.add_player(0, 0.0, 0.0);
    arena.settle();
    walks_off(&mut arena, handle, landed.position, 0.5);
    assert_eq!(mob(&arena, handle).tier, Tier::Full);
    assert_eq!(arena.stats().mob_promotions, promotions + 1);
}

/// Which of the optional mechanisms a kind has, a bit for each.
#[derive(Clone, Copy, PartialEq)]
struct Has(u8);

const SIGHT: Has = Has(1);
const HUNT: Has = Has(2);
const NAVIGATION: Has = Has(4);
const HEARING: Has = Has(8);
const WANDER: Has = Has(16);
const MECHANISMS: [(Has, &str); 5] =
    [(SIGHT, "sight"), (HUNT, "hunt"), (NAVIGATION, "navigation"), (HEARING, "hearing"), (WANDER, "wander")];

impl std::fmt::Debug for Has {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(MECHANISMS.iter().filter(|(one, _)| self.has(*one)).map(|(_, name)| name)).finish()
    }
}

impl Has {
    fn every() -> impl Iterator<Item = Self> {
        (0..1 << MECHANISMS.len()).map(Self)
    }

    fn has(self, one: Self) -> bool {
        self.0 & one.0 != 0
    }

    fn of(self, kind: &mut KindContent) {
        let kinds = &test_shared().actors().kinds;
        let sight: Option<SightContent> = kinds[HUNTER].sight;
        kind.sight = sight.filter(|_| self.has(SIGHT));
        kind.hunt = kinds[HUNTER].hunt.filter(|_| self.has(HUNT));
        kind.navigation = kinds[NAVIGATOR].navigation.filter(|_| self.has(NAVIGATION));
        kind.hearing = self.has(HEARING).then_some(HearingContent { range_scale: 1.0 });
        kind.wander = self.has(WANDER).then(wander);
    }

    /// The test crawler's mob has a part for each of these.
    fn assert_parts(self, mob: &Mob) {
        let parts = (mob.sight.is_some(), mob.hunt.is_some(), mob.wander.is_some());
        assert_eq!(parts, (self.has(SIGHT), self.has(HUNT), self.has(WANDER)), "{self:?}");
    }
}

/// A combination content accepts is placed by the world's content, by the sim's spawn and from the saved world,
/// and does what its mechanisms do and nothing else: with a player in sight, it is looked through where it sees,
/// chases where it hunts, and moves where it chases or wanders.
#[test]
fn every_combination_content_accepts_is_placed_stepped_and_saved() {
    let mut accepted = 0;
    for has in Has::every() {
        let mut actors = test_shared().actors().clone();
        let kind = actors.kinds.get_mut(CRAWLER).expect("a test kind");
        has.of(kind);
        let valid = kind.validate();
        let (sees, hunts) = (has.has(SIGHT), has.has(HUNT));
        let needs_hunt = has.has(NAVIGATION) || has.has(HEARING);
        assert_eq!(valid.is_ok(), (sees || !hunts) && (hunts || !needs_hunt), "{has:?}: {valid:?}");
        if valid.is_err() {
            continue;
        }
        accepted += 1;

        let options = options_with(|options| {
            customize_kinds(options, [(CRAWLER, |kind: &mut KindContent| has.of(kind))]);
        });
        let folder = mork_test_support::content::compiled("test");
        let mut server = ServerLocal::load(&folder, test_shared()).expect("the test content loads").server;
        let (x, z) = (options.content.players.spawn_x + 6, options.content.players.spawn_z);
        let placed = MobSpawnContent { kind: CRAWLER.to_owned(), x, z, heading_deg: 0.0 };
        server.world.mobs = [("mork.test:placed".to_owned(), placed)].into();
        let spawns = server.resolve_mob_spawns(&actors).unwrap_or_else(|why| panic!("{has:?}: {why}"));

        let scratch = Scratch::new("passive-kinds");
        let (file, mut arena) = open_world(scratch.path(), &options, &spawns);
        let from_content = only_mob(&arena);
        has.assert_parts(&mob(&arena, from_content));
        arena.sim.despawn_mob(from_content).expect("it was there");

        let player = arena.add_player(0, 4.0, 0.0);
        arena.settle();
        let handle = spawn(&mut arena, CRAWLER, -2.0, 0.0);
        has.assert_parts(&mob(&arena, handle));
        // It faces the player, so that a look it takes finds them.
        arena.sim.actors.get_mut(handle).expect("an actor").state.yaw = 16384;
        let (from, before) = (state(&arena, handle).position, arena.stats());
        let (mut moved, mut chased) = (false, false);
        for _ in 0..WANDERS_WITHIN / 2 {
            arena.step_tick();
            moved |= flat_metres(&from, &state(&arena, handle).position) > 0.2;
            chased |= mob(&arena, handle).target().is_some();
        }
        let after = arena.stats();
        let counted = after.hunt.since(before.hunt);
        assert_eq!((counted.hunt_ticks > 0, counted.perception_lights > 0), (sees, sees), "{has:?}");
        assert_eq!((chased, after.mobs_hunting > 0), (hunts, hunts), "{has:?}");
        assert_eq!(moved, hunts || has.has(WANDER), "{has:?}");

        arena.sim.actors.despawn(player);
        arena.sim.clients[0].actor = None;
        save(file, arena);
        let (_file, arena) = open_world(scratch.path(), &options, &[]);
        has.assert_parts(&mob(&arena, only_mob(&arena)));
    }
    assert_eq!(accepted, 12);
}
