//! The farms of bots/farms, each on a made-up piece of its area. They show that the script does its steps in order and ends
//! well. They cannot show that the build survives, or that real foes come together as they should.

use std::time::Duration;

use super::*;

/// The outpost and the area of a farm, with the way there and back. Both exits are close to where the player arrives.
struct Area {
    outpost: (MapId, Position),
    /// Exit of the outpost.
    out: Position,
    area: (MapId, Position),
    /// Exit of the area.
    back: Position,
}

impl Area {
    fn scenario(&self, fill: impl FnOnce(Map) -> Map) -> Scenario {
        let (outpost, area) = (self.outpost.0, self.area.0);
        let arrive = at(self.out.x, self.out.y - 1_000.);
        let field = Map::explorable(area, self.area.1).exit(self.back, outpost, arrive);
        let town = Map::outpost(outpost, self.outpost.1).exit(self.out, area, self.area.1);
        Scenario::new(town).map(fill(field))
    }
}

fn bot(name: &str) -> PathBuf {
    let bots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bots/farms");
    bots.join(name).with_extension("json")
}

fn is_dead(sim: &Sim) -> usize {
    let died = |entry: &Entry| matches!(entry.what, Happened::Died(_));
    sim.log().iter().filter(|entry| died(entry)).count()
}

/// The skills that the player and the heroes used, in order. Foes have none.
fn used(sim: &Sim) -> Vec<u32> {
    let used = sim.log().into_iter().filter_map(|entry| match entry.what {
        Happened::SkillUsed { skill, .. } => Some(skill.0),
        _ => None,
    });
    used.collect()
}

fn play_farm(name: &str, scenario: Scenario) -> Sim {
    let sim = scenario.start();
    let run = play_on(&bot(name), &sim);
    assert_eq!(run.result, Ok(()), "after {:?}", now(&sim));
    assert_eq!(run.messages(Level::Error), [""; 0]);
    sim
}

/// Dies and presses stop at many moments of the run, once each.
fn ends_well_whenever(name: &str, start: MapId, scenario: impl Fn() -> Scenario) {
    let sim = play_farm(name, scenario());
    let length = now(&sim);
    let mut deaths = 0;
    for part in 1..12 {
        let moment = length * part / 12;

        let control = Control::new();
        let button = control.clone();
        let sim = scenario().at(moment, move |_| button.stop()).start();
        let run = play_with(&bot(name), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped), "stop at {moment:?}");
        let late = now(&sim) - moment;
        assert!(late < ms(1_000), "went on for {late:?} after {moment:?}");

        let sim = scenario().at(moment, |world| world.kill_player()).start();
        let run = play_on(&bot(name), &sim);
        if let Err(error) = &run.result {
            deaths += 1;
            // On the way out it only does not arrive
            let text = error.to_string();
            let expected = text.contains("the player died") || text.contains("did not get");
            assert!(expected, "{moment:?}: {text}");
            let late = now(&sim) - moment;
            assert!(late < ms(60_000), "{late:?} after dying at {moment:?}");
        }
        assert_eq!(map_of(&sim), start);
    }
    // At some moments it is in the outpost, or the farm is already done
    assert!(deaths >= 5, "{deaths} deaths ended a run");
}

/// A skill without casting time.
fn at_once(id: u32) -> SimSkill {
    SimSkill::new(id, Effect::Nothing)
        .activation(ms(0))
        .aftercast(ms(0))
}

fn hero_like(primary: Profession) -> Character {
    Character::new().professions(primary, None)
}

// Drake Flesh. The maps, skills and heroes are from GWA2_ID_Maps.au3, GWA2_ID_Skills.au3 and GWA2_ID_Heroes.au3

const RILOHN_REFUGE: MapId = MapId(425);
const WHIRLWIND_ATTACK: u32 = 2107;
const MARK_OF_PAIN: u32 = 150;

