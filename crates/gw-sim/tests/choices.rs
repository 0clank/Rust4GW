//! Which of its skills somebody uses, when, and on whom. Where the wiki says something about it, it is linked.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const LONG: Duration = Duration::from_secs(60);
const INFUSE_HEALTH: u32 = 292;
const REVERSAL_OF_FORTUNE: u32 = 307;
const OVERLOAD: u32 = 898;
const ACCUMULATED_PAIN: u32 = 1052;
const PAINFUL_BOND: u32 = 1237;
/// An elite skill.
const MIND_BURN: u32 = 185;

/// Its attacks hit, but take nothing.
fn unarmed() -> Fighter {
    let fighter = Fighter::new(24).weapon((0, 0), DamageKind::Physical, ms(1_750));
    fighter.armor(60).energy(1_000)
}

fn skill(id: u32, kind: SkillKind, aim: Aim, deeds: impl IntoIterator<Item = Deed>) -> SimSkill {
    SimSkill::new(id, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(250))
        .energy(0)
        .recharge(ms(5_000))
        .does(kind, aim, deeds)
}

fn at_foe(id: u32, does: Does) -> SimSkill {
    skill(
        id,
        SkillKind::Spell,
        Aim::Foe,
        [Deed::new(does, To::Target)],
    )
}

fn hurts(id: u32) -> SimSkill {
    at_foe(id, Does::Damage(1, None))
}

/// Something that lasts and does nothing.
fn hex(id: u32) -> SimSkill {
    let deed = Deed::new(Does::Leaves(Stay::new(LONG)), To::Target);
    skill(id, SkillKind::Hex, Aim::Foe, [deed])
}

fn foe(skills: impl IntoIterator<Item = SimSkill>) -> Foe {
    let foe = Foe::at(900.0, 0.0).health(100_000).reach(1_000.0);
    skills.into_iter().fold(foe.fighter(unarmed()), Foe::skill)
}

fn player(skills: impl IntoIterator<Item = SimSkill>) -> Character {
    let player = Character::new().health(100_000).energy(1_000);
    let player = player.fighter(unarmed());
    skills.into_iter().fold(player, Character::skill)
}

fn start(foes: impl IntoIterator<Item = Foe>, player: Character, seed: u64) -> Sim {
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let map = foes.into_iter().fold(map, Map::foe);
    Scenario::new(map).player(player).seed(seed).start()
}

fn wait(sim: &Sim, milliseconds: u64) {
    sim.sleep(Duration::from_millis(milliseconds));
}

fn use_skill(sim: &Sim, slot: u8) {
    let target = sim.world(|world| world.foes().first().map(|foe| foe.id));
    let slot = SkillSlot::new(slot).unwrap();
    sim.send(&Command::UseSkill { slot, target }).unwrap();
}

/// The player attacks the first foe from now on. Foes care less for somebody who does nothing.
fn attack(sim: &Sim) {
    let target = sim.world(|world| world.foes()[0].id);
    sim.send(&Command::Attack(target)).unwrap();
}

fn targets(sim: &Sim, wanted: u32) -> Vec<AgentId> {
    let uses = sim.log().into_iter().filter_map(|it| match it.what {
        Happened::SkillUsed { skill, target, .. } if skill.0 == wanted => Some(target),
        _ => None,
    });
    uses.collect()
}

fn used(sim: &Sim) -> Vec<u32> {
    let uses = sim.log().into_iter().filter_map(|it| match it.what {
        Happened::SkillUsed { skill, .. } => Some(skill.0),
        _ => None,
    });
    uses.collect()
}

/// Three foes with so much health lose 500, and the last one has a skill for allies. Whom it uses that on in 10 s.
fn helped(health: [u32; 3], id: u32, deeds: impl IntoIterator<Item = Deed>) -> Vec<usize> {
    helped_with(1, health, id, deeds)
}

fn helped_with(
    seed: u64,
    health: [u32; 3],
    id: u32,
    deeds: impl IntoIterator<Item = Deed>,
) -> Vec<usize> {
    let helps = skill(id, SkillKind::Spell, Aim::Ally, deeds).recharge(LONG);
    let around = To::FoesNear {
        range: 1_500.0,
        most: None,
    };
    let hits = Deed::new(Does::Damage(500, None), around);
    let hits = skill(1, SkillKind::Other, Aim::Own, [hits]).recharge(LONG);
    let foes = [foe([]), foe([]), foe([helps])];
    let foes = foes.into_iter().zip(health);
    let sim = start(
        foes.map(|(foe, health)| foe.health(health)),
        player([hits]),
        seed,
    );
    use_skill(&sim, 1);
    wait(&sim, 10_000);
    let ids: Vec<_> = sim.world(|world| world.foes().iter().map(|foe| foe.id).collect());
    let targets = targets(&sim, id).into_iter();
    let place = |target| ids.iter().position(|id| *id == target);
    targets.filter_map(place).collect()
}

/// The wiki only has a number for heroes, 55%. Recorded foes used it up to 80%. Of 800, 38% are left, of 1,250 60%, and of 3,500 86%.
#[test]
fn foes_infuse_an_ally_below_80_percent() {
    let infused = |health| {
        let gives = Deed::new(Does::Heal(1), To::Target);
        let costs = Deed::new(Does::LosePart(50), To::Own);
        helped(health, INFUSE_HEALTH, [costs, gives])
    };
    assert_eq!(infused([3_500, 800, 100_000]), [1]);
    assert_eq!(infused([3_500, 1_250, 100_000]), [1]);
    assert!(infused([3_500, 3_500, 100_000]).is_empty());
    // It has 90% itself, and keeps them
    assert!(infused([1_000, 800, 5_000]).is_empty());
}

/// In recordings it was the next deed in 7 of 27 cases while the weakest ally had 70 to 75% of its health, and in 8 of 204 at 75 to 88%.
/// Of 1,850, 73% are left, and of 2,300 78%.
#[test]
fn foes_heal_with_ethereal_light_only_below_three_quarters() {
    let healed = |health| {
        helped(
            health,
            SkillId(959).0,
            [Deed::new(Does::Heal(1), To::Target)],
        )
    };
    assert_eq!(healed([100_000, 1_850, 100_000]), [1]);
    assert!(healed([100_000, 2_300, 100_000]).is_empty());
}

/// So it was in 711 recorded choices of foes, with each of seven skills.
#[test]
fn foes_heal_themselves_first_unless_somebody_else_is_much_weaker() {
    let of_itself = |others: u32| {
        let healed = |seed| {
            let heals = Deed::new(Does::Heal(1), To::Target);
            helped_with(seed, [others, others, 1_000], 5, [heals])
        };
        let all: Vec<usize> = (1..=200).flat_map(healed).collect();
        assert!(all.len() >= 150, "{all:?}");
        all.iter().filter(|it| **it == 2).count() as f32 / all.len() as f32
    };
    // All of them are at 50%, and then the others at 9%. With 2.1 for itself and 1.5 for the weakest, 60% are for itself at first
    let (alike, weaker) = (of_itself(1_000), of_itself(550));
    assert!((0.5..0.7).contains(&alike), "{alike}");
    assert!(weaker < 0.6 * alike, "{weaker} and {alike}");
}

/// https://wiki.guildwars.com/wiki/Reversal_of_Fortune: below 70%. Of 1,500, 67% are left, and of 2,000 75%.
#[test]
fn reversal_of_fortune_waits_until_somebody_is_below_70_percent() {
    let reversed = |health| {
        let stays = Does::Leaves(Stay::new(ms(8_000)));
        helped(health, REVERSAL_OF_FORTUNE, [Deed::new(stays, To::Target)])
    };
    assert_eq!(reversed([1_500, 2_000, 100_000]), [0]);
    assert!(reversed([2_000, 2_000, 100_000]).is_empty());
}

/// None of 176 recorded Death Novas of foes was on somebody with less than 21% of the health, and none of 106 Shields of Regeneration
/// with less than 29%. All of 20 Divine Interventions were at 40% or below. Of 550, 9% are left, of 650 23%, of 800 38%, of 1,000 50%.
#[test]
fn foes_give_some_spells_neither_too_early_nor_too_late() {
    let given = |id, first| {
        let stays = Does::Leaves(Stay::new(ms(8_000)));
        !helped(
            [first, 100_000, 100_000],
            id,
            [Deed::new(stays, To::Target)],
        )
        .is_empty()
    };
    let (death_nova, shield_of_regeneration, divine_intervention) = (104, 261, 246);
    let used = |id| [550, 650, 800, 1_000, 5_000].map(|health| given(id, health));
    assert_eq!(used(death_nova), [false, true, true, true, false]);
    assert_eq!(
        used(shield_of_regeneration),
        [false, false, true, true, false]
    );
    assert_eq!(used(divine_intervention), [true, true, true, false, false]);
}

/// 31 of 33 recorded ones were below 40% of the health. Of 700, 29% are left, and of 1,500 67%.
#[test]
fn foes_keep_shadow_form_until_they_are_nearly_dead() {
    let uses = |health, seed| {
        let stays = Stay::new(ms(5_000)).gives(Gives::Block(100));
        let form = skill(
            826,
            SkillKind::Enchantment,
            Aim::Own,
            [Deed::new(Does::Leaves(stays), To::Own)],
        );
        let hits = at_foe(1, Does::Damage(500, None)).recharge(LONG);
        let sim = start([foe([form]).health(health)], player([hits]), seed);
        use_skill(&sim, 1);
        wait(&sim, 5_000);
        used(&sim).iter().filter(|id| **id == 826).count()
    };
    let all = |health| (1..=10).map(|seed| uses(health, seed)).sum::<usize>();
    assert_eq!(all(1_500), 0);
    assert!(all(700) > 3, "{}", all(700));
}

/// https://wiki.guildwars.com/wiki/Accumulated_Pain: with two hexes on the target.
#[test]
fn accumulated_pain_waits_for_two_hexes() {
    let uses = |hexes: &[u32]| {
        let skills = hexes
            .iter()
            .map(|id| hex(*id))
            .chain([hurts(ACCUMULATED_PAIN)]);
        let sim = start([foe(skills)], player([]), 1);
        wait(&sim, 30_000);
        used(&sim)
    };
    assert!(!uses(&[1]).contains(&ACCUMULATED_PAIN));
    let with_two = uses(&[1, 2]);
    let first = with_two.iter().position(|id| *id == ACCUMULATED_PAIN);
    assert!(first >= Some(2), "{with_two:?}");
}

