//! A walker told on faceted ground is carried through it between two words: to where the server's own steps have it
//! from the same word, and never into solid ground.

use mork_core::movement::facets::Mark;
use mork_core::movement::{FULL_INPUT, MoveInput};

use super::*;

const HZ: u32 = SHIPPED_TICK_HZ;
const DT: f32 = 1.0 / 60.0;
/// The heading +x.
const EAST: u16 = 16_384;
/// The ticks a walker has walked before it is told of: it has its speed.
const LEAD: usize = 6;
/// The side of a wall, a step or an edge that faces a walker, in voxels and in metres across the chunk.
const FACE: i32 = 12;
const FACE_X: f32 = 6.0;

/// A zombie on `ground`, as the server walks it and as the client is told of it.
struct Walker<'p, 'r, 'a> {
    rigs: &'p Rigs<'r>,
    table: &'p mut Table<'a>,
    remotes: Remotes<'static>,
    kind: u8,
    habitus: MorkHabitus,
    cells: Box<facets::Cells>,
}

impl Walker<'_, '_, '_> {
    /// Where the server has it on each of `ticks` ticks, as it walks on at `yaw` from `state`, which is the first.
    fn server(&mut self, ground: &FacetGround, state: ActorState, yaw: u16, ticks: usize) -> Vec<ActorState> {
        let reach = facets::Reach::of(&self.habitus, HZ, ground.walk);
        let input = MoveInput { forward: FULL_INPUT, yaw, ..MoveInput::neutral() };
        let mut out = vec![state];
        for tick in 0..ticks {
            out.push(facets::step_actor(&mut self.cells, &reach, &out[tick], input, ground).state);
        }
        out
    }

    /// The word of it that reaches the client once it has walked `LEAD` ticks at `yaw` from `from`, metres in the
    /// camera's chunk.
    fn word(&mut self, ground: &FacetGround, [x, z]: [f32; 2], yaw: u16) -> ActorWire {
        let top = drawn_ground_height(ground, &self.habitus, MorkPosition { offset: [x, FLOOR_M, z], ..CAMERA });
        let position = MorkPosition { offset: [x, top, z], ..CAMERA };
        let heading = heading_radians(yaw);
        let speed = self.habitus.walk_speed;
        let velocity = [heading.sin() * speed, 0.0, heading.cos() * speed];
        let first = ActorState { position, velocity, grounded: true, yaw, ..ActorState::default() };
        let state = self.server(ground, first, yaw, LEAD)[LEAD];
        heard(&ActorWire { id: 1, incarnation: 1, kind: self.kind, state, ..ActorWire::default() })
    }

    fn hear(&mut self, ground: &FacetGround, wire: ActorWire, newest: u64) {
        let told = [ToldActor { wire, silent: 0 }];
        self.remotes.follow(self.rigs, self.table, &told, newest, OWN, Some(ground));
    }

    /// Draws a frame, and returns where the carry and the body are then, metres in the camera's chunk.
    fn frame(&mut self, ground: &FacetGround) -> [[f32; 3]; 2] {
        advance_over(&mut self.remotes, self.rigs, self.table, DT, ground);
        let entry = entry(&self.remotes, 1);
        [entry.carried, self.table.position_of(entry.handle).expect("drawn")].map(in_chunk)
    }

    /// Whether its box overlaps solid ground at `at`, metres in the camera's chunk.
    fn overlaps(&mut self, ground: &FacetGround, at: [f32; 3]) -> bool {
        let position = MorkPosition { offset: [0.0; 3], ..CAMERA }.moved(at).expect("near");
        facets::overlaps_solid(&mut self.cells, &self.habitus, &position, ground)
    }

    /// The ends of the parts of its way that are walked, metres in the camera's chunk.
    fn ends(&self) -> Vec<[f32; 3]> {
        let entry = entry(&self.remotes, 1);
        let from = in_chunk(entry.told.position);
        let walked = entry.carry.ends[..entry.carry.walked].iter();
        walked.map(|end| [0, 1, 2].map(|axis| from[axis] + end[axis])).collect()
    }

    /// Hears `wire`, draws the frames until its next word is due and holds the carry to the server's ticks from the
    /// same word and to the ground. Returns those ticks, metres in the camera's chunk.
    #[track_caller]
    fn follows_the_server(&mut self, ground: &FacetGround, wire: ActorWire) -> Vec<[f32; 3]> {
        self.hear(ground, wire, 1);
        let mut counted = 0;
        for _ in 0..30 {
            self.frame(ground);
            counted += self.remotes.carried();
        }
        let ticks = self.server(ground, wire.state, wire.state.yaw, STRIDES);
        let ticks: Vec<_> = ticks.iter().map(|state| in_chunk(state.position)).collect();
        let ends = self.ends();
        assert!(ends.len() >= STRIDES, "only {} parts of its way are walked", ends.len());
        for (part, (end, tick)) in ends.iter().zip(&ticks[1..]).enumerate() {
            let [across, up] = rounding(part + 1);
            let off = [0, 1, 2].map(|axis| (end[axis] - tick[axis]).abs());
            assert!(
                off[0] <= across && off[2] <= across && off[1] <= up,
                "at the end of part {} it is carried to {end:?}, and the server has it at {tick:?}",
                part + 1
            );
            assert!(!self.overlaps(ground, *end), "at the end of part {} it is in the ground, at {end:?}", part + 1);
        }
        assert!(counted > 0, "it is never counted as carried over the ground");
        ticks
    }
}

