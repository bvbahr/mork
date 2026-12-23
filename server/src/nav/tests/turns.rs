//! What a follower's lookup answers, the ground it has built for itself, and whose turn a build is (DESIGN.md, A field
//! stops at its followers), over fields built whole.

use std::mem::size_of;

use mork_core::actors::position::MorkPosition;
use mork_core::content::MorkHabitus;
use mork_core::world::ChunkPos;

use super::goals::{FEET, Land, at};
use super::{habitus_of, zombie, zombie_class};
use crate::actors::ActorHandle;
use crate::nav::routes::Looked;
use crate::nav::{BodyClass, CellRef, Heading, Plan, Routes, Want};

/// Hunters that stand still, by actor id: where each remembers its player, and where it stands.
pub(super) struct Chase {
    pub(super) land: Land,
    pub(super) routes: Routes,
    pub(super) hunters: Vec<Option<(MorkPosition, MorkPosition)>>,
    /// Whom each hunts, by the slot of an actor.
    pub(super) targets: Vec<u16>,
    /// Each one's kind: the classes are numbered as their bodies are given.
    pub(super) kinds: Vec<u8>,
    pub(super) tick: u64,
}

impl Chase {
    pub(super) fn new(class: BodyClass, land: Land, hunters: usize) -> Self {
        Self::of_classes(&[class], land, hunters)
    }

    pub(super) fn of_classes(classes: &[BodyClass], land: Land, hunters: usize) -> Self {
        let plan = Plan::of_bodies(classes, land.places.len());
        let mut chase = Self {
            routes: Routes::new(&plan, hunters),
            land,
            hunters: vec![None; hunters],
            targets: vec![0; hunters],
            kinds: vec![0; hunters],
            tick: 0,
        };
        // The places are seen to hold their chunks.
        chase.tick();
        chase
    }

    pub(super) fn flat(hunters: usize) -> Self {
        Self::new(zombie_class(), Land::of([5, 2, 5]), hunters)
    }

    pub(super) fn tick(&mut self) {
        self.tick += 1;
        let (hunters, targets, kinds) = (&self.hunters, &self.targets, &self.kinds);
        self.routes.find_goals(&self.land, self.tick, |id| {
            let target = ActorHandle { id: targets[id], generation: 1 };
            hunters[id].map(|(place, at)| Want { kind: kinds[id], target, place, at })
        });
        self.routes.build(&self.land);
    }

    /// The heading of hunter `id` from where it stands, asked as a mob's step asks it: ahead of the tick's build.
    pub(super) fn heading(&mut self, id: usize) -> Heading {
        let (_, stands) = self.hunters[id].expect("a hunter");
        self.routes.heading(id, self.kinds[id], &stands, &self.land)
    }

    pub(super) fn goal(&self, place: &MorkPosition) -> CellRef {
        self.routes.fresh_goal(&self.land, 0, place).expect("the ground has a cell there")
    }

    /// Whether hunter `id` has a route to its own goal.
    pub(super) fn has_its_own(&self, id: usize) -> bool {
        self.routes.goal_of(id).is_some() && self.routes.goal_of(id) == self.routes.route_goal_of(id)
    }

    /// Ticks until hunter `id` has a route to its own goal.
    pub(super) fn serve(&mut self, id: usize) {
        for _ in 0..500 {
            if self.has_its_own(id) {
                return;
            }
            self.tick();
        }
        panic!("hunter {id} has no route to its goal");
    }

    /// Ticks until the build in hand is another goal's than `goal`, or none.
    pub(super) fn finish(&mut self, goal: CellRef) {
        for _ in 0..5000 {
            if self.routes.building() != Some(goal) {
                return;
            }
            self.tick();
        }
        panic!("the build does not end");
    }
}

/// Where a hunter stands, about voxel (`x`, `z`) on the ground.
pub(super) fn on_ground(x: f32, z: f32) -> MorkPosition {
    at(x, FEET, z)
}