fn drakes() -> Scenario {
    let area = Area {
        outpost: (RILOHN_REFUGE, at(-15_400., 12_000.)),
        out: at(-15_390., 8_000.),
        area: (MapId(384), at(-15_000., 8_800.)),
        back: at(-15_600., 9_750.),
    };
    let drake = |x, y| Foe::at(x, y).health(400).damage(2).drops(Stuff::gold(10));
    let player = Character::new()
        .professions(Profession::Warrior, Some(Profession::Necromancer))
        .health(3_000);
    let whirlwind = SimSkill::damage(WHIRLWIND_ATTACK, 1_000)
        .adrenaline(130)
        .around(range::NEARBY)
        .range(range::ADJACENT);
    area.scenario(|map| {
        map.group(5, drake(-11_900., 9_000.))
            .group(5, drake(-7_950., 11_500.))
    })
    .player(player)
    .available(HeroId(6), hero_like(Profession::Warrior))
    .available(
        HeroId(3),
        hero_like(Profession::Monk).skill(SimSkill::heal(1, 10)),
    )
    .knows(whirlwind)
    .knows(
        SimSkill::damage(MARK_OF_PAIN, 1)
            .hexes()
            .recharge(ms(20_000)),
    )
}

#[test]
fn drake_flesh_pulls_two_groups_and_kills_them_at_once() {
    let sim = play_farm("drake_flesh", drakes());
    assert_eq!(map_of(&sim), RILOHN_REFUGE);
    let expected = [
        // Koss: Enduring Harmony, "Make Haste!", "Help Me!", Bladeturn Refrain. The first skill of Tahlkora takes longer
        1574,
        1591,
        1594,
        1580,
        1,
        // "I Am Unstoppable!", Protector's Defense, Hundred Blades, Wary Stance
        MARK_OF_PAIN,
        2356,
        810,
        381,
        377,
        // Ebon Battle Standard of Honor, Soldier's Defense
        2233,
        1699,
        MARK_OF_PAIN,
        WHIRLWIND_ATTACK,
    ];
    assert_eq!(used(&sim), expected);
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!((is_dead(&sim), gold), (10, 100));
}

#[test]
fn drake_flesh_ends_well_when_it_is_interrupted() {
    ends_well_whenever("drake_flesh", RILOHN_REFUGE, drakes);
}

// Skale Fins

const JOKANUR_DIGGINGS: MapId = MapId(491);
const FRIGID_SKALE: ModelId = ModelId(4422);
const DEATHS_CHARGE: u32 = 952;
// GWA2_ID.au3: GADGETID_NM_CHEST
const CHEST: u32 = 4582;

/// Four groups and the boss, and a chest.
fn skales() -> Scenario {
    let area = Area {
        outpost: (JOKANUR_DIGGINGS, at(2_000., 4_500.)),
        out: at(4_700., 4_500.),
        area: (MapId(483), at(-19_300., -20_150.)),
        back: at(-20_000., -20_150.),
    };
    let skale = |x, y| Foe::at(x, y).damage(2).drops(Stuff::gold(10));
    let player = Character::new()
        .professions(Profession::Dervish, Some(Profession::Assassin))
        .health(3_000)
        // Here no skill gives energy back
        .energy(500);
    area.scenario(|map| {
        map.group(3, skale(-18_500., -13_000.))
            .foe(
                skale(-18_000., -11_500.)
                    .model(FRIGID_SKALE)
                    .reach(range::SPELLCAST),
            )
            .group(3, skale(-18_000., -9_500.))
            .group(3, skale(-13_500., -9_000.))
            .group(3, skale(-9_800., -12_000.))
            .group(2, skale(-6_000., -8_000.).boss())
            .chest(at(-17_000., -15_500.), CHEST, [Stuff::gold(500)])
    })
    .player(player)
    .carries(Stuff::lockpicks(2))
    // Dwarven Stability, Pious Renewal, Pious Haste, Pious Fury
    .knows(at_once(2423))
    .knows(at_once(1499))
    .knows(at_once(1543))
    .knows(at_once(2146))
    // Eremite's Attack and Pious Assault
    .knows(
        SimSkill::damage(1485, 120)
            .around(range::ADJACENT)
            .range(range::ADJACENT),
    )
    .knows(SimSkill::damage(1490, 120).range(range::ADJACENT))
    .knows(
        SimSkill::damage(DEATHS_CHARGE, 1)
            .jumps()
            .recharge(ms(30_000)),
    )
}

