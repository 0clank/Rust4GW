//! Underworld of bots/missions, as in `farms`. The way is as long as in the game, the foes on it are few.

use super::farms::*;
use super::fow::{forget, gives, gold, in_week, pays, reward, take};
use super::froggy::{answers, visits, when_at};
use super::*;

const UNDERWORLD: &str = "missions/underworld";
const WITH_SCROLL: &str = "With a scroll";
// GWA2_ID_Maps.au3
const TEMPLE_OF_THE_AGES: MapId = MapId(138);
const CHANTRY_OF_SECRETS: MapId = MapId(393);
const REALM: MapId = MapId(72);
// GWA2_ID_Items.au3: ID_UW_SCROLL. GWA2_ID.au3: ID_KEEPER_OF_SOULS, ID_VENGEFUL_AATXE
const SCROLL: ModelId = ModelId(3746);
const KEEPER: ModelId = ModelId(2373);
const AATXE: ModelId = ModelId(2390);
// GWA2_ID_Quests.au3
const CHAMBER: u32 = 101;
const SERVANTS: u32 = 102;
const GUESTS: u32 = 103;
const ASSASSIN: u32 = 104;
const PRISONERS: u32 = 105;
const HORSEMEN: u32 = 106;
const QUEEN: u32 = 107;
const ESCORT: u32 = 108;
const MONUMENTS: u32 = 109;
const WRATHFUL: u32 = 110;
// Underworld.au3: TeleportBackToArea. The second answer is the one that moves the party
const TO_LABYRINTH: u32 = 0x8D;
const TO_PLANES: u32 = 0x8B;
const TO_VALE: u32 = 0x91;
const TO_SERPENTS: u32 = 0x8E;

// GWA2_ID_Skills.au3: ID_RECALL
const RECALL: u32 = 925;

const VALE_REAPER: Position = Position::new(-13_211., 5_322.);
/// Foes on the way.
const FOES: usize = 9;

/// What a test changes.
#[derive(Clone, Copy)]
struct Underworld {
    /// What the voice of Grenth takes.
    fee: u32,
    has_voice: bool,
    lets_in: bool,
    /// A quest that nobody gives.
    without: Option<u32>,
    /// A quest that never gets done.
    unfinished: Option<u32>,
    has_vale_reaper: bool,
}

const GOOD: Underworld = Underworld {
    fee: 0,
    has_voice: true,
    lets_in: true,
    without: None,
    unfinished: None,
    has_vale_reaper: true,
};

/// The Reapers move the party on the same map.
fn moves(npc: Npc, answer: u32, to: Position) -> Npc {
    npc.answer(DialogId(answer), move |world| world.put_player(to))
}

impl Underworld {
    fn voice(self, place: Position) -> Npc {
        Npc::at(place.x, place.y).answer(DialogId(0x86), move |world| {
            let mut gold = world.gold();
            gold.carried -= self.fee;
            world.set_gold(gold);
            if self.lets_in {
                world.change_map(REALM);
            }
        })
    }

    fn quest(self, npc: Npc, quest: u32, done_after: u64) -> Npc {
        let done_after = (self.unfinished != Some(quest)).then_some(done_after);
        gives(npc, quest, done_after, self.without)
    }

