//! Client prediction over faceted ground: verifies zero visible corrections against the server's
//! own `facets::step_actor` and `build::plan_faceted` across a slope, a crest, a road's edge, and
//! a dug pit, plus cold/unready fallback without cube fallback, ladder rung/ray reach residency,
//! and `REPLAY_SWEEPS` exhaustion recovery.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "small test coordinates and tick counts"
)]

mod edits;
mod roofs;

use crate::actors::position::MorkPosition;
use crate::protocol::ChunkVersions;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::build::{Build, Look, plan_faceted};
use crate::content::tests_support::base_shared;
use crate::movement::facets::{
    self, Axis, BodyBox, CELL_VOXELS, Cells, ChunkGround, Ground, Limit, METRE, NODES_A_SIDE, Reach, step_actor,
};
use crate::movement::{ActorState, MoveInput};
use crate::protocol::{BUILD_OUTCOME_REPEATS, BuildOutcome, told_position};
use crate::world::ColumnPos;
use crate::world::block::{AIR, Facing, MorkBlockId, MorkBlockTable};
use crate::world::chunk::Blocks;
use crate::world::coords::{CHUNK_EDGE_METRES, EDGE, VOXEL_METRES, local_xyz};
use crate::world::ground;
use crate::world::plants::{ColumnPlants, Plant, PlantKind, PlantRules, PlantShape};
use crate::world::voxel::{PLAYER_WORK, Voxel};

const TICK_HZ: u32 = 30;
const DT: f32 = 1.0 / TICK_HZ as f32;
const STALE: u32 = 8;
const START_TICK: u64 = 100;
const EAST: u16 = 16_384;
const SOUTH_EAST: u16 = 8_192;

fn player_habitus() -> MorkHabitus {
    let kinds = &base_shared().actors.kinds;
    kinds.iter().find(|(id, _)| id.ends_with("player")).expect("player kind in base set").1.habitus
}

fn zombie_habitus() -> MorkHabitus {
    let kinds = &base_shared().actors.kinds;
    kinds.iter().find(|(id, _)| id.ends_with("zombie_1")).expect("zombie_1 kind in base set").1.habitus
}

fn rules(habitus: &MorkHabitus) -> Rules<'_> {
    Rules { habitus, step_seconds: DT, stale_after_ticks: STALE }
}

/// Faceted world of resident `(ChunkGround, Blocks)` chunks built from a depth field in voxel
/// coordinates (`depth > 0` is solid).
#[derive(Clone)]
pub(super) struct FacetScene {
    table: MorkBlockTable,
    stone: MorkBlockId,
    chunks: BTreeMap<ChunkPos, (ChunkGround, Box<Blocks>)>,
    /// Chunks whose `ChunkGround` is withheld (simulating cold/unready faceted chunks).
    cold_ground: BTreeSet<ChunkPos>,
    /// Chunks reported as `Collision::Unready` / `ChunkHeld::Loading`.
    unready_chunks: BTreeSet<ChunkPos>,
    version: BTreeMap<ChunkPos, u32>,
    /// Authoritative edits queued ahead of resident `ChunkGround` marks (`c2-review.md` point 2).
    queued_edits: BTreeMap<(i32, i32, i32), Voxel>,
    /// Optional finite free shown-slot pool (`c2-review.md` point 3); `None` means unlimited.
    free_shown_slots: Option<usize>,
    /// Chunks that already hold a shown slot in this scene.
    shown_chunks: BTreeSet<ChunkPos>,
    /// Optional standing-plant rules and per-column plants/cold overrides for commit 3a tests.
    plant_rules: Option<PlantRules>,
    plant_columns: BTreeMap<ColumnPos, ColumnPlants>,
    cold_plant_columns: BTreeSet<ColumnPos>,
    plant_column_calls: Cell<u32>,
    gap: Cell<bool>,
    /// The steepest ground walked up in this world.
    walk: Limit,
    /// Another actor of the told set, and whether that set may have left one out.
    pub(super) bystander: Option<(MorkHabitus, ActorState)>,
    pub(super) incomplete: bool,
}

impl FacetScene {
    fn from_field(low: [i32; 3], high: [i32; 3], field: impl Fn([f64; 3]) -> f64) -> Self {
        let shared = base_shared();
        let table = shared.table();
        let stone = (1..table.kinds as u16)
            .find(|&id| table.solid(id) && table.placeable(id))
            .expect("base pack has a solid placeable block");
        let mut chunks = BTreeMap::new();
        let mut version = BTreeMap::new();
        let edge_i = EDGE as i32;
        let cell_v = CELL_VOXELS as i32;
        for cx in low[0]..=high[0] {
            for cy in low[1]..=high[1] {
                for cz in low[2]..=high[2] {
                    let pos = ChunkPos::new(cx, cy, cz);
                    let mut nodes = [0_i16; facets::NODES];
                    for ny in 0..NODES_A_SIDE {
                        for nz in 0..NODES_A_SIDE {
                            for nx in 0..NODES_A_SIDE {
                                let vx = f64::from(cx * edge_i + nx as i32 * cell_v);
                                let vy = f64::from(cy * edge_i + ny as i32 * cell_v);
                                let vz = f64::from(cz * edge_i + nz as i32 * cell_v);
                                let depth = field([vx, vy, vz]);
                                let q = (depth * 256.0).floor().clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
                                nodes[(ny * NODES_A_SIDE + nz) * NODES_A_SIDE + nx] = q;
                            }
                        }
                    }
                    let mut blocks = Box::new([Voxel::bare(AIR).expect("air"); EDGE * EDGE * EDGE]);
                    let mut cg = ChunkGround::new(nodes);
                    for (idx, slot) in blocks.iter_mut().enumerate() {
                        let (lx, ly, lz) = local_xyz(idx);
                        let vx = f64::from(cx * edge_i + lx as i32) + 0.5;
                        let vy = f64::from(cy * edge_i + ly as i32) + 0.5;
                        let vz = f64::from(cz * edge_i + lz as i32) + 0.5;
                        let voxel = if field([vx, vy, vz]) > 0.0 {
                            Voxel::bare(stone).expect("natural stone")
                        } else {
                            Voxel::bare(AIR).expect("natural air")
                        };
                        *slot = voxel;
                        cg.set_mark([lx, ly, lz], ground::voxel_mark(voxel, &table));
                    }
                    chunks.insert(pos, (cg, blocks));
                    version.insert(pos, 1);
                }
            }
        }
        Self {
            table,
            stone,
            chunks,
            cold_ground: BTreeSet::new(),
            unready_chunks: BTreeSet::new(),
            version,
            queued_edits: BTreeMap::new(),
            free_shown_slots: None,
            shown_chunks: BTreeSet::new(),
            plant_rules: None,
            plant_columns: BTreeMap::new(),
            cold_plant_columns: BTreeSet::new(),
            plant_column_calls: Cell::new(0),
            gap: Cell::new(false),
            walk: Limit::FIFTY_DEGREES,
            bystander: None,
            incomplete: false,
        }
    }

    pub(super) fn from_height(low: [i32; 3], high: [i32; 3], height: impl Fn(f64, f64) -> f64) -> Self {
        Self::from_field(low, high, |[x, y, z]| height(x, z) - y)
    }

    /// Applies one authoritative edit (both voxel and `ChunkGround` mark) and bumps chunk version.
    fn apply_edit(&mut self, at: VoxelPos, voxel: Voxel) -> u32 {
        let pos = at.chunk();
        let (cg, blocks) = self.chunks.get_mut(&pos).expect("edited chunk exists");
        blocks[at.index()] = voxel;
        let (lx, ly, lz) = local_xyz(at.index());
        cg.set_mark([lx, ly, lz], ground::voxel_mark(voxel, &self.table));
        let ver = self.version.entry(pos).or_insert(1);
        *ver += 1;
        *ver
    }

    /// Drops a standing actor from `from` (metres) straight onto the faceted surface below.
    pub(super) fn stand_at(&self, habitus: &MorkHabitus, from: [f32; 3]) -> ActorState {
        let mut cells = Cells::new(self.walk);
        let start = MorkPosition::default().moved(from).expect("valid start");
        let body = BodyBox::new(habitus.radius, habitus.height).at(facets::feet_of(&start));
        let mut bounds = body;
        bounds.low[1] -= 8 * METRE;
        cells
            .gather(self, ChunkPos::new(start.chunk[0], start.chunk[1], start.chunk[2]), &bounds)
            .expect("gather stand");
        assert!(!cells.overlaps(&body), "start {from:?} overlaps ground");
        let radius = (body.high[0] - body.low[0]) / 2;
        let sweep = cells.sweep_actor(&body, radius, Axis::Y, -8 * METRE);
        assert!(sweep.met.is_some(), "no ground under {from:?}");
        let pos = start.moved([0.0, sweep.moved as f32 / METRE as f32, 0.0]).expect("landed position");
        ActorState { position: pos, grounded: true, ..ActorState::default() }
    }
}

impl Solids for FacetScene {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        let at = VoxelPos::new(voxel[0], voxel[1], voxel[2]);
        if self.unready_chunks.contains(&at.chunk()) {
            self.gap.set(true);
            return true;
        }
        self.chunks.get(&at.chunk()).is_some_and(|(_, blocks)| self.table.solid(blocks[at.index()].block()))
    }
}

impl Ladders for FacetScene {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        let at = VoxelPos::new(voxel[0], voxel[1], voxel[2]);
        if self.unready_chunks.contains(&at.chunk()) {
            self.gap.set(true);
            return None;
        }
        self.chunks.get(&at.chunk()).and_then(|(_, blocks)| self.table.ladder(blocks[at.index()].block()))
    }
}

impl Ground for FacetScene {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        if self.cold_ground.contains(&at) || self.unready_chunks.contains(&at) {
            return None;
        }
        self.chunks.get(&at).map(|(cg, _)| cg)
    }

    fn plant_rules(&self) -> Option<&PlantRules> {
        self.plant_rules.as_ref()
    }

    fn plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
        self.plant_column_calls.set(self.plant_column_calls.get() + 1);
        if self.cold_plant_columns.contains(&at) {
            return None;
        }
        Some(self.plant_columns.get(&at).copied().unwrap_or(ColumnPlants::EMPTY))
    }
}

impl Terrain for FacetScene {
    fn gap(&self) -> bool {
        self.gap.get()
    }

    fn clear_gap(&self) {
        self.gap.set(false);
    }

    fn note_gap(&self) {
        self.gap.set(true);
    }

    fn walk_limit(&self) -> Option<facets::Limit> {
        Some(self.walk)
    }

    fn table(&self) -> &MorkBlockTable {
        &self.table
    }

    fn collision(&self, at: VoxelPos) -> Collision {
        if !at.chunk().in_world() {
            return Collision::Outside;
        }
        if self.unready_chunks.contains(&at.chunk()) {
            return Collision::Unready;
        }
        if let Some(&queued) = self.queued_edits.get(&(at.x, at.y, at.z)) {
            return Collision::Voxel(queued);
        }
        self.chunks.get(&at.chunk()).map_or(Collision::Unready, |(_, blocks)| Collision::Voxel(blocks[at.index()]))
    }

    fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        if self.unready_chunks.contains(&at.chunk()) {
            return None;
        }
        if let Some(&queued) = self.queued_edits.get(&(at.x, at.y, at.z)) {
            return Some(queued);
        }
        self.chunks.get(&at.chunk()).map(|(_, blocks)| blocks[at.index()])
    }

    fn chunk_held(&self, chunk: ChunkPos) -> ChunkHeld {
        if self.unready_chunks.contains(&chunk) {
            return ChunkHeld::Loading;
        }
        self.version.get(&chunk).copied().map_or(ChunkHeld::Absent, ChunkHeld::Resident)
    }

    fn heard_version(&self, chunk: ChunkPos) -> Option<u32> {
        if self.unready_chunks.contains(&chunk) {
            return None;
        }
        self.version.get(&chunk).copied()
    }

    fn has_shown_slot(&self, chunk: ChunkPos) -> bool {
        self.has_shown_slots(&[chunk])
    }

    fn has_shown_slots(&self, chunks: &[ChunkPos]) -> bool {
        let Some(free) = self.free_shown_slots else {
            return true;
        };
        let mut needed = 0usize;
        for (i, &c) in chunks.iter().enumerate() {
            if !chunks[..i].contains(&c) && !self.shown_chunks.contains(&c) {
                needed += 1;
            }
        }
        needed <= free
    }

    fn chunk_ground(&self, chunk: ChunkPos) -> Option<&ChunkGround> {
        <Self as Ground>::chunk(self, chunk)
    }

    fn plant_rules(&self) -> Option<&PlantRules> {
        <Self as Ground>::plant_rules(self)
    }

    fn plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
        <Self as Ground>::plant_column(self, at)
    }

    fn for_each_queued_edit(&self, _include_loose: bool, visit: &mut dyn FnMut(VoxelPos)) {
        for &(x, y, z) in self.queued_edits.keys() {
            visit(VoxelPos::new(x, y, z));
        }
    }
}

impl Crowd for FacetScene {
    fn others(&self) -> impl Iterator<Item = Other<'_>> {
        self.bystander.iter().map(|(habitus, state)| Other { habitus, state, silent_ticks: 0 })
    }

    fn told_incomplete(&self) -> bool {
        self.incomplete
    }
}

struct InFlightOutcome {
    outcome: BuildOutcome,
    edits: Vec<(VoxelPos, Voxel)>,
}

struct InFlightFrame {
    arrive: u64,
    base: Base,
    outcomes: Vec<InFlightOutcome>,
}