#[test]
fn skale_fins_kills_all_groups_and_opens_the_chest() {
    let sim = play_farm("skale_fins", skales());
    assert_eq!(map_of(&sim), JOKANUR_DIGGINGS);
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!((is_dead(&sim), gold), (15, 650));
    let used = used(&sim);
    // Faster at first, and later to the skale that stays away
    assert_eq!(used[..3], [2423, 1499, 1543]);
    assert!(used.contains(&DEATHS_CHARGE), "{used:?}");
}

#[test]
fn skale_fins_ends_well_when_it_is_interrupted() {
    ends_well_whenever("skale_fins", JOKANUR_DIGGINGS, skales);
}

// Dragon Moss

const SAINT_ANJEKAS_SHRINE: MapId = MapId(349);
const WHIRLING_DEFENSE: u32 = 450;
const PYRE_FIERCESHOT: HeroId = HeroId(19);

fn dragon_moss_without_hero() -> Scenario {
    let area = Area {
        outpost: (SAINT_ANJEKAS_SHRINE, at(-11_400., -21_000.)),
        out: at(-11_000., -24_000.),
        area: (MapId(195), at(-11_000., 19_000.)),
        back: at(-11_300., 19_900.),
    };
    let moss = |x, y| Foe::at(x, y).damage(2).drops(Stuff::gold(10));
    let player = Character::new()
        .professions(Profession::Ranger, Some(Profession::Assassin))
        .health(3_000)
        .energy(200);
    area.scenario(|map| {
        map.group(3, moss(-5_200., 14_900.))
            .group(3, moss(-5_500., 17_600.))
    })
    .player(player)
    .knows(
        SimSkill::damage(DEATHS_CHARGE, 1)
            .jumps()
            .recharge(ms(30_000)),
    )
    // Only for a moment here
    .knows(SimSkill::damage(WHIRLING_DEFENSE, 1_000).around(range::NEARBY))
}

fn dragon_moss() -> Scenario {
    dragon_moss_without_hero().available(PYRE_FIERCESHOT, hero_like(Profession::Ranger))
}

#[test]
fn dragon_moss_is_gathered_and_killed() {
    let sim = play_farm("dragon_moss", dragon_moss());
    assert_eq!(map_of(&sim), SAINT_ANJEKAS_SHRINE);
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!((is_dead(&sim), gold), (6, 60));
    let used = used(&sim);
    let count = |id| used.iter().filter(|used| **used == id).count();
    // Shadow Form at the beginning and before the strike
    assert_eq!((count(826), count(WHIRLING_DEFENSE)), (2, 1), "{used:?}");
    // Winnowing and Edge of Extinction of the hero
    assert_eq!((count(463), count(464)), (1, 1), "{used:?}");
}

#[test]
fn dragon_moss_is_farmed_without_the_hero_too() {
    let sim = play_farm("dragon_moss", dragon_moss_without_hero());
    assert_eq!(is_dead(&sim), 6);
    let for_hero = |command: &Command| {
        matches!(
            command,
            Command::UseHeroSkill { .. } | Command::FlagHero { .. }
        )
    };
    let commands = sim.commands();
    assert!(!commands.iter().any(|(_, command)| for_hero(command)));
}

#[test]
fn dragon_moss_ends_well_when_it_is_interrupted() {
    ends_well_whenever("dragon_moss", SAINT_ANJEKAS_SHRINE, dragon_moss);
}

// Mantids

const NAHPUI_QUARTER: MapId = MapId(216);
const FALL_BACK: u32 = 1595;

