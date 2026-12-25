//! Grounds and cases for a fall turned in pieces (DESIGN.md, sections 2, 8 and 12, step 4a).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::manual_midpoint,
    reason = "made-up grounds and starts a few metres wide"
)]

use super::cap_tests::{calibrate_gully_roof, gully_band, narrow_habitus, probe_gully_store};
use super::patches::{ROUGH, Store};
use super::raised_tests::{FORMS, block, feet, unturned};
use super::reach::{PART, PROBE};
use super::slide::{Faces, Normal};
use super::step::Walker;
use super::tests::{Rng, foam, ground_of, scale, seed};
use super::walk_tests::{LIMIT, World, kind, metres, player, position, under};
use super::*;
use crate::actors::position::MorkPosition;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, MoveInput};
use crate::world::ChunkPos;

/// The slot's body radius: 5/16 m, whole units.
const SLOT_RADIUS: f64 = 0.3125;

/// Counts sweeps by purpose and checks that no swept box is inverted or draws its feet up past a crawl over its head.
#[derive(Default)]
struct Tally {
    falls: u32,
    asks: u32,
    inverted: u32,
    short: i32,
    tall: i32,
}

impl Watch for Tally {
    fn swept(&mut self, why: Purpose, body: &Aabb, _: Axis, by: i32, _: Sweep) {
        self.falls += u32::from(why == Purpose::Fall);
        self.asks += u32::from(why == Purpose::Borne);
        let tall = body.high[1] - body.low[1];
        self.inverted += u32::from(tall <= 0);
        if self.tall == 0 {
            self.tall = tall;
        }
        // Doubt probes lower the head for a single-unit ask; every piece sweep keeps feet within 1,024 of head.
        if matches!(why, Purpose::Fall | Purpose::Borne) && by.abs() > 1 {
            self.short = self.short.max(self.tall - tall);
        }
    }
}

#[derive(Default, PartialEq, Eq)]
enum AirDrop {
    #[default]
    None,
    InAir,
    Landed,
}

/// Records faces met and air drops observed during a fall, to verify that made grounds are crossed as claimed.
#[derive(Default)]
struct FallTrace {
    walls: [bool; 2],
    slopes: [bool; 2],
    air: AirDrop,
    met_cube: bool,
    break_x: i32,
    first: [i32; 3],
    second: [i32; 3],
}

impl Watch for FallTrace {
    fn swept(&mut self, why: Purpose, body: &Aabb, axis: Axis, by: i32, found: Sweep) {
        if why != Purpose::Fall {
            return;
        }
        match found.met {
            Some(Face::Facet(grows)) => {
                self.walls[0] |= grows[0] < 0;
                self.walls[1] |= grows[0] > 0;
                self.slopes[0] |= grows == self.first;
                if grows == self.second {
                    self.slopes[1] = true;
                    if self.air == AirDrop::InAir && axis == Axis::Y && by < 0 && found.moved < 0 {
                        self.air = AirDrop::Landed;
                    }
                }
            }
            Some(Face::Cube(_)) => self.met_cube = true,
            None if axis == Axis::Y && by < 0 && body.low[0] > self.break_x && self.air == AirDrop::None => {
                self.air = AirDrop::InAir;
            }
            _ => {}
        }
    }
}

/// Runs a `Walker` fall from `body` in `parts` without stepping horizontally, stopping if borne.
fn walker_fall(ground: &Store, body: Aabb, parts: &[i32], extra_down: i32, extra_side: i32) -> [i32; 3] {
    walker_fall_watched(ground, body, parts, extra_down, extra_side, &mut ())
}

fn walker_fall_watched(
    ground: &Store,
    body: Aabb,
    parts: &[i32],
    extra_down: i32,
    extra_side: i32,
    watch: &mut impl Watch,
) -> [i32; 3] {
    let mut cells = Cells::new(LIMIT);
    let mut bounds = body;
    for i in [0, 2] {
        (bounds.low[i], bounds.high[i]) = (bounds.low[i] - extra_side, bounds.high[i] + extra_side);
    }
    (bounds.low[1], bounds.high[1]) = (bounds.low[1] - extra_down, bounds.high[1] + METRE / 4);
    cells.gather(ground, ChunkPos::new(0, 0, 0), &bounds).expect("a few cells");
    cells.confine(bounds);
    let mut walker = Walker::new(&cells, watch, body);
    for &part in parts {
        if walker.is_borne() {
            break;
        }
        walker.falls(part);
    }
    assert_eq!(cells.outside(), 0, "read past bounds");
    walker.low()
}

/// Two steep faces `h = s (|x - z| - 2 r) - c (x + z)` in voxels, with optional stairs of cubes as a roof at `top`.
fn slot_of(s: f64, c: f64, radius: f64, top: Option<f64>) -> Store {
    let k = if s <= 4.0 {
        1.0
    } else if s <= 2900.0 {
        64.0
    } else {
        128.0
    };
    let mut ground = ground_of([-1; 3], [1; 3], |[x, y, z]| (s * ((x - z).abs() - 4.0 * radius) - c * (x + z) - y) / k);
    if let Some(top) = top {
        for x in -10..10 {
            for z in -10..10 {
                let under = (top - 2.0 * c * f64::from(x.max(z))).ceil() as i32;
                for y in under..under + 3 {
                    if (-16..16).contains(&y) {
                        ground.set_mark([x, y, z], Some(Mark::Whole));
                    }
                }
            }
        }
    }
    ground
}

/// Section 12's slot: radius 5/16 m, optional roof at `top = 4`, returning the store and the height that just fits.
fn slot(s: f64, c: f64, roofed: bool) -> (Store, f64) {
    let top = 4.0;
    (slot_of(s, c, SLOT_RADIUS, roofed.then_some(top)), (top - 4.0 * SLOT_RADIUS * c) / 2.0)
}

struct Alone {
    grounded: u32,
    hung: u32,
    least: i32,
    inverted: u32,
    short: i32,
}

/// Lets a body go at rest for `ticks`, checking no overlap or read past reach and recording footing and drops.
fn alone(ground: &Store, habitus: &MorkHabitus, from: [f32; 3], hz: u32, ticks: u32) -> Option<Alone> {
    let reach = Reach::of(habitus, hz, LIMIT);
    let mut cells = Cells::new(LIMIT);
    let mut state = ActorState { position: position(from), ..ActorState::default() };
    if overlaps(&mut cells, habitus, &state.position, ground) {
        return None;
    }
    let mut out = Alone { grounded: 0, hung: 0, least: i32::MAX, inverted: 0, short: 0 };
    for tick in 0..ticks {
        let mut watch = Tally::default();
        let next = step(&mut cells, &reach, &state, MoveInput::neutral(), ground, &mut watch);
        assert_eq!(cells.outside(), 0, "read past reach at tick {tick}");
        assert!(!overlaps(&mut cells, habitus, &next.position, ground), "overlaps at tick {tick}");
        let sank = -(state.position.to(&next.position)[1] * METRE as f32).round() as i32;
        if tick >= 10 {
            out.least = out.least.min(sank);
        }
        out.grounded += u32::from(next.grounded);
        out.hung += u32::from(!next.grounded && sank <= 0);
        out.inverted += watch.inverted;
        out.short = out.short.max(watch.short);
        state = next;
    }
    Some(out)
}

