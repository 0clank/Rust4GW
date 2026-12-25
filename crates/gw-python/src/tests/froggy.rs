//! Froggy of bots/missions, as in `farms`. The way is as long as in the game, the foes on it are few.

use super::farms::*;
use super::*;

const FROGGY: &str = "missions/froggy";
// GWA2_ID_Maps.au3
const GADDS_ENCAMPMENT: MapId = MapId(638);
const SPARKFLY_SWAMP: MapId = MapId(558);
const FLOOR_1: MapId = MapId(615);
const FLOOR_2: MapId = MapId(616);
// GWA2_ID_Quests.au3: ID_QUEST_GIRIFFS_WAR, and Froggy.au3: GetRewardRefreshAndTakeFroggyQuest
const WAR: QuestId = QuestId(802);
const TAKE: u32 = 0x832201;
const FIRST_STEP: u32 = 0x832205;
const REWARD: u32 = 0x832207;
const BLESSING: u32 = 0x84;
// GWA2_ID_Items.au3: ID_BOGROOTS_BOSS_KEY, ID_TYPE_KEY, RARITY_GREEN
const KEY: ModelId = ModelId(2593);
const GREEN: u32 = 2627;
const BOSS: ModelId = ModelId(1);
const CLOVER: &str = "FOUR_LEAF_CLOVER";
/// 2 foes in the swamp, 2 on the first floor and 4 on the second.
const FOES: usize = 8;

fn item(name: &str) -> ModelId {
    gw_data::ITEMS.id(name).unwrap()
}

/// What a test changes.
struct Dungeon {
    gives_quest: bool,
    has_key: bool,
    has_shrines: bool,
    /// Whether the door opens for somebody with the key.
    door_works: bool,
}

const GOOD: Dungeon = Dungeon {
    gives_quest: true,
    has_key: true,
    has_shrines: true,
    door_works: true,
};

impl Dungeon {
    fn scenario(&self) -> Scenario {
        let foe = |x, y| Foe::at(x, y).damage(1).health(200);
        let shrine = |map: Map, at| match self.has_shrines {
            true => map.shrine(at),
            false => map,
        };
        let town = Map::outpost(GADDS_ENCAMPMENT, at(-10_018., -21_000.)).exit(
            at(-9_451., -19_766.),
            SPARKFLY_SWAMP,
            at(-9_000., -18_500.),
        );
        let gives_quest = self.gives_quest;
        let giriff = Npc::at(12_308., 22_836.)
            .answer(DialogId(TAKE), move |world| {
                if gives_quest {
                    world.take_quest(WAR);
                }
            })
            .answer(DialogId(FIRST_STEP), |_| {})
            .answer(DialogId(REWARD), |world| world.end_quest(WAR));
        // The end of the dungeon leads to its entrance
        let swamp = Map::explorable(SPARKFLY_SWAMP, at(12_968., 25_000.))
            .exit(at(13_097., 26_393.), FLOOR_1, at(15_300., 1_300.))
            .npc(giriff)
            .group(2, foe(4_200., -4_897.));
        let shrine_of_blessing = |x, y| Npc::at(x, y).answer(DialogId(BLESSING), |_| {});
        let first = Map::explorable(FLOOR_1, at(15_300., 1_300.))
            .exit(at(14_700., 450.), SPARKFLY_SWAMP, at(12_968., 25_000.))
            .exit(at(7_600., -19_100.), FLOOR_2, at(-11_500., -6_500.))
            .npc(shrine_of_blessing(19_058., 7_952.))
            .foe(foe(9_946., 6_963.).drops(Stuff::new(ModelId(7)).kind(9).rarity(GREEN)))
            .foe(foe(224., -2_238.));
        let keeper = foe(16_841., -5_619.);
        let keeper = match self.has_key {
            true => keeper.drops(Stuff::new(KEY).kind(18)),
            false => keeper,
        };
        let door_works = self.door_works;
        let second = Map::explorable(FLOOR_2, at(-11_500., -6_500.))
            .npc(shrine_of_blessing(-11_055., -5_533.))
            .foe(foe(-8_182., 10_187.))
            .foe(foe(8_117., 7_465.))
            .foe(keeper)
            .foe(foe(15_804., -19_107.).model(BOSS).boss())
            .object(at(17_888., -6_243.), move |world| {
                if door_works && world.carried(KEY) > 0 {
                    world.change_ground(ground(true));
                }
            })
            .ground(ground(false))
            .end_chest(at(15_086., -19_132.), [Stuff::gold(500)]);
        let hero = Character::new().health(3_000).damage(1);
        let party = (0..3).fold(
            Scenario::new(town)
                .map(shrine(swamp, at(-8_000., -17_000.)))
                .map(shrine(first, at(16_000., 1_500.)))
                .map(shrine(second, at(-10_800., -6_000.))),
            |all, number| all.hero(HeroId([24, 14, 25][number]), hero.clone()),
        );
        let fighter = Character::new()
            .professions(Profession::Ranger, None)
            .health(5_000)
            .skill(SimSkill::damage(39, 200).recharge(ms(1_000)));
        party.player(fighter).at(ms(0), wait_for_boss)
    }
}