/// Runs a client-server lockstep simulation with `lead` ticks of input lead and `delay` ticks of
/// server-to-client snapshot/edit lag, verifying zero prediction corrections on faceted ground.
struct Harness {
    habitus: MorkHabitus,
    reach: Reach,
    server: FacetScene,
    client: FacetScene,
    server_cells: Box<Cells>,
    server_state: ActorState,
    server_held: Held,
    server_applied: u32,
    predictor: Predictor,
    queue: Vec<Sent>,
    frames: Vec<InFlightFrame>,
    next_seq: u32,
    lead: u64,
    delay: u64,
}

impl Harness {
    fn new(scene: FacetScene, start: ActorState, habitus: MorkHabitus, lead: u64, delay: u64) -> Self {
        let walk = scene.walk;
        let mut predictor = Predictor::new();
        predictor.begin_world(16, &scene.table);
        let base = Base {
            tick: START_TICK,
            state: start,
            held: Held::default(),
            applied_seq: 0,
            refused_seq: 0,
            stalled_seq: 0,
        };
        let shown = predictor.rebase(&base, START_TICK, &rules(&habitus), &scene);
        assert_eq!(shown, Shown::Predicted(start), "seed rebase matches start");
        Self {
            reach: Reach::of(&habitus, TICK_HZ, walk),
            habitus,
            client: scene.clone(),
            server: scene,
            server_cells: Box::new(Cells::new(walk)),
            server_state: start,
            server_held: Held::default(),
            server_applied: 0,
            predictor,
            queue: Vec::new(),
            frames: Vec::new(),
            next_seq: 1,
            lead,
            delay,
        }
    }

    fn step_tick(&mut self, tick: u64, input: MoveInput, build: Option<Build>) -> ActorState {
        let r = rules(&self.habitus);
        // 1. Client records and sends an input stamped `lead` ticks ahead.
        let sent = Sent { seq: self.next_seq, stamp: tick + self.lead, input, build };
        self.next_seq += 1;
        self.predictor.record(sent);
        self.queue.push(sent);

        // 2. Client extends its prediction to the new horizon before any delayed frame arrives.
        let extended = self.predictor.extend(sent.stamp, &r, &self.client);
        assert!(matches!(extended, Some(Shown::Predicted(_))), "tick {tick}: extend stayed predicted");

        // 3. Server steps `tick` using the exact same `applied_at`, `plan_faceted`, and `step_actor`.
        let waiting = self.queue.iter().map(|s| (s.stamp, s.keeps_place()));
        let taken = applied_at(waiting, tick);
        let mut outcomes = Vec::new();
        let intent = if taken > 0 {
            let last = self.queue[taken - 1];
            self.queue.drain(..taken);
            self.server_applied = last.seq;
            let applied = self.server_held.apply(last.input);
            if let Some(b) = last.build {
                let told = ActorState { position: told_position(&self.server_state.position), ..self.server_state };
                let read = |at: VoxelPos| self.server.voxel(at);
                let standing = std::iter::once((&self.habitus, &self.server_state));
                match plan_faceted(&self.habitus, self.server.table(), b, &told, &self.server, read, standing) {
                    Ok(plan) => {
                        let mut applied_edits = Vec::new();
                        let mut primary_ver = 0;
                        for edit in plan.iter() {
                            let ver = self.server.apply_edit(edit.at, edit.voxel);
                            if edit.at.chunk() == b.at().chunk() {
                                primary_ver = ver;
                            }
                            applied_edits.push((edit.at, edit.voxel));
                        }
                        outcomes.push(InFlightOutcome {
                            outcome: BuildOutcome::Landed {
                                seq: last.seq,
                                version: primary_ver,
                                others: ChunkVersions::NONE,
                            },
                            edits: applied_edits,
                        });
                    }
                    Err(reason) => {
                        outcomes.push(InFlightOutcome {
                            outcome: BuildOutcome::Denied { seq: last.seq, reason },
                            edits: Vec::new(),
                        });
                    }
                }
            }
            applied
        } else {
            self.server_held.go_quiet(STALE);
            self.server_held.intent()
        };
        self.server_state =
            step_actor(&mut self.server_cells, &self.reach, &self.server_state, intent, &self.server).state;
        let base = Base {
            tick,
            state: self.server_state,
            held: self.server_held,
            applied_seq: self.server_applied,
            refused_seq: 0,
            stalled_seq: 0,
        };
        self.frames.push(InFlightFrame { arrive: tick + self.delay, base, outcomes });

        // 4. Deliver any server frames whose latency has elapsed.
        while self.frames.first().is_some_and(|frame| frame.arrive <= tick) {
            let frame = self.frames.remove(0);
            for item in frame.outcomes {
                for (at, voxel) in item.edits {
                    let _ = self.client.apply_edit(at, voxel);
                }
                let _ = self.predictor.on_build_outcome(item.outcome);
            }
            let rebased = self.predictor.rebase(&frame.base, sent.stamp, &r, &self.client);
            assert!(matches!(rebased, Shown::Predicted(_)), "tick {tick}: rebase stayed predicted, got {rebased:?}");
        }

        let Shown::Predicted(pose) =
            self.predictor.extend(sent.stamp, &r, &self.client).expect("live cursor after tick")
        else {
            panic!("expected predicted pose at tick {tick}");
        };
        pose
    }

    fn drain_frames(&mut self, mut tick: u64) {
        let r = rules(&self.habitus);
        while !self.frames.is_empty() {
            tick += 1;
            while self.frames.first().is_some_and(|frame| frame.arrive <= tick) {
                let frame = self.frames.remove(0);
                for item in frame.outcomes {
                    for (at, voxel) in item.edits {
                        let _ = self.client.apply_edit(at, voxel);
                    }
                    let _ = self.predictor.on_build_outcome(item.outcome);
                }
                let horizon = self.predictor.horizon().unwrap_or(frame.base.tick);
                let _ = self.predictor.rebase(&frame.base, horizon, &r, &self.client);
            }
        }
    }
}

fn metres_y(pos: &MorkPosition) -> f32 {
    MorkPosition::default().to(pos)[1]
}

fn metres_x(pos: &MorkPosition) -> f32 {
    MorkPosition::default().to(pos)[0]
}

fn assert_zero_corrections(label: &str, predictor: &Predictor) {
    let counts = predictor.counts();
    assert!(counts.comparable > 0, "{label}: expected comparable replays, got {counts:?}");
    assert_eq!(counts.corrections, 0, "{label}: unexpected position corrections: {counts:?}");
    assert_eq!(counts.corrections_on_wire, 0, "{label}: unexpected wire corrections: {counts:?}");
    assert_eq!(counts.state_corrections, 0, "{label}: unexpected state corrections: {counts:?}");
    assert_eq!(counts.stalls, 0, "{label}: unexpected stalls: {counts:?}");
}

/// Over the refilled pit of [`run_dug_pit_scenario`], on foot and then by a jump, so that nothing but the fill holds
/// the feet up; the last tick stepped.
fn cross_the_refill(h: &mut Harness, mut tick: u64, mut pose: ActorState, surface_y: f32) -> u64 {
    let east = MoveInput { forward: 127, yaw: EAST, ..MoveInput::neutral() };
    let step = |h: &mut Harness, tick: &mut u64, input| {
        *tick += 1;
        h.step_tick(*tick, input, None)
    };
    let borne = |pose: &ActorState| {
        let at = MorkPosition::default().to(&pose.position);
        assert!(pose.grounded && at[1] >= surface_y - 0.02, "not borne by the fill at {at:?}");
    };

    // Across, to past the far side of the pit.
    for _ in 0..30 {
        if metres_x(&pose.position) > 7.35 {
            break;
        }
        pose = step(h, &mut tick, east);
        borne(&pose);
    }
    assert!(metres_x(&pose.position) > 7.35, "walks past the pit: x={}", metres_x(&pose.position));

    // A body no wider than a voxel, to stand over the middle of each of the four on that voxel alone, then to the middle
    // of them all.
    for _ in 0..8 {
        pose = step(h, &mut tick, MoveInput::neutral());
    }
    let wide = h.habitus;
    let narrow = MorkHabitus { radius: 0.2, ..wide };
    (h.habitus, h.reach) = (narrow, Reach::of(&narrow, TICK_HZ, Limit::FIFTY_DEGREES));
    for [x, z] in [[6.75, 5.75], [6.25, 5.75], [6.25, 6.25], [6.75, 6.25], [6.5, 6.0]] {
        let off = |pose: &ActorState| {
            let at = MorkPosition::default().to(&pose.position);
            [x - at[0], z - at[2]]
        };
        for _ in 0..60 {
            let [dx, dz] = off(&pose);
            if dx.hypot(dz) < 0.04 {
                break;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a turn and a stick's throw
            let input = MoveInput {
                yaw: ((dx.atan2(dz) / std::f32::consts::TAU).rem_euclid(1.0) * 65_536.0) as u32 as u16,
                forward: (dx.hypot(dz) * 200.0).clamp(15.0, 60.0) as i8,
                ..MoveInput::neutral()
            };
            pose = step(h, &mut tick, input);
            borne(&pose);
        }
        for _ in 0..8 {
            pose = step(h, &mut tick, MoveInput::neutral());
            borne(&pose);
        }
        let [dx, dz] = off(&pose);
        assert!(dx.abs() < 0.05 && dz.abs() < 0.05, "stands over ({x}, {z}), off by ({dx}, {dz})");
    }

    // The player's own body again, and a jump from the middle of the fill.
    (h.habitus, h.reach) = (wide, Reach::of(&wide, TICK_HZ, Limit::FIFTY_DEGREES));
    let mut peak = surface_y;
    let jump = MoveInput { jump: true, ..MoveInput::neutral() };
    for input in std::iter::once(jump).chain(std::iter::repeat_n(MoveInput::neutral(), 30)) {
        pose = step(h, &mut tick, input);
        peak = peak.max(metres_y(&pose.position));
    }
    assert!(peak > surface_y + 0.5, "jumps from the fill: {peak}");
    borne(&pose);
    tick
}

fn run_dug_pit_scenario(habitus: MorkHabitus, chunk_low: [i32; 3], chunk_high: [i32; 3]) {
    let pit_world = FacetScene::from_height(chunk_low, chunk_high, |_, _| 8.0);
    let start = pit_world.stand_at(&habitus, [5.0, 10.0, 6.0]);
    let surface_y = metres_y(&start.position);
    let mut h = Harness::new(pit_world, start, habitus, 4, 2);

    let look_at = |pose: &ActorState, target: [f32; 3]| {
        let feet = MorkPosition::default().to(&pose.position);
        let eye = [feet[0], feet[1] + habitus.eye_height, feet[2]];
        Look::along([target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]]).expect("valid look")
    };

    // Dig a 2x2 pit ahead of the player: voxels (12..=13, 7, 11..=12), spanning x=[6.0,7.0], z=[5.5,6.5].
    let pit_voxels =
        [VoxelPos::new(12, 7, 11), VoxelPos::new(12, 7, 12), VoxelPos::new(13, 7, 11), VoxelPos::new(13, 7, 12)];
    let mut cur_pose = start;
    for (idx, &v) in pit_voxels.iter().enumerate() {
        let target =
            [(v.x as f32 + 0.5) * VOXEL_METRES, (v.y as f32 + 0.9) * VOXEL_METRES, (v.z as f32 + 0.5) * VOXEL_METRES];
        let look = look_at(&cur_pose, target);
        let aim = h.predictor.aim(&habitus, look, &h.server_state, &h.client).expect("aim hits pit voxel");
        assert_eq!(aim.hit, v, "aim hits expected pit voxel {v:?}");
        cur_pose =
            h.step_tick(START_TICK + 1 + idx as u64, MoveInput::neutral(), Some(Build::Break { at: aim.hit, look }));
        if idx == 0 {
            let after =
                h.predictor.aim(&habitus, look, &h.server_state, &h.client).expect("aim hits floor below dug voxel");
            assert_ne!(after.hit, v, "aim reflects predicted dig immediately before server reply");
        }
    }

    // Walk East into the 2x2 dug pit and pause inside it to settle onto the 3.5 m pit floor.
    let mut lowest_y = surface_y;
    for i in 5..=22u64 {
        let input =
            if i <= 14 { MoveInput { forward: 127, yaw: EAST, ..MoveInput::neutral() } } else { MoveInput::neutral() };
        cur_pose = h.step_tick(START_TICK + i, input, None);
        lowest_y = lowest_y.min(metres_y(&cur_pose.position));
    }
    assert!(
        lowest_y < surface_y - VOXEL_METRES * 0.9,
        "player stepped down into 2x2 dug pit ({surface_y} -> {lowest_y})"
    );

    // Step West back out of the pit until cleanly on the rim near x ~ 5.45 m (clear of the pit
    // at x = 6.0 m with radius 0.3 m, yet close enough to see straight down to the pit floor).
    let mut tick = START_TICK + 22;
    // Both walks to the spot are bounded, so that a body that can't get there fails here and doesn't hang.
    for step in 0..40 {
        if metres_x(&cur_pose.position) <= 5.75 {
            break;
        }
        tick += 1;
        let input = MoveInput { forward: -127, yaw: EAST, jump: step == 0, ..MoveInput::neutral() };
        cur_pose = h.step_tick(tick, input, None);
    }
    assert!(metres_x(&cur_pose.position) <= 5.75, "never left the pit: x={}", metres_x(&cur_pose.position));
    for _ in 0..8 {
        tick += 1;
        cur_pose = h.step_tick(tick, MoveInput::neutral(), None);
    }
    for _ in 0..40 {
        if metres_x(&cur_pose.position) >= 5.35 {
            break;
        }
        tick += 1;
        cur_pose = h.step_tick(tick, MoveInput { forward: 40, yaw: EAST, ..MoveInput::neutral() }, None);
    }
    assert!(metres_x(&cur_pose.position) >= 5.35, "never got back to the rim: x={}", metres_x(&cur_pose.position));
    for _ in 0..6 {
        tick += 1;
        cur_pose = h.step_tick(tick, MoveInput::neutral(), None);
    }

    // Refill the 2x2 pit back-to-front with stone blocks using `Predictor::aim` so the near blocks
    // do not occlude the far row's pit floor.
    let refill_order = [pit_voxels[2], pit_voxels[3], pit_voxels[0], pit_voxels[1]];
    let stone = h.client.stone;
    for (idx, &v) in refill_order.iter().enumerate() {
        let floor_top =
            [(v.x as f32 + 0.5) * VOXEL_METRES, v.y as f32 * VOXEL_METRES, (v.z as f32 + 0.5) * VOXEL_METRES];
        let look = look_at(&cur_pose, floor_top);
        let aim = h.predictor.aim(&habitus, look, &h.server_state, &h.client).expect("aim hits pit floor");
        let place_at = aim.before.expect("pit offers room to place");
        assert_eq!(place_at, v, "aim before lands back in dug pit voxel {v:?} (x={})", metres_x(&cur_pose.position));
        let seq = h.next_seq;
        tick += 1;
        cur_pose = h.step_tick(tick, MoveInput::neutral(), Some(Build::Place { at: place_at, block: stone, look }));
        if idx == 0 {
            let entry = h.predictor.entry(seq);
            let after = h.predictor.aim(&habitus, look, &h.server_state, &h.client).expect("aim hits placed block");
            assert_eq!(
                after.hit, place_at,
                "aim reflects predicted place immediately (entry={entry:?}, pose={cur_pose:?})"
            );
        }
    }

    let tick = cross_the_refill(&mut h, tick, cur_pose, surface_y);
    h.drain_frames(tick);
    assert_zero_corrections("dug pit", &h.predictor);
    assert_eq!(h.predictor.build_counts().judged_landed, 8, "all 4 digs and 4 places predicted landed");
    assert_eq!(h.predictor.build_counts().mispredicted(), 0, "zero build mispredictions");
    assert_eq!(h.predictor.build_counts().rollbacks, 0, "zero build rollbacks");
}

