//! The C ABI, as rog1's: every grid call takes the host's cell buffer as `cells`, its length `len`
//! and the row width `width`, and returns a code, zero or more for success and a negative
//! `MorkInvCode` for failure. A failed call leaves the buffers as they were, and every output a
//! call was given holds what it found, or zero. Booleans cross as `int32_t`, nonzero meaning
//! true. Nothing here allocates on the host's behalf or keeps state, so any thread may call in
//! on buffers it does not share.

use core::ffi::c_char;
use core::slice;

use crate::content::{self, MorkKind};
use crate::grid::{self, Error, Grid, Rect, Result, View};
use crate::handling::MorkHandling;
use crate::stack::{self, Drop, HeapDrop, MorkStack};

/// What `mork_stack_preview_drop` and `mork_stack_preview_pile` answer when they succeed.
#[repr(i32)]
pub enum MorkDrop {
    /// The stack lies down at the spot.
    Place = 0,
    /// Some or all of it join the stack there.
    Merge = 1,
}

fn code(result: Result<i32>) -> i32 {
    result.unwrap_or_else(|error| error as i32)
}

/// Checks what a buffer's parts can be checked for before any slice is made of it.
fn check_buffer<T>(cells: *const T, len: i32, width: i32) -> Result<()> {
    if cells.is_null() || len <= 0 || width <= 0 || len % width != 0 {
        return Err(Error::InvalidGrid);
    }
    Ok(())
}

/// # Safety
/// `cells` points at `len` readable cells, or the call fails first.
unsafe fn view<'a>(cells: *const u32, len: i32, width: i32) -> Result<View<'a>> {
    check_buffer(cells, len, width)?;
    View::new(unsafe { slice::from_raw_parts(cells, len as usize) }, width)
}

/// # Safety
/// `cells` points at `len` writable cells no other slice aliases, or the call fails first.
unsafe fn grid<'a>(cells: *mut u32, len: i32, width: i32) -> Result<Grid<'a>> {
    check_buffer(cells, len, width)?;
    Grid::new(unsafe { slice::from_raw_parts_mut(cells, len as usize) }, width)
}

/// Two buffers for one transfer, refused before either is borrowed when they overlap: two
/// writable slices of one memory may not exist even for a moment.
///
/// # Safety
/// Each points at its `len` writable cells, or the call fails first.
unsafe fn two_grids<'a>(
    source: *mut u32,
    source_len: i32,
    source_width: i32,
    destination: *mut u32,
    destination_len: i32,
    destination_width: i32,
) -> Result<(Grid<'a>, Grid<'a>)> {
    check_buffer(source, source_len, source_width)?;
    check_buffer(destination, destination_len, destination_width)?;
    let (s, d) = (source as usize, destination as usize);
    let size = core::mem::size_of::<u32>();
    let overlaps =
        if s <= d { (d - s) / size < source_len as usize } else { (s - d) / size < destination_len as usize };
    if overlaps {
        return Err(Error::InvalidGrid);
    }
    unsafe { Ok((grid(source, source_len, source_width)?, grid(destination, destination_len, destination_width)?)) }
}

/// # Safety
/// `out` is null or points at a writable `T`.
unsafe fn out<'a, T>(out: *mut T) -> Result<&'a mut T> {
    unsafe { out.as_mut() }.ok_or(Error::NullOutput)
}

/// Zeroes each output that was given, so a call that finds nothing leaves no stale value behind.
macro_rules! clear {
    ($($output:expr),+) => {
        $(if let Some(output) = unsafe { $output.as_mut() } { *output = 0; })+
    };
}

fn rect(x: i32, y: i32, fw: i32, fh: i32, rotated: i32) -> Result<Rect> {
    Rect::of(x, y, fw, fh, rotated != 0)
}

/// # Safety
/// Each output is null, which refuses the call, or writable.
unsafe fn write_rect(rect: Rect, x: *mut i32, y: *mut i32, w: *mut i32, h: *mut i32) -> Result<()> {
    let (x, y, w, h) = unsafe { (out(x)?, out(y)?, out(w)?, out(h)?) };
    (*x, *y, *w, *h) = (rect.x as i32, rect.y as i32, rect.w as i32, rect.h as i32);
    Ok(())
}

