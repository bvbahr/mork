//! Another in the air on foot is drawn across as far as its fall through the held ground brings it, and no farther,
//! on cube and on faceted ground.

use mork_core::movement::{self, MoveInput};

use super::*;

/// A ground a fall is drawn over, which can say whether a body drawn at a position stands clear of it.
trait Scene: RemoteTerrain {
    /// Whether a body drawn there is out of the ground, asked with `cells`, which only a faceted ground uses.
    fn clear(&self, cells: &mut facets::Cells, habitus: &MorkHabitus, drawn: MorkPosition) -> bool;

    /// What the server's tick makes of `state` here, of an actor whose input says nothing.
    fn tick(&self, cells: &mut facets::Cells, habitus: &MorkHabitus, state: &ActorState) -> ActorState {
        self.server_tick(cells, &keeping(habitus), state, MoveInput::neutral())
    }

    /// The server's own tick of an actor of `habitus` whose input is `input`.
    fn server_tick(
        &self,
        cells: &mut facets::Cells,
        habitus: &MorkHabitus,
        state: &ActorState,
        input: MoveInput,
    ) -> ActorState;
}

/// `habitus` keeping the speed it has across, as the client takes an actor whose input the wire does not tell.
fn keeping(habitus: &MorkHabitus) -> MorkHabitus {
    MorkHabitus { ground_acceleration: 0.0, air_acceleration: 0.0, ..*habitus }
}

impl Scene for Ground {
    fn clear(&self, _: &mut facets::Cells, habitus: &MorkHabitus, drawn: MorkPosition) -> bool {
        !Collider::of(habitus, drawn.chunk, self).overlaps(drawn.offset)
    }

    fn server_tick(
        &self,
        _: &mut facets::Cells,
        habitus: &MorkHabitus,
        state: &ActorState,
        input: MoveInput,
    ) -> ActorState {
        movement::step(habitus, TICK, state, input, self)
    }
}

impl Scene for FacetGround {
    fn clear(&self, cells: &mut facets::Cells, habitus: &MorkHabitus, drawn: MorkPosition) -> bool {
        // Off what it rests against by more than the positions round by, to whichever side that is.
        [-0.002, 0.002].iter().any(|&across| {
            let off = drawn.moved([across, 0.002, 0.0]).expect("near");
            !facets::overlaps_solid(cells, habitus, &off, self)
        })
    }

    fn server_tick(
        &self,
        cells: &mut facets::Cells,
        habitus: &MorkHabitus,
        state: &ActorState,
        input: MoveInput,
    ) -> ActorState {
        let reach = facets::Reach::of(habitus, SHIPPED_TICK_HZ, self.walk);
        facets::step_actor(cells, &reach, state, input, self).state
    }
}

/// Where `position` is from the low corner of `CAMERA`'s chunk, as `falling` takes it.
fn in_chunk(position: MorkPosition) -> [f32; 3] {
    let [x, y, z] = CAMERA.to(&position);
    [x + CAMERA.offset[0], y, z + CAMERA.offset[2]]
}

const DT: f32 = 1.0 / 60.0;
/// The seconds of a tick at the shipped rate.
const TICK: f32 = 1.0 / 30.0;

/// One client that holds `scene` and hears of one actor.
struct Watch<'p, 'r, 'a, S> {
    rigs: &'p Rigs<'r>,
    table: &'p mut Table<'a>,
    remotes: Remotes<'static>,
    habitus: MorkHabitus,
    scene: &'p S,
    /// What the checks of what is drawn ask the ground with.
    cells: std::cell::RefCell<Box<facets::Cells>>,
}

impl<S: Scene> Watch<'_, '_, '_, S> {
    /// Hears `wire`, `silent` ticks old at `newest`, and returns where it is drawn before any frame.
    fn hear(&mut self, wire: ActorWire, silent: u64, newest: u64) -> [f32; 3] {
        let told = [ToldActor { wire, silent }];
        self.remotes.follow(self.rigs, self.table, &told, newest, OWN, Some(self.scene));
        self.drawn()
    }

    #[track_caller]
    fn drawn(&self) -> [f32; 3] {
        let drawn = self.table.position_of(entry(&self.remotes, 1).handle).expect("drawn");
        assert!(
            self.scene.clear(&mut self.cells.borrow_mut(), &self.habitus, drawn),
            "drawn in the ground, at {:?}",
            in_chunk(drawn)
        );
        in_chunk(drawn)
    }

    #[track_caller]
    fn frame(&mut self) -> [f32; 3] {
        self.frame_of(DT)
    }

    #[track_caller]
    fn frame_of(&mut self, dt: f32) -> [f32; 3] {
        advance_over(&mut self.remotes, self.rigs, self.table, dt, self.scene);
        self.drawn()
    }
}

