//! Which parts of the memory can be read.

use std::ops::Range;

use crate::{Memory, MemoryError};

/// Memory that also knows where something can be read, so that it can be searched.
pub trait Regions: Memory {
    /// All parts that can be read, in the order of their addresses. Two parts may touch.
    fn regions(&self) -> Result<Vec<Range<u32>>, MemoryError>;
}

/// What the system says about the memory from one address on.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug)]
pub(super) struct Region {
    pub start: u64,
    pub size: u64,
    pub committed: bool,
    pub protection: u32,
}

#[cfg(any(windows, test))]
impl Region {
    fn end(&self) -> u64 {
        self.start.saturating_add(self.size)
    }

    /// Guarded pages must never be touched: that would remove the guard, which the game needs to let its stacks grow.
    // Utils.au3: ScanMemoryForPattern
    fn is_readable(&self) -> bool {
        const GUARD: u32 = 0x100;
        self.committed
            && self.protection & GUARD == 0
            && matches!(
                self.protection & 0xFF,
                0x02 | 0x04 | 0x08 | 0x20 | 0x40 | 0x80
            )
    }
}

/// How many of `size` bytes can be read from `address` on, before the first one that cannot.
/// `query` gives the region an address lies in, or `None` behind the last one.
#[cfg(any(windows, test))]
pub(super) fn readable_size(
    address: u32,
    size: usize,
    mut query: impl FnMut(u32) -> Option<Region>,
) -> usize {
    let start = u64::from(address);
    let end = start.saturating_add(size as u64);
    let mut position = start;
    while position < end {
        let region = u32::try_from(position).ok().and_then(&mut query);
        match region {
            Some(region) if region.is_readable() && region.end() > position => {
                position = region.end().min(end);
            }
            _ => break,
        }
    }
    (position - start) as usize
}

/// All regions that can be read.
#[cfg(any(windows, test))]
pub(super) fn readable_regions(mut query: impl FnMut(u32) -> Option<Region>) -> Vec<Range<u32>> {
    let mut found = Vec::new();
    let mut position = 0;
    while let Some(region) = query(position) {
        if region.is_readable() {
            let end = u32::try_from(region.end()).unwrap_or(u32::MAX);
            found.push(position..end);
        }
        match u32::try_from(region.end()) {
            Ok(end) if end > position => position = end,
            // The end of the 32-bit addresses
            _ => break,
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const READ_WRITE: u32 = 0x04;
    const NO_ACCESS: u32 = 0x01;
    const GUARDED: u32 = 0x104;

    /// A made-up system. Like the real one it answers with the page of the address as the start.
    fn system(regions: &[(u64, u64, bool, u32)]) -> impl Fn(u32) -> Option<Region> + '_ {
        move |address| {
            let page = u64::from(address & !0xFFF);
            regions
                .iter()
                .find(|(start, end, ..)| (*start..*end).contains(&page))
                .map(|&(_, end, committed, protection)| Region {
                    start: page,
                    size: end - page,
                    committed,
                    protection,
                })
        }
    }

    #[test]
    fn a_read_ends_where_the_memory_cannot_be_read() {
        let regions = [
            (0, 0x1000, false, 0),
            (0x1000, 0x3000, true, READ_WRITE),
            (0x3000, 0x4000, true, 0x20),
            (0x4000, 0x5000, true, GUARDED),
            (0x5000, 0x6000, true, READ_WRITE),
            (0x6000, 0x7000, true, NO_ACCESS),
        ];
        let size = |address, size| readable_size(address, size, system(&regions));

        assert_eq!(size(0x1010, 0x20), 0x20);
        // Across two regions that touch, up to the guarded page
        assert_eq!(size(0x2FF0, 0x5000), 0x1010);
        assert_eq!(size(0x4000, 4), 0);
        assert_eq!(size(0x5FFE, 4), 2);
        assert_eq!(size(0x0, 4), 0);
        // Nothing is known there
        assert_eq!(size(0x9000, 4), 0);
    }

    #[test]
    fn a_read_stops_at_the_end_of_the_addresses() {
        let regions = [(0xFFFF_F000, 0x1_0000_0000, true, READ_WRITE)];
        assert_eq!(readable_size(0xFFFF_FFFE, 8, system(&regions)), 2);
    }

    #[test]
    fn only_regions_that_can_be_read_are_listed() {
        let regions = [
            (0, 0x1000, false, 0),
            (0x1000, 0x3000, true, READ_WRITE),
            (0x3000, 0x4000, true, GUARDED),
            (0x4000, 0x5000, true, 0x80),
            (0x5000, 0x6000, true, 0x10),
            (0x6000, 0x1_0000_0000, false, 0),
        ];
        assert_eq!(
            readable_regions(system(&regions)),
            [0x1000..0x3000, 0x4000..0x5000]
        );
    }
}