/// The box of a field for a goal in chunk (2, 2, 2) is chunks 1 to 3: voxels 16 to 63 on each axis.
#[test]
fn a_heading_finds_the_same_cell_whatever_other_fields_have_built() {
    // A platform under the goal, one under the box's top chunk, and one in the chunk over the box.
    let mut land = Land::of([5, 5, 5]);
    for z in 0..80 {
        for x in 0..80 {
            for y in [35, 50, 67] {
                land.edits.insert([x, y, z], true);
            }
        }
    }
    let mut chase = Chase::new(zombie_class(), land, 2);
    let goal = at(40.5, 36.0, 40.5);
    chase.hunters[0] = Some((goal, at(44.5, 36.0, 40.5)));
    // The second stands on the middle platform, which no route from the goal's reaches: its field is searched over
    // its whole box.
    chase.hunters[1] = Some((goal, at(40.5, 51.0, 40.5)));
    chase.serve(0);

    // The nearest anchor is just outside one face of the box, then the other, and then the chunk under the box's
    // lowest layer holds the only ground, and a layer over the top holds ground of its own.
    let cases = [
        ("+x", at(63.9, 36.0, 40.5), true),
        ("-x", at(15.9, 36.0, 40.5), true),
        ("+z", at(40.5, 36.0, 63.9), true),
        ("-z", at(40.5, 36.0, 15.9), true),
        ("over the box", at(40.5, 68.0, 40.5), true),
        ("under the box", at(40.5, 20.0, 40.5), false),
    ];
    let before: Vec<(Looked, Heading)> = cases
        .iter()
        .map(|(_, stands, _)| {
            // What the one who stands there asks for is built, and nothing else.
            chase.routes.answer_for(0, stands, &chase.land);
            (chase.routes.looked(0, stands, &chase.land), chase.routes.heading(0, 0, stands, &chase.land))
        })
        .collect();
    chase.routes.build_every_graph(&chase.land);
    for ((face, stands, has_a_cell), (cell, heading)) in cases.iter().zip(before) {
        assert_eq!(chase.routes.looked(0, stands, &chase.land), cell, "{face}");
        assert_eq!(chase.routes.heading(0, 0, stands, &chase.land), heading, "{face}");
        let found = match cell {
            Looked::Cell(found) => {
                let inside = |axis: i32| (1..=3).contains(&axis);
                assert!(inside(found.chunk.x) && inside(found.chunk.y) && inside(found.chunk.z), "{face}: {found:?}");
                true
            }
            Looked::Nowhere => false,
            Looked::NotBuilt(chunk) => panic!("{face}: {chunk:?} is not built"),
        };
        assert_eq!(found, *has_a_cell, "{face}: {cell:?}");
    }
}

/// A body no wider than a voxel, so that it stands in the cell of its own column alone.
pub(super) fn narrow() -> BodyClass {
    let habitus: MorkHabitus = habitus_of(0.2, 1.7, zombie().step_height);
    BodyClass { habitus, ..zombie_class() }
}

/// The edge of a shelf that rests in the chunk over the ground's, `hunters` hunters there with nothing under their
/// centres: a lookup from it finds the ground far below, once it knows that the shelf's own layer has no cell. Beside
/// them the player's place, and the edge itself.
pub(super) fn on_a_shelf(hunters: usize) -> (Chase, MorkPosition, MorkPosition) {
    let mut land = Land::of([5, 2, 5]);
    for z in 20..=28 {
        for x in 21..=26 {
            land.edits.insert([x, 19, z], true);
        }
    }
    (Chase::new(narrow(), land, hunters), on_ground(8.5, 24.5), at(20.9, 20.0, 24.5))
}

