//! Step-up tests: single and stacked blocks across heights, sides and patches, hanging blocks, sills, stairs, mixed
//! rims, pits, creases, untouched ground, short bodies, slivered ground, low step height, 45-degree rows, long legs,
//! roofs, tunnels and the overhang.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "made-up grounds and positions a few metres wide"
)]

use super::patches::{CALM, Patch, ROUGH, Store};
use super::reach::PART;
use super::tests::ground_of;
use super::walk_tests::{
    LIMIT, World, ahead, kind, lie, metres, player, position, standing_at, striding, tan, under, within_sides,
};
use super::*;
use crate::actors::position::MorkPosition;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, MoveInput};
use crate::world::ChunkPos;
use crate::world::coords::VOXEL_METRES;

const KINDS: [&str; 4] = ["player", "gorehorn", "zombie_1", "bogling"];
const CHUNK_VOXELS: i32 = 16;
const CHUNK_UNITS: i32 = CHUNK_VOXELS * VOXEL;

const FOUR_SIDES: [(i32, i32, u16); 4] = [
    (1, 0, 16_384),  // +X
    (-1, 0, 49_152), // -X
    (0, 1, 0),       // +Z
    (0, -1, 32_768), // -Z
];

/// Records everything a step reports for assertions.
#[derive(Default)]
pub(super) struct Spy {
    asked: u32,
    step_sweeps: u32,
    ended: Vec<Face>,
    pub(super) stepped: Vec<(Aabb, Aabb, i32, i32)>,
    refused: Vec<Refused>,
    lifted: Vec<([i32; 3], [i32; 3])>,
}

impl Watch for Spy {
    fn swept(&mut self, why: Purpose, _: &Aabb, _: Axis, _: i32, _: Sweep) {
        self.step_sweeps += u32::from(why == Purpose::Step);
    }

    fn asked(&mut self) {
        self.asked += 1;
    }

    fn stepped(&mut self, from: &Aabb, to: &Aabb, here: i32, there: i32) {
        self.stepped.push((*from, *to, here, there));
    }

    fn refused(&mut self, why: Refused) {
        self.refused.push(why);
    }

    fn ended(&mut self, face: Face) {
        self.ended.push(face);
    }

    fn lifted(&mut self, from: [i32; 3], to: [i32; 3]) {
        self.lifted.push((from, to));
    }
}

/// World-space voxel lookup directly on `Store`, independent of `Cells::levels`.
fn store_natural(ground: &Store, v: [i32; 3]) -> (bool, Option<Mark>) {
    let chunk = v.map(|c| c.div_euclid(CHUNK_VOXELS));
    let Some(held) = ground.chunk(ChunkPos::new(chunk[0], chunk[1], chunk[2])) else {
        return (true, None);
    };
    let within = v.map(|c| c.rem_euclid(CHUNK_VOXELS) as usize);
    (held.filled(within), held.mark(within))
}

/// Floor level of world-space voxel `v`, worked out directly from chunk depths and marks without `Cells::levels`.
fn own_level(ground: &Store, v: [i32; 3]) -> i32 {
    let (filled, mark) = store_natural(ground, v);
    if filled {
        let dug = |k: i32| store_natural(ground, [v[0], v[1] + k, v[2]]) == (true, Some(Mark::Nothing));
        if !dug(1) {
            0
        } else if !dug(2) {
            -1
        } else {
            -2
        }
    } else if !mark.is_some_and(Mark::is_built) {
        0
    } else if store_natural(ground, [v[0], v[1] - 1, v[2]]).0 {
        1
    } else {
        2
    }
}

/// Lowest and highest floor levels under world-space `body`, independent of `Cells::levels`.
fn own_levels(ground: &Store, body: &Aabb) -> (i32, i32) {
    let between = body.low[1].rem_euclid(VOXEL) != 0;
    let y = (body.low[1] - 1).div_euclid(VOXEL);
    let (low, high) = (body.low.map(|c| c.div_euclid(VOXEL)), body.high.map(|c| (c - 1).div_euclid(VOXEL)));
    let mut cells = Cells::new(LIMIT);
    let mut out: Option<(i32, i32)> = None;
    for z in low[2]..=high[2] {
        for x in low[0]..=high[0] {
            let v = [x, y, z];
            let (_, mark) = store_natural(ground, v);
            // No cube reaches to between two planes.
            if mark == Some(Mark::Nothing) || (between && mark == Some(Mark::Whole)) {
                continue;
            }
            if mark != Some(Mark::Whole) {
                let mut under = Aabb { low: v.map(|c| c * VOXEL), high: v.map(|c| (c + 1) * VOXEL) };
                (under.low[1], under.high[1]) = (body.low[1] - 1, body.low[1]);
                for i in [0, 2] {
                    (under.low[i], under.high[i]) = (under.low[i].max(body.low[i]), under.high[i].min(body.high[i]));
                }
                let origin = under.low.map(|c| c.div_euclid(CHUNK_UNITS));
                let local = Aabb {
                    low: std::array::from_fn(|i| under.low[i] - origin[i] * CHUNK_UNITS),
                    high: std::array::from_fn(|i| under.high[i] - origin[i] * CHUNK_UNITS),
                };
                cells.gather(ground, ChunkPos::new(origin[0], origin[1], origin[2]), &local).expect("one voxel slice");
                if !cells.overlaps(&local) {
                    continue;
                }
            }
            let k = if between && mark.is_none() { 0 } else { own_level(ground, v) };
            out = Some(out.map_or((k, k), |(a, b)| (a.min(k), b.max(k))));
        }
    }
    out.unwrap_or((0, 0))
}

/// World-space AABB of a chunk-relative box reported during a tick that started in `chunk`.
fn world_box(chunk: [i32; 3], box_local: Aabb) -> Aabb {
    let shift = chunk.map(|c| c * CHUNK_UNITS);
    Aabb {
        low: std::array::from_fn(|i| box_local.low[i] + shift[i]),
        high: std::array::from_fn(|i| box_local.high[i] + shift[i]),
    }
}

/// World-space box of an actor state.
fn state_box(habitus: &MorkHabitus, state: &ActorState) -> Aabb {
    let feet: [i32; 3] = std::array::from_fn(|i| {
        state.position.chunk[i] * CHUNK_UNITS + (state.position.offset[i] * METRE as f32).round() as i32
    });
    BodyBox::new(habitus.radius, habitus.height).at(feet)
}

/// Whether `state` is grounded with its feet touching the top of whole cube `cube`.
fn stands_on(ground: &Store, habitus: &MorkHabitus, state: &ActorState, cube: [i32; 3]) -> bool {
    if !state.grounded || store_natural(ground, cube).1 != Some(Mark::Whole) {
        return false;
    }
    let body = state_box(habitus, state);
    body.low[1] == (cube[1] + 1) * VOXEL
        && [0, 2].iter().all(|&i| body.low[i] < (cube[i] + 1) * VOXEL && body.high[i] > cube[i] * VOXEL)
}

/// Marks a box of voxels `[low..high)` with `mark`.
pub(super) fn fill_marks(ground: &mut Store, low: [i32; 3], high: [i32; 3], mark: Option<Mark>) {
    for y in low[1]..high[1] {
        for z in low[2]..high[2] {
            for x in low[0]..high[0] {
                ground.set_mark([x, y, z], mark);
            }
        }
    }
}

/// Walks `ticks` ticks checking every step-up against independent levels and every climb onto level 2 against 1/16 m.
pub(super) fn walk_checked(
    world: &mut World<'_>,
    ground: &Store,
    mut state: ActorState,
    input: MoveInput,
    ticks: usize,
) -> (ActorState, Spy) {
    let mut all = Spy::default();
    let body_box = BodyBox::new(world.habitus.radius, world.habitus.height);
    for _ in 0..ticks {
        let start_chunk = state.position.chunk;
        let mut spy = Spy::default();
        state = world.watched(&state, input, &mut spy);
        all.asked += spy.asked;
        all.step_sweeps += spy.step_sweeps;
        for &(from, to, here, there) in &spy.stepped {
            let (wf, wt) = (world_box(start_chunk, from), world_box(start_chunk, to));
            let own = (own_levels(ground, &wf).0, own_levels(ground, &wt).1);
            assert_eq!(own, (here, there), "step levels differ from independent check: {wf:?} -> {wt:?}");
            assert!(!(own.0 <= 0 && own.1 >= 2), "stepped from {own:?} onto level 2: {wf:?} -> {wt:?}");
        }
        for &(from, to) in &spy.lifted {
            if to[1] > from[1] {
                let shift = start_chunk.map(|c| c * CHUNK_UNITS);
                let wf = body_box.at(std::array::from_fn(|i| from[i] + shift[i]));
                let wt = body_box.at(std::array::from_fn(|i| to[i] + shift[i]));
                if own_levels(ground, &wf).0 <= 0 && own_levels(ground, &wt).1 >= 2 {
                    assert!(
                        to[1] - from[1] <= METRE / 16,
                        "slope lift onto level 2 rose {} units (> 1/16 m): {wf:?} -> {wt:?}",
                        to[1] - from[1]
                    );
                }
            }
        }
        all.ended.extend(spy.ended.into_iter().map(|face| match face {
            Face::Cube(v) => Face::Cube([0, 1, 2].map(|i| v[i] + start_chunk[i] * CHUNK_VOXELS)),
            other => other,
        }));
        all.stepped.extend(spy.stepped);
        all.refused.extend(spy.refused);
        all.lifted.extend(spy.lifted);
    }
    (state, all)
}

/// Drops a body down from `from` onto the ground of `store`, returning `None` if `from` overlaps or nothing is under.
fn drop_onto(ground: &Store, habitus: &MorkHabitus, from: [f32; 3]) -> Option<ActorState> {
    let mut cells = Cells::new(LIMIT);
    let pos = position(from);
    let body = BodyBox::new(habitus.radius, habitus.height);
    let feet = pos.offset.map(|m| (f64::from(m) * f64::from(METRE)).round() as i32);
    let origin = ChunkPos::new(pos.chunk[0], pos.chunk[1], pos.chunk[2]);
    let mut bounds = body.at(feet);
    bounds.low[1] -= 4 * METRE;
    if cells.gather(ground, origin, &bounds).is_err() {
        return None;
    }
    if cells.overlaps(&body.at(feet)) {
        return None;
    }
    let fell = cells.sweep(&body.at(feet), Axis::Y, -4 * METRE);
    let face = fell.met?;
    if let Face::Facet(grows) = face
        && !LIMIT.holds(grows)
    {
        return None;
    }
    let down = fell.moved as f32 / METRE as f32;
    let landed =
        ActorState { position: position([from[0], from[1] + down, from[2]]), grounded: true, ..ActorState::default() };
    let reach = Reach::of(habitus, 30, LIMIT);
    if !rests_on(&mut cells, &reach, &landed.position, ground) {
        return None;
    }
    Some(landed)
}

/// Highest filled natural voxel y in column `(x, z)` within `y_range`, using `ChunkGround::filled`.
fn patch_surface(ground: &Store, x: i32, z: i32, y_low: i32, y_high: i32) -> Option<i32> {
    (y_low..y_high).rev().find(|&y| store_natural(ground, [x, y, z]).0)
}

/// One block and two blocks across twelve heights over the ground, four sides, player and all mobs, plus a
/// two-block stack within `step_height` that a step-by-height rule would falsely climb.
#[test]
fn one_and_two_blocks_across_twelve_heights_and_four_sides() {
    let block = [4, 1, 4];
    for k in 0..12 {
        // 12 natural ground heights spanning y = 0 filled (0.55..1.45 voxels = 0.275..0.725 m):
        // single block at y = 1 (top 1.0 m) has rise 0.725 m down to 0.275 m, crossing step_height 0.6 m.
        let h = 0.55 + f64::from(k) * (0.90 / 11.0);
        let mut one = under(|_, _| h);
        one.set_mark(block, Some(Mark::Whole));
        assert_eq!(store_natural(&one, [4, 0, 4]), (true, None), "ground fills y = 0 at h={h}");
        assert_eq!(store_natural(&one, block), (false, Some(Mark::Whole)), "cube unfilled at h={h}");
        assert_eq!(own_level(&one, block), 1);

        let mut two = under(|_, _| h);
        two.set_mark(block, Some(Mark::Whole));
        two.set_mark([4, 2, 4], Some(Mark::Whole));
        assert_eq!(own_level(&two, [4, 2, 4]), 2);

        for name in KINDS {
            let habitus = kind(name);
            for (dx, dz, yaw) in FOUR_SIDES {
                let start_m = [
                    (block[0] as f32 + 0.5 - dx as f32 * 2.0) * VOXEL_METRES,
                    3.0,
                    (block[2] as f32 + 0.5 - dz as f32 * 2.0) * VOXEL_METRES,
                ];
                let start = lie(&one, &habitus, start_m);
                let mut w1 = World::new(&one, habitus, 30);
                let (mut s1, mut on_block, mut saw_step) = (start, false, false);
                for _ in 0..45 {
                    let (next, spy) = walk_checked(&mut w1, &one, s1, ahead(yaw), 1);
                    s1 = next;
                    saw_step |= spy.stepped.iter().any(|&(_, _, here, there)| here == 0 && there == 1);
                    if stands_on(&one, &habitus, &s1, block) {
                        on_block = true;
                        break;
                    }
                }
                assert!(on_block && saw_step, "{name} h={h:.3} dir=({dx},{dz}): failed to stand on single block");

                let start2 = lie(&two, &habitus, start_m);
                let mut w2 = World::new(&two, habitus, 30);
                let (s2, spy2) = walk_checked(&mut w2, &two, start2, ahead(yaw), 45);
                assert!(
                    !stands_on(&two, &habitus, &s2, [4, 2, 4]),
                    "{name} h={h:.3} dir=({dx},{dz}): climbed two blocks"
                );
                assert!(
                    spy2.ended.iter().any(|f| matches!(f, Face::Cube(_))),
                    "{name} h={h:.3} dir=({dx},{dz}): never met the two-block wall"
                );
            }
        }
    }

    // Two-block stack whose top is only 0.425 m above the feet (within step_height = 0.6 m):
    // x <= 4 is flat at 0.575 m (1.15 voxels); x > 4 drops so [4, 0, z] is unfilled, making [4, 1, z] level 2 (1.0 m).
    let mut low_two =
        ground_of([-1; 3], [2; 3], |[x, y, _]| if x <= 4.0 { 1.15 - y } else { 1.15 - 1.5 * (x - 4.0) - y });
    fill_marks(&mut low_two, [4, 0, 2], [5, 2, 6], Some(Mark::Whole));
    assert_eq!(store_natural(&low_two, [4, 0, 4]), (false, Some(Mark::Whole)));
    assert_eq!(own_level(&low_two, [4, 1, 4]), 2);
    let habitus = player();
    let start = lie(&low_two, &habitus, [1.4, 2.0, 2.25]);
    assert!((metres(&start)[1] - 0.575).abs() < 0.01);
    let mut world = World::new(&low_two, habitus, 30);
    let (end, spy) = walk_checked(&mut world, &low_two, start, ahead(16_384), 30);
    assert!(!stands_on(&low_two, &habitus, &end, [4, 1, 4]), "climbed low two-block stack (rise 0.425 m)");
    assert!(spy.refused.iter().any(|r| matches!(r, Refused::Count(0, 2, _))), "refused by count: {:?}", spy.refused);
}

