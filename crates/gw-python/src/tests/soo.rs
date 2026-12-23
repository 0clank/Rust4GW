//! Shards of Orr of bots/missions, as in `farms`. The way is as long as in the game, the foes on it are few.

use std::sync::atomic::AtomicU32;

use super::farms::*;
use super::froggy::{answers, ground, visits, when_at};
use super::*;

const SOO: &str = "missions/soo";
// GWA2_ID_Maps.au3
const VLOXS_FALLS: MapId = MapId(624);
const ARBOR_BAY: MapId = MapId(485);
const FLOOR_1: MapId = MapId(581);
const FLOOR_2: MapId = MapId(582);
const FLOOR_3: MapId = MapId(583);
// GWA2_ID_Quests.au3: ID_QUEST_LOST_SOULS, and SoO.au3: GetRewardRefreshAndTakeSoOQuest
const LOST_SOULS: QuestId = QuestId(804);
const TAKE: u32 = 0x832401;
const OTHER_ANSWER: u32 = 0x832405;
const REWARD: u32 = 0x832407;
const BLESSING: u32 = 0x84;
// SoO.au3: ID_SOO_TORCH. GWA2_ID_Items.au3: ID_TYPE_KEY, RARITY_GREEN
const TORCH: ModelId = ModelId(22342);
const KEY: ModelId = ModelId(25410);
const GREEN: u32 = 2627;
const BOSS: ModelId = ModelId(1);
const POWERSTONE: &str = "POWERSTONE_OF_COURAGE";
/// 1 in Arbor Bay, 3 on the first floor, 3 on the second and 3 on the third.
const FOES: usize = 10;

// SoO.au3: InteractWithTorchOrBrazierAt, the fires for the torch first
const ROOM_1: [(f32, f32); 5] = [
    (-11_242., -14_612.),
    (-11_019., -11_550.),
    (-9_028., -9_021.),
    (-6_805., -11_511.),
    (-8_984., -13_842.),
];
const ROOM_2: [(f32, f32); 3] = [(-3_717., -4_254.), (-8_251., -3_240.), (-8_278., -1_670.)];
const ROOM_3: [(f32, f32); 11] = [
    (15_692., 17_111.),
    (12_969., 19_842.),
    (8_236., 16_950.),
    (5_549., 9_920.),
    (-536., 6_109.),
    (-3_814., 5_599.),
    (-4_959., 7_558.),
    (-7_532., 4_536.),
    (-8_814., 3_727.),
    (-11_044., 482.),
    (-12_686., 2_945.),
];

fn item(name: &str) -> ModelId {
    gw_data::ITEMS.id(name).unwrap()
}

/// What a test changes.
struct Dungeon {
    gives_quest: bool,
    has_key: bool,
    has_torch: bool,
    boss_health: u32,
}

const GOOD: Dungeon = Dungeon {
    gives_quest: true,
    has_key: true,
    has_torch: true,
    boss_health: 200,
};

/// Which fires burn: a bit for each. A brazier only does if the torch was lit before.
type Lit = Arc<AtomicU32>;

fn all_of(count: usize) -> u32 {
    (1 << count) - 1
}

fn with_fires(map: Map, fires: &[(f32, f32)], lit: &Lit) -> Map {
    let fires = fires.iter().enumerate();
    fires.fold(map, |map, (number, (x, y))| {
        let lit = lit.clone();
        map.object(at(*x, *y), move |world| {
            let has_torch = world.player().is_some_and(|me| me.weapon_type == 0);
            if has_torch && (number == 0 || lit.load(Ordering::Relaxed) & 1 != 0) {
                lit.fetch_or(1 << number, Ordering::Relaxed);
            }
        })
    })
}

/// Behind the door is the next map.
fn with_door(
    map: Map,
    door: Position,
    [from, to]: [MapId; 2],
    exit: Position,
    opens: impl Fn(&World) -> bool + Send + Sync + 'static,
) -> Map {
    map.object(door, move |world| {
        if opens(world) {
            when_at(world, from, exit, move |world| world.change_map(to));
        }
    })
}

impl Dungeon {
    fn scenario(&self) -> Scenario {
        self.scenario_with([Lit::default(), Lit::default(), Lit::default()])
    }