    fn scenario(self) -> Scenario {
        let mut town = Map::outpost(TEMPLE_OF_THE_AGES, at(-4_000., 19_000.));
        if self.has_voice {
            town = town.npc(self.voice(at(-4_100., 19_800.)));
        }
        let other = Map::outpost(CHANTRY_OF_SECRETS, at(-9_500., 3_500.))
            .npc(self.voice(at(-9_000., 3_900.)));

        let home = at(-5_600., 12_900.);
        let reaper = |place: Position, quest: u32, done_after| {
            let npc = self.quest(Npc::at(place.x, place.y), quest, done_after);
            moves(npc, TO_LABYRINTH, home)
        };
        let mut labyrinth = pays(Npc::at(-5_694., 12_772.), CHAMBER);
        labyrinth = pays(gives(labyrinth, MONUMENTS, None, self.without), MONUMENTS);
        labyrinth = pays(self.quest(labyrinth, GUESTS, 60), GUESTS);
        labyrinth = self.quest(labyrinth, ESCORT, 60);
        labyrinth = moves(labyrinth, TO_PLANES, at(11_300., -17_800.));
        labyrinth = moves(labyrinth, TO_VALE, at(-13_300., 5_200.));
        labyrinth = moves(labyrinth, TO_SERPENTS, at(-8_100., -5_300.));
        // Its reward is the last thing before the monuments are done
        let serpents = reaper(at(-8_208., -5_241.), ASSASSIN, 9);
        let serpents = serpents.answer(DialogId(reward(ASSASSIN)), |world| {
            world.end_quest(QuestId(ASSASSIN));
            world.finish_quest(QuestId(MONUMENTS));
        });
        let vale = pays(reaper(VALE_REAPER, WRATHFUL, 60), WRATHFUL);
        let wastes = pays(reaper(at(526., 18_407.), SERVANTS, 30), SERVANTS);
        let pools = pays(reaper(at(-6_962., -19_505.), QUEEN, 9), QUEEN);
        let planes = pays(reaper(at(11_306., -17_893.), HORSEMEN, 60), HORSEMEN);
        let pits = pays(reaper(at(8_759., 6_314.), PRISONERS, 30), PRISONERS);
        let soul = self.quest(Npc::at(246., 7_177.), CHAMBER, 30);
        let mayor = pays(Npc::at(-12_122., 968.), ESCORT);

        let foe = |x, y| Foe::at(x, y).damage(1).health(200);
        let edge = |y| Edge {
            y,
            left: -30_000.,
            right: 30_000.,
        };
        let everywhere = Trapezoid {
            plane: 0,
            top: edge(30_000.),
            bottom: edge(-30_000.),
        };
        let mut map = Map::explorable(REALM, at(0., 6_600.))
            .ground(Ground::drawn(&[""]).trapezoid(everywhere))
            .group(2, foe(-1_669., 10_631.))
            .foe(foe(-13_505., 6_040.))
            .foe(foe(9_142., 16_760.))
            // Between the traps
            .foe(foe(7_710., 1_685.).drops(Stuff::gold(10)))
            .group(2, foe(-7_401., -11_875.))
            .foe(foe(13_305., 5_036.))
            .foe(foe(-8_670., 5_690.).model(KEEPER))
            .end_chest(at(-13_704., 5_050.), [Stuff::gold(100)])
            .end_chest(at(646., 17_950.), [Stuff::gold(200)])
            .end_chest(at(-6_736., -18_950.), [Stuff::gold(300)])
            .end_chest(at(11_306., -18_050.), [Stuff::gold(600)])
            .end_chest(at(8_759., 6_150.), [Stuff::gold(400)])
            .end_chest(at(-8_426., -5_800.), [Stuff::gold(500)]);
        if self.has_vale_reaper {
            map = map.npc(vale);
        }
        for npc in [
            labyrinth, wastes, planes, pools, pits, serpents, soul, mayor,
        ] {
            map = map.npc(npc);
        }
        let hero = Character::new().health(3_000).damage(1);
        let party = (0..3).fold(Scenario::new(town).map(other).map(map), |all, number| {
            all.hero(HeroId([24, 14, 25][number]), hero.clone())
        });
        let fighter = Character::new()
            .professions(Profession::Ranger, None)
            .health(5_000)
            .skill(SimSkill::damage(39, 200).recharge(ms(1_000)));
        party.player(fighter).gold(Gold {
            carried: 5_000,
            stored: 0,
        })
    }
}

fn run(scenario: Scenario) -> (Run, Sim) {
    run_with(scenario, Control::new())
}

fn run_with(scenario: Scenario, control: Control) -> (Run, Sim) {
    let (_folder, bot) = in_week(UNDERWORLD, true);
    let sim = scenario.start();
    (play_with(&bot, &sim, control), sim)
}

/// Presses stop as soon as the player is there.
fn until_at(scenario: Scenario, place: Position) -> (Scenario, Control) {
    let control = Control::new();
    let button = control.clone();
    let scenario = scenario.at(ms(0), move |world| {
        when_at(world, REALM, place, move |_| button.stop());
    });
    (scenario, control)
}