/// How far across and up a place `ticks` ticks from a word may be off for the wire's rounding of it alone: half a step
/// of the place and half a step of the speed over that time, and what both make along a slope at the walk limit.
fn rounding(ticks: usize) -> [f32; 2] {
    #[allow(clippy::cast_precision_loss)] // a floor interval's
    let seconds = ticks as f32 / HZ as f32;
    let across = mork_core::protocol::OFFSET_QUANTUM_METRES / 2.0 + seconds / 512.0;
    [across, across * 2.0 * 1.192]
}

/// The height the searches for the ground under a walker begin about, in metres.
const FLOOR_M: f32 = 4.0;

/// `wire` as it comes out of a datagram.
fn heard(wire: &ActorWire) -> ActorWire {
    let bytes = snapshot(1, &[*wire]);
    let (_, records) = actors_in(&bytes).expect("a snapshot");
    records.actors().next().expect("its actor")
}

/// Where `position` is from the low corner of the camera's chunk.
fn in_chunk(position: MorkPosition) -> [f32; 3] {
    MorkPosition { offset: [0.0; 3], ..CAMERA }.to(&position)
}

/// A floor at `FLOOR_M` with `mark` put on each voxel of the camera's chunk that `of` names.
fn marked(mark: Mark, of: impl Fn([i32; 3]) -> bool) -> FacetGround {
    let mut ground = FacetGround::around_camera(|_, _| f64::from(FLOOR_M / VOXEL_METRES));
    mark_where(&mut ground, mark, of);
    ground
}

fn mark_where(ground: &mut FacetGround, mark: Mark, of: impl Fn([i32; 3]) -> bool) {
    let chunk = ground.chunks.get_mut(&ChunkPos::new(CAMERA.chunk[0], CAMERA.chunk[1], CAMERA.chunk[2]));
    let chunk = chunk.expect("the camera's chunk");
    for voxel in (0..16 * 16 * 16).map(|n| [n % 16, n / 16 % 16, n / 256]) {
        if of(voxel) {
            chunk.set_mark(voxel.map(|n| usize::try_from(n).expect("in the chunk")), Some(mark));
        }
    }
}

/// A wall of blocks across the way at `FACE`, from the floor up.
fn wall(voxel: [i32; 3]) -> bool {
    voxel[0] == FACE && voxel[1] >= 8
}

/// A plane that rises by `along` a metre toward +x and by `aside` toward +z.
fn slope(along: f64, aside: f64) -> FacetGround {
    FacetGround::around_camera(move |vx, vz| 8.0 + along * (vx - 8.0) + aside * (vz - 8.0))
}