    fn scenario_with(&self, [lit_1, lit_2, lit_3]: [Lit; 3]) -> Scenario {
        let foe = |x, y| Foe::at(x, y).damage(1).health(200);
        let shrine = |x, y| Npc::at(x, y).answer(DialogId(BLESSING), |_| {});
        let torch = || self.has_torch.then(|| Stuff::new(TORCH).bundle());
        let key = || self.has_key.then(|| Stuff::new(KEY).kind(18));
        let keeper = |x, y| key().into_iter().fold(foe(x, y), Foe::drops);

        let town = Map::outpost(VLOXS_FALLS, at(16_448., 14_000.)).exit(
            at(15_450., 12_680.),
            ARBOR_BAY,
            at(16_300., 12_500.),
        );
        let gives_quest = self.gives_quest;
        let shandra = Npc::at(12_056., -17_882.)
            .answer(DialogId(TAKE), move |world| {
                if gives_quest {
                    world.take_quest(LOST_SOULS);
                }
            })
            .answer(DialogId(OTHER_ANSWER), |_| {})
            .answer(DialogId(REWARD), |world| world.end_quest(LOST_SOULS));
        // The end of the dungeon leads to its entrance
        let bay = Map::explorable(ARBOR_BAY, at(9_800., -19_400.))
            .exit(at(9_250., -20_200.), FLOOR_1, at(-14_500., 8_900.))
            .npc(shandra)
            .npc(shrine(16_362., 11_627.))
            .foe(foe(8_803., -5_104.))
            .shrine(at(13_122., 10_437.));

        let first = Map::explorable(FLOOR_1, at(-14_500., 8_900.))
            .ground(ground(true))
            .exit(at(-15_650., 8_900.), ARBOR_BAY, at(9_800., -19_400.))
            .npc(shrine(-11_657., 10_465.))
            .foe(foe(-4_000., 12_000.).drops(Stuff::new(ModelId(7)).kind(9).rarity(GREEN)))
            .foe(keeper(6_300., 10_400.))
            .foe(foe(14_400., 6_000.))
            .shrine(at(-12_000., 10_000.));
        let has_key = |world: &World| world.carried(KEY) > 0;
        let first = with_door(
            first,
            at(15_041., 5_475.),
            [FLOOR_1, FLOOR_2],
            at(20_400., 1_300.),
            has_key,
        );

        let second = Map::explorable(FLOOR_2, at(-14_000., -19_800.))
            .ground(ground(true))
            .npc(shrine(-14_076., -19_457.))
            .end_chest(at(-14_709., -16_548.), torch())
            .foe(foe(-9_300., -17_300.))
            .foe(foe(-8_871., -9_951.))
            .foe(foe(-9_000., -4_350.))
            .shrine(at(-14_000., -19_300.));
        let second = with_fires(second, &ROOM_1, &lit_1);
        let second = with_fires(second, &ROOM_2, &lit_2);
        let is_lit = move |_: &World| {
            lit_1.load(Ordering::Relaxed) == all_of(5) && lit_2.load(Ordering::Relaxed) == all_of(3)
        };
        let second = with_door(
            second,
            at(-18_725., -9_171.),
            [FLOOR_2, FLOOR_3],
            at(-19_300., -8_200.),
            is_lit,
        );

        let boss = foe(-16_300., 16_600.).health(self.boss_health);
        let third = Map::explorable(FLOOR_3, at(17_500., 18_000.))
            .ground(ground(true))
            .npc(shrine(17_544., 18_810.))
            .end_chest(at(16_134., 17_590.), torch())
            .foe(foe(4_000., 9_200.))
            .foe(keeper(-10_000., 3_000.))
            .foe(boss.model(BOSS).boss())
            .end_chest(at(-15_800., 16_950.), [Stuff::gold(500)])
            .object(at(-9_214., 6_323.), |_| {})
            .shrine(at(1_800., 7_500.));
        let third = with_fires(third, &ROOM_3, &lit_3);

        let hero = Character::new().health(3_000).damage(1);
        let maps = Scenario::new(town).map(bay).map(first);
        let party = (0..3).fold(maps.map(second).map(third), |all, number| {
            all.hero(HeroId([24, 14, 25][number]), hero.clone())
        });
        let fighter = Character::new()
            .professions(Profession::Ranger, None)
            .health(5_000)
            .skill(SimSkill::damage(39, 200).recharge(ms(1_000)));
        party.player(fighter).at(ms(0), wait_for_boss)
    }
}