#[test]
fn underworld_does_all_quests_and_opens_the_chests() {
    let (run, sim) = run(GOOD.scenario());
    assert_eq!(run.result, Ok(()), "after {:?}", now(&sim));
    assert_eq!(run.messages(Level::Warning), [""; 0]);
    assert_eq!(
        visits(&sim),
        [TEMPLE_OF_THE_AGES, REALM, TEMPLE_OF_THE_AGES]
    );
    assert_eq!(run.steps().len(), 10);
    assert_eq!(is_dead(&sim), FOES);
    // Underworld.au3: the dialogs of TakeQuest, TakeQuestReward and TeleportBackToArea, in their order
    let expected = [
        0x85, 0x86, 0x806501, 0x806507, 0x806D03, 0x806D01, // Forgotten Vale
        0x806E03, 0x806E01, 0x806E07, 0x86, 0x8D, // Frozen Wastes
        0x806603, 0x806601, 0x806607, 0x86, 0x8D, // Spawning Pools, on foot
        0x806B03, 0x806B01, 0x806B07, 0x86, 0x8D, // Bone Pits
        0x7F, 0x84, 0x8B, 0x806903, 0x806901, 0x806907, 0x86, 0x8D, // Twin Serpent Mountains
        0x806803, 0x806801, 0x806807, 0x86, 0x8D, 0x806D07, // Escort of Souls
        0x806C03, 0x806C01, 0x806C07, 0x86, 0x8D, // Unwanted Guests
        0x806703, 0x806701, 0x7F, 0x8A, 0x91, 0x7F, 0x87, 0x8E, 0x806707,
    ];
    assert_eq!(answers(&sim), expected);
    sim.world(|world| {
        assert_eq!(world.quests(), []);
        assert_eq!(world.gold().carried, 5_000 + 1_500 + 10);
    });
}

#[test]
fn underworld_spends_nothing_when_it_refuses_to_start() {
    // Another week, a voice of Grenth that does not come, no scroll
    let cases = [
        (false, true, None, "no Pantheon bonus week"),
        (true, false, None, "the voice of Grenth did not appear"),
        (
            false,
            true,
            Some(WITH_SCROLL),
            "no Passage Scroll to the Underworld",
        ),
    ];
    for (is_pantheon, has_voice, variant, why) in cases {
        let (_folder, bot) = in_week(UNDERWORLD, is_pantheon);
        let underworld = Underworld {
            has_voice,
            fee: 1_000,
            ..GOOD
        };
        let sim = underworld.scenario().start();
        let run = play_variant(&bot, variant, &sim, Control::new());
        let Err(Error::Refused(text)) = &run.result else {
            panic!("{why}: {:?}", run.result);
        };
        assert!(text.contains(why), "{text}");
        assert_eq!((gold(&sim), answers(&sim)), (5_000, vec![]));
        assert_eq!(map_of(&sim), TEMPLE_OF_THE_AGES);
    }
}

#[test]
fn underworld_says_what_went_wrong_at_the_statue() {
    let costs = Underworld { fee: 1_000, ..GOOD };
    let (paid, sim) = run(costs.scenario());
    let refused = matches!(&paid.result, Err(Error::Refused(text)) if text.contains("1 platinum"));
    assert!(refused, "{:?}", paid.result);
    assert_eq!(gold(&sim), 4_000);

    let shut = Underworld {
        lets_in: false,
        ..GOOD
    };
    let error = run(shut.scenario()).0.error();
    assert!(error.contains("could not enter the Underworld"), "{error}");
}

#[test]
fn underworld_is_entered_from_both_outposts_and_with_one_scroll() {
    fn wait_for_scroll(world: &mut World) {
        if world.carried(SCROLL) < 2 {
            world.change_map(REALM);
        } else {
            world.after(ms(100), wait_for_scroll);
        }
    }
    let both = "With a scroll, from the Chantry of Secrets";
    for (variant, outpost, left, said) in [
        (
            "From the Chantry of Secrets",
            CHANTRY_OF_SECRETS,
            2,
            vec![0x85, 0x86],
        ),
        (WITH_SCROLL, TEMPLE_OF_THE_AGES, 1, vec![]),
        (both, CHANTRY_OF_SECRETS, 1, vec![]),
    ] {
        let scenario = GOOD
            .scenario()
            .carries(Stuff::new(SCROLL).stack(2))
            .at(ms(0), wait_for_scroll);
        let (scenario, control) = until_at(scenario, at(-495., 6_509.));
        let (_folder, bot) = in_week(UNDERWORLD, left == 2);
        let sim = scenario.start();
        let run = play_variant(&bot, Some(variant), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped), "{variant}");
        assert!(visits(&sim).ends_with(&[outpost, REALM]), "{variant}");
        assert_eq!(sim.world(|world| world.carried(SCROLL)), left);
        assert_eq!((gold(&sim), answers(&sim)), (5_000, said));
    }
}