/// Of 47 times that somebody of the party got the second hex, in recordings of five maps, the next deed of a foe with Accumulated Pain ready
/// was that skill 12 times, always on that one, and in the simulation half as often: it went for whom it liked most.
#[test]
fn accumulated_pain_finds_the_one_with_two_hexes() {
    let mut chances = 0;
    let mut soon = 0;
    for seed in 0..60 {
        let once = |id| hex(id).recharge(ms(600_000));
        let pain = hurts(ACCUMULATED_PAIN).recharge(LONG);
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        // The other one has favourites of its own
        let map = map.foe(foe([once(1), once(2)])).foe(foe([hurts(3), pain]));
        let scenario = Scenario::new(map).player(player([])).seed(seed);
        let heroes = (1..4).map(HeroId);
        let sim = heroes.fold(scenario, |all, id| all.hero(id, player([])));
        let sim = sim.start();
        for _ in 0..200 {
            if !targets(&sim, 1).is_empty() && !targets(&sim, 2).is_empty() {
                break;
            }
            wait(&sim, 100);
        }
        let (first, second) = (targets(&sim, 1), targets(&sim, 2));
        if first.is_empty() || first != second {
            continue;
        }
        chances += 1;
        wait(&sim, 5_000);
        let pain = targets(&sim, ACCUMULATED_PAIN);
        assert!(pain.is_empty() || pain == first);
        soon += usize::from(!pain.is_empty());
    }
    assert!(
        chances >= 10 && soon * 100 >= chances * 70,
        "{soon} of {chances}"
    );
}

/// https://wiki.guildwars.com/wiki/Overload: on somebody who is using a skill.
#[test]
fn overload_waits_for_somebody_who_uses_a_skill() {
    let uses = |casts| {
        let slow = hurts(1).activation(ms(10_000));
        let sim = start([foe([hurts(OVERLOAD)])], player([slow]), 1);
        wait(&sim, 5_000);
        if casts {
            use_skill(&sim, 1);
        }
        wait(&sim, 8_000);
        targets(&sim, OVERLOAD).len()
    };
    assert_eq!(uses(false), 0);
    assert!(uses(true) > 0);
}

/// https://wiki.guildwars.com/wiki/Painful_Bond: on somebody near an own spirit.
#[test]
fn painful_bond_waits_for_an_own_spirit_near_the_target() {
    let uses = |has_spirit| {
        let spirit = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
        let ritual = skill(1, SkillKind::Ritual, Aim::Own, [spirit]);
        let bond = Deed::new(Does::Leaves(Stay::new(LONG)), To::Target);
        let bond = skill(PAINFUL_BOND, SkillKind::Hex, Aim::Foe, [bond]);
        let near = Foe::at(250.0, 0.0).reach(1_000.0);
        let near = near.fighter(unarmed()).skill(bond);
        let near = if has_spirit { near.skill(ritual) } else { near };
        let sim = start([near], player([]), 1);
        wait(&sim, 30_000);
        used(&sim)
    };
    assert_eq!(uses(false), []);
    let with_spirit = uses(true);
    assert_eq!(with_spirit.first(), Some(&1), "{with_spirit:?}");
    assert!(with_spirit.contains(&PAINFUL_BOND));
}

/// How often eight foes with this skill use it on the spirit of the player instead of the player.
fn part_on_a_spirit(does: &[Does], by: Profession) -> f32 {
    let parts = (1..=12).map(|seed| part_on_a_spirit_once(does, by, seed));
    parts.sum::<f32>() / 12.0
}

fn part_on_a_spirit_once(does: &[Does], by: Profession, seed: u64) -> f32 {
    let spirit = Deed::new(Does::Summon(Spirit::new(15, ms(600_000))), To::Own);
    let ritual = skill(1, SkillKind::Ritual, Aim::Own, [spirit]);
    let deeds = does.iter().map(|does| Deed::new(does.clone(), To::Target));
    let used = skill(5, SkillKind::Spell, Aim::Foe, deeds);
    let foes = (0..8).map(|_| foe([used.clone()]).profession(by));
    // As much health as heroes had in recordings: foes go by it
    let sim = start(foes, player([ritual]).health(570), seed);
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    attack(&sim);
    wait(&sim, 118_000);
    let player = sim.world(|world| world.player().unwrap().id);
    let all = targets(&sim, 5);
    assert!(all.len() >= 50, "{}", all.len());
    let on_spirit = all.iter().filter(|it| **it != player);
    on_spirit.count() as f32 / all.len() as f32
}

/// Eight foes only attack from afar for two minutes, in several fights. Which part of the attacks is on whoever has so much
/// health when unhurt.
fn part_on(health: u32, player: &Character, hero: Option<&Character>) -> f32 {
    let mut all = Vec::new();
    for seed in 1..=12 {
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let foes = (0..8).map(|_| foe([]));
        let map = foes.fold(map, Map::foe);
        let scenario = Scenario::new(map).player(player.clone()).seed(seed);
        let scenario = hero.iter().fold(scenario, |all, hero| {
            all.hero(HeroId(1), Character::clone(hero))
        });
        let sim = scenario.start();
        // What the player makes
        for slot in 1..=2 {
            let slot = SkillSlot::new(slot).unwrap();
            let _ = sim.send(&Command::UseSkill { slot, target: None });
            wait(&sim, 2_000);
        }
        attack(&sim);
        wait(&sim, 120_000);
        let player = sim.world(|world| world.player().unwrap().id);
        let by_foes = sim.log().into_iter().filter_map(|it| match it.what {
            Happened::Attacks { by, target } if by != player => target,
            _ => None,
        });
        all.extend(by_foes.map(|id| sim.world(|world| world.most_health(id)) == Some(health)));
    }
    assert!(all.len() > 1_000, "{}", all.len());
    all.iter().filter(|it| **it).count() as f32 / all.len() as f32
}

fn makes_spirit(id: u32, level: u32) -> SimSkill {
    let spirit = Deed::new(Does::Summon(Spirit::new(level, ms(600_000))), To::Own);
    skill(id, SkillKind::Ritual, Aim::Own, [spirit])
}

/// In 2,200 recorded choices of foes who turned to somebody else in a fight, one with 100 points of health less was chosen 2.7 times as
/// often. https://wiki.guildwars.com/wiki/Foe: they go for the weakest, by health.
#[test]
fn foes_who_turn_in_a_fight_go_for_whoever_has_less_health() {
    let hero = player([]).health(620).reach(1_000.0);
    let on_weak = part_on(420, &player([]).health(420), Some(&hero));
    assert!(on_weak > 0.72, "{on_weak}");
}

/// A spirit has 20 points of health and 6 of armor for each level. In about 15,000 recorded choices foes went only by its health.
#[test]
fn the_armor_of_a_spirit_does_not_keep_foes_away() {
    let rituals = [makes_spirit(1, 12), makes_spirit(2, 15)];
    let on_strong = part_on(300, &player(rituals).health(570), None);
    assert!(on_strong > 0.13, "{on_strong}");
}

/// In two recordings of the bot Mantids up to 20 mantids stood beside the player and its Edge of Extinction of level 6. All 191 attacks were
/// on the player.
#[test]
fn foes_leave_the_spirit_of_a_nature_ritual_alone() {
    let mut on_player = 0;
    let mut on_spirit = 0;
    for seed in 1..=5 {
        let foes = (0..15).map(|_| {
            let foe = Foe::at(80.0, 0.0).health(100_000).reach(1_000.0);
            foe.fighter(unarmed())
        });
        let zone = Stay::new(LONG).gives(Gives::MoreHealing(-1));
        let spirit = Spirit::new(6, LONG).zone(ZoneFor::All, zone);
        let deed = Deed::new(Does::Summon(spirit), To::Own);
        let ritual = skill(1, SkillKind::Ritual, Aim::Own, [deed]);
        let sim = start(foes, player([ritual]).health(445), seed);
        attack(&sim);
        wait(&sim, 3_000);
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        attack(&sim);
        wait(&sim, 18_000);
        let player = sim.world(|world| world.player().unwrap().id);
        let attacked = sim.log().into_iter().filter_map(|it| match it.what {
            Happened::Attacks { by, target } if by != player && it.at > ms(4_000) => target,
            _ => None,
        });
        for target in attacked {
            match target == player {
                true => on_player += 1,
                false => on_spirit += 1,
            }
        }
    }
    assert!(on_player > 200, "{on_player}");
    assert!(on_spirit * 100 <= on_player, "{on_spirit} of {on_player}");
}

/// In 3,843 recorded choices the target of the last skill counted for more than whom the foe attacked between them.
#[test]
fn a_foe_who_casts_from_afar_goes_on_with_the_target_of_its_last_skill() {
    let mut on_same = Vec::new();
    for seed in 0..24 {
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let map = map.foe(foe([hurts(5).recharge(ms(2_000))]));
        // They stay as far away as the player
        let member = || player([]).health(100_000).reach(1_000.0);
        let scenario = Scenario::new(map).player(member()).seed(seed);
        let scenario = (1..=3).fold(scenario, |all, id| all.hero(HeroId(id), member()));
        let sim = scenario.start();
        wait(&sim, 120_000);
        let foe = sim.world(|world| world.foes()[0].id);
        let (mut attacked, mut last) = (None, None);
        for entry in sim.log() {
            match entry.what {
                Happened::Attacks { by, target } if by == foe => attacked = target,
                Happened::SkillUsed { by, target, .. } if by == foe => {
                    if last.is_some() && attacked.is_some() && last != attacked {
                        on_same.push(Some(target) == last);
                    }
                    last = Some(target);
                }
                _ => {}
            }
        }
    }
    let part = on_same.iter().filter(|it| **it).count() as f32 / on_same.len() as f32;
    assert!(on_same.len() > 60, "{}", on_same.len());
    assert!(part > 0.2, "{part}");
}