/// The chunk it stands in arrives once its field is done, and the field, marked, waits for a build that takes longer
/// and whose box ends before that chunk.
#[test]
fn ground_that_arrives_over_a_finished_field_is_built_for_the_one_who_stands_in_it() {
    let (mut chase, player, edge) = on_a_shelf(2);
    let chunk = ChunkPos::new(1, 1, 1);
    let place = chase.land.leave(chunk);
    chase.hunters[0] = Some((player, edge));
    chase.serve(0);
    for _ in 0..50 {
        chase.heading(0);
        chase.tick();
    }
    assert!(chase.heading(0) != Heading::Lost, "a heading from the edge before the ground comes");
    // Enough that the graphs the arrival drops and those asked for are built well inside the long build.
    chase.routes.set_budget(5000);
    chase.hunters[1] = Some((on_ground(72.5, 72.5), on_ground(52.5, 56.5)));
    chase.tick();
    let long = chase.goal(&on_ground(72.5, 72.5));
    chase.land.places[place] = Some(chunk);
    let found = (0..500).find(|_| {
        chase.tick();
        chase.heading(0) != Heading::Lost
    });
    assert!(found.is_some(), "never a heading");
    assert_eq!(chase.routes.building(), Some(long), "it comes while the long build goes on");
}

/// Nothing but the lookup asks for the shelf's layer: the ground's own cells are too far under it. Whole graphs bring
/// that column along with the ones a search reads about it, so only graphs by the column can tell a lookup that asks
/// from one that does not.
#[test]
fn a_hunter_on_a_ledge_has_a_heading_and_so_has_one_who_steps_there_later() {
    // As the build starts it stands there, and the look must find it.
    let (mut chase, player, edge) = on_a_shelf(1);
    chase.hunters[0] = Some((player, edge));
    let first = (0..200).find(|_| {
        chase.tick();
        chase.heading(0) != Heading::Lost
    });
    assert!(first.is_some(), "never a heading from the edge");
    assert!((0..50).all(|_| {
        chase.tick();
        chase.heading(0) != Heading::Lost
    }));
    // It comes there once its field is done, and only its heading can ask.
    let (mut chase, player, edge) = on_a_shelf(1);
    chase.hunters[0] = Some((player, on_ground(20.5, 24.5)));
    chase.serve(0);
    chase.hunters[0] = Some((player, edge));
    let builds = chase.routes.stats().builds_started;
    let late = (0..50).filter(|_| {
        chase.tick();
        chase.heading(0) == Heading::Lost
    });
    assert!(late.count() <= 2, "the ground it needs is a few graphs");
    assert_eq!(chase.routes.stats().builds_started, builds, "the field it has answers it: no other is built for it");
}

/// A budget at which a build of the flat land, its graphs built, takes some ten ticks or more.
const SLOW: u32 = 200;

#[test]
fn the_goal_whose_hunters_have_together_waited_longest_is_built_first() {
    let [first, lone, three] = [on_ground(6.5, 6.5), on_ground(70.5, 6.5), on_ground(6.5, 70.5)];
    let mut chase = Chase::flat(5);
    chase.routes.build_every_graph(&chase.land);
    chase.routes.set_budget(SLOW / 2);
    let stands = |n: u8| on_ground(20.5 + f32::from(n) * 2.0, 20.5);
    chase.hunters[0] = Some((first, stands(0)));
    chase.tick();
    chase.hunters[1] = Some((lone, stands(1)));
    for _ in 0..10 {
        chase.tick();
    }
    for n in 2..5 {
        chase.hunters[usize::from(n)] = Some((three, stands(n)));
    }
    let slow = chase.goal(&first);
    chase.finish(slow);
    let waited = (chase.routes.waited(1), chase.routes.waited(2));
    assert!(
        waited.0 > waited.1 && 3 * waited.1 > waited.0,
        "a lone one long, three less each but more in sum: {waited:?}"
    );
    assert_eq!(chase.routes.building(), Some(chase.goal(&three)), "the three have waited longest together");
}

#[test]
fn one_with_a_route_to_an_older_place_gets_one_to_its_goal_while_others_wait() {
    let [old, slow, new, others] =
        [on_ground(6.5, 6.5), on_ground(70.5, 70.5), on_ground(70.5, 6.5), on_ground(6.5, 70.5)];
    let mut chase = Chase::flat(3);
    chase.routes.build_every_graph(&chase.land);
    chase.hunters[0] = Some((old, on_ground(20.5, 20.5)));
    chase.serve(0);
    chase.routes.set_budget(SLOW / 2);
    chase.hunters[1] = Some((slow, on_ground(24.5, 20.5)));
    chase.tick();
    chase.hunters[0] = Some((new, on_ground(20.5, 20.5)));
    for _ in 0..3 {
        chase.tick();
    }
    chase.hunters[2] = Some((others, on_ground(28.5, 20.5)));
    let goal = chase.goal(&slow);
    chase.finish(goal);
    assert!(chase.routes.waited(0) > chase.routes.waited(2), "the one with the old route has waited longer");
    assert_eq!(chase.routes.building(), Some(chase.goal(&new)), "and its goal is next");
}

