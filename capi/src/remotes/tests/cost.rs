//! What hearing and easing a near horde costs a frame, a printed figure:
//! `cargo test --release -p mork-capi --lib -- --ignored --exact --nocapture remotes::tests::cost::easing_cost`.

#![allow(clippy::cast_precision_loss)] // ticks of a few seconds

use super::*;
use mork_core::thread_cpu;

const HZ: u32 = SHIPPED_TICK_HZ;
const WALKERS: u16 = 256;
/// Seconds of frames at 60 a second, two to a tick.
const FRAMES: u32 = 60 * 20;

/// The ground, counting what is asked of it.
struct Counted {
    ground: Ground,
    asked: std::cell::Cell<u64>,
}

impl Solids for Counted {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        self.asked.set(self.asked.get() + 1);
        self.ground.solid(voxel)
    }
}

impl Ladders for Counted {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.ground.ladder(voxel)
    }
}

impl facets::Ground for Counted {
    fn chunk(&self, _: ChunkPos) -> Option<&facets::ChunkGround> {
        None
    }
}

impl RemoteTerrain for Counted {}

fn origin() -> MorkPosition {
    MorkPosition { offset: [0.0; 3], ..CAMERA }
}

/// The walker `id` as its word of `tick` has it: walking across at 3 m/s from its own place.
fn walker(kind: u8, id: u16, tick: u32) -> ActorWire {
    let [x, z] = [f32::from(id % 16) * 0.5, f32::from(id / 16)];
    let position = origin().moved([x + 3.0 * tick as f32 / HZ as f32, 0.001, z]).expect("near");
    let state = ActorState { position, velocity: [3.0, 0.0, 0.0], grounded: true, ..ActorState::default() };
    ActorWire { id, incarnation: 1, kind, state, ..ActorWire::default() }
}

/// The others a player is told of every tick (`world.told.others_every_tick`); the rest are told in turn.
const EVERY_TICK: u16 = 16;

/// When the walkers are told.
#[derive(Clone, Copy)]
enum Mix {
    /// Each once a floor interval, spread over its ticks.
    Spread,
    /// Each once a floor interval, all on one tick, as after a stall.
    OneTick,
    /// As a player hears a server: `EVERY_TICK` of them each tick, the rest spread over the interval.
    Heard,
}

impl Mix {
    const fn named(self) -> &'static str {
        match self {
            Self::Spread => "spread over the interval",
            Self::OneTick => "all on one tick",
            Self::Heard => "16 every tick and the rest spread",
        }
    }

    /// Whether the walker `id` is told at `tick`.
    fn tells(self, id: u16, tick: u32) -> bool {
        match self {
            Self::Heard if id < EVERY_TICK => true,
            Self::Spread | Self::Heard => (tick + u32::from(id) % 15).is_multiple_of(15),
            Self::OneTick => tick.is_multiple_of(15),
        }
    }
}

