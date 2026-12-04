//! The grid rules, over a cell buffer the host owns: a port of rog1's inventory grid
//! (`inventory-grid/src/grid.zig`), with its semantics and codes.
//!
//! A cell holds the id of the item covering it, or 0 when it is free. An item is a rectangle of
//! cells and nothing else is stored about it: its place is read back from the cells, so the host
//! keeps the one copy of the state and nothing here outlives a call.

/// Why a call was refused. The discriminants are the C ABI's codes: -1 to -9 are rog1's, the
/// rest the stacks'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Error {
    /// A cell buffer is missing, its length is no whole number of rows, or transfer buffers overlap.
    InvalidGrid = -1,
    /// A footprint side is zero or negative, or a move's footprint is not the item's own.
    InvalidFootprint = -2,
    /// Id 0 means a free cell, so no item may carry it.
    InvalidId = -3,
    /// The footprint does not lie inside the grid.
    OutOfBounds = -4,
    /// The footprint overlaps another item.
    Blocked = -5,
    /// No cell holds the id.
    NotFound = -6,
    /// A cell already holds the id.
    Duplicate = -7,
    /// The id's cells are not one full rectangle.
    Corrupt = -8,
    /// An output pointer is null.
    NullOutput = -9,
    /// The two are not one kind of stack, or the item is unique: it stacks with nothing.
    Unstackable = -10,
    /// The stack has no room, or holds more than its kind allows where it lies.
    Full = -11,
    /// A stack's count is under one, or a split leaves a part empty.
    InvalidCount = -12,
}

pub type Result<T> = core::result::Result<T, Error>;

/// Sizes and coordinates come over the ABI as `i32` and are widened so no sum of two can overflow.
type Int = i64;

/// The grid for reading: what the questions are asked of.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub cells: &'a [u32],
    pub width: Int,
    pub height: Int,
}

impl<'a> View<'a> {
    pub fn new(cells: &'a [u32], width: i32) -> Result<Self> {
        let len = cells.len() as Int;
        if len <= 0 || len > i32::MAX as Int || width <= 0 || len % width as Int != 0 {
            return Err(Error::InvalidGrid);
        }
        Ok(View { cells, width: width as Int, height: len / width as Int })
    }

    pub fn at(&self, x: Int, y: Int) -> u32 {
        self.cells[(y * self.width + x) as usize]
    }

    fn contains(&self, id: u32) -> bool {
        self.cells.contains(&id)
    }
}

/// The grid for changing: cells the host lets the rules write.
pub struct Grid<'a> {
    pub cells: &'a mut [u32],
    pub width: Int,
    pub height: Int,
}

impl<'a> Grid<'a> {
    pub fn new(cells: &'a mut [u32], width: i32) -> Result<Self> {
        let view = View::new(cells, width)?;
        let (width, height) = (view.width, view.height);
        Ok(Grid { cells, width, height })
    }

    pub fn view(&self) -> View<'_> {
        View { cells: self.cells, width: self.width, height: self.height }
    }

    fn fill(&mut self, rect: Rect, id: u32) {
        for y in rect.y..rect.y + rect.h {
            for x in rect.x..rect.x + rect.w {
                self.cells[(y * self.width + x) as usize] = id;
            }
        }
    }
}

/// A rectangle of cells: its top-left corner and its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: Int,
    pub y: Int,
    pub w: Int,
    pub h: Int,
}

impl Rect {
    /// The footprint as the host stores it, `fw` by `fh`, turned a quarter when `rotated`.
    pub fn of(x: i32, y: i32, fw: i32, fh: i32, rotated: bool) -> Result<Rect> {
        if fw <= 0 || fh <= 0 {
            return Err(Error::InvalidFootprint);
        }
        let (w, h) = if rotated { (fh, fw) } else { (fw, fh) };
        Ok(Rect { x: x as Int, y: y as Int, w: w as Int, h: h as Int })
    }

    fn inside(&self, grid: &View) -> bool {
        self.x >= 0 && self.y >= 0 && self.x + self.w <= grid.width && self.y + self.h <= grid.height
    }

