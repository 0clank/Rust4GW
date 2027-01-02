//! Outcast Halcyon, on a made-up piece of Boreas Seabed. As in [`super::farms`], it cannot show that the build survives, that
//! the answers of Rion are these, or that real outcasts come and stand together like this.

use super::farms::{at_once, bot, is_dead, play_farm, used};
use super::own_farms_2::ends_well;
use super::*;

// GWA2_ID_Maps.au3, GWA2_ID_Quests.au3 and GWA2_ID_Skills.au3
const CAVALON: MapId = MapId(193);
const ZOS_SHIVROS: MapId = MapId(273);
const BOREAS: MapId = MapId(247);
const PROTECT_THE_HALCYON: QuestId = QuestId(411);
const TAKE: DialogId = DialogId(0x81_9B01);
const TAKE_REWARD: DialogId = DialogId(0x81_9B07);
const ROTTING_FLESH: u32 = 106;
const LACERATE: u32 = 961;
const TOXICITY: u32 = 1472;
const EDGE_OF_EXTINCTION: u32 = 464;
const EBON_ESCAPE: u32 = 2420;
const ASSASSIN: u32 = 2235;
const NECROSIS: u32 = 2103;
const RUN_AS_ONE: u32 = 811;
const UNHOLY_FEAST: SkillId = SkillId(110);
const VENGEFUL_WAS_KHANHEI: SkillId = SkillId(790);

/// Made up: the original only clicks on it.
const BEGIN: DialogId = DialogId(0x85);

/// Eight that stand close to the ship and stay there. The first two hits leave them below a tenth of their health.
fn wave(world: &mut World) {
    for number in 0..8 {
        let outcast = Foe::at(9_700. + 20. * number as f32, -6_600.);
        let outcast = outcast.health(1_000).damage(1).reach(range::SPELLCAST);
        world.add_foe(outcast.drops(Stuff::gold(10)));
    }
}

fn guard() -> Foe {
    Foe::at(10_700., -3_600.).health(300).damage(1)
}

fn lexis() -> Npc {
    let lexis = Npc::at(7_244., -1_439.).model(ModelId(3654));
    lexis.answer(TAKE, |world| world.take_quest(PROTECT_THE_HALCYON))
}

fn rion() -> Npc {
    Npc::at(10_631., -3_441.).model(ModelId(3215))
}

/// Whoever is there says `begin`.
fn begins(waves: &'static [u64]) -> Npc {
    rion().answer(BEGIN, move |world| {
        for after in waves {
            world.after(ms(*after), wave);
        }
    })
}

fn halcyon_with(lexis: Npc, rion: Npc, guards: &[Foe]) -> Scenario {
    let arrive = at(13_800., -10_500.);
    let cavalon = Map::outpost(CAVALON, at(7_400., -2_900.)).npc(lexis);
    let zos = Map::outpost(ZOS_SHIVROS, at(3_800., 5_000.));
    let zos = zos.exit(at(3_478., 7_425.), BOREAS, arrive);
    let boreas = Map::explorable(BOREAS, arrive).npc(rion);
    let boreas = guards.iter().fold(boreas, |map, foe| map.foe(foe.clone()));
    let player = Character::new()
        .professions(Profession::Ranger, Some(Profession::Necromancer))
        .health(9_000)
        .energy(500)
        .damage(0);
    let spirit = |id| {
        let spirit = SimSkill::new(id, Effect::Nothing).summons(0);
        spirit.recharge(ms(30_000))
    };
    Scenario::new(cavalon)
        .map(zos)
        .map(boreas)
        .player(player)
        .knows(
            SimSkill::damage(ROTTING_FLESH, 460)
                .around(range::EARSHOT)
                .activation(ms(3_000)),
        )
        .knows(SimSkill::damage(ASSASSIN, 100).recharge(ms(10_000)))
        .knows(SimSkill::damage(NECROSIS, 50).recharge(ms(2_000)))
        .knows(
            at_once(EBON_ESCAPE)
                .recharge(ms(8_000))
                .range(range::SPIRIT),
        )
        .knows(at_once(RUN_AS_ONE).recharge(ms(25_000)))
        .knows(spirit(LACERATE))
        .knows(spirit(TOXICITY))
        .knows(spirit(EDGE_OF_EXTINCTION))
}

fn halcyon() -> Scenario {
    halcyon_with(lexis(), begins(&[1_000]), &[guard()])
}

fn count(used: &[u32], skill: u32) -> usize {
    used.iter().filter(|id| **id == skill).count()
}

fn answers(sim: &Sim) -> Vec<DialogId> {
    let answered = sim.log().into_iter().filter_map(|entry| match entry.what {
        Happened::Answered { dialog, .. } => Some(dialog),
        _ => None,
    });
    answered.collect()
}