/// In 1,407 recorded fights that a foe began with a skill, its first attack went by who was near after the skill, and not before it.
#[test]
fn a_foe_who_begins_with_a_skill_chooses_whom_to_attack_after_it() {
    let mut on_spirit = 0;
    for seed in 0..24 {
        // The spirit comes while the foe uses its skill
        let spirit = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
        let ritual = skill(1, SkillKind::Ritual, Aim::Own, [spirit]).activation(ms(1_000));
        let slow = hurts(5).activation(ms(3_000)).recharge(LONG);
        let sim = start([foe([slow])], player([ritual]).health(480), seed);
        let (player, foe) = sim.world(|world| (world.player().unwrap().id, world.foes()[0].id));
        let has_begun = |sim: &Sim| sim.world(|world| world.foes()[0].skill.is_some());
        while !has_begun(&sim) {
            wait(&sim, 100);
        }
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        attack(&sim);
        wait(&sim, 8_000);
        let first = sim.log().into_iter().find_map(|it| match it.what {
            Happened::Attacks { by, target } if by == foe => target,
            _ => None,
        });
        on_spirit += usize::from(first.unwrap() != player);
    }
    // Of the skill's target it thinks more, so not always
    assert!((3..=21).contains(&on_spirit), "{on_spirit}");
}

/// Of recorded skills of foes from afar 44% of 4,143 were on minions if they hurt only their target, and 37% of 985 if they hurt others
/// near it too, although more stood around minions.
#[test]
fn what_hits_an_area_is_used_less_on_minions() {
    let on_minions = |to: To, seed| {
        let body = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
        let servant = Does::Spawn(Minion::new(body.armor(60), 480, 144.0));
        let raises = Deed::new(servant, To::Own);
        let raises = skill(1, SkillKind::Spell, Aim::Own, [raises]).recharge(LONG);
        let hurts = Deed::new(Does::Damage(0, None), to);
        let hurts = skill(5, SkillKind::Spell, Aim::Foe, [hurts]);
        // Beside the player, so that the minion is not much nearer to it. Alone, because foes go for whom others have chosen
        let foe = Foe::at(150.0, 0.0).health(100_000).reach(1_000.0);
        let foe = foe.fighter(unarmed()).skill(hurts);
        let sim = start([foe], player([raises]).health(480), seed);
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        attack(&sim);
        wait(&sim, 58_000);
        let player = sim.world(|world| world.player().unwrap().id);
        let all = targets(&sim, 5).into_iter();
        all.map(|it| it != player).collect::<Vec<_>>()
    };
    let part = |to: To| {
        let all = (1..=40).flat_map(|seed| on_minions(to, seed));
        let all: Vec<_> = all.collect();
        all.iter().filter(|it| **it).count() as f32 / all.len() as f32
    };
    let (single, area) = (part(To::Target), part(around(252.0)));
    assert!(area > 0.2 && area < 0.93 * single, "{area} and {single}");
}

/// In 1,222 recorded choices for skills that hurt others near the target too, a spirit that the foe attacked at that time counted half as
/// much as in 4,947 for other skills.
#[test]
fn foes_leave_a_spirit_that_they_attack_for_what_hits_an_area() {
    let goes_on = |to: To| {
        let (mut on_spirit, mut all) = (0, 0);
        for seed in 1..=24 {
            let spirit = Deed::new(Does::Summon(Spirit::new(15, ms(600_000))), To::Own);
            let ritual = skill(1, SkillKind::Ritual, Aim::Own, [spirit]);
            let hurts = Deed::new(Does::Damage(1, None), to);
            let hurts = skill(5, SkillKind::Spell, Aim::Foe, [hurts]);
            // They use their spells on spirits more often than others
            let foe = || foe([hurts.clone()]).profession(Profession::Ritualist);
            let foes = (0..8).map(|_| foe());
            let sim = start(foes, player([ritual]).health(570), seed);
            use_skill(&sim, 1);
            wait(&sim, 2_000);
            attack(&sim);
            wait(&sim, 118_000);
            let player = sim.world(|world| world.player().unwrap().id);
            let mut attacked = std::collections::HashMap::new();
            for entry in sim.log() {
                match entry.what {
                    Happened::Attacks { by, target } => {
                        attacked.insert(by, target);
                    }
                    Happened::SkillBegun { by, target, .. } if by != player => {
                        let last = attacked.get(&by).copied().flatten();
                        if last.is_some_and(|it| it != player) {
                            all += 1;
                            on_spirit += usize::from(target != player);
                        }
                    }
                    _ => {}
                }
            }
        }
        assert!(all > 100, "{all}");
        on_spirit as f32 / all as f32
    };
    let (single, area) = (goes_on(To::Target), goes_on(around_target(252.0)));
    assert!(area > 0.1 && area < 0.87 * single, "{area} and {single}");
}

/// A spirit uses no spells. None of 77 recorded Broad Head Arrows was on a spirit or a minion.
#[test]
fn what_only_makes_spells_harder_is_not_used_on_spirits() {
    let part = |condition| {
        let leaves = Does::Leaves(Stay::condition(condition, ms(1_000)));
        part_on_a_spirit(&[Does::Damage(1, None), leaves], Profession::Ritualist)
    };
    assert_eq!(part(Condition::Dazed), 0.0);
    let w = part(Condition::Weakness);
    assert!(w > 0.1, "{w}");
}

/// Of 306 recorded spells of ritualists 52% were on spirits, and far fewer of those of others.
#[test]
fn ritualists_use_their_spells_more_often_on_spirits() {
    // How many times as often as on the player
    let part = |by| {
        let part = part_on_a_spirit(&[Does::Damage(1, None)], by);
        part / (1.0 - part)
    };
    let by_ritualists = part(Profession::Ritualist);
    let by_others = part(Profession::Elementalist);
    assert!(
        by_ritualists > 2.0 * by_others,
        "{by_ritualists} and {by_others}"
    );
}

/// Any hit stops a trap: https://wiki.guildwars.com/wiki/Trap. Of 285 recorded traps 28% began within 4 s of a hit, simulated 35%.
#[test]
fn foes_begin_traps_less_often_while_they_are_hit() {
    let begun = |is_hit, kind| {
        let lays = |seed| {
            let nothing = Deed::new(Does::Leaves(Stay::new(ms(1))), To::Own);
            let lays = skill(5, kind, Aim::Own, [nothing]);
            let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
            let scenario = Scenario::new(map.foe(foe([lays]).health(1_000_000)));
            let scenario = scenario.player(player([]));
            let scenario = if is_hit {
                scenario.hero(HeroId(1), player([]).reach(1_200.0))
            } else {
                scenario
            };
            let sim = scenario.seed(seed).start();
            wait(&sim, 120_000);
            let begun =
                |it: &Happened| matches!(it, Happened::SkillBegun { skill, .. } if skill.0 == 5);
            sim.log().iter().filter(|it| begun(&it.what)).count()
        };
        (1..=20).map(lays).sum::<usize>() as f32
    };
    let of_trap = begun(true, SkillKind::Trap) / begun(false, SkillKind::Trap);
    let of_other = begun(true, SkillKind::Glyph) / begun(false, SkillKind::Glyph);
    assert!(of_trap < 0.8 * of_other, "{of_trap} and {of_other}");
}

/// When another skill was ready too, recorded foes took Mind Burn in 84% of 317 cases and Triple Chop in 67% of 238. Two of the same
/// kind would be the first one in half of the cases each.
#[test]
fn foes_prefer_their_elite_skill() {
    let elite = |id| {
        let real = SimSkill::real(SkillId(id), 12, Effect::Nothing).unwrap();
        let deed = Deed::new(Does::Damage(1, None), To::Target);
        real.does(SkillKind::Spell, Aim::Foe, [deed])
            .energy(0)
            .range(1_000.0)
    };
    let first = |seed| {
        let sim = start([foe([hurts(5), elite(MIND_BURN)])], player([]), seed);
        wait(&sim, 10_000);
        used(&sim).first().copied()
    };
    // Together that is 1.6 times as often as the other one, or 369 of 600, and luck alone gives 12 more or fewer
    let elites = (0..600)
        .filter(|&seed| first(seed) == Some(MIND_BURN))
        .count();
    assert!((333..405).contains(&elites), "{elites}");
}

/// Recorded foes began 78% of 3,200 fights with a skill, but hardly any with those that they rather use later. On their way to the first
/// attack they had time for each of them.
#[test]
fn a_foe_weighs_each_skill_once_against_an_attack_before_it_begins() {
    let begins_with_it = |often| {
        let first = (0..200).filter(|&seed| {
            let its = hurts(5).range(600.0).begins_fights(often);
            let foe = Foe::at(1_000.0, 0.0).health(100_000).reach(100.0);
            let sim = start([foe.fighter(unarmed()).skill(its)], player([]), seed);
            wait(&sim, 8_000);
            let begun = sim.log().into_iter().find_map(|it| match it.what {
                Happened::SkillBegun { by, .. } if by.0 != 1 => Some(true),
                Happened::Attacks { by, .. } if by.0 != 1 => Some(false),
                _ => None,
            });
            begun == Some(true)
        });
        first.count()
    };
    assert_eq!(begins_with_it(0.0), 0);
    // A quarter and a half, and luck alone gives 7 more or fewer
    let (seldom, as_often) = (begins_with_it(1.0 / 3.0), begins_with_it(1.0));
    assert!((30..70).contains(&seldom), "{seldom}");
    assert!((80..120).contains(&as_often), "{as_often}");
}

/// Recorded foes used a lead attack 142 times on whom they had just used one.
#[test]
fn foes_use_a_lead_attack_again_before_the_attack_that_follows_it() {
    let attack = |id, combo, needed| {
        let deed = Deed::new(Does::StrikeHarder(1), To::Target);
        let attack = skill(id, SkillKind::Attack, Aim::Foe, [deed]);
        attack.recharge(ms(1_000)).combo(combo, needed)
    };
    let sim = start([foe([attack(1, 1, 0), attack(2, 2, 2)])], player([]), 1);
    wait(&sim, 120_000);
    let used = used(&sim);
    assert!(used.contains(&2), "{used:?}");
    assert!(used.windows(2).any(|two| two == [1, 1]), "{used:?}");
}

/// Recorded Afflicted Rangers began 1 of 51 fights with Throw Dirt, but often used it later. DarkFeathers, whose attacks reach less
/// far, began 23% of 84 fights with a touch.
#[test]
fn foes_who_fight_from_afar_do_not_begin_by_running_up_to_touch_somebody() {
    let touches_first = |reach, seed| {
        let touch = hurts(5).range(144.0);
        let sim = start([foe([touch]).reach(reach)], player([]), seed);
        wait(&sim, 60_000);
        let first = |is: fn(&Happened) -> bool| sim.log().into_iter().find(|it| is(&it.what));
        let touch = first(|it| matches!(it, Happened::SkillUsed { .. })).unwrap();
        let attack = first(|it| matches!(it, Happened::Attacks { .. }));
        attack.is_none_or(|attack| touch.at < attack.at)
    };
    let part = |reach| (0..40).filter(|&seed| touches_first(reach, seed)).count();
    assert_eq!(part(1_200.0), 0);
    assert!(part(740.0) > 5, "{}", part(740.0));
}

