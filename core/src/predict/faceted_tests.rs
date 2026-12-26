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

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::build::{Build, Look, plan_faceted};
use crate::content::tests_support::base_shared;
use crate::movement::facets::{
    self, Axis, BodyBox, CELL_VOXELS, Cells, ChunkGround, Ground, Limit, METRE, NODES_A_SIDE, Reach, step_actor,
};
use crate::movement::{ActorState, MoveInput};
use crate::protocol::{BuildOutcome, told_position};
use crate::world::block::{AIR, Facing, MorkBlockId, MorkBlockTable};
use crate::world::chunk::Blocks;
use crate::world::coords::{CHUNK_EDGE_METRES, EDGE, VOXEL_METRES, local_xyz};
use crate::world::ground;
use crate::world::voxel::Voxel;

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
struct FacetScene {
    table: MorkBlockTable,
    stone: MorkBlockId,
    chunks: BTreeMap<ChunkPos, (ChunkGround, Box<Blocks>)>,
    /// Chunks whose `ChunkGround` is withheld (simulating cold/unready faceted chunks).
    cold_ground: BTreeSet<ChunkPos>,
    /// Chunks reported as `Collision::Unready` / `ChunkHeld::Loading`.
    unready_chunks: BTreeSet<ChunkPos>,
    version: BTreeMap<ChunkPos, u32>,
    gap: Cell<bool>,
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
            gap: Cell::new(false),
        }
    }

    fn from_height(low: [i32; 3], high: [i32; 3], height: impl Fn(f64, f64) -> f64) -> Self {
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
    fn stand_at(&self, habitus: &MorkHabitus, from: [f32; 3]) -> ActorState {
        let mut cells = Cells::new(Limit::walk());
        let start = MorkPosition::default().moved(from).expect("valid start");
        let body = BodyBox::new(habitus.radius, habitus.height).at(facets::feet_of(&start));
        let mut bounds = body;
        bounds.low[1] -= 8 * METRE;
        cells
            .gather(self, ChunkPos::new(start.chunk[0], start.chunk[1], start.chunk[2]), &bounds)
            .expect("gather stand");
        assert!(!cells.overlaps(&body), "start {from:?} overlaps ground");
        let sweep = cells.sweep(&body, Axis::Y, -8 * METRE);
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

    fn is_faceted(&self) -> bool {
        true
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
        self.chunks.get(&at.chunk()).map_or(Collision::Unready, |(_, blocks)| Collision::Voxel(blocks[at.index()]))
    }

    fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        if self.unready_chunks.contains(&at.chunk()) {
            return None;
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

    fn chunk_ground(&self, chunk: ChunkPos) -> Option<&ChunkGround> {
        <Self as Ground>::chunk(self, chunk)
    }
}

impl Crowd for FacetScene {
    fn others(&self) -> impl Iterator<Item = Other<'_>> {
        std::iter::empty()
    }

    fn told_incomplete(&self) -> bool {
        false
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
        let mut predictor = Predictor::new();
        predictor.begin_world(16);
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
            reach: Reach::of(&habitus, TICK_HZ, Limit::walk()),
            habitus,
            client: scene.clone(),
            server: scene,
            server_cells: Box::new(Cells::new(Limit::walk())),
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
                            outcome: BuildOutcome::Landed { seq: last.seq, version: primary_ver },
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
        self.server_state = step_actor(&mut self.server_cells, &self.reach, &self.server_state, intent, &self.server);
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
        let aim = h.predictor.aim(&habitus, look, &h.server_state.position, &h.client).expect("aim hits pit voxel");
        assert_eq!(aim.hit, v, "aim hits expected pit voxel {v:?}");
        cur_pose =
            h.step_tick(START_TICK + 1 + idx as u64, MoveInput::neutral(), Some(Build::Break { at: aim.hit, look }));
        if idx == 0 {
            let after = h
                .predictor
                .aim(&habitus, look, &h.server_state.position, &h.client)
                .expect("aim hits floor below dug voxel");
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
    let mut jumped_out = false;
    while metres_x(&cur_pose.position) > 5.75 {
        tick += 1;
        let input = MoveInput { forward: -127, yaw: EAST, jump: !jumped_out, ..MoveInput::neutral() };
        jumped_out = true;
        cur_pose = h.step_tick(tick, input, None);
    }
    for _ in 0..8 {
        tick += 1;
        cur_pose = h.step_tick(tick, MoveInput::neutral(), None);
    }
    while metres_x(&cur_pose.position) < 5.35 {
        tick += 1;
        cur_pose = h.step_tick(tick, MoveInput { forward: 40, yaw: EAST, ..MoveInput::neutral() }, None);
    }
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
        let aim = h.predictor.aim(&habitus, look, &h.server_state.position, &h.client).expect("aim hits pit floor");
        let place_at = aim.before.expect("pit offers room to place");
        assert_eq!(place_at, v, "aim before lands back in dug pit voxel {v:?} (x={})", metres_x(&cur_pose.position));
        let seq = h.next_seq;
        tick += 1;
        cur_pose = h.step_tick(tick, MoveInput::neutral(), Some(Build::Place { at: place_at, block: stone, look }));
        if idx == 0 {
            let entry = h.predictor.entry(seq);
            let after =
                h.predictor.aim(&habitus, look, &h.server_state.position, &h.client).expect("aim hits placed block");
            assert_eq!(
                after.hit, place_at,
                "aim reflects predicted place immediately (entry={entry:?}, pose={cur_pose:?})"
            );
        }
    }

    // Walk back East across the refilled pit and jump.
    let mut across_y = lowest_y;
    for step in 0..14u64 {
        tick += 1;
        let input = MoveInput { forward: 127, yaw: EAST, jump: step == 6, ..MoveInput::neutral() };
        cur_pose = h.step_tick(tick, input, None);
        across_y = across_y.max(metres_y(&cur_pose.position));
    }
    h.drain_frames(tick);
    assert!(across_y >= surface_y - 0.02, "player walked across refilled pit ({across_y} vs {surface_y})");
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
    predictor.begin_world(8);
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
    let mut cells = Cells::new(Limit::walk());
    let reach = Reach::of(&habitus, TICK_HZ, Limit::walk());
    let expected =
        step_actor(&mut cells, &reach, &start, MoveInput { forward: 127, yaw: EAST, ..MoveInput::neutral() }, &scene);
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
    let reach_climber = Reach::of(&climber, TICK_HZ, Limit::walk());
    assert!(reach_climber.ray.is_some() && reach_climber.rungs.is_some());

    // Place the actor centered vertically in chunk y=0 (`y = 4.0 m = 8 voxels`) and at an x inside
    // chunk 0 strictly beyond zombie's horizontal reach from the chunk x=1 border (`8.0 m`) while
    // still inside the climber's ladder ray (~5 m).
    let reach_zombie = Reach::of(&non_climber, TICK_HZ, Limit::walk());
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
    p_climber.begin_world(4);
    p_climber.record(Sent { seq: 1, stamp: START_TICK + 1, input: MoveInput::neutral(), build: None });
    assert_eq!(
        p_climber.rebase(&base_climber, START_TICK + 1, &r_climber, &scene),
        Shown::Authority(Why::Missing),
        "cold chunk inside climber's ladder ray/rung reach must stall replay"
    );

    // Non-climber at the same spot has no ladder ray/rungs into chunk (1, 0, 0) and predicts cleanly.
    let base_zombie = Base { state: start_zombie, ..base_climber };
    let mut p_zombie = Predictor::new();
    p_zombie.begin_world(4);
    p_zombie.record(Sent { seq: 1, stamp: START_TICK + 1, input: MoveInput::neutral(), build: None });
    assert!(
        matches!(p_zombie.rebase(&base_zombie, START_TICK + 1, &r_zombie, &scene), Shown::Predicted(_)),
        "non-climber whose reach stays inside chunk 0 predicts cleanly"
    );
}

/// Guards `step5-review.md` Medium 1 inside `Predictor::rebase`: when a multi-tick faceted replay
/// exhausts `REPLAY_SWEEPS` (5,200), `rebase` drops the replay to `Why::Missing`, counts a stall,
/// and restores pending build judgements.
#[test]
fn exhausted_faceted_replay_budget_falls_back_to_missing() {
    // Tight roofed gully matching `cap_tests::gully_band`: ~384 sweeps per tick, exhausting 5,200
    // sweeps well within 20 ticks. Include cx = -1 so all chunks in reach are resident and only
    // `REPLAY_SWEEPS` triggers fallback.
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
    predictor.begin_world(4);
    let base =
        Base { tick: START_TICK, state: start, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };
    assert_eq!(predictor.rebase(&base, START_TICK, &r, &gully), Shown::Predicted(start));

    let input = MoveInput { forward: 127, yaw: 12_000, ..MoveInput::neutral() };
    for seq in 1..=24u32 {
        predictor.record(Sent { seq, stamp: START_TICK + u64::from(seq), input, build: None });
    }
    let shown = predictor.rebase(&base, START_TICK + 24, &r, &gully);
    assert_eq!(shown, Shown::Authority(Why::Missing), "exhausted REPLAY_SWEEPS drops replay to Why::Missing");
    assert_eq!(predictor.counts().stalls, 1, "exhausted replay counts as a stall");

    // A short 2-tick replay afterwards works normally (Drop cleared replay_exhausted/replay_left).
    let mut short = Predictor::new();
    short.begin_world(4);
    assert_eq!(short.rebase(&base, START_TICK, &r, &gully), Shown::Predicted(start));
    for seq in 1..=2u32 {
        short.record(Sent { seq, stamp: START_TICK + u64::from(seq), input, build: None });
    }
    assert!(matches!(short.rebase(&base, START_TICK + 2, &r, &gully), Shown::Predicted(_)));
}
