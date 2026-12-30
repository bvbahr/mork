//! Standing-plant collision tests for faceted player movement (`DESIGN-obstacles.md` §1, §2, commit 3a):
//! `Walker::look` debug-assert fallback on a trunk at a steep bank, `step_up` low-rock gate
//! (untouched, dug-pit rise, low roof), `headroom_sweep` overhead skirt without side widening,
//! §2 mirrored grazing / 45-degree diagonal / wedges + bare-ground bit-exactness, and `stand`
//! cold-neighbour & cross-seam safety.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "small test coordinates and synthetic plant fixtures"
)]

use std::collections::{BTreeMap, BTreeSet};

use super::patches::Store;
use super::tests::ground_of;
use super::walk_tests::{LIMIT, ahead, metres, player, position, striding, tan, under};
use super::*;
use crate::content::Toughness;
use crate::movement::{ActorState, MoveInput};
use crate::world::map::Q;
use crate::world::plants::{ColumnPlants, Plant, PlantId, PlantKind, PlantRules, PlantShape};
use crate::world::{ChunkPos, ColumnPos};

const KIND_ROCK_LOW: u8 = 0;
const KIND_ROCK_TALL: u8 = 1;
pub(super) const KIND_TRUNK: u8 = 2;
const KIND_BOULDER: u8 = 3;
const KIND_SNAG: u8 = 4;
const KIND_ROCK_JUMP: u8 = 5;

const EAST: u16 = 16_384;
const NORTH: u16 = 32_768;
const WEST: u16 = 49_152;
const SOUTH_EAST: u16 = 8_192;
const NORTH_EAST: u16 = 24_576;
const SOUTH_WEST: u16 = 57_344;

pub(super) fn test_plant_rules() -> PlantRules {
    let t = Toughness { threshold: 6, durability: 80 };
    PlantRules {
        kinds: vec![
            // 0: 0.44 m low rock (steppable on flat untouched ground, <= 0.60 m)
            PlantKind { shape: PlantShape::RockLow, radius_mm: 400, height_mm: 440, tree: false, toughness: t },
            // 1: 0.25 m rock (0.75 m total rise above a 1-voxel dug pit)
            PlantKind { shape: PlantShape::RockMid, radius_mm: 400, height_mm: 250, tree: false, toughness: t },
            // 2: 0.50 m radius, 6.0 m tall tree trunk
            PlantKind { shape: PlantShape::PineLow, radius_mm: 500, height_mm: 6_000, tree: true, toughness: t },
            // 3: 1.50 m radius, 1.30 m tall flat-top boulder
            PlantKind { shape: PlantShape::Boulder, radius_mm: 1_500, height_mm: 1_300, tree: false, toughness: t },
            // 4: 0.35 m radius, 2.40 m tall non-flat-top snag
            PlantKind { shape: PlantShape::Snag, radius_mm: 350, height_mm: 2_400, tree: true, toughness: t },
            // 5: 0.45 m radius, 0.85 m tall jumpable flat-top rock (> 0.60 m step, < jump apex)
            PlantKind { shape: PlantShape::RockMid, radius_mm: 450, height_mm: 850, tree: false, toughness: t },
        ],
        countries: Vec::new(),
    }
}

/// Converts metres to `Q`ths of a voxel (`256` per `0.5 m` = `512` per metre).
fn m_to_q(m: f64) -> i64 {
    (m * f64::from(2 * Q as i32)).round() as i64
}

pub(super) fn make_plant(x_m: f64, z_m: f64, ground_m: f64, steep: i64, kind: u8) -> Plant {
    Plant { at: [m_to_q(x_m), m_to_q(z_m)], height: m_to_q(ground_m), steep, kind, large: false, look: 0 }
}

/// Faceted ground store augmented with deterministic synthetic standing plants and optional cold
/// plant columns.
pub(super) struct PlantedStore {
    pub(super) store: Store,
    rules: Option<PlantRules>,
    columns: BTreeMap<ColumnPos, ColumnPlants>,
    cold: BTreeSet<ColumnPos>,
}

impl PlantedStore {
    pub(super) fn new(store: Store) -> Self {
        Self { store, rules: Some(test_plant_rules()), columns: BTreeMap::new(), cold: BTreeSet::new() }
    }

    pub(super) fn add_plant(&mut self, col: ColumnPos, cell: usize, plant: Plant) {
        let entry = self.columns.entry(col).or_insert(ColumnPlants::EMPTY);
        entry.plants[cell] = Some(plant);
    }

    pub(super) fn set_cold(&mut self, col: ColumnPos) {
        self.cold.insert(col);
    }

    pub(super) fn set_warm(&mut self, col: ColumnPos) {
        self.cold.remove(&col);
    }
}

impl Ground for PlantedStore {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.store.chunk(at)
    }

    fn plant_rules(&self) -> Option<&PlantRules> {
        self.rules.as_ref()
    }

    fn plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
        if self.cold.contains(&at) {
            return None;
        }
        Some(self.columns.get(&at).copied().unwrap_or(ColumnPlants::EMPTY))
    }
}

impl crate::movement::Ladders for PlantedStore {
    fn ladder(&self, _voxel: [i32; 3]) -> Option<crate::world::block::Facing> {
        None
    }
}

#[derive(Default)]
struct Spy {
    stepped: Vec<(Aabb, Aabb, i32, i32)>,
    refused: Vec<Refused>,
    ended: Vec<Face>,
}

impl Watch for Spy {
    fn stepped(&mut self, from: &Aabb, to: &Aabb, here: i32, there: i32) {
        self.stepped.push((*from, *to, here, there));
    }

    fn refused(&mut self, why: Refused) {
        self.refused.push(why);
    }