fn with_walker(run: impl FnOnce(&mut Walker<'_, '_, '_>)) {
    let shared = crate::tests_support::base_shared();
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("the zombie");
    let habitus = *shared.actors().habitus_table().of(kind).expect("its habitus");
    with_tables(|rigs, table, _, _| {
        let cells = Box::new(facets::Cells::new(facets::Limit::FIFTY_DEGREES));
        let remotes = eased_with(SHIPPED_EASING, HZ);
        let mut walker = Walker { rigs, table, remotes, kind, habitus, cells };
        run(&mut walker);
        walker.remotes.retire(walker.table, 1);
    });
}

/// How far across the chunk a walker of `habitus` is to start for it to touch `FACE_X` `seconds` after its word.
fn start_for(habitus: &MorkHabitus, seconds: f32) -> f32 {
    #[allow(clippy::cast_precision_loss)] // a few ticks
    let lead = LEAD as f32 / HZ as f32;
    FACE_X - habitus.radius - habitus.walk_speed * (lead + seconds)
}

#[test]
fn a_told_walker_is_carried_up_to_a_wall_and_along_it() {
    let ground = marked(Mark::Whole, wall);
    with_walker(|walker| {
        for yaw in [EAST, EAST - 8192, EAST + 5000] {
            let from = [start_for(&walker.habitus, 0.2), 4.0];
            let wire = walker.word(&ground, from, yaw);
            let ticks = walker.follows_the_server(&ground, wire);
            let contact = FACE_X - walker.habitus.radius;
            assert!((ticks[STRIDES][0] - contact).abs() < 0.001, "the server has it at the wall: {ticks:?}");
            walker.remotes.retire(walker.table, 1);
        }
    });
}

/// What a wall took of a walker's speed it gets back past the wall's end as quickly as its kind does.
#[test]
fn a_told_walker_is_carried_along_a_wall_and_on_past_its_end() {
    let ground = marked(Mark::Whole, |voxel| wall(voxel) && voxel[2] < 8);
    with_walker(|walker| {
        // It comes to the wall 0.1 s after its word, which told against it would not say where it wants to go. Its
        // trailing side passes the wall's end between two ticks, or the wire's rounding would say at which it is free.
        #[allow(clippy::cast_precision_loss)] // a few ticks
        let way = |seconds: f32| {
            walker.habitus.walk_speed * std::f32::consts::FRAC_1_SQRT_2 * (LEAD as f32 / HZ as f32 + seconds)
        };
        let contact = FACE_X - walker.habitus.radius;
        let from = [contact - way(0.1), 4.0 + walker.habitus.radius - way(0.28)];
        let wire = walker.word(&ground, from, 8192);
        let ticks = walker.follows_the_server(&ground, wire);
        assert!((ticks[6][0] - contact).abs() < 0.001, "the server has it at the wall: {ticks:?}");
        assert!(ticks[STRIDES][0] > contact + 0.05, "the server has it past the wall: {ticks:?}");
    });
}

/// A body that is drawn ahead of its word goes no farther than its way, which ends at a wall.
#[test]
fn a_body_ahead_of_its_told_walker_is_held_before_a_wall() {
    let ground = marked(Mark::Whole, wall);
    with_walker(|walker| {
        let contact = FACE_X - walker.habitus.radius;
        let wire = |x: f32, speed: f32| {
            let position = MorkPosition { offset: [x, FLOOR_M, 4.0], ..CAMERA };
            let state = ActorState { position, velocity: [speed, 0.0, 0.0], grounded: true, ..ActorState::default() };
            heard(&ActorWire { id: 1, incarnation: 1, kind: walker.kind, state, ..ActorWire::default() })
        };
        let (near, back) = (wire(contact - 0.1, 0.0), wire(contact - 0.6, 3.0));
        walker.hear(&ground, near, 1);
        walker.frame(&ground);
        walker.hear(&ground, back, 1 + STRIDES as u64);
        for frame in 0..30 {
            let [_, body] = walker.frame(&ground);
            assert!(body[0] <= contact + 0.001, "frame {frame}: {} m into the wall", body[0] - contact);
        }
    });
}

#[test]
fn a_told_walker_is_carried_up_down_and_across_a_slope() {
    with_walker(|walker| {
        for (along, aside) in
            [(0.577, 0.0), (-0.577, 0.0), (1.1, 0.0), (-1.1, 0.0), (0.0, 0.6), (0.5, -0.5), (-0.4, 0.7)]
        {
            let ground = slope(along, aside);
            let wire = walker.word(&ground, [3.5, 4.0], EAST);
            let ticks = walker.follows_the_server(&ground, wire);
            #[allow(clippy::cast_possible_truncation)] // a slope's tangent
            let rises = (ticks[STRIDES][0] - ticks[0][0]) * along as f32;
            assert!(
                (ticks[STRIDES][1] - ticks[0][1] - rises).abs() < 0.01,
                "the server has it on the slope: {ticks:?}"
            );
            walker.remotes.retire(walker.table, 1);
        }
    });
}

#[test]
fn a_told_walker_is_carried_up_a_step() {
    let ground = marked(Mark::Whole, |voxel| voxel[0] >= FACE && voxel[1] == 8);
    with_walker(|walker| {
        let from = [start_for(&walker.habitus, 0.2), 4.0];
        let wire = walker.word(&ground, from, EAST);
        let ticks = walker.follows_the_server(&ground, wire);
        assert!((ticks[STRIDES][1] - ticks[0][1] - VOXEL_METRES).abs() < 0.001, "the server has it up it: {ticks:?}");
    });
}

#[test]
fn a_told_walker_is_carried_over_an_edge_and_falls_past_it() {
    let ground = marked(Mark::Nothing, |voxel| voxel[0] >= FACE && (2..8).contains(&voxel[1]));
    with_walker(|walker| {
        // Off the edge once its trailing side is past it.
        let from = [start_for(&walker.habitus, 0.2) + 2.0 * walker.habitus.radius, 4.0];
        let wire = walker.word(&ground, from, EAST);
        let ticks = walker.follows_the_server(&ground, wire);
        assert!(ticks[0][1] - ticks[STRIDES][1] > 0.3, "the server has it falling: {ticks:?}");
    });
}

/// A wall put down in the way of a walker that is under way stops its carry and its body before it, however much of
/// the way had been walked already.
#[test]
fn a_told_walker_is_carried_no_farther_than_a_block_put_down_in_its_way() {
    with_walker(|walker| {
        for frames in [0, 3, 7, 12] {
            let mut ground = marked(Mark::Whole, |_| false);
            // The block fills the voxel next to the one its front is in.
            #[allow(clippy::cast_precision_loss)] // a few frames
            let from = [start_for(&walker.habitus, frames as f32 * DT + 0.02), 4.0];
            let wire = walker.word(&ground, from, EAST);
            walker.hear(&ground, wire, 1);
            for _ in 0..frames {
                walker.frame(&ground);
            }
            mark_where(&mut ground, Mark::Whole, wall);
            walker.remotes.placed_at(1);
            let contact = FACE_X - walker.habitus.radius;
            for frame in frames..30 {
                for at in walker.frame(&ground) {
                    assert!(at[0] <= contact + 0.001, "frame {frame}, built at {frames}: {} m in", at[0] - contact);
                }
            }
            let ends = walker.ends();
            assert!(ends.iter().all(|end| end[0] <= contact), "its way goes on into the block: {ends:?}");
            assert!(contact - ends[ends.len() - 1][0] < 0.001, "its way ends short of the block: {ends:?}");
            walker.remotes.placed_at(0);
            walker.remotes.retire(walker.table, 1);
        }
    });
}

/// The frames that bring words are not those in which all walkers ask the ground.
#[test]
fn walkers_told_on_one_tick_ask_for_their_way_over_facets_in_both_its_frames() {
    let ground = marked(Mark::Whole, |_| false);
    let shared = crate::tests_support::base_shared();
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("the zombie");
    with_tables_of(8, |rigs, table, _, _| {
        let told: Vec<_> = (0..8_u8)
            .map(|id| {
                let position = MorkPosition { offset: [3.0, FLOOR_M, 0.5 + f32::from(id)], ..CAMERA };
                let state = ActorState { position, velocity: [3.0, 0.0, 0.0], grounded: true, ..ActorState::default() };
                let wire = ActorWire { id: id.into(), incarnation: 1, kind, state, ..ActorWire::default() };
                ToldActor { wire, silent: 0 }
            })
            .collect();
        let mut remotes = eased_with(SHIPPED_EASING, HZ);
        remotes.follow(rigs, table, &told, 1, OWN, Some(&ground));
        let mut walked = 0;
        let asked: [usize; 6] = std::array::from_fn(|_| {
            advance_over(&mut remotes, rigs, table, DT, &ground);
            let before = std::mem::replace(&mut walked, (0..8).map(|id| entry(&remotes, id).carry.walked).sum());
            walked - before
        });
        // The first frame has each one's first part to walk, and half of them their second.
        assert_eq!(asked, [12, 4, 4, 4, 4, 4]);
        remotes.follow(rigs, table, &[], 2, OWN, Some(&ground));
    });
}

/// A block that is put down where a walker has been draws it nowhere, on the flat and on a slope, and also when another
/// is put down right before it.
#[test]
fn a_block_put_down_behind_a_told_walker_does_not_draw_it_back() {
    with_walker(|walker| {
        // Across it goes past the corner of the one and comes within a part's way of the other.
        let cases = [0.0, 0.577, -0.577].into_iter().flat_map(|along| [(along, false), (along, true)]);
        for (along, across) in cases {
            let mut ground = slope(along, 0.0);
            let start = MorkPosition { offset: [3.1, FLOOR_M, 4.0], ..CAMERA };
            let top = drawn_ground_height(&ground, &walker.habitus, start);
            let position = MorkPosition { offset: [3.1, top, 4.0], ..CAMERA };
            let velocity = if across { [2.121, 0.0, 2.121] } else { [3.0, 0.0, 0.0] };
            let state = ActorState { position, velocity, grounded: true, ..ActorState::default() };
            let wire = ActorWire { id: 1, incarnation: 1, kind: walker.kind, state, ..ActorWire::default() };
            walker.hear(&ground, heard(&wire), 1);
            let mut last = [0.0; 3];
            for _ in 0..28 {
                [_, last] = walker.frame(&ground);
            }
            // Clear of where it was told and of where it is, and in its way between the two and right before it. Between
            // two ticks the way is a straight line, which lies within 3 mm of the slope.
            mark_where(&mut ground, Mark::Whole, |[x, _, z]| if across { x == 9 || (x, z) == (7, 7) } else { x == 7 });
            for at in [last, in_chunk(position)] {
                assert!(!walker.overlaps(&ground, [at[0], at[1] + 0.003, at[2]]), "clear of it at {at:?}");
            }
            let barred: Vec<_> = walker.ends().iter().map(|end| walker.overlaps(&ground, *end)).collect();
            assert!(barred.contains(&true), "the block is in its way");
            assert_eq!(barred.last(), Some(&across), "so is the one before it");
            walker.remotes.placed_at(1);
            for frame in 0..20 {
                let [_, body] = walker.frame(&ground);
                let case = format!("{along}, {across}, frame {frame}");
                assert!(body[0] >= last[0] - 0.001, "{case}: drawn back to {body:?} from {last:?}");
                assert!(!walker.overlaps(&ground, [body[0] - 0.001, body[1] + 0.003, body[2]]), "{case}: {body:?}");
                last = body;
            }
            walker.remotes.placed_at(0);
            walker.remotes.retire(walker.table, 1);
        }
    });
}

/// The word after a lost one has the walker past an edge and below it: closing on it takes the body around the edge.
#[test]
fn a_told_walker_that_loses_a_word_comes_down_past_an_edge_and_not_through_it() {
    // The pit is long enough for the walker not to come to its other end.
    let sooner = 6;
    let ground = marked(Mark::Nothing, |voxel| voxel[0] >= FACE - sooner && (2..8).contains(&voxel[1]));
    with_walker(|walker| {
        for late in 0..STRIDES {
            // Off the edge `late` ticks after the word that is lost.
            #[allow(clippy::cast_precision_loss)] // a few ticks and voxels
            let start = start_for(&walker.habitus, (STRIDES + late) as f32 / HZ as f32) + 2.0 * walker.habitus.radius
                - sooner as f32 * VOXEL_METRES;
            let wire = walker.word(&ground, [start, 4.0], EAST);
            let ticks = walker.server(&ground, wire.state, EAST, 2 * STRIDES);
            walker.hear(&ground, wire, 1);
            let frame = |walker: &mut Walker<'_, '_, '_>| {
                let [_, [x, y, z]] = walker.frame(&ground);
                assert!(!walker.overlaps(&ground, [x, y + 0.02, z]), "{late} ticks late: into the edge, at {x}, {y}");
            };
            (0..4 * STRIDES).for_each(|_| frame(walker));
            let next = heard(&ActorWire { state: ticks[2 * STRIDES], ..wire });
            walker.hear(&ground, next, 1 + 2 * STRIDES as u64);
            (0..2 * STRIDES).for_each(|_| frame(walker));
            walker.remotes.retire(walker.table, 1);
        }
    });
}

