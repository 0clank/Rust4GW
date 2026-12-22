//! What can be told about a client before the scan: whether the AutoIt version has modified it, and who plays in it.

use super::Regions;
use crate::MemoryError;

/// The original searches only regions that begin below this address.
// Utils.au3: ScanMemoryForPattern
const SEARCH_END: u32 = 0x01F0_0000;
/// The code of the program begins behind its header.
// GWA2_Assembly.au3: GetGameProcessBaseAddress
const CODE: u32 = 0x1000;

// GWA2_Assembly.au3: GWA2_REFORGED_HEADER_STRING
const MARKER: &[u8] = b"GWA2RAPI";
/// Where the original puts its marker if there is room, counted from the code.
// GWA2_Assembly.au3: ExecutePatternScan
const MARKER_PLACE: u32 = 0x9E_4000;

/// Code that uses the address of the character name. Tried in this order.
// GWA2_Assembly.au3: ScanForCharname
const NAME_PATTERNS: [&[u8]; 3] = [
    &[0x6A, 0x14, 0x56, 0x68],
    &[0x6A, 0x14, 0xFF, 0x75, 0x18, 0x68],
    &[0x00, 0xE2, 0x08, 0x78],
];
/// From the start of a match to the address of the name. The original uses it for all three patterns, although the second one
/// is 6 bytes long.
const NAME_POINTER: u32 = 4;
/// In UTF-16 units.
const NAME_LENGTH: usize = 30;

/// Whether the AutoIt version has put its code into this client. Such a client must not be modified again.
///
/// Looks in more places than the original: that one puts the marker into new memory if its fixed place is taken, which can lie
/// above the addresses it searches.
// GWA2_Assembly.au3: ExecutePatternScan
pub fn is_modified_by_autoit(memory: &dyn Regions, module_base: u32) -> Result<bool, MemoryError> {
    let fixed = module_base.wrapping_add(CODE).wrapping_add(MARKER_PLACE);
    if marker_at(memory, fixed)? {
        return Ok(true);
    }
    // New memory is a region of its own, with the marker at its start
    for region in memory.regions()? {
        if marker_at(memory, region.start)? {
            return Ok(true);
        }
    }
    Ok(find(memory, module_base, MARKER)?.is_some())
}

fn marker_at(memory: &dyn Regions, address: u32) -> Result<bool, MemoryError> {
    let mut bytes = [0; MARKER.len()];
    let read = read_or_nothing(memory, address, &mut bytes)?;
    Ok(read == MARKER.len() && bytes == MARKER)
}

/// The name of the character, or `None` if there is none yet, as before the first login.
// GWA2_Assembly.au3: ScanForCharname
pub fn character_name(
    memory: &dyn Regions,
    module_base: u32,
) -> Result<Option<String>, MemoryError> {
    for pattern in NAME_PATTERNS {
        if let Some(place) = find(memory, module_base, pattern)? {
            return name_from(memory, place.wrapping_add(NAME_POINTER));
        }
    }
    Ok(None)
}

/// Like the original, a pointer that leads nowhere means that there is no name.
fn name_from(memory: &dyn Regions, pointer: u32) -> Result<Option<String>, MemoryError> {
    let mut address = [0; 4];
    if read_or_nothing(memory, pointer, &mut address)? < address.len() {
        return Ok(None);
    }
    let address = u32::from_le_bytes(address);
    if address == 0 {
        return Ok(None);
    }
    let mut bytes = [0; NAME_LENGTH * 2];
    let read = read_or_nothing(memory, address, &mut bytes)?;
    let (units, _) = bytes[..read].as_chunks::<2>();
    let units: Vec<u16> = units.iter().map(|unit| u16::from_le_bytes(*unit)).collect();
    let end = units.iter().position(|unit| *unit == 0);
    let name = match end {
        Some(end) => &units[..end],
        None if units.len() == NAME_LENGTH => &units[..],
        // Cut off by the end of the memory
        None => return Ok(None),
    };
    Ok(String::from_utf16(name)
        .ok()
        .filter(|name| !name.is_empty()))
}

