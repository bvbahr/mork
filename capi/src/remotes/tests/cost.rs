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
    let shared = SharedContent::load(&mork_test_support::content::compiled("base")).expect("the base content loads");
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
    let shared = SharedContent::load(&mork_test_support::content::compiled("base")).expect("the base content loads");
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("the zombie");
    with_tables_of(u32::from(WALKERS), |rigs, table, _, _| {
        for mix in [Mix::Spread, Mix::OneTick, Mix::Heard] {
            run(rigs, table, kind, mix, false);
        }
        run(rigs, table, kind, Mix::Heard, true);
    });
}
