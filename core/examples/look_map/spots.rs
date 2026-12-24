//! Where `play.sh map <where>` puts one: on the road before the thing, looking at it, the nearest to the start.

use std::fmt::Write as _;

use mork_core::look_map;

use crate::{COUNTRIES, Land, Place, ROADS, Road, SEED};

/// How far before its thing a spot lies, in voxels: 150 m before a place, 60 m before a cut, 40 m before a tunnel.
const BEFORE_PLACE: f64 = 300.0;
const BEFORE_CUT: f64 = 120.0;
const BEFORE_TUNNEL: f64 = 80.0;

/// A spot on a road, looking down it the way `ahead` says.
struct Spot<'a> {
    name: String,
    road: &'a Road,
    at: usize,
    /// Toward the road's last point.
    ahead: bool,
    /// What is looked at, as a point of the road, and what it is.
    thing: usize,
    sees: String,
}

fn metres(voxels: f64) -> String {
    let m = voxels / 2.0;
    if m < 950.0 { format!("{:.0} m", (m / 10.0).round() * 10.0) } else { format!("{:.1} km", m / 1000.0) }
}

fn article(name: &str) -> String {
    format!("a {name}")
}

/// The place reached from the spot going on along the road, how far by the road and in a straight line.
fn onward(land: &Land, spot: &Spot, ahead: bool) -> (Place, f64, f64) {
    let ends = land.ends(spot.road);
    let here = spot.road.points[spot.at];
    let (place, road) =
        if ahead { (ends[1], spot.road.length() - here.along) } else { (ends[0], here.along) };
    (place, road, (place.at[0] - here.at[0]).hypot(place.at[1] - here.at[1]))
}

/// Where the natural land lies over the road's height at a point, in voxels: how deep the road is cut.
fn depth(road: &Road, i: usize) -> f64 {
    let map = look_map::map().expect("installed");
    let p = road.points[i];
    let land = map.land(SEED, p.at[0] as i64, p.at[1] as i64) as f64 / 256.0;
    land - p.height
}

fn from_start(at: [f64; 2]) -> f64 {
    at[0].hypot(at[1])
}

/// The spot `before` voxels short of the road's point `thing`, coming from the side that has the room.
fn before<'a>(
    name: &str,
    road: &'a Road,
    thing: usize,
    before: f64,
    sees: String,
    prefer_ahead: Option<bool>,
) -> Option<Spot<'a>> {
    let along = road.points[thing].along;
    let room = |ahead: bool| if ahead { along >= before } else { road.length() - along >= before };
    let ahead = [prefer_ahead.unwrap_or(true), !prefer_ahead.unwrap_or(true)].into_iter().find(|&a| room(a))?;
    let at = road.at(if ahead { along - before } else { along + before });
    (!road.points[at].tunnel).then(|| Spot { name: name.to_string(), road, at, ahead, thing, sees })
}

/// The nearest to the start of the roads' open points that `wanted` takes.
fn nearest<'a>(land: &'a Land, wanted: impl Fn(&Road, usize) -> bool) -> Option<(&'a Road, usize)> {
    land.roads
        .iter()
        .flat_map(|road| (0..road.points.len()).step_by(4).map(move |i| (road, i)))
        .filter(|&(road, i)| !road.points[i].tunnel && wanted(road, i))
        .min_by(|a, b| from_start(a.0.points[a.1].at).total_cmp(&from_start(b.0.points[b.1].at)))
}

