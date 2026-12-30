//! The walk a torch's light takes past slants, on the CPU and in the shader's copy: against the solids themselves, and
//! in a loft.

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::*;
use crate::content::tests_support::shaped_blocks;
use crate::world::block::MorkBlockId;
use crate::world::voxel::RampMode;

const POS_Z: Facing = Facing::of_turns(0).expect("a quarter");
const POS_X: Facing = Facing::of_turns(1).expect("a quarter");
const NEG_Z: Facing = Facing::of_turns(2).expect("a quarter");
const NEG_X: Facing = Facing::of_turns(3).expect("a quarter");

/// What stands in a voxel here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Built {
    Air,
    Cube,
    Slant(Facing),
}

pub(super) use Built::{Air, Cube, Slant};

/// The boxes of a world, one to each voxel an eye is in.
pub(super) struct Scene<W> {
    world: W,
    table: MorkBlockTable,
    slant: MorkBlockId,
    cube: u16,
    /// The words of the chunks that a box was laid from, which boxes close by share.
    chunks: RefCell<BTreeMap<ChunkPos, Rc<[u16; VOLUME]>>>,
}

impl<W: Fn(VoxelPos) -> Built> Scene<W> {
    pub(super) fn new(world: W) -> Self {
        let (table, [slant, ..]) = shaped_blocks();
        Self { world, table, slant, cube: test_block("stone"), chunks: RefCell::default() }
    }

    fn word(&self, built: Built) -> u16 {
        match built {
            Air => AIR,
            Cube => self.cube,
            Slant(uphill) => Voxel::new(self.slant, RampMode::Faced(uphill)).expect("a word").bits(),
        }
    }

    pub(super) fn laid(&self, centre: VoxelPos) -> Laid {
        let (words, lost) = laid(centre, &self.table, |at| {
            let of = || Rc::new(std::array::from_fn(|i| self.word((self.world)(at.voxel(i)))));
            Rc::clone(self.chunks.borrow_mut().entry(at).or_insert_with(of))
        });
        Laid { words, centre, lost }
    }

    /// Whether light gets from `eye` to `point`, voxels from the world's corner.
    fn clear(&self, eye: [f32; 3], point: [f32; 3]) -> bool {
        self.laid(at(eye)).clear(eye, point)
    }
}

/// One box.
pub(super) struct Laid {
    pub(super) words: Vec<u32>,
    centre: VoxelPos,
    lost: u32,
}

impl Laid {
    /// As `Scene::clear`, for an eye in the centre voxel: the box's walk, which the shader's must agree with.
    fn clear(&self, eye: [f32; 3], point: [f32; 3]) -> bool {
        let frame = self.centre.chunk();
        let corner = [frame.x << SHIFT, frame.y << SHIFT, frame.z << SHIFT];
        let local = |p: [f32; 3]| std::array::from_fn(|k| p[k] - corner[k] as f32);
        let (eye, point) = (local(eye), local(point));
        let held = OpacityBox { words: &self.words, centre: self.centre };
        let clear = held.walk(frame, Walk::new(eye, point));
        let origin = beam_box_origin(self.centre);
        let orig = [origin.x - corner[0], origin.y - corner[1], origin.z - corner[2]];
        assert_eq!(shader_clear(&self.words, 0, orig, eye, point), clear, "the shader's, eye {eye:?} point {point:?}");
        clear
    }
}

fn at(p: [f32; 3]) -> VoxelPos {
    let [x, y, z] = p.map(|c| c.floor() as i32);
    VoxelPos::new(x, y, z)
}

/// Numbers from 0 to 1, the same each time.
struct Dice(u32);

impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = mix(i32::try_from(self.0 % 1_000_000).expect("small"), 17, 5);
        f32::from(u16::try_from(self.0 % 65_536).expect("16 bits")) / 65_536.0
    }

    fn between(&mut self, low: [f32; 3], high: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|k| low[k] + self.next() * (high[k] - low[k]))
    }
}

