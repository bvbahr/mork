//! The slate house's trim: that each piece is drawn once however the house lies, that a broken block takes with it
//! what hangs on it and no more, where the windows' pieces stand, that the gables' overhang is
//! closed, and that a porch's roof clears who walks under it.

mod afar;

use super::super::roof_tests::{refused, slate_house, slate_set};
use super::*;
use crate::content::{Identified, SharedContent, Structural};
use crate::identity::IdentityHasher;
use crate::world::block::{Facing, MorkBlockId};
use crate::world::coords::{AREA, local_xyz};
use crate::world::light::{ColumnTops, NEIGHBOUR_COLUMNS, NEIGHBOURS, NO_TOP, neighbour_offset};
use crate::world::mesh::{MAX_QUADS, Mesher, Slopes};
use crate::world::voxel::RampMode;
use std::collections::BTreeSet;

const HOUSE: &str = "mork.deadvox:slate_house";
const OPEN: ColumnTops = [NO_TOP; AREA];

/// The house alone in the air, with some of its blocks broken.
struct Site<'a> {
    set: &'a SharedContent,
    table: MorkBlockTable,
    library: CompiledLibrary,
    trim: TrimLibrary,
    volume: LightVolume,
    /// The chunk that `volume` is laid round, and the words of each chunk in it.
    centre: ChunkPos,
    words: Vec<Vec<u16>>,
}

/// A triangle where it lies in the world, in 64ths of a voxel, its corners as it is seen, and its reach.
type Drawn = ([Point; 3], Reach);

/// The same, in an order of its own.
type Seat = ([Point; 3], u32);

/// What a chunk draws of a house: its triangles, and the bared faces, as a voxel and the axis they lie across.
#[derive(Default, PartialEq, Debug)]
struct Seen {
    drawn: Vec<Drawn>,
    bared: BTreeSet<(Cell, usize)>,
    /// The voxels that the panes from afar have their distance told from.
    centres: BTreeSet<Cell>,
}

impl<'a> Site<'a> {
    fn new(set: &'a SharedContent) -> Self {
        let library = CompiledLibrary::compile(set.buildings(), set.blocks());
        let trim = set.trim(&library);
        Self {
            set,
            table: set.table(),
            library,
            trim,
            volume: LightVolume::new(),
            centre: ChunkPos::new(0, 0, 0),
            words: Vec::new(),
        }
    }

    fn place(&self, mirror_x: bool, turn: u8, origin: Cell) -> PlacedBuilding {
        let plan = self.library.plan_index(HOUSE).expect("the slate house");
        let stretches: Vec<i32> =
            enumerate_stretches(&self.set.buildings().plans[HOUSE])[0].iter().map(|choice| choice.repeats).collect();
        self.library.place(&self.library.build_variant(plan, 0, 0, &stretches, mirror_x, turn), origin)
    }

    /// The word that `placed` has at `at`, a place in the world.
    fn word(&self, placed: &PlacedBuilding, [x, y, z]: Cell) -> u16 {
        self.library.sample_voxel(placed, x, y, z, i32::MIN / 2).map_or(0, Voxel::bits)
    }

    /// What stands at `cell` in the plan of `placed`: a slant, glass, a post, or a whole block.
    fn letter(&self, placed: &PlacedBuilding, cell: Cell) -> char {
        let word = Voxel::from_bits(self.word(placed, Laying { placed }.cell(cell))).expect("a word");
        match SolidShape::of(word, &self.table) {
            Some(SolidShape::Slant(_)) => 'S',
            Some(SolidShape::Post) => 'P',
            None if !self.table.opaque(word.block()) => 'G',
            None => 'W',
            Some(other) => panic!("{other:?} bears trim"),
        }
    }

    /// Lays the blocks round the chunk at `pos`, those at `broken` being gone.
    fn lay(&mut self, placed: &PlacedBuilding, broken: &[Cell], pos: ChunkPos) {
        self.volume.begin(pos, [&OPEN; NEIGHBOUR_COLUMNS]);
        self.centre = pos;
        self.words.clear();
        for n in 0..NEIGHBOURS {
            let [dx, dy, dz] = neighbour_offset(n);
            let low = [pos.x + dx, pos.y + dy, pos.z + dz].map(|at| at << SHIFT);
            let words = (0..EDGE.pow(3)).map(|i| {
                let (x, y, z) = local_xyz(i);
                let at = [low[0] + x as i32, low[1] + y as i32, low[2] + z as i32];
                if broken.contains(&at) { 0 } else { self.word(placed, at) }
            });
            let words: Vec<u16> = words.collect();
            self.volume.lay(n, words.iter().copied(), &self.table);
            self.words.push(words);
        }
    }

    /// Puts each word in its place in the world, as laid; those it takes the place of.
    fn edit(&mut self, changes: &[(Cell, u16)]) -> Vec<(Cell, u16)> {
        let mut touched = BTreeSet::new();
        let mut before = Vec::with_capacity(changes.len());
        for &(cell, word) in changes {
            let at = VoxelPos::new(cell[0], cell[1], cell[2]);
            let (chunk, centre) = (at.chunk(), self.centre);
            let off = [chunk.x - centre.x, chunk.y - centre.y, chunk.z - centre.z];
            if let Some(n) = (0..NEIGHBOURS).find(|&n| neighbour_offset(n) == off) {
                before.push((cell, std::mem::replace(&mut self.words[n][at.index()], word)));
                touched.insert(n);
            }
        }
        for n in touched {
            self.volume.lay(n, self.words[n].iter().copied(), &self.table);
        }
        before
    }

    /// Adds what the chunk at `pos` draws of `placed` to `seen`, the blocks at `broken` being gone.
    fn look(&mut self, placed: &PlacedBuilding, broken: &[Cell], pos: ChunkPos, seen: &mut Seen) {
        if self.trim.near(placed, pos).is_some() {
            self.lay(placed, broken, pos);
            self.draw(placed, pos, seen);
        }
    }

    /// What the chunk at `pos` draws of `placed` as the blocks are laid now, in the order it is drawn.
    fn drawn(&self, placed: &PlacedBuilding, pos: ChunkPos) -> Seen {
        let mut seen = Seen::default();
        self.draw(placed, pos, &mut seen);
        seen
    }

