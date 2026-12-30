//! The ground just past a square's border, against the list of the square that it lies in.

use super::super::costliest::CASES;
use super::roads::{built, roads, steepest};
use super::*;

/// What the nodes past the four sides of a square showed.
#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    nodes: usize,
    bored: usize,
    /// The roads that the square's own list has not, and the nodes that would be wrong without them.
    roads: usize,
    shaped: usize,
    /// The nodes that a road goes over, and those that would show none, or another, without them.
    trodden: usize,
    trodden_past: usize,
}

/// Holds the ground one node past each side of `square`, from end to end, and the roads over it, each as wide as a road
/// shapes the ground, to the list of the square over there. Only `square` is asked for the one, and only the other
/// square for the other.
fn judge(builder: &mut Builder, map: &Map, seed: u64, square: Square, found: &mut Seen) {
    let mut list = List::new();
    let past = builder.build_with_past(map, seed, square, &mut list);
    assert_eq!(list, built(builder, map, seed, square), "the square's own list, seed {seed}");
    found.roads += past.roads.len();
    let low = square.map(|n| n * SQUARE);
    let mut wide = map.clone();
    wide.roads.iter_mut().for_each(|road| road.half_width = ROAD_REACH);
    for side in [[-1, 0], [1, 0], [0, -1], [0, 1]] {
        let theirs = built(builder, map, seed, [0, 1].map(|i| square[i] + side[i]));
        for along in (0..=SQUARE).step_by(NODE as usize) {
            let [x, z] = [0, 1].map(|i| match side[i] {
                -1 => low[i] - NODE,
                1 => low[i] + SQUARE + NODE,
                _ => low[i] + along,
            });
            let wanted = theirs.foot(map, seed, x, z);
            assert_eq!(past.roads().foot(&list, map, seed, x, z), wanted, "{x}, {z} from {square:?}, seed {seed}");
            found.nodes += 1;
            found.bored += usize::from(wanted.has_bores());
            found.shaped += usize::from(Past::default().roads().foot(&list, map, seed, x, z) != wanted);

            let wanted = theirs.tread(&wide, x, z);
            assert_eq!(past.roads().tread(&list, &wide, x, z), wanted, "{x}, {z} from {square:?}, seed {seed}");
            found.trodden += usize::from(wanted.is_some());
            found.trodden_past += usize::from(list.tread(&wide, x, z) != wanted);
        }
    }
}

/// A map content may have: a spire a few hundred voxels wide in a plain 2,000 voxels under it, with roads
/// that cut deep. A road there shapes the ground up to its full reach.
fn spire() -> Map {
    let mut map = steepest();
    map.roads.iter_mut().for_each(|road| road.cut = 54);
    (map.start, map.blend) = (None, 1);
    // No bends: the one square of the test below is one in some hundred thousand, and no road laid in a bend
    // was found to pass so.
    map.way = map.way.map(|way| WayCosts { bend_reach: 0, ..way });
    // The farmland.
    let mut low = map.countries[1].clone();
    (low.base, low.octaves, low.push) = (-1000, [0; 4], 0);
    let homes = [[0, 0], [5, 0], [-5, 0], [0, 5], [0, -5], [5, 5], [-5, -5], [5, -5]];
    map.countries = homes.map(|[a, b]| Country { home: [131 + a, 100 + b], ..low.clone() }).to_vec();
    map.countries[0].base = 1000;
    map
}

#[test]
fn ground_past_a_border_is_as_the_square_over_there_has_it() {
    let mut builder = Box::new(Builder::new());

    // The road past this border does not touch the one square, and shapes the other's outermost nodes.
    let mut far = Seen::default();
    for square in [[526, 1374], [526, 1375]] {
        judge(&mut builder, &spire(), 5, square, &mut far);
    }
    assert!(far.roads > 0 && far.shaped > 0 && far.trodden_past > 0, "{far:?}");

    let mut found = Seen::default();
    for map in [roaded(), steepest()] {
        for square in Rect::around([3, -2], 1).squares().chain([[-1, -1], END]) {
            judge(&mut builder, &map, 5, square, &mut found);
        }
    }
    for case in CASES.iter().step_by(4) {
        judge(&mut builder, &case.content.map(), case.seed, case.square, &mut found);
    }
    assert!(found.bored > 0 && found.trodden > 0, "{found:?}");
}

/// A square that nothing near passes by takes no room for it, and a map without places asks for nothing.
#[test]
fn a_square_with_no_road_passing_by_keeps_none() {
    let mut builder = Box::new(Builder::new());
    let mut list = List::new();
    let map = Map { places: None, roads: Vec::new(), way: None, ..roaded() };
    let past = builder.build_with_past(&map, 5, [0, 0], &mut list);
    assert_eq!(past.roads.capacity(), 0);
    for at in [[-NODE, 0], [SQUARE + NODE, 8], [8, -NODE], [8, SQUARE + NODE]] {
        let own = built(&mut builder, &map, 5, at.map(|n| n.div_euclid(SQUARE)));
        assert_eq!(past.roads().foot(&list, &map, 5, at[0], at[1]), own.foot(&map, 5, at[0], at[1]));
    }
    assert_eq!(roads(&list).len(), 0);
}
