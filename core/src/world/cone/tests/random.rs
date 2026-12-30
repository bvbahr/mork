//! Boxes, eyes and points at random, with the ones that rounding is hard on taken often: the shader's walk against the
//! sim's, and the table of `ahead` against a walk voxel by voxel.

use super::shader::{shader_ahead, shader_per_unit, shader_walk};
use super::slants::{Air, Built, Cube, Laid, Scene, Slant};
use super::*;

/// Numbers that do not come round again within a test, the same each time.
pub(super) struct Dice(pub(super) u64);

impl Dice {
    /// From 0 up to 1.
    fn part(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 44) as f32 / (1_u64 << 20) as f32
    }

    fn below(&mut self, n: usize) -> usize {
        ((self.part() * n as f32) as usize).min(n - 1)
    }

    fn one_of<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }

    fn built(&mut self) -> Built {
        if self.below(2) == 0 { Cube } else { self.slant() }
    }

    fn slant(&mut self) -> Built {
        Slant(Facing::of_turns(self.below(4) as u8).expect("a quarter"))
    }
}

/// A box centred on `centre` of a world made up from `dice`: loose voxels, more of them near the eye, walls and a flight
/// of slants, each of them there or not.
pub(super) fn made_up(dice: &mut Dice, centre: VoxelPos) -> Laid {
    const SIDE: usize = BEAM_BOX_SIDE;
    let mut world = vec![Air; SIDE.pow(3)];
    let mut set = |[x, y, z]: [usize; 3], built| world[x + SIDE * (y + SIDE * z)] = built;
    for _ in 0..dice.one_of(&[0, 5, 60, 600, 6000]) {
        set(std::array::from_fn(|_| dice.below(SIDE)), dice.built());
    }
    for _ in 0..dice.below(6) {
        set(std::array::from_fn(|_| BEAM_REACH - 5 + dice.below(11)), dice.built());
    }
    for _ in 0..dice.below(4) {
        let (axis, from, thick, built) = (dice.below(3), dice.below(SIDE), 1 + dice.below(6), dice.built());
        let (low, high) = (dice.below(60), 40 + dice.below(SIDE - 40));
        for at in from..(from + thick).min(SIDE) {
            for up in low..high {
                for along in 0..SIDE {
                    let mut voxel = [0; 3];
                    (voxel[axis], voxel[(axis + 1) % 3], voxel[(axis + 2) % 3]) = (at, up, along);
                    set(voxel, built);
                }
            }
        }
    }
    if dice.below(2) == 0
        && let Slant(uphill) = dice.slant()
    {
        let (along, positive) = uphill.direction();
        // Up past the eye, a few voxels over or under it, so that ways graze its slope.
        let first = 18 + dice.below(24);
        let foot = first + dice.below(13) - 6;
        for course in 0..24 {
            for across in 10..74 {
                let mut voxel = [across; 3];
                voxel[along] = if positive { first + course } else { SIDE - 1 - first - course };
                voxel[1] = foot + course;
                set(voxel, Slant(uphill));
                voxel[1] -= 1;
                set(voxel, Cube);
            }
        }
    }
    let origin = beam_box_origin(centre);
    let scene = Scene::new(|v: VoxelPos| {
        let at = [v.x - origin.x, v.y - origin.y, v.z - origin.z].map(usize::try_from);
        match at {
            [Ok(x), Ok(y), Ok(z)] if x.max(y).max(z) < SIDE => world[x + SIDE * (y + SIDE * z)],
            _ => Air,
        }
    });
    scene.laid(centre)
}

/// A voxel to centre a box on, its frame, and the box's lowest voxel in the frame.
fn somewhere(dice: &mut Dice) -> (VoxelPos, ChunkPos, [i32; 3]) {
    let [x, y, z] = std::array::from_fn(|_| dice.below(9 * 16) as i32 - 64);
    let centre = VoxelPos::new(x, y, z);
    let (frame, origin) = (centre.chunk(), beam_box_origin(centre));
    (centre, frame, [origin.x - (frame.x << SHIFT), origin.y - (frame.y << SHIFT), origin.z - (frame.z << SHIFT)])
}

/// An eye in the box's centre voxel, as a beam has it: on its lowest and highest sides, its middle, a quarter, anywhere.
fn an_eye(dice: &mut Dice, frame: ChunkPos, orig: [i32; 3]) -> [f32; 3] {
    let kind = dice.below(5);
    let eye = orig.map(|low| {
        let low = (low + BEAM_REACH as i32) as f32;
        let last = (low + 1.0).next_down();
        let at = match kind {
            0 => low + 0.5,
            1 => low,
            2 => low + dice.below(4) as f32 / 4.0,
            3 => last,
            _ => low + dice.part(),
        };
        at.min(last)
    });
    beam(WIDEST, frame, eye).eye
}

