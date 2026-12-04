//! The mesh pages the client draws, and the ones it has yet to copy to its GPU. The client keeps a
//! copy of every page where the session block has it, and draws the live list in one call
//! (D-ZS43UVPNS5JBWJAV); this is what tells it what changed since it last looked.
//!
//! The API thread's own: pages become live when their mesh is delivered and stop being so when
//! it is retired, both in a pump.

use crate::session::{ApiSide, NO_PAGE};

const NOT_LIVE: u32 = u32::MAX;

pub struct PageList {
    /// The pages drawn, in no order.
    live: Vec<u32>,
    /// Where each page is in `live`, or `NOT_LIVE`.
    live_at: Vec<u32>,
    /// `live` changed since the client last took the view.
    live_changed: bool,
    /// Pages whose contents the client has not copied, and a flag per page saying so; a page
    /// retired before it was copied keeps its place in the list, unflagged, until the next view.
    dirty: Vec<u32>,
    is_dirty: Vec<bool>,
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
            is_dirty: vec![false; pages as usize],
        }
    }

    pub fn live_count(&self) -> usize {
        self.live.len()
    }

    /// Makes the chain of pages from `first` live, and due to be copied.
    pub fn show(&mut self, api: &ApiSide, first: u32) {
        let mut page = first;
        while page != NO_PAGE {
            self.live_at[page as usize] = u32::try_from(self.live.len()).expect("pages are u32");
            self.live.push(page);
            if !std::mem::replace(&mut self.is_dirty[page as usize], true) {
                self.dirty.push(page);
            }
            self.live_changed = true;
            page = api.next_page(page);
        }
    }

    /// Stops drawing the chain of pages from `first`; call before its pages are freed.
    pub fn hide(&mut self, api: &ApiSide, first: u32) {
        let mut page = first;
        while page != NO_PAGE {
            let at = std::mem::replace(&mut self.live_at[page as usize], NOT_LIVE);
            assert_ne!(at, NOT_LIVE, "page {page} was live");
            self.live.swap_remove(at as usize);
            if let Some(&moved) = self.live.get(at as usize) {
                self.live_at[moved as usize] = at;
            }
            // Its memory goes back to the workers; the client must not read it.
            self.is_dirty[page as usize] = false;
            self.live_changed = true;
            page = api.next_page(page);
        }
    }

    pub fn view(&mut self) -> PagesView<'_> {
        let is_dirty = &self.is_dirty;
        self.dirty.retain(|&page| is_dirty[page as usize]);
        PagesView { live: &self.live, live_changed: self.live_changed, dirty: &self.dirty }
    }

    /// The client has copied what the last view told it to.
    pub fn taken(&mut self) {
        for &page in &self.dirty {
            self.is_dirty[page as usize] = false;
        }
        self.dirty.clear();
        self.live_changed = false;
    }
}
