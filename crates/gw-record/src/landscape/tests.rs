//! With a made-up `Gw.dat`.

use std::fs;
use std::io::Cursor;
use std::path::PathBuf;

use super::*;

/// The landscape of Wajjun Bazaar (239), Kaineng Docks and The Marketplace.
const WAJJUN: u32 = 0x265EF;

fn words(numbers: &[u32]) -> Vec<u8> {
    numbers.iter().flat_map(|it| it.to_le_bytes()).collect()
}

fn floats(numbers: &[f32]) -> Vec<u8> {
    numbers.iter().flat_map(|it| it.to_le_bytes()).collect()
}

/// Packs as the game does, with every symbol in the codes: 0 to 127 have 8 bits, the others 9.
struct Packer {
    bits: Vec<bool>,
}

impl Packer {
    fn put(&mut self, value: u32, count: u32) {
        let bits = (0..count).rev().map(|bit| value >> bit & 1 != 0);
        self.bits.extend(bits);
    }

    /// The lengths, from the last symbol to the first. An entry of the table is for up to 8 symbols.
    fn lengths(&mut self, count: u32, long: u32) {
        self.put(count, 16);
        let mut left = count;
        while left > 0 {
            let length = if left > 128 { long } else { 8 };
            let number = if left > 128 { left - 128 } else { left }.min(8);
            // xentax.cpp: Table2 has (7 << 5 | 9) = 0xE9 at 57, and 0xE8 at 41. Both are in groups that end there, so they
            // are the first code of a group: 0x03000000 with 10 bits and 0x07000000 with 9 bits
            match (number, length) {
                (8, 9) => self.put(0x0300_0000 >> 22, 10),
                (8, 8) => self.put(0x0700_0000 >> 23, 9),
                // 0x88 is at 38 and 0x89 at 39, so 3 and 2 before 41
                (5, 8) => self.put((0x0700_0000 >> 23) + 3, 9),
                (5, 9) => self.put((0x0700_0000 >> 23) + 2, 9),
                other => panic!("{other:?} is not needed"),
            }
            left -= number;
        }
    }

    fn symbol(&mut self, symbol: u32) {
        // Codes go down from the highest one
        match symbol {
            0..128 => self.put(255 - symbol, 8),
            _ => self.put(255 - (symbol - 128), 9),
        }
    }

    /// `symbols` are bytes, or how far back and which symbol for the length.
    fn block(&mut self, symbols: &[Result<u8, (u32, u32)>]) {
        // 128 and 157 symbols, of which 256 to 284 are lengths
        self.lengths(285, 9);
        // 8 distances with 8 bits
        self.lengths(8, 8);
        self.put((symbols.len() as u32).div_ceil(4096) - 1, 4);
        for symbol in symbols {
            match *symbol {
                Ok(byte) => self.symbol(byte.into()),
                Err((distance, length)) => {
                    self.symbol(length);
                    self.put(255 - distance, 8);
                    let more = [0, 0, 0, 0, 1, 1, 2, 2][distance as usize];
                    self.put(0, more);
                }
            }
        }
    }

    fn finish(mut self) -> Vec<u8> {
        while !self.bits.len().is_multiple_of(32) {
            self.bits.push(false);
        }
        let word = |bits: &[bool]| {
            bits.iter()
                .fold(0_u32, |word, bit| word << 1 | u32::from(*bit))
        };
        words(&self.bits.chunks(32).map(word).collect::<Vec<_>>())
    }
}

fn packer() -> Packer {
    let mut packer = Packer { bits: Vec::new() };
    // The shortest repetition is 3
    packer.put(0, 4);
    packer.put(2, 4);
    packer
}

fn packed(content: &[u8]) -> Vec<u8> {
    let mut packer = packer();
    for block in content.chunks(4096) {
        packer.block(&block.iter().map(|byte| Ok(*byte)).collect::<Vec<_>>());
    }
    packer.finish()
}