/// Finds the first match and returns the address of its first byte.
///
/// The original counts places in a text from 1, so it subtracts 1 to get this address. Here places count from 0.
///
/// Like the original this compares text: it takes the bytes of upper and lower case letters as equal.
// Utils.au3: ScanMemoryForPattern
fn find(
    memory: &dyn Regions,
    module_base: u32,
    pattern: &[u8],
) -> Result<Option<u32>, MemoryError> {
    // Also covers the code if the program was loaded higher
    let end = SEARCH_END.max(module_base.saturating_add(CODE + 1));
    for region in memory.regions()? {
        if region.start >= end {
            break;
        }
        let mut bytes = vec![0; (region.end - region.start) as usize];
        let read = read_or_nothing(memory, region.start, &mut bytes)?;
        let place = bytes[..read]
            .windows(pattern.len())
            .position(|bytes| bytes.eq_ignore_ascii_case(pattern));
        if let Some(place) = place {
            return Ok(Some(region.start + place as u32));
        }
    }
    Ok(None)
}

/// The game runs on meanwhile, so a region can be gone when it is read. Only a closed client is an error.
fn read_or_nothing(
    memory: &dyn Regions,
    address: u32,
    buffer: &mut [u8],
) -> Result<usize, MemoryError> {
    match memory.read_some(address, buffer) {
        Err(MemoryError::Read { .. }) => Ok(0),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::*;
    use crate::Memory;
    use crate::fake::FakeMemory;

    const BASE: u32 = 0x0040_0000;
    const TEXT: u32 = 0x0040_1000;
    const NAME: u32 = 0x0500_0000;

    /// Made-up memory that knows its regions.
    #[derive(Default)]
    struct Client {
        memory: FakeMemory,
        regions: Vec<Range<u32>>,
        closed: bool,
    }

    impl Client {
        /// Regions must be added in the order of their addresses.
        fn with(mut self, address: u32, data: &[u8]) -> Self {
            self.memory.add(address, data);
            self.regions.push(address..address + data.len() as u32);
            self
        }
    }

    impl Memory for Client {
        fn read_some(&self, address: u32, buffer: &mut [u8]) -> Result<usize, MemoryError> {
            if self.closed {
                return Err(MemoryError::ProcessClosed);
            }
            self.memory.read_some(address, buffer)
        }

        fn write(&self, _: u32, _: &[u8]) -> Result<(), MemoryError> {
            panic!("nothing may be written here");
        }
    }

    impl Regions for Client {
        fn regions(&self) -> Result<Vec<Range<u32>>, MemoryError> {
            Ok(self.regions.clone())
        }
    }

    /// Code with a pattern at 0x20, followed by `after`.
    fn code(pattern: &[u8], after: u32) -> Vec<u8> {
        let mut code = vec![0x90; 0x20];
        code.extend(pattern);
        code.extend(after.to_le_bytes());
        code.extend([0x90; 0x20]);
        code
    }

    fn utf16(text: &str) -> Vec<u8> {
        let mut bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        bytes.resize(NAME_LENGTH * 2, 0);
        bytes
    }

    fn name(client: &Client) -> Result<Option<String>, MemoryError> {
        character_name(client, BASE)
    }

    #[test]
    fn the_name_is_read_through_the_first_and_third_pattern() {
        // `push 14; push esi; push <address>`, and the one the original tries last
        for pattern in [[0x6A, 0x14, 0x56, 0x68], [0x00, 0xE2, 0x08, 0x78]] {
            let client = Client::default()
                .with(TEXT, &code(&pattern, NAME))
                .with(NAME, &utf16("Zoë Of Ascalon"));
            assert_eq!(name(&client), Ok(Some("Zoë Of Ascalon".to_owned())));
        }
    }

    #[test]
    fn the_second_pattern_reads_its_pointer_as_the_original_does() {
        // 4 bytes behind the start of 6A 14 FF 75 18 68 are 18 68 and the first half of what follows
        let client = Client::default()
            .with(TEXT, &code(&[0x6A, 0x14, 0xFF, 0x75, 0x18, 0x68], 0x0500))
            .with(0x0500_6818, &utf16("Found"));
        assert_eq!(name(&client), Ok(Some("Found".to_owned())));
    }

    #[test]
    fn an_earlier_pattern_wins_even_if_a_later_one_lies_before_it() {
        let client = Client::default()
            .with(0x0001_0000, &code(&[0x00, 0xE2, 0x08, 0x78], 0x0600_0000))
            .with(TEXT, &code(&[0x6A, 0x14, 0x56, 0x68], NAME))
            .with(NAME, &utf16("First"))
            .with(0x0600_0000, &utf16("Third"));
        assert_eq!(name(&client), Ok(Some("First".to_owned())));
    }

    #[test]
    fn without_a_name_there_is_none() {
        let pattern = [0x6A, 0x14, 0x56, 0x68];
        let no_pattern = Client::default().with(TEXT, &[0x90; 0x40]);
        let no_pointer = Client::default().with(TEXT, &code(&pattern, 0));
        let empty = Client::default()
            .with(TEXT, &code(&pattern, NAME))
            .with(NAME, &utf16(""));
        for client in [no_pattern, no_pointer, empty] {
            assert_eq!(name(&client), Ok(None));
        }
    }

    #[test]
    fn a_broken_pointer_means_no_name() {
        let pattern = [0x6A, 0x14, 0x56, 0x68];
        let nowhere = Client::default().with(TEXT, &code(&pattern, 0xDEAD_0000));
        let cut_off = Client::default()
            .with(TEXT, &code(&pattern, NAME))
            .with(NAME, &utf16("Cut")[..6]);
        let no_text = Client::default()
            .with(TEXT, &code(&pattern, NAME))
            .with(NAME, &0xD800u16.to_le_bytes().repeat(NAME_LENGTH));
        let pointer_cut_off = Client::default().with(TEXT, &[0x6A, 0x14, 0x56, 0x68, 0, 0]);
        for client in [nowhere, cut_off, no_text, pointer_cut_off] {
            assert_eq!(name(&client), Ok(None));
        }
    }

    #[test]
    fn a_name_can_fill_all_of_its_place() {
        let long = "A".repeat(NAME_LENGTH);
        let mut bytes = utf16(&long);
        bytes.extend([b'B', 0]);
        let client = Client::default()
            .with(TEXT, &code(&[0x6A, 0x14, 0x56, 0x68], NAME))
            .with(NAME, &bytes);
        assert_eq!(name(&client), Ok(Some(long)));
    }

    #[test]
    fn a_clean_client_is_not_modified() {
        let client = Client::default()
            .with(TEXT, &code(b"GWA2RAP", 0))
            .with(NAME, &[0; 0x1000]);
        assert_eq!(is_modified_by_autoit(&client, BASE), Ok(false));
    }

    #[test]
    fn the_marker_is_found_wherever_the_original_puts_it() {
        let marked = b"GWA2RAPI\0\0\0\0\0\0\0\0";
        // Its fixed place, inside of a region too high for the search
        let high = 0x0300_0000;
        let mut inside = vec![0; 0x100];
        inside.extend(marked);
        let fixed = Client::default().with(high + 0x9E_5000 - 0x100, &inside);
        assert_eq!(is_modified_by_autoit(&fixed, high), Ok(true));

        // New memory, wherever the system had room
        let allocated = Client::default()
            .with(TEXT, &[0x90; 0x40])
            .with(0x2A00_0000, marked);
        assert_eq!(is_modified_by_autoit(&allocated, BASE), Ok(true));

        // Somewhere in the addresses that the original searches
        let searched = Client::default().with(TEXT, &code(marked, 0));
        assert_eq!(is_modified_by_autoit(&searched, BASE), Ok(true));
    }

    #[test]
    fn a_closed_client_is_an_error_and_not_a_clean_one() {
        let client = Client {
            closed: true,
            ..Client::default().with(TEXT, &[0x90; 0x40])
        };
        assert_eq!(
            is_modified_by_autoit(&client, BASE),
            Err(MemoryError::ProcessClosed)
        );
        assert_eq!(name(&client), Err(MemoryError::ProcessClosed));
    }
}
