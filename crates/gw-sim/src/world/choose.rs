//! Which skill heroes and foes use when they fight by the rules, and whom foes attack.

use std::time::Duration;

use gw_core::{AgentId, Profession, SkillId, range};

use super::{THINK, World};
use crate::fight::{
    AddedArmor, Against, Aim, Condition, DamageKind, Deed, Does, Gives, Immune, OnlyIf, Per,
    SkillKind, Stay, Staying, To, When, ZoneFor,
};
use crate::ms;
use crate::scenario::SimSkill;
use crate::unit::{Doing, Favor, Role, Unit};

/// Whom foes attack. Each of these adds to how much a target is worth, and one that is worth 1 more is chosen e times as often.
/// Fitted with 3,833 new targets of attacks and 4,075 of spells in recordings of 13 maps, without telling it the map.
const WORTH_OF_SPIRIT: f32 = -1.2;
/// More of it for the first target of foes, from afar and for those who have to stand next to it. Of 1,058 recorded first targets of
/// the second kind 10% were spirits, and of 1,325 of the others 13%.
const WORTH_OF_SPIRIT_COMING: (f32, f32) = (0.5, 0.3);
/// More of it, and of minions, for the next targets of those who have to stand next to them. Of 1,244 recorded new targets with
/// minions around 17% were spirits, 49% minions and 34% the party. Without this it was 23, 49 and 27%.
const WORTH_OF_SPIRIT_TO_NEAR: f32 = -0.5;
const WORTH_OF_MINION_TO_NEAR: f32 = -0.2;
/// More of it for foes below this level who fight from afar. In recordings of ten maps those of level 22 and 23 chose spirits a third
/// as often as those of 24 to 30, also those of one kind on different maps. The wiki says nothing about it.
const LOW_LEVEL: u32 = 24;
const WORTH_OF_SPIRIT_TO_LOW_LEVELS: f32 = -1.0;
/// More of it for the spirits of foes: in recordings only 28 of their 211 targets were spirits, where 97 would fit foes.
const WORTH_OF_SPIRIT_TO_SPIRITS: f32 = -1.7;
/// More of them for spells that hurt everybody near the target. Of 840 recorded ones 24% were on spirits, where 17% would fit without,
/// and they seldom were on minions.
const WORTH_OF_SPIRIT_TO_AREAS: f32 = 0.6;
const WORTH_OF_MINION_TO_AREAS: f32 = -1.8;
/// More of them for spells that do more near a spirit. Of 60 recorded Spirit Burns 65% were on spirits and one on a minion.
const WORTH_OF_SPIRIT_WHERE_IT_HELPS: f32 = 1.0;
/// More of it for all spells of ritualists. Of 306 recorded ones 52% were on spirits, simulated 23%, with Spirit Rift, Channeled
/// Strike and Spirit Burn alike, while their attacks went for spirits as often as those of others.
const WORTH_OF_SPIRIT_TO_RITUALISTS: f32 = 1.5;
const WORTH_OF_MINION_WHERE_SPIRITS_HELP: f32 = -3.0;
const WORTH_OF_MINION: f32 = -0.15;
const WORTH_OF_DISTANCE: f32 = -0.005;
/// For attacks of those who have to stand next to their target. They seldom walk past somebody.
const WORTH_OF_DISTANCE_FROM_NEAR: f32 = -0.055;
/// The same for the first target. They run past somebody for it more often.
const WORTH_OF_DISTANCE_COMING: f32 = -0.014;
/// Whoever does not reach further than this has to stand next to its target.
const NEAR: f32 = 300.0;
/// For each point of health it has now. https://wiki.guildwars.com/wiki/Foe: they choose the weakest by health and armor. With it the
/// player, who has more health than heroes, needs no number of its own.
const WORTH_OF_HEALTH: f32 = -0.0055;
/// Without any health. With half of it, it is half as much.
const WORTH_OF_WOUNDS: f32 = 4.1;
/// The same for spells.
const WORTH_OF_WOUNDS_TO_SPELLS: f32 = 2.7;
/// For each point of armor more than [`USUAL_ARMOR`]. Everybody in the recorded parties had about the usual armor. This is by how much
/// less they choose spirits, which have 100, than minions.
const WORTH_OF_ARMOR: f32 = -0.03;
const USUAL_ARMOR: i32 = 60;
/// Another foe has attacked the same target within [`SAME_FIGHT`]. It counts more for attacks than for spells.
const WORTH_OF_COMPANY: f32 = 2.0;
const WORTH_OF_COMPANY_TO_SPELLS: f32 = 1.55;
const SAME_FIGHT: Duration = Duration::from_secs(4);
/// The one it attacks now, when it chooses a target for a spell or an attack skill. In recordings 25 to 70% of the skills after an
/// attack were on somebody else.
const WORTH_OF_LAST_TO_SPELLS: f32 = 1.8;
const WORTH_OF_LAST_TO_ATTACK_SKILLS: f32 = 1.95;
/// Each other one next to the target, for Spirit Rift. In 128 recorded casts it went where many stood, and no other spell did.
const WORTH_OF_CROWD: f32 = 2.0;
// https://wiki.guildwars.com/wiki/Spirit_Rift
const SPIRIT_RIFT: SkillId = SkillId(910);
/// Chance that a foe looks for a target anew each 100 ms, also in the middle of an attack. It often finds the same again. With it as
/// many attacks after attacks are on another target than in recordings of eight maps, 14% from afar and 13% hand to hand.
const LOOKS_AGAIN: f32 = 0.019;
/// The same for one that attacks a spirit. In 2,052 recorded attacks on spirits foes left one that was still there 190 times, and with
/// the usual chance it was twice as often.
const LOOKS_AGAIN_FROM_SPIRIT: f32 = 0.008;
/// The same for a foe that is still too far away from its target to attack it. In recordings 0.9 others are nearer to a foe than the
/// first one that it walks to and attacks, and 2.4 were two seconds before.
const LOOKS_AGAIN_ON_ITS_WAY: f32 = 0.4;
/// The part of the health below which heroes heal somebody. In recordings of eight maps nine of ten uses of Spirit Light were on
/// somebody with less than 87%, whatever its most health was.
pub(super) const HURT: f32 = 0.87;
/// The same for a skill that also takes health from a spirit: nine of ten uses of Spirit Transfer.
const HURT_AT_A_COST: f32 = 0.81;
/// The same for foes. Of 758 recorded healing skills of foes 3% were for somebody with more than 90%, and 14% with 80 to 90%.
const HURT_FOE: f32 = 0.82;
/// Some are for allies with less than this part of their health, and then for the one with the least of it. By their pages in the
/// wiki, heroes use Infuse Health below 55% in fights, and Reversal of Fortune below 70%. Recorded foes did too: half of 77 and
/// 90% of 70 were on somebody with less. About Death Nova it says nothing, and 90% of 155 recorded ones were below 72%.
const WAITS_FOR_WOUNDS: [(SkillId, f32); 3] = [
    (SkillId(292), 0.55),
    (SkillId(307), 0.7),
    (SkillId(104), 0.72),
];
/// Chance that a foe looks each 100 ms if somebody needs healing, in the middle of its attacks. Without it, recorded foes used
/// Orison of Healing half as often as simulated ones.
const NOTICES_WOUNDS: f32 = 0.04;
/// Foes only give half of their health for somebody with at least this part of it.
const UNHURT: f32 = 0.95;
/// The usual health of all own minions below which a hero heals them. With Blood of the Master on three maps it was 65 to 78% in the
/// middle, and very often just below 75%.
const HURT_MINIONS: f32 = 0.75;
/// How often a hero that has little energy gets some before it helps anybody. With an ally in need and 40 to 80% of its energy the
/// next skill of a healer was Spirit Siphon in 45 to 48% of the cases in recordings of eight maps.
const ENERGY_FIRST: f32 = 0.47;
/// A hero notices up to so much later that a skill has ended. Of 1,913 recorded
/// interrupts of heroes 76% stopped a skill, 11% came too late and 13% began right after the skill. The wiki says that they are never
/// late, but also that several can try to interrupt the same skill. With this it is 72%, and without it was 87 to 89%.
const SEES_LATE: Duration = ms(100);
/// It does not try to interrupt what would have ended this long before.
const MISJUDGES: Duration = ms(350);
/// The part of the energy below which it uses skills that only give energy.
const LITTLE_ENERGY: f32 = 0.8;
/// Heroes do not use Spirit Siphon for less. https://wiki.guildwars.com/wiki/Spirit_Siphon
const LEAST_DRAINED: f32 = 6.0;
/// The part of its energy below which others give somebody energy. https://wiki.guildwars.com/wiki/Hero_behavior
const TIRED: f32 = 0.5;
/// Nobody pays with its health with less than this part of it. Made up, as the wiki says nothing about it.
const ENOUGH_TO_SACRIFICE: f32 = 0.5;

/// Whom the spirits and minions of the party attack. For spirits it is from 1,813 new targets that they chose among several in nine
/// recordings: the foe that others of them attack already counts most, for up to three of them, and then how near it is. Whom their
/// master attacks tells less than that.
struct Liking {
    distance: f32,
    company: f32,
    wounds: f32,
    /// Has fought in the last seconds.
    fights: f32,
    /// How often they turn to another one while the last is still there: 1,451 of 9,680 attacks of spirits, and 810 of 3,639 of
    /// minions.
    looks_again: f32,
}
const OF_SPIRITS: Liking = Liking {
    distance: -0.0019,
    company: 0.66,
    wounds: 0.59,
    fights: 0.0,
    looks_again: 0.15,
};
/// Fitted to the first minion of each group that chose, 2,694 times on sixteen maps. What the others attacked made no difference to it.
/// They choose alike because they think alike: [`THINKS_AS_OTHERS`].
const OF_MINIONS: Liking = Liking {
    distance: -0.0024,
    company: 0.0,
    wounds: 2.0,
    fights: 0.4,
    looks_again: 0.22,
};
const MOST_COMPANY: usize = 3;
/// How often a minion thinks the same of a foe as all others, and how long they do so. Two recorded ones within 60 of each other that
/// chose at the same time took the same foe in 88% of 3,573 cases, 3 s later in 77%, and two that were 400 apart in 58%. When one turned
/// to another foe, those beside it did so in 69%, and else in 23%.
const THINKS_AS_OTHERS: f32 = 0.9;
const THINK_SO_FOR: Duration = Duration::from_secs(3);

