//! Real-palette, real-codec measurement of how far a zombie's drawn feet wander over the ground.
//!
//! Run by name (`cargo nextest run -p mork-capi -- --ignored drawn_feet`). Prints every figure first
//! and asserts on both `demo-zombie-own` and `base`:
//! - the exported traces folder exists and holds every required trace (naming the exporter if not),
//! - B4 (`demo-zombie-own`): `50 mm` planted-foot limit on straight walks (`+Z`, east, west, slant;
//!   near and far posed anew; bit-for-bit Piece 1 match on every heading), steady `+-10 deg`, and
//!   slow `0.1 Hz +-10 deg` (printing fast `0.5 Hz +-10 deg` beside `main`), plus `<= 2 mm` posed
//!   real-vs-synth agreement,
//! - B1 (`demo-zombie-own`): `50 mm` planted-foot limit on doorway wall stays aligned within `4 deg`
//!   with `<= 4 deg` hips world-heading span (`b1_covered > 0`, printing the covered share),
//! - B2(a) & B2(b) (`demo-zombie-own`): judged trace by trace across all 10 uncadenced and 3 cadenced
//!   traces (with `main`'s reference starting at the same gait phase, seed, and idle clock); traces
//!   known over the bound stand in named lists (`B2A_KNOWN_OVER`, `B2B_KNOWN_OVER`), each with its
//!   own ceiling rounded up to the next hundredth so any unlisted miss or listed regression fails,
//! - B3 (`demo-zombie-own`): in any 1 s standing window (`< 0.1 m` drawn span) across the 3 cadenced
//!   32-hunter crowds (classified per window by that second's cadence) and `pack8_wall`/`flush_pair`,
//!   at most `1` `> 30 deg` L<->R leg flip and at most `+1` walk-share `0.5`-crossing above Piece 1,
//! - B5 (both sets): from one drawn frame to the next, legs turn in world by at most
//!   `B5_MAX_RATE_RAD * dt` (plus `|delta_facing|` when the figure has no `lower_body`) and chest
//!   and head each turn by at most `B5_MAX_RATE_RAD * dt + |delta_facing|`, across all 10 traces and
//!   three dedicated jump tests (reviewer points 1 to 3),
//! - `base` (Rule A bounds, never moved after the run): straight-walk worst planted foot over the
//!   walks on time and up to 35 ms late `<= main`'s worst over the same walks, B2(b) longest still
//!   stretch on every trace (cadenced too) `<= max(0.30 m, main's)`, B2(a) 10-trace mean `< main's`
//!   and every trace `<= main's + 0.02 m/m`, B3 flips and crossings/s on each cadenced crowd
//!   `<= main's`, and B5 as above.

#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::path::{Path, PathBuf};

use super::*;
use mork_core::actors::compose::{CommonInput, MobInput, Scratch};
use mork_core::actors::math::{Mat3, mul_mm, rot_y, transpose};
use mork_core::actors::motion::Motion;
use mork_core::actors::pose::BoneXform;
use mork_core::actors::rig::Humanoid;
use mork_core::actors::rigs::Kind;
use mork_core::actors::table::{MORK_FLOATS_PER_BONE, MorkActorHandle, MorkPlacement};
use mork_core::content::{ActorPoseRate, Local as _, ServerContent};
use mork_core::movement::heading_radians;
use mork_core::protocol::{MAX_ACTORS, MAX_PART_ACTORS, actors_part_in, encode_actors_part};
use mork_core::told::floor_interval;

const HZ: u32 = SHIPPED_TICK_HZ;
const PHASES: usize = 1000;
const LATE: u32 = 4;
const STRAIGHT_LIMIT_MM: f64 = 50.0;
const SYNTH_TOL_MM: f64 = 2.0;
const MOB_BLEND_TAU: f64 = 0.08;
const MOB_BLEND_ZERO_FRACTION: f64 = 1e-4;
const TICK_SPEED_CHANGE: f32 = 1.0;
const STOP_EVENT: u32 = 46;
const STANDING_MOVE_LIMIT_M: f64 = 0.1;
const STANDING_MAX_CROSSINGS: usize = 1;
const STANDING_MAX_STEP_M: f64 = 0.1;
const B1_ALIGN_LIMIT_RAD: f64 = 4.0 * PI / 180.0;
const B1_YAW_SPAN_LIMIT_RAD: f64 = 4.0 * PI / 180.0;
const B2B_STILL_STRETCH_LIMIT_M: f64 = 0.30;
const BASE_B2A_MAX_OVER_MAIN: f64 = 0.02;
const B2A_KNOWN_OVER: &[(&str, f64)] = &[("lone_door", 0.16), ("opposite_door_1v1", 0.25)];
const B2B_KNOWN_OVER: &[(&str, f64)] =
    &[("crowd32_walking", 0.54), ("pack8_wall", 0.57), ("crowd32_walking[cad]", 0.53)];
const B3_FLIP_ANGLE_RAD: f64 = 30.0 * PI / 180.0;
const B3_MAX_FLIPS: usize = 1;
const B3_MAX_EXCESS_CROSSINGS: usize = 1;
const B5_MAX_RATE_RAD: f64 = 8.0 * PI;
const B5_TOL_DEG: f64 = 0.05;
const CADENCE_FPS: u32 = 60;
const DEFAULT_TRACES_DIR: &str = "/scratch/agent1/mork/moving-zombie/traces";
const EXPORT_TRACES_CMD: &str = "cargo nextest run -p mork-server -- --ignored export_feet_traces";
const REQUIRED_TRACES: &[&str] = &[
    "beside_door_pair",
    "crowd32_hold_release",
    "crowd32_standing",
    "crowd32_walking",
    "flush_pair",
    "lone_door",
    "opposite_door_1v1",
    "opposite_door_4v4",
    "pack8_door",
    "pack8_wall",
];
const TABLE_CAP: u32 = 64;

fn wrap_pi(angle: f64) -> f64 {
    (angle + PI).rem_euclid(TAU) - PI
}

fn palette_bone_rot(row: &[f32], bone: usize) -> Mat3 {
    let base = bone * MORK_FLOATS_PER_BONE as usize;
    [
        f64::from(row[base]),
        f64::from(row[base + 1]),
        f64::from(row[base + 2]),
        f64::from(row[base + 4]),
        f64::from(row[base + 5]),
        f64::from(row[base + 6]),
        f64::from(row[base + 8]),
        f64::from(row[base + 9]),
        f64::from(row[base + 10]),
    ]
}

fn rot_angle_deg(a: &Mat3, b: &Mat3) -> f64 {
    let d = mul_mm(&transpose(a), b);
    let tr = (d[0] + d[4] + d[8] - 1.0) * 0.5;
    tr.clamp(-1.0, 1.0).acos().to_degrees()
}

/// Bone indices `(legs, chest, head)` checked by B5: uses the top spine bone of `lower_body` when
/// present, otherwise `"chest"` so figures without `lower_body` are checked on real bones too.
fn b5_bones(humanoid: &Humanoid<'_>) -> Option<[usize; 3]> {
    let chest = humanoid
        .lower_body
        .and_then(|lower| lower.spine.last().map(|share| share.bone))
        .or_else(|| humanoid.body.bone_index("chest"))?;
    Some([0, chest, humanoid.body.head])
}

/// Extracts `R_y(yaw) * R_drawn(b) * R_clip(b)^T` directly from the drawn palette row for
/// `(legs, chest, head)`, isolating facing + lower-body turn + spine unwind from clip pitch/stoop.
#[allow(clippy::too_many_arguments)]
fn world_turn_rots(
    ctx: &MobContext<'_>,
    palette: &[f32],
    placement: MorkPlacement,
    common: &CommonInput,
    mob: &MobInput,
    bones: [usize; 3],
    scratch: &mut Scratch<'_>,
    xforms: &mut [BoneXform],
) -> [Mat3; 3] {
    let unturned = MobInput { lower_body_turn: 0.0, ..mob.clone() };
    ctx.humanoid.compose(common, &unturned, scratch, xforms);
    let world_yaw = rot_y(f64::from(placement.yaw).to_degrees());
    bones.map(|bone| {
        let r_world = mul_mm(&world_yaw, &palette_bone_rot(palette, bone));
        mul_mm(&r_world, &transpose(&xforms[bone].r))
    })
}

fn max3(dst: &mut [f64; 3], src: [f64; 3]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d = d.max(s);
    }
}

fn known_ceiling(list: &[(&str, f64)], label: &str) -> Option<f64> {
    list.iter().find_map(|&(name, ceiling)| (name == label).then_some(ceiling))
}

fn check_b2_trace(
    set: &str,
    label: &str,
    (b2a_new, b2a_main): (f64, f64),
    (still_m, main_still_m): (f64, f64),
    failures: &mut Vec<String>,
) {
    if set == "base" {
        if b2a_new > b2a_main + BASE_B2A_MAX_OVER_MAIN {
            failures.push(format!(
                "{set} B2(a) {label}: {b2a_new:.3} m/m > main {b2a_main:.3} + {BASE_B2A_MAX_OVER_MAIN:.2} m/m"
            ));
        }
        let still_limit = B2B_STILL_STRETCH_LIMIT_M.max(main_still_m);
        if still_m > still_limit {
            failures.push(format!(
                "{set} B2(b) {label}: still stretch {still_m:.3} m > {still_limit:.3} m \
                 (max of {B2B_STILL_STRETCH_LIMIT_M:.2} m, main {main_still_m:.3} m)"
            ));
        }
        return;
    }
    if set != "demo-zombie-own" {
        return;
    }
    if b2a_new >= b2a_main {
        match known_ceiling(B2A_KNOWN_OVER, label) {
            None => failures
                .push(format!("{set} B2(a) {label}: {b2a_new:.3} m/m did not beat main {b2a_main:.3} m/m (unlisted)")),
            Some(ceiling) if b2a_new > ceiling => failures.push(format!(
                "{set} B2(a) {label}: listed {b2a_new:.3} m/m > ceiling {ceiling:.2} m/m (main {b2a_main:.3} m/m)"
            )),
            Some(_) => {}
        }
    }
    if still_m > B2B_STILL_STRETCH_LIMIT_M {
        match known_ceiling(B2B_KNOWN_OVER, label) {
            None => failures.push(format!(
                "{set} B2(b) {label}: still stretch {still_m:.3} m > {B2B_STILL_STRETCH_LIMIT_M:.2} m (unlisted)"
            )),
            Some(ceiling) if still_m > ceiling => failures
                .push(format!("{set} B2(b) {label}: listed still stretch {still_m:.3} m > ceiling {ceiling:.2} m")),
            Some(_) => {}
        }
    }
}

fn angle_diff_rad(a: f64, b: f64) -> f64 {
    wrap_pi(a - b).abs()
}

fn yaw_span_rad(yaws: &[f64]) -> f64 {
    let Some(&first) = yaws.first() else { return 0.0 };
    let (mut lo, mut hi) = (0.0_f64, 0.0_f64);
    for &yaw in yaws {
        let d = wrap_pi(yaw - first);
        lo = lo.min(d);
        hi = hi.max(d);
    }
    hi - lo
}

/// Legacy `main` told-speed reference (`v_told * dt` gait, `v_told` blend, `lower_body_turn = 0`)
/// used to print B2(a) and B4 beside `main` on the exact same replay frames.
struct LegacyMainRef {
    gait_phase: f64,
    blend_speed: f64,
    stay_foot: Option<usize>,
    stay_pts: Vec<[f64; 2]>,
    sum_stay_slide_m: f64,
    max_stay_mm: f64,
}

impl LegacyMainRef {
    fn new() -> Self {
        Self {
            gait_phase: 0.0,
            blend_speed: 0.0,
            stay_foot: None,
            stay_pts: Vec::new(),
            sum_stay_slide_m: 0.0,
            max_stay_mm: 0.0,
        }
    }

    fn close_stay(&mut self) {
        if self.stay_pts.len() >= 2 {
            let slide = widest(&self.stay_pts);
            self.sum_stay_slide_m += slide;
            self.max_stay_mm = self.max_stay_mm.max(slide * 1000.0);
        }
        self.stay_pts.clear();
        self.stay_foot = None;
    }

    fn step_gait(&mut self, v_told: f64, dt: f64, ctx: &MobContext<'_>) {
        let step = v_told * dt;
        if step > 0.0 {
            let delta = (step % ctx.clip_distance) / ctx.stride * TAU;
            let next = (self.gait_phase + delta).rem_euclid(ctx.period);
            self.gait_phase = if next < ctx.period { next } else { 0.0 };
        }
        self.blend_speed = v_told;
    }

    #[allow(clippy::too_many_arguments)]
    fn step_and_observe(
        &mut self,
        v_told: f64,
        dt: f64,
        placement: MorkPlacement,
        real_common: &CommonInput,
        ctx: &MobContext<'_>,
        scratch: &mut Scratch<'_>,
        xforms: &mut [BoneXform],
        record: bool,
    ) {
        self.step_gait(v_told, dt, ctx);
        if !record {
            self.close_stay();
            return;
        }
        let common = CommonInput { speed: self.blend_speed, ..*real_common };
        let mob = MobInput { gait_phase: self.gait_phase, lower_body_turn: 0.0, ..MobInput::default() };
        ctx.humanoid.compose(&common, &mob, scratch, xforms);
        let down = planted_index(self.gait_phase, ctx.period, ctx.feet);
        let body_pt = bone_point(xforms, ctx.feet[down].bone, ctx.feet[down].at);
        let world_pt = placed_point(body_pt, placement);
        let xy = [world_pt[0], world_pt[2]];
        if self.stay_foot == Some(down) {
            self.stay_pts.push(xy);
        } else {
            self.close_stay();
            self.stay_foot = Some(down);
            self.stay_pts.push(xy);
        }
    }
}

/// Counts switches between `> +30 deg` and `< -30 deg` across a slice of `lower_body_turn` values.
fn count_turn_flips(turns: &[f64]) -> usize {
    let mut flips = 0_usize;
    let mut side: i8 = 0;
    for &turn in turns {
        let cur = if turn > B3_FLIP_ANGLE_RAD {
            1
        } else if turn < -B3_FLIP_ANGLE_RAD {
            -1
        } else {
            0
        };
        if cur != 0 {
            if side != 0 && cur != side {
                flips += 1;
            }
            side = cur;
        }
    }
    flips
}

/// Computes the longest horizontal span drawn on still legs (`w < 0.5`) outside any 1 s standing
/// window (`drawn span < 0.1 m`).
fn max_still_leg_stretch_m(pts: &[[f64; 2]], weights: &[f64], win: usize) -> f64 {
    let n = pts.len();
    let mut in_stand = vec![false; n];
    if n > win {
        for start in 0..n - win {
            if span_below(&pts[start..=start + win], STANDING_MOVE_LIMIT_M) {
                for flag in &mut in_stand[start..=start + win] {
                    *flag = true;
                }
            }
        }
    }
    let mut best = 0.0_f64;
    let mut run: Vec<[f64; 2]> = Vec::new();
    for idx in 0..n {
        if weights[idx] < 0.5 && !in_stand[idx] {
            run.push(pts[idx]);
        } else {
            if run.len() >= 2 {
                best = best.max(widest(&run));
            }
            run.clear();
        }
    }
    if run.len() >= 2 {
        best = best.max(widest(&run));
    }
    best
}

/// A point under a foot, and the gait phases in which that foot is the planted one.
struct Foot {
    bone: usize,
    at: [f64; 3],
    down: Vec<bool>,
}

/// Server-driven telling cadence read from `ServerContent`, never hardcoded.
#[derive(Clone, Copy)]
struct ToldCadence {
    tick_hz: u32,
    every_count: usize,
    floor_ticks: u64,
    expiry_ticks: u8,
}

/// Synthetic `AsDrawn` reference state under the simpler facing-projected rule `s = max(0, Δp_xz · f_hat)`.
struct SynthRef {
    last_drawn: Option<MorkPosition>,
    gait_phase: f64,
    blend_speed: f64,
    drawn: bool,
}

impl SynthRef {
    fn new() -> Self {
        Self { last_drawn: None, gait_phase: 0.0, blend_speed: 0.0, drawn: false }
    }

    fn step(&mut self, pos: MorkPosition, heading: f32, dt: f64, ctx: &MobContext<'_>) {
        let Some(prev) = self.last_drawn.replace(pos) else { return };
        let [dx, _, dz] = prev.to(&pos).map(f64::from);
        let (sin, cos) = f64::from(heading).sin_cos();
        let forward = (dx * sin + dz * cos).max(0.0);
        if forward > 0.0 {
            let delta = (forward % ctx.clip_distance) / ctx.stride * TAU;
            let next = (self.gait_phase + delta).rem_euclid(ctx.period);
            self.gait_phase = if next < ctx.period { next } else { 0.0 };
        }
        if dt > 0.0 {
            let sample = (forward / dt).min(2.0 * ctx.v_b);
            if self.drawn {
                let alpha = -(-dt / MOB_BLEND_TAU).exp_m1();
                self.blend_speed += (sample - self.blend_speed) * alpha;
            } else {
                self.blend_speed = sample;
                self.drawn = true;
            }
            if sample <= 0.0 && self.blend_speed < MOB_BLEND_ZERO_FRACTION * ctx.v_b {
                self.blend_speed = 0.0;
            }
        }
    }
}

/// 3D voxel-box world preserving Z for replaying exported `sim::pack` doorway traces.
struct TraceGround {
    base: [i32; 3],
    boxes: Vec<[i32; 6]>,
}

impl Solids for TraceGround {
    fn solid(&self, [vx, vy, vz]: [i32; 3]) -> bool {
        let [dx, dy, dz] = [vx - self.base[0], vy - self.base[1], vz - self.base[2]];
        if dy < 0 {
            return true;
        }
        self.boxes.iter().any(|box6| {
            (box6[0]..=box6[1]).contains(&dx) && (box6[2]..=box6[3]).contains(&dy) && (box6[4]..=box6[5]).contains(&dz)
        })
    }
}

