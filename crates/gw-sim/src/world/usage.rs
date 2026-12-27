//! What single skills wait for in the hands of heroes and henchmen: "Hero Usage" and the notes on the page of each skill in the wiki,
//! https://wiki.guildwars.com. Skills that are not here have nothing there, or go by the rules in `choose.rs`.
//!
//! The numbers of the skills are those of table `skill_game_id` in `world.db`.

use std::time::Duration;

use gw_core::{Profession, SkillId, range};

use super::World;
use super::choose::{NEAR, SAME_FIGHT, is_fighter, is_hex};
use super::units::Mark;
use crate::fight::{Aim, Condition, Deed, Does, Gives, SkillKind, Staying, To};
use crate::scenario::SimSkill;
use crate::unit::Unit;

/// Whoever was attacked within this time is under attack. The wiki does not say how long it counts. Most weapons strike again sooner.
const UNDER_ATTACK: Duration = Duration::from_secs(3);
/// "Critical levels" and "low health", for which the wiki has no number: the same part as in [`super::choose`].
const CRITICAL: f32 = 0.4;
/// The wiki has no number for this one either.
const NEARLY_DRAINED: f32 = 0.15;
const GLYPH_OF_SWIFTNESS: SkillId = SkillId(2002);
const UNYIELDING_AURA: SkillId = SkillId(268);
const AURA_OF_DISPLACEMENT: SkillId = SkillId(771);
const MASOCHISM: SkillId = SkillId(2139);
/// "Expensive" spells.
const EXPENSIVE: u32 = 10;
/// Contagion, Soul Taker, Signet of Agony, Touch of Agony, Wallow's Bite.
const HURT_THEMSELVES: [SkillId; 5] = [
    SkillId(1356),
    SkillId(3423),
    SkillId(145),
    SkillId(158),
    SkillId(1078),
];
/// Weapon spells that keep somebody alive, which none of those that replace others takes away.
const DEFENSIVE_WEAPONS: [SkillId; 4] = [
    // Weapon of Warding, Resilient Weapon, Spirit Light Weapon, Vital Weapon
    SkillId(793),
    SkillId(787),
    SkillId(1257),
    SkillId(1267),
];

/// Whom of its own side a skill is for: `None` if not for this one, and else the lowest number comes first.
type Rank = fn(&World, &Unit, &Unit) -> Option<u8>;
/// Whether now is the moment, for whoever uses the skill and for its target.
type Moment = fn(&World, &Unit, &Unit) -> bool;

/// How urgent it is to protect somebody, and to help in other ways, see [`World::use_for`].
const PROTECTS: u8 = 3;
const HELPS: u8 = 5;

/// The places of Splinter Weapon, after everybody with a melee weapon.
const SHOOTS: u8 = 100;
const NOT_IN_PARTY: u8 = 101;

/// Whether a skill for one ally is also for minions and pets.
pub(super) fn is_for_minions_too(skill: SkillId) -> bool {
    skill.0 == 792
}

