//! Installs the hook and lets the main loop of a made-up game run through it.

use gw_core::{AgentId, AttributeId, Command, HeroIndex, Member, Position, SkillSlot, WeaponSet};

use std::sync::atomic::Ordering;

use super::cpu::{Call, Cpu, EBP, ESP};
use super::game::{
    ADDRESSES, AGENT_COUNT, AGENTS, BLOCK, COUNTER, FakeGame, MAIN_START, MODULE, QUEUE,
    SAVED_INDEX, UNCHANGED, addresses, entry,
};
use crate::inject::{Hook, HookAddresses, InjectError, NEXT};
use crate::{Memory, MemoryError};

const STACK: u32 = 0x0010_0000;
const TOP: u32 = STACK + 0x800;
const CONNECTION: u32 = 0x0C00_0000;
/// Of the map that is loaded in [`load_map`].
const MAP: u32 = 5;
const MAPS: u32 = 0x00C0_0000;
/// Holds the map ID at `+0x198`.
const CONTEXT: u32 = 0x00D0_2000;

/// A game before the first login: the base pointer is empty.
pub fn game() -> FakeGame {
    let game = FakeGame::new();
    game.add(STACK, &[0x11; 0x1000]);
    game.set(ADDRESSES.packet_location, CONNECTION);
    game
}

/// Fills the chain that the hook follows from the base pointer to the map, and gives the map its flags.
pub fn load_map(game: &FakeGame, map: u32, flags: u32) {
    game.add(0x00D0_0000, &[0; 0x100]);
    game.add(0x00D0_1000, &[0; 0x100]);
    game.add(CONTEXT, &[0; 0x200]);
    game.add(MAPS, &[0; 0x7C * 8]);
    game.set(ADDRESSES.base_pointer, 0x00D0_0000);
    game.set(0x00D0_0000, 0x00D0_0040);
    game.set(0x00D0_0058, 0x00D0_1000);
    game.set(0x00D0_1044, CONTEXT);
    game.set(CONTEXT + 0x198, map);
    game.set(CONTEXT + 0x19C, 1);
    game.set(ADDRESSES.environment, MAPS);
    game.set(MAPS + 0x7C * map + 0x10, flags);
}

/// One round of the main loop. Checks that the game notices nothing of the hook.
fn round(game: &FakeGame) -> Vec<Call> {
    round_with(game, |_| {})
}

pub fn round_with(game: &FakeGame, called: impl FnMut(&Call)) -> Vec<Call> {
    game.set(TOP + 8, 0x4248_0000);
    let before = Cpu {
        registers: [1, 2, 3, 4, TOP, 6, 7, 8],
        flags: 0x246,
        ip: MAIN_START,
        loaded: Vec::new(),
        calls: Vec::new(),
    };
    let stack = game.bytes(TOP, 0x100);
    let mut after = before.clone();
    after.run(game, MAIN_START + 5, called);

    let mut expected = before;
    // The two instructions that were replaced
    expected.registers[EBP] = expected.registers[ESP];
    expected.loaded.push(0x4248_0000);
    expected.ip = MAIN_START + 5;
    expected.calls = after.calls.clone();
    assert_eq!(after, expected);
    assert_eq!(game.bytes(TOP, 0x100), stack);
    after.calls
}

fn target(id: u32) -> Command {
    Command::ChangeTarget(AgentId(id))
}

/// The targets that were chosen by these calls.
fn targets(calls: &[Call]) -> Vec<u32> {
    calls
        .iter()
        .map(|call| {
            assert_eq!(call.function, ADDRESSES.change_target);
            assert_eq!(call.stack[1], 0);
            call.stack[0]
        })
        .collect()
}

fn send(game: &FakeGame, hook: &mut Hook, command: &Command) {
    hook.send(game, &entry(command)).unwrap();
}

#[test]
fn an_empty_queue_changes_nothing() {
    let game = game();
    game.install().unwrap();
    assert_eq!(round(&game), []);
    assert_eq!(game.number(COUNTER), 0);
}