/// Runs `run` with a client of the shipped easing and tick rate that holds `scene` and draws in `table`, which is left
/// empty: a test loads the content once for all its grounds.
fn watching<S: Scene>(
    (rigs, table, kind): (&Rigs<'_>, &mut Table<'_>, u8),
    scene: &S,
    run: impl FnOnce(&mut Watch<'_, '_, '_, S>, u8),
) {
    let remotes = eased_with(SHIPPED_EASING, SHIPPED_TICK_HZ);
    let habitus = *remotes.habitus.of(kind).expect("the player's habitus");
    let cells = std::cell::RefCell::new(Box::new(facets::Cells::new(facets::Limit::FIFTY_DEGREES)));
    let mut watch = Watch { rigs, table, remotes, habitus, scene, cells };
    run(&mut watch, kind);
    watch.remotes.retire(watch.table, 1);
}

/// A floor at 0 and a wall that faces -x at 6 m, on cubes.
fn cube_wall(top: f32) -> Ground {
    Ground(vec![below(0.0), [[6.0, 7.0], [0.0, top]]])
}

/// A floor at 0 and, on facets, a face that rises from it at 4 m to `top` at 6 m.
fn facet_wall(top: f64) -> FacetGround {
    FacetGround::around_camera(move |vx, _| if vx >= 12.0 { top * 2.0 } else { 0.0 })
}

/// A wall beside the way, met at a slant: across it the body stops, along it it goes on at its pace.
/// No frame takes it back across by more than `back`.
fn goes_along_a_wall<S: Scene>(tables: (&Rigs<'_>, &mut Table<'_>, u8), scene: &S, from: f32, back: f32) {
    watching(tables, scene, |watch, kind| {
        let actor = falling(kind, from, 3.0, [3.0, 0.0, 2.0]);
        let mut last = watch.hear(actor, 0, 1);
        let z = last[2];
        let carry = watch.remotes.carry_seconds();
        for frame in 1..=40_u8 {
            let drawn = watch.frame();
            let carried = (f32::from(frame) * DT).min(carry);
            assert!((drawn[2] - z - 2.0 * carried).abs() < 0.005, "frame {frame}: {} along", drawn[2] - z);
            let across = drawn[0] - last[0];
            assert!((-back..=3.0 * DT + 0.002).contains(&across), "frame {frame}: {across} across");
            last = drawn;
        }
        assert!(last[0] < from + 3.0 * carry - 0.3, "carried through the wall, to {}", last[0]);
    });
}

#[test]
fn a_fall_beside_a_wall_is_drawn_no_farther_across_than_it_goes() {
    with_tables(|rigs, table, _, kind| {
        goes_along_a_wall((rigs, table, kind), &cube_wall(12.0), 5.0, 0.002);
        // A face that leans away lets a body falling against it back out, a sixth of what a tick drops it.
        goes_along_a_wall((rigs, table, kind), &facet_wall(12.0), 3.6, 0.035);
    });
}

/// Past an edge, down to a lower floor, and on across it up to a wall: it rests at `stop` across, or `short` of it.
fn falls_past_an_edge_and_lands<S: Scene>(
    tables: (&Rigs<'_>, &mut Table<'_>, u8),
    scene: &S,
    from: [f32; 2],
    (stop, short): (impl Fn(f32) -> f32, f32),
) {
    watching(tables, scene, |watch, kind| {
        let actor = falling(kind, from[0], from[1], [7.0, -8.0, 1.0]);
        let mut last = watch.hear(actor, 0, 1);
        for frame in 1..=60_u8 {
            let drawn = watch.frame();
            let across = drawn[0] - last[0];
            assert!((-0.002..=7.0 * DT + 0.002).contains(&across), "frame {frame}: {across} across");
            assert!(drawn[1] <= last[1] + SKIN + 1e-4, "frame {frame}: rose to {}", drawn[1]);
            last = drawn;
        }
        assert!(last[1].abs() < 0.01, "landed at {} up, {} across", last[1], last[0]);
        let stop = stop(watch.habitus.radius);
        assert!((stop - short..=stop + 0.02).contains(&last[0]), "at rest {} across, not {stop}", last[0]);
    });
}

#[test]
fn a_fall_past_an_edge_lands_and_stops_at_the_wall_beyond() {
    let cubes = Ground(vec![below(0.0), [[f32::MIN, 6.0], [0.0, 1.5]], [[8.0, 9.0], [0.0, 12.0]]]);
    // Level at 2 m to 4 m, down to 0 at 6 m, and from 8 m up a face to 12 m at 10 m.
    let facets = FacetGround::around_camera(|vx, _| match vx {
        vx if vx <= 8.0 => 4.0,
        vx if vx <= 12.0 => 12.0 - vx,
        vx if vx <= 16.0 => 0.0,
        vx => (vx - 16.0) * 6.0,
    });
    with_tables(|rigs, table, _, kind| {
        falls_past_an_edge_and_lands((rigs, table, kind), &cubes, [5.8, 2.0], (|radius| 8.0 - radius, 0.02));
        // The server's step, walking into a face that does not bear it, may leave its body a tick's way short.
        falls_past_an_edge_and_lands((rigs, table, kind), &facets, [4.5, 3.0], (|radius| 8.0 - radius, 7.0 * TICK));
    });
}

/// A first word 8 ticks old, and one that ends a silence as old: each is drawn at once where a client that heard it
/// when it was made has drawn it since, and goes on from there as that one does.
fn drawn_where_its_age_has_it<S: Scene>(
    (rigs, table, other, kind): (&Rigs<'_>, &mut Table<'_>, &mut Table<'_>, u8),
    scene: &S,
    from: [f32; 2],
    velocity: [f32; 3],
) {
    // Ticks of a thirtieth of a second, two frames each.
    let age = 8_u16;
    watching((rigs, table, kind), scene, |fresh, kind| {
        let actor = falling(kind, from[0], from[1], velocity);
        fresh.hear(actor, 0, 1);
        let mut then = [0.0; 3];
        for _ in 0..2 * age {
            then = fresh.frame();
        }
        let after: Vec<_> = (0..30).map(|_| fresh.frame()).collect();
        for silence_first in [false, true] {
            watching((rigs, other, kind), scene, |late, _| {
                if silence_first {
                    late.hear(standing(kind, 1.0, 0.001), 0, 1);
                }
                let put = late.hear(actor, u64::from(age), 100);
                assert!(far_apart(put, then) < 0.02, "silence {silence_first}: put at {put:?}, not {then:?}");
                for (frame, expected) in (1..).zip(&after) {
                    let drawn = late.frame();
                    assert!(
                        far_apart(drawn, *expected) < 0.02,
                        "silence {silence_first}, frame {frame}: at {drawn:?}, not {expected:?}"
                    );
                }
            });
        }
    });
}

fn far_apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|axis| (a[axis] - b[axis]).abs()).fold(0.0, f32::max)
}