/// The rule of a skill that goes on one ally, if it has one, and how urgent it is.
pub(super) fn rank_of_allies(skill: SkillId) -> Option<(u8, Rank)> {
    let protects = matches!(skill.0, 258 | 259 | 793 | 260 | 1683 | 1504 | 1390);
    let rank: Rank = match skill.0 {
        // Guardian
        258 => {
            |world, _, ally| (ally.health_part() < 0.8 && world.is_under_attack(ally)).then_some(0)
        }
        // Shield of Deflection
        259 => |world, _, ally| match ally.health_part() < 0.5 {
            true => Some(0),
            false => world.is_under_attack(ally).then_some(1),
        },
        // Weapon of Warding
        793 => |world, _, ally| match ally.health_part() < 0.7 {
            true => Some(0),
            false => world.is_under_attack(ally).then_some(1),
        },
        // Aura of Faith, and Pensive Guardian, for which it does not matter who attacks
        260 | 1683 => |world, _, ally| world.is_under_attack(ally).then_some(0),
        // Watchful Intervention
        1504 => |_, _, ally| (ally.health_part() < 0.5).then_some(0),
        // Judge's Intervention
        1390 => |_, _, ally| (ally.health_part() < CRITICAL).then_some(0),
        // "Find Their Weakness!"
        1781 | 3240 => {
            |world, _, ally| (ally.has_mastery() && world.is_fighting(ally)).then_some(0)
        }
        // Splinter Weapon goes by points: most for a melee weapon and more for each foe beside it, fewer for one that shoots, and none
        // for a wand or staff. Minions and pets get it too, but only members of the party have points
        792 => |world, _, ally| {
            if !world.is_party_in_fight() || ally.holds_item() {
                return None;
            }
            match ally.minion.is_some() {
                true => Some(NOT_IN_PARTY),
                false if ally.fights_hand_to_hand() => {
                    let foes = world.foes_within(ally, range::exact::ADJACENT).count();
                    Some(SHOOTS.saturating_sub(1 + foes as u8))
                }
                false => ally.has_mastery().then_some(SHOOTS),
            }
        },
        // Weapon of Fury
        1749 => |world, _, ally| {
            let attacks = ally.has_mastery() && world.has_just_attacked(ally);
            attacks.then(|| u8::from(!ally.attacks_faster()))
        },
        // Strength of Honor
        243 => {
            |world, _, ally| (world.is_party_in_fight() && ally.fights_hand_to_hand()).then_some(0)
        }
        // Judge's Insight
        267 => |world, _, ally| {
            let is_second = u8::from(!ally.fights_hand_to_hand());
            world.is_party_in_fight().then_some(is_second)
        },
        // Dark Aura, for those who hurt themselves with a skill
        116 => |world, _, ally| {
            let is_masochist = ally.has_from(MASOCHISM, None) && ally.fights_hand_to_hand();
            let foes = || world.foes_within(ally, range::exact::ADJACENT).count();
            if is_masochist && foes() >= 2 {
                return Some(0);
            }
            let mut skills = ally.skills.iter();
            skills
                .any(|it| HURT_THEMSELVES.contains(&it.skill.data.id))
                .then_some(1)
        },
        // Energy Boon
        837 => |_, own, ally| (own.id() == ally.id() || !is_fighter(ally)).then_some(0),
        // Energizing Finale
        1775 => |world, own, ally| {
            let is_tired_itself = own.id() == ally.id() && own.energy_part() < 0.5;
            world
                .is_party_in_fight()
                .then_some(u8::from(!is_tired_itself))
        },
        // Burning Refrain
        1576 => |world, _, ally| {
            let foe = ally.attacked.and_then(|it| world.find(it));
            let has_more = foe.is_some_and(|it| world.units[it].health > ally.health);
            (has_more && world.has_just_attacked(ally)).then_some(0)
        },
        // Hasty Refrain
        2075 => |_, own, ally| (own.id() != ally.id() && ally.is_moving()).then_some(0),
        // "Lead the Way!"
        1590 => |world, _, ally| (ally.is_moving() && world.is_party_in_fight()).then_some(0),
        _ => return None,
    };
    Some((if protects { PROTECTS } else { HELPS }, rank))
}