#[test]
fn what_the_game_has_packed_is_unpacked() {
    // Two blocks, with codes of both lengths
    let content: Vec<u8> = (0..5000_u32).map(|it| (it * 7 % 251) as u8).collect();
    let packed = packed(&content);
    let unpacked = inflate::inflate(&packed).unwrap();
    assert_eq!(unpacked[..content.len()], content);

    // Repeats 3 bytes from 1 back, which it is still writing, and then 4 from 5 back
    let mut packer = packer();
    packer.block(&[Ok(b'a'), Ok(b'b'), Err((0, 256)), Err((4, 257))]);
    let unpacked = inflate::inflate(&packer.finish()).unwrap();
    assert!(unpacked.starts_with(b"abbbbabbb"), "{unpacked:?}");

    // Before the beginning is nothing
    let mut packer = self::packer();
    packer.block(&[
        Ok(b'a'),
        Err((4, 256)),
        Ok(b'b'),
        Ok(b'c'),
        Ok(b'd'),
        Ok(b'e'),
        Ok(b'f'),
    ]);
    assert_eq!(inflate::inflate(&packer.finish()), None);
}

fn tagged(tag: u8, content: &[u8]) -> Vec<u8> {
    [&[tag][..], &words(&[content.len() as u32]), content].concat()
}

/// Neighbours, then the sides: y of the upper and the lower one, then the left and right end of each.
type Piece = ([u32; 4], [f32; 6]);

fn plane(pieces: &[Piece], portals: &[[u16; 5]], along: &[u32]) -> Vec<u8> {
    let count = pieces.len() as u32;
    let head = [
        2,
        1,
        count,
        0,
        0,
        0,
        portals.len() as u32,
        along.len() as u32,
    ];
    let pieces = pieces.iter().flat_map(|(neighbours, sides)| {
        // Portals on the left and right, which are not used
        [words(neighbours), vec![0xFF; 4], floats(sides)].concat()
    });
    let portals = portals.iter().flat_map(|portal| {
        let [size, start, behind, shared, flags] = *portal;
        let numbers = [size, start, behind, shared].map(u16::to_le_bytes);
        [numbers.concat(), vec![flags as u8]].concat()
    });
    [
        tagged(0, &words(&head)),
        // The size that is written here is wrong in the files of the game too
        [vec![11], words(&[0]), vec![0; 16]].concat(),
        tagged(1, &[0; 8]),
        tagged(2, &pieces.collect::<Vec<_>>()),
        tagged(3, &[0]),
        tagged(4, &[]),
        tagged(5, &[]),
        tagged(6, &[]),
        tagged(10, &words(along)),
        tagged(9, &portals.collect::<Vec<_>>()),
    ]
    .concat()
}

/// Two pieces beside each other and a bridge that begins at the second one. 448 by 544 cells large, as the real one, and
/// each step to the east is 1 higher and each to the south 2.
fn map_file() -> Vec<u8> {
    const NONE: u32 = u32::MAX;
    let main = plane(
        &[
            ([NONE, 1, NONE, NONE], [960.0, 0.4, 0.0, 960.0, 0.0, 960.0]),
            ([0, NONE, NONE, NONE], [0.4, -960.0, 0.0, 960.0, 0.0, 960.0]),
        ],
        // The second one is closed
        &[[1, 0, 1, 7, 0], [1, 1, 1, 8, 4]],
        &[1, 0],
    );
    let bridge = plane(
        &[([NONE; 4], [-960.0, -1920.0, 100.0, 200.0, 100.0, 200.0])],
        &[[1, 0, 0, 7, 0], [1, 0, 0, 8, 4]],
        &[0],
    );
    let planes = [words(&[2]), main, bridge].concat();
    let ground = [
        words(&[0xEEFE_704C, 12, 1]),
        tagged(7, &[1, 2, 3]),
        tagged(8, &planes),
    ]
    .concat();

    // The file 0xA825 of a portal and any other one. 0xA825 = a - 0xFF00FF + b * 0xFF00, so with b = 0x100 a is 0xA924
    let name = |a: u16| [a.to_le_bytes(), 0x100_u16.to_le_bytes(), [0; 2]].concat();
    let files = [vec![0; 5], name(0x100), name(0xA924)].concat();
    let thing = |file: u16, x: f32, y: f32, more: u8| {
        let end = vec![0; usize::from(more) * 8];
        [
            &file.to_le_bytes()[..],
            &floats(&[x, y]),
            &[0; 37],
            &[more],
            &end,
        ]
        .concat()
    };
    let things = [
        vec![0; 10],
        3_u16.to_le_bytes().to_vec(),
        thing(0, 5.0, 5.0, 2),
        thing(1, 300.0, -40.0, 1),
        thing(1, 700.0, 800.0, 0),
    ]
    .concat();

    let (columns, rows) = (448, 544);
    let mut heights = Vec::new();
    for down in (0..rows).step_by(32) {
        for right in (0..columns).step_by(32) {
            for row in down..down + 32 {
                // Less is higher in the game
                heights.extend((right..right + 32).map(|column| -((column + 2 * row) as f32)));
            }
        }
    }
    let terrain = [
        vec![0; 13],
        words(&[columns, rows]),
        vec![0; 23],
        floats(&heights),
        vec![0; 40],
    ]
    .concat();
    let info = [vec![0; 5], floats(&[-9600.0, -26112.0, 33408.0, 26112.0])].concat();
    let chunks = [
        (0x2000_000C, info),
        (0x2000_0002, terrain),
        (0x2100_0004, files),
        (0x2000_0004, things),
        (0x2000_0011, sight()),
        (0x2000_0008, ground),
    ];
    let chunks = chunks
        .iter()
        .flat_map(|(kind, content)| [words(&[*kind, content.len() as u32]), content.clone()])
        .flatten();
    [b"ffna\x03".to_vec(), chunks.collect()].concat()
}

