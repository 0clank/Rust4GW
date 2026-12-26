//! What only single missions, mounts and disguises do. All numbers are worked out by hand from the rules of the wiki.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const LONG: Duration = Duration::from_secs(600);
const START: Position = Position::new(0.0, 0.0);
const LAVA: u32 = 2025;
const STAND_UP: u32 = 2343;

/// Its attacks hit, but take nothing.
fn unarmed() -> Fighter {
    Fighter::new(20)
        .weapon((0, 0), DamageKind::Physical, ms(1_750))
        .armor(60)
}

/// It strikes a character with 60 armor for so much.
fn armed(points: u32) -> Fighter {
    unarmed().weapon((points, points), DamageKind::Physical, ms(1_750))
}

fn skill(id: u32, aim: Aim, deed: Deed) -> SimSkill {
    SimSkill::new(id, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(250))
        .recharge(ms(0))
        .energy(0)
        .does(SkillKind::Other, aim, [deed])
}

fn at_foe(id: u32, does: Does) -> SimSkill {
    skill(id, Aim::Foe, Deed::new(does, To::Target))
}

fn for_self(id: u32, does: Does) -> SimSkill {
    skill(id, Aim::Own, Deed::new(does, To::Own))
}

fn damage(points: u32) -> Does {
    Does::Damage(points, None)
}

fn stays(gives: impl IntoIterator<Item = Gives>) -> Does {
    let stay = Stay::new(LONG);
    Does::Leaves(gives.into_iter().fold(stay, |stay, it| stay.gives(it)))
}

fn player(skills: impl IntoIterator<Item = SimSkill>) -> Character {
    let character = Character::new().health(500).energy(100).reach(1_000.0);
    let character = character.fighter(unarmed());
    skills.into_iter().fold(character, Character::skill)
}

/// It does nothing by itself.
fn idle(x: f32) -> Foe {
    Foe::at(x, 0.0)
        .health(1_000)
        .notices(0.0)
        .fighter(unarmed())
}

/// It attacks everybody whom it sees, 50 each time.
fn angry(x: f32) -> Foe {
    Foe::at(x, 0.0)
        .health(1_000)
        .reach(1_000.0)
        .notices(1_000.0)
        .fighter(armed(50))
}

fn field(foes: impl IntoIterator<Item = Foe>) -> Map {
    let field = Map::explorable(MapId(1), START);
    foes.into_iter().fold(field, Map::foe)
}

fn start(foes: impl IntoIterator<Item = Foe>, skills: impl IntoIterator<Item = SimSkill>) -> Sim {
    Scenario::new(field(foes)).player(player(skills)).start()
}

fn wait(sim: &Sim, milliseconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.sleep(ms(milliseconds)).unwrap();
}

fn send(sim: &Sim, command: Command) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.send(command).unwrap();
}

fn use_skill(sim: &Sim, slot: u8) {
    let slot = SkillSlot::new(slot).unwrap();
    let target = sim.world(|world| world.foes().first().map(|foe| foe.id));
    send(sim, Command::UseSkill { slot, target });
    wait(sim, 1_500);
}

fn hurt(sim: &Sim, wanted: Who) -> Vec<f32> {
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Hurt { who, points, .. } if who == wanted && points > 0.0 => Some(points.round()),
        _ => None,
    })
    .collect()
}

fn me(sim: &Sim) -> Agent {
    sim.world(|world| world.player().unwrap())
}

fn foe(sim: &Sim) -> Agent {
    sim.world(|world| world.foes()[0].clone())
}

fn health(agent: &Agent) -> f32 {
    (agent.health * agent.max_health as f32).round()
}

fn bar(sim: &Sim) -> Vec<u32> {
    let slots = sim.skillbar(Member::Player).unwrap().slots;
    slots
        .iter()
        .map(|it| it.skill.map_or(0, |id| id.0))
        .collect()
}

