//! Slants, posts and panels in the sim: no edit brings a word its ground cannot hold, and a zombie goes over a roof
//! of slants the same way near a player and far from any.

use mork_core::actors::position::MorkPosition;
use mork_core::build::{EditPlan, VoxelEdit};
use mork_core::content::{BashContent, ServerLocal, SharedContent, Toughness};
use mork_core::movement::SKIN;
use mork_core::movement::facets::{self, Cells, Limit};
use mork_core::world::VoxelPos;
use mork_core::world::block::{Facing, MORK_SHAPE_PANEL, MORK_SHAPE_POST, MORK_SHAPE_SLANT, MorkBlock, MorkBlockId};
use mork_core::world::coords::VOXEL_METRES;
use mork_core::world::store::EditError;
use mork_core::world::voxel::{RampMode, Voxel};

use super::FacetGround;
use super::tests::Arena;
use super::{Actor, EditCause, PlanError};
use crate::ServerOptions;
use crate::actors::ActorHandle;
use crate::mobs::{Target, Tier};

/// Adds a slant, a post and a panel to the options' palette, which nothing damages.
fn with_shapes(options: &mut ServerOptions) -> [MorkBlockId; 3] {
    let thin = MorkBlock { opaque: 0, emission: 0, solid: 1, shape: MORK_SHAPE_POST, ramp_length: 0, own_slopes: 0 };
    let shapes =
        [MorkBlock { opaque: 1, shape: MORK_SHAPE_SLANT, ..thin }, thin, MorkBlock { shape: MORK_SHAPE_PANEL, ..thin }];
    shapes.map(|block| {
        let table = &mut options.blocks;
        let id = MorkBlockId::try_from(table.kinds).expect("a small palette");
        table.blocks[usize::from(id)] = block;
        table.kinds += 1;
        table.validate().expect("the shapes are blocks");
        id
    })
}

/// Options of the slate house's set, faceted ground, trimmed to a few chunks, whose zombies see nobody; and the
/// zombie's kind.
pub(super) fn slate_options() -> (ServerOptions, u8) {
    let folder = mork_test_support::content::compiled("trial-slate-house");
    let content = SharedContent::load(&folder).expect("the set loads");
    let ServerLocal { server, ramp_cap, .. } = ServerLocal::load(&folder, &content).expect("the set loads");
    let mut config = server.config();
    config.capacity.players = 2;
    config.capacity.actors = 8;
    config.capacity.characters = 4;
    config.world.max_edited_chunks = 32;
    config.world.generation_threads = 1;
    config.world.sim_reach.horizontal_m = 16;
    config.world.sim_reach.vertical_m = 8;
    config.world.load_ticks = 1;
    let mut options = crate::block::options_of(&content, &config, ramp_cap);
    let mut actors = content.actors().clone();
    let zombie = actors.kinds.get_mut(ZOMBIE).expect("the set has it");
    zombie.sight.as_mut().expect("it sees").range_m = 0.1;
    zombie.hearing = None;
    zombie.bash = Some(BASH);
    options.sight_table = actors.sight_table();
    options.hearing_table = actors.hearing_table();
    options.hunt_table = actors.hunt_table();
    (options, content.actors().kind_number(ZOMBIE).expect("the set has it"))
}

/// How the zombie of `slate_options` beats what stops it, faster than the set's, and what the shapes in its way take.
const BASH: BashContent = BashContent { strength: 10, interval_s: 0.2, windup_s: 0.1 };
const TOUGHNESS: Toughness = Toughness { threshold: 9, durability: 30 };

pub(super) fn arena_of(options: &ServerOptions) -> Arena {
    let mut arena = Arena::on(options, crate::block::Block::allocate(options, &[], &[]));
    // Over whatever the ground has here.
    arena.floor_y = FLOOR;
    arena
}

fn turned(block: MorkBlockId, mode: RampMode) -> Voxel {
    Voxel::new(block, mode).expect("it fits")
}