/// One block, 600 long, 200 wide and 100 high, that stands twice on the map: at 0, and turned by a quarter at (1000, 500), 300 up.
fn sight() -> Vec<u8> {
    let sides = [
        [1.0, 0.0, 0.0, -300.0],
        [-1.0, 0.0, 0.0, -300.0],
        [0.0, 1.0, 0.0, -100.0],
        [0.0, -1.0, 0.0, -100.0],
        [0.0, 0.0, 1.0, -50.0],
        [0.0, 0.0, -1.0, -50.0],
    ];
    let shapes = [words(&[1, 8, 12, 6]), floats(sides.as_flattened())].concat();
    let thing = |rows: [f32; 12]| [words(&[0]), floats(&rows), words(&[u32::MAX])].concat();
    let things = [
        thing([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
        // In the game, less is higher
        thing([
            0.0, 1.0, 0.0, -500.0, -1.0, 0.0, 0.0, 1000.0, 0.0, 0.0, 1.0, 300.0,
        ]),
    ]
    .concat();
    [
        b"THGS".to_vec(),
        words(&[2]),
        tagged(0, &[1, 2, 3]),
        tagged(1, &things),
        tagged(2, &shapes),
        tagged(255, &[]),
    ]
    .concat()
}

/// With one file in it, as the second of its linked parts.
fn archive(file: u32, content: &[u8], is_packed: bool) -> Vec<u8> {
    let entry = |offset: usize, size: usize, flags: [u8; 4], next: u32| {
        let place = [
            (offset as u64).to_le_bytes().to_vec(),
            words(&[size as u32]),
        ]
        .concat();
        [place, flags.to_vec(), words(&[next, 0])].concat()
    };
    let numbers = words(&[file, 16]);
    let (numbers_at, content_at) = (32, 32 + numbers.len());
    let list_at = content_at + content.len();
    let mut list = [b"Mft\x1a".to_vec(), words(&[0, 0, 18, 0, 0])].concat();
    list.extend(entry(0, 0, [0; 4], 0));
    list.extend(entry(numbers_at, numbers.len(), [0, 0, 1, 0], 0));
    for _ in 3..16 {
        list.extend(entry(0, 0, [0; 4], 0));
    }
    list.extend(entry(0, 5, [0, 0, 1, 0], 17));
    list.extend(entry(
        content_at,
        content.len(),
        [if is_packed { 8 } else { 0 }, 0, 1, 1],
        0,
    ));
    let head = [
        b"3AN\x1a".to_vec(),
        words(&[32, 512, 0]),
        (list_at as u64).to_le_bytes().to_vec(),
        words(&[list.len() as u32, 0]),
    ];
    [head.concat(), numbers, content.to_vec(), list].concat()
}

/// A folder of the program that is gone after the test.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let name = format!("rust4gw-landscape-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn load(&self, archive: Vec<u8>, is_saved: bool) -> Answer<String> {
        load_from(&self.0, Archive::new(Cursor::new(archive))?, is_saved)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_ground_of_a_map_comes_from_the_file_of_the_game() {
    let home = Home::new("ground");
    let said = home.load(archive(WAJJUN, &packed(&map_file()), true), true);
    let said = said.unwrap();
    assert!(
        said.contains("7 maps, 0 missions apart from their outposts, 1 landscapes and 3 pieces"),
        "{said}"
    );
    // The other files are not in it
    assert!(said.contains("Left out: "), "{said}");
    assert!(!said.contains("units large"), "{said}");

    let ground = world::ground(&home.0, 239, false).unwrap().unwrap();
    assert_eq!(
        ground.pieces,
        [
            (0, [960, 0, 960], [0, 0, 960]),
            (0, [0, 0, 960], [-960, 0, 960]),
            (1, [-960, 100, 200], [-1920, 100, 200]),
        ]
    );
    // Beside each other, and the bridge through the open portal
    assert_eq!(ground.links, [(0, 1), (1, 2)]);
    assert_eq!(ground.exits, [(300, -40), (700, 800)]);
    assert_eq!(world::ground(&home.0, 81, false).unwrap(), None);

    // The same heights as those of the file, of which every second one is kept
    let heights = world::heights(&home.0, 239, false).unwrap().unwrap();
    let file = map_file::read(&map_file()).unwrap();
    assert_eq!((heights.west, heights.north), (file.west, file.north));
    let kept: Vec<f32> = file
        .terrain
        .heights
        .chunks(file.terrain.columns)
        .step_by(2)
        .flat_map(|row| row.iter().step_by(2).map(|it| it.round()))
        .collect();
    assert_eq!((heights.apart, heights.points), (192.0, kept));
    assert_eq!(world::heights(&home.0, 81, false).unwrap(), None);

    let place = "SELECT map, landscape, continent, left, top, right, bottom, west, north FROM map_place WHERE map = 239";
    let db = rusqlite::Connection::open(home.0.join("world/ground.db")).unwrap();
    let place: Vec<f64> = db
        .query_row(place, [], |row| (0..9).map(|at| row.get(at)).collect())
        .unwrap();
    let expected = [
        239.0, 157167.0, 2.0, 2560.0, 1152.0, 3008.0, 1696.0, -9600.0, 26112.0,
    ];
    assert_eq!(place, expected);
}

#[test]
fn the_file_of_a_map_is_found_by_points_on_its_ground() {
    let good = archive(WAJJUN, &packed(&map_file()), true);
    // Two on the pieces, one on the bridge, and one beside everything. Wajjun Bazaar is in the list already
    let points = vec![
        (10.0, 500.0),
        (900.0, -900.0),
        (150.0, -1500.0),
        (500.0, -1500.0),
    ];
    // The first level of Rragar's Menagerie, whose file nobody knows. Gate of Madness has another ground than its outpost
    let maps = [(573, false), (239, false), (495, false), (495, true)];
    let points = maps.map(|map| (map, points.clone())).into();
    let said = find::find_in(Archive::new(Cursor::new(good)).unwrap(), &points).unwrap();
    assert!(
        said.contains("(573), 4 points\n  0x265ef: 3 on its 3 pieces"),
        "{said}"
    );
    assert!(!said.contains("(239)"), "{said}");
    for (part, file) in [("", "0x34bf9"), (", outpost", "0x3452b")] {
        let line = format!(
            "Gate of Madness (495){part}, 4 points, 0 on {file} of the list\n  0x265ef: 3 on its"
        );
        assert!(said.contains(&line), "{said}");
    }

    let other = archive(WAJJUN, b"ffna", false);
    assert!(find::find_in(Archive::new(Cursor::new(other)).unwrap(), &points).is_err());
}

#[test]
fn each_file_says_which_maps_are_in_it() {
    let good = archive(WAJJUN, &with_part(&arrival_part()), false);
    let said = find::find_in(Archive::new(Cursor::new(good)).unwrap(), &BTreeMap::new()).unwrap();
    // Its arrival points are called 0239, ab and 0001
    let line = "0x265ef: 448 by 544, 3 pieces, 2 exits; listed 239 302 303 789 862 867 873; \
        names 0001 0239; and ab\n";
    assert!(said.ends_with(line), "{said}");
}

#[test]
fn a_dungeon_has_ground_and_no_place_on_the_world_map() {
    // The Fissure of Woe
    let home = Home::new("nowhere");
    let said = home
        .load(archive(0xF652, &map_file(), false), true)
        .unwrap();
    assert!(
        said.contains("1 maps, 0 missions apart from their outposts, 1 landscapes"),
        "{said}"
    );
    assert!(!said.contains("units large"), "{said}");
    assert!(world::ground(&home.0, 34, false).unwrap().is_some());
    let place = "SELECT count(*) FROM map_place WHERE map = 34 AND continent IS NULL AND left IS NULL AND west = -9600";
    let db = rusqlite::Connection::open(home.0.join("world/ground.db")).unwrap();
    let count: u32 = db.query_row(place, [], |row| row.get(0)).unwrap();
    assert_eq!(count, 1);
}

#[test]
fn a_mission_has_the_number_of_its_outpost_and_can_have_another_ground() {
    // Gate of Madness is played in the Depths of Madness (466), and its outpost is at the Gate of Torment
    let home = Home::new("mission");
    let said = home.load(archive(0x34BF9, &map_file(), false), true);
    let said = said.unwrap();
    assert!(
        said.contains("1 maps, 1 missions apart from their outposts"),
        "{said}"
    );
    let known = |map: u32, is_mission: bool| {
        let ground = world::ground(&home.0, map, is_mission).unwrap().is_some();
        let heights = world::heights(&home.0, map, is_mission).unwrap().is_some();
        assert_eq!(ground, heights);
        ground
    };
    assert!(known(495, true) && known(466, false) && known(466, true));
    // The ground of the outpost is not in this file
    assert!(!known(495, false));
    assert!(world::is_apart(495) && !world::is_apart(466));

    let sql =
        "SELECT (SELECT group_concat(map) FROM map_place), map, landscape FROM mission_ground";
    let db = rusqlite::Connection::open(home.0.join("world/ground.db")).unwrap();
    let row: (String, u32, u32) = db
        .query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap();
    assert_eq!(row, ("466".into(), 495, 0x34BF9));
}

#[test]
fn ground_of_which_nobody_knows_the_map_is_kept_too() {
    const UNKNOWN: u32 = 0x12345;
    let home = Home::new("unknown");
    let file = archive(UNKNOWN, &map_file(), false);
    let said = home.load(file.clone(), true).unwrap();
    assert!(
        said.contains("0 maps, 0 missions apart from their outposts, 1 landscapes"),
        "{said}"
    );
    assert_eq!(
        store::edges(&home.0).unwrap(),
        [(UNKNOWN, [-9600.0, -26112.0, 33408.0, 26112.0])].into()
    );
    let said = load_props_from(&home.0, Archive::new(Cursor::new(file)).unwrap()).unwrap();
    assert!(said.contains("2 boxes on 1 landscapes"), "{said}");
}

#[test]
fn which_map_has_which_ground_can_be_written_anew_without_the_game() {
    let home = Home::new("places");
    // There is nothing to say it about
    assert!(place(&home.0).is_err());
    home.load(archive(0x34BF9, &map_file(), false), true)
        .unwrap();
    let first = fs::read(home.0.join("world/ground.db")).unwrap();
    let db = || rusqlite::Connection::open(home.0.join("world/ground.db")).unwrap();
    // As from an older list
    let old = "UPDATE map_place SET map = 1; DROP TABLE mission_ground";
    db().execute_batch(old).unwrap();
    let said = place(&home.0).unwrap();
    assert!(said.contains("1 maps, 1 missions"), "{said}");
    assert!(said.contains("Wajjun Bazaar (239)"), "{said}");
    let sql = "SELECT (SELECT map FROM map_place), (SELECT map FROM mission_ground), (SELECT count(*) FROM landscape)";
    let row: [u32; 3] = db()
        .query_row(sql, [], |row| Ok([row.get(0)?, row.get(1)?, row.get(2)?]))
        .unwrap();
    assert_eq!(row, [466, 495, 1]);
    // It is as large as before
    let size = fs::metadata(home.0.join("world/ground.db")).unwrap().len();
    assert_eq!(size, first.len() as u64);
}

/// Whoever changes the list has to run `mcp ground-maps` after it.
#[test]
fn the_database_says_the_same_as_the_list() {
    let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let edges = store::edges(&home).unwrap();
    let mut expected: Vec<_> = places(|file| edges.get(&file).copied())
        .iter()
        .map(|it| (it.placed.is_mission, it.placed.map.0, it.placed.landscape))
        .collect();
    expected.sort_unstable();
    let db = rusqlite::Connection::open(home.join("world/ground.db")).unwrap();
    let sql = "SELECT 0, map, landscape FROM map_place UNION ALL SELECT 1, map, landscape FROM mission_ground ORDER BY 1, 2";
    let mut rows = db.prepare(sql).unwrap();
    let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)));
    let rows: Vec<(bool, u32, u32)> = rows.unwrap().map(Result::unwrap).collect();
    assert_eq!(rows, expected);
}