/// Runs the walkers, told as `mix` has it, and prints the frames' cost. When `placed` is true, every frame looks back
/// as though a block was just put down.
fn run(rigs: &Rigs<'_>, table: &mut Table<'_>, kind: u8, mix: Mix, placed: bool) {
    let shared = crate::tests_support::base_shared();
    let habitus = shared.actors().habitus_table();
    let hunt = shared.actors().hunt_table();
    let slots = usize::from(WALKERS);
    let easing = || Easing::new(SHIPPED_EASING);
    let bytes = Arena::measure(|arena| Remotes::new(arena, slots, slots, easing(), &habitus, &hunt, HZ).map(drop))
        .expect("the footprint measures");
    let mut block = OwnedBlock::new(bytes);
    let arena = block.arena();
    let mut remotes =
        Remotes::new(&arena, slots, slots, easing(), &habitus, &hunt, HZ).expect("the block is the footprint");
    let ground = Counted { ground: Ground(vec![below(0.0)]), asked: std::cell::Cell::new(0) };
    let mut told: Vec<_> = (0..WALKERS).map(|id| ToldActor { wire: walker(kind, id, 0), silent: 0 }).collect();
    let mut heard = vec![0_u32; slots];
    let dt = 1.0 / 60.0;
    let (mut frames, mut most, mut asked) = (Vec::new(), (0, std::time::Duration::ZERO), 0);
    for frame in 0..FRAMES {
        let tick = frame / 2;
        let ticked = frame % 2 == 0;
        let mut words = 0;
        if ticked {
            for id in 0..WALKERS {
                let slot = usize::from(id);
                if tick > 0 && mix.tells(id, tick) {
                    told[slot].wire = walker(kind, id, tick);
                    heard[slot] = tick;
                    words += 1;
                }
                told[slot].silent = u64::from(tick - heard[slot]);
            }
        }
        if placed {
            remotes.placed_at(u64::from(frame) + 1);
        }
        let before = ground.asked.get();
        let started = thread_cpu::used();
        if ticked {
            remotes.follow(rigs, table, &told, u64::from(tick) + 1, u16::MAX, Some(&ground));
        }
        remotes.advance(table, dt, false, Some(&ground));
        let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
        table.pump(rigs, dt, CAMERA, None).expect("pumps");
        // Past the first second, in which every walker is made.
        if frame >= 60 {
            frames.push(took);
            asked += ground.asked.get() - before;
            if words > most.0 || (words == most.0 && took > most.1) {
                most = (words, took);
            }
        }
    }
    remotes.follow(rigs, table, &[], u64::from(FRAMES), u16::MAX, Some(&ground));
    frames.sort_unstable();
    let at = |percent: usize| frames[(frames.len() - 1) * percent / 100].as_micros();
    let look_back = if placed { ", look back every frame" } else { "" };
    println!(
        "easing cost [{}]: {WALKERS} walkers, words {}{look_back}; a frame p50 {} us, p99 {} us, max {} us; most \
         words {} in a frame, its worst {} us; {} voxels asked a frame",
        thread_cpu::CLOCK,
        mix.named(),
        at(50),
        at(99),
        at(100),
        most.0,
        most.1.as_micros(),
        asked / frames.len() as u64,
    );
}

#[test]
#[ignore = "a measurement, run by name"]
fn easing_cost() {
    let shared = crate::tests_support::base_shared();
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("the zombie");
    with_tables_of(u32::from(WALKERS), |rigs, table, _, _| {
        for mix in [Mix::Spread, Mix::OneTick, Mix::Heard] {
            run(rigs, table, kind, mix, false);
        }
        run(rigs, table, kind, Mix::Heard, true);
    });
}

/// The ground the crowd is on: as grown, which most of a world is, or the worst case for faceted sweeps, with an edit in
/// every cell it crosses.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Land {
    Field,
    Slope,
    DugSlope,
}

impl Land {
    const fn named(self) -> &'static str {
        match self {
            Self::Field => "field",
            Self::Slope => "slope",
            Self::DugSlope => "dug slope",
        }
    }

    /// How steep it is, as its tangent: a slope is one of 30 degrees.
    fn tangent(self) -> f64 {
        if self == Self::Field { 0.0 } else { 30.0_f64.to_radians().tan() }
    }
}