    fn draw(&self, placed: &PlacedBuilding, pos: ChunkPos, seen: &mut Seen) {
        let near = self.trim.near(placed, pos).expect("it is near");
        let low = [pos.x, pos.y, pos.z].map(|at| at << SHIFT);
        let mut bared = Bared::default();
        near.draw(&self.library, &self.volume, &self.table, &mut bared, |quad| {
            let triangle = TrimTriangle::unpack(quad);
            let place = |corner: [u16; 3]| {
                [0, 1, 2].map(|i| (low[i] + i32::from(triangle.cell[i])) * VOXEL + i32::from(corner[i]) - REACH)
            };
            seen.drawn.push((triangle.corners.map(place), triangle.reach));
            if triangle.reach == Reach::PastFine {
                let centre = |i: usize| low[i] + i32::from(triangle.cell[i]) + i32::from(triangle.centre[i]);
                seen.centres.insert([0, 1, 2].map(centre));
            }
        });
        for (rows, axis) in bared.voxels.iter().zip([0, 2]) {
            for (row, &bits) in rows.0.iter().enumerate().filter(|(_, bits)| **bits != 0) {
                for x in (0..EDGE).filter(|x| bits >> x & 1 == 1) {
                    let at = [x, row / EDGE, row % EDGE];
                    seen.bared.insert(([0, 1, 2].map(|i| low[i] + at[i] as i32), axis));
                }
            }
        }
    }

    /// What every chunk round `placed` draws of it.
    fn whole(&mut self, placed: &PlacedBuilding, broken: &[Cell]) -> Seen {
        let mut seen = Seen::default();
        for pos in chunks_round(placed) {
            self.look(placed, broken, pos, &mut seen);
        }
        seen.drawn.sort_unstable_by_key(|&(corners, reach)| (corners, reach as u32));
        seen
    }
}

fn chunks_round(placed: &PlacedBuilding) -> impl Iterator<Item = ChunkPos> + use<> {
    let (low, high) = (placed.bounds_min(), placed.bounds_max());
    let span = move |axis: usize| (low[axis] - 2) >> SHIFT..=(high[axis] + 1) >> SHIFT;
    span(0).flat_map(move |x| span(1).flat_map(move |y| span(2).map(move |z| ChunkPos::new(x, y, z))))
}

#[test]
fn every_piece_is_drawn_once_however_the_house_lies() {
    let set = slate_set();
    let mut site = Site::new(&set);
    let plain = site.place(false, 0, [2, 2, 2]);
    let first = site.whole(&plain, &[]);
    assert!(first.drawn.len() > 2000 && first.bared.len() > 20, "{}, {}", first.drawn.len(), first.bared.len());
    // A corner of eight chunks lies in the middle of the second house.
    for (mirror_x, turn) in [false, true].into_iter().flat_map(|mirror| (0..4).map(move |turn| (mirror, turn))) {
        let placed = site.place(mirror_x, turn, [-6, -4, -10]);
        let laying = Laying { placed: &placed };
        let moved = |point: Point| {
            let laid = laying.point([0, 1, 2].map(|axis| point[axis] - 2 * VOXEL));
            [0, 1, 2].map(|axis| laid[axis] + placed.origin[axis] * VOXEL)
        };
        let bare = |drawn: &[Drawn], place: &dyn Fn([Point; 3]) -> [Point; 3]| -> BTreeSet<Seat> {
            drawn.iter().map(|&(corners, reach)| (from_the_least(place(corners)), reach as u32)).collect()
        };
        let turned = |corners: [Point; 3]| {
            let [a, b, c] = corners.map(moved);
            if mirror_x { [a, c, b] } else { [a, b, c] }
        };
        let seen = site.whole(&placed, &[]);
        let (told, expected) = (bare(&seen.drawn, &|corners| corners), bare(&first.drawn, &turned));
        assert_eq!(told.len(), seen.drawn.len(), "mirrored {mirror_x}, turn {turn}: a piece is drawn twice");
        let shutter = |corners: &[Point; 3]| corners.iter().all(|at| is_by_a_window(&laying, *at));
        let odd: Vec<_> = told.symmetric_difference(&expected).filter(|(corners, _)| !shutter(corners)).collect();
        assert!(odd.is_empty(), "mirrored {mirror_x}, turn {turn}: {} lie elsewhere, {:?}", odd.len(), odd.first());
        assert_eq!(seen.bared.len(), first.bared.len(), "mirrored {mirror_x}, turn {turn}");
    }
}

/// The same triangle, seen from the same side, told from its least corner on.
fn from_the_least(mut corners: [Point; 3]) -> [Point; 3] {
    let least = (0..3).min_by_key(|&n| corners[n]).expect("three corners");
    corners.rotate_left(least);
    corners
}

/// Whether the point lies where shutters hang: just out from a wall. Which windows
/// have them goes by the house's place.
fn is_by_a_window(laying: &Laying<'_>, [x, _, z]: Point) -> bool {
    let (w, d) = laying.size();
    let (w, d) = if laying.placed.turn % 2 == 1 { (d, w) } else { (w, d) };
    let [ox, _, oz] = laying.placed.origin;
    let out = |at: i32, low: i32, long: i32| (low * VOXEL - at).max(at - (low + long) * VOXEL);
    (1..=10).contains(&out(x, ox, w).max(out(z, oz, d)))
}

/// A triangle in the world, with the piece that hides it.
type Hideable = (Drawn, Option<u32>);

/// What one chunk draws of a house, as told by the pieces that lie in it: each one's number in the variant, and its
/// triangles.
struct Share {
    pos: ChunkPos,
    pieces: Vec<(usize, Vec<Hideable>)>,
}

/// The shares of every chunk that draws of `placed`, of the pieces that this one house wears.
fn shares(site: &mut Site<'_>, placed: &PlacedBuilding, variant: &Variant) -> Vec<Share> {
    let laying = Laying { placed };
    let of = |pos: ChunkPos, seen: &Seen| {
        let drawn: BTreeSet<Seat> = seen.drawn.iter().map(|&(corners, reach)| (corners, reach as u32)).collect();
        let mut pieces = Vec::new();
        for (n, piece) in variant.pieces.iter().enumerate() {
            let [x, y, z] = laying.cell(piece.home);
            if VoxelPos::new(x, y, z).chunk() != pos {
                continue;
            }
            let seats: Vec<_> = variant
                .triangles_of(piece)
                .iter()
                .map(|triangle| {
                    let [a, b, c] = triangle.corners.map(|corner| {
                        let laid = laying.point(corner);
                        [0, 1, 2].map(|axis| laid[axis] + placed.origin[axis] * VOXEL)
                    });
                    let corners = if placed.mirror_x { [a, c, b] } else { [a, b, c] };
                    ((corners, triangle.reach), triangle.hidden_by)
                })
                .collect();
            // Which shutters a house has goes by its place, and is seen on it whole.
            if piece.odds == ALWAYS || drawn.contains(&(seats[0].0.0, seats[0].0.1 as u32)) {
                pieces.push((n, seats));
            }
        }
        pieces
    };
    let mut out = Vec::new();
    for pos in chunks_round(placed) {
        let mut seen = Seen::default();
        site.look(placed, &[], pos, &mut seen);
        let pieces = of(pos, &seen);
        if !pieces.is_empty() {
            out.push(Share { pos, pieces });
        }
    }
    out
}

