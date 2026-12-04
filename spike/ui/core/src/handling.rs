//! Handling time: every move is a job that takes time, so carrying and sorting cost something.
//! A move reaches into where the item lies, reaches into where it goes, and handles each cell of
//! its footprint. The seconds for each part are content; the client previews with this rule and a
//! server would schedule with it, so a time shown is the time taken.

use core::ffi::c_char;

use crate::grid::{Error, Result};

/// The most places content may name a reach for.
pub const MAX_PLACES: usize = 16;

/// What reaching into one place takes. `place` is NUL-terminated, as the host names its places.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MorkReach {
    pub place: [c_char; 16],
    pub seconds: f32,
}

/// The handling times content sets.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MorkHandling {
    /// Seconds per cell of the moving item's footprint.
    pub per_cell: f32,
    pub place_count: i32,
    pub places: [MorkReach; MAX_PLACES],
}

impl MorkHandling {
    /// The index of the place named `name`, if content gives it a reach.
    pub fn place(&self, name: &[u8]) -> Option<usize> {
        self.places[..self.place_count.clamp(0, MAX_PLACES as i32) as usize].iter().position(|entry| {
            let length = entry.place.iter().position(|&c| c == 0).unwrap_or(entry.place.len());
            entry.place[..length].iter().map(|&c| c as u8).eq(name.iter().copied())
        })
    }

    /// How long moving an item of `cells` cells from place `from` to place `to` takes.
    pub fn seconds(&self, from: usize, to: usize, cells: i32) -> Result<f32> {
        let count = self.place_count.clamp(0, MAX_PLACES as i32) as usize;
        if from >= count || to >= count {
            return Err(Error::NotFound);
        }
        if cells < 1 {
            return Err(Error::InvalidFootprint);
        }
        Ok(self.places[from].seconds + self.places[to].seconds + self.per_cell * cells as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn handling() -> MorkHandling {
        let mut handling = MorkHandling { per_cell: 0.25, place_count: 2, ..Default::default() };
        for (index, (name, seconds)) in [(&b"pockets"[..], 0.5), (&b"floor"[..], 1.0)].into_iter().enumerate() {
            for (slot, &byte) in handling.places[index].place.iter_mut().zip(name) {
                *slot = byte as c_char;
            }
            handling.places[index].seconds = seconds;
        }
        handling
    }

    #[test]
    fn a_move_takes_both_reaches_and_its_cells() {
        let h = handling();
        assert_eq!(h.seconds(0, 1, 4), Ok(0.5 + 1.0 + 1.0));
        assert_eq!(h.seconds(1, 1, 1), Ok(2.25));
    }

    #[test]
    fn places_are_found_by_name_and_unknown_ones_refused() {
        let h = handling();
        assert_eq!(h.place(b"floor"), Some(1));
        assert_eq!(h.place(b"flo"), None);
        assert_eq!(h.seconds(0, 2, 1), Err(Error::NotFound));
        assert_eq!(h.seconds(0, 1, 0), Err(Error::InvalidFootprint));
    }
}
