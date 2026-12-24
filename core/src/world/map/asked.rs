//! What one square of the map asks for, and where the answers are kept while it is worked out. Every
//! answer follows from the seed, the content and the squares alone, so the tables change no result, and
//! they are of fixed size, so that nothing is allocated. Each size is the most one square can ask: the
//! rectangles below, taken over every pair of squares whose link can shape it, wherever it lies in its
//! region. A test counts them.

use std::cmp::Reverse;

use super::mains::Search;
use super::noise;
use super::{Counts, Links, Map, NearLinks, PARTNERS, Place, Places, REGION, Spot, Square, partners, touches};

/// Squares from `low` to `high`, both among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub low: Square,
    pub high: Square,
}

impl Rect {
    /// The squares within `reach` of `square` along x and along z.
    pub fn around(square: Square, reach: i64) -> Self {
        Self::spanning(square, square, reach)
    }

    /// The squares from one of `a` and `b` to the other, `reach` wider on every side.
    pub fn spanning(a: Square, b: Square, reach: i64) -> Self {
        Self { low: [0, 1].map(|i| a[i].min(b[i]) - reach), high: [0, 1].map(|i| a[i].max(b[i]) + reach) }
    }

    pub fn holds(&self, square: Square) -> bool {
        (0..2).all(|i| (self.low[i]..=self.high[i]).contains(&square[i]))
    }

    pub fn squares(self) -> impl Iterator<Item = Square> {
        (self.low[1]..=self.high[1]).flat_map(move |z| (self.low[0]..=self.high[0]).map(move |x| [x, z]))
    }

    /// The squares whose links may shape `square`, by their lower end.
    pub fn link_origins(square: Square) -> Self {
        Self::around(square, 2)
    }

    /// The squares beside `square`, whose places alone can be too near its own, and whose places' banks
    /// reach it.
    pub fn neighbours(square: Square) -> Self {
        Self::around(square, 1)
    }

    /// The squares whose links a tunnel of the link from `a` to `b` has to keep off.
    pub fn bore_origins(a: Square, b: Square) -> Self {
        Self::spanning(a, b, 3)
    }

    /// The squares whose places' reserves it has to keep off.
    pub fn bore_places(a: Square, b: Square) -> Self {
        Self::spanning(a, b, 2)
    }
}

/// The region a square lies in.
pub(super) fn region_of(square: Square) -> Square {
    square.map(|n| n.div_euclid(REGION))
}

/// The squares a region's centre is chosen among: all but its first row and column, so that no two
/// centres are too near each other.
pub(super) fn centre_squares(region: Square) -> Rect {
    let first = region.map(|n| n * REGION);
    Rect { low: first.map(|n| n + 1), high: first.map(|n| n + REGION - 1) }
}

/// The neighbour a region's main road leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    East,
    South,
}

/// The squares the main road from `region`'s centre to its neighbour's is sought in: both regions and one
/// square round them.
pub fn window(region: Square, axis: Axis) -> Rect {
    let to = match axis {
        Axis::East => [region[0] + 1, region[1]],
        Axis::South => [region[0], region[1] + 1],
    };
    Rect { low: region.map(|n| n * REGION - 1), high: to.map(|n| (n + 1) * REGION) }
}

/// The main roads whose windows hold both ends of a link, which alone can run over it.
pub fn windows_holding(a: Square, b: Square) -> impl Iterator<Item = (Square, Axis)> {
    let home = region_of(a);
    (-2..=1)
        .flat_map(move |z| (-2..=1).map(move |x| [home[0] + x, home[1] + z]))
        .flat_map(|region| [(region, Axis::East), (region, Axis::South)])
        .filter(move |&(region, axis)| window(region, axis).holds(a) && window(region, axis).holds(b))
}

/// The squares along a side of the box that holds every square one square's map asks a place of.
const SPAN: usize = 27;
/// How far before the first square of its own region that box begins.
const BEFORE: i64 = 11;
/// The most places worked out for one square.
pub(super) const PLACES: usize = 621;
/// The most places whose links are asked.
pub(super) const ORIGINS: usize = 388;
/// The most regions whose centre is asked.
pub(super) const REGIONS: usize = 43;
/// The most main roads sought, each in its window.
pub(super) const WINDOWS: usize = 22;
/// No slot, or no kind.
const NONE: u16 = u16::MAX;
const CROSSROADS: u8 = u8::MAX;
/// What its neighbours and its region make of a place is not worked out yet.
const UNSETTLED: u8 = u8::MAX - 1;