/// What is left of `share` with the blocks at `broken`, as the plan has them, gone: each piece that hangs on none of
/// them, whole but for the ends that a piece still there hides, and the faces its panes bare.
fn left_of(share: &Share, variant: &Variant, laying: &Laying<'_>, broken: &BTreeSet<Cell>) -> Seen {
    let stands = |piece: &Piece| !variant.needs_of(piece).iter().any(|need| broken.contains(need));
    let mut out = Seen::default();
    for (n, seats) in &share.pieces {
        let piece = &variant.pieces[*n];
        if !stands(piece) {
            continue;
        }
        let shown = seats.iter().filter(|(_, behind)| !behind.is_some_and(|n| stands(&variant.pieces[n as usize])));
        out.drawn.extend(shown.map(|&(seat, _)| seat));
        if piece.is_pane {
            let [a, b, c] = seats[0].0.0;
            let across = [0, 2].into_iter().find(|&axis| a[axis] == b[axis] && b[axis] == c[axis]);
            out.bared.insert((laying.cell(piece.home), across.expect("a pane is upright")));
        }
        out.centres
            .extend(seats.iter().any(|((_, reach), _)| *reach == Reach::PastFine).then(|| laying.cell(piece.centre)));
    }
    out
}

/// The blocks of `placed`, in its plan.
fn blocks_of(site: &Site<'_>, placed: &PlacedBuilding) -> Vec<Cell> {
    let past = i32::from(placed.overhang) + 4;
    let (w, d) = (i32::from(placed.stretched_w), i32::from(placed.stretched_d));
    let cells = (0..i32::from(placed.roof_max_y))
        .flat_map(|y| (-past..d + past).flat_map(move |z| (-past..w + past).map(move |x| [x, y, z])));
    cells.filter(|&cell| site.word(placed, Laying { placed }.cell(cell)) != 0).collect()
}

#[test]
fn a_broken_slant_takes_what_hangs_on_it_and_no_more() {
    break_each(true);
}

#[test]
fn a_broken_wall_post_or_glass_takes_what_hangs_on_it_and_no_more() {
    break_each(false);
}

/// Every block that something hangs on, of the slants or of the others, is broken by itself, and then at once all that
/// a chunk's trim does not hang on, by an edit of the blocks as laid. Every chunk draws just what the rules leave it,
/// triangle for triangle, and with the block put back what it did.
fn break_each(slants: bool) {
    let set = slate_set();
    let mut site = Site::new(&set);
    let placed = site.place(false, 0, [-6, -4, -10]);
    let (variant, laying) = (site.trim.variant(&placed).expect("trimmed").clone(), Laying { placed: &placed });
    let needs: BTreeSet<Cell> = variant.needs.iter().copied().collect();
    let bare: Vec<Cell> = blocks_of(&site, &placed).into_iter().filter(|cell| !needs.contains(cell)).collect();
    assert!(needs.len() > 200 && bare.len() > 200, "{} blocks bear trim and {} none", needs.len(), bare.len());
    let broken: BTreeSet<Cell> =
        needs.iter().copied().filter(|&need| (site.letter(&placed, need) == 'S') == slants).collect();
    let mut met = BTreeSet::new();
    for share in shares(&mut site, &placed, &variant) {
        site.lay(&placed, &[], share.pos);
        let whole = left_of(&share, &variant, &laying, &BTreeSet::new());
        assert_eq!(site.drawn(&placed, share.pos), whole, "whole, in {:?}", share.pos);
        // What a piece hangs on, and what the pieces that hide its ends do.
        let hiding = share.pieces.iter().flat_map(|(_, seats)| seats).filter_map(|&(_, behind)| behind);
        let pieces = share.pieces.iter().map(|&(n, _)| n).chain(hiding.map(|n| n as usize));
        let near: BTreeSet<Cell> = pieces.flat_map(|n| variant.needs_of(&variant.pieces[n]).iter().copied()).collect();
        for &need in near.intersection(&broken) {
            let before = site.edit(&[(laying.cell(need), 0)]);
            let left = left_of(&share, &variant, &laying, &BTreeSet::from([need]));
            assert_eq!(site.drawn(&placed, share.pos), left, "{need:?} broken, in {:?}", share.pos);
            site.edit(&before);
        }
        assert_eq!(site.drawn(&placed, share.pos), whole, "all put back, in {:?}", share.pos);
        // The others that bear trim, of another chunk's, and those that bear none.
        let others: Vec<_> = bare.iter().chain(needs.difference(&near)).map(|&cell| (laying.cell(cell), 0)).collect();
        site.edit(&others);
        assert_eq!(site.drawn(&placed, share.pos), whole, "the rest broken, in {:?}", share.pos);
        met.extend(near.intersection(&broken).copied());
    }
    assert_eq!(met, broken, "every such block was broken");
}

/// The same with many blocks broken at once, of a house turned and mirrored.
#[test]
fn many_blocks_broken_at_once_take_just_what_hangs_on_them() {
    let set = slate_set();
    let mut site = Site::new(&set);
    let placed = site.place(true, 1, [-6, -4, -10]);
    let (variant, laying) = (site.trim.variant(&placed).expect("trimmed").clone(), Laying { placed: &placed });
    let blocks = blocks_of(&site, &placed);
    // From one block in two hundred to one in three.
    let sets = [200, 100, 50, 25, 12, 6, 3].map(|of| {
        let is_broken = |cell: &&Cell| Chances::of([cell[0] + of * 64, cell[1], cell[2]]).between(1, of) == 1;
        blocks.iter().filter(is_broken).copied().collect::<BTreeSet<_>>()
    });
    let mut gone = [0; 7];
    for share in shares(&mut site, &placed, &variant) {
        site.lay(&placed, &[], share.pos);
        let whole = left_of(&share, &variant, &laying, &BTreeSet::new());
        for (gone, broken) in gone.iter_mut().zip(&sets) {
            let before = site.edit(&broken.iter().map(|&cell| (laying.cell(cell), 0)).collect::<Vec<_>>());
            let left = left_of(&share, &variant, &laying, broken);
            assert_eq!(site.drawn(&placed, share.pos), left, "{} broken, in {:?}", broken.len(), share.pos);
            *gone += whole.drawn.len().abs_diff(left.drawn.len());
            site.edit(&before);
        }
        assert_eq!(site.drawn(&placed, share.pos), whole, "all put back, in {:?}", share.pos);
    }
    assert!(gone[0] > 0 && gone.is_sorted(), "{gone:?} triangles went");
}

