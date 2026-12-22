//! Prototype: what a hunter is owed whatever the others do: ground its own lookup needs, its turn, and a budget that
//! pays what looks cost to the unit. Each holds of the switches it names and is passed over without them.

use mork_core::actors::position::MorkPosition;
use mork_core::world::ChunkPos;

use super::goals::{FEET, Land, at};
use super::{habitus_of, zombie, zombie_class};
use crate::actors::ActorHandle;
use crate::nav::proto::{Order, SWITCHES, Stop};
use crate::nav::{BodyClass, CellRef, Heading, Plan, Routes, Want};

/// Hunters that stand still, by actor id: where each remembers its player, and where it stands.
struct Chase {
    land: Land,
    routes: Routes,
    hunters: Vec<Option<(MorkPosition, MorkPosition)>>,
    tick: u64,
}

impl Chase {
    fn new(class: BodyClass, hunters: usize) -> Self {
        let land = Land::of([5, 2, 5]);
        let plan = Plan::of_bodies(&[class], land.places.len());
        let mut chase = Self { routes: Routes::new(&plan, hunters), land, hunters: vec![None; hunters], tick: 0 };
        // The places are seen to hold their chunks.
        chase.tick();
        chase
    }

    /// A tick's routing; the units it spent.
    fn tick(&mut self) -> u64 {
        let before = self.routes.stats().work_units;
        self.tick += 1;
        let hunters = &self.hunters;
        self.routes.find_goals(&self.land, self.tick, |id| {
            hunters[id].map(|(place, at)| Want { kind: 0, target: ActorHandle::NONE, place, at })
        });
        self.routes.build(&self.land);
        self.routes.stats().work_units - before
    }

    fn heading(&mut self, id: usize) -> Heading {
        let (_, at) = self.hunters[id].expect("a hunter");
        self.routes.heading(id, 0, &at, &self.land)
    }

    fn goal(&self, place: &MorkPosition) -> CellRef {
        self.routes.fresh_goal(&self.land, 0, place).expect("the ground has a cell there")
    }

    /// Whether hunter `id` has a route to its own goal.
    fn has_its_own(&self, id: usize) -> bool {
        self.routes.goal_of(id).is_some() && self.routes.goal_of(id) == self.routes.route_goal_of(id)
    }
}

/// The edge of a shelf that rests in the chunk over the ground's, `hunters` hunters there with nothing under their
/// centres: a lookup from it finds the ground far below, once it knows that the shelf's own layer has no cell. Beside
/// them the player's place, and the edge itself.
fn on_a_shelf(hunters: usize) -> (Chase, MorkPosition, MorkPosition) {
    // No wider than a voxel, so that it stands in the cell of its own column alone.
    let class = BodyClass { habitus: habitus_of(0.2, 1.7, zombie().step_height), ..zombie_class() };
    let mut chase = Chase::new(class, hunters);
    for z in 20..=28 {
        for x in 21..=26 {
            chase.land.edits.insert([x, 19, z], true);
        }
    }
    (chase, at(8.5, FEET, 24.5), at(20.9, 20.0, 24.5))
}

/// The chunk it stands in arrives once its field is done, and the field, marked, waits for a build that takes longer
/// and whose box ends before that chunk.
#[test]
fn ground_that_arrives_over_a_finished_field_is_built_for_the_one_who_stands_in_it() {
    if !SWITCHES.lookup {
        return;
    }
    let (mut chase, player, edge) = on_a_shelf(2);
    let chunk = ChunkPos::new(1, 1, 1);
    let place = chase.land.leave(chunk);
    chase.hunters[0] = Some((player, edge));
    while !chase.has_its_own(0) || chase.heading(0) == Heading::Lost {
        chase.tick();
    }
    chase.routes.set_budget(300);
    chase.hunters[1] = Some((at(72.5, FEET, 72.5), at(52.5, FEET, 56.5)));
    chase.tick();
    chase.land.places[place] = Some(chunk);
    let mut ticks = 0;
    loop {
        chase.tick();
        ticks += 1;
        assert!(!chase.has_its_own(1), "only the build that all else waits for ended it, after {ticks} ticks");
        if chase.heading(0) != Heading::Lost {
            break;
        }
    }
    println!("a heading {ticks} ticks after the ground came");
}

/// Nothing but the lookup asks for the shelf's layer: the ground's own cells are too far under it.
#[test]
fn a_hunter_whose_lookup_needs_ground_nobody_asks_for_has_a_heading() {
    if !SWITCHES.lookup {
        return;
    }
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
    chase.hunters[0] = Some((player, at(20.5, FEET, 24.5)));
    while !chase.has_its_own(0) {
        chase.tick();
    }
    chase.hunters[0] = Some((player, edge));
    let builds = chase.routes.stats().builds_started;
    let late = (0..50).filter(|_| {
        chase.tick();
        chase.heading(0) == Heading::Lost
    });
    assert!(late.count() <= 2, "the ground it needs is a few columns");
    assert_eq!(chase.routes.stats().builds_started, builds, "the field it has answers it: no other is built for it");
}