#[test]
fn no_edit_brings_a_word_the_ground_cannot_hold_wherever_in_a_plan_it_stands() {
    let (mut faceted, _) = slate_options();
    let mut squares = Arena::options(|_| {});
    for (options, holds) in [(&mut faceted, true), (&mut squares, false)] {
        let [slant, post, panel] = with_shapes(options);
        let (cube, ladder) = (options.worldgen.slab, options.worldgen.ladder);
        let mut arena = arena_of(options);
        let _ = arena.add_player(0, 0.0, 0.0);
        arena.settle();
        let (x, z) = arena.centre;
        let [first, second] = [0, 1].map(|dx| VoxelPos::new(x + dx, FLOOR + 1, z));
        let before = [first, second].map(|at| arena.sim.store.voxel(at));

        let faced = Facing::all().map(RampMode::Faced);
        let mut illegal: Vec<Voxel> =
            faced.flat_map(|mode| [0, cube, ladder, post].map(|block| turned(block, mode))).collect();
        illegal.extend([RampMode::Default, RampMode::On(1)].map(|mode| turned(post, mode)));
        for mode in [RampMode::Default, RampMode::Off, RampMode::On(1)] {
            illegal.extend([slant, panel].map(|block| turned(block, mode)));
        }
        let mut legal = vec![turned(post, RampMode::Off)];
        legal.extend(Facing::all().flat_map(|f| [slant, panel].map(|block| turned(block, RampMode::Faced(f)))));
        if !holds {
            illegal.append(&mut legal);
        }

        let sound = turned(cube, RampMode::Off);
        let plan = |edits: &[(VoxelPos, Voxel)]| {
            let mut plan = EditPlan::default();
            for (slot, &(at, voxel)) in plan.edits.iter_mut().zip(edits) {
                *slot = Some(VoxelEdit { at, voxel });
            }
            plan.len = u8::try_from(edits.len()).expect("a short plan");
            plan
        };
        for word in illegal {
            for edits in
                [vec![(first, word)], vec![(first, word), (second, sound)], vec![(first, sound), (second, word)]]
            {
                assert_eq!(
                    arena.sim.apply_edit_plan(&plan(&edits), EditCause::Player, &arena.shared),
                    Err(PlanError::Store(EditError::IllegalWord)),
                    "{edits:?}"
                );
            }
            for cause in [EditCause::Player, EditCause::Desk, EditCause::Bash] {
                assert_eq!(
                    arena.sim.set_voxel(first, word.block(), word.mode(), cause, &arena.shared),
                    Err(EditError::IllegalWord),
                    "{word:?}"
                );
            }
            assert_eq!([first, second].map(|at| arena.sim.store.voxel(at)), before, "{word:?} left something");
        }
        assert_eq!(arena.sim.store.edited_chunks(), 0, "a refused edit takes no room");
        for word in legal {
            let edits = plan(&[(first, sound), (second, word)]);
            arena.sim.apply_edit_plan(&edits, EditCause::Player, &arena.shared).expect("a legal plan");
            assert_eq!(arena.sim.store.voxel(second), word);
            assert_eq!(arena.sim.residency.voxel(second), Some(word));
        }
    }
}

const ZOMBIE: &str = "mork.bestiary:zombie_1";
/// The voxel layer of the platform the roof stands on; its top is a layer higher.
const FLOOR: i32 = 72;
/// Along x, in voxels from the arena's centre: the eaves, the ridge between them, the platform's edge, and where the
/// lower platform ends.
const EAVE: i32 = 4;
const RIDGE: i32 = 8;
const EDGE_AT: i32 = 18;
const END: i32 = 34;
/// How many voxels lower the lower platform lies.
const DROP: i32 = 5;
/// What `f32` metres and the step's units round a height by, at most.
const ROUNDING_M: f32 = 6e-5;
/// Half the platforms' width.
const WIDE: i32 = 4;