#[test]
fn walking_jumping_digging_and_building_agree_with_server_across_slope_crest_road_and_pit() {
    let habitus = player_habitus();
    let chunk_low = [-1, 0, -1];
    let chunk_high = [1, 1, 1];

    // 1. Slope (~21.8°): walk up, jump, walk back down.
    let slope = FacetScene::from_height(chunk_low, chunk_high, |x, _| 8.0 + 0.4 * (x - 8.0));
    let start = slope.stand_at(&habitus, [4.0, 10.0, 6.0]);
    let start_y = metres_y(&start.position);
    let mut h = Harness::new(slope, start, habitus, 4, 2);
    let mut peak_y = start_y;
    for i in 1..=30u64 {
        let input = match i {
            1..=12 => MoveInput { forward: 127, yaw: EAST, jump: i == 6, ..MoveInput::neutral() },
            13..=24 => MoveInput { forward: -127, yaw: EAST, ..MoveInput::neutral() },
            _ => MoveInput::neutral(),
        };
        let pose = h.step_tick(START_TICK + i, input, None);
        peak_y = peak_y.max(metres_y(&pose.position));
    }
    h.drain_frames(START_TICK + 30);
    assert!(peak_y > start_y + 0.6, "player climbed and jumped up the slope ({start_y} -> {peak_y})");
    assert_zero_corrections("slope", &h.predictor);

    // 2. Crest (two slopes meeting at a ridge at x = 12 voxels = 6.0 m): walk up, jump over, walk down.
    let crest = FacetScene::from_height(chunk_low, chunk_high, |x, _| 10.0 - 0.35 * (x - 12.0).abs());
    let start = crest.stand_at(&habitus, [4.5, 10.0, 6.0]);
    let mut h = Harness::new(crest, start, habitus, 4, 2);
    let mut crossed = false;
    for i in 1..=30u64 {
        let input = MoveInput { forward: 127, yaw: EAST, jump: i == 10, ..MoveInput::neutral() };
        let pose = h.step_tick(START_TICK + i, input, None);
        if metres_x(&pose.position) > 6.5 {
            crossed = true;
        }
    }
    h.drain_frames(START_TICK + 30);
    assert!(crossed, "player crossed the crest");
    assert_zero_corrections("crest", &h.predictor);

    // 3. Road's edge (flat road at y = 8.5 for x <= 12 meeting a slanted bank for x > 12).
    let road =
        FacetScene::from_height(chunk_low, chunk_high, |x, _| if x <= 12.0 { 8.5 } else { 8.5 + 0.45 * (x - 12.0) });
    let start = road.stand_at(&habitus, [5.0, 10.0, 5.0]);
    let road_y = metres_y(&start.position);
    let mut h = Harness::new(road, start, habitus, 4, 2);
    let mut bank_y = road_y;
    for i in 1..=28u64 {
        let input = MoveInput { forward: 127, yaw: SOUTH_EAST, jump: i == 8, ..MoveInput::neutral() };
        let pose = h.step_tick(START_TICK + i, input, None);
        bank_y = bank_y.max(metres_y(&pose.position));
    }
    h.drain_frames(START_TICK + 28);
    assert!(bank_y > road_y + 0.4, "player walked and jumped off the road's edge onto the bank");
    assert_zero_corrections("road's edge", &h.predictor);

    // 4. Dug pit: aim, dig, walk in, jump out, refill, walk across.
    run_dug_pit_scenario(habitus, chunk_low, chunk_high);
}

/// Guards `seam-review.md` point 3: a faceted world whose chunk lacks `ChunkGround` (cold) or is
/// `Collision::Unready` never falls back to cube collision; it yields `Why::Missing` and recovers
/// once the ground arrives.
#[test]
fn cold_or_unready_chunk_on_faceted_world_falls_back_without_cube_step() {
    let habitus = player_habitus();
    let r = rules(&habitus);
    let mut scene = FacetScene::from_height([-1, 0, -1], [1, 1, 1], |x, _| 8.0 + 0.35 * (x - 8.0));
    let start = scene.stand_at(&habitus, [4.0, 10.0, 6.0]);
    let mut predictor = Predictor::new();
    predictor.begin_world(8, &MorkBlockTable::default());
    let base =
        Base { tick: START_TICK, state: start, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };
    assert_eq!(predictor.rebase(&base, START_TICK, &r, &scene), Shown::Predicted(start));

    // Withhold `ChunkGround` for the player's chunk while `Solids` / `Collision::Voxel` still
    // report resident voxels: a naive fallback to cube stepping would predict here instead of
    // stalling to `Why::Missing`.
    let origin = ChunkPos::new(0, 0, 0);
    scene.cold_ground.insert(origin);
    predictor.record(Sent {
        seq: 1,
        stamp: START_TICK + 1,
        input: MoveInput { forward: 127, yaw: EAST, ..MoveInput::neutral() },
        build: None,
    });
    assert_eq!(
        predictor.extend(START_TICK + 1, &r, &scene),
        Some(Shown::Authority(Why::Missing)),
        "cold ChunkGround must stall instead of stepping on cubes"
    );
    assert_eq!(
        predictor.rebase(&base, START_TICK + 1, &r, &scene),
        Shown::Authority(Why::Missing),
        "rebase over cold ChunkGround stalls to Why::Missing"
    );

    // Same when the chunk is marked `Collision::Unready`.
    scene.cold_ground.remove(&origin);
    scene.unready_chunks.insert(origin);
    assert_eq!(
        predictor.rebase(&base, START_TICK + 1, &r, &scene),
        Shown::Authority(Why::Missing),
        "unready chunk stalls to Why::Missing"
    );

    // Once the chunk ground arrives, prediction resumes cleanly and matches `step_actor`.
    scene.unready_chunks.remove(&origin);
    let Shown::Predicted(predicted) = predictor.rebase(&base, START_TICK + 1, &r, &scene) else {
        panic!("prediction must recover once ChunkGround is resident");
    };
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);
    let reach = Reach::of(&habitus, TICK_HZ, Limit::FIFTY_DEGREES);
    let expected =
        step_actor(&mut cells, &reach, &start, MoveInput { forward: 127, yaw: EAST, ..MoveInput::neutral() }, &scene)
            .state;
    assert_eq!(predicted, expected, "recovered prediction matches server step_actor bit-for-bit");
}

/// Guards `step5-review.md` Medium 2 + `holds_faceted_box`: a climber standing inside a loaded
/// chunk whose `BodyBox + Reach::most` stays in chunk 0, while a neighbour chunk touched only by
/// `Reach::ray` or `Reach::rungs` is cold, falls back to `Why::Missing`.
#[test]
fn cold_chunk_in_ladder_rung_or_ray_reach_stalls_faceted_replay() {
    let climber = player_habitus();
    let non_climber = zombie_habitus();
    let r_climber = rules(&climber);
    let r_zombie = rules(&non_climber);
    let reach_climber = Reach::of(&climber, TICK_HZ, Limit::FIFTY_DEGREES);
    assert!(reach_climber.ray.is_some() && reach_climber.rungs.is_some());

    // Place the actor centered vertically in chunk y=0 (`y = 4.0 m = 8 voxels`) and at an x inside
    // chunk 0 strictly beyond zombie's horizontal reach from the chunk x=1 border (`8.0 m`) while
    // still inside the climber's ladder ray (~5 m).
    let reach_zombie = Reach::of(&non_climber, TICK_HZ, Limit::FIFTY_DEGREES);
    let zombie_span =
        (BodyBox::new(non_climber.radius, non_climber.height).radius + reach_zombie.most.side[0]) as f32 / METRE as f32;
    let x = CHUNK_EDGE_METRES as f32 - zombie_span - 0.5;
    let mut scene = FacetScene::from_height([-1, -1, -1], [1, 1, 1], |_, _| 8.0);
    let start_climber = scene.stand_at(&climber, [x, 6.0, 4.0]);
    let start_zombie = scene.stand_at(&non_climber, [x, 6.0, 4.0]);
    scene.cold_ground.insert(ChunkPos::new(1, 0, 0));

    let base_climber = Base {
        tick: START_TICK,
        state: start_climber,
        held: Held::default(),
        applied_seq: 0,
        refused_seq: 0,
        stalled_seq: 0,
    };
    let mut p_climber = Predictor::new();
    p_climber.begin_world(4, &MorkBlockTable::default());
    p_climber.record(Sent { seq: 1, stamp: START_TICK + 1, input: MoveInput::neutral(), build: None });
    assert_eq!(
        p_climber.rebase(&base_climber, START_TICK + 1, &r_climber, &scene),
        Shown::Authority(Why::Missing),
        "cold chunk inside climber's ladder ray/rung reach must stall replay"
    );

    // Non-climber at the same spot has no ladder ray/rungs into chunk (1, 0, 0) and predicts cleanly.
    let base_zombie = Base { state: start_zombie, ..base_climber };
    let mut p_zombie = Predictor::new();
    p_zombie.begin_world(4, &MorkBlockTable::default());
    p_zombie.record(Sent { seq: 1, stamp: START_TICK + 1, input: MoveInput::neutral(), build: None });
    assert!(
        matches!(p_zombie.rebase(&base_zombie, START_TICK + 1, &r_zombie, &scene), Shown::Predicted(_)),
        "non-climber whose reach stays inside chunk 0 predicts cleanly"
    );

    // The rungs alone: a climber whose arms reach far to a ladder and whose eyes reach next to nothing, standing
    // where only the rungs it may take hold of lie in the cold chunk.
    let mut long_armed = climber;
    long_armed.reach = 0.1;
    long_armed.climbing.reach = 3.0;
    let rungs_only = rules(&long_armed);
    let mut walks_only = long_armed;
    walks_only.climbing.able = 0;
    let x = CHUNK_EDGE_METRES as f32 - long_armed.radius - 2.0;
    for (habitus, rules, stalls) in [(long_armed, rungs_only, true), (walks_only, rules(&walks_only), false)] {
        let state = scene.stand_at(&habitus, [x, 6.0, 4.0]);
        let base = Base { state, ..base_climber };
        let mut predictor = Predictor::new();
        predictor.begin_world(4, &MorkBlockTable::default());
        predictor.record(Sent { seq: 1, stamp: START_TICK + 1, input: MoveInput::neutral(), build: None });
        let shown = predictor.rebase(&base, START_TICK + 1, &rules, &scene);
        assert_eq!(shown == Shown::Authority(Why::Missing), stalls, "rungs {stalls}: {shown:?}");
    }
}

/// Guards `step5-review.md` Medium 1 inside `Predictor::rebase`: when a multi-tick faceted replay
/// exhausts `REPLAY_SWEEPS` (5,200), `rebase` drops the replay to `Why::Missing`, counts a stall,
/// and restores pending build judgements.
#[test]
fn exhausted_faceted_replay_budget_falls_back_to_missing() {
    // Tight roofed gully matching `cap_tests::gully_band`, where 28 ticks use up the 5,200 sweeps and 40 are sure to.
    // Include cx = -1 so all chunks in reach are resident and only `REPLAY_SWEEPS` triggers fallback.
    let gully =
        FacetScene::from_field([-1, -1, -1], [1, 2, 1], |[x, y, z]| (x + (z - 4.0).abs() - y).max(y - (x + 8.0)));
    let habitus =
        MorkHabitus { radius: 0.25, height: 3.25 - 1573.0 / METRE as f32, terminal_speed: 30.0, ..zombie_habitus() };
    let r = rules(&habitus);
    let start = ActorState {
        position: MorkPosition::default().moved([1.0, 1.500_01, 2.0]).expect("gully start"),
        grounded: true,
        ..ActorState::default()
    };
    let mut predictor = Predictor::new();
    predictor.begin_world(4, &MorkBlockTable::default());
    let base =
        Base { tick: START_TICK, state: start, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };
    assert_eq!(predictor.rebase(&base, START_TICK, &r, &gully), Shown::Predicted(start));

    let input = MoveInput { forward: 127, yaw: 12_000, ..MoveInput::neutral() };
    for seq in 1..=40u32 {
        predictor.record(Sent { seq, stamp: START_TICK + u64::from(seq), input, build: None });
    }
    let shown = predictor.rebase(&base, START_TICK + 40, &r, &gully);
    assert_eq!(shown, Shown::Authority(Why::Missing), "exhausted REPLAY_SWEEPS drops replay to Why::Missing");
    assert_eq!(predictor.counts().stalls, 1, "exhausted replay counts as a stall");

    // A short 2-tick replay afterwards works normally (Drop cleared replay_exhausted/replay_left).
    let mut short = Predictor::new();
    short.begin_world(4, &MorkBlockTable::default());
    assert_eq!(short.rebase(&base, START_TICK, &r, &gully), Shown::Predicted(start));
    for seq in 1..=2u32 {
        short.record(Sent { seq, stamp: START_TICK + u64::from(seq), input, build: None });
    }
    assert!(matches!(short.rebase(&base, START_TICK + 2, &r, &gully), Shown::Predicted(_)));
}