/// https://wiki.guildwars.com/wiki/Desert_Wurm_(disguise): its attacks take 55 with a sword, whatever armor the foe has, and 60
/// energy is all that it has.
#[test]
fn a_mount_strikes_for_its_own_damage_and_has_its_own_energy() {
    let form = [
        Gives::InForm {
            armor: None,
            health: Some(3_000),
        },
        Gives::FormEnergy {
            most: 60,
            pips: None,
        },
        Gives::StrikesAsMount,
    ];
    let rider =
        player([for_self(1, stays(form))]).fighter(unarmed().weapon_rank("Swordsmanship", 0));
    let armored = Foe::at(900.0, 0.0)
        .health(1_000)
        .notices(0.0)
        .fighter(unarmed().armor(200));
    let sim = Scenario::new(field([armored])).player(rider).start();
    use_skill(&sim, 1);
    assert_eq!((me(&sim).max_health, me(&sim).max_energy), (3_000, 60));
    let target = foe(&sim).id;
    send(&sim, Command::Attack(target));
    wait(&sim, 5_000);
    let lost = hurt(&sim, Who::Foe);
    assert!(
        !lost.is_empty() && lost.iter().all(|it| *it == 55.0),
        "{lost:?}"
    );
}

/// What everybody has on at a place is there again after a resurrection.
#[test]
fn what_a_mission_gives_is_there_from_the_start_and_after_a_death() {
    let given = for_self(9, stays([Gives::Health(120)]));
    let back = SimSkill::new(1, Effect::Nothing).does(
        SkillKind::Other,
        Aim::Own,
        [Deed::new(
            Does::Revive {
                health: Some(100),
                energy: 100,
            },
            To::Dead(5_000.0),
        )],
    );
    let sim = Scenario::new(field([]))
        .player(player([back.clone()]))
        .hero(HeroId(1), player([]))
        .party_begins_with(given)
        .start();
    let of_hero = |sim: &Sim| sim.world(|world| world.heroes()[0].clone());
    wait(&sim, 500);
    assert_eq!((me(&sim).max_health, of_hero(&sim).max_health), (620, 620));
    sim.world(|world| world.kill(world.heroes()[0].id));
    wait(&sim, 500);
    use_skill(&sim, 1);
    wait(&sim, 4_000);
    let hero = of_hero(&sim);
    assert!(!hero.is_dead());
    // 15% death penalty on its own 480, and none on what it was given
    assert!(hero.max_health > 500, "{}", hero.max_health);
}

/// https://wiki.guildwars.com/wiki/HYAHHHHH!: 11%, 22% and 33%, and the next slower one when the time of one is over.
#[test]
fn each_use_gives_the_next_one_up_to_the_last() {
    let mut stays: Vec<Stay> = Vec::new();
    for points in [10, 20, 30] {
        let mut stay = Stay::new(ms(10_000)).gives(Gives::Health(points));
        if let Some(before) = stays.last() {
            let before = Does::Leaves(before.clone());
            stay = stay.on(When::RunsOut, Deed::new(before, To::Holder));
        }
        stays.push(stay);
    }
    let sim = start([], [for_self(1, Does::LeavesNext(stays))]);
    let mut most = Vec::new();
    for _ in 0..4 {
        use_skill(&sim, 1);
        most.push(me(&sim).max_health);
    }
    assert_eq!(most, [510, 520, 530, 530]);
    let mut later = Vec::new();
    for _ in 0..3 {
        wait(&sim, 10_000);
        later.push(me(&sim).max_health);
    }
    assert_eq!(later, [520, 510, 500]);
}

/// https://wiki.guildwars.com/wiki/Feign_Death
#[test]
fn nobody_attacks_whom_he_does_not_see_until_it_moves() {
    let hides = Stay::new(LONG)
        .gives(Gives::Unseen)
        .only_while(While::Standing);
    let sim = start([angry(900.0)], [for_self(1, Does::Leaves(hides))]);
    use_skill(&sim, 1);
    wait(&sim, 3_000);
    let before = hurt(&sim, Who::Party).len();
    wait(&sim, 10_000);
    assert_eq!(hurt(&sim, Who::Party).len(), before);
    send(&sim, Command::Move(Position::new(100.0, 0.0)));
    wait(&sim, 10_000);
    assert!(hurt(&sim, Who::Party).len() > before);
}

/// https://wiki.guildwars.com/wiki/The_Mad_King's_Influence: it fights for the one who did it, and only for a while.
#[test]
fn whoever_capitulates_fights_its_friends_for_a_while() {
    let joins = Stay::new(ms(20_000)).gives(Gives::Capitulates);
    let sim = start(
        [angry(600.0), idle(800.0)],
        [at_foe(1, Does::Leaves(joins))],
    );
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    let before = hurt(&sim, Who::Party).len();
    wait(&sim, 15_000);
    assert_eq!(hurt(&sim, Who::Party).len(), before);
    let lost: f32 = hurt(&sim, Who::Foe).iter().sum();
    assert!(lost >= 50.0, "{lost}");
    wait(&sim, 20_000);
    assert!(hurt(&sim, Who::Party).len() > before);
}