/// Two platforms high over the ground, a gable of slants on the upper one.
fn lay_roof(arena: &mut Arena, cube: MorkBlockId, slant: MorkBlockId) {
    let (x, z) = arena.centre;
    let mut lay = |along: i32, y: i32, word: Voxel| {
        for across in -WIDE..WIDE {
            let at = VoxelPos::new(x + along, y, z + across);
            let laid = arena.sim.set_voxel(at, word.block(), word.mode(), EditCause::Desk, &arena.shared);
            assert!(laid.expect("a legal edit").is_some());
        }
    };
    for along in -6..EDGE_AT {
        lay(along, FLOOR, turned(cube, RampMode::Off));
    }
    for along in EDGE_AT..END {
        lay(along, FLOOR - DROP, turned(cube, RampMode::Off));
    }
    let rising = |turns| turned(slant, RampMode::Faced(Facing::of_turns(turns).expect("a quarter turn")));
    for row in 0..RIDGE - EAVE {
        lay(EAVE + row, FLOOR + 1 + row, rising(1));
        lay(2 * RIDGE - EAVE - 1 - row, FLOOR + 1 + row, rising(3));
    }
}

/// The height over the upper platform on which a box of `radius` metres rests `x` metres from the arena's centre.
fn surface(x: f32, radius: f32) -> f32 {
    #[allow(clippy::cast_precision_loss, reason = "a few voxels")]
    let [ridge, rise, edge, drop] = [RIDGE, RIDGE - EAVE, EDGE_AT, DROP].map(|voxels| voxels as f32 * VOXEL_METRES);
    if x - radius >= edge {
        return -drop;
    }
    (rise - ((x - ridge).abs() - radius).max(0.0)).max(0.0)
}

/// Which players' reach the zombie is in.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Player {
    Near,
    Far,
    /// Comes and goes, every that many ticks.
    Comes(u32),
}

/// Where a zombie is after a tick, from the arena's centre and the upper platform's top, and by whom it was moved.
#[derive(Clone, Copy, Debug)]
struct Stood {
    place: [f32; 3],
    grounded: bool,
    /// By the full tier.
    stepped: bool,
}

/// How wide a zombie is and how it moves, and how long a tick is: what tells its two tiers' ways apart.
struct Pace {
    dt: f32,
    radius: f32,
    ground_acceleration: f32,
    walk_speed: f32,
    air_acceleration: f32,
    gravity: f32,
}

/// Sends a zombie over the roof and off the platform's edge; where it was after each tick.
fn sent_over(player: Player) -> (Vec<Stood>, Pace) {
    let (options, kind) = slate_options();
    let slant = MorkBlockId::try_from(
        (0..options.blocks.kinds as usize)
            .find(|&id| options.blocks.blocks[id].shape == MORK_SHAPE_SLANT)
            .expect("the set has a slant"),
    )
    .expect("a block");
    let mut arena = arena_of(&options);
    lay_roof(&mut arena, options.worldgen.slab, slant);
    #[allow(clippy::cast_precision_loss, reason = "a few voxels")]
    let along = |voxels: i32| voxels as f32 * VOXEL_METRES;
    let mut origin = arena.standing_at(0.0, 0.0).position;
    // The low corner of its voxel, on the platform's top.
    origin.offset = [origin.offset[0] - VOXEL_METRES / 2.0, origin.offset[1] - SKIN, origin.offset[2]];
    let close = origin.moved([along(RIDGE), 3.0, -6.0]).expect("in the world");
    let away = origin.moved([600.0, 0.0, 0.0]).expect("in the world");
    let watcher = arena.add_player(0, 0.0, 0.0);
    let put = |arena: &mut Arena, near: bool| {
        let state = &mut arena.sim.actors.get_mut(watcher).expect("player").state;
        (state.position, state.velocity) = (if near { close } else { away }, [0.0; 3]);
    };
    put(&mut arena, player != Player::Far);
    arena.settle();

    let (x, z) = arena.centre;
    let mob = arena.sim.spawn_mob(&arena.shared, kind, x, z, 0.0).expect("room for it").handle;
    let mut start = arena.standing_at(-1.0, 0.0);
    start.grounded = true;
    arena.sim.actors.get_mut(mob).expect("mob").state = start;
    let goal = origin.moved([along(END - 4), -along(DROP), 0.0]).expect("in the world");
    let quarry = Actor::new(arena.shared.options.habitus_table.player_kind(), start);
    let quarry = arena.sim.actors.spawn(quarry).expect("room for it");
    arena.sim.actors.get_mut(quarry).expect("quarry").state.position = goal;
    let target = Target { handle: quarry, last_seen: goal, ticks_unseen: 0 };
    arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target = Some(target);

    let habitus = options.habitus_table.of(kind).expect("a kind");
    let radius = habitus.radius;
    let kinds = Pace {
        dt: arena.sim.step_seconds,
        radius,
        ground_acceleration: habitus.ground_acceleration,
        walk_speed: habitus.walk_speed,
        air_acceleration: habitus.air_acceleration,
        gravity: habitus.gravity,
    };
    let mut places = Vec::new();
    let mut tiers = [0; 2];
    let mut last = position(&arena, mob);
    for tick in 0..900 {
        let near = match player {
            Player::Near => true,
            Player::Far => false,
            Player::Comes(every) => tick / every % 2 == 0,
        };
        put(&mut arena, near);
        arena.step_tick();
        let state = arena.sim.actors.get(mob).expect("mob").state;
        let place = origin.to(&state.position);
        let [x, y, _] = place;
        let tier = arena.sim.mobs.get(mob).expect("mob").tier;
        tiers[usize::from(tier == Tier::Full)] += 1;
        let [stepped, ..] = last.to(&state.position);
        assert!(stepped >= -1e-3, "{player:?}, tick {tick}: sent back {stepped} m by a change of tier");
        last = state.position;
        if state.grounded {
            let expected = surface(x, radius);
            assert!(
                (y - expected).abs() < ROUNDING_M,
                "{player:?}, {tier:?}, tick {tick}: at {x}, {y} up, the roof {expected}"
            );
        }
        places.push(Stood { place, grounded: state.grounded, stepped: tier == Tier::Full });
    }
    match player {
        Player::Near => assert!(tiers[0] <= 2, "near a player it is stepped once it is asked about: {tiers:?}"),
        Player::Far => assert_eq!(tiers[1], 0, "far from any it is never stepped"),
        Player::Comes(_) => assert!(tiers.iter().all(|&ticks| ticks > 30), "in both tiers for a while: {tiers:?}"),
    }
    (places, kinds)
}