#[test]
fn a_first_word_that_is_old_is_drawn_where_its_age_has_it() {
    let velocity = [4.0, 0.0, 1.0];
    with_tables(|rigs, table, other, kind| {
        let mut on = |scene: &Ground, from| {
            drawn_where_its_age_has_it((rigs, table, other, kind), scene, from, velocity);
        };
        on(&flat(0), [5.0, 4.0]);
        // A wall beside the way.
        on(&cube_wall(12.0), [5.0, 4.0]);
        // A wall its fall has taken it below the top of by the time it comes to it.
        on(&cube_wall(2.9), [5.0, 3.0]);
        let mut on = |scene: &FacetGround, from| {
            drawn_where_its_age_has_it((rigs, table, other, kind), scene, from, velocity);
        };
        on(&FacetGround::around_camera(|_, _| 0.0), [5.0, 4.0]);
        on(&facet_wall(12.0), [3.6, 3.0]);
        on(&facet_wall(2.9), [3.6, 3.0]);
    });
}

#[test]
fn a_first_word_that_is_old_comes_over_a_lip_as_one_heard_in_time_does() {
    with_tables(|rigs, table, other, kind| {
        drawn_where_its_age_has_it((rigs, table, other, kind), &cube_lip(), LIP, LIP_VELOCITY);
        drawn_where_its_age_has_it((rigs, table, other, kind), &facet_lip(), FACET_LIP, LIP_VELOCITY);
    });
}