/// A walker told in turn is drawn with its middle on ground that rolls, as the carry and the correction of its height
/// have it together, looked at once a tick.
#[test]
fn a_told_walker_s_middle_is_drawn_on_rolling_ground() {
    const LIMIT_M: f32 = 0.05;
    let ground = FacetGround::around_camera(|vx, vz| 8.0 + 2.0 * (vx / 5.0).sin() + (vz / 4.0).cos());
    with_walker(|walker| {
        walker.habitus.walk_speed = 3.0;
        let thin = MorkHabitus { radius: 0.001, ..walker.habitus };
        for yaw in [EAST, EAST - 8192, EAST + 5000] {
            let mut wire = walker.word(&ground, [1.0, 4.0], yaw);
            let (mut worst, mut newest) = (0.0_f32, 1);
            for word in 0..4 {
                walker.hear(&ground, wire, newest);
                for frame in 0..2 * STRIDES {
                    walker.frame(&ground);
                    let drawn = rendered_position(walker.table, entry(&walker.remotes, 1).handle);
                    if word > 0 || frame > 20 {
                        worst = worst.max((height(drawn) - drawn_ground_height(&ground, &thin, drawn)).abs());
                    }
                }
                let state = walker.server(&ground, wire.state, yaw, STRIDES)[STRIDES];
                wire = heard(&ActorWire { state, ..wire });
                newest += STRIDES as u64;
            }
            assert!(worst <= LIMIT_M, "heading {yaw}: {worst} m off the ground");
            walker.remotes.retire(walker.table, 1);
        }
    });
}

