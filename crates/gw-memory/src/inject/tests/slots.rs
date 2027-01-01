//! What is written into a slot for each command.

use gw_core::{
    AgentId, AttributeId, BuffId, Command, DialogId, Difficulty, District, Error, Faction, Gold,
    HeroBehaviour, HeroId, HeroIndex, ItemId, MapId, Member, OnlineStatus, Position, Profession,
    QuestId, SkillId, SkillSlot, TitleId, WeaponSet,
};

use super::game::{FakeGame, QUEUE, entry};
use crate::inject::{Entry, Hook};

/// The first `numbers.len()` numbers of the slot, without the handler. The rest has to be untouched.
fn check(command: &Command, handler: fn(&Hook) -> u32, numbers: &[u32]) {
    let game = FakeGame::new();
    let mut hook = game.install().unwrap();
    for offset in (4..256).step_by(4) {
        game.set(QUEUE + offset, 0xEEEE_EEEE);
    }
    hook.send(&game, &entry(command)).unwrap();

    assert_eq!(game.number(QUEUE), handler(&hook), "{command:?}");
    let slot: Vec<u32> = (1..64).map(|i| game.number(QUEUE + 4 * i)).collect();
    let (written, rest) = slot.split_at(numbers.len());
    assert_eq!(written, numbers, "{command:?}");
    assert!(rest.iter().all(|n| *n == 0xEEEE_EEEE), "{command:?}");
}

/// PACKET_STRUCT: size, header and always ten values.
fn check_packet(command: &Command, size: u32, header: u32, values: &[u32]) {
    let mut numbers = vec![size, header];
    numbers.extend(values);
    numbers.resize(12, 0);
    check(command, |hook| hook.handlers.packet_send, &numbers);
}

// Sizes, headers and values as in the functions of GWA2.au3 and in GWA2_Headers.au3
#[test]
fn packets() {
    let agent = AgentId(0x77);
    check_packet(&Command::CancelAction, 0x4, 0x28, &[]);
    check_packet(&Command::CallTarget(agent), 0xC, 0x23, &[0xA, 0x77]);
    check_packet(&Command::Attack(agent), 0xC, 0x26, &[0x77, 0]);
    check_packet(&Command::TalkTo(agent), 0xC, 0x39, &[0x77]);
    check_packet(&Command::FollowPlayer(agent), 0x8, 0x33, &[0x77]);
    check_packet(&Command::Dialog(DialogId(0x84)), 0x8, 0x3B, &[0x84]);
    check_packet(&Command::DropBuff(BuffId(0x1234)), 0x8, 0x29, &[0x1234]);
    // QUEST_MISSING_DAUGHTER is 457
    check_packet(&Command::AbandonQuest(QuestId(457)), 0x8, 0x11, &[0x1C9]);
    check_packet(&Command::SetActiveQuest(QuestId(457)), 0x8, 0x14, &[0x1C9]);
    check_packet(&Command::ReturnToOutpost, 0x4, 0xA7, &[]);
    check_packet(&Command::SkipCinematic, 0x4, 0x63, &[]);
    let mode = Command::SetDifficulty;
    check_packet(&mode(Difficulty::Normal), 0x8, 0x9B, &[0]);
    check_packet(&mode(Difficulty::Hard), 0x8, 0x9B, &[1]);
}

#[test]
fn travel_goes_to_the_district_with_this_number() {
    let travel = |district: District, number| Command::Travel {
        map: MapId(0x1C1),
        region: district.region(),
        number,
        language: district.language(),
    };
    let german = travel(District::German, 0);
    check_packet(&german, 0x18, 0xB1, &[0x1C1, 2, 0, 3, 0]);
    let international = travel(District::International, 3);
    check_packet(&international, 0x18, 0xB1, &[0x1C1, 0xFFFF_FFFE, 3, 0, 0]);
}

#[test]
fn flags_are_set_and_removed_for_the_agent_of_the_hero() {
    let hero = HeroIndex::new(2).unwrap();
    let at = Some(Position::new(1.0, -2.0));
    let flag = Command::FlagHero { hero, at };
    let values = [0x62, 0x3F80_0000, 0xC000_0000, 0];
    check_packet(&flag, 0x14, 0x1A, &values);
    let unflag = Command::FlagHero { hero, at: None };
    let values = [0x62, 0x7F80_0000, 0x7F80_0000, 0];
    check_packet(&unflag, 0x14, 0x1A, &values);

    // GWA2.au3: CommandAll and CancelAll
    let values = [0x3F80_0000, 0xC000_0000, 0];
    check_packet(&Command::FlagParty(at), 0x10, 0x1B, &values);
    let values = [0x7F80_0000, 0x7F80_0000, 0];
    check_packet(&Command::FlagParty(None), 0x10, 0x1B, &values);
}