/// Whether the way from `eye` to `point` has more than a hair in the solids of `world`, each grown by `grown`, less than
/// a voxel, on every side: the solids themselves, clipped, with nothing of the walk's.
fn meets(world: impl Fn(VoxelPos) -> Built, eye: [f32; 3], point: [f32; 3], grown: f64) -> bool {
    let (from, to) = (eye.map(f64::from), point.map(f64::from));
    // The voxels no farther than one from the part of the way in each layer across its longest axis.
    let gone: [f64; 3] = std::array::from_fn(|k| to[k] - from[k]);
    let long = (0..3).max_by(|&a, &b| gone[a].abs().total_cmp(&gone[b].abs())).expect("three axes");
    assert_ne!(gone[long], 0.0, "a way from {eye:?}");
    let layers = from[long].min(to[long]).floor() as i32 - 1..=from[long].max(to[long]).floor() as i32 + 1;
    let beside = |layer: i32, k: usize| {
        let when = |at: i32| ((f64::from(at) - from[long]) / gone[long]).clamp(0.0, 1.0);
        let ends = [layer - 1, layer + 2].map(|at| from[k] + gone[k] * when(at));
        let [low, high] = [ends[0].min(ends[1]), ends[0].max(ends[1])].map(|c| c.floor() as i32);
        if k == long { layer..=layer } else { low - 1..=high + 1 }
    };
    let solid = |v: [i32; 3]| {
        let built = world(VoxelPos::new(v[0], v[1], v[2]));
        if built == Air {
            return false;
        }
        // Each side as how far within it the way's two ends are.
        let across = |k: usize| {
            let within = [from[k], to[k]].map(|c| c - f64::from(v[k]));
            [within.map(|c| c + grown), within.map(|c| 1.0 - c + grown)]
        };
        let slope = if let Slant(uphill) = built {
            let (along, positive) = uphill.direction();
            Some([from, to].map(|p| {
                let far = p[along] - f64::from(v[along]);
                (if positive { far } else { 1.0 - far }) - (p[1] - f64::from(v[1])) + grown
            }))
        } else {
            None
        };
        let (mut first, mut last) = (0.0_f64, 1.0_f64);
        for [a, b] in (0..3).flat_map(across).chain(slope) {
            if a <= 0.0 && b <= 0.0 {
                return false;
            }
            if a < 0.0 {
                first = first.max(a / (a - b));
            } else if b < 0.0 {
                last = last.min(a / (a - b));
            }
        }
        first < last
    };
    layers.into_iter().any(|layer| {
        let [xs, ys, zs] = [0, 1, 2].map(|k| beside(layer, k));
        xs.into_iter().any(|x| ys.clone().any(|y| zs.clone().any(|z| solid([x, y, z]))))
    })
}

/// Cubes and slants of every facing in one region of eight voxels a side in 64, so that a box has room for all its slants.
fn rubble(v: VoxelPos) -> Built {
    let h = mix(v.x, v.y, v.z);
    if !mix(v.x >> 3, v.y >> 3, v.z >> 3).is_multiple_of(64) || !h.is_multiple_of(4) {
        return Air;
    }
    match h >> 2 & 7 {
        turns @ 0..=3 => Slant(Facing::of_turns(turns as u8).expect("a quarter")),
        4 | 5 => Slant(POS_X),
        _ => Cube,
    }
}

/// One layer of slopes of five courses, back to back, which long ways run along and over: they rise along x where x is
/// not negative, and along z elsewhere. A box has room for one such layer.
fn ridges(v: VoxelPos) -> Built {
    let course = v.y;
    if !(0..=4).contains(&course) {
        return Air;
    }
    let (far, low, high) = if v.x >= 0 { (v.x, POS_X, NEG_X) } else { (v.z, POS_Z, NEG_Z) };
    match far.rem_euclid(13) {
        far if far == course => Slant(low),
        far if far == 10 - course => Slant(high),
        far if far > course && far < 10 - course => Cube,
        _ => Air,
    }
}