/// What is under the end of the walked way of `walker`, where it stands: by the ground under its middle alone, and by
/// that under its whole box. Where the box still rests on a rim across x but the middle is over the slope past it, the
/// second is what is under the box `RIM_M` beside that.
fn looks(walker: &mut Walker<'_, '_, '_>, ground: &FacetGround) -> Option<(Option<Under>, Under)> {
    let remote = *entry(&walker.remotes, 1);
    let there = remote.told.position.moved(remote.carry.end()).expect("near");
    if !remote.carry.stands() {
        return None;
    }
    let of = (ground, &walker.habitus);
    let middle = under_way(&mut walker.cells, &remote, of, there);
    for aside in [[0.1, 0.0, 0.0], [0.0, 0.1, 0.0], [0.0, 0.0, -0.1]] {
        let beside = there.moved(aside).expect("near");
        let under = under_way(&mut walker.cells, &remote, of, beside);
        assert_eq!(under, None, "a body {aside:?} beside its way is over other ground than the step found");
    }
    let mut whole = |to| Under::of(to, look_under(&mut walker.cells, &remote, of, [there, there, to]));
    let under = match (middle, whole(there)) {
        (Some(Under::Slope { lift, .. }), Under::Other) => {
            let beside = [RIM_M, -RIM_M].map(|x| whole(there.moved([x, 0.0, 0.0]).expect("near")));
            beside.into_iter().find(|under| *under != Under::Other).map_or(Under::Other, |under| match under {
                Under::Slope { drop, .. } => Under::Slope { lift, drop },
                other => other,
            })
        }
        (_, under) => under,
    };
    Some((middle, under))
}