/// https://wiki.guildwars.com/wiki/STAND_UP!: with full energy within 10 seconds it stands again with full health and 5 more energy,
/// and without it passes out.
#[test]
fn whoever_is_knocked_out_has_10_seconds_to_stand_up() {
    let form = [
        Gives::FormEnergy {
            most: 15,
            pips: Some(0.0),
        },
        Gives::KnocksOut,
    ];
    let begin = || {
        let sim = start(
            [],
            [
                for_self(1, stays(form)),
                for_self(2, Does::LoseHealth(9_000)),
                for_self(STAND_UP, Does::StandUp(5)),
            ],
        );
        use_skill(&sim, 1);
        use_skill(&sim, 2);
        assert!(!me(&sim).is_dead());
        assert_eq!(health(&me(&sim)), 1.0);
        sim
    };
    let sim = begin();
    for _ in 0..3 {
        use_skill(&sim, 3);
    }
    assert_eq!(health(&me(&sim)), 500.0);
    assert_eq!(me(&sim).max_energy, 20);

    let sim = begin();
    wait(&sim, 11_000);
    assert!(me(&sim).is_dead());
}

/// https://wiki.guildwars.com/wiki/The_Nightman_Cometh
#[test]
fn some_die_only_after_they_were_put_to_rest() {
    let dhuum = idle(900.0).fighter(unarmed().needs_rest());
    let sim = start(
        [dhuum],
        [
            at_foe(1, damage(5_000)),
            at_foe(2, Does::PutToRest(500)),
            at_foe(3, Does::Heal(1_000)),
        ],
    );
    use_skill(&sim, 1);
    use_skill(&sim, 2);
    assert!(!foe(&sim).is_dead());
    use_skill(&sim, 2);
    wait(&sim, 1_000);
    assert!(foe(&sim).is_dead());
}

#[test]
fn whoever_dies_with_the_worst_penalty_goes_on_as_a_ghost_there() {
    let is_ghost = |needs_rest: bool| {
        let fighter = if needs_rest {
            unarmed().needs_rest()
        } else {
            unarmed()
        };
        let form = Does::TakeForm {
            skills: vec![at_foe(11, Does::PutToRest(20))],
            loses_effects: false,
            fists: None,
        };
        let in_form = Gives::InForm {
            armor: None,
            health: None,
        };
        let form = Does::All(vec![
            Deed::new(form, To::Own),
            Deed::new(stays([in_form]), To::Own),
        ]);
        let sim = Scenario::new(field([idle(900.0).fighter(fighter)]))
            .player(player([for_self(1, Does::LoseHealth(9_000))]))
            .hero(HeroId(1), player([]))
            .ghost(for_self(10, form))
            .start();
        sim.world(|world| world.set_morale(Member::Player, -60));
        use_skill(&sim, 1);
        wait(&sim, 500);
        (!me(&sim).is_dead(), bar(&sim)[0])
    };
    assert_eq!(is_ghost(true), (true, 11));
    assert_eq!(is_ghost(false), (false, 1));
}

/// https://wiki.guildwars.com/wiki/Battle_of_Attrition: 2% each minute.
#[test]
fn a_mission_can_take_morale_again_and_again() {
    let loses = Deed::new(Does::ChangeMorale(-2), To::Own);
    let stay = Stay::new(LONG).on(When::Every(60), loses);
    let sim = start([], [for_self(1, Does::Leaves(stay))]);
    use_skill(&sim, 1);
    wait(&sim, 180_000);
    assert_eq!(sim.morale(Member::Player).unwrap(), -6);
}