#[test]
fn the_walk_meets_a_slant_where_its_solid_is() {
    let hair = 1.0 / 2048.0;
    let mut dice = Dice(11);
    for world in [rubble, ridges] {
        let scene = Scene::new(world);
        let (mut clear, mut shut, mut past) = (0, 0, 0);
        for _ in 0..60 {
            let eye = dice.between([-40.0; 3], [40.0; 3]);
            let laid = scene.laid(at(eye));
            assert_eq!(laid.lost, 0, "each slant keeps its shape");
            for _ in 0..400 {
                let reach = if dice.next() < 0.5 { 6.0 } else { 38.0 };
                let point = dice.between(eye.map(|c| c - reach), eye.map(|c| c + reach));
                let walked = laid.clear(eye, point);
                if meets(world, eye, point, -hair) {
                    assert!(!walked, "light through a solid: eye {eye:?} point {point:?}");
                    shut += 1;
                } else if !meets(world, eye, point, hair) {
                    assert!(walked, "a shadow of nothing: eye {eye:?} point {point:?}");
                    clear += 1;
                    let cubes = |v| if world(v) == Air { Air } else { Cube };
                    past += usize::from(meets(cubes, eye, point, -hair));
                }
            }
        }
        assert!(clear > 1000 && shut > 1000 && past > 100, "{clear} clear, {past} of them past a slant, {shut} shut");
    }
}

/// What the box keeps of each slant is what the shader reads there, whichever way it lies.
#[test]
fn the_shader_finds_each_slant_in_the_published_words() {
    let centre = VoxelPos::new(-20, 37, 5);
    let laid = Scene::new(rubble).laid(centre);
    let held = OpacityBox { words: &laid.words, centre };
    let origin = beam_box_origin(centre);
    let mut found = [0; 5];
    for i in 0..BEAM_BOX_SIDE.pow(3) {
        let voxel = [i % BEAM_BOX_SIDE, i / BEAM_BOX_SIDE.pow(2), i / BEAM_BOX_SIDE % BEAM_BOX_SIDE];
        let v = voxel.map(|c| i32::try_from(c).expect("a box"));
        let built = rubble(VoxelPos::new(origin.x + v[0], origin.y + v[1], origin.z + v[2]));
        assert_eq!(held.opaque(voxel), built != Air, "at {voxel:?}");
        let facing = if let Slant(uphill) = built { Some(uphill) } else { None };
        assert_eq!(held.slant(voxel), facing, "at {voxel:?}");
        let turns = facing.map_or(4, |uphill| u32::from(uphill.turns()));
        let block = voxel_bit(voxel[0], voxel[1], voxel[2]) / BLOCK_VOXELS;
        assert_eq!(
            shader_slant(&laid.words, 0, block as u32, shader_cell(&laid.words, 0, packed(voxel)).bit),
            turns,
            "at {voxel:?}"
        );
        found[turns as usize] += 1;
    }
    assert!(found.iter().all(|&n| n > 100), "{found:?}");
    assert_eq!(laid.lost, 0);
}

/// Half the loft's width, and half its length to the inside of its gables.
const HALF: i32 = 6;
const LENGTH: i32 = 5;

/// A closed loft whose ridge runs along z over x 0: a floor at y -1, a course of slants a voxel each side of it up to
/// the ridge, and gables of cubes; its walls go on down to the ground.
fn loft(v: VoxelPos) -> Built {
    let half = if v.x < 0 { -1 - v.x } else { v.x };
    if v.y < -10 {
        return Cube;
    }
    if v.z.abs() > LENGTH + 1 || half > HALF || v.y > HALF {
        return Air;
    }
    if v.y < 0 {
        let wall = half == HALF || v.z.abs() == LENGTH + 1;
        return if v.y == -1 || wall { Cube } else { Air };
    }
    match half.cmp(&(HALF - v.y)) {
        std::cmp::Ordering::Greater => Air,
        std::cmp::Ordering::Equal => Slant(if v.x < 0 { POS_X } else { NEG_X }),
        std::cmp::Ordering::Less => {
            if v.z.abs() == LENGTH + 1 {
                Cube
            } else {
                Air
            }
        }
    }
}

/// Eyes and points of the loft's air, and of the air round the house.
fn inside(dice: &mut Dice) -> [f32; 3] {
    loop {
        let (wide, long) = (HALF as f32, LENGTH as f32);
        let p = dice.between([-wide, 0.0, -long], [wide, wide, long + 1.0]);
        let below = p[1] < wide - p[0].abs().ceil() + 1.0;
        if below && loft(at(p)) == Air {
            return p;
        }
    }
}