    fn turned(&self) -> Rect {
        Rect { x: self.x, y: self.y, w: self.h, h: self.w }
    }

    /// Whether two rectangles are one footprint, upright or turned.
    fn same_footprint(&self, other: &Rect) -> bool {
        (self.w == other.w && self.h == other.h) || (self.w == other.h && self.h == other.w)
    }
}

/// Whether the rectangle lies in the grid and every cell of it is free or carries `ignore`.
fn is_free(grid: &View, rect: &Rect, ignore: u32) -> bool {
    if !rect.inside(grid) {
        return false;
    }
    let free = |x, y| matches!(grid.at(x, y), cell if cell == 0 || cell == ignore);
    (rect.y..rect.y + rect.h).all(|y| (rect.x..rect.x + rect.w).all(|x| free(x, y)))
}

/// Where the item is, read from the cells. Fails when it is nowhere, or not one full rectangle.
pub fn locate(grid: &View, id: u32) -> Result<Rect> {
    if id == 0 {
        return Err(Error::InvalidId);
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y, mut count) = (grid.width, grid.height, -1, -1, 0);
    for (index, &cell) in grid.cells.iter().enumerate() {
        if cell != id {
            continue;
        }
        let (x, y) = (index as Int % grid.width, index as Int / grid.width);
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
        count += 1;
    }
    if count == 0 {
        return Err(Error::NotFound);
    }
    let rect = Rect { x: min_x, y: min_y, w: max_x - min_x + 1, h: max_y - min_y + 1 };
    if rect.w * rect.h != count {
        return Err(Error::Corrupt);
    }
    Ok(rect)
}

/// Whether the footprint fits at its cell: inside the grid, over free cells.
pub fn fits(grid: &View, rect: &Rect) -> bool {
    is_free(grid, rect, 0)
}

/// Why the footprint does not fit at its cell, if it does not: `fits` with the reason.
pub fn preview_fit(grid: &View, rect: &Rect) -> Result<()> {
    if !rect.inside(grid) {
        return Err(Error::OutOfBounds);
    }
    if !is_free(grid, rect, 0) {
        return Err(Error::Blocked);
    }
    Ok(())
}

fn validate_place(grid: &View, id: u32, rect: &Rect) -> Result<()> {
    if id == 0 {
        return Err(Error::InvalidId);
    }
    if !rect.inside(grid) {
        return Err(Error::OutOfBounds);
    }
    if grid.contains(id) {
        return Err(Error::Duplicate);
    }
    preview_fit(grid, rect)
}

pub fn place(grid: &mut Grid, id: u32, rect: Rect) -> Result<()> {
    validate_place(&grid.view(), id, &rect)?;
    grid.fill(rect, id);
    Ok(())
}

/// Frees every cell of the item and returns how many that was.
pub fn take(grid: &mut Grid, id: u32) -> Result<i32> {
    let rect = locate(&grid.view(), id)?;
    grid.fill(rect, 0);
    Ok((rect.w * rect.h) as i32)
}

/// Read-only validation, returning the source rectangle for an infallible commit.
pub fn preview_move(grid: &View, id: u32, to: &Rect) -> Result<Rect> {
    let from = locate(grid, id)?;
    if !from.same_footprint(to) {
        return Err(Error::InvalidFootprint);
    }
    if !to.inside(grid) {
        return Err(Error::OutOfBounds);
    }
    if !is_free(grid, to, id) {
        return Err(Error::Blocked);
    }
    Ok(from)
}

/// Moves the item to `to`, which is its own footprint, turned or not. Nothing changes on failure.
pub fn move_to(grid: &mut Grid, id: u32, to: Rect) -> Result<()> {
    let from = preview_move(&grid.view(), id, &to)?;
    grid.fill(from, 0);
    grid.fill(to, id);
    Ok(())
}

/// What a transfer takes and where it puts it, proven before either buffer changes.
pub struct TransferPlan {
    pub from: Rect,
    pub to: Rect,
}