#[test]
fn a_prediction_stops_where_the_server_does_at_the_slope_the_world_names() {
    // Level as far as x = 6 m, then rising at 40 degrees.
    let hill = FacetScene::from_height([-1, -1, -1], [2, 2, 1], |x, _| 8.0 + (x - 12.0).max(0.0) * 0.839);
    let habitus = player_habitus();
    let east = MoveInput { forward: 127, yaw: EAST, ..MoveInput::neutral() };
    let walked_to = |walk| {
        let mut scene = hill.clone();
        scene.walk = walk;
        let start = scene.stand_at(&habitus, [4.0, 8.0, 4.0]);
        let mut h = Harness::new(scene, start, habitus, 4, 2);
        let mut pose = start;
        for tick in START_TICK + 1..=START_TICK + 75 {
            pose = h.step_tick(tick, east, None);
        }
        h.drain_frames(START_TICK + 75);
        assert_zero_corrections("hill", &h.predictor);
        metres_x(&pose.position)
    };
    let (up, stopped) =
        (walked_to(Limit::FIFTY_DEGREES), walked_to(Limit::new(21_846).expect("30 degrees, squared tangent")));
    assert!(up > 9.0, "climbs at 50 degrees: {up}");
    assert!(stopped > 5.0 && stopped < 6.5, "comes to the hill's foot at 30 and stops: {stopped}");
}

/// Builds a faceted scene where digging `(15, 15, 15)` in chunk `(0, 0, 0)` clears 3 owned
/// cross-border slivers in chunks `(1, 0, 0)`, `(0, 1, 0)`, and `(0, 0, 1)` (4 distinct chunks).
fn four_chunk_border_dig_scene() -> (FacetScene, ActorState, Look, VoxelPos) {
    // Kuhn-tet linear interpolation: corner node (16, 16, 16) = +0.25 and inner node (12, 12, 12)
    // = +2.0, all other nodes = -1.0. Thus (15, 15, 15) is filled (D = +0.47), while its +x/+y/+z
    // cross-border neighbours (16, 15, 15), (15, 16, 15), (15, 15, 16) have D_center = -0.06 and
    // corner (16, 16, 16) = +0.25, making them natural slivers owned solely by (15, 15, 15).
    let mut scene = FacetScene::from_field([-1, 0, -1], [1, 1, 1], |[x, y, z]| {
        if (x - 16.0).abs() < 0.01 && (y - 16.0).abs() < 0.01 && (z - 16.0).abs() < 0.01 {
            0.25
        } else if (x - 12.0).abs() < 0.01 && (y - 12.0).abs() < 0.01 && (z - 12.0).abs() < 0.01 {
            2.0
        } else {
            -1.0
        }
    });
    let primary = VoxelPos::new(15, 15, 15);
    // Stand on a placed platform in open air at (13..=14, 17, 15..=16) with eye at (14.96, 21.2, 15.6)
    // voxels: unobstructed lines of sight to (15, 15, 15), sliver (15, 16, 15), and chunk (1, 1, 0).
    let stone = Voxel::new(scene.stone, PLAYER_WORK).expect("stone");
    for dx in 13..=14 {
        for dz in 15..=16 {
            scene.apply_edit(VoxelPos::new(dx, 17, dz), stone);
        }
    }
    let habitus = player_habitus();
    let start = scene.stand_at(&habitus, [7.48, 9.5, 7.8]);
    let feet = MorkPosition::default().to(&start.position);
    let eye = [feet[0], feet[1] + habitus.eye_height, feet[2]];
    let aim_at = [15.1 * VOXEL_METRES, 15.2 * VOXEL_METRES, 15.1 * VOXEL_METRES];
    let look = Look::along([aim_at[0] - eye[0], aim_at[1] - eye[1], aim_at[2] - eye[2]]).expect("look");
    (scene, start, look, primary)
}

/// Collects `(chunk, voxel_count, max_landed)` written overlays from `predictor.builds()`.
fn written_overlays(predictor: &Predictor, scene: &FacetScene) -> BTreeMap<ChunkPos, (usize, u32)> {
    let mut out = BTreeMap::new();
    predictor.builds().for_each_written_chunk(
        &mut out,
        |_, chunk| scene.version.get(&chunk).copied(),
        |map, chunk, voxels, max_landed| {
            map.insert(chunk, (voxels.len(), max_landed));
        },
    );
    out
}

/// Guards C3 + `c2-review.md` point 1: a multi-voxel cross-border dig stores its complete plan on
/// the entry so movement, aiming, subsequent builds in the same replay, and overlay drawing all
/// agree; an aborted replay restores the whole plan; and late confirmation, refusal, and expiry
/// (when no server answer ever arrives) each retire every voxel of the plan cleanly.
#[test]
fn whole_plan_persists_across_replay_aim_abort_late_confirmation_refusal_and_expiry() {
    let habitus = player_habitus();
    let r = rules(&habitus);
    let (mut scene, start, look, primary) = four_chunk_border_dig_scene();
    let base =
        Base { tick: START_TICK, state: start, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };

    // Verify the geometry produces a 4-chunk plan: primary + 3 cross-border slivers.
    let told = ActorState { position: told_position(&start.position), ..start };
    let expected_plan = plan_faceted(
        &habitus,
        scene.table(),
        Build::Break { at: primary, look },
        &told,
        &scene,
        |at| scene.voxel(at),
        std::iter::once((&habitus, &start)),
    )
    .expect("4-chunk dig plan");
    let slivers: Vec<VoxelPos> = expected_plan.iter().map(|e| e.at).filter(|&at| at != primary).collect();
    let distinct_chunks: BTreeSet<ChunkPos> = expected_plan.iter().map(|e| e.at.chunk()).collect();
    assert_eq!(distinct_chunks.len(), 4, "dig spans 4 distinct chunks: {expected_plan:?}");
    let sliver = VoxelPos::new(15, 16, 15);
    assert!(slivers.contains(&sliver), "cross-border sliver {sliver:?} in plan: {slivers:?}");

    let mut predictor = Predictor::new();
    predictor.begin_world(16, &MorkBlockTable::default());
    assert_eq!(predictor.rebase(&base, START_TICK, &r, &scene), Shown::Predicted(start));

    // Tick 1: dig primary (4 chunks). Tick 2 (same replay): dig one of the cleared slivers -> must
    // see it already cleared (`Denied::Empty`) because `Overlaid` reads all plan voxels!
    let feet = MorkPosition::default().to(&start.position);
    let eye = [feet[0], feet[1] + habitus.eye_height, feet[2]];
    let sliver_look =
        Look::along([15.9 * VOXEL_METRES - eye[0], 16.05 * VOXEL_METRES - eye[1], 15.9 * VOXEL_METRES - eye[2]])
            .expect("sliver look");
    assert_eq!(
        predictor.aim(&habitus, sliver_look, &start, &scene).map(|a| a.hit),
        Some(sliver),
        "before digging primary, aiming at the cross-border sliver hits it"
    );
    predictor.record(Sent {
        seq: 1,
        stamp: START_TICK + 1,
        input: MoveInput::neutral(),
        build: Some(Build::Break { at: primary, look }),
    });
    predictor.record(Sent {
        seq: 2,
        stamp: START_TICK + 2,
        input: MoveInput::neutral(),
        build: Some(Build::Break { at: sliver, look: sliver_look }),
    });
    assert!(matches!(predictor.rebase(&base, START_TICK + 2, &r, &scene), Shown::Predicted(_)));
    assert_eq!(predictor.entry(1).and_then(|e| e.judgement), Some(Judgement::Landed));
    assert_eq!(
        predictor.entry(2).and_then(|e| e.judgement),
        Some(Judgement::Denied(crate::build::Denied::Empty)),
        "second build in same replay sees sliver already cleared by first build's whole plan"
    );

    // Subsequent `extend` and `aim` still see every secondary sliver cleared (never reappearing).
    assert!(matches!(predictor.extend(START_TICK + 3, &r, &scene), Some(Shown::Predicted(_))));
    assert!(
        predictor.aim(&habitus, sliver_look, &start, &scene).is_none_or(|a| a.hit != sliver),
        "aim after extend does not re-hit cleared cross-border sliver"
    );
    let overlays = written_overlays(&predictor, &scene);
    assert_eq!(overlays.len(), 4, "drawing overlays cover all 4 touched chunks: {overlays:?}");
    for &c in &distinct_chunks {
        assert_eq!(overlays[&c].1, 0, "pending entry sets no max_landed yet");
    }

    // Abort a replay over a cold chunk -> `restore_pending` must keep the whole 4-chunk plan.
    let cold = ChunkPos::new(1, 0, 0);
    scene.cold_ground.insert(cold);
    assert_eq!(predictor.rebase(&base, START_TICK + 3, &r, &scene), Shown::Authority(Why::Missing));
    scene.cold_ground.remove(&cold);
    assert_eq!(written_overlays(&predictor, &scene).len(), 4, "aborted replay keeps all 4 chunks of the pending plan");
    assert!(
        predictor.aim(&habitus, sliver_look, &start, &scene).is_none_or(|a| a.hit != sliver),
        "aim after aborted replay still sees cleared sliver"
    );

    // Late server confirmation: a frame covers seq 1 & 2, and their outcomes come only after the frame
    // `BUILD_OUTCOME_REPEATS` ticks on. The server sends an outcome while its age is below that many ticks; the
    // predictor holds the plan for one tick more on purpose, for frames that come out of order.
    for late in 0..=u64::from(BUILD_OUTCOME_REPEATS) {
        let covered = Base { tick: START_TICK + 6 + late, applied_seq: 2, ..base };
        assert!(matches!(predictor.rebase(&covered, covered.tick, &r, &scene), Shown::Predicted(_)));
        assert_eq!(written_overlays(&predictor, &scene).len(), 4, "{late} frames on, all 4 chunks still written");
    }
    let _ = predictor.on_build_outcome(BuildOutcome::Denied { seq: 2, reason: crate::build::Denied::Empty });
    let primary_ver = scene.version[&primary.chunk()] + 1;
    let _ =
        predictor.on_build_outcome(BuildOutcome::Landed { seq: 1, version: primary_ver, others: ChunkVersions::NONE });
    let landed_overlays = written_overlays(&predictor, &scene);
    assert_eq!(landed_overlays.len(), 4, "Landed entry keeps all 4 chunks until primary version arrives");
    assert_eq!(landed_overlays[&primary.chunk()].1, primary_ver, "primary chunk carries landed version");
    for &c in &distinct_chunks {
        if c != primary.chunk() {
            assert_eq!(landed_overlays[&c].1, 0, "neighbour chunk {c:?} gets max_landed == 0");
        }
    }
    // Resident catches up on all 4 chunks -> `leave` retires entry 1 and clears all 4 chunks.
    for edit in expected_plan.iter() {
        let _ = scene.apply_edit(edit.at, edit.voxel);
    }
    predictor.leave(|c| scene.chunk_held(c));
    assert!(written_overlays(&predictor, &scene).is_empty(), "all 4 chunks retire after primary version lands");

    // Refusal/denial and expiry (answer never comes) each clear all 4 chunks cleanly.
    assert_retired_on_refusal_and_expiry(&habitus, &r, &base, start, look, primary);
}

/// The dig over four chunks through the predictor: the outcome tells each chunk's version, and the chunks catch up
/// one a tick, the aimed one first or last. All that lags stays shown.
#[test]
fn a_landed_dig_over_four_chunks_shows_whole_while_its_chunks_catch_up_some_ticks_apart() {
    let habitus = player_habitus();
    let r = rules(&habitus);
    for aimed_first in [true, false] {
        let (mut scene, start, look, primary) = four_chunk_border_dig_scene();
        let base = Base {
            tick: START_TICK,
            state: start,
            held: Held::default(),
            applied_seq: 0,
            refused_seq: 0,
            stalled_seq: 0,
        };
        let mut predictor = Predictor::new();
        predictor.begin_world(16, &MorkBlockTable::default());
        assert_eq!(predictor.rebase(&base, START_TICK, &r, &scene), Shown::Predicted(start));
        let build = Some(Build::Break { at: primary, look });
        predictor.record(Sent { seq: 1, stamp: START_TICK + 1, input: MoveInput::neutral(), build });
        assert!(matches!(predictor.rebase(&base, START_TICK + 1, &r, &scene), Shown::Predicted(_)));
        let mut edits: Vec<_> = predictor.entry(1).expect("sent").plan().iter().collect();
        assert_eq!(edits.iter().map(|e| e.at.chunk()).collect::<BTreeSet<_>>().len(), 4, "{edits:?}");

        let mut others = ChunkVersions::NONE;
        for edit in &edits[1..] {
            assert!(others.note(primary.chunk(), edit.at.chunk(), scene.version[&edit.at.chunk()] + 1));
        }
        let version = scene.version[&primary.chunk()] + 1;
        let _ = predictor.on_build_outcome(BuildOutcome::Landed { seq: 1, version, others });
        if !aimed_first {
            edits.reverse();
        }
        for (ticks, next) in edits.iter().enumerate() {
            let tick = START_TICK + 2 + ticks as u64;
            let covered = Base { tick, applied_seq: 1, ..base };
            assert!(matches!(predictor.rebase(&covered, tick, &r, &scene), Shown::Predicted(_)));
            let overlays = written_overlays(&predictor, &scene);
            for (i, edit) in edits.iter().enumerate() {
                let chunk = edit.at.chunk();
                let lags = i >= ticks;
                let written = predictor.builds().written(edit.at, || scene.heard_version(chunk));
                assert_eq!(written, lags.then_some(edit.voxel), "{:?} after {ticks}, {aimed_first}", edit.at);
                assert_eq!(overlays.get(&chunk).is_some_and(|&(drawn, _)| drawn > 0), lags, "{chunk:?}: {overlays:?}");
            }
            let _ = apply_and_hear(&mut scene, &mut predictor, next.at, next.voxel);
        }
        predictor.leave(|chunk| scene.chunk_held(chunk));
        assert_eq!(predictor.pending_builds(), 0, "every chunk has caught up");
    }
}