#[test]
fn halcyon_is_defended_and_the_loot_picked_up() {
    // The quest of the last run is still there
    let scenario = halcyon().at(ms(0), |world| world.take_quest(PROTECT_THE_HALCYON));
    let sim = play_farm("outcast_halcyon", scenario);
    assert_eq!(map_of(&sim), CAVALON);
    assert_eq!(
        (is_dead(&sim), answers(&sim)),
        (9, vec![DialogId(0x84), TAKE, BEGIN])
    );
    assert_eq!(sim.world(|world| world.gold().carried), 80);
    let commands = sim.commands();
    let place = |wanted: Command| commands.iter().position(|(_, command)| *command == wanted);
    assert!(place(Command::AbandonQuest(PROTECT_THE_HALCYON)) < place(Command::Dialog(TAKE)));
    // Away from the outcasts while they die
    assert!(place(Command::Move(at(10_577., -4_982.))).is_some());

    let mut used = used(&sim);
    used.retain(|skill| ![RUN_AS_ONE, ASSASSIN, NECROSIS].contains(skill));
    let expected = [
        LACERATE,
        TOXICITY,
        EDGE_OF_EXTINCTION,
        ROTTING_FLESH,
        EBON_ESCAPE,
    ];
    assert_eq!(used[..5], expected);
}

#[test]
fn halcyon_fights_the_next_wave_too() {
    let scenario = halcyon_with(lexis(), begins(&[1_000, 100_000]), &[guard()]);
    let sim = play_farm("outcast_halcyon", scenario);
    assert_eq!(is_dead(&sim), 17);
    assert_eq!(sim.world(|world| world.gold().carried), 160);
}

#[test]
fn halcyon_tells_the_guards_apart() {
    // Who shows no skill gets no Necrosis, and only a ritualist gets Rotting Flesh
    let cases = [
        (None, 300, false),
        (Some(UNHOLY_FEAST), 700, false),
        (Some(VENGEFUL_WAS_KHANHEI), 700, true),
    ];
    for (skill, health, rots) in cases {
        let guard = skill.into_iter().fold(guard().health(health), Foe::uses);
        let scenario = halcyon_with(lexis(), begins(&[1_000]), &[guard]);
        let used = used(&play_farm("outcast_halcyon", scenario));
        let first_spirit = used.iter().position(|id| *id == LACERATE).unwrap();
        let before = &used[..first_spirit];
        assert_eq!(count(before, NECROSIS) > 0, skill.is_some(), "{before:?}");
        assert_eq!(count(before, ROTTING_FLESH) > 0, rots, "{before:?}");
    }
}

#[test]
fn halcyon_never_takes_the_reward_and_gives_the_answer_that_is_offered() {
    let offers =
        || begins(&[1_000]).answer(TAKE_REWARD, |world| world.end_quest(PROTECT_THE_HALCYON));
    let sim = play_farm(
        "outcast_halcyon",
        halcyon_with(lexis(), offers(), &[guard()]),
    );
    assert_eq!(answers(&sim).last(), Some(&BEGIN));
}

#[test]
fn halcyon_fails_with_the_reason() {
    let quiet = || rion().answer(BEGIN, |_| {});
    let nothing = Npc::at(7_244., -1_439.).model(ModelId(3654));
    for (lexis, rion, guards, why) in [
        (nothing, quiet(), vec![guard()], "could not take the quest"),
        (lexis(), quiet(), vec![], "there are no guards around Rion"),
        (
            lexis(),
            quiet(),
            vec![guard().health(900_000)],
            "the guards of Rion still live",
        ),
        (lexis(), rion(), vec![guard()], "Rion offers no answer"),
        (lexis(), quiet(), vec![guard()], "no outcasts came"),
    ] {
        let sim = halcyon_with(lexis, rion, &guards).start();
        let run = play_on(&bot("outcast_halcyon"), &sim);
        assert!(run.error().contains(why), "{}", run.error());
        assert_eq!(map_of(&sim), CAVALON);
    }
}

#[test]
fn halcyon_fails_when_the_outcasts_do_not_die() {
    // Nothing hurts them. The loop of the original for this has no end
    let scenario = halcyon().at(ms(0), |world| {
        world.lose_next_of(
            u32::MAX,
            |command| matches!(command, Command::UseSkill { slot, .. } if slot.number() == 1),
        );
    });
    let sim = scenario.start();
    let run = play_on(&bot("outcast_halcyon"), &sim);
    assert!(run.result.is_err());
    assert!(now(&sim) < ms(41 * 60_000), "{:?}", now(&sim));
    assert_eq!(map_of(&sim), CAVALON);
}

#[test]
fn halcyon_ends_well_when_it_is_interrupted() {
    ends_well(
        "outcast_halcyon",
        CAVALON,
        halcyon,
        &[0.2, 0.35, 0.5, 0.6, 0.7, 0.94],
    );
}

#[test]
fn offers_are_only_known_after_asking_for_them() {
    let field = || scenario(field().npc(Npc::at(300., 0.).answer(BEGIN, |_| {}).text(BEGIN, "Go")));
    let folder = Folder::new();
    let run = play_on(&folder.bot(&["gw.npc.offers()"]), &field().start());
    assert!(run.error().contains("watch_dialogs"), "{}", run.error());

    let lines = [
        LEAVE,
        "gw.npc.watch_dialogs(); gw.sleep(1)",
        "print(gw.npc.offers())",
        "gw.npc.talk((300, 0))",
        "print(gw.npc.offers())",
        "gw.npc.answer([0x85])",
        "print(gw.npc.offers())",
        "gw.npc.talk((300, 0), dialogs=['go'])",
        "print(gw.npc.offers())",
    ];
    let run = play_on(&folder.bot(&lines), &field().start());
    assert_eq!(run.result, Ok(()));
    let infos = run.messages(Level::Info);
    let offers: Vec<_> = infos.iter().filter(|text| text.starts_with('[')).collect();
    assert_eq!(offers, [&"[]", &"[(133, 'Go')]", &"[]", &"[]"]);
}