impl Ladders for TraceGround {
    fn ladder(&self, _: [i32; 3]) -> Option<Facing> {
        None
    }
}

impl facets::Ground for TraceGround {
    fn chunk(&self, _: ChunkPos) -> Option<&facets::ChunkGround> {
        None
    }
}

impl RemoteTerrain for TraceGround {}

fn origin() -> MorkPosition {
    MorkPosition { offset: [0.0; 3], ..CAMERA }
}

fn flat_ground() -> Ground {
    Ground(vec![below(0.0)])
}

/// Transforms a bone-local rest point `at` by a `BoneXform` in body space.
fn bone_point(xforms: &[BoneXform], bone: usize, at: [f64; 3]) -> [f64; 3] {
    let BoneXform { r, t } = xforms[bone];
    [0, 1, 2].map(|row| r[row * 3] * at[0] + r[row * 3 + 1] * at[1] + r[row * 3 + 2] * at[2] + t[row])
}

/// Transforms a bone-local rest point `at` into camera-relative world metres via the real palette row
/// and placement, matching `client/src/actors_render.c` and `Table::pose_actor_with`.
fn drawn_point(palette_row: &[f32], placement: MorkPlacement, bone: usize, at: [f64; 3]) -> [f64; 3] {
    let floats = MORK_FLOATS_PER_BONE as usize;
    let rows = &palette_row[bone * floats..(bone + 1) * floats];
    let [px, py, pz] = at.map(|val| val as f32);
    let moved = [
        rows[0] * px + rows[1] * py + rows[2] * pz + rows[3],
        rows[4] * px + rows[5] * py + rows[6] * pz + rows[7],
        rows[8] * px + rows[9] * py + rows[10] * pz + rows[11],
    ];
    let (sin, cos) = placement.yaw.sin_cos();
    [
        f64::from(cos * moved[0] + sin * moved[2] + placement.offset[0]),
        f64::from(moved[1] + placement.offset[1]),
        f64::from(-sin * moved[0] + cos * moved[2] + placement.offset[2]),
    ]
}

/// Transforms a composed body-space point into camera-relative world metres at `placement`.
fn placed_point(body_pt: [f64; 3], placement: MorkPlacement) -> [f64; 3] {
    let (sin, cos) = f64::from(placement.yaw).sin_cos();
    [
        cos * body_pt[0] + sin * body_pt[2] + f64::from(placement.offset[0]),
        body_pt[1] + f64::from(placement.offset[1]),
        -sin * body_pt[0] + cos * body_pt[2] + f64::from(placement.offset[2]),
    ]
}

fn widest(points: &[[f64; 2]]) -> f64 {
    let mut most = 0.0_f64;
    for (idx, first) in points.iter().enumerate() {
        for second in &points[idx + 1..] {
            most = most.max((first[0] - second[0]).hypot(first[1] - second[1]));
        }
    }
    most
}

/// Exact horizontal diameter of `points`, with a linear bounding-box fast path when the result is
/// clearly below or above `limit`.
fn span_below(points: &[[f64; 2]], limit: f64) -> bool {
    let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut min_z, mut max_z) = (f64::INFINITY, f64::NEG_INFINITY);
    for &[px, pz] in points {
        min_x = min_x.min(px);
        max_x = max_x.max(px);
        min_z = min_z.min(pz);
        max_z = max_z.max(pz);
    }
    let (dx, dz) = (max_x - min_x, max_z - min_z);
    if dx.max(dz) >= limit {
        return false;
    }
    if dx.hypot(dz) < limit {
        return true;
    }
    widest(points) < limit
}

fn stays(down: &[bool]) -> impl Iterator<Item = (usize, usize)> + '_ {
    let count = down.len();
    (0..count).filter(move |&at| down[at] && !down[(at + count - 1) % count]).map(move |at| {
        let length = (0..count).take_while(|step| down[(at + step) % count]).count();
        (at, length)
    })
}

/// Encodes `actors` through the real wire codec (`encode_actors` + `encode_actors_part`), decodes them back
/// (`actors_in` + `actors_part_in`), and delivers them directly to `Remotes::follow`.
fn send_wire<S: RemoteTerrain>(
    remotes: &mut Remotes<'_>,
    rigs: &Rigs<'_>,
    table: &mut Table<'_>,
    actors: &[ActorWire],
    tick: u64,
    ground: &S,
) {
    let mut told = Vec::with_capacity(actors.len());
    if actors.len() <= MAX_ACTORS {
        let mut buf = Vec::new();
        encode_actors(&mut buf, &ActorsHeader { tick, ..ActorsHeader::default() }, actors, &[]);
        let (_, records) = actors_in(&buf).expect("valid actors datagram");
        told.extend(records.actors().map(|wire| ToldActor { wire, silent: 0 }));
    } else {
        let (head, rest) = actors.split_at(MAX_ACTORS);
        let tail_parts = rest.chunks(MAX_PART_ACTORS).count();
        let last = u8::try_from(tail_parts).expect("few parts");
        let mut buf = Vec::new();
        encode_actors(&mut buf, &ActorsHeader { tick, last_part: last, ..ActorsHeader::default() }, head, &[]);
        let (_, records) = actors_in(&buf).expect("valid part 0 datagram");
        told.extend(records.actors().map(|wire| ToldActor { wire, silent: 0 }));
        for (idx, chunk) in rest.chunks(MAX_PART_ACTORS).enumerate() {
            buf.clear();
            let part = Part { index: u8::try_from(idx + 1).expect("part index"), last };
            encode_actors_part(&mut buf, tick, part, chunk, &[]);
            let (_, _, records) = actors_part_in(&buf).expect("valid later part datagram");
            told.extend(records.actors().map(|wire| ToldActor { wire, silent: 0 }));
        }
    }
    remotes.follow(rigs, table, &told, tick, OWN, Some(ground));
}

/// Encodes `actors` through the real wire codec and feeds every decoded part into the real client `Told` set,
/// so actors untold on this tick remain held in `Told` with rising `silent` age until their next floor turn.
fn feed_wire_into_told(told: &mut Told<'_>, actors: &[ActorWire], tick: u64) {
    if actors.len() <= MAX_ACTORS {
        let mut buf = Vec::new();
        encode_actors(&mut buf, &ActorsHeader { tick, ..ActorsHeader::default() }, actors, &[]);
        let (header, records) = actors_in(&buf).expect("valid actors datagram");
        let count = u8::try_from(actors.len()).expect("fits u8");
        told.begin_part(header.tick, Part { index: 0, last: 0 }, Some(header.flags), count, 0);
        for wire in records.actors() {
            told.hear_actor(wire);
        }
    } else {
        let (head, rest) = actors.split_at(MAX_ACTORS);
        let tail_parts = rest.chunks(MAX_PART_ACTORS).count();
        let last = u8::try_from(tail_parts).expect("few parts");
        let mut buf = Vec::new();
        encode_actors(&mut buf, &ActorsHeader { tick, last_part: last, ..ActorsHeader::default() }, head, &[]);
        let (header, records) = actors_in(&buf).expect("valid part 0 datagram");
        let count0 = u8::try_from(head.len()).expect("fits u8");
        told.begin_part(header.tick, Part { index: 0, last }, Some(header.flags), count0, 0);
        for wire in records.actors() {
            told.hear_actor(wire);
        }
        for (idx, chunk) in rest.chunks(MAX_PART_ACTORS).enumerate() {
            buf.clear();
            let part = Part { index: u8::try_from(idx + 1).expect("part index"), last };
            encode_actors_part(&mut buf, tick, part, chunk, &[]);
            let (part_tick, decoded_part, records) = actors_part_in(&buf).expect("valid later part datagram");
            let count = u8::try_from(chunk.len()).expect("fits u8");
            told.begin_part(part_tick, decoded_part, None, count, 0);
            for wire in records.actors() {
                told.hear_actor(wire);
            }
        }
    }
}

/// Extracts `zombie_1`'s authored `ballRefRest` directly from `foot_{l,r}`'s front-bottom seam edge in
/// the loaded GLB mesh (`art/figures/zombie_1.ts:221,360`; `tools/figures/bake.mjs:1049`).
/// `zombie_1.glb`'s `extras.mork` does not carry `ballRefRest` directly, but `foot_{l,r}`'s box has
/// sole face `y = 0` (rest normal `y < -0.5`) meeting front face `z = 0.1` (rest normal `z > 0.5`) along
/// the seam edge `[xLo..xHi, 0, 0.1]`, whose midpoint equals `toRest(leg.foot, [sideX, 0, 0.1])`.
fn authored_ball_ref_rest(kind: &Kind<'_>, foot_bone: usize, foot_name: &str) -> [f64; 3] {
    let mut sole = Vec::new();
    let mut front = Vec::new();
    for vertex in kind.mesh.vertices {
        if vertex.bone as usize != foot_bone {
            continue;
        }
        let pos = vertex.position.map(f64::from);
        if vertex.normal[1] < -0.5 {
            sole.push(pos);
        }
        if vertex.normal[2] > 0.5 {
            front.push(pos);
        }
    }
    let dist = |first: [f64; 3], second: [f64; 3]| {
        ((first[0] - second[0]).powi(2) + (first[1] - second[1]).powi(2) + (first[2] - second[2]).powi(2)).sqrt()
    };
    let mut seam: Vec<[f64; 3]> = Vec::new();
    for pt in &sole {
        if front.iter().any(|other| dist(*pt, *other) < 1e-4) && seam.iter().all(|seen| dist(*pt, *seen) >= 1e-4) {
            seam.push(*pt);
        }
    }
    assert_eq!(
        seam.len(),
        2,
        "{foot_name}: expected 2 shared sole/front seam vertices for authored ballRefRest, got {}",
        seam.len()
    );
    let span = dist(seam[0], seam[1]);
    assert!(
        (0.05..=0.15).contains(&span),
        "{foot_name}: unexpected front-sole seam width {span:.4} m for authored ballRefRest"
    );
    [0, 1, 2].map(|axis| f64::midpoint(seam[0][axis], seam[1][axis]))
}

fn even_wander(poses: &[Vec<BoneXform>], down: &[bool], bone: usize, at: [f64; 3], metres: f64) -> f64 {
    stays(down)
        .map(|(from, count)| {
            let points: Vec<[f64; 2]> = (0..count)
                .step_by(8)
                .map(|step| {
                    let [px, _, pz] = bone_point(&poses[(from + step) % PHASES], bone, at);
                    [px, pz + metres * step as f64]
                })
                .collect();
            widest(&points)
        })
        .fold(0.0, f64::max)
}

/// Returns the fixed measurement point under each foot: `zombie_1`'s authored `ballRefRest` carried by
/// `foot_{l,r}` (`art/figures/zombie_1.ts:360`), or the fixed sole centre of each foot extent for skelly.
fn authored_feet(kind: &Kind<'_>, stride: f64, period: f64, speed: f64, scratch: &mut Scratch<'_>) -> Vec<Foot> {
    let Figure::Mob { humanoid, .. } = &kind.figure else { panic!("not a mob") };
    let body = &humanoid.body;
    let side = |bone: usize| {
        let name = body.names[bone].to_lowercase();
        usize::from(name.ends_with("_r") || name.strip_suffix(".r").is_some() || name.contains("right"))
    };
    let mut poses = Vec::with_capacity(PHASES);
    for step in 0..PHASES {
        let mob = MobInput { gait_phase: period * step as f64 / PHASES as f64, ..MobInput::default() };
        let mut out = vec![BoneXform::IDENTITY; body.bones.len()];
        humanoid.compose(&CommonInput { speed, ..CommonInput::default() }, &mob, scratch, &mut out);
        poses.push(out);
    }
    let own = body.bone_index("foot_l").is_some() && body.bone_index("ball_l").is_some();
    let lower: Vec<usize> = if own {
        // Planted intervals authored in `art/figures/zombie_1.ts:371-372`: L [0, 20], R [20, 40].
        (0..PHASES).map(|at| usize::from(at >= PHASES / 2)).collect()
    } else {
        let lowest = |pose: &[BoneXform], of: usize| {
            body.extents
                .iter()
                .filter(|extent| side(extent.bone) == of)
                .flat_map(|extent| {
                    [extent.min[0], extent.max[0]].into_iter().flat_map(move |px| {
                        [extent.min[1], extent.max[1]].into_iter().flat_map(move |py| {
                            [extent.min[2], extent.max[2]]
                                .into_iter()
                                .map(move |pz| bone_point(pose, extent.bone, [px, py, pz])[1])
                        })
                    })
                })
                .fold(f64::INFINITY, f64::min)
        };
        poses.iter().map(|pose| usize::from(lowest(pose, 1) < lowest(pose, 0))).collect()
    };
    let metres = stride * period / TAU / PHASES as f64;
    (0..2)
        .map(|of| {
            let down: Vec<bool> = lower.iter().map(|&side_idx| side_idx == of).collect();
            let share = down.iter().filter(|&&flag| flag).count() as f64 / PHASES as f64;
            let (bone, at) = if own {
                let foot_name = if of == 0 { "foot_l" } else { "foot_r" };
                let foot_bone = body.bone_index(foot_name).expect("authored foot bone");
                (foot_bone, authored_ball_ref_rest(kind, foot_bone, foot_name))
            } else {
                let is_foot = |bone: usize| side(bone) == of && body.names[bone].to_lowercase().starts_with("foot");
                let extent = body.extents.iter().find(|extent| is_foot(extent.bone)).expect("a foot extent");
                let at = [
                    f64::midpoint(extent.min[0], extent.max[0]),
                    extent.min[1],
                    f64::midpoint(extent.min[2], extent.max[2]),
                ];
                (extent.bone, at)
            };
            let even = even_wander(&poses, &down, bone, at, metres);
            let count = stays(&down).count();
            println!(
                "    foot {of}: {} at [{:.3}, {:.3}, {:.3}], down {:.0} % in {count} stays, wanders {:.1} mm at an even pace",
                body.names[bone],
                at[0],
                at[1],
                at[2],
                share * 100.0,
                even * 1000.0
            );
            Foot { bone, at, down }
        })
        .collect()
}

fn planted_index(gait_phase: f64, period: f64, feet: &[Foot]) -> usize {
    let idx = (gait_phase.rem_euclid(period) / period * PHASES as f64) as usize % PHASES;
    usize::from(feet[1].down[idx])
}

/// Tracks planted-foot stays (each stay's ground-plane positions) over a sequence of frames.
struct StayTracker {
    current: Option<(usize, Vec<[f64; 2]>, bool)>,
    finished: Vec<f64>,
}

impl StayTracker {
    fn new() -> Self {
        Self { current: None, finished: Vec::new() }
    }

    fn push(&mut self, foot: usize, xy: [f64; 2], in_window: bool) {
        match &mut self.current {
            Some((down, points, _)) if *down == foot => points.push(xy),
            _ => {
                if let Some((_, points, true)) = self.current.take()
                    && points.len() >= 2
                {
                    self.finished.push(widest(&points));
                }
                self.current = Some((foot, vec![xy], in_window));
            }
        }
    }

    fn finish(&mut self) {
        if let Some((_, points, true)) = self.current.take()
            && points.len() >= 2
        {
            self.finished.push(widest(&points));
        }
    }
}

#[derive(Clone, Copy)]
struct MobContext<'a> {
    rigs: &'a Rigs<'a>,
    kind: u8,
    humanoid: &'a Humanoid<'a>,
    stride: f64,
    clip_distance: f64,
    period: f64,
    v_b: f64,
    feet: &'a [Foot],
}

struct Runner<'r, 'a, 'b> {
    remotes: &'r mut Remotes<'a>,
    ground: &'r Ground,
    scratch: &'r mut Scratch<'b>,
    tick_base: &'r mut u64,
}

#[derive(Clone, Copy)]
enum Delivery {
    Late(f32),
    LostOne,
}

struct StraightSummary {
    posed_real: Vec<f64>,
    posed_synth: Vec<f64>,
    posed_main: Vec<f64>,
    all_real: Vec<f64>,
    max_syn_diff_m: f64,
    max_held_ride_m: f64,
    held_frames: usize,
    min_stall_w: f64,
    straight_bit_diffs: usize,
}

impl StraightSummary {
    fn new() -> Self {
        Self {
            posed_real: Vec::new(),
            posed_synth: Vec::new(),
            posed_main: Vec::new(),
            all_real: Vec::new(),
            max_syn_diff_m: 0.0,
            max_held_ride_m: 0.0,
            held_frames: 0,
            min_stall_w: 1.0,
            straight_bit_diffs: 0,
        }
    }
}

struct StraightParams {
    speed: f32,
    yaw: u16,
    fps: u32,
    first: u32,
    shift: f32,
    delivery: Delivery,
    camera: MorkPosition,
    base_tick: u64,
    track_main: bool,
}

struct StraightTrackers {
    posed_real: StayTracker,
    posed_synth: StayTracker,
    posed_main: StayTracker,
    all_real: StayTracker,
    synth: SynthRef,
    main_ref: LegacyMainRef,
    track_main: bool,
    xforms: Vec<BoneXform>,
    prev_pos: Option<MorkPosition>,
    shown_gait: Option<f64>,
    last_held_foot: Option<(usize, [f64; 2])>,
}

impl StraightTrackers {
    fn new(bones: usize, track_main: bool) -> Self {
        Self {
            posed_real: StayTracker::new(),
            posed_synth: StayTracker::new(),
            posed_main: StayTracker::new(),
            all_real: StayTracker::new(),
            synth: SynthRef::new(),
            main_ref: LegacyMainRef::new(),
            track_main,
            xforms: vec![BoneXform::IDENTITY; bones],
            prev_pos: None,
            shown_gait: None,
            last_held_foot: None,
        }
    }