/// Skills that are ready again this soon are what foes fall back on.
const SOON_READY: Duration = ms(2_000);
/// How often foes used such a skill for each time that they used another one while both were ready. Counted on Sunqua Vale and
/// Panjiang Peninsula: 147 to 367. On Kinya Province and Minister Cho's Estate it was the same: 135 to 336.
const FALLS_BACK: f32 = 0.8;
/// The same for preparations, enchantments and stances for itself. Of the first three skills of foes, in 1,656 choices among several
/// on eight maps, such a skill came 4.8 times as often as another one: Kindle Arrows was the first in 95% of the cases.
const STRENGTHENS_ITSELF: f32 = 4.8;
/// The same for elite skills. When another skill was ready too, recorded foes took Mind Burn in 84% of 317 cases, Triple Chop in 67% of
/// 238 and Wail of Doom in 65% of 444.
const PREFERS_ELITES: f32 = 2.5;
/// The same for skills that do more to a target with hexes or one that is using a skill, while it is not so. Accumulated Pain was the
/// first skill in 1 of 39 cases, and the third in 56%, when two hexes were there.
const WAITS_FOR_MORE: f32 = 0.14;
/// The same for a touch while somebody stands beside the foe, and for a skill that harms those around it while somebody is there. When
/// one was ready, recorded foes of nineteen maps touched somebody in 47% of 720 choices after a skill and in 32% of 416 after an
/// attack. Without this simulated ones did so half as often.
const HARMS_WHO_IS_THERE: f32 = 3.0;
/// Chance that a foe wants a skill that harms only those around itself while nobody is there. Recorded foes of nineteen maps took
/// Inferno, Aftershock or Unholy Feast in 4% of 619 choices with nobody near and in 31% of 124 with somebody.
const HITS_NOBODY: f32 = 0.25;

/// Chance that a foe thinks of a spell that is always ready, and of an attack skill, right after a skill and once in each attack. In
/// recordings of eight maps a foe that could use a spell like that did so next in 17% of 595 cases after a skill and in 16% of 1,736
/// after an attack. With an attack skill that recharges in up to 3 s it was 11% of 345, and 25% of 476.
const AFTER_SKILL: (f32, f32) = (0.3, 0.35);
const AFTER_ATTACK: (f32, f32) = (0.25, 0.6);
/// The same for a touch such as Vampiric Bite while somebody stands beside the foe.
const TOUCHES_AFTER_SKILL: f32 = 0.7;
const TOUCHES_AFTER_ATTACK: f32 = 0.45;

/// Chance that a foe attacks after an attack skill without a thought of another skill. In recordings of nineteen maps the next deed was a
/// plain attack after 71 to 84% of 3,295 attack skills of warriors, assassins and rangers, and without this after 53 to 63%.
const ATTACKS_AFTER_ATTACK_SKILL: f32 = 0.42;

/// Chance that a foe attacks once more, although a spell that takes long to recharge is ready. In recordings of eight maps foes
/// used most of those about a second later than they could, as Vapor Blade, Healing Burst, Arc Lightning and Spirit Burn.
const OVERLOOKS_SPELLS: f32 = 0.4;
/// The same right after a skill. Recorded foes with a wand, a staff or a bow used a spell next in 30% of 2,611 such cases on twenty maps.
const OVERLOOKS_SPELLS_AFTER_SKILL: f32 = 0.52;
/// The same while its target is out of reach of its weapon. Then recorded foes who fight hand to hand had a skill ready and began an
/// attack next in 5% of 865 cases, as Rockhide Dragons that stand far away and use one spell after the other.
const OVERLOOKS_SPELLS_OUT_OF_REACH: f32 = 0.05;
/// Chance that it then thinks of a spell that is always ready.
const FALLS_BACK_OUT_OF_REACH: f32 = 0.9;

/// Heroes and foes notice that they can interrupt somebody at any time within so many times what the spell takes, as often early as
/// late, and so sometimes not at all. In recordings of eight maps half of the interrupts of heroes began within 0.4 s of spells of
/// 0.75 s, 0.5 s of those of 1 s, 0.6 s of those of 1.5 s, and 0.8 s of those of 2 s.
const NOTICES_WITHIN: f32 = 1.2;
/// So much less often than heroes foes notice it. In recordings of eighteen maps they used such skills 55 times, and without this 80 times.
const FOES_NOTICE: f32 = 0.6;

/// Heroes use these on the weakest foe in range, and not on the target of the player: with somebody weaker there than that one, 66% of
/// 767 recorded Spiritual Pains and 72% of 160 Putrid Biles were on the weakest, and 14 to 18% of the other skills.
const FOR_THE_WEAKEST: [SkillId; 2] = [SPIRITUAL_PAIN, SkillId(2058)];
// https://wiki.guildwars.com/wiki/Spiritual_Pain: "Heroes [...] will prioritize summoned creatures if in range"
const SPIRITUAL_PAIN: SkillId = SkillId(1336);
const ACCUMULATED_PAIN: SkillId = SkillId(1052);
const OVERLOAD: SkillId = SkillId(898);
const PAINFUL_BOND: SkillId = SkillId(1237);
/// How often they do so.
const FINDS_THE_WEAKEST: f32 = 0.85;
// https://wiki.guildwars.com/wiki/Ancestors%27_Rage: heroes only use it if more than one foe is next to the target
const ANCESTORS_RAGE: SkillId = SkillId(1246);
/// How often heroes take the most urgent skill. Else they take any one that is of use. With somebody below 80% of the health and a
/// healing spell ready, recorded healers of eighteen maps healed in 74% of 1,729 choices, and simulated ones without this in 95%.
const URGENT_FIRST: f32 = 0.6;
/// Reviving and interrupting do not wait for that.
const AT_ONCE: u8 = 1;

/// Which skills somebody thinks about.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Only {
    All,
    Healing,
    Interrupting,
    /// Everything that is not used on a foe, and interrupts.
    Helping,
    /// Those that are allowed: spells that take long to recharge, what is ready again soon, touches of somebody beside it, and attack
    /// skills.
    Some {
        spells: bool,
        falls_back: bool,
        touches: bool,
        attacks: bool,
    },
}

/// https://wiki.guildwars.com/wiki/Spirit: hex and enchantment spells cannot target it.
fn can_be_target(skill: &SimSkill, unit: &Unit) -> bool {
    // None of 77 recorded Broad Head Arrows was on a spirit or a minion, which use no spells
    let only_stops_spells = skill.deeds.iter().any(
        |deed| matches!(&deed.what, Does::Leaves(stay) if stay.condition == Some(Condition::Dazed)),
    );
    let is_summoned = unit.spirit.is_some() || unit.minion.is_some();
    !(only_stops_spells && is_summoned)
        && (unit.spirit.is_none() || !matches!(skill.kind, SkillKind::Hex | SkillKind::Enchantment))
}

fn interrupts(deed: &Deed) -> bool {
    matches!(deed.what, Does::Interrupt { .. })
}

impl Unit {
    /// Whether it uses the skill only while its target uses one.
    fn waits_to_interrupt(&self, skill: &SimSkill) -> bool {
        // Teinai's Wind only interrupts those who burn, and does something to everybody else too
        let of_the_ill = |of: &Against| matches!(of, Against::Condition(_) | Against::AnyCondition);
        let interrupts = |deed: &Deed| {
            deed.only_if == OnlyIf::Always
                && matches!(deed.what, Does::Interrupt { .. })
                && !deed.against.iter().any(of_the_ill)
        };
        // Foes do not keep those for it that leave a condition too: Broad Head Arrow was their second skill in 20% of the cases.
        // Nor those for adrenaline: 19 of 27 recorded uses of Disrupting Chop were on somebody who used no skill
        let leaves = |deed: &Deed| match &deed.what {
            Does::Leaves(stay) => stay.condition.is_some() && deed.only_if == OnlyIf::Always,
            _ => false,
        };
        let is_for_all =
            self.is_foe() && (skill.data.adrenaline > 0 || skill.deeds.iter().any(leaves));
        !is_for_all && skill.deeds.iter().any(interrupts)
    }
}

/// Whether it is of use for an ally that stands next to its foes: it hurts those around the one that it is on, or makes attacks
/// stronger.
fn is_for_front(skill: &SimSkill) -> bool {
    skill.deeds.iter().any(|deed| match &deed.what {
        Does::Leaves(stay) if deed.to == To::Target => {
            stay.on.iter().any(hurts_around_holder) || strengthens_attacks(stay)
        }
        _ => false,
    })
}

fn hurts_around_holder((when, deed): &(When, Deed)) -> bool {
    let is_around = matches!(deed.to, To::FoesAround { .. } | To::FoesAroundHolder { .. });
    is_around
        && matches!(when, When::EachSecond | When::Ends)
        && matches!(deed.what, Does::Damage(..))
}

fn strengthens_attacks(stay: &Stay) -> bool {
    let mut gives = stay.gives.iter();
    gives.any(|it| matches!(it, Gives::StrikeHarder(points) if *points > 0))
}

fn removes_hexes(does: &Does) -> bool {
    matches!(
        does,
        Does::RemoveHex | Does::RemoveHexOf(_) | Does::RemoveKind(SkillKind::Hex, _)
    )
}

/// From somebody else, and not as its price. An attack is of use all the same.
fn removes_enchantments(skill: &SimSkill, deed: &Deed) -> bool {
    match deed.what {
        Does::RemoveEnchantment => true,
        Does::RemoveKind(SkillKind::Enchantment, _) => {
            deed.to != To::Own && skill.kind != SkillKind::Attack
        }
        _ => false,
    }
}

