//! The stage: what is carved out of the field, and the list of digs and placed blocks that both sides read. A scene
//! acts as somebody with a spade and a stack of blocks would, on what they see. Places are in voxels.

use super::field::{Bore, Field, Flat};
use super::rules::{Act, Stuff};
use super::{Place, add};

const UP: Place = [0, 1, 0];

/// The stand's voxel row, whose middle its two flat tops end just above and just below.
pub const STAND: i32 = -11;

/// The passages and the levelled places that belong to the field itself.
pub fn carved() -> (Vec<Bore>, Vec<Flat>) {
    let bores = vec![
        // The cave: its mouth in a steep hillside, a throat, and a chamber behind it.
        Bore { from: [66.0, -16.0, 386.0], to: [66.0, -13.5, 414.0], round: 5.5 },
        Bore { from: [66.0, -13.5, 414.0], to: [76.0, -14.0, 428.0], round: 7.5 },
        // The overhang: a hillside undercut along its foot.
        Bore { from: [147.0, -26.0, 436.0], to: [147.0, -26.0, 450.0], round: 4.5 },
    ];
    let stand = f64::from(STAND) + 0.5;
    let flats = vec![Flat { middle: [160.0, 350.0], half: [10.0, 6.0], height: [stand + 0.06, stand - 0.06] }];
    (bores, flats)
}

pub fn acts(field: &Field) -> Vec<Act> {
    let mut acts = Vec::new();
    pit(field, &mut acts);
    steps(field, &mut acts);
    tunnel(field, &mut acts);
    wall(field, &mut acts);
    floor(field, &mut acts);
    upright(field, &mut acts);
    corners(field, &mut acts);
    ditches(field, &mut acts);
    acts
}

/// Digs every voxel of the box that the field fills, from the top down. What slivers stay at its rim stay: aimed at,
/// one would take its owner beyond the box.
fn clear(field: &Field, low: Place, high: Place, acts: &mut Vec<Act>) {
    for y in (low[1]..=high[1]).rev() {
        for z in low[2]..=high[2] {
            acts.extend((low[0]..=high[0]).map(|x| [x, y, z]).filter(|&v| field.filled(v)).map(Act::Dig));
        }
    }
}

/// A pit of 3.5 by 3 metres, two metres deep.
fn pit(field: &Field, acts: &mut Vec<Act>) {
    clear(field, [95, -23, 371], [101, -12, 376], acts);
}

/// Steps three voxels wide up a hillside of some 40 degrees: each tread a voxel deep and a voxel high.
fn steps(field: &Field, acts: &mut Vec<Act>) {
    let ground = |z: i32| (76..=78).map(|x| field.surface(x, z)).min().expect("three columns");
    let mut tread = ground(388) - 1;
    for z in 388..=407 {
        tread = (ground(z) - 1).clamp(tread, tread + 1);
        clear(field, [76, tread + 1, z], [78, tread + 12, z], acts);
    }
}

/// A tunnel of three voxels by five into a hillside, 13 metres long, its floor level.
fn tunnel(field: &Field, acts: &mut Vec<Act>) {
    clear(field, [122, -25, 362], [124, -21, 389], acts);
}

/// A wall up a slope of some 30 degrees: a block set on the ground of each column, and three on it.
fn wall(field: &Field, acts: &mut Vec<Act>) {
    for x in 106..=117 {
        let aimed = [x, field.surface(x, 422), 422];
        let sliver = field.sliver(add(aimed, UP));
        // Who looks down on the ground of a column aims at its sliver where it has one.
        let seen = if sliver { add(aimed, UP) } else { aimed };
        acts.push(Act::Place(seen, Stuff::Wall(0)));
        let first = if sliver { seen } else { add(seen, field.faces(seen)) };
        acts.extend((0..3).map(|k| Act::Against(add(first, [0, k, 0]), UP, Stuff::Wall(0))));
    }
}

/// A floor from the ridge out over the drop beside it, each slab set against the last, and a low wall at its end.
fn floor(field: &Field, acts: &mut Vec<Act>) {
    let (x0, low, high) = (133, 401, 408);
    let first = (low..=high).max_by_key(|&z| field.surface(x0, z)).expect("eight columns");
    let y = field.surface(x0, first) + 1;
    acts.push(Act::Against([x0, y - 1, first], UP, Stuff::Slab));
    acts.extend((first..high).map(|z| Act::Against([x0, y, z], [0, 0, 1], Stuff::Slab)));
    acts.extend((low + 1..=first).rev().map(|z| Act::Against([x0, y, z], [0, 0, -1], Stuff::Slab)));
    for z in low..=high {
        acts.extend((x0..x0 + 10).map(|x| Act::Against([x, y, z], [1, 0, 0], Stuff::Slab)));
        acts.extend((0..2).map(|k| Act::Against([x0 + 10, y + k, z], UP, Stuff::Wall(1))));
    }
}