/// The rule of a skill about which foe it is for, if it has one. Those of Empathy and Mistrust are in [`super::choose`].
pub(super) fn rank_of_foes(skill: SkillId) -> Option<Rank> {
    let rank: Rank = match skill.0 {
        // Clumsiness, Ineptitude, Wandering Eye
        43 | 47 | 2056 => |_, _, foe| Some(u8::from(!is_fighter(foe))),
        // Blinding Surge
        1367 => |world, _, foe| match is_fighter(foe) {
            true => Some(u8::from(!world.is_attacking(foe))),
            false => Some(2),
        },
        // Backfire: https://wiki.guildwars.com/wiki/Hero_behavior
        28 => |_, _, foe| match is_healer(foe) {
            true => Some(0),
            false => Some(if is_fighter(foe) { 2 } else { 1 }),
        },
        // Arcane Conundrum
        36 => |world, _, foe| match is_healer(foe) {
            _ if is_fighter(foe) => None,
            true => Some(0),
            false => {
                let mut beside = world.others_near(foe, range::exact::ADJACENT);
                Some(if beside.next().is_some() { 1 } else { 2 })
            }
        },
        // Wastrel's Worry, Wastrel's Demise, Signet of Weariness
        50 | 1335 | 59 => |_, _, foe| Some(u8::from(is_fighter(foe))),
        // Shame: https://wiki.guildwars.com/wiki/Hero_behavior
        51 => |_, _, foe| {
            let mut skills = foe.skills.iter();
            skills
                .any(|it| it.skill.aim.is_ally() && it.skill.kind.is_spell())
                .then_some(0)
        },
        // Defile Enchantments, Desecrate Enchantments
        1070 | 112 => |_, _, foe| foe.is_enchanted().then_some(0),
        // Signet of Twilight
        1648 => |_, _, foe| foe.staying.iter().any(is_hex).then_some(0),
        // Teinai's Crystals
        1099 => |_, _, foe| Some(u8::from(!foe.has_hex_of("Water Magic"))),
        // Wither
        125 => |_, _, foe| Some((foe.energy_part().clamp(0.0, 1.0) * 4.0) as u8),
        // Parasitic Bond and Life Siphon, for as many as possible
        99 | 109 => |_, _, _| Some(0),
        _ => return None,
    };
    Some(rank)
}

/// Whether a skill waits until there is nothing better to do.
pub(super) fn comes_last(skill: SkillId, foe: &Unit) -> bool {
    match skill.0 {
        // Cleave, Executioner's Strike, Keen Chop, Mighty Blow, Penetrating Blow, Penetrating Chop
        335 | 336 | 2009 | 351 | 339 | 1136 => true,
        // Axe Rake
        334 => !foe.has(Condition::DeepWound),
        // Blinding Surge
        1367 => !is_fighter(foe),
        _ => false,
    }
}

/// Whom of those who are hurt a healing skill is rather for.
pub(super) fn heals_first(skill: SkillId, ally: &Unit) -> bool {
    match skill.0 {
        // Dwayna's Kiss
        283 => ally.staying.iter().any(|it| it.kind == SkillKind::Hex) || ally.is_enchanted(),
        // Words of Comfort
        1396 => ally.has_condition(),
        // Wielder's Boon
        1265 => ally.has_weapon_spell(),
        _ => true,
    }
}

/// Whether a skill that could heal somebody who is hurt is used for that.
pub(super) fn heals(skill: SkillId, own: &Unit, ally: &Unit, is_calm: bool) -> bool {
    match skill.0 {
        // Dismiss Condition
        1691 => false,
        // Blessed Light
        941 => !is_calm || own.energy_part() > 0.75 || ally.health_part() < CRITICAL,
        _ => true,
    }
}

/// The points that somebody has to have lost for a skill that is used as soon as nothing of its healing is wasted.
pub(super) fn heals_whole(skill: &SimSkill) -> Option<u32> {
    // Orison of Healing
    if skill.data.id.0 != 281 {
        return None;
    }
    let points = skill.deeds.iter().filter_map(|deed| match deed.what {
        Does::Heal(points) => Some(points),
        _ => None,
    });
    Some(points.sum())
}

/// Whether a skill takes a condition or a hex away from this one.
pub(super) fn removes_from(skill: SkillId, own: &Unit, ally: &Unit) -> bool {
    match skill.0 {
        // Mending Grip
        2202 => {
            use Condition::{Bleeding, Burning, Disease, Poison};
            let mut takes_health = [Bleeding, Burning, Disease, Poison].into_iter();
            ally.has_weapon_spell() && takes_health.any(|it| ally.has(it))
        }
        // Blessed Light
        941 => own.energy_part() > 0.75,
        _ => true,
    }
}