fn position(arena: &Arena, mob: ActorHandle) -> MorkPosition {
    arena.sim.actors.get(mob).expect("mob").state.position
}

#[test]
fn a_zombie_goes_over_a_roof_and_off_an_edge_the_same_near_a_player_and_far_from_any() {
    let [near, far, comes] = [Player::Near, Player::Far, Player::Comes(45)].map(sent_over);
    let (near, pace) = near;
    let end = near.last().expect("places").place[0];
    for (player, places) in [(Player::Near, &near), (Player::Far, &far.0), (Player::Comes(45), &comes.0)] {
        let highest = places.iter().map(|stood| stood.place[1]).fold(f32::MIN, f32::max);
        #[allow(clippy::cast_precision_loss, reason = "a few voxels")]
        let ridge = (RIDGE - EAVE) as f32 * VOXEL_METRES;
        assert!((highest - ridge).abs() < 1e-3, "{player:?}: over the ridge, not to {highest}");
        let [x, y, _] = places.last().expect("places").place;
        // Each stops where it first is within the hunt's `arrive_m` of the goal, which its last stride may pass by some.
        assert!(y < 0.0 && (x - end).abs() < 0.25, "{player:?}: ended at {x}, {y} up, and near a player at {end}");
        assert!(places.iter().all(|stood| stood.place[2].abs() < 1e-4), "{player:?}: straight on");
    }
    goes_as_its_tiers_say(&near, &near, &pace);
    goes_as_its_tiers_say(&near, &far.0, &pace);
    goes_as_its_tiers_say(&near, &comes.0, &pace);
    // Taken over in the fall, by the reduced tier and from it; a body that falls is given to the full tier once it lands.
    for (every, falls_by) in [(37, [true, true]), (55, [false, true])] {
        let (places, _) = sent_over(Player::Comes(every));
        goes_as_its_tiers_say(&near, &places, &pace);
        let falling = || places[2..].iter().filter(|stood| !stood.grounded);
        assert_eq!([true, false].map(|full| falling().any(|stood| stood.stepped == full)), falls_by, "every {every}");
    }
}

/// Rounding of places summed over a way, in metres.
const SUMMED_M: f32 = 2e-3;

