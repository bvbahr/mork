//! Gathers in a scene, and what is asked of the cells they hold beside sweeps. After the scene come `ASKS` gathers, each
//! a byte for whether no more than what was asked may be read, and four boxes (4 × 6 × i32): what is gathered, a body
//! whose floor is asked, a space that may have marks, and one whose low corner is the place, in voxels, of the voxel
//! that is asked. Where plants are strewn over the scene, the answer also has all of them that were gathered.

use super::cells::{Cells, Gathered};
use super::chunk::Mark;
use super::scene::{ORIGIN, Scene, any_box, write_box};
use super::sweep::Limit;
use super::{Aabb, METRE, VOXEL};
use crate::drawn::{Case, Rng, fold};

const ASKS: usize = 64;

pub struct Gathers<const PLANTED: bool> {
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

impl<const PLANTED: bool> Case for Gathers<PLANTED> {
    const SEED: u64 = 0x6761_7468_6572;
    const AT_ONCE: usize = 1;

    fn drawn(r: &mut Rng, kind: usize) -> Self {
        let scene = if PLANTED { Scene::planted(r, kind) } else { Scene::drawn(r, kind) };
        let asks = (0..ASKS).map(|_| {
            let resting = scene.ground || r.to(2) == 0;
            let body = if resting { scene.resting(r) } else { any_box(r, 3 * METRE, 2 * METRE) };
            let body = if PLANTED && r.to(2) == 0 { scene.beside(r, &body) } else { body };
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

    const ASKS: usize = ASKS;

    fn kinds(&self) -> Vec<(&'static str, usize)> {
        let answers = self.answers();
        let of = |name, is: fn(&[i64]) -> bool| (name, answers.iter().filter(|answer| is(answer)).count());
        let mut kinds = vec![
            of("gathered whole", |a| a[0] == 2),
            of("gathered in part", |a| a[0] == 1),
            of("too much to gather", |a| a[0] == 0),
            of("a floor of no known level", |a| a[1] == UNKNOWN),
            of("a floor of one level", |a| a[1] != UNKNOWN && a[1] == a[2]),
            of("a floor of two levels", |a| a[1] != a[2]),
            of("a voxel out of reach", |a| a[4] == 0),
            of("an open voxel", |a| a[4] == 1),
            of("a voxel of ground", |a| a[4] == 2),
            of("a voxel dug", |a| matches!(a[4], 3 | 4)),
            of("a voxel built", |a| matches!(a[4], 5 | 6)),
            of("a shape", |a| a[4] > 6),
            of("a space with a mark", |a| a[5] == 1),
            of("a space without", |a| a[5] == 0),
        ];
        if PLANTED {
            kinds.extend([
                of("no plant", |a| a[8] == 0),
                of("a plant", |a| a[8] == 1),
                of("several plants", |a| a[8] > 1),
                of("one column without its plants", |a| a[9] == 1),
                of("several without theirs", |a| a[9] > 1),
                of("a body that reaches one of them", |a| a[11] == 1),
            ]);
        }
        kinds
    }

    fn answer(&self) -> u64 {
        fold(self.answers().into_iter().flatten())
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

/// What stands for the levels of a floor that has none that is known.
const UNKNOWN: i64 = 9;

impl<const PLANTED: bool> Gathers<PLANTED> {
    fn answers(&self) -> Vec<Vec<i64>> {
        let mut cells = Cells::new(Limit::LEVEL);
        let answers = self.asks.iter().map(|ask| {
            let gathered = self.gather(&mut cells, ask);
            if ask.confined && gathered != 0 {
                cells.confine(ask.bounds);
            }
            let mut asked = 0;
            let levels = cells.levels(&ask.body, || asked += 1);
            let (low, high) = levels.map_or((UNKNOWN, UNKNOWN), |(low, high)| (low.into(), high.into()));
            let voxel = told(cells.natural(ask.voxel.low));
            let marked = cells.marked(&ask.space).into();
            let mut out =
                vec![gathered, low, high, asked, voxel, marked, cells.outside().into(), cells.sweeps().into()];
            if PLANTED {
                self.add_plants(&cells, &ask.body, &mut out);
            }
            out
        });
        answers.collect()
    }

    /// Every plant that `cells` hold, and every column without.
    fn add_plants(&self, cells: &Cells, body: &Aabb, out: &mut Vec<i64>) {
        let (plants, unread) = (&cells.plants[..cells.plant_len], &cells.unread_plant_cols[..cells.unread_plant_len]);
        out.extend([plants.len() as i64, unread.len() as i64]);
        out.extend([cells.plants_overflow, cells.reaches_unread_plants(body)].map(i64::from));
        for plant in plants {
            let word = self.scene.plants.word(Some(plant.id));
            out.extend([word, plant.cx, plant.cz, plant.radius, plant.base_y, plant.top_y].map(i64::from));
            out.push(plant.flat_top.into());
        }
        for column in unread {
            out.extend([column.low[0], column.low[1], column.high[0], column.high[1]].map(i64::from));
        }
    }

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