    fn ended(&mut self, face: Face) {
        self.ended.push(face);
    }
}

fn fill_cubes(store: &mut Store, low: [i32; 3], high: [i32; 3]) {
    for x in low[0]..high[0] {
        for y in low[1]..high[1] {
            for z in low[2]..high[2] {
                store.set_mark([x, y, z], Some(Mark::Whole));
            }
        }
    }
}

/// Rule 1 (`DESIGN-obstacles.md` commit 3a): on a 60° bank that does not bear the body on its own,
/// a trunk standing directly downhill arrests the slide within `PROBE`. `Walker::look` must fall
/// back to `slides_little()` so its `debug_assert_eq!(borne, fall)` holds and the body reports
/// borne cleanly.
#[test]
fn look_fallback_holds_on_trunk_at_steep_bank() {
    let slope = tan(60.0);
    // Surface y_voxels = 12 - (x_voxels - 4) * tan(60°): at x = 2.0 m (4 voxels), y = 6.0 m.
    let store = under(move |x, _| 12.0 - (x - 4.0) * slope);
    let mut ground = PlantedStore::new(store);
    let habitus = player();
    let reach = Reach::of(&habitus, 30, LIMIT);
    let body = BodyBox::new(habitus.radius, habitus.height);
    // Put the player on the 60° face at x = 2.0 m, z = 4.0 m.
    let surface_y = |x_m: f64| 6.0 - (x_m - 2.0) * slope;
    let mut cells = Cells::new(LIMIT);
    // Find exact resting height on the bare 60° bank first.
    let feet_x = 2.0;
    let feet_z = 4.0;
    let drop_from = position([feet_x as f32, (surface_y(feet_x) + 1.0) as f32, feet_z as f32]);
    let start_feet = feet_of(&drop_from);
    let start_box = body.at(start_feet);
    let mut bounds = start_box;
    bounds.low[1] -= 2 * METRE;
    cells.gather(&ground.store, ChunkPos::new(0, 0, 0), &bounds).expect("gather bank");
    let drop = cells.sweep_actor(&start_box, body.radius, Axis::Y, -2 * METRE);
    assert!(drop.met.is_some(), "bank is below drop start");
    let on_bank = drop_from.moved([0.0, drop.moved as f32 / METRE as f32, 0.0]).expect("on bank");
    let [bx, by, bz] = metres(&ActorState { position: on_bank, ..ActorState::default() });

    // Place a 0.50 m trunk directly downhill (+X) just touching the player's circle (`R = 0.85 m`):
    // downhill slide is blocked within PROBE while the bank itself is 60° > 50°!
    let trunk_x = f64::from(bx) + f64::from(habitus.radius) + 0.50 + 0.002;
    let steep_q10 = (slope * 1024.0).round() as i64;
    ground.add_plant(
        ColumnPos::new(0, 0),
        0,
        make_plant(trunk_x, f64::from(bz), surface_y(trunk_x), steep_q10, KIND_TRUNK),
    );

    // Bare bank does NOT bear the player, whereas the trunk downhill arrests the slide.
    assert!(!rests_on(&mut cells, &reach, &on_bank, &ground.store), "bare 60° bank does not bear");
    assert!(
        rests_on(&mut cells, &reach, &on_bank, &ground),
        "trunk right downhill stops slide within PROBE without panicking Walker::look's debug_assert"
    );
    let mut state = ActorState { position: on_bank, grounded: true, ..ActorState::default() };
    for _ in 0..10 {
        state = step(&mut cells, &reach, &state, MoveInput::neutral(), &ground, &mut ());
        assert!(!overlaps(&mut cells, &habitus, &state.position, &ground), "never overlaps trunk or bank");
        assert_eq!(cells.outside(), 0);
    }
    assert!(
        metres(&state)[1] >= by - 0.10,
        "trunk stops player from sliding down the 60° bank ({by} -> {})",
        metres(&state)[1]
    );
}