/// With the boss the quest is done, and three minutes later the dungeon ends.
fn wait_for_boss(world: &mut World) {
    let is_boss = |foe: &Agent| foe.model == BOSS && foe.is_dead();
    if world.foes().iter().any(is_boss) {
        world.finish_quest(LOST_SOULS);
        world.after(ms(180_000), |world| world.change_map(ARBOR_BAY));
    } else {
        world.after(ms(500), wait_for_boss);
    }
}

fn run(scenario: Scenario) -> (Run, Sim) {
    let sim = scenario.start();
    (play_on(&bot(SOO), &sim), sim)
}

#[test]
fn soo_lights_all_braziers_and_takes_the_reward() {
    let lit = [Lit::default(), Lit::default(), Lit::default()];
    // One command to a brazier is lost
    let scenario = GOOD.scenario_with(lit.clone()).at(ms(0), |world| {
        when_at(world, FLOOR_2, at(-8_500., -9_300.), |world| {
            world.lose_next_of(1, |command| matches!(command, Command::GoToObject(_)));
        });
    });
    let sim = play_farm(SOO, scenario);
    let expected = [
        VLOXS_FALLS,
        ARBOR_BAY,
        // In and out again for the quest
        FLOOR_1,
        ARBOR_BAY,
        FLOOR_1,
        FLOOR_2,
        FLOOR_3,
        ARBOR_BAY,
        VLOXS_FALLS,
    ];
    assert_eq!(visits(&sim), expected);
    assert_eq!(is_dead(&sim), FOES);
    let burning = lit.map(|lit| lit.load(Ordering::Relaxed));
    assert_eq!(burning, [all_of(5), all_of(3), all_of(11)]);
    let expected = [BLESSING, TAKE, BLESSING, BLESSING, BLESSING, REWARD];
    assert_eq!(answers(&sim), expected);
    sim.world(|world| {
        assert_eq!(world.quests(), []);
        assert_eq!((world.carried(KEY), world.gold().carried), (2, 500));
        // The green weapon stays there
        assert_eq!(world.carried(ModelId(7)), 0);
    });
}

#[test]
fn soo_takes_an_old_reward_first_and_knows_a_quest_that_is_there() {
    for (has_reward, quest) in [(true, vec![REWARD, TAKE]), (false, vec![])] {
        // Up to the way behind the blessing of the first floor
        let control = Control::new();
        let button = control.clone();
        let scenario = GOOD.scenario().at(ms(0), move |world| {
            world.take_quest(LOST_SOULS);
            if has_reward {
                world.finish_quest(LOST_SOULS);
            }
            when_at(world, FLOOR_1, at(-6_196., 10_260.), move |_| button.stop());
        });
        let sim = scenario.start();
        let run = play_with(&bot(SOO), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped));
        let expected = [vec![BLESSING], quest, vec![BLESSING]].concat();
        assert_eq!(answers(&sim), expected);
    }
}

#[test]
fn soo_fails_before_the_dungeon_if_there_is_no_quest() {
    let dungeon = Dungeon {
        gives_quest: false,
        ..GOOD
    };
    let (run, sim) = run(dungeon.scenario());
    let error = run.error();
    assert!(
        error.contains("could not take the quest Lost Souls"),
        "{error}"
    );
    assert!(answers(&sim).contains(&OTHER_ANSWER));
    assert!(!visits(&sim).contains(&FLOOR_2));
    assert_eq!(map_of(&sim), VLOXS_FALLS);
}

