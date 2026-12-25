//! The farms of bots/farms, each on a made-up piece of its area. They show that the script does its steps in order and ends
//! well. They cannot show that the build survives, or that real foes come together as they should.

use std::time::Duration;

use super::*;

/// The outpost and the area of a farm, with the way there and back. Both exits are close to where the player arrives.
pub struct Area {
    pub outpost: (MapId, Position),
    /// Exit of the outpost.
    pub out: Position,
    pub area: (MapId, Position),
    /// Exit of the area.
    pub back: Position,
}

impl Area {
    pub fn scenario(&self, fill: impl FnOnce(Map) -> Map) -> Scenario {
        let (outpost, area) = (self.outpost.0, self.area.0);
        let arrive = at(self.out.x, self.out.y - 1_000.);
        let field = Map::explorable(area, self.area.1).exit(self.back, outpost, arrive);
        let town = Map::outpost(outpost, self.outpost.1).exit(self.out, area, self.area.1);
        Scenario::new(town).map(fill(field))
    }
}

/// A farm, or a bot of another folder such as `runs/pongmei`.
pub fn bot(name: &str) -> PathBuf {
    let bots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bots");
    let folder = if name.contains('/') { "" } else { "farms" };
    bots.join(folder).join(name).with_extension("json")
}

pub fn is_dead(sim: &Sim) -> usize {
    let died = |entry: &Entry| matches!(entry.what, Happened::Died(_));
    sim.log().iter().filter(|entry| died(entry)).count()
}

/// The skills that the player and the heroes used, in order. Foes have none.
pub fn used(sim: &Sim) -> Vec<u32> {
    let used = sim.log().into_iter().filter_map(|entry| match entry.what {
        Happened::SkillUsed { skill, .. } => Some(skill.0),
        _ => None,
    });
    used.collect()
}

pub fn play_farm(name: &str, scenario: Scenario) -> Sim {
    let sim = scenario.start();
    let run = play_on(&bot(name), &sim);
    assert_eq!(run.result, Ok(()), "after {:?}", now(&sim));
    assert_eq!(run.messages(Level::Error), [""; 0]);
    sim
}