fn jump_onto_block(
    ground: &Store,
    habitus: MorkHabitus,
    stopped: ActorState,
    yaw: u16,
    cube: [i32; 3],
) -> (bool, bool, bool, bool) {
    let fwd = ahead(yaw);
    let jmp = MoveInput { jump: true, ..fwd };
    let top_y = (cube[1] + 1) * VOXEL;

    let mut w_hold = World::new(ground, habitus, 30);
    let mut s_hold = stopped;
    let mut landed_hold = false;
    let mut vaulted_hold = false;
    for t in 0..45 {
        let (next, _) = walk_checked(&mut w_hold, ground, s_hold, if t == 0 { jmp } else { fwd }, 1);
        s_hold = next;
        if stands_on(ground, &habitus, &s_hold, cube) {
            landed_hold = true;
            break;
        }
        let bx = state_box(&habitus, &s_hold);
        let past =
            (yaw == 16_384 && bx.low[0] >= (cube[0] + 1) * VOXEL) || (yaw == 49_152 && bx.high[0] <= cube[0] * VOXEL);
        if s_hold.grounded && past {
            vaulted_hold = true;
            break;
        }
    }

    let mut w_aim = World::new(ground, habitus, 30);
    let mut s_aim = stopped;
    let mut landed_aim = false;
    for t in 0..45 {
        let bx = state_box(&habitus, &s_aim);
        let over = bx.low[0] < (cube[0] + 1) * VOXEL && bx.high[0] > cube[0] * VOXEL && bx.low[1] >= top_y;
        let input = if t == 0 {
            jmp
        } else if over {
            MoveInput::neutral()
        } else {
            fwd
        };
        let (next, _) = walk_checked(&mut w_aim, ground, s_aim, input, 1);
        s_aim = next;
        if stands_on(ground, &habitus, &s_aim, cube) {
            landed_aim = true;
            break;
        }
    }

    let mut cells = Cells::new(LIMIT);
    let reach = Reach::of(&habitus, 30, LIMIT);
    let clears = jump_clears(&mut cells, &reach, &stopped, fwd, ground, &mut ());
    (clears, landed_hold, vaulted_hold, landed_aim)
}

/// Hanging blocks A (bridging a trough, high side 0.08–0.40 m and low side 0.66–0.73 m) and B (on a bank's side,
/// 0.5 m of air under it, top 1.27 m over the feet) count as level 2 and stay held to a walk for every kind. From
/// each side that stopped a walk, the real walk and jump at 30 Hz (apex 1.20 m `player`, 0.65 m `bogling`/`zombie_1`,
/// 0.27 m `gorehorn`) clears only A's high side for every kind and A's low side for the player; no kind jumps onto B.
#[test]
fn hanging_blocks_a_and_b_are_held() {
    // Block A at [4, 1, 2..6] (top 1.0 m) hangs over open air [4, 0, 2..6] (field at x = 4.5 is 0.4625 < 0.5).
    // High side (x < 4, walking +X): slope 0.65 (33 deg) puts gorehorn at 0.13 m rise, bogling/zombie_1 at 0.325 m,
    // and player at 0.39 m. Low side (x > 5, walking -X): gentle slope puts all four kinds at 0.71–0.73 m rise.
    let mut a_ground = ground_of([-1; 3], [3; 3], |[x, y, _]| {
        let h = if x <= 4.0 { 0.44 + 0.65 * (4.0 - x) } else { 0.44 + 0.045 * (x - 4.0) };
        h - y
    });
    fill_marks(&mut a_ground, [4, 1, 2], [5, 2, 6], Some(Mark::Whole));
    assert_eq!(store_natural(&a_ground, [4, 0, 4]), (false, None), "Block A hangs over air");
    assert_eq!(store_natural(&a_ground, [4, 1, 4]), (false, Some(Mark::Whole)));
    assert_eq!(own_level(&a_ground, [4, 1, 4]), 2, "Block A counts as level 2");

    // Block B at [4, 1, 2..6] (top 1.0 m) hangs on a bank's side with 0.5 m of air ([4, 0, z]) under it, top 1.27 m
    // over the feet on x <= 4 (-0.27 m = -0.54 voxels).
    let mut b_ground =
        ground_of([-1; 3], [2; 3], |[x, y, _]| if x <= 4.0 { -0.54 - y } else { -0.54 + 0.2 * (x - 4.0) - y });
    fill_marks(&mut b_ground, [4, 1, 2], [5, 2, 6], Some(Mark::Whole));
    assert_eq!(store_natural(&b_ground, [4, 0, 4]), (false, None), "Block B has 0.5 m of air under it");
    assert_eq!(own_level(&b_ground, [4, 1, 4]), 2, "Block B counts as level 2");

    for (name, clears_a_high, clears_a_low, clears_b) in [
        ("player", true, true, false),
        ("bogling", true, false, false),
        ("gorehorn", true, false, false),
        ("zombie_1", true, false, false),
    ] {
        let habitus = kind(name);

        // 1) Block A, high side (+X): walk stops at rise 0.13–0.39 m; every kind jumps onto/over A.
        let start_high = lie(&a_ground, &habitus, [1.3, 2.5, 2.25]);
        let mut w_high = World::new(&a_ground, habitus, 30);
        let (stop_high, spy_high) = walk_checked(&mut w_high, &a_ground, start_high, ahead(16_384), 40);
        let rise_high = 1.0 - metres(&stop_high)[1];
        assert!(rise_high > 0.08 && rise_high < 0.42, "{name} Block A high side rise {rise_high:.3} m");
        assert!(!stands_on(&a_ground, &habitus, &stop_high, [4, 1, 4]), "{name} walked onto Block A high side");
        assert!(
            spy_high.ended.iter().any(|f| matches!(f, Face::Cube([4, 1, _]))),
            "{name} never met Block A high side: {:?}",
            spy_high.ended
        );
        let (clears, hold, vaulted, aimed) = jump_onto_block(&a_ground, habitus, stop_high, 16_384, [4, 1, 4]);
        assert_eq!(clears, clears_a_high, "{name} jump_clears on Block A high side");
        assert_eq!(aimed, clears_a_high, "{name} aimed jump on Block A high side");
        assert_eq!(hold || vaulted, clears_a_high, "{name} full-forward jump on Block A high side");

        // 2) Block A, low side (-X): walk stops at rise 0.71–0.73 m; only player jumps onto A.
        let start_low = lie(&a_ground, &habitus, [3.3, 2.5, 2.25]);
        let mut w_low = World::new(&a_ground, habitus, 30);
        let (stop_low, spy_low) = walk_checked(&mut w_low, &a_ground, start_low, ahead(49_152), 40);
        let rise_low = 1.0 - metres(&stop_low)[1];
        assert!(rise_low > 0.66 && rise_low < 0.76, "{name} Block A low side rise {rise_low:.3} m");
        assert!(!stands_on(&a_ground, &habitus, &stop_low, [4, 1, 4]), "{name} walked onto Block A low side");
        assert!(
            spy_low.ended.iter().any(|f| matches!(f, Face::Cube([4, 1, _]))),
            "{name} never met Block A low side: {:?}",
            spy_low.ended
        );
        let (clears, hold, vaulted, aimed) = jump_onto_block(&a_ground, habitus, stop_low, 49_152, [4, 1, 4]);
        assert_eq!(clears, clears_a_low, "{name} jump_clears on Block A low side");
        assert_eq!(hold, clears_a_low, "{name} full-forward jump on Block A low side");
        assert_eq!(aimed, clears_a_low, "{name} aimed jump on Block A low side");
        assert!(!vaulted, "{name} should not vault over Block A low side");

        // 3) Block B (+X, rise 1.27 m > player's 1.20 m jump): walk stops and no kind jumps onto B.
        let start_b = lie(&b_ground, &habitus, [1.3, 1.5, 2.25]);
        assert!((1.0 - metres(&start_b)[1] - 1.27).abs() < 0.01, "Block B rise: {}", 1.0 - metres(&start_b)[1]);
        let mut w_b = World::new(&b_ground, habitus, 30);
        let (stop_b, spy_b) = walk_checked(&mut w_b, &b_ground, start_b, ahead(16_384), 40);
        assert!(!stands_on(&b_ground, &habitus, &stop_b, [4, 1, 4]), "{name} walked onto Block B");
        assert!(
            spy_b.ended.iter().any(|f| matches!(f, Face::Cube([4, 1, _]))),
            "{name} never met Block B: {:?}",
            spy_b.ended
        );
        let (clears, hold, vaulted, aimed) = jump_onto_block(&b_ground, habitus, stop_b, 16_384, [4, 1, 4]);
        assert_eq!(clears, clears_b, "{name} jump_clears on Block B");
        assert!(!hold && !vaulted && !aimed, "{name} unexpectedly jumped onto Block B");
    }
}

/// Known single-block misses by `(patch, block, (dx, dz))`: hanging blocks A and B of DESIGN.md section 3 (outside the
/// 64x64 patches; their strips are tested in `hanging_blocks_a_and_b_are_held`).
const KNOWN_PATCH_MISSES: &[(&str, [i32; 3], (i32, i32))] =
    &[("rough", [-127, 20, 437], (-1, 0)), ("rough", [-127, 20, 437], (0, 1)), ("rough", [118, -28, 313], (-1, 0))];

fn gentle_patch_columns(patch: &Patch) -> Vec<[i32; 3]> {
    let base = patch.store(false);
    let [ox, oy, oz] = patch.origin;
    let mut columns = Vec::new();
    for z in (oz + 8..oz + 56).step_by(6) {
        for x in (ox + 8..ox + 56).step_by(6) {
            let Some(sy) = patch_surface(&base, x, z, oy, oy + patch.height) else { continue };
            let Some(sx0) = patch_surface(&base, x - 2, z, oy, oy + patch.height) else { continue };
            let Some(sx1) = patch_surface(&base, x + 2, z, oy, oy + patch.height) else { continue };
            let Some(sz0) = patch_surface(&base, x, z - 2, oy, oy + patch.height) else { continue };
            let Some(sz1) = patch_surface(&base, x, z + 2, oy, oy + patch.height) else { continue };
            let slope = f64::hypot(f64::from(sx1 - sx0) / 4.0, f64::from(sz1 - sz0) / 4.0);
            if slope.atan().to_degrees() < 24.0 {
                columns.push([x, sy, z]);
            }
        }
    }
    columns.truncate(16);
    assert!(columns.len() >= 10, "{}: too few gentle columns ({})", patch.name, columns.len());
    columns
}

/// Horizontal distance from `bx`'s leading face to `cube`'s near face along `(dx, dz)`, and whether `bx` overlaps
/// `cube` on the perpendicular horizontal axis.
fn gap_to_cube(bx: &Aabb, cube: [i32; 3], dx: i32, dz: i32) -> (i32, bool) {
    let (axis, sign) = if dx != 0 { (0, dx) } else { (2, dz) };
    let cross = 2 - axis;
    let gap = if sign > 0 { cube[axis] * VOXEL - bx.high[axis] } else { bx.low[axis] - (cube[axis] + 1) * VOXEL };
    let aligned = bx.low[cross] < (cube[cross] + 1) * VOXEL && bx.high[cross] > cube[cross] * VOXEL;
    (gap, aligned)
}