/// https://wiki.guildwars.com/wiki/Touch_of_Dhuum: it gives 15% each time, and whoever has 60% already dies.
#[test]
fn a_touch_can_give_a_death_penalty_and_kill_whoever_has_the_highest_one() {
    let touched = |morale| {
        let kills = Deed::new(Does::Destroy, To::Target).only_if(OnlyIf::WorstMorale);
        let gives = Deed::new(Does::ChangeMorale(-15), To::Target);
        let steals = Deed::new(Does::StealHealth(100), To::Target);
        let touch = SimSkill::new(1, Effect::Nothing)
            .energy(0)
            .recharge(LONG)
            .does(SkillKind::Other, Aim::Foe, [steals, kills, gives]);
        let sim = start([angry(100.0).skill(touch)], []);
        sim.world(|world| world.set_morale(Member::Player, morale));
        wait(&sim, 5_000);
        (sim.morale(Member::Player).unwrap(), me(&sim).is_dead())
    };
    assert_eq!(touched(0), (-15, false));
    assert_eq!(touched(-50), (-60, false));
    assert_eq!(touched(-60), (-60, true));
}

/// https://wiki.guildwars.com/wiki/Annihilator_Toss
#[test]
fn a_foe_is_thrown_only_into_ground_that_is_there() {
    let burns_with = |lava: f32| {
        let burns = Stay::new(ms(3_000)).gives(Gives::HealthPips(-7.0));
        let ground = GroundEffect::new(SkillId(LAVA), GroundFor::All).leaves(burns);
        let at = Position::new(900.0, lava);
        let map = field([idle(900.0)]).ground_effect(ground.circle(at, 100.0));
        let throws = at_foe(1, Does::ThrowInto(&[LAVA]));
        let sim = Scenario::new(map).player(player([throws])).start();
        use_skill(&sim, 1);
        foe(&sim).health < 1.0
    };
    assert!(burns_with(500.0));
    assert!(!burns_with(3_000.0));
}

/// https://wiki.guildwars.com/wiki/Junundu_Feast and https://wiki.guildwars.com/wiki/Signet_of_Capture
#[test]
fn a_skill_can_become_another_for_a_while_or_for_good() {
    let becomes = Does::Becomes {
        skills: vec![at_foe(11, damage(1))],
        lasts: ms(10_000),
    };
    let sim = start([], [for_self(1, becomes)]);
    use_skill(&sim, 1);
    assert_eq!(bar(&sim)[0], 11);
    wait(&sim, 10_000);
    assert_eq!(bar(&sim)[0], 1);

    // Barrage is an elite skill, and Power Shot is none
    let captured = |boss: Foe| {
        let bow = |id| SimSkill::real(SkillId(id), 12, Effect::Nothing).unwrap();
        let boss = boss.profession(Profession::Ranger);
        let boss = boss.skill(bow(394)).skill(bow(395));
        let own = player([for_self(3, Does::CaptureElite)]).professions(Profession::Ranger, None);
        let sim = Scenario::new(field([boss])).player(own).start();
        kill_foes(&sim);
        use_skill(&sim, 1);
        bar(&sim)[0]
    };
    assert_eq!(captured(idle(500.0).boss()), 395);
    assert_eq!(captured(idle(500.0)), 3);
}

fn kill_foes(sim: &Sim) {
    sim.world(|world| {
        for foe in world.foes() {
            world.kill(foe.id);
        }
    });
    wait(sim, 1_000);
}

/// https://wiki.guildwars.com/wiki/Harbinger: "can be damaged by health-stealing skills".
#[test]
fn damage_hurts_an_invulnerable_foe_only_once_it_is_vulnerable() {
    let always = Stay::new(LONG).gives(Gives::Invulnerable);
    let harbinger = idle(900.0).fighter(unarmed().always(SkillId(0), always));
    let sim = start(
        [harbinger],
        [
            at_foe(1, damage(70)),
            at_foe(2, Does::StealHealth(30)),
            at_foe(3, stays([Gives::Vulnerable])),
        ],
    );
    for slot in [1, 2, 3, 1] {
        use_skill(&sim, slot);
    }
    assert_eq!(hurt(&sim, Who::Foe), [30.0, 70.0]);
}

/// Some skills do more to a single foe, such as Annihilator Strike to Sarah.
#[test]
fn a_skill_can_be_meant_for_one_foe_by_its_name() {
    let strikes = Deed::new(damage(75), To::Target).against([Against::Creature("Sarah")]);
    let lost = |name: &str| {
        let sim = start(
            [idle(900.0).fighter(unarmed().name(name).creature("Human"))],
            [skill(1, Aim::Foe, strikes.clone())],
        );
        use_skill(&sim, 1);
        hurt(&sim, Who::Foe)
    };
    assert_eq!(lost("Sarah"), [75.0]);
    assert!(lost("Bandit").is_empty());
}