/// 1 when the footprint `fw` by `fh`, turned a quarter if `rotated`, fits with its top-left corner
/// at (`x`, `y`): inside the grid and over free cells. 0 when it does not.
///
/// # Safety
/// `cells` points at `len` readable cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_inv_fits(
    cells: *const u32,
    len: i32,
    width: i32,
    x: i32,
    y: i32,
    fw: i32,
    fh: i32,
    rotated: i32,
) -> i32 {
    code((|| Ok(grid::fits(&unsafe { view(cells, len, width) }?, &rect(x, y, fw, fh, rotated)?) as i32))())
}

/// Puts item `id` on the grid. 0 on success.
///
/// # Safety
/// `cells` points at `len` writable cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_inv_place(
    cells: *mut u32,
    len: i32,
    width: i32,
    id: u32,
    x: i32,
    y: i32,
    fw: i32,
    fh: i32,
    rotated: i32,
) -> i32 {
    code((|| {
        grid::place(&mut unsafe { grid(cells, len, width) }?, id, rect(x, y, fw, fh, rotated)?)?;
        Ok(0)
    })())
}

/// Frees item `id`'s cells. The number of cells freed on success.
///
/// # Safety
/// `cells` points at `len` writable cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_inv_take(cells: *mut u32, len: i32, width: i32, id: u32) -> i32 {
    code((|| grid::take(&mut unsafe { grid(cells, len, width) }?, id))())
}

/// Moves item `id` so its top-left corner is at (`x`, `y`), as its own footprint `fw` by `fh`
/// turned a quarter if `rotated`. It may overlap the item's old cells. 0 on success.
///
/// # Safety
/// `cells` points at `len` writable cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_inv_move(
    cells: *mut u32,
    len: i32,
    width: i32,
    id: u32,
    x: i32,
    y: i32,
    fw: i32,
    fh: i32,
    rotated: i32,
) -> i32 {
    code((|| {
        grid::move_to(&mut unsafe { grid(cells, len, width) }?, id, rect(x, y, fw, fh, rotated)?)?;
        Ok(0)
    })())
}

/// Transfers item `id` to a disjoint destination grid with its top-left corner at (`x`, `y`), as
/// its own footprint turned a quarter if `rotated`, whatever its turn in the source. 0 on success;
/// failure leaves both buffers unchanged. Overlapping buffers return invalid_grid.
///
/// # Safety
/// Each buffer points at its `len` writable cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_inv_transfer(
    source: *mut u32,
    source_len: i32,
    source_width: i32,
    destination: *mut u32,
    destination_len: i32,
    destination_width: i32,
    id: u32,
    x: i32,
    y: i32,
    fw: i32,
    fh: i32,
    rotated: i32,
) -> i32 {
    code((|| {
        let (mut from, mut to) =
            unsafe { two_grids(source, source_len, source_width, destination, destination_len, destination_width) }?;
        grid::transfer(&mut from, &mut to, id, rect(x, y, fw, fh, rotated)?)?;
        Ok(0)
    })())
}

/// Turns item `id` about its centre, snapping half-cell displacements toward zero. Two successful
/// turns restore the placement. 0 on success.
///
/// # Safety
/// `cells` points at `len` writable cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_inv_rotate(cells: *mut u32, len: i32, width: i32, id: u32) -> i32 {
    code((|| {
        grid::rotate(&mut unsafe { grid(cells, len, width) }?, id)?;
        Ok(0)
    })())
}

/// Finds the first spot, row by row, where `fw` by `fh` fits, upright before turned (when
/// `allow_rotation`). 1 and the spot written out, or 0 when there is none.
///
/// # Safety
/// `cells` points at `len` readable cells; each output is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_inv_find_free(
    cells: *const u32,
    len: i32,
    width: i32,
    fw: i32,
    fh: i32,
    allow_rotation: i32,
    out_x: *mut i32,
    out_y: *mut i32,
    out_rotated: *mut i32,
) -> i32 {
    clear!(out_x, out_y, out_rotated);
    code((|| {
        let view = unsafe { view(cells, len, width) }?;
        let (x, y, rotated) = unsafe { (out(out_x)?, out(out_y)?, out(out_rotated)?) };
        let Some(spot) = grid::find_free(&view, fw, fh, allow_rotation != 0)? else { return Ok(0) };
        (*x, *y, *rotated) = (spot.x as i32, spot.y as i32, spot.rotated as i32);
        Ok(1)
    })())
}

