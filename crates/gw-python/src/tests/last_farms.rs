//! The farms that were unfinished or not proven in the original, each on a made-up piece of its area. As in [`super::farms`],
//! they cannot show that the build survives, or that real foes behave like this.

use super::farms::{Area, at_once, bot, is_dead, play_farm, upkept, used};
use super::own_farms_2::ends_well;
use super::*;

/// When a skill was used.
fn uses(sim: &Sim, id: u32) -> Vec<std::time::Duration> {
    let used = sim.log().into_iter().filter_map(|entry| match entry.what {
        Happened::SkillUsed { skill, .. } if skill.0 == id => Some(entry.at),
        _ => None,
    });
    used.collect()
}

// Feathers with an assassin. The maps, skills and models are from GWA2_ID_Maps.au3, GWA2_ID_Skills.au3 and FeathersSin.au3

const SEITUNG_HARBOR: MapId = MapId(250);
const ONSLAUGHT: u32 = 1754;
const SHROUD_OF_DISTRESS: u32 = 1031;
const WAY_OF_PERFECTION: u32 = 1028;
const EREMITES_ATTACK: u32 = 1485;
const CHILLING_VICTORY: u32 = 1539;

/// Groups near three of the places. How long skills last is made up.
fn sensali_with(count: u32, player: Character) -> Scenario {
    let area = Area {
        outpost: (SEITUNG_HARBOR, at(17_300., 16_500.)),
        out: at(16_800., 17_550.),
        area: (MapId(196), at(10_300., -13_000.)),
        back: at(10_970., -13_360.),
    };
    let sensali = |x, y, model| {
        let sensali = Foe::at(x, y).model(ModelId(model)).damage(2);
        sensali.drops(Stuff::gold(10))
    };
    let attack = |id| {
        let attack = SimSkill::damage(id, 100);
        attack.around(range::AREA).range(range::ADJACENT)
    };
    area.scenario(|map| match count {
        0 => map,
        count => map
            .group(count, sensali(-472., -4_342., 3995))
            .group(count, sensali(-5_042., -6_638., 3997))
            .group(count, sensali(-12_500., 4_000., 3999)),
    })
    .player(player.professions(Profession::Assassin, Some(Profession::Dervish)))
    .knows(attack(EREMITES_ATTACK))
    // It has no recharge. While a skill recharges, it gains no adrenaline
    .knows(attack(CHILLING_VICTORY).adrenaline(100).recharge(ms(0)))
    .knows(upkept(ONSLAUGHT, 12, 10))
    .knows(upkept(SHROUD_OF_DISTRESS, 60, 45))
    .knows(upkept(WAY_OF_PERFECTION, 60, 30))
}

fn assassin(energy: u32) -> Character {
    Character::new().health(3_000).energy(energy).damage(60)
}

fn sensali() -> Scenario {
    sensali_with(3, assassin(200))
}

#[test]
fn both_feathers_with_an_assassin_kill_every_group() {
    for name in ["feathers_sin", "feathers_sin_fast"] {
        let sim = play_farm(name, sensali());
        assert_eq!(map_of(&sim), SEITUNG_HARBOR);
        let state = sim.world(|world| (world.gold().carried, world.weapon_set()));
        assert_eq!((is_dead(&sim), state), (9, (90, WeaponSet::new(4))));

        // Onslaught to run faster, and the defense only from the first fight on
        let used = used(&sim);
        assert_eq!(used[..2], [ONSLAUGHT; 2]);
        let first_defense = uses(&sim, SHROUD_OF_DISTRESS)[0];
        assert!(first_defense < uses(&sim, EREMITES_ATTACK)[0]);
        assert!(!uses(&sim, CHILLING_VICTORY).is_empty());
        // Then without a gap, also on the way
        for pair in uses(&sim, WAY_OF_PERFECTION).windows(2) {
            let pause = pair[1] - pair[0];
            assert!(
                pause < ms(60_000) && pause > ms(54_000),
                "{name}: {pause:?}"
            );
        }
    }
}

/// The first fight takes all energy, and it only comes back slowly.
fn long_fights() -> Scenario {
    sensali_with(3, assassin(55).damage(10))
}