/// Whether the field itself (without consulting what the step reported) has a facet past `LIMIT` on top of `block`
/// around the landing box reached from `s` along `(dx, dz)`.
fn steep_at_block_landing(
    cells: &mut Cells,
    store: &Store,
    habitus: &MorkHabitus,
    s: &ActorState,
    block: [i32; 3],
    dx: i32,
    dz: i32,
) -> bool {
    let bx = state_box(habitus, s);
    let width = bx.high[0] - bx.low[0];
    let stride = PART.min(width);
    let landing_feet = [
        i32::midpoint(bx.low[0], bx.high[0]) + dx * stride,
        (block[1] + 1) * VOXEL,
        i32::midpoint(bx.low[2], bx.high[2]) + dz * stride,
    ];
    let landing = ActorState {
        position: MorkPosition {
            chunk: landing_feet.map(|c| c.div_euclid(CHUNK_UNITS)),
            offset: landing_feet.map(|c| c.rem_euclid(CHUNK_UNITS) as f32 / METRE as f32),
        },
        ..*s
    };
    within_sides(cells, store, habitus, &landing, [[2; 3]; 2]).iter().any(|&g| !LIMIT.holds(g))
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
struct SingleBlockCounts {
    /// Starts `drop_onto` placed onto the ground.
    dropped: u32,
    /// Started at or above the block's top and never came down below it before reaching it.
    stayed_above: u32,
    /// Approached from below (including starts from above that descended below the top) and stood on the block.
    stood_on: u32,
    /// Held at a known hanging-block exception (A or B, by patch, block, and side).
    held_known: u32,
    /// Held before the block or at its landing by a facet past `LIMIT` found in the field itself.
    held_steep: u32,
}

impl SingleBlockCounts {
    fn add(&mut self, other: &Self) {
        self.dropped += other.dropped;
        self.stayed_above += other.stayed_above;
        self.stood_on += other.stood_on;
        self.held_known += other.held_known;
        self.held_steep += other.held_steep;
    }

    fn accounted(&self) -> u32 {
        self.stayed_above + self.stood_on + self.held_known + self.held_steep
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
struct TwoBlockCounts {
    /// Starts `drop_onto` placed onto the ground.
    dropped: u32,
    /// Started at or above the stack's top and never came down below it before reaching it.
    stayed_above: u32,
    /// Approached from below and stood on the two-block stack (must stay 0).
    stood_on: u32,
    /// Reached the two-block wall (`gap == 0` and aligned) and stayed held by it.
    held_wall: u32,
    /// Held before the stack by a facet past `LIMIT` found in the field itself.
    held_steep: u32,
}

impl TwoBlockCounts {
    fn add(&mut self, other: &Self) {
        self.dropped += other.dropped;
        self.stayed_above += other.stayed_above;
        self.stood_on += other.stood_on;
        self.held_wall += other.held_wall;
        self.held_steep += other.held_steep;
    }

    fn accounted(&self) -> u32 {
        self.stayed_above + self.stood_on + self.held_wall + self.held_steep
    }
}

struct BlockWalk<'a> {
    patch: &'a Patch,
    habitus: MorkHabitus,
    name: &'a str,
    side: (i32, i32, u16),
    start_m: [f32; 3],
}

/// Whether `bx` horizontally overlaps `cube` on both X and Z.
fn overlaps_horiz(bx: &Aabb, cube: [i32; 3]) -> bool {
    bx.low[0] < (cube[0] + 1) * VOXEL
        && bx.high[0] > cube[0] * VOXEL
        && bx.low[2] < (cube[2] + 1) * VOXEL
        && bx.high[2] > cube[2] * VOXEL
}

fn check_single_block_walk(
    walk: &BlockWalk<'_>,
    store: &Store,
    probe_cells: &mut Cells,
    block: [i32; 3],
    one: &mut SingleBlockCounts,
) {
    let Some(start) = drop_onto(store, &walk.habitus, walk.start_m) else {
        return;
    };
    one.dropped += 1;
    let top_y = (block[1] + 1) * VOXEL;
    let started_above = state_box(&walk.habitus, &start).low[1] >= top_y;
    let mut went_below = !started_above;
    let mut reached_above = false;
    let (dx, dz, yaw) = walk.side;
    let mut w = World::new(store, walk.habitus, 30);
    let (mut s, mut ok) = (start, false);
    for _ in 0..36 {
        let (next, _) = walk_checked(&mut w, store, s, ahead(yaw), 1);
        s = next;
        let bx = state_box(&walk.habitus, &s);
        if stands_on(store, &walk.habitus, &s, block) {
            ok = true;
            if !went_below {
                reached_above = true;
            }
            break;
        }
        if bx.low[1] < top_y {
            went_below = true;
        } else if !went_below && overlaps_horiz(&bx, block) {
            reached_above = true;
        }
    }
    if !went_below && reached_above {
        one.stayed_above += 1;
        return;
    }
    if ok {
        one.stood_on += 1;
        return;
    }
    let bx = state_box(&walk.habitus, &s);
    let (gap, aligned) = gap_to_cube(&bx, block, dx, dz);
    let at_block = gap == 0 && aligned;
    if at_block && KNOWN_PATCH_MISSES.contains(&(walk.patch.name, block, (dx, dz))) {
        one.held_known += 1;
    } else if (!at_block && standing_at(probe_cells, store, &walk.habitus, &s, yaw).iter().any(|&g| !LIMIT.holds(g)))
        || (at_block && steep_at_block_landing(probe_cells, store, &walk.habitus, &s, block, dx, dz))
    {
        one.held_steep += 1;
    } else {
        panic!(
            "unexplained single-block miss on {} at {block:?} side ({dx},{dz}) for {} \
             (started_above={started_above}): gap={:.3}m aligned={aligned} feet={:?}",
            walk.patch.name,
            walk.name,
            gap as f32 / METRE as f32,
            metres(&s),
        );
    }
}

fn check_two_block_walk(
    walk: &BlockWalk<'_>,
    store: &Store,
    probe_cells: &mut Cells,
    top: [i32; 3],
    two: &mut TwoBlockCounts,
) {
    let Some(start) = drop_onto(store, &walk.habitus, walk.start_m) else {
        return;
    };
    two.dropped += 1;
    let top_y = (top[1] + 1) * VOXEL;
    let started_above = state_box(&walk.habitus, &start).low[1] >= top_y;
    let mut went_below = !started_above;
    let mut reached_above = false;
    let (dx, dz, yaw) = walk.side;
    let mut w = World::new(store, walk.habitus, 30);
    let (mut s, mut climbed) = (start, false);
    for _ in 0..36 {
        let (next, _) = walk_checked(&mut w, store, s, ahead(yaw), 1);
        s = next;
        let bx = state_box(&walk.habitus, &s);
        if stands_on(store, &walk.habitus, &s, top) {
            climbed = true;
            if !went_below {
                reached_above = true;
            }
            break;
        }
        if bx.low[1] < top_y {
            went_below = true;
        } else if !went_below && overlaps_horiz(&bx, top) {
            reached_above = true;
        }
    }
    if !went_below && reached_above {
        two.stayed_above += 1;
        return;
    }
    if climbed {
        two.stood_on += 1;
        return;
    }
    let bx = state_box(&walk.habitus, &s);
    let (gap, aligned) = gap_to_cube(&bx, top, dx, dz);
    if gap == 0 && aligned {
        two.held_wall += 1;
    } else if standing_at(probe_cells, store, &walk.habitus, &s, yaw).iter().any(|&g| !LIMIT.holds(g)) {
        two.held_steep += 1;
    } else {
        panic!(
            "unexplained two-block stop on {} at {top:?} side ({dx},{dz}) for {} \
             (started_above={started_above}): gap={:.3}m aligned={aligned} feet={:?}",
            walk.patch.name,
            walk.name,
            gap as f32 / METRE as f32,
            metres(&s),
        );
    }
}

fn check_patch_column_blocks(patch: &Patch, col: [i32; 3]) -> ([SingleBlockCounts; 4], [TwoBlockCounts; 4]) {
    let block = [col[0], col[1] + 1, col[2]];
    let top = [col[0], col[1] + 2, col[2]];
    let mut one_store = patch.store(false);
    one_store.set_mark(col, Some(Mark::Whole));
    one_store.set_mark(block, Some(Mark::Whole));
    let mut two_store = patch.store(false);
    two_store.set_mark(col, Some(Mark::Whole));
    two_store.set_mark(block, Some(Mark::Whole));
    two_store.set_mark(top, Some(Mark::Whole));
    assert_eq!(own_level(&one_store, block), 1, "{}: column {col:?} single block not level 1", patch.name);
    assert_eq!(own_level(&two_store, top), 2, "{}: column {col:?} two-block stack not level 2", patch.name);

    let mut probe_cells = Cells::new(LIMIT);
    let mut one = [SingleBlockCounts::default(); 4];
    let mut two = [TwoBlockCounts::default(); 4];
    for (k, name) in KINDS.iter().enumerate() {
        let habitus = kind(name);
        for side @ (dx, dz, _) in FOUR_SIDES {
            let start_m = [
                (col[0] as f32 + 0.5 - dx as f32 * 2.2) * VOXEL_METRES,
                (col[1] + 6) as f32 * VOXEL_METRES,
                (col[2] as f32 + 0.5 - dz as f32 * 2.2) * VOXEL_METRES,
            ];
            let walk = BlockWalk { patch, habitus, name, side, start_m };
            check_single_block_walk(&walk, &one_store, &mut probe_cells, block, &mut one[k]);
            check_two_block_walk(&walk, &two_store, &mut probe_cells, top, &mut two[k]);
        }
    }
    (one, two)
}

/// Compact patch tables on ROUGH and CALM for all four kinds, accounting for every start dropped onto the ground, plus
/// a coplanar level-1-beside-level-2 landing that fails if levels are read from the single voxel the sweep met instead
/// of all voxels under the feet.
#[test]
fn both_patches_step_single_blocks_and_never_step_onto_two() {
    // Coplanar top at y = 2 * VOXEL (1.0 m) where a level-1 cube sits beside a level-2 cube.
    // z <= 4 is flat at 0.5 m (y = 0 filled, so cube [4, 1, 3] is level 1);
    // z > 4 drops so [4, 0, 4] is unfilled, making cubes [4, 0..=1, 4] level 2 at the same 1.0 m top.
    // A body straddling z = 3..4 meets [4, 1, 3] first in sweep order (level 1), while its feet also rest on [4, 1, 4]
    // (level 2). Reading the level from `down.met` alone steps onto level 2.
    let mut coplanar =
        ground_of([-1; 3], [2; 3], |[_, y, z]| if z <= 4.0 { 1.0 - y } else { 1.0 - 1.5 * (z - 4.0) - y });
    coplanar.set_mark([4, 1, 3], Some(Mark::Whole));
    coplanar.set_mark([4, 0, 4], Some(Mark::Whole));
    coplanar.set_mark([4, 1, 4], Some(Mark::Whole));
    assert_eq!(own_level(&coplanar, [4, 1, 3]), 1);
    assert_eq!(own_level(&coplanar, [4, 1, 4]), 2);
    // Approach from x < 4 on a flat 0.5 m platform spanning z = 3..4 (put [3, 0, 4] Whole so feet start at 0.5 m
    // with level 0 on z=3 and level 1 on z=4 -> lowest under from is 0).
    coplanar.set_mark([3, 0, 4], Some(Mark::Whole));
    assert_eq!(own_level(&coplanar, [3, 0, 3]), 0);
    let habitus = player();
    let start = lie(&coplanar, &habitus, [1.55, 2.0, 2.0]);
    assert_eq!(own_levels(&coplanar, &state_box(&habitus, &start)).0, 0);
    let mut world = World::new(&coplanar, habitus, 30);
    let (end, spy) = walk_checked(&mut world, &coplanar, start, ahead(16_384), 30);
    assert!(!stands_on(&coplanar, &habitus, &end, [4, 1, 4]), "stepped onto coplanar level-2 cube");
    assert!(spy.refused.iter().any(|r| matches!(r, Refused::Count(0, 2, _))), "refused 0 -> 2: {:?}", spy.refused);

    // Patch tables on ROUGH and CALM: single blocks and stacked twos across gentle columns (< 24 deg), all four kinds.
    // The patches and column scan are fixed, so every kind's outcome counts are pinned exactly.
    let expected = [
        (
            &ROUGH,
            [
                SingleBlockCounts { dropped: 64, stayed_above: 7, stood_on: 57, held_known: 0, held_steep: 0 },
                SingleBlockCounts { dropped: 64, stayed_above: 11, stood_on: 53, held_known: 0, held_steep: 0 },
                SingleBlockCounts { dropped: 64, stayed_above: 7, stood_on: 57, held_known: 0, held_steep: 0 },
                SingleBlockCounts { dropped: 64, stayed_above: 7, stood_on: 57, held_known: 0, held_steep: 0 },
            ],
            [
                TwoBlockCounts { dropped: 64, stayed_above: 0, stood_on: 0, held_wall: 64, held_steep: 0 },
                TwoBlockCounts { dropped: 64, stayed_above: 1, stood_on: 0, held_wall: 63, held_steep: 0 },
                TwoBlockCounts { dropped: 64, stayed_above: 1, stood_on: 0, held_wall: 63, held_steep: 0 },
                TwoBlockCounts { dropped: 64, stayed_above: 1, stood_on: 0, held_wall: 63, held_steep: 0 },
            ],
        ),
        (
            &CALM,
            [
                SingleBlockCounts { dropped: 56, stayed_above: 2, stood_on: 54, held_known: 0, held_steep: 0 },
                SingleBlockCounts { dropped: 56, stayed_above: 5, stood_on: 51, held_known: 0, held_steep: 0 },
                SingleBlockCounts { dropped: 56, stayed_above: 2, stood_on: 54, held_known: 0, held_steep: 0 },
                SingleBlockCounts { dropped: 56, stayed_above: 2, stood_on: 54, held_known: 0, held_steep: 0 },
            ],
            [
                TwoBlockCounts { dropped: 56, stayed_above: 0, stood_on: 0, held_wall: 56, held_steep: 0 },
                TwoBlockCounts { dropped: 56, stayed_above: 0, stood_on: 0, held_wall: 56, held_steep: 0 },
                TwoBlockCounts { dropped: 56, stayed_above: 0, stood_on: 0, held_wall: 56, held_steep: 0 },
                TwoBlockCounts { dropped: 56, stayed_above: 0, stood_on: 0, held_wall: 56, held_steep: 0 },
            ],
        ),
    ];
    for (patch, expected_one, expected_two) in expected {
        let columns = gentle_patch_columns(patch);
        let mut one = [SingleBlockCounts::default(); 4];
        let mut two = [TwoBlockCounts::default(); 4];
        for col in columns {
            let (c1, c2) = check_patch_column_blocks(patch, col);
            for k in 0..4 {
                one[k].add(&c1[k]);
                two[k].add(&c2[k]);
            }
        }
        for k in 0..4 {
            assert_eq!(one[k].accounted(), one[k].dropped);
            assert_eq!(two[k].accounted(), two[k].dropped);
            assert_eq!(one[k], expected_one[k], "{} {} single-block counts", patch.name, KINDS[k]);
            assert_eq!(two[k], expected_two[k], "{} {} two-block counts", patch.name, KINDS[k]);
        }
    }
}

/// Sills (1 up, 2 up, low roof), stairs (1-voxel and 2-voxel treads), 1 block beside 2, mixed rim (ground +
/// block) met from either side, and pits of 1 and 2.
#[test]
fn sills_stairs_mixed_rims_and_pits() {
    let habitus = player();

    // 1) Sill 1 up (opening y = 1..5 -> 2.0 m room over sill): passed.
    let mut sill1 = under(|_, _| 0.0);
    fill_marks(&mut sill1, [4, 0, 0], [5, 7, 8], Some(Mark::Whole));
    fill_marks(&mut sill1, [4, 1, 2], [5, 5, 6], None);
    assert_eq!(own_level(&sill1, [4, 0, 4]), 1);
    let mut w = World::new(&sill1, habitus, 30);
    let (end, _) = walk_checked(&mut w, &sill1, lie(&sill1, &habitus, [1.2, 2.0, 2.0]), ahead(16_384), 40);
    assert!(metres(&end)[0] > 3.0, "did not pass sill 1 up: {:?}", metres(&end));

    // 2) Sill 2 up (opening y = 2..6): blocked.
    let mut sill2 = under(|_, _| 0.0);
    fill_marks(&mut sill2, [4, 0, 0], [5, 7, 8], Some(Mark::Whole));
    fill_marks(&mut sill2, [4, 2, 2], [5, 6, 6], None);
    assert_eq!(own_level(&sill2, [4, 1, 4]), 2);
    let mut w = World::new(&sill2, habitus, 30);
    let (end, _) = walk_checked(&mut w, &sill2, lie(&sill2, &habitus, [1.2, 2.0, 2.0]), ahead(16_384), 40);
    assert!(metres(&end)[0] < 2.0, "passed sill 2 up: {:?}", metres(&end));

    // 3) Sill 1 up under too low a roof (opening y = 1..4 -> 1.5 m room over sill < 1.8 m player): blocked.
    let mut low_sill = under(|_, _| 0.0);
    fill_marks(&mut low_sill, [4, 0, 0], [5, 7, 8], Some(Mark::Whole));
    fill_marks(&mut low_sill, [4, 1, 2], [5, 4, 6], None);
    let mut w = World::new(&low_sill, habitus, 30);
    let (end, _) = walk_checked(&mut w, &low_sill, lie(&low_sill, &habitus, [1.2, 2.0, 2.0]), ahead(16_384), 40);
    assert!(metres(&end)[0] < 2.0, "passed low-roof sill: {:?}", metres(&end));

    // 4) Stairs of blocks with treads of 1 voxel and 2 voxels: 5 steps up, walked to the top (at most 1 step/tick).
    for tread in [1_i32, 2] {
        let mut stairs = under(|_, _| 0.0);
        for step_i in 0..5_i32 {
            let x0 = 4 + step_i * tread;
            fill_marks(&mut stairs, [x0, 0, 1], [x0 + tread, step_i + 1, 7], Some(Mark::Whole));
        }
        fill_marks(&mut stairs, [4 + 5 * tread, 0, 1], [4 + 5 * tread + 32, 5, 7], Some(Mark::Whole));
        let mut w = World::new(&stairs, habitus, 30);
        let mut s = lie(&stairs, &habitus, [1.2, 2.0, 2.0]);
        let mut steps = 0;
        for _ in 0..90 {
            let (next, spy) = walk_checked(&mut w, &stairs, s, ahead(16_384), 1);
            assert!(spy.stepped.len() <= 1, "more than one step up in a tick");
            steps += spy.stepped.len();
            s = next;
        }
        assert_eq!(steps, 5, "tread {tread}: expected 5 step-ups, got {steps}");
        assert!((metres(&s)[1] - 2.5).abs() < 0.01, "tread {tread}: did not climb 5 stairs: {:?}", metres(&s));
    }

    // 5) One block beside two: single block walked onto; straddling the pair is held.
    let mut beside = under(|_, _| 0.0);
    fill_marks(&mut beside, [4, 0, 2], [5, 1, 4], Some(Mark::Whole));
    fill_marks(&mut beside, [4, 0, 4], [5, 2, 6], Some(Mark::Whole));
    let mut w = World::new(&beside, habitus, 30);
    let (s_one, _) = walk_checked(&mut w, &beside, lie(&beside, &habitus, [1.2, 2.0, 1.5]), ahead(16_384), 30);
    assert!(stands_on(&beside, &habitus, &s_one, [4, 0, 3]) || metres(&s_one)[0] > 2.5);
    let (s_straddle, _) = walk_checked(&mut w, &beside, lie(&beside, &habitus, [1.2, 2.0, 2.0]), ahead(16_384), 30);
    assert!(metres(&s_straddle)[0] < 2.0, "straddling 1 beside 2 climbed: {:?}", metres(&s_straddle));

    // 6) Mixed rim (part ground-level 0, part block-level 1 at y = 1 -> top 1.0 m), met on either side, before a
    // level-2 wall at x >= 4, y = 2 (top 1.5 m). Catches taking the highest of the floor under the body.
    let mut mixed =
        ground_of([-1; 3], [3; 3], |[x, y, z]| 1.75 - 0.5 * (x - 4.0).max(0.0) - 0.5 * (z - 4.0).max(0.0) - y);
    fill_marks(&mut mixed, [2, 1, 2], [4, 2, 6], Some(Mark::Whole)); // z = 2..4 filled (level 0), z = 4..6 unfilled over filled (level 1)
    fill_marks(&mut mixed, [4, 1, 2], [20, 3, 6], Some(Mark::Whole)); // level 2 wall at x = 4..20, y = 2 (top 1.5 m)
    assert_eq!(own_level(&mixed, [3, 1, 3]), 0, "ground side of mixed rim is level 0");
    assert_eq!(own_level(&mixed, [3, 1, 4]), 1, "block side of mixed rim is level 1");
    assert_eq!(own_level(&mixed, [3, 1, 5]), 1, "block side z=5 is also level 1");
    assert_eq!(own_level(&mixed, [4, 2, 3]), 2, "wall ahead on ground side is level 2");
    assert_eq!(own_level(&mixed, [4, 2, 4]), 2, "wall ahead on block side is level 2");
    let mut w = World::new(&mixed, habitus, 30);
    // Straddling z = 3..4 (feet on levels 0 and 1): lowest under feet is 0, so 0 -> 2 MUST be refused.
    let straddle = lie(&mixed, &habitus, [1.5, 2.5, 2.0]);
    assert_eq!(own_levels(&mixed, &state_box(&habitus, &straddle)), (0, 1));
    let (end_mix, spy_mix) = walk_checked(&mut w, &mixed, straddle, ahead(16_384), 30);
    assert!(!stands_on(&mixed, &habitus, &end_mix, [4, 2, 4]), "stepped from mixed (0,1) rim onto level 2");
    assert!(spy_mix.refused.iter().any(|r| matches!(r, Refused::Count(0, 2, _))));
    // Standing on the block side alone (z = 4..5, level 1): 1 -> 2 SUCCEEDS.
    let on_block = lie(&mixed, &habitus, [1.5, 2.5, 2.5]);
    assert_eq!(own_levels(&mixed, &state_box(&habitus, &on_block)), (1, 1));
    let (end_blk, _) = walk_checked(&mut w, &mixed, on_block, ahead(16_384), 30);
    assert!(metres(&end_blk)[1] > 1.49, "block side failed 1 -> 2: {:?}", metres(&end_blk));
    // Standing on the ground side alone (z = 2..3, level 0): 0 -> 2 is REFUSED.
    let on_ground = lie(&mixed, &habitus, [1.5, 2.5, 1.5]);
    assert_eq!(own_levels(&mixed, &state_box(&habitus, &on_ground)), (0, 0));
    let (end_gnd, _) = walk_checked(&mut w, &mixed, on_ground, ahead(16_384), 30);
    assert!(metres(&end_gnd)[1] < 1.05, "ground side climbed 0 -> 2: {:?}", metres(&end_gnd));

    // Also test a mixed rim AHEAD (part ground level 0, part level 2 at same 1.0 m top): catches taking the lowest
    // of the floor ahead!
    let mut ahead_mix =
        ground_of([-1; 3], [2; 3], |[_, y, z]| if z <= 4.0 { 2.0 - y } else { 2.0 - 3.0 * (z - 4.0) - y });
    // At x < 4, dig y = 1 on z <= 4 so there is a 0.5 m floor (level -1), and put cube [3, 0, 4] for level 0/1 floor.
    fill_marks(&mut ahead_mix, [0, 1, 0], [4, 2, 8], Some(Mark::Nothing));
    fill_marks(&mut ahead_mix, [0, 0, 4], [4, 1, 6], Some(Mark::Whole));
    // Ahead at x = 4: z = 3 is natural ground at 1.0 m (level 0); z = 4 has 2 cubes over unfilled [4, 0, 4] (level 2).
    fill_marks(&mut ahead_mix, [4, 0, 4], [6, 2, 6], Some(Mark::Whole));
    assert_eq!(own_level(&ahead_mix, [4, 1, 3]), 0);
    assert_eq!(own_level(&ahead_mix, [4, 1, 4]), 2);
    let mut w = World::new(&ahead_mix, habitus, 30);
    let from_pit = lie(&ahead_mix, &habitus, [1.5, 2.0, 2.0]);
    assert_eq!(own_levels(&ahead_mix, &state_box(&habitus, &from_pit)).0, -1);
    let (end_ahead, spy_ahead) = walk_checked(&mut w, &ahead_mix, from_pit, ahead(16_384), 30);
    assert!(metres(&end_ahead)[1] < 0.6, "stepped from -1 onto mixed (0,2) rim: {:?}", metres(&end_ahead));
    assert!(spy_ahead.refused.iter().any(|r| matches!(r, Refused::Count(-1, 2, _))));

    // 7) Out of a pit of 1 (leaves) and of 2 (stays).
    let mut pit1 = under(|_, _| 2.0);
    fill_marks(&mut pit1, [2, 1, 2], [5, 2, 5], Some(Mark::Nothing));
    let start1 = lie(&pit1, &habitus, [1.75, 2.0, 1.75]);
    assert_eq!(own_levels(&pit1, &state_box(&habitus, &start1)), (-1, -1));
    let mut w1 = World::new(&pit1, habitus, 30);
    let (end1, _) = walk_checked(&mut w1, &pit1, start1, ahead(16_384), 40);
    assert!(metres(&end1)[1] > 0.99, "trapped in pit of 1: {:?}", metres(&end1));

    let mut pit2 = under(|_, _| 2.0);
    fill_marks(&mut pit2, [2, 0, 2], [5, 2, 5], Some(Mark::Nothing));
    let start2 = lie(&pit2, &habitus, [1.75, 2.0, 1.75]);
    assert_eq!(own_levels(&pit2, &state_box(&habitus, &start2)), (-2, -2));
    let mut w2 = World::new(&pit2, habitus, 30);
    let (end2, _) = walk_checked(&mut w2, &pit2, start2, ahead(16_384), 40);
    assert!(metres(&end2)[1] < 0.1, "escaped pit of 2: {:?}", metres(&end2));
}

/// Out of a hole one deep onto a rim that is a gentle crease of two steep faces (slope 2, line up by c = 0,
/// 0.1, 0.5): stepped and stands on the crease, refused 5 cm off-center.
#[test]
fn hole_one_deep_steps_onto_a_gentle_crease_of_steep_faces() {
    let habitus = player();
    for c in [0.0_f64, 0.1, 0.5] {
        // Crease runs along x = 0, rising along +z at slope c, with walls at slope 2 (63.4 deg > 50).
        // Cell borders lie at x = 0 and z = 0, so the crease and the dug rim are exact.
        let mut ground = ground_of([-1; 3], [1; 3], |[x, y, z]| 2.0 * x.abs() + c * z - y);
        fill_marks(&mut ground, [-1, 0, -4], [1, 5, 0], Some(Mark::Nothing));
        fill_marks(&mut ground, [-1, -1, -4], [1, 0, 0], Some(Mark::Whole));
        assert_eq!(store_natural(&ground, [0, 0, -1]), (true, Some(Mark::Nothing)), "c={c}: 1 filled layer dug");
        assert_eq!(store_natural(&ground, [0, 1, -1]), (false, Some(Mark::Nothing)), "c={c}: upper voxel unfilled");
        assert_eq!(own_level(&ground, [0, -1, -1]), -1, "c={c}: rim floor is level -1");

        let start = lie(&ground, &habitus, [0.0, 0.5, -1.0]);
        let mut w = World::new(&ground, habitus, 30);
        let (end, spy) = walk_checked(&mut w, &ground, start, ahead(0), 40);
        assert!(
            spy.stepped.iter().any(|&(_, _, here, there)| here == -1 && there == 0),
            "c={c}: no -1 -> 0 step up onto crease (stepped {:?}, refused {:?})",
            spy.stepped,
            spy.refused
        );
        assert!(
            end.grounded && metres(&end)[2] > 0.5,
            "c={c}: did not stand on crease rim: pos {:?}, grounded {}",
            metres(&end),
            end.grounded
        );

        // 5 cm beside the crease middle, feet land on one steep wall alone -> step refused.
        let off = lie(&ground, &habitus, [0.05, 0.5, -1.0]);
        let mut w_off = World::new(&ground, habitus, 30);
        let (end_off, spy_off) = walk_checked(&mut w_off, &ground, off, ahead(0), 30);
        assert!(
            metres(&end_off)[2] < 0.0 && spy_off.refused.contains(&Refused::Steep),
            "c={c}: 5 cm off crease should refuse as steep (pos {:?}, refused {:?})",
            metres(&end_off),
            spy_off.refused
        );
    }
}

/// Untouched ground asks no level and makes no sweep for a step up, even when blocked by steep natural ground.
#[test]
fn untouched_ground_asks_no_level_and_makes_no_step_sweep() {
    let habitus = player();
    // Steep natural wall (70 degrees) that definitely blocks the walk.
    let steep = under(|x, _| if x <= 4.0 { 2.0 } else { 2.0 + (x - 4.0) * tan(70.0) });
    let mut w = World::new(&steep, habitus, 30);
    let (_, spy) = walk_checked(&mut w, &steep, lie(&steep, &habitus, [1.2, 3.0, 2.0]), ahead(16_384), 30);
    assert!(!spy.ended.is_empty(), "walk was actually blocked by steep wall");
    assert_eq!((spy.asked, spy.step_sweeps), (0, 0), "untouched ground asked levels or made step sweeps");

    for patch in [&ROUGH, &CALM] {
        let store = patch.store(false);
        let [ox, oy, oz] = patch.origin;
        let mut w = World::new(&store, habitus, 30);
        let mut total_asked = 0;
        let mut total_sweeps = 0;
        for step_i in 0..8 {
            let from = [
                (ox + 16 + step_i * 4) as f32 * VOXEL_METRES,
                (oy + patch.height - 2) as f32 * VOXEL_METRES,
                (oz + 20 + step_i * 3) as f32 * VOXEL_METRES,
            ];
            let Some(start) = drop_onto(&store, &habitus, from) else { continue };
            let (_, spy) = walk_checked(&mut w, &store, start, ahead((step_i as u16) * 8_192), 30);
            total_asked += spy.asked;
            total_sweeps += spy.step_sweeps;
        }
        assert_eq!((total_asked, total_sweeps), (0, 0), "{}: untouched patch did step work", patch.name);
    }
}

/// A validated 1 m body with a 0.5 m step gets onto one block at 0.725 m and 0.90 m rise, and not onto two.
#[test]
fn a_body_of_1_m_gets_onto_one_block_and_not_onto_two() {
    let body = MorkHabitus { height: 1.0, eye_height: 0.8, step_height: 0.5, ..player() };
    assert!(body.validate().is_ok());
    assert!(body.validate_against_tick(30).is_ok());
    assert!(walks_on_facets("one_metre", &body, 30, LIMIT).is_ok());

    // 1) Single block at 0.725 m rise (flat ground at 0.275 m, level-1 ledge topping at 1.0 m).
    let mut flat = under(|_, _| 0.55);
    fill_marks(&mut flat, [4, 1, 2], [20, 2, 6], Some(Mark::Whole));
    assert_eq!(own_level(&flat, [4, 1, 4]), 1);
    let start = lie(&flat, &body, [1.2, 2.0, 2.0]);
    assert!((1.0 - metres(&start)[1] - 0.725).abs() < 0.01, "rise: {}", 1.0 - metres(&start)[1]);
    let mut w = World::new(&flat, body, 30);
    let (end, spy) = walk_checked(&mut w, &flat, start, ahead(16_384), 40);
    assert!(
        !spy.stepped.is_empty() && metres(&end)[1] > 0.99,
        "1 m body missed 0.725 m block: pos {:?}, refused {:?}",
        metres(&end),
        spy.refused
    );

    // 2) Single block at 0.90 m rise (> 3/4 of body height): x <= 4 flat at 0.10 m, x > 4 rises so [4, 0, z] is
    // filled and cube [4, 1, z] (top 1.0 m) is level 1.
    let mut tall_one =
        ground_of([-1; 3], [3; 3], |[x, y, _]| if x <= 4.0 { 0.20 - y } else { 0.20 + 0.90 * (x - 4.0) - y });
    fill_marks(&mut tall_one, [4, 1, 2], [20, 2, 6], Some(Mark::Whole));
    assert_eq!(store_natural(&tall_one, [4, 0, 4]), (true, None), "[4, 0, 4] filled by slope");
    assert_eq!(own_level(&tall_one, [4, 1, 4]), 1);
    let start2 = lie(&tall_one, &body, [1.2, 2.0, 2.0]);
    assert!((1.0 - metres(&start2)[1] - 0.90).abs() < 0.01, "rise: {}", 1.0 - metres(&start2)[1]);
    let mut w2 = World::new(&tall_one, body, 30);
    let (end2, spy2) = walk_checked(&mut w2, &tall_one, start2, ahead(16_384), 40);
    assert!(
        !spy2.stepped.is_empty() && metres(&end2)[1] > 0.99,
        "1 m body missed 0.90 m single block: pos {:?}, refused {:?}",
        metres(&end2),
        spy2.refused
    );

    // 3) Two blocks at the same 0.90 m rise (level 2): refused.
    let mut two = under(|_, _| 0.20);
    fill_marks(&mut two, [4, 0, 2], [6, 2, 6], Some(Mark::Whole));
    assert_eq!(store_natural(&two, [4, 0, 4]), (false, Some(Mark::Whole)));
    assert_eq!(own_level(&two, [4, 1, 4]), 2);
    let start3 = lie(&two, &body, [1.2, 2.0, 2.0]);
    assert!((1.0 - metres(&start3)[1] - 0.90).abs() < 0.01);
    let mut w3 = World::new(&two, body, 30);
    let (end3, spy3) = walk_checked(&mut w3, &two, start3, ahead(16_384), 40);
    assert!(
        !stands_on(&two, &body, &end3, [4, 1, 4]) && spy3.refused.iter().any(|r| matches!(r, Refused::Count(0, 2, _))),
        "1 m body climbed two blocks at 0.90 m: pos {:?}, refused {:?}",
        metres(&end3),
        spy3.refused
    );
}

/// Ground 0.65 m over a layer (y = 0 filled, y = 1 sliver unfilled): holes 1 and 2 deep, 2-deep refilled by
/// half, and a floor partly blocks.
#[test]
fn ground_0_65_m_over_a_layer_counts_filled_voxels_only() {
    let habitus = player();
    let base = || under(|_, _| 1.3); // 0.65 m: y = 0 filled (0.25 m), y = 1 sliver (middle 0.75 m unfilled)

    // 1) Hole 1 deep (y = 0 and sliver y = 1 both dug -> floor at y = -1 is 0.0 m, rim at 0.65 m > step_height 0.6 m).
    let mut hole1 = base();
    fill_marks(&mut hole1, [1, 0, 2], [4, 2, 6], Some(Mark::Nothing));
    assert_eq!(store_natural(&hole1, [2, 1, 4]), (false, Some(Mark::Nothing)), "dug sliver is unfilled");
    assert_eq!(store_natural(&hole1, [2, 0, 4]), (true, Some(Mark::Nothing)), "dug layer below is filled");
    let s1 = lie(&hole1, &habitus, [1.25, 2.0, 2.0]);
    assert_eq!(own_levels(&hole1, &state_box(&habitus, &s1)), (-1, -1));
    let mut w1 = World::new(&hole1, habitus, 30);
    let (e1, _) = walk_checked(&mut w1, &hole1, s1, ahead(16_384), 40);
    assert!((metres(&e1)[1] - 0.65).abs() < 0.01, "trapped in 1-deep hole on 0.65 m ground: {:?}", metres(&e1));

    // 2) Hole 2 deep (y = -1, 0, 1 dug -> floor at -0.5 m, level -2): cannot leave.
    let mut hole2 = base();
    fill_marks(&mut hole2, [1, -1, 2], [4, 2, 6], Some(Mark::Nothing));
    let s2 = lie(&hole2, &habitus, [1.25, 2.0, 2.0]);
    assert_eq!(own_levels(&hole2, &state_box(&habitus, &s2)), (-2, -2));
    let mut w2 = World::new(&hole2, habitus, 30);
    let (e2, _) = walk_checked(&mut w2, &hole2, s2, ahead(16_384), 40);
    assert!(metres(&e2)[1] < -0.4, "escaped 2-deep hole on 0.65 m ground: {:?}", metres(&e2));

    // 3) 2-deep hole refilled by half (y = -1 put back Whole, y = 0 and 1 dug -> floor at 0.0 m is -1): leaves.
    let mut half = hole2;
    fill_marks(&mut half, [1, -1, 2], [4, 0, 6], Some(Mark::Whole));
    let s3 = lie(&half, &habitus, [1.25, 2.0, 2.0]);
    assert_eq!(own_levels(&half, &state_box(&habitus, &s3)), (-1, -1));
    let mut w3 = World::new(&half, habitus, 30);
    let (e3, _) = walk_checked(&mut w3, &half, s3, ahead(16_384), 40);
    assert!((metres(&e3)[1] - 0.65).abs() < 0.01, "trapped in half-refilled hole: {:?}", metres(&e3));

    // 4) Floor partly blocks (half of y = -1 is natural, half is Whole, both level -1): leaves.
    let mut partly = hole1;
    fill_marks(&mut partly, [1, -1, 4], [4, 0, 6], Some(Mark::Whole));
    let s4 = lie(&partly, &habitus, [1.25, 2.0, 2.0]);
    assert_eq!(own_levels(&partly, &state_box(&habitus, &s4)), (-1, -1));
    let mut w4 = World::new(&partly, habitus, 30);
    let (e4, _) = walk_checked(&mut w4, &partly, s4, ahead(16_384), 40);
    assert!((metres(&e4)[1] - 0.65).abs() < 0.01, "trapped on partly-block floor: {:?}", metres(&e4));
}

/// A slab hanging one voxel up (refused); a block on the side of steep ground (over air refused, over filled
/// whole ground climbed — catches counting cubes instead of field-filled voxels).
#[test]
fn hanging_slab_and_block_on_steep_ground_count_voxels_not_cubes() {
    let habitus = player();

    // 1) Slab hanging 1 voxel up (y = 1 Whole over open air y = 0, floor at 0.10 m so rise 0.90 m < 2 voxels):
    // only 1 cube in column, but y = 0 is unfilled -> level 2 -> refused.
    let mut slab = under(|_, _| 0.2);
    fill_marks(&mut slab, [4, 1, 2], [6, 2, 6], Some(Mark::Whole));
    assert_eq!(store_natural(&slab, [4, 0, 4]), (false, None));
    assert_eq!(own_level(&slab, [4, 1, 4]), 2);
    let mut w = World::new(&slab, habitus, 30);
    let (end, _) = walk_checked(&mut w, &slab, lie(&slab, &habitus, [1.2, 2.0, 2.0]), ahead(16_384), 40);
    assert!(
        !stands_on(&slab, &habitus, &end, [4, 1, 4]) && metres(&end)[1] < 0.2,
        "climbed hanging slab: {:?}",
        metres(&end)
    );

    // 2) Block on the side of steep ground (x = 0..4 slopes gently from 1.0 to -0.2, x = 4..8 rises steeply at
    // slope 1.3 = 52.4 deg): [4, 1, z] hangs over unfilled [4, 0, z] (h(4.5) = 0.45 < 0.5) against filled steep
    // bank [5, 1, z] (h(5.5) = 1.75 > 1.5), while the body's trailing edge at x = 2.8 stands at 0.08 m (rise
    // 0.92 m < 2 voxels). Level 2 -> refused.
    let mut steep_hang = ground_of([-1; 3], [3; 3], |[x, y, _]| {
        let h = if x <= 4.0 { 1.0 - 0.3 * x } else { -0.2 + 1.3 * (x - 4.0) };
        h - y
    });
    fill_marks(&mut steep_hang, [4, 1, 2], [5, 2, 6], Some(Mark::Whole));
    assert_eq!(store_natural(&steep_hang, [4, 0, 4]), (false, None), "[4, 0, 4] is unfilled air under block");
    assert_eq!(store_natural(&steep_hang, [5, 1, 4]), (true, None), "[5, 1, 4] is the steep bank behind it");
    assert_eq!(own_level(&steep_hang, [4, 1, 4]), 2);
    let mut w = World::new(&steep_hang, habitus, 30);
    let (end, _) = walk_checked(&mut w, &steep_hang, lie(&steep_hang, &habitus, [1.2, 2.0, 2.0]), ahead(16_384), 40);
    assert!(!stands_on(&steep_hang, &habitus, &end, [4, 1, 4]), "climbed hanging block on steep side");

    // 3) Single block whose filled ground voxel under it was also made Whole (real placement marks both cubes):
    // 2 cubes in column, but y = 0 is field-filled so y = 1 is level 1 (rise 0.725 m > step_height -> requires count).
    let mut two_marks_one_level = under(|_, _| 0.55);
    fill_marks(&mut two_marks_one_level, [4, 0, 2], [20, 2, 6], Some(Mark::Whole));
    assert_eq!(store_natural(&two_marks_one_level, [4, 0, 4]), (true, Some(Mark::Whole)));
    assert_eq!(own_level(&two_marks_one_level, [4, 1, 4]), 1);
    let mut w = World::new(&two_marks_one_level, habitus, 30);
    let (end, spy) = walk_checked(
        &mut w,
        &two_marks_one_level,
        lie(&two_marks_one_level, &habitus, [1.2, 2.0, 2.0]),
        ahead(16_384),
        40,
    );
    assert!(
        !spy.stepped.is_empty() && metres(&end)[1] > 0.99,
        "single block over whole-marked filled ground refused: {:?}",
        metres(&end)
    );
}

struct MissingLayer<'a> {
    store: &'a Store,
    hide_cy: i32,
}

impl Ground for MissingLayer<'_> {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        (at.y != self.hide_cy).then(|| self.store.chunk(at)).flatten()
    }
}

