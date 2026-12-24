//! Unpacks a file of `Gw.dat`. It is packed with Huffman codes and repetitions, like zip but in a form of its own.
//!
//! Ported from `bake_pathing/gw_inflate.c` of GWToolboxpp, with the tables of `UnpackGWDat` from GuildWarsMapBrowser by
//! Jonathan Bjørn Greve. See `NOTICE.md`.

/// No file of a map is nearly as large.
const MOST: usize = 96 << 20;
/// Length of the codes that are looked up at once.
const SHORT: u32 = 8;
const LONGEST: u32 = 31;
/// Codes of a block, in steps of this.
const BLOCK: u32 = 4096;
/// The end is filled up to words of 4 bytes.
const PADDING: usize = 32;

/// The lengths of the codes are packed too. Each group begins with these bits and has the length 3 and up.
// xentax.cpp: TableData1
const GROUPS: [(u32, u32); 14] = [
    (0xA000_0000, 2),
    (0x6000_0000, 6),
    (0x4000_0000, 10),
    (0x2000_0000, 18),
    (0x1200_0000, 25),
    (0x0C00_0000, 31),
    (0x0700_0000, 41),
    (0x0300_0000, 57),
    (0x0160_0000, 70),
    (0x00F0_0000, 77),
    (0x00C0_0000, 83),
    (0x00B0_0000, 87),
    (0x00A0_0000, 95),
    (0x0000_0000, 255),
];

/// What they stand for: how many symbols in the upper 3 bits, and the length of their codes.
// xentax.cpp: Table2
#[rustfmt::skip]
const LENGTHS: [u8; 256] = [
    0x08, 0x09, 0x0A, 0x00, 0x07, 0x0B, 0x0C, 0x06, 0x29, 0x2A, 0xE0, 0x04, 0x05, 0x20, 0x28, 0x2B,
    0x2C, 0x40, 0x4A, 0x03, 0x0D, 0x25, 0x26, 0x27, 0x48, 0x49, 0x24, 0x47, 0x4B, 0x4C, 0x69, 0x6A,
    0x23, 0x46, 0x60, 0x63, 0x67, 0x68, 0x88, 0x89, 0xA0, 0xE8, 0x01, 0x02, 0x2D, 0x43, 0x44, 0x45,
    0x65, 0x66, 0x80, 0x87, 0x8A, 0xA8, 0xA9, 0xC0, 0xC9, 0xE9, 0x0E, 0x4D, 0x64, 0x6B, 0x6C, 0x84,
    0x85, 0x8B, 0xA4, 0xA5, 0xAA, 0xC8, 0xE5, 0x83, 0x86, 0xA6, 0xA7, 0xC7, 0xCA, 0xE7, 0x22, 0x2E,
    0x8C, 0xC4, 0xE4, 0xE6, 0x4E, 0x6D, 0xC6, 0xEC, 0x0F, 0x10, 0x11, 0x8D, 0xAB, 0xAC, 0xCC, 0xEA,
    0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x21, 0x2F,
    0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F,
    0x41, 0x42, 0x4F, 0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x5B, 0x5C,
    0x5D, 0x5E, 0x5F, 0x61, 0x62, 0x6E, 0x6F, 0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78,
    0x79, 0x7A, 0x7B, 0x7C, 0x7D, 0x7E, 0x7F, 0x81, 0x82, 0x8E, 0x8F, 0x90, 0x91, 0x92, 0x93, 0x94,
    0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0x9B, 0x9C, 0x9D, 0x9E, 0x9F, 0xA1, 0xA2, 0xA3, 0xAD, 0xAE,
    0xAF, 0xB0, 0xB1, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xBB, 0xBC, 0xBD, 0xBE,
    0xBF, 0xC1, 0xC2, 0xC3, 0xC5, 0xCB, 0xCD, 0xCE, 0xCF, 0xD0, 0xD1, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6,
    0xD7, 0xD8, 0xD9, 0xDA, 0xDB, 0xDC, 0xDD, 0xDE, 0xDF, 0xE1, 0xE2, 0xE3, 0xEB, 0xED, 0xEE, 0xEF,
    0xF0, 0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA, 0xFB, 0xFC, 0xFD, 0xFE, 0xFF,
];

/// Of a repetition: the least length, and how many bits follow for more.
// xentax.cpp: Table3 and Table4
#[rustfmt::skip]
const REPEATS: [(u32, u32); 29] = [
    (0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 1), (10, 1),
    (12, 1), (14, 1), (16, 2), (20, 2), (24, 2), (28, 2), (32, 3), (40, 3), (48, 3), (56, 3),
    (64, 4), (80, 4), (96, 4), (112, 4), (128, 5), (160, 5), (192, 5), (224, 5), (255, 0),
];

/// How far back it is, in the same way.
// xentax.cpp: Table5 and Table6
#[rustfmt::skip]
const DISTANCES: [(usize, u32); 30] = [
    (0, 0), (1, 0), (2, 0), (3, 0), (4, 1), (6, 1), (8, 2), (12, 2), (16, 3), (24, 3),
    (32, 4), (48, 4), (64, 5), (96, 5), (128, 6), (192, 6), (256, 7), (384, 7), (512, 8), (768, 8),
    (1024, 9), (1536, 9), (2048, 10), (3072, 10), (4096, 11), (6144, 11), (8192, 12), (12288, 12),
    (16384, 13), (24576, 13),
];

