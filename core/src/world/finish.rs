//! The finish of blocks that state one (`block::MorkFinish`): each face's share of a panel's tone and dirt, and
//! how far each of its corners slides. All of it follows from place, so that no block has to know its panel's other
//! blocks, a broken block changes no face that does not touch it, and every face at a corner gives it one place:
//! the design is DESIGN-building-blocks.md of the look study (U-KZHVP37SBDUUYH37).

use super::block::{AIR, MAX_SLIDE_MM, MorkFinish};
use super::coords::EDGE;
use super::light::{CENTRE, LightVolume, volume_index};
use super::mesh::{AXES, Quad};

/// A corner's slide along the world's axes, in steps of a third of the farthest a corner slides.
type Slide = [i8; 3];

/// The corners of a chunk's voxels, along one axis.
const NODES: usize = EDGE + 1;

/// How many blocks lie between the places a row's border is set; it runs straight between them.
const ROW_SPAN: i32 = 4;

/// The range a hash is spread over, either way, before it is scaled to a kind's slide.
const UNIT: i32 = 1000;

/// What the finish keeps between chunks: which corners of the chunk an unevenly lit face holds still.
pub(crate) struct Finisher {
    lit: Box<[bool; NODES * NODES * NODES]>,
}

impl Finisher {
    pub(crate) fn new() -> Self {
        Self { lit: Box::new([false; NODES * NODES * NODES]) }
    }

    /// Gives the near mesh of `volume`'s centre chunk its tones, dirt and slides.
    pub(crate) fn near(&mut self, volume: &LightVolume, quads: &mut [Quad]) {
        self.lit.fill(false);
        for quad in quads.iter() {
            let light = quad.corner(0).light;
            if (1..4).any(|k| quad.corner(k).light != light) {
                for at in corners(*quad) {
                    self.lit[node(at)] = true;
                }
            }
        }
        for quad in quads {
            if !paint(volume, quad) || quad.slant() != 0 {
                continue;
            }
            let (_, ua, va) = AXES[quad.face() / 2];
            let slides = corners(*quad).map(|at| {
                let slide = if self.lit[node(at)] { [0; 3] } else { slide(volume, at) };
                [slide[ua], slide[va]]
            });
            quad.set_slides(slides);
        }
    }
}

/// Gives each face of a finished block its panel's tone and dirt, which a coarse mesh keeps too.
pub(crate) fn tones(volume: &LightVolume, quads: &mut [Quad]) {
    for quad in quads {
        paint(volume, quad);
    }
}

/// Gives the face its tone and dirt, and says whether its block states a finish.
fn paint(volume: &LightVolume, quad: &mut Quad) -> bool {
    let finish = volume.finish(quad.block());
    if !finish.is_stated() {
        return false;
    }
    // The block the face is of: a face that looks up an axis lies on its block's far plane.
    let axis = quad.face() / 2;
    let mut block = world(volume, quad.origin());
    if quad.face() % 2 == 1 && !quad.is_slope() {
        block[axis] -= 1;
    }
    let panel = panel(&finish, i32::from(quad.block()), quad.face(), quad.slant(), block);
    let tone = 1 + hash(&[panel, 1]) % 7;
    let soiled = hash(&[panel, 2]) % 100 < u32::from(finish.dirt_percent);
    let dirt = if soiled { 1 + hash(&[panel, 3]) % 3 } else { 0 };
    quad.set_tone(tone as u8, dirt as u8);
    true
}

/// The panel of a block's face, as a number of its place: rows by world height, the same all round, and joints
/// along each row that follow from the row, the side, the plane and the kind.
fn panel(finish: &MorkFinish, kind: i32, face: usize, slant: u8, block: [i32; 3]) -> i32 {
    let [x, y, z] = block;
    let axis = face / 2;
    let (mut along, mut up) = match axis {
        0 => (z, y),
        1 if slant == 2 || slant == 4 => (z, x),
        1 => (x, z),
        _ => (x, y),
    };
    let (mut length, mut height) = (finish.panel, finish.rows);
    if finish.upright != 0 && axis != 1 {
        (along, up) = (up, along);
        (length, height) = (finish.panel, [1, 1]);
    }
    let row = run(up, height, &[kind, 4]);
    let plane = block[axis];
    let offset = hash(&[kind, face as i32, plane, row, 5]) % u32::from(length[0] + length[1]);
    let joint = run(along + offset as i32, length, &[kind, face as i32, plane, row, 6]);
    hash(&[kind, face as i32, plane, row, joint]) as i32
}

/// Which run of `lengths` cells, from a shortest to a longest, `at` lies in: the line is cut in pairs of runs that
/// hold the shortest and longest together, each pair split where `key` and the pair say.
fn run(at: i32, [short, long]: [u8; 2], key: &[i32]) -> i32 {
    let (short, long) = (i32::from(short), i32::from(long));
    let pair = at.div_euclid(short + long);
    let split = short + (hash(&[hash(key) as i32, pair]) % (long - short + 1) as u32) as i32;
    2 * pair + i32::from(at.rem_euclid(short + long) >= split)
}

