//! The shader's walk (client/src/beams.h) in Rust, tied to its source line by line, and tried against the sim's.

use std::sync::LazyLock;

use super::*;

const BEAMS_H: &str = include_str!("../../../../../client/src/beams.h");

/// The numbers `shader_clear` takes from `BEAMS_GLSL_DECLS`, by the shader's names.
const BEAM_EACH: u32 = 0x01_0101;
const BEAM_WORTH: f32 = 4.0;
const BEAM_PAST: f32 = 6e-5;
const BEAM_SURE: f32 = 0.4997;
const BEAM_BEFORE_END: f32 = 0.99998;
const BEAM_MOVES: i32 = 127;
const BEAM_BLOCKS: u32 = BEAM_BLOCKS_A_SIDE as u32;
const BEAM_TILES: u32 = BEAM_AHEAD_TILES as u32;

fn fract(x: f32) -> f32 {
    x - x.floor()
}

/// `beam_pack`.
fn shader_pack(at: [f32; 3]) -> u32 {
    at[0] as u32 | (at[2] as u32) << 8 | (at[1] as u32) << 16
}

/// The box's voxel that a packed place names.
pub(super) fn packed([x, y, z]: [usize; 3]) -> u32 {
    x as u32 | (z as u32) << 8 | (y as u32) << 16
}

/// How far the box is open toward `delta`, as `beam_start` reads it.
pub(super) fn shader_ahead(beams: &[u32], base: u32, delta: [f32; 3]) -> f32 {
    let size = delta.map(f32::abs);
    let (face, on) = if size[0] >= size[1] && size[0] >= size[2] {
        (u32::from(delta[0] <= 0.0), [delta[1], delta[2], size[0]])
    } else if size[1] >= size[2] {
        (2 + u32::from(delta[1] <= 0.0), [delta[2], delta[0], size[1]])
    } else {
        (4 + u32::from(delta[2] <= 0.0), [delta[0], delta[1], size[2]])
    };
    assert!(on[2] > 0.0, "no way to divide by, which GLSL gives no value for");
    let tile = [0, 1].map(|k| ((on[k] / on[2] + 1.0) * 0.5 * BEAM_TILES as f32).min((BEAM_TILES - 1) as f32));
    let n = tile[0] as u32 + BEAM_TILES * (tile[1] as u32 + BEAM_TILES * face);
    let four = beams[(base + BEAM_AHEAD_AT as u32 + (n >> 2)) as usize];
    (four >> ((n & 3) << 3) & 255) as f32 / BEAM_AHEAD_A_VOXEL as f32
}

/// `beam_block`.
pub(super) fn shader_block(at: u32) -> u32 {
    (at >> 2 & 31) + BEAM_BLOCKS * ((at >> 10 & 31) + BEAM_BLOCKS * (at >> 18 & 31))
}

/// `beam_start`.
fn shader_start(beams: &[u32], base: u32, local: [f32; 3], delta: [f32; 3], at: &mut u32) -> bool {
    if delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2] == 0.0 {
        return false;
    }
    let ahead = shader_ahead(beams, base, delta);
    if ahead < BEAM_WORTH {
        return false;
    }
    let when = ahead * (1.0 / (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt());
    if when >= 1.0 {
        return true;
    }
    let there: [f32; 3] = std::array::from_fn(|k| local[k] + delta[k] * when);
    let off = there.map(|c| (fract(c) - 0.5).abs());
    if off[0].max(off[1]).max(off[2]) < BEAM_SURE {
        *at = shader_pack(there);
    }
    false
}

/// `BeamCell` and `beam_cell`.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ShaderCell {
    pub(super) inner: u32,
    pub(super) bit: u32,
    pub(super) shut: bool,
}