#[test]
fn recorded_ground_stays_and_is_compared() {
    let home = Home::new("compared");
    // The first piece with the real heights: at its corners 100 and 110 steps to the east, 262 and 272 to the south. The
    // second one does not fit
    let sql = "INSERT INTO map (id) VALUES (239);
        INSERT INTO ground_piece VALUES (239, 0, 0, 960, 0, 960, 0, 0, 960), (239, 1, 0, 5000, 0, 1, 4000, 0, 1);
        INSERT INTO ground_height VALUES (239, 0, 2, '[624,634,644,654]')";
    world::sql(&home.0, sql, true).unwrap();
    let archive = archive(WAJJUN, &map_file(), false);

    let said = home.load(archive.clone(), false).unwrap();
    assert!(
        said.contains("1 of 2 recorded pieces are the same"),
        "{said}"
    );
    assert!(said.contains("half of 4 differ by less than 0"), "{said}");
    assert!(!home.0.join("world/ground.db").exists());

    home.load(archive.clone(), true).unwrap();
    // A second time changes nothing
    let first = fs::read(home.0.join("world/ground.db")).unwrap();
    home.load(archive, true).unwrap();
    assert_eq!(fs::read(home.0.join("world/ground.db")).unwrap(), first);
    let ground = world::ground(&home.0, 239, false).unwrap().unwrap();
    assert_eq!(ground.pieces.len(), 2);
    assert_eq!(ground.pieces[1].1, [5000, 0, 1]);
}