#[test]
fn a_marked_slot_is_built_after_the_goals_of_those_with_no_route() {
    let [old, slow, routeless] = [on_ground(6.5, 6.5), on_ground(70.5, 70.5), on_ground(70.5, 6.5)];
    let mut chase = Chase::flat(3);
    chase.routes.build_every_graph(&chase.land);
    chase.hunters[0] = Some((old, on_ground(20.5, 20.5)));
    chase.serve(0);
    chase.routes.set_budget(SLOW);
    chase.hunters[1] = Some((slow, on_ground(24.5, 20.5)));
    chase.tick();
    // A post in the far corner of the first field's box marks its slot, before anyone waits for another goal.
    chase.land.edits.insert([2, 4, 2], true);
    chase.routes.edited(&chase.land, [2, 4, 2]);
    chase.tick();
    chase.hunters[2] = Some((routeless, on_ground(28.5, 20.5)));
    let goal = chase.goal(&slow);
    chase.finish(goal);
    assert_eq!(chase.routes.building(), Some(chase.goal(&routeless)), "the marked slot waits");
    // And once every hunter has a route, it is built again.
    let goal = chase.goal(&routeless);
    chase.finish(goal);
    assert_eq!(chase.routes.building(), Some(chase.goal(&old)), "its turn");
}

/// Two packs that each want, every other tick, a goal that has a field, and between those one that has none, so that no
/// build for one outlives the tick; and one hunter whose goal has none.
#[test]
fn a_lone_hunter_has_its_turn_beside_packs_that_change_between_goals() {
    const PACK: usize = 12;
    let built = [on_ground(6.5, 6.5), on_ground(41.5, 6.5)];
    let unbuilt = [on_ground(6.5, 41.5), on_ground(41.5, 41.5)];
    let own = on_ground(24.5, 40.5);
    let stand = |n: usize| {
        #[allow(clippy::cast_precision_loss, reason = "a small pack")]
        let along = n as f32;
        on_ground(14.5 + along * 0.75, 20.5)
    };
    let alone = 2 * PACK;
    // Those who stay by a built goal keep its field.
    let keepers = [alone + 1, alone + 2];
    let start = |packs: bool| {
        let mut chase = Chase::flat(alone + 3);
        chase.routes.build_every_graph(&chase.land);
        for (keeper, goal) in keepers.into_iter().zip(built) {
            chase.hunters[keeper] = Some((goal, stand(keeper)));
            chase.serve(keeper);
        }
        for tick in 0..2 {
            for id in (0..alone).filter(|_| packs) {
                chase.hunters[id] = Some((built[(id / PACK + tick) % 2], stand(id)));
            }
            chase.tick();
        }
        chase.routes.set_budget(SLOW);
        chase.hunters[alone] = Some((own, stand(alone)));
        chase
    };
    let mut chase = start(false);
    let takes = (1..500).find(|_| {
        chase.tick();
        chase.has_its_own(alone)
    });
    let takes = takes.expect("it ends");
    assert!(takes > 3, "a build outlives a tick: {takes}");

    let mut chase = start(true);
    let own = chase.goal(&own);
    let mut started = None;
    let first = (1..=5 * (PACK + takes)).find(|&tick| {
        for id in 0..alone {
            let pack = id / PACK;
            let goal = match (tick + pack) % 4 {
                0 => built[0],
                2 => built[1],
                _ => unbuilt[pack],
            };
            chase.hunters[id] = Some((goal, stand(id)));
        }
        chase.tick();
        if chase.routes.building() == Some(own) {
            started.get_or_insert(tick);
        }
        chase.has_its_own(alone)
    });
    // A pack's goal is wanted by hunters who had a route to their own a tick ago, so its wait is one a hunter.
    assert!(started.is_some_and(|started| started <= PACK + 1), "chosen after {started:?}");
    assert!(first.is_some_and(|first| first <= PACK + 1 + takes), "a route after {first:?}, {takes} alone");
}