fn outside(dice: &mut Dice) -> [f32; 3] {
    loop {
        let p = dice.between([-18.0, -9.0, -18.0], [18.0, 18.0, 18.0]);
        let under = p[1] < HALF as f32 + 1.0 - p[0].abs();
        let within = p[2] > -(LENGTH as f32) - 1.0 && p[2] < LENGTH as f32 + 2.0 && p[0].abs() < HALF as f32 + 1.0;
        if !(within && under) && loft(at(p)) != Cube {
            return p;
        }
    }
}

#[test]
fn a_closed_loft_is_dark_from_every_side_and_a_block_out_lights_it() {
    let closed = Scene::new(loft);
    let hole = VoxelPos::new(-4, 3, 0);
    assert_eq!(loft(hole), Slant(POS_X), "a slant of the roof");
    let broken = Scene::new(|v| if v == hole { Air } else { loft(v) });
    let mut dice = Dice(3);
    let (mut out, mut into) = (0, 0);
    for _ in 0..40 {
        let (within, without) = (inside(&mut dice), outside(&mut dice));
        for (eye, inward) in [(within, false), (without, true)] {
            let (shut, open) = (closed.laid(at(eye)), broken.laid(at(eye)));
            for _ in 0..400 {
                let point = if inward { inside(&mut dice) } else { outside(&mut dice) };
                assert!(!shut.clear(eye, point), "through the closed roof: eye {eye:?} point {point:?}");
                let through = usize::from(open.clear(eye, point));
                if inward { into += through } else { out += through }
            }
        }
    }
    assert!(out > 20 && into > 5, "through the hole: {out} out, {into} in");
}

/// A torch at every wall of the loft, a hand from it, and every place of the roof's own slope seen from there.
#[test]
fn a_torch_in_the_loft_lights_no_slope_of_its_roof() {
    let scene = Scene::new(loft);
    for eye in [[-5.9, 0.1, 0.5], [5.9, 0.1, -4.5], [-0.1, 5.9, 5.9], [0.1, 5.9, -4.9], [-2.01, 3.99, 0.0]] {
        let laid = scene.laid(at(eye));
        for (x, z) in (-56..56).flat_map(|x| (-20..24).map(move |z| (x as f32 / 8.0 + 0.03, z as f32 / 4.0 + 0.1))) {
            let on = [x, HALF as f32 + 1.0 - x.abs(), z];
            assert!(!laid.clear(eye, nudged(on, x < 0.0)), "eye {eye:?} at {on:?}");
        }
    }
}

/// `on`, on a slope that rises toward +x, or -x, moved as the picture moves it, out along the slope's own normal.
fn nudged(on: [f32; 3], rises: bool) -> [f32; 3] {
    let out = std::f32::consts::FRAC_1_SQRT_2 / 256.0;
    [on[0] + if rises { -out } else { out }, on[1] + out, on[2]]
}

/// From the yard the near side of the roof is lit whole, without stripes at the courses, and the far side not at all.
#[test]
fn a_torch_in_the_yard_lights_the_near_slope_whole() {
    let scene = Scene::new(loft);
    for eye in [[-16.5, 3.0, 0.3], [-14.2, 1.5, 9.7], [-9.0, -1.0 + 4.0, -3.0], [-30.0, 0.4, 0.0]] {
        // Over the slope's plane, else the slope faces away.
        assert!(eye[1] > HALF as f32 + 1.0 + eye[0], "{eye:?}");
        let laid = scene.laid(at(eye));
        for (x, z) in (0..224).flat_map(|x| (0..44).map(move |z| (x as f32 / 32.0 + 0.011, z as f32 / 4.0 - 5.0))) {
            let near = [-x, HALF as f32 + 1.0 - x, z];
            assert!(laid.clear(eye, nudged(near, true)), "eye {eye:?}: a stripe at {near:?}");
            let far = [x, HALF as f32 + 1.0 - x, z];
            assert!(!laid.clear(eye, nudged(far, false)) || x < 0.02, "eye {eye:?}: over the ridge at {far:?}");
        }
    }
}

