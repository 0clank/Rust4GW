//! The scan of a made-up program. Expected addresses are worked out by hand from `RegisterScanPatterns` and
//! `MapScanResultsToLabels`: start of the match - 1 + offset of the pattern + what is added later.

use super::*;
use crate::fake::FakeMemory;

/// Outside of what the original can search, as the program may be loaded anywhere.
const MODULE: u32 = 0x6FF0_0000;
const CODE: u32 = MODULE + 0x1000;
const CONSTANTS: u32 = MODULE + 0x80_0000;
const FILLER: u8 = 0x90;

struct Game {
    code: Vec<u8>,
    constants: Vec<u8>,
}

impl Game {
    fn new(code_size: usize) -> Self {
        Self {
            code: vec![FILLER; code_size],
            constants: vec![b'x'; 16],
        }
    }

    fn put(&mut self, address: u32, bytes: &[u8]) {
        let start = (address - CODE) as usize;
        self.code[start..start + bytes.len()].copy_from_slice(bytes);
    }

    fn put_u32(&mut self, address: u32, value: u32) {
        self.put(address, &value.to_le_bytes());
    }

    fn put_call(&mut self, address: u32, target: u32) {
        self.put(address, &[0xE8]);
        self.put_u32(address + 1, target.wrapping_sub(address + 5));
    }

    fn text(&mut self, text: &str) -> u32 {
        let address = CONSTANTS + self.constants.len() as u32;
        self.constants.extend(text.as_bytes());
        self.constants.push(0);
        address
    }

    /// Where a text is, after adding it if it is not there yet.
    fn text_address(&mut self, text: &str) -> u32 {
        let wanted = [text.as_bytes(), &[0]].concat();
        let mut places = self.constants.windows(wanted.len());
        match places.position(|bytes| bytes == wanted) {
            Some(offset) => CONSTANTS + offset as u32,
            None => self.text(text),
        }
    }

    /// Puts a pattern into the code, with another value wherever anything is allowed.
    fn plant(&mut self, name: &str, address: u32) {
        let pattern = PATTERNS.iter().find(|p| p.name == name).unwrap();
        let bytes = match pattern.code {
            Code::Bytes(hex) => {
                let mut bytes = pattern::parse(hex).unwrap();
                for byte in bytes.iter_mut().filter(|byte| **byte == 0) {
                    *byte = 0x5A;
                }
                bytes
            }
            Code::Assertion { file, message } => {
                let mut bytes = vec![0xBA];
                bytes.extend(self.text(file).to_le_bytes());
                bytes.push(0xB9);
                bytes.extend(self.text(message).to_le_bytes());
                bytes
            }
        };
        self.put(address, &bytes);
    }

    fn header(&self) -> Vec<u8> {
        let mut header = vec![0; 0x400];
        let mut put = |offset: usize, bytes: &[u8]| {
            header[offset..offset + bytes.len()].copy_from_slice(bytes);
        };
        put(0, b"MZ");
        put(0x3C, &0x80u32.to_le_bytes());
        put(0x80, b"PE\0\0");
        put(0x86, &3u16.to_le_bytes());
        put(0x94, &0xE0u16.to_le_bytes());
        // name, size in memory, place, size in the file
        let sections = [
            (*b".rsrc\0\0\0", 0x1000, 0x70_0000, 0x1000),
            // The larger size counts
            (
                *b".text\0\0\0",
                self.code.len() as u32,
                CODE - MODULE,
                0x200,
            ),
            (
                *b".rdata\0\0",
                0x10,
                CONSTANTS - MODULE,
                self.constants.len() as u32,
            ),
        ];
        for (index, (name, size, place, raw_size)) in sections.into_iter().enumerate() {
            // 0x80 + 24 + 0xE0
            let entry = 0x178 + index * 40;
            put(entry, &name);
            put(entry + 8, &size.to_le_bytes());
            put(entry + 12, &u32::to_le_bytes(place));
            put(entry + 16, &raw_size.to_le_bytes());
        }
        header
    }

    fn memory(&self) -> FakeMemory {
        let memory = FakeMemory::new();
        memory.add(MODULE, self.header());
        memory.add(CODE, self.code.clone());
        memory.add(CONSTANTS, self.constants.clone());
        memory
    }

    fn scan(&self) -> Scan {
        scan(&self.memory(), MODULE).unwrap()
    }
}