/// Whether it hurts others near the target too.
fn hits_area(skill: &SimSkill) -> bool {
    let is_around = |deed: &Deed| {
        matches!(deed.to, To::FoesAround { .. }) || matches!(deed.what, Does::PassOn { .. })
    };
    skill.kind != SkillKind::Attack
        && skill.deeds.iter().any(|deed| match &deed.what {
            Does::Later(_, deeds) => deeds.iter().any(is_around),
            _ => is_around(deed),
        })
}

impl World {
    /// Chooses among those in range, as foes did in recordings.
    pub(super) fn whom_foes_attack(&mut self, index: usize, reach: f32) -> Option<usize> {
        self.whom_foes_choose(index, reach, None)
    }

    /// The target of a foe's attacks, or of this skill. Each skill has its own, and the attacks go on with theirs.
    fn whom_foes_choose(
        &mut self,
        index: usize,
        reach: f32,
        skill: Option<&SimSkill>,
    ) -> Option<usize> {
        let own = &self.units[index];
        let (of_last, of_company) = match skill.map(|it| it.kind) {
            None => (0.0, WORTH_OF_COMPANY),
            Some(SkillKind::Attack) => (WORTH_OF_LAST_TO_ATTACK_SKILLS, WORTH_OF_COMPANY),
            Some(_) => (WORTH_OF_LAST_TO_SPELLS, WORTH_OF_COMPANY_TO_SPELLS),
        };
        let attacks = skill.is_none_or(|it| it.kind == SkillKind::Attack);
        let is_near = own.reach <= NEAR;
        // One that has not fought yet runs past others to its first target
        let comes = own.fought_at.is_none_or(|at| at + SAME_FIGHT < self.now);
        let of_distance = match attacks && is_near {
            true if comes => WORTH_OF_DISTANCE_COMING,
            true => WORTH_OF_DISTANCE_FROM_NEAR,
            false => WORTH_OF_DISTANCE,
        };
        let is_low = own.level() < LOW_LEVEL && own.is_foe();
        let of_spirit = WORTH_OF_SPIRIT
            + match is_near {
                false if is_low => WORTH_OF_SPIRIT_TO_LOW_LEVELS,
                false if comes => WORTH_OF_SPIRIT_COMING.0,
                true if comes => WORTH_OF_SPIRIT_COMING.1,
                true if attacks => WORTH_OF_SPIRIT_TO_NEAR,
                _ => 0.0,
            };
        let of_minion = match attacks && is_near {
            true => WORTH_OF_MINION + WORTH_OF_MINION_TO_NEAR,
            false => WORTH_OF_MINION,
        };
        let hits_area = skill.is_some_and(hits_area);
        let likes_crowds = skill.is_some_and(|it| it.data.id == SPIRIT_RIFT);
        let by_ritualist = skill.is_some_and(|it| it.kind.is_spell())
            && own.agent.primary == Some(Profession::Ritualist);
        let of_last = if likes_crowds { 0.0 } else { of_last };
        let spirits_help = skill.is_some_and(|it| it.deeds.iter().any(goes_by_spirits));
        let of_wounds = if attacks {
            WORTH_OF_WOUNDS
        } else {
            WORTH_OF_WOUNDS_TO_SPELLS
        };
        let is_target = |unit: &Unit| {
            own.fights(unit)
                && (!own.is_summoned() || own.may_fight(unit))
                && unit.can_be_hurt()
                && unit.distance_to(own) <= reach
                && skill.is_none_or(|skill| can_be_target(skill, unit))
        };
        let others = self.units.iter().enumerate();
        let others = others.filter(|(other, unit)| {
            let attacks = unit.fought_at.is_some_and(|at| at + SAME_FIGHT > self.now);
            *other != index && attacks && unit.is_awake_foe() && !unit.is_against(own)
        });
        let taken: Vec<_> = others.filter_map(|(_, unit)| unit.aim).collect();
        let worth = |(index, unit): (usize, &Unit)| {
            let mut worth = of_distance * unit.distance_to(own)
                + WORTH_OF_HEALTH * unit.health
                + of_wounds * (1.0 - unit.health_part())
                + WORTH_OF_ARMOR
                    * (unit.armor(DamageKind::Physical, AddedArmor::default()) - USUAL_ARMOR)
                        as f32;
            if unit.spirit.is_some() {
                worth += of_spirit;
            } else if unit.minion.is_some() {
                worth += of_minion;
            }
            if hits_area && unit.spirit.is_some() {
                worth += WORTH_OF_SPIRIT_TO_AREAS;
            } else if hits_area && unit.minion.is_some() {
                worth += WORTH_OF_MINION_TO_AREAS;
            }
            if by_ritualist && unit.spirit.is_some() {
                worth += WORTH_OF_SPIRIT_TO_RITUALISTS;
            }
            if spirits_help && unit.spirit.is_some() {
                worth += WORTH_OF_SPIRIT_WHERE_IT_HELPS;
            } else if spirits_help && unit.minion.is_some() {
                worth += WORTH_OF_MINION_WHERE_SPIRITS_HELP;
            }
            if unit.spirit.is_some() && own.spirit.is_some() {
                worth += WORTH_OF_SPIRIT_TO_SPIRITS;
            }
            if taken.contains(&unit.id()) {
                worth += of_company;
            }
            if own.aim == Some(unit.id()) {
                worth += of_last;
            }
            if likes_crowds {
                let is_near = |it: &&Unit| {
                    own.fights(it)
                        && it.is_up()
                        && it.id() != unit.id()
                        && it.distance_to(unit) <= range::exact::ADJACENT
                };
                worth += WORTH_OF_CROWD * self.units.iter().filter(is_near).count() as f32;
            }
            (index, worth)
        };
        let units = self.units.iter().enumerate();
        let targets: Vec<_> = units
            .filter(|(_, unit)| is_target(unit))
            .map(worth)
            .collect();
        self.one_of(&targets)
    }

    /// Whom a spirit or minion of the party attacks next, of those that it can. It mostly stays with the last one.
    pub(super) fn whom_summons_attack(
        &mut self,
        index: usize,
        can: impl Fn(&Unit) -> bool,
    ) -> Option<usize> {
        let own = &self.units[index];
        let is_minion = own.minion.is_some();
        let likes = if is_minion { OF_MINIONS } else { OF_SPIRITS };
        let last = own.aim.and_then(|id| self.find(id));
        let last = last.filter(|&it| can(&self.units[it]));
        let as_others = is_minion && self.dice.roll() < THINKS_AS_OTHERS;
        if let Some(it) = last {
            let leaves = match as_others {
                true => self.favor_of(it).leaves,
                false => self.dice.roll(),
            };
            if leaves >= likes.looks_again {
                return last;
            }
        }
        let own = &self.units[index];
        let is_mate = |unit: &Unit| {
            let same = if is_minion {
                unit.minion.is_some()
            } else {
                unit.spirit.is_some()
            };
            same && unit.is_up() && !unit.is_against(own) && unit.id() != own.id()
        };
        let mates = self.units.iter().filter(|unit| is_mate(unit));
        let taken: Vec<_> = mates.filter_map(|unit| unit.aim).collect();
        let fights = |unit: &Unit| unit.fought_at.is_some_and(|at| at + SAME_FIGHT > self.now);
        // One that turns away does not choose the same again
        let units = || self.units.iter().enumerate();
        let has_others = units().any(|(it, unit)| last != Some(it) && can(unit));
        let targets: Vec<_> = units()
            .filter(|(it, unit)| can(unit) && !(has_others && last == Some(*it)))
            .map(|(index, unit)| {
                let company = taken.iter().filter(|id| **id == unit.id()).count();
                let worth = likes.distance * unit.distance_to(own)
                    + likes.company * company.min(MOST_COMPANY) as f32
                    + likes.wounds * (1.0 - unit.health_part())
                    + if fights(unit) { likes.fights } else { 0.0 };
                (index, worth)
            })
            .collect();
        let chosen = if as_others {
            let of_all = targets.into_iter().map(|(it, worth)| {
                let favor = self.favor_of(it);
                (it, worth + favor.worth)
            });
            let best = of_all.max_by(|(_, one), (_, other)| one.total_cmp(other));
            best.map(|(it, _)| it)
        } else {
            self.one_of(&targets)
        };
        self.units[index].aim = chosen.map(|it| self.units[it].id());
        chosen
    }

    /// What minions think of somebody now.
    fn favor_of(&mut self, index: usize) -> Favor {
        if self.units[index].favor.until <= self.now {
            // With this, the best one is chosen as often as by `one_of`: https://en.wikipedia.org/wiki/Gumbel_distribution
            let worth = -(-self.dice.roll().max(f32::EPSILON).ln()).ln();
            self.units[index].favor = Favor {
                until: self.now + THINK_SO_FOR,
                worth,
                leaves: self.dice.roll(),
            };
        }
        self.units[index].favor
    }

    /// One that is worth 1 more than another is chosen e times as often.
    fn one_of(&mut self, targets: &[(usize, f32)]) -> Option<usize> {
        let most = targets
            .iter()
            .fold(f32::MIN, |most, (_, worth)| most.max(*worth));
        let often = |(_, worth): &(usize, f32)| (worth - most).exp();
        let mut left = self.dice.roll() * targets.iter().map(often).sum::<f32>();
        let chosen = targets.iter().find(|target| {
            left -= often(target);
            left < 0.0
        });
        chosen.or(targets.last()).map(|(index, _)| *index)
    }

