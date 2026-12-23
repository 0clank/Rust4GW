//! Searching an area and buying from scripts, and the bots Elite Tomes and Buy Materials for Consets, as in `farms`.

use super::farms::{bot, is_dead};
use super::*;

/// Level ground from one corner to the other.
pub fn plain(from: (f32, f32), to: (f32, f32)) -> Ground {
    let edge = |y| Edge {
        y,
        left: from.0,
        right: to.0,
    };
    Ground::drawn(&[]).trapezoid(Trapezoid {
        plane: 0,
        top: edge(to.1),
        bottom: edge(from.1),
    })
}

fn infos(run: &Run) -> String {
    run.messages(Level::Info).join("\n")
}

// The area search

fn wide_field() -> Map {
    field().ground(plain((-500., -500.), (12_000., 1_500.)))
}

#[test]
fn a_script_ends_a_search_early_and_goes_on_with_it() {
    let folder = Folder::new();
    let script = format!(
        "def run(gw):\n    {LEAVE}
    x = lambda: gw.agents.player().position.x
    assert gw.variant() is None
    assert gw.fight.sweep([(9000, 0)], hunt=False, cover=3000, until=lambda: x() > 3000) == gw.Ended.DONE
    assert 3000 < x() < 3500
    assert gw.move.go_to((1000, 0), until=lambda: x() < 2000) == gw.Ended.DONE
    assert 1500 < x() < 2000
    assert gw.fight.sweep(hunt=False, cover=3000) == gw.Ended.DONE
    print('at the end:', x() > 8000)
    try:
        gw.fight.sweep(until=lambda: {{}}['key'])
    except KeyError:
        print('caught')\n"
    );
    let bot = folder.bot_with(r#", "duration": 5"#, &script.replace("{{}}", "{}"));
    let text = fs::read_to_string(&bot).unwrap();
    fs::write(
        &bot,
        text.replace(r#""duration": 1,"#, "")
            .replace(r#""max_duration": 1,"#, ""),
    )
    .unwrap();
    let run = play_on(&bot, &scenario(wide_field()).start());
    assert_eq!(run.result, Ok(()));
    let infos = infos(&run);
    assert!(
        infos.contains("at the end: True") && infos.contains("caught"),
        "{infos}"
    );
}

#[test]
fn stop_ends_a_search_at_once() {
    let ground = plain((-500., -500.), (30_000., 30_000.));
    let line = "gw.fight.sweep(until=lambda: False)";
    let (run, sim) = play_and_stop(field().ground(ground), &[LEAVE, line]);
    assert_eq!(run.result, Err(Error::Stopped));
    assert!(now(&sim) < ms(20_300), "{:?}", now(&sim));
}

// Elite Tomes. The maps are from GWA2_ID_Maps.au3, and the tome from GWA2_ID_Items.au3

const TOMES: &str = "elite_tomes";
const ZOS_SHIVROS_CHANNEL: MapId = MapId(273);
const BOREAS_SEABED: MapId = MapId(247);
const WARRIOR_TOME: ModelId = ModelId(21791);
/// The last point of the way to the warrior.
const EXPECTED: (f32, f32) = (9_255., -8_512.);
/// Out of sight from there.
const ELSEWHERE: (f32, f32) = (1_500., -8_500.);

fn seabed(fill: impl FnOnce(Map) -> Map) -> Scenario {
    let town = Map::outpost(ZOS_SHIVROS_CHANNEL, at(3_500., 4_000.))
        .ground(plain((2_000., 2_000.), (6_000., 8_000.)))
        .exit(at(3_528., 7_393.), BOREAS_SEABED, at(16_000., -8_770.));
    let area = Map::explorable(BOREAS_SEABED, at(16_000., -8_770.))
        .ground(plain((0., -10_000.), (17_000., -7_500.)));
    let fighter = Character::new()
        .health(5_000)
        .skill(SimSkill::damage(39, 200).recharge(ms(1_000)));
    Scenario::new(town).map(fill(area)).player(fighter)
}

fn boss(place: (f32, f32)) -> Foe {
    let tome = Stuff::new(WARRIOR_TOME);
    Foe::at(place.0, place.1)
        .health(3_000)
        .damage(2)
        .boss()
        .drops(tome)
}

fn tomes(sim: &Sim) -> u32 {
    sim.world(|world| world.carried(WARRIOR_TOME))
}

#[test]
fn the_boss_is_killed_where_he_is_expected_or_found_elsewhere() {
    for place in [EXPECTED, ELSEWHERE] {
        // One group on the way, and one far away
        let foe = |x| Foe::at(x, -8_600.).health(200).damage(2);
        let sim = seabed(|map| map.group(2, foe(13_000.)).foe(boss(place))).start();
        let run = play_on(&bot(TOMES), &sim);
        assert_eq!(run.result, Ok(()));
        assert_eq!(run.messages(Level::Error), [""; 0]);
        assert_eq!((is_dead(&sim), tomes(&sim)), (3, 1), "{place:?}");
        assert!(infos(&run).contains("an elite tome!"));
        assert_eq!(map_of(&sim), ZOS_SHIVROS_CHANNEL);
    }
}

#[test]
fn the_search_ends_as_soon_as_the_boss_is_found_and_not_with_the_map() {
    let sim = seabed(|map| map.foe(boss((9_000., -8_500.)))).start();
    let run = play_on(&bot(TOMES), &sim);
    assert_eq!(run.result, Ok(()));
    let searched = |text: &&str| text.contains("The search is over");
    assert!(!run.messages(Level::Info).iter().any(searched));
    let went_far = |(_, sent): &(_, Command)| matches!(sent, Command::Move(to) if to.x < 7_000.);
    // In the area, not in the outpost
    let far = sim
        .commands()
        .iter()
        .filter(|sent| went_far(sent))
        .filter(|(_, sent)| matches!(sent, Command::Move(to) if to.y < 0.))
        .count();
    assert_eq!(far, 0);
}

#[test]
fn a_boss_of_another_profession_is_not_the_one() {
    let other = boss(EXPECTED).profession(Profession::Monk);
    let right = boss(ELSEWHERE).profession(Profession::Warrior);
    let sim = seabed(|map| map.foe(other.clone()).foe(right)).start();
    let run = play_on(&bot(TOMES), &sim);
    assert_eq!(run.result, Ok(()));
    let bosses = infos(&run);
    assert!(
        bosses.contains("monk\n") && bosses.contains("warrior, going for him"),
        "{bosses}"
    );

    let sim = seabed(|map| map.foe(other)).start();
    let run = play_on(&bot(TOMES), &sim);
    assert!(
        run.error().contains("no boss of this profession"),
        "{run:?}"
    );
}

#[test]
fn a_run_without_the_boss_has_failed() {
    let foe = Foe::at(EXPECTED.0, EXPECTED.1).health(100);
    let sim = seabed(|map| map.foe(foe)).start();
    let run = play_on(&bot(TOMES), &sim);
    assert!(run.error().contains("there is no boss"), "{run:?}");
    assert_eq!(map_of(&sim), ZOS_SHIVROS_CHANNEL);
}

#[test]
fn a_boss_who_cannot_be_killed_is_given_up() {
    // It stays where it is. The search goes on, and finds the other one
    let strong = boss((12_000., -8_600.))
        .speed(0.)
        .health(10_000_000)
        .damage(0);
    let sim = seabed(|map| map.foe(strong).foe(boss(ELSEWHERE))).start();
    let run = play_on(&bot(TOMES), &sim);
    assert_eq!(run.result, Ok(()), "{:#?}", run.said);
    assert_eq!(
        run.messages(Level::Warning)
            .iter()
            .filter(|text| text.contains("looking for another one"))
            .count(),
        1
    );
    assert_eq!((is_dead(&sim), tomes(&sim)), (1, 1));
}

#[test]
fn elite_tomes_end_well_when_they_are_interrupted() {
    let scenario = || seabed(|map| map.foe(boss(ELSEWHERE)));
    let sim = scenario().start();
    assert_eq!(play_on(&bot(TOMES), &sim).result, Ok(()));
    let length = now(&sim);
    let mut wipes = 0;
    for part in 1..6 {
        let moment = length * part / 6;
        let control = Control::new();
        let button = control.clone();
        let sim = scenario().at(moment, move |_| button.stop()).start();
        let run = play_with(&bot(TOMES), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped), "stop at {moment:?}");
        assert!(now(&sim) - moment < ms(1_000), "stop at {moment:?}");

        // Nobody can revive the player, and there is no shrine
        let sim = scenario().at(moment, |world| world.kill_party()).start();
        let run = play_on(&bot(TOMES), &sim);
        if run.result.is_err() {
            wipes += 1;
            assert!(run.error().contains("wiped"), "{moment:?}: {run:?}");
        }
        assert!(now(&sim) - moment < ms(180_000), "wipe at {moment:?}");
        assert_eq!(map_of(&sim), ZOS_SHIVROS_CHANNEL);
    }
    assert!(wipes >= 3, "{wipes}");
}

#[test]
fn the_farm_goes_on_from_the_shrine_as_the_original_does() {
    let sim = seabed(|map| map.shrine(at(16_000., -8_770.)).foe(boss(ELSEWHERE)))
        .at(ms(50_000), |world| world.kill_party())
        .start();
    let run = play_on(&bot(TOMES), &sim);
    assert_eq!(run.result, Ok(()));
    assert_eq!((is_dead(&sim), tomes(&sim)), (2, 1));
}

#[test]
fn each_variant_knows_its_farm() {
    let text = fs::read_to_string(bot(TOMES)).unwrap();
    let script = fs::read_to_string(bot(TOMES).with_extension("py")).unwrap();
    let names = text.split("{\"name\": \"").skip(1);
    let names: Vec<_> = names.filter_map(|rest| rest.split('"').next()).collect();
    assert_eq!(names.len(), 9);
    let folder = Folder::new();
    folder.write("elite_tomes.py", &script);
    // Names of maps and items are only checked when they are used
    let more: Vec<_> = names
        .iter()
        .map(|name| format!("{{\"name\": \"{name}\"}}"))
        .collect();
    let bot = folder.bot_with(
        &format!(", \"variants\": [{}]", more.join(", ")),
        "from elite_tomes import FARMS
\ndef run(gw):
    farm = FARMS[gw.variant()]
    assert not gw.map.is_on(farm.area)
    gw.items.count_carried(gw.variant().upper() + '_ELITETOME')\n",
    );
    for name in names {
        let run = play_variant(&bot, Some(name), &scenario(field()).start(), Control::new());
        assert_eq!(run.result, Ok(()), "{name}");
    }
}

// Buy Materials for Consets

const CONSETS: &str = "utilities/buy_conset_materials";
const EMBARK_BEACH: MapId = MapId(857);
// GWA2_ID_Items.au3
const MATERIALS: [(ModelId, u32); 4] = [
    (ModelId(948), 1_000),
    (ModelId(929), 1_000),
    (ModelId(933), 500),
    (ModelId(921), 500),
];
/// Utils.au3: NPCCoordinatesInTown
const TRADER: (f32, f32) = (-1_850., 875.);
const EMBARK_TRADER: (f32, f32) = (2_997., -2_271.);
/// ConsetBuyer.au3: $EYJA_X, $EYJA_Y
const EYJA: (f32, f32) = (3_339., 616.);

fn towns(price: u32, gold: Gold) -> Scenario {
    let trader = |(x, y)| Npc::at(x, y).material_trader(MATERIALS.map(|(id, _)| (id, price)));
    let north = gw_engine::TradeTown::EyeOfTheNorth.map().unwrap();
    let embark = Map::outpost(EMBARK_BEACH, at(1_950., 500.))
        .ground(plain((0., -4_000.), (5_000., 2_000.)))
        .npc(trader(EMBARK_TRADER))
        .npc(Npc::at(EYJA.0, EYJA.1));
    let north = Map::outpost(north, at(-1_500., 1_000.)).npc(trader(TRADER));
    let backpack = BagIndex::new(1).unwrap();
    Scenario::new(embark)
        .map(north)
        .gold(gold)
        .bag(backpack, 20)
}

fn stack(id: ModelId, count: u32) -> Stuff {
    Stuff::new(id)
        .interaction(Item::BASIC_MATERIAL)
        .stack(count)
}

fn has(sim: &Sim) -> [u32; 4] {
    sim.world(|world| MATERIALS.map(|(id, _)| world.carried(id)))
}

fn gold(sim: &Sim) -> Gold {
    sim.world(|world| world.gold())
}

const RICH: Gold = Gold {
    carried: 0,
    stored: 200_000,
};

#[test]
fn the_materials_come_out_of_the_storage_chest_and_the_rest_is_bought() {
    // The iron in the chest is no multiple of ten
    let iron = stack(MATERIALS[0].0, 93);
    let sim = towns(100, RICH).stores(iron).start();
    let run = play_on(&bot(CONSETS), &sim);
    assert_eq!(run.result, Ok(()));
    assert_eq!(has(&sim), [1_003, 1_000, 500, 500]);
    // 91 + 100 + 50 + 50 times 100. The gold for the crafting is with the character
    let left = Gold {
        carried: 7_500,
        stored: 200_000 - 7_500 - 29_100,
    };
    assert_eq!(gold(&sim), left);
    assert_eq!(map_of(&sim), EMBARK_BEACH);
    let me = sim.world(|world| world.player()).unwrap();
    assert!(me.position.distance_to(at(EYJA.0, EYJA.1)) < 300.);

    // Another run has nothing to do, and is not repeated
    let run = play_on(&bot(CONSETS), &sim);
    assert!(
        matches!(&run.result, Err(Error::Refused(why)) if why.contains("already")),
        "{run:?}"
    );
    assert_eq!(gold(&sim), left);
}

#[test]
fn no_more_than_the_limit_is_spent_whatever_the_price() {
    // 100 times 800 is 80000, so 15 more for dust: 92000
    let sim = towns(800, RICH).start();
    let run = play_on(&bot(CONSETS), &sim);
    assert!(
        matches!(&run.result, Err(Error::Refused(why)) if why.contains("cost more")),
        "{run:?}"
    );
    assert_eq!(has(&sim), [1_000, 150, 0, 0]);
    let Gold { carried, stored } = gold(&sim);
    assert_eq!(carried + stored, 200_000 - 92_000);
}

#[test]
fn with_too_little_gold_that_for_the_crafting_stays() {
    let gold_of_the_user = Gold {
        carried: 500,
        stored: 9_000,
    };
    let sim = towns(100, gold_of_the_user).start();
    let run = play_on(&bot(CONSETS), &sim);
    assert!(matches!(run.result, Err(Error::Refused(_))), "{run:?}");
    // 2000 are for materials
    assert_eq!(has(&sim), [200, 0, 0, 0]);
    let Gold { carried, stored } = gold(&sim);
    assert_eq!((carried, stored), (7_500, 0));
}

#[test]
fn a_lost_purchase_is_not_paid_twice_and_a_silent_trader_is_left_for_the_other_town() {
    let sim = towns(100, RICH).start();
    sim.world(|world| {
        world.lose_next_of(3, |command| matches!(command, Command::AcceptPrice(_)));
    });
    assert_eq!(play_on(&bot(CONSETS), &sim).result, Ok(()));
    let Gold { carried, stored } = gold(&sim);
    assert_eq!(carried + stored, 200_000 - 30_000);

    let sim = towns(100, RICH).start();
    sim.world(|world| {
        world.lose_next_of(8, |command| matches!(command, Command::AskPrice { .. }));
    });
    let run = play_on(&bot(CONSETS), &sim);
    assert_eq!(run.result, Ok(()));
    let silent = |text: &&str| text.contains("names no price");
    assert!(run.messages(Level::Warning).iter().any(silent));
    assert_eq!(has(&sim), [1_000, 1_000, 500, 500]);
}

#[test]
fn without_room_nothing_is_bought() {
    let sim = towns(100, RICH).bag(BagIndex::new(1).unwrap(), 8).start();
    let run = play_on(&bot(CONSETS), &sim);
    assert!(
        matches!(&run.result, Err(Error::Refused(why)) if why.contains("12 free slots")),
        "{run:?}"
    );
    let Gold { carried, stored } = gold(&sim);
    assert_eq!(carried + stored, 200_000);
}

#[test]
fn stop_ends_the_buying_at_once() {
    for moment in [2_000, 20_000, 60_000] {
        let control = Control::new();
        let button = control.clone();
        let sim = towns(100, RICH)
            .at(ms(moment), move |_| button.stop())
            .start();
        let run = play_with(&bot(CONSETS), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped));
        assert!(now(&sim) - ms(moment) < ms(1_000), "{moment}");
    }
}