#[allow(clippy::verbose_bit_mask)] // as the shader has it
pub(super) fn shader_cell(beams: &[u32], base: u32, at: u32) -> ShaderCell {
    let block = shader_block(at);
    let (low, high) = (beams[(base + 2 * block) as usize], beams[(base + 2 * block + 1) as usize]);
    let two = at & 0x03_0303;
    let bit = ((two | two << 2) & 0x09_0909).wrapping_mul(0x1_0204) >> 16 & 63;
    let word = if bit < 32 { low } else { high };
    let mut inner = u32::from(word >> (bit & 0x18) & 0xff == 0);
    inner = if low | high == 0 { 3 } else { inner };
    ShaderCell { inner, bit, shut: word >> (bit & 31) & 1 != 0 }
}

/// `beam_slant`: the quarter turns of the slant at a shut voxel, 4 where the box keeps none there.
pub(super) fn shader_slant(beams: &[u32], base: u32, block: u32, bit: u32) -> u32 {
    let read = |at: u32| beams[at as usize];
    let own = (read(base + BEAM_SHAPES_AT as u32 + (block >> 1)) >> ((block & 1) << 4)) & 0xffff;
    if own == 0 {
        return 4;
    }
    let at = base + BEAM_SLANTS_AT as u32 + (own - 1) * BLOCK_SHAPE_WORDS as u32 + (bit >> 5);
    let within = bit & 31;
    if (read(at) >> within) & 1 == 0 {
        return 4;
    }
    ((read(at + 2) >> within) & 1) | (((read(at + 4) >> within) & 1) << 1)
}

/// `beam_exit_time`.
fn shader_exit_time(a: i32, orig: i32, e: f32, inv: f32, to: i32) -> f32 {
    let face = (a + orig + if inv > 0.0 { to } else { 1 - to }) as f32;
    (face - e) * inv
}

/// `beam_over`.
fn shader_over(voxel: [i32; 3], turns: u32, at: [f32; 3]) -> bool {
    let up = at[1] - voxel[1] as f32;
    let far = if turns & 1 != 0 { at[0] - voxel[0] as f32 } else { at[2] - voxel[2] as f32 };
    let back = 1.0 - far;
    (if turns < 2 { far } else { back }) <= up
}

/// `beam_passes`, statement for statement.
#[allow(clippy::cast_possible_truncation)]
fn shader_passes(
    eye: [f32; 3],
    point: [f32; 3],
    per_unit: [f32; 3],
    voxel: [i32; 3],
    left: [i32; 3],
    turns: u32,
) -> bool {
    if turns > 3 {
        return false;
    }
    let first = eye.map(|at| at.floor() as i32);
    let delta: [f32; 3] = std::array::from_fn(|k| point[k] - eye[k]);
    let along = if turns & 1 != 0 { 0 } else { 2 };
    let climbs = (if turns & 1 != 0 { per_unit[0] > 0.0 } else { per_unit[2] > 0.0 }) == (turns < 2);
    let (mut came, mut goes) = (-1, -1);
    let (mut since, mut when) = (0.0, 0.0);
    if voxel[0] != first[0] {
        (came, since) = (0, shader_exit_time(voxel[0], 0, eye[0], per_unit[0], 0));
    }
    if voxel[1] != first[1] {
        let ty = shader_exit_time(voxel[1], 0, eye[1], per_unit[1], 0);
        if came < 0 || ty > since {
            (came, since) = (1, ty);
        }
    }
    if voxel[2] != first[2] {
        let tz = shader_exit_time(voxel[2], 0, eye[2], per_unit[2], 0);
        if came < 0 || tz > since {
            (came, since) = (2, tz);
        }
    }
    if if came == 1 { per_unit[1] > 0.0 } else { came == along && !climbs } {
        return false;
    }
    let enters = std::array::from_fn(|k| eye[k] + delta[k] * since);
    if if came < 0 { !shader_over(voxel, turns, eye) } else { came == 2 - along && !shader_over(voxel, turns, enters) }
    {
        return false;
    }
    if left[0] > 0 {
        (goes, when) = (0, shader_exit_time(voxel[0], 0, eye[0], per_unit[0], 1));
    }
    if left[1] > 0 {
        let ty = shader_exit_time(voxel[1], 0, eye[1], per_unit[1], 1);
        if goes < 0 || ty <= when {
            (goes, when) = (1, ty);
        }
    }
    if left[2] > 0 {
        let tz = shader_exit_time(voxel[2], 0, eye[2], per_unit[2], 1);
        if goes < 0 || tz <= when {
            (goes, when) = (2, tz);
        }
    }
    if if goes == 1 { per_unit[1] < 0.0 } else { goes == along && climbs } {
        return false;
    }
    let leaves = std::array::from_fn(|k| eye[k] + delta[k] * when);
    if goes < 0 { shader_over(voxel, turns, point) } else { goes != 2 - along || shader_over(voxel, turns, leaves) }
}