/// Rule 2 (`DESIGN-obstacles.md` commit 3a): `step_up` climbs a `0.44 m` rock on flat untouched
/// ground (`!marked`), rejects a `0.75 m` rock rise beside a 1-voxel dug pit (`Refused::Count` or
/// `Refused::Height`), and rejects a `0.44 m` rock under a `2.0 m` roof (`Refused::Roof`).
#[test]
fn step_up_low_rock_gate_untouched_dug_and_roof() {
    let habitus = striding(0.35);
    let reach = Reach::of(&habitus, 30, LIMIT);
    let mut cells = Cells::new(LIMIT);

    // Part A: 0.44 m low rock on untouched flat ground at y = 2.0 m (4 voxels).
    let flat = under(|_, _| 4.0);
    let mut untouched = PlantedStore::new(flat);
    untouched.add_plant(ColumnPos::new(0, 0), 0, make_plant(4.0, 4.0, 2.0, 0, KIND_ROCK_LOW));
    let mut state = ActorState { position: position([3.0, 2.0, 4.0]), grounded: true, ..ActorState::default() };
    let mut spy = Spy::default();
    for _ in 0..3 {
        state = step(&mut cells, &reach, &state, ahead(EAST), &untouched, &mut spy);
        assert!(!overlaps(&mut cells, &habitus, &state.position, &untouched));
        assert_eq!(cells.outside(), 0);
    }
    assert!(!spy.stepped.is_empty(), "step_up climbs 0.44 m low rock on untouched ground");
    assert!(
        (metres(&state)[1] - 2.44).abs() < 0.02 && state.grounded,
        "landed grounded atop 0.44 m rock: pos={:?} grounded={}",
        metres(&state),
        state.grounded
    );

    // Part B: 1-voxel dug pit at y = 1.5 m beside untouched ground at y = 2.0 m holding a 0.25 m
    // rock right at the rim (x = 4.15 m, radius 0.40 m -> edge at 3.75 m, top at 2.25 m -> total
    // rise 0.75 m > 0.60 m step_height while `there - here == 1` across the pit rim).
    let mut dug_store = under(|_, _| 4.0);
    for vx in 4..8 {
        for vz in 6..11 {
            dug_store.set_mark([vx, 3, vz], Some(Mark::Nothing));
        }
    }
    let mut dug_ground = PlantedStore::new(dug_store);
    dug_ground.add_plant(ColumnPos::new(0, 0), 0, make_plant(4.15, 4.0, 2.0, 0, KIND_ROCK_TALL));
    let mut dug_state = ActorState { position: position([3.1, 1.5, 4.0]), grounded: true, ..ActorState::default() };
    let mut dug_spy = Spy::default();
    for _ in 0..8 {
        dug_state = step(&mut cells, &reach, &dug_state, ahead(EAST), &dug_ground, &mut dug_spy);
        assert!(!overlaps(&mut cells, &habitus, &dug_state.position, &dug_ground));
        assert_eq!(cells.outside(), 0);
    }
    assert!(
        metres(&dug_state)[1] < 1.60,
        "must NOT step up 0.75 m from dug pit onto 0.25 m rock (y={})",
        metres(&dug_state)[1]
    );
    assert!(
        dug_spy.refused.iter().any(|r| matches!(r, Refused::High | Refused::Count(..))),
        "expected step_up refusal for 0.75 m rock rise beside dug pit, got {:?}",
        dug_spy.refused
    );

    // Part C: 0.44 m low rock under a low roof at y = 4.0 m (2.0 m above floor, leaving 1.56 m < 1.80 m player height).
    let mut roof_store = under(|_, _| 4.0);
    fill_cubes(&mut roof_store, [6, 8, 6], [11, 9, 11]);
    let mut roof_ground = PlantedStore::new(roof_store);
    roof_ground.add_plant(ColumnPos::new(0, 0), 0, make_plant(4.0, 4.0, 2.0, 0, KIND_ROCK_LOW));
    let mut roof_state = ActorState { position: position([3.0, 2.0, 4.0]), grounded: true, ..ActorState::default() };
    let mut roof_spy = Spy::default();
    for _ in 0..6 {
        roof_state = step(&mut cells, &reach, &roof_state, ahead(EAST), &roof_ground, &mut roof_spy);
        assert!(!overlaps(&mut cells, &habitus, &roof_state.position, &roof_ground));
        assert_eq!(cells.outside(), 0);
    }
    assert!(
        metres(&roof_state)[1] < 2.20,
        "must NOT step up 0.44 m rock under 2.0 m roof (y={})",
        metres(&roof_state)[1]
    );
    assert!(
        roof_spy.refused.contains(&Refused::Roof),
        "expected Refused::Roof under 2.0 m ceiling, got {:?}",
        roof_spy.refused
    );
}