/// Whether a weapon spell also goes on somebody who has another one.
pub(super) fn replaces_weapon(skill: SkillId, ally: &Unit) -> bool {
    // Weapon of Warding, Resilient Weapon, Spirit Light Weapon
    let replaces = matches!(skill.0, 793 | 787 | 1257);
    let mut weapons = ally
        .staying
        .iter()
        .filter(|it| it.kind == SkillKind::Weapon);
    replaces
        && ally.health_part() < CRITICAL
        && weapons.all(|it| !DEFENSIVE_WEAPONS.contains(&it.skill))
}

/// The rule of a skill about what has to be so around whoever uses it, if it has one.
fn moment_of(skill: SkillId) -> Option<Moment> {
    let moment: Moment = match skill.0 {
        // Aegis, Shield Guardian
        257 | 885 => |world, own, _| {
            let near = world.party_within(own, range::exact::EARSHOT);
            near.filter(|it| world.is_under_attack(it)).count() >= 3
        },
        // Heaven's Delight and Divine Healing. The pages of Heal Party and Light of Deliverance say nothing, so they go by the same
        1117 | 279 | 287 | 1397 => |world, own, _| {
            let far = range::exact::EARSHOT;
            let hurt = world
                .party_within(own, far)
                .filter(|it| it.health_part() < 0.75);
            own.health_part() < 0.5 || hurt.count() >= 2
        },
        // "Never Give Up!", which counts those outside of its range too
        1593 => |world, own, _| {
            let mut near = world.party_within(own, 2.0 * range::exact::EARSHOT);
            near.any(|it| it.health_part() < 0.75 && it.energy_part() < 0.75)
        },
        // "Never Surrender!": "roughly twice of earshot"
        1598 => |world, own, _| {
            let mut near = world.party_within(own, 2.0 * range::exact::EARSHOT);
            near.any(|it| it.health_part() < 0.75)
        },
        // Angelic Bond
        1587 => |world, own, _| {
            let mut near = world.party_within(own, range::exact::EARSHOT);
            near.any(|it| it.health_part() < CRITICAL)
        },
        // Lyric of Purification. Extinguish and Martyr take nothing else away either
        1772 | 943 | 298 => |world, own, _| {
            let mut near = world.party_within(own, range::exact::EARSHOT);
            near.any(Unit::has_condition)
        },
        // "Can't Touch This!"
        1780 => |world, own, _| world.is_foe_touching(own),
        // Armor of Earth, Disciplined Stance
        165 | 376 => |_, own, _| own.health_part() < 0.8,
        // Shroud of Distress
        1031 => |_, own, _| own.health_part() < 0.3,
        // Mirage Cloak
        1500 => |world, own, _| world.is_under_attack(own),
        // Belly Smash, Crushing Blow, Pulverizing Smash, Renewing Smash
        350 | 352 | 2008 | 994 => |world, _, foe| world.is_down(foe),
        // Heavy Blow
        359 => |_, _, foe| foe.has(Condition::Weakness),
        // Agonizing Chop, Axe Twist
        1403 | 342 => |_, _, foe| foe.has(Condition::DeepWound),
        // Dismember
        337 => |_, _, foe| !foe.has(Condition::DeepWound),
        // Swift Chop
        341 => |_, _, foe| {
            let blocks = |it: &Gives| matches!(it, Gives::Block(_));
            !(foe.has(Condition::DeepWound) && foe.all_given().any(|it| blocks(&it)))
        },
        // Counter Blow, Spiteful Spirit, Lightning Javelin, Signet of Clumsiness
        357 | 121 | 230 | 1657 => |world, _, foe| world.is_attacking(foe),
        // Hammer Bash
        331 => |_, own, _| own.attacks_faster(),
        // Flurry, Rage of the Ntouka
        344 | 1408 => |_, _, _| false,
        // Charging Strike
        1405 => |_, own, _| own.is_moving(),
        // Flail
        1404 => |world, own, _| {
            let foe = own.attacked.and_then(|it| world.find(it));
            let foe = foe.map(|it| &world.units[it]);
            foe.is_some_and(|it| world.is_down(it) || !it.is_moving())
        },
        // Rodgort's Invocation
        189 => |world, _, foe| {
            foe.health_part() < 0.25 || world.others_near(foe, range::exact::NEARBY).count() > 0
        },
        // Earthquake, Dragon's Stomp
        170 | 1086 => |world, _, foe| {
            let near = world.others_near(foe, range::exact::NEARBY);
            world.is_attacking(foe) && near.filter(|it| world.is_attacking(it)).count() >= 2
        },
        // Icy Veins
        821 => |_, _, foe| foe.health_part() < 0.83,
        // Dark Pact
        133 => |_, own, foe| foe.health_part() < if own.health_part() > 0.5 { 0.8 } else { 0.15 },
        // Order of Apostasy
        863 => |world, own, _| {
            let mut foes = world.foes_within(own, range::exact::SPELL);
            foes.any(Unit::is_enchanted)
        },
        // Winds of Disenchantment
        1533 => |world, own, _| world.foes_within(own, range::exact::NEARBY).count() >= 2,
        // Destructive Was Glaive
        1732 => |world, own, _| world.foes_within(own, range::exact::ADJACENT).count() > 0,
        // Vampiric Gaze
        153 => |_, own, foe| foe.health_part() < 0.5 || own.health_part() < 0.5,
        // Lamentation, Ghostly Haste
        916 | 1244 => |world, own, _| {
            let mut near = world.units.with(Mark::Spirit).map(|(_, it)| it);
            near.any(|it| {
                let is_there = it.spirit.is_some() && it.is_up();
                is_there && it.distance_to(own) <= range::exact::EARSHOT
            })
        },
        // Signet of Creation, for minions too, Signet of Ghostly Might and Spiritleech Aura
        1238 | 1742 | 2203 => |world, own, _| {
            let is_own = |it: &Unit| {
                let of_spirit = it.spirit.as_ref().map(|it| it.master);
                let of_minion = it.minion.as_ref().map(|it| it.master);
                it.is_up() && of_spirit.or(of_minion) == Some(own.id())
            };
            world.units.iter().any(is_own)
        },
        // Spirit Channeling
        1231 => |_, own, _| own.energy_part() <= 0.75,
        // Eremite's Zeal, which heroes do not use without an enchantment either
        1524 => |world, own, _| {
            let mut foes = world.foes_within(own, range::exact::EARSHOT);
            own.energy_part() < 0.5 && own.is_enchanted() && foes.next().is_some()
        },
        // Offering of Spirit, only "nearly entirely drained"
        1479 => |_, own, _| own.energy_part() < NEARLY_DRAINED,
        // Signet of Mystic Wrath
        1689 => |_, own, _| own.is_enchanted(),
        // Dash, for those who have not reached their first foe yet
        1043 => |world, own, _| {
            let has_begun = own
                .attacked_at
                .is_some_and(|at| at + SAME_FIGHT > world.now);
            is_fighter(own) && own.fights_hand_to_hand() && !has_begun
        },
        // Soldier's Stance
        1698 => |world, own, _| {
            let mut staying = own.staying.iter();
            world.has_just_attacked(own) && staying.any(|it| it.kind == SkillKind::Shout)
        },
        // The five Avatars
        1518..=1522 => |world, own, _| world.has_just_attacked(own),
        // Ritual Lord
        1217 => |world, own, _| world.could_call_spirit(own),
        // Taste of Death
        152 => |_, own, _| own.health_part() < 0.5,
        _ => return None,
    };
    Some(moment)
}