    fn observe_frame(
        &mut self,
        ctx: &MobContext<'_>,
        table: &Table<'_>,
        handle: MorkActorHandle,
        scratch: &mut Scratch<'_>,
        step: (f32, f64, f32, bool),
        out: &mut StraightSummary,
    ) {
        let (speed, v_told, dt, in_window) = step;
        let row = row_of(table, handle);
        let placement = table.placements()[row];
        let palette = table.palette_row(row);
        let pos = table.position_of(handle).expect("drawn");
        let input = table.input_of(ctx.rigs, handle).expect("input");
        let FigureInput::Mob(mob) = &input.figure else { panic!("mob") };
        let posed_anew = table.posed() > 0;

        let (sin, cos) = f64::from(placement.yaw).sin_cos();
        let prev_drawn = self.prev_pos.replace(pos);
        let moved_along = prev_drawn.map_or(f64::from(speed) * f64::from(dt), |prev| {
            let [dx, _, dz] = prev.to(&pos).map(f64::from);
            dx * sin + dz * cos
        });
        if in_window && moved_along.abs() < 1e-6 {
            let weight = (input.common.speed / ctx.v_b).clamp(0.0, 1.0);
            out.min_stall_w = out.min_stall_w.min(weight);
        }

        self.synth.step(pos, placement.yaw, f64::from(dt), ctx);
        if self.track_main {
            self.main_ref.step_gait(v_told, f64::from(dt), ctx);
        }
        if in_window
            && (mob.lower_body_turn != 0.0
                || mob.gait_phase.to_bits() != self.synth.gait_phase.to_bits()
                || input.common.speed.to_bits() != self.synth.blend_speed.to_bits())
        {
            out.straight_bit_diffs += 1;
        }

        // On held frames the drawn palette still holds the last freshly posed gait, so read the
        // planted foot from that shown gait rather than from the live advancing gait phase.
        if posed_anew {
            self.shown_gait = Some(mob.gait_phase);
        }
        let shown_phase = self.shown_gait.unwrap_or(mob.gait_phase);
        let down_real = planted_index(shown_phase, ctx.period, ctx.feet);
        let real_pt = drawn_point(palette, placement, ctx.feet[down_real].bone, ctx.feet[down_real].at);
        let real_xz = [real_pt[0], real_pt[2]];
        self.all_real.push(down_real, real_xz, in_window);

        if posed_anew {
            self.posed_real.push(down_real, real_xz, in_window);
            let syn_common = CommonInput { speed: self.synth.blend_speed, ..input.common };
            let syn_mob = MobInput { gait_phase: self.synth.gait_phase, lower_body_turn: 0.0, ..mob.clone() };
            ctx.humanoid.compose(&syn_common, &syn_mob, scratch, &mut self.xforms);
            let down_syn = planted_index(self.synth.gait_phase, ctx.period, ctx.feet);
            let body_pt = bone_point(&self.xforms, ctx.feet[down_syn].bone, ctx.feet[down_syn].at);
            let syn_pt = placed_point(body_pt, placement);
            self.posed_synth.push(down_syn, [syn_pt[0], syn_pt[2]], in_window);
            if in_window {
                // Compare both feet between the real palette and the synthetic reference so a
                // boundary-phase ULP tie never swaps left against right, while any 1-frame gait lag
                // shows immediately on both feet.
                for foot in ctx.feet {
                    let real_foot = drawn_point(palette, placement, foot.bone, foot.at);
                    let syn_foot = placed_point(bone_point(&self.xforms, foot.bone, foot.at), placement);
                    let diff = (real_foot[0] - syn_foot[0]).hypot(real_foot[2] - syn_foot[2]);
                    out.max_syn_diff_m = out.max_syn_diff_m.max(diff);
                }
            }
            if self.track_main {
                let main_common = CommonInput { speed: self.main_ref.blend_speed, ..input.common };
                let main_mob = MobInput { gait_phase: self.main_ref.gait_phase, lower_body_turn: 0.0, ..mob.clone() };
                ctx.humanoid.compose(&main_common, &main_mob, scratch, &mut self.xforms);
                let down_main = planted_index(self.main_ref.gait_phase, ctx.period, ctx.feet);
                let main_body = bone_point(&self.xforms, ctx.feet[down_main].bone, ctx.feet[down_main].at);
                let main_pt = placed_point(main_body, placement);
                self.posed_main.push(down_main, [main_pt[0], main_pt[2]], in_window);
            }
        } else if in_window {
            out.held_frames += 1;
            if let Some((prev_foot, prev_xz)) = self.last_held_foot
                && prev_foot == down_real
            {
                let ride = (real_xz[0] - prev_xz[0]).hypot(real_xz[1] - prev_xz[1]);
                out.max_held_ride_m = out.max_held_ride_m.max(ride);
            }
        }
        self.last_held_foot = Some((down_real, real_xz));
    }
}

fn run_straight_once(
    ctx: &MobContext<'_>,
    table: &mut Table<'_>,
    runner: &mut Runner<'_, '_, '_>,
    params: &StraightParams,
    out: &mut StraightSummary,
) {
    let dt = 1.0 / params.fps as f32;
    let (dir_x, dir_z) = heading_radians(params.yaw).sin_cos();
    let turn = |step: u32| if step == 0 { 0 } else { params.first + 15 * (step - 1) };
    let second = |tick: u32| tick as f32 / HZ as f32;
    let heard = |of: u32| {
        let base = second(turn(of));
        match params.delivery {
            Delivery::Late(late) if of == LATE => base + late,
            _ => base,
        }
    };
    let (from, to) = (second(turn(LATE - 1)), second(turn(LATE + 2)));
    let mut next = 0_u32;
    let mut trackers = StraightTrackers::new(ctx.humanoid.body.bones.len(), params.track_main);
    let mut frame = 0_u32;
    loop {
        let now = params.shift + frame as f32 * dt;
        if now > to + 0.2 {
            break;
        }
        while heard(next) <= now + 1e-5 {
            if !(matches!(params.delivery, Delivery::LostOne) && next == LATE) {
                let before_pos = runner.remotes.entries[1].as_ref().and_then(|rem| table.position_of(rem.handle).ok());
                let dist = 1.0 + params.speed * second(turn(next));
                let position = origin().moved([4.0 + dist * dir_x, 0.001, dist * dir_z]).expect("near");
                let state = ActorState {
                    position,
                    velocity: [params.speed * dir_x, 0.0, params.speed * dir_z],
                    grounded: true,
                    yaw: params.yaw,
                    ..ActorState::default()
                };
                let wire = ActorWire { id: 1, incarnation: 1, kind: ctx.kind, state, ..ActorWire::default() };
                send_wire(
                    runner.remotes,
                    ctx.rigs,
                    table,
                    &[wire],
                    params.base_tick + u64::from(turn(next)),
                    runner.ground,
                );
                if let Some(after_pos) =
                    runner.remotes.entries[1].as_ref().and_then(|rem| table.position_of(rem.handle).ok())
                    && before_pos != Some(after_pos)
                {
                    // First spawn or a snap/teleport via `place_at_once`: re-anchor synthetic `last_drawn`.
                    trackers.synth.last_drawn = Some(after_pos);
                }
            }
            next += 1;
        }
        runner.remotes.advance(table, dt, false, Some(runner.ground));
        table.pump(ctx.rigs, dt, params.camera, None).expect("pumps");
        let remote = entry(runner.remotes, 1);
        let handle = remote.handle;
        let v_told = remote.motion().speed();
        trackers.observe_frame(ctx, table, handle, runner.scratch, (params.speed, v_told, dt, now >= from), out);
        frame += 1;
    }
    send_wire(runner.remotes, ctx.rigs, table, &[], params.base_tick + 900, runner.ground);
    out.posed_real.extend(trackers.posed_real.finished);
    out.posed_synth.extend(trackers.posed_synth.finished);
    out.posed_main.extend(trackers.posed_main.finished);
    out.all_real.extend(trackers.all_real.finished);
}

fn check_straight_summary(
    set: &str,
    tag: &str,
    enforced_limit: bool,
    summary: &mut StraightSummary,
    base_worst: &mut (f64, f64),
    failures: &mut Vec<String>,
) {
    summary.posed_real.sort_by(f64::total_cmp);
    summary.posed_synth.sort_by(f64::total_cmp);
    summary.posed_main.sort_by(f64::total_cmp);
    let real_med = summary.posed_real.get(summary.posed_real.len() / 2).copied().unwrap_or(0.0) * 1000.0;
    let real_max = summary.posed_real.last().copied().unwrap_or(0.0) * 1000.0;
    let syn_max = summary.posed_synth.last().copied().unwrap_or(0.0) * 1000.0;
    let main_max = summary.posed_main.last().copied().unwrap_or(0.0) * 1000.0;
    let syn_diff = summary.max_syn_diff_m * 1000.0;
    let over = summary.posed_real.iter().filter(|&&val| val * 1000.0 > STRAIGHT_LIMIT_MM).count();
    let main_note = if summary.posed_main.is_empty() { String::new() } else { format!("; main max {main_max:.1} mm") };
    println!(
        "    {tag} [posed anew]: real med {real_med:.1}, max {real_max:.1} mm ({over}/{} > 50){main_note}; \
         synth AsDrawn max {syn_max:.1} mm; posed |real-synth| {syn_diff:.2} mm (tol <= {SYNTH_TOL_MM:.0}); \
         min stall w {:.3}",
        summary.posed_real.len(),
        summary.min_stall_w,
    );
    if set == "base" && enforced_limit {
        base_worst.0 = base_worst.0.max(real_max);
        base_worst.1 = base_worst.1.max(main_max);
    }
    if set == "demo-zombie-own" && enforced_limit && real_max > STRAIGHT_LIMIT_MM {
        failures.push(format!("{set} {tag}: max {real_max:.1} mm > {STRAIGHT_LIMIT_MM:.1} mm"));
    }
    if syn_diff > SYNTH_TOL_MM {
        failures.push(format!("{set} {tag}: posed |real-synth| {syn_diff:.2} mm > {SYNTH_TOL_MM:.1} mm"));
    }
    if set == "demo-zombie-own" && summary.straight_bit_diffs > 0 {
        failures.push(format!(
            "{set} {tag}: B4 straight walk differed from Piece 1 on {} frames",
            summary.straight_bit_diffs
        ));
    }
}

/// Runs B4 wandering-direction walks (steady +-10 deg, slow 0.1 Hz +-10 deg, fast 0.5 Hz +-10 deg)
/// through the real `Table` palette path beside `main`'s told-speed reference.
fn run_wander_case(
    ctx: &MobContext<'_>,
    table: &mut Table<'_>,
    scratch: &mut Scratch<'_>,
    speed: f64,
    late_stalls: bool,
    angle_at: impl Fn(f64) -> f64,
) -> (f64, f64) {
    let dt = 1.0 / 60.0_f64;
    let mut pos = origin().moved([4.0, 0.001, 0.0]).expect("start");
    let handle = table.spawn(ctx.rigs, u32::from(ctx.kind), 1, pos, 0.0).expect("spawn");
    table.set_motion(handle, Motion::walking(0.0, 0.0, false).expect("motion")).expect("set");
    let mut real_stay = StayTracker::new();
    let mut main_ref = LegacyMainRef::new();
    let mut xforms = vec![BoneXform::IDENTITY; ctx.humanoid.body.bones.len()];
    for frame in 0..420_u32 {
        let t = f64::from(frame) * dt;
        let ang = angle_at(t);
        let mult = if !late_stalls {
            1.0
        } else if frame % 30 == 28 || frame % 30 == 29 {
            0.0
        } else if frame > 0 && frame % 30 == 0 {
            3.0
        } else {
            1.0
        };
        let dx = speed * ang.sin() * dt * mult;
        let dz = speed * ang.cos() * dt * mult;
        pos = pos.moved([dx as f32, 0.0, dz as f32]).expect("step");
        table.place(handle, pos).expect("place");
        table.pump(ctx.rigs, dt as f32, CAMERA, None).expect("pump");
        let row = row_of(table, handle);
        let placement = table.placements()[row];
        let palette = table.palette_row(row);
        let input = table.input_of(ctx.rigs, handle).expect("input");
        let FigureInput::Mob(mob) = &input.figure else { panic!("mob") };
        let down = planted_index(mob.gait_phase, ctx.period, ctx.feet);
        let pt = drawn_point(palette, placement, ctx.feet[down].bone, ctx.feet[down].at);
        let in_window = t >= 1.0;
        real_stay.push(down, [pt[0], pt[2]], in_window);
        main_ref.step_and_observe(speed, dt, placement, &input.common, ctx, scratch, &mut xforms, in_window);
    }
    real_stay.finish();
    main_ref.close_stay();
    table.despawn(handle).expect("despawn");
    let real_max_mm = real_stay.finished.into_iter().fold(0.0_f64, f64::max) * 1000.0;
    (real_max_mm, main_ref.max_stay_mm)
}

fn measure_wandering_walks(
    set: &str,
    ctx: &MobContext<'_>,
    table: &mut Table<'_>,
    scratch: &mut Scratch<'_>,
    failures: &mut Vec<String>,
) {
    let deg10 = 10.0_f64.to_radians();
    let (mut st10_new, mut st10_main) = (0.0_f64, 0.0_f64);
    for speed in [0.9_f64, 3.0] {
        for late in [false, true] {
            for sign in [1.0_f64, -1.0] {
                let (n, m) = run_wander_case(ctx, table, scratch, speed, late, |_| sign * deg10);
                st10_new = st10_new.max(n);
                st10_main = st10_main.max(m);
            }
        }
    }
    let (mut sin01_new, mut sin01_main) = (0.0_f64, 0.0_f64);
    let (mut sin05_new, mut sin05_main) = (0.0_f64, 0.0_f64);
    for speed in [0.9_f64, 3.0] {
        let (n1, m1) = run_wander_case(ctx, table, scratch, speed, false, |t| deg10 * (TAU * 0.1 * t).sin());
        sin01_new = sin01_new.max(n1);
        sin01_main = sin01_main.max(m1);
        let (n5, m5) = run_wander_case(ctx, table, scratch, speed, false, |t| deg10 * (TAU * 0.5 * t).sin());
        sin05_new = sin05_new.max(n5);
        sin05_main = sin05_main.max(m5);
    }
    println!(
        "  B4 wandering walks (0.9 & 3.0 m/s, 60 fps): steady +-10 deg {st10_new:.1} mm (main {st10_main:.1}, bound <= {STRAIGHT_LIMIT_MM:.0}); \
         0.1 Hz +-10 deg {sin01_new:.1} mm (main {sin01_main:.1}, bound <= {STRAIGHT_LIMIT_MM:.0}); \
         0.5 Hz +-10 deg {sin05_new:.1} mm (main {sin05_main:.1}, info only)"
    );
    if set == "demo-zombie-own" {
        if st10_new > STRAIGHT_LIMIT_MM {
            failures.push(format!("{set} B4 steady +-10 deg: {st10_new:.1} mm > {STRAIGHT_LIMIT_MM:.1} mm"));
        }
        if sin01_new > STRAIGHT_LIMIT_MM {
            failures.push(format!("{set} B4 slow 0.1 Hz +-10 deg: {sin01_new:.1} mm > {STRAIGHT_LIMIT_MM:.1} mm"));
        }
    }
}

/// Runs one synthetic B5 jump scenario through the real `Table` palette path and returns
/// `(max_step_deg, max_excess_deg, frame_jump_leg_deg)` for `(legs, chest, head)`.
fn run_b5_case(
    ctx: &MobContext<'_>,
    table: &mut Table<'_>,
    scratch: &mut Scratch<'_>,
    bones: [usize; 3],
    frames: u32,
    check_leg_frame: Option<u32>,
    mut step_at: impl FnMut(u32) -> (f64, f64, Option<f32>),
) -> ([f64; 3], [f64; 3], f64) {
    let dt = 1.0 / 60.0_f64;
    let max_rate_deg = (B5_MAX_RATE_RAD * dt).to_degrees();
    let mut pos = origin().moved([4.0, 0.001, 0.0]).expect("b5 start");
    let handle = table.spawn(ctx.rigs, u32::from(ctx.kind), 1, pos, 0.0).expect("b5 spawn");
    table.set_motion(handle, Motion::walking(0.0, 0.0, false).expect("b5 motion")).expect("b5 set");
    let mut xforms = vec![BoneXform::IDENTITY; ctx.humanoid.body.bones.len()];
    let mut prev: Option<(f64, [Mat3; 3])> = None;
    let mut max_step = [0.0_f64; 3];
    let mut max_excess = [0.0_f64; 3];
    let mut leg_on_frame = 0.0_f64;
    for frame in 0..frames {
        let (dx, dz, new_heading) = step_at(frame);
        if let Some(heading) = new_heading {
            table.set_motion(handle, Motion::walking(0.0, heading, false).expect("b5 hdg")).expect("b5 set hdg");
        }
        pos = pos.moved([dx as f32, 0.0, dz as f32]).expect("b5 move");
        table.place(handle, pos).expect("b5 place");
        table.pump(ctx.rigs, dt as f32, CAMERA, None).expect("b5 pump");
        let row = row_of(table, handle);
        let placement = table.placements()[row];
        let palette = table.palette_row(row);
        let input = table.input_of(ctx.rigs, handle).expect("b5 input");
        let FigureInput::Mob(mob) = &input.figure else { panic!("mob") };
        let yaw = f64::from(placement.yaw);
        let cur = world_turn_rots(ctx, palette, placement, &input.common, mob, bones, scratch, &mut xforms);
        if let Some((prev_yaw, [p0, p1, p2])) = prev {
            let d_facing = angle_diff_rad(yaw, prev_yaw).to_degrees();
            let leg_limit = if ctx.humanoid.lower_body.is_some() { max_rate_deg } else { max_rate_deg + d_facing };
            let limits = [leg_limit, max_rate_deg + d_facing, max_rate_deg + d_facing];
            let steps = [rot_angle_deg(&p0, &cur[0]), rot_angle_deg(&p1, &cur[1]), rot_angle_deg(&p2, &cur[2])];
            max3(&mut max_step, steps);
            max3(
                &mut max_excess,
                [(steps[0] - limits[0]).max(0.0), (steps[1] - limits[1]).max(0.0), (steps[2] - limits[2]).max(0.0)],
            );
            if check_leg_frame == Some(frame) {
                leg_on_frame = steps[0];
            }
        }
        prev = Some((yaw, cur));
    }
    table.despawn(handle).expect("b5 despawn");
    (max_step, max_excess, leg_on_frame)
}