#[test]
fn each_handler_calls_its_function_and_leaves_the_stack_as_it_was() {
    let game = game();
    let mut hook = game.install().unwrap();
    let slot = |number: u32| QUEUE + 256 * number;

    send(&game, &mut hook, &Command::Attack(AgentId(0x77)));
    send(&game, &mut hook, &Command::Resign);
    let skill = Command::UseSkill {
        slot: SkillSlot::new(3).unwrap(),
        target: Some(AgentId(0x77)),
    };
    send(&game, &mut hook, &skill);
    send(&game, &mut hook, &target(0x77));
    send(&game, &mut hook, &Command::Move(Position::new(1.0, 2.0)));
    let (of, attribute) = (Member::Player, AttributeId(0x2C));
    let raise = Command::IncreaseAttribute { of, attribute };
    send(&game, &mut hook, &raise);
    let lower = Command::DecreaseAttribute { of, attribute };
    send(&game, &mut hook, &lower);

    let of_hero = Command::UseHeroSkill {
        hero: HeroIndex::new(2).unwrap(),
        slot: SkillSlot::new(3).unwrap(),
        target: Some(AgentId(0x77)),
    };
    send(&game, &mut hook, &of_hero);
    send(&game, &mut hook, &Command::EnterChallenge);

    let run = |function: u32, arguments: &[u32]| {
        let calls = round(&game);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].function, function);
        assert_eq!(calls[0].stack[..arguments.len()], *arguments);
    };
    // Connection, size, packet
    run(ADDRESSES.packet_send, &[CONNECTION, 0xC, slot(0) + 8]);
    run(ADDRESSES.packet_send, &[CONNECTION, 0x11C, slot(1) + 4]);
    // Player, skill from 0, target, whether to call it
    run(ADDRESSES.use_skill, &[0x51, 2, 0x77, 0]);
    run(ADDRESSES.change_target, &[0x77, 0]);
    run(ADDRESSES.move_to, &[slot(4) + 4]);
    // Agent, attribute
    run(ADDRESSES.increase_attribute, &[0x51, 0x2C]);
    run(ADDRESSES.decrease_attribute, &[0x51, 0x2C]);
    // Hero, skill from 0, target
    run(ADDRESSES.use_hero_skill, &[0x62, 2, 0x77]);
    run(ADDRESSES.enter_mission, &[0]);
    assert_eq!(round(&game), []);
}

/// The game closes itself with an assertion in AvSelect.cpp if it is told to choose an agent that is gone.
#[test]
fn nobody_who_is_gone_is_chosen() {
    let game = game();
    let mut hook = game.install().unwrap();
    let mut chosen = |id| {
        send(&game, &mut hook, &target(id));
        targets(&round(&game))
    };
    assert_eq!(chosen(185), [185]);
    game.set(AGENTS + 4 * 185, 0);
    assert_eq!(chosen(185), []);
    assert_eq!(chosen(186), [186]);
    // Behind the end of the list, whatever is there
    game.set(ADDRESSES.max_agents, 186);
    assert_eq!(chosen(186), []);
    // To choose nobody is allowed
    assert_eq!(chosen(0), [0]);
    // There is no list while a map loads
    game.set(ADDRESSES.max_agents, AGENT_COUNT);
    game.set(ADDRESSES.agent_base, 0);
    assert_eq!(chosen(7), []);
}

#[test]
fn an_action_is_called_on_one_of_two_objects() {
    let game = game();
    game.add(0x00D1_0000, &[0; 0x10]);
    game.set(ADDRESSES.action_base, 0x00D1_0000);
    game.set(0x00D1_0004, 0x00D2_0000);
    game.set(0x00D1_000C, 0x00D3_0000);
    let mut hook = game.install().unwrap();
    let weapons = Command::ChangeWeaponSet(WeaponSet::new(2).unwrap());
    send(&game, &mut hook, &weapons);
    send(&game, &mut hook, &weapons);
    // No command uses the other type yet
    game.set(QUEUE + 256 + 0xC, 1);
    for (number, object) in [(0, 0x00D3_00A8), (1, 0x00D2_00A8)] {
        let calls = round(&game);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].function, ADDRESSES.action);
        assert_eq!(calls[0].ecx, object);
        // Whether it begins, where the action is, and 0
        assert_eq!(calls[0].stack[..3], [0x20, QUEUE + 256 * number + 4, 0]);
    }
}

#[test]
fn a_chat_packet_in_the_last_slot_can_be_read_to_its_end() {
    let game = game();
    game.install().unwrap();
    assert!(game.bytes(QUEUE + 63 * 256 + 4, 0x11C).len() == 0x11C);
}

#[test]
fn the_queue_goes_on_at_the_first_slot_after_the_last() {
    let game = game();
    load_map(&game, MAP, 0);
    let mut hook = game.install().unwrap();
    for id in 1..=130 {
        send(&game, &mut hook, &target(id));
        assert_eq!(targets(&round(&game)), [id]);
        assert_eq!(game.number(COUNTER), id % 64);
    }
}