/// Two packs that each want, every other tick, a goal that has a field, and between those one that has none, so that no
/// build for one outlives the tick; and one hunter whose goal has none.
#[test]
fn a_lone_hunter_has_its_turn_beside_packs_that_change_between_goals() {
    const PACK: usize = 12;
    if !matches!(SWITCHES.order, Order::Behind { .. }) {
        return;
    }
    let built = [at(6.5, FEET, 6.5), at(41.5, FEET, 6.5)];
    let unbuilt = [at(6.5, FEET, 41.5), at(41.5, FEET, 41.5)];
    let own = at(24.5, FEET, 40.5);
    let stand = |n: usize| {
        #[allow(clippy::cast_precision_loss, reason = "a small pack")]
        let along = n as f32;
        at(14.5 + along * 0.75, FEET, 20.5)
    };
    let alone = 2 * PACK;
    // Those who stay by a built goal keep its field.
    let keepers = [alone + 1, alone + 2];
    let start = |packs: bool| {
        let mut chase = Chase::new(zombie_class(), alone + 3);
        // Or the graphs that a pack's dropped build had asked for would be made in the lone hunter's turn.
        for goal in built.iter().chain(&unbuilt).chain([&own]) {
            chase.routes.warm_box(&chase.land, 0, goal);
        }
        for (keeper, goal) in keepers.into_iter().zip(built) {
            chase.hunters[keeper] = Some((goal, stand(keeper)));
            while !chase.has_its_own(keeper) {
                chase.tick();
            }
        }
        for tick in 0..2 {
            for id in (0..alone).filter(|_| packs) {
                chase.hunters[id] = Some((built[(id / PACK + tick) % 2], stand(id)));
            }
            chase.tick();
        }
        chase.routes.set_budget(300);
        chase.hunters[alone] = Some((own, stand(alone)));
        chase
    };
    let mut chase = start(false);
    let build = (1..).find(|_| {
        chase.tick();
        chase.has_its_own(alone)
    });
    let build = build.expect("it ends");
    assert!(build > 3, "a build outlives a tick: {build}");

    let mut chase = start(true);
    let own = chase.goal(&own);
    let mut started = None;
    let first = (1..=5 * (PACK + build)).find(|&tick| {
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
    println!("{PACK} in a pack: chosen after {started:?} ticks, a route after {first:?}, {build} alone");
    // A pack's goal is wanted by hunters who had a route to their own a tick ago, so its wait is one a hunter.
    assert!(started.is_some_and(|started| started <= PACK + 1), "chosen after {started:?}");
    assert!(first.is_some_and(|first| first <= PACK + 1 + build), "a route after {first:?}, {build} alone");
}

/// Hunters who stand in no cell are looked up by every look and never found: more of them than a tick has units, so that
/// the last look owes more than a tick can pay.
#[test]
fn what_the_look_that_ends_a_build_owes_is_paid_to_the_unit() {
    const NOWHERE: usize = 200;
    const BUDGET: u32 = 64;
    if SWITCHES.stop == Stop::Never {
        return;
    }
    let goal = at(24.5, FEET, 24.5);
    let start = |budget: u32| {
        let mut chase = Chase::new(zombie_class(), NOWHERE + 1);
        chase.routes.warm_box(&chase.land, 0, &goal);
        chase.routes.set_budget(budget);
        chase.hunters = vec![Some((goal, at(400.5, FEET, 400.5))); NOWHERE + 1];
        chase.hunters[0] = Some((goal, at(30.5, FEET, 24.5)));
        chase
    };
    let mut ample = start(1 << 20);
    let whole = ample.tick();
    assert_eq!((ample.tick(), ample.routes.debt()), (0, 0));
    assert!(ample.has_its_own(0));

    let mut chase = start(BUDGET);
    let mut spent = 0;
    while !chase.has_its_own(0) {
        let owed = chase.routes.debt();
        let paid = chase.tick();
        assert!(paid >= u64::from(owed.min(BUDGET)) && paid <= u64::from(BUDGET));
        spent += paid;
    }
    // The build ended on the tick before, and this one paid towards it.
    let left = u64::from(chase.routes.debt());
    assert_eq!(spent + left, whole, "the same build and the same looks, whatever a tick has");
    assert!(left > u64::from(BUDGET), "the look that ended it owes {left}");
    let mut owed = left;
    while owed > 0 {
        let paid = chase.tick();
        assert_eq!(paid, owed.min(u64::from(BUDGET)));
        owed -= paid;
        assert_eq!(u64::from(chase.routes.debt()), owed);
    }
    assert_eq!((chase.tick(), chase.routes.debt()), (0, 0));
}