/// Dies and presses stop at many moments of the run, once each.
pub fn ends_well_whenever(name: &str, start: MapId, scenario: impl Fn() -> Scenario) {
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
pub fn at_once(id: u32) -> SimSkill {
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
pub const CHEST: u32 = 4582;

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

pub const THE_MARKETPLACE: MapId = MapId(303);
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
pub fn brotherhood(count: u32) -> Scenario {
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

pub fn when_used(sim: &Sim, id: u32) -> Vec<Duration> {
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

// Corsairs

const MODDOK_CREVICE: MapId = MapId(427);

/// Three corsairs on the way, and three more that come once Captain Bohseda was asked.
fn corsairs() -> Scenario {
    let corsair = |x, y| Foe::at(x, y).damage(2).drops(Stuff::gold(10));
    let guard = Npc::at(-13_900., -12_800.).answer(DialogId(0x84), World::begin_mission);
    let bohseda = Npc::at(-9_850., -7_250.).answer(DialogId(0x85), move |world| {
        for x in [-9_000., -8_900., -8_800.] {
            world.add_foe(corsair(x, -6_950.));
        }
    });
    let mission = Map::explorable(MODDOK_CREVICE, at(-11_468., -7_267.))
        .npc(bohseda)
        .group(3, corsair(-7_300., -3_600.));
    let player = Character::new()
        .professions(Profession::Ranger, Some(Profession::Assassin))
        .health(3_000)
        .energy(200);
    Scenario::new(Map::outpost(MODDOK_CREVICE, at(-13_000., -12_000.)).npc(guard))
        .map(mission)
        .player(player)
        .available(HeroId(7), hero_like(Profession::Monk))
        .available(HeroId(9), hero_like(Profession::Dervish))
        .knows(
            SimSkill::damage(DEATHS_CHARGE, 1)
                .jumps()
                .recharge(ms(30_000)),
        )
        .knows(
            SimSkill::damage(WHIRLING_DEFENSE, 200)
                .around(range::EARSHOT)
                .recharge(ms(40_000)),
        )
}

#[test]
fn corsairs_are_fought_before_and_after_talking_to_their_captain() {
    let sim = play_farm("corsairs", corsairs());
    assert_eq!(
        sim.map().map(|map| (map.id, map.instance)),
        Ok((MODDOK_CREVICE, Instance::Outpost))
    );
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!((is_dead(&sim), gold), (6, 60));

    let log = sim.log();
    let when = |what: &dyn Fn(&Happened) -> bool| {
        let is_it = |entry: &&Entry| what(&entry.what);
        log.iter()
            .filter(is_it)
            .map(|entry| entry.at)
            .collect::<Vec<_>>()
    };
    let answered =
        |id| when(&|what| matches!(what, Happened::Answered { dialog, .. } if dialog.0 == id));
    let whirling = when(
        &|what| matches!(what, Happened::SkillUsed { skill, .. } if skill.0 == WHIRLING_DEFENSE),
    );
    // He talks for 53 s first. The strike comes right after the answer
    let (begin, asked) = (answered(0x84), answered(0x85));
    assert_eq!((begin.len(), asked.len(), whirling.len()), (1, 1, 2));
    assert!(asked[0] - whirling[0] > ms(53_000));
    assert!(whirling[1] - asked[0] < ms(4_000));
    // "Together as One!" goes on all the time
    assert!(used(&sim).iter().filter(|id| **id == 3427).count() > 5);
}

#[test]
fn corsairs_ends_well_when_it_is_interrupted() {
    ends_well_whenever("corsairs", MODDOK_CREVICE, corsairs);
}

// Skrees

const TIHARK_ORCHARD: MapId = MapId(428);

/// An effect that has to be renewed: skill, duration and recharge in seconds.
pub fn upkept(id: u32, lasts: u32, recharge: u32) -> SimSkill {
    at_once(id)
        .lasts(ms(1_000 * u64::from(lasts)))
        .recharge(ms(1_000 * u64::from(recharge)))
}

const SHROUD_OF_DISTRESS: u32 = 1031;
const DWARVEN_STABILITY: u32 = 2423;
const MENTAL_BLOCK: u32 = 2417;
const ESCAPE: u32 = 448;

/// Skrees along the way of the bot, and one that is a boss, or none. How long the skills last is made up.
fn skrees_with(is_empty: bool) -> Scenario {
    let area = Area {
        outpost: (TIHARK_ORCHARD, at(-1_000., 13_000.)),
        out: at(-2_200., 14_550.),
        area: (MapId(399), at(-2_400., 14_000.)),
        back: at(-2_000., 14_500.),
    };
    let skree = |x, y| {
        let skree = Foe::at(x, y).damage(2).speed(320.);
        skree.drops(Stuff::gold(10))
    };
    let player = Character::new()
        .professions(Profession::Ranger, Some(Profession::Assassin))
        .health(3_000)
        .damage(100)
        .energy(500);
    area.scenario(|map| {
        if is_empty {
            return map;
        }
        map.group(4, skree(-10_050., 6_600.))
            .group(4, skree(-12_300., 5_250.))
            .foe(skree(-10_300., 4_800.).boss())
    })
    .player(player)
    .available(PYRE_FIERCESHOT, hero_like(Profession::Ranger))
    .available(HeroId(11), hero_like(Profession::Paragon))
    .knows(upkept(SHROUD_OF_DISTRESS, 30, 45))
    .knows(upkept(2220, 20, 25))
    .knows(upkept(DWARVEN_STABILITY, 25, 30))
    .knows(upkept(MENTAL_BLOCK, 15, 10))
    .knows(upkept(ESCAPE, 8, 12))
    .knows(
        SimSkill::damage(DEATHS_CHARGE, 1)
            .jumps()
            .recharge(ms(30_000)),
    )
    .knows(
        SimSkill::damage(WHIRLING_DEFENSE, 250)
            .around(range::SPELLCAST)
            .lasts(ms(20_000))
            .recharge(ms(40_000)),
    )
}

fn skrees() -> Scenario {
    skrees_with(false)
}

#[test]
fn skrees_are_gathered_and_killed() {
    let sim = play_farm("skrees", skrees());
    assert_eq!(map_of(&sim), TIHARK_ORCHARD);
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!((is_dead(&sim), gold), (9, 90));
    let used = used(&sim);
    let count = |id| used.iter().filter(|used| **used == id).count();
    // Frozen Soil, Edge of Extinction and Winnowing are in places 3, 1 and 2 of the build, which the original uses in this order
    let spirits: Vec<_> = used
        .iter()
        .filter(|id| [464, 463, 471].contains(id))
        .collect();
    assert_eq!(spirits, [&471, &464, &463]);
    // What ends is renewed on the way
    assert!(count(ESCAPE) >= 3 && count(MENTAL_BLOCK) >= 2, "{used:?}");
    assert_eq!(count(DEATHS_CHARGE), 1);
}

#[test]
fn skrees_fails_without_the_quest() {
    let sim = skrees_with(true).start();
    let run = play_on(&bot("skrees"), &sim);
    let error = run.error();
    assert!(
        error.contains("the quest Desperate Measures is needed"),
        "{error}"
    );
    assert_eq!(map_of(&sim), TIHARK_ORCHARD);
}

#[test]
fn skrees_ends_well_when_it_is_interrupted() {
    ends_well_whenever("skrees", TIHARK_ORCHARD, skrees);
}

// Kappa

const VIZUNAH_SQUARE: MapId = MapId(291);
const SHADOW_FORM: u32 = 826;
const DEADLY_PARADOX: u32 = 572;

/// Two groups of kappas near the points where the bot pulls them. How long the skills last is made up.
fn kappas() -> Scenario {
    let area = Area {
        outpost: (VIZUNAH_SQUARE, at(-4_700., -18_000.)),
        out: at(-4_800., -19_900.),
        area: (MapId(241), at(19_000., 16_800.)),
        back: at(19_900., 17_200.),
    };
    let kappa = |x, y| Foe::at(x, y).damage(2).drops(Stuff::gold(10));
    let player = Character::new()
        .professions(Profession::Ranger, Some(Profession::Assassin))
        .health(3_000)
        .energy(500);
    let heal = SimSkill::heal(1527, 100)
        .range(range::COMPASS)
        .recharge(ms(3_000));
    let mut scenario = area
        .scenario(|map| {
            let green = Stuff::new(IRIS).kind(9).stack(1).rarity(2627);
            map.group(4, kappa(7_600., 1_300.))
                .group(4, kappa(6_900., -900.))
                .item(at(6_300., 1_300.), green)
        })
        .player(player)
        .knows(heal)
        .knows(
            SimSkill::new(SHADOW_FORM, Effect::Nothing)
                .lasts(ms(21_000))
                .recharge(ms(15_000)),
        )
        .knows(at_once(DEADLY_PARADOX).recharge(ms(10_000)))
        .knows(upkept(SHROUD_OF_DISTRESS, 60, 45))
        .knows(SimSkill::damage(WHIRLING_DEFENSE, 1_000).around(range::EARSHOT));
    let heroes = [
        (11, Profession::Paragon),
        (22, Profession::Paragon),
        (14, Profession::Necromancer),
        (9, Profession::Dervish),
        (16, Profession::Dervish),
        (23, Profession::Dervish),
        (19, Profession::Ranger),
    ];
    for (id, profession) in heroes {
        scenario = scenario.available(HeroId(id), hero_like(profession));
    }
    scenario
}

#[test]
fn kappas_are_pulled_together_and_killed() {
    let sim = play_farm("kappa", kappas());
    assert_eq!(map_of(&sim), VIZUNAH_SQUARE);
    let gold = sim.world(|world| world.gold().carried);
    // The green item stays
    let green = sim.world(|world| world.carried(IRIS));
    assert_eq!((is_dead(&sim), gold, green), (8, 80, 0));

    let log = sim.log();
    let times = |id| -> Vec<_> {
        let is_it = |entry: &&Entry| matches!(entry.what, Happened::SkillUsed { skill, .. } if skill.0 == id);
        log.iter().filter(is_it).map(|entry| entry.at).collect()
    };
    // Shadow Form is renewed about every 20 s, with Deadly Paradox each time
    let shadow_form = times(SHADOW_FORM);
    assert!(shadow_form.len() >= 3, "{shadow_form:?}");
    for pair in shadow_form.windows(2) {
        let pause = pair[1] - pair[0];
        assert!(pause > ms(20_000) && pause < ms(23_000), "{pause:?}");
    }
    assert_eq!(times(DEADLY_PARADOX).len(), shadow_form.len());
    // All seven heal in turns, and the ranger only after Quickening Zephyr
    let heals = times(1527);
    assert!(heals.len() > 20, "{heals:?}");
    assert_eq!(times(475).len(), 1);
}

#[test]
fn kappa_ends_well_when_it_is_interrupted() {
    ends_well_whenever("kappa", VIZUNAH_SQUARE, kappas);
}

// Vaettirs

const LONGEYES_LEDGE: MapId = MapId(650);
const BJORA_MARCHES: MapId = MapId(482);
const JAGA_MORAINE: MapId = MapId(546);
const WASTRELS_DEMISE: u32 = 1335;
const KIRINS_WRATH: u32 = 1113;
const OBSIDIAN_FLESH: u32 = 218;
// GWA2_ID_Items.au3: ID_MAP_PIECE_TL, ID_MAP_PIECE_TR
const MAP_PIECES: [ModelId; 2] = [ModelId(24629), ModelId(24630)];

/// Two groups of vaettirs that hold two pieces of a map, and the Norn that gives a blessing. With so few slots in the bag, the
/// bags are nearly full after this many rounds. Where the player arrives, and how long the skills last, is made up.
fn vaettirs_with(primary: Profession, secondary: Profession, slots: usize) -> Scenario {
    let vaettir = |x, y| Foe::at(x, y).damage(2).enchanted().drops(Stuff::gold(10));
    let piece = |model| Stuff::new(model);
    let to_bjora = (at(-20_500., 5_600.), JAGA_MORAINE, at(15_600., -20_500.));
    let bjora = Map::explorable(BJORA_MARCHES, at(15_100., -17_500.))
        .exit(to_bjora.0, to_bjora.1, to_bjora.2)
        .foe(vaettir(2_300., -900.));
    let jaga = Map::explorable(JAGA_MORAINE, at(15_600., -20_500.))
        .exit(at(16_250., -20_531.), BJORA_MARCHES, at(-19_900., 5_550.))
        .npc(Npc::at(13_400., -20_800.))
        .group(7, vaettir(8_700., -22_000.).drops(piece(MAP_PIECES[0])))
        .group(6, vaettir(10_800., -16_500.));
    let town = Map::outpost(LONGEYES_LEDGE, at(-25_000., 15_000.)).exit(
        at(-26_472., 16_217.),
        BJORA_MARCHES,
        at(15_100., -17_500.),
    );
    let player = Character::new()
        .professions(primary, Some(secondary))
        .health(3_000)
        .energy(500);
    let strong = |id| SimSkill::damage(id, 1_000).around(range::NEARBY);
    Scenario::new(town)
        .map(bjora)
        .map(jaga)
        .player(player)
        .bag(BagIndex::new(1).unwrap(), slots)
        .knows(upkept(SHADOW_FORM, 21, 15))
        .knows(at_once(DEADLY_PARADOX).recharge(ms(10_000)))
        .knows(upkept(SHROUD_OF_DISTRESS, 60, 45))
        .knows(upkept(OBSIDIAN_FLESH, 24, 20))
        // Elemental Lord and Stoneflesh Aura
        .knows(upkept(2094, 60, 45))
        .knows(upkept(1951, 60, 45))
        .knows(upkept(1375, 8, 15))
        .knows(strong(WASTRELS_DEMISE))
        .knows(strong(KIRINS_WRATH))
}

fn vaettirs() -> Scenario {
    vaettirs_with(Profession::Assassin, Profession::Mesmer, 11)
}

/// When a skill was used.
fn uses(sim: &Sim, id: u32) -> Vec<std::time::Duration> {
    let used = sim.log().into_iter().filter_map(|entry| match entry.what {
        Happened::SkillUsed { skill, .. } if skill.0 == id => Some(entry.at),
        _ => None,
    });
    used.collect()
}

#[test]
fn vaettirs_are_killed_again_and_again_until_the_bags_are_full() {
    let sim = play_farm(
        "vaettirs",
        vaettirs_with(Profession::Assassin, Profession::Mesmer, 18),
    );
    assert_eq!(map_of(&sim), LONGEYES_LEDGE);
    // 13 in each of two rounds
    assert_eq!(is_dead(&sim), 26);
    let (gold, pieces) = sim.world(|world| (world.gold().carried, world.carried(MAP_PIECES[0])));
    assert_eq!((gold, pieces), (260, 14));
    let arrivals = |map| {
        let is_it = |entry: &&Entry| entry.what == Happened::Arrived(map);
        sim.log().iter().filter(is_it).count()
    };
    assert_eq!((arrivals(JAGA_MORAINE), arrivals(BJORA_MARCHES)), (2, 2));
    let state = sim.world(|world| (world.weapon_set(), world.title()));
    assert_eq!(state, (WeaponSet::new(3), Some(TitleId(41))));
    // One answer to the Norn in each round
    let answers = |entry: &&Entry| matches!(entry.what, Happened::Answered { dialog, .. } if dialog.0 == 0x84);
    assert_eq!(sim.log().iter().filter(answers).count(), 2);
}

#[test]
fn vaettirs_leave_out_the_blessing_once_the_title_is_complete() {
    let sim = play_farm("vaettirs", vaettirs().title(TitleId(41), 160_000));
    assert_eq!(is_dead(&sim), 13);
    let answered = |entry: &Entry| matches!(entry.what, Happened::Answered { .. });
    assert!(!sim.log().iter().any(answered));
}

#[test]
fn vaettirs_shadow_form_never_ends_while_foes_are_near() {
    let sim = play_farm("vaettirs", vaettirs());
    let arrived = |entry: &Entry| entry.what == Happened::Arrived(JAGA_MORAINE);
    let arrived = sim.log().into_iter().find(arrived).unwrap().at;
    let times = uses(&sim, SHADOW_FORM);
    let times: Vec<_> = times.into_iter().filter(|time| *time > arrived).collect();
    assert!(times.len() >= 5, "{times:?}");
    for pair in times.windows(2) {
        let pause = pair[1] - pair[0];
        assert!(
            pause > ms(19_000) && pause < ms(23_500),
            "{pause:?} in {times:?}"
        );
    }
    assert!(!uses(&sim, SHROUD_OF_DISTRESS).is_empty());
    assert!(uses(&sim, 38).len() >= 2, "Channeling");
}

#[test]
fn vaettirs_are_killed_by_a_monk_and_an_elementalist() {
    let monk = vaettirs_with(Profession::Monk, Profession::Assassin, 11);
    let sim = play_farm("vaettirs", monk);
    assert_eq!(is_dead(&sim), 13);
    assert!(!uses(&sim, KIRINS_WRATH).is_empty());
    // Protective Spirit once before each Shadow Form
    assert_eq!(uses(&sim, 245).len(), uses(&sim, SHADOW_FORM).len());
    assert_eq!(sim.world(|world| world.title()), None);

    let elementalist = vaettirs_with(Profession::Elementalist, Profession::Mesmer, 11);
    let sim = play_farm("vaettirs", elementalist);
    assert_eq!(is_dead(&sim), 13);
    assert!(uses(&sim, OBSIDIAN_FLESH).len() >= 5);
    // Glyph of Swiftness once before each
    assert_eq!(uses(&sim, 2002).len(), uses(&sim, OBSIDIAN_FLESH).len());
}

#[test]
fn vaettirs_ends_well_when_it_is_interrupted() {
    ends_well_whenever("vaettirs", LONGEYES_LEDGE, vaettirs);
}

// Raptors

const RATA_SUM: MapId = MapId(640);
const ASURA: TitleId = TitleId(0x26);

/// Raptors along the way of the bot, and their boss at its end. The Asura stands near the entrance, where the player sees her.
fn raptors_with(count: u32) -> Scenario {
    let area = Area {
        outpost: (RATA_SUM, at(17_000., 16_800.)),
        out: at(20_084., 16_854.),
        area: (MapId(501), at(-25_800., -4_300.)),
        back: at(-26_309., -4_112.),
    };
    let raptor = |x, y| {
        let raptor = Foe::at(x, y).damage(2).speed(320.);
        raptor.drops(Stuff::gold(10))
    };
    let player = Character::new()
        .professions(Profession::Warrior, Some(Profession::Necromancer))
        .health(3_000)
        .energy(500);
    let whirlwind = SimSkill::damage(WHIRLWIND_ATTACK, 1_000)
        .adrenaline(130)
        .around(range::EARSHOT)
        .range(range::ADJACENT);
    // "I Am Unstoppable!", Shield Bash, Soldier's Defense, Wary Stance: stances and the like
    let quick = [2356, 363, 1699, 377].map(|id| at_once(id).recharge(ms(15_000)));
    let scenario = area.scenario(|map| {
        let map = map.npc(Npc::at(-24_500., -3_500.));
        if count == 0 {
            return map;
        }
        map.group(count, raptor(-19_800., -10_900.))
            .group(count, raptor(-21_000., -12_700.))
            .foe(raptor(-22_900., -12_100.).boss())
    });
    let scenario = quick.into_iter().fold(scenario, Scenario::knows);
    scenario
        .player(player)
        .available(HeroId(11), hero_like(Profession::Paragon))
        .knows(whirlwind)
        .knows(
            SimSkill::damage(MARK_OF_PAIN, 1)
                .hexes()
                .recharge(ms(20_000)),
        )
}

fn raptors() -> Scenario {
    raptors_with(6)
}

pub fn answered(sim: &Sim, id: u32) -> usize {
    let is_it =
        |entry: &&Entry| matches!(entry.what, Happened::Answered { dialog, .. } if dialog.0 == id);
    sim.log().iter().filter(is_it).count()
}

#[test]
fn raptors_are_gathered_and_killed_with_one_strike() {
    let sim = play_farm("raptors", raptors());
    assert_eq!(map_of(&sim), RATA_SUM);
    let state = sim.world(|world| (world.gold().carried, world.title()));
    assert_eq!((is_dead(&sim), state), (13, (130, Some(ASURA))));
    let used = used(&sim);
    // Morgahn: "Vocal was Sogolon", "Incoming!", "Fall Back!"
    let shouts = [1731, 1596, FALL_BACK].map(|id| when_used(&sim, id));
    assert!(
        shouts.is_sorted() && shouts.iter().all(|times| times.len() == 1),
        "{shouts:?}"
    );
    let count = |id| used.iter().filter(|used| **used == id).count();
    assert_eq!((count(MARK_OF_PAIN), count(WHIRLWIND_ATTACK)), (2, 1));
    let first = |id| when_used(&sim, id)[0];
    // Hundred Blades, and Soldier's Defense after the second Mark of Pain
    assert!(first(381) < when_used(&sim, MARK_OF_PAIN)[1]);
    assert!(when_used(&sim, MARK_OF_PAIN)[1] < first(1699));
    assert!(first(1699) < first(WHIRLWIND_ATTACK));
    assert_eq!(answered(&sim, 0x84), 1);
}

#[test]
fn raptors_leaves_out_the_blessing_once_the_title_is_complete() {
    let sim = play_farm("raptors", raptors().title(ASURA, 160_000));
    assert_eq!((is_dead(&sim), answered(&sim, 0x84)), (13, 0));
}

#[test]
fn raptors_fails_when_there_are_none_or_too_many_survive() {
    // Up to ten are not worth a strike, and more than four survivors are a failure
    for (count, why) in [(0, "there are no raptors"), (4, "9 raptors survived")] {
        let sim = raptors_with(count).start();
        let run = play_on(&bot("raptors"), &sim);
        assert!(run.error().contains(why), "{}", run.error());
        assert_eq!(map_of(&sim), RATA_SUM);
    }
}

#[test]
fn raptors_ends_well_when_it_is_interrupted() {
    ends_well_whenever("raptors", RATA_SUM, raptors);
}

// Feathers

const SEITUNG_HARBOR: MapId = MapId(250);

/// Four groups of sensali near places where the bot goes, one of them casters, and a yeti that minds its own business.
fn sensali_with(damage: u32) -> Scenario {
    let area = Area {
        outpost: (SEITUNG_HARBOR, at(16_500., 11_500.)),
        out: at(16_800., 17_550.),
        area: (MapId(196), at(10_300., -13_000.)),
        back: at(10_970., -13_360.),
    };
    let sensali = |x, y, model| {
        let sensali = Foe::at(x, y).model(ModelId(model)).damage(2);
        sensali.drops(Stuff::gold(10))
    };
    area.scenario(|map| {
        map.group(3, sensali(0., -5_000., 3995))
            .group(2, sensali(-7_000., -2_500., 3997).reach(range::SPELLCAST))
            .group(3, sensali(-10_000., -9_000., 3999))
            .group(3, sensali(-14_500., -2_500., 3995))
            .foe(sensali(-9_500., 2_500., 1).notices(-1.))
    })
    .player(dervish(damage))
    // Mystic Regeneration, Eremite's Attack
    .knows(at_once(1516).recharge(ms(12_000)))
    .knows(
        SimSkill::damage(EREMITES_ATTACK, 100)
            .around(range::AREA)
            .range(range::ADJACENT),
    )
}

fn sensali() -> Scenario {
    sensali_with(100)
}

#[test]
fn feathers_kills_every_group_of_sensali_but_nobody_else() {
    let sim = play_farm("feathers", sensali());
    assert_eq!(map_of(&sim), SEITUNG_HARBOR);
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!((is_dead(&sim), gold), (11, 110));
    // One strike for each group
    assert_eq!(when_used(&sim, EREMITES_ATTACK).len(), 4);
    let regenerated = when_used(&sim, 1516);
    for pair in regenerated.windows(2) {
        assert!(pair[1] - pair[0] > ms(24_000), "{regenerated:?}");
    }
}

#[test]
fn feathers_goes_on_when_some_sensali_do_not_die() {
    let sim = sensali_with(1).start();
    let run = play_on(&bot("feathers"), &sim);
    let warnings = run.messages(Level::Warning);
    let given_up = "Some sensali still live, but the time is over";
    assert!(warnings.contains(&given_up), "{warnings:?}");
    assert_eq!(map_of(&sim), SEITUNG_HARBOR);
}

#[test]
fn feathers_ends_well_when_it_is_interrupted() {
    ends_well_whenever("feathers", SEITUNG_HARBOR, sensali);
}

// Cathedral of Flames

const DOOMLORE_SHRINE: MapId = MapId(648);
const CATHEDRAL_OF_FLAMES: MapId = MapId(560);
// GWA2_ID_Quests.au3: ID_QUEST_TEMPLE_OF_THE_DAMNED
const TEMPLE_OF_THE_DAMNED: QuestId = QuestId(801);
const GRENTHS_AURA: u32 = 2013;
const VOW_OF_SILENCE: u32 = 1517;
const CRIPPLING_VICTORY: u32 = 2147;
const REAP_IMPURITIES: u32 = 1486;

/// The player begins `far` from Gron. He only lets those in who have the quest.
fn undead_with(primary: Profession, far: f32, count: u32) -> Scenario {
    let gron = Npc::at(-19_150., 17_950.)
        .answer(DialogId(0x83_2101), |world| {
            world.take_quest(TEMPLE_OF_THE_DAMNED);
        })
        .answer(DialogId(0x88), |world| {
            if world.quests().contains(&TEMPLE_OF_THE_DAMNED) {
                world.change_map(CATHEDRAL_OF_FLAMES);
            }
        });
    let town = Map::outpost(DOOMLORE_SHRINE, at(-19_166. + far, 17_980.)).npc(gron);
    let undead = Foe::at(-14_600., -8_950.)
        .model(ModelId(7075))
        .health(900)
        .damage(2)
        .drops(Stuff::gold(10));
    let cathedral = Map::explorable(CATHEDRAL_OF_FLAMES, at(-18_800., -8_400.))
        .exit(
            at(-19_300., -8_250.),
            DOOMLORE_SHRINE,
            at(-19_000., 17_700.),
        )
        .npc(Npc::at(-18_250., -8_595.))
        .group(count, undead);
    let player = Character::new()
        .professions(primary, None)
        .health(3_000)
        .energy(500)
        .damage(60);
    let attack = |id, adrenaline| {
        // Like almost all skills that take adrenaline, these have no recharge. While one recharges, it gains no adrenaline
        let attack = SimSkill::damage(id, 100).recharge(ms(0));
        let attack = attack.adrenaline(adrenaline).around(range::NEARBY);
        attack.range(range::ADJACENT)
    };
    Scenario::new(town)
        .map(cathedral)
        .player(player)
        .knows(attack(CRIPPLING_VICTORY, 150))
        .knows(attack(REAP_IMPURITIES, 120))
        .knows(upkept(GRENTHS_AURA, 10, 8))
        .knows(upkept(VOW_OF_SILENCE, 12, 9))
        .knows(upkept(SHADOW_FORM, 21, 15))
        .knows(at_once(DEADLY_PARADOX).recharge(ms(10_000)))
        .knows(upkept(SHROUD_OF_DISTRESS, 30, 20))
}

fn undead_and_dervish() -> Scenario {
    undead_with(Profession::Dervish, 500., 6)
}

pub fn arrivals(sim: &Sim, map: MapId) -> usize {
    let is_it = |entry: &&Entry| entry.what == Happened::Arrived(map);
    sim.log().iter().filter(is_it).count()
}

/// The two attacks come in turns, and Crippling Victory is the first.
fn check_turns(sim: &Sim) {
    let attacks = used(sim).into_iter();
    let attacks: Vec<_> = attacks
        .filter(|id| [CRIPPLING_VICTORY, REAP_IMPURITIES].contains(id))
        .collect();
    assert!(attacks.len() >= 3, "{attacks:?}");
    for pair in attacks.chunks(2) {
        assert_eq!(pair, &[CRIPPLING_VICTORY, REAP_IMPURITIES][..pair.len()]);
    }
}

#[test]
fn undead_are_killed_by_a_dervish_under_vow_of_silence() {
    let sim = play_farm("cathedral_of_flames", undead_and_dervish());
    assert_eq!(map_of(&sim), DOOMLORE_SHRINE);
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!((is_dead(&sim), gold), (6, 60));
    // It began beside Gron, so it went in only once. The blessing is one answer
    assert_eq!(arrivals(&sim, CATHEDRAL_OF_FLAMES), 1);
    assert_eq!(answered(&sim, 0x84), 1);
    check_turns(&sim);

    // Grenth's Aura right before each vow, and both again every 10 s
    let (auras, vows) = (
        when_used(&sim, GRENTHS_AURA),
        when_used(&sim, VOW_OF_SILENCE),
    );
    assert!(vows.len() >= 2 && auras.len() == vows.len(), "{vows:?}");
    for pair in vows.windows(2) {
        let pause = pair[1] - pair[0];
        assert!(pause >= ms(10_000) && pause < ms(13_000), "{vows:?}");
    }
    assert!(auras.iter().zip(&vows).all(|(aura, vow)| aura < vow));
}

#[test]
fn cathedral_of_flames_begins_beside_gron_after_the_first_run() {
    let far = undead_with(Profession::Dervish, 3_000., 6)
        .at(ms(0), |world| world.take_quest(TEMPLE_OF_THE_DAMNED));
    let sim = play_farm("cathedral_of_flames", far);
    assert_eq!(arrivals(&sim, CATHEDRAL_OF_FLAMES), 2);
    // The quest was there already
    assert_eq!((answered(&sim, 0x83_2103), is_dead(&sim)), (0, 6));
}

#[test]
fn undead_are_killed_by_an_assassin_under_shadow_form() {
    let assassin = undead_with(Profession::Assassin, 500., 12);
    let sim = play_farm("cathedral_of_flames", assassin);
    assert_eq!(is_dead(&sim), 12);
    check_turns(&sim);
    let forms = when_used(&sim, SHADOW_FORM);
    assert!(forms.len() >= 2, "{forms:?}");
    for pair in forms.windows(2) {
        assert!(pair[1] - pair[0] < ms(21_000), "{forms:?}");
    }
    assert_eq!(when_used(&sim, DEADLY_PARADOX).len(), forms.len());
}

#[test]
fn cathedral_of_flames_fails_without_undead() {
    let sim = undead_with(Profession::Dervish, 500., 0).start();
    let run = play_on(&bot("cathedral_of_flames"), &sim);
    assert!(run.error().contains("there are no undead"));
    assert_eq!(map_of(&sim), DOOMLORE_SHRINE);
}

#[test]
fn cathedral_of_flames_ends_well_when_it_is_interrupted() {
    ends_well_whenever("cathedral_of_flames", DOOMLORE_SHRINE, undead_and_dervish);
}