/// https://wiki.guildwars.com/wiki/Teinai%27s_Wind hurts everybody and interrupts those who burn. Recorded foes used it 48 times on one
/// map, and simulated ones never did, because they waited for somebody to interrupt.
#[test]
fn what_only_interrupts_those_who_suffer_does_not_wait_for_a_skill_to_interrupt() {
    let uses = |against: Option<Against>| {
        let hurts = Deed::new(Does::Damage(1, None), To::Target);
        let stops = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
        let wind = skill(
            5,
            SkillKind::Spell,
            Aim::Foe,
            [hurts, stops.against(against)],
        );
        let sim = start([foe([wind])], player([]), 1);
        wait(&sim, 30_000);
        used(&sim).len()
    };
    assert_eq!(uses(None), 0);
    assert!(uses(Some(Against::Condition(Condition::Burning))) > 1);
}

/// Recorded foes began 50 of 55 interrupts in the first 0.75 s of the skill of their target, and simulated ones hardly used any, because
/// they only looked for a skill once in each attack.
#[test]
fn foes_who_attack_also_notice_skills_that_they_can_interrupt() {
    let stops = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
    let stop = skill(5, SkillKind::Attack, Aim::Foe, [stops]).recharge(ms(0));
    let slow = hurts(6).activation(ms(2_000)).recharge(ms(0));
    let sim = start([foe([stop])], player([slow]), 1);
    wait(&sim, 3_000);
    let before = targets(&sim, 5).len();
    for _ in 0..20 {
        use_skill(&sim, 1);
        wait(&sim, 4_000);
    }
    let uses = targets(&sim, 5).len() - before;
    assert!(uses >= 10, "{uses}");
}

/// 19 of 27 recorded uses of Disrupting Chop, which costs adrenaline, were on somebody who used no skill.
#[test]
fn foes_do_not_keep_attacks_for_adrenaline_until_they_can_interrupt() {
    let uses = |strikes: u32| {
        let stops = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
        let chop = skill(5, SkillKind::Attack, Aim::Foe, [stops]).adrenaline(strikes * 25);
        let sim = start([foe([chop])], player([]), 1);
        wait(&sim, 60_000);
        targets(&sim, 5).len()
    };
    assert_eq!(uses(0), 0);
    assert!(uses(2) > 2);
}

fn around(range: f32) -> To {
    To::FoesAround {
        range,
        with_target: true,
        most: None,
    }
}

/// How many of its skills a foe that is this far from the player uses in a minute, in ten fights.
fn uses_from(away: f32, make: impl Fn() -> SimSkill) -> usize {
    let uses = (0..10).map(|seed| {
        let foe = Foe::at(away, 0.0).health(100_000).reach(1_000.0);
        let foe = foe.fighter(unarmed().speed(0.0)).skill(make());
        let sim = start([foe], player([]), seed);
        wait(&sim, 60_000);
        used(&sim).len()
    });
    uses.sum()
}

/// Recorded foes began 2 of 72 such skills with nobody near: Inferno, Aftershock, Unholy Feast, Shockwave and "None Shall Pass!".
#[test]
fn foes_seldom_use_what_harms_only_those_around_them_while_nobody_is_there() {
    let inferno = || {
        let burns = Deed::new(Does::Damage(1, None), around(156.0));
        skill(5, SkillKind::Spell, Aim::Own, [burns])
    };
    let shout = || {
        let falls = Deed::new(Does::KnockDown(ms(2_000)), around(252.0));
        let faster = Deed::new(Does::RechargeBy(Which::This, ms(1_000)), To::Own);
        skill(5, SkillKind::Shout, Aim::Own, [falls, faster])
    };
    // Grenth's Fingers: all 8 recorded ones were begun with somebody within 232
    let fingers = || {
        let freezes = Deed::new(Does::Damage(1, None), around(252.0));
        let hands_out = Deed::new(Does::HandOutConditions(1, 252.0), To::Own);
        let stay = Stay::new(ms(5_000)).gives(Gives::StrikeAs(DamageKind::Cold));
        let stay = stay.on(When::Ends, hands_out);
        let leaves = Deed::new(Does::Leaves(stay), To::Own);
        skill(5, SkillKind::Enchantment, Aim::Own, [freezes, leaves])
    };
    for make in [inferno as fn() -> SimSkill, shout, fingers] {
        let (far, near) = (uses_from(900.0, make), uses_from(100.0, make));
        assert!(15 * far < near, "{far} and {near}");
    }
}

/// "None Shall Pass!" knocks down those near who move, and somebody fell in 44 of 50 recorded uses.
#[test]
fn foes_keep_a_shout_against_those_who_move_until_somebody_does() {
    let uses = |walks: bool| {
        let uses = (0..10).map(|seed| {
            let falls = Deed::new(Does::KnockDown(ms(2_000)), around(252.0));
            let falls = falls.against([Against::Moving]);
            let faster = Deed::new(Does::RechargeBy(Which::This, ms(1_000)), To::Own);
            let foe = Foe::at(100.0, 0.0).health(100_000).reach(1_000.0);
            let foe = foe.fighter(unarmed().speed(0.0));
            let shout = skill(5, SkillKind::Shout, Aim::Own, [falls, faster]);
            let sim = start([foe.skill(shout)], player([]), seed);
            for turn in 0..60 {
                let to = Position::new(if turn % 2 == 0 { 200.0 } else { 0.0 }, 0.0);
                if walks {
                    sim.send(&Command::Move(to)).unwrap();
                }
                wait(&sim, 1_000);
            }
            used(&sim).len()
        });
        uses.sum::<usize>()
    };
    let (standing, walking) = (uses(false), uses(true));
    assert!(15 * standing < walking, "{standing} and {walking}");
}

/// With somebody beside them recorded foes touched it in 47% of 720 choices after a skill, although other spells were ready.
#[test]
fn foes_prefer_to_touch_somebody_beside_them() {
    let touches_first = |range| {
        let first = (0..200).filter(|&seed| {
            let skills = [hurts(5).range(range), hurts(6), hurts(7), hurts(8)];
            let foe = Foe::at(100.0, 0.0).health(100_000).reach(1_000.0);
            let foe = foe.fighter(unarmed().speed(0.0));
            let foe = skills.into_iter().fold(foe, Foe::skill);
            let sim = start([foe], player([]), seed);
            wait(&sim, 5_000);
            used(&sim).first() == Some(&5)
        });
        first.count()
    };
    let (touch, spell) = (touches_first(144.0), touches_first(1_000.0));
    assert!((30..70).contains(&spell), "{spell}");
    assert!((80..140).contains(&touch), "{touch}");
}

/// In recordings of 21 maps something else than another skill came after 92% of the attack skills from afar of foes that had attacked before,
/// and after 86% of those by hand.
#[test]
fn foes_mostly_attack_after_an_attack_skill() {
    let mut after = (0, 0);
    for seed in 0..20 {
        let strikes = Deed::new(Does::StrikeHarder(1), To::Target);
        let attack = skill(5, SkillKind::Attack, Aim::Foe, [strikes]).recharge(ms(0));
        let sim = start([foe([attack])], player([]), seed);
        wait(&sim, 60_000);
        let log = sim.log();
        let deeds = log.iter().filter_map(|it| match it.what {
            Happened::SkillBegun { .. } => Some((it.at, true)),
            Happened::Attacks { by, .. } if by.0 != 1 => Some((it.at, false)),
            _ => None,
        });
        // An attack skill is told as an attack too
        let mut deeds: Vec<_> = deeds.collect();
        deeds.dedup_by_key(|it| it.0);
        for next in deeds.windows(2).filter(|it| it[0].1).map(|it| it[1].1) {
            after.0 += u32::from(!next);
            after.1 += 1;
        }
    }
    let part = after.0 as f32 / after.1 as f32;
    assert!((0.8..0.97).contains(&part), "{part} of {}", after.1);
}

/// The skill of a hero that stands beside the player, with two foes that have so much health and lose 500 at the beginning. The player
/// has called one of them. Tells on which of them the skill was used.
fn hero_uses_on(
    health: [u32; 2],
    target: usize,
    make: impl Fn() -> SimSkill,
    seed: u64,
) -> Vec<usize> {
    let hits = Deed::new(
        Does::Damage(500, None),
        To::FoesNear {
            range: 1_500.0,
            most: None,
        },
    );
    let hits = skill(1, SkillKind::Other, Aim::Own, [hits]).recharge(LONG);
    let foes = health.into_iter().zip([-100.0, 100.0]);
    let foes = foes.map(|(health, y)| {
        let foe = Foe::at(900.0, y).health(health).reach(1_000.0);
        foe.fighter(unarmed().speed(0.0))
    });
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let map = foes.fold(map, Map::foe);
    let hero = player([make()]);
    let sim = Scenario::new(map)
        .player(player([hits]))
        .hero(HeroId(1), hero)
        .seed(seed)
        .start();
    let ids: Vec<_> = sim.world(|world| world.foes().iter().map(|foe| foe.id).collect());
    sim.send(&Command::CallTarget(ids[target])).unwrap();
    use_skill(&sim, 1);
    wait(&sim, 20_000);
    let targets = targets(&sim, 5).into_iter();
    targets
        .filter_map(|target| ids.iter().position(|id| *id == target))
        .collect()
}