#[test]
fn a_full_queue_is_an_error_and_keeps_what_waits() {
    let game = game();
    let mut hook = game.install().unwrap();
    for id in 1..=64 {
        send(&game, &mut hook, &target(id));
    }
    let slots = game.bytes(QUEUE, 64 * 256);
    let error = hook.send(&game, &entry(&target(65))).unwrap_err();
    assert_eq!(error, InjectError::QueueFull);
    assert_eq!(game.bytes(QUEUE, 64 * 256), slots);

    assert_eq!(targets(&round(&game)), [1]);
    send(&game, &mut hook, &target(65));
    for id in 2..=65 {
        assert_eq!(targets(&round(&game)), [id]);
    }
}

#[test]
fn commands_are_thrown_away_on_some_maps() {
    // Without a map ID, and with either flag
    for (map, flags) in [(0, 0), (MAP, 1), (MAP, 0x4_0000)] {
        let game = game();
        load_map(&game, map, flags);
        let mut hook = game.install().unwrap();
        // Also past the last slot
        for number in 1..=65 {
            send(&game, &mut hook, &target(number));
            assert_eq!(round(&game), [], "map {map}, flags {flags:#x}");
            assert_eq!(game.number(COUNTER), number % 64);
        }
        // The next one on another map runs
        game.set(CONTEXT + 0x198, 1);
        send(&game, &mut hook, &target(7));
        assert_eq!(targets(&round(&game)), [7]);
    }
}

#[test]
fn commands_run_while_a_part_of_the_chain_is_empty() {
    for empty in [
        ADDRESSES.base_pointer,
        0x00D0_0000,
        0x00D0_0058,
        0x00D0_1044,
        CONTEXT + 0x19C,
    ] {
        let game = game();
        // Would throw it away if the chain were whole
        load_map(&game, MAP, 1);
        game.set(empty, 0);
        let mut hook = game.install().unwrap();
        send(&game, &mut hook, &target(7));
        assert_eq!(targets(&round(&game)), [7], "{empty:#x}");
    }
}

#[test]
fn a_main_loop_inside_of_a_command_does_not_count_it_twice() {
    let game = game();
    let mut hook = game.install().unwrap();
    send(&game, &mut hook, &target(1));
    send(&game, &mut hook, &target(2));
    // While the first one runs, its slot is empty but still the current one
    let calls = round_with(&game, |_| {
        assert_eq!(game.number(QUEUE), 0);
        assert_eq!(game.number(COUNTER), 0);
        let mut inner = Cpu {
            registers: [0, 0, 0, 0, STACK + 0x400, 0, 0, 0],
            flags: 0,
            ip: MAIN_START,
            loaded: Vec::new(),
            calls: Vec::new(),
        };
        inner.run(&game, MAIN_START + 5, |_| {});
        assert_eq!(inner.calls, []);
    });
    assert_eq!(targets(&calls), [1]);
    assert_eq!(targets(&round(&game)), [2]);
}

#[test]
fn a_command_that_moved_the_counter_itself_is_not_counted() {
    let game = game();
    let mut hook = game.install().unwrap();
    send(&game, &mut hook, &target(1));
    round_with(&game, |_| game.set(COUNTER, 9));
    assert_eq!(game.number(SAVED_INDEX), 0);
    assert_eq!(game.number(COUNTER), 9);
}

#[test]
fn the_jump_is_written_last_and_once() {
    let game = game();
    game.install().unwrap();
    let writes = game.writes.lock().unwrap();
    assert_eq!(writes.last(), Some(&(MAIN_START, 5)));
    let others = &writes[..writes.len() - 1];
    assert!(!others.is_empty());
    assert!(others.iter().all(|(address, _)| *address >= BLOCK));
}

#[test]
fn the_handler_is_written_last_and_alone() {
    let game = game();
    let mut hook = game.install().unwrap();
    for (number, command) in [target(7), Command::Resign, Command::CancelAction]
        .iter()
        .enumerate()
    {
        game.writes.lock().unwrap().clear();
        send(&game, &mut hook, command);
        let slot = QUEUE + 256 * number as u32;
        let writes = game.writes.lock().unwrap();
        // After it only which slot is next, which the game does not read
        let [values @ .., handler, next] = &writes[..] else {
            panic!("{writes:?}");
        };
        assert_eq!((*handler, *next), ((slot, 4), (BLOCK + NEXT, 4)));
        assert!(values.iter().all(|(a, _)| *a >= slot + 4));
    }
}

