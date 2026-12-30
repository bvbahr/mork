//! A road as a line, against the lists it is told from.

use super::super::costliest::CASES;
use super::roads::{built, roads};
use super::*;

/// 4 m, as those who walk a road take it.
const STEP: i64 = 8;

/// What the roads of a square's own place showed.
#[derive(Default)]
struct Seen {
    roads: usize,
    bored: usize,
    /// The links that no road runs over.
    roadless: usize,
    /// The most that a line is longer than the straight one between its ends, in thousandths.
    longer: i64,
}

fn far(a: [i64; 2], b: [i64; 2]) -> i64 {
    let [dx, dz] = [a[0] - b[0], a[1] - b[1]];
    (dx * dx + dz * dz).isqrt()
}

/// Holds the lines of all roads that leave the place of `square` to its place, to the places they lead to, and to
/// the same lines from over there.
fn judge(builder: &mut Builder, map: &Map, seed: u64, square: Square, found: &mut Seen) {
    let mut asked = Asked::new();
    let links = Survey::new(map, seed, square, &mut asked).expect("places").links(square);
    let list = built(builder, map, seed, square);
    for partner in Rect::around(square, REACH).squares().filter(|&to| to != square) {
        let line = list.road_line(square, partner);
        if !links.joins(square, partner) {
            assert!(line.is_none(), "{square:?} to {partner:?}, seed {seed}");
            continue;
        }
        let theirs = built(builder, map, seed, partner);
        let Some(line) = line else {
            for held in roads(&list).iter().chain(roads(&theirs)) {
                let ends = held.ends.map(|end| end.map(i64::from));
                assert!(!(ends.contains(&square) && ends.contains(&partner)), "{ends:?} is held, and not told");
            }
            found.roadless += 1;
            continue;
        };
        let other = theirs.road_line(square, partner).expect("joined from both ends");
        let points: Vec<_> = line.points(STEP).collect();
        assert_eq!(points, other.points(STEP).collect::<Vec<_>>(), "{square:?} to {partner:?} from both ends");
        assert!(list.road_line(partner, square).is_some_and(|back| back.points(STEP).eq(points.iter().copied())));
        let told = (line.ends(), line.kind(), line.main(), line.length());
        assert_eq!(told, (other.ends(), other.kind(), other.main(), other.length()));

        // From the middle of its first place to that of its last, at their heights.
        let [begin, close] = [points[0], points[points.len() - 1]];
        for (end, point) in line.ends().into_iter().zip([begin, close]) {
            let place = if end == square { list.own_place() } else { theirs.own_place() }.expect("a place");
            assert_eq!((point.at, point.height), (place.at.map(|n| n * Q), place.height), "the end at {end:?}");
        }
        assert_eq!((begin.along, close.along), (0, line.length()));

        // Evenly apart, along the road and no farther apart over the map.
        for (i, pair) in points.windows(2).enumerate() {
            let gap = pair[1].along - pair[0].along;
            let end = i + 2 == points.len();
            assert!(if end { (1..=STEP * Q).contains(&gap) } else { gap == STEP * Q }, "{gap} after point {i}");
            let straight = far(pair[0].at, pair[1].at);
            assert!((straight - gap).abs() <= gap / 100 + 4, "{straight} over the map for {gap} along, point {i}");
        }
        let straight = far(begin.at, close.at);
        found.longer = found.longer.max((line.length() - straight) * 1000 / straight);

        // On the road's middle, as the nearest road is found, and in a tunnel where the road is.
        let road = roads(&list).iter().find(|road| road.ends.map(|end| end.map(i64::from)) == line.ends()).unwrap();
        let corner = square.map(|n| n * SQUARE * Q);
        let bores = || road.bores[..usize::from(road.bored)].iter().map(|bore| bore.map(i64::from));
        for point in &points {
            let near = road.near([0, 1].map(|i| point.at[i] - corner[i])).expect("on the road");
            assert!(near.away <= Q / 4 && (near.height - point.height).abs() <= Q / 8, "{near:?} at {point:?}");
            // Within a quarter of a metre of a mouth it may be told either way: `near` finds the road's `t` anew.
            if bores().flatten().all(|mouth| (near.stage - mouth).abs() > 32) {
                let within = bores().any(|[from, to]| (from..=to).contains(&near.stage));
                assert_eq!(point.bored, within, "in a tunnel at {point:?}");
            }
        }
        found.roads += 1;
        found.bored += usize::from(road.bored > 0);
    }
}

#[test]
fn a_road_s_line_is_the_same_from_both_its_places() {
    let mut builder = Box::new(Builder::new());
    let mut found = Seen::default();
    let map = roaded();
    for square in [[0, 0], [3, 3], [-9, 4], END] {
        judge(&mut builder, &map, 5, square, &mut found);
    }
    let bored = CASES.iter().filter(|case| {
        let list = built(&mut builder, &case.content.map(), case.seed, case.square);
        roads(&list).iter().any(|road| road.bored > 0 && road.ends.iter().any(|end| end.map(i64::from) == case.square))
    });
    for case in bored.take(1).copied().collect::<Vec<_>>() {
        judge(&mut builder, &case.content.map(), case.seed, case.square, &mut found);
    }
    let Seen { roads, bored, roadless, longer } = found;
    println!(
        "{roads} roads, {bored} with tunnels, {longer} thousandths longer than straight, {roadless} links without"
    );
    assert!(roads >= 12 && bored > 0 && roadless > 0 && longer >= 5, "too little was seen");
}