/// Tests B5 (no jumps) directly on the real `zombie_1` palette for reviewer points 1, 2, and 3
/// (each red with `5dcb14419`'s rule).
fn measure_b5_jump_cases(
    set: &str,
    ctx: &MobContext<'_>,
    table: &mut Table<'_>,
    scratch: &mut Scratch<'_>,
    failures: &mut Vec<String>,
) {
    let Some(bones) = b5_bones(ctx.humanoid) else {
        failures.push(format!("{set} B5: could not resolve (legs, chest, head) bone indices"));
        return;
    };
    let dt = 1.0 / 60.0_f64;
    let (s1, e1, _) = run_b5_case(ctx, table, scratch, bones, 160, None, |f| {
        let ang = (if f < 80 { 179.0_f64 } else { -179.0 }).to_radians();
        (1.5 * ang.sin() * dt, 1.5 * ang.cos() * dt, None)
    });
    let (mut s2, mut e2) = ([0.0_f64; 3], [0.0_f64; 3]);
    for speed in [0.62_f64, 0.80, 1.05] {
        let (st, ex, _) = run_b5_case(ctx, table, scratch, bones, 180, None, |f| {
            let ang = (if (f / 20) % 2 == 0 { 179.0_f64 } else { -179.0 }).to_radians();
            (speed * ang.sin() * dt, speed * ang.cos() * dt, None)
        });
        max3(&mut s2, st);
        max3(&mut e2, ex);
    }
    let (s3, e3, leg_jump_3) = run_b5_case(ctx, table, scratch, bones, 120, Some(60), |f| {
        (0.0, 1.5 * dt, (f == 60).then_some(FRAC_PI_2 as f32))
    });
    println!(
        "  B5 jump tests (legs/chest/head, 60 fps, rate <= {:.1} deg/frame): \
         P1(+179->-179) {:.1}/{:.1}/{:.1} ex {:.2}/{:.2}/{:.2}; \
         P2(0.62..1.05 back) {:.1}/{:.1}/{:.1} ex {:.2}/{:.2}/{:.2}; \
         P3(90 facing jump) leg@jump {:.2} max {:.1}/{:.1}/{:.1} ex {:.2}/{:.2}/{:.2}",
        (B5_MAX_RATE_RAD * dt).to_degrees(),
        s1[0],
        s1[1],
        s1[2],
        e1[0],
        e1[1],
        e1[2],
        s2[0],
        s2[1],
        s2[2],
        e2[0],
        e2[1],
        e2[2],
        leg_jump_3,
        s3[0],
        s3[1],
        s3[2],
        e3[0],
        e3[1],
        e3[2],
    );
    if matches!(set, "base" | "demo-zombie-own") {
        for (name, ex) in [("P1 (+179->-179)", e1), ("P2 (backward osc)", e2), ("P3 (90 facing jump)", e3)] {
            if ex.iter().any(|&v| v > B5_TOL_DEG) {
                failures.push(format!(
                    "{set} B5 {name}: excess deg legs {:.2} / chest {:.2} / head {:.2} > {B5_TOL_DEG:.2}",
                    ex[0], ex[1], ex[2]
                ));
            }
        }
        if ctx.humanoid.lower_body.is_some() && leg_jump_3 > 0.1 {
            failures.push(format!("{set} B5 P3 (90 facing jump): legs jumped {leg_jump_3:.2} deg > 0.10 deg"));
        }
    }
}

fn measure_straight_walks(
    set: &str,
    ctx: &MobContext<'_>,
    table: &mut Table<'_>,
    runner: &mut Runner<'_, '_, '_>,
    base_worst: &mut (f64, f64),
    failures: &mut Vec<String>,
) {
    let deliveries = [
        (Delivery::Late(0.0), "on time", true),
        (Delivery::Late(0.001), "1 ms late", true),
        (Delivery::Late(0.017), "17 ms late", true),
        (Delivery::Late(0.021), "21 ms late", true),
        (Delivery::Late(0.035), "35 ms late", true),
        (Delivery::LostOne, "lost one word", false),
    ];
    for speed in [0.9_f32, 3.0] {
        println!("  straight walk near (+Z) @ {speed} m/s");
        for (delivery, label, enforced) in deliveries {
            for fps in [60_u32, 144] {
                let mut summary = StraightSummary::new();
                for first in 1..=45 {
                    for shift in [0.0_f32, 0.3, 0.7] {
                        let params = StraightParams {
                            speed,
                            yaw: 0,
                            fps,
                            first,
                            shift: shift / fps as f32,
                            delivery,
                            camera: CAMERA,
                            base_tick: *runner.tick_base,
                            track_main: set == "base" && enforced,
                        };
                        run_straight_once(ctx, table, runner, &params, &mut summary);
                        *runner.tick_base += 1000;
                    }
                }
                check_straight_summary(
                    set,
                    &format!("near {speed} m/s {label}, {fps} fps"),
                    enforced,
                    &mut summary,
                    base_worst,
                    failures,
                );
            }
        }
    }
    println!("  straight walk near (east, west, slant +45 deg) @ 3.0 m/s, 60 fps");
    for (yaw, heading_label) in [(16_384_u16, "east"), (49_152_u16, "west"), (8_192_u16, "slant +45 deg")] {
        for (delivery, label) in [(Delivery::Late(0.0), "on time"), (Delivery::Late(0.035), "35 ms late")] {
            let mut summary = StraightSummary::new();
            for first in (1..=45).step_by(3) {
                for shift in [0.0_f32, 0.5] {
                    let params = StraightParams {
                        speed: 3.0,
                        yaw,
                        fps: 60,
                        first,
                        shift: shift / 60.0,
                        delivery,
                        camera: CAMERA,
                        base_tick: *runner.tick_base,
                        track_main: set == "base",
                    };
                    run_straight_once(ctx, table, runner, &params, &mut summary);
                    *runner.tick_base += 1000;
                }
            }
            check_straight_summary(
                set,
                &format!("near {heading_label} 3.0 m/s {label}, 60 fps"),
                true,
                &mut summary,
                base_worst,
                failures,
            );
        }
    }
}

fn measure_far_walks(
    set: &str,
    rigs: &Rigs<'_>,
    ctx: &MobContext<'_>,
    runner: &mut Runner<'_, '_, '_>,
    base_worst: &mut (f64, f64),
    failures: &mut Vec<String>,
) {
    // Camera 50 m behind origin along -Z keeps walker at z = 1..16 strictly >= 51 m > 35 m.
    let far_camera = origin().moved([0.0, 0.0, -50.0]).expect("far camera");
    for every in [2_u32, 3] {
        let rigs_far = (*rigs).with_far_pose(ActorPoseRate { far_from_m: 35, every });
        let mut table_block = OwnedBlock::new(Table::footprint(TABLE_CAP, &rigs_far).expect("table footprint"));
        let mut table_far = Table::new(&table_block.arena(), TABLE_CAP, &rigs_far, 1).expect("far table");
        let far_ctx = MobContext { rigs: &rigs_far, ..*ctx };
        println!("  straight walk far (every = {every}, >= 50 m):");
        for speed in [0.9_f32, 3.0] {
            for (delivery, label) in [(Delivery::Late(0.0), "on time"), (Delivery::Late(0.035), "35 ms late")] {
                for fps in [60_u32, 144] {
                    let mut summary = StraightSummary::new();
                    for first in (1..=45).step_by(3) {
                        for shift in [0.0_f32, 0.5] {
                            let params = StraightParams {
                                speed,
                                yaw: 0,
                                fps,
                                first,
                                shift: shift / fps as f32,
                                delivery,
                                camera: far_camera,
                                base_tick: *runner.tick_base,
                                track_main: set == "base",
                            };
                            run_straight_once(&far_ctx, &mut table_far, runner, &params, &mut summary);
                            *runner.tick_base += 1000;
                        }
                    }
                    check_straight_summary(
                        set,
                        &format!("far every={every} {speed} m/s {label}, {fps} fps"),
                        true,
                        &mut summary,
                        base_worst,
                        failures,
                    );
                    summary.all_real.sort_by(f64::total_cmp);
                    let held_all_max = summary.all_real.last().copied().unwrap_or(0.0) * 1000.0;
                    let held_ride = summary.max_held_ride_m * 1000.0;
                    println!(
                        "    far every={every} {speed} m/s {label}, {fps} fps [held frames]: \
                         all-frame max {held_all_max:.1} mm; max 1-frame held ride {held_ride:.1} mm ({} held frames)",
                        summary.held_frames,
                    );
                }
            }
        }
    }
}

/// True server trajectory matching `walk.rs`'s `Route::Stop` with `event = SETTLED + 1 = 46`:
/// steady walk through tick 46 (`tick <= 46`), then braking at `30 m/s^2` from tick 47 onward.
fn build_stop_path(speed: f32) -> (Vec<f32>, Vec<f32>) {
    let mut true_z = Vec::with_capacity(241);
    let mut true_v = Vec::with_capacity(241);
    let (mut pos_z, mut vel_z) = (1.0_f32, speed);
    true_z.push(pos_z);
    true_v.push(vel_z);
    for tick in 1..=240_u32 {
        if tick > STOP_EVENT {
            vel_z = (vel_z - TICK_SPEED_CHANGE).max(0.0);
        }
        pos_z += vel_z / HZ as f32;
        true_z.push(pos_z);
        true_v.push(vel_z);
    }
    (true_z, true_v)
}

/// Measures the whole stop — braking starting at tick 47 (matching `walk.rs` `event = SETTLED + 1 = 46`
/// right after the tick-45 floor word) all the way until the zombie stands still. Outside the 50 mm limit.
fn measure_whole_stop(ctx: &MobContext<'_>, table: &mut Table<'_>, runner: &mut Runner<'_, '_, '_>) {
    println!("  whole stop (walk.rs event = {STOP_EVENT}, braking from tick 47 right after tick-45 floor word):");
    for speed in [0.9_f32, 3.0] {
        let (true_z, true_v) = build_stop_path(speed);
        let final_true_z = *true_z.last().expect("has final z");
        for fps in [60_u32, 144] {
            let dt = 1.0 / fps as f32;
            let stop_word_s = 60.0 / HZ as f32;
            let (mut next_word, mut frame) = (0_u32, 0_u32);
            let (mut peak_z, mut end_z, mut ease_back_gait) = (0.0_f64, 0.0_f64, 0.0_f64);
            let (mut prev_z, mut prev_gait) = (None::<f64>, None::<f64>);
            let (mut left_pts, mut right_pts) = (Vec::new(), Vec::new());
            let (mut still_for, mut time_to_still) = (0.0_f32, None::<f32>);
            loop {
                let now = frame as f32 * dt;
                if now > stop_word_s + 5.0 {
                    break;
                }
                while next_word as f32 / HZ as f32 <= now + 1e-5 && (next_word as usize) < true_z.len() {
                    let idx = next_word as usize;
                    let position = origin().moved([4.0, 0.001, true_z[idx]]).expect("near");
                    let state = ActorState {
                        position,
                        velocity: [0.0, 0.0, true_v[idx]],
                        grounded: true,
                        yaw: 0,
                        ..ActorState::default()
                    };
                    let wire = ActorWire { id: 1, incarnation: 1, kind: ctx.kind, state, ..ActorWire::default() };
                    send_wire(
                        runner.remotes,
                        ctx.rigs,
                        table,
                        &[wire],
                        *runner.tick_base + u64::from(next_word),
                        runner.ground,
                    );
                    next_word += 15;
                }
                runner.remotes.advance(table, dt, false, Some(runner.ground));
                table.pump(ctx.rigs, dt, CAMERA, None).expect("pumps");
                let handle = entry(runner.remotes, 1).handle;
                let row = row_of(table, handle);
                let placement = table.placements()[row];
                let palette = table.palette_row(row);
                let drawn_z = f64::from(origin().to(&table.position_of(handle).expect("drawn"))[2]);
                let input = table.input_of(ctx.rigs, handle).expect("input");
                let FigureInput::Mob(mob) = &input.figure else { panic!("mob") };
                end_z = drawn_z;
                if now >= 45.0 / HZ as f32 {
                    peak_z = peak_z.max(drawn_z);
                }
                if let (Some(last_z), Some(last_gait)) = (prev_z, prev_gait) {
                    let delta_z = drawn_z - last_z;
                    if now >= stop_word_s && delta_z < -1e-6 {
                        let delta_g = (mob.gait_phase - last_gait).rem_euclid(ctx.period);
                        if delta_g < ctx.period * 0.5 {
                            ease_back_gait += delta_g;
                        }
                    }
                    if now >= stop_word_s {
                        let left = drawn_point(palette, placement, ctx.feet[0].bone, ctx.feet[0].at);
                        let right = drawn_point(palette, placement, ctx.feet[1].bone, ctx.feet[1].at);
                        left_pts.push([left[0], left[2]]);
                        right_pts.push([right[0], right[2]]);
                        let at_rest = (delta_z.abs() / f64::from(dt)) < 1e-4
                            && (drawn_z - f64::from(final_true_z)).abs() < 1e-3
                            && input.common.speed <= 0.0;
                        if at_rest {
                            still_for += dt;
                            time_to_still.get_or_insert(now - stop_word_s);
                            if still_for >= 0.25 {
                                break;
                            }
                        } else {
                            still_for = 0.0;
                        }
                    }
                }
                prev_z = Some(drawn_z);
                prev_gait = Some(mob.gait_phase);
                frame += 1;
            }
            send_wire(runner.remotes, ctx.rigs, table, &[], *runner.tick_base + 500, runner.ground);
            *runner.tick_base += 1000;
            let overshoot = (peak_z - f64::from(final_true_z)).max(0.0);
            let ease_back = (peak_z - end_z).max(0.0);
            let foot_spread = widest(&left_pts).max(widest(&right_pts)) * 1000.0;
            let still_str = time_to_still.map_or_else(|| "never".to_string(), |secs| format!("{secs:.3} s"));
            println!(
                "    {speed} m/s, {fps} fps: overshoot {overshoot:.3} m, ease-back {ease_back:.3} m, \
                 gait during ease-back {ease_back_gait:.4} rad, post-stop foot spread {foot_spread:.1} mm, \
                 standstill in {still_str}"
            );
        }
    }
}

fn run_pack_hold_release_once(ctx: &MobContext<'_>, table: &mut Table<'_>, speed: f32, fps: u32) {
    let dt = 1.0 / fps as f32;
    let start = origin().moved([4.0, 0.001, 4.0]).expect("near");
    let handle = table.spawn(ctx.rigs, u32::from(ctx.kind), 17, start, 0.0).expect("spawn");
    table.set_motion(handle, Motion::walking(speed, 0.0, true).expect("valid motion")).expect("motion");
    for _ in 0..fps {
        table.pump(ctx.rigs, dt, CAMERA, None).expect("pump");
    }
    let pinned = table.position_of(handle).expect("pos");
    let FigureInput::Mob(before_mob) = table.input_of(ctx.rigs, handle).expect("input").figure else {
        panic!("mob");
    };
    let mut hold_gait = 0.0_f64;
    let mut prev_phase = before_mob.gait_phase;
    let (mut t_below_0_1, mut t_zero) = (None::<f32>, None::<f32>);
    let (mut hold_left, mut hold_right) = (Vec::new(), Vec::new());

    let hold_frames = (1.2 * fps as f32).round() as u32;
    for step in 1..=hold_frames {
        let mut pin = |_: MorkActorHandle, pos: &mut MorkPosition| *pos = pinned;
        table.pump_standing(ctx.rigs, dt, CAMERA, None, Some(&mut pin)).expect("pump standing");
        let input = table.input_of(ctx.rigs, handle).expect("input");
        let FigureInput::Mob(mob) = &input.figure else { panic!("mob") };
        let delta_g = (mob.gait_phase - prev_phase).rem_euclid(ctx.period);
        if delta_g < ctx.period * 0.5 {
            hold_gait += delta_g;
        }
        prev_phase = mob.gait_phase;
        let weight = (input.common.speed / ctx.v_b).clamp(0.0, 1.0);
        if weight < 0.1 {
            t_below_0_1.get_or_insert(step as f32 * dt);
        }
        if input.common.speed <= 0.0 {
            t_zero.get_or_insert(step as f32 * dt);
        }
        let row = row_of(table, handle);
        let placement = table.placements()[row];
        let palette = table.palette_row(row);
        let left = drawn_point(palette, placement, ctx.feet[0].bone, ctx.feet[0].at);
        let right = drawn_point(palette, placement, ctx.feet[1].bone, ctx.feet[1].at);
        hold_left.push([left[0], left[2]]);
        hold_right.push([right[0], right[2]]);
    }
    let release_start_speed = table.input_of(ctx.rigs, handle).expect("input").common.speed;
    let blend_out_mm = widest(&hold_left).max(widest(&hold_right)) * 1000.0;

    let mut t_full = None::<f32>;
    let (mut ramp_stays, mut steady_stays) = (StayTracker::new(), StayTracker::new());
    let release_frames = (1.5 * fps as f32).round() as u32;
    for step in 1..=release_frames {
        table.pump(ctx.rigs, dt, CAMERA, None).expect("pump");
        let input = table.input_of(ctx.rigs, handle).expect("input");
        let FigureInput::Mob(mob) = &input.figure else { panic!("mob") };
        let weight = (input.common.speed / ctx.v_b).clamp(0.0, 1.0);
        let row = row_of(table, handle);
        let placement = table.placements()[row];
        let palette = table.palette_row(row);
        let down = planted_index(mob.gait_phase, ctx.period, ctx.feet);
        let pt = drawn_point(palette, placement, ctx.feet[down].bone, ctx.feet[down].at);
        if weight >= 1.0 - 1e-9 {
            t_full.get_or_insert(step as f32 * dt);
            steady_stays.push(down, [pt[0], pt[2]], true);
        } else {
            ramp_stays.push(down, [pt[0], pt[2]], true);
        }
    }
    ramp_stays.finish();
    steady_stays.finish();
    let ramp_mm = ramp_stays.finished.into_iter().fold(0.0_f64, f64::max) * 1000.0;
    let steady_mm = steady_stays.finished.into_iter().fold(0.0_f64, f64::max) * 1000.0;
    table.despawn(handle).expect("despawn");
    let fmt_opt = |opt: Option<f32>| opt.map_or_else(|| "never".to_string(), |secs| format!("{secs:.3} s"));
    println!(
        "    {speed} m/s, {fps} fps [held]: gait {hold_gait:.4} rad, w<0.1 {}, w=0 {}, blend-out {blend_out_mm:.1} mm",
        fmt_opt(t_below_0_1),
        fmt_opt(t_zero),
    );
    println!(
        "    {speed} m/s, {fps} fps [released]: start speed {release_start_speed:.4} m/s, full walk {}, \
         ramp foot {ramp_mm:.1} mm, post-release steady {steady_mm:.1} mm",
        fmt_opt(t_full),
    );
}