/// How far before the box has left a rim the slope past it may count: what the middle's drop may be off a plane's on
/// half a slope.
const RIM_M: f32 = 0.07;

/// A walker on its way is drawn by the height its step found and by the ground under its middle. That is what the look
/// under its whole box has, or the whole look is asked for: on a slope the middle does, and at the rim of a floor cut
/// into one it doesn't tell what bears the box.
#[test]
fn the_ground_under_a_walkers_middle_tells_what_the_look_under_its_box_does() {
    // `CONTINUOUS_DROP_SLACK_U`, and a little.
    const OFF_M: f32 = 0.032;
    // A floor up to `FACE`, where the slope goes on from it.
    let cut = |along: f64, floor: i32| {
        let mut ground = slope(along, 0.0);
        mark_where(&mut ground, Mark::Nothing, |[x, y, _]| x < FACE && y >= floor);
        mark_where(&mut ground, Mark::Whole, |[x, y, _]| x < FACE && y < floor);
        ground
    };
    let planes = [(0.0, 0.0), (0.577, 0.0), (-0.577, 0.0), (0.0, 1.1), (0.0, 0.6), (0.5, -0.5), (-0.4, 0.7)];
    let grounds = planes.map(|(along, aside)| (format!("{along}, {aside}"), slope(along, aside), 1.0));
    let rolling = FacetGround::around_camera(|vx, vz| 8.0 + 2.0 * (vx / 5.0).sin() + (vz / 4.0).cos());
    let uneven = [
        ("rolling".to_owned(), rolling, 0.5),
        ("up from a floor".to_owned(), cut(0.5, 10), 0.0),
        ("down from a floor".to_owned(), cut(-0.5, 6), 0.0),
    ];
    with_walker(|walker| {
        for (name, ground, least) in grounds.iter().chain(&uneven) {
            let (mut told, mut asked) = (0, 0);
            for yaw in [EAST, EAST - 8192, EAST + 5000, EAST + 32_768] {
                // Past `FACE` in the middle of its way.
                let from = [if yaw > 32_768 { 7.3 } else { 4.7 }, 4.0];
                let wire = walker.word(ground, from, yaw);
                walker.hear(ground, wire, 1);
                for _ in 0..30 {
                    walker.frame(ground);
                    let Some((middle, whole)) = looks(walker, ground) else { continue };
                    asked += 1;
                    told += i32::from(middle.is_some());
                    match (middle, whole) {
                        (None, _) | (Some(Under::Other), Under::Other) => {}
                        (Some(Under::Slope { lift, drop }), Under::Slope { lift: up, drop: down }) => {
                            assert!((lift - up).abs() < OFF_M, "{name}, {yaw}: {middle:?} and {whole:?}");
                            assert!((drop - down).abs() < OFF_M, "{name}, {yaw}: {middle:?} and {whole:?}");
                        }
                        _ => panic!("{name}, {yaw}: {middle:?} under its middle and {whole:?} under its box"),
                    }
                }
                walker.remotes.retire(walker.table, 1);
            }
            eprintln!("{name}: {told} of {asked}");
            assert!(f64::from(told) >= least * f64::from(asked), "{name}: {told} of {asked}");
        }
    });
}