#[test]
fn another_file_or_a_damaged_one_changes_nothing() {
    let home = Home::new("damaged");
    assert!(home.load(vec![0; 5000], true).is_err());
    let good = archive(WAJJUN, &map_file(), false);
    assert!(home.load(good[..good.len() - 10].to_vec(), true).is_err());
    let mut file = map_file();
    file.truncate(file.len() - 10);
    let said = home.load(archive(WAJJUN, &file, false), true).unwrap_err();
    assert!(said.contains("Wajjun Bazaar (239)"), "{said}");
    assert!(!home.0.join("world/ground.db").exists());
}

/// Two points in the first list, one in the second, and one without a name.
fn arrival_part() -> Vec<u8> {
    let point = |x: i32, y: i32, direction: u8, letters: &[u8; 4]| {
        [
            &x.to_le_bytes()[..],
            &y.to_le_bytes(),
            &[direction],
            letters,
        ]
        .concat()
    };
    [
        words(&[0x4001_0020]),
        vec![0x0A],
        vec![0; 24],
        vec![2, 0],
        // Written from the last letter to the first
        point(-8096, 17_000, 64, b"9320"),
        point(120, -5, 0, b"\0\0ba"),
        vec![1, 0],
        point(7, 8, 255, b"1000"),
        vec![1, 0],
        floats(&[1.0, 2.0]),
    ]
    .concat()
}