/// Whether heroes go to their target first with a skill that only works around whoever uses it. So say the pages of Frozen Burst,
/// Whirlwind and Unholy Feast. Those of Inferno, Crystal Wave and others like them say nothing, and are taken to be the same. Only
/// Destructive Was Glaive is known to be different, and heroes hold such ashes anyway.
pub(super) fn goes_to_foe(skill: &SimSkill) -> bool {
    skill.kind.is_spell() && skill.kind != SkillKind::Item && !is_for_nobody_too(skill.data.id)
}

/// Whether a skill that only works around whoever uses it is used without looking whether somebody is there.
// Lava Font
pub(super) fn is_for_nobody_too(skill: SkillId) -> bool {
    skill.0 == 195
}

/// Whether a stance is used to be faster, in fights and between them: Dodge and Zojun's Haste.
pub(super) fn is_for_speed(skill: SkillId) -> bool {
    SPEED_STANCES.contains(&skill)
}

/// Those who fight hand to hand do not attack in these.
const SPEED_STANCES: [SkillId; 2] = [SkillId(425), SkillId(1196)];

/// What a glyph and Ritual Lord make heroes leave out, of all that would be of use now. True for what stays.
pub(super) fn is_left_by_glyph(own: &Unit, skill: &SimSkill, most: u32) -> bool {
    let has = |id: u32| own.has_from(SkillId(id), None);
    let cost = skill.data.energy;
    let overcasts = skill
        .deeds
        .iter()
        .any(|it| matches!(it.what, Does::Overcast(_)));
    let is_elemental = matches!(
        skill.attribute,
        "Air Magic" | "Earth Magic" | "Energy Storage" | "Fire Magic" | "Water Magic"
    );
    // Ritual Lord: "will only use binding rituals under the effect"
    if has(1217) && skill.kind != SkillKind::Ritual {
        return false;
    }
    if !skill.kind.is_spell() {
        return true;
    }
    // Glyph of Elemental Power
    !(has(198) && !is_elemental)
        // Glyph of Energy: "only use expensive spells or spells that cause Overcast"
        && !(has(199) && cost < EXPENSIVE && !overcasts)
        // Glyph of Lesser Energy: "prioritizes skill usage based on energy costs"
        && !(has(200) && cost < most)
}