/// Rule 3 (`DESIGN-obstacles.md` commit 3a): `headroom_sweep` catches an overhead plant slope skirt
/// overhanging the swept path, while a trunk standing just outside `R = r_b + r_p` beside the path
/// (inside a naive widened AABB) does NOT block `headroom_sweep` or `step_up`.
#[test]
fn headroom_sweep_catches_overhead_skirt_without_side_widening() {
    let habitus = striding(0.35);
    let reach = Reach::of(&habitus, 30, LIMIT);
    let body = BodyBox::new(habitus.radius, habitus.height);
    let mut cells = Cells::new(LIMIT);

    // Part A: overhead plant slope skirt whose `base_y` hangs at y = 4.0 m over the path
    // (`ground_y = 4.25 m`, `steep = 0`, `VOXEL/2 = 0.25 m` -> `base_y = 4.0 m`).
    // Player walks on y = 2.0 m (head at 3.80 m) toward a 0.44 m rock (needs +0.44 m headroom ->
    // 4.24 m > 4.0 m skirt base).
    let flat = under(|_, _| 4.0);
    let mut skirt_ground = PlantedStore::new(flat);
    skirt_ground.add_plant(ColumnPos::new(0, 0), 0, make_plant(4.0, 4.0, 2.0, 0, KIND_ROCK_LOW));
    // Overhead trunk perched on a terrace above at y = 4.25 m -> skirt bottom at 4.00 m.
    skirt_ground.add_plant(ColumnPos::new(0, 0), 1, make_plant(3.9, 4.0, 4.25, 0, KIND_TRUNK));

    // Direct `headroom_sweep` check over the path [3.2 -> 3.6, z = 4.0].
    let metre = f64::from(METRE);
    let c0 = [(3.2 * metre).round() as i32, (4.0 * metre).round() as i32];
    let c1 = [(3.6 * metre).round() as i32, (4.0 * metre).round() as i32];
    let head_y = (3.8 * metre).round() as i32;
    let head = Aabb {
        low: [c0[0].min(c1[0]) - body.radius, head_y, c0[1].min(c1[1]) - body.radius],
        high: [c0[0].max(c1[0]) + body.radius, head_y, c0[1].max(c1[1]) + body.radius],
    };
    let bounds = Aabb {
        low: [head.low[0] - METRE, head.low[1] - METRE, head.low[2] - METRE],
        high: [head.high[0] + METRE, head.high[1] + METRE, head.high[2] + METRE],
    };
    cells.gather(&skirt_ground, ChunkPos::new(0, 0, 0), &bounds).expect("gather overhead skirt");
    cells.confine(bounds);
    let rise = (0.44 * metre).round() as i32;
    let hit = cells.headroom_sweep(&head, body.radius, c0, c1, rise);
    assert_eq!(hit.met, Some(Face::Cut), "overhead skirt bottom cap hits as Face::Cut: {hit:?}");
    let expected_gap = (0.20 * metre).round() as i32;
    assert!(
        (hit.moved - expected_gap).abs() <= 4,
        "headroom_sweep stops at 0.20 m skirt bottom ({} vs {expected_gap})",
        hit.moved
    );

    // And full `step_up` refuses the rock under the overhead skirt with `Refused::Roof`.
    let mut s_state = ActorState { position: position([3.1, 2.0, 4.0]), grounded: true, ..ActorState::default() };
    let mut s_spy = Spy::default();
    for _ in 0..6 {
        s_state = step(&mut cells, &reach, &s_state, ahead(EAST), &skirt_ground, &mut s_spy);
        assert!(!overlaps(&mut cells, &habitus, &s_state.position, &skirt_ground));
    }
    assert!(metres(&s_state)[1] < 2.20, "overhead skirt blocks stepping up onto 0.44 m rock");
    assert!(s_spy.refused.contains(&Refused::Roof), "overhead skirt triggers Refused::Roof: {:?}", s_spy.refused);

    // Part B: trunk beside the path at z = 4.0 + 0.86 m (`R = 0.35 + 0.50 = 0.85 m < 0.86 m`,
    // strictly clear of the swept circle, yet inside a naive half-width widening of `0.35 + 0.50 + 0.10`).
    let mut side_ground = PlantedStore::new(under(|_, _| 4.0));
    side_ground.add_plant(ColumnPos::new(0, 0), 0, make_plant(4.0, 4.0, 2.0, 0, KIND_ROCK_LOW));
    side_ground.add_plant(ColumnPos::new(0, 0), 1, make_plant(3.5, 4.86, 2.0, 0, KIND_TRUNK));

    cells.gather(&side_ground, ChunkPos::new(0, 0, 0), &bounds).expect("gather side trunk");
    cells.confine(bounds);
    let clear = cells.headroom_sweep(&head, body.radius, c0, c1, rise);
    assert_eq!(clear.met, None, "trunk at 0.86 m > R=0.85 m beside the path must NOT block headroom_sweep: {clear:?}");

    let mut b_state = ActorState { position: position([3.0, 2.0, 4.0]), grounded: true, ..ActorState::default() };
    let mut b_spy = Spy::default();
    for _ in 0..3 {
        b_state = step(&mut cells, &reach, &b_state, ahead(EAST), &side_ground, &mut b_spy);
        assert!(!overlaps(&mut cells, &habitus, &b_state.position, &side_ground));
        assert_eq!(cells.outside(), 0);
    }
    assert!(!b_spy.stepped.is_empty(), "side trunk at 0.86 m does not block stepping up onto rock");
    assert!((metres(&b_state)[1] - 2.44).abs() < 0.02, "climbed rock cleanly: {:?}", metres(&b_state));
}

/// Rule 4 (`DESIGN-obstacles.md` §2 case 1 & commit 3a): mirrored grazing (`R = 0.85 m`), 45°
/// diagonal approaches (dead-on and off-centre), and trunks wedged beside a wall (`Mark::Whole`),
/// a steep 55° bank, and a low `2.0 m` ceiling all preserve zero post-step overlap and zero
/// out-of-reach reads; bare ground with `plant_rules = Some` and empty columns matches
/// `plant_rules = None` bit-for-bit.
#[test]
fn grazing_diagonal_wedges_and_bare_ground_parity() {
    let habitus = player();
    let reach = Reach::of(&habitus, 30, LIMIT);
    let mut cells = Cells::new(LIMIT);

    // 1. Mirrored grazing around trunk at (4.0, 4.0), R = 0.35 + 0.50 = 0.85 m:
    //    (4.55, 4.65) -> NORTH_EAST (+X, -Z) toward (4.65, 4.55), where round-0 X leads away first;
    //    (4.65, 4.55) -> SOUTH_WEST (-X, +Z) toward (4.55, 4.65), where round-0 X hits the trunk
    //    and round-1 tangent slide leads with Z away first.
    //    Notice 0.55^2 + 0.65^2 = 0.725 > 0.7225 = 0.85^2, so both starts are just outside R.
    let mut grazing = PlantedStore::new(under(|_, _| 4.0));
    grazing.add_plant(ColumnPos::new(0, 0), 0, make_plant(4.0, 4.0, 2.0, 0, KIND_TRUNK));
    for (start_xz, yaw) in [([4.55_f32, 4.65], NORTH_EAST), ([4.65_f32, 4.55], SOUTH_WEST)] {
        let mut s =
            ActorState { position: position([start_xz[0], 2.0, start_xz[1]]), grounded: true, ..ActorState::default() };
        assert!(!overlaps(&mut cells, &habitus, &s.position, &grazing), "grazing start clear: {start_xz:?}");
        for tick in 0..30 {
            s = step(&mut cells, &reach, &s, ahead(yaw), &grazing, &mut ());
            assert!(!overlaps(&mut cells, &habitus, &s.position, &grazing), "grazing overlap at tick {tick}: {s:?}");
            assert_eq!(cells.outside(), 0);
        }
        let [gx, _, gz] = metres(&s);
        if yaw == NORTH_EAST {
            assert!(gx > 5.0 && gz < 4.0, "NORTH_EAST grazing must advance past (4.65, 4.55): ended at ({gx}, {gz})");
        } else {
            assert!(gx < 4.0 && gz > 5.0, "SOUTH_WEST grazing must advance past (4.55, 4.65): ended at ({gx}, {gz})");
        }
    }

    // 2. 45° diagonal approach onto trunk at (4.0, 4.0): dead-on and 5 cm off-centre.
    for (label, offset) in [("dead-on", 0.0_f32), ("off-centre", 0.05_f32)] {
        let mut s = ActorState {
            position: position([2.8 + offset, 2.0, 2.8 - offset]),
            grounded: true,
            ..ActorState::default()
        };
        for tick in 0..60 {
            s = step(&mut cells, &reach, &s, ahead(SOUTH_EAST), &grazing, &mut ());
            assert!(!overlaps(&mut cells, &habitus, &s.position, &grazing), "{label} overlap at tick {tick}: {s:?}");
            assert_eq!(cells.outside(), 0);
        }
        if offset > 0.0 {
            let [x, _, z] = metres(&s);
            assert!(x > 4.2 || z > 4.2, "off-centre 45° approach deflects past trunk: ended at ({x}, {z})");
        }
    }

    // 3. Bare-ground bit-exactness: `plant_rules == Some` with empty columns vs `plant_rules == None`.
    let with_empty = PlantedStore::new(under(|x, z| 4.0 + 0.25 * x + 0.1 * z));
    let mut without = PlantedStore::new(under(|x, z| 4.0 + 0.25 * x + 0.1 * z));
    without.rules = None;
    let mut s_with = ActorState { position: position([2.0, 4.0, 2.0]), grounded: false, ..ActorState::default() };
    let mut s_without = s_with;
    for tick in 0..45 {
        let input = MoveInput {
            forward: 127,
            yaw: if tick < 20 { EAST } else { SOUTH_EAST },
            jump: tick == 15,
            ..MoveInput::neutral()
        };
        s_with = step(&mut cells, &reach, &s_with, input, &with_empty, &mut ());
        s_without = step(&mut cells, &reach, &s_without, input, &without, &mut ());
        assert_eq!(s_with, s_without, "bare-ground drift at tick {tick}");
    }
    assert!(s_with.grounded && metres(&s_with)[0] > 3.0);
}