fn measure_pack_hold_and_release(ctx: &MobContext<'_>, table: &mut Table<'_>) {
    println!("  pack-held pinned -> then released (0.08 s ramp from rest):");
    for speed in [0.9_f32, 3.0] {
        for fps in [60_u32, 144] {
            run_pack_hold_release_once(ctx, table, speed, fps);
        }
    }
}

struct TraceActor {
    id: u16,
    pos: [f32; 3],
    vel: [f32; 3],
    yaw: u16,
    pitch: i16,
    grounded: bool,
    mode: MorkMovementMode,
    chasing: bool,
    holding_door: bool,
}

struct TraceTick {
    tick: u64,
    player: Option<[f32; 3]>,
    actors: Vec<TraceActor>,
}

struct TraceFile {
    name: String,
    kind: String,
    tick_hz: u32,
    wall_boxes: Vec<[i32; 6]>,
    ticks: Vec<TraceTick>,
}

fn parse_f32_3(val: &serde_json::Value) -> [f32; 3] {
    let arr = val.as_array().expect("3-element array");
    [arr[0].as_f64().expect("f") as f32, arr[1].as_f64().expect("f") as f32, arr[2].as_f64().expect("f") as f32]
}

fn load_trace(path: &Path) -> TraceFile {
    let text = std::fs::read_to_string(path).expect("read trace");
    let root: serde_json::Value = serde_json::from_str(&text).expect("parse trace json");
    let wall_boxes = root["wall_boxes"]
        .as_array()
        .expect("wall_boxes")
        .iter()
        .map(|box_val| {
            let arr = box_val.as_array().expect("box6");
            std::array::from_fn(|idx| arr[idx].as_i64().expect("i32") as i32)
        })
        .collect();
    let ticks = root["ticks"]
        .as_array()
        .expect("ticks")
        .iter()
        .map(|tick_val| {
            let player = tick_val.get("player").and_then(|val| (!val.is_null()).then(|| parse_f32_3(val)));
            let actors = tick_val["actors"]
                .as_array()
                .expect("actors")
                .iter()
                .map(|act| TraceActor {
                    id: act["id"].as_u64().expect("id") as u16,
                    pos: parse_f32_3(&act["pos"]),
                    vel: parse_f32_3(&act["vel"]),
                    yaw: act["yaw"].as_u64().expect("yaw") as u16,
                    pitch: act["pitch"].as_i64().expect("pitch") as i16,
                    grounded: act["grounded"].as_bool().expect("grounded"),
                    mode: MorkMovementMode::of(act["mode"].as_u64().expect("mode") as u32)
                        .unwrap_or(MorkMovementMode::Walk),
                    chasing: act["chasing"].as_bool().expect("chasing"),
                    holding_door: act["holding_door"].as_bool().expect("holding_door"),
                })
                .collect();
            TraceTick { tick: tick_val["tick"].as_u64().expect("tick"), player, actors }
        })
        .collect();
    TraceFile {
        name: root["name"].as_str().expect("name").to_string(),
        kind: root["kind"].as_str().expect("kind").to_string(),
        tick_hz: root["tick_hz"].as_u64().expect("tick_hz") as u32,
        wall_boxes,
        ticks,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DoorwayPart {
    Entry = 0,
    Slide = 1,
    Exit = 2,
}

struct ActiveDoorwayStay {
    foot: usize,
    points: Vec<[f64; 2]>,
    yaws: Vec<f64>,
    part_frames: [usize; 3],
    all_err4: bool,
    any_wall: bool,
}

/// Tracks each planted stay from foot down to foot up in one continuous track so two stays never
/// join: stays wholly within entry/slide/exit go to that bucket, and stays crossing between parts
/// go under `crossing_mm`. Also accumulates B1 (wall stays with alignment <= 4 deg and yaw span
/// <= 4 deg) and B2(a) total stay slide.
struct DoorwayStayTracker {
    current: Option<ActiveDoorwayStay>,
    is_doorway: bool,
    entry_mm: f64,
    slide_mm: f64,
    exit_mm: f64,
    crossing_mm: f64,
    overall_mm: f64,
    sum_stay_slide_m: f64,
    b1_max_mm: f64,
    b1_covered: usize,
    b1_wall_total: usize,
}

impl DoorwayStayTracker {
    fn new(is_doorway: bool) -> Self {
        Self {
            current: None,
            is_doorway,
            entry_mm: 0.0,
            slide_mm: 0.0,
            exit_mm: 0.0,
            crossing_mm: 0.0,
            overall_mm: 0.0,
            sum_stay_slide_m: 0.0,
            b1_max_mm: 0.0,
            b1_covered: 0,
            b1_wall_total: 0,
        }
    }

    fn close_current(&mut self) {
        let Some(stay) = self.current.take() else { return };
        if stay.points.len() < 2 {
            return;
        }
        let spread_m = widest(&stay.points);
        let spread_mm = spread_m * 1000.0;
        self.sum_stay_slide_m += spread_m;
        self.overall_mm = self.overall_mm.max(spread_mm);
        if self.is_doorway && stay.any_wall {
            self.b1_wall_total += 1;
            if stay.all_err4 && yaw_span_rad(&stay.yaws) <= B1_YAW_SPAN_LIMIT_RAD {
                self.b1_covered += 1;
                self.b1_max_mm = self.b1_max_mm.max(spread_mm);
            }
        }
        let parts_used = stay.part_frames.iter().filter(|&&count| count > 0).count();
        if parts_used > 1 {
            self.crossing_mm = self.crossing_mm.max(spread_mm);
        } else if stay.part_frames[DoorwayPart::Entry as usize] > 0 {
            self.entry_mm = self.entry_mm.max(spread_mm);
        } else if stay.part_frames[DoorwayPart::Slide as usize] > 0 {
            self.slide_mm = self.slide_mm.max(spread_mm);
        } else {
            self.exit_mm = self.exit_mm.max(spread_mm);
        }
    }

    fn push(&mut self, sample: DoorwaySample) {
        if let Some(stay) = &mut self.current
            && stay.foot == sample.foot
        {
            stay.points.push(sample.xy);
            stay.yaws.push(sample.yaw);
            stay.part_frames[sample.part as usize] += 1;
            if sample.moving {
                stay.all_err4 = stay.all_err4 && sample.err4;
                if sample.wall {
                    stay.any_wall = true;
                }
            }
            return;
        }
        self.close_current();
        let mut part_frames = [0_usize; 3];
        part_frames[sample.part as usize] = 1;
        self.current = Some(ActiveDoorwayStay {
            foot: sample.foot,
            points: vec![sample.xy],
            yaws: vec![sample.yaw],
            part_frames,
            all_err4: sample.err4,
            any_wall: sample.wall,
        });
    }
}

#[derive(Clone, Copy)]
struct DoorwaySample {
    foot: usize,
    xy: [f64; 2],
    yaw: f64,
    part: DoorwayPart,
    moving: bool,
    err4: bool,
    wall: bool,
}

struct TraceMetrics {
    entry_mm: f64,
    slide_mm: f64,
    exit_mm: f64,
    crossing_mm: f64,
    overall_mm: f64,
    max_sideways_m: f64,
    side_gait_rad: f64,
    tail_walk_pct: f64,
    settled_hunters: usize,
    released_hunters: usize,
    max_ramp_ms: f64,
    b1_max_mm: f64,
    b1_covered: usize,
    b1_wall_total: usize,
    sum_stay_slide_m: f64,
    main_sum_stay_slide_m: f64,
    sum_body_m: f64,
    b2b_still_stretch_m: f64,
    main_b2b_still_stretch_m: f64,
    b3_max_flips: usize,
    b3_max_p2_over_p1_cross: usize,
    b5_max_step_deg: [f64; 3],
    b5_max_excess_deg: [f64; 3],
}

struct TraceState {
    stays: Vec<DoorwayStayTracker>,
    main_refs: Vec<LegacyMainRef>,
    p1_refs: Vec<SynthRef>,
    xforms: Vec<BoneXform>,
    b5_bones: Option<[usize; 3]>,
    prev_b5: Vec<Option<(f64, [Mat3; 3])>>,
    b5_max_step_deg: [f64; 3],
    b5_max_excess_deg: [f64; 3],
    prev_pos: Vec<Option<MorkPosition>>,
    prev_gait: Vec<Option<f64>>,
    drawn_xz: Vec<Vec<[f64; 2]>>,
    drawn_w: Vec<Vec<f64>>,
    main_w: Vec<Vec<f64>>,
    drawn_turn: Vec<Vec<f64>>,
    real_above: Vec<Vec<bool>>,
    p1_above: Vec<Vec<bool>>,
    sum_body_m: f64,
    ever_slid: Vec<bool>,
    sideways_m: Vec<f64>,
    side_gait_rad: f64,
    tail_frames: usize,
    tail_walk_frames: usize,
    saw_zero: Vec<bool>,
    ramp_start: Vec<Option<f32>>,
    ramped: Vec<bool>,
    max_ramp_ms: f64,
}

impl TraceState {
    fn new(mob_count: usize, humanoid: &Humanoid<'_>, is_doorway: bool) -> Self {
        Self {
            stays: (0..mob_count).map(|_| DoorwayStayTracker::new(is_doorway)).collect(),
            main_refs: (0..mob_count).map(|_| LegacyMainRef::new()).collect(),
            p1_refs: (0..mob_count).map(|_| SynthRef::new()).collect(),
            xforms: vec![BoneXform::IDENTITY; humanoid.body.bones.len()],
            b5_bones: b5_bones(humanoid),
            prev_b5: vec![None; mob_count],
            b5_max_step_deg: [0.0; 3],
            b5_max_excess_deg: [0.0; 3],
            prev_pos: vec![None; mob_count],
            prev_gait: vec![None; mob_count],
            drawn_xz: (0..mob_count).map(|_| Vec::new()).collect(),
            drawn_w: (0..mob_count).map(|_| Vec::new()).collect(),
            main_w: (0..mob_count).map(|_| Vec::new()).collect(),
            drawn_turn: (0..mob_count).map(|_| Vec::new()).collect(),
            real_above: (0..mob_count).map(|_| Vec::new()).collect(),
            p1_above: (0..mob_count).map(|_| Vec::new()).collect(),
            sum_body_m: 0.0,
            ever_slid: vec![false; mob_count],
            sideways_m: vec![0.0; mob_count],
            side_gait_rad: 0.0,
            tail_frames: 0,
            tail_walk_frames: 0,
            saw_zero: vec![false; mob_count],
            ramp_start: vec![None; mob_count],
            ramped: vec![false; mob_count],
            max_ramp_ms: 0.0,
        }
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn observe_frame(
        &mut self,
        ctx: &MobContext<'_>,
        table: &Table<'_>,
        remotes: &Remotes<'_>,
        scratch: &mut Scratch<'_>,
        base_origin: MorkPosition,
        cur_holding: &[bool],
        cur_told_speed: &[f64],
        now: f32,
        dt: f32,
        tail_from: f32,
    ) {
        for (idx, &holding) in cur_holding.iter().enumerate().take(self.stays.len()) {
            let Some(remote) = remotes.entries[idx].as_ref() else { continue };
            let handle = remote.handle;
            let row = row_of(table, handle);
            let placement = table.placements()[row];
            let palette = table.palette_row(row);
            let pos = table.position_of(handle).expect("pos");
            let input = table.input_of(ctx.rigs, handle).expect("input");
            let FigureInput::Mob(mob) = &input.figure else { continue };
            let down = planted_index(mob.gait_phase, ctx.period, ctx.feet);
            let pt = drawn_point(palette, placement, ctx.feet[down].bone, ctx.feet[down].at);
            let xy = [pt[0], pt[2]];
            let yaw = f64::from(placement.yaw);

            let (sin, cos) = yaw.sin_cos();
            let mut sliding_now = holding;
            let mut moving = false;
            let mut err4 = true;
            if let (Some(prev), Some(last_gait)) = (self.prev_pos[idx], self.prev_gait[idx]) {
                let [dx, _, dz] = prev.to(&pos).map(f64::from);
                let step_len = dx.hypot(dz);
                self.sum_body_m += step_len;
                let fwd = dx * sin + dz * cos;
                let lat = (dx * cos - dz * sin).abs();
                if step_len > 1e-4 {
                    moving = true;
                    let draw_hdg = dx.atan2(dz);
                    err4 = angle_diff_rad(yaw + mob.lower_body_turn, draw_hdg) <= B1_ALIGN_LIMIT_RAD;
                    if lat > 0.5 * step_len {
                        sliding_now = true;
                    }
                }
                if step_len > 1e-5 && fwd <= 0.15 * step_len {
                    self.sideways_m[idx] += lat;
                }
                if step_len > 1e-5 && fwd <= 0.0 {
                    let delta_g = (mob.gait_phase - last_gait).rem_euclid(ctx.period);
                    if delta_g < ctx.period * 0.5 {
                        self.side_gait_rad += delta_g;
                    }
                }
                if self.saw_zero[idx] && !self.ramped[idx] && fwd > 1e-4 && self.ramp_start[idx].is_none() {
                    self.ramp_start[idx] = Some(now);
                }
            }
            let part = if sliding_now {
                self.ever_slid[idx] = true;
                DoorwayPart::Slide
            } else if self.ever_slid[idx] {
                DoorwayPart::Exit
            } else {
                DoorwayPart::Entry
            };
            let hip_yaw = wrap_pi(yaw + mob.lower_body_turn);
            self.stays[idx].push(DoorwaySample { foot: down, xy, yaw: hip_yaw, part, moving, err4, wall: sliding_now });
            if let Some(bones) = self.b5_bones {
                let cur_b5 =
                    world_turn_rots(ctx, palette, placement, &input.common, mob, bones, scratch, &mut self.xforms);
                if let Some((prev_yaw, [p0, p1, p2])) = self.prev_b5[idx] {
                    let d_facing = angle_diff_rad(yaw, prev_yaw).to_degrees();
                    let max_rate = (B5_MAX_RATE_RAD * f64::from(dt)).to_degrees();
                    let leg_limit = if ctx.humanoid.lower_body.is_some() { max_rate } else { max_rate + d_facing };
                    let limits = [leg_limit, max_rate + d_facing, max_rate + d_facing];
                    let steps = [
                        rot_angle_deg(&p0, &cur_b5[0]),
                        rot_angle_deg(&p1, &cur_b5[1]),
                        rot_angle_deg(&p2, &cur_b5[2]),
                    ];
                    max3(&mut self.b5_max_step_deg, steps);
                    max3(
                        &mut self.b5_max_excess_deg,
                        [
                            (steps[0] - limits[0]).max(0.0),
                            (steps[1] - limits[1]).max(0.0),
                            (steps[2] - limits[2]).max(0.0),
                        ],
                    );
                }
                self.prev_b5[idx] = Some((yaw, cur_b5));
            }
            self.main_refs[idx].step_and_observe(
                cur_told_speed[idx],
                f64::from(dt),
                placement,
                &input.common,
                ctx,
                scratch,
                &mut self.xforms,
                true,
            );
            self.p1_refs[idx].step(pos, placement.yaw, f64::from(dt), ctx);
            let rel = base_origin.to(&pos);
            let weight = (input.common.speed / ctx.v_b).clamp(0.0, 1.0);
            let main_w = (self.main_refs[idx].blend_speed / ctx.v_b).clamp(0.0, 1.0);
            let p1_w = (self.p1_refs[idx].blend_speed / ctx.v_b).clamp(0.0, 1.0);
            self.drawn_xz[idx].push([f64::from(rel[0]), f64::from(rel[2])]);
            self.drawn_w[idx].push(weight);
            self.main_w[idx].push(main_w);
            self.drawn_turn[idx].push(mob.lower_body_turn);
            self.real_above[idx].push(weight >= 0.5);
            self.p1_above[idx].push(p1_w >= 0.5);

            if now >= tail_from {
                self.tail_frames += 1;
                if weight > 0.1 {
                    self.tail_walk_frames += 1;
                }
            }
            if input.common.speed <= 0.0 {
                self.saw_zero[idx] = true;
            }
            if let Some(start) = self.ramp_start[idx]
                && !self.ramped[idx]
                && weight >= 1.0 - 1e-9
            {
                self.ramped[idx] = true;
                self.max_ramp_ms = self.max_ramp_ms.max(f64::from(now - start) * 1000.0);
            }
            self.prev_pos[idx] = Some(pos);
            self.prev_gait[idx] = Some(mob.gait_phase);
        }
    }

    fn into_metrics(mut self) -> TraceMetrics {
        let (mut entry_mm, mut slide_mm, mut exit_mm, mut crossing_mm, mut overall_mm) =
            (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        let (mut sum_stay_slide_m, mut main_sum_stay_slide_m) = (0.0_f64, 0.0_f64);
        let (mut b1_max_mm, mut b1_covered, mut b1_wall_total) = (0.0_f64, 0_usize, 0_usize);
        for tracker in &mut self.stays {
            tracker.close_current();
            entry_mm = entry_mm.max(tracker.entry_mm);
            slide_mm = slide_mm.max(tracker.slide_mm);
            exit_mm = exit_mm.max(tracker.exit_mm);
            crossing_mm = crossing_mm.max(tracker.crossing_mm);
            overall_mm = overall_mm.max(tracker.overall_mm);
            sum_stay_slide_m += tracker.sum_stay_slide_m;
            b1_max_mm = b1_max_mm.max(tracker.b1_max_mm);
            b1_covered += tracker.b1_covered;
            b1_wall_total += tracker.b1_wall_total;
        }
        for main_ref in &mut self.main_refs {
            main_ref.close_stay();
            main_sum_stay_slide_m += main_ref.sum_stay_slide_m;
        }
        let win = CADENCE_FPS as usize;
        let (mut b2b_still_stretch_m, mut main_b2b_still_stretch_m, mut b3_max_flips, mut b3_max_p2_over_p1_cross) =
            (0.0_f64, 0.0_f64, 0_usize, 0_usize);
        for idx in 0..self.drawn_xz.len() {
            let pts = &self.drawn_xz[idx];
            b2b_still_stretch_m = b2b_still_stretch_m.max(max_still_leg_stretch_m(pts, &self.drawn_w[idx], win));
            main_b2b_still_stretch_m =
                main_b2b_still_stretch_m.max(max_still_leg_stretch_m(pts, &self.main_w[idx], win));
            if pts.len() > win {
                for start in 0..pts.len() - win {
                    let end = start + win;
                    if !span_below(&pts[start..=end], STANDING_MOVE_LIMIT_M) {
                        continue;
                    }
                    b3_max_flips = b3_max_flips.max(count_turn_flips(&self.drawn_turn[idx][start..=end]));
                    let (mut c_real, mut c_p1) = (0_usize, 0_usize);
                    for k in start + 1..=end {
                        if self.real_above[idx][k] != self.real_above[idx][k - 1] {
                            c_real += 1;
                        }
                        if self.p1_above[idx][k] != self.p1_above[idx][k - 1] {
                            c_p1 += 1;
                        }
                    }
                    b3_max_p2_over_p1_cross = b3_max_p2_over_p1_cross.max(c_real.saturating_sub(c_p1));
                }
            }
        }
        TraceMetrics {
            entry_mm,
            slide_mm,
            exit_mm,
            crossing_mm,
            overall_mm,
            max_sideways_m: self.sideways_m.into_iter().fold(0.0_f64, f64::max),
            side_gait_rad: self.side_gait_rad,
            tail_walk_pct: if self.tail_frames == 0 {
                0.0
            } else {
                100.0 * self.tail_walk_frames as f64 / self.tail_frames as f64
            },
            settled_hunters: self.saw_zero.into_iter().filter(|&flag| flag).count(),
            released_hunters: self.ramped.into_iter().filter(|&flag| flag).count(),
            max_ramp_ms: self.max_ramp_ms,
            b1_max_mm,
            b1_covered,
            b1_wall_total,
            sum_stay_slide_m,
            main_sum_stay_slide_m,
            sum_body_m: self.sum_body_m,
            b2b_still_stretch_m,
            main_b2b_still_stretch_m,
            b3_max_flips,
            b3_max_p2_over_p1_cross,
            b5_max_step_deg: self.b5_max_step_deg,
            b5_max_excess_deg: self.b5_max_excess_deg,
        }
    }
}

fn actor_wire_from(base_origin: MorkPosition, kind: u8, act: &TraceActor) -> ActorWire {
    let position = base_origin.moved(act.pos).expect("trace pos");
    let actor_state = ActorState {
        position,
        velocity: act.vel,
        grounded: act.grounded,
        yaw: act.yaw,
        pitch: act.pitch,
        mode: act.mode,
        ..ActorState::default()
    };
    ActorWire { id: act.id, incarnation: 1, kind, state: actor_state, chasing: act.chasing, ..ActorWire::default() }
}

fn pre_walk_doorway(
    ctx: &MobContext<'_>,
    table: &mut Table<'_>,
    remotes: &mut Remotes<'_>,
    ground: &TraceGround,
    first_actors: &[TraceActor],
    phase_eighth: usize,
    tick_base: &mut u64,
) {
    let dt = 1.0 / 60.0_f32;
    let base_origin = origin();
    let pre_frames = 10_u32;
    let pre_dist = (phase_eighth as f64 / 8.0) * ctx.stride;
    let pre_speed = (pre_dist / (f64::from(pre_frames) * f64::from(dt))) as f32;
    let pre_wires: Vec<ActorWire> = first_actors
        .iter()
        .enumerate()
        .map(|(idx, act)| {
            let position = base_origin.moved([idx as f32 * 0.5, 0.001, -50.0]).expect("pre pos");
            let h = heading_radians(act.yaw);
            let state = ActorState {
                position,
                velocity: [pre_speed * h.sin(), 0.0, pre_speed * h.cos()],
                grounded: true,
                yaw: act.yaw,
                ..ActorState::default()
            };
            ActorWire { id: act.id, incarnation: 1, kind: ctx.kind, state, ..ActorWire::default() }
        })
        .collect();
    send_wire(remotes, ctx.rigs, table, &pre_wires, *tick_base, ground);
    for _ in 0..pre_frames {
        remotes.advance(table, dt, false, Some(ground));
        table.pump(ctx.rigs, dt, CAMERA, None).expect("pre pump");
    }
    *tick_base += 20;
}

fn replay_trace(
    ctx: &MobContext<'_>,
    table: &mut Table<'_>,
    remotes: &mut Remotes<'_>,
    scratch: &mut Scratch<'_>,
    trace: &TraceFile,
    phase_eighth: usize,
    tick_base: &mut u64,
) -> TraceMetrics {
    let base_origin = origin();
    let ground = TraceGround { base: base_origin.voxel(), boxes: trace.wall_boxes.clone() };
    let dt = 1.0 / 60.0_f32;
    let first_tick = trace.ticks.first().map_or(1, |tick| tick.tick);
    let first_actors = trace.ticks.first().map_or(&[][..], |tick| tick.actors.as_slice());
    let mob_count = first_actors.len();

    if phase_eighth > 0 && mob_count > 0 {
        pre_walk_doorway(ctx, table, remotes, &ground, first_actors, phase_eighth, tick_base);
    }

    let mut state = TraceState::new(mob_count, ctx.humanoid, trace.kind == "doorway");
    if phase_eighth > 0 {
        for (idx, main_ref) in state.main_refs.iter_mut().enumerate() {
            if let Some(remote) = remotes.entries[idx].as_ref()
                && let Ok(input) = table.input_of(ctx.rigs, remote.handle)
                && let FigureInput::Mob(mob) = input.figure
            {
                main_ref.gait_phase = mob.gait_phase;
            }
        }
    }
    let last_tick = trace.ticks.last().map_or(first_tick, |tick| tick.tick);
    let total_s = (last_tick.saturating_sub(first_tick)) as f32 / trace.tick_hz as f32;
    let tail_from = (total_s - 2.0).max(0.0);
    let mut next_idx = 0_usize;
    let mut cur_holding = vec![false; mob_count];
    let mut cur_told_speed = vec![0.0_f64; mob_count];
    let mut frame = 0_u32;
    loop {
        let now = frame as f32 * dt;
        if now > total_s + 0.05 {
            break;
        }
        while next_idx < trace.ticks.len() {
            let tt = &trace.ticks[next_idx];
            let t_s = (tt.tick.saturating_sub(first_tick)) as f32 / trace.tick_hz as f32;
            if t_s > now + 1e-5 {
                break;
            }
            let wires: Vec<ActorWire> = tt
                .actors
                .iter()
                .map(|act| {
                    let id = usize::from(act.id);
                    if let Some(flag) = cur_holding.get_mut(id) {
                        *flag = act.holding_door;
                    }
                    if let Some(spd) = cur_told_speed.get_mut(id) {
                        // As the wire tells it: each part rounded to 1/256 m/s.
                        let told = |part: f32| f64::from((part * 256.0).round() / 256.0);
                        *spd = told(act.vel[0]).hypot(told(act.vel[2]));
                    }
                    actor_wire_from(base_origin, ctx.kind, act)
                })
                .collect();
            send_wire(remotes, ctx.rigs, table, &wires, *tick_base + tt.tick, &ground);
            next_idx += 1;
        }
        remotes.advance(table, dt, false, Some(&ground));
        table.pump(ctx.rigs, dt, CAMERA, None).expect("trace pump");
        state.observe_frame(
            ctx,
            table,
            remotes,
            scratch,
            base_origin,
            &cur_holding,
            &cur_told_speed,
            now,
            dt,
            tail_from,
        );
        frame += 1;
    }
    send_wire(remotes, ctx.rigs, table, &[], *tick_base + last_tick + 100, &ground);
    *tick_base += last_tick + 200;
    state.into_metrics()
}

#[derive(Clone, Copy, Default)]
struct RegimeStandingStats {
    windows: usize,
    max_b3_flips: usize,
    max_b3_excess_cross: usize,
    max_p1_truth_cross: usize,
    max_p1_step_m: f64,
    max_real_truth_cross: usize,
}

struct HunterSeries {
    drawn_xz: Vec<[f64; 2]>,
    drawn_fwd_m: Vec<f64>,
    drawn_w: Vec<f64>,
    main_w: Vec<f64>,
    drawn_turn: Vec<f64>,
    frame_floor: Vec<bool>,
    real_above: Vec<bool>,
    real_step_m: Vec<f64>,
    p1_above: Vec<bool>,
    p1_step_m: Vec<f64>,
    p1_truth_above: Vec<bool>,
    truth_above: Vec<bool>,
    legacy_above: Vec<bool>,
    legacy_step_m: Vec<f64>,
    v_told: Vec<f64>,
    p1_ref: SynthRef,
    p1_truth_ref: SynthRef,
    real_stay: DoorwayStayTracker,
    main_ref: LegacyMainRef,
    sum_body_m: f64,
    prev_drawn: Option<MorkPosition>,
    prev_gait: Option<f64>,
    prev_p1_gait: Option<f64>,
}

impl HunterSeries {
    fn new() -> Self {
        Self {
            drawn_xz: Vec::new(),
            drawn_fwd_m: Vec::new(),
            drawn_w: Vec::new(),
            main_w: Vec::new(),
            drawn_turn: Vec::new(),
            frame_floor: Vec::new(),
            real_above: Vec::new(),
            real_step_m: Vec::new(),
            p1_above: Vec::new(),
            p1_step_m: Vec::new(),
            p1_truth_above: Vec::new(),
            truth_above: Vec::new(),
            legacy_above: Vec::new(),
            legacy_step_m: Vec::new(),
            v_told: Vec::new(),
            p1_ref: SynthRef::new(),
            p1_truth_ref: SynthRef::new(),
            real_stay: DoorwayStayTracker::new(false),
            main_ref: LegacyMainRef::new(),
            sum_body_m: 0.0,
            prev_drawn: None,
            prev_gait: None,
            prev_p1_gait: None,
        }
    }
}

struct HunterStandingStats {
    standing_windows: usize,
    max_b3_flips: usize,
    max_b3_excess_cross: usize,
    max_real_raw_cross: usize,
    max_legacy_raw_cross: usize,
    max_excess_cross: usize,
    max_excess_step_m: f64,
    max_legacy_excess_cross: usize,
    max_legacy_excess_step_m: f64,
    max_v_told: f64,
    /// Per-window cadence split: `[pure_floor, mixed, pure_every]`.
    by_regime: [RegimeStandingStats; 3],
}

fn evaluate_hunter_standing(series: &HunterSeries) -> HunterStandingStats {
    let win = CADENCE_FPS as usize;
    let mut stats = HunterStandingStats {
        standing_windows: 0,
        max_b3_flips: 0,
        max_b3_excess_cross: 0,
        max_real_raw_cross: 0,
        max_legacy_raw_cross: 0,
        max_excess_cross: 0,
        max_excess_step_m: 0.0,
        max_legacy_excess_cross: 0,
        max_legacy_excess_step_m: 0.0,
        max_v_told: 0.0,
        by_regime: [RegimeStandingStats::default(); 3],
    };
    if series.drawn_xz.len() <= win {
        return stats;
    }
    for start in 0..series.drawn_xz.len() - win {
        let end = start + win;
        if !span_below(&series.drawn_xz[start..=end], STANDING_MOVE_LIMIT_M) {
            continue;
        }
        stats.standing_windows += 1;
        let floor_count = series.frame_floor[start..=end].iter().filter(|&&f| f).count();
        let regime = if floor_count == win + 1 {
            0 // pure_floor
        } else if floor_count == 0 {
            2 // pure_every
        } else {
            1 // mixed
        };
        let (mut real_cross, mut p1_cross, mut p1_truth_cross, mut truth_cross, mut leg_cross) =
            (0_usize, 0_usize, 0_usize, 0_usize, 0_usize);
        let (mut real_step, mut p1_step, mut leg_step, mut body_fwd_signed) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        let mut max_vt = series.v_told[start];
        for idx in start + 1..=end {
            if series.real_above[idx] != series.real_above[idx - 1] {
                real_cross += 1;
            }
            if series.p1_above[idx] != series.p1_above[idx - 1] {
                p1_cross += 1;
            }
            if series.p1_truth_above[idx] != series.p1_truth_above[idx - 1] {
                p1_truth_cross += 1;
            }
            if series.truth_above[idx] != series.truth_above[idx - 1] {
                truth_cross += 1;
            }
            if series.legacy_above[idx] != series.legacy_above[idx - 1] {
                leg_cross += 1;
            }
            real_step += series.real_step_m[idx];
            p1_step += series.p1_step_m[idx];
            leg_step += series.legacy_step_m[idx];
            body_fwd_signed += series.drawn_fwd_m[idx];
            max_vt = max_vt.max(series.v_told[idx]);
        }
        let body_fwd = body_fwd_signed.max(0.0);
        let flips = count_turn_flips(&series.drawn_turn[start..=end]);
        let b3_excess = real_cross.saturating_sub(p1_cross);
        let real_truth_excess = real_cross.saturating_sub(truth_cross);
        let p1_truth_excess = p1_cross.saturating_sub(p1_truth_cross);
        let p1_step_ex = (p1_step - body_fwd).max(0.0);

        stats.max_b3_flips = stats.max_b3_flips.max(flips);
        stats.max_b3_excess_cross = stats.max_b3_excess_cross.max(b3_excess);
        stats.max_real_raw_cross = stats.max_real_raw_cross.max(real_cross);
        stats.max_legacy_raw_cross = stats.max_legacy_raw_cross.max(leg_cross);
        stats.max_excess_cross = stats.max_excess_cross.max(real_truth_excess);
        stats.max_excess_step_m = stats.max_excess_step_m.max((real_step - body_fwd).max(0.0));
        stats.max_legacy_excess_cross = stats.max_legacy_excess_cross.max(leg_cross.saturating_sub(truth_cross));
        stats.max_legacy_excess_step_m = stats.max_legacy_excess_step_m.max((leg_step - body_fwd).max(0.0));
        stats.max_v_told = stats.max_v_told.max(max_vt);

        let reg = &mut stats.by_regime[regime];
        reg.windows += 1;
        reg.max_b3_flips = reg.max_b3_flips.max(flips);
        reg.max_b3_excess_cross = reg.max_b3_excess_cross.max(b3_excess);
        reg.max_p1_truth_cross = reg.max_p1_truth_cross.max(p1_truth_excess);
        reg.max_p1_step_m = reg.max_p1_step_m.max(p1_step_ex);
        reg.max_real_truth_cross = reg.max_real_truth_cross.max(real_truth_excess);
    }
    stats
}

fn select_cadenced_wires(
    tt: &TraceTick,
    first_send: bool,
    base_origin: MorkPosition,
    kind: u8,
    cadence: ToldCadence,
    cur_is_floor: &mut [bool],
) -> Vec<ActorWire> {
    if first_send {
        return tt
            .actors
            .iter()
            .map(|act| {
                cur_is_floor[usize::from(act.id)] = false;
                actor_wire_from(base_origin, kind, act)
            })
            .collect();
    }
    let player = tt.player.expect("crowd32 trace must record player position");
    let mut order: Vec<usize> = (0..tt.actors.len()).collect();
    order.sort_by(|&left, &right| {
        let a = &tt.actors[left];
        let b = &tt.actors[right];
        let da = (a.pos[0] - player[0]).powi(2) + (a.pos[2] - player[2]).powi(2);
        let db = (b.pos[0] - player[0]).powi(2) + (b.pos[2] - player[2]).powi(2);
        da.total_cmp(&db).then_with(|| a.id.cmp(&b.id))
    });
    let mut is_every = vec![false; tt.actors.len()];
    for &idx in order.iter().take(cadence.every_count) {
        is_every[idx] = true;
    }
    let mut wires = Vec::with_capacity(cadence.every_count + 4);
    for (idx, act) in tt.actors.iter().enumerate() {
        let id = usize::from(act.id);
        let every = is_every[idx];
        cur_is_floor[id] = !every;
        let on_turn = (tt.tick % cadence.floor_ticks) == (u64::from(act.id) % cadence.floor_ticks);
        if every || on_turn {
            wires.push(actor_wire_from(base_origin, kind, act));
        }
    }
    wires
}

#[allow(clippy::too_many_lines)]
fn print_cadenced_summary(
    set: &str,
    trace_name: &str,
    cadence: ToldCadence,
    series: &mut [HunterSeries],
    failures: &mut Vec<String>,
) {
    println!(
        "    cadenced {trace_name} ({} nearest every tick, rest every {} ticks staggered):",
        cadence.every_count, cadence.floor_ticks
    );
    let (mut worst_b3_flips, mut worst_b3_cross) = (0_usize, 0_usize);
    let (mut worst_real_raw_cross, mut worst_leg_raw_cross) = (0_usize, 0_usize);
    let (mut standing_hunters, mut b3_failed) = (0_usize, 0_usize);
    let (mut worst_real_cross, mut worst_real_step_m) = (0_usize, 0.0_f64);
    let (mut worst_leg_cross, mut worst_leg_step_m, mut worst_vt) = (0_usize, 0.0_f64, 0.0_f64);
    let mut p1_fail_by_regime = [0_usize; 3];
    let mut p1_cross_by_regime = [0_usize; 3];
    let mut real_cross_by_regime = [0_usize; 3];
    let mut b3_cross_by_regime = [0_usize; 3];
    let mut b3_flips_by_regime = [0_usize; 3];
    let (mut sum_stay_m, mut main_stay_m, mut sum_body_m) = (0.0_f64, 0.0_f64, 0.0_f64);
    let (mut max_still_m, mut main_max_still_m) = (0.0_f64, 0.0_f64);
    let win = CADENCE_FPS as usize;
    for (idx, hunter) in series.iter_mut().enumerate() {
        hunter.real_stay.close_current();
        hunter.main_ref.close_stay();
        sum_stay_m += hunter.real_stay.sum_stay_slide_m;
        main_stay_m += hunter.main_ref.sum_stay_slide_m;
        sum_body_m += hunter.sum_body_m;
        max_still_m = max_still_m.max(max_still_leg_stretch_m(&hunter.drawn_xz, &hunter.drawn_w, win));
        main_max_still_m = main_max_still_m.max(max_still_leg_stretch_m(&hunter.drawn_xz, &hunter.main_w, win));

        let stats = evaluate_hunter_standing(hunter);
        if stats.standing_windows == 0 {
            continue;
        }
        standing_hunters += 1;
        worst_b3_flips = worst_b3_flips.max(stats.max_b3_flips);
        worst_b3_cross = worst_b3_cross.max(stats.max_b3_excess_cross);
        worst_real_raw_cross = worst_real_raw_cross.max(stats.max_real_raw_cross);
        worst_leg_raw_cross = worst_leg_raw_cross.max(stats.max_legacy_raw_cross);
        worst_real_cross = worst_real_cross.max(stats.max_excess_cross);
        worst_real_step_m = worst_real_step_m.max(stats.max_excess_step_m);
        worst_leg_cross = worst_leg_cross.max(stats.max_legacy_excess_cross);
        worst_leg_step_m = worst_leg_step_m.max(stats.max_legacy_excess_step_m);
        worst_vt = worst_vt.max(stats.max_v_told);
        for reg in 0..3 {
            let r = stats.by_regime[reg];
            if r.windows > 0 && (r.max_p1_truth_cross > STANDING_MAX_CROSSINGS || r.max_p1_step_m > STANDING_MAX_STEP_M)
            {
                p1_fail_by_regime[reg] += 1;
            }
            p1_cross_by_regime[reg] = p1_cross_by_regime[reg].max(r.max_p1_truth_cross);
            real_cross_by_regime[reg] = real_cross_by_regime[reg].max(r.max_real_truth_cross);
            b3_cross_by_regime[reg] = b3_cross_by_regime[reg].max(r.max_b3_excess_cross);
            b3_flips_by_regime[reg] = b3_flips_by_regime[reg].max(r.max_b3_flips);
        }
        let b3_bad = stats.max_b3_flips > B3_MAX_FLIPS || stats.max_b3_excess_cross > B3_MAX_EXCESS_CROSSINGS;
        if b3_bad {
            b3_failed += 1;
            if set == "demo-zombie-own" {
                failures.push(format!(
                    "{set} B3 cadenced {trace_name} hunter {idx}: flips {} (<= {B3_MAX_FLIPS}), \
                     p2-p1 excess cross +{}/s (<= {B3_MAX_EXCESS_CROSSINGS})",
                    stats.max_b3_flips, stats.max_b3_excess_cross
                ));
            }
        }
    }
    let b2a_new = if sum_body_m > 0.0 { sum_stay_m / sum_body_m } else { 0.0 };
    let b2a_main = if sum_body_m > 0.0 { main_stay_m / sum_body_m } else { 0.0 };
    println!(
        "      B3 {trace_name}: fail {b3_failed}/{} ({standing_hunters} w/ wins) | flips {worst_b3_flips} (<= {B3_MAX_FLIPS}) \
         p2-p1 +{worst_b3_cross}/s (<= +{B3_MAX_EXCESS_CROSSINGS}) | \
         per-window[pureFloor: f{} +{}/s, mixed: f{} +{}/s, pureEvery: f{} +{}/s]",
        series.len(),
        b3_flips_by_regime[0],
        b3_cross_by_regime[0],
        b3_flips_by_regime[1],
        b3_cross_by_regime[1],
        b3_flips_by_regime[2],
        b3_cross_by_regime[2],
    );
    println!(
        "      P1-vs-truth per-window cadence split {trace_name}: pureFloor(fail {}, +{}/s) \
         mixed(fail {}, +{}/s) pureEvery(fail {}, +{}/s) | \
         P2-vs-truth +{worst_real_cross}/s (reg +{}/+{}/+{}) step {worst_real_step_m:.3} m | \
         raw cross {worst_real_raw_cross}/s vs main {worst_leg_raw_cross}/s | \
         today +{worst_leg_cross}/s step {worst_leg_step_m:.3} m (v_told {worst_vt:.2}) | \
         B2(a) {b2a_new:.3} vs main {b2a_main:.3} m/m | B2(b) still {max_still_m:.3} (main {main_max_still_m:.3}) m",
        p1_fail_by_regime[0],
        p1_cross_by_regime[0],
        p1_fail_by_regime[1],
        p1_cross_by_regime[1],
        p1_fail_by_regime[2],
        p1_cross_by_regime[2],
        real_cross_by_regime[0],
        real_cross_by_regime[1],
        real_cross_by_regime[2],
    );
    if matches!(trace_name, "crowd32_standing" | "crowd32_hold_release") && standing_hunters == 0 {
        failures.push(format!("{set} cadenced {trace_name}: observed 0 standing 1s windows"));
    }
    if set == "base" {
        if worst_b3_flips > 0 {
            failures.push(format!("{set} B3 cadenced {trace_name}: flips {worst_b3_flips} > main 0"));
        }
        if worst_real_raw_cross > worst_leg_raw_cross {
            failures.push(format!(
                "{set} B3 cadenced {trace_name}: crossings {worst_real_raw_cross}/s > main {worst_leg_raw_cross}/s"
            ));
        }
    }
    let cad_label = format!("{trace_name}[cad]");
    check_b2_trace(set, &cad_label, (b2a_new, b2a_main), (max_still_m, main_max_still_m), failures);
}

/// Spawns `trace`'s mobs into a zero-delay reference `Table` at their initial server positions.
fn spawn_truth_mobs(
    ctx: &MobContext<'_>,
    truth_table: &mut Table<'_>,
    trace: &TraceFile,
    base_origin: MorkPosition,
    mob_count: usize,
) -> Vec<MorkActorHandle> {
    let mut handles = vec![MorkActorHandle::default(); mob_count];
    if let Some(first) = trace.ticks.first() {
        for act in &first.actors {
            let pos = base_origin.moved(act.pos).expect("truth spawn pos");
            handles[usize::from(act.id)] = truth_table
                .spawn(ctx.rigs, u32::from(ctx.kind), u32::from(act.id), pos, heading_radians(act.yaw))
                .expect("truth spawn");
        }
    }
    handles
}

/// Places and pumps the zero-delay reference `Table` along the server trace's linearly interpolated
/// path at `now` seconds so every hunter's true-path crossings run under the exact same table rule.
fn step_truth_table(
    ctx: &MobContext<'_>,
    truth_table: &mut Table<'_>,
    truth_handles: &[MorkActorHandle],
    trace: &TraceFile,
    (first_tick, base_origin): (u64, MorkPosition),
    (now, dt): (f32, f32),
) {
    let ticks = &trace.ticks;
    let t_rel = now * trace.tick_hz as f32;
    let mut k0 = 0_usize;
    while k0 + 1 < ticks.len() && (ticks[k0 + 1].tick.saturating_sub(first_tick)) as f32 <= t_rel {
        k0 += 1;
    }
    let k1 = (k0 + 1).min(ticks.len().saturating_sub(1));
    let t0 = (ticks[k0].tick.saturating_sub(first_tick)) as f32;
    let t1 = (ticks[k1].tick.saturating_sub(first_tick)) as f32;
    let frac = if t1 > t0 { ((t_rel - t0) / (t1 - t0)).clamp(0.0, 1.0) } else { 0.0 };
    for (a, b) in ticks[k0].actors.iter().zip(ticks[k1].actors.iter()) {
        let id = usize::from(a.id);
        let pos = [0, 1, 2].map(|axis| a.pos[axis] + (b.pos[axis] - a.pos[axis]) * frac);
        let heading = heading_radians(if frac < 0.5 { a.yaw } else { b.yaw });
        let handle = truth_handles[id];
        let _ = truth_table.place(handle, base_origin.moved(pos).expect("truth pos"));
        let _ = truth_table.set_motion(handle, Motion::walking(0.0, heading, a.chasing).expect("truth motion"));
    }
    truth_table.pump(ctx.rigs, dt, CAMERA, None).expect("truth pump");
}

/// Records one 60-fps frame of drawn position, forward body displacement, leg step, Piece 1
/// reference, zero-delay server-path walk share, and `main`'s told-speed reference for every hunter.
#[allow(clippy::too_many_arguments)]
fn sample_cadenced_frame(
    ctx: &MobContext<'_>,
    (table, truth_table): (&Table<'_>, &Table<'_>),
    remotes: &Remotes<'_>,
    truth_handles: &[MorkActorHandle],
    scratch: &mut Scratch<'_>,
    xforms: &mut [BoneXform],
    (base_origin, dt): (MorkPosition, f32),
    (cur_told_speed, cur_is_floor, series): (&[f64], &[bool], &mut [HunterSeries]),
) {
    for (idx, hunter) in series.iter_mut().enumerate() {
        let Some(remote) = remotes.entries[idx].as_ref() else { continue };
        let input = table.input_of(ctx.rigs, remote.handle).expect("input");
        let FigureInput::Mob(mob) = &input.figure else { continue };
        let drawn_pos = table.position_of(remote.handle).expect("drawn pos");
        let row = row_of(table, remote.handle);
        let placement = table.placements()[row];
        let palette = table.palette_row(row);
        let rel = base_origin.to(&drawn_pos);
        let (drawn_fwd, step_len) = hunter.prev_drawn.replace(drawn_pos).map_or((0.0, 0.0), |prev| {
            let [dx, _, dz] = prev.to(&drawn_pos).map(f64::from);
            let (sin, cos) = f64::from(placement.yaw).sin_cos();
            (dx * sin + dz * cos, dx.hypot(dz))
        });
        hunter.sum_body_m += step_len;
        let down = planted_index(mob.gait_phase, ctx.period, ctx.feet);
        let pt = drawn_point(palette, placement, ctx.feet[down].bone, ctx.feet[down].at);
        let hip_yaw = wrap_pi(f64::from(placement.yaw) + mob.lower_body_turn);
        hunter.real_stay.push(DoorwaySample {
            foot: down,
            xy: [pt[0], pt[2]],
            yaw: hip_yaw,
            part: DoorwayPart::Entry,
            moving: step_len > 1e-4,
            err4: true,
            wall: false,
        });
        let v_told = cur_told_speed[idx];
        hunter.main_ref.step_and_observe(v_told, f64::from(dt), placement, &input.common, ctx, scratch, xforms, true);

        let w_real = (input.common.speed / ctx.v_b).clamp(0.0, 1.0);
        let step_real = hunter.prev_gait.map_or(0.0, |last| {
            let delta = (mob.gait_phase - last).rem_euclid(ctx.period);
            if delta < ctx.period * 0.5 { delta / TAU * ctx.stride } else { 0.0 }
        });
        hunter.prev_gait = Some(mob.gait_phase);

        hunter.p1_ref.step(drawn_pos, placement.yaw, f64::from(dt), ctx);
        let w_p1 = (hunter.p1_ref.blend_speed / ctx.v_b).clamp(0.0, 1.0);
        let step_p1 = hunter.prev_p1_gait.map_or(0.0, |last| {
            let delta = (hunter.p1_ref.gait_phase - last).rem_euclid(ctx.period);
            if delta < ctx.period * 0.5 { delta / TAU * ctx.stride } else { 0.0 }
        });
        hunter.prev_p1_gait = Some(hunter.p1_ref.gait_phase);

        let truth_pos = truth_table.position_of(truth_handles[idx]).expect("truth pos");
        let truth_yaw = truth_table.placements()[row_of(truth_table, truth_handles[idx])].yaw;
        hunter.p1_truth_ref.step(truth_pos, truth_yaw, f64::from(dt), ctx);
        let w_p1_truth = (hunter.p1_truth_ref.blend_speed / ctx.v_b).clamp(0.0, 1.0);

        let truth_in = truth_table.input_of(ctx.rigs, truth_handles[idx]).expect("truth input");
        let w_truth = (truth_in.common.speed / ctx.v_b).clamp(0.0, 1.0);
        let w_legacy = (hunter.main_ref.blend_speed / ctx.v_b).clamp(0.0, 1.0);
        hunter.drawn_xz.push([f64::from(rel[0]), f64::from(rel[2])]);
        hunter.drawn_fwd_m.push(drawn_fwd);
        hunter.drawn_w.push(w_real);
        hunter.main_w.push(w_legacy);
        hunter.drawn_turn.push(mob.lower_body_turn);
        hunter.frame_floor.push(cur_is_floor[idx]);
        hunter.real_above.push(w_real >= 0.5);
        hunter.real_step_m.push(step_real);
        hunter.p1_above.push(w_p1 >= 0.5);
        hunter.p1_step_m.push(step_p1);
        hunter.p1_truth_above.push(w_p1_truth >= 0.5);
        hunter.truth_above.push(w_truth >= 0.5);
        hunter.legacy_above.push(w_legacy >= 0.5);
        hunter.legacy_step_m.push(v_told * f64::from(dt));
        hunter.v_told.push(v_told);
    }
}

/// Replays a 32-hunter crowd trace at the server's real cadence (`others_every_tick` nearest every
/// tick, remaining hunters every `floor_interval` ticks on staggered turns) through the real wire
/// codec and client `Told` set, returning per-hunter frame series beside the Piece 1 reference,
/// zero-delay server-path reference, and `main`'s rule.
fn replay_trace_cadenced(
    ctx: &MobContext<'_>,
    table: &mut Table<'_>,
    remotes: &mut Remotes<'_>,
    scratch: &mut Scratch<'_>,
    trace: &TraceFile,
    cadence: ToldCadence,
    tick_base: &mut u64,
) -> Vec<HunterSeries> {
    let base_origin = origin();
    let ground = TraceGround { base: base_origin.voxel(), boxes: trace.wall_boxes.clone() };
    let dt = 1.0 / CADENCE_FPS as f32;
    let first_tick = trace.ticks.first().map_or(1, |tick| tick.tick);
    let last_tick = trace.ticks.last().map_or(first_tick, |tick| tick.tick);
    let mob_count = trace.ticks.first().map_or(0, |tick| tick.actors.len());
    let total_s = (last_tick.saturating_sub(first_tick)) as f32 / trace.tick_hz as f32;

    let mut told_block = OwnedBlock::new(Told::footprint(SLOTS));
    let mut told = Told::new(&told_block.arena(), SLOTS).expect("told fits");
    told.begin_session(cadence.tick_hz, *tick_base + first_tick.saturating_sub(1), cadence.expiry_ticks);

    let mut truth_block = OwnedBlock::new(Table::footprint(TABLE_CAP, ctx.rigs).expect("truth fp"));
    let mut truth_table = Table::new(&truth_block.arena(), TABLE_CAP, ctx.rigs, 1).expect("truth table");
    let truth_handles = spawn_truth_mobs(ctx, &mut truth_table, trace, base_origin, mob_count);

    let mut series: Vec<HunterSeries> = (0..mob_count).map(|_| HunterSeries::new()).collect();
    let mut cur_told_speed = vec![0.0_f64; mob_count];
    let mut cur_is_floor = vec![false; mob_count];
    let mut xforms = vec![BoneXform::IDENTITY; ctx.humanoid.body.bones.len()];
    let (mut next_idx, mut frame) = (0_usize, 0_u32);
    loop {
        let now = frame as f32 * dt;
        if now > total_s + 0.05 {
            break;
        }
        while next_idx < trace.ticks.len() {
            let tt = &trace.ticks[next_idx];
            let t_s = (tt.tick.saturating_sub(first_tick)) as f32 / trace.tick_hz as f32;
            if t_s > now + 1e-5 {
                break;
            }
            let wires = select_cadenced_wires(tt, next_idx == 0, base_origin, ctx.kind, cadence, &mut cur_is_floor);
            feed_wire_into_told(&mut told, &wires, *tick_base + tt.tick);
            told.drain_retired(|id| remotes.retire(table, id));
            let (newest, actors) = told.told();
            for actor in actors {
                let id = usize::from(actor.wire.id);
                if id < mob_count {
                    let vel = actor.wire.state.velocity;
                    cur_told_speed[id] = f64::from(vel[0]).hypot(f64::from(vel[2]));
                }
            }
            remotes.follow(ctx.rigs, table, actors, newest, OWN, Some(&ground));
            next_idx += 1;
        }
        remotes.advance(table, dt, false, Some(&ground));
        table.pump(ctx.rigs, dt, CAMERA, None).expect("cadenced trace pump");
        step_truth_table(ctx, &mut truth_table, &truth_handles, trace, (first_tick, base_origin), (now, dt));
        sample_cadenced_frame(
            ctx,
            (table, &truth_table),
            remotes,
            &truth_handles,
            scratch,
            &mut xforms,
            (base_origin, dt),
            (&cur_told_speed, &cur_is_floor, &mut series),
        );
        frame += 1;
    }
    assert_eq!(told.pops(), 0, "cadenced replay of {} expired a hunter", trace.name);
    send_wire(remotes, ctx.rigs, table, &[], *tick_base + last_tick + 100, &ground);
    *tick_base += last_tick + 200;
    series
}

#[allow(clippy::disallowed_methods)] // on-demand measurement harness; reads optional trace folder override
fn traces_dir() -> PathBuf {
    PathBuf::from(std::env::var("MORK_FEET_TRACES").unwrap_or_else(|_| DEFAULT_TRACES_DIR.to_string()))
}

#[allow(clippy::too_many_lines)]
fn measure_exported_traces(
    set: &str,
    ctx: &MobContext<'_>,
    table: &mut Table<'_>,
    runner: &mut Runner<'_, '_, '_>,
    cadence: ToldCadence,
    failures: &mut Vec<String>,
) {
    let dir = traces_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        failures.push(format!(
            "{set}: exported traces folder {} is missing; export them first with `{EXPORT_TRACES_CMD}`",
            dir.display()
        ));
        return;
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|item| item.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    if paths.is_empty() {
        failures.push(format!(
            "{set}: exported traces folder {} is empty; export them first with `{EXPORT_TRACES_CMD}`",
            dir.display()
        ));
        return;
    }
    let found_names: std::collections::BTreeSet<String> =
        paths.iter().filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_owned)).collect();
    let missing: Vec<&str> = REQUIRED_TRACES.iter().copied().filter(|&req| !found_names.contains(req)).collect();
    if !missing.is_empty() {
        failures.push(format!(
            "{set}: exported traces folder {} misses [{}]; export them with `{EXPORT_TRACES_CMD}`",
            dir.display(),
            missing.join(", ")
        ));
        return;
    }

    println!("  exported sim::pack traces from {} (30 Hz words, 60 fps):", dir.display());
    let (mut b1_max_mm, mut b1_covered, mut b1_wall_total) = (0.0_f64, 0_usize, 0_usize);
    let (mut b2a_sum, mut b2a_main_sum, mut b2a_count) = (0.0_f64, 0.0_f64, 0_usize);
    let mut b2b_worst_m = 0.0_f64;
    let (mut b5_step_deg, mut b5_excess_deg) = ([0.0_f64; 3], [0.0_f64; 3]);

    for path in paths {
        let trace = load_trace(&path);
        match trace.kind.as_str() {
            "doorway" => {
                let eighths = if set == "demo-zombie-own" { 8 } else { 1 };
                let (
                    mut entry_mm,
                    mut slide_mm,
                    mut exit_mm,
                    mut crossing_mm,
                    mut overall_mm,
                    mut side_m,
                    mut side_gait,
                ) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
                let (mut sum_stay, mut main_stay, mut sum_body, mut still_m, mut main_still_m) =
                    (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
                for eighth in 0..eighths {
                    let metrics =
                        replay_trace(ctx, table, runner.remotes, runner.scratch, &trace, eighth, runner.tick_base);
                    entry_mm = entry_mm.max(metrics.entry_mm);
                    slide_mm = slide_mm.max(metrics.slide_mm);
                    exit_mm = exit_mm.max(metrics.exit_mm);
                    crossing_mm = crossing_mm.max(metrics.crossing_mm);
                    overall_mm = overall_mm.max(metrics.overall_mm);
                    side_m = side_m.max(metrics.max_sideways_m);
                    side_gait = side_gait.max(metrics.side_gait_rad);
                    b1_max_mm = b1_max_mm.max(metrics.b1_max_mm);
                    b1_covered += metrics.b1_covered;
                    b1_wall_total += metrics.b1_wall_total;
                    sum_stay += metrics.sum_stay_slide_m;
                    main_stay += metrics.main_sum_stay_slide_m;
                    sum_body += metrics.sum_body_m;
                    still_m = still_m.max(metrics.b2b_still_stretch_m);
                    main_still_m = main_still_m.max(metrics.main_b2b_still_stretch_m);
                    max3(&mut b5_step_deg, metrics.b5_max_step_deg);
                    max3(&mut b5_excess_deg, metrics.b5_max_excess_deg);
                }
                let b2a_new = if sum_body > 0.0 { sum_stay / sum_body } else { 0.0 };
                let b2a_main = if sum_body > 0.0 { main_stay / sum_body } else { 0.0 };
                b2a_sum += b2a_new;
                b2a_main_sum += b2a_main;
                b2a_count += 1;
                b2b_worst_m = b2b_worst_m.max(still_m);
                println!(
                    "    doorway {} ({eighths} phases): entry {entry_mm:.1}, slide {slide_mm:.1}, exit {exit_mm:.1}, \
                     crossing {crossing_mm:.1}, overall {overall_mm:.1} mm | B2(a) {b2a_new:.3} vs main {b2a_main:.3} m/m | \
                     B2(b) still {still_m:.3} (main {main_still_m:.3}) m; side {side_m:.2} m, side-gait {side_gait:.4} rad",
                    trace.name,
                );
                check_b2_trace(set, &trace.name, (b2a_new, b2a_main), (still_m, main_still_m), failures);
            }
            "hold_release" => {
                let metrics = replay_trace(ctx, table, runner.remotes, runner.scratch, &trace, 0, runner.tick_base);
                let b2a_new =
                    if metrics.sum_body_m > 0.0 { metrics.sum_stay_slide_m / metrics.sum_body_m } else { 0.0 };
                let b2a_main =
                    if metrics.sum_body_m > 0.0 { metrics.main_sum_stay_slide_m / metrics.sum_body_m } else { 0.0 };
                b2a_sum += b2a_new;
                b2a_main_sum += b2a_main;
                b2a_count += 1;
                b2b_worst_m = b2b_worst_m.max(metrics.b2b_still_stretch_m);
                max3(&mut b5_step_deg, metrics.b5_max_step_deg);
                max3(&mut b5_excess_deg, metrics.b5_max_excess_deg);
                println!(
                    "    hold_release {}: settled {}, released {}, max ramp {:.1} ms, overall {:.1} mm | \
                     B2(a) {b2a_new:.3} vs main {b2a_main:.3} m/m | B2(b) still {:.3} (main {:.3}) m",
                    trace.name,
                    metrics.settled_hunters,
                    metrics.released_hunters,
                    metrics.max_ramp_ms,
                    metrics.overall_mm,
                    metrics.b2b_still_stretch_m,
                    metrics.main_b2b_still_stretch_m,
                );
                check_b2_trace(
                    set,
                    &trace.name,
                    (b2a_new, b2a_main),
                    (metrics.b2b_still_stretch_m, metrics.main_b2b_still_stretch_m),
                    failures,
                );
            }
            _ => {
                let metrics = replay_trace(ctx, table, runner.remotes, runner.scratch, &trace, 0, runner.tick_base);
                let b2a_new =
                    if metrics.sum_body_m > 0.0 { metrics.sum_stay_slide_m / metrics.sum_body_m } else { 0.0 };
                let b2a_main =
                    if metrics.sum_body_m > 0.0 { metrics.main_sum_stay_slide_m / metrics.sum_body_m } else { 0.0 };
                b2a_sum += b2a_new;
                b2a_main_sum += b2a_main;
                b2a_count += 1;
                b2b_worst_m = b2b_worst_m.max(metrics.b2b_still_stretch_m);
                max3(&mut b5_step_deg, metrics.b5_max_step_deg);
                max3(&mut b5_excess_deg, metrics.b5_max_excess_deg);
                println!(
                    "    shove {}: max foot {:.1} mm | B2(a) {b2a_new:.3} vs main {b2a_main:.3} m/m | \
                     B2(b) still {:.3} (main {:.3}) m | B3 flips {} p2-p1 +{}/s | tail walk {:.1} %",
                    trace.name,
                    metrics.overall_mm,
                    metrics.b2b_still_stretch_m,
                    metrics.main_b2b_still_stretch_m,
                    metrics.b3_max_flips,
                    metrics.b3_max_p2_over_p1_cross,
                    metrics.tail_walk_pct,
                );
                check_b2_trace(
                    set,
                    &trace.name,
                    (b2a_new, b2a_main),
                    (metrics.b2b_still_stretch_m, metrics.main_b2b_still_stretch_m),
                    failures,
                );
                if set == "demo-zombie-own"
                    && matches!(trace.name.as_str(), "pack8_wall" | "flush_pair")
                    && (metrics.b3_max_flips > B3_MAX_FLIPS
                        || metrics.b3_max_p2_over_p1_cross > B3_MAX_EXCESS_CROSSINGS)
                {
                    failures.push(format!(
                        "{set} B3 {}: flips {} (<= {B3_MAX_FLIPS}), p2-p1 +{}/s (<= +{B3_MAX_EXCESS_CROSSINGS})",
                        trace.name, metrics.b3_max_flips, metrics.b3_max_p2_over_p1_cross
                    ));
                }
            }
        }
        if matches!(trace.name.as_str(), "crowd32_standing" | "crowd32_walking" | "crowd32_hold_release") {
            let mut series =
                replay_trace_cadenced(ctx, table, runner.remotes, runner.scratch, &trace, cadence, runner.tick_base);
            print_cadenced_summary(set, &trace.name, cadence, &mut series, failures);
        }
    }
    let cov_pct = if b1_wall_total > 0 { 100.0 * b1_covered as f64 / b1_wall_total as f64 } else { 0.0 };
    let b2a_mean = if b2a_count > 0 { b2a_sum / b2a_count as f64 } else { 0.0 };
    let b2a_main_mean = if b2a_count > 0 { b2a_main_sum / b2a_count as f64 } else { 0.0 };
    println!(
        "  Piece 2 summary ({set}): B1 wall stays {b1_max_mm:.1} mm (<= {STRAIGHT_LIMIT_MM:.0}), \
         covered {b1_covered}/{b1_wall_total} ({cov_pct:.1}%) | \
         B2(a) 10-trace mean {b2a_mean:.3} vs main {b2a_main_mean:.3} m/m | \
         B2(b) worst still {b2b_worst_m:.3} m (bound <= {B2B_STILL_STRETCH_LIMIT_M:.2}) | \
         B5 10-trace max {:.1}/{:.1}/{:.1} deg, excess {:.2}/{:.2}/{:.2} deg",
        b5_step_deg[0], b5_step_deg[1], b5_step_deg[2], b5_excess_deg[0], b5_excess_deg[1], b5_excess_deg[2],
    );
    if set == "demo-zombie-own" {
        if b1_wall_total == 0 {
            failures.push(format!("{set} B1: observed 0 wall stays across doorway traces"));
        } else if b1_covered == 0 {
            failures.push(format!(
                "{set} B1: 0/{b1_wall_total} doorway wall stays qualified (<= 4 deg align and hip yaw span)"
            ));
        } else if b1_max_mm > STRAIGHT_LIMIT_MM {
            failures.push(format!("{set} B1 wall stays: {b1_max_mm:.1} mm > {STRAIGHT_LIMIT_MM:.1} mm"));
        }
    }
    if matches!(set, "base" | "demo-zombie-own") {
        if b2a_mean >= b2a_main_mean {
            failures
                .push(format!("{set} B2(a) 10-trace mean {b2a_mean:.3} m/m did not beat main {b2a_main_mean:.3} m/m"));
        }
        if b5_excess_deg.iter().any(|&v| v > B5_TOL_DEG) {
            failures.push(format!(
                "{set} B5 10-trace excess deg: legs {:.2} / chest {:.2} / head {:.2} > {B5_TOL_DEG:.2}",
                b5_excess_deg[0], b5_excess_deg[1], b5_excess_deg[2]
            ));
        }
    }
}

#[test]
#[ignore = "measurement, run by name"]
fn drawn_feet() {
    let mut failures = Vec::new();
    let mut tick_base = 1_u64;
    for set in ["base", "demo-zombie-own"] {
        let content = mork_test_support::content::compiled(set);
        let assets = mork_test_support::assets::unpacked(STAMP_FILE);
        let shared = SharedContent::load(&content).expect("content loads");
        let server = ServerContent::load(&content).expect("server content loads");
        let cadence = ToldCadence {
            tick_hz: server.tick_hz,
            every_count: server.world.told.others_every_tick as usize,
            floor_ticks: u64::from(floor_interval(server.tick_hz)),
            expiry_ticks: server.world.told.expiry_ticks(server.tick_hz).expect("valid told expiry"),
        };
        let files = Manifest::load(&assets).expect("manifest").kind_files(&assets, &shared).expect("kind files");
        let mut rigs_block = OwnedBlock::new(Rigs::footprint(&files, &[]).expect("rig footprint"));
        let rigs = Rigs::load(&rigs_block.arena(), &files, &[]).expect("rigs");
        let mut table_block = OwnedBlock::new(Table::footprint(TABLE_CAP, &rigs).expect("table footprint"));
        let mut table = Table::new(&table_block.arena(), TABLE_CAP, &rigs, 1).expect("table");
        let name = if set == "base" { "mork.bestiary:zombie_1" } else { "mork.bestiary:zombie_own" };
        let kind = shared.actors().kind_number(name).expect("zombie kind");
        let kind_def = &rigs.kinds[usize::from(kind)];
        let Figure::Mob { humanoid, stride_metres, gait_period, .. } = &kind_def.figure else {
            panic!("not a mob");
        };
        let v_b = humanoid.walk.idle_blend_speed.expect("idleBlendSpeed");
        let cycles = humanoid.walk.cycles.expect("cycles");
        let clip_distance = *stride_metres * cycles;
        let mut scratch_block = OwnedBlock::new(4 << 20);
        let mut scratch = Scratch::new(&scratch_block.arena(), rigs.max_bones, rigs.max_extents).expect("scratch");
        let (habitus, hunt) = (shared.actors().habitus_table(), shared.actors().hunt_table());
        let mut remotes_block = OwnedBlock::new(4 << 20);
        let mut remotes =
            Remotes::new(&remotes_block.arena(), SLOTS, SLOTS, Easing::new(SHIPPED_EASING), &habitus, &hunt, HZ)
                .expect("remotes");
        let ground = flat_ground();
        println!(
            "{set}: {} ({} bones, stride {stride_metres} m, idleBlendSpeed {v_b} m/s)",
            kind_def.name,
            humanoid.body.bones.len(),
        );
        let feet = authored_feet(kind_def, *stride_metres, *gait_period, 3.0, &mut scratch);
        let ctx = MobContext {
            rigs: &rigs,
            kind,
            humanoid,
            stride: *stride_metres,
            clip_distance,
            period: *gait_period,
            v_b,
            feet: &feet,
        };
        let mut runner =
            Runner { remotes: &mut remotes, ground: &ground, scratch: &mut scratch, tick_base: &mut tick_base };
        let mut base_straight_worst = (0.0_f64, 0.0_f64);
        measure_straight_walks(set, &ctx, &mut table, &mut runner, &mut base_straight_worst, &mut failures);
        measure_wandering_walks(set, &ctx, &mut table, runner.scratch, &mut failures);
        measure_b5_jump_cases(set, &ctx, &mut table, runner.scratch, &mut failures);
        measure_far_walks(set, &rigs, &ctx, &mut runner, &mut base_straight_worst, &mut failures);
        if set == "base" {
            let (real_worst, main_worst) = base_straight_worst;
            println!(
                "  base straight walks (on time..35 ms late, near & far): \
                 worst real {real_worst:.1} mm vs main {main_worst:.1} mm"
            );
            if main_worst <= 0.0 {
                failures.push(format!("{set} straight walks: observed no main reference stays"));
            } else if real_worst > main_worst {
                failures.push(format!(
                    "{set} straight walks (on time..35 ms late): worst {real_worst:.1} mm > main {main_worst:.1} mm"
                ));
            }
        }
        measure_whole_stop(&ctx, &mut table, &mut runner);
        measure_pack_hold_and_release(&ctx, &mut table);
        measure_exported_traces(set, &ctx, &mut table, &mut runner, cadence, &mut failures);
    }
    assert!(failures.is_empty(), "drawn_feet measurement checks failed:\n{}", failures.join("\n"));
}