/// Builds the faceted ground of `land` around `CAMERA`.
fn ground_of(land: Land) -> FacetGround {
    use mork_core::movement::facets::{CELL_VOXELS, ChunkGround, Mark, NODES, NODES_A_SIDE};
    use mork_core::world::coords::EDGE;

    let tan = land.tangent();
    let base = ChunkPos::new(CAMERA.chunk[0], CAMERA.chunk[1], CAMERA.chunk[2]);
    let mut chunks = std::collections::BTreeMap::new();
    for dx in -1..=3 {
        for dy in -1..=3 {
            for dz in -1..=3 {
                let pos = ChunkPos::new(base.x + dx, base.y + dy, base.z + dz);
                let mut nodes = [0_i16; NODES];
                for ny in 0..NODES_A_SIDE {
                    for nz in 0..NODES_A_SIDE {
                        for nx in 0..NODES_A_SIDE {
                            let vx = f64::from(
                                dx * i32::try_from(EDGE).expect("edge")
                                    + i32::try_from(nx * CELL_VOXELS).expect("cell"),
                            );
                            let vy = f64::from(
                                dy * i32::try_from(EDGE).expect("edge")
                                    + i32::try_from(ny * CELL_VOXELS).expect("cell"),
                            );
                            let depth = (4.0 + vx * tan) - vy;
                            #[allow(clippy::cast_possible_truncation)]
                            let q = (depth * 256.0).floor().clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
                            nodes[(ny * NODES_A_SIDE + nz) * NODES_A_SIDE + nx] = q;
                        }
                    }
                }
                let mut cg = ChunkGround::new(nodes);
                if land != Land::DugSlope {
                    chunks.insert(pos, cg);
                    continue;
                }
                // Mark one non-blocking voxel inside every 4x4x4 cell that contains the slope
                // surface (a dug voxel in open air at the top-low corner, or a placed voxel below
                // the surface at the bottom-high corner) so 100% of surface cells take the mixed
                // edited `voxel_pieces` path while all 256 walkers stay on the slanted facets and
                // run both box and centre sweeps every frame.
                for cy in 0..4 {
                    for cz in 0..4 {
                        for cx in 0..4 {
                            let vx_start = dx * i32::try_from(EDGE).expect("edge") + i32::try_from(cx * 4).expect("cx");
                            let vx_end = vx_start + 4;
                            let floor_y = dy * i32::try_from(EDGE).expect("edge") + i32::try_from(cy * 4).expect("cy");
                            let ceil_y = floor_y + 4;
                            let surf_low = 4.0 + f64::from(vx_start) * tan;
                            let surf_high = 4.0 + f64::from(vx_end) * tan;
                            if surf_high > f64::from(floor_y) && surf_low < f64::from(ceil_y) {
                                // Cell intersects the slope surface: mark one corner voxel away from the surface.
                                if f64::from(ceil_y - 1) > surf_low + 0.5 {
                                    cg.set_mark([cx * 4, cy * 4 + 3, cz * 4], Some(Mark::Nothing));
                                } else {
                                    cg.set_mark([cx * 4 + 3, cy * 4, cz * 4 + 3], Some(Mark::Whole));
                                }
                            }
                        }
                    }
                }
                chunks.insert(pos, cg);
            }
        }
    }
    FacetGround { chunks, ladders: Vec::new(), walk: facets::Limit::FIFTY_DEGREES }
}

/// How the crowd on faceted ground is told.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Gait {
    Standing,
    Walking,
    /// Walking, and looking back every frame as though a block was just put down.
    WalkingByBlocks,
    /// In the air close above the ground and flying into it, so that every one is held by it across and down.
    Falling,
}

impl Gait {
    const fn named(self) -> &'static str {
        match self {
            Self::Standing => "standing",
            Self::Walking => "walking",
            Self::WalkingByBlocks => "walking, look back every frame",
            Self::Falling => "falling",
        }
    }
}

/// How many parts of their ways the remotes have walked since `before`, which is brought up to now.
fn parts_walked(remotes: &Remotes<'_>, before: &mut [(u64, usize)]) -> usize {
    let mut parts = 0;
    for (remote, before) in remotes.made().zip(before) {
        let now = (remote.told_tick, if remote.carry.stepped { remote.carry.walked } else { 0 });
        parts += now.1 - if now.0 == before.0 { before.1 } else { 0 };
        *before = now;
    }
    parts
}