    /// What a foe that fights by the rules does next.
    pub(super) fn foe_by_rules(&mut self, index: usize) -> Doing {
        let now = self.now;
        let unit = &self.units[index];
        if unit.is_busy(now) {
            return self.turns_to_another(index);
        }
        let aim = unit.aim.and_then(|id| self.find(id));
        let is_on_its_way = aim.is_some_and(|aim| self.units[aim].distance_to(unit) > unit.reach);
        let often = if is_on_its_way {
            LOOKS_AGAIN_ON_ITS_WAY
        } else if aim.is_some_and(|aim| self.units[aim].spirit.is_some()) {
            LOOKS_AGAIN_FROM_SPIRIT
        } else {
            LOOKS_AGAIN
        };
        // None of 1,614 recorded attacks right after a skill was on somebody new, except on the target of the skill
        let goes_on = self.units[index].used_skill_last && !is_on_its_way;
        let looks_again = self.dice.roll() < often && !goes_on;
        let unit = &self.units[index];
        let (at, stands) = (unit.agent.position, unit.stands_still());
        let reach = if stands {
            unit.reach_from_here()
        } else {
            range::SPIRIT
        };
        let aim = unit.aim.filter(|_| !looks_again);
        let aim = aim.and_then(|id| self.find(id)).filter(|&target| {
            let target = &self.units[target];
            target.is_up() && target.distance_to(unit) <= reach
        });
        let aim = match aim {
            Some(aim) => aim,
            None => match self.whom_foes_attack(index, reach) {
                Some(aim) => aim,
                None => return Doing::Nothing,
            },
        };
        let id = self.units[aim].id();
        // It makes up its mind at any time in an attack, and does not finish it when it uses a skill then
        let when = self.units[index].attack_time().mul_f32(self.dice.roll());
        let unit = &mut self.units[index];
        let has_turned = looks_again && unit.aim.is_some_and(|last| last != id);
        unit.aim = Some(id);
        // It does not finish an attack on somebody else, and begins the new one at once
        if unit.swing.is_some_and(|swing| swing.target != id) {
            unit.swing = None;
            unit.next_hit = now;
        }
        // First it attacks whom it has turned to
        if has_turned {
            unit.attacks_until = now.max(unit.next_hit) + when;
        }
        // Healing that is ready again soon does not wait. About everything else it makes up its mind after each skill and after each attack
        let unit = &self.units[index];
        let decides = now >= unit.attacks_until;
        let last = unit.last_used.filter(|_| unit.used_skill_last);
        let was_attack = last.is_some_and(|it| unit.skills[it].skill.kind == SkillKind::Attack);
        if decides && was_attack && self.dice.roll() < ATTACKS_AFTER_ATTACK_SKILL {
            let unit = &mut self.units[index];
            unit.attacks_until = now.max(unit.next_hit) + when;
            return Doing::Attack(id);
        }
        let unit = &self.units[index];
        let after_attack = unit.attacks_until > unit.free_at;
        let ((chance, attack_skills), touches) = match after_attack {
            true => (AFTER_ATTACK, TOUCHES_AFTER_ATTACK),
            false => (AFTER_SKILL, TOUCHES_AFTER_SKILL),
        };
        let is_out_of_reach = self.units[aim].distance_to(unit) > unit.reach;
        let (overlooks, chance) = match (is_out_of_reach, after_attack) {
            (true, _) => (OVERLOOKS_SPELLS_OUT_OF_REACH, FALLS_BACK_OUT_OF_REACH),
            (false, false) if unit.used_skill_last => (OVERLOOKS_SPELLS_AFTER_SKILL, chance),
            (false, _) => (OVERLOOKS_SPELLS, chance),
        };
        let only = if decides {
            Only::Some {
                spells: self.dice.roll() >= overlooks,
                falls_back: self.dice.roll() < chance,
                touches: self.dice.roll() < touches,
                attacks: self.dice.roll() < attack_skills,
            }
        } else if self.dice.roll() < NOTICES_WOUNDS {
            Only::Healing
        } else if self.can_interrupt(index) {
            Only::Interrupting
        } else {
            return Doing::Attack(id);
        };
        let can_reach =
            |unit: &Unit, range| !stands || unit.agent.position.distance_to(at) <= range;
        if let Some(skill) = self.wished_skill(index, Some(aim), only, can_reach) {
            return skill;
        }
        if decides {
            // Not again before the next attack
            let unit = &mut self.units[index];
            unit.attacks_until = now.max(unit.next_hit) + when;
        }
        Doing::Attack(id)
    }

    /// A foe that uses an attack skill on somebody else than it attacks goes on with that one. After a spell on somebody else it goes
    /// back to the last target, as long as that lives: in recordings of sixteen maps it did so in 984 of 1,008 cases.
    pub(super) fn turns_after(&mut self, index: usize, slot: usize, target: AgentId) {
        let unit = &self.units[index];
        let skill = &unit.skills[slot].skill;
        if unit.is_foe() && skill.aim == Aim::Foe && skill.kind == SkillKind::Attack {
            self.units[index].aim = Some(target);
        }
    }

    /// What a foe does that is busy. On its way to use a skill on its target it can still choose another one for it.
    fn turns_to_another(&mut self, index: usize) -> Doing {
        let unit = &self.units[index];
        let doing = unit.doing;
        let Doing::Use(slot, _) = doing else {
            return doing;
        };
        let skill = &unit.skills[slot].skill;
        let has_begun = unit.cast.is_some() || unit.free_at > self.now;
        if has_begun || unit.stands_still() || skill.aim != Aim::Foe {
            return doing;
        }
        let skill = skill.clone();
        if self.dice.roll() >= LOOKS_AGAIN_ON_ITS_WAY {
            return doing;
        }
        match self.whom_foes_choose(index, range::SPIRIT, Some(&skill)) {
            Some(other) if !self.is_in_vain(index, &skill, other) => {
                Doing::Use(slot, self.units[other].id())
            }
            _ => doing,
        }
    }

    /// A skill that would be of use now, with those that cannot wait before all others.
    pub(super) fn wished_skill(
        &mut self,
        index: usize,
        aim: Option<usize>,
        only: Only,
        can_reach: impl Fn(&Unit, f32) -> bool,
    ) -> Option<Doing> {
        let now = self.now;
        let mut wishes = Vec::new();
        for slot in 0..self.units[index].skills.len() {
            let unit = &self.units[index];
            if unit.disabled[slot] || !unit.is_ready(slot, now) {
                continue;
            }
            let skill = unit.skills[slot].skill.clone();
            let heals = |deed: &Deed| {
                matches!(deed.what, Does::Heal(_)) && skill.aim.is_ally() && !skill.heals_aside
            };
            let waits = waits_for_wounds(&skill).is_some();
            // Foes spend time and energy on a skill too if nothing of what it does is simulated
            let is_idle = skill.deeds.is_empty() && !unit.is_foe();
            let is_left_out = match only {
                Only::All => false,
                Only::Healing => {
                    !(waits || skill.deeds.iter().any(heals)) || !falls_back_on(&skill)
                }
                Only::Interrupting => !unit.waits_to_interrupt(&skill),
                Only::Helping => skill.aim == Aim::Foe && !skill.deeds.iter().any(interrupts),
                Only::Some { touches, .. } if self.can_touch_somebody(index, &skill) => !touches,
                Only::Some { falls_back, .. } if falls_back_on(&skill) => !falls_back,
                Only::Some { attacks, .. } if skill.kind == SkillKind::Attack => !attacks,
                Only::Some { spells, .. } => !spells,
            };
            if is_idle || is_left_out {
                continue;
            }
            let unit = &self.units[index];
            let chooses = unit.is_foe() || unit.is_summoned();
            let aim = match aim {
                Some(_) if chooses && skill.aim == Aim::Foe => {
                    let reach = skill.range.max(range::NEARBY);
                    let last = aim.filter(|&it| can_be_target(&skill, &self.units[it]));
                    self.whom_foes_choose(index, reach, Some(&skill)).or(last)
                }
                _ => aim,
            };
            if let Some((urgency, target)) = self.use_for(index, &skill, aim)
                && can_reach(&self.units[target], skill.range)
                && !self.would_begin_by_running_up(index, &skill, target)
                && !self.is_in_vain(index, &skill, target)
                && (!self.units[index].is_foe()
                    || self.harms_around_itself(index, &skill) != Some(false)
                    || self.dice.roll() < HITS_NOBODY)
            {
                wishes.push((urgency, slot, self.units[target].id()));
            }
        }
        // Those that are as urgent as each other come in no fixed order. To foes nothing is more urgent than the rest: recorded
        // ritualists and monks took any skill that was ready, and Ancestors' Rage four times as often as if they healed first
        if !self.units[index].is_foe() {
            let first = wishes.iter().map(|(urgency, ..)| *urgency).min()?;
            if first <= AT_ONCE || self.dice.roll() < URGENT_FIRST {
                wishes.retain(|(urgency, ..)| *urgency == first);
            }
        }
        let unit = &self.units[index];
        let often = |&(_, slot, target): &(u8, usize, AgentId)| {
            let skill = &unit.skills[slot].skill;
            let often = match () {
                () if !unit.is_foe() => return 1.0,
                () if self.can_touch_somebody(index, skill) => HARMS_WHO_IS_THERE,
                () if self.harms_around_itself(index, skill) == Some(true) => HARMS_WHO_IS_THERE,
                () if falls_back_on(skill) => FALLS_BACK,
                () if strengthens_itself(skill) => STRENGTHENS_ITSELF,
                () if self.could_do_more(unit, skill, target) => WAITS_FOR_MORE,
                () => 1.0,
            };
            often * if skill.is_elite { PREFERS_ELITES } else { 1.0 }
        };
        let often: Vec<_> = wishes.iter().map(often).collect();
        let mut left = self.dice.roll() * often.iter().sum::<f32>();
        let chosen = wishes.iter().zip(&often).find(|(_, often)| {
            left -= **often;
            left < 0.0
        });
        let chosen = chosen.map(|(wish, _)| wish);
        let (_, slot, target) = *chosen.or(wishes.last())?;
        Some(Doing::Use(slot, target))
    }

    /// Whether a foe has a skill ready that waits for somebody else's. Recorded foes began 50 of 55 such skills in the first 0.75 s of
    /// that of their target, also in the middle of an attack.
    fn can_interrupt(&self, index: usize) -> bool {
        let unit = &self.units[index];
        let mut slots = unit.skills.iter().enumerate();
        slots.any(|(slot, it)| unit.waits_to_interrupt(&it.skill) && unit.is_ready(slot, self.now))
    }