/// Row 3: a ledge hung from the gully's roof lets bodies that fit pass and holds one 25 mm too tall.
#[test]
fn a_hung_ledge_in_a_gully_passes_only_bodies_that_fit() {
    let met = 1.1875;
    let mut asked = 0;
    for form in FORMS {
        let mut ground = under(|x, z| {
            let [x, z] = unturned([x, z], form);
            2.5 - x - z + 2.0 * (x - z).abs()
        });
        for x in -8..16 {
            for z in -8..16 {
                for y in 4..8 {
                    block(&mut ground, [x, z], y, form);
                }
                if x >= 3 && z >= 3 {
                    block(&mut ground, [x, z], 3, form);
                }
            }
        }
        for (height, passes) in [(1.35, true), (1.37, true), (1.40, false)] {
            let habitus = MorkHabitus { radius: 0.3125, height, ..player() };
            let mut world = World::new(&ground, habitus, 10);
            let fast = 10.0 * 1.125 - habitus.gravity / 10.0;
            let start = ActorState {
                position: position(feet([1.125, 1.125], 0.25, form)),
                velocity: [0.0, -fast, 0.0],
                ..ActorState::default()
            };
            if overlaps(&mut world.cells, &habitus, &start.position, &ground) {
                continue;
            }
            asked += 1;
            let states = world.run(start, MoveInput::neutral(), 1.0);
            let on = |state: &ActorState| {
                let [x, _, z] = metres(state);
                let [x, z] = unturned([f64::from(x), f64::from(z)], form);
                x.midpoint(z)
            };
            let first = on(&states[0]);
            let end = states.last().expect("ticks");
            let case = format!("form {form}, height {height}");
            if passes {
                assert!(on(end) > met + 0.5, "{case}: held at {}, end {end:?}", on(end));
            } else {
                assert!(states.iter().all(|s| on(s) <= met + 1e-3), "{case}: passed to {}", on(end));
                assert!(first > met - 0.02, "{case}: held short of ledge at {first}");
                assert!(end.grounded || metres(end)[1] < metres(&states[0])[1], "{case}: hangs at {end:?}");
            }
        }
    }
    assert!(asked >= 12, "{asked}");
}

/// Row 4: a higher face that leans like the one slid along still narrows the gap under a roof.
#[test]
fn a_higher_face_that_leans_alike_still_stops_a_tall_body() {
    let cases = [
        (0.0, true, 1.444, true),
        (0.0, true, 1.600, true),
        (0.0, true, 1.675, true),
        (0.0, true, 1.695, true),
        (0.0, true, 1.725, false),
        (0.25, false, 1.800, true),
        (0.25, true, 1.444, true),
        (0.25, true, 1.464, true),
        (0.25, true, 1.494, false),
        (0.25, true, 1.675, false),
    ];
    for (more, roofed, height, passes) in cases {
        let mut ground = ground_of([-1, -3, -1], [1, 3, 1], |[x, y, z]| {
            2.0 * x.abs() - 2.0 * z + if x >= 0.0 { 2.0 * more * (z / 4.0).clamp(0.0, 1.0) } else { 0.0 } - y
        });
        if roofed {
            for k in -15..15 {
                for x in -6..6 {
                    for y in 0..6 {
                        ground.set_mark([x, -2 * k + 7 + y, k], Some(Mark::Whole));
                    }
                }
            }
        }
        for hz in [10, 30] {
            let habitus = MorkHabitus { radius: 0.3, height, ..player() };
            let mut world = World::new(&ground, habitus, hz);
            let z = -5.0 + 0.15;
            let mut state = ActorState { position: position([0.0, 1.2 - 2.0 * z + 0.02, z]), ..ActorState::default() };
            assert!(!overlaps(&mut world.cells, &habitus, &state.position, &ground), "clear at start");
            for _ in 0..2 * hz {
                state = world.step(&state, MoveInput::neutral());
                if metres(&state)[2] > 5.0 {
                    break;
                }
            }
            let end_z = metres(&state)[2];
            let case = format!("more {more}, roof {roofed}, height {height}, {hz} Hz");
            if passes {
                assert!(!state.grounded && end_z > 2.5, "{case}: stopped at z {end_z} grounded {}", state.grounded);
            } else {
                assert!(state.grounded && end_z < 2.25, "{case}: passed to z {end_z} grounded {}", state.grounded);
            }
        }
    }
}

/// Row 5: a 1 m fall at once and in eight parts agree within 4 mm on planes and off a slope's end (-2.5 to -3.5),
/// and within `ceil(PART / 8 * sqrt(2))` (12 mm) on a sharp crease `h = 10 + 2|x - 4| - 2z`. On one wall of that
/// crease a `PART`-grain piece moves `PART / 4` (15.6 mm) across and along before dropping, so a body starting at least
/// `PART / 8` (7.8 mm) from the middle clears the far wall on X and lands up to `PART / 8` past it and `PART / 8`
/// further along the crease (`PART / 8 * sqrt(2)` = 11.05 mm, rounded up to 12 mm).
#[test]
fn made_falls_in_parts_agree_within_their_bounds() {
    // Breaks lie on the cell border x = 4 voxels (2 m), as ground_of samples every four voxels.
    let plane = under(|x, _| 14.0 - 2.0 * x);
    let crease = under(|x, z| 10.0 + 2.0 * (x - 4.0).abs() - 2.0 * z);
    let end = under(|x, _| if x <= 4.0 { 14.0 - 2.5 * x } else { 4.0 - 3.5 * (x - 4.0) });
    let crease_bound = (f64::from(PART) / f64::from(METRE) / 8.0 * std::f64::consts::SQRT_2 * 1000.0).ceil() / 1000.0;
    let box_ = BodyBox::new(0.3, 1.8);
    let (mut worst_flat, mut worst_crease) = (0.0_f64, 0.0_f64);
    for (name, ground) in [("plane", &plane), ("crease", &crease), ("end", &end)] {
        let bound = if name == "crease" { crease_bound } else { 0.004 };
        for at in 0..8 {
            let x = match name {
                "plane" => METRE + at * METRE / 9 + 7,
                "crease" => (1.84 * f64::from(METRE)) as i32 + at * (0.045 * f64::from(METRE)) as i32 + 7,
                "end" => (2.04 * f64::from(METRE)) as i32 + at * (0.03 * f64::from(METRE)) as i32 + 7,
                _ => unreachable!(),
            };
            let start = [x, 8 * METRE, METRE / 2 + at * 1013];
            let mut cells = Cells::new(LIMIT);
            let body = box_.at(start);
            let mut bounds = body;
            bounds.low[1] -= 8 * METRE;
            cells.gather(ground, ChunkPos::new(0, 0, 0), &bounds).expect("few");
            let fell = cells.sweep(&body, Axis::Y, -8 * METRE);
            assert!(fell.met.is_some(), "{name} {at}: nothing under start");
            let body = body.moved(Axis::Y, fell.moved);
            let trace_of = || FallTrace {
                break_x: 2 * METRE,
                first: [-2560, -1024, 0],
                second: [-3584, -1024, 0],
                ..FallTrace::default()
            };
            let (mut whole_trace, mut parts_trace) = (trace_of(), trace_of());
            let whole = walker_fall_watched(ground, body, &[METRE], 2 * METRE, METRE, &mut whole_trace);
            let parts = walker_fall_watched(ground, body, &[METRE / 8; 8], 2 * METRE, METRE, &mut parts_trace);
            if name == "crease" {
                for (tag, trace) in [("whole", &whole_trace), ("parts", &parts_trace)] {
                    assert!(trace.walls == [true, true], "crease {at} {tag}: did not meet both sides");
                }
            }
            if name == "end" {
                assert!(body.low[0] < 2 * METRE, "end {at}: start not on first slope");
                for (tag, end_low, trace) in [("whole", whole, &whole_trace), ("parts", parts, &parts_trace)] {
                    assert!(trace.slopes[0], "end {at} {tag}: did not start on first slope");
                    assert!(end_low[0] > 2 * METRE, "end {at} {tag}: did not leave first slope ({end_low:?})");
                    assert!(trace.air == AirDrop::Landed, "end {at} {tag}: did not fall through air onto second slope");
                    assert!(trace.slopes[1], "end {at} {tag}: did not meet second slope");
                }
            }
            let apart = (0..3).map(|i| f64::from(whole[i] - parts[i]).powi(2)).sum::<f64>().sqrt() / f64::from(METRE);
            if name == "crease" {
                worst_crease = worst_crease.max(apart);
            } else {
                worst_flat = worst_flat.max(apart);
            }
            assert!(apart <= bound, "{name} {at}: {apart:.4} m apart > {bound:.4} m ({whole:?} vs {parts:?})");
        }
    }
    println!(
        "made falls in parts: worst plane/end {worst_flat:.4} m, worst crease {worst_crease:.4} m (bound {crease_bound:.3} m)"
    );
}