/// Where the ground held ends, a fall stops; one told beyond, where the ground has no say, is drawn there.
fn stops_at_the_edge_of_the_held_ground<S: Scene>(tables: (&Rigs<'_>, &mut Table<'_>, u8), scene: &S) {
    watching(tables, scene, |watch, kind| {
        watch.hear(falling(kind, 7.0, 1.0, [4.0, 0.0, 0.0]), 0, 1);
        let mut drawn = [0.0; 3];
        for _ in 0..20 {
            drawn = watch.frame();
        }
        assert!(drawn[0] <= 8.0 - watch.habitus.radius + 0.005, "drawn past the held ground, at {}", drawn[0]);
        // Told beyond it, where every box is in the ground, so it is looked at without the check for that.
        let told = [ToldActor { wire: falling(kind, 9.0, 0.5, [0.0; 3]), silent: 0 }];
        watch.remotes.follow(watch.rigs, watch.table, &told, 20, OWN, Some(scene));
        for _ in 0..60 {
            advance_over(&mut watch.remotes, watch.rigs, watch.table, DT, scene);
        }
        let drawn = in_chunk(watch.table.position_of(entry(&watch.remotes, 1).handle).expect("drawn"));
        assert!((drawn[0] - 9.0).abs() < 0.02, "left at {}, told at 9", drawn[0]);
    });
}

#[test]
fn a_fall_stops_across_where_the_held_ground_ends_and_is_followed_beyond_it() {
    let cubes = Ground(vec![below(0.0), [[8.0, f32::MAX], [f32::MIN, f32::MAX]]]);
    let mut facets = FacetGround::around_camera(|_, _| 0.0);
    facets.chunks.retain(|at, _| at.x != CAMERA.chunk[0] + 1);
    with_tables(|rigs, table, _, kind| {
        stops_at_the_edge_of_the_held_ground((rigs, table, kind), &cubes);
        stops_at_the_edge_of_the_held_ground((rigs, table, kind), &facets);
    });
}

/// Over a lip it clears by five centimetres in one tick of the server, and would not in two halves of one.
const LIP: [f32; 2] = [5.58, 2.05];
const FACET_LIP: [f32; 2] = [5.58, 4.05];
const LIP_VELOCITY: [f32; 3] = [5.0, -4.0, 0.0];

/// A block 2 m high from 6 m on.
fn cube_lip() -> Ground {
    Ground(vec![below(0.0), [[6.0, 10.0], [0.0, 2.0]]])
}

/// A face that rises from 4 m to a level 4 m up from 6 m on.
fn facet_lip() -> FacetGround {
    FacetGround::around_camera(|vx, _| if vx >= 12.0 { 8.0 } else { 0.0 })
}

/// Drawn, frame by frame, where the server's ticks take the actor, between the last and the next by the time passed.
/// It comes to the lip in its first tick, and then told a tick sooner, in its second, which frames longer than a tick
/// cut in two.
fn comes_down_where_the_server_does<S: Scene>(tables: (&Rigs<'_>, &mut Table<'_>, u8), scene: &S, from: [f32; 2]) {
    let (rigs, table, kind) = tables;
    let cases = [DT, 1.0 / 144.0, 1.0 / 20.0].into_iter().flat_map(|dt| [(dt, false), (dt, true)]);
    for (dt, sooner) in cases {
        watching((rigs, table, kind), scene, |watch, kind| {
            let [mut x, mut y] = from;
            let mut velocity = LIP_VELOCITY;
            if sooner {
                // What a tick before `from` is: the tick's gravity less speed down, and the way of that tick back.
                x -= velocity[0] * TICK;
                y -= velocity[1] * TICK;
                velocity[1] += watch.habitus.gravity * TICK;
            }
            let actor = falling(kind, x, y, velocity);
            let mut ticks = vec![actor.state];
            for _ in 0..16 {
                let told = *ticks.last().expect("told");
                ticks.push(scene.tick(&mut watch.cells.borrow_mut(), &watch.habitus, &told));
            }
            watch.hear(actor, 0, 1);
            let mut seconds = 0.0;
            while seconds + dt < 0.45 {
                seconds += dt;
                let drawn = watch.frame_of(dt);
                let into = seconds / TICK;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a few ticks
                let tick = into as usize;
                let [a, b] = [ticks[tick].position, ticks[tick + 1].position].map(in_chunk);
                #[allow(clippy::cast_precision_loss)] // a few ticks
                let part = into - tick as f32;
                let expected: [f32; 3] = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part);
                assert!(
                    far_apart(drawn, expected) < 0.01,
                    "frames of {dt}, sooner {sooner}, {seconds} s: at {drawn:?}, not {expected:?}"
                );
            }
        });
    }
}