/// How far a skill reaches that does nothing but heal all around whoever uses it.
fn heals_all_within(skill: &SimSkill) -> Option<f32> {
    let range = |deed: &Deed| match (&deed.what, deed.to) {
        (Does::Heal(_), To::Party(far) | To::Allies(far) | To::Others(far)) => Some(far),
        (Does::Heal(_), To::AlliesAround(far)) => Some(far),
        // Healing Ring heals foes too
        (Does::Heal(_), To::Own | To::FoesNear { .. }) => Some(0.0),
        _ => None,
    };
    let ranges: Option<Vec<_>> = skill.deeds.iter().map(range).collect();
    let far = ranges?.into_iter().reduce(f32::max)?;
    (skill.aim == Aim::Own && far > 0.0).then_some(far)
}

/// Healers are monks and ritualists, as the wiki has no list of them.
fn is_healer(unit: &Unit) -> bool {
    let of = unit.agent.primary;
    matches!(of, Some(Profession::Monk | Profession::Ritualist))
}

impl Unit {
    /// With a weapon in its hands.
    fn fights_hand_to_hand(&self) -> bool {
        self.has_mastery() && self.reach <= NEAR
    }

    /// Heroes who fight hand to hand do not attack while a stance makes them run.
    pub(super) fn only_runs(&self) -> bool {
        let runs = |it: &Staying| SPEED_STANCES.contains(&it.skill);
        self.is_hero() && self.reach <= NEAR && self.staying.iter().any(runs)
    }

    fn attacks_faster(&self) -> bool {
        let is_faster = |it: Gives| matches!(it, Gives::FasterAttack(percent) if percent > 0);
        self.all_given().any(is_faster)
    }

    pub(super) fn has_condition(&self) -> bool {
        self.staying.iter().any(|it| it.stay.condition.is_some())
    }

    pub(super) fn has_weapon_spell(&self) -> bool {
        self.staying.iter().any(|it| it.kind == SkillKind::Weapon)
    }
}