#[test]
fn a_failure_half_way_leaves_the_game_as_it_was() {
    let failing = |change: fn(&mut FakeGame)| {
        let mut game = game();
        change(&mut game);
        assert!(matches!(game.install(), Err(InjectError::Memory(_))));
        assert_eq!(game.main_start(), UNCHANGED);
        assert_eq!(game.stopped.load(Ordering::SeqCst), 0);
    };
    failing(|game| game.no_room = true);
    failing(|game| game.fail_from = Some(0));
    // The block is there, the jump is not
    failing(|game| game.fail_from = Some(1));
    // The system says that something was written, but it was not
    failing(|game| game.lose = Some(BLOCK..BLOCK + 0x1_0000));
    failing(|game| game.lose = Some(MAIN_START..MAIN_START + 1));
    // Only the first bytes of the jump
    failing(|game| game.half = Some(3).into());
}

#[test]
fn a_command_that_was_written_by_half_does_not_run_and_can_be_sent_again() {
    let mut game = game();
    let mut hook = game.install().unwrap();
    let written = game.writes.lock().unwrap().len();
    game.fail_from = Some(written + 1);
    assert!(hook.send(&game, &entry(&target(1))).is_err());
    assert_eq!(round(&game), []);

    game.fail_from = None;
    send(&game, &mut hook, &target(2));
    assert_eq!(targets(&round(&game)), [2]);
}

#[test]
fn a_restarted_program_uses_the_code_that_is_there() {
    let game = game();
    let mut hook = game.install().unwrap();
    for id in 1..=3 {
        send(&game, &mut hook, &target(id));
        round(&game);
    }
    // Still wait when the program ends
    send(&game, &mut hook, &target(4));
    send(&game, &mut hook, &target(5));
    game.writes.lock().unwrap().clear();

    let mut hook = game.install().unwrap();
    assert_eq!(*game.writes.lock().unwrap(), []);
    assert_eq!(*game.allocated.lock().unwrap(), [BLOCK]);
    send(&game, &mut hook, &target(6));
    for id in 4..=6 {
        assert_eq!(targets(&round(&game)), [id]);
    }
    assert_eq!(round(&game), []);
}

/// The bot, its recording and the window each have their own way to the game.
#[test]
fn commands_of_several_programs_run_in_their_order_without_a_gap() {
    let game = game();
    let mut hooks = [game.install().unwrap(), game.install().unwrap()];
    for id in 1..=200 {
        let number = usize::from(id % 3 == 0);
        send(&game, &mut hooks[number], &target(id));
        assert_eq!(targets(&round(&game)), [id]);
    }
    for id in 201..=204 {
        send(&game, &mut hooks[id as usize % 2], &target(id));
    }
    for id in 201..=204 {
        assert_eq!(targets(&round(&game)), [id]);
    }
}

/// The game empties a slot before it runs the command, and counts on only after it.
#[test]
fn a_command_that_is_sent_while_another_one_runs_comes_after_it() {
    let game = game();
    let mut hook = game.install().unwrap();
    let mut other = game.install().unwrap();
    send(&game, &mut hook, &target(1));
    let calls = round_with(&game, |_| send(&game, &mut other, &target(2)));
    assert_eq!(targets(&calls), [1]);
    assert_eq!(targets(&round(&game)), [2]);
}

/// An older version of this program sends commands without writing down which slot is next.
#[test]
fn after_an_older_version_the_next_command_runs_at_once() {
    let game = game();
    let mut hook = game.install().unwrap();
    send(&game, &mut hook, &target(1));
    round(&game);
    let noted = game.number(BLOCK + NEXT);
    for id in 2..=6 {
        send(&game, &mut hook, &target(id));
        round(&game);
    }
    game.set(BLOCK + NEXT, noted);
    send(&game, &mut hook, &target(7));
    assert_eq!(targets(&round(&game)), [7]);
}

/// As it was left by a version whose recording and bot counted for themselves.
#[test]
fn commands_that_never_ran_are_thrown_away_and_those_that_wait_are_not() {
    let game = game();
    let mut hook = game.install().unwrap();
    for id in 1..=20 {
        send(&game, &mut hook, &target(id));
    }
    // The game has come to slot 2. In 2 and 3 are commands that still wait, and 4 to 9 are a gap
    round(&game);
    round(&game);
    for slot in 4..10 {
        game.set(QUEUE + 256 * slot, 0);
    }
    game.set(BLOCK + NEXT, 0);
    let mut hook = game.install().unwrap();
    for id in 101..=110 {
        send(&game, &mut hook, &target(id));
    }
    for id in [3, 4].into_iter().chain(101..=110) {
        assert_eq!(targets(&round(&game)), [id]);
    }
    assert_eq!(round(&game), []);
}