/// B6 (`looks-woods-part1-fixes.md`, `DESIGN-obstacles.md` §2 case 1): a body pushed into a narrow
/// wedge beside a wall, a steep 55° bank, a low 2.0 m roof, or between two trunks never overlaps
/// and walks back out at least 1 m cleanly.
#[test]
fn wedged_against_trunks_walks_back_out() {
    let habitus = player();
    let reach = Reach::of(&habitus, 30, LIMIT);
    let mut cells = Cells::new(LIMIT);

    // 3a. Trunk wedged beside a Mark::Whole wall leaving a 0.50 m gap (< 0.70 m player diameter).
    let mut wall_store = under(|_, _| 4.0);
    // Wall spans x in [4.0, 5.0] (voxels 8..10), z in [0, 8] (voxels 0..16), y in [2.0, 5.0] (voxels 4..10).
    fill_cubes(&mut wall_store, [8, 4, 0], [10, 10, 16]);
    let mut wall_wedge = PlantedStore::new(wall_store);
    // Trunk at x = 3.0 m (edge at 3.50 m -> 0.50 m gap to wall at 4.0 m).
    wall_wedge.add_plant(ColumnPos::new(0, 0), 0, make_plant(3.0, 4.0, 2.0, 0, KIND_TRUNK));
    let mut ws = ActorState { position: position([3.65, 2.0, 2.8]), grounded: true, ..ActorState::default() };
    for tick in 0..60 {
        ws = step(&mut cells, &reach, &ws, ahead(0), &wall_wedge, &mut ());
        assert!(!overlaps(&mut cells, &habitus, &ws.position, &wall_wedge), "wall wedge overlap at tick {tick}");
        assert_eq!(cells.outside(), 0);
    }
    let wall_stuck = metres(&ws);
    assert!(wall_stuck[2] < 4.0, "player cannot squeeze through 0.50 m gap between trunk and wall");
    for tick in 0..60 {
        ws = step(&mut cells, &reach, &ws, ahead(NORTH), &wall_wedge, &mut ());
        assert!(!overlaps(&mut cells, &habitus, &ws.position, &wall_wedge), "wall retreat overlap at tick {tick}");
        assert_eq!(cells.outside(), 0);
    }
    let wall_out = metres(&ws);
    assert!(
        (wall_out[0] - wall_stuck[0]).hypot(wall_out[2] - wall_stuck[2]) >= 1.0,
        "player must walk >= 1 m out of wall wedge: {wall_stuck:?} -> {wall_out:?}"
    );

    // 3b. Trunk wedged beside a 55° bank.
    let slope55 = tan(55.0);
    let bank_store = under(move |x, _| if x <= 8.0 { 4.0 } else { 4.0 + (x - 8.0) * slope55 });
    let mut bank_wedge = PlantedStore::new(bank_store);
    bank_wedge.add_plant(ColumnPos::new(0, 0), 0, make_plant(3.1, 4.0, 2.0, 0, KIND_TRUNK));
    let mut bs = ActorState { position: position([3.65, 2.0, 2.8]), grounded: true, ..ActorState::default() };
    for tick in 0..60 {
        bs = step(&mut cells, &reach, &bs, ahead(0), &bank_wedge, &mut ());
        assert!(!overlaps(&mut cells, &habitus, &bs.position, &bank_wedge), "bank wedge overlap at tick {tick}");
        assert_eq!(cells.outside(), 0);
    }
    let bank_stuck = metres(&bs);
    for tick in 0..60 {
        bs = step(&mut cells, &reach, &bs, ahead(NORTH), &bank_wedge, &mut ());
        assert!(!overlaps(&mut cells, &habitus, &bs.position, &bank_wedge), "bank retreat overlap at tick {tick}");
        assert_eq!(cells.outside(), 0);
    }
    let bank_out = metres(&bs);
    assert!(
        (bank_out[0] - bank_stuck[0]).hypot(bank_out[2] - bank_stuck[2]) >= 1.0,
        "player must walk >= 1 m out of bank wedge: {bank_stuck:?} -> {bank_out:?}"
    );

    // 3c. Trunk under a low 2.0 m roof.
    let mut low_roof_store = under(|_, _| 4.0);
    fill_cubes(&mut low_roof_store, [4, 8, 4], [12, 9, 12]);
    let mut roof_wedge = PlantedStore::new(low_roof_store);
    roof_wedge.add_plant(ColumnPos::new(0, 0), 0, make_plant(4.0, 4.0, 2.0, 0, KIND_TRUNK));
    let mut rs = ActorState { position: position([2.8, 2.0, 3.85]), grounded: true, ..ActorState::default() };
    for tick in 0..60 {
        rs = step(&mut cells, &reach, &rs, ahead(EAST), &roof_wedge, &mut ());
        assert!(!overlaps(&mut cells, &habitus, &rs.position, &roof_wedge), "roof wedge overlap at tick {tick}");
        assert_eq!(cells.outside(), 0);
    }
    let roof_stuck = metres(&rs);
    for tick in 0..60 {
        rs = step(&mut cells, &reach, &rs, ahead(WEST), &roof_wedge, &mut ());
        assert!(!overlaps(&mut cells, &habitus, &rs.position, &roof_wedge), "roof retreat overlap at tick {tick}");
        assert_eq!(cells.outside(), 0);
    }
    let roof_out = metres(&rs);
    assert!(
        (roof_out[0] - roof_stuck[0]).hypot(roof_out[2] - roof_stuck[2]) >= 1.0,
        "player must walk >= 1 m out of roof wedge: {roof_stuck:?} -> {roof_out:?}"
    );

    // 3d. Body wedged between two trunks (0.50 m clear gap < 0.70 m body diameter) walks back out.
    let mut twin_wedge = PlantedStore::new(under(|_, _| 4.0));
    twin_wedge.add_plant(ColumnPos::new(0, 0), 0, make_plant(3.0, 4.0, 2.0, 0, KIND_TRUNK));
    twin_wedge.add_plant(ColumnPos::new(0, 0), 1, make_plant(4.5, 4.0, 2.0, 0, KIND_TRUNK));
    let mut ts = ActorState { position: position([3.75, 2.0, 2.8]), grounded: true, ..ActorState::default() };
    for tick in 0..60 {
        ts = step(&mut cells, &reach, &ts, ahead(0), &twin_wedge, &mut ());
        assert!(!overlaps(&mut cells, &habitus, &ts.position, &twin_wedge), "two-trunk wedge overlap at tick {tick}");
        assert_eq!(cells.outside(), 0);
    }
    let twin_stuck = metres(&ts);
    assert!(twin_stuck[2] < 4.0, "player cannot squeeze through 0.50 m gap between two trunks");
    for tick in 0..60 {
        ts = step(&mut cells, &reach, &ts, ahead(NORTH), &twin_wedge, &mut ());
        assert!(!overlaps(&mut cells, &habitus, &ts.position, &twin_wedge), "two-trunk retreat overlap at tick {tick}");
        assert_eq!(cells.outside(), 0);
    }
    let twin_out = metres(&ts);
    assert!(
        (twin_out[0] - twin_stuck[0]).hypot(twin_out[2] - twin_stuck[2]) >= 1.0,
        "player must walk >= 1 m out of two-trunk wedge: {twin_stuck:?} -> {twin_out:?}"
    );
}