/// A block of the same kind laid another way than the plan has it, as whoever builds there may, is not the plan's.
#[test]
fn the_same_block_laid_another_way_bears_nothing() {
    let set = slate_set();
    let mut site = Site::new(&set);
    let placed = site.place(false, 0, [-6, -4, -10]);
    let (variant, laying) = (site.trim.variant(&placed).expect("trimmed").clone(), Laying { placed: &placed });
    let mut changed = BTreeMap::new();
    for share in shares(&mut site, &placed, &variant) {
        site.lay(&placed, &[], share.pos);
        let whole = site.drawn(&placed, share.pos);
        let needs = share.pieces.iter().flat_map(|&(n, _)| variant.needs_of(&variant.pieces[n]).iter().copied());
        for need in needs.collect::<BTreeSet<_>>().into_iter().step_by(5) {
            let at = laying.cell(need);
            let planned = Voxel::from_bits(site.word(&placed, at)).expect("a word");
            let mode = match planned.mode() {
                RampMode::Faced(way) => RampMode::Faced(Facing::of_turns((way.turns() + 1) % 4).expect("a quarter")),
                RampMode::Off => RampMode::Default,
                _ => RampMode::Off,
            };
            let other = Voxel::new(planned.block(), mode).expect("a word");
            if !other.legal(&site.table, true) {
                continue;
            }
            *changed.entry(site.letter(&placed, need)).or_insert(0) += 1;
            let before = site.edit(&[(at, other.bits())]);
            let left = left_of(&share, &variant, &laying, &BTreeSet::from([need]));
            assert_eq!(site.drawn(&placed, share.pos), left, "{planned:?} as {other:?} at {need:?}");
            site.edit(&before);
        }
        assert_eq!(site.drawn(&placed, share.pos), whole, "all put back, in {:?}", share.pos);
    }
    assert_eq!(changed.keys().copied().collect::<String>(), "GSW", "glass, slants and walls: {changed:?}");
}

/// What hangs on what is the design's table (§6): a slant (S), a pane's glass (G), a post (P), or a whole block of the
/// wall or the chimney (W), any number of which count as one.
#[test]
fn each_kind_of_piece_hangs_on_what_the_design_says() {
    let set = slate_set();
    let site = Site::new(&set);
    let placed = site.place(false, 0, [0; 3]);
    let variant = site.trim.variant(&placed).expect("trimmed");
    let mut table: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for piece in &variant.pieces {
        let needs = variant.needs_of(piece);
        let mut letters: Vec<char> = needs.iter().map(|&need| site.letter(&placed, need)).collect();
        if letters.iter().all(|&letter| letter == 'W') {
            letters.truncate(1);
        }
        let first = &variant.triangles_of(piece)[0];
        let kind = match (first.paint, needs) {
            (Paint::Mended, _) => format!("{:?}", Paint::Tin),
            (paint, _) => format!("{paint:?} {:?}", first.reach),
        };
        table.entry(kind).or_default().insert(letters.into_iter().collect());
        // Close by all of them; a porch's roof goes from the wall to over the posts, a beam from one to the next.
        let past = if matches!(first.paint, Paint::Tin | Paint::Mended | Paint::Timber) { 6 } else { 2 } * VOXEL;
        for need in needs {
            let is_near = variant.triangles_of(piece).iter().flat_map(|triangle| triangle.corners).any(|corner| {
                (0..3).all(|axis| (need[axis] * VOXEL - past..=(need[axis] + 1) * VOXEL + past).contains(&corner[axis]))
            });
            assert!(is_near, "{:?} at {:?} hangs on {need:?}", first.paint, piece.home);
        }
    }
    let told: Vec<(String, String)> =
        table.into_iter().map(|(kind, needs)| (kind, needs.into_iter().collect::<Vec<_>>().join(" "))).collect();
    let wanted = [
        ("Boards All", "S"),
        // The bars on both their panes, the outer frame on its pane and the wall; the jambs and the header on the wall.
        ("Frame Fine", "GG"),
        ("Frame Small", "GW W"),
        // The joints; at a gable's end, the pipe and its brackets go with the wall.
        ("Gutter Small", "SW W"),
        ("Gutter Wide", "S"),
        ("Pane Fine", "G"),
        ("Shutter All", "W"),
        ("Shutter Fine", "W"),
        // A slate, and a ridge's cap.
        ("Slate All", "S SS"),
        ("Stone All", "W"),
        ("Stone Small", "W"),
        ("Stone Wide", "W"),
        // A short post, and a length of beam.
        ("Timber All", "P PP"),
        // A brace, and a spar.
        ("Timber Fine", "P W"),
        ("Tin", "W"),
        ("Tin All", "W"),
        ("Under All", "S SS"),
    ];
    assert_eq!(told, wanted.map(|(kind, needs)| (kind.to_owned(), needs.to_owned())));
}

/// A gutter's length with the slant behind its middle block gone shows its two cut ends, one to the other.
#[test]
fn a_gutter_with_its_middle_out_shows_the_ends_beside_the_gap() {
    let set = slate_set();
    let mut site = Site::new(&set);
    let placed = site.place(false, 0, [0; 3]);
    let variant = site.trim.variant(&placed).expect("trimmed").clone();
    let mut lengths: BTreeMap<u32, Vec<&Piece>> = BTreeMap::new();
    for piece in &variant.pieces {
        let first = &variant.triangles_of(piece)[0];
        if first.paint == Paint::Gutter && first.reach == Reach::Wide {
            lengths.entry(piece.whole).or_default().push(piece);
        }
    }
    let told = |drawn: Vec<Drawn>| -> BTreeSet<Seat> {
        let of_a_gutter = drawn.into_iter().filter(|(_, reach)| *reach == Reach::Wide);
        of_a_gutter.map(|(corners, reach)| (corners, reach as u32)).collect()
    };
    let of_three: Vec<_> = lengths.into_values().filter(|pieces| pieces.len() == 3).collect();
    assert!(!of_three.is_empty());
    let whole = told(site.whole(&placed, &[]).drawn);
    for mut pieces in of_three {
        pieces.sort_by_key(|piece| piece.home);
        let run = (0..3).find(|&axis| pieces[0].home[axis] != pieces[2].home[axis]).expect("a run");
        let middle = pieces[1].home;
        let broken = told(site.whole(&placed, variant.needs_of(pieces[1])).drawn);
        let new: Vec<&Seat> = broken.difference(&whole).collect();
        let ends = [middle[run] * VOXEL, (middle[run] + 1) * VOXEL]
            .map(|at| new.iter().filter(|(corners, _)| corners.iter().all(|corner| corner[run] == at)).count());
        assert_eq!((new.len(), ends), (4, [2, 2]), "at {middle:?}: {new:?}");
        let within = |(corners, _): &&Seat| {
            corners.iter().all(|corner| (middle[run] * VOXEL..=(middle[run] + 1) * VOXEL).contains(&corner[run]))
        };
        let gutters = variant.triangles_of(pieces[1]).iter().filter(|triangle| triangle.hidden_by.is_none()).count();
        assert!(whole.difference(&broken).filter(within).count() >= gutters, "its own length is gone");
    }
}