#[test]
fn a_fall_comes_down_where_the_servers_ticks_take_it_however_the_frames_cut_them() {
    with_tables(|rigs, table, _, kind| {
        comes_down_where_the_server_does((rigs, table, kind), &cube_lip(), LIP);
        comes_down_where_the_server_does((rigs, table, kind), &facet_lip(), FACET_LIP);
    });
}

/// Told in a chunk that is not held, which `loaded` shows `frames` frames on: from then on the fall is stopped by that
/// ground, short of the wall that faces -x at `face`, and the body comes to where the fall does.
fn is_stopped_by_ground_that_comes_in<S: Scene>(
    (rigs, table, kind): (&Rigs<'_>, &mut Table<'_>, u8),
    [cold, loaded]: [&S; 2],
    face: f32,
    frames: u8,
) {
    watching((rigs, table, kind), cold, |watch, kind| {
        let told = [ToldActor { wire: falling(kind, 8.6, 3.0, [6.0, 0.0, 0.0]), silent: 0 }];
        watch.remotes.follow(watch.rigs, watch.table, &told, 1, OWN, Some(cold));
        for _ in 0..frames {
            advance_over(&mut watch.remotes, watch.rigs, watch.table, DT, cold);
        }
        for _ in 0..60 {
            advance_over(&mut watch.remotes, watch.rigs, watch.table, DT, loaded);
        }
        let fall = in_chunk(entry(&watch.remotes, 1).fall.at);
        assert!(fall[0] + watch.habitus.radius <= face + 0.005, "after {frames}: fallen through the wall, to {fall:?}");
        assert!(fall[1] < 2.0, "after {frames}: not fallen, at {fall:?}");
        let body = watch.table.position_of(entry(&watch.remotes, 1).handle).expect("drawn");
        let drawn = in_chunk(body);
        assert!(far_apart(drawn, fall) < 0.01, "after {frames}: drawn at {drawn:?}, its fall at {fall:?}");
        let clear = loaded.clear(&mut watch.cells.borrow_mut(), &watch.habitus, body);
        assert!(clear, "after {frames}: drawn in the ground, at {drawn:?}");
    });
}

#[test]
fn a_chunk_that_comes_in_under_a_fall_stops_it_and_the_body() {
    let cold = Ground(vec![below(0.0), [[8.0, f32::MAX], [f32::MIN, f32::MAX]]]);
    let loaded = Ground(vec![below(0.0), [[10.0, 11.0], [0.0, 12.0]]]);
    let facet_loaded = FacetGround::around_camera(|vx, _| if vx >= 24.0 { 24.0 } else { 0.0 });
    let mut facet_cold = FacetGround::around_camera(|_, _| 0.0);
    facet_cold.chunks.retain(|at, _| at.x != CAMERA.chunk[0] + 1);
    with_tables(|rigs, table, _, kind| {
        // While the straight carry is still short of the wall, and once it is past it.
        for frames in [6, 28] {
            is_stopped_by_ground_that_comes_in((rigs, table, kind), [&cold, &loaded], 10.0, frames);
            is_stopped_by_ground_that_comes_in((rigs, table, kind), [&facet_cold, &facet_loaded], 12.0, frames);
        }
    });
}

