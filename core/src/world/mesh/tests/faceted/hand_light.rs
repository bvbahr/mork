//! A lamp in the hand on natural ground, whose light the client works out at each pixel: held through its copy of
//! `terrain.c`'s rule (`carried_picture`) against the sim's levels, as the light check counts no steps where a carried
//! light shines.
#![allow(clippy::float_arithmetic, clippy::cast_precision_loss)]

use std::collections::BTreeSet;

use super::super::carried_picture::{FACET_SURFACE, INTERIOR, Lamp, NATURAL, Seen};
use super::shapes::{DUG_WITHIN, Levels, Works, built_and_dug, lamp, leaning, under_a_thin_crust};
use super::*;

/// Points a voxel along each of x and z.
const PARTS: i32 = 16;

/// The largest step between neighbouring points past what they are apart, in levels, that shows no edge.
const STEP: f32 = 0.75;

/// How far under the sim a point may be drawn, in levels: the rule looks a hair over it, which on the last of a layer is
/// the next one's.
const HAIR: f32 = 0.05;

/// A point of the ground, and how lit it is drawn.
#[derive(Clone, Copy)]
struct Pixel {
    at: [f32; 3],
    drawn: f32,
}

/// The ground of one chunk seen from above, `PARTS` points a voxel, by x and z.
struct Picture(Vec<Option<Pixel>>);

impl Picture {
    /// Points along each of x and z, those on both the chunk's borders with them.
    const SIDE: i32 = 16 * PARTS + 1;

    fn new() -> Self {
        Self(vec![None; (Self::SIDE * Self::SIDE) as usize])
    }

    fn set(&mut self, [x, z]: [i32; 2], to: Pixel) {
        assert!([x, z].iter().all(|c| (0..Self::SIDE).contains(c)), "{x} {z} is in the chunk");
        self.0[(x + Self::SIDE * z) as usize] = Some(to);
    }

    fn get(&self, [x, z]: [i32; 2]) -> Option<&Pixel> {
        let inside = [x, z].iter().all(|c| (0..Self::SIDE).contains(c));
        if inside { self.0[(x + Self::SIDE * z) as usize].as_ref() } else { None }
    }

    fn values(&self) -> impl Iterator<Item = &Pixel> + Clone {
        self.0.iter().flatten()
    }
}