#[test]
fn a_build_that_all_have_left_is_dropped_on_that_tick() {
    let [done, slow] = [on_ground(6.5, 6.5), on_ground(70.5, 70.5)];
    let mut chase = Chase::flat(2);
    chase.routes.build_every_graph(&chase.land);
    chase.hunters[0] = Some((done, on_ground(20.5, 20.5)));
    chase.serve(0);
    chase.routes.set_budget(SLOW);
    chase.hunters[1] = Some((slow, on_ground(24.5, 20.5)));
    chase.tick();
    assert_eq!(chase.routes.building(), Some(chase.goal(&slow)));
    let dropped = chase.routes.stats().builds_discarded;
    chase.hunters[1] = Some((done, on_ground(24.5, 20.5)));
    chase.tick();
    assert_eq!(chase.routes.building(), None, "nobody is left for it");
    assert_eq!(chase.routes.stats().builds_discarded, dropped + 1);
}

#[test]
fn one_whose_new_goal_has_no_field_stays_for_the_build_and_waits_from_its_start() {
    let [done, slow, another] = [on_ground(6.5, 6.5), on_ground(70.5, 70.5), on_ground(70.5, 6.5)];
    let mut chase = Chase::flat(3);
    chase.routes.build_every_graph(&chase.land);
    chase.hunters[0] = Some((done, on_ground(20.5, 20.5)));
    chase.serve(0);
    chase.routes.set_budget(SLOW);
    // It waits some ticks for its first goal before the build of it starts, while another is in hand.
    chase.hunters[2] = Some((another, on_ground(28.5, 20.5)));
    chase.tick();
    chase.hunters[1] = Some((slow, on_ground(24.5, 20.5)));
    let first = chase.goal(&another);
    chase.finish(first);
    let goal = chase.goal(&slow);
    assert_eq!(chase.routes.building(), Some(goal));
    let started = chase.tick - 1;
    chase.hunters[1] = Some((on_ground(40.5, 70.5), on_ground(24.5, 20.5)));
    chase.tick();
    assert_eq!(chase.routes.building(), Some(goal), "one whose new goal has no field stays for it");
    let dropped = chase.routes.stats().builds_discarded;
    chase.finish(goal);
    assert_eq!(chase.routes.route_goal_of(1), Some(goal), "and takes it, a route to an older place");
    assert_eq!(chase.routes.stats().builds_discarded, dropped);
    let since_start = chase.tick - started - 1;
    assert_eq!(u64::from(chase.routes.waited(1)), since_start, "its wait runs from the build's start");
}

/// What the freeze grants is what is made, each actor's wait and what it has asked for among it.
#[test]
fn the_sizing_counts_every_table_routing_makes() {
    let land = Land::of([3, 2, 3]);
    let plan = Plan::of_bodies(&[zombie_class(), narrow()], land.places.len());
    for actors in [0, 1, 300] {
        assert_eq!(Routes::new(&plan, actors).allocated_bytes(), plan.bytes(actors), "{actors} actors");
    }
    // Where it stands (24 B), whose ground its lookup asks for and its wait, beside what it had.
    let of_an_actor = plan.bytes(2) - plan.bytes(1);
    assert!(of_an_actor > size_of::<MorkPosition>() + size_of::<u32>(), "{of_an_actor} B an actor");
}