#[test]
fn a_restarted_program_finds_the_place_behind_the_last_slot() {
    let game = game();
    let mut hook = game.install().unwrap();
    for id in 1..=62 {
        send(&game, &mut hook, &target(id));
        round(&game);
    }
    // In slots 62, 63 and 0
    for id in 63..=65 {
        send(&game, &mut hook, &target(id));
    }
    let mut hook = game.install().unwrap();
    send(&game, &mut hook, &target(66));
    for id in 63..=66 {
        assert_eq!(targets(&round(&game)), [id]);
    }
}

#[test]
fn a_restarted_program_does_not_overwrite_a_full_queue() {
    let game = game();
    let mut hook = game.install().unwrap();
    for id in 1..=70 {
        send(&game, &mut hook, &target(id));
        if id <= 6 {
            round(&game);
        }
    }
    let mut hook = game.install().unwrap();
    let error = hook.send(&game, &entry(&target(71))).unwrap_err();
    assert_eq!(error, InjectError::QueueFull);
    round(&game);
    send(&game, &mut hook, &target(71));
    for id in 8..=71 {
        assert_eq!(targets(&round(&game)), [id]);
    }
}

#[test]
fn a_broken_counter_is_an_error() {
    let game = game();
    game.install().unwrap();
    game.set(COUNTER, 64);
    assert!(game.install().is_err());
}

#[test]
fn a_client_with_the_autoit_marker_is_refused() {
    let game = game();
    game.add(0x0900_0000, b"GWA2RAPI\0\0\0\0\0\0\0\0");
    let error = game.install().unwrap_err();
    assert_eq!(error, InjectError::Memory(MemoryError::ModifiedByAutoIt));
    assert_eq!(*game.writes.lock().unwrap(), []);
}

#[test]
fn unknown_code_at_the_hook_is_refused() {
    let refused = |change: fn(&FakeGame)| {
        let game = game();
        change(&game);
        let before = game.main_start();
        assert!(matches!(
            game.install(),
            Err(InjectError::UnknownCode { address: MAIN_START, found }) if found == before
        ));
        assert_eq!(*game.writes.lock().unwrap(), []);
        assert_eq!(*game.allocated.lock().unwrap(), []);
    };
    // One byte differs
    refused(|game| game.memory.write(MAIN_START + 4, &[0x0C]).unwrap());
    // The jump of another program, to code without our marker and to nowhere
    refused(|game| {
        game.add(0x0B00_0000, &[0x90; 0x100]);
        // 0B000050 - (00456700 + 5) = 0ABA994B
        let jump = [0xE9, 0x4B, 0x99, 0xBA, 0x0A];
        game.memory.write(MAIN_START, &jump).unwrap();
    });
    refused(|game| {
        let jump = [0xE9, 0, 0, 0, 0x70];
        game.memory.write(MAIN_START, &jump).unwrap();
    });
}

#[test]
fn the_code_of_another_version_is_refused() {
    // The number of the version, and a byte of the code that somebody forgot to count as a new version
    for changed in [BLOCK + 8, BLOCK + 0x30] {
        let game = game();
        game.install().unwrap();
        game.set(changed, game.number(changed) ^ 0xFF);
        game.writes.lock().unwrap().clear();
        assert_eq!(game.install().unwrap_err(), InjectError::OtherVersion);
        assert_eq!(*game.writes.lock().unwrap(), []);
    }
}

#[test]
fn the_main_loop_is_not_changed_under_a_thread_that_is_in_it() {
    let game = game();
    // At the second instruction, then at the last byte, then at the first instruction, which may be replaced
    *game.threads.lock().unwrap() = vec![
        vec![0x7700_0000, MAIN_START + 2],
        vec![MAIN_START + 4, MAIN_START - 1],
        vec![MAIN_START, MAIN_START + 5],
    ];
    game.install().unwrap();
    assert_eq!(game.pauses.load(Ordering::SeqCst), 3);
    assert_eq!(game.stopped.load(Ordering::SeqCst), 0);
    assert_eq!(game.main_start()[0], 0xE9);
}