fn find(land: &Land) -> Vec<Spot<'_>> {
    let mut spots = Vec::new();
    let clear = |road: &Road, i: usize| {
        let along = road.points[i].along;
        along > 200.0 && road.length() - along > 200.0
    };

    // The start: the road nearest to where the world starts.
    if let Some((road, at)) = nearest(land, clear) {
        let ahead = from_start(land.ends(road)[1].at) <= from_start(land.ends(road)[0].at);
        let thing = road.at(road.points[at].along + if ahead { 200.0 } else { -200.0 });
        let sees = format!("the {} road nearest to the world's start, in calm farmland", ROADS[road.kind]);
        spots.push(Spot { name: "start".into(), road, at, ahead, thing, sees });
    }

    for name in ["town", "village", "farm", "crossroads"] {
        let mut places: Vec<&Place> = land.places.iter().filter(|p| p.name() == name).collect();
        places.sort_by(|a, b| from_start(a.at).total_cmp(&from_start(b.at)));
        let found = places.into_iter().find_map(|place| {
            // The longest of the roads that end here gives the clearest way in.
            let road = land
                .roads
                .iter()
                .filter(|r| r.ends.contains(&place.square) && r.length() > BEFORE_PLACE + 100.0)
                .min_by_key(|r| r.kind)?;
            let last = land.ends(road)[1].square == place.square;
            let thing = if last { road.points.len() - 1 } else { 0 };
            let ways = land.roads.iter().filter(|r| r.ends.contains(&place.square)).count();
            let sees = format!(
                "{} {} ahead on the {} road, {} road(s) meeting at it",
                article(name),
                metres(BEFORE_PLACE),
                ROADS[road.kind],
                ways
            );
            before(name, road, thing, BEFORE_PLACE, sees, Some(last))
        });
        spots.extend(found);
    }

    // The tunnel whose mouth is nearest to the start.
    let mut mouths: Vec<(&Road, usize, bool)> = Vec::new();
    for road in &land.roads {
        for i in 1..road.points.len() {
            let [was, is] = [road.points[i - 1].tunnel, road.points[i].tunnel];
            if is != was {
                mouths.push((road, i, is));
            }
        }
    }
    mouths.sort_by(|a, b| from_start(a.0.points[a.1].at).total_cmp(&from_start(b.0.points[b.1].at)));
    let tunnel = mouths.iter().find_map(|&(road, i, ahead)| {
        let inside = road.points.iter().skip(if ahead { i } else { 0 });
        let length = if ahead {
            inside.take_while(|p| p.tunnel).count() as f64 * 2.0
        } else {
            road.points[..i].iter().rev().take_while(|p| p.tunnel).count() as f64 * 2.0
        };
        let sees = format!(
            "the mouth of a tunnel about {} long, {} ahead on the {} road",
            metres(length),
            metres(BEFORE_TUNNEL),
            ROADS[road.kind]
        );
        let spot = before("tunnel", road, i, BEFORE_TUNNEL, sees, Some(ahead))?;
        (spot.ahead == ahead).then_some(spot)
    });
    spots.extend(tunnel);

    // The deepest cut within 3 km of the start.
    let deepest = land
        .roads
        .iter()
        .flat_map(|road| (0..road.points.len()).step_by(4).map(move |i| (road, i)))
        .filter(|&(road, i)| {
            let along = road.points[i].along;
            // A tunnel's own approach is the tunnel's spot.
            !road.points[i].tunnel
                && from_start(road.points[i].at) < 6000.0
                && clear(road, i)
                && !road.points.iter().any(|p| p.tunnel && (p.along - along).abs() < 300.0)
        })
        .max_by(|a, b| depth(a.0, a.1).total_cmp(&depth(b.0, b.1)));
    if let Some((road, i)) = deepest {
        let sees = format!(
            "the deepest cut near the start, about {:.0} m, {} ahead on the {} road",
            depth(road, i) / 2.0,
            metres(BEFORE_CUT),
            ROADS[road.kind]
        );
        spots.extend(before("cut", road, i, BEFORE_CUT, sees, None));
    }

    for (kind, name) in ROADS.iter().enumerate() {
        let found = nearest(land, |road, i| road.kind == kind && clear(road, i) && depth(road, i).abs() < 4.0);
        if let Some((road, at)) = found {
            let thing = road.at(road.points[at].along + 100.0);
            let sees = format!("{name} road through {}", COUNTRIES[country(road.points[at].at)]);
            spots.push(Spot { name: (*name).into(), road, at, ahead: true, thing, sees });
        }
    }

    for (index, name) in COUNTRIES.iter().enumerate() {
        if *name == "farmland" {
            continue;
        }
        let found = nearest(land, |road, i| {
            let at = road.points[i].at;
            // The country is this one all round, so that one is in it and not at its edge.
            clear(road, i)
                && [[0.0, 0.0], [200.0, 0.0], [-200.0, 0.0], [0.0, 200.0], [0.0, -200.0]]
                    .iter()
                    .all(|d| country([at[0] + d[0], at[1] + d[1]]) == index)
        });
        if let Some((road, at)) = found {
            let thing = road.at(road.points[at].along + 100.0);
            let sees = format!("{name}, on the {} road", ROADS[road.kind]);
            spots.push(Spot { name: (*name).into(), road, at, ahead: true, thing, sees });
        }
    }
    spots
}