fn with_part(part: &[u8]) -> Vec<u8> {
    let head = words(&[0x2000_0007, part.len() as u32]);
    [map_file(), head, part.to_vec()].concat()
}

#[test]
fn the_points_where_a_player_comes_in_are_shown() {
    let show = |file: &[u8], map: u32| {
        let archive = Archive::new(Cursor::new(archive(WAJJUN, file, false)))?;
        arrivals_from(archive, MapId(map))
    };
    let said = show(&with_part(&arrival_part()), 239).unwrap();
    let expected = "3 arrival points in Wajjun Bazaar (239)
  0239  -8096, 17000  list 1, direction 64
  ab    120, -5  list 1, direction 0
  0001  7, 8  list 2, direction 255
";
    assert_eq!(said, expected);
    // Without this part there are none
    assert!(
        show(&map_file(), 239)
            .unwrap()
            .starts_with("0 arrival points")
    );
    // A longer or shorter part is of a layout that is not known
    let mut part = arrival_part();
    part.push(0);
    assert!(show(&with_part(&part), 239).is_err());
    part.truncate(40);
    assert!(show(&with_part(&part), 239).is_err());
    // Ascalon City is in another file, and nothing is on map 9999
    assert!(show(&map_file(), 81).is_err());
    assert!(show(&map_file(), 9999).is_err());
}

