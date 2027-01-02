//! Death penalty, morale and experience, with the numbers of the wiki and of recorded runs.

#![allow(clippy::unwrap_used)]

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

fn field() -> Map {
    Map::explorable(MapId(1), Position::new(0.0, 0.0))
}

/// Level 20 with 480 health of its own, 95 from equipment, and 20 of its 50 energy without equipment. It does nothing.
fn somebody() -> Character {
    let fighter = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
    Character::new().health(575).energy(50).fighter(fighter)
}

fn hero(place: u8) -> Member {
    Member::Hero(HeroIndex::new(place).unwrap())
}

fn wait(sim: &Sim, milliseconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.sleep(ms(milliseconds)).unwrap();
}

fn morale(sim: &Sim, of: Member) -> i32 {
    sim.morale(of).unwrap()
}

/// The most health and energy of the player.
fn most(sim: &Sim) -> (u32, u32) {
    let player = sim.world(|world| world.player().unwrap());
    (player.max_health, player.max_energy)
}

/// Asleep and with 1 health, this far away.
fn weak(x: f32, level: u32) -> Foe {
    Foe::at(x, 0.0)
        .notices(0.0)
        .health(1)
        .fighter(Fighter::new(level))
}

fn kill_foes(sim: &Sim) {
    sim.world(|world| {
        for foe in world.foes() {
            world.kill(foe.id);
        }
    });
    wait(sim, 2_000);
}

/// Recorded: a player with 804 of which 200 were lent, at 6% (29 of 480), had 532 at 9% penalty.
#[test]
fn morale_changes_only_what_does_not_come_from_equipment() {
    let sim = Scenario::new(field()).player(somebody()).start();
    // 480 and 20 times the percent, to the nearest
    for (percent, health, energy) in [
        (2, 585, 50),
        (6, 604, 51),
        (10, 623, 52),
        (-9, 532, 48),
        (-15, 503, 47),
        (-60, 287, 38),
        (0, 575, 50),
    ] {
        sim.world(|world| world.set_morale(Member::Player, percent));
        assert_eq!(most(&sim), (health, energy), "{percent}%");
    }
}

/// An elementalist with 16 Energy Storage: 10% of 68 is 7.
#[test]
fn morale_counts_stored_energy_too() {
    let fighter = Fighter::new(20).stored_energy(48);
    let sim = Scenario::new(field())
        .player(somebody().energy(98).fighter(fighter))
        .start();
    sim.world(|world| world.set_morale(Member::Player, 10));
    assert_eq!(most(&sim).1, 105);
}

/// 60% of 480 is more than somebody with superior runes has.
#[test]
fn a_death_penalty_always_leaves_1_and_nothing_is_lost_after_it() {
    let sim = Scenario::new(field())
        .player(somebody().health(255))
        .start();
    sim.world(|world| world.set_morale(Member::Player, -60));
    assert_eq!(most(&sim).0, 1);
    sim.world(|world| world.set_morale(Member::Player, 0));
    assert_eq!(most(&sim).0, 255);
}

#[test]
fn each_death_costs_15_but_not_within_14_seconds_after_a_resurrection() {
    let shrine = Position::new(100.0, 0.0);
    let sim = Scenario::new(field().shrine(shrine))
        .player(somebody())
        .start();
    let die_and_come_back = |after: u64| {
        wait(&sim, after);
        sim.world(|world| world.kill_player());
        let is_dead = || sim.world(|world| world.player().unwrap().is_dead());
        wait(&sim, 2_000);
        assert!(is_dead());
        for _ in 0..600 {
            if !is_dead() {
                return morale(&sim, Member::Player);
            }
            wait(&sim, 100);
        }
        panic!("nobody came back");
    };
    assert_eq!(die_and_come_back(0), -15);
    assert_eq!(die_and_come_back(13_000), -15);
    assert_eq!(die_and_come_back(15_000), -30);
    assert_eq!(die_and_come_back(15_000), -45);
    assert_eq!(die_and_come_back(15_000), -60);
    assert_eq!(die_and_come_back(15_000), -60);
}

#[test]
fn the_dead_have_no_energy_and_no_adrenaline() {
    let shout = SimSkill::new(1, Effect::Nothing).adrenaline(100);
    let sim = Scenario::new(field().foe(Foe::at(100.0, 0.0).health(100_000).damage(1)))
        .player(somebody().skill(shout))
        .start();
    wait(&sim, 5_000);
    let gained = |sim: &Sim| sim.skillbar(Member::Player).unwrap().slots[0].adrenaline;
    assert!(gained(&sim) > 0);
    sim.world(|world| world.kill_player());
    wait(&sim, 5_000);
    assert_eq!(gained(&sim), 0);
    assert_eq!(sim.world(|world| world.player().unwrap().energy), 0.0);
}