#[derive(Clone, Copy)]
struct Known {
    at: [i32; 2],
    height: i32,
    settled: i32,
    /// How far off the next place is at the least.
    room: u16,
    /// Where its links are kept.
    links: u16,
    drawn: u8,
    kind: u8,
}

/// A region, counted from the box's first, and which of its centre squares has the centre.
#[derive(Clone, Copy)]
struct Chosen {
    region: [i16; 2],
    square: [i8; 2],
}

/// The links of one place, a bit for each of `PARTNERS`, and which of them a main road found so far runs
/// over from this end.
#[derive(Clone, Copy)]
struct Joined {
    links: u16,
    main: u16,
}

/// A main road that has been sought: its region, counted from the box's first, and its way out of it.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Sought {
    region: [i16; 2],
    south: bool,
}

/// The tables of one square's map. Whoever works out maps owns one and hands it to each.
#[derive(Clone, Copy)]
pub struct Asked {
    /// The first square of the box.
    corner: Square,
    slots: [u16; SPAN * SPAN],
    places: [Known; PLACES],
    place_count: usize,
    links: [Joined; ORIGINS],
    link_count: usize,
    centres: [Chosen; REGIONS],
    centre_count: usize,
    windows: [Sought; WINDOWS],
    window_count: usize,
    /// The main road being sought.
    pub(super) search: Search,
    pub(super) counts: Counts,
}

const _: () = assert!(size_of::<Known>() <= 24 && size_of::<Chosen>() <= 8 && size_of::<Joined>() <= 8);
const _: () = assert!(size_of::<[u16; SPAN * SPAN]>() == 1458);

impl Asked {
    pub const fn new() -> Self {
        let place = Known { at: [0; 2], height: 0, settled: 0, room: 0, links: NONE, drawn: 0, kind: 0 };
        Self {
            corner: [0; 2],
            slots: [NONE; SPAN * SPAN],
            places: [place; PLACES],
            place_count: 0,
            links: [Joined { links: 0, main: 0 }; ORIGINS],
            link_count: 0,
            centres: [Chosen { region: [0; 2], square: [0; 2] }; REGIONS],
            centre_count: 0,
            windows: [Sought { region: [0; 2], south: false }; WINDOWS],
            window_count: 0,
            search: Search::NEW,
            counts: Counts::NONE,
        }
    }

    pub(super) fn start(&mut self, square: Square) {
        self.corner = region_of(square).map(|n| n * REGION - BEFORE);
        self.slots = [NONE; SPAN * SPAN];
        (self.place_count, self.link_count, self.centre_count, self.window_count) = (0, 0, 0, 0);
        self.counts = Counts::NONE;
    }

    /// Notes that the main road from `region` is sought, and says whether it was before.
    pub(super) fn seek(&mut self, region: Square, south: bool) -> bool {
        let first = region_of(self.corner);
        let sought = Sought { region: [0, 1].map(|i| (region[i] - first[i]) as i16), south };
        if self.windows[..self.window_count].contains(&sought) {
            return true;
        }
        self.windows[self.window_count] = sought;
        self.window_count += 1;
        self.counts.windows += 1;
        false
    }

    /// Where the links of `square` are kept, if they have been asked.
    fn joined(&mut self, square: Square) -> Option<&mut Joined> {
        let slot = self.slots[self.cell(square)];
        let links = (slot != NONE).then(|| self.places[usize::from(slot)].links)?;
        (links != NONE).then(|| &mut self.links[usize::from(links)])
    }

    /// Takes every link from the place of `square`, whose links have been asked, so that a test has a window
    /// without a way, which no draw can be made to give.
    #[cfg(test)]
    pub(super) fn cut_off(&mut self, square: Square) {
        self.joined(square).expect("its links were asked").links = 0;
    }

    /// Notes that a main road runs over the link from `a`, whose links have been asked, to `b`.
    pub(super) fn mark_main(&mut self, a: Square, b: Square) {
        let bit = partner(a, b);
        self.joined(a).expect("a way runs over links that were asked").main |= bit;
    }

    /// Whether a main road found so far runs over the link.
    pub(super) fn is_marked(&mut self, a: Square, b: Square) -> bool {
        [[a, b], [b, a]].into_iter().any(|[from, to]| {
            let bit = partner(from, to);
            self.joined(from).is_some_and(|joined| joined.main & bit != 0)
        })
    }