/// Row 6: 3,200 random 1 m falls on rough ground, at once vs in eight parts, agree within 1 cm at least 2,400 times.
#[test]
fn rough_falls_in_parts_mostly_agree_within_a_centimetre() {
    let mut r = Rng(seed(4004));
    let (mut total, mut within) = (0, 0);
    for _ in 0..400 * scale() {
        let salt = r.next();
        let ground = ground_of([-1, -1, -1], [2, 2, 2], move |[x, y, z]| {
            let mut own = Rng(salt ^ ((x as i64 as u64) << 32 ^ (z as i64 as u64 & 0xffff_ffff)) | 1);
            own.next();
            4.0 + f64::from(own.to(80)) / 8.0 - y
        });
        for _ in 0..8 {
            let box_ = BodyBox::new(0.3, 1.8);
            let mut cells = Cells::new(LIMIT);
            let at = [r.to(6 * METRE) + METRE, 9 * METRE, r.to(6 * METRE) + METRE];
            let body = box_.at(at);
            let mut bounds = body;
            bounds.low[1] -= 9 * METRE;
            cells.gather(&ground, ChunkPos::new(0, 0, 0), &bounds).expect("few");
            let fell = cells.sweep(&body, Axis::Y, -9 * METRE);
            let body = body.moved(Axis::Y, fell.moved);
            let whole = walker_fall(&ground, body, &[METRE], 2 * METRE, METRE);
            let parts = walker_fall(&ground, body, &[METRE / 8; 8], 2 * METRE, METRE);
            let apart = (0..3).map(|i| f64::from(whole[i] - parts[i]).powi(2)).sum::<f64>().sqrt() / f64::from(METRE);
            total += 1;
            within += i32::from(apart <= 0.01);
        }
    }
    println!("rough falls in parts: {within} of {total} within 1 cm");
    assert!(within >= 2_400 * scale(), "only {within} of {total} within 1 cm");
}

/// Row 7: a 3 m fall off a slope's end onto a second slope with a block on it gets past the block and over 2.07 m down.
#[test]
fn a_fall_off_a_slope_onto_a_second_slope_and_block_falls_on() {
    // Break on cell border x = 4 voxels (2 m): first slope (1, 1.5) -> second slope (1.5, 1.5); block at x in [2.5, 3],
    // z in [1, 1.5] m. Every segment of the 3 m fall drops at least 9/13 of its length (the slide along the block's
    // face on the second slope), so the geometric lower bound is 3 * 9/13 = 2.077 m.
    let mut ground = under(|x, z| if x <= 4.0 { 12.0 - x - 1.5 * z } else { 8.0 - 1.5 * (x - 4.0) - 1.5 * z });
    for y in -12..12 {
        ground.set_mark([5, y, 2], Some(Mark::Whole));
    }
    let box_ = BodyBox::new(0.3, 1.8);
    let mut least_drop = f64::INFINITY;
    for at in [0.43_f32, 0.46, 0.49, 0.52] {
        let mut cells = Cells::new(LIMIT);
        let body = box_.at([(2.21 * METRE as f32) as i32, 6 * METRE, (at * METRE as f32) as i32]);
        let mut bounds = body;
        bounds.low[1] -= 6 * METRE;
        cells.gather(&ground, ChunkPos::new(0, 0, 0), &bounds).expect("few");
        let fell = cells.sweep(&body, Axis::Y, -6 * METRE);
        let body = body.moved(Axis::Y, fell.moved);
        assert!(body.low[0] < 2 * METRE && body.high[2] < METRE, "at {at}: bad start {body:?}");
        assert_eq!(fell.met, Some(Face::Facet([-1024, -1024, -1536])), "at {at}: not on first slope");
        let mut trace = FallTrace {
            break_x: 2 * METRE,
            first: [-1024, -1024, -1536],
            second: [-1536, -1024, -1536],
            ..FallTrace::default()
        };
        let end = walker_fall_watched(&ground, body, &[3 * METRE], 4 * METRE, 2 * METRE, &mut trace);
        let dropped = f64::from(body.low[1] - end[1]) / f64::from(METRE);
        least_drop = least_drop.min(dropped);
        assert!(trace.slopes[0], "at {at}: did not start on first slope");
        assert!(end[0] > 2 * METRE, "at {at}: did not leave first slope ({end:?})");
        assert!(trace.air == AirDrop::Landed && trace.slopes[1], "at {at}: did not fall through air onto second slope");
        assert!(trace.met_cube, "at {at}: did not meet block");
        assert!(end[0] > 3 * METRE, "at {at}: did not pass block ({end:?})");
        assert!(dropped > 2.07, "at {at}: dropped only {dropped:.3} m (end {end:?})");
    }
    println!("slope end + block: least drop {least_drop:.3} m");
}

/// Row 9: in an open slot, 54.7 degrees slides without ever standing, and 49 degrees always stands.
#[test]
fn an_open_slot_parts_steep_from_gentle_up_to_near_vertical_sides() {
    let mut least = i32::MAX;
    for s in [80.0, 200.0, 600.0, 900.0, 1000.0] {
        let (steep, tall) = slot(s, 1.0, false);
        let habitus = MorkHabitus { radius: SLOT_RADIUS as f32, height: tall as f32, ..player() };
        let from = [-0.9375_f32, 2.0 * 0.9375, -0.9375];
        let t = alone(&steep, &habitus, from, 30, 40).expect("clear");
        assert_eq!(t.grounded, 0, "54.7 slot s {s}: grounded {} of 40", t.grounded);
        assert!(t.least > 9_000, "54.7 slot s {s}: least drop {} units", t.least);
        least = least.min(t.least);

        let (gentle, tall) = slot(s, 0.8125, false);
        let habitus = MorkHabitus { radius: SLOT_RADIUS as f32, height: tall as f32, ..player() };
        let from = [-0.9375_f32, 2.0 * 0.8125 * 0.9375, -0.9375];
        let t = alone(&gentle, &habitus, from, 30, 40).expect("clear");
        assert_eq!(t.grounded, 40, "49.0 slot s {s}: grounded {} of 40", t.grounded);
    }
    println!("open 54.7 slot: least drop {least} units");
}