#[test]
fn underworld_is_over_after_a_wipe() {
    // On the way, while the heroes stand at their posts, and next to a Reaper
    let places = [
        at(-1_244., 7_835.),
        at(1_762., 20_090.),
        at(-6_962., -19_505.),
    ];
    for place in places {
        let scenario = GOOD.scenario().at(ms(0), move |world| {
            when_at(world, REALM, place, World::kill_party);
        });
        let (run, sim) = run(scenario);
        let error = run.error();
        assert!(error.contains("the party was wiped"), "{place:?}: {error}");
        assert_eq!(visits(&sim).len(), 3);
        assert_eq!(map_of(&sim), TEMPLE_OF_THE_AGES);
    }
}

#[test]
fn underworld_goes_on_when_a_hero_revives_the_player() {
    // GWA2_ID_Skills.au3: ID_REBIRTH
    let healer = Character::new()
        .health(3_000)
        .damage(1)
        .skill(SimSkill::revive(306).recharge(ms(3_000)));
    let scenario = GOOD.scenario().hero(HeroId(4), healer).at(ms(0), |world| {
        for place in [at(-1_244., 7_835.), at(1_762., 20_090.)] {
            when_at(world, REALM, place, World::kill_player);
        }
    });
    let (run, sim) = run(scenario);
    assert_eq!(run.result, Ok(()), "after {:?}", now(&sim));
    assert_eq!(is_dead(&sim), FOES + 2);
    assert_eq!(sim.world(|world| world.quests()), []);
}

#[test]
fn underworld_ends_without_the_quest_that_opens_the_way() {
    for (quest, name) in [
        (CHAMBER, "Clear The Chamber"),
        (MONUMENTS, "Restoring Grenth S Monuments"),
    ] {
        let underworld = Underworld {
            without: Some(quest),
            ..GOOD
        };
        let error = run(underworld.scenario()).0.error();
        let expected = format!("the quest {name} is not in the log");
        assert!(error.contains(&expected), "{error}");
    }
}

#[test]
fn underworld_goes_on_without_a_quest_of_a_reaper() {
    let underworld = Underworld {
        without: Some(WRATHFUL),
        ..GOOD
    };
    let (run, sim) = run(underworld.scenario());
    assert_eq!(run.result, Ok(()));
    let warnings = run.messages(Level::Warning);
    let expected = "Could not take the quest Wrathful Spirits";
    assert!(warnings[0].contains(expected), "{warnings:?}");
    // All but this chest
    assert_eq!(gold(&sim), 5_000 + 1_400 + 10);
}

#[test]
fn underworld_knows_a_quest_that_is_taken_already() {
    let scenario = GOOD.scenario().at(ms(0), |world| {
        world.take_quest(QuestId(CHAMBER));
        world.finish_quest(QuestId(CHAMBER));
    });
    let (scenario, control) = until_at(scenario, at(-8_641., 5_709.));
    let (run, sim) = run_with(scenario, control);
    assert_eq!(run.result, Err(Error::Stopped));
    let expected = [0x85, 0x86, reward(CHAMBER), 0x806D03, take(MONUMENTS)];
    assert_eq!(answers(&sim), expected);
}

#[test]
fn underworld_ends_when_a_reaper_is_not_there() {
    let underworld = Underworld {
        has_vale_reaper: false,
        ..GOOD
    };
    let (run, sim) = run(underworld.scenario());
    let error = run.error();
    let expected = "the Reaper did not take the party to the Labyrinth. Perhaps it is dead";
    assert!(error.contains(expected), "{error}");
    assert_eq!(map_of(&sim), TEMPLE_OF_THE_AGES);
}

#[test]
fn underworld_does_not_defend_for_ever() {
    let underworld = Underworld {
        unfinished: Some(SERVANTS),
        ..GOOD
    };
    let error = run(underworld.scenario()).0.error();
    let expected = "the quest Servants Of Grenth was not done after 20 minutes";
    assert!(error.contains(expected), "{error}");
}

#[test]
fn underworld_ends_when_a_quest_is_lost() {
    let underworld = Underworld {
        unfinished: Some(SERVANTS),
        ..GOOD
    };
    fn lose_it(world: &mut World) {
        let quest = QuestId(SERVANTS);
        if world.quests().contains(&quest) {
            world.after(ms(60_000), move |world| world.end_quest(quest));
        } else {
            world.after(ms(500), lose_it);
        }
    }
    let scenario = underworld.scenario().at(ms(0), lose_it);
    let error = run(scenario).0.error();
    let expected = "the quest Servants Of Grenth is not in the log";
    assert!(error.contains(expected), "{error}");
}