fn run_faceted(rigs: &Rigs<'_>, table: &mut Table<'_>, kind: u8, land: Land, ground: &FacetGround, gait: Gait) {
    let shared = crate::tests_support::base_shared();
    let habitus = shared.actors().habitus_table();
    let hunt = shared.actors().hunt_table();
    let zombie_h = *habitus.of(kind).expect("zombie habitus");
    let slots = usize::from(WALKERS);
    let easing = || Easing::new(SHIPPED_EASING);
    let bytes = Arena::measure(|arena| Remotes::new(arena, slots, slots, easing(), &habitus, &hunt, HZ).map(drop))
        .expect("the footprint measures");
    let mut block = OwnedBlock::new(bytes);
    let arena = block.arena();
    let mut remotes =
        Remotes::new(&arena, slots, slots, easing(), &habitus, &hunt, HZ).expect("the block is the footprint");
    remotes.set_walk(Some(facets::Limit::FIFTY_DEGREES));

    let tan = land.tangent();
    let speed = if gait == Gait::Standing { 0.0_f32 } else { 3.0_f32 };
    let falling = gait == Gait::Falling;
    let (above, down) = if falling { (0.3, -2.0) } else { (0.0, 0.0) };
    let wire_at = |id: u16, tick: u32| {
        let base_x = 1.0 + f32::from(id % 16) * 0.8;
        let base_z = 1.0 + f32::from(id / 16) * 1.1;
        // To and fro, so that the walkers stay on the ground there is and none is put anywhere at once.
        let along = (speed * tick as f32 / HZ as f32) % 20.0;
        let (travel, speed) = if along < 10.0 { (along, speed) } else { (20.0 - along, -speed) };
        let x = base_x + travel;
        #[allow(clippy::cast_possible_truncation)]
        let y = (2.0 + f64::from(x) * tan) as f32 + zombie_h.radius * (tan as f32) + above;
        let position = origin().moved([x, y, base_z]).expect("near");
        let velocity = [speed, down, 0.0];
        let state = ActorState { position, velocity, grounded: !falling, ..ActorState::default() };
        ActorWire { id, incarnation: 1, kind, state, ..ActorWire::default() }
    };

    let mut told: Vec<_> = (0..WALKERS).map(|id| ToldActor { wire: wire_at(id, 0), silent: 0 }).collect();
    let mut heard = vec![0_u32; slots];
    let dt = 1.0 / 60.0;
    let bench_frames = 60 * 6; // 1 s warmup + 5 s measured (300 frames)
    let mut frames = Vec::with_capacity(bench_frames as usize);
    let (mut before, mut parts) = (vec![(0, 0); slots], 0);
    for frame in 0..bench_frames {
        let tick = frame / 2;
        let ticked = frame % 2 == 0;
        if ticked {
            for id in 0..WALKERS {
                let slot = usize::from(id);
                if tick > 0 && Mix::Heard.tells(id, tick) {
                    told[slot].wire = wire_at(id, tick);
                    heard[slot] = tick;
                }
                told[slot].silent = u64::from(tick - heard[slot]);
            }
        }
        if gait == Gait::WalkingByBlocks {
            remotes.placed_at(u64::from(frame) + 1);
        }
        let started = thread_cpu::used();
        if ticked {
            remotes.follow(rigs, table, &told, u64::from(tick) + 1, u16::MAX, Some(ground));
        }
        remotes.advance(table, dt, false, Some(ground));
        let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
        table.pump(rigs, dt, CAMERA, None).expect("pumps");
        let walked = parts_walked(&remotes, &mut before);
        if frame >= 60 {
            frames.push(took);
            parts += walked;
        }
    }
    let active_slope = (0..WALKERS).filter(|&id| entry(&remotes, id).slope_drop > 0.10).count();
    remotes.follow(rigs, table, &[], u64::from(bench_frames), u16::MAX, Some(ground));
    frames.sort_unstable();
    let at = |percent: usize| frames[(frames.len() - 1) * percent / 100].as_micros();
    println!(
        "faceted cost [{}]: {WALKERS} on a {}, {}: a frame p50 {} us, p99 {} us, max {} us; {} parts walked",
        thread_cpu::CLOCK,
        land.named(),
        gait.named(),
        at(50),
        at(99),
        at(100),
        parts / frames.len(),
    );
    let expected = if falling || land == Land::Field { 0 } else { usize::from(WALKERS) };
    assert_eq!(active_slope, expected, "all {WALKERS} walkers must be lowered on a slope, unless in the air");
}

#[test]
#[ignore = "a measurement, run by name"]
fn faceted_ground_cost() {
    let shared = crate::tests_support::base_shared();
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("the zombie");
    for land in [Land::Field, Land::Slope, Land::DugSlope] {
        let ground = ground_of(land);
        with_tables_of(u32::from(WALKERS), |rigs, table, _, _| {
            for gait in [Gait::Standing, Gait::Walking, Gait::WalkingByBlocks, Gait::Falling] {
                run_faceted(rigs, table, kind, land, &ground, gait);
            }
        });
    }
}