/// Row 10: the least piece keeps a body descending under a roof even when scaling leaves no unit down.
#[test]
fn the_least_piece_keeps_a_roofed_steep_slot_falling() {
    let mut least = i32::MAX;
    for s in [900.0, 1000.0] {
        for spare in [66, 1024] {
            let (ground, tall) = slot(s, 1.0, true);
            let height = (tall - f64::from(spare) / f64::from(METRE)) as f32;
            let habitus = MorkHabitus { radius: SLOT_RADIUS as f32, height, ..player() };
            let from = [-0.9375_f32, 2.0 * 0.9375, -0.9375];
            let t = alone(&ground, &habitus, from, 30, 40).expect("clear");
            assert_eq!(t.grounded, 0, "s {s}, spare {spare}: grounded {} of 40", t.grounded);
            assert!(t.least >= 75, "s {s}, spare {spare}: least drop {} units", t.least);
            least = least.min(t.least);
        }
    }
    println!("least piece roofed slot: least drop {least} units");
}

/// Row 11: at the fine grain the feet rise first, so a body under a touching roof still slides down a steep slot.
#[test]
fn the_feet_first_at_fine_grain_keeps_a_roofed_slot_falling() {
    let mut least = i32::MAX;
    for s in [2.0, 80.0, 600.0] {
        for spare in [0, 66] {
            let (ground, tall) = slot(s, 1.0, true);
            let height = (tall - f64::from(spare) / f64::from(METRE)) as f32;
            let habitus = MorkHabitus { radius: SLOT_RADIUS as f32, height, ..player() };
            let from = [-0.9375_f32, 2.0 * 0.9375, -0.9375];
            let t = alone(&ground, &habitus, from, 30, 40).expect("clear");
            assert_eq!(t.grounded, 0, "s {s}, spare {spare}: grounded {} of 40", t.grounded);
            assert_eq!(t.hung, 0, "s {s}, spare {spare}: hung {} of 40", t.hung);
            assert!(t.least >= 75, "s {s}, spare {spare}: least drop {} units", t.least);
            least = least.min(t.least);
        }
    }
    println!("feet first roofed slot: least drop {least} units");
}

/// Row 12: when not even one unit lower fits under a touching roof step, the body stands rather than hanging.
#[test]
fn not_one_unit_lower_bears_under_a_roof_step() {
    for past in [1, 40, 200] {
        let (ground, tall) = slot(2000.0, 1.0, true);
        let habitus = MorkHabitus { radius: SLOT_RADIUS as f32, height: tall as f32, ..player() };
        let at = -0.5 - SLOT_RADIUS + f64::from(past) / f64::from(METRE);
        let from = [at as f32, (-2.0 * at) as f32, at as f32];
        let t = alone(&ground, &habitus, from, 30, 40).expect("clear");
        assert_eq!(t.grounded, 40, "past {past}: grounded {} of 40, hung {}", t.grounded, t.hung);
    }
}

/// Row 13: a fall of 1/64 m or more that got no unit lower goes back to its start and takes the question's own way.
#[test]
fn a_fall_that_got_no_lower_takes_the_questions_own_way() {
    let ground = super::tests::warren(1);
    let reach = Reach::of(&player(), 30, LIMIT);
    let mut cells = Cells::new(LIMIT);
    let state = ActorState {
        position: MorkPosition { chunk: [1, 1, 1], offset: [1.399_463_7, 0.487_222_67, 6.014_631_3] },
        velocity: [2.180_579_7, -0.800_000_1, 4.499_452_6],
        yaw: 4707,
        ..ActorState::default()
    };
    let next = step(
        &mut cells,
        &reach,
        &state,
        MoveInput { forward: 127, yaw: 4707, ..MoveInput::neutral() },
        &ground,
        &mut (),
    );
    let sank = -(state.position.to(&next.position)[1] * METRE as f32).round() as i32;
    println!("question's own way: grounded {}, sank {sank} units", next.grounded);
    assert!(next.grounded, "not grounded: sank {sank}, next {next:?}");
    assert_eq!(sank, 10_520, "sank {sank} units (expected 10520)");
}

/// Row 14: on edges of the strewn rough patch where the question runs out of pieces along a gentle way, the body stands.
#[test]
fn an_exhausted_question_whose_way_is_gentle_still_bears() {
    let ground = ROUGH.store(true);
    let reach = Reach::of(&player(), 30, LIMIT);
    let mut cells = Cells::new(LIMIT);
    for (chunk, offset, velocity, yaw) in [
        ([3, -1, 24], [0.300_000_2, 3.740_001_7, 6.921_587], [0.0, -8.800_001, -3.490_165_5], 41_093),
        ([4, -1, 25], [6.198_906, 7.227_746, 6.231_839], [0.185_473_25, 0.0, 4.996_558_7], 387),
        ([2, -1, 24], [4.532_153, 2.387_679, 4.884_163], [-1.6, -6.400_001, -3.166_404_7], 41_999),
    ] {
        let state = ActorState {
            position: MorkPosition { chunk, offset },
            velocity,
            grounded: velocity[1] == 0.0,
            yaw,
            ..ActorState::default()
        };
        let next =
            step(&mut cells, &reach, &state, MoveInput { forward: 127, yaw, ..MoveInput::neutral() }, &ground, &mut ());
        assert!(next.grounded, "edge {chunk:?}: not grounded ({next:?})");
    }
}

/// On a 1-in-360 plane at a 0-degree limit, an exhausted zero-sink question asks one unit down before calling the body
/// borne, and a tick that falls back on it sinks rather than standing.
#[test]
fn an_exhausted_zero_sink_question_asks_one_unit_down() {
    let ground = ground_of([-1; 3], [2; 3], |[x, y, _]| (-x - 360.0 * y) / (4.0 * 256.0));
    let level = Limit::new(0).expect("0 degrees");
    // 16 m/s^2 at 32 Hz gives a neutral fall from rest of exactly PROBE (16,384 units), so the uncapped fall
    // exhausts at zero sink and the tick falls back onto the question's own way.
    let habitus = MorkHabitus { radius: 0.25, gravity: 16.0, ..player() };
    let start = ActorState { position: position([0.25, 0.0, 0.25]), ..ActorState::default() };
    let mut world = World::limited(&ground, habitus, 32, level);
    assert!(!overlaps(&mut world.cells, &habitus, &start.position, &ground), "clear at start");
    let borne = world.promotes(&start);
    let next = world.step(&start, MoveInput::neutral());
    let sank = -(start.position.to(&next.position)[1] * METRE as f32).round() as i32;
    assert!(!borne, "free unit under the eighth piece must not bear (tick: grounded {}, sank {sank})", next.grounded);
    assert!(!next.grounded && sank >= 1, "tick must sink rather than stand: grounded {}, sank {sank}", next.grounded);
}

/// Row 15: small bodies on diagonal creases under a descending roof never invert a swept box or draw feet past 1,024.
#[test]
fn small_bodies_on_roofed_creases_never_invert_or_overlift_feet() {
    let (mut runs, mut short) = (0, 0);
    // At suite scale run a compact grid covering shallow to near-vertical slots; scaled runs sweep the full set.
    let slopes: &[f64] =
        if scale() > 1 { &[2.0, 3.0, 5.0, 10.0, 20.0, 60.0, 200.0, 1200.0] } else { &[2.0, 10.0, 200.0] };
    let steps = if scale() > 1 { 12 } else { 3 };
    for &s in slopes {
        for c in [1.0, 2.0] {
            if c >= s {
                continue;
            }
            for room in [0.12_f64, 0.17, 0.27] {
                for (spare, roofed) in [(0.02, false), (0.02, true), (0.012, true), (0.005, true)] {
                    let r = (1.0 - 2.0 * room) / 4.0 / c;
                    let ground = slot_of(s, c, r, roofed.then_some(1.0));
                    let height = (room - spare) as f32;
                    let habitus = MorkHabitus { radius: r as f32, height, ..player() };
                    for hz in [10, 30] {
                        for n in 0..steps {
                            let at = -1.1 + f64::from(n * (12 / steps)) * 0.1137;
                            let from = [at as f32, (-2.0 * c * at + 0.004) as f32, at as f32];
                            let Some(t) = alone(&ground, &habitus, from, hz, 15) else { continue };
                            runs += 1;
                            assert_eq!(
                                t.inverted, 0,
                                "inverted box: s {s} c {c} height {height} spare {spare} roof {roofed} {hz} Hz at {at}"
                            );
                            assert!(
                                t.short <= 1_024,
                                "feet up {} > 1024: s {s} c {c} height {height} spare {spare} roof {roofed} {hz} Hz at {at}",
                                t.short
                            );
                            short = short.max(t.short);
                        }
                    }
                }
            }
        }
    }
    println!("small bodies: {runs} runs, feet up at most {short} units");
    assert!(runs >= 300, "{runs}");
}