fn country(at: [f64; 2]) -> usize {
    look_map::map().expect("installed").country(SEED, at[0] as i64, at[1] as i64).nearest
}

/// The height of the eye standing on the ground of a point of the road, in voxels; in a tunnel, on its floor.
fn eye(road: &Road, i: usize) -> [f64; 3] {
    let p = road.points[i];
    let floor = if p.tunnel { p.height } else { f64::from(look_map::surface(SEED, p.at[0] as i32, p.at[1] as i32) + 1) };
    [p.at[0], floor + 3.3, p.at[1]]
}

/// Writes the table of spots, and the lab's cameras if `shots` names a file.
pub fn write(table: &str, shots: Option<&str>) {
    let land = Land::read(6);
    let spots = find(&land);
    let mut out = String::from(
        "# Written by `cargo run --example look_map -- <content> spots` for play.sh: where, x, z (voxels),\n\
         # heading (degrees from +z toward +x), and what one finds.\n",
    );
    let mut cameras = String::new();
    for spot in &spots {
        let here = spot.road.points[spot.at];
        let step = if spot.ahead { 20.0 } else { -20.0 };
        let next = spot.road.points[spot.road.at(here.along + step)].at;
        let yaw = (next[0] - here.at[0]).atan2(next[1] - here.at[1]).to_degrees();
        let (place, road, straight) = onward(&land, spot, spot.ahead);
        let mut text = format!("{}.", spot.sees);
        let is_place = ["town", "village", "farm", "crossroads"].contains(&spot.name.as_str());
        if is_place {
            let (back, road, straight) = onward(&land, spot, !spot.ahead);
            write!(
                text,
                " The next place the other way: {}, {} by road, {} straight.",
                article(back.name()),
                metres(road),
                metres(straight)
            )
            .unwrap();
        } else {
            write!(
                text,
                " The next place ahead: {}, {} by road, {} straight.",
                article(place.name()),
                metres(road),
                metres(straight)
            )
            .unwrap();
        }
        writeln!(out, "{}\t{:.0}\t{:.0}\t{yaw:.0}\t{text}", spot.name, here.at[0], here.at[1]).unwrap();

        // A few steps on from where one joins, so that the camera does not look out of one's own body.
        let from = eye(spot.road, spot.road.at(here.along + if spot.ahead { 8.0 } else { -8.0 }));
        let mut to = eye(spot.road, spot.thing);
        if is_place {
            to[1] += 4.0;
        }
        camera(&mut cameras, &spot.name, [here.at[0], here.at[1], yaw], from, to);
        if is_place {
            // A second look from 50 m, and a third from over the road.
            let short = if spot.ahead { -100.0 } else { 100.0 };
            let near = spot.road.at(spot.road.points[spot.thing].along + short);
            let at = [here.at[0], here.at[1], yaw];
            let name = &spot.name;
            camera(&mut cameras, &format!("{name}-near"), at, eye(spot.road, near), eye(spot.road, spot.thing));
            let mut over = eye(spot.road, near);
            over[1] += 40.0;
            camera(&mut cameras, &format!("{name}-over"), at, over, eye(spot.road, spot.thing));
        }
        if spot.name == "tunnel" {
            let dir = if spot.ahead { 1.0 } else { -1.0 };
            let mouth = spot.road.points[spot.thing].along;
            let [a, b] = [30.0, 90.0].map(|d| spot.road.at(mouth + dir * d));
            camera(&mut cameras, "tunnel-inside", [here.at[0], here.at[1], yaw], eye(spot.road, a), eye(spot.road, b));
        }
    }
    std::fs::write(table, out).expect("the table is written");
    if let Some(shots) = shots {
        std::fs::write(shots, cameras).expect("the cameras are written");
    }
}

/// A line of the cameras' file: the name, the spot joined at, and the eye and its aim in metres.
fn camera(out: &mut String, name: &str, at: [f64; 3], from: [f64; 3], to: [f64; 3]) {
    let m = |v: [f64; 3]| v.map(|c| format!("{:.2}", c / 2.0)).join(" ");
    writeln!(out, "{name} {:.0},{:.0},{:.0} {} {}", at[0], at[1], at[2], m(from), m(to)).unwrap();
}