/// The ground of `land` as `lamp` lights it, meshed `level` steps coarser than every voxel.
fn picture(lamp: &Lamp, land: &Land<'_>, level: usize) -> Picture {
    let scene = land.mesh(&[ChunkPos::new(0, 0, 0)], level);
    let mut out = Picture::new();
    for &quad in scene.per_chunk[0].1.iter().filter(|quad| quad.is_facet() && !quad.facet_cut()) {
        let of = [0, 1, 2].map(|id| facet_vertex(quad, id));
        let [a, b, c] = of.each_ref().map(|v| v.place);
        let area = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
        // From above one sees what faces up.
        if area > -1e-4 {
            continue;
        }
        let ([e, f], [g, h]) = ([0, 2].map(|k| b[k] - a[k]), [0, 2].map(|k| c[k] - a[k]));
        let (up, over) = (b[1] - a[1], c[1] - a[1]);
        let n = [up * h - f * over, f * g - e * h, e * over - up * g];
        let long = n.iter().map(|c| c * c).sum::<f32>().sqrt();
        let outward = n.map(|c| c / long);
        let along = |k: usize| {
            let ends = [a[k], b[k], c[k]].map(|c| c * PARTS as f32);
            let (low, high) = (ends.iter().copied().fold(f32::MAX, f32::min), ends.iter().copied().fold(0.0, f32::max));
            low.ceil() as i32..=high.floor() as i32
        };
        for (x, z) in along(0).flat_map(|x| along(2).map(move |z| (x, z))) {
            // Off the voxels' borders, where two would draw one point.
            let p = [(x as f32 + 0.01) / PARTS as f32, (z as f32 + 0.013) / PARTS as f32];
            let u = ((p[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (p[1] - a[2])) / area;
            let v = ((b[0] - a[0]) * (p[1] - a[2]) - (p[0] - a[0]) * (b[2] - a[2])) / area;
            if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                let at = [0, 1, 2].map(|k| a[k] + u * (b[k] - a[k]) + v * (c[k] - a[k]));
                out.set([x, z], Pixel { at, drawn: lamp.drawn((of[2].face, of[2].block), Seen { at, outward }) });
            }
        }
    }
    assert!(out.values().count() > 128, "there is ground");
    out
}

fn voxel_of(at: [f32; 3]) -> [i32; 3] {
    at.map(|c| c.floor() as i32)
}

/// The sim's level for ground in the voxel at `at`: its own, or where that is dark or shut the one over it.
fn seen(levels: &Levels, [x, y, z]: [i32; 3]) -> f32 {
    let level = |y| levels.level([x, y, z]);
    f32::from(if level(y) > 0 { level(y) } else { level(y + 1) })
}

/// The largest steps in a picture between points next to each other, past what they are apart: where both are lit, and
/// where one is at the light's rim, under a level.
fn steps(picture: &Picture) -> [f32; 2] {
    let mut most = [0.0_f32; 2];
    let places = (0..Picture::SIDE).flat_map(|z| (0..Picture::SIDE).map(move |x| [x, z]));
    for ([x, z], one) in places.filter_map(|at| Some((at, picture.get(at)?))) {
        for other in [[x + 1, z], [x, z + 1]].into_iter().filter_map(|at| picture.get(at)) {
            let apart: f32 = (0..3).map(|k| (one.at[k] - other.at[k]).abs()).sum();
            // Farther up or down they are not next to each other: a ledge.
            if (one.at[1] - other.at[1]).abs() <= 0.5 {
                let kind = usize::from(one.drawn.min(other.drawn) < 1.0);
                most[kind] = most[kind].max((one.drawn - other.drawn).abs() - apart);
            }
        }
    }
    most
}

/// Ground that rises by `[x, z]` eighths of a voxel a voxel, `up` eighths over a voxel's floor at the chunk's corner.
fn slope([sx, sz]: [i32; 2], up: i32) -> impl Fn(i32, i32, i32) -> i16 {
    // What is steeper than a voxel a voxel starts lower, so that the chunk holds more of it.
    let start = 4 - if sx > 8 { sx - 8 + sz } else { 0 };
    move |x, y, z| {
        let eighths = 8 * start + up + sx * x + sz * z;
        (eighths * Q / 8 - y * Q).clamp(-30_000, 30_000) as i16
    }
}

/// The same about the chunk's middle, where it ends `up` eighths over the floor of the voxel 7.
fn sloped([sx, sz]: [i32; 2], up: i32) -> impl Fn(i32, i32, i32) -> i16 {
    move |x, y, z| {
        let eighths = 56 + up + sx * (x - 8) + sz * (z - 8);
        (eighths * Q / 8 - y * Q).clamp(-30_000, 30_000) as i16
    }
}

fn nothing(_: i32, _: i32, _: i32) -> Option<Voxel> {
    None
}

/// The lamp held over the middle of a slope.
fn over_slope([sx, sz]: [i32; 2]) -> [i32; 3] {
    [8, (4 + sx + sz).min(11) + 4, 8]
}

/// Ground is no darker than the sim by a lamp in the hand, at any height in its voxel and however steep, and the light has
/// no step in it but at its rim, where it goes from dark to a level: there the shader, that reads 0 of a shut voxel and of
/// a dark one alike, cannot tell the two.
fn lights_without_a_step(ways: [[i32; 2]; 2]) {
    for (way, up) in ways.into_iter().flat_map(|way| [0, 2, 4, 5, 6].map(|up| (way, up))) {
        let depth = slope(way, up);
        let land = Land::grass(&depth, &nothing);
        let (lamp, levels) = lamp(&land, over_slope(way));
        let picture = picture(&lamp, &land, 0);
        for Pixel { at, drawn } in picture.values() {
            let sim = seen(&levels, voxel_of(*at));
            assert!(drawn + HAIR >= sim, "{way:?} up {up} at {at:?}: {drawn} for {sim}");
        }
        assert!(picture.values().any(|pixel| pixel.drawn > 7.0), "{way:?} up {up} is lit");
        let [lit, rim] = steps(&picture);
        assert!(lit < STEP && rim < 1.1, "{way:?} up {up}: a step of {lit}, {rim} at the rim");
    }
}

#[test]
fn a_lamp_in_the_hand_lights_level_ground_never_under_the_sim_and_without_a_step() {
    lights_without_a_step([[0, 0], [1, 0]]);
}

#[test]
fn a_lamp_in_the_hand_lights_gentle_ground_never_under_the_sim_and_without_a_step() {
    lights_without_a_step([[2, 1], [4, 2]]);
}

#[test]
fn a_lamp_in_the_hand_lights_a_slope_never_under_the_sim_and_without_a_step() {
    lights_without_a_step([[5, 4], [6, 3]]);
}

#[test]
fn a_lamp_in_the_hand_lights_a_slope_of_a_voxel_a_voxel_never_under_the_sim_and_without_a_step() {
    lights_without_a_step([[8, 0], [6, 5]]);
}

#[test]
fn a_lamp_in_the_hand_lights_steep_ground_never_under_the_sim_and_without_a_step() {
    lights_without_a_step([[10, 5], [14, 1]]);
}

#[test]
fn a_lamp_in_the_hand_lights_a_cliff_never_under_the_sim_and_without_a_step() {
    lights_without_a_step([[16, 0], [24, 0]]);
}

/// In a hollow every voxel round a point can be shut, in its own layer and in the one over it: the ground there takes
/// the light over them, as it is the ground that fills them, and shows no dark spot. A facet's plane does not know the
/// ground past the crease, so that the bottom of a pit a voxel wide can be two levels under the ground round it, where
/// it would be dark without the plane.
fn leaves_no_dark_spot_in_a_hollow(rises: [i32; 2]) {
    for (rise, up) in rises.into_iter().flat_map(|rise| [0, 2, 3, 5, 7].map(|up| (rise, up))) {
        let depth = |x: i32, y: i32, z: i32| {
            let height = 32 + up + rise * ((x - 8).abs() + (z - 8).abs());
            (height * Q / 8 - y * Q).clamp(-30_000, 30_000) as i16
        };
        let land = Land::grass(&depth, &nothing);
        let (lamp, _) = lamp(&land, [8, 8, 8]);
        let [lit, rim] = steps(&picture(&lamp, &land, 0));
        assert!(lit < 2.2 && rim < STEP, "sides of {rise}, up {up}: a step of {lit}, {rim} at the rim");
    }
}

#[test]
fn a_lamp_in_the_hand_leaves_no_dark_spot_in_a_hollow() {
    leaves_no_dark_spot_in_a_hollow([4, 6]);
}

#[test]
fn a_lamp_in_the_hand_leaves_no_dark_spot_in_a_steep_hollow() {
    leaves_no_dark_spot_in_a_hollow([8, 10]);
}

/// Ground far away is meshed in cells of 2 and 4 voxels and lit by the same rule, as a facet never says how coarse it is
/// (`draw_facet`): it is not under the sim there either.
#[test]
fn a_lamp_in_the_hand_lights_far_ground_by_the_same_rule() {
    for (way, up) in [[2, 1], [6, 3], [16, 0]].into_iter().flat_map(|way| [1, 5].map(|up| (way, up))) {
        let depth = slope(way, up);
        let land = Land::grass(&depth, &nothing);
        let (lamp, levels) = lamp(&land, over_slope(way));
        for level in [1, 2] {
            for Pixel { at, drawn } in picture(&lamp, &land, level).values() {
                let sim = seen(&levels, voxel_of(*at));
                assert!(drawn + HAIR >= sim, "{way:?} up {up} in cells of {level} at {at:?}: {drawn} for {sim}");
            }
        }
    }
}

/// Level ground, `up` eighths over the floor of the voxel 4: in the lower half of its voxel, which it leaves open, or in
/// the upper, which it shuts.
const HALVES: [i32; 2] = [2, 6];

fn solid(is: bool) -> Option<Voxel> {
    is.then(|| Voxel::new(WALL, RampMode::Off).expect("fits"))
}

/// A wall keeps a lamp's light off the ground behind it but for what goes over it. No ground there is lit brighter than
/// the voxel over the wall is, whichever half of its voxel it ends in, and a wall too high to go over leaves it dark.
#[test]
fn a_wall_does_not_lift_a_lamp_s_light_over_itself() {
    for up in HALVES {
        let depth = slope([0, 0], up);
        for tall in [1, 2, 6] {
            let wall = |x: i32, y: i32, _: i32| solid(x == 9 && (4..4 + tall).contains(&y));
            // Before the wall, in the lowest voxel it leaves open.
            let land = Land::grass(&depth, &wall);
            let (lamp, levels) = lamp(&land, [7, 5, 8]);
            let over = f32::from(levels.level([9, 4 + tall, 8]));
            let picture = picture(&lamp, &land, 0);
            let behind: Vec<Pixel> = picture.values().copied().filter(|pixel| pixel.at[0] > 10.0).collect();
            assert!(!behind.is_empty(), "there is ground behind the wall");
            for Pixel { at, drawn } in behind {
                let sim = seen(&levels, voxel_of(at));
                assert!(drawn + HAIR >= sim, "{tall} high, up {up} at {at:?}: {drawn} for {sim}");
                let most = if tall == 6 { 0.0 } else { over };
                assert!(drawn <= most, "{tall} high, up {up} at {at:?}: {drawn} for {most}");
            }
        }
    }
}

/// A floor one voxel thick keeps the light of a lamp over it off the ground under it, a voxel over the ground or lying
/// on it, whichever half of its voxel the ground ends in.
#[test]
fn a_thin_floor_keeps_a_lamp_s_light_off_the_ground_under_it() {
    for up in HALVES {
        let depth = slope([0, 0], up);
        for floor in [5, 6] {
            let slab = |_: i32, y: i32, _: i32| solid(y == floor);
            let land = Land::grass(&depth, &slab);
            let (lamp, _) = lamp(&land, [8, floor + 1, 8]);
            for Pixel { at, drawn } in picture(&lamp, &land, 0).values() {
                assert_eq!(*drawn, 0.0, "a floor at {floor}, ground up {up} at {at:?}");
            }
        }
    }
}

/// The voxel's floor the ground's middle in the column at `[x, z]` leaves open, as the generator fills it.
fn open_of(depth: &impl Fn(i32, i32, i32) -> i16, [x, z]: [i32; 2]) -> i32 {
    let middle =
        [[0, 0], [1, 0], [0, 1], [1, 1]].map(|[dx, dz]| i32::from(depth(x + dx, 6, z + dz))).iter().sum::<i32>();
    6 + (middle + 2 * Q - 1).div_euclid(4 * Q)
}

/// A level floor on sloping ground keeps the light off it: the plane of a facet tells ground from floor in the column of
/// the point. Under a floor nothing is lit but by less than two levels at the end of a lamp's reach, up to where the
/// ground's own middle is in the floor.
#[test]
fn a_floor_on_a_slope_keeps_a_lamp_s_light_off_the_ground_under_it() {
    for (way, up) in [[2, 0], [2, 2], [6, 0], [6, 6]].into_iter().flat_map(|way| [1, 5].map(|up| (way, up))) {
        let depth = sloped(way, up);
        let floor = open_of(&depth, [8, 8]);
        let slab = |_: i32, y: i32, _: i32| solid(y == floor);
        let land = Land::grass(&depth, &slab);
        let (lamp, _) = lamp(&land, [8, floor + 1, 8]);
        let picture = picture(&lamp, &land, 0);
        let under = picture.values().filter(|&&Pixel { at: [x, y, z], .. }| {
            y < floor as f32 - 0.02 && open_of(&depth, [x.floor() as i32, z.floor() as i32]) <= floor
        });
        assert!(under.clone().count() > 1000, "there is ground under the floor");
        for Pixel { at, drawn } in under {
            assert!(*drawn < 2.0, "a floor at {floor}, {way:?} up {up} at {at:?}: {drawn}");
        }
        assert!(picture.values().any(|pixel| pixel.drawn > 7.0), "{way:?} up {up} is lit over the floor");
    }
}

/// The foot of a wall on sloping ground takes no more light than comes over the wall, on whichever side the lamp is.
#[test]
fn a_wall_on_a_slope_does_not_lift_a_lamp_s_light_over_itself() {
    for (way, side) in [[2, 0], [2, 2], [6, 0], [6, 6]].into_iter().flat_map(|way| [6, 11].map(|side| (way, side))) {
        let depth = sloped(way, 3);
        for tall in [2, 9] {
            let wall = |x: i32, y: i32, z: i32| solid(x == 9 && (-1..tall).contains(&(y - open_of(&depth, [x, z]))));
            let land = Land::grass(&depth, &wall);
            let (lamp, levels) = lamp(&land, [side, open_of(&depth, [side, 8]) + 1, 8]);
            let over = levels.lit().iter().filter(|at| at[0] == 9);
            let over = over.map(|&at| f32::from(levels.level(at))).fold(0.0, f32::max);
            let most = if tall == 9 { 0.0 } else { over };
            let picture = picture(&lamp, &land, 0);
            let behind = |x: f32| if side < 9 { x > 10.0 } else { x < 9.0 };
            assert!(picture.values().any(|pixel| behind(pixel.at[0])), "there is ground behind the wall");
            for Pixel { at, drawn } in picture.values().filter(|pixel| behind(pixel.at[0])) {
                assert!(*drawn <= most, "{tall} high, {way:?} from {side} at {at:?}: {drawn} for {most}");
            }
        }
    }
}

/// Where two slopes meet, a facet's plane runs on past the crease: over a ridge or in a valley the light has no step for
/// it. `way` is 1 for a valley and -1 for a ridge.
fn has_no_step_where_slopes_meet(way: i32) {
    for (left, right) in [(6, 4), (0, 6), (8, 8), (8, 0)] {
        for up in [3, 5, 7] {
            let depth = move |x: i32, y: i32, _: i32| {
                let height = 56 - way * 16 + up + way * if x < 9 { left * (9 - x) } else { right * (x - 9) };
                (height * Q / 8 - y * Q).clamp(-30_000, 30_000) as i16
            };
            let land = Land::grass(&depth, &nothing);
            let (lamp, _) = lamp(&land, [8, open_of(&depth, [8, 8]) + 2, 8]);
            let [lit, rim] = steps(&picture(&lamp, &land, 0));
            assert!(lit < STEP && rim < 1.1, "{left} and {right}, {way} up {up}: a step of {lit}, {rim} at the rim");
        }
    }
}

#[test]
fn a_lamp_in_the_hand_has_no_step_over_a_ridge() {
    has_no_step_where_slopes_meet(-1);
}

#[test]
fn a_lamp_in_the_hand_has_no_step_in_a_valley() {
    has_no_step_where_slopes_meet(1);
}

/// How lit a flat face up is drawn at a point: from the nine voxels of the layer it looks into alone.
fn as_flat(lamp: &Lamp, [x, y, z]: [f32; 3]) -> f32 {
    lamp.drawn((3, 0), [x, y - 0.5 + 1.0 / 128.0, z])
}

/// The most a flat face shows at a point's height in its voxel, going over to the layer above as the ground's light does.
fn as_flat_over_the_height(lamp: &Lamp, [x, y, z]: [f32; 3]) -> f32 {
    let (layer, part) = (y.floor(), y - y.floor());
    let [own, over] = [layer, layer + 1.0].map(|y| as_flat(lamp, [x, y, z]));
    own.max(own * (1.0 - part) + over * part)
}

/// A lamp in a cavity under the ground, a roof of it one or two voxels thick between, does not shine up through it, and
/// what shows beside the cavity ends without a step. On a steep slope a cavity lies beside the open, not under it alone,
/// and shows by the corner they share as it does on a flat face: no point is lit more than one there. What is lit by the
/// last level of a light counts under a dark voxel too, as open ground may be lit so: that much may show.
fn keeps_a_lamp_under_it(way: [i32; 2]) {
    for (up, thick) in [1, 3, 5, 7, 8].into_iter().flat_map(|up| [1, 2].map(|thick| (up, thick))) {
        let depth = sloped(way, up);
        let within = |x: i32, y: i32, z: i32| {
            (6..=10).contains(&x) && (6..=10).contains(&z) && open_of(&depth, [x, z]) - 1 - y == thick
        };
        let cavity =
            |x: i32, y: i32, z: i32| within(x, y, z).then(|| Voxel::new(AIR, RampMode::Off).expect("air is a block"));
        let land = Land::grass(&depth, &cavity);
        let (lamp, levels) = lamp(&land, [8, open_of(&depth, [8, 8]) - 1 - thick, 8]);
        assert!(levels.lit().iter().all(|&[x, y, z]| within(x, y, z)), "it is shut in");
        let picture = picture(&lamp, &land, 0);
        for Pixel { at, drawn } in picture.values() {
            let flat = as_flat_over_the_height(&lamp, *at);
            assert!(*drawn < flat + 1.0, "{way:?} up {up}, {thick} thick at {at:?}: {drawn} for {flat}");
        }
        let [_, rim] = steps(&picture);
        assert!(rim < 1.1, "{way:?} up {up}, {thick} thick: a step of {rim}");
    }
}

#[test]
fn a_lamp_under_level_ground_does_not_light_it_from_below() {
    keeps_a_lamp_under_it([0, 0]);
}

#[test]
fn a_lamp_under_gentle_ground_does_not_light_it_from_below() {
    keeps_a_lamp_under_it([2, 2]);
}

#[test]
fn a_lamp_under_a_slope_does_not_light_it_from_below() {
    keeps_a_lamp_under_it([6, 0]);
}

#[test]
fn a_lamp_under_steep_ground_does_not_light_it_from_below() {
    keeps_a_lamp_under_it([6, 6]);
}

/// Ground that leaves a layer beside a shut voxel with a lamp in it has no line of light where it is looked at from a hair
/// over it: the ground is between them, and nothing of the lamp shows.
#[test]
fn a_lamp_beside_a_layer_s_border_draws_no_line_along_it() {
    let depth = sloped([8, 0], 2);
    let hole = |x: i32, y: i32, z: i32| {
        ([x, y, z] == [9, 7, 8]).then(|| Voxel::new(AIR, RampMode::Off).expect("air is a block"))
    };
    let land = Land::grass(&depth, &hole);
    let (lamp, levels) = lamp(&land, [9, 7, 8]);
    assert_eq!(levels.lit().len(), 1, "it is shut in");
    let outward = [-0.5_f32.sqrt(), 0.5_f32.sqrt(), 0.0];
    let drawn = |n: i32| {
        let x = 8.0 + n as f32 / 512.0;
        lamp.drawn((3, INTERIOR | FACET_SURFACE), Seen { at: [x, x - 0.75, 8.5], outward })
    };
    let most = (0..512).map(drawn).fold(0.0, f32::max);
    assert!(most == 0.0, "{most} shows");
}

/// Past a corner whose two sides are shut the ground takes the light of the voxel across it, as a flat face does.
#[test]
fn ground_is_lit_past_a_shut_corner_as_a_flat_face_is() {
    let depth = slope([0, 0], 0);
    let shut = |x: i32, y: i32, z: i32| solid(matches!([x, y, z], [6 | 8, 4, 7] | [7, 4, 6 | 8] | [7, 5, 7]));
    let land = Land::grass(&depth, &shut);
    let (lamp, levels) = lamp(&land, [7, 4, 7]);
    assert_eq!(levels.lit().len(), 1, "it is shut in");
    let at = [8.1, 4.0, 8.1];
    let drawn = lamp.drawn((3, INTERIOR | FACET_SURFACE), at);
    assert!((drawn - as_flat(&lamp, at)).abs() < HAIR && drawn > 10.0, "{drawn} for {}", as_flat(&lamp, at));
}

/// A point of a block's face, and what the client is told of the face.
struct FacePoint {
    at: [f32; 3],
    said: (u32, u32),
}

/// Points of the faces of blocks among `quads`, off their borders.
fn face_points(quads: &[Quad]) -> Vec<FacePoint> {
    const PARTS: i32 = 6;
    let mut out = Vec::new();
    for &quad in quads.iter().filter(|quad| !quad.is_facet() || quad.facet_cut()) {
        let mut of = |said, [a, b, c]: [[f32; 3]; 3]| {
            for (i, j) in (0..PARTS).flat_map(|i| (0..PARTS - i).map(move |j| (i, j))) {
                let [u, v] = [i, j].map(|n| (n as f32 + 0.1) / PARTS as f32);
                let at = [0, 1, 2].map(|k| a[k] + u * (b[k] - a[k]) + v * (c[k] - a[k]));
                out.push(FacePoint { at, said });
            }
        };
        if quad.is_facet() {
            let v = [0, 1, 2].map(|id| facet_vertex(quad, id));
            of((v[2].face, v[2].block), v.each_ref().map(|v| v.place));
        } else {
            let v = [0, 1, 2, 3].map(|id| vertex(quad, id, false));
            let at = v.each_ref().map(|v| v.at.map(|c| c as f32 / 16.0));
            of((v[2].face, v[2].block), [at[0], at[1], at[2]]);
            of((v[3].face, v[3].block), [at[2], at[1], at[3]]);
        }
    }
    out
}

/// The voxel a face looks into at a point.
fn before(point: &FacePoint) -> [i32; 3] {
    let out = ADJ[(point.said.0 & 7) as usize];
    [0, 1, 2].map(|k| (point.at[k] + out[k] as f32 * 0.5).floor() as i32)
}

/// Ground beside a block may shut the voxel before its face and leave a strip of it to be seen, nearly a voxel high at
/// most, or on a steep slope all of it: that is lit as the ground there is, by the voxel over it. So on a wall and on a
/// slab whose top the ground runs over.
fn lights_blocks_over_ground(ways: [[i32; 2]; 4]) {
    let mut strips = 0;
    for (way, up) in ways.into_iter().flat_map(|way| [1, 4, 5, 7].map(|up| (way, up))) {
        let depth = sloped(way, up);
        for top in [14, 7] {
            let block = |x: i32, y: i32, _: i32| solid(x >= 9 && (0..=top).contains(&y));
            let over = open_of(&depth, [7, 8]).max(if top == 7 { 8 } else { 0 });
            let land = Land::grass(&depth, &block);
            let (lamp, levels) = lamp(&land, [7, over + 1, 8]);
            let level = |at: [i32; 3]| f32::from(levels.level(at));
            let scene = land.mesh(&[ChunkPos::new(0, 0, 0)], 0);
            for point in face_points(&scene.per_chunk[0].1) {
                let [x, y, z] = before(&point);
                let shut = y < open_of(&depth, [x, z]);
                let sim = level([x, y + i32::from(shut), z]);
                let drawn = lamp.drawn(point.said, point.at);
                assert!(drawn + HAIR >= sim, "{way:?} up {up}, top {top}, at {:?}: {drawn} for {sim}", point.at);
                strips += usize::from(shut && sim > 1.0);
            }
        }
    }
    assert!(strips > 100, "the ground shuts the voxels before some: {strips}");
}

#[test]
fn a_lamp_in_the_hand_lights_the_strip_of_a_block_over_gentle_ground() {
    lights_blocks_over_ground([[0, 0], [2, 0], [0, 2], [-3, 1]]);
}

#[test]
fn a_lamp_in_the_hand_lights_the_strip_of_a_block_over_steep_ground() {
    lights_blocks_over_ground([[0, 6], [-6, 3], [-12, 0], [-16, 5]]);
}

/// The strip under a floor that lies on the ground stays dark, though the lamp over the floor lights the voxel over that.
#[test]
fn a_strip_under_a_floor_on_the_ground_stays_dark() {
    for up in [5, 6, 7] {
        let depth = slope([0, 0], up);
        // A wall, and a floor before a part of it.
        let blocks = |x: i32, y: i32, z: i32| solid(x == 9 && y >= 0 || x < 9 && y == 5 && z >= 6);
        let land = Land::grass(&depth, &blocks);
        let (lamp, _) = lamp(&land, [8, 6, 9]);
        let scene = land.mesh(&[ChunkPos::new(0, 0, 0)], 0);
        let points = face_points(&scene.per_chunk[0].1);
        let strip =
            |point: &&FacePoint| (point.at[0] - 9.0).abs() < 0.01 && before(point)[0] == 8 && before(point)[1] == 4;
        let under = points.iter().filter(strip).filter(|point| point.at[2] > 7.0);
        assert!(under.clone().count() > 10, "there is a strip under the floor");
        for point in under {
            assert_eq!(lamp.drawn(point.said, point.at), 0.0, "up {up} at {:?}", point.at);
        }
        let lit = points.iter().filter(strip).filter(|point| point.at[2] < 5.0);
        assert!(lit.clone().any(|point| lamp.drawn(point.said, point.at) > 7.0), "up {up}: it is lit beside the floor");
    }
}

/// Under a wall of ground that leans out, what is lit over its lip does not shine down through it, however little it leans,
/// and what is lit before it lights it whole. The sim lights the ground in the last layer under the lip by the voxels over
/// it, and that fades out over the layer under that one.
#[test]
fn ground_that_leans_out_is_not_lit_from_over_its_lip() {
    for (way, up) in [4, 7, 10].into_iter().flat_map(|way| [0, 3, 5].map(|up| (way, up))) {
        let depth = |x: i32, y: i32, _: i32| {
            let (top, wall) = (64 + up - 8 * y, 8 * (x - 8) + way * (y - 8));
            (top.min(wall) * Q / 8).clamp(-30_000, 30_000) as i16
        };
        let scene = mesh_scene(&[ChunkPos::new(0, 0, 0)], &depth, &|_, _, _| GRASS, &nothing, 0);
        let lamp =
            |over: bool| Lamp::of(VoxelPos::new(8, 9, 8), move |[_, y, _]| if (y >= 8) == over { 13 } else { 0 });
        let (over, before) = (lamp(true), lamp(false));
        let mut points = 0;
        for (point, said) in ground_points(&scene.per_chunk[0].1) {
            let Seen { at, outward } = point;
            if outward[1] > -0.02 || at[1] >= 6.0 {
                continue;
            }
            let [over, before] = [&over, &before].map(|lamp| lamp.drawn(said, point));
            assert!(over < 1.0, "8:{way} up {up} at {at:?}, {outward:?}: {over}");
            assert!(before > 12.9, "8:{way} up {up} at {at:?}, {outward:?}: {before}");
            points += 1;
        }
        assert!(points > 100, "it leans out");
    }
}

/// Points of the natural ground among `quads`, off their borders, and what the client is told of the facet each is on.
fn ground_points(quads: &[Quad]) -> Vec<(Seen, (u32, u32))> {
    const PARTS: i32 = 4;
    let mut out = Vec::new();
    for &quad in quads.iter().filter(|quad| quad.is_facet() && !quad.facet_cut()) {
        let of = [0, 1, 2].map(|id| facet_vertex(quad, id));
        let [a, b, c] = of.each_ref().map(|v| v.place);
        let [e, f] = [b, c].map(|p| [0, 1, 2].map(|k| p[k] - a[k]));
        let n = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
        let long = n.iter().map(|c| c * c).sum::<f32>().sqrt();
        let outward = n.map(|c| c / long);
        for (i, j) in (0..PARTS).flat_map(|i| (0..PARTS - i).map(move |j| (i, j))) {
            let [u, v] = [i, j].map(|n| (n as f32 + 0.1) / PARTS as f32);
            let at = [0, 1, 2].map(|k| a[k] + u * e[k] + v * f[k]);
            out.push((Seen { at, outward }, (of[2].face, of[2].block)));
        }
    }
    out
}

/// A lip of ground that leans out below, whatever is over it, is lit no darker than the sim by a lamp over it, at its edge
/// or under it, its top included: there the ground shuts its own voxel, and the light is in the one over that. Nor is
/// what leans out dark beside lit air.
fn lights_a_lip_up_to_its_top(belows: [i32; 2]) {
    let mut shut = 0;
    for (below, over) in belows.into_iter().flat_map(|below| [-16, -8, 0, 8].map(|over| (below, over))) {
        for off in [0, 2, 5] {
            let depth = |x: i32, y: i32, _: i32| {
                let wall = 8 * (x - 8) - off + (if y < 8 { below } else { over }) * (y - 8);
                (wall.min(8 * (10 - y)) * Q / 8).clamp(-30_000, 30_000) as i16
            };
            let land = Land::grass(&depth, &nothing);
            let points = ground_points(&land.mesh(&[ChunkPos::new(0, 0, 0)], 0).per_chunk[0].1);
            let lamps = [[8, 8, 8], [6, 7, 8], [10, 10, 8]].map(|eye| lamp(&land, eye));
            for ((lamp, levels), &(point, said)) in lamps.iter().flat_map(|lamp| points.iter().map(move |p| (lamp, p)))
            {
                let voxel = voxel_of(point.at);
                let (sim, drawn) = (seen(levels, voxel), lamp.drawn(said, point));
                let Seen { at, outward } = point;
                assert!(drawn + HAIR >= sim, "8:{below}, 8:{over} off {off} at {at:?}, {outward:?}: {drawn} for {sim}");
                let before = levels.level(voxel_of([0, 1, 2].map(|k| at[k] + outward[k] * 0.75)));
                let leans = outward[1] < -0.02;
                assert!(
                    !leans || before < 5 || drawn > 2.0,
                    "8:{below}, 8:{over} off {off} at {at:?}: {drawn} beside {before}"
                );
                shut += usize::from(leans && sim > 1.0 && levels.level(voxel) == 0);
            }
        }
    }
    assert!(shut > 100, "ground that leans out shuts its own voxel at some: {shut}");
}

#[test]
fn a_lip_is_lit_never_under_the_sim_up_to_its_top() {
    lights_a_lip_up_to_its_top([1, 4]);
}

#[test]
fn a_lip_far_out_is_lit_never_under_the_sim_up_to_its_top() {
    lights_a_lip_up_to_its_top([8, 16]);
}

/// Ground whose wall along x leans out under a lip at height 8: `below` eighths of a voxel a voxel under it, and over it back
/// by two voxels a voxel. The wall is `off` eighths into the voxels 8 at the lip.
fn lip(below: i32, off: i32) -> impl Fn(i32, i32, i32) -> i16 {
    move |x, y, _| {
        let wall = 8 * (x - 8) - off + if y < 8 { below } else { -16 } * (y - 8);
        (wall * Q / 8).clamp(-30_000, 30_000) as i16
    }
}

/// The points of a chunk's ground that leans out, and how lit `lamp` draws each.
fn under_the_lip(depth: &impl Fn(i32, i32, i32) -> i16, lamp: &Lamp) -> Vec<(Seen, f32)> {
    let scene = mesh_scene(&[ChunkPos::new(0, 0, 0)], depth, &|_, _, _| GRASS, &nothing, 0);
    let points = ground_points(&scene.per_chunk[0].1).into_iter().filter(|(point, _)| point.outward[1] < -0.02);
    points.map(|(point, said)| (point, lamp.drawn(said, point))).collect()
}

/// A lit hollow shut in the ground behind a wall that leans out does not shine through it.
#[test]
fn ground_that_leans_out_is_not_lit_by_a_hollow_behind_it() {
    let lamp = Lamp::of(VoxelPos::new(9, 6, 9), |at| if at == [9, 6, 9] { 13 } else { 0 });
    let drawn = under_the_lip(&lip(1, 1), &lamp);
    assert!(drawn.len() > 100, "it leans out");
    let most = drawn.iter().max_by(|a, b| a.1.total_cmp(&b.1)).expect("some");
    assert!(most.1 == 0.0, "{} at {:?}", most.1, most.0.at);
}

/// Ground that leans out has no step in its light from a voxel to the next in one plane, by a lamp over its lip and by one
/// before it: looked at on both sides of every side of a voxel that the plane goes through.
#[test]
fn ground_that_leans_out_is_lit_without_a_step_across_voxels() {
    let mut most = (0.0, String::new());
    for (below, off) in [1, 3, 8, 20].into_iter().flat_map(|below| [1, 4, 7].map(|off| (below, off))) {
        let depth = lip(below, off);
        let land = Land::grass(&depth, &nothing);
        for eye in [[8, 8, 9], [6, 7, 8], [10, 10, 8], [5, 4, 8]] {
            let (lamp, _) = lamp(&land, eye);
            let long = ((64 + below * below) as f32).sqrt();
            let outward = [-8.0 / long, -below as f32 / long, 0.0];
            let x_at = |y: f32| 8.0 + (off as f32 - below as f32 * (y - 8.0)) / 8.0;
            let drawn = |at: [f32; 3]| lamp.drawn((0, NATURAL), Seen { at, outward });
            let mut look = |at: [f32; 3], along: [f32; 3]| {
                let [a, b] = [-1.0, 1.0].map(|side| drawn([0, 1, 2].map(|k| at[k] + side * along[k] / 1000.0)));
                if (a - b).abs() > most.0 {
                    most = ((a - b).abs(), format!("8:{below} off {off} by {eye:?} at {at:?}: {a} and {b}"));
                }
            };
            let up = [-below as f32 / 8.0, 1.0, 0.0];
            for n in 0..64 {
                let z = 6.0 + n as f32 / 16.0;
                for y in 3..8 {
                    look([x_at(y as f32), y as f32, z + 0.01], up);
                }
                let y = 4.0 + n as f32 / 16.0 + 0.01;
                for z in 5..12 {
                    look([x_at(y), y, z as f32], [0.0, 0.0, 1.0]);
                }
                for x in 0..16 {
                    let y = 8.0 - (8.0 * (x as f32 - 8.0) - off as f32) / below as f32;
                    if (3.0..8.0).contains(&y) {
                        look([x as f32, y, z + 0.01], up);
                    }
                }
            }
        }
    }
    assert!(most.0 < 0.1, "a step of {} at 8:{}", most.0, most.1);
}

/// A grid with one lit voxel.
fn one_voxel(lit: [i32; 3]) -> Lamp {
    Lamp::of(VoxelPos::new(lit[0], lit[1], lit[2]), move |at| if at == lit { LAMP_LEVEL } else { 0 })
}

/// How far the middle of `voxel` is before the plane through `at` that faces `outward`, and how far at most where the plane
/// goes through it.
fn before_plane(&Seen { at, outward }: &Seen, voxel: [i32; 3]) -> (f32, f32) {
    let to = |k: usize| outward[k] * (voxel[k] as f32 + 0.5 - at[k]);
    ((0..3).map(to).sum(), outward.iter().map(|c| c.abs() * 0.5).sum())
}

/// How near a voxel is to a plane that goes past it and still counts as on it, in voxels.
const TOUCHES: f32 = 0.04;

/// The sim lights ground that shuts its voxel by the voxel over it, though under ground that leans out that one is in the
/// ground. So a lit hollow there does light the ground in the voxel under it, and no other.
#[test]
fn ground_that_leans_out_takes_a_hollow_over_it_only_where_the_sim_does() {
    let mut lit = 0;
    for (lean, off) in [1, 3, 8, 20, 60].into_iter().flat_map(|lean| [1, 4, 6].map(|off| (lean, off))) {
        let long = ((64 + lean * lean) as f32).sqrt();
        let outward = [-8.0 / long, -lean as f32 / long, 0.0];
        for (x, y) in (4..12).flat_map(|x| (4..12).map(move |y| (x, y))) {
            let lamp = one_voxel([x, y, 8]);
            for (n, m) in (0..80).flat_map(|n| (0..12).map(move |m| (n, m))) {
                let up = 3.0 + n as f32 / 8.0 + 0.007;
                let at = [8.0 + (off as f32 - lean as f32 * (up - 8.0)) / 8.0, up, 6.0 + m as f32 / 2.4 + 0.003];
                let point = Seen { at, outward };
                let (depth, half) = before_plane(&point, [x, y, 8]);
                if depth >= -half - TOUCHES {
                    continue;
                }
                let drawn = lamp.drawn((0, NATURAL), point);
                let sims = voxel_of(at) == [x, y - 1, 8];
                assert!(sims || drawn == 0.0, "{drawn} at {at:?} by [{x}, {y}, 8], 8:{lean} off {off}");
                lit += usize::from(drawn > 0.0);
            }
        }
    }
    assert!(lit > 100, "only {lit} points are lit so");
}

/// A lamp in a tunnel under a crust one voxel thick lights nothing of the ground outside, whichever way that leans.
/// At `least` so many points are looked at.
fn does_not_light_the_hill_from_a_tunnel<const LEANS: usize>(wall: bool, leans: [i32; LEANS], least: usize) {
    let mut seen = 0;
    for (lean, off) in leans.into_iter().flat_map(|lean| [0, 3, 5].map(|off| (lean, off))) {
        let depth = leaning(wall, lean, off);
        for corners in [false, true] {
            let dug = under_a_thin_crust(&depth, corners);
            let holes = |x: i32, y: i32, z: i32| {
                let near = [x, y, z].iter().all(|c| DUG_WITHIN.contains(c));
                (near && dug.contains(&[x, y, z])).then(|| Voxel::new(AIR, RampMode::Off).expect("air is a block"))
            };
            let land = Land::grass(&depth, &holes);
            let points = ground_points(&land.mesh(&[ChunkPos::new(0, 0, 0)], 0).per_chunk[0].1);
            for eye in dug.iter().step_by(dug.len() / 3 + 1) {
                let (lamp, levels) = lamp(&land, *eye);
                assert!(levels.lit().len() > 8 && levels.lit().iter().all(|at| dug.contains(at)), "the tunnel is shut");
                for (point, said) in &points {
                    // The sim lights ground by the voxel over it, so also a crust that hangs under the tunnel.
                    let [x, y, z] = voxel_of(point.at);
                    if [y, y + 1].into_iter().any(|y| levels.level([x, y, z]) > 0) {
                        continue;
                    }
                    let drawn = lamp.drawn(*said, *point);
                    let what = || format!("wall {wall} lean {lean} off {off} at {:?} by {eye:?}", point.at);
                    assert!(drawn == 0.0, "{drawn} outside, {}", what());
                    assert_eq!(point.outward[1] <= -1.0 / 64.0, wall && lean > 0, "{}", what());
                    seen += 1;
                }
            }
        }
    }
    assert!(seen > least, "only {seen} points");
}

#[test]
fn a_lamp_in_a_tunnel_under_a_thin_crust_does_not_light_the_hill() {
    does_not_light_the_hill_from_a_tunnel(false, [0, 1, 4, 8], 10_000);
}

#[test]
fn a_lamp_in_a_tunnel_behind_a_thin_wall_of_ground_does_not_light_what_is_before_it() {
    does_not_light_the_hill_from_a_tunnel(true, [-4, 0], 10_000);
}

#[test]
fn a_lamp_in_a_tunnel_behind_a_thin_crust_that_leans_out_does_not_light_what_is_before_it() {
    does_not_light_the_hill_from_a_tunnel(true, [2, 8, 16], 10_000);
}

/// A lit hollow shut in the ground on all sides gives ground that leans out nothing from behind the facet's plane.
///
/// Its cap records a known fault, no rule: beside a crease a hollow may lie before the plane, which has no end, and still be
/// behind the ground, and there it shines through, as on other natural ground. B-ICXWFGD3AWBXNLRP is to end that. The cap
/// keeps it from growing till then.
#[test]
fn a_hollow_shines_through_ground_that_leans_out_only_beside_a_crease() {
    let clamp = |v: i32| (v * Q / 8).clamp(-30_000, 30_000) as i16;
    let round = move |x: i32, y: i32, _: i32| clamp((x - 8).pow(2) / 2 + (y - 8).pow(2) / 2 - 11);
    let rough = move |x: i32, y: i32, z: i32| {
        let bump = [9, -14, 4, -6, 17, -11, 2, 13][(x / 4 * 3 + y / 4 * 5 + z / 4 * 6).rem_euclid(8) as usize];
        clamp((x - 8).abs() * 3 + (y - 8).abs() * 3 - 22 + bump)
    };
    let (mut behind, mut creased, mut upright) = (0, (0, 0.0_f32), 0.0_f32);
    for depth in [&round as &dyn Fn(i32, i32, i32) -> i16, &rough] {
        let land = Land::grass(&depth, &nothing);
        let chunk = land.chunk(ChunkPos::new(0, 0, 0));
        let shut = |[x, y, z]: [i32; 3]| land.table.opaque(chunk.blocks[VoxelPos::new(x, y, z).index()].block());
        let points = ground_points(&land.mesh(&[ChunkPos::new(0, 0, 0)], 0).per_chunk[0].1);
        let shown: BTreeSet<_> = points.iter().map(|(point, _)| voxel_of(point.at)).collect();
        for hollow in (0..14 * 14 * 14).map(|n| [1 + n % 14, 1 + n / 196, 1 + n / 14 % 14]) {
            let around = ADJ.map(|by| [0, 1, 2].map(|k| hollow[k] + by[k]));
            if shown.contains(&hollow) || !shut(hollow) || !around.into_iter().all(shut) {
                continue;
            }
            let lamp = one_voxel(hollow);
            for (point, said) in &points {
                if (0..3).any(|k| (point.at[k] - hollow[k] as f32 - 0.5).abs() > 2.0) {
                    continue;
                }
                let under = [hollow[0], hollow[1] - 1, hollow[2]];
                let drawn = || lamp.drawn(*said, *point);
                if point.outward[1] > -1.0 / 64.0 {
                    if voxel_of(point.at) != under {
                        upright = upright.max(drawn());
                    }
                    continue;
                }
                let [(depth, half), (over, _)] = [hollow, under].map(|voxel| before_plane(point, voxel));
                // The sim itself lights ground by the voxel over it.
                if over.abs() <= half + TOUCHES {
                    continue;
                }
                if depth < -half - TOUCHES {
                    let drawn = drawn();
                    assert!(drawn == 0.0, "{drawn} at {:?} by {hollow:?} behind it", point.at);
                    behind += 1;
                } else if depth > half {
                    creased = (creased.0 + 1, creased.1.max(drawn()));
                }
            }
        }
    }
    assert!(behind > 10_000 && creased.0 > 300, "{behind} behind, {} beside a crease", creased.0);
    assert!(creased.1 < 7.0 && creased.1 < upright, "{} beside a crease, other ground {upright}", creased.1);
}

/// Rounding does not show. A plane turned by as little as two pixels or two triangles of a facet may find it differs draws the
/// same light, wherever it passes the voxels' corners: no voxel is in or out by a hair. At the lean from which ground
/// counts as leaning out it changes by less than a level, from one rule to the other.
#[test]
fn ground_that_leans_out_is_lit_alike_by_a_plane_turned_a_hair() {
    const HAIR: f32 = 1.0 / 8192.0;
    let turned = |lamp: &Lamp, at: [f32; 3], out: [f32; 3]| {
        let long = out.iter().map(|c| c * c).sum::<f32>().sqrt();
        lamp.drawn((0, NATURAL), Seen { at, outward: out.map(|c| c / long) })
    };
    let (mut most, mut across, mut passed) = (0.0_f32, 0.0_f32, 0);
    for (lean, eye) in [0, 1, 8, 13, 60].into_iter().flat_map(|lean| [[5, 7, 8], [3, 10, 8]].map(|eye| (lean, eye))) {
        let wall =
            move |x: i32, y: i32, _: i32| ((8 * (x - 8) - 4 + lean * (y - 8)) * Q / 8).clamp(-30_000, 30_000) as i16;
        // By a lamp's own light no voxel that the plane just passes is lit, so any light at all is looked at too.
        let any =
            |[x, y, z]: [i32; 3]| if (x * 7 + y * 5 + z * 3) % 4 == 0 { (x * y + z).rem_euclid(14) as u8 } else { 0 };
        let lamps = [lamp(&Land::grass(&wall, &nothing), eye).0, Lamp::of(VoxelPos::new(eye[0], eye[1], eye[2]), any)];
        let lean = lean as f32 / 8.0;
        // The plane moved by a 256th of a voxel at a time, finer than the ground's corners lie.
        for (off, n) in (0..256).flat_map(|off| (0..24).map(move |n| (off, n))) {
            let y = 6.0 + n as f32 / 6.0 + 0.007;
            let at = [8.0 + off as f32 / 256.0 - lean * (y - 8.0), y, 6.0 + (n * 7 % 24) as f32 / 6.0 + 0.003];
            if lean == 0.0 {
                let [upright, leaning] = [0.0155, 0.0158].map(|lean| turned(&lamps[0], at, [-1.0, -lean, 0.0]));
                across = across.max((upright - leaning).abs());
                continue;
            }
            for lamp in &lamps {
                let as_is = turned(lamp, at, [-1.0, -lean, 0.0]);
                for by in [[-HAIR, 0.0], [HAIR, 0.0], [0.0, -HAIR], [0.0, HAIR]] {
                    let off = (as_is - turned(lamp, at, [-1.0, by[0] - lean, by[1]])).abs();
                    most = most.max(off);
                    passed += usize::from(off > 0.001);
                }
            }
        }
    }
    assert!(passed > 100, "the plane passes by where a voxel's part fades out");
    assert!(most < 0.25, "{most} by a hair");
    assert!(across < 1.0, "{across} from one rule to the other");
}

/// Ground that players built on and dug in is never under the sim by a lamp in the hand.
#[test]
fn ground_built_on_and_dug_is_never_under_the_sim_by_a_lamp_in_the_hand() {
    let mut lit = 0;
    for Works { name, depth, built, eye } in built_and_dug() {
        let land = Land::grass(&depth, &built);
        let (lamp, levels) = lamp(&land, eye);
        let scene = land.mesh(&[ChunkPos::new(0, 0, 0)], 0);
        for (point, said) in ground_points(&scene.per_chunk[0].1) {
            let (sim, drawn) = (seen(&levels, voxel_of(point.at)), lamp.drawn(said, point));
            assert!(drawn + HAIR >= sim, "{name} at {:?}: {drawn} for {sim}", point.at);
            lit += usize::from(sim > 0.0);
        }
    }
    assert!(lit > 5000, "only {lit} points are lit");
}