/// A pack of 12 in which each hunter on every tick turns as `turn` says of the tick and its id, beside a lone
/// hunter: how long until the lone one has its route, and how long its build takes.
fn beside_a_pack_that_leaves(turn: impl Fn(usize, usize) -> (MorkPosition, u16)) -> (Option<usize>, usize) {
    const PACK: usize = 12;
    let own = on_ground(40.5, 70.5);
    let start = |packs: bool| {
        let mut chase = Chase::flat(PACK + 1);
        chase.routes.build_every_graph(&chase.land);
        chase.routes.set_budget(SLOW);
        chase.hunters[PACK] = Some((own, on_ground(30.5, 30.5)));
        for id in (0..PACK).filter(|_| packs) {
            chase.hunters[id] = Some((turn(0, id).0, on_ground(20.5, 20.5)));
        }
        chase
    };
    let mut chase = start(false);
    let takes = (1..500).find(|_| {
        chase.tick();
        chase.has_its_own(PACK)
    });
    let takes = takes.expect("it ends");
    assert!(takes > 3, "a build outlives a tick: {takes}");

    let mut chase = start(true);
    let first = (1..=10 * (PACK + takes)).find(|&tick| {
        for id in 0..PACK {
            let (place, target) = turn(tick, id);
            chase.hunters[id] = Some((place, on_ground(20.5, 20.5)));
            chase.targets[id] = target;
        }
        chase.tick();
        chase.has_its_own(PACK)
    });
    (first, takes)
}

/// Each prey at a place no field is built for: the pack's turn is taken and left, and it waits from the start again.
#[test]
fn a_lone_hunter_has_its_turn_beside_a_pack_that_changes_target_out_of_every_build() {
    let prey = [on_ground(6.5, 6.5), on_ground(70.5, 6.5)];
    let (first, takes) = beside_a_pack_that_leaves(|tick, _| (prey[tick % 2], u16::from(!tick.is_multiple_of(2))));
    assert!(first.is_some_and(|first| first <= 14 + takes), "a route after {first:?}, {takes} alone");
}

/// Two halves of a pack, each of whose prey is every other tick at a place with no cell, out of step: one half's
/// build is left on the tick the other half wants one.
#[test]
fn a_lone_hunter_has_its_turn_beside_a_pack_whose_goal_goes_out_of_every_build() {
    let prey = [on_ground(6.5, 6.5), on_ground(70.5, 6.5)];
    // Over the land's two layers of chunks.
    let nowhere = at(6.5, 100.0, 6.5);
    let flat = Chase::flat(1);
    assert!(flat.routes.fresh_goal(&flat.land, 0, &nowhere).is_none());
    let (first, takes) = beside_a_pack_that_leaves(|tick, id| {
        let half = id % 2;
        (if (tick + half).is_multiple_of(2) { prey[half] } else { nowhere }, 0)
    });
    assert!(first.is_some_and(|first| first <= 14 + takes), "a route after {first:?}, {takes} alone");
}

/// Two hunters on one prey's place, the one turning to another target who stands there too: nothing was left.
#[test]
fn one_whose_new_target_stands_where_the_build_is_for_keeps_its_wait() {
    let slow = on_ground(70.5, 70.5);
    let mut chase = Chase::flat(1);
    chase.routes.build_every_graph(&chase.land);
    chase.routes.set_budget(SLOW);
    chase.hunters[0] = Some((slow, on_ground(20.5, 20.5)));
    for _ in 0..4 {
        chase.tick();
    }
    chase.targets[0] = 1;
    chase.tick();
    assert_eq!(chase.routes.building(), Some(chase.goal(&slow)));
    assert_eq!(chase.routes.waited(0), 5);
}

/// Two hunters turn on one tick: the one that was alone on a field takes a prey elsewhere, and the other turns to the
/// prey that field is for. Each is reset by its turn, its route too, and the field is followed all the same.
#[test]
fn a_field_that_one_leaves_on_the_tick_another_turns_to_it_is_kept() {
    let [kept, other] = [on_ground(6.5, 6.5), on_ground(70.5, 6.5)];
    let mut chase = Chase::flat(2);
    chase.routes.build_every_graph(&chase.land);
    chase.hunters[0] = Some((kept, on_ground(20.5, 20.5)));
    chase.serve(0);
    chase.hunters[1] = Some((other, on_ground(24.5, 20.5)));
    chase.serve(1);
    let goal = chase.goal(&kept);
    let before = chase.routes.stats();
    chase.hunters[0] = Some((other, on_ground(20.5, 20.5)));
    chase.hunters[1] = Some((kept, on_ground(24.5, 20.5)));
    chase.targets = vec![1, 2];
    chase.tick();
    assert_eq!(chase.routes.route_goal_of(1), Some(goal), "the field is still there for it");
    let after = chase.routes.stats();
    assert_eq!(after.slots_released, before.slots_released, "neither field was let go");
    assert_eq!(after.builds_started, before.builds_started, "and neither is built again");
}