/// Row 16: the question ends once it has sunk past the limit, keeping a pressed tick on rough ground cheap.
#[test]
fn a_question_that_has_sunk_too_far_ends_promptly() {
    let ground = ROUGH.store(false);
    let pressed = ActorState {
        position: MorkPosition { chunk: [3, -2, 25], offset: [7.359_161_4, 7.004_661_6, 0.729_785_9] },
        velocity: [-4.665_137, 0.0, 1.799_027_9],
        grounded: true,
        yaw: 52_991,
        ..ActorState::default()
    };
    let mut cells = Cells::new(LIMIT);
    let mut watch = Tally::default();
    let input = MoveInput { forward: 127, yaw: pressed.yaw, ..MoveInput::neutral() };
    let _ = step(&mut cells, &Reach::of(&player(), 30, LIMIT), &pressed, input, &ground, &mut watch);
    println!("pressed rough patch: asking {} sweeps", watch.asks);
    assert!(watch.asks <= 32, "asking took {} sweeps (> 32)", watch.asks);
}

/// Rows 17 and 19: in an 89.96-degree slot, the question ends after 8 pieces and the fall ends at the cap.
#[test]
fn an_89_96_degree_slot_bounds_its_question_and_its_fall() {
    let (ground, _) = slot(1000.0, 1.0, false);
    let habitus = MorkHabitus { radius: SLOT_RADIUS as f32, ..player() };
    let reach = Reach::of(&habitus, 30, LIMIT);
    let mut cells = Cells::new(LIMIT);
    let mut state = ActorState { position: position([-0.9375, 2.0 * 0.9375, -0.9375]), ..ActorState::default() };
    let (mut asks, mut falls) = (0, 0);
    for _ in 0..20 {
        let mut watch = Tally::default();
        state = step(&mut cells, &reach, &state, MoveInput::neutral(), &ground, &mut watch);
        asks = asks.max(watch.asks);
        falls = falls.max(watch.falls);
    }
    println!("slot 89.96: most asking {asks}, most falling {falls}");
    assert!(asks <= 120, "asking took {asks} sweeps (> 120)");
    assert!(falls <= 900, "falling took {falls} sweeps (> 900)");
}

/// Row 18: a fall onto a level edge of the strewn patch ends after 8 pieces that get nowhere, even without a cap.
#[test]
fn a_fall_onto_a_level_edge_ends_without_the_cap() {
    let ground = ROUGH.store(true);
    let reach = Reach::of(&player(), 30, LIMIT);
    let mut cells = Cells::new(LIMIT);
    cells.set_cap(u32::MAX);
    let mut state = ActorState {
        position: MorkPosition { chunk: [4, -1, 25], offset: [2.013_729, 6.237_319, 3.199_999_8] },
        velocity: [-1.791_422_1, -3.200_000_3, 0.0],
        yaw: 61_714,
        ..ActorState::default()
    };
    let mut most = 0;
    for _ in 0..12 {
        let mut watch = Tally::default();
        state = step(
            &mut cells,
            &reach,
            &state,
            MoveInput { forward: 127, yaw: 61_714, ..MoveInput::neutral() },
            &ground,
            &mut watch,
        );
        most = most.max(watch.falls);
    }
    println!("strewn edge uncapped: most falling {most} sweeps");
    assert!(most <= 70, "falling took {most} sweeps (> 70)");
}

/// Row 8: bodies left alone under low roofs on the salts from seeds 71 and 73, and in a made low-roof steep slot
/// ending on a flat floor, come to stand and never spend a fall tick neither borne nor lower.
#[test]
fn low_roof_salts_of_seeds_71_and_73_come_to_stand() {
    let settle = |world: &mut World<'_>, habitus: &MorkHabitus, mut prev: ActorState, label: &str| {
        for tick in 0..60 {
            let next = world.step(&prev, MoveInput::neutral());
            let sank = -(prev.position.to(&next.position)[1] * METRE as f32).round() as i32;
            let fall_tick = prev.velocity[1] <= 0.0
                && -(crate::movement::walking(habitus, 1.0 / 30.0, &prev, MoveInput::neutral())[1] / 30.0
                    * METRE as f32) as i32
                    >= PROBE;
            if fall_tick {
                assert!(
                    next.grounded || sank > 0,
                    "{label} tick {tick}: neither borne nor lower ({prev:?} -> {next:?})"
                );
            }
            prev = next;
        }
        assert!(prev.grounded, "{label}: not grounded after 60 ticks ({prev:?})");
    };

    // Reconstruct the exact RNG state right before the two salts from seeds 71 and 73.
    let mut found = 0;
    for (seed_val, target_salt) in [(71_u64, 43_991_598_109_912_u64), (73_u64, 40_754_310_238_348_u64)] {
        let mut r = Rng(seed_val);
        let mut state_before = None;
        for _ in 0..3_000_000 {
            let before = r.0;
            if r.next() == target_salt {
                state_before = Some(before);
                break;
            }
        }
        let before = state_before.expect("target salt in seed stream");
        let mut r = Rng(before);
        let salt = r.next();
        assert_eq!(salt, target_salt);
        let at = |x: f64, z: f64, k: u64| {
            let n = salt ^ (k << 56) ^ ((x as i64 as u64) << 20) ^ (z as i64 as u64);
            (n.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 54) as f64 / 1024.0
        };
        let mut ground = ground_of([-2; 3], [2; 3], |[x, y, z]| {
            let floor = 3.0 * at(x, z, 1) - 1.5;
            (floor - y).max(y - (floor + 4.0 + 4.0 * at(x, z, 2)))
        });
        for _ in 0..120 {
            let [x, y, z] = [r.to(24), r.to(4), r.to(24)];
            ground.set_mark([x - 12, y + 3, z - 12], Some(Mark::Whole));
        }
        for habitus in [player(), super::walk_tests::kind("zombie_1")] {
            let mut world = World::new(&ground, habitus, 30);
            for _ in 0..12 {
                let from = [r.to(100) as f32 / 10.0 - 5.0, 0.8, r.to(100) as f32 / 10.0 - 5.0];
                let mut state = ActorState { position: position(from), ..ActorState::default() };
                if overlaps(&mut world.cells, &habitus, &state.position, &ground) {
                    continue;
                }
                state = *world.run(state, MoveInput::neutral(), 1.0).last().expect("ticks");
                for _ in 0..4 {
                    let yaw = r.to(65_536) as u16;
                    state = *world.run(state, super::walk_tests::ahead(yaw), 0.5).last().expect("ticks");
                }
                settle(&mut world, &habitus, state, &format!("seed {seed_val} salt {salt}"));
                found += 1;
            }
        }
    }
    assert!(found >= 2, "{found}");

    // The random low-roof grounds above do not leave room for a fall longer than one piece to starve on its own; this
    // steep slot under a low roof holds the body between its walls so advance cannot bypass the fall, while each piece
    // ends a hair off the crease. Dropping the rest of a fall alone strands the body above the floor after 60 ticks.
    let (mut made, tall) = slot(2.0, 1.0, true);
    for vx in -10..10 {
        for vz in -10..10 {
            made.set_mark([vx, -1, vz], Some(Mark::Whole));
        }
    }
    let habitus = MorkHabitus { radius: SLOT_RADIUS as f32, height: (tall - 0.05) as f32, ..player() };
    let mut world = World::new(&made, habitus, 30);
    let start = ActorState { position: position([-0.75, 1.5, -0.75]), ..ActorState::default() };
    assert!(!overlaps(&mut world.cells, &habitus, &start.position, &made), "made low-roof start clear");
    settle(&mut world, &habitus, start, "made low-roof slot");
}

