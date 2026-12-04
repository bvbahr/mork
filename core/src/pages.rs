//! The mesh pages the client draws, and the ones it has yet to copy to its GPU. The client keeps a
//! copy of every page where the session block has it, and draws the live list in one call
//! (D-ZS43UVPNS5JBWJAV); this is what tells it what changed since it last looked.
//!
//! The API thread's own: pages become live when their mesh is delivered and stop being so when
//! it is retired, both in a pump.

const NOT_LIVE: u32 = u32::MAX;

/// Where a page stands with the client's copy.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Copying {
    /// Not in the dirty list.
    Clean,
    /// In the dirty list, to be copied.
    Due,
    /// In the dirty list, but retired before it was copied: its memory is the workers' again, so
    /// it is dropped from the list at the next view.
    Withdrawn,
}

pub struct PageList {
    /// The pages drawn, in no order.
    live: Vec<u32>,
    /// Where each page is in `live`, or `NOT_LIVE`.
    live_at: Vec<u32>,
    /// `live` changed since the client last took the view.
    live_changed: bool,
    /// Pages whose contents the client has not copied, each once, so it never holds more than
    /// the session's pages.
    dirty: Vec<u32>,
    copy: Vec<Copying>,
}

/// What the client must do to its copy: the live list, whether it changed, and the pages to copy.
/// Valid until the next pump.
pub struct PagesView<'a> {
    pub live: &'a [u32],
    pub live_changed: bool,
    pub dirty: &'a [u32],
}

impl PageList {
    /// Made with the session, which is loading, not play.
    pub fn new(pages: u32) -> Self {
        Self {
            live: Vec::with_capacity(pages as usize),
            live_at: vec![NOT_LIVE; pages as usize],
            live_changed: false,
            dirty: Vec::with_capacity(pages as usize),
            copy: vec![Copying::Clean; pages as usize],
        }
    }

    pub fn live_count(&self) -> usize {
        self.live.len()
    }

    /// Makes a mesh's pages live, and due to be copied.
    pub fn show(&mut self, pages: impl IntoIterator<Item = u32>) {
        for page in pages {
            self.live_at[page as usize] = u32::try_from(self.live.len()).expect("pages are u32");
            self.live.push(page);
            if std::mem::replace(&mut self.copy[page as usize], Copying::Due) == Copying::Clean {
                self.dirty.push(page);
            }
            self.live_changed = true;
        }
    }

    /// Stops drawing a mesh's pages; call before they are freed.
    pub fn hide(&mut self, pages: impl IntoIterator<Item = u32>) {
        for page in pages {
            let at = std::mem::replace(&mut self.live_at[page as usize], NOT_LIVE);
            assert_ne!(at, NOT_LIVE, "page {page} was live");
            self.live.swap_remove(at as usize);
            if let Some(&moved) = self.live.get(at as usize) {
                self.live_at[moved as usize] = at;
            }
            // Its memory goes back to the workers; the client must not read it.
            if self.copy[page as usize] == Copying::Due {
                self.copy[page as usize] = Copying::Withdrawn;
            }
            self.live_changed = true;
        }
    }

    pub fn view(&mut self) -> PagesView<'_> {
        let copy = &mut self.copy;
        self.dirty.retain(|&page| {
            let due = copy[page as usize] == Copying::Due;
            if !due {
                copy[page as usize] = Copying::Clean;
            }
            due
        });
        PagesView { live: &self.live, live_changed: self.live_changed, dirty: &self.dirty }
    }

    /// The client has copied what the last view told it to.
    pub fn taken(&mut self) {
        for &page in &self.dirty {
            self.copy[page as usize] = Copying::Clean;
        }
        self.dirty.clear();
        self.live_changed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGES: u32 = 4;

    /// A page shown, hidden and shown again before the client looks is listed once, so the list
    /// never outgrows the session's pages.
    #[test]
    fn a_page_shown_again_before_it_is_taken_is_listed_once() {
        let mut list = PageList::new(PAGES);
        for _ in 0..3 {
            list.show([1, 2]);
            list.hide([1, 2]);
        }
        list.show([1, 2]);
        let view = list.view();
        let mut dirty = view.dirty.to_vec();
        dirty.sort_unstable();
        assert_eq!(dirty, [1, 2]);
        assert_eq!(view.live.len(), 2);
    }

    /// A page retired before the client looked is not for it to copy.
    #[test]
    fn a_page_hidden_before_it_is_taken_is_not_listed() {
        let mut list = PageList::new(PAGES);
        list.show([0]);
        list.show([3]);
        list.hide([0]);
        assert_eq!(list.view().dirty, [3]);
        list.taken();
        // Once dropped from the list, the page is listed again when it is next shown.
        list.show([0]);
        assert_eq!(list.view().dirty, [0]);
    }
}
