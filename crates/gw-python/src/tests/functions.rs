//! The functions for farms that play their own fight. Their steps are tested in gw-engine.

use std::time::Duration;

use super::*;

/// What the script printed after "begin".
fn printed(run: &Run) -> Vec<&str> {
    assert_eq!(run.result, Ok(()), "{:?}", run.messages(Level::Error));
    let infos = run.messages(Level::Info);
    let begin = infos.iter().position(|text| *text == "begin");
    let printed = &infos[begin.map_or(0, |begin| begin + 1)..];
    // After the script, the player goes back
    let end = printed
        .iter()
        .position(|text| text.starts_with("Travelling"));
    printed[..end.unwrap_or(printed.len())].to_vec()
}

fn hero(number: u8) -> HeroIndex {
    HeroIndex::new(number).unwrap()
}

// GWA2_ID_Heroes.au3: the numbers of Koss and Tahlkora
const KOSS: HeroId = HeroId(6);
const TAHLKORA: HeroId = HeroId(3);
const TEAM: &str =
    r#", "party": {"team": "bot", "heroes": [{"hero": "Koss"}, {"hero": "Tahlkora"}]}"#;

/// A bot that brings Koss and Tahlkora.
fn bot_with_heroes(folder: &Folder, lines: &[&str]) -> PathBuf {
    let bot = folder.bot(lines);
    let text = fs::read_to_string(&bot).unwrap();
    fs::write(&bot, text.replace(r#", "party": {"team": "keep"}"#, TEAM)).unwrap();
    bot
}

#[test]
fn a_hero_keeps_its_number_if_another_one_does_not_join() {
    let folder = Folder::new();
    let bot = bot_with_heroes(
        &folder,
        &[
            LEAVE,
            "print('begin')",
            "print([(hero.number, hero.name) for hero in gw.party.heroes()])",
            "gw.party.flag_hero(1, (10, 10))",
            "gw.party.flag_hero(2, (20, 20))",
            "gw.party.set_behaviour(1, 'avoid')",
            "gw.party.switch_skills(1, [1], False)",
            "gw.skills.start_hero_skill(1, 1)",
            "print(gw.skills.use_hero_skill(1, 1), gw.skills.is_recharged(1, 1), gw.skills.has_effect(39, 1))",
            "for call in (lambda: gw.skills.skillbar(1), lambda: gw.party.flag_hero(3, (0, 0))):",
            "    try:",
            "        call()",
            "    except gw.Error as error:",
            "        print(error)",
        ],
    );
    let tahlkora = Character::new().skill(SimSkill::heal(39, 10));
    let sim = scenario(field()).available(TAHLKORA, tahlkora).start();
    let run = play_on(&bot, &sim);
    assert_eq!(
        printed(&run),
        [
            "[(2, 'Tahlkora')]",
            "False False False",
            "this hero did not join",
            "there is no hero 3: the bot file has 2",
        ]
    );
    // She is the first in the party, and nothing was meant for her but the flag
    let commands = sim.commands().into_iter().map(|(_, command)| command);
    let for_heroes: Vec<_> = commands
        .filter(|command| {
            matches!(
                command,
                Command::FlagHero { .. }
                    | Command::SetHeroBehaviour { .. }
                    | Command::UseHeroSkill { .. }
            )
        })
        .collect();
    let flag = Command::FlagHero {
        hero: hero(1),
        at: Some(at(20., 20.)),
    };
    assert_eq!(for_heroes, [flag]);
}

#[test]
fn effects_and_skills_of_heroes_can_be_read_and_used() {
    let folder = Folder::new();
    let bot = bot_with_heroes(
        &folder,
        &[
            LEAVE,
            "print('begin')",
            "me = gw.agents.player()",
            "print(gw.skills.has_effect(39, 1), gw.skills.effect_time_left(39, 1))",
            "print(gw.skills.use_hero_skill(1, 1, me), gw.skills.use_hero_skill(1, 1, me))",
            "print(gw.skills.has_effect(39, 1), 18 < gw.skills.effect_time_left(39, 1) < 22)",
            "print(gw.skills.has_effect(39), gw.skills.has_effect('MARK_OF_PAIN', 1))",
            "gw.sleep(22)",
            "print(gw.skills.has_effect(39, 1), gw.skills.effect_time_left(39, 1))",
        ],
    );
    let koss = Character::new().skill(SimSkill::heal(39, 10).lasts(ms(20_000)));
    let sim = scenario(field()).available(KOSS, koss).start();
    let run = play_on(&bot, &sim);
    assert_eq!(
        printed(&run),
        [
            "False 0.0",
            "True False",
            "True True",
            "False False",
            "False 0.0"
        ]
    );
}

#[test]
fn a_function_is_called_on_the_way_and_what_it_raises_comes_out() {
    let folder = Folder::new();
    let bot = folder.bot(&[
        LEAVE,
        "print('begin')",
        "calls = []",
        "print(gw.move.run_to((1000, 0), while_running=lambda: calls.append(gw.agents.player().position.x)))",
        "print(len(calls) > 3 and calls == sorted(calls))",
        "try:",
        "    gw.move.run_to((9000, 0), while_running=lambda: {}['key'])",
        "except KeyError as error:",
        "    print(error)",
        "print(gw.agents.player().distance_to((1000, 0)) < 200)",
    ]);
    let run = play_on(&bot, &scenario(field()).start());
    assert_eq!(printed(&run), ["True", "True", "'key'", "True"]);
}

#[test]
fn death_ends_what_a_farm_waits_for() {
    for line in [
        "gw.move.run_to((9000, 0))",
        "gw.wait_until('energy', 30, lambda: False, alive=True)",
        "gw.sleep(6); gw.agents.check_alive()",
    ] {
        let folder = Folder::new();
        let sim = scenario(field())
            .at(ms(15_000), |world| world.kill_player())
            .start();
        // Into the field takes less than 15 s
        let run = play_on(
            &folder.bot(&[LEAVE, "gw.wait_until('', 30, lambda: gw.now() > 12)", line]),
            &sim,
        );
        assert!(
            run.error().starts_with("the player died"),
            "{line}: {run:?}"
        );
        assert!(now(&sim) < ms(40_000), "{line}: {:?}", now(&sim));
    }
}

#[test]
fn items_are_counted_used_and_picked_up() {
    let folder = Folder::new();
    // The bot has `"loot": false`
    let bot = folder.bot(&[
        LEAVE,
        "print('begin')",
        "print(gw.items.count_carried('BIRTHDAY_CUPCAKE'), gw.items.free_slots())",
        "print(gw.items.use_item('BIRTHDAY_CUPCAKE'), gw.items.count_carried(22269))",
        "print(gw.skills.has_effect(1945), gw.items.use_item('RED_IRIS_FLOWER'))",
        "flower = gw.items.on_ground('RED_IRIS_FLOWER')[0]",
        "print(len(gw.items.on_ground()), gw.items.pick_up(flower))",
        "print(gw.items.count_carried('RED_IRIS_FLOWER'), len(gw.items.on_ground()))",
        "gw.items.pick_up_items()",
        "print(len(gw.items.on_ground()))",
    ]);
    let food = Stuff::new(CUPCAKE)
        .stack(3)
        .effect(CUPCAKE_EFFECT, ms(10 * 60_000));
    // GWA2_ID_Items.au3: ID_RED_IRIS_FLOWER
    let ground = field()
        .item(at(700., 0.), Stuff::new(ModelId(2994)))
        .item(at(300., 0.), Stuff::gold(20));
    let sim = scenario(ground)
        .bag(BagIndex::new(1).unwrap(), 8)
        .carries(food)
        .start();
    let run = play_on(&bot, &sim);
    assert_eq!(
        printed(&run),
        ["3 7", "True 2", "True False", "2 True", "1 1", "0"]
    );
    assert_eq!(sim.world(|world| world.gold().carried), 20);
}

#[test]
fn an_agent_tells_its_hexes_and_points_of_health() {
    let folder = Folder::new();
    let bot = folder.bot(&[
        LEAVE,
        "print('begin')",
        "def look():",
        "    foe = gw.agents.foes()[0]",
        "    print(foe.is_hexed, foe.health_points)",
        "    return foe",
        "gw.skills.use_skill(1, look())",
        "look()",
        "print(gw.agents.middle_of_foes((0, 0)).x, gw.agents.middle_of_foes((0, 0), 2000).x)",
    ]);
    let player = Character::new().skill(SimSkill::damage(39, 100).hexes());
    let map = field()
        .foe(Foe::at(900., 0.).health(400).notices(-1.))
        .foe(Foe::at(1_900., 0.).health(400).notices(-1.));
    let run = play_on(&bot, &scenario(map).player(player).start());
    let printed = printed(&run);
    assert!(printed[0].starts_with("False"), "{printed:?}");
    assert_eq!(printed[1..], ["True 300.0", "900.0 1400.0"]);
}

#[test]
fn quests_are_taken_finished_and_abandoned() {
    let folder = Folder::new();
    let bot = folder.bot(&[
        LEAVE,
        "print('begin')",
        "print(gw.quests.is_in_log('MISSING_DAUGHTER'), gw.quests.abandon('MISSING_DAUGHTER'))",
        "gw.npc.talk((300, 0))",
        "gw.quests.take('MISSING_DAUGHTER')",
        "print(gw.quests.is_in_log(457), gw.quests.has_reward(457))",
        "try:",
        "    gw.quests.take_reward(457)",
        "except gw.Error as error:",
        "    print(str(error)[:18])",
        "print(gw.quests.abandon(457), gw.quests.is_in_log(457))",
        "try:",
        "    gw.quests.take('MISSING_DOG')",
        "except ValueError as error:",
        "    print(error)",
    ]);
    // GWA2.au3: AcceptQuest, for 457
    let take = DialogId(0x81_C901);
    let npc = Npc::at(300., 0.).answer(take, |world| world.take_quest(QuestId(457)));
    let run = play_on(&bot, &scenario(field().npc(npc)).start());
    assert_eq!(
        printed(&run),
        [
            "False False",
            "True False",
            "there is no reward",
            "True False",
            "there is no quest \"MISSING_DOG\"",
        ]
    );
}

#[test]
fn a_script_reads_titles_and_can_get_unstuck() {
    let folder = Folder::new();
    let bot = folder.bot(&[
        LEAVE,
        "print('begin')",
        "print(gw.party.title_points('norn'), gw.party.title_points('asura'))",
        "print(gw.npc.take_title_blessing((300, 0), 'norn'), gw.npc.take_title_blessing((300, 0), 'asura'))",
        "print(gw.move.unstick())",
        "gw.sleep(11)",
        "print(gw.move.unstick(), gw.move.unstick())",
        "foe = gw.agents.foes()[0]",
        "print(foe.is_fighting, gw.move.aggro(foe), gw.agents.agent(foe).is_fighting)",
    ]);
    let map = field()
        .npc(Npc::at(300., 0.))
        .foe(Foe::at(3_000., 0.).damage(0));
    let sim = scenario(map).title(TitleId(41), 160_000).start();
    let run = play_on(&bot, &sim);
    assert_eq!(
        printed(&run),
        [
            "160000 0",
            "Taking the blessing for the title",
            "False True",
            "False",
            "True False",
            "False True True"
        ]
    );
    let stuck = |(_, command): &&(Duration, Command)| *command == Command::Stuck;
    assert_eq!(sim.commands().iter().filter(stuck).count(), 1);
}

#[test]
fn title_points_that_cannot_be_read_are_an_error() {
    let folder = Folder::new();
    let bot = folder.bot(&[
        "print('begin')",
        "try:",
        "    gw.party.title_points('norn')",
        "except gw.Unreadable:",
        "    print('unreadable')",
    ]);
    let sim = scenario(field()).start();
    sim.world(|world| world.unreadable(Value::Titles, ms(60_000)));
    assert_eq!(printed(&play_on(&bot, &sim)), ["unreadable"]);
    // It was patient first
    let time = now(&sim);
    assert!(time >= ms(10_000) && time < ms(20_000), "{time:?}");
}

#[test]
fn a_challenge_is_entered_and_left_by_resigning() {
    let folder = Folder::new();
    let bot = folder.bot(&[
        "print('begin')",
        "gw.travel.enter_challenge('ASPENWOOD_GATE_LUXON')",
        "print(gw.map.is_explorable())",
    ]);
    let challenge = || Map::outpost(GATE, at(0., 0.)).challenge(GATE);
    let area = || Map::explorable(GATE, at(0., 0.));
    let sim = Scenario::new(challenge()).map(area()).start();
    let run = play_on(&bot, &sim);
    assert_eq!(run.result, Ok(()));
    assert!(run.messages(Level::Info).contains(&"True"));
    let sent = |wanted: Command| {
        let commands = sim.commands();
        commands.iter().any(|(_, command)| *command == wanted)
    };
    assert!(sent(Command::Resign) && sent(Command::ReturnToOutpost));

    let folder = Folder::new();
    let bot = folder.bot(&[
        "print('begin')",
        "try:",
        "    gw.travel.enter_challenge(389, timeout=5)",
        "except gw.CommandLost as error:",
        "    print('lost', gw.map.is_outpost())",
    ]);
    let sim = Scenario::new(challenge()).map(area()).start();
    sim.world(|world| world.lose_next_of(1, |command| *command == Command::EnterChallenge));
    assert!(printed(&play_on(&bot, &sim)).contains(&"lost True"));
}

#[test]
fn a_maintained_enchantment_is_ended() {
    let folder = Folder::new();
    // GWA2_ID_Skills.au3: ID_BALTHAZARS_SPIRIT
    let bot = folder.bot(&[
        LEAVE,
        "print('begin')",
        "me = gw.agents.player()",
        "print(gw.skills.drop_enchantment('BALTHAZARS_SPIRIT'))",
        "gw.skills.use_skill(1)",
        "print(gw.skills.maintained() == [(242, me.id)], gw.skills.has_effect(242))",
        "print(gw.skills.drop_enchantment(242, me.id + 1), gw.skills.drop_enchantment('BALTHAZARS_SPIRIT'))",
        "print(gw.skills.maintained(), gw.skills.has_effect(242))",
    ]);
    let spirit = SimSkill::new(242, Effect::Nothing).maintained();
    let sim = scenario(field())
        .player(Character::new().skill(spirit))
        .start();
    assert_eq!(
        printed(&play_on(&bot, &sim)),
        ["False", "True True", "False True", "[] False"]
    );
}