fn mantids() -> Scenario {
    let area = Area {
        outpost: (NAHPUI_QUARTER, at(-22_000., 10_000.)),
        out: at(-21_750., 14_500.),
        area: (MapId(239), at(9_100., -19_400.)),
        back: at(9_100., -20_500.),
    };
    let mantid = |x, y| Foe::at(x, y).damage(2).drops(Stuff::gold(10));
    let player = Character::new()
        .professions(Profession::Ranger, Some(Profession::Assassin))
        .health(3_000)
        .energy(200);
    area.scenario(|map| {
        map.group(3, mantid(700., -16_700.))
            .group(3, mantid(-1_350., -16_250.))
            .group(3, mantid(-1_600., -14_500.))
    })
    .player(player)
    .available(HeroId(11), hero_like(Profession::Paragon))
    .knows(
        SimSkill::damage(DEATHS_CHARGE, 1)
            .jumps()
            .recharge(ms(30_000)),
    )
    .knows(SimSkill::damage(WHIRLING_DEFENSE, 1_000).around(range::EARSHOT))
}

#[test]
fn mantids_are_pulled_together_and_killed() {
    let sim = play_farm("mantids", mantids());
    assert_eq!(map_of(&sim), NAHPUI_QUARTER);
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!((is_dead(&sim), gold), (9, 90));

    // The hero uses "Incoming!", and "Fall Back!" 8 s later
    let log = sim.log();
    let when = |id| {
        let is_it = |entry: &&Entry| matches!(entry.what, Happened::SkillUsed { skill, .. } if skill.0 == id);
        let times: Vec<_> = log.iter().filter(is_it).map(|entry| entry.at).collect();
        assert_eq!(times.len(), 1, "skill {id}");
        times[0]
    };
    let later = when(FALL_BACK) - when(1596);
    assert!(later > ms(7_900) && later < ms(8_500), "{later:?}");
}

#[test]
fn mantids_ends_well_when_it_is_interrupted() {
    ends_well_whenever("mantids", NAHPUI_QUARTER, mantids);
}

// Eden Iris

const ASHFORD_ABBEY: MapId = MapId(164);
// GWA2_ID_Items.au3: ID_RED_IRIS_FLOWER
const IRIS: ModelId = ModelId(2994);

fn lakeside(fill: impl FnOnce(Map) -> Map) -> Scenario {
    let area = Area {
        outpost: (ASHFORD_ABBEY, at(-14_000., -6_250.)),
        out: at(-11_000., -6_250.),
        area: (MapId(146), at(-10_500., -6_250.)),
        back: at(-11_600., -6_250.),
    };
    area.scenario(fill)
}

/// Only to be seen from the last place.
fn iris_far_away() -> Scenario {
    lakeside(|map| map.item(at(-10_500., -17_000.), Stuff::new(IRIS)))
}

#[test]
fn eden_iris_picks_up_one_flower_and_nothing_else() {
    let near = lakeside(|map| {
        map.item(at(-10_500., -6_500.), Stuff::gold(20))
            .item(at(-10_500., -7_500.), Stuff::new(IRIS))
            .item(at(-10_500., -9_500.), Stuff::new(IRIS))
    });
    for scenario in [near, iris_far_away()] {
        let sim = play_farm("eden_iris", scenario);
        assert_eq!(map_of(&sim), ASHFORD_ABBEY);
        let carried = sim.world(|world| (world.carried(IRIS), world.gold().carried));
        assert_eq!(carried, (1, 0));
    }
}

#[test]
fn eden_iris_fails_without_a_flower() {
    let sim = lakeside(|map| map).start();
    let run = play_on(&bot("eden_iris"), &sim);
    assert!(run.error().starts_with("there was no iris this time"));
    assert_eq!(map_of(&sim), ASHFORD_ABBEY);
}

#[test]
fn eden_iris_ends_well_when_it_is_interrupted() {
    ends_well_whenever("eden_iris", ASHFORD_ABBEY, iris_far_away);
}

// Jade Brotherhood

const THE_MARKETPLACE: MapId = MapId(303);
// GWA2_ID_Quests.au3: ID_QUEST_MISSING_DAUGHTER
const MISSING_DAUGHTER: QuestId = QuestId(457);
const EREMITES_ATTACK: u32 = 1485;