/// Along a slope, a hair over it, light goes from the eave to the ridge; a hair under it, not into the first slant.
#[test]
fn a_beam_along_a_slope_is_neither_stopped_nor_let_in() {
    let scene = Scene::new(loft);
    let over = |hair: f32, x: f32| [x, HALF as f32 + 1.0 + x + hair, 0.3];
    for hair in [1.0 / 256.0, 1.0 / 32.0, 0.4] {
        assert!(scene.clear(over(hair, -9.0), over(hair, -0.01)), "{hair} over it");
        assert!(scene.clear(over(hair, -0.01), over(hair, -9.0)), "{hair} over it, down");
        assert!(!scene.clear(over(-hair, -9.0), over(-hair, -6.0 - hair)), "{hair} under it");
    }
}

/// A breach with a block before it: the light goes past the block by the side it stands on and not the other.
#[test]
fn a_blocker_before_a_breach_shades_its_own_side_alone() {
    let hole = VoxelPos::new(-4, 3, 0);
    let before = VoxelPos::new(-5, 4, 0);
    let open = Scene::new(|v| if v == hole { Air } else { loft(v) });
    let blocked = Scene::new(|v| {
        if v == hole {
            Air
        } else if v == before {
            Cube
        } else {
            loft(v)
        }
    });
    // From the loft up through the hole and past where the block stands, and back.
    let (torch, yard) = ([-2.5, 2.5, 0.5], [-8.5, 6.5, 0.5]);
    for (eye, point) in [(torch, yard), (yard, torch)] {
        assert!(open.clear(eye, point), "through the hole from {eye:?}");
        assert!(!blocked.clear(eye, point), "and the block shuts it from {eye:?}");
    }
    // Beside the block, steeply down through the hole.
    let (over, floor) = ([-3.4, 9.5, 0.5], [-3.6, 0.5, 0.5]);
    for (eye, point) in [(over, floor), (floor, over)] {
        assert!(blocked.clear(eye, point), "past the block from {eye:?}");
    }
}

/// A block on a slope shades the slope behind it, one over it the same with a gap, and one before the eave nothing
/// higher than itself; a parapet at the eave shades the foot of the slope and not its head.
#[test]
fn blocks_round_a_slope_shade_what_is_behind_them() {
    let on = |x: f32, z: f32| nudged([x, HALF as f32 + 1.0 + x, z], true);
    let yard = [-15.5, 3.5, 0.5];
    let with = |block: VoxelPos| Scene::new(move |v| if v == block { Cube } else { loft(v) });
    let set_on = with(VoxelPos::new(-6, 2, 0));
    assert!(!set_on.clear(yard, on(-4.6, 0.5)), "behind the block set on the slope");
    assert!(set_on.clear(yard, on(-4.6, 2.5)), "beside it");
    assert!(set_on.clear(yard, on(-6.4, 0.5)), "before it");
    let over = with(VoxelPos::new(-6, 3, 0));
    assert!(!over.clear(yard, on(-3.4, 0.5)), "behind the block over the slope");
    assert!(over.clear(yard, on(-5.5, 0.5)), "under it");
    let parapet = Scene::new(|v| if v.x == -8 && (0..2).contains(&v.y) { Cube } else { loft(v) });
    let low = [-15.5, 0.5, 0.5];
    assert!(!parapet.clear(low, on(-6.7, 0.5)), "the slope's foot, behind the parapet");
    assert!(parapet.clear([-15.5, 3.5, 0.5], on(-1.5, 0.5)), "its head");
}

/// The review's two places round a slant that rises toward +x with no course before it: a lamp under the slant's front
/// edge and a bone in its toe, which the walk of whole voxels but the last would light.
#[test]
fn a_bone_in_a_slants_toe_is_dark_from_under_it() {
    let scene = Scene::new(|v| if v == VoxelPos::new(0, 0, 0) { Slant(POS_X) } else { Air });
    assert!(!scene.clear([-0.5, -0.7, 0.5], [0.1, 0.11, 0.5]), "through the slant's toe");
    assert!(scene.clear([-0.5, 0.3, 0.5], [0.1, 0.11, 0.5]), "from over the slope");
}

