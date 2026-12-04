//! Stacks, a mechanism of their own beside the grid: identical stateless items of a kind lie as
//! one item with a count, up to the most that kind holds where it lies. Anything with state of its
//! own is unique and stacks with nothing.
//!
//! The limit is the place's, not only the kind's: a stack carried in a grid cell holds up to the
//! kind's stack limit, and a pile pocket, which packs no cells, holds one stack up to the kind's
//! larger pile limit. The rules take the limit the host read from content for the place, so one
//! rule serves both.

use crate::grid::{self, Error, Rect, Result, View};

/// A stack as the rules see it. `limit` is the most its kind holds where the stack lies, or 0
/// for a unique item; `kind` is the host's identity for the kind.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkStack {
    pub kind: u64,
    pub count: i32,
    pub limit: i32,
}

impl MorkStack {
    fn unique(&self) -> bool {
        self.limit <= 0
    }

    /// How many more it takes.
    pub fn room(&self) -> i32 {
        (self.limit - self.count).max(0)
    }

    /// Whether `other` is its kind, so it would join if there were room.
    pub fn stacks_with(&self, other: &MorkStack) -> bool {
        !self.unique() && !other.unique() && self.kind == other.kind
    }

    fn check(&self) -> Result<()> {
        if self.count < 1 {
            return Err(Error::InvalidCount);
        }
        // A unique item is one item; a stack never holds more than its place allows.
        if self.count > self.limit.max(1) {
            return Err(Error::Full);
        }
        Ok(())
    }
}

/// What a drop does when it is let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drop {
    /// The moving stack lies down at the spot.
    Place,
    /// This many of it join the stack already there; the rest stay where they came from.
    Merge(i32),
}

/// What dropping `moving` at `to` in a grid does. `under` is the stack lying on the cell at `to`'s
/// top-left, when one other than the moving item does: a drop onto a stack of its kind merges as
/// many as it has room for. Otherwise the footprint must fit: `id` is the moving item's id when
/// the whole item already lies in this grid, so its own cells do not block it, and 0 when it
/// comes from elsewhere or only part of it moves, so it is a new item here.
pub fn preview_drop(grid: &View, id: u32, to: &Rect, moving: &MorkStack, under: Option<&MorkStack>) -> Result<Drop> {
    if let Some(under) = under.filter(|under| under.stacks_with(moving)) {
        moving.check()?;
        return match under.room() {
            0 => Err(Error::Full),
            room => Ok(Drop::Merge(room.min(moving.count))),
        };
    }
    if id != 0 {
        grid::preview_move(grid, id, to)?;
    } else {
        grid::preview_fit(grid, to)?;
    }
    moving.check()?;
    Ok(Drop::Place)
}

/// How many of `moving` a pile pocket holding `pile` takes: a pile holds exactly one stack, so
/// only its own kind, up to the kind's pile limit, which both carry. An empty pile (count 0) takes
/// any stack.
pub fn preview_pile(pile: &MorkStack, moving: &MorkStack) -> Result<i32> {
    if moving.count < 1 {
        return Err(Error::InvalidCount);
    }
    if moving.unique() || (pile.count > 0 && !pile.stacks_with(moving)) {
        return Err(Error::Unstackable);
    }
    match (moving.limit - pile.count.max(0)).max(0) {
        0 => Err(Error::Full),
        room => Ok(room.min(moving.count)),
    }
}

/// Where a heap takes a moving stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeapDrop {
    /// This many join the stack in this row; the rest stay where they came from.
    Join { row: usize, count: i32 },
    /// The whole stack lies as a row of its own.
    NewRow,
}

/// Where a heap, a loose pile of up to `capacity` rows that each hold one stack up to its kind's
/// pile limit, takes `moving`: into the first row of its kind with room, else a row of its own.
/// Things heap up rather than fill cells, so only the row count bounds a heap.
pub fn preview_heap(rows: &[MorkStack], capacity: usize, moving: &MorkStack) -> Result<HeapDrop> {
    moving.check()?;
    if let Some(row) = rows.iter().position(|row| row.stacks_with(moving) && row.room() > 0) {
        return Ok(HeapDrop::Join { row, count: rows[row].room().min(moving.count) });
    }
    if rows.len() >= capacity {
        return Err(Error::Full);
    }
    Ok(HeapDrop::NewRow)
}

