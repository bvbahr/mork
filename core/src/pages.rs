//! The mesh pages the client draws from, and the ones it has yet to copy to its GPU. The client
//! keeps a copy of every page where the session block has it, and draws runs of the live pages it
//! sees in one call (D-ZS43UVPNS5JBWJAV, D-ZNEPML7YU2PGJMU4); this is what tells it what changed
//! since it last looked.
//!
//! The live pages are kept grouped by sector, a cube of `SECTOR_CHUNKS` chunks a side aligned to
//! the world, each sector's pages in one chain: the client's cull tests a sector's box once and
//! examines only the pages of the sectors it may see, so pages out of view cost it nothing. The
//! grouping is kept here, where pages are shown and hidden, at O(1) a page; a copy the client
//! kept from the changes would drift from this one (D-KFVSEX4SLQPSYIIH). A mesh's pages are put
//! together at the head of their sector's chain, so a chunk's pages sit side by side and the
//! client tests each chunk once.
//!
//! The API thread's own: pages become live when their mesh is delivered and stop being so when
//! it is retired, both in a pump. The lists are laid in the session block with the replica's
//! other tables, sized from the session's pages and chunks (D-PSG42SGCEEZ762OS).

use crate::actors::arena::{Arena, Full};
use crate::session::{NO_PAGE, SECTOR_CHUNKS};
use crate::stack::Stack;
use crate::world::ChunkPos;
use crate::world::table::{self, PosTable};

/// A sector that holds live pages: its lowest chunk, the first page of its chain and how many
/// pages the chain holds. Every chunk of the sector lies from `low` to `low` plus
/// `MORK_SECTOR_CHUNKS - 1` on each axis.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkTerrainSector {
    pub low: [i32; 3],
    pub first: u32,
    pub pages: u32,
    /// How many of them hold buildings' trim, which reaches out of its chunk.
    pub trim_pages: u32,
}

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

pub struct PageList<'a> {
    /// The sectors that hold live pages, in no order.
    sectors: Stack<'a, MorkTerrainSector>,
    /// Each held sector's place in `sectors`, by the sector's key (`sector_of`). A sector is held
    /// only while a chunk of it has a live mesh, so there are never more than the chunks held.
    sector_at: PosTable<u32, &'a mut [table::Entry<u32>]>,
    /// The page after each live page in its sector's chain, or `NO_PAGE`.
    next: &'a mut [u32],
    /// The page before each live page in its sector's chain, or `NO_PAGE` for the first.
    previous: &'a mut [u32],
    live: usize,
    /// Pages whose contents the client has not copied, each once, so it never holds more than
    /// the session's pages.
    dirty: Stack<'a, u32>,
    copy: &'a mut [Copying],
}

/// What the client must do to its copy: the live pages by sector and the pages to copy. Valid
/// until the next pump.
pub struct PagesView<'a> {
    pub sectors: &'a [MorkTerrainSector],
    /// The page after each page in its sector's chain, or `NO_PAGE`: one for every page of the
    /// session, meaningful for the live ones alone.
    pub next_live: &'a [u32],
    pub live_count: usize,
    pub dirty: &'a [u32],
}

/// The key of the sector `chunk` lies in.
fn sector_of(chunk: ChunkPos) -> ChunkPos {
    ChunkPos::new(
        chunk.x.div_euclid(SECTOR_CHUNKS),
        chunk.y.div_euclid(SECTOR_CHUNKS),
        chunk.z.div_euclid(SECTOR_CHUNKS),
    )
}

/// The key of the sector whose lowest chunk is `low`.
fn key_of(low: [i32; 3]) -> ChunkPos {
    sector_of(ChunkPos::new(low[0], low[1], low[2]))
}

impl<'a> PageList<'a> {
    /// The lists of a session of `pages` pages and `chunks` chunks held, laid in the arena's block.
    pub fn new(arena: &Arena<'a>, pages: u32, chunks: u32) -> Result<Self, Full> {
        let (pages, chunks) = (pages as usize, chunks as usize);
        let empty = MorkTerrainSector { low: [0; 3], first: NO_PAGE, pages: 0, trim_pages: 0 };
        Ok(Self {
            sectors: Stack::new(arena, chunks, empty)?,
            sector_at: PosTable::in_arena(arena, chunks)?,
            next: arena.slice(pages, NO_PAGE)?,
            previous: arena.slice(pages, NO_PAGE)?,
            live: 0,
            dirty: Stack::new(arena, pages, 0)?,
            copy: arena.slice(pages, Copying::Clean)?,
        })
    }