    /// Where `square`'s slot is kept. Panics for one outside the box, which no square's map asks.
    pub(super) fn cell(&self, square: Square) -> usize {
        let [x, z] = [0, 1].map(|i| usize::try_from(square[i] - self.corner[i]).ok().filter(|&n| n < SPAN));
        let (Some(x), Some(z)) = (x, z) else {
            panic!("square {square:?} lies beyond what a square's map asks, from {:?}", self.corner);
        };
        z * SPAN + x
    }
}

impl Default for Asked {
    fn default() -> Self {
        Self::new()
    }
}

/// The bit of `Links` that stands for `to` among the partners of `from`.
fn partner(from: Square, to: Square) -> u16 {
    let off = [to[0] - from[0], to[1] - from[1]];
    1 << PARTNERS.iter().position(|&partner| partner == off).expect("a link ends at a partner")
}

/// A place as it is drawn: all a main road's search reads of it.
#[derive(Clone, Copy)]
pub(super) struct Drawn {
    pub at: Spot,
    /// The land at `at`, and how settled its country is, in 256ths.
    pub height: i64,
    pub settled: i64,
}

/// The working out of one square's map: what it asks for, each answered once.
pub struct Survey<'a> {
    pub(super) map: &'a Map,
    pub(super) places: &'a Places,
    pub(super) seed: u64,
    pub(super) square: Square,
    pub(super) asked: &'a mut Asked,
}

impl<'a> Survey<'a> {
    /// The map of `square`, or `None` where content has no places, and so nothing to ask.
    pub fn new(map: &'a Map, seed: u64, square: Square, asked: &'a mut Asked) -> Option<Self> {
        let places = map.places.as_ref()?;
        asked.start(square);
        Some(Self { map, places, seed, square, asked })
    }

    /// Where `square`'s slot of the places is, drawing its place the first time.
    fn known(&mut self, square: Square) -> usize {
        let cell = self.asked.cell(square);
        if self.asked.slots[cell] != NONE {
            return usize::from(self.asked.slots[cell]);
        }
        let drawn = self.map.drawn(self.seed, square);
        let slot = self.asked.place_count;
        let narrow = |n: i64| i32::try_from(n).expect("positions and heights of the world fit");
        self.asked.places[slot] = Known {
            at: drawn.at.map(narrow),
            height: narrow(drawn.height),
            settled: narrow(drawn.settled),
            room: u16::try_from(self.places.room(self.seed, drawn.at)).expect("content's spacing fits"),
            links: NONE,
            drawn: drawn.kind.map_or(CROSSROADS, |kind| kind as u8),
            kind: UNSETTLED,
        };
        self.asked.place_count += 1;
        self.asked.counts.places += 1;
        self.asked.slots[cell] = slot as u16;
        slot
    }

    pub(super) fn spot(&mut self, square: Square) -> Spot {
        let slot = self.known(square);
        self.asked.places[slot].at.map(i64::from)
    }

    /// The place of a square as it is drawn, with nothing settled.
    pub(super) fn drawn(&mut self, square: Square) -> Drawn {
        let slot = self.known(square);
        let known = self.asked.places[slot];
        Drawn { at: known.at.map(i64::from), height: known.height.into(), settled: known.settled.into() }
    }

    /// The square of `region` that has its centre: the one in the most settled country, then one where
    /// something was drawn.
    pub(super) fn centre_of(&mut self, region: Square) -> Square {
        let first = region_of(self.asked.corner);
        let relative = [0, 1].map(|i| (region[i] - first[i]) as i16);
        let squares = centre_squares(region);
        let known = self.asked.centres[..self.asked.centre_count].iter().find(|chosen| chosen.region == relative);
        if let Some(chosen) = known {
            return [0, 1].map(|i| squares.low[i] + i64::from(chosen.square[i]));
        }
        let centre = squares
            .squares()
            .min_by_key(|&square| {
                let slot = self.known(square);
                let place = self.asked.places[slot];
                (Reverse(place.settled), place.drawn == CROSSROADS, square)
            })
            .expect("a region has squares for its centre");
        let square = [0, 1].map(|i| (centre[i] - squares.low[i]) as i8);
        self.asked.centres[self.asked.centre_count] = Chosen { region: relative, square };
        self.asked.centre_count += 1;
        self.asked.counts.centres += 1;
        centre
    }