/// Two at level 20 share 136 for level 22, half as much again for the player in hard mode: 102 and 68.
#[test]
fn experience_takes_off_the_penalty_and_heroes_get_no_more_in_hard_mode() {
    let foes = (0..3).fold(field(), |map, _| map.foe(weak(500.0, 22)));
    let sim = Scenario::new(foes)
        .hard_mode()
        .player(somebody())
        .hero(HeroId(1), somebody())
        .start();
    sim.world(|world| {
        world.set_morale(Member::Player, -10);
        world.set_morale(hero(1), -10);
    });
    kill_foes(&sim);
    // 306 and 204, and 75 for each percent
    assert_eq!(morale(&sim, Member::Player), -6);
    assert_eq!(morale(&sim, hero(1)), -8);
    assert_eq!(sim.experience().unwrap(), 306);
    // What is left counts later: 6 and 69 are 75
    sim.world(|world| world.gain_experience(69));
    assert_eq!(morale(&sim, Member::Player), -5);
}

#[test]
fn experience_gives_no_morale_above_0() {
    let sim = Scenario::new(field()).player(somebody()).start();
    sim.world(|world| {
        world.set_morale(Member::Player, -2);
        world.gain_experience(7_500);
    });
    assert_eq!(morale(&sim, Member::Player), 0);
    sim.world(|world| {
        world.set_morale(Member::Player, 4);
        world.gain_experience(7_500);
    });
    assert_eq!(morale(&sim, Member::Player), 4);
}

/// 100 for the same level, and a dead hero or one far away takes no part of it.
#[test]
fn only_the_living_who_are_near_share_experience() {
    let start = |foe: f32| {
        let map = field().foe(weak(foe, 20));
        let sim = Scenario::new(map)
            .player(somebody())
            .hero(HeroId(1), somebody())
            .start();
        sim.world(|world| world.set_morale(hero(1), -10));
        sim
    };
    let sim = start(1_000.0);
    kill_foes(&sim);
    assert_eq!(sim.experience().unwrap(), 50);

    let sim = start(1_000.0);
    let id = sim.party().unwrap().heroes[0].agent.unwrap();
    sim.world(|world| world.kill(id));
    wait(&sim, 2_000);
    kill_foes(&sim);
    assert_eq!(sim.experience().unwrap(), 100);

    let sim = start(3_000.0);
    kill_foes(&sim);
    assert_eq!(sim.experience().unwrap(), 0);
}

#[test]
fn a_penalty_stays_on_the_next_area_and_ends_in_an_outpost() {
    let next = Map::explorable(MapId(2), Position::new(0.0, 0.0));
    let town = Map::outpost(MapId(3), Position::new(0.0, 0.0));
    let first = field().exit(
        Position::new(1_000.0, 0.0),
        MapId(2),
        Position::new(0.0, 0.0),
    );
    let sim = Scenario::new(first)
        .map(next)
        .map(town)
        .player(somebody())
        .start();
    sim.world(|world| world.set_morale(Member::Player, -15));
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let go = |command: Command| {
        session.send(command).unwrap();
        session.sleep(ms(20_000)).unwrap();
    };
    go(Command::Move(Position::new(1_000.0, 0.0)));
    assert_eq!(sim.map().unwrap().id, MapId(2));
    assert_eq!(morale(&sim, Member::Player), -15);
    assert_eq!(most(&sim).0, 503);
    go(Command::Travel {
        map: MapId(3),
        region: District::English.region(),
        number: 0,
        language: District::English.language(),
    });
    assert_eq!(sim.map().unwrap().id, MapId(3));
    assert_eq!(morale(&sim, Member::Player), 0);
    assert_eq!(most(&sim).0, 575);
}

/// Vengeance: whoever has it on dies in any case, and pays nothing for it.
#[test]
fn a_death_at_the_end_of_a_skill_costs_nothing_and_the_next_one_does() {
    let doom = Deed::new(Does::Destroy, To::Holder);
    let stay = Stay::new(ms(3_000)).on(When::Ends, doom);
    let skill = SimSkill::new(1, Effect::Nothing).activation(ms(500)).does(
        SkillKind::Enchantment,
        Aim::Own,
        [Deed::new(Does::Leaves(stay), To::Own)],
    );
    let shrine = Position::new(100.0, 0.0);
    let start = || {
        let sim = Scenario::new(field().shrine(shrine))
            .player(somebody().skill(skill.clone()))
            .start();
        let slot = SkillSlot::new(1).unwrap();
        Session::new(&sim, Control::new(), 1, |_| {})
            .send(Command::UseSkill { slot, target: None })
            .unwrap();
        sim
    };
    let is_dead = |sim: &Sim| sim.world(|world| world.player().unwrap().is_dead());

    let sim = start();
    wait(&sim, 6_000);
    assert!(is_dead(&sim));
    assert_eq!(morale(&sim, Member::Player), 0);
    wait(&sim, 30_000);
    assert!(!is_dead(&sim));
    sim.world(|world| world.kill_player());
    wait(&sim, 2_000);
    assert_eq!(morale(&sim, Member::Player), -15);

    // Killed while it is on
    let sim = start();
    wait(&sim, 1_500);
    sim.world(|world| world.kill_player());
    wait(&sim, 1_000);
    assert!(is_dead(&sim));
    assert_eq!(morale(&sim, Member::Player), 0);
}