/// `beam_advance`.
#[allow(clippy::float_cmp)] // a tie of two times is exact equality, as in the shader
fn shader_advance(a: &mut i32, l: &mut i32, orig: i32, e: f32, inv: f32, when: f32, tie_wins: bool) {
    let (sgn, off) = if inv > 0.0 { (1, 1) } else { (-1, 0) };
    while *l > 0 {
        let t = ((*a + orig + off) as f32 - e) * inv;
        if !(t < when || (tie_wins && t == when)) {
            break;
        }
        *a += sgn;
        *l -= 1;
    }
}

/// `beam_left`.
fn shader_left(point: [f32; 3], delta: [f32; 3], voxel: [i32; 3]) -> [i32; 3] {
    std::array::from_fn(|k| {
        if delta[k] > 0.0 {
            (point[k].ceil() as i32 - 1 - voxel[k]).max(0)
        } else if delta[k] < 0.0 {
            (voxel[k] - point[k].floor() as i32).max(0)
        } else {
            0
        }
    })
}

/// `beam_move`, `None` for the shader's `BEAM_OVER`.
fn shader_move(
    orig: [i32; 3],
    eye: [f32; 3],
    per_unit: [f32; 3],
    voxel: [i32; 3],
    mut left: [i32; 3],
    m: i32,
) -> Option<u32> {
    let mut at: [i32; 3] = std::array::from_fn(|k| voxel[k] - orig[k]);
    let mut exit: Option<(usize, i32, f32)> = None;
    for k in 0..3 {
        let to = if per_unit[k] > 0.0 { m + 1 - (at[k] & m) } else { (at[k] & m) + 1 };
        if to <= left[k] {
            let time = shader_exit_time(at[k], orig[k], eye[k], per_unit[k], to);
            if exit.is_none_or(|(_, _, when)| time <= when) {
                exit = Some((k, to, time));
            }
        }
    }
    let (exit_axis, to_exit, when) = exit?;
    if m > 0 {
        for k in (0..3).filter(|&k| k != exit_axis) {
            shader_advance(&mut at[k], &mut left[k], orig[k], eye[k], per_unit[k], when, k > exit_axis);
        }
    }
    at[exit_axis] += if per_unit[exit_axis] > 0.0 { to_exit } else { -to_exit };
    Some(at[0] as u32 | (at[2] as u32) << 8 | (at[1] as u32) << 16)
}

/// `beam_per_unit` on one axis, on a card whose division is `off` places off.
pub(super) fn shader_per_unit(delta: f32, off: i32) -> f32 {
    let per = 1.0 / delta;
    let per = if per.is_finite() { f32::from_bits(per.to_bits().wrapping_add_signed(off)) } else { per };
    let [of, by] = [delta, per].map(|at| at.to_bits() as i32 & 0x7f_ffff | 0x80_0000);
    let over = of.wrapping_mul(by).wrapping_mul(2);
    f32::from_bits(per.to_bits().wrapping_add_signed(i32::from(over < -of) - i32::from(over > of)))
}