/// An eye held under a slope, as a torch poked into the roof, lights nothing out over it nor beside it; one over the
/// slope in the same voxel does.
#[test]
fn an_eye_under_a_slope_is_shut_in() {
    let scene = Scene::new(|v| if v == VoxelPos::new(0, 0, 0) { Slant(POS_X) } else { Air });
    let (under, over) = ([0.6, 0.4, 0.5], [0.4, 0.6, 0.5]);
    for point in [[0.5, 3.0, 0.5], [-2.0, 0.9, 0.5], [0.3, 0.8, 0.5], [0.1, 0.9, 1.5]] {
        assert!(!scene.clear(under, point), "from under the slope to {point:?}");
        assert!(scene.clear(over, point), "from over it to {point:?}");
    }
}

/// A foot on the slope is lit from the yard, and once the slant under it is a cube, which leaves every voxel bit as it
/// was, it is dark; what is in a wall is dark either way.
#[test]
fn a_foot_on_a_slope_is_lit_until_the_slant_is_a_cube() {
    let step = VoxelPos::new(-4, 3, 0);
    let filled = Scene::new(|v| if v == step { Cube } else { loft(v) });
    let (yard, foot) = ([-14.5, 5.5, 0.5], nudged([-3.4, 3.6, 0.5], true));
    let (sloped, cube) = (Scene::new(loft).laid(at(yard)), filled.laid(at(yard)));
    assert!(sloped.clear(yard, foot));
    assert!(!cube.clear(yard, foot));
    assert_eq!(sloped.words[..BEAM_SHAPES_AT], cube.words[..BEAM_SHAPES_AT], "the voxel bits alone do not tell");
    assert_ne!(sloped.words, cube.words, "the box does");
    let arm = [-6.5, -3.5, 0.5];
    assert_eq!(loft(at(arm)), Cube);
    assert!(!sloped.clear(yard, arm), "an arm in the wall");
}

/// Past the blocks a box has room for a slant is shut whole and is counted, and those kept stay exact.
/// A room in a hillside behind a voxel the ground fills in part, a slant standing in the room's mouth: the hill's face
/// is buried there, and a beam level through that voxel is stopped wherever the slant leaves the face open.
#[test]
fn a_slant_against_a_hills_buried_side_seals_it_only_with_its_back() {
    use crate::movement::facets::{CELL_VOXELS, ChunkGround, Mark, NODES, NODES_A_SIDE};
    use crate::world::chunk::{SLOT_BYTES, air, store};
    use crate::world::coords::local_xyz;

    let (table, [slant, ..]) = shaped_blocks();
    let stone = Voxel::bare(test_block("stone")).expect("a word");
    // The ground rises a voxel a voxel toward +z, in the chunk of the hidden voxel and in the one past it.
    let hills = [0, 1].map(|past| {
        let mut nodes = [0_i16; NODES];
        for (i, node) in nodes.iter_mut().enumerate() {
            let (z, y) = (i / NODES_A_SIDE % NODES_A_SIDE, i / NODES_A_SIDE / NODES_A_SIDE);
            let rise = (z * CELL_VOXELS + past * EDGE) as i32 - (y * CELL_VOXELS) as i32;
            *node = (4 * 256 + 77 + (rise - 8) * 256) as i16;
        }
        ChunkGround::new(nodes)
    });
    let centre = VoxelPos::new(8, 8, 8);
    let first = beam_box_origin(centre).chunk();
    let laid = [0, 1].map(|past| beam_box_chunk((-first.x) as usize, (-first.y) as usize, (past - first.z) as usize));
    let at = |v: [usize; 3]| v.map(|c| c + BEAM_REACH - 8);
    // The voxel the ground fills in part, inside its chunk and at its side, and the two whose sides toward it are
    // under ground.
    for along in [0, 6] {
        let hidden = [3, 5 + along, 9 + along];
        assert!(hills[0].filled(hidden) && !hills[0].wholly_ground(hidden));
        for (beside, face) in [([3, 5 + along, 10 + along], 4), ([3, 4 + along, 9 + along], 3)] {
            for uphill in [POS_Z, POS_X, NEG_Z, NEG_X] {
                let mut grounds = hills.clone();
                let bytes: [_; 2] = std::array::from_fn(|past| {
                    let ground = &mut grounds[past];
                    let mut blocks = air();
                    for (i, block) in blocks.iter_mut().enumerate() {
                        let (x, y, z) = local_xyz(i);
                        if ground.filled([x, y, z]) {
                            *block = stone;
                        }
                    }
                    if beside[2] / EDGE == past {
                        let within = [beside[0], beside[1], beside[2] % EDGE];
                        let voxel = Voxel::new(slant, RampMode::Faced(uphill)).expect("a word");
                        blocks[local_index(within[0], within[1], within[2])] = voxel;
                        ground.set_mark(within, Some(Mark::Shaped(SolidShape::Slant(uphill))));
                    }
                    let mut bytes = vec![0; SLOT_BYTES];
                    store(&blocks, &mut bytes);
                    bytes
                });
                let mut chunks = [None; BEAM_BOX_CHUNKS];
                for past in 0..2 {
                    chunks[laid[past]] = Some(BeamChunk { bytes: &bytes[past], ground: Some(&grounds[past]) });
                }
                let mut words = vec![0; BEAM_BOX_WORDS];
                let tops = [&[NO_TOP; AREA]; BEAM_BOX_COLUMNS];
                OpacityBoxWriter::build(&mut words, centre, tops, &chunks, true, &table);
                let held = OpacityBox { words: &words, centre };
                // Only the slant's back, turned to the hidden voxel, covers the hill's side.
                let shut = !(face == 4 && uphill == NEG_Z);
                assert_eq!(held.opaque(at(hidden)), shut, "{beside:?} {uphill:?}");
                assert!(!held.opaque(at([5, 5 + along, 9 + along])), "the hill elsewhere");
                if shut && face == 4 && along == 0 {
                    let beam = beam(WIDEST, ChunkPos::new(0, 0, 0), [3.5, 5.9, 5.5]);
                    assert_eq!(held.light_at(&beam, [3.5, 5.9, 10.2]), 0, "{uphill:?}: through the hill");
                }
            }
        }
    }
}