/// The smallest size a growing grid reaches at which `fw` by `fh` has a first fit: one side at a
/// time, the shorter first and the rows on a tie, columns on the right and rows at the bottom.
///
/// # Safety
/// `cells` points at `len` readable cells; each output is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_inv_grow(
    cells: *const u32,
    len: i32,
    width: i32,
    fw: i32,
    fh: i32,
    allow_rotation: i32,
    out_width: *mut i32,
    out_height: *mut i32,
) -> i32 {
    clear!(out_width, out_height);
    code((|| {
        let view = unsafe { view(cells, len, width) }?;
        let (w, h) = unsafe { (out(out_width)?, out(out_height)?) };
        let size = grid::grow_to_fit(&view, fw, fh, allow_rotation != 0)?;
        (*w, *h) = (size.width as i32, size.height as i32);
        Ok(0)
    })())
}

/// Where `fw` by `fh` goes in a growing grid: the first free fit, else the grown size and the
/// first fit in it. The cells are untouched.
///
/// # Safety
/// `cells` points at `len` readable cells; each output is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_inv_place_growing(
    cells: *const u32,
    len: i32,
    width: i32,
    fw: i32,
    fh: i32,
    allow_rotation: i32,
    out_width: *mut i32,
    out_height: *mut i32,
    out_x: *mut i32,
    out_y: *mut i32,
    out_rotated: *mut i32,
) -> i32 {
    clear!(out_width, out_height, out_x, out_y, out_rotated);
    code((|| {
        let view = unsafe { view(cells, len, width) }?;
        let (w, h, x, y, rotated) =
            unsafe { (out(out_width)?, out(out_height)?, out(out_x)?, out(out_y)?, out(out_rotated)?) };
        let placed = grid::place_growing(&view, fw, fh, allow_rotation != 0)?;
        (*w, *h) = (placed.extent.width as i32, placed.extent.height as i32);
        (*x, *y, *rotated) = (placed.spot.x as i32, placed.spot.y as i32, placed.spot.rotated as i32);
        Ok(0)
    })())
}

/// Reads where item `id` lies: its top-left corner and its size as laid out. 0 on success.
///
/// # Safety
/// `cells` points at `len` readable cells; each output is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_inv_locate(
    cells: *const u32,
    len: i32,
    width: i32,
    id: u32,
    out_x: *mut i32,
    out_y: *mut i32,
    out_w: *mut i32,
    out_h: *mut i32,
) -> i32 {
    clear!(out_x, out_y, out_w, out_h);
    code((|| {
        let view = unsafe { view(cells, len, width) }?;
        // Every output is checked before the search, as rog1 does.
        unsafe { (out(out_x)?, out(out_y)?, out(out_w)?, out(out_h)?) };
        unsafe { write_rect(grid::locate(&view, id)?, out_x, out_y, out_w, out_h) }?;
        Ok(0)
    })())
}

/// Read-only move validation: the same codes as `mork_inv_move`, the buffer unchanged.
///
/// # Safety
/// `cells` points at `len` readable cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_inv_preview_move(
    cells: *const u32,
    len: i32,
    width: i32,
    id: u32,
    x: i32,
    y: i32,
    fw: i32,
    fh: i32,
    rotated: i32,
) -> i32 {
    code((|| {
        grid::preview_move(&unsafe { view(cells, len, width) }?, id, &rect(x, y, fw, fh, rotated)?)?;
        Ok(0)
    })())
}

/// Read-only transfer validation, its disjoint-buffer requirement included.
///
/// # Safety
/// Each buffer points at its `len` readable cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_inv_preview_transfer(
    source: *const u32,
    source_len: i32,
    source_width: i32,
    destination: *const u32,
    destination_len: i32,
    destination_width: i32,
    id: u32,
    x: i32,
    y: i32,
    fw: i32,
    fh: i32,
    rotated: i32,
) -> i32 {
    code((|| {
        let from = unsafe { view(source, source_len, source_width) }?;
        let to = unsafe { view(destination, destination_len, destination_width) }?;
        grid::preview_transfer(&from, &to, id, rect(x, y, fw, fh, rotated)?)?;
        Ok(0)
    })())
}

/// 1 if transferred to the first free spot, 0 if none fits, or a negative code. Refusal is atomic.
///
/// # Safety
/// Each buffer points at its `len` writable cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_inv_quick_transfer(
    source: *mut u32,
    source_len: i32,
    source_width: i32,
    destination: *mut u32,
    destination_len: i32,
    destination_width: i32,
    id: u32,
    allow_rotation: i32,
) -> i32 {
    code((|| {
        let (mut from, mut to) =
            unsafe { two_grids(source, source_len, source_width, destination, destination_len, destination_width) }?;
        Ok(grid::quick_transfer(&mut from, &mut to, id, allow_rotation != 0)? as i32)
    })())
}