/// Told in the air flying at a wall that is gone `frames` frames on, all within the first tick: drawn in the end where
/// one that never had the wall before it is.
fn goes_on_once_the_wall_is_gone<S: Scene>(
    (rigs, table, kind): (&Rigs<'_>, &mut Table<'_>, u8),
    [walled, open]: [&S; 2],
    from: f32,
    frames: u8,
) {
    let end = |table: &mut Table<'_>, first: &S, frames: u8| {
        let mut end = [0.0; 3];
        watching((rigs, table, kind), first, |watch, kind| {
            let told = [ToldActor { wire: falling(kind, from, 3.0, [5.0, 0.0, 0.0]), silent: 0 }];
            watch.remotes.follow(watch.rigs, watch.table, &told, 1, OWN, Some(first));
            for _ in 0..frames {
                advance_over(&mut watch.remotes, watch.rigs, watch.table, DT, first);
            }
            for _ in 0..60 {
                advance_over(&mut watch.remotes, watch.rigs, watch.table, DT, open);
            }
            end = in_chunk(watch.table.position_of(entry(&watch.remotes, 1).handle).expect("drawn"));
        });
        end
    };
    let expected = end(table, open, 0);
    let drawn = end(table, walled, frames);
    assert!(far_apart(drawn, expected) < 0.01, "wall gone after {frames} frames: at {drawn:?}, not {expected:?}");
}

#[test]
fn a_wall_removed_within_the_first_tick_no_longer_stops_the_fall() {
    let cubes = [cube_wall(12.0), flat(0)];
    let facets = [facet_wall(12.0), FacetGround::around_camera(|_, _| 0.0)];
    with_tables(|rigs, table, _, kind| {
        // Before the first frame, and halfway through the tick.
        for frames in [0, 1] {
            goes_on_once_the_wall_is_gone((rigs, table, kind), [&cubes[0], &cubes[1]], 5.58, frames);
            goes_on_once_the_wall_is_gone((rigs, table, kind), [&facets[0], &facets[1]], 4.15, frames);
        }
    });
}

/// A zombie, which neither flies nor climbs, told rising at its own walking pace: drawn where the server's ticks of
/// that zombie walking on take it, up and over a ledge it clears.
fn rises_over_a_ledge_as_the_server_has_it<S: Scene>(
    tables: (&Rigs<'_>, &mut Table<'_>, u8),
    scene: &S,
    [x, y]: [f32; 2],
    [face, top]: [f32; 2],
) {
    watching(tables, scene, |watch, kind| {
        let mut actor = falling(kind, x, y, [watch.habitus.walk_speed, 5.2, 0.0]);
        // Facing +x, and walking forward.
        actor.state.yaw = u16::MAX / 4 + 1;
        let input = MoveInput { forward: movement::FULL_INPUT, yaw: actor.state.yaw, ..MoveInput::neutral() };
        let mut ticks = vec![actor.state];
        for _ in 0..16 {
            let told = *ticks.last().expect("told");
            let cells = &mut watch.cells.borrow_mut();
            ticks.push(scene.server_tick(cells, &watch.habitus, &told, input));
        }
        let end = in_chunk(ticks[13].position);
        assert!(end[0] > face && (end[1] - top).abs() < 0.01, "the server has it over the ledge, not at {end:?}");
        watch.hear(actor, 0, 1);
        for (tick, then) in ticks.iter().enumerate().take(14).skip(1) {
            watch.frame();
            let drawn = watch.frame();
            let expected = in_chunk(then.position);
            assert!(far_apart(drawn, expected) < 0.01, "tick {tick}: at {drawn:?}, not {expected:?}");
        }
    });
}

#[test]
fn a_zombie_told_rising_goes_up_and_over_the_ledge_the_server_takes_it_over() {
    let cubes = Ground(vec![below(0.0), [[6.0, 10.0], [0.0, 1.5]]]);
    let (kind, _) = zombie();
    with_tables(|rigs, table, _, _| {
        rises_over_a_ledge_as_the_server_has_it((rigs, table, kind), &cubes, [5.2, 1.1], [6.0, 1.5]);
        rises_over_a_ledge_as_the_server_has_it((rigs, table, kind), &facet_lip(), [5.2, 3.6], [6.0, 4.0]);
    });
}

/// Where the body of the one actor `remotes` has heard of is drawn.
fn body(remotes: &Remotes, table: &Table<'_>) -> [f32; 3] {
    in_chunk(table.position_of(entry(remotes, 1).handle).expect("drawn"))
}