/// Rule 5a (`DESIGN-obstacles.md` commit 3a): `facets::stand` near a column seam returns `None`
/// when the neighbouring plant column is cold (preventing spawn-in-rock), lands cleanly on top of
/// a cross-seam flat-top boulder when warm, and refuses to spawn on top of a non-flat-top tree.
#[test]
fn stand_respects_cold_neighbour_and_cross_seam_plants() {
    let habitus = player();
    let reach = Reach::of(&habitus, 30, LIMIT);
    let mut cells = Cells::new(LIMIT);

    // Flat ground at y = 2.0 m (4 voxels), voxel x = 14 -> world x = 7.25 m (0.75 m from column 1 seam at 8.0 m).
    let flat = ground_of([-1, 0, -1], [2, 1, 1], |[_, y, _]| 4.0 - y);
    let mut ground = PlantedStore::new(flat);

    // Cold neighbouring column (1, 0) within R_PLANT_MAX = 1.5 m -> stand must refuse (`None`).
    ground.set_cold(ColumnPos::new(1, 0));
    assert_eq!(
        stand(&mut cells, &reach, 14, 4, 0..16, &ground),
        None,
        "cold neighbouring plant column must block stand to prevent spawn-in-rock"
    );

    // Warm column (1, 0) with a 1.50 m radius, 1.30 m tall flat-top boulder centred at x = 8.25 m,
    // reaching across the seam to x = 6.75 m (covering voxel x = 14 at 7.25 m).
    ground.cold.clear();
    ground.add_plant(ColumnPos::new(1, 0), 0, make_plant(8.25, 2.25, 2.0, 0, KIND_BOULDER));
    let on_boulder = stand(&mut cells, &reach, 14, 4, 0..16, &ground).expect("stands on cross-seam boulder");
    assert!(!overlaps(&mut cells, &habitus, &on_boulder.position, &ground), "spawned state does not overlap boulder");
    assert!(
        (metres(&on_boulder)[1] - 3.30).abs() < 0.02 && on_boulder.grounded,
        "stood atop 1.30 m cross-seam boulder at y=3.30 m: {:?}",
        metres(&on_boulder)
    );

    // Replace the boulder with a 2.40 m tall non-flat-top Snag right on voxel (14, 4) (x = 7.25 m):
    // `stand` must refuse to spawn on top of a tree!
    ground.columns.clear();
    ground.add_plant(ColumnPos::new(0, 0), 0, make_plant(7.25, 2.25, 2.0, 0, KIND_SNAG));
    assert_eq!(
        stand(&mut cells, &reach, 14, 4, 0..16, &ground),
        None,
        "stand must never spawn an actor atop a non-flat-top tree"
    );
}