fn assert_retired_on_refusal_and_expiry(
    habitus: &MorkHabitus,
    r: &Rules<'_>,
    base: &Base,
    start: ActorState,
    look: Look,
    primary: VoxelPos,
) {
    let (scene_fresh, _, _, _) = four_chunk_border_dig_scene();
    for mode in ["denied", "expired"] {
        let mut p = Predictor::new();
        p.begin_world(16, &MorkBlockTable::default());
        assert_eq!(p.rebase(base, START_TICK, r, &scene_fresh), Shown::Predicted(start));
        p.record(Sent {
            seq: 1,
            stamp: START_TICK + 1,
            input: MoveInput::neutral(),
            build: Some(Build::Break { at: primary, look }),
        });
        assert!(matches!(p.rebase(base, START_TICK + 1, r, &scene_fresh), Shown::Predicted(_)));
        assert_eq!(written_overlays(&p, &scene_fresh).len(), 4, "{mode}: 4 chunks written before outcome");
        if mode == "denied" {
            let _ = p.on_build_outcome(BuildOutcome::Denied { seq: 1, reason: crate::build::Denied::OutOfReach });
            assert_eq!(p.build_counts().rollbacks, 1);
        } else {
            let covered = Base { tick: START_TICK + 2, applied_seq: 1, ..*base };
            assert!(matches!(p.rebase(&covered, START_TICK + 2, r, &scene_fresh), Shown::Predicted(_)));
            assert_eq!(written_overlays(&p, &scene_fresh).len(), 4, "still written before expiry");
            let expired = Base { tick: START_TICK + 2 + u64::from(BUILD_OUTCOME_REPEATS) + 1, applied_seq: 1, ..*base };
            assert!(matches!(p.rebase(&expired, expired.tick, r, &scene_fresh), Shown::Predicted(_)));
            assert_eq!(p.build_counts().missed, 1, "unanswered build expires and counts missed");
        }
        assert!(written_overlays(&p, &scene_fresh).is_empty(), "{mode}: all 4 chunks cleared");
        let after_aim = p.aim(habitus, look, &start, &scene_fresh).expect("aim restores original ground");
        assert_eq!(after_aim.hit, primary, "{mode}: aim sees original primary ground again");
    }
}

/// Guards `c2-review.md` point 2: an authoritative server edit queued ahead of resident
/// `ChunkGround` marks (with no local predicted build) is applied to the movement ground before
/// stepping so the player falls through a hole another player just dug instead of walking on
/// yesterday's marks.
#[test]
fn queued_server_edit_updates_faceted_movement_and_aim_before_resident_marks_catch_up() {
    let habitus = player_habitus();
    let r = rules(&habitus);
    let mut scene = FacetScene::from_height([-1, 0, -1], [1, 1, 1], |_, _| 8.0);
    let start = scene.stand_at(&habitus, [6.5, 10.0, 6.0]);
    let start_y = metres_y(&start.position);

    // Another player digs a 2x2 pit right under the player's feet; server edits are queued in the
    // replica (visible in `collision`/`voxel` and `for_each_queued_edit`), while resident
    // `ChunkGround` STILL has the untouched flat surface at y = 4.0 m.
    let dug = Voxel::new(AIR, PLAYER_WORK).expect("dug air");
    let under =
        [VoxelPos::new(12, 7, 11), VoxelPos::new(12, 7, 12), VoxelPos::new(13, 7, 11), VoxelPos::new(13, 7, 12)];
    for v in under {
        scene.queued_edits.insert((v.x, v.y, v.z), dug);
    }

    // Server view with the edits already applied to `ChunkGround`.
    let mut server_scene = scene.clone();
    server_scene.queued_edits.clear();
    for v in under {
        server_scene.apply_edit(v, dug);
    }

    let mut predictor = Predictor::new();
    predictor.begin_world(8, &MorkBlockTable::default());
    let base =
        Base { tick: START_TICK, state: start, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };
    assert_eq!(predictor.rebase(&base, START_TICK, &r, &scene), Shown::Predicted(start));
    for seq in 1..=6u32 {
        predictor.record(Sent { seq, stamp: START_TICK + u64::from(seq), input: MoveInput::neutral(), build: None });
    }
    let Shown::Predicted(client_pose) = predictor.rebase(&base, START_TICK + 6, &r, &scene) else {
        panic!("expected predicted fall over queued server edits");
    };

    // Compare against the server stepping the exact same 6 ticks over the real edited `ChunkGround`.
    let reach = Reach::of(&habitus, TICK_HZ, Limit::FIFTY_DEGREES);
    let mut server_cells = Cells::new(Limit::FIFTY_DEGREES);
    let mut server_pose = start;
    for _ in 0..6 {
        server_pose = step_actor(&mut server_cells, &reach, &server_pose, MoveInput::neutral(), &server_scene).state;
    }
    assert!(
        metres_y(&client_pose.position) < start_y - 0.1,
        "client falls into queued server dig ({start_y} -> {})",
        metres_y(&client_pose.position)
    );
    assert_eq!(client_pose.position, server_pose.position, "client movement agrees bit-for-bit with server");

    // Aiming straight down also passes through the queued dug voxel and hits the pit floor (y = 6).
    let look_down = Look::along([0.0, -1.0, 0.0]).expect("down");
    let aim = predictor.aim(&habitus, look_down, &start, &scene).expect("hits pit floor");
    assert_eq!(aim.hit.y, 6, "aim reads through queued dig to pit floor, got {:?}", aim.hit);
}

/// Guards `c2-review.md` point 3: shown-slot capacity is checked for all distinct chunks of a
/// multi-chunk edit together, including chunks already claimed by earlier builds in the same
/// replay before `sync_overlays` runs.
#[test]
fn multi_chunk_shown_slots_count_distinct_chunks_together_across_same_replay() {
    let habitus = player_habitus();
    let r = rules(&habitus);
    let (mut scene, start, look, primary) = four_chunk_border_dig_scene();
    let base =
        Base { tick: START_TICK, state: start, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };

    // Part A: 3 free shown slots cannot cover a 4-chunk dig, even though each chunk alone fits.
    scene.free_shown_slots = Some(3);
    let mut p_tight = Predictor::new();
    p_tight.begin_world(8, &MorkBlockTable::default());
    assert_eq!(p_tight.rebase(&base, START_TICK, &r, &scene), Shown::Predicted(start));
    p_tight.record(Sent {
        seq: 1,
        stamp: START_TICK + 1,
        input: MoveInput::neutral(),
        build: Some(Build::Break { at: primary, look }),
    });
    assert!(matches!(p_tight.rebase(&base, START_TICK + 1, &r, &scene), Shown::Predicted(_)));
    assert_eq!(
        p_tight.entry(1).and_then(|e| e.judgement),
        Some(Judgement::Unjudged(Cause::NoSlot)),
        "4-chunk dig declined with Cause::NoSlot when only 3 free slots exist"
    );

    // Part B: with exactly 4 free slots, the 4-chunk dig succeeds, and a second dig in a 5th
    // distinct chunk during the SAME replay (before `sync_overlays`) is declined `Cause::NoSlot`.
    scene.free_shown_slots = Some(4);
    let fifth = VoxelPos::new(16, 17, 15);
    assert_eq!(fifth.chunk(), ChunkPos::new(1, 1, 0), "5th distinct chunk");
    scene.apply_edit(fifth, Voxel::new(scene.stone, PLAYER_WORK).expect("stone"));
    let feet = MorkPosition::default().to(&start.position);
    let eye = [feet[0], feet[1] + habitus.eye_height, feet[2]];
    let fifth_look = Look::along([
        (fifth.x as f32 + 0.5) * VOXEL_METRES - eye[0],
        (fifth.y as f32 + 0.5) * VOXEL_METRES - eye[1],
        (fifth.z as f32 + 0.5) * VOXEL_METRES - eye[2],
    ])
    .expect("fifth look");

    let mut p_two = Predictor::new();
    p_two.begin_world(8, &MorkBlockTable::default());
    assert_eq!(p_two.rebase(&base, START_TICK, &r, &scene), Shown::Predicted(start));
    p_two.record(Sent {
        seq: 1,
        stamp: START_TICK + 1,
        input: MoveInput::neutral(),
        build: Some(Build::Break { at: primary, look }),
    });
    p_two.record(Sent {
        seq: 2,
        stamp: START_TICK + 2,
        input: MoveInput::neutral(),
        build: Some(Build::Break { at: fifth, look: fifth_look }),
    });
    assert!(matches!(p_two.rebase(&base, START_TICK + 2, &r, &scene), Shown::Predicted(_)));
    assert_eq!(p_two.entry(1).and_then(|e| e.judgement), Some(Judgement::Landed), "first 4-chunk dig takes 4 slots");
    assert_eq!(
        p_two.entry(2).and_then(|e| e.judgement),
        Some(Judgement::Unjudged(Cause::NoSlot)),
        "second dig needing a 5th distinct chunk in the same replay declines with Cause::NoSlot"
    );

    // With 5 free slots, both edits in the same replay land cleanly (and a 2nd build on a chunk
    // already claimed by seq 1 still fits when free_shown_slots == 4).
    scene.free_shown_slots = Some(5);
    let mut p_five = Predictor::new();
    p_five.begin_world(8, &MorkBlockTable::default());
    assert_eq!(p_five.rebase(&base, START_TICK, &r, &scene), Shown::Predicted(start));
    p_five.record(Sent {
        seq: 1,
        stamp: START_TICK + 1,
        input: MoveInput::neutral(),
        build: Some(Build::Break { at: primary, look }),
    });
    p_five.record(Sent {
        seq: 2,
        stamp: START_TICK + 2,
        input: MoveInput::neutral(),
        build: Some(Build::Break { at: fifth, look: fifth_look }),
    });
    assert!(matches!(p_five.rebase(&base, START_TICK + 2, &r, &scene), Shown::Predicted(_)));
    assert_eq!(p_five.entry(1).and_then(|e| e.judgement), Some(Judgement::Landed));
    assert_eq!(p_five.entry(2).and_then(|e| e.judgement), Some(Judgement::Landed));
}

/// Rule 5b (`DESIGN-obstacles.md` commit 3a): when all voxel chunks around a player near a column
/// seam are resident/current, a cold neighbouring plant column triggers `note_gap` (via both
/// `holds_faceted_box` and `FacetedOverlaid::plant_column`) and falls back to authority instead of
/// freezing or walking through a cross-seam rock. Once warm, client prediction agrees bit-for-bit
/// with server `facets::step_actor` across the seam with zero corrections.
#[test]
fn cold_neighbour_plant_column_triggers_note_gap_and_warm_rock_predicts_cleanly() {
    let habitus = player_habitus();
    let r = rules(&habitus);
    let mut scene = FacetScene::from_height([-1, -1, -1], [2, 1, 1], |_, _| 8.0);
    let t = crate::content::Toughness { threshold: 8, durability: 100 };
    scene.plant_rules = Some(PlantRules {
        kinds: vec![PlantKind {
            shape: PlantShape::Boulder,
            radius_mm: 1_500,
            height_mm: 1_800,
            tree: false,
            toughness: t,
        }],
        countries: Vec::new(),
    });
    // Cross-seam boulder owned by column (1, 0) at x = 8.5 m, z = 4.0 m (reaches to x = 7.0 m).
    let mut col1 = ColumnPlants::EMPTY;
    col1.plants[0] = Some(Plant {
        at: [8_500 * 512 / 1_000, 4_000 * 512 / 1_000],
        height: 4_000 * 512 / 1_000,
        steep: 0,
        kind: 0,
        large: true,
        look: 0,
    });
    scene.plant_columns.insert(ColumnPos::new(1, 0), col1);

    // Stand near column 0's eastern edge (x = 6.2 m, z = 4.0 m -> within R_PLANT_MAX + step reach of col 1).
    let start = scene.stand_at(&habitus, [6.2, 6.0, 4.0]);
    let base =
        Base { tick: START_TICK, state: start, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };

    // Part A: mark column (1, 0) cold while every voxel chunk stays resident and current.
    scene.cold_plant_columns.insert(ColumnPos::new(1, 0));

    // A1: `FacetedOverlaid` directly sets `note_gap` during `step_actor`.
    let builds = Builds::new();
    let patched = PatchedGrounds::new();
    let patched_plants = PatchedPlants::new();
    scene.clear_gap();
    let view = FacetedOverlaid {
        overlaid: Overlaid { terrain: &scene, builds: &builds },
        patched: &patched,
        patched_plants: &patched_plants,
        plants: None,
        strict_ground: true,
    };
    let reach = Reach::of(&habitus, TICK_HZ, Limit::FIFTY_DEGREES);
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);
    let _ =
        step_actor(&mut cells, &reach, &start, MoveInput { forward: 127, yaw: EAST, ..MoveInput::neutral() }, &view);
    assert!(scene.gap(), "FacetedOverlaid::plant_column must call note_gap on cold neighbour column");

    // A2: `Predictor::rebase` triggers `note_gap` and falls back to `Authority(Why::Missing)`.
    let mut predictor = Predictor::new();
    predictor.begin_world(8, &MorkBlockTable::default());
    scene.clear_gap();
    predictor.record(Sent {
        seq: 1,
        stamp: START_TICK + 1,
        input: MoveInput { forward: 127, yaw: EAST, ..MoveInput::neutral() },
        build: None,
    });
    assert_eq!(
        predictor.rebase(&base, START_TICK + 1, &r, &scene),
        Shown::Authority(Why::Missing),
        "cold neighbouring plant column must trigger Authority(Why::Missing)"
    );
    assert!(scene.gap(), "Predictor must call note_gap when neighbouring plant column is cold");

    // Part B: warm column (1, 0) -> lockstep client/server walk into the cross-seam boulder has
    // zero prediction corrections and stops cleanly outside the boulder (`x <= 6.66 m`).
    scene.cold_plant_columns.clear();
    let mut harness = Harness::new(scene, start, habitus, 3, 2);
    for step_idx in 1..=25u64 {
        let input = MoveInput { forward: 127, yaw: EAST, ..MoveInput::neutral() };
        harness.step_tick(START_TICK + step_idx, input, None);
    }
    let counts = harness.predictor.counts();
    assert_eq!(counts.corrections, 0, "expected zero prediction corrections against cross-seam boulder: {counts:?}");
    assert_eq!(counts.stalls, 0, "expected zero prediction stalls once column is warm: {counts:?}");
    let end_x = MorkPosition::default().to(&harness.server_state.position)[0];
    let max_x = 8.5 - 1.5 - habitus.radius + 0.01;
    assert!(
        end_x <= max_x,
        "player stopped outside cross-seam boulder (centre 8.5 m, R = {} m -> max x {max_x:.2} m), got {end_x}",
        1.5 + habitus.radius
    );
}