fn require_disjoint(source: &View, destination: &View) -> Result<()> {
    let (s, d) = (source.cells.as_ptr() as usize, destination.cells.as_ptr() as usize);
    let size = core::mem::size_of::<u32>();
    let overlaps = if s <= d {
        (d - s) / size < source.cells.len()
    } else {
        (s - d) / size < destination.cells.len()
    };
    if overlaps { Err(Error::InvalidGrid) } else { Ok(()) }
}

pub fn preview_transfer(source: &View, destination: &View, id: u32, to: Rect) -> Result<TransferPlan> {
    require_disjoint(source, destination)?;
    let from = locate(source, id)?;
    if !from.same_footprint(&to) {
        return Err(Error::InvalidFootprint);
    }
    validate_place(destination, id, &to)?;
    Ok(TransferPlan { from, to })
}

/// Transfers to another, disjoint grid, the item's own footprint turned or not, whatever its turn
/// in the source. Every check happens before either buffer is changed.
pub fn transfer(source: &mut Grid, destination: &mut Grid, id: u32, to: Rect) -> Result<()> {
    let plan = preview_transfer(&source.view(), &destination.view(), id, to)?;
    destination.fill(plan.to, id);
    source.fill(plan.from, 0);
    Ok(())
}

/// First-fit transfer: true if committed, false if no spot, errors without changing either grid.
pub fn quick_transfer(source: &mut Grid, destination: &mut Grid, id: u32, allow_rotation: bool) -> Result<bool> {
    require_disjoint(&source.view(), &destination.view())?;
    let from = locate(&source.view(), id)?;
    // A duplicate is an error even when a full destination has no free spot to search.
    if destination.view().contains(id) {
        return Err(Error::Duplicate);
    }
    let Some(spot) = find_free(&destination.view(), from.w as i32, from.h as i32, allow_rotation)? else {
        return Ok(false);
    };
    let to = Rect::of(spot.x as i32, spot.y as i32, from.w as i32, from.h as i32, spot.rotated)?;
    destination.fill(to, id);
    source.fill(from, 0);
    Ok(true)
}

/// Turns about the centre, snapping half-cell displacements toward zero so a second turn
/// restores the original placement. A refused turn leaves the grid unchanged.
pub fn rotate(grid: &mut Grid, id: u32) -> Result<()> {
    let from = locate(&grid.view(), id)?;
    move_to(grid, id, turn_rect(from)?)
}

/// Pure placed-rectangle rotation, also used by hosts rotating an integer preview.
pub fn turn_rect(from: Rect) -> Result<Rect> {
    // Truncating division, as Zig's @divTrunc.
    let displacement = (from.w - from.h) / 2;
    let mut to = from.turned();
    to.x += displacement;
    to.y -= displacement;
    require_cell_coordinates(to.x as i128, to.y as i128)?;
    Ok(to)
}

fn require_cell_coordinates(x: i128, y: i128) -> Result<()> {
    let range = i32::MIN as i128..=i32::MAX as i128;
    if range.contains(&x) && range.contains(&y) { Ok(()) } else { Err(Error::OutOfBounds) }
}

/// Fixed-point cell coordinates at the ABI: 24 fractional bits, not pixels or floating point.
pub const COORDINATE_UNIT: i64 = 1 << 24;

/// Cursor-centred held geometry: its unsnapped left and top, and its nearest-cell rectangle.
pub struct Placement {
    pub left: i64,
    pub top: i64,
    pub rect: Rect,
}

/// Cursor-centred held geometry and its nearest-cell top-left. Half-cell ties go positive.
pub fn centered(center_x: i64, center_y: i64, fw: i32, fh: i32, rotated: bool) -> Result<Placement> {
    let mut rect = Rect::of(0, 0, fw, fh, rotated)?;
    let half = (COORDINATE_UNIT / 2) as i128;
    // Widened before subtracting so even hostile i64 centres cannot overflow.
    let left = center_x as i128 - rect.w as i128 * half;
    let top = center_y as i128 - rect.h as i128 * half;
    let x = (left + half).div_euclid(COORDINATE_UNIT as i128);
    let y = (top + half).div_euclid(COORDINATE_UNIT as i128);
    require_cell_coordinates(x, y)?;
    rect.x = x as Int;
    rect.y = y as Int;
    Ok(Placement { left: left as i64, top: top as i64, rect })
}