fn walk_on_seam(
    ground: &impl Ground,
    habitus: MorkHabitus,
    mut state: ActorState,
    yaw: u16,
    ticks: usize,
) -> (ActorState, Spy) {
    let mut cells = Cells::new(LIMIT);
    let reach = Reach::of(&habitus, 30, LIMIT);
    let mut all = Spy::default();
    for _ in 0..ticks {
        let mut spy = Spy::default();
        state = step(&mut cells, &reach, &state, ahead(yaw), ground, &mut spy);
        assert_eq!(cells.outside(), 0, "read past reach on seam");
        assert!(!overlaps(&mut cells, &habitus, &state.position, ground), "in ground after seam tick");
        all.stepped.extend(spy.stepped);
        all.refused.extend(spy.refused);
    }
    (state, all)
}

/// At a vertical chunk boundary, an unheld chunk below a cube or above a dug floor makes the floor level unknown and
/// refuses the step up instead of manufacturing natural support or a shallower hole.
#[test]
fn unheld_chunk_at_vertical_seam_makes_level_unknown_and_refuses_step() {
    // 1) Cube at y = 0 (chunk cy = 0) over open y = -1 (chunk cy = -1), beside a floor at 0 m and one at 0.10 m.
    // Held cy = -1: level 2 -> refused. Unheld cy = -1: level unknown -> refused (must not fabricate support).
    for (label, floor_voxels) in [("floor at 0 m", 0.0_f64), ("floor at 0.10 m", 0.2_f64)] {
        let mut hanging = ground_of([-1, -1, -1], [2, 2, 2], |[x, y, _]| {
            if x <= 4.0 { floor_voxels - y } else { floor_voxels - 3.0 * (x - 4.0) - y }
        });
        fill_marks(&mut hanging, [4, 0, 2], [6, 1, 6], Some(Mark::Whole));
        assert_eq!(store_natural(&hanging, [4, -1, 4]), (false, None), "{label}: y = -1 is open air");
        assert_eq!(own_level(&hanging, [4, 0, 4]), 2, "{label}: hanging cube is level 2");

        let habitus = player();
        let start = lie(&hanging, &habitus, [1.4, 1.0, 2.0]);
        let (end_held, spy_held) = walk_on_seam(&hanging, habitus, start, 16_384, 30);
        assert!(!stands_on(&hanging, &habitus, &end_held, [4, 0, 4]), "{label}: climbed hanging cube when held");
        assert!(
            spy_held.refused.iter().any(|r| matches!(r, Refused::Count(0, 2, _))),
            "{label}: expected Count(0, 2, _) when held, got {:?}",
            spy_held.refused
        );

        let missing = MissingLayer { store: &hanging, hide_cy: -1 };
        let (end_unheld, spy_unheld) = walk_on_seam(&missing, habitus, start, 16_384, 30);
        assert!(
            spy_unheld.stepped.is_empty() && !stands_on(&hanging, &habitus, &end_unheld, [4, 0, 4]),
            "{label}: climbed cube over unheld chunk cy = -1 (pos {:?}, stepped {:?})",
            metres(&end_unheld),
            spy_unheld.stepped
        );
        assert!(
            spy_unheld.refused.contains(&Refused::Unknown),
            "{label}: expected Unknown refusal on unheld seam, got {:?}",
            spy_unheld.refused
        );
    }

    // Also verify a supported cube at y = 0 (over filled y = -1) climbs when cy = -1 is held and refuses when unheld.
    let mut supported = ground_of([-1, -1, -1], [2, 2, 2], |[_, y, _]| 0.2 - y);
    fill_marks(&mut supported, [4, 0, 2], [20, 1, 6], Some(Mark::Whole));
    assert_eq!(own_level(&supported, [4, 0, 4]), 1);
    let habitus = player();
    let start_sup = lie(&supported, &habitus, [1.4, 1.0, 2.0]);
    let (end_sup_held, spy_sup_held) = walk_on_seam(&supported, habitus, start_sup, 16_384, 30);
    assert!(
        !spy_sup_held.stepped.is_empty() && metres(&end_sup_held)[1] > 0.49,
        "supported cube missed when held: {:?}",
        metres(&end_sup_held)
    );
    let missing_lower = MissingLayer { store: &supported, hide_cy: -1 };
    let (end_sup_unheld, spy_sup_unheld) = walk_on_seam(&missing_lower, habitus, start_sup, 16_384, 30);
    assert!(
        spy_sup_unheld.stepped.is_empty()
            && metres(&end_sup_unheld)[1] < 0.2
            && spy_sup_unheld.refused.contains(&Refused::Unknown),
        "supported cube climbed when lower chunk unheld: pos {:?}, refused {:?}",
        metres(&end_sup_unheld),
        spy_sup_unheld.refused
    );

    // 2) Dug floor at y = -2 (top -0.5 m, chunk cy = -1) with y = -1 dug and y = 0 in chunk cy = 0.
    // A validated 0.3 m body (step_height 0.15 m, radius 0.3 m) stays wholly inside cy = -1 (-0.5..-0.075 m) while its
    // feet straddle x = -1 where natural ground fills y = 0; stepping onto a 0.125 m cut rim at x = 1 succeeds when
    // cy = 0 is held (level -1) and refuses when cy = 0 is unheld (level unknown).
    let low_body = MorkHabitus { height: 0.3, eye_height: 0.25, step_height: 0.15, radius: 0.3, ..player() };
    assert!(low_body.validate().is_ok());
    assert!(low_body.validate_against_tick(30).is_ok());
    assert!(walks_on_facets("low_body", &low_body, 30, LIMIT).is_ok());
    let mut dug = ground_of([-1, -1, -1], [2, 2, 2], |[x, y, _]| if x <= 0.0 { 0.7 - y } else { 0.7 - 1.45 * x - y });
    fill_marks(&mut dug, [-2, -1, 2], [1, 0, 6], Some(Mark::Nothing));
    assert_eq!(store_natural(&dug, [-1, -2, 4]), (true, None));
    assert_eq!(store_natural(&dug, [-1, -1, 4]), (true, Some(Mark::Nothing)));
    assert_eq!(store_natural(&dug, [-1, 0, 4]), (true, None), "y = 0 in cy = 0 is filled and undug");
    assert_eq!(own_level(&dug, [-1, -2, 4]), -1);
    let start_dug = lie(&dug, &low_body, [0.1, -0.45, 2.0]);
    assert!((metres(&start_dug)[1] - (-0.5)).abs() < 1e-4, "dug floor at -0.5 m: {:?}", metres(&start_dug));
    let (end_dug_held, spy_dug_held) = walk_on_seam(&dug, low_body, start_dug, 16_384, 30);
    assert!(
        !spy_dug_held.stepped.is_empty() && metres(&end_dug_held)[0] > 0.5,
        "low body failed to step out of dug floor when cy = 0 held: pos {:?}, refused {:?}",
        metres(&end_dug_held),
        spy_dug_held.refused
    );
    let missing_upper = MissingLayer { store: &dug, hide_cy: 0 };
    let (end_dug_unheld, spy_dug_unheld) = walk_on_seam(&missing_upper, low_body, start_dug, 16_384, 30);
    assert!(
        spy_dug_unheld.stepped.is_empty()
            && metres(&end_dug_unheld)[0] < 0.3
            && spy_dug_unheld.refused.contains(&Refused::Unknown),
        "low body stepped out of dug floor when upper chunk cy = 0 unheld: pos {:?}, stepped {:?}, refused {:?}",
        metres(&end_dug_unheld),
        spy_dug_unheld.stepped,
        spy_dug_unheld.refused
    );
}