#[test]
fn feathers_sin_rests_until_it_has_energy_or_sensali_come_and_the_fast_one_does_not() {
    // Both do the same up to the first rest
    let fast = play_farm("feathers_sin_fast", long_fights()).commands();
    let slow = play_farm("feathers_sin", long_fights()).commands();
    let pairs = fast.iter().zip(&slow);
    let (fast, slow) = pairs
        .into_iter()
        .find(|(fast, slow)| slow.0 - fast.0 > ms(100))
        .unwrap();
    let (began, rest) = (fast.0, slow.0 - fast.0);
    assert!(rest > ms(3_000) && rest < ms(31_000), "{rest:?}");

    let comes = |world: &mut World| {
        let me = world.player().unwrap().position;
        world.add_foe(Foe::at(me.x + 1_100., me.y).model(ModelId(3995)));
    };
    let moment = began + ms(1_000);
    let sim = play_farm("feathers_sin", long_fights().at(moment, comes));
    let commands = sim.commands();
    let next = commands.iter().find(|(at, _)| *at > moment).unwrap().0;
    assert!(next < moment + ms(1_000), "{next:?} after {moment:?}");
    assert_eq!(is_dead(&sim), 10);
}

#[test]
fn feathers_with_an_assassin_fail_without_sensali_or_when_they_do_not_die() {
    let tireless = assassin(200).health(90_000).damage(0);
    for (count, player, why) in [
        (0, assassin(200), "there are no sensali"),
        (3, tireless, "the time is over"),
    ] {
        let mut scenario = sensali_with(count, player);
        if count > 0 {
            // So nothing hurts them
            scenario = scenario.at(ms(0), |world| {
                world.lose_next_of(u32::MAX, |command| {
                    matches!(command, Command::UseSkill { .. })
                });
            });
        }
        let sim = scenario.start();
        let run = play_on(&bot("feathers_sin"), &sim);
        assert!(run.error().contains(why), "{}", run.error());
        assert_eq!(map_of(&sim), SEITUNG_HARBOR);
    }
}

#[test]
fn feathers_with_an_assassin_end_well_when_they_are_interrupted() {
    let parts = [0.15, 0.3, 0.6, 0.9];
    ends_well("feathers_sin", SEITUNG_HARBOR, sensali, &parts);
    ends_well("feathers_sin_fast", SEITUNG_HARBOR, sensali, &[0.3, 0.6]);
}

// Brightclaw and Wingstorm. The skills are those of their builds, from GWA2_ID_Skills.au3

const PAINFUL_BOND: u32 = 1237;
const SIGNET_OF_SPIRITS: u32 = 1239;
const BLOODSONG: u32 = 1253;
const SHADOWSONG: u32 = 871;
const PAIN: u32 = 1247;
const VAMPIRISM: u32 = 2110;
const DARK_ESCAPE: u32 = 1037;
const PAIN_INVERTER: u32 = 2418;
const MORGAHN: HeroId = HeroId(11);

/// Both hexes hurt him here, as the spirits do nothing.
fn spirit_caller(scenario: Scenario) -> Scenario {
    let player = Character::new()
        .professions(Profession::Assassin, Some(Profession::Ritualist))
        .health(3_000)
        .energy(300)
        .reach(range::LONGBOW);
    let mut scenario = scenario
        .player(player)
        .knows(SimSkill::damage(PAINFUL_BOND, 100).energy(15).hexes())
        .knows(SimSkill::damage(PAIN_INVERTER, 100).energy(10).hexes());
    for id in [SIGNET_OF_SPIRITS, BLOODSONG, SHADOWSONG, PAIN, VAMPIRISM] {
        scenario = scenario.knows(SimSkill::new(id, Effect::Nothing).summons());
    }
    scenario
}

// Brightclaw

const JADE_FLATS: MapId = MapId(390);
const MELANDRUS_HOPE: MapId = MapId(201);

fn brightclaw() -> Foe {
    let brightclaw = Foe::at(2_600., 18_500.).model(ModelId(2038)).boss();
    brightclaw.health(900).damage(2).drops(Stuff::gold(100))
}

fn melandrus_hope(foes: &[Foe]) -> Scenario {
    let arrive = at(14_700., 21_000.);
    let town = Map::outpost(JADE_FLATS, at(-3_800., -9_400.)).exit(
        at(-7_200., -10_600.),
        MELANDRUS_HOPE,
        arrive,
    );
    let hope = Map::explorable(MELANDRUS_HOPE, arrive);
    let hope = foes.iter().fold(hope, |map, foe| map.foe(foe.clone()));
    let morgahn = Character::new().professions(Profession::Paragon, None);
    spirit_caller(Scenario::new(town).map(hope)).available(MORGAHN, morgahn)
}