    /// Whether a foe that fights from afar would run up to somebody for its first skill in a fight. Of 51 fights, recorded Afflicted
    /// Rangers began one with Throw Dirt, but often did so later, and elementalists used 2 of 31 Star Bursts first. Sensali
    /// DarkFeathers, whose attacks reach less far, began 23% of 84 fights with Enfeebling Touch.
    fn would_begin_by_running_up(&self, index: usize, skill: &SimSkill, target: usize) -> bool {
        let own = &self.units[index];
        let comes = own.fought_at.is_none_or(|at| at + SAME_FIGHT < self.now);
        let is_touch = skill.aim == Aim::Foe && skill.range <= NEAR;
        let is_far = self.units[target].distance_to(own) > NEAR;
        own.is_foe() && comes && is_touch && own.reach >= range::EARSHOT && is_far
    }

    /// Whether a touch reaches somebody without a step.
    fn can_touch_somebody(&self, index: usize, skill: &SimSkill) -> bool {
        let own = &self.units[index];
        let is_there = |unit: &Unit| {
            unit.can_be_hurt()
                && unit.is_against(own)
                && can_be_target(skill, unit)
                && unit.distance_to(own) <= skill.range
        };
        skill.aim == Aim::Foe
            && skill.kind != SkillKind::Attack
            && skill.range <= NEAR
            && self.units.iter().any(is_there)
    }

    /// Whether somebody is there whom a skill harms that is only for those around whoever uses it. Nothing for all other skills.
    fn harms_around_itself(&self, index: usize, skill: &SimSkill) -> Option<bool> {
        let own = &self.units[index];
        let range = |deed: &Deed| match deed.to {
            To::FoesNear { range, .. } | To::OthersNear(range) | To::FoesAround { range, .. } => {
                Some(range)
            }
            _ => None,
        };
        if skill.aim != Aim::Own || skill.deeds.is_empty() {
            return None;
        }
        let ranges: Option<Vec<_>> = skill.deeds.iter().map(range).collect();
        let far = ranges?.into_iter().fold(0.0, f32::max);
        let mut units = self.units.iter();
        Some(
            units.any(|unit| {
                unit.can_be_hurt() && unit.is_against(own) && unit.distance_to(own) <= far
            }),
        )
    }

    /// Whether a part of the skill needs something of the target, or little own health, that is not so now.
    fn could_do_more(&self, own: &Unit, skill: &SimSkill, target: AgentId) -> bool {
        let Some(target) = self.find(target).map(|it| &self.units[it]) else {
            return false;
        };
        let hexes = |unit: &Unit| {
            let staying = unit.staying.iter();
            staying.filter(|it| it.kind == SkillKind::Hex).count()
        };
        skill.deeds.iter().any(|deed| match deed.only_if {
            OnlyIf::Hexes(count) => hexes(target) < count,
            OnlyIf::HexOf(of) => !target.has_hex_of(of),
            OnlyIf::HealthBelow(percent) => own.health_part() * 100.0 >= percent as f32,
            OnlyIf::Interrupted | OnlyIf::UsedSkill => {
                !skill.deeds.iter().any(interrupts) && target.cast.is_none()
            }
            _ => false,
        })
    }

