//! The slate house's trim from afar: that each plate is drawn where its piece stands, in its own light and by one
//! triangle alone, that no joined one goes over a gap, that its panes stand for the glass, and how much it is.

use super::*;

/// A drawn triangle in the world, with its colour, its tone and its light.
pub(super) struct Laid {
    pub corners: [Point; 3],
    look: (u8, u8),
    light: u8,
}

impl Site<'_> {
    /// What the chunk at `pos` draws of `placed` from afar as the blocks are laid now.
    pub(super) fn drawn_afar(&self, placed: &PlacedBuilding, pos: ChunkPos) -> (Vec<Laid>, Bared) {
        let (mut out, mut bared) = (Vec::new(), Bared::default());
        let Some(near) = self.trim.near(placed, pos) else { return (out, bared) };
        let low = [pos.x, pos.y, pos.z].map(|at| at << SHIFT);
        near.draw_afar(&self.library, &self.volume, &self.table, &mut bared, |quad| {
            let triangle = TrimTriangle::unpack(quad);
            let place = |corner: [u16; 3]| {
                [0, 1, 2].map(|i| (low[i] + i32::from(triangle.cell[i])) * VOXEL + i32::from(corner[i]) - REACH)
            };
            out.push(Laid {
                corners: triangle.corners.map(place),
                look: (triangle.colour, triangle.tone),
                light: triangle.light,
            });
        });
        (out, bared)
    }
}

fn cross([a, b, c]: [Point; 3]) -> [i64; 3] {
    let [p, q] = [b, c].map(|to| [0, 1, 2].map(|i| i64::from(to[i] - a[i])));
    [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]]
}

fn dot(a: [i64; 3], b: [i64; 3]) -> i64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The area by a measure that adds up for triangles that face one way.
fn area(corners: [Point; 3]) -> i64 {
    cross(corners).map(i64::abs).into_iter().sum()
}

/// Whether `point`, in 64ths of the corners' unit, lies on the triangle, which is seen from the side `out`.
fn bears(corners: [Point; 3], point: Point, out: [i64; 3]) -> bool {
    let corners = corners.map(|corner| corner.map(|at| at * 64));
    let n = cross(corners);
    let to = [0, 1, 2].map(|i| i64::from(point[i] - corners[0][i]));
    let sides = [[0, 1], [1, 2], [2, 0]].map(|[a, b]| dot(cross([corners[a], corners[b], point]), n));
    dot(n, to) == 0 && dot(n, out) > 0 && sides.into_iter().all(|side| side >= 0)
}

/// Holds what the chunk at `pos` draws from afar, with the blocks at `broken` gone, to the plates of the pieces that
/// hang on none of them: each lies under one triangle in its look and its light, and nothing lies where one is gone.
/// How many triangles and plates that were.
fn judge(site: &Site<'_>, placed: &PlacedBuilding, pos: ChunkPos, broken: &BTreeSet<Cell>) -> [usize; 2] {
    let Some(near) = site.trim.near(placed, pos) else { return [0; 2] };
    let (drawn, _) = site.drawn_afar(placed, pos);
    let (mut areas, mut plates) = (0, 0);
    for plate in &near.variant.plates {
        let piece = &near.variant.pieces[plate.piece as usize];
        let home = near.laying.cell(piece.home);
        if !near.is_homed(home) || !piece.is_had(near.roll(piece)) {
            continue;
        }
        let stands = !near.variant.needs_of(piece).iter().any(|need| broken.contains(need));
        // The two halves of a joined one part elsewhere.
        let tones = plate.tones.map(|tone| (PLATE_TONE + tone).unsigned_abs());
        for (half, tone) in Plate::HALVES.into_iter().zip(plate.tones) {
            let corners = half.map(|corner| {
                let laid = near.laying.point(plate.corners[corner]);
                [0, 1, 2].map(|axis| laid[axis] + placed.origin[axis] * VOXEL)
            });
            let corners = if placed.mirror_x { [corners[0], corners[2], corners[1]] } else { corners };
            let own = near.triangle(half.map(|n| plate.corners[n]), home, plate.paint, PLATE_TONE + tone, plate.reach);
            let point = [0, 1, 2].map(|i| 29 * corners[0][i] + 22 * corners[1][i] + 13 * corners[2][i]);
            let over: Vec<&Laid> = drawn
                .iter()
                .filter(|laid| {
                    laid.look.0 == own.colour
                        && tones.contains(&laid.look.1)
                        && bears(laid.corners, point, cross(corners))
                })
                .collect();
            assert_eq!(over.len(), usize::from(stands), "{plate:?} at {home:?} of {pos:?}");
            if let [laid] = over[..] {
                assert_eq!(laid.light, light_on(&site.volume, home, &own), "the light on {plate:?} at {home:?}");
                areas += area(corners);
            }
        }
        plates += usize::from(stands);
    }
    let whole: i64 = drawn.iter().map(|laid| area(laid.corners)).sum();
    assert_eq!(whole, areas, "the area drawn in {pos:?}");
    [drawn.len(), plates]
}