/// What is left of a stack of `count` after `take` leave it as a stack of their own: both parts
/// hold at least one.
pub fn split(count: i32, take: i32) -> Result<i32> {
    if take < 1 || take >= count {
        return Err(Error::InvalidCount);
    }
    Ok(count - take)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHELL: u64 = 1;
    const CAN: u64 = 2;

    fn stack(kind: u64, count: i32, limit: i32) -> MorkStack {
        MorkStack { kind, count, limit }
    }

    // A 4 by 2 grid: shells (1) at (0, 0), a can (2) at (1, 0), the rest free.
    const CELLS: [u32; 8] = [1, 2, 0, 0, 0, 0, 0, 0];

    fn drop(id: u32, x: i32, y: i32, moving: MorkStack, under: Option<MorkStack>) -> Result<Drop> {
        let view = View::new(&CELLS, 4).unwrap();
        preview_drop(&view, id, &Rect::of(x, y, 1, 1, false).unwrap(), &moving, under.as_ref())
    }

    #[test]
    fn a_drop_onto_its_kind_merges_what_fits_and_the_rest_stays() {
        assert_eq!(drop(0, 0, 0, stack(SHELL, 10, 24), Some(stack(SHELL, 20, 24))), Ok(Drop::Merge(4)));
        assert_eq!(drop(0, 0, 0, stack(SHELL, 3, 24), Some(stack(SHELL, 20, 24))), Ok(Drop::Merge(3)));
        assert_eq!(drop(0, 0, 0, stack(SHELL, 3, 24), Some(stack(SHELL, 24, 24))), Err(Error::Full));
    }

    #[test]
    fn a_drop_onto_another_kind_or_a_unique_item_must_fit_instead() {
        assert_eq!(drop(0, 1, 0, stack(SHELL, 3, 24), Some(stack(CAN, 2, 6))), Err(Error::Blocked));
        assert_eq!(drop(0, 0, 0, stack(SHELL, 1, 0), Some(stack(SHELL, 1, 0))), Err(Error::Blocked));
        assert_eq!(drop(0, 2, 1, stack(SHELL, 3, 24), None), Ok(Drop::Place));
        assert_eq!(drop(0, 4, 1, stack(SHELL, 3, 24), None), Err(Error::OutOfBounds));
        // Its own cells do not block a whole item moving within its grid.
        assert_eq!(drop(1, 0, 0, stack(SHELL, 3, 24), None), Ok(Drop::Place));
    }

    #[test]
    fn a_stack_over_its_places_limit_lies_nowhere() {
        assert_eq!(drop(0, 2, 1, stack(SHELL, 30, 24), None), Err(Error::Full));
        assert_eq!(drop(0, 2, 1, stack(SHELL, 0, 24), None), Err(Error::InvalidCount));
    }

    #[test]
    fn a_pile_holds_one_stack_of_one_kind_up_to_its_pile_limit() {
        assert_eq!(preview_pile(&stack(0, 0, 0), &stack(SHELL, 30, 200)), Ok(30));
        assert_eq!(preview_pile(&stack(SHELL, 190, 200), &stack(SHELL, 30, 200)), Ok(10));
        assert_eq!(preview_pile(&stack(SHELL, 200, 200), &stack(SHELL, 1, 200)), Err(Error::Full));
        assert_eq!(preview_pile(&stack(SHELL, 5, 200), &stack(CAN, 1, 30)), Err(Error::Unstackable));
        assert_eq!(preview_pile(&stack(0, 0, 0), &stack(CAN, 1, 0)), Err(Error::Unstackable));
    }

    #[test]
    fn a_heap_tops_up_a_row_of_its_kind_else_starts_one() {
        let rows = [stack(SHELL, 230, 240), stack(CAN, 1, 0)];
        assert_eq!(preview_heap(&rows, 4, &stack(SHELL, 24, 240)), Ok(HeapDrop::Join { row: 0, count: 10 }));
        assert_eq!(preview_heap(&rows, 4, &stack(CAN, 1, 0)), Ok(HeapDrop::NewRow));
        assert_eq!(preview_heap(&[stack(SHELL, 240, 240)], 2, &stack(SHELL, 5, 240)), Ok(HeapDrop::NewRow));
        assert_eq!(preview_heap(&rows, 2, &stack(CAN, 1, 0)), Err(Error::Full));
        assert_eq!(preview_heap(&rows, 4, &stack(SHELL, 0, 240)), Err(Error::InvalidCount));
    }

    #[test]
    fn a_split_leaves_two_stacks_of_at_least_one() {
        assert_eq!(split(24, 12), Ok(12));
        assert_eq!(split(5, 1), Ok(4));
        assert_eq!(split(1, 1), Err(Error::InvalidCount));
        assert_eq!(split(5, 0), Err(Error::InvalidCount));
    }
}
