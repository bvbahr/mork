//! Places load-time data in a block the client lends, so that nothing the actors use afterwards is
//! on the heap (D-VJ4AJBXXRDPTBKNA). The client asks how big the block must be before it allocates
//! one, so the same build runs twice: once measuring, where every piece is a transient heap
//! allocation freed at the end, and once filling the block. Both lay pieces out with the same
//! arithmetic, so the measured size is the filled size by construction.

// The fill hands out references into raw memory the client lent.
#![allow(unsafe_code)]

use std::alloc::{Layout, alloc, dealloc};
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::ptr::NonNull;

use crate::session::BLOCK_ALIGNMENT;

/// The block was smaller than what was built in it: the files changed between measuring and
/// filling, or the block is not the measured size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Full;

enum Mode {
    /// Every piece is its own heap allocation, freed when the arena is dropped.
    Measure(RefCell<Vec<(NonNull<u8>, Layout)>>),
    Fill {
        base: NonNull<u8>,
        len: usize,
    },
}

/// Hands out pieces that live for `'a`: the block's lifetime when filling, the measuring call's
/// when measuring.
pub struct Arena<'a> {
    mode: Mode,
    used: Cell<usize>,
    _block: PhantomData<&'a mut [u8]>,
}

impl Arena<'_> {
    /// The bytes `build` places, at the block alignment. Nothing `build` makes outlives the call.
    pub fn measure<E>(build: impl for<'x> FnOnce(&Arena<'x>) -> Result<(), E>) -> Result<usize, E> {
        let arena = Arena { mode: Mode::Measure(RefCell::new(Vec::new())), used: Cell::new(0), _block: PhantomData };
        build(&arena)?;
        Ok(arena.used())
    }
}

impl<'a> Arena<'a> {
    /// An arena filling `block`; `None` when the block is null or not at the block alignment.
    ///
    /// # Safety
    /// `block` is valid for writes of `len` bytes for `'a`, and nothing else touches it meanwhile.
    pub unsafe fn fill(block: *mut u8, len: usize) -> Option<Self> {
        let base = NonNull::new(block).filter(|base| (base.as_ptr() as usize).is_multiple_of(BLOCK_ALIGNMENT))?;
        Some(Self { mode: Mode::Fill { base, len }, used: Cell::new(0), _block: PhantomData })
    }

    /// Bytes placed so far, rounded up to the block alignment, as a footprint is.
    pub fn used(&self) -> usize {
        self.used.get().next_multiple_of(BLOCK_ALIGNMENT)
    }