impl World {
    /// Whether a hero or henchman still waits with this skill, by its page in the wiki.
    pub(super) fn waits_by_usage(&self, index: usize, skill: &SimSkill, target: usize) -> bool {
        let own = &self.units[index];
        // https://wiki.guildwars.com/wiki/Glyph_of_Swiftness: "Heroes will use skills indiscriminately after invoking" it
        if !own.is_party() || own.has_from(GLYPH_OF_SWIFTNESS, None) {
            return false;
        }
        // Strength of Honor "as long as they have at least 2 pips of energy regeneration". The pages of the other enchantments that cost
        // some all the time say nothing
        let keeps = |deed: &Deed| matches!(&deed.what, Does::Leaves(stay) if stay.upkeep > 0);
        if skill.deeds.iter().any(keeps) && own.arrows.1 < 2.0 {
            return true;
        }
        match moment_of(skill.data.id) {
            Some(is_now) => !is_now(self, own, &self.units[target]),
            None => heals_all_within(skill).is_some_and(|far| {
                let mut near = self.party_within(own, far);
                near.all(|it| it.health_part() >= own.heals_below())
            }),
        }
    }

    /// The ally that a skill with a rule about allies is for: of those that come first the one with the least health.
    pub(super) fn ally_by_rank(&self, own: &Unit, those: &[usize], rank: Rank) -> Option<usize> {
        let ranked = those.iter().filter_map(|&it| {
            let ally = &self.units[it];
            Some((rank(self, own, ally)?, ally.health_part(), it))
        });
        let first = ranked.min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        first.map(|(.., it)| it)
    }

    /// Whether somebody of the other side has just attacked it, with a weapon or an attack skill. Spells do not count.
    pub(super) fn is_under_attack(&self, unit: &Unit) -> bool {
        let is_recent = |at: Duration| self.now.saturating_sub(at) < UNDER_ATTACK;
        self.units.iter().any(|it| {
            it.attacked == Some(unit.id()) && it.attacked_at.is_some_and(is_recent) && it.is_up()
        })
    }

    fn has_just_attacked(&self, unit: &Unit) -> bool {
        unit.attacked_at
            .is_some_and(|at| at + SAME_FIGHT > self.now)
    }

    /// Whether it has a binding ritual ready whose spirit is not there.
    fn could_call_spirit(&self, own: &Unit) -> bool {
        let Some(index) = self.find(own.id()) else {
            return false;
        };
        let mut slots = own.skills.iter().enumerate();
        slots.any(|(slot, it)| {
            it.skill.kind == SkillKind::Ritual
                && own.is_ready(slot, self.now)
                && !self.is_near_spirit_of(index, &it.skill, own, range::SPIRIT)
        })
    }

    /// Heroes let go of the enchantments that they keep up once a fight is over, to get their energy back, but not of those that they
    /// keep up all the time, nor of Aura of Displacement. Unyielding Aura ends as soon as somebody of the party is dead, which revives
    /// that one: <https://wiki.guildwars.com/wiki/Hero_behavior>, <https://wiki.guildwars.com/wiki/Unyielding_Aura>
    pub(super) fn lets_go_of_enchantments(&mut self, index: usize) {
        let own = &self.units[index];
        let keeps = |deed: &Deed| matches!(&deed.what, Does::Leaves(stay) if stay.upkeep > 0);
        let is_over = !self.is_in_combat();
        let is_dead = |it: &Unit| !it.is_up() && it.distance_to(own) <= range::exact::PARTY;
        let somebody_died = self.units.party().any(is_dead);
        let ends = |skill: &SimSkill| match skill.data.id {
            UNYIELDING_AURA => somebody_died,
            AURA_OF_DISPLACEMENT => false,
            _ => is_over && !skill.is_kept_up,
        };
        let kept = own.skills.iter().map(|it| &it.skill);
        let kept = kept.filter(|it| it.deeds.iter().any(keeps) && ends(it));
        let kept: Vec<_> = kept.map(|it| it.data.id).collect();
        if kept.is_empty() {
            return;
        }
        let (me, now) = (own.id(), self.now);
        for on in 0..self.units.len() {
            let is_kept = |it: &Staying| it.by == me && kept.contains(&it.skill) && it.until > now;
            if self.units[on].staying.iter().any(is_kept) {
                let staying = self.units[on].staying.iter_mut();
                staying
                    .filter(|it| is_kept(it))
                    .for_each(|it| it.until = now);
            }
        }
    }