/// A point to walk to: any way and near an axis or a plane, at places on voxels' faces, edges and corners and a hair off
/// them, along diagonals, where steps tie, and a hair from the frame's own planes.
fn a_point(dice: &mut Dice, eye: [f32; 3]) -> [f32; 3] {
    let far = dice.part() * dice.one_of(&[41.0, 60.0]);
    let (kind, axis) = (dice.below(10), dice.below(3));
    let mut way: [f32; 3] = std::array::from_fn(|_| dice.part() * 2.0 - 1.0);
    match kind {
        1 => way = way.map(|c| (c * 4.0).round() / 4.0),
        2 => way[axis] *= 1e-3,
        3 => way[axis] *= 1e-5,
        _ => {}
    }
    let long = way.iter().map(|c| c * c).sum::<f32>().sqrt().max(1e-3);
    let mut point: [f32; 3] = std::array::from_fn(|k| eye[k] + way[k] / long * far);
    match kind {
        4 => point = point.map(f32::round),
        5 => point[axis] = eye[axis],
        6 => {
            let steps = 1.0 + dice.below(40) as f32;
            point = eye.map(|at| at + (dice.below(3) as f32 - 1.0) * steps);
        }
        7 => point[axis] = point[axis].round(),
        8 => {
            let plane = point[axis].round();
            point[axis] = dice.one_of(&[plane.next_up(), plane.next_down()]);
        }
        9 => {
            for at in &mut point {
                if dice.below(2) == 0 {
                    *at = dice.one_of(&[1e-45, -1e-45, 1e-39, -1e-39, 1e-30, -1e-30, 1e-12, -1e-12]);
                }
            }
        }
        _ => {}
    }
    point
}

/// Tries `walks` walks through each of `boxes` boxes, on cards whose division is a place off or right, each axis
/// on its own.
fn try_walks(seed: u64, boxes: usize, walks: usize) {
    let mut dice = Dice(seed);
    let (mut clear, mut shut, mut past, mut outside) = (0, 0, 0, 0);
    for _ in 0..boxes {
        let (centre, frame, orig) = somewhere(&mut dice);
        let laid = made_up(&mut dice, centre);
        let held = OpacityBox { words: &laid.words, centre };
        for _ in 0..walks {
            let eye = an_eye(&mut dice, frame, orig);
            let point = a_point(&mut dice, eye);
            let off = std::array::from_fn(|_| dice.below(3) as i32 - 1);
            let walk = Walk::new(eye, point);
            let (got, moves) = shader_walk(&laid.words, 0, orig, eye, point, off);
            let ends: [i32; 3] = std::array::from_fn(|k| walk.voxel[k] + walk.sign[k] * walk.left[k] - orig[k]);
            if !ends.iter().all(|at| (0..BEAM_BOX_SIDE as i32).contains(at)) {
                assert!(!got, "past the box: eye {eye:?} point {point:?}");
                outside += 1;
                continue;
            }
            let steps: i32 = walk.left.iter().sum();
            let sims = held.walk(frame, walk);
            assert_eq!(got, sims, "eye {eye:?} point {point:?} division off by {off:?} box around {centre:?}");
            assert!(moves <= steps + 1, "{moves} moves for {steps} steps: eye {eye:?} point {point:?}");
            if sims {
                clear += 1;
            } else {
                shut += 1;
            }
            past += usize::from(sims && passes_a_slant(&held, orig, walk));
        }
    }
    let least = boxes * walks / 100;
    assert!(clear > 10 * least && shut > 10 * least, "{clear} clear, {shut} shut");
    assert!(past > least / 4 && outside > least, "{past} past a slant, {outside} outside");
}

/// At a chunk's lowest corner an eye is held off the planes it would be on. A point a hair from them is then a way whose
/// 1 over is a number, so that the walks have times to go by.
#[test]
fn an_eye_on_its_frames_corner_is_held_off_it_in_the_same_voxel() {
    let frame = ChunkPos::new(2, -1, 3);
    let eye = beam(WIDEST, frame, [0.0; 3]).eye;
    assert_eq!(eye, [EYE_OFF_CORNER; 3]);
    assert_eq!(beam(WIDEST, frame, [0.5, 7.0, 15.75]).eye, [0.5, 7.0, 15.75], "no other eye moves");
    let centre = frame.voxel(0);
    let words = built_of(centre, |_| false);
    let held = OpacityBox { words: &words, centre };
    for hair in [f32::from_bits(1), -f32::from_bits(1), 1e-39, -1e-39, 0.0] {
        let point = [6.5, hair, hair];
        let walk = Walk::new(eye, point);
        assert!(walk.inverse.iter().all(|per| per.is_finite()), "a way to {hair:e}");
        assert!(held.walk(frame, walk), "the sim's walk to {hair:e}");
        assert!(shader_clear(&words, 0, [-(BEAM_REACH as i32); 3], eye, point), "the shader's to {hair:e}");
    }
}