/// The second floor, with the door closed at the end of a passage. When it is open there are no walls, which does for any map.
pub fn ground(is_open: bool) -> Ground {
    let edge = |(y, left, right)| Edge { y, left, right };
    let part = |top, bottom| Trapezoid {
        plane: 0,
        top: edge(top),
        bottom: edge(bottom),
    };
    let wide = |y| (y, -30_000., 30_000.);
    let passage = |y| (y, 17_730., 18_045.);
    let ground = Ground::drawn(&[""]);
    match is_open {
        true => ground.trapezoid(part(wide(30_000.), wide(-30_000.))),
        false => ground
            // The way of the bot goes through 13,305, -6,475
            .trapezoid(part(wide(30_000.), wide(-6_500.)))
            .trapezoid(part((-6_500., 10_000., 25_000.), passage(-6_800.)))
            .trapezoid(part(passage(-6_800.), passage(-7_000.)))
            .trapezoid(part(wide(-7_500.), wide(-30_000.))),
    }
}

/// With the boss the quest is done, and three minutes later the dungeon ends.
fn wait_for_boss(world: &mut World) {
    let is_boss = |foe: &Agent| foe.model == BOSS && foe.is_dead();
    if world.foes().iter().any(is_boss) {
        world.finish_quest(WAR);
        world.after(ms(180_000), |world| world.change_map(SPARKFLY_SWAMP));
    } else {
        world.after(ms(500), wait_for_boss);
    }
}

/// Does something as soon as the player is there.
pub fn when_at(
    world: &mut World,
    map: MapId,
    place: Position,
    happens: impl FnOnce(&mut World) + Send + 'static,
) {
    let arrived = world.log().iter().rev().find_map(|entry| match entry.what {
        Happened::Arrived(map) => Some(map),
        _ => None,
    });
    let is_there = |me: Agent| me.position.distance_to(place) < 500.;
    if arrived == Some(map) && world.player().is_some_and(is_there) {
        happens(world);
    } else {
        world.after(ms(200), move |world| when_at(world, map, place, happens));
    }
}

pub fn answers(sim: &Sim) -> Vec<u32> {
    let answers = sim.log().into_iter().filter_map(|entry| match entry.what {
        Happened::Answered { dialog, .. } => Some(dialog.0),
        _ => None,
    });
    answers.collect()
}

pub fn visits(sim: &Sim) -> Vec<MapId> {
    let visits = sim.log().into_iter().filter_map(|entry| match entry.what {
        Happened::Arrived(map) => Some(map),
        _ => None,
    });
    visits.collect()
}

fn run(scenario: Scenario) -> (Run, Sim) {
    let sim = scenario.start();
    (play_on(&bot(FROGGY), &sim), sim)
}

#[test]
fn froggy_clears_both_floors_and_takes_the_reward() {
    let sim = play_farm(FROGGY, GOOD.scenario());
    let expected = [
        GADDS_ENCAMPMENT,
        SPARKFLY_SWAMP,
        // In and out again for the quest
        FLOOR_1,
        SPARKFLY_SWAMP,
        FLOOR_1,
        FLOOR_2,
        SPARKFLY_SWAMP,
        GADDS_ENCAMPMENT,
    ];
    assert_eq!(visits(&sim), expected);
    assert_eq!(is_dead(&sim), FOES);
    let expected = [TAKE, FIRST_STEP, FIRST_STEP, BLESSING, BLESSING, REWARD];
    assert_eq!(answers(&sim), expected);
    sim.world(|world| {
        assert_eq!(world.quests(), []);
        assert_eq!((world.carried(KEY), world.gold().carried), (1, 500));
        // The green weapon stays there
        assert_eq!(world.carried(ModelId(7)), 0);
    });
}