/// Someone who gets the build with Recall.
fn ritualist(underworld: Underworld) -> Scenario {
    let player = Character::new()
        .professions(Profession::Ritualist, Some(Profession::Assassin))
        .health(5_000)
        .energy(200);
    let recall = at_once(RECALL).maintained().range(range::COMPASS);
    let spirits = SimSkill::damage(1239, 200).recharge(ms(1_000));
    let scenario = underworld.scenario().player(player);
    scenario.knows(recall.recharge(ms(5_000))).knows(spirits)
}

/// Whether the player lets go of an enchantment, for each time that Recall was used.
fn recalls(sim: &Sim) -> (usize, usize) {
    let used = used(sim).into_iter().filter(|skill| *skill == RECALL);
    let dropped = sim.commands().into_iter();
    let dropped = dropped.filter(|(_, sent)| matches!(sent, Command::DropBuff(_)));
    (used.count(), dropped.count())
}

#[test]
fn underworld_does_the_four_horsemen_with_recall() {
    // The fifth hero is the one with whom Recall is used
    let hero = Character::new().health(3_000).damage(1);
    let party = ritualist(GOOD).hero(HeroId(26), hero.clone());
    let (run, sim) = run(party.hero(HeroId(27), hero));
    assert_eq!(run.result, Ok(()), "after {:?}", now(&sim));
    assert_eq!(run.messages(Level::Warning), [""; 0]);
    // Twice for this quest, and once for Imprisoned Spirits
    assert_eq!(recalls(&sim), (3, 3));
    // Underworld.au3: TheFourHorsemen, and the first line of ClearSpawningPools
    let expected = [
        0x806A03, 0x806A01, 0x7F, 0x86, 0x8D, 0x7F, 0x84, 0x8B, // The final stand
        0x806A07, 0x86, 0x8D, 0x7F, 0x84, 0x8B, // Terrorweb Queen
        0x806B03,
    ];
    let answers = answers(&sim);
    let begin = answers.iter().position(|dialog| *dialog == expected[0]);
    let begin = begin.unwrap();
    assert_eq!(answers[begin..][..expected.len()], expected);
    assert_eq!(gold(&sim), 5_000 + 2_100 + 10);
}

#[test]
fn underworld_goes_on_without_the_four_horsemen() {
    // Nobody gives the quest, or it is never done
    let without = Underworld {
        without: Some(HORSEMEN),
        ..GOOD
    };
    let (skipped, sim) = run(ritualist(without));
    assert_eq!(skipped.result, Ok(()));
    let warnings = skipped.messages(Level::Warning);
    assert!(warnings[0].contains("The Four Horsemen"), "{warnings:?}");
    assert_eq!(gold(&sim), 5_000 + 1_500 + 10);

    let unfinished = Underworld {
        unfinished: Some(HORSEMEN),
        ..GOOD
    };
    let error = run(ritualist(unfinished)).0.error();
    let expected = "the quest The Four Horsemen was not done after 20 minutes";
    assert!(error.contains(expected), "{error}");
}

#[test]
fn underworld_ends_recall_wherever_the_game_lists_it() {
    // On the player, and on the hero
    for target in ["None", "gw.party.heroes()[0].agent"] {
        let lines = format!(
            "    gw.skills.use_skill(1, {target})\n    print('first', underworld.end_recall())\n    \
             print('again', underworld.end_recall())\n"
        );
        let player = Character::new().skill(at_once(RECALL).maintained());
        let (run, sim) = play_part_as(player, field(), &lines);
        assert_eq!(run.result, Ok(()));
        let said = run.messages(Level::Info);
        assert!(said.contains(&"first True"), "{target}: {said:?}");
        assert!(said.contains(&"again False"), "{target}: {said:?}");
        assert_eq!(recalls(&sim), (1, 1));
    }
}

#[test]
fn underworld_stops_kiting_with_little_health_or_after_dying() {
    // Not in time for the last points
    let hurt = |world: &mut World| {
        if let Some(player) = world.player() {
            world.set_health(player.id, 0.2);
        }
    };
    let healer = Character::new()
        .health(3_000)
        .damage(1)
        .skill(SimSkill::revive(306).recharge(ms(3_000)));
    let place = at(7_468., -19_050.);
    let kites = |happens: fn(&mut World)| {
        let scenario = ritualist(GOOD).hero(HeroId(4), healer.clone());
        let scenario = scenario.at(ms(0), move |world| {
            wait_for_quest(world, place, happens);
        });
        run(scenario)
    };
    for happens in [hurt, World::kill_player] {
        let (run, sim) = kites(happens);
        assert_eq!(run.result, Ok(()));
        assert_eq!(gold(&sim), 5_000 + 2_100 + 10);
    }
}