/// The crack on a block shows on the slate or the pane that hangs on it alone, up to the block's own sides, on both
/// sides of a chunk's corner; a ridge's cap, which hangs on two, shows neither's. The shader looks a triangle's stage
/// up in the grid of the chunk that draws it, at the voxel that draws it.
#[test]
fn a_damaged_block_s_cracks_show_on_its_slate_or_pane_alone_over_a_chunk_s_corner() {
    let set = slate_set();
    let mut site = Site::new(&set);
    let placed = site.place(false, 0, [-6, -4, -6]);
    let (variant, laying) = (site.trim.variant(&placed).expect("trimmed").clone(), Laying { placed: &placed });
    let chunk = |[x, y, z]: Cell| VoxelPos::new(x, y, z).chunk();
    let mut cracked: BTreeMap<Cell, usize> = BTreeMap::new();
    for pos in chunks_round(&placed) {
        site.lay(&placed, &[], pos);
        let Some(near) = site.trim.near(&placed, pos) else { continue };
        near.draw(&site.library, &site.volume, &site.table, &mut Bared::default(), |quad| {
            let triangle = TrimTriangle::unpack(quad);
            if triangle.is_cracked {
                let low = [pos.x, pos.y, pos.z].map(|at| at << SHIFT);
                *cracked.entry([0, 1, 2].map(|i| low[i] + i32::from(triangle.cell[i]))).or_default() += 1;
            }
        });
    }
    let (mut expected, mut caps) = (BTreeMap::new(), 0);
    let mut things: BTreeMap<u32, BTreeSet<ChunkPos>> = BTreeMap::new();
    for piece in &variant.pieces {
        let (first, needs) = (&variant.triangles_of(piece)[0], variant.needs_of(piece));
        let is_slate = first.paint == Paint::Slate && needs.len() == 1;
        caps += usize::from(first.paint == Paint::Slate && needs.len() == 2);
        assert_eq!(piece.is_cracked, is_slate || piece.is_pane, "{:?} at {:?}", first.paint, piece.home);
        if piece.is_cracked {
            assert_eq!(needs, [piece.home], "drawn from the block it lies on");
            let is_shown = |triangle: &&Triangle| triangle.hidden_by.is_none();
            let at = laying.cell(piece.home);
            let shown = variant.triangles_of(piece).iter().filter(is_shown).count();
            assert!(expected.insert(at, shown).is_none(), "one slate or pane to a block");
            things.entry(piece.whole).or_default().insert(chunk(at));
        }
    }
    assert_eq!(cracked, expected, "each block's own triangles, and no cap's");
    assert!(caps > 5, "{caps} lengths of cap");
    let split = |is_window: bool| {
        let is_split = |(whole, chunks): &(&u32, &BTreeSet<ChunkPos>)| {
            chunks.len() > 1 && variant.pieces.iter().any(|piece| piece.whole == **whole && piece.is_pane == is_window)
        };
        things.iter().filter(is_split).count()
    };
    assert!(
        split(false) > 0 && split(true) > 0,
        "{} slates and {} windows lie in two chunks",
        split(false),
        split(true)
    );
}

/// Panes are known by their role. A look may give another role the same block, and its blocks are walls then.
#[test]
fn a_block_that_only_shares_the_panes_kind_in_one_look_is_no_pane() {
    let set = slate_set();
    let mut buildings = set.buildings().clone();
    let house = slate_house(&mut buildings);
    let role = house.trim.as_ref().and_then(|trim| trim.windows.clone()).expect("panes");
    assert!(house.looks.len() > 1, "a look where the two differ");
    let first = house.looks.values_mut().next().expect("a look");
    let wall = first.blocks["outer"].clone();
    first.blocks.insert(role, wall);
    let site = Site::new(&set);
    let library = CompiledLibrary::compile(&buildings, set.blocks());
    let trim = TrimLibrary::try_compile(&buildings, set.blocks(), &library, usize::MAX).expect("it fits");
    let placed = site.place(false, 0, [0; 3]);
    let panes = |trim: &TrimLibrary| -> BTreeSet<Cell> {
        let variant = trim.variant(&placed).expect("trimmed");
        variant.pieces.iter().filter(|piece| piece.is_pane).map(|piece| piece.home).collect()
    };
    assert!(!panes(&site.trim).is_empty());
    assert_eq!(panes(&trim), panes(&site.trim));
}

#[test]
fn the_colours_list_counts_in_the_trim_s_bytes() {
    let library = TrimLibrary { variants: Vec::new(), colours: vec![Vec::new(); 5] };
    assert_eq!(library.memory_bytes(), 5 * size_of::<Vec<[u8; Paint::COUNT]>>());
}

#[test]
fn a_window_s_panes_stand_in_their_openings_in_place_of_the_glass() {
    let set = slate_set();
    let site = Site::new(&set);
    let placed = site.place(false, 0, [0; 3]);
    let look = set.buildings().plans[HOUSE].looks.values().next().expect("a look");
    let glass = set.blocks().id(&look.blocks["window"]).expect("the look's glass");
    let (w, d) = (i32::from(placed.stretched_w), i32::from(placed.stretched_d));
    let mut outer = BTreeSet::new();
    for y in 0..i32::from(placed.roof_max_y) {
        for (x, z) in (0..d).flat_map(|z| (0..w).map(move |x| (x, z))) {
            let is_edge = x == 0 || z == 0 || x == w - 1 || z == d - 1;
            let block = site.library.sample_voxel(&placed, x, y, z, i32::MIN / 2).map(Voxel::block);
            if is_edge && block == Some(glass) {
                outer.insert([x, y, z]);
            }
        }
    }
    let variant = site.trim.variant(&placed).expect("trimmed");
    let panes: BTreeSet<Cell> = variant.pieces.iter().filter(|piece| piece.is_pane).map(|piece| piece.home).collect();
    assert_eq!(panes, outer, "a pane for each block of glass in the outer walls");
    for piece in variant.pieces.iter().filter(|piece| piece.is_pane) {
        // It is drawn once near by and once from afar, in the bars' share of light.
        let drawn = |reach: Reach| {
            let of = variant.triangles_of(piece).iter().filter(move |triangle| triangle.reach == reach);
            of.map(|triangle| triangle.corners).collect::<Vec<_>>()
        };
        assert!(drawn(Reach::Fine).len() == 2 && drawn(Reach::Fine) == drawn(Reach::PastFine));
        for corner in variant.triangles_of(piece).iter().flat_map(|triangle| triangle.corners) {
            let is_in = (0..3).all(|axis| (0..=VOXEL).contains(&(corner[axis] - piece.home[axis] * VOXEL)));
            assert!(is_in, "a pane of {:?} reaches {corner:?}", piece.home);
        }
    }
}