/// Pure placed-rectangle turn, with the same reversible snapping as `mork_inv_rotate`.
///
/// # Safety
/// Each output is null, which refuses the call, or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_inv_turn_rect(
    x: i32,
    y: i32,
    fw: i32,
    fh: i32,
    out_x: *mut i32,
    out_y: *mut i32,
    out_w: *mut i32,
    out_h: *mut i32,
) -> i32 {
    clear!(out_x, out_y, out_w, out_h);
    code((|| {
        unsafe { write_rect(grid::turn_rect(Rect::of(x, y, fw, fh, false)?)?, out_x, out_y, out_w, out_h) }?;
        Ok(0)
    })())
}

/// A footprint held centred on (`center_x`, `center_y`), in cells of 2^24 units: its unsnapped
/// left and top in those units, and its nearest-cell rectangle, half-cell ties positive.
///
/// # Safety
/// Each output is null, which refuses the call, or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_inv_centered(
    center_x: i64,
    center_y: i64,
    fw: i32,
    fh: i32,
    rotated: i32,
    out_left: *mut i64,
    out_top: *mut i64,
    out_x: *mut i32,
    out_y: *mut i32,
    out_w: *mut i32,
    out_h: *mut i32,
) -> i32 {
    clear!(out_left, out_top, out_x, out_y, out_w, out_h);
    code((|| {
        let (left, top) = unsafe { (out(out_left)?, out(out_top)?) };
        let placement = grid::centered(center_x, center_y, fw, fh, rotated != 0)?;
        unsafe { write_rect(placement.rect, out_x, out_y, out_w, out_h) }?;
        (*left, *top) = (placement.left, placement.top);
        Ok(0)
    })())
}

/// What dropping `moving` with its top-left at (`x`, `y`) in a grid does: `MorkDrop_Merge` and
/// how many join in `out_joins` when `under`, the stack lying on cell (`x`, `y`) if another item
/// does, is its kind with room; else `MorkDrop_Place` when the footprint fits. `id` is the moving
/// item's when the whole of it already lies in this grid, else 0; `under` may be null.
///
/// # Safety
/// `cells` points at `len` readable cells; `moving` is readable, `under` null or readable, and
/// `out_joins` null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_stack_preview_drop(
    cells: *const u32,
    len: i32,
    width: i32,
    id: u32,
    x: i32,
    y: i32,
    fw: i32,
    fh: i32,
    rotated: i32,
    moving: *const MorkStack,
    under: *const MorkStack,
    out_joins: *mut i32,
) -> i32 {
    clear!(out_joins);
    code((|| {
        let view = unsafe { view(cells, len, width) }?;
        let joins = unsafe { out(out_joins) }?;
        let moving = unsafe { moving.as_ref() }.ok_or(Error::InvalidCount)?;
        match stack::preview_drop(&view, id, &rect(x, y, fw, fh, rotated)?, moving, unsafe { under.as_ref() })? {
            Drop::Place => Ok(MorkDrop::Place as i32),
            Drop::Merge(count) => {
                *joins = count;
                Ok(MorkDrop::Merge as i32)
            }
        }
    })())
}

/// How many of `moving` a pile pocket holding `pile` (count 0 when empty) takes, in `out_joins`:
/// `MorkDrop_Merge`, or a negative code. Both carry their kind's pile limit.
///
/// # Safety
/// `pile` and `moving` are readable; `out_joins` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_stack_preview_pile(
    pile: *const MorkStack,
    moving: *const MorkStack,
    out_joins: *mut i32,
) -> i32 {
    clear!(out_joins);
    code((|| {
        let joins = unsafe { out(out_joins) }?;
        let (pile, moving) = unsafe { (pile.as_ref(), moving.as_ref()) };
        *joins = stack::preview_pile(pile.ok_or(Error::InvalidCount)?, moving.ok_or(Error::InvalidCount)?)?;
        Ok(MorkDrop::Merge as i32)
    })())
}