/// Where [`complete_game`] puts a pattern.
fn place_of(name: &str) -> u32 {
    let index = PATTERNS.iter().position(|p| p.name == name).unwrap();
    CODE + 0x400 + index as u32 * 0x800
}

/// A game with every pattern and all that the steps after it need, except for the patterns named.
fn complete_game(without: &[&str]) -> Game {
    let mut game = Game::new(0x2_0000);
    for pattern in PATTERNS {
        // Has the same bytes as Environment
        if pattern.name != "AreaInfo" && !without.contains(&pattern.name) {
            game.plant(pattern.name, place_of(pattern.name));
        }
    }
    // Pattern, and where the calls are, seen from the start of the match
    let calls: &[(&str, &[i32])] = &[
        ("Dialog", &[0x15]),
        ("OpenChest", &[0x28]),
        ("EnterMission", &[0x23]),
        ("SetDifficulty", &[0x8B]),
        ("ActiveQuest", &[0xF]),
        ("PartySearchButtonCallback", &[0xAD, 0xFD, 0x226, 0x237]),
        ("PartyWindowButtonCallback", &[0x55]),
        ("PlayerAdd", &[0x12]),
        ("PlayerKick", &[0x62, 0x8F]),
        ("PartyInvitations", &[0x34, 0x4D]),
        ("CompassFlag", &[0x4B, 0x83]),
        ("AiMode", &[0x83]),
        ("HeroCommand", &[0xF6, 0x13E]),
        ("HeroSkills", &[-0xB1, 0x1B]),
        ("Height", &[-0x5]),
    ];
    for (name, offsets) in calls {
        for offset in *offsets {
            game.put_call(place_of(name).wrapping_add_signed(*offset), CODE);
        }
    }
    game.put(place_of("FriendList") + 0x20, &[0x57, 0xB9]);
    game.put(place_of("RemoveFriend") + 0x10, &[0x50]);
    game.put_call(place_of("RemoveFriend") + 0x11, CODE);
    game.put(
        place_of("ValidateAsyncDecodeStr") - 0x40,
        &[0x55, 0x8B, 0xEC],
    );
    game
}

#[test]
fn a_complete_game_has_every_address() {
    let found = complete_game(&[]).scan();
    assert_eq!(found.missing, []);
    assert!(found.reading.is_ok());
}

#[test]
fn values_for_reading_are_pointers_in_the_code() {
    let mut game = complete_game(&[]);
    // -1 + 8
    game.put_u32(place_of("BasePointer") + 7, 0x0111_0000);
    // -1 - 3
    game.put_u32(place_of("AgentBase") - 4, 0x0222_0000);
    // The same pattern is used for two addresses: -1 + 6
    let environment = place_of("Environment") + 5;
    game.put_u32(environment, 0x0333_0000);

    let found = game.scan();

    let reading = found.reading.unwrap();
    assert_eq!(reading.base_pointer, 0x0111_0000);
    assert_eq!(reading.agent_base, 0x0222_0000);
    assert_eq!(reading.max_agents, 0x0222_0008);
    assert_eq!(reading.area_info, 0x0333_0000);
    assert_eq!(found.commands.environment.get(), Ok(environment));
}

#[test]
fn functions_and_hooks_are_places_in_the_code() {
    let commands = complete_game(&[]).scan().commands;

    let use_skill = place_of("UseSkill") - 1 - 0x127;
    assert_eq!(commands.use_skill.get(), Ok(use_skill));
    let change_target = place_of("ChangeTarget") - 1 - 0x89 + 1;
    assert_eq!(commands.change_target.get(), Ok(change_target));
    let trade_cancel = place_of("TradeCancel") - 1 - 6;
    assert_eq!(commands.trade_accept.get(), Ok(trade_cancel + 0x60));
    let main = place_of("Engine") - 1 - 0x22;
    assert_eq!(commands.main_start.get(), Ok(main));
    assert_eq!(commands.main_return.get(), Ok(main + 5));
    let render = place_of("Render") - 1 - 0x68;
    assert_eq!(commands.rendering_mod_return.get(), Ok(render + 0xA));
}