/// A kind with low `step_height` (0.3 m) is refused at one 0.5 m cube and allowed at a 0.25 m step.
#[test]
fn low_step_height_does_not_get_the_count_rule() {
    let low = MorkHabitus { step_height: 0.3, ..player() };
    let mut cube = under(|_, _| 0.0);
    fill_marks(&mut cube, [4, 0, 2], [6, 1, 6], Some(Mark::Whole));
    assert_eq!(own_level(&cube, [4, 0, 4]), 1);
    let mut w = World::new(&cube, low, 30);
    let (end, spy) = walk_checked(&mut w, &cube, lie(&cube, &low, [1.2, 2.0, 2.0]), ahead(16_384), 40);
    assert!(!stands_on(&cube, &low, &end, [4, 0, 4]) && metres(&end)[0] < 2.0, "low step_height climbed 0.5 m cube");
    assert!(spy.ended.iter().any(|f| matches!(f, Face::Cube(_))));

    // Within step_height (0.25 m rise onto a cube top at 0.5 m from 0.25 m ground): allowed by height.
    let mut low_step = under(|_, _| 0.5); // 0.25 m; y = 0 middle at 0.25 m is depth 0 (open) -> cube at y=0 is level 1
    fill_marks(&mut low_step, [4, 0, 2], [20, 1, 6], Some(Mark::Whole));
    let mut w2 = World::new(&low_step, low, 30);
    let (end2, spy2) = walk_checked(&mut w2, &low_step, lie(&low_step, &low, [1.2, 2.0, 2.0]), ahead(16_384), 40);
    assert!(
        !spy2.stepped.is_empty() && metres(&end2)[1] > 0.49,
        "low step_height missed 0.25 m cube: {:?}",
        metres(&end2)
    );

    // Count-rule boundary: 0.5 and the two adjacent f32 values beside it on a 0.725 m single block (exceeds 0.5 m,
    // so only kinds eligible for the count rule climb it).
    let mut tall_one = under(|_, _| 0.55); // 0.275 m ground -> cube at y = 1 (top 1.0 m) has rise 0.725 m
    fill_marks(&mut tall_one, [4, 1, 2], [20, 2, 6], Some(Mark::Whole));
    assert_eq!(own_level(&tall_one, [4, 1, 4]), 1);
    for (step_height, should_climb) in [(0.5_f32.next_down(), false), (0.5_f32, true), (0.5_f32.next_up(), true)] {
        let h = MorkHabitus { step_height, ..player() };
        assert!(h.validate().is_ok());
        let mut w = World::new(&tall_one, h, 30);
        let (end, spy) = walk_checked(&mut w, &tall_one, lie(&tall_one, &h, [1.2, 2.0, 2.0]), ahead(16_384), 40);
        if should_climb {
            assert!(
                !spy.stepped.is_empty() && metres(&end)[1] > 0.99,
                "step_height={step_height:?} should get count rule and climb 0.725 m block: pos {:?}",
                metres(&end)
            );
        } else {
            assert!(
                spy.stepped.is_empty() && metres(&end)[0] < 2.0,
                "step_height={step_height:?} (< 0.5) must not get count rule: pos {:?}",
                metres(&end)
            );
        }
    }
    // 0.5_f32.next_down() still travels its rounded step_height (0.5 m) by height.
    let near_half = MorkHabitus { step_height: 0.5_f32.next_down(), ..player() };
    let mut w_half = World::new(&cube, near_half, 30);
    let (end_half, spy_half) =
        walk_checked(&mut w_half, &cube, lie(&cube, &near_half, [1.2, 2.0, 2.0]), ahead(16_384), 40);
    assert!(
        !spy_half.stepped.is_empty() && metres(&end_half)[0] > 2.0,
        "0.5_f32.next_down() should still climb a 0.5 m cube by its rounded travel height: {:?}",
        metres(&end_half)
    );
}

