//! The ground just past a square's border. A chunk there asks how the land goes on beside it, and that is
//! for the square it lies in to say, whether or not anyone has built that one.
//!
//! The places round the two squares that can reach it are the same. A road may pass the border too far off
//! to touch this square and still shape what lies over there, so those roads are laid as well, as the
//! square over there lays them. Few squares have any.

use super::ground::foot_with;
use super::list::by_rank;
use super::noise::Uncached;
use super::road::LinkRoad;
use super::{Builder, Foot, List, Map, NODE, NearLinks, Q, Rect, SQUARE, Square, Survey, meets, octagon, touches};

/// The roads that a square's list has not, but the list of a square beside it has, near enough to shape the
/// nodes next to their border. Kept as a list's roads are: counted from the list's square, in its order.
///
/// A list never has over [`super::MAX_NEAR_LINKS`], so there are at most four times as many. Nearly every square
/// has none, so they are made to measure once, as its houses are, and are no part of a list's fixed size.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Past {
    pub(super) roads: Vec<LinkRoad>,
}

/// The squares at a square's sides, as steps along x and z.
const SIDES: [Square; 4] = [[-1, 0], [1, 0], [0, -1], [0, 1]];

/// From corner to corner, in 256ths from the square's corner, the ground one node past its `side`.
fn strip(side: Square) -> [[i64; 2]; 2] {
    let ends = side.map(|step| match step {
        -1 => [-NODE, 0],
        1 => [SQUARE, SQUARE + NODE],
        _ => [0, SQUARE],
    });
    [0, 1].map(|end| ends.map(|along| along[end] * Q))
}

impl Builder {
    /// Fills `list` as [`Self::build`] does, and works out what the squares beside it have that it has not.
    pub fn build_with_past(&mut self, map: &Map, seed: u64, square: Square, list: &mut List) -> Past {
        self.build(map, seed, square, list);
        let mut past = Past::default();
        let Some(places) = map.places.as_ref() else {
            return past;
        };
        let Self { asked, routing, tunnels, .. } = self;
        let corner = square.map(|n| n * SQUARE);

        // Every link of a square beside this one that comes this near begins within reach of this one too,
        // and all those have been asked for the list: a link is under 3,900 voxels long with its ends' ground,
        // and a place three squares off lies over 4,400 from here.
        let mut missing = [NearLinks::NONE; SIDES.len()];
        let mut survey = Survey { map, places, seed, square, asked: &mut *asked };
        for from in Rect::link_origins(square).squares() {
            for to in survey.links_mode::<false>(from).of(from).filter(|&to| to > from) {
                let [a, b] = [from, to].map(|end| survey.spot_mode::<false>(end));
                if touches(a, b, square) {
                    continue;
                }
                let ground = octagon(a, b, corner);
                let met = SIDES.into_iter().map(strip).position(|[low, high]| meets(&ground, low, high));
                if let Some(side) = met {
                    missing[side].push([from, to]);
                }
            }
        }
        past.roads.reserve_exact(missing.iter().map(|links| links.as_slice().len()).sum());
        for (side, links) in SIDES.into_iter().zip(&missing).filter(|(_, links)| !links.as_slice().is_empty()) {
            // What laying a road asks is bounded for the roads of the square whose tables these are.
            asked.start_mode::<false>([0, 1].map(|i| square[i] + side[i]));
            let mut survey = Survey { map, places, seed, square, asked: &mut *asked };
            for &ends in links.as_slice() {
                past.roads.extend(survey.lay_mode::<false>(routing, tunnels, ends));
            }
        }
        past.roads.sort_unstable_by_key(by_rank);
        past
    }
}

impl Past {
    /// The column at `x`, `z`, in voxels of the world, in the square of `list`, on its border or up to a
    /// node past one of its sides: as the list of the square it lies in has it.
    pub fn foot(&self, list: &List, map: &Map, seed: u64, x: i64, z: i64) -> Foot {
        let spot = [(x - list.square[0] * SQUARE) * Q, (z - list.square[1] * SQUARE) * Q];
        debug_assert!(
            SIDES
                .into_iter()
                .map(strip)
                .any(|[low, high]| { (0..2).all(|i| (low[i].min(0)..=high[i].max(SQUARE * Q)).contains(&spot[i])) }),
            "{x}, {z} is farther than a node from {:?}",
            list.square
        );
        let (mut own, mut past) = (list.roads[..list.road_count].iter().peekable(), self.roads.iter().peekable());
        let roads = std::iter::from_fn(|| match (own.peek(), past.peek()) {
            (Some(a), Some(b)) if by_rank(b) < by_rank(a) => past.next(),
            (None, _) => past.next(),
            _ => own.next(),
        });
        let places = list.places[..list.place_count].iter();
        foot_with(&mut Uncached, map, seed, [x, z], spot, places, roads)
    }
}