    /// The region's centre, or `None` where content asks for none.
    pub fn centre(&mut self, region: Square) -> Option<Square> {
        self.places.centre.map(|_| self.centre_of(region))
    }

    /// The kind a square holds before its neighbours have their say, and where it stands among them when
    /// two are too near: a centre over all, then content's rank, then a drawn number, then the square.
    fn claim(&mut self, square: Square) -> Option<(usize, (bool, u32, u64, Square))> {
        let slot = self.known(square);
        let centre = self.places.centre.filter(|_| self.centre_of(region_of(square)) == square);
        let drawn = self.asked.places[slot].drawn;
        let kind = centre.map(|centre| centre.kind).or_else(|| (drawn != CROSSROADS).then_some(usize::from(drawn)))?;
        let tie = noise::draw(self.seed, noise::TIE, square);
        Some((kind, (centre.is_some(), self.places.kinds[kind].rank, tie, square)))
    }

    /// Whether the places of two squares lie nearer than the greater of their two spacings.
    fn too_near(&mut self, a: Square, b: Square) -> bool {
        let (a, b) = (self.known(a), self.known(b));
        let (a, b) = (self.asked.places[a], self.asked.places[b]);
        let [dx, dz] = [0, 1].map(|i| i64::from(a.at[i]) - i64::from(b.at[i]));
        let room = i64::from(a.room.max(b.room));
        dx * dx + dz * dz < room * room
    }

    /// The kind `square` holds once its region and its neighbours have had their say. Of two places too
    /// near each other the lesser is a crossroads, whatever becomes of the other, so no such pair is left.
    fn settle(&mut self, square: Square) -> Option<usize> {
        let slot = self.known(square);
        let drawn = self.asked.places[slot].drawn;
        // A crossroads that is no centre stays one, whoever lies near.
        if drawn == CROSSROADS && self.centre(region_of(square)) != Some(square) {
            return None;
        }
        let (kind, own) = self.claim(square)?;
        let (centre, ..) = own;
        let lesser = !centre
            && Rect::neighbours(square).squares().filter(|&other| other != square).any(|other| {
                // The distance first: only a near neighbour's region has to choose its centre.
                self.too_near(square, other) && self.claim(other).is_some_and(|(_, theirs)| theirs > own)
            });
        (!lesser).then_some(kind)
    }

    /// The place of a square as the map has it.
    pub fn place(&mut self, square: Square) -> Place {
        let slot = self.known(square);
        if self.asked.places[slot].kind == UNSETTLED {
            let kind = self.settle(square);
            self.asked.counts.settled += 1;
            self.asked.places[slot].kind = kind.map_or(CROSSROADS, |kind| kind as u8);
        }
        let known = self.asked.places[slot];
        Place {
            square,
            at: known.at.map(i64::from),
            height: i64::from(known.height),
            settled: i64::from(known.settled),
            kind: (known.kind != CROSSROADS).then_some(usize::from(known.kind)),
        }
    }

    /// How far off the place of a square the next one is at the least, in voxels.
    pub fn spacing(&mut self, square: Square) -> i64 {
        let slot = self.known(square);
        i64::from(self.asked.places[slot].room)
    }

    /// The squares whose places are joined to this one's.
    pub fn links(&mut self, square: Square) -> Links {
        let slot = self.known(square);
        if self.asked.places[slot].links == NONE {
            let mut tried = 0;
            let links = partners(square, |other| self.spot(other), &mut tried);
            self.asked.links[self.asked.link_count] = Joined { links: links.0, main: 0 };
            self.asked.places[slot].links = self.asked.link_count as u16;
            self.asked.link_count += 1;
            self.asked.counts.origins += 1;
            self.asked.counts.third_places += tried;
        }
        Links(self.asked.links[usize::from(self.asked.places[slot].links)].links)
    }

    /// The links whose road may shape the survey's own square.
    pub fn near_links(&mut self, into: &mut NearLinks) {
        let square = self.square;
        *into = NearLinks::NONE;
        for from in Rect::link_origins(square).squares() {
            for to in self.links(from).of(from).filter(|&to| to > from) {
                if touches(self.spot(from), self.spot(to), square) {
                    into.push([from, to]);
                }
            }
        }
    }
}