/// Result of the independent slow reference for the bearing question over `PROBE` (`1/64 m`).
#[derive(Clone, Copy, Debug)]
pub(super) struct RefBorne {
    pub(super) borne: bool,
    pub(super) touched: bool,
    pub(super) sank: i32,
    pub(super) end: Aabb,
}

fn ref_normal(face: Face, axis: Axis, up: bool) -> Normal {
    if let Face::Facet(grows) = face
        && grows != [0; 3]
    {
        return grows.map(|c| -c);
    }
    let mut out = [0; 3];
    out[axis as usize] = if up { -1 } else { 1 };
    out
}

fn ref_bears(limit: Limit, face: Face) -> bool {
    match face {
        Face::Cube(_) | Face::Cut | Face::Unread => true,
        Face::Facet(grows) => limit.holds(grows),
    }
}

fn ref_little(limit: Limit, sank: i32) -> bool {
    let sq = limit.squared_tangent();
    i64::from(sank) * (65_536 + sq) <= i64::from(PROBE) * sq
}

fn ref_dot(a: [i64; 3], b: [i64; 3]) -> i128 {
    (0..3).map(|i| i128::from(a[i]) * i128::from(b[i])).sum()
}

fn ref_steepest_way(normals: &[Normal]) -> Option<[i64; 3]> {
    if normals.len() <= 3 {
        let mut faces = Faces::default();
        for &n in normals {
            faces.add(n);
        }
        return faces.way();
    }
    let clears_all = |w: [i64; 3]| normals.iter().all(|&n| ref_dot(n.map(i64::from), w) >= 0);
    if clears_all([0, -1, 0]) {
        return Some([0, -1, 0]);
    }
    let mut best: Option<[i64; 3]> = None;
    let mut consider = |w: [i64; 3]| {
        if w[1] >= 0 || !clears_all(w) {
            return;
        }
        let better = match best {
            None => true,
            Some(prev) => {
                let sq = |v: [i64; 3]| {
                    (v[0] as f64)
                        .mul_add(v[0] as f64, (v[1] as f64).mul_add(v[1] as f64, (v[2] as f64) * (v[2] as f64)))
                };
                let s_new = (w[1] as f64 * w[1] as f64) / sq(w);
                let s_old = (prev[1] as f64 * prev[1] as f64) / sq(prev);
                s_new > s_old
            }
        };
        if better {
            best = Some(w);
        }
    };
    for i in 0..normals.len() {
        let mut f1 = Faces::default();
        f1.add(normals[i]);
        if let Some(w) = f1.way() {
            consider(w);
        }
        for j in (i + 1)..normals.len() {
            let mut f2 = Faces::default();
            f2.add(normals[i]);
            f2.add(normals[j]);
            if let Some(w) = f2.way() {
                consider(w);
            }
        }
    }
    best
}

fn ref_slid(way: [i64; 3], len: i32) -> (i32, [i32; 2]) {
    let sq: i128 = way.iter().map(|&c| i128::from(c) * i128::from(c)).sum();
    let down = i128::from(-way[1]);
    let drop = i32::try_from(i128::from(len) * down * down / sq).expect("drop");
    let away = |of: i128| ((of.abs() + sq - 1) / sq) * of.signum();
    let across = [0, 2].map(|i| i32::try_from(away(i128::from(len) * down * i128::from(way[i]))).expect("across"));
    (drop, across)
}

fn ref_lift(normals: &[Normal], across: [i32; 2]) -> i64 {
    normals.iter().filter(|n| n[1] > 0).fold(0_i64, |over, n| {
        let into: i64 =
            [(n[0], across[0]), (n[2], across[1])].map(|(c, by)| (-i64::from(c) * i64::from(by)).max(0)).iter().sum();
        let need = if into == 0 { 0 } else { into / i64::from(n[1]) + 2 };
        over.max(need)
    })
}