#[test]
fn froggy_takes_an_old_reward_first_and_knows_a_quest_that_is_there() {
    for (has_reward, first) in [(true, vec![REWARD, TAKE]), (false, vec![])] {
        // Up to the first blessing
        let control = Control::new();
        let button = control.clone();
        let scenario = GOOD.scenario().at(ms(0), move |world| {
            world.take_quest(WAR);
            if has_reward {
                world.finish_quest(WAR);
            }
            when_at(world, FLOOR_1, at(18_168., 4_788.), move |_| button.stop());
        });
        let sim = scenario.start();
        let run = play_with(&bot(FROGGY), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped));
        let expected = [first, vec![FIRST_STEP, FIRST_STEP]].concat();
        assert_eq!(answers(&sim), expected);
    }
}

#[test]
fn froggy_fails_before_the_dungeon_if_there_is_no_quest() {
    let dungeon = Dungeon {
        gives_quest: false,
        ..GOOD
    };
    let (run, sim) = run(dungeon.scenario());
    let error = run.error();
    assert!(
        error.contains("could not take the quest Giriff's War"),
        "{error}"
    );
    assert!(!visits(&sim).contains(&FLOOR_2));
    assert_eq!(map_of(&sim), GADDS_ENCAMPMENT);
}

#[test]
fn froggy_saves_its_consumables_for_the_dungeon_and_the_boss() {
    let folder = Folder::new();
    // The same bot in hard mode
    let text = fs::read_to_string(bot(FROGGY)).unwrap();
    let text = text.replace(r#""mode": "user""#, r#""mode": "hard""#);
    for name in ["froggy.py", "dungeon.py"] {
        let script = fs::read_to_string(bot(FROGGY).with_file_name(name)).unwrap();
        folder.write(name, &script);
    }
    let hard = folder.write("froggy.json", &text);

    let long = |name: &str, effect| {
        Stuff::new(item(name))
            .stack(9)
            .effect(SkillId(effect), ms(1_800_000))
    };
    // GWA2_ID_Skills.au3: GRAIL_OF_MIGHT_EFFECT, SUMMONING_SICKNESS
    let (grail, stone) = ("GRAIL_OF_MIGHT", "LEGIONNAIRE_SUMMONING_CRYSTAL");
    let scenario = GOOD
        .scenario()
        .carries(long(grail, 2521))
        .carries(long(stone, 2886))
        .carries(Stuff::new(item(CLOVER)).stack(9).raises_morale(15, true))
        .at(ms(0), |world| {
            when_at(world, FLOOR_1, at(4_960., 1_984.), World::kill_party);
            when_at(world, FLOOR_2, at(16_631., -11_655.), |world| {
                let crystal = world.carried(item("LEGIONNAIRE_SUMMONING_CRYSTAL"));
                assert_eq!(crystal, 9);
            });
        });
    let sim = scenario.start();
    let allowed = Allowed {
        conset: true,
        summoning_stone: true,
        other: true,
        ..Allowed::default()
    };
    let run = play_allowing(&hard, allowed, &sim);
    assert_eq!(run.result, Ok(()));
    let left = [grail, stone, CLOVER].map(|name| sim.world(|world| world.carried(item(name))));
    // One grail for each floor, and one clover after the wipe
    assert_eq!(left, [7, 8, 8]);
}

#[test]
fn froggy_goes_on_from_the_shrine_after_a_wipe() {
    let places = [
        (SPARKFLY_SWAMP, at(-928., -8_699.)),
        (FLOOR_2, at(18_363., -8_696.)),
        (FLOOR_2, at(14_641., -15_081.)),
    ];
    let scenario = GOOD.scenario().at(ms(0), move |world| {
        for (map, place) in places {
            when_at(world, map, place, World::kill_party);
        }
    });
    let (run, sim) = run(scenario);
    assert_eq!(run.result, Ok(()));
    let wipes = run.messages(Level::Info);
    let wipes = wipes.iter().filter(|text| text.contains("was wiped"));
    assert_eq!(wipes.count(), 3);
    assert_eq!(sim.world(|world| world.gold().carried), 500);
    // Not sent back over its missing key
    let warnings = run.messages(Level::Warning);
    assert!(!warnings.iter().any(|text| text.contains("key")));
}

#[test]
fn froggy_gives_up_when_four_have_the_worst_death_penalty() {
    // The fourth wipe brings everyone to 60 %. They stand up again after 10 s, and dying within 14 s after that costs nothing:
    // https://wiki.guildwars.com/wiki/Death
    let scenario = GOOD.scenario().at(ms(0), |world| {
        fn again(world: &mut World) {
            when_at(world, FLOOR_1, at(18_168., 4_788.), |world| {
                world.kill_party();
                world.after(ms(26_000), again);
            });
        }
        again(world);
    });
    let (run, sim) = run(scenario);
    let error = run.error();
    assert!(
        error.contains("the party was wiped too often: 4"),
        "{error}"
    );
    let died = is_dead(&sim);
    assert_eq!(died, 2 + 4 * 4, "2 foes, and the party 4 times");
    assert_eq!(map_of(&sim), GADDS_ENCAMPMENT);
}

#[test]
fn froggy_does_not_wait_for_ever_for_a_revival() {
    let dungeon = Dungeon {
        has_shrines: false,
        ..GOOD
    };
    let scenario = dungeon.scenario().at(ms(0), |world| {
        when_at(world, FLOOR_1, at(18_168., 4_788.), World::kill_party);
    });
    let (run, _) = run(scenario);
    let error = run.error();
    assert!(error.contains("was not revived"), "{error}");
}

#[test]
fn froggy_names_the_door_that_does_not_open_and_the_missing_key() {
    for has_key in [true, false] {
        let dungeon = Dungeon {
            has_key,
            door_works: false,
            ..GOOD
        };
        let (run, sim) = run(dungeon.scenario());
        let error = run.error();
        assert!(
            error.contains("the door to the boss did not open"),
            "{error}"
        );
        assert_eq!(error.contains("key"), !has_key, "{error}");
        let warnings = run.messages(Level::Warning);
        let is_missed = warnings.iter().any(|text| text.contains("still missing"));
        assert_eq!(is_missed, !has_key);
        assert_eq!(map_of(&sim), GADDS_ENCAMPMENT);
    }
}

#[test]
fn froggy_stops_at_once() {
    let length = now(&play_farm(FROGGY, GOOD.scenario()));
    for part in 1..8 {
        let moment = length * part / 8;
        let control = Control::new();
        let button = control.clone();
        let sim = GOOD.scenario().at(moment, move |_| button.stop()).start();
        let run = play_with(&bot(FROGGY), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped), "stop at {moment:?}");
        let late = now(&sim) - moment;
        assert!(late < ms(1_000), "went on for {late:?} after {moment:?}");
    }
}