/// A point on the eye itself has no way for the table to be read by: what the eye's own voxel holds decides.
#[test]
fn a_point_that_is_the_eye_is_lit_unless_its_voxel_shuts_it() {
    let centre = VoxelPos::new(5, 6, 7);
    let orig = [5, 6, 7].map(|at| at - BEAM_REACH as i32);
    let (low, high) = ([5.5, 6.25, 7.5], [5.5, 6.75, 7.5]);
    let uphill = Facing::of_turns(0).expect("a quarter");
    for (built, eye, lit) in
        [(Air, low, true), (Cube, low, false), (Slant(uphill), low, false), (Slant(uphill), high, true)]
    {
        let laid = Scene::new(|v| if v == centre { built } else { Air }).laid(centre);
        let held = OpacityBox { words: &laid.words, centre };
        assert_eq!(held.walk(centre.chunk(), Walk::new(eye, eye)), lit, "the sim's, {eye:?}");
        assert_eq!(shader_clear(&laid.words, 0, orig, eye, eye), lit, "the shader's, {eye:?}");
    }
}

/// Whether a clear walk goes through a slant's voxel.
fn passes_a_slant(held: &OpacityBox, orig: [i32; 3], mut walk: Walk) -> bool {
    loop {
        if held.opaque(std::array::from_fn(|k| (walk.voxel[k] - orig[k]) as usize)) {
            return true;
        }
        let Some(axis) = walk.next() else { return false };
        walk.step(axis);
    }
}

/// Tries the reciprocal of one in `step` of a power's numbers, from the last down, which are the hard ones, with a
/// division a place off either way and right.
fn try_reciprocals(step: usize) {
    for digits in (0..1 << 23).rev().step_by(step) {
        for power in [84_u32, 126, 127, 132] {
            let delta = f32::from_bits(power << 23 | digits);
            for off in -1..=1 {
                for delta in [delta, -delta] {
                    assert_eq!(shader_per_unit(delta, off), 1.0 / delta, "{delta:e} off by {off}");
                }
            }
        }
    }
}

#[test]
fn the_shaders_reciprocal_is_the_sims_where_a_cards_is_a_place_off() {
    try_reciprocals(1021);
    assert_eq!([0.0, -0.0].map(|none| shader_per_unit(none, 0)), [f32::INFINITY, f32::NEG_INFINITY]);
}

#[test]
#[ignore = "every one there is, for a change to it"]
fn the_shaders_reciprocal_is_the_sims_at_length() {
    try_reciprocals(1);
}

/// The review's own example: by the sim's walk the step into the shut voxel ties with the one past it, which goes first.
#[test]
fn a_tie_past_a_corner_goes_the_sims_way_on_a_card_that_divides_a_place_off() {
    let centre = VoxelPos::new(0, 0, 0);
    let words = built_of(centre, |v| v == VoxelPos::new(1, 0, 0));
    let (eye, point) = ([0.25, 0.5, 0.5], [3.25, 2.5, 0.5]);
    assert!(OpacityBox { words: &words, centre }.walk(centre.chunk(), Walk::new(eye, point)), "the sim's");
    for off in [[-1, 0, 0], [0, 0, 0], [1, 0, 0], [0, 1, 0]] {
        let (lit, _) = shader_walk(&words, 0, [-(BEAM_REACH as i32); 3], eye, point, off);
        assert!(lit, "off by {off:?}");
    }
}

#[test]
fn the_shaders_walk_is_the_sims_wherever_it_goes() {
    try_walks(104_729, 40, 1500);
}

#[test]
#[ignore = "two minutes, for a change to either walk"]
fn the_shaders_walk_is_the_sims_wherever_it_goes_at_length() {
    for seed in 1..=8 {
        try_walks(seed * 7919, 1000, 3000);
    }
}

/// No shut voxel is nearer along any way than the table says, by a walk voxel by voxel.
#[test]
fn nothing_shut_is_nearer_than_the_table_says() {
    let mut dice = Dice(7);
    let (mut met, mut close) = (0, 0);
    for _ in 0..24 {
        let (centre, frame, orig) = somewhere(&mut dice);
        let laid = made_up(&mut dice, centre);
        let held = OpacityBox { words: &laid.words, centre };
        for _ in 0..2000 {
            let eye = an_eye(&mut dice, frame, orig);
            let point = a_point(&mut dice, eye);
            let way: [f32; 3] = std::array::from_fn(|k| point[k] - eye[k]);
            let long = way.iter().map(|c| c * c).sum::<f32>().sqrt();
            if long < 1e-3 {
                continue;
            }
            let ahead = shader_ahead(&laid.words, 0, way);
            let mut walk = Walk::new(eye, point);
            let mut gone = 0.0;
            loop {
                let at: [i32; 3] = std::array::from_fn(|k| walk.voxel[k] - orig[k]);
                if !at.iter().all(|at| (0..BEAM_BOX_SIDE as i32).contains(at)) {
                    break;
                }
                if held.opaque(at.map(|at| at as usize)) {
                    assert!(ahead <= gone, "{ahead} open, shut at {gone}: eye {eye:?} point {point:?}");
                    met += 1;
                    close += usize::from(gone - ahead < 3.0);
                    break;
                }
                let Some(axis) = walk.next() else { break };
                gone = walk.time(axis, walk.voxel[axis]) * long;
                walk.step(axis);
            }
        }
    }
    assert!(met > 5000 && close > met / 4, "{met} met something, {close} of them soon after the open part");
}