/// https://wiki.guildwars.com/wiki/Signet_of_Lost_Souls: "Heroes use this skill against foes with less than 50% health, even when full
/// on health and energy." https://wiki.guildwars.com/wiki/Hero_behavior: "heroes will refrain completely from using them on any other target
/// than their locked target". So were 2,525 of 2,537 recorded ones.
#[test]
fn heroes_use_signet_of_lost_souls_only_on_their_target_below_half_of_its_health() {
    let signet = || {
        let gains = [Does::Heal(80), Does::GainEnergy(8)];
        let below = |does| Deed::new(does, To::Own).against([Against::HealthBelow(50)]);
        skill(5, SkillKind::Signet, Aim::Foe, gains.map(below))
    };
    // Of 100,000 nearly all is left, and of 900 less than half
    for seed in 0..5 {
        assert!(hero_uses_on([100_000, 100_000], 1, signet, seed).is_empty());
        assert!(hero_uses_on([100_000, 900], 0, signet, seed).is_empty());
        let used = hero_uses_on([100_000, 900], 1, signet, seed);
        assert!(
            !used.is_empty() && used.iter().all(|it| *it == 1),
            "{used:?}"
        );
    }
}

fn ancestors_rage() -> SimSkill {
    let real = SimSkill::real(SkillId(1246), 12, Effect::Nothing).unwrap();
    let hurts = Deed::new(Does::Damage(1, None), around(156.0));
    let later = Does::Leaves(Stay::new(ms(1_000)).on(When::Ends, hurts));
    real.does(SkillKind::Other, Aim::Ally, [Deed::new(later, To::Target)])
}

/// "Can be used on allied spirits", https://wiki.guildwars.com/wiki/Ancestors%27_Rage. Of 73 recorded ones with as many foes beside
/// somebody of the party as beside a spirit or minion 65 were for the party, and with foes only beside spirits all 8 were for these.
#[test]
fn heroes_use_ancestors_rage_on_the_first_of_those_with_the_most_foes() {
    let used_on = |stays: bool| {
        let calls = |id, does| {
            let calls = skill(id, SkillKind::Other, Aim::Own, [Deed::new(does, To::Own)]);
            calls.recharge(LONG)
        };
        let spirit = calls(1, Does::Summon(Spirit::new(20, LONG)));
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let map = [(100.0, 0.0), (0.0, 100.0)]
            .iter()
            .fold(map, |map, (x, y)| {
                let foe = Foe::at(*x, *y).health(100_000).reach(144.0);
                map.foe(foe.fighter(unarmed().speed(0.0)).moves(Moves::Never))
            });
        let sim = Scenario::new(map)
            .player(player([spirit]))
            .hero(HeroId(1), player([ancestors_rage().energy(0)]))
            .start();
        let slot = SkillSlot::new(1).unwrap();
        sim.send(&Command::UseSkill { slot, target: None }).unwrap();
        wait(&sim, 1_000);
        let before = targets(&sim, 1246).len();
        for _ in 0..200 {
            sim.world(|world| {
                let hero = world.heroes()[0].id;
                world.put(hero, Position::new(-600.0, 0.0));
                if !stays {
                    world.put_player(Position::new(-600.0, 100.0));
                }
            });
            wait(&sim, 100);
        }
        let player = sim.world(|world| world.player().unwrap().id);
        let all = targets(&sim, 1246).split_off(before);
        all.iter().map(|it| *it == player).collect::<Vec<_>>()
    };
    let (beside_both, beside_spirit) = (used_on(true), used_on(false));
    assert!(!beside_both.is_empty() && beside_both.iter().all(|it| *it));
    assert!(!beside_spirit.is_empty() && !beside_spirit.contains(&true));
}

/// https://wiki.guildwars.com/wiki/Ancestors%27_Rage: "Heroes will only use Ancestors' Rage if more than one foe is adjacent to the
/// target."
#[test]
fn heroes_keep_ancestors_rage_until_two_foes_are_beside_somebody() {
    let uses = |foes: &[(f32, f32)]| {
        let rage = ancestors_rage();
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let foes = foes.iter().map(|(x, y)| {
            let foe = Foe::at(*x, *y).health(100_000).reach(144.0);
            foe.fighter(unarmed().speed(0.0))
        });
        let map = foes.fold(map, Map::foe);
        let hero = player([rage.energy(0)]);
        let sim = Scenario::new(map)
            .player(player([]))
            .hero(HeroId(1), hero)
            .start();
        wait(&sim, 30_000);
        used(&sim).len()
    };
    assert_eq!(uses(&[(100.0, 0.0)]), 0);
    assert!(uses(&[(100.0, 0.0), (0.0, 100.0)]) > 0);
}

/// With one member of the party hurt and another one with a condition, recorded Mend Body and Soul was for the one with the condition 78
/// of 81 times, but only one of three times when the hurt one was close to death.
#[test]
fn heroes_cure_before_they_heal_unless_somebody_is_dying() {
    let is_for_player = |health: f32| {
        let mends = [Does::Heal(1), Does::RemoveConditions];
        let mends = mends.map(|does| Deed::new(does, To::Target));
        let mends = skill(5, SkillKind::Spell, Aim::Ally, mends).recharge(LONG);
        let bleeds = Does::Leaves(Stay::condition(Condition::Bleeding, LONG));
        let bleeds = skill(1, SkillKind::Other, Aim::Own, [Deed::new(bleeds, To::Own)]);
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let sim = Scenario::new(map)
            .player(player([]))
            .hero(HeroId(1), player([mends, bleeds.recharge(LONG)]))
            .start();
        let own = sim.world(|world| {
            let own = world.player().unwrap().id;
            world.set_health(own, health);
            own
        });
        let hero = HeroIndex::new(1).unwrap();
        let slot = SkillSlot::new(2).unwrap();
        sim.send(&Command::UseHeroSkill {
            hero,
            slot,
            target: None,
        })
        .unwrap();
        wait(&sim, 5_000);
        targets(&sim, 5) == [own]
    };
    assert!(!is_for_player(0.6));
    assert!(is_for_player(0.3));
}

/// Life gave recorded parties 140 points 4,366 of 4,514 times: heroes let it live for its whole 20 s, and foes don't.
#[test]
fn heroes_wait_for_the_end_of_life_before_they_use_it_again() {
    let life = || {
        let spirit = Deed::new(Does::Summon(Spirit::new(10, ms(40_000))), To::Own);
        let life = skill(5, SkillKind::Ritual, Aim::Own, [spirit]);
        life.renewed()
    };
    let uses = |foes: Foe, hero: Character| {
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foes);
        let sim = Scenario::new(map)
            .player(player([]))
            .hero(HeroId(1), hero)
            .start();
        wait(&sim, 35_000);
        targets(&sim, 5).len()
    };
    assert_eq!(uses(foe([]), player([life()])), 1);
    assert!(uses(foe([life()]), player([])) > 1);
    assert!(uses(foe([life()]), player([])) > 1);
}

/// With somebody below 80% of its health and a healing spell ready, recorded healers of eighteen maps healed in 74% of 1,729 choices.
#[test]
fn heroes_mostly_but_not_always_heal_first() {
    let first = |seed| {
        let hits = Deed::new(Does::Damage(60_000, None), To::Target);
        let hits = skill(1, SkillKind::Spell, Aim::Foe, [hits]).recharge(LONG);
        let heals = Deed::new(Does::Heal(1), To::Target);
        let heals = skill(5, SkillKind::Spell, Aim::Ally, [heals]).recharge(LONG);
        let hero = player([heals, hurts(6).recharge(ms(0))]);
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe([hits]));
        let sim = Scenario::new(map)
            .player(player([]))
            .hero(HeroId(1), hero)
            .seed(seed)
            .start();
        wait(&sim, 20_000);
        used(&sim)
    };
    let used: Vec<_> = (0..200).map(first).collect();
    let after = used.iter().filter_map(|it| it.split(|id| *id == 1).nth(1));
    let next: Vec<_> = after.filter_map(|it| it.first()).collect();
    let healed = next.iter().filter(|it| ***it == 5).count() as f32 / next.len() as f32;
    assert!(next.len() > 20, "{}", next.len());
    assert!((0.6..0.95).contains(&healed), "{healed} of {}", next.len());
}

/// 26 recorded Afflicted Monks used Draw Conditions once, and simulated ones 53 times, with nobody who had a condition.
#[test]
fn conditions_are_only_drawn_from_somebody_who_has_one() {
    let uses = |is_ill: bool| {
        let draws = Deed::new(Does::TakeConditions(u32::MAX), To::Target);
        let draws = skill(5, SkillKind::Spell, Aim::OtherAlly, [draws]);
        let leaves = Does::Leaves(Stay::condition(Condition::Weakness, LONG));
        let weakens = skill(
            1,
            SkillKind::Spell,
            Aim::Foe,
            [Deed::new(leaves, To::Target)],
        );
        let monk = Foe::at(900.0, 100.0).health(100_000).reach(1_000.0);
        let monk = monk.fighter(unarmed()).skill(draws);
        let sim = start([foe([]), monk], player([weakens]), 1);
        if is_ill {
            use_skill(&sim, 1);
        }
        wait(&sim, 20_000);
        used(&sim).iter().filter(|id| **id == 5).count()
    };
    assert_eq!(uses(false), 0);
    assert!(uses(true) > 0);
}

/// Recorded foes whose target was out of reach of their weapon had a skill ready and began an attack next in 5% of 865 cases. Those with a
/// wand or a bow did so in 22% of 6,493 cases, if they had not attacked before in that fight. Here they have more skills ready than most.
#[test]
fn foes_use_one_skill_after_the_other_while_their_weapon_does_not_reach() {
    let skills_in_a_row = |reach| {
        let begun = (0..240).flat_map(|seed| {
            let foe = Foe::at(800.0, 0.0).health(100_000).reach(reach);
            let foe = foe.fighter(unarmed().energy(1_000).speed(0.0));
            let skills = [hurts(5), hurts(6), hurts(7)];
            let skills = skills.map(|it| it.activation(ms(1_000)).recharge(ms(20_000)));
            let sim = start([skills.into_iter().fold(foe, Foe::skill)], player([]), seed);
            wait(&sim, 15_000);
            let log = sim.log();
            let begun = log.iter().filter_map(|it| match it.what {
                Happened::SkillBegun { .. } => Some(it.at),
                _ => None,
            });
            let begun: Vec<_> = begun.collect();
            let gaps = begun.windows(2).map(|two| two[1] - two[0]);
            // They look 2 s after the beginning of the last one, and some up to 0.45 s later
            gaps.map(|gap| gap < ms(2_500)).collect::<Vec<_>>()
        });
        let begun: Vec<bool> = begun.collect();
        begun.iter().filter(|it| **it).count() as f32 / begun.len() as f32
    };
    let (far, near) = (skills_in_a_row(144.0), skills_in_a_row(1_000.0));
    assert!(far > 0.9, "{far}");
    assert!((0.55..0.9).contains(&near), "{near}");
}