/// https://wiki.guildwars.com/wiki/Renewing_Escape: 5% of the health, and 1% less for each other in earshot.
#[test]
fn healing_for_a_part_of_the_health_goes_by_the_company() {
    let heals = Does::HealPart {
        percent: 5,
        less_for_each: 1,
    };
    let healed = |heroes: u32| {
        let own = [
            for_self(1, Does::LoseHealth(300)),
            for_self(2, heals.clone()),
        ];
        let scenario = Scenario::new(field([])).player(player(own));
        let heroes = (1..=heroes).map(HeroId);
        let sim = heroes
            .fold(scenario, |scenario, id| scenario.hero(id, player([])))
            .start();
        use_skill(&sim, 1);
        let before = health(&me(&sim));
        use_skill(&sim, 2);
        health(&me(&sim)) - before
    };
    assert_eq!(healed(0), 25.0);
    assert_eq!(healed(2), 15.0);
}

/// https://wiki.guildwars.com/wiki/Shield_of_Saint_Viktor: heroes have no part of it, so the player has all of it.
#[test]
fn a_shield_is_shared_among_those_who_are_no_heroes() {
    let shield = Does::ShareShield {
        points: 80,
        lasts: LONG,
    };
    let own = [
        skill(1, Aim::Own, Deed::new(shield, To::Party(1_000.0))),
        for_self(2, damage(100)),
    ];
    let sim = Scenario::new(field([]))
        .player(player(own))
        .hero(HeroId(1), player([]))
        .start();
    use_skill(&sim, 1);
    use_skill(&sim, 2);
    assert_eq!(health(&me(&sim)), 480.0);
}

/// So many points of damage less in each second for each other near, however many hits they come in.
#[test]
fn company_takes_off_damage_of_each_second() {
    let spares = Gives::SpareEachSecond {
        points: 20,
        range: 1_000,
    };
    let three = Does::All(vec![Deed::new(damage(15), To::Own); 3]);
    let own = [for_self(1, stays([spares])), for_self(2, three)];
    let sim = Scenario::new(field([]))
        .player(player(own))
        .hero(HeroId(1), player([]))
        .start();
    use_skill(&sim, 1);
    use_skill(&sim, 2);
    // 45 at once, and 20 of them are taken off
    assert_eq!(health(&me(&sim)), 475.0);
}

/// https://wiki.guildwars.com/wiki/Disarm_Trap
#[test]
fn traps_of_foes_can_be_taken_away() {
    let around = To::FoesAround {
        range: 250.0,
        with_target: true,
        most: None,
    };
    let lost = |removes: bool| {
        let trap = Does::Lay(vec![Deed::new(damage(50), around)]);
        let trap = for_self(5, trap).recharge(LONG);
        let layer = angry(900.0).fighter(unarmed().energy(50)).skill(trap);
        let range = if removes { 5_000.0 } else { 0.0 };
        let sim = start([layer], [for_self(1, Does::RemoveTraps(range))]);
        // The trap lies where the foe stood
        wait(&sim, 8_000);
        let at = foe(&sim).position;
        kill_foes(&sim);
        use_skill(&sim, 1);
        send(&sim, Command::Move(at));
        wait(&sim, 8_000);
        hurt(&sim, Who::Party).contains(&50.0)
    };
    assert!(lost(false));
    assert!(!lost(true));
}

/// Fragmentation Grenade: less to those who are further away, and nobody gets it twice.
#[test]
fn a_ring_leaves_out_those_inside() {
    let rings = [(0.0, 156.0, 300), (156.0, 240.0, 200)];
    let rings =
        rings.map(|(from, to, points)| Deed::new(damage(points), To::FoesInRing { from, to }));
    let grenade = SimSkill::new(1, Effect::Nothing)
        .range(1_000.0)
        .energy(0)
        .does(SkillKind::Spell, Aim::Foe, rings);
    let sim = start(
        [idle(500.0), idle(600.0), idle(700.0), idle(800.0)],
        [grenade],
    );
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    let mut lost = hurt(&sim, Who::Foe);
    lost.sort_by(f32::total_cmp);
    assert_eq!(lost, [200.0, 300.0, 300.0]);
}