#[test]
fn brightclaw_is_pulled_to_the_nest_and_killed_between_spirits() {
    let sim = play_farm("brightclaw", melandrus_hope(&[brightclaw()]));
    assert_eq!(map_of(&sim), JADE_FLATS);
    let state = sim.world(|world| (world.gold().carried, world.weapon_set()));
    assert_eq!((is_dead(&sim), state), (1, (100, WeaponSet::new(4))));

    let used = used(&sim);
    let spirits = [
        SIGNET_OF_SPIRITS,
        BLOODSONG,
        SHADOWSONG,
        PAIN,
        VAMPIRISM,
        PAINFUL_BOND,
        PAIN_INVERTER,
    ];
    let first = used.iter().position(|id| *id == SIGNET_OF_SPIRITS).unwrap();
    assert_eq!(used[first..first + 7], spirits);
    assert_eq!(used.last(), Some(&DARK_ESCAPE));
    // Again and again, and the hero helps on the way
    assert!(uses(&sim, PAINFUL_BOND).len() > 2);
    let shouts: Vec<_> = sim
        .commands()
        .into_iter()
        .filter_map(|(_, command)| match command {
            Command::UseHeroSkill { slot, .. } => Some(slot.number()),
            _ => None,
        })
        .collect();
    assert_eq!(shouts, [1, 2, 2]);

    // The arrow comes from the pull spot, and the player is in the nest when he calls the spirits
    let commands = sim.commands();
    let shot = commands
        .iter()
        .position(|(_, command)| matches!(command, Command::Attack { .. }));
    let after = &commands[shot.unwrap()..];
    let next = after
        .iter()
        .find(|(_, command)| matches!(command, Command::Move(_)));
    assert_eq!(
        next.map(|(_, command)| command),
        Some(&Command::Move(at(3_115., 18_499.)))
    );
}

#[test]
fn brightclaw_is_not_pulled_when_he_comes_by_himself() {
    let far = brightclaw().notices(5_000.);
    let sim = play_farm("brightclaw", melandrus_hope(&[far]));
    assert_eq!(is_dead(&sim), 1);
    let commands = sim.commands();
    let first = |wanted: fn(&Command) -> bool| {
        let found = commands.iter().find(|(_, command)| wanted(command));
        found.unwrap().0
    };
    let attacks = first(|command| matches!(command, Command::Attack { .. }));
    assert!(attacks > uses(&sim, SIGNET_OF_SPIRITS)[0]);
}

#[test]
fn brightclaw_fails_without_him_and_when_he_does_not_die() {
    // Someone else there is left alone
    let other = Foe::at(2_600., 18_500.).model(ModelId(1)).notices(-1.);
    for (foe, why) in [
        (other, "Brightclaw is not there"),
        (brightclaw().health(900_000), "Brightclaw still lives"),
    ] {
        let sim = melandrus_hope(&[foe]).start();
        let run = play_on(&bot("brightclaw"), &sim);
        assert!(run.error().contains(why), "{}", run.error());
        assert_eq!((map_of(&sim), is_dead(&sim)), (JADE_FLATS, 0));
    }
}

#[test]
fn brightclaw_ends_well_when_it_is_interrupted() {
    let scenario = || melandrus_hope(&[brightclaw()]);
    ends_well("brightclaw", JADE_FLATS, scenario, &[0.4, 0.65, 0.8, 0.9]);
}

// Wingstorm

const ETERNAL_GROVE: MapId = MapId(222);
const DRAZACH_THICKET: MapId = MapId(195);
const SPIRIT_WALK: u32 = 1040;
const SHADOW_SANCTUARY: u32 = 2091;

fn wingstorm() -> Foe {
    // Those who fly do not mind the spirits, and he follows the player
    let wingstorm = Foe::at(-6_600., -8_800.).model(ModelId(3714)).boss();
    wingstorm.health(400).damage(2).drops(Stuff::gold(100))
}

/// When the two groups are dead. Heroes here do not fight that far away from the player.
const CLEARED: std::time::Duration = std::time::Duration::from_secs(120);

fn moves(sim: &Sim) -> Vec<Position> {
    let commands = sim.commands().into_iter();
    let moves = commands.filter_map(|(_, command)| match command {
        Command::Move(to) => Some(to),
        _ => None,
    });
    moves.collect()
}