/// Far away from the party, but near enough to see items and share experience.
#[test]
fn a_foe_that_others_killed_gives_no_experience_and_no_items() {
    let start = |camp_against: u32| {
        let gold = Stuff::new(ModelId(2_511)).stack(10);
        let victim = Foe::at(1_300.0, 0.0)
            .notices(0.0)
            .health(100)
            .damage(0)
            .fighter(Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750)))
            .camp(3, [])
            .drops(gold);
        let strong = Foe::at(1_400.0, 0.0)
            .health(1_000_000)
            .notices(200.0)
            .fighter(Fighter::new(20).weapon((50, 50), DamageKind::Physical, ms(1_750)))
            .camp(2, [camp_against]);
        let sim = Scenario::new(field().foe(victim).foe(strong))
            .player(somebody())
            .start();
        let id = sim.world(|world| world.foes()[0].id);
        wait(&sim, 30_000);
        let found = |sim: &Sim| {
            let agents = sim.agents().unwrap();
            agents.iter().any(|it| it.kind == AgentKind::Item)
        };
        let died = |sim: &Sim| sim.log().iter().any(|it| it.what == Happened::Died(id));
        (died(&sim), found(&sim), sim.experience().unwrap(), sim, id)
    };
    let (died, found, experience, ..) = start(3);
    assert!(died);
    assert!(!found);
    assert_eq!(experience, 0);

    // The same foe gives both if nobody but the party kills it
    let (died, _, _, sim, id) = start(4);
    assert!(!died);
    sim.world(|world| world.kill(id));
    wait(&sim, 2_000);
    let agents = sim.agents().unwrap();
    assert!(agents.iter().any(|it| it.kind == AgentKind::Item));
    assert_eq!(sim.experience().unwrap(), 100);
}

/// https://wiki.guildwars.com/wiki/Blessing_of_the_Luxons
#[test]
fn a_blessing_gives_faction_points_for_each_foe_from_level_20_on() {
    let most = 10_000;
    let factions = |luxon| Factions {
        luxon,
        luxon_max: most,
        kurzick_max: most,
        ..Factions::default()
    };
    // Blessing of the Luxons in hard mode and in normal mode
    for (is_hard, blessing, each, boss) in [(true, 1_946, 20, 250), (false, 1_947, 10, 125)] {
        let foes = (0..15).map(|number| weak(3_000.0 + 10.0 * number as f32, 20));
        let boss_at = |x| weak(x, 24).boss();
        let map = foes.fold(field(), Map::foe);
        let scenario = Scenario::new(map.foe(weak(3_000.0, 19)).foe(boss_at(3_200.0)));
        let scenario = scenario.player(somebody()).factions(factions(100));
        let sim = match is_hard {
            true => scenario.hard_mode().start(),
            false => scenario.start(),
        };
        let luxon = |sim: &Sim| sim.factions().unwrap().luxon;
        let first = sim.world(|world| world.foes()[0].id);
        sim.world(|world| world.kill(first));
        wait(&sim, 2_000);
        assert_eq!(luxon(&sim), 100, "without a blessing");
        sim.world(|world| world.give_effect(SkillId(blessing), ms(600_000)));
        // The boss is the 16th one
        kill_foes(&sim);
        assert_eq!(luxon(&sim), 100 + 14 * each + boss);
        assert_eq!(sim.factions().unwrap().kurzick, 0);
    }
    // Two before the boss are too few for all of it
    let foes = [
        weak(3_000.0, 20),
        weak(3_010.0, 20),
        weak(3_020.0, 24).boss(),
    ];
    let sim = Scenario::new(foes.into_iter().fold(field(), Map::foe))
        .player(somebody())
        .factions(factions(9_960))
        .start();
    sim.world(|world| world.give_effect(SkillId(1_947), ms(600_000)));
    sim.world(|world| {
        let first = world.foes()[0].id;
        world.kill(first);
    });
    wait(&sim, 2_000);
    assert_eq!(sim.factions().unwrap().luxon, 9_970);
    kill_foes(&sim);
    // 10 more, and 30 for the boss, but no more than the most
    assert_eq!(sim.factions().unwrap().luxon, most);
}