/// How often a foe uses a skill on a player who holds a sword or no such weapon, in a minute.
fn uses_on_weapon(make: &SimSkill, has_sword: bool, is_hard: bool, health: f32) -> usize {
    let fighter = match has_sword {
        true => unarmed().weapon_rank("Swordsmanship", 12),
        false => unarmed(),
    };
    uses_on(make, player([]).fighter(fighter), is_hard, health)
}

/// The same with this player.
fn uses_on(make: &SimSkill, player: Character, is_hard: bool, health: f32) -> usize {
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe([make.clone()]));
    let scenario = Scenario::new(map).player(player);
    let scenario = match is_hard {
        true => scenario.hard_mode(),
        false => scenario,
    };
    let sim = scenario.start();
    sim.world(|world| world.set_health(world.player().unwrap().id, health));
    wait(&sim, 60_000);
    used(&sim).len()
}

/// "The AI will only use this skill on a foe wielding a martial weapon", <https://wiki.guildwars.com/wiki/Throw_Dirt>, and Backfire on one
/// with a staff or wand, <https://wiki.guildwars.com/wiki/Backfire>. Chaos Storm is so only in normal mode, and Illusion of Pain is for
/// those below two thirds of their health.
#[test]
fn foes_use_some_skills_only_on_whom_the_wiki_says() {
    let (throw_dirt, backfire, chaos_storm) = (hurts(424), hurts(28), hurts(77));
    let uses = |skill, has_sword, is_hard| uses_on_weapon(skill, has_sword, is_hard, 1.0) > 0;
    for is_hard in [false, true] {
        assert!(uses(&throw_dirt, true, is_hard));
        assert!(!uses(&throw_dirt, false, is_hard));
        assert!(!uses(&backfire, true, is_hard));
        assert!(uses(&backfire, false, is_hard));
        assert!(uses(&chaos_storm, false, is_hard));
        assert_eq!(uses(&chaos_storm, true, is_hard), is_hard);
    }
    let illusion_of_pain = hurts(879);
    assert_eq!(uses_on_weapon(&illusion_of_pain, false, true, 0.8), 0);
    assert!(uses_on_weapon(&illusion_of_pain, false, true, 0.5) > 0);
}

/// None of 26 recorded Backfires was on a mesmer, though the mesmers of the party held wands as all others did.
#[test]
fn foes_do_not_use_backfire_on_mesmers() {
    let uses = |primary| {
        let player = player([]).professions(primary, None);
        uses_on(&hurts(28), player, true, 1.0)
    };
    assert_eq!(uses(Profession::Mesmer), 0);
    assert!(uses(Profession::Ritualist) > 0);
}

/// Two foes with these parts of their health, of whom the first has the skill, and how often it uses it in 20 s.
fn uses_with_health(make: SimSkill, health: [f32; 2]) -> usize {
    let sim = start([foe([make]), foe([])], player([]), 1);
    sim.world(|world| {
        let foes: Vec<_> = world.foes().iter().map(|it| it.id).collect();
        for (id, part) in foes.into_iter().zip(health) {
            world.set_health(id, part);
        }
    });
    wait(&sim, 20_000);
    used(&sim).len()
}

/// Three quarters of 21 recorded Healing Signets were used below 47% of the health, and 90% of 43 Ether Feasts below 70%. "AI will use
/// Heaven's Delight when 2 party members are below 75% health or as a self heal when below 50% health",
/// <https://wiki.guildwars.com/wiki/Heaven%27s_Delight>.
#[test]
fn foes_keep_some_skills_until_they_are_hurt_enough() {
    let own = |id| {
        let heals = Deed::new(Does::Heal(1), To::Own);
        skill(id, SkillKind::Spell, Aim::Own, [heals])
    };
    let signet = || own(1);
    assert_eq!(uses_with_health(signet(), [0.7, 1.0]), 0);
    assert!(uses_with_health(signet(), [0.4, 1.0]) > 0);
    // Any other one is used below 82%
    assert!(uses_with_health(own(5), [0.7, 1.0]) > 0);

    // It gives health without healing: 35 of 36 recorded ones were below 95% of the health, and simulated ones used it unhurt
    let second_wind = || {
        let gives = [Does::GainEnergy(4), Does::GainHealth(23)];
        let gives = gives.map(|it| Deed::new(it, To::Own));
        skill(1088, SkillKind::Spell, Aim::Own, gives)
    };
    assert_eq!(uses_with_health(second_wind(), [1.0, 1.0]), 0);
    assert!(uses_with_health(second_wind(), [0.7, 1.0]) > 0);

    let feast = || at_foe(40, Does::Damage(1, None));
    assert_eq!(uses_with_health(feast(), [0.8, 1.0]), 0);
    assert!(uses_with_health(feast(), [0.5, 1.0]) > 0);

    let delight = || {
        let heals = Deed::new(Does::Heal(1), To::Party(1_012.0));
        skill(1117, SkillKind::Spell, Aim::Own, [heals])
    };
    assert_eq!(uses_with_health(delight(), [0.7, 1.0]), 0);
    assert!(uses_with_health(delight(), [0.7, 0.7]) > 0);
    assert!(uses_with_health(delight(), [0.4, 1.0]) > 0);
}

/// With a healing skill for itself ready it was the next deed of a recorded foe in 18% of 685 cases at 70 to 80% of its health, and in 41%
/// of 1,589 cases below 60%.
#[test]
fn badly_wounded_foes_heal_themselves_more_often() {
    let heals = |health: f32| {
        let heals = Deed::new(Does::Heal(1), To::Own);
        let heals = skill(5, SkillKind::Spell, Aim::Own, [heals]).recharge(ms(4_000));
        let others = [6, 7, 8].map(|id| at_foe(id, Does::Damage(1, None)).recharge(ms(4_000)));
        let sim = start([foe([heals].into_iter().chain(others))], player([]), 1);
        let foe = sim.world(|world| world.foes()[0].id);
        for _ in 0..200 {
            sim.world(|world| world.set_health(foe, health));
            wait(&sim, 1_000);
        }
        let used = used(&sim);
        used.iter().filter(|id| **id == 5).count() as f32 / used.len() as f32
    };
    let (wounded, badly) = (heals(0.75), heals(0.45));
    assert!(wounded < 0.3, "{wounded}");
    assert!(badly > 1.2 * wounded, "{badly} and {wounded}");
}

/// Of 105 recorded uses of Endure Pain 104 came within 4 s after a wound, and all 87 of Escape. Simulated foes used them on their way.
#[test]
fn foes_protect_themselves_only_after_they_were_hurt() {
    let uses = |gives, is_hurt: bool| {
        let protects = Deed::new(Does::Leaves(Stay::new(ms(5_000)).gives(gives)), To::Own);
        let protects = skill(5, SkillKind::Stance, Aim::Own, [protects]).recharge(ms(0));
        let hits = at_foe(1, Does::Damage(1, None)).recharge(ms(0));
        let sim = start([foe([protects])], player([hits]), 1);
        for _ in 0..10 {
            if is_hurt {
                use_skill(&sim, 1);
            }
            wait(&sim, 2_000);
        }
        used(&sim).iter().filter(|id| **id == 5).count()
    };
    for gives in [Gives::Block(75), Gives::Health(300)] {
        assert_eq!(uses(gives, false), 0);
        assert!(uses(gives, true) > 0);
    }
    // Anything else is used at any time
    assert!(uses(Gives::FasterMove(33), false) > 0);
}

/// Recorded foes used 72 of 85 Primal Rages in a fight, but 9 of 10 Onslaughts on their way to it.
#[test]
fn foes_use_an_enchantment_that_makes_them_faster_before_they_fight() {
    let uses = |kind, stay: Stay| {
        let helps = skill(5, kind, Aim::Own, [Deed::new(Does::Leaves(stay), To::Own)]);
        // It cannot get there
        let foe = Foe::at(900.0, 0.0).health(100_000);
        let foe = foe.fighter(unarmed().speed(0.0)).skill(helps);
        let sim = start([foe], player([]), 1);
        wait(&sim, 20_000);
        used(&sim).len()
    };
    let attacks = || Stay::new(ms(5_000)).gives(Gives::FasterAttack(25));
    let both = || attacks().gives(Gives::FasterMove(25));
    assert!(uses(SkillKind::Enchantment, both()) > 0);
    assert_eq!(uses(SkillKind::Stance, both()), 0);
    assert_eq!(uses(SkillKind::Enchantment, attacks()), 0);
}

/// Simulated foes used Plague Touch three times as often as recorded ones, also while they had nothing to pass on.
#[test]
fn conditions_are_only_passed_on_by_somebody_who_has_one() {
    let uses = |is_ill: bool| {
        let passes_on = at_foe(5, Does::GiveConditions(3));
        let leaves = Does::Leaves(Stay::condition(Condition::Weakness, LONG));
        let sim = start([foe([passes_on])], player([at_foe(1, leaves)]), 1);
        if is_ill {
            use_skill(&sim, 1);
        }
        wait(&sim, 20_000);
        used(&sim).iter().filter(|id| **id == 5).count()
    };
    assert_eq!(uses(false), 0);
    assert!(uses(true) > 0);
}

/// Recorded foes used Bull's Strike, Counter Blow and Axe Rake 5 times near the party, and simulated ones 45 times, on anybody.
#[test]
fn foes_seldom_use_an_attack_that_does_nothing_more_to_its_target() {
    let uses = |against: Option<Against>| {
        let strikes = Deed::new(Does::StrikeHarder(9), To::Target).against(against);
        let attack = skill(5, SkillKind::Attack, Aim::Foe, [strikes]).recharge(ms(0));
        let sim = start([foe([attack])], player([]), 1);
        wait(&sim, 300_000);
        used(&sim).len()
    };
    // The player stands still
    let (moving, all) = (uses(Some(Against::Moving)), uses(None));
    assert!(moving * 4 < all, "{moving} and {all}");
}

