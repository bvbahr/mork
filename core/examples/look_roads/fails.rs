//! That a drive fails when it should, and that the same drive gives the same bits.

use std::sync::Arc;

use crate::map::{self, Road};
use crate::roads;
use crate::slopes::KINDS;

/// A node of the lattice under the left wheels' track, past the road's first third.
fn node_under(road: &Road) -> ([i32; 2], f64) {
    let course = roads::course(road, false);
    let long = course.length();
    let mut s = long / 3.0;
    let mut best = (f64::MAX, [0, 0], 0.0);
    while s < long * 2.0 / 3.0 {
        let (a, b) = (course.at(s - 0.5), course.at(s + 0.5));
        let ahead = [b[0] - a[0], b[1] - a[1]];
        let long = ahead[0].hypot(ahead[1]).max(1e-9);
        let here = course.at(s);
        let track = [here[0] + 0.775 * ahead[1] / long, here[1] - 0.775 * ahead[0] / long];
        let node = track.map(|c| (c / 2.0).round() as i32);
        let off = (f64::from(node[0]) * 2.0 - track[0]).hypot(f64::from(node[1]) * 2.0 - track[1]);
        if off < best.0 {
            best = (off, node, s);
        }
        s += 0.25;
    }
    (best.1, best.2)
}

pub fn raised(road: &Road) {
    let (node, s) = node_under(road);
    let speed = KINDS[road.kind].2;
    println!("one node raised by 0.5 m, at x {} z {}, {s:.0} m along:", node[0] * 2, node[1] * 2);
    println!("{}", roads::HEADER);
    for raised in [None, Some((node, 1))] {
        let ground = Arc::new(map::ground(road, raised));
        let told = roads::drive_one(road, &ground, false, speed).2;
        println!("{}", roads::row(road, false, &told));
    }
}

pub fn twice(road: &Road) {
    let speed = KINDS[road.kind].2;
    let hashes: Vec<u64> =
        (0..2).map(|_| roads::drive_one(road, &Arc::new(map::ground(road, None)), false, speed).2.bits).collect();
    println!(
        "{} driven twice, its ground baked anew each time: bits {:016x} and {:016x}",
        road.name(),
        hashes[0],
        hashes[1]
    );
}
