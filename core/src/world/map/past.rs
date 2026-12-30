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
use super::{
    Builder, Foot, List, MAX_NEAR_LINKS, Map, NODE, NearLinks, OnRoad, Q, Rect, SQUARE, Square, Survey, meets, octagon,
    touches,
};
use crate::world::lent::Filling;
use crate::world::square_tally::{self, Part, Stage, Work};

/// The roads that a square's list has not, but the list of a square beside it has, near enough to shape the
/// nodes next to their border. Kept as a list's roads are: counted from the list's square, in its order.
///
/// A list never has over [`super::MAX_NEAR_LINKS`], so there are at most four times as many. Nearly every square
/// has none, so they are made to measure once, as its buildings are, and are no part of a list's fixed size.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Past {
    pub(super) roads: Vec<LinkRoad>,
}

/// The roads past its border a square can have: a list's most, on each side.
pub(crate) const PAST_ROADS: usize = 4 * MAX_NEAR_LINKS;

/// [`Past`]'s roads as they are read, whatever holds them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PastRoads<'a>(&'a [LinkRoad]);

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
        let mut room = vec![LinkRoad::NONE; PAST_ROADS];
        let mut past = Filling::new(&mut room, "no room left for a road past a square");
        self.build_with_past_into(map, seed, square, list, &mut past);
        // Made to measure: nearly every square has none, and takes no room.
        Past { roads: past.to_vec() }
    }

    /// As [`Self::build_with_past`], into `past`, which has room for [`PAST_ROADS`].
    pub(crate) fn build_with_past_into(
        &mut self,
        map: &Map,
        seed: u64,
        square: Square,
        list: &mut List,
        past: &mut Filling<'_, LinkRoad>,
    ) {
        past.clear();
        square_tally::part(Some(Part::List));
        self.build(map, seed, square, list);
        square_tally::part(Some(Part::Past));
        square_tally::stage(Stage::PastSearch);
        let Some(places) = map.places.as_ref() else {
            return;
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
                square_tally::count(Work::PastLink, 1);
                let [a, b] = [from, to].map(|end| survey.spot_mode::<false>(end));
                if touches(a, b, square) {
                    continue;
                }
                let ground = octagon(a, b, corner);
                let met = SIDES.into_iter().map(strip).position(|[low, high]| meets(&ground, low, high));
                if let Some(side) = met {
                    square_tally::count(Work::PastMissing, 1);
                    missing[side].push([from, to]);
                }
            }
        }
        for (side, links) in SIDES.into_iter().zip(&missing).filter(|(_, links)| !links.as_slice().is_empty()) {
            // What laying a road asks is bounded for the roads of the square whose tables these are.
            square_tally::count(Work::PastStart, 1);
            square_tally::stage(Stage::PastStart);
            asked.start_mode::<false>([0, 1].map(|i| square[i] + side[i]));
            let mut survey = Survey { map, places, seed, square, asked: &mut *asked };
            square_tally::stage(Stage::PastLay);
            for &ends in links.as_slice() {
                let road = survey.lay_mode::<false>(routing, tunnels, ends);
                square_tally::count(if road.is_some() { Work::PastLaid } else { Work::PastRejected }, 1);
                if let Some(road) = road {
                    past.push(road);
                }
            }
        }
        square_tally::rest();
        past.sort_unstable_by_key(by_rank);
    }
}

#[cfg(test)]
impl List {
    /// Whether the two hold the same, whatever old entries lie behind their counts.
    pub(crate) fn same_live(&self, other: &Self) -> bool {
        self.square == other.square
            && self.places[..self.place_count] == other.places[..other.place_count]
            && self.roads[..self.road_count] == other.roads[..other.road_count]
            && self.lone[..self.lone_count] == other.lone[..other.lone_count]
    }
}

impl Past {
    /// Its roads, to read.
    #[must_use]
    pub fn roads(&self) -> PastRoads<'_> {
        PastRoads(&self.roads)
    }

    /// The heap of one with room for `roads`.
    #[must_use]
    pub const fn bytes(roads: usize) -> usize {
        roads * size_of::<LinkRoad>()
    }
}

impl<'a> PastRoads<'a> {
    pub(crate) fn new(roads: &'a [LinkRoad]) -> Self {
        Self(roads)
    }

    /// A copy on the heap, for tests that keep a square.
    #[cfg(test)]
    pub(crate) fn to_past(self) -> Past {
        Past { roads: self.0.to_vec() }
    }

    /// The column at `x`, `z`, in voxels of the world, in the square of `list`, on its border or up to a
    /// node past one of its sides: as the list of the square it lies in has it.
    pub fn foot(self, list: &List, map: &Map, seed: u64, x: i64, z: i64) -> Foot {
        let spot = [(x - list.square[0] * SQUARE) * Q, (z - list.square[1] * SQUARE) * Q];
        debug_assert!(
            SIDES
                .into_iter()
                .map(strip)
                .any(|[low, high]| { (0..2).all(|i| (low[i].min(0)..=high[i].max(SQUARE * Q)).contains(&spot[i])) }),
            "{x}, {z} is farther than a node from {:?}",
            list.square
        );
        let places = list.places[..list.place_count].iter();
        foot_with(&mut Uncached, map, seed, [x, z], spot, places, self.roads_with(list))
    }

    /// The road whose tread covers the column `x`, `z`, no farther off than [`Self::foot`] is asked: as the list of the
    /// square it lies in has it ([`List::tread`]). A tread reaches less far than a road shapes the ground. The list has
    /// every road over its own square, so only a column past the border is asked of these: a chunk asks for each column.
    pub fn tread(self, list: &List, map: &Map, x: i64, z: i64) -> Option<OnRoad> {
        if self.0.is_empty() || [x, z].map(|at| at.div_euclid(SQUARE)) == list.square {
            list.tread(map, x, z)
        } else {
            list.tread_of(map, x, z, self.roads_with(list))
        }
    }

    /// The roads of `list` and these, in a list's order.
    fn roads_with<'l>(self, list: &'l List) -> impl Iterator<Item = &'l LinkRoad>
    where
        'a: 'l,
    {
        let (mut own, mut past) = (list.roads[..list.road_count].iter().peekable(), self.0.iter().peekable());
        std::iter::from_fn(move || match (own.peek(), past.peek()) {
            (Some(a), Some(b)) if by_rank(b) < by_rank(a) => past.next(),
            (None, _) => past.next(),
            _ => own.next(),
        })
    }
}