#[test]
fn commands_with_their_own_handler() {
    check(
        &Command::Move(Position::new(1.0, -2.0)),
        |hook| hook.handlers.move_to,
        &[0x3F80_0000, 0xC000_0000, 0],
    );
    check(
        &Command::ChangeTarget(AgentId(0x77)),
        |hook| hook.handlers.change_target,
        &[0x77],
    );
    // Not what an earlier command has left there
    check(
        &Command::EnterChallenge,
        |hook| hook.handlers.enter_mission,
        &[0],
    );
    // GWA2.au3: SetPlayerStatus
    for (status, number) in [(OnlineStatus::Offline, 0), (OnlineStatus::Online, 1)] {
        check(
            &Command::SetStatus(status),
            |hook| hook.handlers.player_status,
            &[number],
        );
    }
    // GWA2_Assembly.au3: OPEN_XUNLAI_STRUCT. The message, a number, two bytes
    check(
        &Command::OpenStorage,
        |hook| hook.handlers.ui_message,
        &[0x1000_0040, 0, 0x0101],
    );
    // Player, slot from 0, target, whether to call it
    let slot = SkillSlot::new(8).unwrap();
    let skill = |target| Command::UseSkill { slot, target };
    let handler = |hook: &Hook| hook.handlers.use_skill;
    check(&skill(Some(AgentId(0x77))), handler, &[0x51, 7, 0x77, 0]);
    check(&skill(None), handler, &[0x51, 7, 0x51, 0]);
    // Agent of the hero, target, slot from 0
    let hero = HeroIndex::new(2).unwrap();
    let skill = |target| Command::UseHeroSkill { hero, slot, target };
    let handler = |hook: &Hook| hook.handlers.use_hero_skill;
    check(&skill(Some(AgentId(0x77))), handler, &[0x62, 0x77, 7]);
    check(&skill(None), handler, &[0x62, 0x62, 7]);
}

#[test]
fn some_commands_are_chat_messages() {
    check_chat(&Command::Resign, b"/\0r\0e\0s\0i\0g\0n\0");
    check_chat(
        &Command::Invite("Al B".into()),
        b"/\0i\0n\0v\0i\0t\0e\0 \0A\0l\0 \0B\0",
    );
    check_chat(&Command::Stuck, b"/\0s\0t\0u\0c\0k\0");
    check_chat(&Command::Kneel, b"/\0k\0n\0e\0e\0l\0");
    check_chat(&Command::BonusItems, b"/\0b\0o\0n\0u\0s\0");
}

fn check_chat(command: &Command, text: &[u8]) {
    let game = FakeGame::new();
    let mut hook = game.install().unwrap();
    for offset in (4..256).step_by(4) {
        game.set(QUEUE + offset, 0xEEEE_EEEE);
    }
    hook.send(&game, &entry(command)).unwrap();

    assert_eq!(game.number(QUEUE), hook.handlers.send_chat);
    assert_eq!(game.number(QUEUE + 4), 0x64);
    // The original does not write here
    assert_eq!(game.number(QUEUE + 8), 0xEEEE_EEEE);
    // 122 UTF-16 units fill the slot
    let mut text = text.to_vec();
    text.resize(244, 0);
    assert_eq!(game.bytes(QUEUE + 12, 244), text);
    assert_eq!(game.number(QUEUE + 256), 0);
}

#[test]
fn moving_and_skills_need_a_player_and_flags_a_hero() {
    let new = |command: &Command| {
        Entry::new(
            command,
            || Err(Error::NotLoaded),
            |_| Err(Error::Unreadable("hero 2".to_owned())),
        )
    };
    let slot = SkillSlot::new(1).unwrap();
    let hero = HeroIndex::new(2).unwrap();
    let target = Some(AgentId(1));
    let not_loaded = Err(Error::NotLoaded);
    assert_eq!(new(&Command::Move(Position::default())), not_loaded);
    assert_eq!(new(&Command::UseSkill { slot, target }), not_loaded);
    assert_eq!(
        new(&Command::FlagHero { hero, at: None }),
        Err(Error::Unreadable("hero 2".to_owned()))
    );
    assert!(new(&Command::Resign).is_ok());
}