    pub fn live_count(&self) -> usize {
        self.live
    }

    /// Makes the pages of a mesh of `chunk` live, `trim_pages` of them of trim, together at the head of its
    /// sector's chain, and due to be copied.
    pub fn show(&mut self, chunk: ChunkPos, pages: impl IntoIterator<Item = u32>, trim_pages: u32) {
        let mut pages = pages.into_iter().peekable();
        if pages.peek().is_none() {
            return;
        }
        let at = self.sector(chunk);
        self.sectors.get_mut(at).trim_pages += trim_pages;
        let mut after = NO_PAGE;
        for page in pages {
            let sector = self.sectors.get_mut(at);
            let link = if after == NO_PAGE { &mut sector.first } else { &mut self.next[after as usize] };
            let next = std::mem::replace(link, page);
            sector.pages += 1;
            (self.previous[page as usize], self.next[page as usize]) = (after, next);
            if next != NO_PAGE {
                self.previous[next as usize] = page;
            }
            self.live += 1;
            after = page;
            if std::mem::replace(&mut self.copy[page as usize], Copying::Due) == Copying::Clean {
                self.dirty.push(page);
            }
        }
    }

    /// The place of the sector `chunk` lies in, held from now on if it was not.
    fn sector(&mut self, chunk: ChunkPos) -> usize {
        let key = sector_of(chunk);
        if let Some(at) = self.sector_at.get(key) {
            return at as usize;
        }
        let at = self.sectors.len();
        let low = [key.x, key.y, key.z].map(|axis| axis * SECTOR_CHUNKS);
        self.sectors.push(MorkTerrainSector { low, first: NO_PAGE, pages: 0, trim_pages: 0 });
        let place = u32::try_from(at).expect("the chunks held are u32");
        self.sector_at.insert(key, place).expect("a sector is held only while a chunk of it is");
        at
    }

    /// Stops drawing the pages of a mesh of `chunk`, shown with as many of trim; call before they are freed.
    pub fn hide(&mut self, chunk: ChunkPos, pages: impl IntoIterator<Item = u32>, trim_pages: u32) {
        let mut pages = pages.into_iter().peekable();
        if pages.peek().is_none() {
            return;
        }
        let key = sector_of(chunk);
        let at = self.sector_at.get(key).expect("a live page's sector is held") as usize;
        let trim = &mut self.sectors.get_mut(at).trim_pages;
        *trim = trim.checked_sub(trim_pages).expect("the trim hidden was live in its chunk's sector");
        for page in pages {
            let previous = std::mem::replace(&mut self.previous[page as usize], NO_PAGE);
            let next = std::mem::replace(&mut self.next[page as usize], NO_PAGE);
            let sector = self.sectors.get_mut(at);
            if previous == NO_PAGE {
                assert_eq!(sector.first, page, "page {page} was live in its chunk's sector");
                sector.first = next;
            } else {
                self.next[previous as usize] = next;
            }
            if next != NO_PAGE {
                self.previous[next as usize] = previous;
            }
            // A page hidden under another sector's chunk would otherwise unlink unseen.
            sector.pages = sector.pages.checked_sub(1).expect("the pages hidden were live in their chunk's sector");
            self.live -= 1;
            // Its memory goes back to the workers; the client must not read it.
            if self.copy[page as usize] == Copying::Due {
                self.copy[page as usize] = Copying::Withdrawn;
            }
        }
        if self.sectors.as_slice()[at].pages == 0 {
            self.sector_at.remove(key);
            self.sectors.swap_remove(at);
            if let Some(moved) = self.sectors.as_slice().get(at) {
                let place = u32::try_from(at).expect("the chunks held are u32");
                self.sector_at.insert(key_of(moved.low), place).expect("the moved sector is held");
            }
        }
    }

