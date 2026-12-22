//! Finding bytes in memory that was read.

use super::image::Block;

/// Reads bytes written in hexadecimal.
pub(super) fn parse(hex: &str) -> Option<Vec<u8>> {
    let digits: Option<Vec<u8>> = hex
        .chars()
        .map(|digit| digit.to_digit(16).map(|value| value as u8))
        .collect();
    let digits = digits?;
    let (pairs, rest) = digits.as_chunks::<2>();
    rest.is_empty()
        .then(|| pairs.iter().map(|[high, low]| high << 4 | low).collect())
}

/// Finds the first match of each pattern. `00` in a pattern matches anything.
///
/// The result is the **start of the match minus 1**: the original takes the address of the last byte and subtracts the length.
/// The offsets in the table count from there.
///
/// Like the original this never looks at a byte twice: after a byte that does not fit, a pattern begins again with the byte
/// after it. So `56 8B` is not found in `56 56 8B`. The offsets were made for what is found this way.
// GWA2_Assembly.au3: AssemblerCreateScanProcedure, GetScannedAddress
pub(super) fn find_all(blocks: &[Block], patterns: &[Vec<u8>]) -> Vec<Option<u32>> {
    let mut results = vec![None; patterns.len()];
    // Which patterns can begin with a byte, so that all are searched in one pass
    let mut beginning_with: Vec<Vec<usize>> = vec![Vec::new(); 256];
    for (index, pattern) in patterns.iter().enumerate() {
        for (byte, list) in beginning_with.iter_mut().enumerate() {
            if pattern
                .first()
                .is_some_and(|first| matches(*first, byte as u8))
            {
                list.push(index);
            }
        }
    }
    for block in blocks {
        // From where on each pattern may begin
        let mut next = vec![0; patterns.len()];
        for (position, byte) in block.bytes.iter().enumerate() {
            for &index in &beginning_with[usize::from(*byte)] {
                if results[index].is_some() || position < next[index] {
                    continue;
                }
                let pattern = &patterns[index];
                let bytes = &block.bytes[position..];
                let wrong = pattern
                    .iter()
                    .zip(bytes)
                    .position(|(wanted, byte)| !matches(*wanted, *byte));
                match wrong {
                    Some(offset) => next[index] = position + offset + 1,
                    None if bytes.len() >= pattern.len() => {
                        let start = block.address.wrapping_add(position as u32);
                        results[index] = Some(start.wrapping_sub(1));
                    }
                    // The block ends inside of the pattern
                    None => next[index] = block.bytes.len(),
                }
            }
        }
    }
    results
}

fn matches(wanted: u8, byte: u8) -> bool {
    wanted == 0 || wanted == byte
}

/// Finds the first place of a text, with the 0 at its end.
// GWA2_Assembly.au3: FindStringsInMemorySection, FallbackMemoryStringSearch
pub(super) fn find_text(blocks: &[Block], text: &str) -> Option<u32> {
    let mut wanted = text.as_bytes().to_vec();
    wanted.push(0);
    blocks.iter().find_map(|block| {
        let offset = block
            .bytes
            .windows(wanted.len())
            .position(|bytes| bytes == wanted)?;
        Some(block.address.wrapping_add(offset as u32))
    })
}

/// The code that loads the addresses of the two texts of a failed check. An address byte that happens to be 0 matches anything,
/// as in the original.
// GWA2_Assembly.au3: ResolveAssertionsPatterns
pub(super) fn assertion(file: u32, message: u32) -> Vec<u8> {
    let mut pattern = vec![0xBA];
    pattern.extend(file.to_le_bytes());
    pattern.push(0xB9);
    pattern.extend(message.to_le_bytes());
    pattern
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(address: u32, bytes: &[u8]) -> Block {
        Block {
            address,
            bytes: bytes.to_vec(),
        }
    }

    fn find(blocks: &[Block], hex: &str) -> Option<u32> {
        find_all(blocks, &[parse(hex).unwrap()])[0]
    }

    #[test]
    fn the_first_match_counts_and_the_result_is_one_byte_before_it() {
        let code = block(0x1000, &[9, 9, 0xAB, 0xCD, 0xEF, 9, 0xAB, 0xCD, 0xEF]);
        assert_eq!(find(&[code], "ABCDEF"), Some(0x1001));
    }

    #[test]
    fn zero_matches_anything_but_must_be_there() {
        let code = block(0x1000, &[0xAB, 0x77, 0xEF, 0xAB]);
        assert_eq!(find(std::slice::from_ref(&code), "AB00EF"), Some(0xFFF));
        assert_eq!(find(&[code], "EFAB00"), None);
    }

    #[test]
    fn a_byte_that_does_not_fit_is_not_a_new_beginning() {
        // Worked out from ScanContinue: the second 56 sets the counter to 0 and is not compared again
        let code = [0x56, 0x56, 0x8B, 0x75, 9, 0x56, 0x8B, 0x75];
        assert_eq!(find(&[block(0x1000, &code)], "568B75"), Some(0x1004));
    }

    #[test]
    fn a_match_does_not_reach_across_a_gap() {
        let blocks = [
            block(0x1000, &[9, 0xAB]),
            block(0x3000, &[0xCD, 0xAB, 0xCD]),
        ];
        assert_eq!(find(&blocks, "ABCD"), Some(0x3000));
    }

    #[test]
    fn a_text_ends_with_zero() {
        let blocks = [block(0x1000, b"frames\0frame\0")];
        assert_eq!(find_text(&blocks, "frame"), Some(0x1007));
    }
}