#[test]
fn some_pointers_are_away_from_the_pattern() {
    let mut game = complete_game(&[]);
    game.put_u32(place_of("PreGame") - 1 + 0x35, 0x0111_0000);
    game.put_u32(place_of("FrameArray") - 1 - 0x13, 0x0222_0000);
    game.put_u32(place_of("SceneContext") - 1 + 0x1B, 0x0333_0000);
    game.put_u32(place_of("ClickCoords") - 1 + 0xD, 0x0444_0000);
    game.put_u32(place_of("ClickCoords") - 1 + 0xD + 9, 0x0444_0004);
    game.put_u32(place_of("SalvageGlobal") - 1 + 1 - 4, 0x0555_0000);
    game.put_u32(place_of("ServerMessages") - 6, 0x0666_0000);

    let commands = game.scan().commands;

    assert_eq!(commands.pre_game.get(), Ok(0x0111_0000));
    assert_eq!(commands.frame_array.get(), Ok(0x0222_0000));
    assert_eq!(commands.scene_context.get(), Ok(0x0333_0000));
    assert_eq!(commands.time_on_map.get(), Ok(0x0333_000C));
    assert_eq!(commands.click_coords_x.get(), Ok(0x0444_0000));
    assert_eq!(commands.click_coords_y.get(), Ok(0x0444_0004));
    assert_eq!(commands.salvage_global.get(), Ok(0x0555_0000));
    assert_eq!(commands.server.get(), Ok(0x0666_0000));
}

#[test]
fn calls_lead_forwards_and_backwards() {
    let mut game = complete_game(&[]);
    let buttons = place_of("PartySearchButtonCallback") - 1 - 2;
    game.put_call(buttons + 0xB0, CODE + 0x1_F000);
    game.put_call(buttons + 0x100, CODE + 0x10);

    let commands = game.scan().commands;

    assert_eq!(commands.add_npc.get(), Ok(CODE + 0x1_F000));
    assert_eq!(commands.add_hero.get(), Ok(CODE + 0x10));
}

#[test]
fn the_friend_list_is_loaded_shortly_after_its_pattern() {
    let mut game = complete_game(&[]);
    let load = place_of("FriendList") + 0x20;
    game.put_u32(load + 2, 0x0111_0000);
    // A second one does not count
    game.put(load + 0x20, &[0x57, 0xB9, 1, 1, 1, 1]);

    let commands = game.scan().commands;
    assert_eq!(commands.friend_list.get(), Ok(0x0111_0000));
}

#[test]
fn jumps_on_the_way_to_a_function_are_followed() {
    let mut game = complete_game(&[]);
    let (first, second, function) = (CODE + 0x1_F000, CODE + 0x1_F100, CODE + 0x1_F112);
    game.put_call(place_of("RemoveFriend") + 0x11, first);
    // jmp, 5 bytes long
    game.put(first, &[0xE9, 0xFB, 0, 0, 0]);
    // short jmp, 2 bytes long
    game.put(second, &[0xEB, 0x10]);

    let commands = game.scan().commands;
    assert_eq!(commands.remove_friend.get(), Ok(function));
}

#[test]
fn a_function_begins_at_the_nearest_start_before() {
    let mut game = complete_game(&[]);
    let assertion = place_of("ValidateAsyncDecodeStr");
    for start in [assertion - 0x80, assertion + 0x20] {
        game.put(start, &[0x55, 0x8B, 0xEC]);
    }

    let commands = game.scan().commands;
    assert_eq!(
        commands.validate_async_decode_str.get(),
        Ok(assertion - 0x40)
    );
}

/// Seen in Gw.exe: other functions of the same file check their text too, and come first. Calling one of them instead crashed
/// the game when an NPC opened a dialog.
#[test]
fn the_decoder_is_not_another_function_that_checks_its_text() {
    let mut game = complete_game(&[]);
    let file = game.text_address(r"P:\Code\Engine\Text\TextApi.cpp");
    let coded_string = game.text_address("codedString");
    let check = [
        &[0xBA][..],
        &file.to_le_bytes(),
        &[0xB9],
        &coded_string.to_le_bytes(),
    ]
    .concat();
    game.put(CODE + 0x300, &[0x55, 0x8B, 0xEC]);
    game.put(CODE + 0x340, &check);
    let decoder = place_of("ValidateAsyncDecodeStr") - 0x40;
    game.put(decoder + 0x10, &check);

    let commands = game.scan().commands;
    assert_eq!(commands.validate_async_decode_str.get(), Ok(decoder));
}