#[test]
fn what_blocks_the_view_is_read_where_it_stands() {
    let home = Home::new("props");
    let archive = Archive::new(Cursor::new(archive(WAJJUN, &packed(&map_file()), true))).unwrap();
    assert_eq!(world::props(&home.0, 239, false).unwrap(), None);
    let said = load_props_from(&home.0, archive).unwrap();
    assert!(said.contains("2 boxes on 1 landscapes"), "{said}");

    let boxes = world::props(&home.0, 239, false).unwrap().unwrap();
    let is_in = |[x, y, height]: [f32; 3]| {
        let is_in = |sides: &Vec<Side>| {
            let mut sides = sides.iter();
            sides.all(|[a, b, c, d]| a * x + b * y + c * height + d < 0.0)
        };
        boxes.iter().map(is_in).collect::<Vec<_>>()
    };
    assert_eq!(is_in([290.0, 90.0, 40.0]), [true, false]);
    assert_eq!(is_in([-290.0, -90.0, -40.0]), [true, false]);
    // The second one is long to the north
    assert_eq!(is_in([1090.0, 790.0, 340.0]), [false, true]);
    assert_eq!(is_in([910.0, 210.0, 260.0]), [false, true]);
    for outside in [
        [310.0, 0.0, 0.0],
        [0.0, 110.0, 0.0],
        [0.0, 0.0, 60.0],
        [1110.0, 500.0, 300.0],
        [1000.0, 810.0, 300.0],
        [1000.0, 500.0, 360.0],
    ] {
        assert_eq!(is_in(outside), [false, false], "{outside:?}");
    }
    assert_eq!(world::props(&home.0, 81, false).unwrap(), None);

    // The rows can be read as they are: where the middle is, and the whole size
    let db = rusqlite::Connection::open(home.0.join("world/props.db")).unwrap();
    let sql =
        "SELECT position_x, position_y, position_height, scale_length, scale_width, scale_height
        FROM props ORDER BY box";
    let mut rows = db.prepare(sql).unwrap();
    let rows = rows.query_map([], |row| {
        let position: [i32; 3] = [row.get(0)?, row.get(1)?, row.get(2)?];
        let mut scale: [i32; 3] = [row.get(3)?, row.get(4)?, row.get(5)?];
        // Which side counts as the length is not fixed
        scale.sort_unstable();
        Ok((position, scale))
    });
    let rows: Vec<_> = rows.unwrap().map(Result::unwrap).collect();
    let expected = [
        ([0, 0, 0], [100, 200, 600]),
        ([1000, 500, 300], [100, 200, 600]),
    ];
    assert_eq!(rows, expected);
}