/// `None` if the data is damaged.
pub(super) fn inflate(packed: &[u8]) -> Option<Vec<u8>> {
    let mut bits = Bits { packed, at: 0 };
    let mut out = Vec::new();
    bits.take(4)?;
    let shortest = bits.take(4)? + 1;
    while bits.left() > 0 {
        // Behind the last block can be a few bits that mean nothing
        if block(&mut bits, shortest, &mut out).is_none() {
            break;
        }
    }
    (!out.is_empty() && out.len() <= MOST && bits.left() <= PADDING).then_some(out)
}

fn block(bits: &mut Bits<'_>, shortest: u32, out: &mut Vec<u8>) -> Option<()> {
    let symbols = Codes::read(bits)?;
    let distances = Codes::read(bits)?;
    let count = (bits.take(4)? + 1) * BLOCK;
    for _ in 0..count {
        let symbol = symbols.next(bits)?;
        if let Ok(byte) = u8::try_from(symbol) {
            out.push(byte);
        } else {
            let (least, more) = *REPEATS.get(symbol as usize - 256)?;
            let length = shortest + (least | bits.take(more)?);
            let (least, more) = *DISTANCES.get(distances.next(bits)? as usize)?;
            let back = (least | bits.take(more)? as usize) + 1;
            let from = out.len().checked_sub(back)?;
            // What it repeats can be what it has just written
            for place in from..from + length as usize {
                out.push(*out.get(place)?);
            }
        }
        if out.len() > MOST {
            return None;
        }
    }
    Some(())
}

/// Words of 4 bytes, each read from its highest bit.
struct Bits<'a> {
    packed: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn left(&self) -> usize {
        (self.packed.len() * 8).saturating_sub(self.at)
    }

    fn word(&self, index: usize) -> u64 {
        let word = self.packed.get(index * 4..).and_then(<[u8]>::first_chunk);
        word.map_or(0, |word| u32::from_le_bytes(*word).into())
    }

    /// The next 32 bits. Behind the end they are 0.
    fn peek(&self) -> u32 {
        let index = self.at / 32;
        let both = self.word(index) << 32 | self.word(index + 1);
        ((both << (self.at % 32)) >> 32) as u32
    }

    fn skip(&mut self, count: u32) -> Option<()> {
        (count as usize <= self.left()).then(|| self.at += count as usize)
    }

    /// Less than 32 at once.
    fn take(&mut self, count: u32) -> Option<u32> {
        let value = self.peek().checked_shr(32 - count).unwrap_or(0);
        self.skip(count)?;
        Some(value)
    }
}

/// Huffman codes. Of each length, the first symbol has the highest code.
struct Codes {
    /// By the first 8 bits: the length and the symbol. 0 if the code is longer.
    short: Vec<(u32, u32)>,
    /// For each length above 8: the lowest code of it or a shorter one, filled up to 32 bits, and the end of its symbols in `symbols`.
    long: Vec<(u32, u32, usize)>,
    symbols: Vec<u32>,
}

impl Codes {
    fn read(bits: &mut Bits<'_>) -> Option<Self> {
        let count = bits.take(16)?;
        let mut lengths: Vec<Vec<u32>> = vec![Vec::new(); LONGEST as usize + 1];
        let mut left = count;
        let mut last = 0;
        while left > 0 {
            let next = bits.peek();
            let group = GROUPS.iter().position(|(first, _)| *first <= next)?;
            let (first, index) = GROUPS[group];
            let size = group as u32 + 3;
            let place = index.checked_sub((next - first) >> (32 - size))?;
            let entry = u32::from(*LENGTHS.get(place as usize)?);
            bits.skip(size)?;
            let (number, length) = ((entry >> 5) + 1, entry & 31);
            last = number;
            let rest = left.checked_sub(number)?;
            // From the last symbol to the first
            if length > 0 || count < 2 {
                lengths[length as usize].extend((rest..left).rev());
            }
            left = rest;
        }
        if count == 0 {
            return None;
        }
        // Only one symbol, which then needs no bits
        if last > 1 && lengths.iter().all(Vec::is_empty) {
            lengths[0].push(last - 2);
        }
        Self::new(lengths)
    }

    fn new(lengths: Vec<Vec<u32>>) -> Option<Self> {
        let mut codes = Self {
            short: vec![(0, 0); 1 << SHORT],
            long: Vec::new(),
            symbols: Vec::new(),
        };
        let mut next: i64 = 0;
        for (length, symbols) in (0..).zip(lengths) {
            for symbol in symbols.into_iter().rev() {
                if !(0..1 << length).contains(&next) {
                    return None;
                }
                if length <= SHORT {
                    let first = (next as usize) << (SHORT - length);
                    let same = 1 << (SHORT - length);
                    codes.short[first..first + same].fill((length, symbol));
                } else {
                    codes.symbols.push(symbol);
                }
                next -= 1;
            }
            if length > SHORT {
                // All codes of this length are above the next one. Without any code yet, that is behind the last number
                if let Ok(lowest) = u32::try_from((next + 1) << (32 - length)) {
                    codes.long.push((lowest, length, codes.symbols.len()));
                }
            }
            next = next * 2 + 1;
        }
        Some(codes)
    }

    fn next(&self, bits: &mut Bits<'_>) -> Option<u32> {
        let next = bits.peek();
        let (mut length, mut symbol) = self.short[(next >> (32 - SHORT)) as usize];
        if length == 0 && !self.symbols.is_empty() {
            let (lowest, long, end) = self.long.iter().find(|(lowest, ..)| *lowest <= next)?;
            let place = end.checked_sub(1 + ((next - lowest) >> (32 - long)) as usize)?;
            (length, symbol) = (*long, *self.symbols.get(place)?);
        }
        bits.skip(length)?;
        Some(symbol)
    }
}