/// Until the mesh of an edit is there, a walker is drawn on the ground that is drawn, and not on the one it walks.
#[test]
fn a_told_walker_is_drawn_on_the_ground_that_is_drawn() {
    let layers = f64::from(FLOOR_M / VOXEL_METRES);
    let level = |up: f64| FacetGround::around_camera(move |_, _| layers + up);
    with_walker(|walker| {
        let wire = walker.word(&level(0.0), [3.0, 4.0], EAST);
        let ground = SplitFacetGround { auth: level(0.0), drawn: level(0.2) };
        let told = [ToldActor { wire, silent: 0 }];
        walker.remotes.follow(walker.rigs, walker.table, &told, 1, OWN, Some(&ground));
        for frame in 0..25 {
            advance_over(&mut walker.remotes, walker.rigs, walker.table, DT, &ground);
            let over = in_chunk(rendered_position(walker.table, entry(&walker.remotes, 1).handle))[1] - FLOOR_M;
            assert!(
                over > 0.05,
                "frame {frame}: drawn {over} m over the ground walked, and the ground drawn is at 0.1"
            );
        }
    });
}

/// What the height a walker is drawn at may change by in a frame.
const LEAP_M: f32 = 0.12;

/// No ground is known where a chunk is not held: the walker waits where it has come to, and is carried on once the chunk
/// is there again.
#[test]
fn a_told_walker_waits_while_the_chunk_under_it_is_cold() {
    const COLD_FRAMES: usize = 8;
    let cold = ChunkPos::new(CAMERA.chunk[0], CAMERA.chunk[1], CAMERA.chunk[2]);
    with_walker(|walker| {
        for (along, before) in [(0.3, 1), (0.3, 7), (-0.3, 12), (0.0, 12)] {
            let mut ground = slope(along, 0.0);
            let wire = walker.word(&ground, [3.0, 4.0], EAST);
            walker.hear(&ground, wire, 1);
            let mut drawn = 0.0;
            let mut draw = |walker: &mut Walker<'_, '_, '_>, ground: &FacetGround, first: bool| {
                let [carried, _] = walker.frame(ground);
                let now = in_chunk(rendered_position(walker.table, entry(&walker.remotes, 1).handle))[1];
                let by = now - std::mem::replace(&mut drawn, now);
                assert!(first || by.abs() < LEAP_M, "{along}, {before}: drawn {by} m higher than a frame ago");
                carried
            };
            for frame in 0..before {
                draw(walker, &ground, frame == 0);
            }
            let held = ground.chunks.remove(&cold).expect("the camera's chunk");
            let waits = *walker.ends().last().expect("a part of its way");
            for _ in 0..COLD_FRAMES {
                // The part under way when its ground went is walked to its end.
                let carried = draw(walker, &ground, false);
                assert!(carried[0] <= waits[0], "{along}, {before}: carried to {carried:?} over no ground");
            }
            let carried = draw(walker, &ground, false);
            assert_eq!(carried, waits, "{along}, {before}: it waits where it had come to");
            ground.chunks.insert(cold, held);
            let mut last = carried;
            for _ in before + COLD_FRAMES..27 {
                last = draw(walker, &ground, false);
            }
            assert!(last[0] > waits[0] + 0.1, "{along}, {before}: still at {last:?} over ground it has again");
            assert!(!walker.overlaps(&ground, last), "{along}, {before}: in the ground at {last:?}");
            walker.remotes.retire(walker.table, 1);
        }
    });
}