/// However the house lies, whole and with ever more of its blocks broken, by day and with a lamp by its wall.
#[test]
fn from_afar_each_plate_shows_where_its_piece_stands_in_its_own_light() {
    let set = slate_set();
    let mut site = Site::new(&set);
    let lamp = (0..site.table.kinds as MorkBlockId).find(|&id| site.table.emission(id) == 14).expect("a lamp");
    let lamp = Voxel::bare(lamp).expect("a cube").bits();
    let mut lit_apart = 0;
    for (n, (mirror_x, turn)) in
        (0..).zip([false, true].into_iter().flat_map(|mirror| (0..4).map(move |turn| (mirror, turn))))
    {
        let placed = site.place(mirror_x, turn, [-6 - 2 * n, -4, -10 + 2 * n]);
        let blocks = blocks_of(&site, &placed);
        let laying = Laying { placed: &placed };
        let mut whole = 0;
        // None, and one block in fifty, twelve or three.
        for of in [0, [50, 12, 3][n as usize % 3]] {
            let is_broken =
                |cell: &&Cell| of > 0 && Chances::of([cell[0] + of * 64, cell[1], cell[2]]).between(1, of) == 1;
            let broken: BTreeSet<Cell> = blocks.iter().filter(is_broken).copied().collect();
            let gone: Vec<Cell> = broken.iter().map(|&cell| laying.cell(cell)).collect();
            let mut plates = 0;
            for pos in chunks_round(&placed) {
                if site.trim.near(&placed, pos).is_none() {
                    continue;
                }
                site.lay(&placed, &gone, pos);
                site.volume.flood(&site.table);
                let day = judge(&site, &placed, pos, &broken);
                site.edit(&[(laying.cell([2, 1, -3]), lamp)]);
                site.volume.flood(&site.table);
                let night = judge(&site, &placed, pos, &broken);
                plates += day[1];
                lit_apart += night[0] - day[0];
            }
            if of == 0 {
                whole = plates;
            }
            assert!(plates > 0 && (of == 0) == (plates == whole), "{plates} plates of {whole}, one in {of} broken");
        }
    }
    assert!(lit_apart > 100, "a lamp parts only {lit_apart} triangles");
}

/// Wherever the house stands on the chunks' grid, in triangles: least, middle and most at 16 places. 56 of them are the
/// panes'.
#[test]
fn from_afar_a_house_wears_what_was_counted_for_it() {
    let set = slate_set();
    let mut site = Site::new(&set);
    let mut counts = Vec::new();
    for (x, y, z) in (0..4).flat_map(|x| (0..2).flat_map(move |y| (0..2).map(move |z| (4 * x, 8 * y, 8 * z)))) {
        let placed = site.place(false, 0, [x, y, z]);
        let mut count = 0;
        for pos in chunks_round(&placed) {
            site.lay(&placed, &[], pos);
            site.volume.flood(&site.table);
            count += site.drawn_afar(&placed, pos).0.len();
        }
        counts.push(count);
    }
    counts.sort_unstable();
    assert_eq!([counts[0], counts[8], counts[15]], [286, 294, 300]);
}

