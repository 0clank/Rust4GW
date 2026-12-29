//! `Gw.dat`, the file with all data of the game: a list of the files in it, and a list of their numbers.
//!
//! Ported from `bake_pathing/DatArchive.cpp` of GWToolboxpp. See `NOTICE.md`.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use super::inflate::inflate;

type Answer<T> = Result<T, String>;

// DatArchive.h: MainHeader, MftHeader, MftEntry and HashEntry
const MARK: [u8; 4] = *b"3AN\x1a";
const HEAD: usize = 32;
const LIST_AT: usize = 16;
const COUNT_AT: usize = 12;
const ENTRY: usize = 24;
const NUMBER: usize = 8;
/// The entry with the numbers of the files.
const NUMBERS: usize = 2;
/// The entries before are about the archive itself.
const FIRST: usize = 16;
/// Files that belong together are linked. More than this is a circle.
const MOST_LINKS: usize = 256;
/// The largest that is read, packed. No map is nearly as large.
const MOST: usize = 96 << 20;
/// Files in it. The game has less than a million.
const MOST_FILES: usize = 10_000_000;

struct Entry {
    offset: u64,
    size: usize,
    is_packed: bool,
    is_used: bool,
    stream: u8,
    next: usize,
}

pub(super) struct Archive<R> {
    source: R,
    entries: Vec<Entry>,
    /// Places in `entries` by the number of the file.
    places: HashMap<u32, usize>,
}

impl Archive<File> {
    pub fn open(path: &Path) -> Answer<Self> {
        let failed = |error: String| format!("{}: {error}", path.display());
        let file = File::open(path).map_err(|error| failed(error.to_string()))?;
        Self::new(file).map_err(failed)
    }
}

impl<R: Read + Seek> Archive<R> {
    pub fn new(mut source: R) -> Answer<Self> {
        let head = read(&mut source, 0, HEAD)?;
        if !head.starts_with(&MARK) {
            return Err("this is not the Gw.dat of Guild Wars".into());
        }
        let list = number::<8>(&head, LIST_AT).map(u64::from_le_bytes)?;
        let first = read(&mut source, list, ENTRY)?;
        let count = number::<4>(&first, COUNT_AT).map(u32::from_le_bytes)? as usize;
        if !(FIRST..=MOST_FILES).contains(&count) {
            return Err(format!("it says that it has {count} files"));
        }
        // The head of the list has the size of an entry and counts as the first one
        let list = read(&mut source, list, count * ENTRY)?;
        let entries: Vec<_> = list
            .as_chunks::<ENTRY>()
            .0
            .iter()
            .map(|it| entry(it))
            .collect::<Answer<_>>()?;

        let numbers = &entries[NUMBERS];
        if numbers.size > MOST {
            return Err("its list of numbers is too long".into());
        }
        let numbers = read(&mut source, numbers.offset, numbers.size)?;
        let mut places = HashMap::new();
        for pair in numbers.as_chunks::<NUMBER>().0 {
            let file = number::<4>(pair, 0).map(u32::from_le_bytes)?;
            let place = number::<4>(pair, 4).map(u32::from_le_bytes)? as usize;
            if (FIRST..entries.len()).contains(&place) {
                places.insert(file, place);
            }
        }
        Ok(Self {
            source,
            entries,
            places,
        })
    }

    /// The numbers of all files that have such a part, each part once.
    pub fn files(&self, stream: u8) -> Vec<u32> {
        let mut found: Vec<_> = self
            .places
            .iter()
            .filter_map(|(file, place)| Some((self.part(*place, stream)?, *file)))
            .collect();
        found.sort_unstable();
        found.dedup_by_key(|(place, _)| *place);
        found.into_iter().map(|(_, file)| file).collect()
    }

    /// Where the part of a file is in the list, beginning at its first one.
    fn part(&self, mut place: usize, stream: u8) -> Option<usize> {
        for _ in 0..MOST_LINKS {
            let entry = self.entries.get(place).filter(|_| place >= FIRST)?;
            if entry.stream == stream {
                return (entry.is_used && entry.size > 0).then_some(place);
            }
            place = entry.next;
        }
        None
    }

    /// The content of a file. One number can stand for several, of which `stream` says the right one.
    pub fn file(&mut self, file: u32, stream: u8) -> Answer<Vec<u8>> {
        let failed = |why: &str| format!("the file {file:#x} {why}");
        let mut place = *self
            .places
            .get(&file)
            .ok_or_else(|| failed("is not in it"))?;
        for _ in 0..MOST_LINKS {
            let entry = self.entries.get(place).filter(|_| place >= FIRST);
            let entry = entry.ok_or_else(|| failed("has no part with the map"))?;
            if entry.stream != stream {
                place = entry.next;
                continue;
            }
            if !entry.is_used || entry.size == 0 || entry.size > MOST {
                return Err(failed("is empty, or not loaded by the game yet"));
            }
            let content = read(&mut self.source, entry.offset, entry.size)?;
            return match entry.is_packed {
                true => inflate(&content).ok_or_else(|| failed("cannot be unpacked")),
                false => Ok(content),
            };
        }
        Err(failed("has no end"))
    }
}

fn entry(bytes: &[u8]) -> Answer<Entry> {
    let [packed_low, packed_high, is_used, stream] = number::<4>(bytes, 12)?;
    Ok(Entry {
        offset: u64::from_le_bytes(number(bytes, 0)?),
        size: u32::from_le_bytes(number(bytes, 8)?) as usize,
        is_packed: [packed_low, packed_high] != [0, 0],
        is_used: is_used != 0,
        stream,
        next: u32::from_le_bytes(number(bytes, 16)?) as usize,
    })
}

fn number<const N: usize>(bytes: &[u8], at: usize) -> Answer<[u8; N]> {
    let found = bytes.get(at..).and_then(|rest| rest.first_chunk());
    found.copied().ok_or_else(|| "it is cut off".into())
}

fn read(source: &mut (impl Read + Seek), at: u64, size: usize) -> Answer<Vec<u8>> {
    let mut bytes = Vec::new();
    let read = source
        .seek(SeekFrom::Start(at))
        .and_then(|_| source.take(size as u64).read_to_end(&mut bytes));
    match read {
        Ok(count) if count == size => Ok(bytes),
        Ok(_) => Err("it is cut off".into()),
        Err(error) => Err(error.to_string()),
    }
}