/// Rows of one and of two cubes pressed on at 45 degrees, on level ground and on a 40-degree downhill slope.
#[test]
fn rows_of_one_and_two_pressed_at_45_degrees() {
    let habitus = player();
    let diag = 8_192_u16; // 45 degrees (+X, +Z)

    // Flat ground: row of 1s along z = 4 is stepped onto; row of 2s is slid along without climbing.
    let mut row1 = under(|_, _| 0.0);
    fill_marks(&mut row1, [-4, 0, 4], [24, 1, 5], Some(Mark::Whole));
    let mut w1 = World::new(&row1, habitus, 30);
    let (e1, _) = walk_checked(&mut w1, &row1, lie(&row1, &habitus, [1.0, 2.0, 1.3]), ahead(diag), 45);
    assert!(metres(&e1)[2] > 2.2, "did not cross row of 1s at 45 deg: {:?}", metres(&e1));

    let mut row2 = under(|_, _| 0.0);
    fill_marks(&mut row2, [-4, 0, 4], [24, 2, 5], Some(Mark::Whole));
    let mut w2 = World::new(&row2, habitus, 30);
    let (e2, _) = walk_checked(&mut w2, &row2, lie(&row2, &habitus, [1.0, 2.0, 1.3]), ahead(diag), 45);
    assert!(
        metres(&e2)[0] > 3.0 && metres(&e2)[2] < 2.0 && metres(&e2)[1] < 0.1,
        "row of 2s at 45 deg did not slide cleanly: {:?}",
        metres(&e2)
    );

    // 40-degree downhill slope along +X with rows of 1s and 2s along z = 8: body stays grounded in every tick while
    // pressed at 45 degrees (catches putting the body down only once a tick).
    let slope_h = |x: f64| 24.0 - x * tan(40.0);
    let mut s_row1 = under(|x, _| slope_h(x));
    let mut s_row2 = under(|x, _| slope_h(x));
    for x in 0..32 {
        let surf = (slope_h(f64::from(x) + 0.5) - 0.5).floor() as i32;
        s_row1.set_mark([x, surf + 1, 8], Some(Mark::Whole));
        s_row2.set_mark([x, surf + 1, 8], Some(Mark::Whole));
        s_row2.set_mark([x, surf + 2, 8], Some(Mark::Whole));
    }
    let mut ws1 = World::new(&s_row1, habitus, 30);
    let mut st1 = lie(&s_row1, &habitus, [2.0, 14.0, 3.2]);
    let mut crossed = false;
    let mut stepped_row1 = false;
    for tick in 0..45 {
        let (next, spy) = walk_checked(&mut ws1, &s_row1, st1, ahead(diag), 1);
        if !stepped_row1 {
            assert!(
                next.grounded,
                "approaching row of 1s on 40 deg slope off ground at tick {tick}: {:?}",
                metres(&next)
            );
        }
        stepped_row1 |= !spy.stepped.is_empty();
        crossed |= metres(&next)[2] > 4.2;
        st1 = next;
    }
    assert!(stepped_row1 && crossed, "did not step across downhill row of 1s at 45 deg: {:?}", metres(&st1));

    let mut ws2 = World::new(&s_row2, habitus, 30);
    let mut st2 = lie(&s_row2, &habitus, [2.0, 14.0, 3.2]);
    for tick in 0..45 {
        let (next, _) = walk_checked(&mut ws2, &s_row2, st2, ahead(diag), 1);
        assert!(next.grounded, "row of 2s on 40 deg slope off ground at tick {tick}: {:?}", metres(&next));
        assert!(metres(&next)[2] < 4.0, "climbed downhill row of 2s at tick {tick}: {:?}", metres(&next));
        st2 = next;
    }
    assert!(metres(&st2)[0] > 4.0, "did not slide down row of 2s: {:?}", metres(&st2));
}