    /// Whether a skill is of use, how urgent that is, with 0 first, and on whom.
    fn use_for(
        &mut self,
        index: usize,
        skill: &SimSkill,
        aim: Option<usize>,
    ) -> Option<(u8, usize)> {
        let does = |wanted: fn(&Does) -> bool| skill.deeds.iter().any(|deed| wanted(&deed.what));
        let own = &self.units[index];
        let me = own.id();
        let is_ally = |unit: &Unit| {
            !unit.is_against(own)
                && unit.spirit.is_none()
                && unit.is_somebody()
                && unit.distance_to(own) <= range::SPIRIT
        };
        let has_it = |unit: &Unit| unit.has_from(skill.data.id, None);
        // Some skills cannot be used on oneself
        let can_get = |unit: &Unit| {
            is_ally(unit) && (skill.aim != Aim::OtherAlly || unit.id() != me) && unit.is_up()
        };
        let costs_spirit = skill.deeds.iter().any(|it| it.to == To::NearestAnySpirit);
        let below = match own.heals_below() {
            below if costs_spirit => below.min(HURT_AT_A_COST),
            below => below,
        };
        let hurt = |spirits: bool| {
            let those = self.units.iter().enumerate().filter(|(_, unit)| {
                unit.is_up()
                    && unit.health / unit.most_health() < below
                    && if spirits {
                        unit.spirit.as_ref().is_some_and(|it| it.master == me)
                    } else {
                        can_get(unit)
                    }
            });
            those
                .min_by(|(_, a), (_, b)| a.health_part().total_cmp(&b.health_part()))
                .map(|(index, _)| index)
        };

        if let Some(below) = waits_for_wounds(skill) {
            // It gives half of its health for it. Of 77 recorded ones 90% had more than 99%
            if does(|does| matches!(does, Does::Sacrifice(_) | Does::LosePart(_)))
                && own.health_part() < UNHURT
            {
                return None;
            }
            let those = self.units.iter().enumerate();
            let those = those
                .filter(|(_, unit)| can_get(unit) && unit.health_part() < below && !has_it(unit));
            let part = |unit: &Unit| unit.health_part();
            let most_hurt = those.min_by(|(_, a), (_, b)| part(a).total_cmp(&part(b)));
            return most_hurt.map(|(target, _)| (2, target));
        }

        // In recordings of eight maps heroes used Spirit Light 437 times, and never on a minion. But they did so 78 of 606 times
        // with Mend Body and Soul, which removes conditions, and 29 of 98 times with Remove Hex
        let with_one = |wanted: fn(&Staying) -> bool| {
            self.units.iter().position(|unit| {
                let is_minion = unit.minion.is_some() && !unit.is_against(own);
                let is_near = is_ally(unit) || is_minion && unit.distance_to(own) <= range::SPIRIT;
                let can_be_own = skill.aim != Aim::OtherAlly || unit.id() != me;
                unit.is_up() && is_near && can_be_own && unit.staying.iter().any(wanted)
            })
        };

        if does(|does| matches!(does, Does::Revive { .. } | Does::ReviveByAllies { .. })) {
            // Those who can revive others come first
            let mut dead = self.units.iter().enumerate();
            let dead = dead
                .by_ref()
                .filter(|(_, unit)| is_ally(unit) && unit.agent.is_dead())
                .min_by_key(|(_, unit)| !unit.can_revive());
            return Some((0, dead?.0));
        }
        if own.waits_to_interrupt(skill) {
            // Heroes go by what they saw a moment ago
            let late = match own.is_party() {
                true => SEES_LATE.mul_f32(self.dice.roll()),
                false => Duration::ZERO,
            };
            let target = self.whom_to_interrupt(index, skill, aim, late)?;
            // It sees what begins while it is busy with something else too, and then is quicker
            let seen = self.units[target].last_cast.filter(|_| own.is_party());
            let Some(cast) = self.units[target].cast.or(seen.map(|(cast, _)| cast)) else {
                return (self.dice.roll() < 0.5).then_some((1, target));
            };
            let within = cast.done_at.saturating_sub(cast.begun_at);
            let within = within.mul_f32(NOTICES_WITHIN);
            let seen_for = self.now.saturating_sub(cast.begun_at);
            let is_just_free = self.now.saturating_sub(self.units[index].free_at) <= THINK;
            let part = if is_just_free {
                seen_for.as_secs_f32() / within.as_secs_f32().max(THINK.as_secs_f32())
            } else {
                let left = within.saturating_sub(seen_for) + THINK;
                THINK.as_secs_f32() / left.as_secs_f32()
            };
            let part = match self.units[index].is_foe() {
                true => part * FOES_NOTICE,
                false => part,
            };
            return (self.dice.roll() < part).then_some((1, target));
        }
        let own_part = own.health_part();
        let is_spared = skill.spared_by_spirit && self.has_spirit_near(index);
        if skill.sacrifice > 0 && !is_spared && own_part < ENOUGH_TO_SACRIFICE {
            return None;
        }
        if skill.needs_corpse && self.corpse_for(index).is_none()
            || self.has_laid(index, skill.data.id)
        {
            return None;
        }
        if skill.aim.is_ally() {
            // https://wiki.guildwars.com/wiki/Spirit_Transfer: heroes use it within casting range of a spirit, also of the other side
            let has_spirit = self.spirit_to_drain(index).is_some();
            if !skill.heals_aside && does(|does| matches!(does, Does::Heal(_))) {
                let hurt = hurt(false).filter(|_| has_spirit || !costs_spirit);
                if let Some(target) = hurt {
                    return Some((2, target));
                }
                if !does(removes_conditions) {
                    return None;
                }
            }
            let mut deeds = skill.deeds.iter();
            let removes = deeds.find(|deed| removes_conditions(&deed.what));
            if let Some(deed) = removes {
                let ill = with_one(|it| it.stay.condition.is_some());
                return ill
                    .filter(|_| has_spirit || !goes_by_spirits(deed))
                    .map(|target| (3, target));
            }
            if does(removes_hexes) {
                let is_hex =
                    |it: &Staying| it.kind == SkillKind::Hex && it.stay.condition.is_none();
                // https://wiki.guildwars.com/wiki/Shatter_Hex: "The AI will only use this on party members, not other allies"
                if does(|does| matches!(does, Does::Damage(..))) {
                    let mut units = self.units.iter();
                    let hexed =
                        units.position(|unit| can_get(unit) && unit.staying.iter().any(is_hex));
                    return hexed.map(|target| (3, target));
                }
                return with_one(is_hex).map(|target| (3, target));
            }
            let gives_energy = does(|does| {
                let gives = |it: &Gives| matches!(it, Gives::EnergyPips(pips) if *pips > 0.0);
                matches!(does, Does::GainEnergy(_))
                    || matches!(does, Does::Leaves(stay) if stay.gives.iter().any(gives))
            });
            let is_for_other = skill.deeds.iter().any(|deed| deed.to == To::Target);
            if gives_energy && is_for_other {
                let part = |unit: &Unit| unit.energy / unit.max_energy.max(1) as f32;
                let units = self.units.iter().enumerate();
                let tired = units.filter(|(_, unit)| {
                    can_get(unit) && unit.max_energy > 0 && part(unit) < TIRED && !has_it(unit)
                });
                let most_tired = tired.min_by(|(_, a), (_, b)| part(a).total_cmp(&part(b)));
                return most_tired.map(|(target, _)| (3, target));
            }
        }
        // It takes health from an own minion
        if skill.deeds.iter().any(|deed| deed.to == To::NearestMinion) {
            let minion = &self.units[self.nearest_minion(index)?];
            let heals = |deed: &Deed| {
                deed.to == To::Own && matches!(deed.what, Does::Heal(_) | Does::StealHealth(_))
            };
            let takes = |does: &Does| {
                matches!(
                    does,
                    Does::StealHealth(_) | Does::LoseHealth(_) | Does::LosePart(_)
                )
            };
            if skill.deeds.iter().any(heals) || does(takes) {
                return (own_part < own.heals_below()).then_some((3, index));
            }
            aim?;
            return (!has_it(own) && !has_it(minion)).then_some((5, index));
        }
        if skill.deeds.iter().any(|deed| deed.to == To::Pet) {
            return self.use_for_pet(index, skill, aim);
        }
        if does(|does| matches!(does, Does::Raise(_) | Does::RaiseAll(_))) {
            return self.corpse_for(index).map(|_| (3, index));
        }
        // Heroes also heal their minions and get energy between fights. In recordings of four maps they did so 107 times with Blood of
        // the Master and 135 times with Spirit Siphon while no foe was near
        let may = aim.is_some() || own.is_party();
        let heals_all = does(|does| matches!(does, Does::HealUndead(_)));
        if may && (heals_all || does(|does| matches!(does, Does::HealMinions(_)))) {
            let minions = self.undead_beside(index).into_iter();
            let minions = minions
                .map(|it| &self.units[it])
                .filter(|unit| heals_all || unit.minion.as_ref().is_some_and(|it| it.master == me));
            let health: Vec<_> = minions.map(Unit::health_part).collect();
            let usual = health.iter().sum::<f32>() / health.len().max(1) as f32;
            return (!health.is_empty() && usual < HURT_MINIONS).then_some((5, index));
        }
        let mut deeds = skill.deeds.iter();
        let only_energy = deeds.all(|deed| {
            deed.to == To::Own && matches!(deed.what, Does::GainEnergy(_) | Does::DrainSpirit(_))
        });
        let drains = skill.deeds.iter().find_map(|deed| match deed.what {
            Does::DrainSpirit(percent) => Some(percent as f32 / 100.0),
            _ => None,
        });
        if let Some(part) = drains.filter(|_| may) {
            let spirit = self.spirit_to_drain(index)?;
            if self.units[spirit].energy * part < LEAST_DRAINED {
                return None;
            }
        }
        if may && only_energy && !skill.deeds.is_empty() {
            let part = own.energy / own.max_energy.max(1) as f32;
            let target = if skill.aim == Aim::Foe { aim? } else { index };
            let is_first = own.is_party() && self.dice.roll() < ENERGY_FIRST;
            let urgency = if is_first { 1 } else { 5 };
            return (part < LITTLE_ENERGY).then_some((urgency, target));
        }
        // Everything else only in a fight, except for what is always kept up
        let Some(aim) = aim else {
            return self.has_to_renew(index, skill).then_some((4, index));
        };
        if does(|does| matches!(does, Does::CallSpirits)) {
            let far = self.units.iter().any(|unit| {
                unit.spirit.as_ref().is_some_and(|it| it.master == me)
                    && unit.distance_to(own) > range::EARSHOT
            });
            return (far || hurt(true).is_some()).then_some((3, index));
        }
        if does(|does| matches!(does, Does::Summon(_))) {
            let is_there = self.has_spirit_of(index, skill);
            return (!is_there || skill.is_renewed).then_some((4, index));
        }
        let eases_rituals = does(
            |does| matches!(does, Does::Leaves(stay) if stay.gives.contains(&Gives::EasyRituals)),
        );
        if eases_rituals {
            return (!has_it(own)).then_some((3, index));
        }
        let stays_on = |to: fn(To) -> bool| {
            let mut deeds = skill.deeds.iter();
            deeds.any(|deed| to(deed.to) && matches!(deed.what, Does::Leaves(_)))
        };
        if stays_on(|to| matches!(to, To::Spirits(_))) {
            // https://wiki.guildwars.com/wiki/Armor_of_Unfeeling: heroes use it all the time in combat, even without a spirit
            if own.is_party() {
                return Some((5, index));
            }
            let mut units = self.units.iter();
            let some = units.any(|unit| {
                let is_mine = unit.spirit.as_ref().is_some_and(|it| it.master == me);
                is_mine && unit.is_up() && !has_it(unit)
            });
            return some.then_some((5, index));
        }
        // What only heals oneself waits until there is something to heal
        let heals_self = !skill.deeds.is_empty()
            && skill.deeds.iter().all(|deed| {
                let heals = |it: &Gives| matches!(it, Gives::HealthPips(pips) if *pips > 0.0);
                deed.to == To::Own
                    && match &deed.what {
                        Does::Heal(_) => true,
                        Does::Leaves(stay) => {
                            stay.on.is_empty()
                                && !stay.gives.is_empty()
                                && stay.gives.iter().all(heals)
                        }
                        _ => false,
                    }
            });
        if skill.aim == Aim::Own
            && heals_self
            && own.health / own.most_health() >= own.heals_below()
        {
            return None;
        }
        // https://wiki.guildwars.com/wiki/%22Fall_Back!%22: heroes use it to be faster, and not if all have something else for that
        let speeds_up = skill
            .deeds
            .iter()
            .find_map(|deed| match (&deed.what, deed.to) {
                (Does::Leaves(stay), To::Party(range)) if stay.gives.iter().any(is_faster) => {
                    Some(range)
                }
                _ => None,
            });
        if let Some(range) = speeds_up.filter(|_| own.is_party()) {
            let those = self
                .units
                .iter()
                .filter(|unit| unit.is_party() && unit.is_up() && unit.distance_to(own) <= range);
            let (mut all, mut moving, mut slow) = (0, 0, false);
            for unit in those {
                all += 1;
                moving += usize::from(unit.is_moving());
                slow |= !unit.all_given().any(|it| is_faster(&it));
            }
            return (slow && 2 * moving >= all).then_some((5, index));
        }
        match skill.aim {
            Aim::Own if skill.is_kept_up => (!has_it(own)).then_some((4, index)),
            Aim::Own => (!has_it(own)).then_some((5, index)),
            Aim::Ally | Aim::OtherAlly if is_for_front(skill) => {
                self.who_is_in_front(index, skill).map(|it| (5, it))
            }
            Aim::Ally | Aim::OtherAlly => {
                // Of 106 recorded Shields of Regeneration of foes none was for somebody unhurt, and 5 for one with more than 82%
                let regenerates = |deed: &Deed| {
                    let heals = |it: &Gives| matches!(it, Gives::HealthPips(pips) if *pips > 0.0);
                    matches!(&deed.what, Does::Leaves(stay) if stay.gives.iter().any(heals))
                };
                let has_to_be_hurt = own.is_foe() && skill.deeds.iter().any(regenerates);
                let below = own.heals_below();
                let is_weapon = skill.kind == SkillKind::Weapon;
                // Whoever was hurt last stands where the foes attack
                let gets_it = |unit: &Unit| {
                    let has_weapon =
                        is_weapon && unit.staying.iter().any(|it| it.kind == SkillKind::Weapon);
                    let is_attacked = unit.hurt_at.is_some_and(|at| self.now - at < ms(3_000));
                    let is_hurt = !has_to_be_hurt || unit.health_part() < below;
                    can_get(unit) && is_attacked && is_hurt && !has_it(unit) && !has_weapon
                };
                let units = self.units.iter().enumerate();
                let mut without = units.filter(|(_, unit)| gets_it(unit));
                // Foes use it as often as what heals at once: 58 Weapons of Warding and 75 Soothing Memories were recorded
                if has_to_be_hurt {
                    let part = |unit: &Unit| unit.health_part();
                    let most_hurt = without.min_by(|(_, a), (_, b)| part(a).total_cmp(&part(b)));
                    return most_hurt.map(|(target, _)| (2, target));
                }
                without.next().map(|(target, _)| (5, target))
            }
            Aim::DeadAlly => None,
            Aim::FoeMinion | Aim::Summoned | Aim::Spirit => {
                let fitting = (0..self.units.len()).filter(|&it| self.fits_aim(index, skill, it));
                let away = |it: usize| self.units[it].distance_to(&self.units[index]);
                let nearest = fitting.min_by(|a, b| away(*a).total_cmp(&away(*b)))?;
                Some((4, nearest))
            }
            Aim::Foe if self.is_kept_off(index, skill, aim) => None,
            Aim::Foe => {
                let aim = self.other_aim(index, skill, aim)?;
                let target = &self.units[aim];
                if skill.kind != SkillKind::Attack
                    && !skill.deeds.is_empty()
                    && !skill.deeds.iter().any(|deed| self.suits(index, aim, deed))
                {
                    return None;
                }
                if skill.kind == SkillKind::Hex && target.spirit.is_some() {
                    return None;
                }
                if skill
                    .deeds
                    .iter()
                    .any(|deed| removes_enchantments(skill, deed))
                {
                    let mut staying = target.staying.iter();
                    let is_enchanted = staying.any(|it| it.kind == SkillKind::Enchantment);
                    return is_enchanted.then_some((5, aim));
                }
                if skill.kind == SkillKind::Hex && has_it(target) {
                    return None;
                }
                // In recordings heroes used Empathy 248 times, and only on warriors, rangers and assassins, although Kappas and
                // Mantid Drones, who are elementalists and necromancers, attack hand to hand too
                let mut stays = skill.deeds.iter().filter_map(|deed| match &deed.what {
                    Does::Leaves(stay) => Some(stay),
                    _ => None,
                });
                let mut waits = stays.by_ref().flat_map(|stay| &stay.on);
                // And Mistrust 301 times, and only on necromancers, elementalists and mesmers: none on monks or ritualists
                let is_wrong = waits.any(|(when, _)| match when {
                    When::Attacks => !is_fighter(target),
                    When::SpellFailed => !is_attacking_caster(target),
                    _ => false,
                });
                if is_wrong && self.units[index].is_party() {
                    return None;
                }
                Some((5, aim))
            }
        }
    }