/// Blocks against a hillside too steep to stand on: each on the side of the ground that its plane faces most.
fn upright(field: &Field, acts: &mut Vec<Act>) {
    let steep = |y: i32, z: i32| (136..156).rev().map(|x| [x, y, z]).find(|&v| field.filled(v));
    for (y, z) in [(-18, 428), (-18, 429), (-20, 425)] {
        let Some(v) = steep(y, z) else { continue };
        acts.push(Act::Place(v, Stuff::Wall(0)));
    }
}

/// The rules' corners: a block on each of the stand's flat tops, a sliver whose neighbour is dug and not its owner,
/// and a piece of the ground's skin left hanging.
fn corners(field: &Field, acts: &mut Vec<Act>) {
    acts.push(Act::Place([155, STAND, 349], Stuff::Wall(0)));
    acts.push(Act::Place([164, STAND, 349], Stuff::Wall(0)));
    if let Some((_, beside)) = lone(field) {
        acts.push(Act::Dig(beside));
    }
    let (skin, under) = hanging(field);
    acts.extend(under.into_iter().filter(|&v| field.filled(v) && !skin.contains(&v)).map(Act::Dig));
}

/// The plainest sliver near the stand that the ground below it owns, beside a voxel of the ground at its own height,
/// and that one.
pub fn lone(field: &Field) -> Option<(Place, Place)> {
    let mut best: Option<(f64, Place, Place)> = None;
    for (x, z) in (166..178).flat_map(|x| (358..372).map(move |z| (x, z))) {
        let v = [x, field.surface(x, z) + 1, z];
        if !field.sliver(v) || field.owner(v) != add(v, [0, -1, 0]) {
            continue;
        }
        // The sun stands toward -x, so there the dug side is seen in its light.
        for side in [[-1, 0, 0]] {
            let n = add(v, side);
            if !field.filled(n) || field.filled(add(n, UP)) {
                continue;
            }
            // How high the sliver stands against what is dug, at the lower end of their common face.
            let edge = [0.02, 0.98].map(|t| {
                let at = |up: f64| {
                    [0, 1, 2].map(|i| match side[i] {
                        1 => f64::from(v[i]) + 0.98,
                        -1 => f64::from(v[i]) + 0.02,
                        _ if i == 1 => f64::from(v[i]) + up,
                        _ => f64::from(v[i]) + t,
                    })
                };
                (0..16).map(|k| f64::from(k) / 16.0).take_while(|&up| field.at(at(up)) > 0.0).last().unwrap_or(0.0)
            });
            let much = edge[0].min(edge[1]);
            if best.is_none_or(|(b, ..)| much > b) {
                best = Some((much, v, n));
            }
        }
    }
    best.map(|(_, v, n)| (v, n))
}

/// The skin of a slope, one voxel thick and three by three wide, and all that is dug from under it and round it, out
/// to the open on the slope's lower side.
pub fn hanging(field: &Field) -> (Vec<Place>, Vec<Place>) {
    let (x0, z0) = (203, 342);
    let skin: Vec<Place> = (x0..x0 + 3)
        .flat_map(|x| (z0..z0 + 3).map(move |z| (x, z)))
        .map(|(x, z)| [x, field.surface(x, z), z])
        .collect();
    let least = skin.iter().map(|v| v[1]).min().expect("nine voxels") - 3;
    let mut under = Vec::new();
    for y in (least..least + 12).rev() {
        under.extend((x0 - 6..x0 + 4).flat_map(|x| (z0 - 1..z0 + 4).map(move |z| [x, y, z])));
    }
    (skin, under)
}

/// Two ditches across the walk: the first on the crest, its far side at most a block high, the second in the hollow
/// behind it, with a far side of two and more.
fn ditches(field: &Field, acts: &mut Vec<Act>) {
    for (x, floor) in [(121, (top(field, 124.0, 416.5) - 1.0).ceil()), (163, (top(field, 166.0, 416.5) - 2.0).floor())]
    {
        clear(field, [x, floor as i32, 413], [x + 2, floor as i32 + 12, 419], acts);
    }
}

/// The height of the untouched ground at a place.
fn top(field: &Field, x: f64, z: f64) -> f64 {
    let low = f64::from(field.surface(x as i32, z as i32)) - 2.0;
    (0..).map(|k| low + f64::from(k) / 64.0).find(|&y| field.at([x, y, z]) <= 0.0).expect("open air")
}