/// Independent slow reference for the bearing question: 64 equal parts of `PROBE` (`1/64 m`).
/// Shares nothing with `Walker::fall` or `Walker::piece` except `Cells::sweep` and `Faces::way`: at each part it
/// probes anew what the body touches below, to all four sides, and overhead, takes the steepest allowed way, moves by
/// lift + X + Z + drop (ducking under a roof that the way leaves behind and verifying full height at landing), and
/// sums the sink.
pub(super) fn slow_reference(cells: &Cells, body: Aabb) -> RefBorne {
    const ROUNDING: i32 = 2;
    const TOUCH: i32 = ROUNDING + 1;
    const PARTS: i32 = 64;
    const STEP: i32 = PROBE / PARTS;
    const CRAWL: i32 = METRE / 1024;

    let first = cells.sweep(&body, Axis::Y, -TOUCH);
    let Some(under0) = first.met else {
        return RefBorne { borne: false, touched: false, sank: PROBE, end: body };
    };
    let top = body.low[1];
    let mut cur = body.moved(Axis::Y, first.moved);
    if ref_bears(cells.limit, under0) {
        let sank = top - cur.low[1];
        return RefBorne { borne: ref_little(cells.limit, sank), touched: true, sank, end: cur };
    }
    let tall = body.high[1] - body.low[1];
    let quarter = tall / 4;
    let mut left = PROBE + first.moved;

    for _iter in 0..512 {
        if left <= 0 {
            break;
        }
        let mut normals: Vec<Normal> = Vec::with_capacity(8);
        let mut push_n = |n: Normal| {
            if !normals.contains(&n) {
                normals.push(n);
            }
        };
        let below = cells.sweep(&cur, Axis::Y, -TOUCH);
        if let Some(f) = below.met {
            if below.moved == 0 && ref_bears(cells.limit, f) {
                break;
            }
            push_n(ref_normal(f, Axis::Y, false));
        }
        for (axis, dir) in [(Axis::X, -1), (Axis::X, 1), (Axis::Z, -1), (Axis::Z, 1), (Axis::Y, 1)] {
            let s = cells.sweep(&cur, axis, dir * TOUCH);
            if let Some(f) = s.met {
                push_n(ref_normal(f, axis, dir > 0));
            }
        }

        let mut part = left.min(STEP);
        let mut progressed = false;
        for _retry in 0..6 {
            let Some(way) = ref_steepest_way(&normals).filter(|&w| w[1] < 0) else {
                left = 0;
                progressed = true;
                break;
            };
            if way == [0, -1, 0] {
                let s = cells.sweep(&cur, Axis::Y, -part);
                if s.moved < 0 {
                    cur = cur.moved(Axis::Y, s.moved);
                    left = (left + s.moved).max(0);
                    progressed = true;
                    break;
                }
                if let Some(f) = s.met {
                    let n = ref_normal(f, Axis::Y, false);
                    if !normals.contains(&n) {
                        normals.push(n);
                        continue;
                    }
                }
                break;
            }
            let (mut drop, mut across) = ref_slid(way, part);
            let mut raise = ref_lift(&normals, across);
            if raise > i64::from(quarter) {
                let scale_len = ((i128::from(part) * i128::from(quarter)) / i128::from(raise)).max(1) as i32;
                part = scale_len;
                (drop, across) = ref_slid(way, part);
                raise = ref_lift(&normals, across);
                if raise > i64::from(quarter) {
                    break;
                }
            }
            let raise_i = raise as i32;
            let whole = if raise_i > 0 { cells.sweep(&cur, Axis::Y, raise_i).moved } else { 0 };
            if raise_i > whole + CRAWL {
                let room = (whole + CRAWL).max(1);
                part = ((i128::from(part) * i128::from(room)) / i128::from(raise_i)).max(1) as i32;
                (drop, across) = ref_slid(way, part);
                raise = ref_lift(&normals, across);
                if raise > i64::from(whole + CRAWL) {
                    break;
                }
            }
            let raise_i = raise as i32;
            let head_up = raise_i.min(whole);
            let mut lifted = cur.moved(Axis::Y, head_up);
            lifted.low[1] = cur.low[1] + raise_i;
            if lifted.high[1] <= lifted.low[1] {
                break;
            }

            let mut duck = 0_i32;
            let mut moved;
            let mut stopped;
            let mut hit_normal;
            loop {
                moved = [0; 2];
                stopped = None;
                hit_normal = None;
                let mut b = lifted;
                b.high[1] -= duck;
                let mut retry_duck = false;
                for (i, axis) in [Axis::X, Axis::Z].into_iter().enumerate() {
                    let by = across[i];
                    if by == 0 {
                        continue;
                    }
                    let s = cells.sweep(&b, axis, by);
                    b = b.moved(axis, s.moved);
                    moved[i] = s.moved;
                    let Some(f) = s.met else { continue };
                    let against = ref_normal(f, axis, by > 0);
                    if duck == 0 && raise_i == 0 && against[1] < 0 {
                        let clears = ref_dot(
                            against.map(i64::from),
                            [i64::from(across[0]), -i64::from(drop), i64::from(across[1])],
                        ) >= 0;
                        if clears {
                            let into: i64 = [(against[0], across[0]), (against[2], across[1])]
                                .map(|(c, d)| (-i64::from(c) * i64::from(d)).max(0))
                                .iter()
                                .sum();
                            let need = i32::try_from(into / i64::from(-against[1]) + 2).unwrap_or(i32::MAX);
                            if need > 0 && need <= drop && lifted.high[1] - need > lifted.low[1] {
                                duck = need;
                                retry_duck = true;
                                break;
                            }
                        }
                    }
                    let (mut gone, mut of) = (i128::from(s.moved.abs()), i128::from(by.abs().max(1)));
                    if against[1] > 0 {
                        let [x, y, z] = against.map(i128::from);
                        let level = x * i128::from(moved[0]) + z * i128::from(moved[1]);
                        let down = x * i128::from(across[0]) - y * i128::from(drop) + z * i128::from(across[1]);
                        if level < 0 && down < level {
                            (gone, of) = (-level, -down);
                        }
                    }
                    let share = |w: i32| (i128::from(w) * gone / of) as i32;
                    let mut b2 = lifted;
                    b2.high[1] -= duck;
                    let mx = cells.sweep(&b2, Axis::X, share(across[0])).moved;
                    b2 = b2.moved(Axis::X, mx);
                    let mz = cells.sweep(&b2, Axis::Z, share(across[1])).moved;
                    moved = [mx, mz];
                    stopped = Some((share(drop), gone, of));
                    hit_normal = Some(against);
                    break;
                }
                if !retry_duck {
                    break;
                }
            }

            let due = stopped.map_or(drop, |(sd, _, _)| sd);
            let mut b = lifted.moved(Axis::X, moved[0]).moved(Axis::Z, moved[1]);
            b.high[1] -= duck;
            let mut down = cells.sweep(&b, Axis::Y, -(due + raise_i));
            b = b.moved(Axis::Y, down.moved);

            // An early landing during the drop means the straight diagonal met a new upward face before the end of
            // the horizontal move; pull the piece back to that plane intersection so it does not vault a crease.
            let mut sunk = cur.low[1] - b.low[1];
            if due > 0
                && sunk < due - ROUNDING
                && let Some(f) = down.met
            {
                let hit_n = ref_normal(f, Axis::Y, false);
                if hit_n[1] > 0 && !normals.contains(&hit_n) {
                    let [nx, ny, nz] = hit_n.map(i128::from);
                    let h0 = -(nx * i128::from(moved[0]) - ny * i128::from(sunk) + nz * i128::from(moved[1]));
                    let rate = -(nx * i128::from(moved[0]) - ny * i128::from(due) + nz * i128::from(moved[1]));
                    if rate > 0 && h0 < rate {
                        if h0 <= 0 {
                            normals.push(hit_n);
                            continue;
                        }
                        let mx = (i128::from(moved[0]) * h0 / rate) as i32;
                        let mz = (i128::from(moved[1]) * h0 / rate) as i32;
                        let sd = (i128::from(due) * h0 / rate) as i32;
                        let mut b2 = lifted;
                        b2.high[1] -= duck;
                        let rmx = cells.sweep(&b2, Axis::X, mx).moved;
                        b2 = b2.moved(Axis::X, rmx);
                        let rmz = cells.sweep(&b2, Axis::Z, mz).moved;
                        b2 = b2.moved(Axis::Z, rmz);
                        down = cells.sweep(&b2, Axis::Y, -(sd + raise_i));
                        b = b2.moved(Axis::Y, down.moved);
                        moved = [rmx, rmz];
                        sunk = cur.low[1] - b.low[1];
                    }
                }
            }

            // Check full height at landing when head was lower than feet+tall (ducked or feet-first lift).
            let need_top = b.low[1] + tall;
            if need_top > b.high[1] {
                let gap = need_top - b.high[1];
                let mut head = b;
                head.low[1] = b.high[1] - 1;
                let up = cells.sweep(&head, Axis::Y, gap);
                if up.moved < gap {
                    if let Some(f) = up.met {
                        let n = ref_normal(f, Axis::Y, true);
                        if !normals.contains(&n) {
                            normals.push(n);
                            continue;
                        }
                    }
                    if part > 1 {
                        part /= 2;
                        continue;
                    }
                    break;
                }
            }

            if b.low[1] > cur.low[1] || (b.low == cur.low) {
                let mut added = false;
                if let Some(n) = hit_normal
                    && !normals.contains(&n)
                {
                    normals.push(n);
                    added = true;
                }
                if let Some(f) = down.met {
                    let n = ref_normal(f, Axis::Y, false);
                    if !normals.contains(&n) {
                        normals.push(n);
                        added = true;
                    }
                }
                if added {
                    continue;
                }
                break;
            }

            cur = Aabb { low: b.low, high: [b.high[0], b.low[1] + tall, b.high[2]] };
            let landed_held = down.met.is_some_and(|f| normals.contains(&ref_normal(f, Axis::Y, false)));
            let work_spent = if sunk > 0 && landed_held {
                let dp2 = i128::from(moved[0]) * i128::from(moved[0])
                    + i128::from(sunk) * i128::from(sunk)
                    + i128::from(moved[1]) * i128::from(moved[1]);
                ((dp2 + i128::from(sunk) - 1) / i128::from(sunk)).min(i128::from(part)) as i32
            } else {
                0
            };
            let spent = if drop > 0 {
                if sunk == 0 {
                    0
                } else {
                    let frac =
                        ((i128::from(part) * i128::from(sunk)) / i128::from(drop)).clamp(1, i128::from(part)) as i32;
                    frac.max(work_spent).min(part)
                }
            } else if let Some((_, gone, of)) = stopped {
                ((i128::from(part) * gone) / of.max(1)).clamp(1, i128::from(part)) as i32
            } else {
                part
            };
            if spent == 0 {
                if let Some(n) = hit_normal
                    && !normals.contains(&n)
                {
                    normals.push(n);
                    continue;
                }
                break;
            }
            left = (left - spent).max(0);
            progressed = true;
            break;
        }
        if !progressed {
            break;
        }
    }
    let sank = top - cur.low[1];
    RefBorne { borne: ref_little(cells.limit, sank), touched: true, sank, end: cur }
}