/// The slide of the chunk's corner at local `at`: none where it touches ground, a cell the ground's surface
/// passes through, a block without a finish or the chunk's border, and along an axis only where the surface goes
/// on flat both ways.
fn slide(volume: &LightVolume, at: [usize; 3]) -> Slide {
    if at.iter().any(|&c| c == 0 || c == EDGE) {
        return [0; 3];
    }
    let mut full = [false; 8];
    let mut amplitude = u8::MAX;
    for (c, full) in full.iter_mut().enumerate() {
        let cell: [usize; 3] = std::array::from_fn(|i| CENTRE + at[i] + (c >> i & 1) - 1);
        let v = volume_index(cell[0], cell[1], cell[2]);
        if volume.slant(v).is_some() {
            return [0; 3];
        }
        let id = volume.id(v);
        if id == AIR {
            // Over ground, the ground's surface may pass through the cell.
            let below = volume_index(cell[0], cell[1] - 1, cell[2]);
            if volume.opaque(below) && !volume.finish(volume.id(below)).is_stated() {
                return [0; 3];
            }
            continue;
        }
        let finish = volume.finish(id);
        if !finish.is_stated() {
            return [0; 3];
        }
        *full = true;
        amplitude = amplitude.min(finish.slide_mm);
    }
    let [x, y, z] = world(volume, at);
    std::array::from_fn(|axis| {
        if (0..8).any(|c| full[c] != full[c ^ 1 << axis]) {
            return 0;
        }
        let spread = if axis == 1 { row_border(x, y, z) } else { spread(&[x, y, z, axis as i32]) };
        step(spread, amplitude)
    })
}

/// How far a row's border stands off its place at corner `x`, `y`, `z`: set every `ROW_SPAN` blocks along the
/// ground and straight between, so that a course's edge is a long slant.
fn row_border(x: i32, y: i32, z: i32) -> i32 {
    let (cx, fx) = (x.div_euclid(ROW_SPAN), x.rem_euclid(ROW_SPAN));
    let (cz, fz) = (z.div_euclid(ROW_SPAN), z.rem_euclid(ROW_SPAN));
    let set = |dx: i32, dz: i32| spread(&[cx + dx, y, cz + dz, 1]);
    let near = set(0, 0) * (ROW_SPAN - fx) + set(1, 0) * fx;
    let far = set(0, 1) * (ROW_SPAN - fx) + set(1, 1) * fx;
    (near * (ROW_SPAN - fz) + far * fz) / (ROW_SPAN * ROW_SPAN)
}

/// A number within `UNIT` either way.
fn spread(key: &[i32]) -> i32 {
    (hash(key) % (2 * UNIT as u32 + 1)) as i32 - UNIT
}

/// `spread` of a kind's slide of `amplitude_mm`, rounded to the face's steps, and never to one past the
/// amplitude: once, in the world's axes, so that every face at the corner reads the same.
fn step(spread: i32, amplitude_mm: u8) -> i8 {
    let micrometres = spread.abs() * i32::from(amplitude_mm);
    let step = i32::from(MAX_SLIDE_MM) * UNIT;
    let within = i32::from(amplitude_mm) * 3 / i32::from(MAX_SLIDE_MM);
    let steps = ((micrometres * 3 + step / 2) / step).min(within);
    (steps * spread.signum()) as i8
}

fn hash(key: &[i32]) -> u32 {
    let mixed = key.iter().fold(0x9e37_79b9_7f4a_7c15u64, |h, &k| {
        let h = (h ^ u64::from(k.cast_unsigned())).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h ^ h >> 29
    });
    let mixed = mixed.wrapping_mul(0x94d0_49bb_1331_11eb);
    (mixed >> 32) as u32
}

/// The chunk's local `at` in the world's voxels.
fn world(volume: &LightVolume, at: [usize; 3]) -> [i32; 3] {
    let centre = volume.centre();
    let base = [centre.x, centre.y, centre.z];
    std::array::from_fn(|i| base[i] * EDGE as i32 + at[i] as i32)
}

/// The quad's corners in the chunk, in its order.
pub(crate) fn corners(quad: Quad) -> [[usize; 3]; 4] {
    let (_, ua, va) = AXES[quad.face() / 2];
    let (w, h) = quad.size();
    [(0, 0), (w, 0), (w, h), (0, h)].map(|(u, v)| {
        let mut at = quad.origin();
        at[ua] += u;
        at[va] += v;
        at
    })
}

fn node([x, y, z]: [usize; 3]) -> usize {
    x + NODES * (z + NODES * y)
}

#[cfg(test)]
mod tests;