/// Two fields fill the slots, and a third goal is built until its build is done: it is placed on the next tick.
fn two_fields_and_a_done_build(hunters: usize) -> (Chase, [MorkPosition; 3]) {
    let goals = [on_ground(6.5, 6.5), on_ground(70.5, 6.5), on_ground(40.5, 70.5)];
    let mut chase = Chase::flat(hunters);
    chase.routes.build_every_graph(&chase.land);
    for (id, goal) in goals[..2].iter().enumerate() {
        chase.hunters[id] = Some((*goal, on_ground(20.5, 20.5)));
        chase.serve(id);
    }
    chase.routes.set_budget(SLOW);
    for id in 2..hunters {
        chase.hunters[id] = Some((goals[2], on_ground(30.5, 30.5)));
    }
    for _ in 0..500 {
        chase.tick();
        if chase.routes.finished() {
            return (chase, goals);
        }
    }
    panic!("the build does not end");
}

#[test]
fn a_finished_build_that_all_have_left_for_fields_is_dropped_and_takes_no_slot() {
    let (mut chase, goals) = two_fields_and_a_done_build(3);
    let dropped = chase.routes.stats().builds_discarded;
    chase.hunters[2] = Some((goals[0], on_ground(30.5, 30.5)));
    chase.tick();
    assert_eq!(chase.routes.stats().builds_discarded, dropped + 1);
    assert!(chase.has_its_own(0) && chase.has_its_own(1), "both fields stay");
    assert!(chase.has_its_own(2), "the one that left has the field it wants");
}

#[test]
fn a_finished_build_takes_the_slot_that_fewest_want_of_those_who_left_it_too() {
    let (mut chase, goals) = two_fields_and_a_done_build(4);
    chase.hunters[3] = Some((goals[0], on_ground(30.5, 30.5)));
    chase.tick();
    assert!(chase.has_its_own(2), "the build is placed");
    assert!(chase.has_its_own(0) && chase.has_its_own(3), "in the slot of the field that one alone wants");
}

/// A marked slot's rebuild gives its follower nothing it did not have, so its wait for its own goal goes on.
#[test]
fn a_rebuild_of_the_route_a_hunter_has_leaves_its_wait_as_it_was() {
    let [old, held, slow, new] =
        [on_ground(6.5, 6.5), on_ground(70.5, 6.5), on_ground(70.5, 70.5), on_ground(6.5, 70.5)];
    let mut chase = Chase::flat(2);
    chase.routes.build_every_graph(&chase.land);
    for (id, goal) in [old, held].into_iter().enumerate() {
        chase.hunters[id] = Some((goal, on_ground(20.5, 20.5)));
        chase.serve(id);
    }
    chase.routes.set_budget(SLOW);
    chase.hunters[1] = Some((slow, on_ground(20.5, 20.5)));
    chase.tick();
    // A post in the corner of the first field's box marks its slot, before its follower wants another goal.
    chase.land.edits.insert([2, 4, 2], true);
    chase.routes.edited(&chase.land, [2, 4, 2]);
    chase.tick();
    let turned = chase.tick;
    chase.hunters[0] = Some((new, on_ground(20.5, 20.5)));
    let goal = chase.goal(&slow);
    chase.finish(goal);
    let rebuild = chase.goal(&old);
    assert_eq!(chase.routes.building(), Some(rebuild), "the marked slot's turn");
    chase.finish(rebuild);
    assert_eq!(chase.routes.route_goal_of(0), Some(rebuild));
    assert_eq!(u64::from(chase.routes.waited(0)), chase.tick - turned);
}