/// A leg of 1 m at one cube (climbs, even with a two-cube wall right behind it) and at a two-cube wall (stops — both
/// catch probing by the whole leg instead of 1/16 m).
#[test]
fn a_leg_of_1_m_climbs_one_cube_and_stops_at_two() {
    let fast = striding(1.0);
    // Flat ground at 0.10 m (0.2 voxels -> y = 0 unfilled).
    // 1) One cube at x = 4 (top 0.5 m, level 1) with a 2-cube wall right behind it at x = 5 (top 1.0 m, level 2):
    // probing by 1/16 m lands on x = 4 (level 1) and climbs onto it; probing by the whole 1 m leg overshoots x = 4
    // onto x = 5 (level 2) and is refused, leaving the body stuck at x = 1.7 m on the lower floor.
    let mut one_before_two = under(|_, _| 0.2);
    fill_marks(&mut one_before_two, [4, 0, 2], [5, 1, 6], Some(Mark::Whole));
    fill_marks(&mut one_before_two, [5, 0, 2], [6, 2, 6], Some(Mark::Whole));
    assert_eq!(own_level(&one_before_two, [4, 0, 4]), 1);
    assert_eq!(own_level(&one_before_two, [5, 1, 4]), 2);
    let mut w1 = World::new(&one_before_two, fast, 30);
    let (e1, spy1) =
        walk_checked(&mut w1, &one_before_two, lie(&one_before_two, &fast, [1.65, 2.0, 2.0]), ahead(16_384), 1);
    assert!(
        !spy1.stepped.is_empty() && stands_on(&one_before_two, &fast, &e1, [4, 0, 4]),
        "1 m leg missed 1 cube before a 2-cube wall: pos {:?}, refused {:?}",
        metres(&e1),
        spy1.refused
    );

    // 2) Thin 2-high wall at x = 4, y = 0..2 (top 1.0 m, level 2, rise 0.90 m < 2*VOXEL) with a 1-high block right
    // behind it at x = 5, y = 0 (top 0.5 m, level 1): a narrow body (width 0.4 m) probing by the whole 1 m leg jumps
    // clean over the 0.5 m-wide wall onto x = 5 (level 1), whereas probing by 1/16 m lands on x = 4 (level 2) and stops.
    let slim_fast = MorkHabitus { radius: 0.2, ..fast };
    let mut two = under(|_, _| 0.2);
    fill_marks(&mut two, [4, 0, 2], [5, 2, 6], Some(Mark::Whole));
    fill_marks(&mut two, [5, 0, 2], [6, 1, 6], Some(Mark::Whole));
    assert_eq!(own_level(&two, [4, 1, 4]), 2);
    assert_eq!(own_level(&two, [5, 0, 4]), 1);
    let mut w2 = World::new(&two, slim_fast, 30);
    let (e2, spy2) = walk_checked(&mut w2, &two, lie(&two, &slim_fast, [1.75, 2.0, 2.0]), ahead(16_384), 3);
    assert!(metres(&e2)[0] < 2.0, "1 m leg jumped a thin 2-block wall: {:?}", metres(&e2));
    assert!(spy2.refused.iter().any(|r| matches!(r, Refused::Count(0, 2, _))));
}

fn check_asymmetric_lintel() {
    // Asymmetric lintel ONLY ahead: 1 m body with 0.5 m step height on ground at 1.8125 m (falling at slope 0.375
    // beyond the riser on cell border x = 4), stepping onto a level-1 cube topping at 2.0 m (rise 0.1875 m, landing
    // head at 3.0 m). A lintel at 3.0 m ahead alone fits exactly; 1 cm lower (2.99 m) refuses by roof.
    let one_metre = MorkHabitus { height: 1.0, eye_height: 0.8, step_height: 0.5, ..player() };
    assert!(one_metre.validate().is_ok());
    assert!(one_metre.validate_against_tick(30).is_ok());
    assert!(walks_on_facets("one_metre", &one_metre, 30, LIMIT).is_ok());
    let floor_depth = |[x, y, _]: [f64; 3]| {
        if x <= 4.0 { 3.625 - y } else { 3.625 - 0.375 * (x - 4.0) - y }
    };
    let mut fit_lintel = ground_of([-1, 0, -1], [3, 2, 2], floor_depth);
    fill_marks(&mut fit_lintel, [4, 3, 2], [6, 4, 6], Some(Mark::Whole)); // level-1 cube top at 2.0 m
    fill_marks(&mut fit_lintel, [4, 6, 2], [6, 7, 6], Some(Mark::Whole)); // lintel at 3.0 m, ahead only
    assert_eq!(store_natural(&fit_lintel, [4, 2, 4]), (true, None));
    assert_eq!(store_natural(&fit_lintel, [4, 3, 4]), (false, Some(Mark::Whole)));
    assert_eq!(own_level(&fit_lintel, [4, 3, 4]), 1);
    let start_fit = lie(&fit_lintel, &one_metre, [1.4, 2.5, 2.0]);
    assert!((metres(&start_fit)[1] - 1.8125).abs() < 1e-4, "floor height: {:?}", metres(&start_fit));
    let mut wf = World::new(&fit_lintel, one_metre, 30);
    let (mut s_fit, mut stood_fit, mut stepped_fit) = (start_fit, false, false);
    for _ in 0..30 {
        let (next, spy) = walk_checked(&mut wf, &fit_lintel, s_fit, ahead(16_384), 1);
        stepped_fit |= spy.stepped.iter().any(|&(_, _, here, there)| here == 0 && there == 1);
        s_fit = next;
        if stands_on(&fit_lintel, &one_metre, &s_fit, [4, 3, 4]) {
            stood_fit = true;
            break;
        }
    }
    assert!(stood_fit && stepped_fit, "1 m body refused exact-fit lintel ahead: pos {:?}", metres(&s_fit));

    // Same geometry with a flat natural ceiling ~1 cm lower (2.9897 m = 5.9794 voxels) in cell y = 4..8 for x >= 4,
    // dug open on x < 4 so the lintel still starts only ahead of the riser.
    let mut low_lintel =
        ground_of([-1, 0, -1], [3, 2, 2], |[x, y, z]| if y <= 4.0 { floor_depth([x, y, z]) } else { 98.0 / 256.0 });
    fill_marks(&mut low_lintel, [-16, 4, -16], [4, 8, 16], Some(Mark::Nothing)); // clear above x < 4
    fill_marks(&mut low_lintel, [4, 3, 2], [6, 4, 6], Some(Mark::Whole));
    assert_eq!(own_level(&low_lintel, [4, 3, 4]), 1);
    let start_low = lie(&low_lintel, &one_metre, [1.4, 2.5, 2.0]);
    assert!((metres(&start_low)[1] - 1.8125).abs() < 1e-4);
    // Confirm the ceiling lies ~1 cm below 3.0 m over the cube and is open over the start.
    {
        let mut cells = Cells::new(LIMIT);
        let probe_over = Aabb {
            low: [4 * VOXEL + 100, 4 * VOXEL, 4 * VOXEL],
            high: [4 * VOXEL + VOXEL / 2, 4 * VOXEL + METRE - 20_000, 4 * VOXEL + VOXEL / 2],
        };
        let mut bounds = probe_over;
        bounds.high[1] += METRE;
        cells.gather(&low_lintel, ChunkPos::new(0, 0, 0), &bounds).expect("ceiling cells");
        let up = cells.sweep(&probe_over, Axis::Y, METRE);
        let roof_m = (probe_over.high[1] + up.moved) as f32 / METRE as f32;
        assert!((roof_m - 2.9897).abs() < 0.002, "expected lintel at ~2.99 m, got {roof_m:.4} m");
    }
    let mut wl_low = World::new(&low_lintel, one_metre, 30);
    let (end_low, spy_low) = walk_checked(&mut wl_low, &low_lintel, start_low, ahead(16_384), 30);
    assert!(
        !stands_on(&low_lintel, &one_metre, &end_low, [4, 3, 4]) && spy_low.refused.contains(&Refused::Roof),
        "1 m body did not refuse 1 cm lower lintel: pos {:?}, refused {:?}",
        metres(&end_low),
        spy_low.refused
    );
}

/// A rim of 0.65 m under a roof at 2.5 m (1.8 m passes, 1.9 m refused), a dug tunnel 2 m high (level passes,
/// stepped refused for 1.8 m), and a step under the calm patch's overhang.
#[test]
fn low_roofs_dug_tunnels_and_the_overhang() {
    // 1) Rim of 0.65 m under a roof at 2.5 m: 1.8 m fits (2.45 <= 2.5), 1.9 m does not (2.55 > 2.5).
    // Also catches lifting the whole body to fixed voxel heights (0.5 m too low, 1.0 m hits the 2.5 m roof).
    let mut rim = under(|_, _| 1.3); // 0.65 m
    fill_marks(&mut rim, [0, 0, 2], [4, 2, 6], Some(Mark::Nothing)); // 1-deep hole at 0.0 m (level -1)
    fill_marks(&mut rim, [0, 5, 1], [8, 6, 7], Some(Mark::Whole)); // roof bottom at 2.5 m
    let p18 = MorkHabitus { height: 1.8, ..player() };
    let p19 = MorkHabitus { height: 1.9, ..player() };
    let s18 = lie(&rim, &p18, [1.25, 0.4, 2.0]);
    let s19 = lie(&rim, &p19, [1.25, 0.4, 2.0]);
    assert_eq!(own_levels(&rim, &state_box(&p18, &s18)), (-1, -1));
    let mut w18 = World::new(&rim, p18, 30);
    let (e18, _) = walk_checked(&mut w18, &rim, s18, ahead(16_384), 40);
    assert!((metres(&e18)[1] - 0.65).abs() < 0.01, "1.8 m body missed 0.65 m rim under 2.5 m roof: {:?}", metres(&e18));
    let mut w19 = World::new(&rim, p19, 30);
    let (e19, spy19) = walk_checked(&mut w19, &rim, s19, ahead(16_384), 40);
    assert!(metres(&e19)[1] < 0.1, "1.9 m body squeezed under 2.5 m roof: {:?}", metres(&e19));
    assert!(spy19.refused.contains(&Refused::Roof));

    check_asymmetric_lintel();

    // 2) Dug tunnel 2 m high: level passes; stepped up by 1 voxel refuses 1.8 m (room on lower side is 1.5 m).
    let mut level_tunnel = under(|_, _| 12.0);
    fill_marks(&mut level_tunnel, [0, 2, 2], [10, 6, 6], Some(Mark::Nothing)); // floor 1.0 m, roof 3.0 m
    let mut wl = World::new(&level_tunnel, p18, 30);
    let (el, _) = walk_checked(&mut wl, &level_tunnel, lie(&level_tunnel, &p18, [1.0, 1.1, 2.0]), ahead(16_384), 40);
    assert!(metres(&el)[0] > 3.5, "blocked in level 2 m tunnel: {:?}", metres(&el));

    let mut stepped_tunnel = under(|_, _| 12.0);
    fill_marks(&mut stepped_tunnel, [0, 2, 2], [5, 6, 6], Some(Mark::Nothing)); // x < 2.5 m: floor 1.0 m, roof 3.0 m
    fill_marks(&mut stepped_tunnel, [5, 3, 2], [10, 7, 6], Some(Mark::Nothing)); // x >= 2.5 m: floor 1.5 m, roof 3.5 m
    let mut ws = World::new(&stepped_tunnel, p18, 30);
    let (es, spy_s) =
        walk_checked(&mut ws, &stepped_tunnel, lie(&stepped_tunnel, &p18, [1.2, 1.1, 2.0]), ahead(16_384), 40);
    assert!(metres(&es)[0] < 2.5, "1.8 m body stepped up in 2 m stepped tunnel: {:?}", metres(&es));
    assert!(spy_s.refused.contains(&Refused::Roof), "expected Roof refusal: {:?}", spy_s.refused);

    // 3) Under the calm patch's overhang (undercut hillside at voxel column [144, -31..-21, 436]): natural rock
    // overhangs above the floor. A single block at [144, -29, 434] (rise ~0.63 m) is stepped onto by a 1.8 m player
    // and a 2.0 m body (whose spare room is under 1.0 m, blocking a fixed 1.0 m lift), and refused by roof for 2.3 m.
    let mut overhang = CALM.store(false);
    let cube = [144, -29, 434];
    overhang.set_mark([144, -30, 434], Some(Mark::Whole));
    overhang.set_mark(cube, Some(Mark::Whole));
    assert_eq!(own_level(&overhang, cube), 1, "overhang block is level 1");
    let probe = [72.25, -14.2, 218.25];
    let p20 = MorkHabitus { height: 2.0, ..player() };
    let p23 = MorkHabitus { height: 2.3, ..player() };
    for (label, h, should_climb) in [("1.8 m", p18, true), ("2.0 m", p20, true), ("2.3 m", p23, false)] {
        let start = drop_onto(&overhang, &h, probe).unwrap_or_else(|| panic!("{label}: clear start under overhang"));
        // Verify natural rock overhangs directly above start.
        let mut cells = Cells::new(LIMIT);
        let origin = ChunkPos::new(start.position.chunk[0], start.position.chunk[1], start.position.chunk[2]);
        let b = BodyBox::new(h.radius, h.height).at(start.position.offset.map(|m| (m * METRE as f32).round() as i32));
        let mut bounds = b;
        bounds.high[1] += 4 * METRE;
        cells.gather(&overhang, origin, &bounds).expect("overhang cells");
        let up = cells.sweep(&b, Axis::Y, 4 * METRE);
        assert!(up.met.is_some(), "{label}: no overhang roof above start");
        let spare = up.moved as f32 / METRE as f32;
        let rise = (cube[1] + 1) as f32 * VOXEL_METRES - metres(&start)[1];
        assert!(rise > 0.60 && rise < 0.70, "{label}: unexpected rise {rise:.3} m");
        let mut wc = World::new(&overhang, h, 30);
        let (mut cur, mut stood, mut stepped, mut roof_refused) = (start, false, false, false);
        for _ in 0..40 {
            let (next, spy) = walk_checked(&mut wc, &overhang, cur, ahead(32_768), 1);
            stepped |= !spy.stepped.is_empty();
            roof_refused |= spy.refused.contains(&Refused::Roof);
            cur = next;
            if stands_on(&overhang, &h, &cur, cube) {
                stood = true;
                break;
            }
        }
        if should_climb {
            assert!(stood && stepped, "{label}: missed block under calm overhang (spare {spare:.3} m)");
        } else {
            assert!(
                !stood && roof_refused,
                "{label}: expected roof refusal under calm overhang (spare {spare:.3} m, stepped {stepped})"
            );
        }
    }
}