#[test]
fn no_face_of_the_glass_is_left_where_a_pane_stands() {
    let set = slate_set();
    let mut site = Site::new(&set);
    let placed = site.place(false, 0, [-6, -4, -10]);
    let look = set.buildings().plans[HOUSE].looks.values().next().expect("a look");
    let glass = set.blocks().id(&look.blocks["window"]).expect("the look's glass");
    let mut quads = Vec::with_capacity(MAX_QUADS);
    let (mut before, mut after) = ([0; 6], [0; 6]);
    for pos in chunks_round(&placed) {
        site.lay(&placed, &[], pos);
        site.volume.flood(&site.table);
        Mesher::new().mesh(&site.volume, &Slopes::default(), &mut quads);
        let mut bared = Bared::default();
        if let Some(near) = site.trim.near(&placed, pos) {
            near.draw(&site.library, &site.volume, &site.table, &mut bared, |_| ());
        }
        for &quad in quads.iter().filter(|quad| quad.block() == glass) {
            before[quad.face()] += 1;
            after[quad.face()] += usize::from(!bared.hides(quad));
        }
    }
    assert!([0, 1, 4, 5].into_iter().all(|face| before[face] > 0), "windows on every side: {before:?}");
    assert_eq!(after, [0; 6], "of {before:?}");
}

#[test]
fn a_gable_s_overhang_shows_no_block_from_the_side_near_by_or_from_afar() {
    let set = slate_set();
    let mut site = Site::new(&set);
    let placed = site.place(false, 0, [0; 3]);
    let near: Vec<_> = site.whole(&placed, &[]).drawn.into_iter().map(|(corners, _)| corners).collect();
    let mut afar = Vec::new();
    for pos in chunks_round(&placed) {
        site.lay(&placed, &[], pos);
        afar.extend(site.drawn_afar(&placed, pos).0.into_iter().map(|laid| laid.corners));
    }
    for drawn in [near, afar] {
        hides_the_overhang(&site, &placed, &drawn);
    }
}

fn hides_the_overhang(site: &Site<'_>, placed: &PlacedBuilding, drawn: &[[Point; 3]]) {
    let mut looked = 0;
    for (x, way) in [(-1, 1), (i32::from(placed.stretched_w), -1)] {
        let stands =
            |y, z| site.library.sample_voxel(placed, x, y, z, i32::MIN / 2).is_some_and(|word| word.bits() != 0);
        let cells = (0..i32::from(placed.roof_max_y))
            .flat_map(|y| (-2..i32::from(placed.stretched_d) + 2).map(move |z| (y, z)));
        for (y, z) in cells.filter(|&(y, z)| stands(y, z) && !stands(y - 1, z)) {
            for at in [2, VOXEL / 2, VOXEL - 2] {
                // Just under the block, looked at along the ridge from out in the open.
                let point = [y * VOXEL - 1, z * VOXEL + at];
                let is_hidden = drawn.iter().any(|corners| {
                    let is_out = corners
                        .iter()
                        .all(|corner| if way > 0 { corner[0] < x * VOXEL } else { corner[0] > (x + 1) * VOXEL });
                    is_out && covers(corners.map(|[_, y, z]| [y, z]), point, way)
                });
                assert!(is_hidden, "the underside of [{x}, {y}, {z}] shows {at} along");
                looked += 1;
            }
        }
    }
    assert!(looked > 60, "{looked} places looked at");
}