/// Cauchy-Schwarz reachability check for a "not borne" fall over `PROBE`: any path of total pull `<= PROBE` ending
/// at `(aside, sank)` satisfies `aside^2 + sank^2 <= PROBE * sank` (with small slack for per-piece integer rounding).
pub(super) fn end_within_reach(aside: [i32; 2], sank: i32, slack: i32) -> bool {
    if sank <= 0 {
        return false;
    }
    let dp2 = i128::from(aside[0]) * i128::from(aside[0])
        + i128::from(aside[1]) * i128::from(aside[1])
        + i128::from(sank) * i128::from(sank);
    dp2 <= i128::from(PROBE + slack) * i128::from(sank)
}

/// Checks both the slow reference and `Walker::is_borne` against the hand arithmetic on the six places (the trial's
/// five disputed places from `step4c2-counts.txt` part 3, with 3.1 corrected to borne per the box-ridge geometry at
/// `x = 2` cells, plus `warren(1)` for the `level >= 0` case), asserting Cauchy-Schwarz reachability on every
/// "not borne" answer.
#[test]
fn slow_reference_and_walker_match_hand_arithmetic_on_the_six_places() {
    let box_at = |hab: &MorkHabitus, low: [i32; 3]| {
        let bb = BodyBox::new(hab.radius, hab.height).at([0, 0, 0]);
        Aabb {
            low,
            high: [low[0] + bb.high[0] - bb.low[0], low[1] + bb.high[1] - bb.low[1], low[2] + bb.high[2] - bb.low[2]],
        }
    };
    let ask =
        |label: &str, store: &Store, hab: &MorkHabitus, chunk: [i32; 3], low: [i32; 3]| -> (RefBorne, bool, u32) {
            let body = box_at(hab, low);
            let mut cells = Cells::new(LIMIT);
            cells.gather(store, ChunkPos::new(chunk[0], chunk[1], chunk[2]), &Reach::looked(&body)).expect("gather");
            cells.confine(Reach::looked(&body));
            assert!(!cells.overlaps(&body), "{label}: start overlaps at chunk={chunk:?} low={low:?}");
            let res = slow_reference(&cells, body);
            assert_eq!(cells.outside(), 0, "{label}: slow_reference read past reach");
            assert!(!cells.overlaps(&res.end), "{label}: slow_reference ended overlapping");
            if !res.borne && res.touched {
                let aside = [res.end.low[0] - body.low[0], res.end.low[2] - body.low[2]];
                assert!(
                    end_within_reach(aside, res.sank, 64),
                    "{label}: reference not-borne ended past reach at {low:?}: aside={aside:?} sank={}",
                    res.sank
                );
            }
            cells.sweeps.set(0);
            let got = Walker::new(&cells, &mut (), body).is_borne();
            let sw = cells.sweeps();
            assert_eq!(cells.outside(), 0, "{label}: walker read past reach");
            assert_eq!(got, res.borne, "{label}: walker ({got}, {sw} sw) != reference ({res:?})");
            if !got && let Some((aside, sank)) = Walker::new(&cells, &mut (), body).probe_end() {
                assert!(
                    end_within_reach(aside, sank, 64),
                    "{label}: walker not-borne ended past reach at {low:?}: aside={aside:?} sank={sank}",
                );
            }
            (res, got, sw)
        };

    // 3.1 foam(10): n2 ends at x = 2 cells inside the box, leaving ridge [0, 958, -1138] (49.91°) and crease with n1
    // at 36.5° -> BORNE (sink <= 5,786).
    let (r31, _, _) = ask("3.1 foam(10)", &foam(10), &player(), [1, 1, 2], [4_129_000, 7_222_726, 4_205_369]);
    assert!(r31.borne && r31.sank <= 6_000, "3.1 foam(10) expected borne <= 6000, got {r31:?}");

    // 3.2 zombie_1 on 30°/45° 50mm spare: 52.5° facet under 45° roof -> NOT borne (way leaves roof behind).
    {
        let hab = kind("zombie_1");
        let mut c = Cells::new(LIMIT);
        let (y0, off, _, _, _) = calibrate_gully_roof(&mut c, &hab, 30, 45, 50.0);
        let store = probe_gully_store(30, 45, y0, off, -5, 7);
        for low in [[1_010_708, 1_748_647, 1_638_147], [1_232_982, 1_970_955, 1_638_105]] {
            let (r32, _, _) = ask("3.2 roof", &store, &hab, [0, 0, 0], low);
            assert!(!r32.borne && r32.sank > 9_614, "3.2 {low:?} expected not borne, got {r32:?}");
        }
    }

    // 3.3 bench's hunter, 1,565 and 1,538 units off middle of y = x + |z - 2| -> BORNE (8,192 + d/2).
    {
        let hab = narrow_habitus(kind("zombie_1"));
        let store = gully_band(-2, 14);
        for (low, d) in [([5_142_661, 5_930_658, 1_833_443], 1_565), ([5_130_162, 5_918_132, 1_836_546], 1_538)] {
            let (r33, _, _) = ask("3.3 bench hunter", &store, &hab, [0, 0, 0], low);
            let hand = 8_192 + d / 2;
            assert!(r33.borne && (r33.sank - hand).abs() <= 16, "3.3 d={d} expected borne near {hand}, got {r33:?}");
        }
    }

    // 3.4 foam(11), 59.6° and 55.4° -> BORNE (joint 46.4°, ~8,581 units).
    let (r34, _, _) = ask("3.4 foam(11)", &foam(11), &player(), [0, 0, 1], [7_189_410, 2_215_794, 976_769]);
    assert!(r34.borne && (r34.sank - 8_581).abs() <= 64, "3.4 expected borne near 8581, got {r34:?}");

    // 3.5 player on 60°/15° 200mm spare: 4.17° crease -> BORNE (almost level).
    {
        let hab = player();
        let mut c = Cells::new(LIMIT);
        let (y0, off, _, _, _) = calibrate_gully_roof(&mut c, &hab, 60, 15, 200.0);
        let store = probe_gully_store(60, 15, y0, off, -5, 7);
        let (r35, _, _) = ask("3.5 4.17deg", &store, &hab, [-1, -1, 0], [-54_796, 6_957_131, 1_800_664]);
        assert!(r35.borne && r35.sank <= 256, "3.5 expected borne near level, got {r35:?}");
    }

    // 3.6 warren(1), touching both 56.4° and 54.9° sides of a 44.3° gentle gully where X moves away from the second
    // side so Z meets it with `level >= 0` -> BORNE (~7,968 units).
    let (r36, _, _) =
        ask("3.6 warren(1)", &super::tests::warren(1), &player(), [1, 1, 1], [1_152_872, 510_890, 5_992_225]);
    assert!(r36.borne && (r36.sank - 7_968).abs() <= 64, "3.6 warren(1) expected borne near 7968, got {r36:?}");
}