// The hero is agent 0x62, the player 0x51
#[test]
fn packets_for_heroes() {
    let hero = HeroIndex::new(2).unwrap();
    check_packet(&Command::AddHero(HeroId(11)), 0x8, 0x1E, &[11]);
    check_packet(&Command::KickHero(HeroId(11)), 0x8, 0x1F, &[11]);
    check_packet(&Command::KickAllHeroes, 0x8, 0x1F, &[0x28]);
    check_packet(&Command::AddHenchman(AgentId(5)), 0x8, 0x9F, &[5]);
    check_packet(&Command::KickHenchman(AgentId(5)), 0x8, 0xA8, &[5]);
    check_packet(&Command::LeaveParty, 0x4, 0xA2, &[]);
    check_packet(&Command::AcceptInvite(7), 0x8, 0x9C, &[7]);
    for (behaviour, number) in [
        (HeroBehaviour::Fight, 0),
        (HeroBehaviour::Guard, 1),
        (HeroBehaviour::Avoid, 2),
    ] {
        let command = Command::SetHeroBehaviour { hero, behaviour };
        check_packet(&command, 0xC, 0x15, &[0x62, number]);
    }
    let slot = SkillSlot::new(8).unwrap();
    let toggle = Command::ToggleHeroSkill { hero, slot };
    check_packet(&toggle, 0xC, 0x19, &[0x62, 7]);
}

#[test]
fn builds_of_the_player_and_of_heroes() {
    let hero = Member::Hero(HeroIndex::new(2).unwrap());
    let skills = [1, 2, 0, 4, 5, 6, 7, 3431].map(|id| (id != 0).then_some(SkillId(id)));
    for (of, agent) in [(Member::Player, 0x51), (hero, 0x62)] {
        let bar = Command::LoadSkillbar { of, skills };
        let values = [agent, 8, 1, 2, 0, 4, 5, 6, 7, 3431];
        check_packet(&bar, 0x2C, 0x5D, &values);
        let to = Profession::Dervish;
        let profession = Command::ChangeSecondProfession { of, to };
        check_packet(&profession, 0xC, 0x41, &[agent, 10]);

        // INCREASE_ATTRIBUTE_STRUCT and DECREASE_ATTRIBUTE_STRUCT
        let attribute = AttributeId(40);
        let raise = Command::IncreaseAttribute { of, attribute };
        check(&raise, |h| h.handlers.increase_attribute, &[40, agent]);
        let lower = Command::DecreaseAttribute { of, attribute };
        check(&lower, |h| h.handlers.decrease_attribute, &[40, agent]);
    }
}

#[test]
fn titles_and_weapon_sets() {
    check_packet(&Command::ShowTitle(Some(TitleId(0x29))), 0x8, 0x58, &[0x29]);
    check_packet(&Command::ShowTitle(None), 0x4, 0x59, &[]);
    // ACTION_STRUCT: action, flag, type
    for (set, action) in [(1, 0x81), (4, 0x84)] {
        let command = Command::ChangeWeaponSet(WeaponSet::new(set).unwrap());
        check(&command, |hook| hook.handlers.action, &[action, 0x20, 0]);
    }
}

#[test]
fn items_gold_and_chests() {
    let item = ItemId(0x123);
    let agent = AgentId(0x77);
    check_packet(&Command::UseItem(item), 0x8, 0x7E, &[0x123]);
    // The agent on the ground, not the item
    check_packet(&Command::PickUp(agent), 0xC, 0x3F, &[0x77, 0]);
    let drop = Command::DropItem { item, count: 250 };
    check_packet(&drop, 0xC, 0x2C, &[0x123, 250]);
    // The first slot is 0 for the game
    for (slot, number) in [(1, 0), (25, 24)] {
        let bag = 0x9;
        let to = Command::MoveItem { item, bag, slot };
        check_packet(&to, 0x10, 0x72, &[0x123, 9, number]);
    }
    check_packet(&Command::EquipItem(item), 0x8, 0x30, &[0x123]);
    let gold = Command::ChangeGold(Gold {
        carried: 150,
        stored: 99_850,
    });
    check_packet(&gold, 0xC, 0x7C, &[150, 99_850]);
    check_packet(&Command::GoToObject(agent), 0xC, 0x51, &[0x77, 0]);
    check_packet(&Command::OpenChest, 0x8, 0x53, &[2]);
    let kurzick = Command::DonateFaction(Faction::Kurzick);
    check_packet(&kurzick, 0x10, 0x35, &[0, 0, 5_000]);
    let luxon = Command::DonateFaction(Faction::Luxon);
    check_packet(&luxon, 0x10, 0x35, &[0, 1, 5_000]);
    let bundle = |hook: &Hook| hook.handlers.action;
    check(&Command::DropBundle, bundle, &[0xCD, 0x20, 0]);
}