/// Commit 3b: angled / 45-degree radial stop against a trunk reports `blocked_plant = Some(id)`
/// from both `step_actor` and `step_jumping_actor`, including when both horizontal velocities stay
/// nonzero during a tangent slide (`velocity[axis] == 0.0` is never required for plants).
#[test]
fn diagonal_radial_stop_reports_blocked_plant_with_nonzero_velocities() {
    let habitus = player();
    let reach = Reach::of(&habitus, 30, LIMIT);
    let mut cells = Cells::new(LIMIT);

    let flat = under(|_, _| 4.0);
    let mut ground = PlantedStore::new(flat);
    let trunk_id = PlantId::new(ColumnPos::new(0, 0), 0);
    ground.add_plant(trunk_id.column, usize::from(trunk_id.cell), make_plant(4.0, 4.0, 2.0, 0, KIND_TRUNK));

    // Exact 45-degree radial strike onto a 0.50 m trunk (R = 0.85 m): walker starts right before
    // the trunk along SOUTH_EAST (+x, +z) and hits the curved cylinder head-on.
    let diag = 0.85 * std::f32::consts::FRAC_1_SQRT_2;
    let exact_start = ActorState {
        position: position([4.0 - diag - 0.05, 2.0, 4.0 - diag - 0.05]),
        grounded: true,
        ..ActorState::default()
    };
    let mut cur = exact_start;
    let mut saw_exact = false;
    for _ in 0..8 {
        let res = step_jumping_actor(&mut cells, &reach, &cur, ahead(SOUTH_EAST), &ground);
        assert!(!overlaps(&mut cells, &habitus, &res.state.position, &ground));
        if res.blocked_plant == Some(trunk_id) {
            saw_exact = true;
        }
        cur = res.state;
    }
    assert!(saw_exact, "45-degree radial approach into trunk must report blocked_plant");

    // Slightly off-radial (42-degree) approach: round 1 projects along the cylinder tangent, so
    // BOTH velocity[0] and velocity[2] stay nonzero while `blocked_plant` still names the trunk.
    let mut off = ActorState {
        position: position([4.0 - diag - 0.05, 2.0, 4.0 - diag - 0.01]),
        grounded: true,
        ..ActorState::default()
    };
    let mut saw_both_nonzero = false;
    for _ in 0..8 {
        let res = step_actor(&mut cells, &reach, &off, ahead(SOUTH_EAST), &ground);
        assert!(!overlaps(&mut cells, &habitus, &res.state.position, &ground));
        if res.blocked_plant == Some(trunk_id)
            && res.state.velocity[0].abs() > 1e-4
            && res.state.velocity[2].abs() > 1e-4
        {
            saw_both_nonzero = true;
            break;
        }
        off = res.state;
    }
    assert!(
        saw_both_nonzero,
        "angled stop on trunk must report blocked_plant even when both velocity[0] and velocity[2] are nonzero"
    );
}

/// Commit 3b: jump-probe contact isolation — a succeeded jump over a jumpable rock discards the
/// `afoot` walk's plant contact (`blocked_plant == None`), and a failed jump probe that hits an
/// elevated plant never leaks that plant contact into the kept `afoot` result.
#[test]
fn jump_probe_contact_isolation() {
    let habitus = striding(0.35);
    let reach = Reach::of(&habitus, 30, LIMIT);
    let mut cells = Cells::new(LIMIT);

    // Part A: 0.85 m jumpable rock (> 0.60 m step_height, < jump apex) at x = 4.0 m.
    // Walking straight into it sets `blocked_plant = Some(rock)` in `step_actor`, whereas
    // `step_jumping_actor` clears it with a jump and reports `blocked_plant = None`.
    let flat = under(|_, _| 4.0);
    let mut jumpable = PlantedStore::new(flat);
    let rock_id = PlantId::new(ColumnPos::new(0, 0), 0);
    jumpable.add_plant(rock_id.column, usize::from(rock_id.cell), make_plant(4.0, 4.0, 2.0, 0, KIND_ROCK_JUMP));
    // Place walker close enough that one tick's stride meets the rock's front face (x = 4.0 - 0.80 = 3.20 m).
    let before_rock = ActorState { position: position([3.12, 2.0, 4.0]), grounded: true, ..ActorState::default() };
    let walked = step_actor(&mut cells, &reach, &before_rock, ahead(EAST), &jumpable);
    assert_eq!(walked.blocked_plant, Some(rock_id), "walk without jump hits rock side");
    let jumped = step_jumping_actor(&mut cells, &reach, &before_rock, ahead(EAST), &jumpable);
    assert!(
        jumped.state.velocity[1] > 0.0 && !jumped.state.grounded,
        "step_jumping_actor jumps onto jumpable 0.85 m rock: {:?}",
        jumped.state
    );
    assert_eq!(jumped.blocked_plant, None, "succeeded jump discards the afoot walk's plant contact");

    // Part B: 1.0 m solid cube wall at vx = 8 (x = 4.0..5.0 m, vy = 4..6) with an elevated trunk
    // at x = 4.46 m, ground_m = 4.15 m (base_y = 3.90 m > head 3.80 m, edge at x = 3.61 m).
    // `afoot` stays below base_y and moves 0.05 m to the cube wall (`blocked_plant == None`); the
    // jump probe lifts clear of the trunk horizontally (3.60 < 3.61), then hits `Face::PlantSide`
    // after 0.01 m and fails `clears(...)`; `step_jumping_actor` must return `afoot` with `None`.
    let mut wall_store = under(|_, _| 4.0);
    fill_cubes(&mut wall_store, [8, 4, 6], [10, 6, 11]);
    let mut topped_wall = PlantedStore::new(wall_store);
    topped_wall.add_plant(ColumnPos::new(0, 0), 0, make_plant(4.46, 4.0, 4.15, 0, KIND_TRUNK));
    let before_wall = ActorState { position: position([3.60, 2.0, 4.0]), grounded: true, ..ActorState::default() };
    let res = step_jumping_actor(&mut cells, &reach, &before_wall, ahead(EAST), &topped_wall);
    assert!(res.state.grounded, "trunk atop wall prevents jump clearance so walker stays grounded");
    assert_eq!(
        res.blocked_plant, None,
        "failed jump probe hitting an elevated trunk must never pollute afoot.blocked_plant"
    );
}

