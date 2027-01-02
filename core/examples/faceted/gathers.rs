//! Gathers in a scene, and what is asked of the cells they hold beside sweeps. After the scene come `ASKS` gathers, each
//! a byte for whether no more than what was asked may be read, and four boxes (4 × 6 × i32): what is gathered, a body
//! whose floor is asked, a space that may have marks, and one whose low corner is the place, in voxels, of the voxel
//! that is asked.

use super::cells::{Cells, Gathered};
use super::chunk::Mark;
use super::scene::{ORIGIN, Scene, any_box, write_box};
use super::sweep::Limit;
use super::{Aabb, METRE, VOXEL};
use crate::drawn::{Case, Rng, fold};

const ASKS: usize = 64;

pub struct Gathers {
    scene: Scene,
    asks: Vec<Ask>,
}

struct Ask {
    confined: bool,
    bounds: Aabb,
    body: Aabb,
    space: Aabb,
    voxel: Aabb,
}

/// What a walking tick reads about `body`: a stride to each side, a step up and a fall.
pub fn about(r: &mut Rng, body: &Aabb) -> Aabb {
    let stride = METRE / 2;
    let (up, down) = (r.within(0, METRE), r.within(METRE / 16, 2 * METRE));
    let ([x, y, z], [far_x, far_y, far_z]) = (body.low, body.high);
    Aabb { low: [x - stride, y - down, z - stride], high: [far_x + stride, far_y + up, far_z + stride] }
}

impl Case for Gathers {
    const SEED: u64 = 0x6761_7468_6572;
    const AT_ONCE: usize = 1;

    fn drawn(r: &mut Rng, kind: usize) -> Self {
        let scene = Scene::drawn(r, kind);
        let asks = (0..ASKS).map(|_| {
            let resting = scene.ground || r.to(2) == 0;
            let body = if resting { scene.resting(r) } else { any_box(r, 3 * METRE, 2 * METRE) };
            let bounds = if resting { about(r, &body) } else { any_box(r, 8 * METRE, 9 * METRE) };
            let low = body.low.map(|c| c.div_euclid(VOXEL) + r.within(-2, 2));
            let space = any_box(r, 3 * METRE, 2 * METRE);
            Ask { confined: r.to(2) == 0, bounds, body, space, voxel: Aabb { low, high: low } }
        });
        let asks = asks.collect();
        Self { scene, asks }
    }

    fn ground(&self) -> bool {
        self.scene.ground
    }

    fn write(&self, out: &mut Vec<u8>) {
        self.scene.write(out);
        for ask in &self.asks {
            out.push(ask.confined.into());
            for part in [&ask.bounds, &ask.body, &ask.space, &ask.voxel] {
                write_box(part, out);
            }
        }
    }

    fn answer(&self) -> u64 {
        let mut cells = Cells::new(Limit::LEVEL);
        fold(self.asks.iter().flat_map(|ask| {
            let gathered = self.gather(&mut cells, ask);
            if ask.confined && gathered != 0 {
                cells.confine(ask.bounds);
            }
            let mut asked = 0;
            let (low, high) = cells.levels(&ask.body, || asked += 1).unwrap_or((9, 9));
            let voxel = told(cells.natural(ask.voxel.low));
            let marked = cells.marked(&ask.space).into();
            [gathered, low.into(), high.into(), asked, voxel, marked, cells.outside().into(), cells.sweeps().into()]
        }))
    }

    /// The gathers alone, with a look at what they hold.
    fn timed(&self) -> u64 {
        let mut cells = Cells::new(Limit::LEVEL);
        self.asks.iter().fold(0, |sum, ask| {
            let gathered = self.gather(&mut cells, ask);
            sum.wrapping_add((gathered + told(cells.natural(ask.voxel.low))).cast_unsigned())
        })
    }
}

impl Gathers {
    fn gather(&self, cells: &mut Cells, ask: &Ask) -> i64 {
        match cells.gather(&self.scene, ORIGIN, &ask.bounds) {
            Ok(Gathered::Whole) => 2,
            Ok(Gathered::Partly) => 1,
            Err(_) => 0,
        }
    }
}

fn told(voxel: Option<(bool, Option<Mark>)>) -> i64 {
    let Some((filled, mark)) = voxel else { return 0 };
    let mark = match mark {
        None => 0,
        Some(Mark::Nothing) => 1,
        Some(Mark::Whole) => 2,
        Some(Mark::Shaped(shape)) => 2 + i64::from(shape.code()),
    };
    1 + i64::from(filled) + 2 * mark
}