/// How often the next deed of a foe is a skill again: after one in a row at the beginning of its fight, and after one that came between
/// attacks. It has more skills ready than it can use.
fn next_is_a_skill(reach: f32) -> [f32; 2] {
    let mut counts = [[0; 2]; 2];
    for seed in 0..60 {
        let skills = (1..=8).map(|id| hurts(id).recharge(ms(20_000)).range(1_000.0));
        let foe = foe(skills).reach(reach);
        let sim = start([foe], player([]), seed);
        wait(&sim, 40_000);
        let deeds = sim.log().into_iter().filter_map(|it| match it.what {
            Happened::SkillBegun { by, .. } if by.0 != 1 => Some(true),
            Happened::Attacks { by, .. } if by.0 != 1 => Some(false),
            _ => None,
        });
        let deeds: Vec<bool> = deeds.collect();
        let begins = deeds.iter().take_while(|it| **it).count();
        for next in 1..=begins.min(deeds.len() - 1) {
            counts[0][usize::from(deeds[next])] += 1;
        }
        for three in deeds[begins..].windows(3).filter(|it| !it[0] && it[1]) {
            counts[1][usize::from(three[2])] += 1;
        }
    }
    counts.map(|[attack, skill]| skill as f32 / (attack + skill) as f32)
}

/// Of 6,493 recorded skills with no attack before them in the fight 78% were followed by another one, and 10% of 5,108 that came after an
/// attack. By hand it was 95% of 758 and 37% of 941, and here there are always more skills ready than there.
#[test]
fn foes_use_one_skill_after_the_other_only_until_their_first_attack() {
    for (reach, most) in [(1_000.0, 0.2), (100.0, 0.55)] {
        let [begins, later] = next_is_a_skill(reach);
        assert!(begins > 0.7, "{begins} within {reach}");
        assert!(later < most, "{later} within {reach}");
    }
}

/// After a spell that a foe who fights hand to hand used between its attacks, an attack skill came next in 26% of 201 recorded cases with
/// one ready, and after an attack skill a spell in 5% of 607. Here all of them are ready more often. Before foes looked for a skill at
/// their next blow, and passed over most spells after an attack skill, it was 2 and 30%.
#[test]
fn by_hand_an_attack_skill_often_follows_a_spell_and_a_spell_seldom_an_attack_skill() {
    let (mut after_spell, mut after_attack_skill) = ([0, 0], [0, 0]);
    for seed in 0..60 {
        let strikes = |id| {
            let harder = Deed::new(Does::StrikeHarder(9), To::Target);
            skill(id, SkillKind::Attack, Aim::Foe, [harder])
        };
        let skills = [
            strikes(1),
            strikes(2),
            strikes(3),
            hurts(4),
            hurts(5),
            hurts(6),
        ];
        let sim = start([foe(skills).reach(100.0)], player([]), seed);
        wait(&sim, 60_000);
        let deeds = sim.log().into_iter().filter_map(|it| match it.what {
            Happened::SkillBegun { by, skill, .. } if by.0 != 1 => Some((it.at, skill.0)),
            Happened::Attacks { by, .. } if by.0 != 1 => Some((it.at, 0)),
            _ => None,
        });
        // An attack skill is told as an attack too
        let mut deeds: Vec<_> = deeds.collect();
        deeds.dedup_by_key(|it| it.0);
        let (is_spell, is_blow) = (|id: u32| id > 3, |id: u32| (1..=3).contains(&id));
        for three in deeds.windows(3) {
            let [before, last, next] = [three[0].1, three[1].1, three[2].1];
            if is_spell(last) && !is_spell(before) {
                after_spell[usize::from(is_blow(next))] += 1;
            } else if is_blow(last) {
                after_attack_skill[usize::from(is_spell(next))] += 1;
            }
        }
    }
    let part = |[others, these]: [i32; 2]| these as f32 / (others + these) as f32;
    let (blow, spell) = (part(after_spell), part(after_attack_skill));
    assert!(blow > 0.06, "{blow}");
    assert!(spell < 0.2, "{spell}");
}

/// Recorded rangers used Escape at one of twelve chances, and foes with Song of the Mists at more than half.
#[test]
fn foes_are_more_eager_to_use_some_skills_than_others() {
    let uses = |often| {
        let used_with = |seed| {
            let skill = hurts(5).recharge(ms(8_000)).eager(often);
            let sim = start([foe([skill])], player([]), seed);
            wait(&sim, 600_000);
            used(&sim).len()
        };
        (1..=5).map(used_with).sum::<usize>()
    };
    let (seldom, usual, often) = (uses(0.1), uses(1.0), uses(5.0));
    assert!(seldom > 0 && 2 * seldom < usual, "{seldom} and {usual}");
    assert!(often > usual, "{often} and {usual}");
}

/// "AI will use this for the damage and not the interrupt", <https://wiki.guildwars.com/wiki/Punishing_Shot>, and "Normal mode foe AI will
/// only use this skill to interrupt spells", <https://wiki.guildwars.com/wiki/Savage_Shot>.
#[test]
fn foes_do_not_keep_punishing_shot_and_use_savage_shot_only_on_spells_in_normal_mode() {
    let uses = |id, kind: Option<SkillKind>, is_hard| {
        let stops = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
        let shot = skill(id, SkillKind::Attack, Aim::Foe, [stops]).recharge(ms(0));
        let own = kind.map(|kind| {
            let hurts = Deed::new(Does::Damage(1, None), To::Target);
            let slow = skill(6, kind, Aim::Foe, [hurts]);
            slow.activation(ms(3_000)).recharge(ms(0))
        });
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe([shot]));
        let scenario = Scenario::new(map).player(player(own.clone()));
        let sim = match is_hard {
            true => scenario.hard_mode().start(),
            false => scenario.start(),
        };
        for _ in 0..20 {
            if own.is_some() {
                use_skill(&sim, 1);
            }
            wait(&sim, 4_000);
        }
        targets(&sim, id).len()
    };
    assert!(uses(409, None, false) > 5);
    assert_eq!(uses(426, None, false), 0);
    assert!(uses(426, Some(SkillKind::Spell), false) > 5);
    assert_eq!(uses(426, Some(SkillKind::Signet), false), 0);
    assert!(uses(426, Some(SkillKind::Signet), true) > 5);
}

/// "The AI will prioritize targets with foes in range", <https://wiki.guildwars.com/wiki/Shatter_Hex>.
#[test]
fn shatter_hex_is_for_an_ally_with_foes_beside_it() {
    let hexes = Deed::new(
        Does::Leaves(Stay::new(LONG)),
        To::FoesNear {
            range: 1_500.0,
            most: None,
        },
    );
    let hexes = skill(1, SkillKind::Hex, Aim::Own, [hexes]).recharge(LONG);
    let shatter = skill(
        67,
        SkillKind::Spell,
        Aim::Ally,
        [
            Deed::new(Does::RemoveHex, To::Target),
            Deed::new(Does::Damage(1, None), around(252.0)),
        ],
    );
    let still = |x: f32| {
        let foe = Foe::at(x, 0.0).health(100_000).reach(1_000.0);
        foe.fighter(unarmed().speed(0.0))
    };
    let mesmer = still(900.0).skill(shatter);
    // The one in the middle comes last
    let sim = start([mesmer, still(950.0), still(100.0)], player([hexes]), 1);
    let beside = sim.world(|world| world.foes()[2].id);
    use_skill(&sim, 1);
    wait(&sim, 20_000);
    assert_eq!(targets(&sim, 67).first(), Some(&beside));
}

/// The pages of Nightmare Weapon ("only on characters wielding martial weapons"), Splinter Weapon and Weapon of Quickening
/// ("on spellcasting professions"). In recordings 75 of 79 Splinter Weapons of foes were on fighters and none of 137 Weapons of Quickening,
/// and most of them on somebody whom nobody had hurt. Here the player hurts the first one, an elementalist.
#[test]
fn what_helps_attacks_is_for_fighters_and_what_helps_spells_for_casters() {
    use Profession::{Elementalist, Ritualist, Warrior};
    let helped = |stay: Stay, professions: [Profession; 3]| {
        let helps = Deed::new(Does::Leaves(stay), To::Target);
        let helps = skill(9, SkillKind::Weapon, Aim::Ally, [helps]).recharge(ms(5_000));
        let [first, second, third] = professions;
        let foes = [
            foe([]).profession(first),
            foe([]).profession(second),
            foe([helps]).profession(third),
        ];
        let sim = start(foes, player([]), 1);
        attack(&sim);
        wait(&sim, 100_000);
        let ids: Vec<_> = sim.world(|world| world.foes().iter().map(|foe| foe.id).collect());
        let place = |target| ids.iter().position(|id| *id == target);
        let mut places: Vec<_> = targets(&sim, 9).into_iter().filter_map(place).collect();
        places.sort_unstable();
        places.dedup();
        places
    };
    let stay = || Stay::new(ms(3_000));
    let steals = stay().on(When::Hits, Deed::new(Does::StealHealth(1), To::Target));
    let splinters = stay().on(When::Hits, Deed::new(Does::Damage(1, None), around(166.0)));
    let interrupts = Does::Interrupt { only_spells: false };
    let wails = stay().on(When::Hits, Deed::new(interrupts, To::Target));
    let quickens = stay().gives(Gives::FasterRecharge(Which::Spells, 33));

    let with_warrior = [Elementalist, Warrior, Ritualist];
    assert_eq!(helped(steals.clone(), with_warrior), [1]);
    assert_eq!(helped(splinters.clone(), with_warrior), [1]);
    assert_eq!(helped(quickens, with_warrior), [0, 2]);
    assert_eq!(helped(wails, with_warrior), [0, 1, 2]);
    // Without a fighter Nightmare Weapon still steals health
    let casters = [Elementalist, Ritualist, Ritualist];
    assert_eq!(helped(steals, casters), [0, 1, 2]);
    assert!(helped(splinters, casters).is_empty());
}

/// "Heroes will only cast Brutal Weapon on party members who are engaged in combat and are wielding a martial weapon",
/// <https://wiki.guildwars.com/wiki/Brutal_Weapon>. It makes attacks stronger while there is no enchantment on the holder. Here the
/// player hurts another one.
#[test]
fn a_weapon_that_is_stronger_without_enchantments_is_for_who_fights_beside_a_foe() {
    let harder = Stay::new(ms(3_000)).gives_while(While::NotEnchanted, Gives::StrikeHarder(1));
    let brutal = Deed::new(Does::Leaves(harder), To::Target);
    let brutal = skill(9, SkillKind::Weapon, Aim::Ally, [brutal]).recharge(ms(5_000));
    let by_hand = Foe::at(100.0, 0.0).health(100_000).fighter(unarmed());
    let sim = start([foe([]), by_hand, foe([brutal])], player([]), 1);
    let beside = sim.world(|world| world.foes()[1].id);
    attack(&sim);
    wait(&sim, 60_000);
    let targets = targets(&sim, 9);
    assert!(targets.len() > 3, "{targets:?}");
    assert!(targets.iter().all(|it| *it == beside), "{targets:?}");
}