/// Commit 3b: `Cells::overlaps_box_with_plants`, `Cells::sweep_down_box_with_plants`, and
/// `ray::cast_plants` handle standing trunks, flat-top rocks, misses, and cold plant columns.
#[test]
fn box_with_plants_and_cast_plants() {
    let mut cells = Cells::new(LIMIT);
    let flat = under(|_, _| 4.0);
    let mut ground = PlantedStore::new(flat);
    let trunk_id = PlantId::new(ColumnPos::new(0, 0), 0);
    ground.add_plant(trunk_id.column, usize::from(trunk_id.cell), make_plant(4.0, 4.0, 2.0, 0, KIND_TRUNK));
    let rock_id = PlantId::new(ColumnPos::new(0, 0), 1);
    ground.add_plant(rock_id.column, usize::from(rock_id.cell), make_plant(6.0, 4.0, 2.0, 0, KIND_ROCK_LOW));

    // Doorway-shaped box at (4.0, 2.0..3.8, 4.0) overlaps the trunk cylinder.
    let trunk_box = Aabb {
        low: [4 * METRE - VOXEL / 2, 2 * METRE, 4 * METRE - VOXEL / 2],
        high: [4 * METRE + VOXEL / 2, 3 * METRE + 4 * VOXEL / 5, 4 * METRE + VOXEL / 2],
    };
    cells.gather(&ground, ChunkPos::new(0, 0, 0), &trunk_box).expect("gather trunk box");
    assert!(cells.overlaps_box_with_plants(&trunk_box), "box overlaps standing trunk");

    // Sweep down onto the 0.44 m low rock at x = 6.0 m hits Face::PlantTop at y = 2.44 m.
    let above_rock = Aabb {
        low: [6 * METRE - VOXEL / 2, 3 * METRE, 4 * METRE - VOXEL / 2],
        high: [6 * METRE + VOXEL / 2, 4 * METRE + VOXEL, 4 * METRE + VOXEL / 2],
    };
    let mut sweep_bounds = above_rock;
    sweep_bounds.low[1] -= 2 * METRE;
    cells.gather(&ground, ChunkPos::new(0, 0, 0), &sweep_bounds).expect("gather rock box");
    let drop = cells.sweep_down_box_with_plants(&above_rock, 2 * METRE);
    assert_eq!(drop.met, Some(Face::PlantTop));
    let hit_y_m = f64::from(above_rock.low[1] + drop.moved) / f64::from(METRE);
    assert!((hit_y_m - 2.44).abs() < 0.01, "rock top sweep landed at {hit_y_m} m");

    // Cold neighbouring column marks box overlapped and downward sweep Unread.
    ground.set_cold(ColumnPos::new(1, 0));
    let near_seam = Aabb {
        low: [7 * METRE + VOXEL / 2, 2 * METRE, 4 * METRE - VOXEL / 2],
        high: [7 * METRE + VOXEL + VOXEL / 2, 3 * METRE + VOXEL, 4 * METRE + VOXEL / 2],
    };
    cells.gather(&ground, ChunkPos::new(0, 0, 0), &near_seam).expect("gather seam");
    assert!(cells.overlaps_box_with_plants(&near_seam), "cold neighbour column blocks box");

    // `ray::cast_plants`: direct hit, lateral miss, cold Unheld, and nearer warm hit beats distant cold.
    let from = position([1.0, 2.8, 4.0]);
    match ray::cast_plants(&from, [i16::MAX, 0, 0], 10.0, &ground) {
        ray::PlantCast::Hit(hit) => {
            assert_eq!(hit.id, trunk_id, "warm trunk at 2.5 m beats distant cold column (1, 0) at 7.0 m");
            assert!((hit.distance - 2.5).abs() < 0.01, "expected 2.5 m hit distance, got {}", hit.distance);
        }
        other => panic!("expected Hit on nearer warm trunk before cold column, got {other:?}"),
    }
    let offset_from = position([1.0, 2.8, 4.65]);
    assert_eq!(
        ray::cast_plants(&offset_from, [i16::MAX, 0, 0], 5.0, &ground),
        ray::PlantCast::Miss,
        "ray 0.65 m offset from 0.50 m trunk misses"
    );
    assert!(
        matches!(ray::cast_plants(&offset_from, [i16::MAX, 0, 0], 8.0, &ground), ray::PlantCast::Unheld(_)),
        "ray reaching cold column (1, 0) returns Unheld"
    );
}