#[test]
fn every_missing_pattern_is_named() {
    let found = Game::new(0x1000).scan();

    // 59 in RegisterScanPatterns, 1 for the chat log, 1 for the messages of the server and 1 for heights
    assert_eq!(found.missing.len(), 62);
    let error = found.reading.unwrap_err().to_string();
    for name in ["BasePointer", "Ping", "MyID", "AttributeInfo"] {
        assert!(error.contains(name), "{name} is not in: {error}");
    }
    // Patterns made from texts say which text is missing
    let friends = found.commands.friend_list.get().unwrap_err().to_string();
    assert!(friends.contains("FriendApi.cpp"), "{friends}");
}

#[test]
fn reading_works_without_a_pattern_for_commands() {
    let found = complete_game(&["Trader", "PartySearchButtonCallback"]).scan();

    assert!(found.reading.is_ok());
    let missing: Vec<_> = found.missing.iter().map(|m| m.name).collect();
    assert_eq!(missing, ["PartySearchButtonCallback", "Trader"]);
    assert!(found.missing.iter().all(|m| !m.needed_for_reading));
    assert_eq!(
        found.commands.add_hero.get(),
        Err(MemoryError::PatternNotFound(
            "PartySearchButtonCallback".to_owned()
        ))
    );
    assert!(found.commands.move_to.get().is_ok());
}

#[test]
fn reading_needs_all_of_its_patterns() {
    let found = complete_game(&["Ping", "Region"]).scan();

    assert_eq!(
        found.reading,
        Err(MemoryError::PatternNotFound("Ping, Region".to_owned()))
    );
    assert!(found.missing.iter().all(|m| m.needed_for_reading));
    assert!(found.commands.move_to.get().is_ok());
}

#[test]
fn other_code_in_place_of_a_call_or_an_empty_pointer_is_an_error() {
    let mut game = complete_game(&[]);
    game.put(place_of("OpenChest") - 1 + 0x29, &[FILLER]);
    game.put_u32(place_of("BuyItemBase") - 1 + 0xF, 0);

    let found = game.scan();

    let missing: Vec<_> = found.missing.iter().map(|m| m.name).collect();
    assert_eq!(missing, ["BuyItemBase", "OpenChest"]);
    assert!(found.commands.open_chest.get().is_err());
    assert!(found.commands.buy_item_base.get().is_err());
}

#[test]
fn a_match_may_cross_the_border_of_two_reads() {
    // The code is read in pieces of 1 MB
    let mut game = Game::new(0x10_1000);
    let place = CODE + 0x10_0000 - 3;
    game.plant("Move", place);

    assert_eq!(game.scan().commands.move_to.get(), Ok(place));
}

#[test]
fn code_behind_an_unreadable_page_is_searched() {
    let mut game = Game::new(0x4000);
    let place = CODE + 0x3100;
    game.plant("Move", place);
    let memory = FakeMemory::new();
    memory.add(MODULE, game.header());
    memory.add(CODE, &game.code[..0x1000]);
    memory.add(CODE + 0x3000, &game.code[0x3000..]);

    let found = scan(&memory, MODULE).unwrap();
    assert_eq!(found.commands.move_to.get(), Ok(place));
}

#[test]
fn something_else_than_a_program_is_refused() {
    let memory = FakeMemory::new();
    memory.add(MODULE, [0; 0x400]);
    assert!(scan(&memory, MODULE).is_err());

    let game = Game::new(0x100);
    let mut header = game.header();
    // Another name in place of .text
    header[0x178 + 40] = b'_';
    let memory = FakeMemory::new();
    memory.add(MODULE, header);
    let error = scan(&memory, MODULE).unwrap_err().to_string();
    assert!(error.contains("no code section"), "{error}");
}

/// A game that is closed after its header was read.
struct Closing(FakeMemory);

impl Memory for Closing {
    fn read_some(&self, address: u32, buffer: &mut [u8]) -> Result<usize, MemoryError> {
        if address >= CODE {
            return Err(MemoryError::ProcessClosed);
        }
        self.0.read_some(address, buffer)
    }

    fn write(&self, _: u32, _: &[u8]) -> Result<(), MemoryError> {
        Err(MemoryError::ProcessClosed)
    }
}

#[test]
fn a_closed_game_is_not_a_missing_pattern() {
    let memory = Closing(Game::new(0x1000).memory());
    assert_eq!(
        scan(&memory, MODULE).unwrap_err(),
        MemoryError::ProcessClosed
    );
}