    /// `count` copies of `value`. `Copy` types have no drop, so the block can simply be let go.
    pub fn slice<T: Copy>(&self, count: usize, value: T) -> Result<&'a mut [T], Full> {
        self.slice_with(count, || Ok(value))
    }

    /// `count` values, each as `make` gives it in turn, which may place more in the arena, behind them. Nothing in
    /// the block is ever dropped, so a value that holds the heap would leak it.
    pub fn slice_with<T>(&self, count: usize, mut make: impl FnMut() -> Result<T, Full>) -> Result<&'a mut [T], Full> {
        const { assert!(size_of::<T>() > 0, "a value without a size would never be made") };
        let layout = Layout::array::<T>(count).map_err(|_| Full)?;
        assert!(layout.align() <= BLOCK_ALIGNMENT, "a piece aligned past the block");
        if layout.size() == 0 {
            return Ok(&mut []);
        }
        let at = self.used.get().next_multiple_of(layout.align());
        let end = at.checked_add(layout.size()).ok_or(Full)?;
        let memory = match &self.mode {
            Mode::Measure(pieces) => {
                // SAFETY: a non-zero size, checked above.
                let memory = NonNull::new(unsafe { alloc(layout) }).ok_or(Full)?;
                pieces.borrow_mut().push((memory, layout));
                memory
            }
            Mode::Fill { base, len } => {
                if end > *len {
                    return Err(Full);
                }
                // SAFETY: `at..end` is inside the block, and `at` is aligned for T because the base
                // is at the block alignment, which covers T's.
                unsafe { base.add(at) }
            }
        };
        self.used.set(end);
        let pieces = memory.cast::<T>().as_ptr();
        // SAFETY: the memory holds `count` Ts, is aligned for them and is handed out once.
        unsafe {
            for n in 0..count {
                pieces.add(n).write(make()?);
            }
            Ok(std::slice::from_raw_parts_mut(pieces, count))
        }
    }

    /// One `value`.
    pub fn place<T: Copy>(&self, value: T) -> Result<&'a T, Full> {
        Ok(&self.slice(1, value)?[0])
    }

    /// The pieces of `items`, one for each, in order.
    pub fn collect<T: Copy, I, E>(&self, items: I, mut piece: impl FnMut(I::Item) -> Result<T, E>) -> Result<&'a [T], E>
    where
        I: ExactSizeIterator,
        E: From<Full>,
    {
        let mut items = items;
        let Some(first) = items.next() else { return Ok(&[]) };
        let first = piece(first)?;
        let out = self.slice(items.len() + 1, first)?;
        for (slot, item) in out[1..].iter_mut().zip(items) {
            *slot = piece(item)?;
        }
        Ok(out)
    }

    pub fn str(&self, text: &str) -> Result<&'a str, Full> {
        let bytes = self.slice(text.len(), 0u8)?;
        bytes.copy_from_slice(text.as_bytes());
        Ok(std::str::from_utf8(bytes).expect("a copy of a str"))
    }
}

/// A heap block at the block alignment, for a Rust caller with no client to lend one.
pub struct OwnedBlock {
    memory: NonNull<u8>,
    layout: Layout,
    len: usize,
}

impl OwnedBlock {
    /// A zeroed block of `len` bytes.
    pub fn new(len: usize) -> Self {
        let layout = Layout::from_size_align(len.max(1), BLOCK_ALIGNMENT).expect("a block size below isize::MAX");
        // SAFETY: a non-zero size.
        let memory = NonNull::new(unsafe { std::alloc::alloc_zeroed(layout) })
            .unwrap_or_else(|| std::alloc::handle_alloc_error(layout));
        Self { memory, layout, len }
    }

    /// An arena filling the block, whose pieces live as long as the borrow.
    pub fn arena(&mut self) -> Arena<'_> {
        // SAFETY: the block is `len` bytes, aligned, and borrowed mutably for as long as the arena's pieces.
        unsafe { Arena::fill(self.memory.as_ptr(), self.len) }.expect("an owned block is aligned")
    }
}

impl Drop for OwnedBlock {
    fn drop(&mut self) {
        // SAFETY: allocated in `new` with this layout; nothing borrows it any more.
        unsafe { dealloc(self.memory.as_ptr(), self.layout) };
    }
}

impl Drop for Arena<'_> {
    fn drop(&mut self) {
        if let Mode::Measure(pieces) = &self.mode {
            for (memory, layout) in pieces.borrow_mut().drain(..) {
                // SAFETY: allocated in `slice` with this layout, and every reference to it ended
                // with the measuring call.
                unsafe { dealloc(memory.as_ptr(), layout) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(arena: &Arena<'_>) -> Result<(), Full> {
        arena.slice(3, 1u8)?;
        arena.slice(5, 2.0f64)?;
        arena.str("bones")?;
        arena.slice(0, [0u32; 4])?;
        Ok(())
    }

    #[test]
    fn a_fill_takes_what_was_measured() {
        let size = Arena::measure(build).expect("measured");
        assert_eq!(size, 64, "3 bytes, padding to 8, 40 bytes, 5 bytes, rounded to the alignment");
        let mut block = OwnedBlock::new(size);
        let arena = block.arena();
        build(&arena).expect("fits");
        assert_eq!(arena.used(), size);
        assert_eq!(arena.slice(64, 0u8), Err(Full), "the block is full");
    }
}