fn dervish(damage: u32) -> Character {
    Character::new()
        .professions(Profession::Dervish, Some(Profession::Assassin))
        .health(3_000)
        .energy(200)
        .damage(damage)
}

/// Taking the quest of Aiko brings these foes to the meeting place. She is the last who lives there.
fn brotherhood(count: u32) -> Scenario {
    let area = Area {
        outpost: (THE_MARKETPLACE, at(16_000., 16_000.)),
        out: at(16_551., 19_860.),
        area: (MapId(240), at(-14_000., -10_500.)),
        back: at(-14_000., -11_700.),
    };
    // GWA2.au3: AcceptQuest, for 457
    let take = DialogId(0x81_C901);
    let aiko = Npc::at(-13_923., -5_098.).answer(take, move |world| {
        world.take_quest(MISSING_DAUGHTER);
        for number in 0..count {
            let foe = Foe::at(-13_262. + 10. * number as f32, -5_486.);
            // They fight the peasants, not the player who runs past
            world.add_foe(foe.damage(2).notices(-1.).drops(Stuff::gold(10)));
        }
    });
    area.scenario(|map| map.npc(aiko))
        .player(dervish(100))
        .available(HeroId(11), hero_like(Profession::Paragon))
        .knows(
            SimSkill::damage(DEATHS_CHARGE, 1)
                .jumps()
                .recharge(ms(30_000)),
        )
        .knows(SimSkill::damage(EREMITES_ATTACK, 200).around(range::AREA))
}

fn when_used(sim: &Sim, id: u32) -> Vec<Duration> {
    let is_it =
        |entry: &Entry| matches!(entry.what, Happened::SkillUsed { skill, .. } if skill.0 == id);
    let log = sim.log().into_iter();
    log.filter(is_it).map(|entry| entry.at).collect()
}

fn abandoned(sim: &Sim, quest: QuestId) -> usize {
    let is_it = |(_, command): &&(Duration, Command)| *command == Command::AbandonQuest(quest);
    sim.commands().iter().filter(is_it).count()
}

#[test]
fn jade_brotherhood_comes_for_the_quest_and_is_killed() {
    let sim = play_farm("jade_brotherhood", brotherhood(8));
    assert_eq!(map_of(&sim), THE_MARKETPLACE);
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!((is_dead(&sim), gold), (8, 80));
    // Nothing to abandon the first time
    assert_eq!(abandoned(&sim, MISSING_DAUGHTER), 0);

    // With seven it waits for the eighth, until the number was the same three times: 4.5 s each, and up to 20 % less
    let fewer = play_farm("jade_brotherhood", brotherhood(7));
    assert_eq!(is_dead(&fewer), 7);
    let strike = |sim: &Sim| when_used(sim, DEATHS_CHARGE)[0];
    let longer = strike(&fewer) - strike(&sim);
    assert!(longer > ms(9_000) && longer < ms(18_000), "{longer:?}");
}

#[test]
fn jade_brotherhood_abandons_the_quest_of_the_last_run() {
    let scenario = brotherhood(8).at(ms(0), |world| world.take_quest(MISSING_DAUGHTER));
    let sim = play_farm("jade_brotherhood", scenario);
    assert_eq!((abandoned(&sim, MISSING_DAUGHTER), is_dead(&sim)), (1, 8));
}

#[test]
fn jade_brotherhood_gives_up_the_rest_after_two_minutes() {
    let sim = brotherhood(8).player(dervish(1)).start();
    let run = play_on(&bot("jade_brotherhood"), &sim);
    assert_eq!(run.result, Ok(()));
    let warnings = run.messages(Level::Warning);
    assert_eq!(warnings, ["Some of them still live, but the time is over"]);
    assert!(is_dead(&sim) < 8);
    assert_eq!(map_of(&sim), THE_MARKETPLACE);
}