/// How often a foe uses the skill in 200 s on a party that stands close together, with so many heroes beside the player.
/// The player uses its own skill at the beginning.
fn uses_on_group(skill: SimSkill, heroes: u8, own: Option<SimSkill>, seed: u64) -> usize {
    let has_skill = own.is_some();
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe([skill]));
    let still = || {
        Character::new()
            .health(100_000)
            .fighter(unarmed().speed(0.0))
    };
    let scenario = Scenario::new(map).player(player(own));
    let scenario = (1..=heroes).fold(scenario, |all, id| all.hero(HeroId(id.into()), still()));
    let sim = scenario.seed(seed).start();
    let heroes = sim.world(|world| world.heroes());
    for (hero, away) in heroes.iter().zip(1..) {
        let at = Position::new(0.0, 20.0 * away as f32);
        sim.world(|world| world.put(hero.id, at));
    }
    if has_skill {
        use_skill(&sim, 1);
    }
    wait(&sim, 200_000);
    let is_of_foe =
        |it: &&Entry| matches!(it.what, Happened::SkillUsed { by, .. } if by != AgentId(1));
    sim.log().iter().filter(is_of_foe).count()
}

fn around_target(range: f32) -> To {
    To::FoesAround {
        range,
        with_target: true,
        most: None,
    }
}

/// https://wiki.guildwars.com/wiki/Dragon%27s_Stomp: "only if at least three of them are in the spells area of effect range". The wiki says
/// it of heroes, and with fewer recorded foes used it at 1 of 109 chances. Any other spell they use on two as well.
#[test]
fn foes_use_dragons_stomp_only_on_three_who_stand_together() {
    let uses = |id, heroes| {
        let hurts = Deed::new(Does::Damage(1, None), around_target(252.0));
        let skill = skill(id, SkillKind::Spell, Aim::Foe, [hurts]);
        uses_on_group(skill, heroes, None, 1)
    };
    assert_eq!(uses(1086, 1), 0);
    assert!(uses(1086, 2) > 5);
    assert!(uses(5, 1) > 5);
}

/// Recorded foes used it next in 69% of 128 cases where it was ready and five others or more stood beside the target, and else in 10% of
/// 162.
#[test]
fn foes_seldom_use_spirit_rift_where_few_stand_together() {
    let uses = |heroes| {
        let hurts = Deed::new(Does::Damage(1, None), around_target(166.0));
        let rift = skill(910, SkillKind::Spell, Aim::Foe, [hurts]).recharge(ms(0));
        let uses = (0..5).map(|seed| uses_on_group(rift.clone(), heroes, None, seed));
        uses.sum::<usize>()
    };
    let (few, many) = (uses(4), uses(5));
    assert!(few > 0 && 3 * few < 2 * many, "{few} and {many}");
}

/// In 98 recorded choices each other member of the party beside the target counted twice as much as a spirit or a minion there.
#[test]
fn spirit_rift_goes_where_many_of_the_party_stand_rather_than_many_spirits() {
    let (mut on_party, mut all) = (0, 0);
    for seed in 0..10 {
        let long = ms(600_000);
        let spirit = Deed::new(Does::Summon(Spirit::new(15, long)), To::Own);
        let rituals = (1..=5).map(|id| skill(id, SkillKind::Ritual, Aim::Own, [spirit.clone()]));
        let hurts = Deed::new(Does::Damage(1, None), around_target(166.0));
        let rift = skill(910, SkillKind::Spell, Aim::Foe, [hurts]).recharge(ms(0));
        // As much health as in recordings: foes go by it
        let still = || player([]).health(570).fighter(unarmed().speed(0.0));
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe([rift]));
        let scenario = Scenario::new(map).player(player(rituals).health(570));
        let scenario = (1..=4).fold(scenario, |all, id| all.hero(HeroId(id), still()));
        let sim = scenario.seed(seed).start();
        for slot in 1..=5 {
            use_skill(&sim, slot);
            wait(&sim, 2_000);
        }
        let before = targets(&sim, 910).len();
        // Five of each side close together, all about as far from the foe
        let spirits: Vec<_> = sim.world(|world| {
            let all = world.fighting().into_iter();
            let spirits = all.filter(|(who, ..)| *who == Who::Spirit);
            spirits.map(|(_, _, agent, _)| agent.id).collect()
        });
        assert_eq!(spirits.len(), 5);
        let heroes = sim.world(|world| world.heroes());
        sim.world(|world| {
            for (hero, place) in heroes.iter().zip(1..) {
                world.put(hero.id, Position::new(0.0, 20.0 * place as f32));
            }
            for (spirit, place) in spirits.iter().zip(0..) {
                world.put(*spirit, Position::new(900.0 + 20.0 * place as f32, 900.0));
            }
        });
        wait(&sim, 200_000);
        let on = targets(&sim, 910).split_off(before);
        all += on.len();
        on_party += on.iter().filter(|it| !spirits.contains(it)).count();
    }
    assert!(all > 50 && on_party * 2 > all, "{on_party} of {all}");
}

/// https://wiki.guildwars.com/wiki/Chilblains: "AI will only use this skill on an enchanted foe". Recorded foes used it only with somebody
/// enchanted in its area, but on the others there too.
#[test]
fn foes_use_what_removes_enchantments_around_only_near_an_enchantment() {
    let uses = |kind| {
        let around = around_target(322.0);
        let deeds = [Does::Damage(1, None), Does::RemoveEnchantment];
        let deeds = deeds.map(|does| Deed::new(does, around));
        let chilblains = skill(144, SkillKind::Spell, Aim::Foe, deeds);
        let lasts = Deed::new(Does::Leaves(Stay::new(LONG)), To::Party(2_500.0));
        let lasts = skill(1, kind, Aim::Own, [lasts]).recharge(LONG);
        uses_on_group(chilblains, 3, Some(lasts), 1)
    };
    assert_eq!(uses(SkillKind::Other), 0);
    assert!(uses(SkillKind::Enchantment) > 0);
}

/// Where some of the party had done something lately and others not, 89% of 188 recorded first attacks from afar in a fight were on one of
/// the first, though these were 62% of those near.
#[test]
fn foes_who_shoot_begin_with_somebody_who_does_something() {
    let begins_with_player = |acts: bool| {
        let firsts = (1..=60).filter(|&seed| {
            let long = skill(1, SkillKind::Other, Aim::Own, []).activation(ms(2_000));
            let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe([]));
            let hero = Character::new().health(100_000);
            let scenario = Scenario::new(map).player(player([long])).seed(seed);
            let sim = scenario.hero(HeroId(1), hero).start();
            let hero = sim.world(|world| world.heroes()[0].id);
            sim.world(|world| world.put(hero, Position::new(0.0, 20.0)));
            if acts {
                use_skill(&sim, 1);
            }
            wait(&sim, 1_500);
            let first = sim.log().into_iter().find_map(|it| match it.what {
                Happened::Attacks { by, target } if by.0 != 1 && by != hero => target,
                _ => None,
            });
            first == Some(AgentId(1))
        });
        firsts.count()
    };
    let (still, acting) = (begins_with_player(false), begins_with_player(true));
    assert!((20..=40).contains(&still), "{still}");
    assert!(acting >= 50, "{acting}");
}

/// The player raises a minion, another one 55 s later, and then a foe comes who only attacks. How often it attacks the player, the first
/// minion and the second one in 20 s, in fights with so many seeds.
fn attacked_beside_minions(foe: impl Fn() -> Foe, seeds: u64) -> [usize; 3] {
    let mut count = [0; 3];
    for seed in 0..seeds {
        let servant = || Does::Spawn(Minion::new(unarmed(), 480, 144.0));
        let raises = |id| {
            let raises = Deed::new(servant(), To::Own);
            skill(id, SkillKind::Spell, Aim::Own, [raises]).recharge(LONG)
        };
        let sim = start([], player([raises(1), raises(2)]).health(570), seed);
        let minions = |sim: &Sim| -> Vec<_> {
            let all = sim.world(|world| world.fighting()).into_iter();
            let minions = all.filter(|(who, ..)| *who == Who::Minion);
            minions.map(|(_, _, agent, _)| agent.id).collect()
        };
        use_skill(&sim, 1);
        wait(&sim, 55_000);
        let old = minions(&sim)[0];
        use_skill(&sim, 2);
        wait(&sim, 2_000);
        let new = *minions(&sim).iter().find(|it| **it != old).unwrap();
        let player = sim.world(|world| {
            world.add_foe(foe());
            world.player().unwrap().id
        });
        attack(&sim);
        for _ in 0..40 {
            // Whom foes attack goes by health too, and a minion loses more of it the older it is
            sim.world(|world| {
                world.set_health(old, 1.0);
                world.set_health(new, 1.0);
            });
            wait(&sim, 500);
        }
        for it in sim.log() {
            if let Happened::Attacks {
                target: Some(target),
                ..
            } = it.what
                && let Some(at) = [player, old, new].iter().position(|it| *it == target)
            {
                count[at] += 1;
            }
        }
    }
    count
}

/// In 8,000 recorded choices whom to attack, a minion raised a minute ago counted three to six times as much as a new one at the same
/// distance with the same health.
#[test]
fn foes_rather_attack_a_minion_that_was_raised_long_ago() {
    let [_, old, new] = attacked_beside_minions(|| foe([]), 60);
    assert!(old as f32 > 1.8 * new as f32, "{old} and {new}");
}

/// The Afflicted and the Shiro'ken shoot at minions less than half as readily as other foes do, on all six recorded maps with them.
#[test]
fn some_foes_shoot_less_at_minions() {
    let for_each_on_player = |foe: &dyn Fn() -> Foe| {
        let [player, old, new] = attacked_beside_minions(foe, 60);
        (old + new) as f32 / player as f32
    };
    let others = for_each_on_player(&|| foe([]));
    let leave = for_each_on_player(&|| foe([]).leaves_minions());
    assert!(leave < 0.75 * others, "{leave} and {others}");
}