    pub fn view(&mut self) -> PagesView<'_> {
        let copy = &mut self.copy;
        self.dirty.retain(|page| {
            let due = copy[page as usize] == Copying::Due;
            if !due {
                copy[page as usize] = Copying::Clean;
            }
            due
        });
        PagesView {
            sectors: self.sectors.as_slice(),
            next_live: self.next,
            live_count: self.live,
            dirty: self.dirty.as_slice(),
        }
    }

    /// The client has copied what the last view told it to.
    pub fn taken(&mut self) {
        for &page in self.dirty.as_slice() {
            self.copy[page as usize] = Copying::Clean;
        }
        self.dirty.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::arena::OwnedBlock;

    const PAGES: u32 = 4;
    const CHUNKS: u32 = 4;
    const ROOM: usize = 1024;
    const ORIGIN: ChunkPos = ChunkPos::new(0, 0, 0);

    /// A page shown, hidden and shown again before the client looks is listed once, so the list
    /// never outgrows the session's pages.
    #[test]
    fn a_page_shown_again_before_it_is_taken_is_listed_once() {
        let mut block = OwnedBlock::new(ROOM);
        let mut list = PageList::new(&block.arena(), PAGES, CHUNKS).expect("room");
        for _ in 0..3 {
            list.show(ORIGIN, [1, 2], 0);
            list.hide(ORIGIN, [1, 2], 0);
        }
        list.show(ORIGIN, [1, 2], 0);
        let view = list.view();
        let mut dirty = view.dirty.to_vec();
        dirty.sort_unstable();
        assert_eq!(dirty, [1, 2]);
        assert_eq!(view.live_count, 2);
    }

    /// A page retired before the client looked is not for it to copy.
    #[test]
    fn a_page_hidden_before_it_is_taken_is_not_listed() {
        let mut block = OwnedBlock::new(ROOM);
        let mut list = PageList::new(&block.arena(), PAGES, CHUNKS).expect("room");
        list.show(ORIGIN, [0], 0);
        list.show(ORIGIN, [3], 0);
        list.hide(ORIGIN, [0], 0);
        assert_eq!(list.view().dirty, [3]);
        list.taken();
        // Once dropped from the list, the page is listed again when it is next shown.
        list.show(ORIGIN, [0], 0);
        assert_eq!(list.view().dirty, [0]);
    }

    /// A mesh with no pages holds no sector.
    #[test]
    fn a_mesh_of_no_pages_holds_no_sector() {
        let mut block = OwnedBlock::new(ROOM);
        let mut list = PageList::new(&block.arena(), PAGES, CHUNKS).expect("room");
        list.show(ORIGIN, [], 0);
        assert_eq!(list.view().sectors, []);
    }

    /// The grouping's contract, which the client's cull rests on, held through a seeded churn of
    /// meshes shown and hidden across sectors on both sides of zero: every live page lies in
    /// exactly one sector's chain, its chunk in that sector's box, each chain is as long as its
    /// count says and a mesh's pages sit together, and the counts add up to the live pages. It
    /// takes in a page shown, hidden and shown again before it is taken, and sectors emptied and
    /// held again.
    #[test]
    fn the_live_pages_stay_grouped_by_sector_through_churn() {
        const SESSION_PAGES: u32 = 512;
        // A grid of chunks 3 apart from -5 to 4, so that sectors hold one chunk or several.
        let chunks: Vec<ChunkPos> =
            (0..48).map(|at| ChunkPos::new(at % 4 * 3 - 5, at / 4 % 3 * 3 - 4, at / 12 * 3 - 5)).collect();
        let mut block = OwnedBlock::new(64 * 1024);
        let held = u32::try_from(chunks.len()).expect("small");
        let mut list = PageList::new(&block.arena(), SESSION_PAGES, held).expect("room");
        // The chunk each page is live for, and each chunk's mesh as its pages.
        let mut chunk_of: Vec<Option<ChunkPos>> = vec![None; SESSION_PAGES as usize];
        let mut meshes: Vec<Vec<u32>> = vec![Vec::new(); chunks.len()];
        let mut free: Vec<u32> = (0..SESSION_PAGES).rev().collect();
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut random = |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            usize::try_from(seed % below as u64).expect("below a usize")
        };
        // Pages hidden since the client last took the view, and how often the churn did what the
        // contract is most likely to break at.
        let mut hidden_untaken = std::collections::HashSet::new();
        let (mut shown_again_untaken, mut sectors_emptied) = (0, 0);
        for step in 0..4000 {
            let at = random(chunks.len());
            let chunk = chunks[at];
            let fresh: Vec<u32> = if random(3) == 0 {
                // Let go: its mesh is hidden alone.
                Vec::new()
            } else {
                // A new mesh is shown before the old one is hidden, as the replica delivers one.
                (0..random(4)).filter_map(|_| free.pop()).collect()
            };
            shown_again_untaken += fresh.iter().filter(|page| hidden_untaken.contains(*page)).count();
            list.show(chunk, fresh.iter().copied(), trim_of(&fresh));
            for &page in &fresh {
                chunk_of[page as usize] = Some(chunk);
            }
            let old = std::mem::replace(&mut meshes[at], fresh);
            let sectors = list.view().sectors.len();
            list.hide(chunk, old.iter().copied(), trim_of(&old));
            sectors_emptied += usize::from(list.view().sectors.len() < sectors);
            for &page in &old {
                chunk_of[page as usize] = None;
            }
            hidden_untaken.extend(old.iter().copied());
            free.extend(old);
            if step % 5 == 0 {
                list.view();
                list.taken();
                hidden_untaken.clear();
            }
            holds_the_contract(&mut list, &chunk_of, &meshes);
        }
        assert!(shown_again_untaken > 0 && sectors_emptied > 0, "the churn reached the cases it is for");
    }

    /// How many of a mesh's pages the churn says are trim.
    fn trim_of(mesh: &[u32]) -> u32 {
        u32::try_from(mesh.len() / 2).expect("small")
    }

    fn holds_the_contract(list: &mut PageList<'_>, chunk_of: &[Option<ChunkPos>], meshes: &[Vec<u32>]) {
        let view = list.view();
        let mut seen = vec![false; chunk_of.len()];
        let mut sum = 0;
        let mut keys = std::collections::HashSet::new();
        for sector in view.sectors {
            assert!(sector.pages > 0, "a held sector holds pages");
            assert!(keys.insert(key_of(sector.low)), "a sector is held once");
            assert!(sector.low.iter().all(|axis| axis.rem_euclid(SECTOR_CHUNKS) == 0), "a sector is aligned");
            let (mut page, mut walked) = (sector.first, 0);
            while page != NO_PAGE {
                assert!(!std::mem::replace(&mut seen[page as usize], true), "page {page} is in one chain once");
                let chunk = chunk_of[page as usize].expect("a page in a chain is live");
                let within = [chunk.x, chunk.y, chunk.z]
                    .iter()
                    .zip(sector.low)
                    .all(|(&at, low)| (low..low + SECTOR_CHUNKS).contains(&at));
                assert!(within, "page {page}'s chunk lies in its sector");
                walked += 1;
                page = view.next_live[page as usize];
            }
            assert_eq!(walked, sector.pages, "a chain is as long as its count");
            let is_here = |mesh: &&Vec<u32>| {
                let first = mesh.first().and_then(|&page| chunk_of[page as usize]);
                first.is_some_and(|chunk| sector_of(chunk) == key_of(sector.low))
            };
            let trim: u32 = meshes.iter().filter(is_here).map(|mesh| trim_of(mesh)).sum();
            assert_eq!(sector.trim_pages, trim, "a sector counts the trim of its meshes");
            sum += walked as usize;
        }
        assert_eq!(sum, view.live_count, "the counts add up to the live pages");
        let live = chunk_of.iter().filter(|chunk| chunk.is_some()).count();
        assert_eq!(view.live_count, live, "every live page is in a chain");
        // A mesh's pages follow each other in their chain, in the mesh's order.
        for mesh in meshes {
            for pair in mesh.windows(2) {
                assert_eq!(view.next_live[pair[0] as usize], pair[1], "a mesh's pages sit together");
            }
        }
        let sectors = view.sectors.to_vec();
        for (at, sector) in sectors.iter().enumerate() {
            let place = u32::try_from(at).expect("small");
            assert_eq!(list.sector_at.get(key_of(sector.low)), Some(place), "the table finds each sector's place");
        }
    }

    /// As many sectors as chunks held fit, and emptying them in any order keeps the table's places.
    #[test]
    fn the_sectors_fill_to_the_chunks_held_and_empty_again() {
        let mut block = OwnedBlock::new(ROOM);
        let mut list = PageList::new(&block.arena(), PAGES, CHUNKS).expect("room");
        let apart = |at: u32| ChunkPos::new(i32::try_from(at).expect("small") * SECTOR_CHUNKS - 8, -1, 5);
        let mut chunk_of = vec![None; PAGES as usize];
        for page in 0..CHUNKS {
            list.show(apart(page), [page], 0);
            chunk_of[page as usize] = Some(apart(page));
        }
        assert_eq!(list.view().sectors.len(), CHUNKS as usize);
        for page in [1, 3, 0, 2] {
            list.hide(apart(page), [page], 0);
            chunk_of[page as usize] = None;
            holds_the_contract(&mut list, &chunk_of, &[]);
        }
        assert_eq!(list.view().sectors, []);
    }
}