    /// Whether it has just attacked somebody or used a skill on a foe.
    fn is_fighting(&self, unit: &Unit) -> bool {
        unit.fought_at.is_some_and(|at| at + SAME_FIGHT > self.now)
    }

    fn is_down(&self, unit: &Unit) -> bool {
        unit.down_until > self.now
    }

    /// Those on the same side as a foe who are this close to it, but not itself.
    fn others_near(&self, foe: &Unit, far: f32) -> impl Iterator<Item = &Unit> {
        let near = self.units.near(foe.agent.position, far).map(|(_, it)| it);
        let (id, side, at) = (foe.id(), foe.side, foe.agent.position);
        near.filter(move |it| {
            let is_near = it.agent.position.distance_to(at) <= far;
            it.id() != id && it.side == side && is_near && it.can_be_hurt()
        })
    }

    /// Those whom it can fight this close to it.
    fn foes_within(&self, own: &Unit, far: f32) -> impl Iterator<Item = &Unit> {
        let near = self.units.near(own.agent.position, far).map(|(_, it)| it);
        near.filter(move |it| it.is_against(own) && it.can_be_hurt() && it.distance_to(own) <= far)
    }

    /// The foe that a skill with a rule about foes is for. Heroes stay with their target if nobody comes before it, but a hex that waits for
    /// something goes on anybody, like the recorded ones that [`Self::other_aim`] tells about.
    pub(super) fn foe_by_rank(
        &mut self,
        (index, aim): (usize, usize),
        skill: &SimSkill,
        rank: Rank,
        is_for_anybody: bool,
    ) -> Option<usize> {
        let own = &self.units[index];
        let near = self.units.near(own.agent.position, skill.range);
        let is_free = |it: usize, unit: &Unit| {
            (unit.has_joined_fight() || it == aim)
                && unit.is_against(own)
                && unit.can_be_hurt()
                && unit.spirit.is_none()
                && (it == aim || unit.distance_to(own) <= skill.range)
                && !(skill.kind == SkillKind::Hex && unit.has_from(skill.data.id, None))
        };
        let near = near.filter(|(it, unit)| *it != aim && is_free(*it, unit));
        let target = Some((aim, &self.units[aim])).filter(|(it, unit)| is_free(*it, unit));
        let ranked = near.chain(target);
        let ranked = ranked.filter_map(|(it, unit)| Some((rank(self, own, unit)?, it)));
        let ranked: Vec<_> = ranked.collect();
        let first = ranked.iter().map(|it| it.0).min()?;
        let those: Vec<_> = ranked.into_iter().filter(|it| it.0 == first).collect();
        if !is_for_anybody && those.iter().any(|it| it.1 == aim) {
            return Some(aim);
        }
        let place = self.dice.roll() * those.len() as f32;
        those.get(place as usize).map(|it| it.1)
    }

    /// Those of the party who are alive, itself too.
    fn party_within(&self, own: &Unit, far: f32) -> impl Iterator<Item = &Unit> {
        let party = self.units.iter().filter(|it| it.is_party() && it.is_up());
        party.filter(move |it| it.distance_to(own) <= far)
    }

    fn is_foe_touching(&self, own: &Unit) -> bool {
        let is_touch = |unit: &Unit| {
            let skill = unit.cast.and_then(|cast| unit.skills.get(cast.slot));
            skill.is_some_and(|it| {
                let is_attack = it.skill.kind == SkillKind::Attack;
                !is_attack && it.skill.aim == Aim::Foe && it.skill.range <= range::exact::TOUCH
            })
        };
        self.units.iter().any(|unit| {
            unit.is_against(own) && unit.distance_to(own) <= range::exact::EARSHOT && is_touch(unit)
        })
    }
}
