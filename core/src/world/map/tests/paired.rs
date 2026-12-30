//! What wider spacing and bends in roads each do to the main roads, counted with the generator itself and
//! paired: the same seeds and the same pairs of neighbouring regions before and after. A count of some
//! minutes, so the suite leaves it out: `cargo test --release -p mork-core paired -- --ignored --nocapture`.

use std::collections::{BTreeMap, BTreeSet};
use std::thread;

use super::super::asked::window;
use super::*;

/// What one seed's map showed.
struct Count {
    /// By pair of regions, whether every link of its main road is laid.
    pairs: Vec<bool>,
    /// By village, how many roads end at it.
    villages: BTreeMap<Square, usize>,
}

/// The map of content, or with the places as they were before they were made wider apart and more, and with
/// its roads in bends or straight.
fn variant(wider: bool, bends: bool) -> Map {
    let mut map = costliest::plain();
    if !wider {
        // Crags, farmland, gullies, mountains and wooded hills; farm, town and village.
        let odds = [[83, 0, 7], [166, 0, 90], [69, 0, 6], [30, 0, 0], [145, 0, 35]];
        for (country, odds) in map.countries.iter_mut().zip(odds) {
            country.odds = odds.to_vec();
        }
        map.places.as_mut().expect("places").spacing = Spacing { least: 900, more: 1000, stretch: 12 };
    }
    if !bends {
        map.way.as_mut().expect("way").bend_reach = 0;
    }
    map
}

/// The links of the main road between `region` and its neighbour along `axis`; empty where it has none.
fn main_road(map: &Map, seed: u64, region: Square, axis: Axis, asked: &mut Asked) -> Vec<[Square; 2]> {
    let other = match axis {
        Axis::East => [region[0] + 1, region[1]],
        Axis::South => [region[0], region[1] + 1],
    };
    let mut survey = Survey::new(map, seed, region.map(|n| n * REGION + 2), asked).expect("places");
    survey.seek(region, axis);
    let (mut at, goal) = (survey.centre(region).expect("centre"), survey.centre(other).expect("centre"));
    let rect = window(region, axis);
    let (mut links, mut passed) = (Vec::new(), BTreeSet::from([at]));
    while at != goal {
        let next = survey
            .links(at)
            .of(at)
            .find(|&next| rect.holds(next) && !passed.contains(&next) && survey.asked.is_marked(at, next));
        let Some(next) = next else { return Vec::new() };
        links.push(if at < next { [at, next] } else { [next, at] });
        passed.insert(next);
        at = next;
    }
    links
}

fn count(map: &Map, seed: u64) -> Count {
    let mut builder = Box::new(Builder::new());
    let mut list = Box::new(List::new());
    let mut asked = Box::new(Asked::new());
    let mut villages = BTreeMap::new();
    for square in (-9..=12_i64).flat_map(|z| (-9..=12_i64).map(move |x| [x, z])) {
        let kind = Survey::new(map, seed, square, &mut asked).expect("places").place(square).kind;
        // The plain map's villages.
        if kind == Some(2) {
            builder.build_uncounted(map, seed, square, &mut list);
            let ends = square.map(|n| n as i32);
            let roads = list.roads[..list.road_count].iter().filter(|road| road.ends.contains(&ends)).count();
            villages.insert(square, roads);
        }
    }
    let mut laid = BTreeMap::new();
    let mut pairs = Vec::new();
    for region in (-2..2).flat_map(|z| (-2..2).map(move |x| [x, z])) {
        for axis in [Axis::East, Axis::South] {
            let links = main_road(map, seed, region, axis, &mut asked);
            let mut whole = !links.is_empty();
            for link in links {
                whole &= *laid.entry(link).or_insert_with(|| {
                    builder.build_uncounted(map, seed, link[0], &mut list);
                    let ends = link.map(|square| square.map(|n| n as i32));
                    list.roads[..list.road_count].iter().any(|road| road.ends == ends)
                });
            }
            pairs.push(whole);
        }
    }
    Count { pairs, villages }
}

#[test]
#[ignore = "a count of some minutes"]
fn bends_cut_no_village_off_and_scarcely_a_main_road() {
    // Places as before or wider apart, roads straight or in bends.
    let maps = [(false, false), (true, false), (false, true), (true, true)].map(|(w, b)| variant(w, b));
    // Seeds 77 to 82 are for judging only: nothing was chosen by them.
    for (name, seeds) in [("5 to 22", 5..=22_u64), ("77 to 82", 77..=82)] {
        let counts: Vec<Vec<Count>> = thread::scope(|scope| {
            let runs: Vec<_> = seeds
                .map(|seed| {
                    let maps = &maps;
                    scope.spawn(move || maps.iter().map(|map| count(map, seed)).collect())
                })
                .collect();
            runs.into_iter().map(|run| run.join().expect("run")).collect()
        });
        for (label, before, after) in
            [("wider alone", 0, 1), ("bends alone", 0, 2), ("bends on wider", 1, 3), ("both", 0, 3)]
        {
            let (mut pairs, mut broken, mut lost, mut gained) = (0, [0, 0], 0, 0);
            let (mut villages, mut without, mut cut_off) = ([0, 0], [0, 0], 0);
            for of_seed in &counts {
                let both = [&of_seed[before], &of_seed[after]];
                for (i, count) in both.iter().enumerate() {
                    broken[i] += count.pairs.iter().filter(|&&whole| !whole).count();
                    villages[i] += count.villages.len();
                    without[i] += count.villages.values().filter(|&&roads| roads == 0).count();
                }
                for (&was, &is) in both[0].pairs.iter().zip(&both[1].pairs) {
                    pairs += 1;
                    lost += usize::from(was && !is);
                    gained += usize::from(!was && is);
                }
                // Bends move no place, so a village is the same one before and after.
                cut_off += both[0]
                    .villages
                    .iter()
                    .filter(|&(square, &roads)| roads > 0 && both[1].villages.get(square) == Some(&0))
                    .count();
            }
            println!(
                "seeds {name}, {label}: {pairs} pairs, broken {broken:?}, lost {lost}, gained {gained}; villages \
                 {villages:?}, without a road {without:?}"
            );
            if label.starts_with("bends") {
                assert!(lost < 2, "bends break {lost} main roads");
                assert_eq!(cut_off, 0, "bends cut villages off");
                assert_eq!(villages[0], villages[1], "bends move places");
            }
        }
    }
}