/// B3 (`looks-woods-part1-fixes.md`): a 12-tick replay crossing four plant columns `(0,0)`,
/// `(1,0)`, `(0,1)`, `(1,1)` works out each column once (total `plant_column` calls == 4 across
/// both `holds_faceted_box` and `FacetedOverlaid::plant_column`), and a plant removal arriving
/// between replays is seen on the next replay.
#[test]
fn faceted_replay_caches_plant_columns_and_sees_between_replay_removals() {
    use crate::content::Toughness;
    use crate::world::map::Q;

    let habitus = player_habitus();
    let r = rules(&habitus);
    let mut scene = FacetScene::from_height([-1, -1, -1], [2, 2, 2], |_, _| 4.0);
    let t = Toughness { threshold: 6, durability: 80 };
    scene.plant_rules = Some(PlantRules {
        kinds: vec![PlantKind {
            shape: PlantShape::PineLow,
            radius_mm: 500,
            height_mm: 6_000,
            tree: true,
            toughness: t,
        }],
        countries: Vec::new(),
    });
    // Place a trunk in column (1, 1) at (8.3 m, 8.3 m), in front of a SOUTH_EAST walk from (7.5, 7.5).
    let mut col11 = ColumnPlants::EMPTY;
    col11.plants[0] = Some(Plant {
        at: [(8.3 * 2.0 * Q as f64).round() as i64, (8.3 * 2.0 * Q as f64).round() as i64],
        height: (2.0 * 2.0 * Q as f64).round() as i64,
        steep: 0,
        kind: 0,
        large: false,
        look: 0,
    });
    scene.plant_columns.insert(ColumnPos::new(1, 1), col11);

    let start = scene.stand_at(&habitus, [7.5, 6.0, 7.5]);
    let base =
        Base { tick: START_TICK, state: start, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };

    let mut predictor = Predictor::new();
    predictor.begin_world(8, &MorkBlockTable::default());
    assert_eq!(predictor.rebase(&base, START_TICK, &r, &scene), Shown::Predicted(start));

    for step in 1..=12_u32 {
        predictor.record(Sent {
            seq: step,
            stamp: START_TICK + u64::from(step),
            input: MoveInput { forward: 127, yaw: SOUTH_EAST, ..MoveInput::neutral() },
            build: None,
        });
    }

    // Replay 1: 12 ticks over 4 columns -> exactly 4 `plant_column` derivations, stopped by trunk.
    scene.plant_column_calls.set(0);
    let Shown::Predicted(with_trunk) = predictor.rebase(&base, START_TICK + 12, &r, &scene) else {
        panic!("expected predicted pose on 12-tick replay");
    };
    assert_eq!(
        scene.plant_column_calls.get(),
        4,
        "12-tick replay over 4 columns must work out each column once, got {}",
        scene.plant_column_calls.get()
    );
    let blocked_pos = MorkPosition::default().to(&with_trunk.position);

    // Removal arrives between replays: clearing column (1, 1) must be observed on Replay 2.
    scene.plant_columns.remove(&ColumnPos::new(1, 1));
    scene.plant_column_calls.set(0);
    let Shown::Predicted(after_removal) = predictor.rebase(&base, START_TICK + 12, &r, &scene) else {
        panic!("expected predicted pose after plant removal");
    };
    assert_eq!(
        scene.plant_column_calls.get(),
        4,
        "next replay refreshes cache and still works out each of the 4 columns once, got {}",
        scene.plant_column_calls.get()
    );
    let clear_pos = MorkPosition::default().to(&after_removal.position);
    assert!(
        clear_pos[0] > blocked_pos[0] + 0.3 && clear_pos[2] > blocked_pos[2] + 0.3,
        "removal between replays must be seen: blocked at {blocked_pos:?}, after removal at {clear_pos:?}"
    );
}

/// Must fail without clearing `replay_plants` on `Predictor::extend` (`part1-verify.md` Finding 1):
/// rebase against a standing trunk, remove the trunk from terrain without another rebase, then
/// `extend` — the player must walk straight through where the trunk stood instead of staying
/// blocked by the cached pre-removal column.
#[test]
fn faceted_extend_drops_cached_plants_after_removal_between_rebase_and_extend() {
    use crate::content::Toughness;
    use crate::world::map::Q;

    let habitus = player_habitus();
    let r = rules(&habitus);
    let mut scene = FacetScene::from_height([-1, -1, -1], [2, 2, 2], |_, _| 4.0);
    let t = Toughness { threshold: 6, durability: 80 };
    scene.plant_rules = Some(PlantRules {
        kinds: vec![PlantKind {
            shape: PlantShape::PineLow,
            radius_mm: 500,
            height_mm: 6_000,
            tree: true,
            toughness: t,
        }],
        countries: Vec::new(),
    });
    let mut col11 = ColumnPlants::EMPTY;
    col11.plants[0] = Some(Plant {
        at: [(8.3 * 2.0 * Q as f64).round() as i64, (8.3 * 2.0 * Q as f64).round() as i64],
        height: (2.0 * 2.0 * Q as f64).round() as i64,
        steep: 0,
        kind: 0,
        large: false,
        look: 0,
    });
    scene.plant_columns.insert(ColumnPos::new(1, 1), col11);

    let start = scene.stand_at(&habitus, [7.5, 6.0, 7.5]);
    let base =
        Base { tick: START_TICK, state: start, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };

    let mut predictor = Predictor::new();
    predictor.begin_world(8, &MorkBlockTable::default());
    assert_eq!(predictor.rebase(&base, START_TICK, &r, &scene), Shown::Predicted(start));

    let walk = MoveInput { forward: 127, yaw: SOUTH_EAST, ..MoveInput::neutral() };
    for step in 1..=6_u32 {
        predictor.record(Sent { seq: step, stamp: START_TICK + u64::from(step), input: walk, build: None });
    }
    // Rebase populates `replay_plants` with the standing trunk in column (1, 1).
    let Shown::Predicted(at_trunk) = predictor.rebase(&base, START_TICK + 6, &r, &scene) else {
        panic!("expected predicted pose on rebase");
    };
    let mut control = Predictor::new();
    control.begin_world(8, &MorkBlockTable::default());
    assert_eq!(control.rebase(&base, START_TICK, &r, &scene), Shown::Predicted(start));
    for step in 1..=18_u32 {
        control.record(Sent { seq: step, stamp: START_TICK + u64::from(step), input: walk, build: None });
    }
    let Shown::Predicted(still_blocked) = control.rebase(&base, START_TICK + 18, &r, &scene) else {
        panic!("expected predicted pose for control");
    };
    let blocked_pos = MorkPosition::default().to(&still_blocked.position);

    // Live plant removal arrives between rebase and extend (no new rebase).
    scene.plant_columns.remove(&ColumnPos::new(1, 1));
    for step in 7..=18_u32 {
        predictor.record(Sent { seq: step, stamp: START_TICK + u64::from(step), input: walk, build: None });
    }
    let Some(Shown::Predicted(after_extend)) = predictor.extend(START_TICK + 18, &r, &scene) else {
        panic!("expected predicted pose on extend after removal");
    };
    let at_trunk_pos = MorkPosition::default().to(&at_trunk.position);
    let extended_pos = MorkPosition::default().to(&after_extend.position);
    assert!(
        extended_pos[0] > blocked_pos[0] + 0.4 && extended_pos[2] > blocked_pos[2] + 0.4,
        "extend must drop stale cached plants after removal: rebase={at_trunk_pos:?}, control_blocked={blocked_pos:?}, extended={extended_pos:?}"
    );
}

/// Builds `four_chunk_border_dig_scene` with two short plants whose support voxels are the primary
/// voxel `(15, 15, 15)` in column `(0, 0)` and the owned cross-column natural sliver `(16, 15, 15)`
/// in column `(1, 0)`. Both stand below the player's platform (`y = 9.0 m`).
fn two_column_plant_dig_scene() -> (FacetScene, ActorState, Look, VoxelPos, VoxelPos) {
    use crate::content::Toughness;
    use crate::world::map::Q;

    let (mut scene, start, look, primary) = four_chunk_border_dig_scene();
    let sliver_x = VoxelPos::new(16, 15, 15);
    let t = Toughness { threshold: 6, durability: 80 };
    scene.plant_rules = Some(PlantRules {
        kinds: vec![PlantKind {
            shape: PlantShape::RockLow,
            radius_mm: 300,
            height_mm: 400,
            tree: false,
            toughness: t,
        }],
        countries: Vec::new(),
    });
    // Offset each rock toward the +x/+z corner of its support voxel (`7*Q/8` -> `7.9375 m` on
    // primary, `>= 0.3875 m > 0.300 m` clear of the inherited dig ray at `x <= 7.55 m`) so 4c's
    // nearest-hit selector takes the voxel dig rather than hitting the rock first.
    let plant_at = |v: VoxelPos| {
        let p = Plant {
            at: [i64::from(v.x) * Q + 7 * Q / 8, i64::from(v.z) * Q + 7 * Q / 8],
            height: i64::from(v.y + 1) * Q,
            steep: 0,
            kind: 0,
            large: false,
            look: 0,
        };
        assert_eq!(p.support_voxel(), v, "plant support_voxel matches {v:?}");
        p
    };
    let mut col0 = ColumnPlants::EMPTY;
    col0.plants[3] = Some(plant_at(primary));
    scene.plant_columns.insert(ColumnPos::new(0, 0), col0);
    let mut col1 = ColumnPlants::EMPTY;
    col1.plants[2] = Some(plant_at(sliver_x));
    scene.plant_columns.insert(ColumnPos::new(1, 0), col1);
    let habitus = player_habitus();
    let told = ActorState { position: told_position(&start.position), ..start };
    let plan = plan_faceted(
        &habitus,
        scene.table(),
        Build::Break { at: primary, look },
        &told,
        &scene,
        |at| scene.voxel(at),
        std::iter::once((&habitus, &start)),
    )
    .expect("two_column_plant_dig_scene dig ray must clear the rocks and take primary");
    assert!(
        plan.iter().any(|e| e.at == primary) && plan.iter().any(|e| e.at == sliver_x),
        "two_column_plant_dig_scene dig plan must clear primary and sliver_x: {plan:?}"
    );
    scene.plant_column_calls.set(0);
    (scene, start, look, primary, sliver_x)
}

/// Creates a fresh predictor with `seq 1` predicted Landed removing P1 (col0 bit 3) and P2 (col1 bit 2).
fn start_two_column_plant_dig(r: &Rules<'_>) -> (FacetScene, Base, Predictor, VoxelPos, VoxelPos) {
    let col0 = ColumnPos::new(0, 0);
    let col1 = ColumnPos::new(1, 0);
    let (scene, start, look, primary, sliver_x) = two_column_plant_dig_scene();
    let base =
        Base { tick: START_TICK, state: start, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };
    let mut p = Predictor::new();
    p.begin_world(16, &MorkBlockTable::default());
    assert_eq!(p.rebase(&base, START_TICK, r, &scene), Shown::Predicted(start));
    p.record(Sent {
        seq: 1,
        stamp: START_TICK + 1,
        input: MoveInput::neutral(),
        build: Some(Build::Break { at: primary, look }),
    });
    assert!(matches!(p.rebase(&base, START_TICK + 1, r, &scene), Shown::Predicted(_)));
    assert_eq!(p.predicted_plant_mask(col0), 1 << 3, "col0 plant speculatively removed");
    assert_eq!(p.predicted_plant_mask(col1), 1 << 2, "col1 cross-seam plant speculatively removed");
    assert_eq!(p.patched_plants_len(), 2);
    (scene, base, p, primary, sliver_x)
}