#[test]
fn a_main_loop_that_is_always_in_use_is_an_error() {
    let game = game();
    *game.threads.lock().unwrap() = vec![vec![MAIN_START + 2]; 1000];
    assert_eq!(game.install().unwrap_err(), InjectError::Busy);
    assert_eq!(game.main_start(), UNCHANGED);
    assert_eq!(game.stopped.load(Ordering::SeqCst), 0);
}

#[test]
fn a_missing_function_stops_only_its_own_commands() {
    let game = game();
    let missing = MemoryError::PatternNotFound("UseSkill".to_owned());
    let addresses = HookAddresses {
        use_skill: Err(missing.clone()).into(),
        ..addresses()
    };
    assert_eq!(addresses.missing(), std::slice::from_ref(&missing));
    let mut hook = Hook::install(&game, MODULE, &addresses).unwrap();

    let slot = SkillSlot::new(1).unwrap();
    let skill = entry(&Command::UseSkill { slot, target: None });
    assert_eq!(hook.send(&game, &skill), Err(missing.into()));
    assert_eq!(round(&game), []);
    send(&game, &mut hook, &target(7));
    assert_eq!(targets(&round(&game)), [7]);
}

#[test]
fn a_missing_function_for_builds_stops_only_its_own_commands() {
    let game = game();
    let missing = |name: &str| MemoryError::PatternNotFound(name.to_owned());
    let addresses = HookAddresses {
        action_base: Err(missing("ActionBase")).into(),
        increase_attribute: Err(missing("IncreaseAttribute")).into(),
        ..addresses()
    };
    let names = [missing("ActionBase"), missing("IncreaseAttribute")];
    assert_eq!(addresses.missing(), names);
    let mut hook = Hook::install(&game, MODULE, &addresses).unwrap();

    let (of, attribute) = (Member::Player, AttributeId(1));
    let weapons = Command::ChangeWeaponSet(WeaponSet::new(1).unwrap());
    let raise = Command::IncreaseAttribute { of, attribute };
    for (command, name) in [weapons, raise].iter().zip(names) {
        assert_eq!(hook.send(&game, &entry(command)), Err(name.into()));
    }
    let lower = Command::DecreaseAttribute { of, attribute };
    send(&game, &mut hook, &lower);
    let calls = round(&game);
    assert_eq!(calls[0].function, ADDRESSES.decrease_attribute);
}

#[test]
fn without_the_function_for_missions_only_they_cannot_be_entered() {
    let game = game();
    let missing = MemoryError::PatternNotFound("EnterMission".to_owned());
    let addresses = HookAddresses {
        enter_mission: Err(missing.clone()).into(),
        ..addresses()
    };
    assert_eq!(addresses.missing(), std::slice::from_ref(&missing));
    let mut hook = Hook::install(&game, MODULE, &addresses).unwrap();
    let enter = entry(&Command::EnterChallenge);
    assert_eq!(hook.send(&game, &enter), Err(missing.into()));
    send(&game, &mut hook, &target(7));
    assert_eq!(targets(&round(&game)), [7]);
}

#[test]
fn without_a_place_for_the_hook_nothing_is_changed() {
    let missing = MemoryError::PatternNotFound("Engine".to_owned());
    for addresses in [
        HookAddresses {
            main_start: Err(missing.clone()).into(),
            ..addresses()
        },
        HookAddresses {
            main_return: Err(missing.clone()).into(),
            ..addresses()
        },
    ] {
        let game = game();
        let result = Hook::install(&game, MODULE, &addresses);
        assert_eq!(result.unwrap_err(), missing.clone().into());
        assert_eq!(game.main_start(), UNCHANGED);
    }
}

#[test]
fn commands_wait_until_the_main_loop_takes_them() {
    let game = game();
    let mut hook = game.install().unwrap();
    send(&game, &mut hook, &target(1));
    send(&game, &mut hook, &target(2));
    assert_eq!(hook.waiting(&game), Ok(2));
    round(&game);
    assert_eq!(hook.waiting(&game), Ok(1));
}

#[test]
fn a_program_that_installs_the_code_at_the_same_time_can_be_faster() {
    let game = game();
    // The window, while a script gets ready
    *game.before_pause.lock().unwrap() = Some(Box::new(|game| {
        game.install().unwrap();
    }));
    let mut hook = game.install().unwrap();
    // The second block that was taken is the one in use
    assert_eq!(game.allocated.lock().unwrap().len(), 2);
    let second = BLOCK + 0x0010_0000;
    hook.send(&game, &entry(&target(7))).unwrap();
    assert_ne!(game.number(second + 0x1100), 0);
    assert_eq!(game.number(QUEUE), 0);
}