#[test]
fn jade_brotherhood_fails_when_nobody_comes() {
    let sim = brotherhood(0).start();
    let run = play_on(&bot("jade_brotherhood"), &sim);
    let error = run.error();
    assert!(
        error.contains("the Jade Brotherhood did not come"),
        "{error}"
    );
    assert_eq!(map_of(&sim), THE_MARKETPLACE);
}

#[test]
fn jade_brotherhood_ends_well_when_it_is_interrupted() {
    ends_well_whenever("jade_brotherhood", THE_MARKETPLACE, || brotherhood(8));
}

// Kournans

const SUNSPEAR_SANCTUARY: MapId = MapId(387);
const COMMAND_POST: MapId = MapId(436);
const SUNWARD_MARCHES: MapId = MapId(373);
// GWA2_ID_Quests.au3: ID_QUEST_FISH_IN_A_BARREL
const FISH_IN_A_BARREL: QuestId = QuestId(574);
const SHOCKWAVE: u32 = 937;

fn kournans(count: u32) -> Scenario {
    let area = Area {
        outpost: (SUNSPEAR_SANCTUARY, at(-1_500., 1_500.)),
        out: at(0., 5_000.),
        area: (COMMAND_POST, at(0., 5_000.)),
        back: at(-500., 3_500.),
    };
    // GWA2.au3: AcceptQuest, for 574
    let take = DialogId(0x82_3E01);
    let margrid = Npc::at(1_250., 7_400.).answer(take, |world| world.take_quest(FISH_IN_A_BARREL));
    let player = Character::new()
        .professions(Profession::Elementalist, Some(Profession::Assassin))
        .health(3_000)
        .energy(200);
    let kournan = Foe::at(9_600., -650.)
        .damage(2)
        .notices(900.)
        .drops(Stuff::gold(10));
    let begin = at(14_000., -4_500.);
    let marches = Map::explorable(SUNWARD_MARCHES, begin).group(count, kournan);
    area.scenario(|map| {
        map.npc(margrid)
            .exit(at(-4_000., 10_000.), SUNWARD_MARCHES, begin)
    })
    .map(marches)
    .player(player)
    .available(HeroId(12), hero_like(Profession::Ranger))
    .available(HeroId(25), hero_like(Profession::Ritualist))
    .available(HeroId(11), hero_like(Profession::Paragon))
    .knows(
        SimSkill::damage(DEATHS_CHARGE, 1)
            .jumps()
            .recharge(ms(30_000)),
    )
    .knows(SimSkill::damage(SHOCKWAVE, 1_000).around(range::EARSHOT))
}

#[test]
fn kournans_are_killed_between_the_spirits() {
    let sim = play_farm("kournans", kournans(8));
    assert_eq!(map_of(&sim), SUNSPEAR_SANCTUARY);
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!((is_dead(&sim), gold), (8, 80));

    // Edge of Extinction, Brambles, Lacerate, Nature's Renewal, Pestilence: about 4 s after each other
    let spirits = [464, 947, 961, 476, 870].map(|id| when_used(&sim, id));
    for pair in spirits.windows(2) {
        assert_eq!((pair[0].len(), pair[1].len()), (1, 1), "{spirits:?}");
        let later = pair[1][0] - pair[0][0];
        assert!(later > ms(3_000) && later < ms(5_000), "{spirits:?}");
    }
    // Intensity again while Dragon's Stomp is being cast, and Shockwave as the last
    assert_eq!(when_used(&sim, 2104).len(), 2);
    assert_eq!(used(&sim).last(), Some(&SHOCKWAVE));
}

#[test]
fn kournans_fails_when_they_are_not_there() {
    let sim = kournans(0).start();
    let run = play_on(&bot("kournans"), &sim);
    let error = run.error();
    assert!(error.contains("there are no Kournans"), "{error}");
    assert_eq!(map_of(&sim), SUNSPEAR_SANCTUARY);
}

#[test]
fn kournans_ends_well_when_it_is_interrupted() {
    ends_well_whenever("kournans", SUNSPEAR_SANCTUARY, || kournans(8));
}