#[test]
fn froggy_brings_the_team_for_the_profession() {
    // GWA2_ID.au3: the IDs of the heroes. Mercenaries can be of any profession
    let elementalist = [15, 24, 14, 4, 25, 27, 8];
    let assassin = [4, 14, 21, 29, 28, 15, 1];
    use Profession::*;
    let as_assassin = [
        (4, Necromancer),
        (14, Necromancer),
        (21, Necromancer),
        (29, Necromancer),
        (28, Ritualist),
        (15, Mesmer),
        (1, Mesmer),
    ];
    let as_elementalist = [
        (15, Mesmer),
        (24, Mesmer),
        (14, Necromancer),
        (4, Necromancer),
        (25, Ritualist),
        (27, Monk),
        (8, Elementalist),
    ];
    for (primary, heroes, order) in [
        (Elementalist, as_elementalist, elementalist),
        (Assassin, as_assassin, assassin),
    ] {
        let town = Map::outpost(GADDS_ENCAMPMENT, at(-10_018., -21_000.));
        let scenario = Scenario::new(town).player(Character::new().professions(primary, None));
        let scenario = heroes.into_iter().fold(scenario, |all, (id, profession)| {
            all.available(HeroId(id), Character::new().professions(profession, None))
        });
        let sim = scenario.start();
        // There is no way out, which ends the run
        let run = play_variant(
            &bot(FROGGY),
            Some("Fixed team and builds"),
            &sim,
            Control::new(),
        );
        assert_eq!(run.steps().len(), 1, "{:?}", run.result);
        let party = sim.party().unwrap().heroes;
        let party: Vec<_> = party.iter().map(|hero| hero.hero.0).collect();
        assert_eq!(party, order);
    }
}