fn apply_and_hear(scene: &mut FacetScene, p: &mut Predictor, at: VoxelPos, voxel: Voxel) -> u32 {
    let version = scene.apply_edit(at, voxel);
    p.hear(&ChunkEntry { pos: at.chunk(), version, index: at.index() as u16, voxel });
    version
}

/// Must fail without per-voxel/per-plant confirmation (`DESIGN-obstacles.md` commit 4b):
/// 1. Same plan over two columns settles without flashing back in BOTH arrival orders (chunks
///    before columns, and columns before chunks).
/// 2. Differing plans over two columns — client predicts clearing both `primary` (col 0) and
///    `sliver_x` (col 1), server clears only `primary` (either because another player placed stone
///    on `sliver_x` OR because the server never touched chunk 1 / col 1 at all) — settle cleanly in
///    BOTH arrival orders without flashing `P1` back and without waiting forever for `P2`.
#[test]
fn patched_plants_two_column_differing_plans_settle_in_both_orders_of_arrival() {
    let habitus = player_habitus();
    let r = rules(&habitus);
    let col0 = ColumnPos::new(0, 0);
    let col1 = ColumnPos::new(1, 0);
    let air = Voxel::new(AIR, PLAYER_WORK).expect("air");

    // --- Part A1: Same plan, chunks arrive BEFORE columns -> neither plant flashes back! ---
    {
        let (mut scene, base, mut p, primary, sliver_x) = start_two_column_plant_dig(&r);
        let v1 = apply_and_hear(&mut scene, &mut p, primary, air);
        let _ = apply_and_hear(&mut scene, &mut p, sliver_x, air);
        assert!(!p.on_build_outcome(BuildOutcome::Landed { seq: 1, version: v1, others: ChunkVersions::NONE }));
        let next_base = Base { tick: START_TICK + 1, applied_seq: 1, ..base };
        assert!(matches!(p.rebase(&next_base, START_TICK + 1, &r, &scene), Shown::Predicted(_)));
        // `Builds` has dropped seq 1 because primary chunk reached v1, yet BOTH plants stay masked
        // until their `PlantSection`s arrive!
        assert_eq!(p.pending_builds(), 0, "Builds retired landed seq 1 once primary chunk reached v1");
        assert_eq!(p.predicted_plant_mask(col0), 1 << 3, "P1 must not flash back before col0 plant arrives");
        assert_eq!(p.predicted_plant_mask(col1), 1 << 2, "P2 must not flash back before col1 plant arrives");
        // Now columns confirm both removals -> PatchedPlants drains to 0 cleanly.
        scene.plant_columns.remove(&col0);
        scene.plant_columns.remove(&col1);
        let later = Base { tick: START_TICK + 2, applied_seq: 1, ..base };
        assert!(matches!(p.rebase(&later, START_TICK + 2, &r, &scene), Shown::Predicted(_)));
        assert_eq!(p.patched_plants_len(), 0, "both removals confirmed by plant masks");
    }

    // --- Part A2: Same plan, columns arrive BEFORE chunks -> immediate confirmation, zero flash ---
    {
        let (mut scene, base, mut p, primary, sliver_x) = start_two_column_plant_dig(&r);
        scene.plant_columns.remove(&col0);
        scene.plant_columns.remove(&col1);
        let next_base = Base { tick: START_TICK + 1, applied_seq: 1, ..base };
        assert!(matches!(p.rebase(&next_base, START_TICK + 1, &r, &scene), Shown::Predicted(_)));
        assert_eq!(p.patched_plants_len(), 0, "columns arriving first confirm both patches immediately");
        let v1 = apply_and_hear(&mut scene, &mut p, primary, air);
        let _ = apply_and_hear(&mut scene, &mut p, sliver_x, air);
        assert!(!p.on_build_outcome(BuildOutcome::Landed { seq: 1, version: v1, others: ChunkVersions::NONE }));
        let later = Base { tick: START_TICK + 2, applied_seq: 1, ..base };
        assert!(matches!(p.rebase(&later, START_TICK + 2, &r, &scene), Shown::Predicted(_)));
        assert_eq!(p.patched_plants_len(), 0);
    }

    // --- Part B1: Differing plans (another player placed stone on `sliver_x` in col 1), chunks first ---
    {
        let (mut scene, base, mut p, primary, sliver_x) = start_two_column_plant_dig(&r);
        let stone = Voxel::new(scene.stone, PLAYER_WORK).expect("stone");
        let v1 = apply_and_hear(&mut scene, &mut p, primary, air);
        let _ = apply_and_hear(&mut scene, &mut p, sliver_x, stone);
        assert!(!p.on_build_outcome(BuildOutcome::Landed { seq: 1, version: v1, others: ChunkVersions::NONE }));
        let next_base = Base { tick: START_TICK + 1, applied_seq: 1, ..base };
        assert!(matches!(p.rebase(&next_base, START_TICK + 1, &r, &scene), Shown::Predicted(_)));
        // P1 confirmed cleared by voxel -> held until col0 plant arrives; P2 contradicted by stone -> dropped NOW!
        assert_eq!(p.predicted_plant_mask(col0), 1 << 3, "P1 held while col0 plant is still in flight");
        assert_eq!(p.predicted_plant_mask(col1), 0, "P2 restored immediately when server kept sliver_x solid");
        assert_eq!(p.patched_plants_len(), 1);
        scene.plant_columns.remove(&col0);
        let later = Base { tick: START_TICK + 2, applied_seq: 1, ..base };
        assert!(matches!(p.rebase(&later, START_TICK + 2, &r, &scene), Shown::Predicted(_)));
        assert_eq!(p.patched_plants_len(), 0, "P1 confirmed once col0 plant arrives");
    }

    // --- Part B2: Differing plans (stone on `sliver_x`), col0 plant arrives BEFORE chunks ---
    {
        let (mut scene, base, mut p, primary, sliver_x) = start_two_column_plant_dig(&r);
        let stone = Voxel::new(scene.stone, PLAYER_WORK).expect("stone");
        scene.plant_columns.remove(&col0);
        let t1 = Base { tick: START_TICK + 1, applied_seq: 1, ..base };
        assert!(matches!(p.rebase(&t1, START_TICK + 1, &r, &scene), Shown::Predicted(_)));
        assert_eq!(p.predicted_plant_mask(col0), 0, "P1 already confirmed by col0");
        assert_eq!(p.predicted_plant_mask(col1), 1 << 2, "P2 still held while awaiting server outcome");
        let v1 = apply_and_hear(&mut scene, &mut p, primary, air);
        let _ = apply_and_hear(&mut scene, &mut p, sliver_x, stone);
        assert!(!p.on_build_outcome(BuildOutcome::Landed { seq: 1, version: v1, others: ChunkVersions::NONE }));
        let t2 = Base { tick: START_TICK + 2, applied_seq: 1, ..base };
        assert!(matches!(p.rebase(&t2, START_TICK + 2, &r, &scene), Shown::Predicted(_)));
        assert_eq!(p.predicted_plant_mask(col1), 0, "P2 restored cleanly once chunks arrive");
        assert_eq!(p.patched_plants_len(), 0);
    }

    // --- Part B3: Differing plans where server NEVER touches chunk 1 / col 1 at all (both orders) ---
    for col_first in [false, true] {
        let (mut scene, base, mut p, primary, _sliver_x) = start_two_column_plant_dig(&r);
        if col_first {
            scene.plant_columns.remove(&col0);
            let t1 = Base { tick: START_TICK + 1, applied_seq: 1, ..base };
            assert!(matches!(p.rebase(&t1, START_TICK + 1, &r, &scene), Shown::Predicted(_)));
            assert_eq!(p.predicted_plant_mask(col0), 0);
        }
        let v1 = scene.apply_edit(primary, air);
        p.hear(&ChunkEntry { pos: primary.chunk(), version: v1, index: primary.index() as u16, voxel: air });
        assert!(!p.on_build_outcome(BuildOutcome::Landed { seq: 1, version: v1, others: ChunkVersions::NONE }));
        let t2 = Base { tick: START_TICK + 2, applied_seq: 1, ..base };
        assert!(matches!(p.rebase(&t2, START_TICK + 2, &r, &scene), Shown::Predicted(_)));
        if !col_first {
            assert_eq!(p.predicted_plant_mask(col0), 1 << 3, "P1 held before col0 plant arrives");
            scene.plant_columns.remove(&col0);
        }
        // Advance past the bounded reorder window (`BUILD_OUTCOME_REPEATS`): untouched P2 must
        // settle and NOT wait forever!
        let settled_tick = START_TICK + 2 + u64::from(BUILD_OUTCOME_REPEATS) + 1;
        let t_end = Base { tick: settled_tick, applied_seq: 1, ..base };
        assert!(matches!(p.rebase(&t_end, settled_tick, &r, &scene), Shown::Predicted(_)));
        assert_eq!(
            p.predicted_plant_mask(col1),
            0,
            "col_first={col_first}: P2 in untouched col 1 must never wait without end"
        );
        assert_eq!(p.patched_plants_len(), 0, "col_first={col_first}: all speculative plant patches settled");
    }
}

/// Must fail without keeping server-cleared speculative plant removals across a pre-retirement
/// denied replay (`looks-woods-4b-mends.md` #2): if the server's chunk edit arrives BEFORE both
/// `BuildOutcome` and the plant mask, and an older actor frame (`applied_seq = 0`) replays the
/// still-pending dig, the judge sees air and denies `seq 1` as `Empty`, yet every plant whose
/// support voxel the server has already told as cleared stays masked until its plant mask arrives.
#[test]
fn patched_plants_survives_pre_retirement_denied_replay_when_chunk_edit_arrives_first() {
    let habitus = player_habitus();
    let r = rules(&habitus);
    let col0 = ColumnPos::new(0, 0);
    let col1 = ColumnPos::new(1, 0);
    let air = Voxel::new(AIR, PLAYER_WORK).expect("air");

    // Case A: both chunk edits arrive via `hear` before outcome, mask, and retirement.
    {
        let (mut scene, start, look, primary, sliver_x) = two_column_plant_dig_scene();
        let base = Base {
            tick: START_TICK,
            state: start,
            held: Held::default(),
            applied_seq: 0,
            refused_seq: 0,
            stalled_seq: 0,
        };
        let mut p = Predictor::new();
        p.begin_world(16, &MorkBlockTable::default());
        assert_eq!(p.rebase(&base, START_TICK, &r, &scene), Shown::Predicted(start));
        p.record(Sent {
            seq: 1,
            stamp: START_TICK + 1,
            input: MoveInput::neutral(),
            build: Some(Build::Break { at: primary, look }),
        });
        assert!(matches!(p.rebase(&base, START_TICK + 1, &r, &scene), Shown::Predicted(_)));
        assert_eq!(p.predicted_plant_mask(col0), 1 << 3);
        assert_eq!(p.predicted_plant_mask(col1), 1 << 2);

        let v1 = scene.apply_edit(primary, air);
        let v2 = scene.apply_edit(sliver_x, air);
        p.hear(&ChunkEntry { pos: primary.chunk(), version: v1, index: primary.index() as u16, voxel: air });
        p.hear(&ChunkEntry { pos: sliver_x.chunk(), version: v2, index: sliver_x.index() as u16, voxel: air });

        // Older actor frame (`applied_seq = 0`, before `seq 1` retires) replays the dig against air.
        assert!(matches!(p.rebase(&base, START_TICK + 1, &r, &scene), Shown::Predicted(_)));
        let entry = p.entry(1).expect("seq 1 is still pending before retirement");
        assert_eq!(entry.state, State::Pending);
        assert_eq!(entry.judgement, Some(Judgement::Denied(crate::build::Denied::Empty)));
        assert_eq!(p.predicted_plant_mask(col0), 1 << 3, "P1 must not flash back after air-denied replay");
        assert_eq!(p.predicted_plant_mask(col1), 1 << 2, "P2 must not flash back after air-denied replay");

        // Late outcome + retirement still before plant masks: both stay masked until masks arrive.
        assert!(!p.on_build_outcome(BuildOutcome::Landed { seq: 1, version: v1, others: ChunkVersions::NONE }));
        let retired = Base { tick: START_TICK + 1, applied_seq: 1, ..base };
        assert!(matches!(p.rebase(&retired, START_TICK + 1, &r, &scene), Shown::Predicted(_)));
        assert_eq!(p.predicted_plant_mask(col0), 1 << 3);
        assert_eq!(p.predicted_plant_mask(col1), 1 << 2);

        scene.plant_columns.remove(&col0);
        scene.plant_columns.remove(&col1);
        let confirmed = Base { tick: START_TICK + 2, applied_seq: 1, ..base };
        assert!(matches!(p.rebase(&confirmed, START_TICK + 2, &r, &scene), Shown::Predicted(_)));
        assert_eq!(p.patched_plants_len(), 0);
    }

    // Case B: only `primary`'s chunk arrives cleared (via resident voxel without `hear`); `P1`
    // stays masked across the denied pre-retirement replay while uncleared `P2` is dropped.
    {
        let (mut scene, start, look, primary, _) = two_column_plant_dig_scene();
        let base = Base {
            tick: START_TICK,
            state: start,
            held: Held::default(),
            applied_seq: 0,
            refused_seq: 0,
            stalled_seq: 0,
        };
        let mut p = Predictor::new();
        p.begin_world(16, &MorkBlockTable::default());
        assert_eq!(p.rebase(&base, START_TICK, &r, &scene), Shown::Predicted(start));
        p.record(Sent {
            seq: 1,
            stamp: START_TICK + 1,
            input: MoveInput::neutral(),
            build: Some(Build::Break { at: primary, look }),
        });
        assert!(matches!(p.rebase(&base, START_TICK + 1, &r, &scene), Shown::Predicted(_)));

        let _ = scene.apply_edit(primary, air);
        assert!(matches!(p.rebase(&base, START_TICK + 1, &r, &scene), Shown::Predicted(_)));
        assert_eq!(
            p.entry(1).and_then(|e| e.judgement),
            Some(Judgement::Denied(crate::build::Denied::Empty)),
            "pre-retirement replay saw resident air and denied seq 1"
        );
        assert_eq!(p.predicted_plant_mask(col0), 1 << 3, "server-cleared P1 stays masked until its mask arrives");
        assert_eq!(p.predicted_plant_mask(col1), 0, "uncleared P2 drops when the pending dig is denied");

        scene.plant_columns.remove(&col0);
        let confirmed = Base { tick: START_TICK + 2, applied_seq: 1, ..base };
        assert!(matches!(p.rebase(&confirmed, START_TICK + 2, &r, &scene), Shown::Predicted(_)));
        assert_eq!(p.patched_plants_len(), 0);
    }
}