/// From the frame that holds the edit, a walker falls into the hole as the server has it fall, and not below its floor.
#[test]
fn a_told_walker_falls_where_the_blocks_under_it_are_dug_out() {
    let hole = |[x, y, z]: [i32; 3]| (6..10).contains(&x) && y >= 4 && (6..11).contains(&z);
    with_walker(|walker| {
        for name in ["blocks", "a slope"] {
            for before in [0, 3, 8] {
                let mut ground =
                    if name == "blocks" { marked(Mark::Whole, |[_, y, _]| y < 8) } else { slope(0.2, 0.0) };
                let wire = walker.word(&ground, [3.0, 4.0], EAST);
                walker.hear(&ground, wire, 1);
                for _ in 0..before {
                    walker.frame(&ground);
                }
                let walked = entry(&walker.remotes, 1).carry.walked;
                let mut ticks = walker.server(&ground, wire.state, EAST, walked);
                let dug = *ticks.last().expect("its first");
                mark_where(&mut ground, Mark::Nothing, hole);
                ticks.extend(walker.server(&ground, dug, EAST, STRIDES - walked).drain(1..));
                for frame in before..34 {
                    let [_, body] = walker.frame(&ground);
                    assert!(
                        !walker.overlaps(&ground, body),
                        "{name}, {before}, frame {frame}: in the ground at {body:?}"
                    );
                }
                for (part, (end, tick)) in walker.ends().iter().zip(&ticks[1..]).enumerate() {
                    let tick = in_chunk(tick.position);
                    let [across, up] = rounding(part + 1);
                    assert!(
                        (end[0] - tick[0]).abs() <= across && (end[1] - tick[1]).abs() <= up,
                        "{name}, {before}: part {} ends at {end:?}, and the server has it at {tick:?}",
                        part + 1
                    );
                }
                let fell = in_chunk(ticks[0].position)[1] - in_chunk(ticks[STRIDES].position)[1];
                assert!(fell > 0.5, "{name}, {before}: the server has it only {fell} m lower");
                walker.remotes.retire(walker.table, 1);
            }
        }
    });
}