/// The shader's walk (`beam_clear`, client/src/beams.h) as the GPU runs it, step for step, in `f32` with no multiply
/// and add fused: a place packed a byte an axis, the box read from slot `slot` of `beams`, whose boxes lie one after
/// another, its lowest voxel `orig` voxels from the frame's. It is the nearest to running the GLSL that the suite has,
/// which has no GL context: `the_shaders_walk_is_the_copy_here` ties it to the source.
pub(super) fn shader_clear(beams: &[u32], slot: u32, orig: [i32; 3], eye: [f32; 3], point: [f32; 3]) -> bool {
    shader_walk(beams, slot, orig, eye, point, [0; 3]).0
}

/// `shader_clear` on a card whose 1 over each axis is `off` places off, and the moves it took.
pub(super) fn shader_walk(
    beams: &[u32],
    slot: u32,
    orig: [i32; 3],
    eye: [f32; 3],
    point: [f32; 3],
    off: [i32; 3],
) -> (bool, i32) {
    let corner = orig.map(|c| c as f32);
    if (0..3).any(|k| eye[k].floor() as i32 - orig[k] != BEAM_REACH as i32) {
        return (false, 0);
    }
    let side = BEAM_BOX_SIDE as f32;
    if (0..3).any(|k| point[k] - corner[k] < 0.0 || point[k] - (corner[k] + side) > 0.0) {
        return (false, 0);
    }
    let delta: [f32; 3] = std::array::from_fn(|k| point[k] - eye[k]);
    let per_unit = std::array::from_fn(|k| shader_per_unit(delta[k], off[k]));
    let up_by = per_unit.map(|per| per > 0.0);
    let up = [(0, 0xff), (2, 0xff00), (1, 0xff_0000)].map(|(k, byte): (usize, u32)| if up_by[k] { byte } else { 0 });
    let up = up[0] | up[1] | up[2];
    let local: [f32; 3] = std::array::from_fn(|k| {
        let local = eye[k] - corner[k];
        if up_by[k] { local + BEAM_PAST } else { local - BEAM_PAST }
    });
    let base = slot * BEAM_BOX_WORDS as u32;
    let mut at = BEAM_REACH as u32 * BEAM_EACH;
    if shader_start(beams, base, local, delta, &mut at) {
        return (true, 0);
    }
    let out_by: [f32; 3] = std::array::from_fn(|k| if up_by[k] { corner[k] + 1.0 } else { corner[k] });
    let mut moves = 0;
    while moves < BEAM_MOVES {
        let mut cell = ShaderCell::default();
        let mut plane = [0.0_f32; 3];
        while moves < BEAM_MOVES {
            moves += 1;
            cell = shader_cell(beams, base, at);
            if cell.shut {
                break;
            }
            let inner = cell.inner * BEAM_EACH;
            let last = up & inner | at & !inner;
            plane = [(last & 255), (last >> 16 & 255), (last >> 8 & 255)].map(|c| c as f32);
            plane = std::array::from_fn(|k| plane[k] + out_by[k]);
            let times: [f32; 3] = std::array::from_fn(|k| (plane[k] - eye[k]) * per_unit[k]);
            let when = times[0].min(times[1]).min(times[2]);
            let there: [f32; 3] = std::array::from_fn(|k| local[k] + delta[k] * when);
            let off = there.map(|c| (fract(c) - 0.5).abs());
            // Not `>=`: no number is not before the end.
            #[allow(clippy::neg_cmp_op_on_partial_ord)]
            if !(when < BEAM_BEFORE_END) {
                break;
            }
            if off[0].max(off[1]).min(off[2]).max(off[0].min(off[1])) > BEAM_SURE {
                break;
            }
            at = shader_pack(there);
        }
        let short = |k: usize| if up_by[k] { plane[k] < point[k] } else { plane[k] > point[k] };
        if !cell.shut && !(0..3).any(short) {
            return (true, moves);
        }
        let voxel = [at & 255, at >> 16 & 255, at >> 8 & 255].map(|c| c as i32);
        let voxel: [i32; 3] = std::array::from_fn(|k| voxel[k] + orig[k]);
        let left = shader_left(point, delta, voxel);
        if cell.shut {
            let turns = shader_slant(beams, base, shader_block(at), cell.bit);
            if !shader_passes(eye, point, per_unit, voxel, left, turns) {
                return (false, moves);
            }
        }
        let m = if cell.shut { 0 } else { cell.inner as i32 };
        let Some(next) = shader_move(orig, eye, per_unit, voxel, left, m) else { return (true, moves) };
        at = next;
    }
    (true, moves)
}