/// A zombie is tick for tick where one is that the full tier steps all the way, in the air as on the ground, but for what
/// the reduced tier says of it:
/// - taken over on the ground, it starts from rest;
/// - nobody steers it in the air, so that it slows;
/// - its first tick over an edge gives it no speed down yet.
///
/// What speed it has lost it regains on the ground as fast as any walker does.
fn goes_as_its_tiers_say(near: &[Stood], other: &[Stood], pace: &Pace) {
    let square = pace.dt * pace.dt;
    #[allow(clippy::cast_precision_loss, reason = "a few voxels")]
    let bottom = -DROP as f32 * VOXEL_METRES;
    let stop = near.iter().position(|stood| stood.place[0] >= near[near.len() - 1].place[0] - 0.5).expect("it arrives");
    // How far behind it is, and how much farther each tick leaves it.
    let (mut behind, mut slower) = (0.0, 0.0);
    // The ticks since it went over the edge, and whether by the reduced tier; none on the ground.
    let mut fall: Option<(u16, bool)> = None;
    let mut landed_at = 0;
    // The first tick is a fall of the skin it is put down by.
    for tick in 2..stop {
        let now = &other[tick];
        match fall {
            Some(_) if !now.stepped => slower += pace.air_acceleration * square,
            Some(_) => {}
            None => {
                if other[tick - 1].stepped && !now.stepped {
                    slower = pace.walk_speed * pace.dt;
                }
                slower = (slower - pace.ground_acceleration * square).max(0.0);
            }
        }
        behind += slower;
        let is_over = surface(now.place[0], pace.radius) < 0.0;
        fall = match fall {
            Some((ticks, reduced)) => Some((ticks + 1, reduced)),
            None => (is_over && landed_at == 0).then_some((1, !now.stepped)),
        };
        let mut height = surface(now.place[0], pace.radius);
        if let Some((ticks, reduced)) = fall {
            let ticks = f32::from(ticks);
            let units = ticks * (ticks + 1.0) / 2.0 - if reduced { ticks - 1.0 } else { 0.0 };
            height = (-pace.gravity * square * units).max(bottom);
            if height <= bottom {
                (fall, landed_at) = (None, tick);
            }
        }
        let [lost, ..] = apart(&near[tick], now);
        assert!((lost - behind).abs() < SUMMED_M, "tick {tick}: {lost} m behind, not {behind}: {now:?}");
        assert!((now.place[1] - height).abs() < SUMMED_M, "tick {tick}: not {height} up: {now:?}");
        assert_eq!(now.grounded, fall.is_none(), "tick {tick}: {now:?}");
    }
    assert!(landed_at > 0, "it went over the edge");
}

/// How far `one` is ahead of `other` along x, over it, and beside it.
fn apart(one: &Stood, other: &Stood) -> [f32; 3] {
    std::array::from_fn(|axis| one.place[axis] - other.place[axis])
}