/// Once the Horsemen are there and the player leads them away.
fn wait_for_quest(world: &mut World, place: Position, happens: fn(&mut World)) {
    if world.quests().contains(&QuestId(HORSEMEN)) {
        when_at(world, REALM, place, happens);
    } else {
        world.after(ms(500), move |world| wait_for_quest(world, place, happens));
    }
}

/// Plays these lines with the functions of the bot, on the field.
fn play_part(field: Map, lines: &str) -> (Run, Sim) {
    play_part_as(Character::new(), field, lines)
}

fn play_part_as(player: Character, field: Map, lines: &str) -> (Run, Sim) {
    let (folder, _) = in_week(UNDERWORLD, true);
    let script = format!(
        "{}import underworld
import realm

def run(gw):
    {LEAVE}
    realm.inside = realm.Realm('MOUNT_QINKAI', 'the field', '', '', '', {{}})
{lines}",
        forget("underworld")
    );
    let bot = folder.bot_with("", &script);
    let text = fs::read_to_string(&bot).unwrap();
    let bot = folder.write(
        "test.json",
        &text.replace(r#""max_duration": 1"#, r#""max_duration": 30"#),
    );
    let hero = Character::new().health(3_000).damage(1);
    let sim = scenario(field)
        .player(player)
        .hero(HeroId(24), hero)
        .start();
    (play_on(&bot, &sim), sim)
}

#[test]
fn underworld_parks_the_heroes_while_it_loots_between_traps() {
    let foe = Foe::at(2_000., 0.).health(1).damage(0);
    let field = field().foe(foe.drops(Stuff::gold(10)));
    let (run, sim) = play_part(field, "    underworld.fight_through_traps([(3000, 0)])\n");
    assert_eq!(run.result, Ok(()));
    let commands = sim.commands().into_iter();
    let wanted = commands.filter_map(|(time, command)| match command {
        Command::FlagParty(at) => Some((time, at.is_some())),
        Command::PickUp(_) => Some((time, true)),
        _ => None,
    });
    let wanted: Vec<_> = wanted.collect();
    let order: Vec<_> = wanted.iter().map(|(_, is_on)| *is_on).collect();
    // Parked, picked up, and called back at least 4 seconds later
    assert_eq!(order.get(..3), Some(&[true, true, false][..]), "{wanted:?}");
    assert!(wanted[2].0 - wanted[1].0 > ms(4_000), "{wanted:?}");
    assert_eq!(gold(&sim), 10);
}

#[test]
fn underworld_waits_for_a_vengeful_aatxe_but_not_for_ever() {
    // It stands still, 4,000 away
    let field = || {
        let aatxe = Foe::at(4_000., 0.).model(AATXE).damage(0).notices(0.);
        field().foe(aatxe)
    };
    let (there, sim) = play_part(field(), "    underworld.wait_for_aatxe((4000, 100))\n");
    assert_eq!(there.result, Ok(()));
    assert_eq!(there.messages(Level::Warning), [""; 0]);
    assert!(now(&sim) < ms(60_000), "{:?}", now(&sim));

    let (never, sim) = play_part(field(), "    underworld.wait_for_aatxe((-4000, 0))\n");
    assert_eq!(never.result, Ok(()));
    let warnings = never.messages(Level::Warning);
    assert!(
        warnings[0].contains("No Vengeful Aatxe came"),
        "{warnings:?}"
    );
    assert!(now(&sim) > ms(300_000), "{:?}", now(&sim));
}

#[test]
fn underworld_stops_at_once() {
    let (whole, sim) = run(GOOD.scenario());
    assert_eq!(whole.result, Ok(()));
    let length = now(&sim);
    for part in 1..6 {
        let moment = length * part / 6;
        let control = Control::new();
        let button = control.clone();
        let scenario = GOOD.scenario().at(moment, move |_| button.stop());
        let (run, sim) = run_with(scenario, control);
        assert_eq!(run.result, Err(Error::Stopped), "stop at {moment:?}");
        let late = now(&sim) - moment;
        assert!(late < ms(1_000), "went on for {late:?} after {moment:?}");
    }
}