#[derive(Default)]
struct SweepCounter {
    sweeps: u32,
    looks: u32,
}

impl Watch for SweepCounter {
    fn swept(&mut self, _: Purpose, _: &Aabb, _: Axis, _: i32, _: Sweep) {
        self.sweeps += 1;
    }
    fn looked(&mut self) {
        self.looks += 1;
    }
}

fn check_exact_5200_boundary(cells: &mut Cells, reach: &Reach, habitus: MorkHabitus) {
    let flat = under(|_, _| 0.0);
    let flat_start = lie(&flat, &habitus, [2.0, 2.0, 2.0]);
    let mut exact_inputs = Vec::new();
    let mut expected = flat_start;
    let mut total = 0_u32;
    while total < 5_200 {
        let input = if 5_200 - total >= 2 {
            ahead(if (exact_inputs.len() / 8) % 2 == 0 { 16_384 } else { 49_152 })
        } else {
            MoveInput::neutral()
        };
        let mut tick_watch = SweepCounter::default();
        let next = step(cells, reach, &expected, input, &flat, &mut tick_watch);
        assert!(
            tick_watch.sweeps > 0 && total + tick_watch.sweeps <= 5_200,
            "unexpected flat-ground tick cost {} at total {total}",
            tick_watch.sweeps
        );
        total += tick_watch.sweeps;
        expected = next;
        exact_inputs.push(input);
    }
    assert_eq!(total, 5_200);
    let mut exact_watch = SweepCounter::default();
    let exact = replay(cells, reach, &flat_start, exact_inputs.iter().copied(), &flat, &mut exact_watch);
    assert_eq!(exact, Some(expected), "replay ending on exactly 5,200 sweeps must be kept");
    assert_eq!(exact_watch.sweeps, 5_200, "exact-5200 watch counted {} sweeps", exact_watch.sweeps);
    assert_eq!(cells.sweeps(), 5_200, "exact-5200 counter reported {} sweeps", cells.sweeps());
    assert_eq!(cells.outside(), 0, "exact-5200 replay read past reach");

    let mut over_watch = SweepCounter::default();
    let over = replay(
        cells,
        reach,
        &flat_start,
        exact_inputs.iter().copied().chain(std::iter::once(MoveInput::neutral())),
        &flat,
        &mut over_watch,
    );
    assert!(over.is_none(), "replay asking for more than 5,200 sweeps must be thrown away");
    assert_eq!(over_watch.sweeps, 5_200, "over-5200 watch counted {} sweeps", over_watch.sweeps);
    assert_eq!(cells.sweeps(), 5_200, "over-5200 counter reported {} sweeps", cells.sweeps());
    assert_eq!(cells.outside(), 0, "over-5200 replay read past reach");
}

/// A replay in the gully and on dug ground, stepped on until it is thrown away: 5,200 sweeps and not one more by the
/// test's own count, never reading past the reach, and returning `None` so the replay is discarded whole.
#[test]
fn a_replay_in_the_gully_and_on_dug_ground_stops_at_5200_sweeps() {
    // 1) Gully under a roof: `h = x + |z - 2|` m under roof `y = x + 4` m, 1.5 mm to spare.
    let gully = ground_of([-2, -3, -1], [4, 4, 2], |[x, y, z]| (x + (z - 4.0).abs() - y).max(y - (x + 8.0)));
    let narrow = MorkHabitus { radius: 0.25, height: 3.25 - 1573.0 / METRE as f32, terminal_speed: 30.0, ..player() };
    let reach_g = walks_on_facets("gully_player", &narrow, 30, LIMIT).expect("fits");
    let start_g = ActorState { position: position([0.0, 0.50001, 2.0]), grounded: true, ..ActorState::default() };
    let mut cells = Cells::new(LIMIT);
    let mut watch = SweepCounter::default();
    let res = replay(&mut cells, &reach_g, &start_g, (0..500).map(|_| ahead(16_384)), &gully, &mut watch);
    assert!(res.is_none(), "gully replay was not thrown away");
    assert_eq!(watch.sweeps, 5_200, "gully watch counted {} sweeps", watch.sweeps);
    assert_eq!(cells.sweeps(), 5_200, "gully counter reported {} sweeps", cells.sweeps());
    assert_eq!(cells.outside(), 0, "gully replay read past reach");

    // 2) Dug ground (rough patch strewn with dug holes and blocks): walk in a turning loop inside the patch until
    // the 5,200-sweep replay budget runs out.
    let dug = ROUGH.store(true);
    let habitus = player();
    let reach = walks_on_facets("player", &habitus, 30, LIMIT).expect("fits");
    let [ox, oy, oz] = ROUGH.origin;
    let start_d = (20..44)
        .flat_map(|dx| (20..44).map(move |dz| (ox + dx, oz + dz)))
        .find_map(|(x, z)| {
            let surf = patch_surface(&dug, x, z, oy, oy + ROUGH.height)?;
            drop_onto(
                &dug,
                &habitus,
                [(x as f32 + 0.5) * VOXEL_METRES, (surf + 3) as f32 * VOXEL_METRES, (z as f32 + 0.5) * VOXEL_METRES],
            )
        })
        .expect("start on strewn rough patch");
    let turning = |n: usize| {
        (0..n).map(|tick| {
            let yaw = ((tick / 15 * 9_000) % 65_536) as u16;
            ahead(yaw)
        })
    };
    // Short replay fits inside the budget and matches stepping tick by tick bit-for-bit.
    let mut short_watch = SweepCounter::default();
    let short = replay(&mut cells, &reach, &start_d, turning(8), &dug, &mut short_watch).expect("8 ticks fit");
    assert_eq!(cells.sweeps(), short_watch.sweeps);
    assert!(short_watch.sweeps < 5_200);
    let mut by_step = start_d;
    for input in turning(8) {
        by_step = step(&mut cells, &reach, &by_step, input, &dug, &mut ());
    }
    assert_eq!(short, by_step, "replay within budget differs from stepping tick by tick");

    // Long replay on dug ground runs out at exactly 5,200 sweeps and is thrown away whole.
    let mut dug_watch = SweepCounter::default();
    let long = replay(&mut cells, &reach, &start_d, turning(4_000), &dug, &mut dug_watch);
    assert!(long.is_none(), "dug-ground replay was not thrown away");
    assert_eq!(dug_watch.sweeps, 5_200, "dug watch counted {} sweeps", dug_watch.sweeps);
    assert_eq!(cells.sweeps(), 5_200, "dug counter reported {} sweeps", cells.sweeps());
    assert_eq!(cells.outside(), 0, "dug-ground replay read past reach");

    // 3) Exact boundary: a replay ending on literally 5,200 sweeps is kept; asking for one sweep more throws it away.
    check_exact_5200_boundary(&mut cells, &reach, habitus);

    // After a thrown-away replay, an ordinary step matches one before it and is not stuck exhausted.
    let mut after_watch = SweepCounter::default();
    let after = step(&mut cells, &reach, &start_d, turning(1).next().expect("one"), &dug, &mut after_watch);
    let mut fresh = Cells::new(LIMIT);
    let expected = step(&mut fresh, &reach, &start_d, turning(1).next().expect("one"), &dug, &mut ());
    assert_eq!(after, expected, "step after thrown-away replay differs from a fresh step");
    assert_eq!(cells.sweeps(), after_watch.sweeps);
    assert!(cells.sweeps() > 0 && cells.outside() == 0);
}

/// A replay bounded by both `REPLAY_RING` (512 inputs) and `REPLAY_SWEEPS` (5,200 sweeps) stops at whichever comes
/// first: a body pressed against a wall finishes all `REPLAY_RING` steps well inside 5,200 sweeps (where unbounded
/// inputs run over 1,000 steps to spend 5,200 sweeps), while the gully still hits 5,200 sweeps in 12–13 capped steps.
#[test]
fn a_ring_bounded_replay_stops_at_replay_ring_or_5200_sweeps() {
    let ring = crate::predict::REPLAY_RING;
    assert_eq!(ring, 512);
    let habitus = player();
    let reach = walks_on_facets("player", &habitus, 30, LIMIT).expect("fits");
    let mut cells = Cells::new(LIMIT);

    // 1) Body pressed against a 2-high wall (4 sweeps/step): unbounded inputs run > 1,000 steps to exhaust 5,200
    // sweeps, whereas REPLAY_RING inputs finish inside 5,200 sweeps and return the exact stepped state.
    let mut wall = under(|_, _| 0.0);
    fill_marks(&mut wall, [4, 0, 0], [5, 2, 8], Some(Mark::Whole));
    let start_w = lie(&wall, &habitus, [1.65, 2.0, 2.0]);
    let mut unbounded_steps = 0_u32;
    let unbounded = replay(
        &mut cells,
        &reach,
        &start_w,
        (0..4_000).map(|_| ahead(16_384)).inspect(|_| unbounded_steps += 1),
        &wall,
        &mut (),
    );
    assert!(unbounded.is_none());
    assert_eq!(cells.sweeps(), 5_200);
    assert!(unbounded_steps > 1_000, "wall replay took only {unbounded_steps} steps to spend 5,200 sweeps");

    let mut ring_steps = 0_u32;
    let bounded = replay(
        &mut cells,
        &reach,
        &start_w,
        (0..ring).map(|_| ahead(16_384)).inspect(|_| ring_steps += 1),
        &wall,
        &mut (),
    );
    let mut by_step = start_w;
    for _ in 0..ring {
        by_step = step(&mut cells, &reach, &by_step, ahead(16_384), &wall, &mut ());
    }
    assert_eq!(bounded, Some(by_step), "REPLAY_RING wall replay should complete inside 5,200 sweeps");
    assert_eq!(ring_steps as usize, ring);

    // 2) Gully under a roof: with the 384-sweep tick cap, hits 5,200 sweeps first (in 12 to 13 whole steps), long
    // before REPLAY_RING.
    let gully = ground_of([-2, -3, -1], [4, 4, 2], |[x, y, z]| (x + (z - 4.0).abs() - y).max(y - (x + 8.0)));
    let narrow = MorkHabitus { radius: 0.25, height: 3.25 - 1573.0 / METRE as f32, terminal_speed: 30.0, ..player() };
    let reach_g = walks_on_facets("gully_player", &narrow, 30, LIMIT).expect("fits");
    let start_g = ActorState { position: position([0.0, 0.50001, 2.0]), grounded: true, ..ActorState::default() };
    let mut gully_steps = 0_u32;
    let gully_res = replay(
        &mut cells,
        &reach_g,
        &start_g,
        (0..ring).map(|_| ahead(16_384)).inspect(|_| gully_steps += 1),
        &gully,
        &mut (),
    );
    assert!(gully_res.is_none());
    assert_eq!(cells.sweeps(), 5_200);
    let whole = gully_steps.saturating_sub(1);
    assert!((12..=13).contains(&whole), "expected 12–13 whole gully steps before 5,200 sweeps, got {whole}");
}