/// The string literals of the parts of beams.h from the macro `from` up to the text `to`, a line each.
fn literals(from: &str, to: &str) -> Vec<&'static str> {
    let start = BEAMS_H.find(&format!("#define {from} ")).expect("the part's macro");
    let end = start + BEAMS_H[start..].find(to).expect("what follows the part");
    BEAMS_H[start..end]
        .lines()
        .filter(|line| line.trim_start().starts_with('"'))
        .map(|line| line.trim_end_matches(|c: char| c == '\\' || c.is_whitespace()).trim_start())
        .collect()
}

/// The text of the shader that this file is a transcription of, as beams.h has it: a change to a statement or its order
/// fails `the_shaders_walk_is_the_copy_here` until `beams.glsl.txt` and the functions here follow.
static SHADER_COPY: LazyLock<Vec<&str>> = LazyLock::new(|| include_str!("beams.glsl.txt").lines().collect());

#[test]
fn the_shaders_walk_is_the_copy_here() {
    let held = literals("BEAMS_GLSL_DECLS", "typedef struct BeamLights");
    for (n, (said, copy)) in held.iter().zip(SHADER_COPY.iter()).enumerate() {
        assert_eq!(said, copy, "line {n} of the shader's walk in client/src/beams.h: change its transcription here");
    }
    assert_eq!(held.len(), SHADER_COPY.len(), "the shader's walk has another length in client/src/beams.h");
    let number = |name: &str| {
        let line = held.iter().find(|line| line.contains(&format!(" {name} = "))).expect("a constant of the shader's");
        line.split([' ', ';']).nth(4).expect("its value").trim_end_matches('u')
    };
    // The steps to go on an axis are at most those from the centre voxel to the box's higher side.
    assert_eq!(BEAM_MOVES as usize, 3 * (BEAM_BOX_SIDE - 1 - BEAM_REACH) + 1);
    assert_eq!(u32::from_str_radix(&number("BEAM_EACH")[2..], 16), Ok(BEAM_EACH));
    for (name, value) in [
        ("BEAM_WORTH", BEAM_WORTH),
        ("BEAM_PAST", BEAM_PAST),
        ("BEAM_SURE", BEAM_SURE),
        ("BEAM_BEFORE_END", BEAM_BEFORE_END),
        ("BEAM_MOVES", BEAM_MOVES as f32),
    ] {
        assert_eq!(number(name).parse(), Ok(value), "{name}");
    }
    assert!(
        BEAMS_H.contains(r#"#define BEAM_EDGE_COSINE "(" BEAMS_VALUE(MORK_BEAM_EDGE_PER_MILLE) ".0 / 1000.0)""#),
        "the shader's edge comes from MORK_BEAM_EDGE_PER_MILLE"
    );
}

#[test]
fn the_shaders_walk_gives_what_the_sims_walk_gives_through_the_same_box() {
    let mut seed = 5u32;
    let mut next = || {
        seed = mix(i32::try_from(seed % 1_000_000).expect("small"), 3, 13);
        f32::from(u16::try_from(seed % 65_536).expect("16 bits")) / 65_536.0
    };
    let (mut clear, mut blocked) = (0, 0);
    for (frame, centre) in [
        (ChunkPos::new(0, 0, 0), [5, 9, 2]),
        (ChunkPos::new(-3, 2, 7), [15, 0, 8]),
        (ChunkPos::new(1, -1, -1), [0, 15, 15]),
    ] {
        let world = VoxelPos::new(frame.x * 16 + centre[0], frame.y * 16 + centre[1], frame.z * 16 + centre[2]);
        let words = built(world);
        let held = OpacityBox { words: &words, centre: world };
        // The box in the second of three slots, the others solid, so that a walk read from the wrong
        // slot is blocked.
        let mut slots = vec![u32::MAX; 3 * BEAM_BOX_WORDS];
        slots[BEAM_BOX_WORDS..2 * BEAM_BOX_WORDS].copy_from_slice(&words);
        let origin = beam_box_origin(world);
        let orig = [origin.x - (frame.x << SHIFT), origin.y - (frame.y << SHIFT), origin.z - (frame.z << SHIFT)];
        let reach = BEAM_REACH as f32 - 1.0;
        let mut agree = |eye: [f32; 3], point: [f32; 3]| {
            let sim = held.walk(frame, Walk::new(eye, point));
            assert_eq!(shader_clear(&slots, 1, orig, eye, point), sim, "eye {eye:?} point {point:?}");
            if sim { clear += 1 } else { blocked += 1 }
        };
        for _ in 0..40 {
            let eye: [f32; 3] = std::array::from_fn(|axis| centre[axis] as f32 + next());
            // Voxel centres, and points on a voxel's faces and corners, every way from the eye.
            for _ in 0..400 {
                let snap = (next() * 3.0) as u8;
                let point: [f32; 3] = std::array::from_fn(|axis| {
                    let at = eye[axis] + (next() * 2.0 - 1.0) * reach;
                    match snap {
                        0 => at.floor() + 0.5,
                        1 if axis == 0 => at.round(),
                        _ => at,
                    }
                });
                agree(eye, point);
            }
            // Along the axes and the diagonals from a voxel's middle, where steps tie.
            let middle = centre.map(|at| at as f32 + 0.5);
            for d in [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [-1.0, 1.0, -1.0]] {
                for length in [3.0, 11.0, 27.0] {
                    agree(middle, std::array::from_fn(|axis| middle[axis] + d[axis] * length));
                }
            }
        }
    }
    assert!(
        clear > 1000 && blocked > 1000,
        "both clear and blocked walks were tried: {clear} clear, {blocked} blocked"
    );
}

/// The shader's `beam_at` and `beam_light` (client/src/beams.h), on `shader_clear`: the level the shader
/// draws a face at `p` of normal `normal` from the beam in slot 0 of `slots`, unrounded, where
/// nothing else lights it, a coarse face from the brighter of its two sides. The beam's frame is the points' own.
pub(crate) fn shader_beam_light(
    slots: &[u32],
    orig: [i32; 3],
    beam: &Beam,
    coarse: bool,
    p: [f32; 3],
    normal: [f32; 3],
) -> f32 {
    let at = |point: [f32; 3]| {
        let level = shader_strength(beam, point);
        if level > 0.0 && shader_clear(slots, 0, orig, beam.eye, point) { level } else { 0.0 }
    };
    let nudged: [f32; 3] = std::array::from_fn(|k| p[k] + normal[k] * (1.0 / 256.0));
    let behind: [f32; 3] = std::array::from_fn(|k| p[k] - normal[k] * (1.0 / 256.0));
    let level = at(nudged);
    if coarse { level.max(at(behind)) } else { level }
}

fn shader_strength(beam: &Beam, point: [f32; 3]) -> f32 {
    let to: [f32; 3] = std::array::from_fn(|k| point[k] - beam.eye[k]);
    let apart = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
    let along = to[0] * beam.look[0] + to[1] * beam.look[1] + to[2] * beam.look[2];
    let short_of = apart * beam.cos_half_angle - along;
    if apart >= beam.range || short_of > apart * BEAM_EDGE_COSINE {
        return 0.0;
    }
    let fade = if short_of <= 0.0 { 1.0 } else { 1.0 - short_of / (apart * BEAM_EDGE_COSINE) };
    f32::from(beam.level) * (1.0 - apart / beam.range) * fade
}