/// Plays with everything permitted, in hard mode.
fn run_in_hard_mode(scenario: Scenario) -> (Run, Sim) {
    let folder = Folder::new();
    for name in ["soo.py", "dungeon.py"] {
        let script = fs::read_to_string(bot(SOO).with_file_name(name)).unwrap();
        folder.write(name, &script);
    }
    let text = fs::read_to_string(bot(SOO)).unwrap();
    let text = text.replace(r#""mode": "user""#, r#""mode": "hard""#);
    let hard = folder.write("soo.json", &text);
    let allowed = Allowed {
        conset: true,
        summoning_stone: true,
        other: true,
        ..Allowed::default()
    };
    let sim = scenario.start();
    (play_allowing(&hard, allowed, &sim), sim)
}

fn powerstones(count: u32) -> Stuff {
    let stone = Stuff::new(item(POWERSTONE)).stack(count);
    stone.raises_morale(100, true)
}

#[test]
fn soo_uses_its_consumables_where_the_original_does() {
    let long = |name: &str, effect| {
        Stuff::new(item(name))
            .stack(9)
            .effect(SkillId(effect), ms(7_200_000))
    };
    // GWA2_ID_Skills.au3: GRAIL_OF_MIGHT_EFFECT, SUMMONING_SICKNESS
    let (grail, stone) = ("GRAIL_OF_MIGHT", "LEGIONNAIRE_SUMMONING_CRYSTAL");
    let scenario = GOOD
        .scenario()
        .carries(long(grail, 2521))
        .carries(long(stone, 2886))
        .carries(powerstones(9))
        .at(ms(0), |world| {
            when_at(world, FLOOR_1, at(-6_196., 10_260.), |world| {
                let [grails, crystals] =
                    ["GRAIL_OF_MIGHT", "LEGIONNAIRE_SUMMONING_CRYSTAL"].map(item);
                // The one of the first visit, and this one
                assert_eq!((world.carried(grails), world.carried(crystals)), (8, 9));
                // A wipe brings 15 % more
                world.set_morale(Member::Player, -30);
                world.kill_party();
            });
            // Here it is still good enough
            when_at(world, FLOOR_2, at(-9_600., -16_600.), World::kill_party);
        });
    let (run, sim) = run_in_hard_mode(scenario);
    assert_eq!(run.result, Ok(()));
    let left = [grail, stone, POWERSTONE].map(|name| sim.world(|world| world.carried(item(name))));
    // A grail for each floor. A stone for the second floor and for the boss
    assert_eq!(left, [6, 7, 8]);
}

#[test]
fn soo_gives_up_when_the_boss_would_need_a_third_powerstone() {
    fn again(world: &mut World) {
        when_at(world, FLOOR_3, at(-15_250., 15_900.), |world| {
            world.set_morale(Member::Player, -45);
            if world.carried(item(POWERSTONE)) == 2 {
                world.after(ms(10_000), World::kill_party);
            } else {
                world.after(ms(10_000), again);
            }
        });
    }
    let dungeon = Dungeon {
        boss_health: 1_000_000,
        ..GOOD
    };
    let scenario = dungeon.scenario().carries(powerstones(4)).at(ms(0), again);
    let (run, sim) = run_in_hard_mode(scenario);
    let error = run.error();
    assert!(
        error.contains("both Powerstones of Courage for the boss are used"),
        "{error}"
    );
    assert_eq!(sim.world(|world| world.carried(item(POWERSTONE))), 2);
}

#[test]
fn soo_goes_on_from_the_shrine_after_a_wipe() {
    // Three are the most that the player survives without a consumable
    let first = [
        (ARBOR_BAY, at(8_634., -11_529.)),
        // With the torch in both hands
        (FLOOR_2, at(-9_028., -9_021.)),
        // With all braziers of the first room burning
        (FLOOR_2, at(-11_000., -7_800.)),
    ];
    let second = [
        (FLOOR_1, at(13_750., 15_900.)),
        // The first brazier of the second room burns
        (FLOOR_2, at(-8_251., -3_240.)),
        (FLOOR_3, at(-536., 6_109.)),
    ];
    let third = [
        (FLOOR_1, at(18_000., 1_900.)),
        (FLOOR_2, at(-16_000., -8_700.)),
        (FLOOR_3, at(-15_250., 15_900.)),
    ];
    for places in [first, second, third] {
        let lit = [Lit::default(), Lit::default(), Lit::default()];
        let scenario = GOOD.scenario_with(lit.clone()).at(ms(0), move |world| {
            for (map, place) in places {
                when_at(world, map, place, World::kill_party);
            }
        });
        let (run, sim) = run(scenario);
        assert_eq!(run.result, Ok(()), "{places:?}");
        let deaths = run.messages(Level::Info);
        let deaths = deaths.iter().filter(|text| text.contains("going on from"));
        assert_eq!(deaths.count(), 3, "{places:?}");
        assert_eq!(sim.world(|world| world.gold().carried), 500);
        let burning = lit.map(|lit| lit.load(Ordering::Relaxed));
        assert_eq!(burning, [all_of(5), all_of(3), all_of(11)], "{places:?}");
    }
}

#[test]
fn soo_gives_up_at_the_worst_death_penalty() {
    // The fourth wipe brings the player to 60 %
    fn again(world: &mut World) {
        when_at(world, FLOOR_1, at(-4_000., 12_000.), |world| {
            world.kill_party();
            world.after(ms(15_000), again);
        });
    }
    let (run, sim) = run(GOOD.scenario().at(ms(0), again));
    let error = run.error();
    assert!(error.contains("the party was wiped too often"), "{error}");
    let wipes = run.messages(Level::Info);
    let wipes = wipes.iter().filter(|text| text.contains("was wiped"));
    assert_eq!(wipes.count(), 4);
    assert_eq!(map_of(&sim), VLOXS_FALLS);
}

#[test]
fn soo_says_that_there_is_no_torch() {
    let dungeon = Dungeon {
        has_torch: false,
        ..GOOD
    };
    let (run, sim) = run(dungeon.scenario());
    let error = run.error();
    assert!(error.contains("there is no torch"), "{error}");
    assert_eq!(map_of(&sim), VLOXS_FALLS);
}

#[test]
fn soo_names_the_door_that_does_not_open() {
    let without_key = Dungeon {
        has_key: false,
        ..GOOD
    };
    let (run_1, _) = run(without_key.scenario());
    let error = run_1.error();
    assert!(
        error.contains("as the key of its boss was not found"),
        "{error}"
    );

    // Somebody has put out a brazier
    let lit = [Lit::default(), Lit::default(), Lit::default()];
    let first = lit[0].clone();
    let scenario = GOOD.scenario_with(lit).at(ms(0), move |world| {
        when_at(world, FLOOR_2, at(-11_204., -4_331.), move |_| {
            first.store(0, Ordering::Relaxed);
        });
    });
    let (run_2, sim) = run(scenario);
    let error = run_2.error();
    assert!(
        error.contains("braziers are probably still dark"),
        "{error}"
    );
    assert_eq!(map_of(&sim), VLOXS_FALLS);
}

#[test]
fn soo_stops_at_once() {
    let length = now(&play_farm(SOO, GOOD.scenario()));
    for part in 1..8 {
        let moment = length * part / 8;
        let control = Control::new();
        let button = control.clone();
        let sim = GOOD.scenario().at(moment, move |_| button.stop()).start();
        let run = play_with(&bot(SOO), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped), "stop at {moment:?}");
        let late = now(&sim) - moment;
        assert!(late < ms(1_000), "went on for {late:?} after {moment:?}");
    }
}

#[test]
fn soo_brings_the_team_of_the_original() {
    use Profession::*;
    // GWA2_ID.au3: the IDs of the heroes, in the order of SoO.au3
    let heroes = [
        (15, Mesmer),
        (24, Mesmer),
        (14, Necromancer),
        (25, Ritualist),
        (27, Monk),
        (7, Monk),
        (23, Dervish),
    ];
    let town = Map::outpost(VLOXS_FALLS, at(16_448., 14_000.));
    let player = Character::new().professions(Elementalist, None);
    let scenario = Scenario::new(town).player(player);
    let scenario = heroes.into_iter().fold(scenario, |all, (id, profession)| {
        all.available(HeroId(id), Character::new().professions(profession, None))
    });
    let sim = scenario.start();
    // There is no way out, which ends the run
    let variant = Some("Fixed team and builds");
    let run = play_variant(&bot(SOO), variant, &sim, Control::new());
    assert_eq!(run.steps().len(), 1, "{:?}", run.result);
    let party = sim.party().unwrap().heroes;
    let party: Vec<_> = party.iter().map(|hero| hero.hero.0).collect();
    assert_eq!(party, heroes.map(|(id, _)| id));
}