    /// The ally with the most foes next to it, also a minion, and of several one that fights hand to hand. Only such a one gets what
    /// makes attacks stronger.
    ///
    /// <https://wiki.guildwars.com/wiki/Double_Dragon>: they use it as soon as a foe is in range of an ally. In recordings of nine maps
    /// foes used Double Dragon 30 times, Ancestors' Rage 23 and Brutal Weapon 8 times. 60 were on somebody who stood next to a foe,
    /// and 59 on one that fights hand to hand. Heroes used Ancestors' Rage 20 times, 11 of them on a minion, and 17 where two or
    /// more foes stood.
    fn who_is_in_front(&self, index: usize, skill: &SimSkill) -> Option<usize> {
        let own = &self.units[index];
        let only_near = skill.deeds.iter().any(|deed| match &deed.what {
            Does::Leaves(stay) => strengthens_attacks(stay),
            _ => false,
        });
        let is_ally = |unit: &Unit| {
            unit.is_up()
                && !unit.is_against(own)
                && unit.spirit.is_none()
                && (unit.is_somebody() || unit.minion.is_some() && !only_near)
                && unit.distance_to(own) <= skill.range
                && (skill.aim != Aim::OtherAlly || unit.id() != own.id())
                && !unit.has_from(skill.data.id, None)
        };
        let least = if own.is_party() && skill.data.id == ANCESTORS_RAGE {
            2
        } else {
            1
        };
        let foes_beside = |unit: &Unit| {
            let foes = self.units.iter();
            foes.filter(|it| it.can_be_hurt() && it.is_against(unit))
                .filter(|it| it.distance_to(unit) <= range::exact::ADJACENT)
                .count()
        };
        let units = self.units.iter().enumerate();
        let fitting = units.filter_map(|(index, unit)| {
            let is_near = unit.reach <= NEAR;
            if !is_ally(unit) || only_near && !is_near {
                return None;
            }
            let foes = foes_beside(unit);
            (foes >= least).then_some((foes, is_near, index))
        });
        fitting
            .max_by_key(|&(foes, is_near, _)| (foes, is_near))
            .map(|(.., index)| index)
    }

    /// Skills that wait by the wiki until the target is as they need it: Accumulated Pain for two hexes or less than 25% of its health,
    /// Overload for somebody who uses a skill, and Painful Bond for one near a spirit of its own side.
    // The pages of these skills, and recorded foes did the same
    fn waits_for_target(&self, index: usize, skill: &SimSkill, target: usize) -> bool {
        let unit = &self.units[target];
        match skill.data.id {
            ACCUMULATED_PAIN => {
                let staying = unit.staying.iter();
                let hexes = staying.filter(|it| it.kind == SkillKind::Hex).count();
                hexes < 2 && unit.health_part() >= 0.25
            }
            OVERLOAD => unit.cast.is_none(),
            PAINFUL_BOND => !self.units.iter().any(|it| {
                it.spirit.is_some()
                    && it.is_up()
                    && !it.is_against(&self.units[index])
                    && it.distance_to(unit) <= range::exact::AREA
            }),
            _ => false,
        }
    }

    /// Nothing is there that the skill needs besides its target.
    fn is_in_vain(&self, index: usize, skill: &SimSkill, target: usize) -> bool {
        let own = &self.units[index];
        let spirit = self.nearest_spirit(index).map(|it| &self.units[it]);
        let is_near = |unit: &Unit| unit.distance_to(own) <= range::exact::SPELL;
        let foe_near = |to: &Unit, far: f32| {
            let mut units = self.units.iter();
            units.any(|unit| {
                unit.can_be_hurt() && unit.is_against(own) && unit.distance_to(to) <= far
            })
        };
        if self.units[target].distance_to(own) < skill.not_nearer
            || self.waits_for_target(index, skill, target)
            || self.breaks_chain(index, skill, target)
            || self.spoils_chain(index, skill, target)
        {
            return true;
        }
        let brings = |deed: &Deed| matches!(deed.what, Does::Duplicate);
        skill.deeds.iter().any(|deed| match (deed.to, &deed.what) {
            (_, Does::ChangeForm) => !self.has_another_form(index),
            (_, Does::ThrowInto(ground)) => self.nearest_ground(target, ground).is_none(),
            (_, Does::Later(_, deeds))
                if deeds.iter().any(|it| matches!(it.what, Does::ChangeForm)) =>
            {
                !self.has_another_form(index)
            }
            (_, Does::Leaves(stay)) if stay.on.iter().any(|(_, deed)| brings(deed)) => {
                !self.needs_duplicate(index)
            }
            // 25 of 30 recorded Wards Against Foes had somebody within 300, and the others were far from the party
            (To::Own, Does::Place(zone)) if zone.is_for == ZoneFor::Foes => {
                !foe_near(own, zone.range)
            }
            (To::FoesNear { range, .. }, Does::TakeOver) => !self.units.iter().any(|unit| {
                unit.is_up()
                    && unit.minion.as_ref().is_some_and(|it| !it.is_pet)
                    && unit.is_against(own)
                    && unit.distance_to(own) <= range
            }),
            _ if matches!(deed.only_if, OnlyIf::TargetHas(_)) => {
                let OnlyIf::TargetHas(id) = deed.only_if else {
                    return false;
                };
                !self.units[target].has_from(id, None)
            }
            (To::NearestAnySpirit, _) => self.spirit_to_drain(index).is_none(),
            (To::NearestSpirit, Does::Destroy | Does::Come | Does::SwapPlaces) => {
                !spirit.is_some_and(is_near)
            }
            (To::Dead(range), Does::ReviveWith { .. }) => !self.units.iter().any(|unit| {
                unit.is_somebody()
                    && unit.spirit.is_none()
                    && !unit.is_up()
                    && !unit.is_against(own)
                    && unit.distance_to(own) <= range
            }),
            (_, _) if deed.only_if == OnlyIf::DeadAllyNear && skill.deeds.len() == 1 => {
                let units = self.units.iter();
                let dead = units.filter(|it| !it.is_up() && it.is_party() == own.is_party());
                let mut dead = dead.filter(|it| it.is_party() || it.is_foe());
                !dead.any(|it| it.distance_to(own) <= range::exact::EARSHOT)
            }
            (To::NearestMinion, Does::Destroy) => self.nearest_minion(index).is_none(),
            (To::AllySpirits(far), Does::Destroy) => !self.units.iter().any(|unit| {
                unit.spirit.is_some()
                    && unit.is_up()
                    && !unit.is_against(own)
                    && unit.distance_to(own) <= far
            }),
            (To::FoesAroundSpirit(far), _) => {
                !spirit.is_some_and(|it| is_near(it) && foe_near(it, far))
            }
            (To::FoesAroundMinion(far), _) => {
                let minion = self.nearest_minion(index).map(|it| &self.units[it]);
                !minion.is_some_and(|it| is_near(it) && foe_near(it, far))
            }
            (To::NearestFoeSpirit, _) => !self.units.iter().any(|unit| {
                unit.spirit.is_some() && unit.is_up() && unit.is_against(own) && is_near(unit)
            }),
            _ => false,
        })
    }

    /// A dead pet is brought back first, a hurt one is healed, and the rest is for fights.
    fn use_for_pet(
        &self,
        index: usize,
        skill: &SimSkill,
        aim: Option<usize>,
    ) -> Option<(u8, usize)> {
        let does = |wanted: fn(&Does) -> bool| skill.deeds.iter().any(|deed| wanted(&deed.what));
        let revives = does(|does| matches!(does, Does::RevivePet(_)));
        let own = &self.units[index];
        let is_lost = |of: &Unit, range: f32| of.lost_pet && of.distance_to(own) <= range;
        let brings_back = skill.deeds.iter().any(|deed| match deed.to {
            // https://wiki.guildwars.com/wiki/Revive_Animal
            To::Party(range) => self.units.iter().any(|it| {
                it.is_party() == own.is_party() && !it.is_against(own) && is_lost(it, range)
            }),
            _ => own.lost_pet,
        });
        if revives && brings_back {
            return Some((3, index));
        }
        let pet = &self.units[self.pet_of(index)?];
        if does(|does| matches!(does, Does::Heal(_))) {
            return (pet.health_part() < HURT).then_some((3, index));
        }
        let aim = aim?;
        let waits = |it: &Staying| skill.kind == SkillKind::PetAttack && it.kind == skill.kind;
        let has_it = pet.has_from(skill.data.id, None) || pet.staying.iter().any(waits);
        let target = if skill.aim == Aim::Foe { aim } else { index };
        (!has_it).then_some((5, target))
    }