/// Whether the triangle, seen along `way` of the axis left out, lies over `point` with its face to the eye.
fn covers([a, b, c]: [[i32; 2]; 3], point: [i32; 2], way: i32) -> bool {
    let turn = |a: [i32; 2], b: [i32; 2], c: [i32; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    turn(a, b, c) * way < 0 && [(a, b), (b, c), (c, a)].into_iter().all(|(a, b)| turn(a, b, point) * way <= 0)
}

#[test]
fn a_porch_s_roof_clears_who_walks_under_it_and_the_eave_over_it() {
    let set = slate_set();
    let mut site = Site::new(&set);
    let placed = site.place(false, 0, [0; 3]);
    let variant = site.trim.variant(&placed).expect("trimmed").clone();
    let deck = site.library.outwork_areas(&placed).deck.expect("a deck");
    let heights = |paint: Paint| {
        let of = variant.triangles.iter().filter(move |triangle| triangle.paint == paint);
        let ys: Vec<i32> = of.flat_map(|triangle| triangle.corners).map(|corner| corner[1]).collect();
        (*ys.iter().min().expect("some"), *ys.iter().max().expect("some"))
    };
    // A player of 1.8 m on a step half a metre over the deck, and the boards under the eave.
    let (tin, eave) = (heights(Paint::Tin), heights(Paint::Under));
    assert!(tin.0 * 10 >= 23 * 2 * VOXEL && tin.1 < eave.0, "tin at {tin:?}, the eave at {eave:?}");
    // Each spar ends at the outer face of the wall it hangs on, within a 64th of a block, and in its row of blocks.
    let spars = variant.pieces.iter().filter(|piece| {
        let triangle = &variant.triangles_of(piece)[0];
        let is_of_the_wall = !deck.contains([variant.needs_of(piece)[0][0], variant.needs_of(piece)[0][2]]);
        triangle.paint == Paint::Timber && triangle.reach == Reach::Fine && is_of_the_wall
    });
    let gaps: Vec<i32> = spars
        .map(|spar| {
            let wall = variant.needs_of(spar)[0];
            let corners = variant.triangles_of(spar).iter().flat_map(|triangle| triangle.corners);
            let gap = |axis: usize, at: i32| (wall[axis] * VOXEL - at).max(at - (wall[axis] + 1) * VOXEL).max(0);
            corners
                .map(|corner| (0..3).map(|axis| gap(axis, corner[axis])).max().expect("axes"))
                .min()
                .expect("corners")
        })
        .collect();
    assert!(gaps.len() == 3 && gaps.iter().all(|&gap| gap <= 1), "{gaps:?}");
    // One post's block gone takes the beam to its neighbours, and leaves the tin and the other posts.
    let is_post = |[x, y, z]: Cell| {
        y == 3 && deck.contains([x, z]) && site.trim.variant(&placed).is_some_and(|own| own.needs.contains(&[x, y, z]))
    };
    let posts: Vec<Cell> =
        variant.needs.iter().copied().filter(|&cell| is_post(cell)).collect::<BTreeSet<_>>().into_iter().collect();
    assert_eq!(posts.len(), 3, "{posts:?}");
    let whole = site.whole(&placed, &[]).drawn.len();
    let gone = posts.iter().map(|&post| whole - site.whole(&placed, &[post]).drawn.len()).collect::<Vec<_>>();
    assert!(gone[1] > gone[0].max(gone[2]) && gone[0].min(gone[2]) > 8, "{gone:?} triangles went with each post");
}

#[test]
fn a_box_shows_its_outer_sides() {
    let set = slate_set();
    let site = Site::new(&set);
    let placed = site.place(false, 0, [0; 3]);
    let variant = site.trim.variant(&placed).expect("trimmed");
    let mut boxes = [0; Paint::COUNT];
    for piece in &variant.pieces {
        let triangles = variant.triangles_of(piece);
        let paint = triangles[0].paint;
        let is_box =
            matches!(paint, Paint::Timber | Paint::Frame | Paint::Stone | Paint::Gutter) && triangles.len() <= 10;
        if !is_box {
            continue;
        }
        let corners: BTreeSet<Point> = triangles.iter().flat_map(|triangle| triangle.corners).collect();
        let count = i32::try_from(corners.len()).expect("a few");
        let sum = |axis: usize| corners.iter().map(|corner| corner[axis]).sum::<i32>();
        for [a, b, c] in triangles.iter().map(|triangle| triangle.corners) {
            let [ab, ac] = [b, c].map(|to| [0, 1, 2].map(|axis| to[axis] - a[axis]));
            let across = |i: usize, k: usize| ab[i] * ac[k] - ab[k] * ac[i];
            let normal = [across(1, 2), across(2, 0), across(0, 1)];
            let out: i32 =
                (0..3).map(|axis| normal[axis].signum() * (a[axis] * count - sum(axis)) * normal[axis].abs()).sum();
            assert!(out > 0, "{:?} faces into the piece at {:?}", [a, b, c], piece.home);
        }
        boxes[paint as usize] += 1;
    }
    let of = |paint: Paint| boxes[paint as usize];
    // The posts, spars, braces and beam of the porch, the pipe's lengths, the copings, sills and lintels, and the frames and jambs.
    assert!(
        of(Paint::Timber) == 11 && of(Paint::Gutter) >= 4 && of(Paint::Stone) > 10 && of(Paint::Frame) > 40,
        "{boxes:?}"
    );
}

/// Its panes, bars, frame, sill, lintel and shutters each go at a distance of their kind, told from one voxel, in
/// whatever chunks they lie.
#[test]
fn a_window_changes_whole_as_one_walks_up_to_it() {
    let set = slate_set();
    let mut site = Site::new(&set);
    for (mirror_x, turn) in [(false, 0), (true, 1)] {
        let placed = site.place(mirror_x, turn, [-6, -4, -10]);
        let variant = site.trim.variant(&placed).expect("trimmed");
        let windows: BTreeSet<u32> =
            variant.pieces.iter().filter(|piece| piece.is_pane).map(|piece| piece.whole).collect();
        let centres: BTreeSet<(u32, Cell)> = variant
            .pieces
            .iter()
            .filter(|piece| windows.contains(&piece.whole))
            .map(|piece| (piece.whole, Laying { placed: &placed }.cell(piece.centre)))
            .collect();
        assert!(windows.len() > 3 && centres.len() == windows.len(), "{centres:?}");
        assert_eq!(site.whole(&placed, &[]).centres, centres.into_iter().map(|(_, centre)| centre).collect());
    }
}

#[test]
fn nothing_reaches_far_into_a_doorway() {
    let set = slate_set();
    let site = Site::new(&set);
    let placed = site.place(false, 0, [0; 3]);
    let variant = site.trim.variant(&placed).expect("trimmed");
    let is_open = |cell: Cell| {
        site.library.sample_voxel(&placed, cell[0], cell[1], cell[2], i32::MIN / 2) == Some(Voxel::CLEARED)
    };
    let (w, d) = (i32::from(placed.stretched_w), i32::from(placed.stretched_d));
    let mut doorways = 0;
    for z in 0..d {
        for (x, y) in (0..w).flat_map(|x| (0..4).map(move |y| (x, y))) {
            let across = if z == 0 || z == d - 1 { 0 } else { 2 };
            let is_edge = x == 0 || z == 0 || x == w - 1 || z == d - 1;
            if !is_edge || !is_open([x, y, z]) {
                continue;
            }
            doorways += 1;
            // A box a 64th of a block smaller, as deep as the wall and a hand more.
            let (mut low, mut high) = ([x, y, z].map(|at| at * VOXEL + 1), [x, y, z].map(|at| (at + 1) * VOXEL - 1));
            low[2 - across] -= 12;
            high[2 - across] += 12;
            for triangle in &variant.triangles {
                let is_apart = (0..3).any(|axis| {
                    let ats = triangle.corners.map(|corner| corner[axis]);
                    ats.iter().all(|&at| at <= low[axis]) || ats.iter().all(|&at| at >= high[axis])
                });
                assert!(is_apart, "{triangle:?} hangs in the doorway at {:?}", [x, y, z]);
            }
        }
    }
    assert_eq!(doorways, 16, "two doorways, each two wide and four high");
}

#[test]
fn trim_a_page_or_a_mesh_job_could_not_hold_is_refused() {
    let set = slate_set();
    let site = Site::new(&set);
    let placed = site.place(false, 0, [0; 3]);
    let variant = site.trim.variant(&placed).expect("trimmed");
    assert_eq!(variant.check(&placed), Ok(()));
    // The most a chunk may get is what a count over every place on the grid finds.
    let of = |piece: &Piece| variant.triangles_of(piece).len();
    let mut most = 0;
    for corner in (0..EDGE.pow(3)).map(|n| [n % EDGE, n / EDGE % EDGE, n / EDGE / EDGE].map(|at| at as i32)) {
        let mut chunks: BTreeMap<Cell, usize> = BTreeMap::new();
        for piece in &variant.pieces {
            let chunk = [0, 1, 2].map(|axis| (piece.home[axis] + corner[axis]).div_euclid(EDGE as i32));
            *chunks.entry(chunk).or_default() += of(piece);
        }
        most = chunks.into_values().fold(most, usize::max);
    }
    assert_eq!(variant.most_in_a_chunk(), most);
    assert!((3000..=MAX_PLAN_TRIM).contains(&most), "{most}");

    let mut crowded = variant.clone();
    while crowded.most_in_a_chunk() <= MAX_PLAN_TRIM {
        crowded.pieces.extend_from_within(..);
    }
    assert!(matches!(crowded.check(&placed), Err(TrimRefusal::Crowded(_))));
    let mut long = variant.clone();
    long.triangles[0].corners[0][0] += 3 * VOXEL + 1;
    long.triangles[0].corners[1][0] -= 3 * VOXEL + 1;
    assert_eq!(long.check(&placed), Err(TrimRefusal::Long(long.pieces[0].home)));
    let mut narrow = placed;
    narrow.stretched_d = 8;
    assert_eq!(variant.check(&narrow), Err(TrimRefusal::Narrow(8)));
}

#[test]
fn a_chunk_of_air_draws_its_trim_in_the_light_of_the_next() {
    let set = slate_set();
    let mut site = Site::new(&set);
    let plain = site.place(false, 0, [0; 3]);
    let (low, high) = (plain.bounds_min(), plain.bounds_max());
    let span = |axis: usize| low[axis] - 2..high[axis] + 2;
    let voxels = span(0).flat_map(|x| span(1).flat_map(move |y| span(2).map(move |z| [x, y, z])));
    let solid: Vec<Cell> = voxels
        .filter(|&[x, y, z]| {
            let word = site.library.sample_voxel(&plain, x, y, z, i32::MIN / 2);
            word.is_some_and(|word| word.block() != AIR)
        })
        .collect();
    let homes: Vec<Cell> = site.trim.variant(&plain).expect("trimmed").pieces.iter().map(|piece| piece.home).collect();
    // Stood so that a chunk ends at the wall and under the eave's blocks, it has only the eave's boards.
    let chunk_of = |[x, y, z]: Cell, origin: Cell| VoxelPos::new(x + origin[0], y + origin[1], z + origin[2]).chunk();
    let origins = (0..8).flat_map(|y| [[0, 2 * y, 0], [0, 2 * y, 2]]);
    let (origin, home) = origins
        .into_iter()
        .find_map(|origin| {
            let filled: Vec<ChunkPos> = solid.iter().map(|&cell| chunk_of(cell, origin)).collect();
            let bare = homes.iter().filter(|&&home| home[0] == 0 && !filled.contains(&chunk_of(home, origin)));
            bare.min().map(|home| (origin, [0, 1, 2].map(|axis| home[axis] + origin[axis])))
        })
        .expect("a chunk of air with trim");
    let placed = site.place(false, 0, origin);
    let pos = VoxelPos::new(home[0], home[1], home[2]).chunk();
    let lamp = (0..site.table.kinds as MorkBlockId).find(|&id| site.table.emission(id) == 14);
    let lamp = Voxel::bare(lamp.expect("a lamp")).expect("a cube").bits();
    let mut levels = |lamp_at: Cell| {
        site.lay(&placed, &[], pos);
        let chunk = VoxelPos::new(lamp_at[0], lamp_at[1], lamp_at[2]).chunk();
        let n = (0..NEIGHBOURS)
            .find(|&n| neighbour_offset(n) == [chunk.x - pos.x, chunk.y - pos.y, chunk.z - pos.z])
            .expect("beside the chunk");
        let at = lamp_at.map(|at| (at & (EDGE as i32 - 1)) as usize);
        let words = (0..EDGE.pow(3)).map(|i| if local_xyz(i) == (at[0], at[1], at[2]) { lamp } else { 0 });
        site.volume.lay(n, words, &site.table);
        site.volume.flood(&site.table);
        let near = site.trim.near(&placed, pos).expect("the boards");
        let mut out = Vec::new();
        near.draw(&site.library, &site.volume, &site.table, &mut Bared::default(), |quad| {
            out.push(TrimTriangle::unpack(quad).light & 15);
        });
        out
    };
    // As far off as light goes, past the chunk's side, and a voxel further.
    let [near, far] = [13, 16].map(|off| levels([home[0] - off, home[1], home[2]]));
    assert!(near.len() > 20 && near.iter().any(|&level| level > 0), "{near:?}");
    assert!(far.iter().all(|&level| level == 0), "{far:?}");
}

#[test]
fn a_look_without_a_colour_for_the_trim_or_a_block_for_its_panes_is_refused() {
    let named = refused(|buildings| {
        let look = slate_house(buildings).looks.values_mut().next().expect("a look");
        look.trim.as_mut().expect("its colours").shutter = "no such colour".to_owned();
    });
    assert_eq!(named, [("C11", "looks.trim".to_owned())]);
    let mut looks = 0;
    let paneless = refused(|buildings| {
        let house = slate_house(buildings);
        looks = house.looks.len();
        house.trim.as_mut().expect("its trim").windows = Some("no such role".to_owned());
    });
    assert_eq!(paneless, vec![("C11", "looks.trim".to_owned()); looks]);
    // A role that lays nothing, whose block no palette has in one look, would find its panes in every opening.
    let unknown = refused(|buildings| {
        let house = slate_house(buildings);
        house.trim.as_mut().expect("its trim").windows = Some("spare".to_owned());
        for (n, look) in house.looks.values_mut().enumerate() {
            let block = if n == 0 { "no.such:block".to_owned() } else { look.blocks["window"].clone() };
            look.blocks.insert("spare".to_owned(), block);
        }
    });
    let set = slate_set();
    let first = set.buildings().plans[HOUSE].looks.keys().next().expect("a look");
    assert_eq!(unknown, [("C02", format!("looks.{first}.blocks.spare"))]);
}

#[test]
fn what_a_house_wears_moves_the_full_identity_alone() {
    type Change<'a> = &'a dyn Fn(&mut BuildingsContent);
    let set = slate_set();
    let of = |change: Change| {
        let mut buildings = set.buildings().clone();
        change(&mut buildings);
        let (mut structural, mut tunable) = (IdentityHasher::new(), IdentityHasher::new());
        buildings.feed_structural(&mut structural);
        buildings.feed_tunable(&mut tunable);
        (structural.finish(), tunable.finish())
    };
    let base = of(&|_| {});
    let changes: [(&str, Change); 6] = [
        ("no trim", &|buildings| {
            let house = slate_house(buildings);
            house.trim = None;
            house.looks.values_mut().for_each(|look| look.trim = None);
        }),
        ("a roof without slates", &|buildings| slate_house(buildings).trim.as_mut().expect("trim").roof = false),
        ("no panes", &|buildings| slate_house(buildings).trim.as_mut().expect("trim").windows = None),
        ("doorways without boards", &|buildings| slate_house(buildings).trim.as_mut().expect("trim").doors = false),
        ("a look's other colour", &|buildings| {
            let look = slate_house(buildings).looks.values_mut().next().expect("a look").trim.as_mut().expect("trim");
            look.shutter = look.tin.clone();
        }),
        ("a colour's value", &|buildings| *buildings.trim_colours.values_mut().next().expect("a colour") = [1, 2, 3]),
    ];
    for (what, change) in changes {
        let (structural, tunable) = of(change);
        assert_eq!(structural, base.0, "{what} is tuning");
        assert_ne!(tunable, base.1, "{what} is content a peer shares");
    }
}