/// Told flying at a wall that is gone once the carry has run out: the body stays where the fall ended.
fn stays_once_the_carry_is_over<S: Scene>(
    (rigs, table, kind): (&Rigs<'_>, &mut Table<'_>, u8),
    [walled, open]: [&S; 2],
    from: f32,
    tick_hz: u32,
) {
    let mut remotes = eased_with(SHIPPED_EASING, tick_hz);
    let told = [ToldActor { wire: falling(kind, from, 6.0, [5.0, 0.0, 0.0]), silent: 0 }];
    remotes.follow(rigs, table, &told, 1, OWN, Some(walled));
    for _ in 0..90 {
        advance_over(&mut remotes, rigs, table, DT, walled);
    }
    let ended = body(&remotes, table);
    assert!(ended[0] < from + 2.45, "{tick_hz} Hz: not stopped by the wall, at {ended:?}");
    for dt in [0.0, DT, DT, DT] {
        advance_over(&mut remotes, rigs, table, dt, open);
        let drawn = body(&remotes, table);
        assert!(far_apart(drawn, ended) < 0.001, "{tick_hz} Hz: moved on, from {ended:?} to {drawn:?}");
    }
    remotes.retire(table, 1);
}

#[test]
fn a_wall_removed_after_the_carry_has_run_out_does_not_move_the_body() {
    let cubes = [cube_wall(12.0), flat(0)];
    let facets = [facet_wall(12.0), FacetGround::around_camera(|_, _| 0.0)];
    with_tables(|rigs, table, _, kind| {
        for tick_hz in [20, 30, 60] {
            stays_once_the_carry_is_over((rigs, table, kind), [&cubes[0], &cubes[1]], 3.3, tick_hz);
            stays_once_the_carry_is_over((rigs, table, kind), [&facets[0], &facets[1]], 2.8, tick_hz);
        }
    });
}

/// Told flying at 5 m/s where the ground changes from `first` to `then` halfway through the first tick: a frame of no
/// time leaves the body where it is, and the frames after take it no farther than its speed and the easing.
fn is_not_jumped_by_ground_that_changes<S: Scene>(
    (rigs, table, kind): (&Rigs<'_>, &mut Table<'_>, u8),
    [first, then]: [&S; 2],
    from: f32,
) {
    let mut remotes = eased_with(SHIPPED_EASING, SHIPPED_TICK_HZ);
    let gravity = remotes.habitus.of(kind).expect("a habitus").gravity;
    let told = [ToldActor { wire: falling(kind, from, 3.0, [5.0, 0.0, 0.0]), silent: 0 }];
    remotes.follow(rigs, table, &told, 1, OWN, Some(first));
    advance_over(&mut remotes, rigs, table, DT, first);
    let before = body(&remotes, table);
    advance_over(&mut remotes, rigs, table, 0.0, then);
    let mut last = body(&remotes, table);
    assert!(far_apart(last, before) < 0.001, "jumped with no time passed, from {before:?} to {last:?}");
    // What the change takes the fall off by, half a tick's way at most, and the part of it a frame eases.
    #[allow(clippy::cast_precision_loss)] // a small rate
    let eased = 0.1 * (1.0 - (-(SHIPPED_EASING.blend_per_s as f32) * DT).exp());
    for frame in 2..=30_u8 {
        advance_over(&mut remotes, rigs, table, DT, then);
        let drawn = body(&remotes, table);
        let across = (drawn[0] - last[0]).abs();
        let down = (drawn[1] - last[1]).abs();
        let fastest = gravity * f32::from(frame) * DT;
        assert!(across <= 5.0 * DT + eased + 0.002, "frame {frame}: {across} across");
        assert!(down <= fastest * DT + eased + 0.002, "frame {frame}: {down} down");
        last = drawn;
    }
    remotes.retire(table, 1);
}

#[test]
fn ground_that_changes_halfway_through_a_tick_does_not_jump_the_body() {
    let cubes = [cube_wall(12.0), flat(0)];
    let facets = [facet_wall(12.0), FacetGround::around_camera(|_, _| 0.0)];
    with_tables(|rigs, table, _, kind| {
        // The wall removed, and one put up.
        for [first, then] in [[0, 1], [1, 0]] {
            is_not_jumped_by_ground_that_changes((rigs, table, kind), [&cubes[first], &cubes[then]], 5.58);
            is_not_jumped_by_ground_that_changes((rigs, table, kind), [&facets[first], &facets[then]], 4.15);
        }
    });
}