/// Two groups beside the place where the heroes are sent.
fn thicket(boss: Option<Foe>, clears: bool) -> Scenario {
    let arrive = at(-3_800., -16_300.);
    let town = Map::outpost(ETERNAL_GROVE, at(-4_000., 13_300.)).exit(
        at(-6_400., 14_500.),
        DRAZACH_THICKET,
        arrive,
    );
    let group = |x, y| Foe::at(x, y).damage(1);
    let thicket = Map::explorable(DRAZACH_THICKET, arrive)
        .group(3, group(-4_600., -10_600.))
        .group(3, group(-5_300., -11_300.));
    let thicket = boss.into_iter().fold(thicket, Map::foe);
    let mut scenario = spirit_caller(Scenario::new(town).map(thicket))
        .knows(at_once(SPIRIT_WALK).jumps().recharge(ms(15_000)))
        .knows(at_once(SHADOW_SANCTUARY).recharge(ms(10_000)));
    let heroes = [
        (MORGAHN, Profession::Paragon),
        (HeroId(4), Profession::Necromancer),
        (HeroId(14), Profession::Necromancer),
        (HeroId(7), Profession::Monk),
        (HeroId(1), Profession::Mesmer),
        (HeroId(15), Profession::Mesmer),
        (HeroId(24), Profession::Mesmer),
    ];
    for (id, profession) in heroes {
        let hero = Character::new().professions(profession, None);
        scenario = scenario.available(id, hero);
    }
    let clear = |world: &mut World| {
        for foe in world.foes() {
            if foe.model != ModelId(3714) {
                world.kill(foe.id);
            }
        }
    };
    match clears {
        true => scenario.at(CLEARED, clear),
        false => scenario,
    }
}

#[test]
fn wingstorm_is_killed_from_behind_the_spirits_after_the_heroes_have_cleared_the_way() {
    let sim = play_farm("wingstorm", thicket(Some(wingstorm()), true));
    assert_eq!(map_of(&sim), ETERNAL_GROVE);
    let state = sim.world(|world| (world.gold().carried, world.weapon_set()));
    assert_eq!((is_dead(&sim), state), (7, (100, WeaponSet::new(3))));

    let commands = sim.commands().into_iter();
    let flags: Vec<_> = commands
        .filter_map(|(time, command)| match command {
            Command::FlagParty(Some(at)) => Some((at, time > CLEARED)),
            _ => None,
        })
        .collect();
    let expected = [
        (at(-5_330., -10_520.), false),
        (at(-3_904., -16_110.), true),
    ];
    assert_eq!(flags, expected);

    // Back to a spirit as soon as he has the hex, and further away
    let own = used(&sim);
    let first = own.iter().position(|id| *id == BLOODSONG).unwrap();
    let expected = [
        BLOODSONG,
        VAMPIRISM,
        PAIN,
        SIGNET_OF_SPIRITS,
        SHADOWSONG,
        PAINFUL_BOND,
        SPIRIT_WALK,
        SHADOW_SANCTUARY,
    ];
    assert_eq!(own[first..first + 8], expected);
    // 1300 away from the spirit where the player is then, straight away from Wingstorm
    let away = at(-4_751., -10_799.);
    let is_there = |to: &Position| to.distance_to(away) < 30.;
    assert!(moves(&sim).iter().any(is_there), "{:?}", moves(&sim));
    assert!(uses(&sim, SHADOW_SANCTUARY).len() >= 2);
}

#[test]
fn wingstorm_fails_without_him_or_when_somebody_does_not_die() {
    for (boss, clears, why) in [
        (None, true, "Wingstorm is not there"),
        (Some(wingstorm()), false, "did not clear the way"),
        (
            Some(wingstorm().health(900_000)),
            true,
            "Wingstorm still lives",
        ),
    ] {
        let sim = thicket(boss, clears).start();
        let run = play_on(&bot("wingstorm"), &sim);
        assert!(run.error().contains(why), "{}", run.error());
        assert_eq!(map_of(&sim), ETERNAL_GROVE);
    }
}

#[test]
fn wingstorm_ends_well_when_it_is_interrupted() {
    let scenario = || thicket(Some(wingstorm()), true);
    ends_well("wingstorm", ETERNAL_GROVE, scenario, &[0.3, 0.5, 0.75, 0.9]);
}