/// A wall of `word` across the platform between a zombie and its quarry: how many of its blocks went before the zombie
/// was past it. Only what stands in its way is beaten, which is as high as the wall is and `in_way` across it, in voxels
/// from the zombie's.
fn broken_through(name: &str, in_way: &[i32], word_of: impl Fn([MorkBlockId; 3]) -> Voxel) -> usize {
    /// Where the wall stands, in voxels along x from the arena's centre, and how high it is.
    const AT: i32 = 4;
    const HIGH: i32 = 4;
    let (mut options, kind) = slate_options();
    let shapes = with_shapes(&mut options);
    for shape in shapes {
        options.toughness[usize::from(shape)] = Some(TOUGHNESS);
    }
    let word = word_of(shapes);
    let mut arena = arena_of(&options);
    let watcher = arena.add_player(0, 0.0, 6.0);
    let held = arena.sim.actors.get(watcher).expect("player").state;
    arena.settle();
    let (x, z) = arena.centre;
    let lay = |arena: &mut Arena, along: i32, y: i32, word: Voxel| {
        for across in -WIDE..WIDE {
            let at = VoxelPos::new(x + along, y, z + across);
            let laid = arena.sim.set_voxel(at, word.block(), word.mode(), EditCause::Desk, &arena.shared);
            assert!(laid.expect("a legal edit").is_some());
        }
    };
    for along in -6..EDGE_AT {
        lay(&mut arena, along, FLOOR, turned(options.worldgen.slab, RampMode::Off));
    }
    for up in 1..=HIGH {
        lay(&mut arena, AT, FLOOR + up, word);
    }
    let gone = |arena: &Arena| -> Vec<[i32; 2]> {
        let places = (1..=HIGH).flat_map(|up| (-WIDE..WIDE).map(move |across| [across, up]));
        places
            .filter(|&[across, up]| arena.sim.store.voxel(VoxelPos::new(x + AT, FLOOR + up, z + across)) != word)
            .collect()
    };

    let mob = arena.sim.spawn_mob(&arena.shared, kind, x, z, 0.0).expect("room for it").handle;
    let mut start = arena.standing_at(-1.0, 0.0);
    start.grounded = true;
    arena.sim.actors.get_mut(mob).expect("mob").state = start;
    let goal = start.position.moved([5.0, 0.0, 0.0]).expect("in the world");
    let quarry = Actor::new(arena.shared.options.habitus_table.player_kind(), start);
    let quarry = arena.sim.actors.spawn(quarry).expect("room for it");
    arena.sim.actors.get_mut(quarry).expect("quarry").state.position = goal;
    let target = Target { handle: quarry, last_seen: goal, ticks_unseen: 0 };
    arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target = Some(target);

    let habitus = *options.habitus_table.of(kind).expect("a kind");
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);
    #[allow(clippy::cast_precision_loss, reason = "a few voxels")]
    let past = (AT + 1) as f32 * VOXEL_METRES + 1.0;
    let through = (0..1200).any(|tick| {
        // Held where it is, so that the ground about the zombie is.
        arena.sim.actors.get_mut(watcher).expect("player").state = held;
        arena.step_tick();
        let at = position(&arena, mob);
        let sim = &arena.sim;
        let ground = FacetGround::new(&sim.residency, &sim.store, sim.plants.as_deref(), &sim.plant_removals);
        let inside = facets::overlaps_solid(&mut cells, &habitus, &at, &ground);
        assert!(!inside, "{name}, tick {tick}: in a block at {at:?}");
        let bashing = arena.sim.bashing.as_ref().expect("it bashes");
        for beaten in bashing.damage.damaged(arena.sim.ran) {
            let is_in_way = beaten.x == x + AT && beaten.y > FLOOR && in_way.contains(&(beaten.z - z));
            assert!(is_in_way, "{name}, tick {tick}: beats {beaten:?}, which is not in its way");
        }
        start.position.to(&at)[0] > past
    });
    assert!(through, "{name}: held at {:?}", position(&arena, mob));
    let floor = VoxelPos::new(x + AT, FLOOR, z);
    assert_eq!(arena.sim.store.voxel(floor).block(), options.worldgen.slab, "{name}: the floor stands");
    let gone = gone(&arena);
    assert!(gone.iter().all(|[across, _]| in_way.contains(across)), "{name}: gone, as across and up: {gone:?}");
    gone.len()
}

/// A zombie beats what shape is in its way, from whichever side, until it fits through, and nothing else.
#[test]
fn a_zombie_breaks_through_a_wall_of_slants_posts_or_panels() {
    let facing = |turns| RampMode::Faced(Facing::of_turns(turns).expect("a quarter turn"));
    // With which of a course are in its way: its box is 70 cm wide and stands with its middle in a voxel's, so it goes
    // between the posts to either side of one.
    let whole = [-1, 0, 1].as_slice();
    for (name, shape, mode, in_way) in [
        ("the backs of slants", 0, facing(3), whole),
        ("the slopes of slants", 0, facing(1), whole),
        ("the sides of slants", 0, facing(0), whole),
        ("posts", 1, RampMode::Off, &[0]),
        ("panels on its side", 2, facing(3), whole),
        ("panels on the far side", 2, facing(1), whole),
        ("panels end on", 2, facing(2), &[0, 1]),
    ] {
        let gone = broken_through(name, in_way, |shapes| turned(shapes[shape], mode));
        assert!((1..=in_way.len() * 4).contains(&gone), "{name}: {gone} blocks are gone");
    }
}