/// Where a heap of the `count` stacks at `rows`, holding at most `capacity` rows, takes `moving`
/// (each carrying its kind's pile limit): `MorkDrop_Merge` with the row and how many join it, or
/// `MorkDrop_Place` with the new row's index, `count`, and the whole stack; else a negative code.
///
/// # Safety
/// `rows` points at `count` readable stacks, or is null when `count` is 0; `moving` is readable;
/// each output is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_heap_preview(
    rows: *const MorkStack,
    count: i32,
    capacity: i32,
    moving: *const MorkStack,
    out_row: *mut i32,
    out_joins: *mut i32,
) -> i32 {
    clear!(out_row, out_joins);
    code((|| {
        let (row, joins) = unsafe { (out(out_row)?, out(out_joins)?) };
        let moving = unsafe { moving.as_ref() }.ok_or(Error::InvalidCount)?;
        let rows: &[MorkStack] = match count {
            0 => &[],
            n if n > 0 && !rows.is_null() => unsafe { slice::from_raw_parts(rows, n as usize) },
            _ => return Err(Error::InvalidCount),
        };
        match stack::preview_heap(rows, capacity.max(0) as usize, moving)? {
            HeapDrop::Join { row: at, count } => {
                (*row, *joins) = (at as i32, count);
                Ok(MorkDrop::Merge as i32)
            }
            HeapDrop::NewRow => {
                (*row, *joins) = (rows.len() as i32, moving.count);
                Ok(MorkDrop::Place as i32)
            }
        }
    })())
}

/// The index of the place `name` (`len` bytes) in `handling`, or `MorkInvCode_NotFound`.
///
/// # Safety
/// `handling` is readable; `name` points at `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_handling_place(handling: *const MorkHandling, name: *const u8, len: usize) -> i32 {
    code((|| {
        let handling = unsafe { handling.as_ref() }.ok_or(Error::NotFound)?;
        if name.is_null() {
            return Err(Error::NotFound);
        }
        let name = unsafe { slice::from_raw_parts(name, len) };
        handling.place(name).map(|index| index as i32).ok_or(Error::NotFound)
    })())
}

/// How long moving an item of `cells` footprint cells from place `from` to place `to` takes, in
/// seconds, in `out_seconds`. 0, or a negative code.
///
/// # Safety
/// `handling` is readable; `out_seconds` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_handling_seconds(
    handling: *const MorkHandling,
    from: i32,
    to: i32,
    cells: i32,
    out_seconds: *mut f32,
) -> i32 {
    if let Some(seconds) = unsafe { out_seconds.as_mut() } {
        *seconds = 0.0;
    }
    code((|| {
        let seconds = unsafe { out(out_seconds) }?;
        let handling = unsafe { handling.as_ref() }.ok_or(Error::NotFound)?;
        let (from, to) = (usize::try_from(from).map_err(|_| Error::NotFound)?, usize::try_from(to).map_err(|_| Error::NotFound)?);
        *seconds = handling.seconds(from, to, cells)?;
        Ok(0)
    })())
}

/// What is left of a stack of `count` once `take` leave it as a stack of their own, in `out_left`.
///
/// # Safety
/// `out_left` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_stack_split(count: i32, take: i32, out_left: *mut i32) -> i32 {
    clear!(out_left);
    code((|| {
        let left = unsafe { out(out_left) }?;
        *left = stack::split(count, take)?;
        Ok(0)
    })())
}

/// Reads and checks the content in `json`: the item kinds into `kinds` and the handling times
/// into `handling`. The count of kinds, or -1 with why in `error` (NUL-terminated, cut to
/// `error_capacity`) when the content is refused or has more than `capacity` kinds.
///
/// # Safety
/// `json` points at `len` readable bytes, `kinds` at `capacity` writable kinds, `handling` at a
/// writable `MorkHandling`, and `error` at `error_capacity` writable bytes or is null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_content_parse(
    json: *const u8,
    len: usize,
    kinds: *mut MorkKind,
    capacity: i32,
    handling: *mut MorkHandling,
    error: *mut c_char,
    error_capacity: usize,
) -> i32 {
    let refuse = |why: &str| {
        if !error.is_null() && error_capacity > 0 {
            let length = why.len().min(error_capacity - 1);
            unsafe {
                core::ptr::copy_nonoverlapping(why.as_ptr().cast::<c_char>(), error, length);
                *error.add(length) = 0;
            }
        }
        -1
    };
    if json.is_null() || kinds.is_null() || capacity < 0 || handling.is_null() {
        return refuse("no content or no room for it");
    }
    match content::parse(unsafe { slice::from_raw_parts(json, len) }) {
        Err(why) => refuse(&why),
        Ok(parsed) if parsed.kinds.len() > capacity as usize => refuse("more kinds than the host has room for"),
        Ok(parsed) => {
            unsafe {
                slice::from_raw_parts_mut(kinds, parsed.kinds.len()).copy_from_slice(&parsed.kinds);
                *handling = parsed.handling;
            }
            parsed.kinds.len() as i32
        }
    }
}