/// A grid's size in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extent {
    pub width: Int,
    pub height: Int,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub x: Int,
    pub y: Int,
    pub rotated: bool,
}

/// One step of growth: a column when the grid is narrower than tall, else a row.
fn grown_once(size: Extent) -> Extent {
    if size.width < size.height {
        Extent { width: size.width + 1, height: size.height }
    } else {
        Extent { width: size.width, height: size.height + 1 }
    }
}

/// Whether every cell of the rectangle that the grid itself holds is free: the rest is added space.
fn free_in_grown(view: &View, rect: &Rect) -> bool {
    (rect.y..(rect.y + rect.h).min(view.height))
        .all(|y| (rect.x..(rect.x + rect.w).min(view.width)).all(|x| view.at(x, y) == 0))
}

/// Whether the rectangle lies within the grown size and every cell of it that the grid holds is free.
fn fits_grown(view: &View, size: Extent, rect: &Rect) -> bool {
    rect.x + rect.w <= size.width && rect.y + rect.h <= size.height && free_in_grown(view, rect)
}

/// The first spot in row-major order the footprint fits in the grid grown to `size`, whose added
/// cells are free, trying it upright before turned at each cell.
fn first_free_grown(view: &View, size: Extent, upright: Rect, allow_rotation: bool) -> Option<Spot> {
    let turning = allow_rotation && upright.w != upright.h;
    // Past these a spot's footprint, whichever way it lies, leaves the grown grid, so a footprint far
    // larger than the grid costs a step of growth nothing.
    let last_y = size.height - if turning { upright.w.min(upright.h) } else { upright.h };
    let last_x = size.width - if turning { upright.w.min(upright.h) } else { upright.w };
    for y in 0..=last_y {
        for x in 0..=last_x {
            let rect = Rect { x, y, ..upright };
            if fits_grown(view, size, &rect) {
                return Some(Spot { x, y, rotated: false });
            }
            if turning && fits_grown(view, size, &rect.turned()) {
                return Some(Spot { x, y, rotated: true });
            }
        }
    }
    None
}

/// The first spot the footprint fits in the grid as it is.
pub fn find_free(grid: &View, fw: i32, fh: i32, allow_rotation: bool) -> Result<Option<Spot>> {
    let upright = Rect::of(0, 0, fw, fh, false)?;
    Ok(first_free_grown(grid, Extent { width: grid.width, height: grid.height }, upright, allow_rotation))
}

/// Where a footprint goes in a growing grid, and the size the grid has then.
pub struct GrowingPlacement {
    pub extent: Extent,
    pub spot: Spot,
}

/// Where a footprint goes and the size the grid has then, written nowhere: the first fit in the
/// grid as it is, else in the grid grown one side at a time, a column when narrower than tall,
/// else a row, until one fits. Only columns on the right and rows at the bottom are added, so
/// every item keeps its cell and the added cells are free. A size past an `i32` cell count lies
/// out of bounds.
pub fn place_growing(view: &View, fw: i32, fh: i32, allow_rotation: bool) -> Result<GrowingPlacement> {
    let upright = Rect::of(0, 0, fw, fh, false)?;
    let mut size = Extent { width: view.width, height: view.height };
    loop {
        if let Some(spot) = first_free_grown(view, size, upright, allow_rotation) {
            return Ok(GrowingPlacement { extent: size, spot });
        }
        size = grown_once(size);
        if size.width * size.height > i32::MAX as Int {
            return Err(Error::OutOfBounds);
        }
    }
}

/// The size `place_growing` gives for the footprint: the smallest growth that fits it.
pub fn grow_to_fit(view: &View, fw: i32, fh: i32, allow_rotation: bool) -> Result<Extent> {
    Ok(place_growing(view, fw, fh, allow_rotation)?.extent)
}