/// The faces that panes stand for are left out from afar as they are near by.
#[test]
fn from_afar_panes_bare_the_faces_they_do_near_by() {
    let set = slate_set();
    let mut site = Site::new(&set);
    let placed = site.place(false, 0, [-6, -4, -10]);
    let panes = |bared: &Bared| bared.voxels.iter().flat_map(|rows| rows.0).map(u16::count_ones).sum::<u32>();
    let mut all = 0;
    for pos in chunks_round(&placed) {
        site.lay(&placed, &[], pos);
        let mut near = Bared::default();
        if let Some(trim) = site.trim.near(&placed, pos) {
            trim.draw(&site.library, &site.volume, &site.table, &mut near, |_| ());
        }
        let (_, afar) = site.drawn_afar(&placed, pos);
        assert!(near.voxels.iter().zip(&afar.voxels).all(|(near, afar)| near.0 == afar.0), "in {pos:?}");
        all += panes(&afar);
    }
    assert!(all > 20, "{all} panes");
}

/// Each block of glass whose faces are left out has a pane over all of it in their place, seen from outside and from
/// inside, at every distance: up to where the fine trim goes, past it, and from afar.
#[test]
fn a_pane_shuts_its_opening_from_both_sides_at_every_distance() {
    let set = slate_set();
    let mut site = Site::new(&set);
    let mut looked = [0; 2];
    for (mirror_x, turn) in [(false, 0), (true, 1)] {
        let placed = site.place(mirror_x, turn, [-6, -4, -10]);
        for pos in chunks_round(&placed) {
            site.lay(&placed, &[], pos);
            let Some(near) = site.trim.near(&placed, pos) else { continue };
            let low = [pos.x, pos.y, pos.z].map(|at| at << SHIFT);
            let is_pane =
                |colour: u8| [Paint::Pane, Paint::PaneAfar].iter().any(|&paint| near.colours[paint as usize] == colour);
            let mut by_reach: [Vec<[Point; 3]>; 2] = Default::default();
            let mut bared = Bared::default();
            near.draw(&site.library, &site.volume, &site.table, &mut bared, |quad| {
                let triangle = TrimTriangle::unpack(quad);
                if !is_pane(triangle.colour) {
                    return;
                }
                let corners = triangle.corners.map(|corner| {
                    [0, 1, 2].map(|i| (low[i] + i32::from(triangle.cell[i])) * VOXEL + i32::from(corner[i]) - REACH)
                });
                for (drawn, own) in by_reach.iter_mut().zip([Reach::Fine, Reach::PastFine]) {
                    if [Reach::All, own].contains(&triangle.reach) {
                        drawn.push(corners);
                    }
                }
            });
            let (afar, bared_afar) = site.drawn_afar(&placed, pos);
            let afar: Vec<_> = afar.iter().filter(|laid| is_pane(laid.look.0)).map(|laid| laid.corners).collect();
            let [fine, past] = &by_reach;
            for (name, drawn, bared) in
                [("near", fine, &bared), ("past fine", past, &bared), ("afar", &afar, &bared_afar)]
            {
                for (n, axis) in [0, 2].into_iter().enumerate() {
                    let voxels = (0..EDGE * EDGE * EDGE).map(|at| [at % EDGE, at / EDGE / EDGE, at / EDGE % EDGE]);
                    for [x, y, z] in voxels.filter(|&[x, y, z]| bared.voxels[n].0[y * EDGE + z] >> x & 1 == 1) {
                        let foot = [x, y, z].map(|at| at as i32);
                        let foot = [0, 1, 2].map(|i| (low[i] + foot[i]) * VOXEL);
                        let flat = |point: Point| if axis == 0 { [point[1], point[2]] } else { [point[0], point[1]] };
                        let is_in = |corners: &[Point; 3]| {
                            corners.iter().all(|corner| (foot[axis]..=foot[axis] + VOXEL).contains(&corner[axis]))
                        };
                        for (u, v, way) in [1, 13, 40, 63]
                            .into_iter()
                            .flat_map(|u| [2, 29, 62].map(|v| (u, v)))
                            .flat_map(|(u, v)| [(u, v, 1), (u, v, -1)])
                        {
                            let point = flat([0, 1, 2].map(|i| foot[i] + if i == 1 { v } else { u }));
                            let shuts = |corners: &&[Point; 3]| is_in(corners) && covers(corners.map(flat), point, way);
                            assert!(
                                drawn.iter().any(|corners| shuts(&corners)),
                                "{name}: [{x}, {y}, {z}] of {pos:?}, way {way}"
                            );
                            looked[n] += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(looked.iter().all(|&n| n > 1000), "{looked:?}");
}

/// Along a whole eave the gutter is drawn in lengths of up to four blocks; with a block out of its middle it leaves
/// that block's width open and goes on to both sides of it.
#[test]
fn from_afar_a_gutter_with_its_middle_out_is_open_there_alone() {
    let set = slate_set();
    let mut site = Site::new(&set);
    let placed = site.place(false, 0, [0; 3]);
    let variant = site.trim.variant(&placed).expect("trimmed").clone();
    let fronts: Vec<&Plate> = variant.plates.iter().filter(|plate| plate.paint == Paint::Gutter).collect();
    let run = fronts[0].place.expect("in a run").0;
    let line: Vec<&Plate> = fronts.into_iter().filter(|plate| plate.place.is_some_and(|(at, _)| at == run)).collect();
    let middle = line[line.len() / 2];
    let gone = *variant.needs_of(&variant.pieces[middle.piece as usize]).first().expect("it hangs on a block");
    let gone = Laying { placed: &placed }.cell(gone);
    // The ends of each length along the wall, of those at this eave.
    let mut lengths = |broken: &[Cell]| {
        let mut out = BTreeSet::new();
        for pos in chunks_round(&placed) {
            site.lay(&placed, broken, pos);
            site.volume.flood(&site.table);
            let Some(near) = site.trim.near(&placed, pos) else { continue };
            let colour = near.colours[Paint::Gutter as usize];
            for laid in site.drawn_afar(&placed, pos).0.iter().filter(|laid| laid.look.0 == colour) {
                if laid.corners.iter().all(|corner| corner[2] == middle.corners[0][2]) {
                    let along = laid.corners.map(|corner| corner[0]);
                    out.insert([along.into_iter().min().expect("three"), along.into_iter().max().expect("three")]);
                }
            }
        }
        out.into_iter().collect::<Vec<_>>()
    };
    let gaps = |lengths: &[[i32; 2]]| -> Vec<[i32; 2]> {
        lengths.windows(2).filter(|pair| pair[0][1] != pair[1][0]).map(|pair| [pair[0][1], pair[1][0]]).collect()
    };
    let (whole, broken) = (lengths(&[]), lengths(&[gone]));
    assert!(whole.len() < line.len() && whole.iter().any(|[from, to]| to - from == 4 * VOXEL), "{whole:?}");
    assert!(gaps(&whole).is_empty(), "{whole:?}");
    let along = middle.corners.map(|corner| corner[0]);
    let open = [along.into_iter().min().expect("four"), along.into_iter().max().expect("four")];
    assert_eq!(gaps(&broken), [open], "{broken:?}");
    assert_eq!([whole[0][0], whole[whole.len() - 1][1]], [broken[0][0], broken[broken.len() - 1][1]]);
}