/// Must fail without rollback on negative outcomes & expiry (`DESIGN-obstacles.md` commit 4b):
/// `Denied`, `Unstored`, `Dropped`, `Refused`, and missed-outcome expiry each drop every
/// speculative plant removal of that dig immediately.
#[test]
fn patched_plants_restores_on_denied_unstored_dropped_refused_and_expiry() {
    enum Reject {
        Denied,
        Unstored,
        Dropped,
        Refused,
        Expired,
    }

    let habitus = player_habitus();
    let r = rules(&habitus);
    let col0 = ColumnPos::new(0, 0);
    let col1 = ColumnPos::new(1, 0);

    for mode in [Reject::Denied, Reject::Unstored, Reject::Dropped, Reject::Refused, Reject::Expired] {
        let (scene, start, look, primary, _) = two_column_plant_dig_scene();
        let base = Base {
            tick: START_TICK,
            state: start,
            held: Held::default(),
            applied_seq: 0,
            refused_seq: 0,
            stalled_seq: 0,
        };
        let mut p = Predictor::new();
        p.begin_world(16, &MorkBlockTable::default());
        assert_eq!(p.rebase(&base, START_TICK, &r, &scene), Shown::Predicted(start));
        p.record(Sent {
            seq: 1,
            stamp: START_TICK + 1,
            input: MoveInput::neutral(),
            build: Some(Build::Break { at: primary, look }),
        });
        assert!(matches!(p.rebase(&base, START_TICK + 1, &r, &scene), Shown::Predicted(_)));
        assert_eq!(p.predicted_plant_mask(col0), 1 << 3);
        assert_eq!(p.predicted_plant_mask(col1), 1 << 2);

        match mode {
            Reject::Denied => {
                assert!(!p.on_build_outcome(BuildOutcome::Denied { seq: 1, reason: crate::build::Denied::Empty }));
            }
            Reject::Unstored => {
                assert!(!p.on_build_outcome(BuildOutcome::Unstored { seq: 1 }));
            }
            Reject::Dropped => {
                assert!(!p.on_build_outcome(BuildOutcome::Dropped { first: 1, last: 1 }));
            }
            Reject::Refused => {
                assert!(p.on_build_outcome(BuildOutcome::Refused { first: 1, last: 1 }));
            }
            Reject::Expired => {
                let covered = Base { tick: START_TICK + 2, applied_seq: 1, ..base };
                assert!(matches!(p.rebase(&covered, START_TICK + 2, &r, &scene), Shown::Predicted(_)));
                let expired_tick = START_TICK + 2 + u64::from(BUILD_OUTCOME_REPEATS) + 1;
                let expired = Base { tick: expired_tick, applied_seq: 1, ..base };
                assert!(matches!(p.rebase(&expired, expired_tick, &r, &scene), Shown::Predicted(_)));
            }
        }
        assert_eq!(p.predicted_plant_mask(col0), 0, "col0 plant restored immediately");
        assert_eq!(p.predicted_plant_mask(col1), 0, "col1 plant restored immediately");
        assert_eq!(p.patched_plants_len(), 0, "no leaked speculative plant patch");
    }
}

/// Must fail without `restore_pending` for `PatchedPlants` (`DESIGN-obstacles.md` commit 4b):
/// when a replay aborts over an unready chunk (`Why::Missing`), every pending speculative plant
/// removal that had landed in the previous replay is preserved rather than lost.
#[test]
fn patched_plants_keeps_pending_bit_on_replay_abandonment() {
    let habitus = player_habitus();
    let r = rules(&habitus);
    let col0 = ColumnPos::new(0, 0);
    let col1 = ColumnPos::new(1, 0);

    let (mut scene, start, look, primary, _) = two_column_plant_dig_scene();
    let base =
        Base { tick: START_TICK, state: start, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };
    let mut p = Predictor::new();
    p.begin_world(16, &MorkBlockTable::default());
    assert_eq!(p.rebase(&base, START_TICK, &r, &scene), Shown::Predicted(start));
    p.record(Sent {
        seq: 1,
        stamp: START_TICK + 1,
        input: MoveInput::neutral(),
        build: Some(Build::Break { at: primary, look }),
    });
    assert!(matches!(p.rebase(&base, START_TICK + 1, &r, &scene), Shown::Predicted(_)));
    assert_eq!(p.predicted_plant_mask(col0), 1 << 3);
    assert_eq!(p.predicted_plant_mask(col1), 1 << 2);

    // Make a chunk needed by the replay unready so the next rebase aborts with `Why::Missing`.
    scene.unready_chunks.insert(ChunkPos::new(1, 1, 0));
    assert_eq!(p.rebase(&base, START_TICK + 1, &r, &scene), Shown::Authority(Why::Missing));
    assert_eq!(p.predicted_plant_mask(col0), 1 << 3, "pending col0 plant bit kept across replay abandonment");
    assert_eq!(p.predicted_plant_mask(col1), 1 << 2, "pending col1 plant bit kept across replay abandonment");
    assert_eq!(p.patched_plants_len(), 2);
}

/// Must fail without client-side pre-step grounding recheck (`DESIGN-obstacles.md` commit 4b):
/// a grounded player standing on a cross-seam rock owned by a neighbouring column cannot launch a
/// predicted jump from mid-air either (A) on the same tick their predicted dig clears the rock's
/// support voxel, or (B) on `extend` right after a live removal clears the rock.
/// Builds a flat scene with a cross-seam rock owned by column `(1, 0)` and a player standing on it.
fn cross_seam_rock_scene(habitus: &MorkHabitus) -> (FacetScene, ActorState, Look, VoxelPos) {
    use crate::content::Toughness;
    use crate::world::map::Q;

    let mut scene = FacetScene::from_height([-1, -1, -1], [2, 1, 1], |_, _| 4.0);
    let t = Toughness { threshold: 8, durability: 100 };
    scene.plant_rules = Some(PlantRules {
        kinds: vec![PlantKind {
            shape: PlantShape::StoneHigh,
            radius_mm: 200,
            height_mm: 500,
            tree: false,
            toughness: t,
        }],
        countries: Vec::new(),
    });
    let rock = Plant { at: [16 * Q + Q / 8, 8 * Q + Q / 8], height: 4 * Q, steep: 0, kind: 0, large: false, look: 0 };
    let support = rock.support_voxel();
    assert_eq!(support, VoxelPos::new(16, 3, 8));
    let mut col1 = ColumnPlants::EMPTY;
    col1.plants[0] = Some(rock);
    scene.plant_columns.insert(ColumnPos::new(1, 0), col1);
    let start = scene.stand_at(habitus, [7.80, 5.0, 4.0625]);
    assert!(start.grounded);
    let start_y = MorkPosition::default().to(&start.position)[1];
    assert!((start_y - 2.5).abs() < 0.05, "expected to stand on rock top at y=2.5 m, got {start_y}");
    let feet = MorkPosition::default().to(&start.position);
    let eye = [feet[0], feet[1] + habitus.eye_height, feet[2]];
    let aim_at = [8.45, 1.99, 4.45];
    let look = Look::along([aim_at[0] - eye[0], aim_at[1] - eye[1], aim_at[2] - eye[2]]).expect("look");
    (scene, start, look, support)
}

#[test]
fn patched_plants_client_grounding_recheck_prevents_midair_jump_on_dug_rock() {
    let habitus = player_habitus();
    let r = rules(&habitus);
    let (scene, start, look, support) = cross_seam_rock_scene(&habitus);
    let base =
        Base { tick: START_TICK, state: start, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };

    // Part A: speculative dig of the rock's support voxel + jump on the same tick -> must fall, not jump!
    {
        let mut p = Predictor::new();
        p.begin_world(16, &MorkBlockTable::default());
        assert_eq!(p.rebase(&base, START_TICK, &r, &scene), Shown::Predicted(start));
        assert_eq!(p.aim(&habitus, look, &start, &scene).map(|a| a.hit), Some(support));
        p.record(Sent {
            seq: 1,
            stamp: START_TICK + 1,
            input: MoveInput { jump: true, ..MoveInput::neutral() },
            build: Some(Build::Break { at: support, look }),
        });
        let Shown::Predicted(after) = p.rebase(&base, START_TICK + 1, &r, &scene) else {
            panic!("expected predicted pose after digging cross-seam rock");
        };
        assert_eq!(p.predicted_plant_mask(ColumnPos::new(1, 0)), 1, "cross-seam rock speculatively removed");
        assert!(
            after.velocity[1] < 0.0 && !after.grounded,
            "pre-step grounding recheck must prevent mid-air jump after speculative rock dig: {after:?}"
        );
    }

    // Server reference: after the rock is removed, the server rechecks `facets::bears` before
    // stepping the same jump input on tick `START_TICK + 1`.
    let server_after = {
        let mut live_scene = scene.clone();
        live_scene.plant_columns.remove(&ColumnPos::new(1, 0));
        let reach = facets::Reach::of(&habitus, TICK_HZ, facets::Limit::FIFTY_DEGREES);
        let mut cells = facets::Cells::new(facets::Limit::FIFTY_DEGREES);
        let mut s = start;
        s.grounded = facets::bears(&mut cells, &reach, &s, &live_scene);
        facets::step_actor(&mut cells, &reach, &s, MoveInput { jump: true, ..MoveInput::neutral() }, &live_scene).state
    };
    assert!(!server_after.grounded && server_after.velocity[1] < 0.0, "server drops standing player when rock goes");

    // Part B: live removal arrives between `rebase` and `extend`, player jumps in `extend` -> matches server!
    {
        let mut live_scene = scene.clone();
        let mut p = Predictor::new();
        p.begin_world(16, &MorkBlockTable::default());
        assert_eq!(p.rebase(&base, START_TICK, &r, &live_scene), Shown::Predicted(start));
        live_scene.plant_columns.remove(&ColumnPos::new(1, 0));
        p.record(Sent {
            seq: 1,
            stamp: START_TICK + 1,
            input: MoveInput { jump: true, ..MoveInput::neutral() },
            build: None,
        });
        let Some(Shown::Predicted(after)) = p.extend(START_TICK + 1, &r, &live_scene) else {
            panic!("expected predicted pose on extend after live cross-seam rock removal");
        };
        assert_eq!(
            after, server_after,
            "extend after live rock removal must clear grounded in start_faceted_replay and match server"
        );
    }

    // Part C: fresh `rebase` with no prior plant snapshot when the rock is already gone in live
    // terrain while `base.state.grounded` was still `true` -> `start_faceted_replay` clears
    // `grounded` via `facets::bears` so client and server agree on the jump tick.
    {
        let mut live_scene = scene.clone();
        live_scene.plant_columns.remove(&ColumnPos::new(1, 0));
        let mut p = Predictor::new();
        p.begin_world(16, &MorkBlockTable::default());
        p.record(Sent {
            seq: 1,
            stamp: START_TICK + 1,
            input: MoveInput { jump: true, ..MoveInput::neutral() },
            build: None,
        });
        let Shown::Predicted(after) = p.rebase(&base, START_TICK + 1, &r, &live_scene) else {
            panic!("expected predicted pose on rebase after live cross-seam rock removal");
        };
        assert_eq!(
            after, server_after,
            "rebase after live rock removal must clear grounded in start_faceted_replay and match server"
        );
    }
}

/// The client guesses a player's step where the server takes it: with any one chunk around the player missing, only
/// where that chunk is none of `Reach::step_chunks`, which is what the server waits for on the same state
/// (`server/src/sim/player_wait_tests.rs` holds it to the same).
#[test]
fn a_replay_waits_for_the_chunks_the_server_waits_for_and_no_others() {
    let habitus = player_habitus();
    let r = rules(&habitus);
    let mut scene = FacetScene::from_height([-1, -1, -1], [1, 1, 1], |_, _| 8.0);
    let start = scene.stand_at(&habitus, [7.5, 6.0, 4.0]);
    let (low, high) =
        Reach::of(&habitus, TICK_HZ, Limit::FIFTY_DEGREES).step_chunks(&start.position).expect("in the world");
    let base =
        Base { tick: START_TICK, state: start, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };
    let (mut read, mut unread) = (0, 0);
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                let chunk = ChunkPos::new(x, y, z);
                scene.cold_ground.insert(chunk);
                let mut predictor = Predictor::new();
                predictor.begin_world(8, &MorkBlockTable::default());
                predictor.record(Sent { seq: 1, stamp: START_TICK + 1, input: MoveInput::neutral(), build: None });
                let shown = predictor.rebase(&base, START_TICK + 1, &r, &scene);
                let inside = (low.x..=high.x).contains(&x) && (low.y..=high.y).contains(&y);
                let inside = inside && (low.z..=high.z).contains(&z);
                assert_eq!(
                    shown == Shown::Authority(Why::Missing),
                    inside,
                    "without {chunk:?}, of a step that reads {low:?} to {high:?}: {shown:?}"
                );
                *(if inside { &mut read } else { &mut unread }) += 1;
                scene.cold_ground.remove(&chunk);
            }
        }
    }
    assert!(read > 1 && unread > 1, "{read} read and {unread} not");
}