#[test]
fn a_slant_past_the_boxs_room_stays_shut_and_is_counted() {
    // One slant in each block of four, so one block's shapes each.
    let centre = VoxelPos::new(0, 0, 0);
    let origin = beam_box_origin(centre);
    let sparse = |v: VoxelPos| {
        let own = [v.x - origin.x, v.y - origin.y, v.z - origin.z].iter().all(|c| c.rem_euclid(4) == 0);
        if own { Slant(POS_X) } else { Air }
    };
    let laid = Scene::new(sparse).laid(centre);
    let blocks = BEAM_BLOCKS_A_SIDE.pow(3);
    assert_eq!(laid.lost as usize, blocks - BEAM_SLANT_BLOCKS);
    let held = OpacityBox { words: &laid.words, centre };
    let mut kept = 0;
    for i in 0..blocks {
        let n = BEAM_BLOCKS_A_SIDE;
        let voxel = [i % n * 4, i / (n * n) * 4, i / n % n * 4];
        assert!(held.opaque(voxel));
        kept += usize::from(held.slant(voxel) == Some(POS_X));
    }
    assert_eq!(kept, BEAM_SLANT_BLOCKS);
    // Round the eye none is kept or all are: as the box is laid from its low corner up, a slant high in it is lost.
    let slopes: Vec<_> = (0..blocks)
        .map(|i| [i % 21 * 4, i / 441 * 4, i / 21 % 21 * 4])
        .filter(|&voxel| held.slant(voxel).is_none())
        .collect();
    let lost = slopes.iter().filter(|v| v[1] > BEAM_REACH).min_by_key(|v| v[1]).expect("one over the eye");
    let v: [f32; 3] = std::array::from_fn(|k| lost[k] as f32 + [origin.x, origin.y, origin.z][k] as f32);
    let eye = [0.5; 3];
    let laid_at = |p: [f32; 3]| laid.clear(eye, p);
    assert!(!laid_at([v[0] + 0.2, v[1] + 0.9, v[2] + 0.5]), "over the slope of a slant with no shape kept");
}