    /// Whom a hero uses a hex on that waits for something, or what removes an enchantment. In recordings the target of the player
    /// got 28 to 32% of these hexes and 36% of these removals, and the others went to somebody else in reach. Hexes that others near
    /// the target get too are used on the target of the player: 78% of 368 Panics and 79% of 362 Blood Bonds.
    fn other_aim(&mut self, index: usize, skill: &SimSkill, aim: usize) -> Option<usize> {
        let own = &self.units[index];
        let waits = |deed: &Deed| matches!(&deed.what, Does::Leaves(stay) if !stay.on.is_empty());
        let is_for_several = |deed: &Deed| waits(deed) && deed.to != To::Target;
        let is_hex = skill.kind == SkillKind::Hex && skill.deeds.iter().any(waits);
        let removes = skill
            .deeds
            .iter()
            .any(|deed| removes_enchantments(skill, deed));
        if own.is_foe() && skill.kind == SkillKind::Hex {
            let has_none = |unit: &Unit| {
                (unit.is_somebody() || unit.minion.is_some())
                    && own.fights(unit)
                    && unit.is_up()
                    && unit.distance_to(own) <= skill.range
                    && !unit.has_from(skill.data.id, None)
            };
            if has_none(&self.units[aim]) {
                return Some(aim);
            }
            let units = self.units.iter().enumerate();
            let others: Vec<_> = units
                .filter(|(_, unit)| has_none(unit))
                .map(|(it, _)| it)
                .collect();
            let place = self.dice.roll() * others.len() as f32;
            return others.get(place as usize).copied();
        }
        let is_hero = matches!(own.role, Role::Hero { .. });
        // https://wiki.guildwars.com/wiki/Signet_of_Lost_Souls: heroes use it on foes below 50%, also with full health and energy. Of
        // 2,574 recorded ones three quarters were on somebody with less than 48%
        if let Some(percent) = only_below(skill).filter(|_| is_hero) {
            let weakest = self.weakest(index, skill)?;
            let is_below = self.units[weakest].health_part() * 100.0 < percent as f32;
            return is_below.then_some(weakest);
        }
        if is_hero && FOR_THE_WEAKEST.contains(&skill.data.id) {
            return Some(self.weakest(index, skill).unwrap_or(aim));
        }
        let is_hex = is_hex && !(is_hero && skill.deeds.iter().any(is_for_several));
        if !(is_hero && is_hex || (is_hero || own.is_foe()) && removes) {
            return Some(aim);
        }
        let fits = |unit: &Unit| {
            (unit.is_fought() || own.is_foe() && own.fights(unit) && unit.can_be_hurt())
                && unit.spirit.is_none()
                && unit.distance_to(own) <= skill.range
                && !(is_hex && unit.has_from(skill.data.id, None))
                && !(removes
                    && !unit
                        .staying
                        .iter()
                        .any(|it| it.kind == SkillKind::Enchantment))
        };
        let units = self.units.iter().enumerate();
        let fitting: Vec<_> = units
            .filter(|(_, unit)| fits(unit))
            .map(|(it, _)| it)
            .collect();
        let place = self.dice.roll() * fitting.len() as f32;
        fitting.get(place as usize).copied()
    }

    /// The foe in range with the smallest part of its health, or one that was summoned if the skill is against those. Sometimes nobody.
    fn weakest(&mut self, index: usize, skill: &SimSkill) -> Option<usize> {
        let finds = self.dice.roll() < FINDS_THE_WEAKEST;
        let own = &self.units[index];
        let is_there = |unit: &Unit| {
            own.fights(unit)
                && unit.is_up()
                && unit.can_be_hurt()
                && unit.distance_to(own) <= skill.range
                && !(skill.kind == SkillKind::Hex
                    && (unit.spirit.is_some() || unit.has_from(skill.data.id, None)))
        };
        let is_summoned = |unit: &Unit| unit.spirit.is_some() || unit.minion.is_some();
        let units = || self.units.iter().enumerate();
        let by_health = |a: &(usize, &Unit), b: &(usize, &Unit)| {
            a.1.health_part().total_cmp(&b.1.health_part())
        };
        let summoned = units().filter(|(_, it)| is_there(it) && is_summoned(it));
        let summoned = summoned.min_by(by_health);
        let summoned = summoned.filter(|_| skill.data.id == SPIRITUAL_PAIN);
        let fought = units().filter(|(_, it)| finds && is_there(it) && it.is_fought());
        summoned.or(fought.min_by(by_health)).map(|(it, _)| it)
    }

    /// Heroes hardly ever interrupt others than their target: https://wiki.guildwars.com/wiki/Hero_behavior. In recordings 72 to 90%
    /// were on it with skills that only interrupt, and 38 to 51% with Power Drain, which also gives energy. They leave attack skills
    /// alone: 2 of 154 recorded uses of Cry of Frustration were on one.
    fn whom_to_interrupt(
        &self,
        index: usize,
        skill: &SimSkill,
        aim: Option<usize>,
        late: Duration,
    ) -> Option<usize> {
        // Not that of Power Return, which the target gets
        let gives_energy =
            |deed: &Deed| deed.to == To::Own && matches!(deed.what, Does::GainEnergy(_));
        let takes_any = skill.deeds.iter().any(gives_energy);
        let aim = aim.map(|aim| self.units[aim].id());
        let now = self.now;
        let own = &self.units[index];
        let stops_at = now + own.activation_of(skill);
        let only_spells = skill
            .deeds
            .iter()
            .any(|deed| matches!(deed.what, Does::Interrupt { only_spells: true }));
        self.units.iter().position(|unit| {
            let cast = if own.is_party() {
                let seen = unit.last_cast.filter(|(cast, at)| {
                    let is_seen = *at + late >= now && cast.begun_at + late <= now;
                    is_seen && cast.done_at + MISJUDGES > stops_at
                });
                seen.map(|(cast, _)| cast)
            } else {
                unit.cast.filter(|cast| cast.done_at > stops_at)
            };
            let Some(cast) = cast else {
                return false;
            };
            let kind = unit.skills.get(cast.slot).map(|slot| slot.skill.kind);
            (takes_any || aim == Some(unit.id()))
                && own.fights(unit)
                && unit.distance_to(own) <= skill.range + range::ADJACENT
                && kind.is_some_and(|kind| kind.is_spell() || !only_spells)
                && !(own.is_party() && kind == Some(SkillKind::Attack))
        })
    }

    /// Spells of the other side do nothing to some.
    pub(super) fn is_kept_off(&self, own: usize, skill: &SimSkill, target: usize) -> bool {
        skill.kind.is_spell()
            && self.are_foes(own, target)
            && self.units[target].is_immune(Immune::Spells)
    }

    /// Whether a skill that goes by the rules can be used on this one.
    pub(super) fn fits_aim(&self, own: usize, skill: &SimSkill, target: usize) -> bool {
        let unit = &self.units[target];
        let is_foe = unit.can_be_hurt() && self.are_foes(own, target);
        match skill.aim {
            // Whoever was the target, it is used on oneself
            Aim::Own => true,
            Aim::Foe => is_foe,
            Aim::Ally => unit.can_be_hurt() && !is_foe,
            Aim::OtherAlly => unit.can_be_hurt() && !is_foe && own != target,
            Aim::Spirit => unit.spirit.is_some() && unit.is_up() && !is_foe,
            Aim::DeadAlly => {
                unit.is_somebody() && !self.are_foes(own, target) && unit.agent.is_dead()
            }
            Aim::FoeMinion => is_foe && unit.minion.as_ref().is_some_and(|it| !it.is_pet),
            Aim::Summoned => {
                let me = self.units[own].id();
                let is_of_other = |master| master != me;
                let minion = unit.minion.as_ref().map(|it| it.master);
                let spirit = unit.spirit.as_ref().map(|it| it.master);
                unit.can_be_hurt() && minion.or(spirit).is_some_and(is_of_other)
            }
        }
    }
}

/// A skill that is ready again so soon that a foe has it nearly always. What revives is for a moment that seldom comes.
fn falls_back_on(skill: &SimSkill) -> bool {
    let revives =
        |deed: &Deed| matches!(deed.what, Does::Revive { .. } | Does::ReviveByAllies { .. });
    skill.data.recharge <= SOON_READY
        && skill.kind != SkillKind::Attack
        && !skill.deeds.iter().any(revives)
}

/// The percent of its health that the target has to have less than for all that the skill does.
fn only_below(skill: &SimSkill) -> Option<u32> {
    let below = |deed: &Deed| {
        let mut against = deed.against.iter();
        against.find_map(|it| match it {
            Against::HealthBelow(percent) => Some(*percent),
            _ => None,
        })
    };
    let all: Option<Vec<_>> = skill.deeds.iter().map(below).collect();
    all?.into_iter().max()
}

/// See [`WAITS_FOR_WOUNDS`].
fn waits_for_wounds(skill: &SimSkill) -> Option<f32> {
    let mut those = WAITS_FOR_WOUNDS.iter();
    let its = those.find(|(id, _)| *id == skill.data.id);
    its.map(|(_, below)| *below)
}

impl Unit {
    /// The part of the health below which it heals itself or others.
    fn heals_below(&self) -> f32 {
        if self.is_foe() { HURT_FOE } else { HURT }
    }
}

/// A preparation, enchantment or stance that whoever uses it has on itself.
fn strengthens_itself(skill: &SimSkill) -> bool {
    use SkillKind::{Enchantment, Preparation, Stance};
    skill.aim == Aim::Own && matches!(skill.kind, Enchantment | Preparation | Stance)
}

/// By its profession, or by its weapon if it has none.
fn is_fighter(unit: &Unit) -> bool {
    use Profession::{Assassin, Dervish, Paragon, Ranger, Warrior};
    match unit.agent.primary {
        Some(own) => matches!(own, Assassin | Dervish | Paragon | Ranger | Warrior),
        None => unit.has_mastery(),
    }
}

/// Of a profession whose spells mostly harm others.
fn is_attacking_caster(unit: &Unit) -> bool {
    use Profession::{Elementalist, Mesmer, Necromancer};
    match unit.agent.primary {
        Some(own) => matches!(own, Elementalist | Mesmer | Necromancer),
        None => !unit.has_mastery(),
    }
}

fn removes_conditions(does: &Does) -> bool {
    matches!(
        does,
        Does::RemoveConditions | Does::RemoveCondition(..) | Does::TakeConditions(_)
    )
}

/// Whether it does nothing without a spirit.
fn goes_by_spirits(deed: &Deed) -> bool {
    deed.only_if == OnlyIf::SpiritNear || deed.count.is_some_and(|it| it.of == Per::SpiritNear)
}

fn is_faster(gives: &Gives) -> bool {
    matches!(gives, Gives::FasterMove(percent) if *percent > 0)
}
