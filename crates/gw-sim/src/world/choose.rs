//! Which skill heroes and foes use when they fight by the rules, and whom foes attack.

use std::time::Duration;

use gw_core::{AgentId, Profession, SkillId, math, range};

use super::act::NOBODY_IS_HURT;
use super::eager::{eagerness, protects_itself};
use super::units::Mark;
use super::{THINK, World, usage};
use crate::fight::{
    AddedArmor, Against, Aim, DamageKind, Deed, Does, Gives, Immune, OnlyIf, Per, SkillKind, Stay,
    Staying, To, When, Which, ZoneFor,
};
use crate::ms;
use crate::scenario::SimSkill;
use crate::unit::{Doing, Favor, Role, Slot, Unit};

/// Whoever has fought within this time still does.
pub(super) const SAME_FIGHT: Duration = Duration::from_secs(4);
/// So long after its last attack a foe that has used skills goes back to the target of it. In 2,990 recorded cases from afar it did so in
/// 97% within 2 s, 78% after 4 to 5 s, 59% after 5 to 6 s, 39% after 6 to 8 s and 15% later. The wiki has nothing about it.
const GOES_BACK: Duration = ms(5_500);
/// Whoever does not reach further than this has to stand next to its target.
pub(super) const NEAR: f32 = 300.0;
/// Chance that a foe looks for a target anew each 100 ms, also in the middle of an attack. It often finds the same again. With it as
/// many attacks after attacks are on another target than in recordings of eight maps, 14% from afar and 13% hand to hand.
const LOOKS_AGAIN: f32 = 0.019;
/// The same for one that attacks somebody of the party from afar. Recorded foes left them after 24% of 4,241 attacks, and minions after 14%
/// of 3,049. With the usual chance it was 21 and 15%.
const LOOKS_AGAIN_FROM_PARTY: f32 = 0.0235;
/// The same for one that attacks a spirit, from afar and hand to hand. In recordings of 21 maps foes left one that was still there after 15%
/// of 1,490 attacks from afar, and one of the party after 20% of 5,170. By hand it was 5% of 425 and 10%.
const LOOKS_AGAIN_FROM_SPIRIT: (f32, f32) = (0.0125, 0.007);
/// The same for one that attacks a minion. From afar recorded foes left one that was still there after 13% of 4,040 attacks. By hand they
/// left one that was still beside them after 3% of 986, and with the usual chance it was 9%.
const LOOKS_AGAIN_FROM_MINION: (f32, f32) = (0.0165, 0.006);
/// The same for a foe that is still too far away from its target to attack it. Recorded foes who fight hand to hand went for the one that
/// was the nearest two seconds before the first blow in 32% of 930 cases. The more often they look again, the more of them end up at
/// whoever is in front, all at the same one: with 0.4 it was 48%.
const LOOKS_AGAIN_ON_ITS_WAY: f32 = 0.07;
/// The same on the way to attack from afar, or to use a skill from there. Recorded foes began with somebody wounded much more often than
/// simulated ones who had chosen long before.
const LOOKS_AGAIN_TO_SHOOT: f32 = 0.4;
/// The same for a foe that shoots, and whose target has gone out of its reach after an attack. The next one was on somebody else in 32% of
/// 340 recorded cases where the target had gone further than 1,400, and in 19% nearer than that.
const LOOKS_AGAIN_WHEN_LEFT: f32 = 0.06;
/// Chance that a foe who fights hand to hand looks again once when its target has gone out of its reach. After that it follows, and looks
/// as seldom as beside it. When one of the party was 160 to 300 away from recorded ones, 0.9 s after an attack, the next one was on
/// somebody else in 51% of 132 cases, and in 17% of 1,142 attacks on the party at any distance.
const LETS_GO: f32 = 0.35;
/// Right after a skill a foe goes on with its last target, by hand only if that is not further away than this. Of 296 recorded ones with it
/// nearer than 200 one attacked somebody else, except the target of an attack skill, and 11 of 23 with it further away. From afar 4%
/// of 3,990 did within 5.5 s of their last attack, whether or not it had gone out of their reach.
const STILL_BESIDE: f32 = 200.0;
/// When the target of a foe dies, it does nothing for zero to two times this long, most often once, and then looks where to go. In 890
/// recorded cases the next attack or skill came 0.8 to 1.4 s after the death in the middle half, and 1.0 s in the middle, for foes from
/// afar and hand to hand. Each foe went on at its own moment. The wiki does not know it.
const LOOKS_AROUND: Duration = ms(900);
/// The death in these recordings is that of [`super::act::FALL_TIME`], and the simulated foes were compared with one of 0.1 s.
const SEES_DEATH_AFTER: Duration = ms(170);
/// So long after it was hurt a foe thinks of its traps only so often. Any hit stops them: https://wiki.guildwars.com/wiki/Trap. The wiki
/// does not say that foes go by it, but 28% of 285 recorded ones began within 4 s of a hit, and 35% of simulated ones.
const TRAPS_WHILE_HURT: (Duration, f32) = (Duration::from_secs(4), 0.5);
/// The part of the health below which heroes heal somebody.
const HURT: f32 = 0.87;
/// Each healing skill has its own part, with the same number for everybody: of 3,600 recorded uses on somebody without a condition
/// hardly any was above it, whatever the ranks of the hero and the most health of the ally were, and as many were right below it as
/// further down. The wiki has no numbers for these.
const HEALS_BELOW: [(SkillId, f32); 4] = [
    // Mend Body and Soul
    (SkillId(1234), 0.905),
    // Spirit Light
    (SPIRIT_LIGHT, 0.855),
    // Spirit Transfer
    (SkillId(962), 0.805),
    // Rejuvenation. https://wiki.guildwars.com/wiki/Rejuvenation: only while somebody in earshot needs healing
    (REJUVENATION, 0.905),
];
const REJUVENATION: SkillId = SkillId(2204);
/// The same for foes, and [`HURT_FOE`] for all other skills. While the weakest ally had 70 to 75% of its health, Ethereal Light was the next
/// deed of recorded foes that have it in 7 of 27 cases, at 75 to 80% in 1 of 27 and at 80 to 88% in 7 of 177.
const FOES_HEAL_BELOW: [(SkillId, f32); 1] = [(SkillId(959), 0.75)];
/// In a fight Mend Body and Soul waits for a bigger wound. While the lowest of the party had 81 to 92% of its health, recorded heroes used
/// it 2.8 times in 10 min of fight, and simulated ones 14 times with the part above. Between fights that part fits.
const HEALS_BELOW_IN_FIGHTS: (SkillId, f32) = (SkillId(1234), 0.805);
/// Mend Body and Soul also takes conditions away, and in a fight heroes think of it for a wound only so often. With somebody hurt and
/// both ready, recorded ritualists used it in 14 to 22% of 1,184 choices and Spirit Light in 37 to 43%. Between fights they used it 13
/// to 15 times in a minute then, as often as simulated ones that always think of it.
const FOR_WOUNDS_TOO: (SkillId, f32) = (SkillId(1234), 0.33);
/// The same for a shout that heals those who walk.
const HURT_ON_THE_WAY: f32 = 0.8;
/// How often a hero that could use it thinks of that in a fight. Recorded ones used "Fall Back!" and "Incoming!" 22 to 33 times in a
/// minute with somebody like that in reach, and simulated ones 50 to 65 times without this.
const FOR_WALKERS_IN_FIGHTS: f32 = 0.35;
/// The same between fights: 28 times in a minute, and 18 times if the other one of the two is in effect. Simulated ones were at 41 and 58.
const FOR_WALKERS_BETWEEN_FIGHTS: f32 = 0.2;
/// For so long after a shout a hero uses no other one, in fights and between them. The wiki has nothing about it. Recorded heroes used one
/// within 0.5 s of another in 12 of 958 cases in fights, and within 1 s in 7 of 449 between them. Without this it was 37 of 843 and 51 of 481.
const BETWEEN_SHOUTS: (Duration, Duration) = (ms(500), ms(1_000));
/// Below this part of its health somebody is healed before others are cured.
const DYING: f32 = 0.4;
/// Of everybody without anything that makes faster or slower, in points per second. `Fighter::new` has the same
const USUAL_SPEED: f32 = 288.0;
/// The part of the health below which foes heal somebody. When the weakest ally had 80 to 84% of its health, 27% of 190 deeds of recorded
/// healers healed, 15% of 365 at 84 to 92%, and 4% of 144 above that. Between 60 and 80% it was 27%.
const HURT_FOE: f32 = 0.87;
/// Some are for allies with less than this part of their health, for heroes and for foes. Heroes then choose the one with the least of
/// it. By their pages in the wiki, they use Infuse Health below 55% in fights, Reversal of Fortune below 70%, Dwayna's Sorrow below 75%
/// and Divine Intervention at about 25%, and for foes it says nothing. 90% of 70 recorded ones used Reversal of Fortune below 70% too.
/// Unhurt foes with Infuse Health ready used it in 53 of 96 choices with somebody below 55%, in 15 of 39 at 55 to 80%, and nearly never
/// above. All of 20 recorded Divine Interventions were at 40% or below, and 53 of 59 Dwayna's Sorrows at 76% or below. For Death Nova
/// and Shield of Regeneration the wiki has no number either, and 90% of 155 recorded ones were below 72%, and of 106 below 81%.
const WAITS_FOR_WOUNDS: [(SkillId, Option<f32>, f32); 6] = [
    (SkillId(292), Some(0.55), 0.8),
    (SkillId(307), Some(0.7), 0.7),
    (DEATH_NOVA, Some(0.72), 0.72),
    (SkillId(246), Some(0.25), 0.4),
    (SkillId(838), Some(0.75), 0.8),
    (SHIELD_OF_REGENERATION, None, 0.84),
];
const DEATH_NOVA: SkillId = SkillId(104);
const SHIELD_OF_REGENERATION: SkillId = SkillId(261);
/// Foes do not use these on somebody who has no more than this part of its health. None of 176 recorded Death Novas was on one below 21%,
/// and 9 on one at 21 to 26%. Without this 15% of the simulated ones were, and half of the targets died before the spell was done. None
/// of 106 Shields of Regeneration was below 29%, simulated 20%. Other healing had no such limit. The wiki does not say anything about it.
const TOO_LATE: [(SkillId, f32); 2] = [(DEATH_NOVA, 0.2), (SHIELD_OF_REGENERATION, 0.28)];
/// Chance that a foe looks each 100 ms if somebody walks past it whom "None Shall Pass!" would stop. Recorded foes shouted 33 times in the
/// 48 s in which somebody moved within 240 and it was ready.
const NOTICES_WALKERS: f32 = 0.05;
/// Foes look for a skill so long after the beginning of their last one, and then again and again after the same time. Whoever uses one
/// skill after the other instead of attacking looks at the first half second at which it is free. The wiki has nothing about it. In
/// recordings of 21 maps 21% of 5,839 gaps between two skills of a foe that attacked in between were 2.0 s long, 8% 4.0 s and 3% 6.0 s,
/// and about 2% each tenth of a second beside them. A spell that leaves a foe free after 1.0 s was followed by the next one after 1.0 s
/// in 35% of 540 cases if the foe had not attacked before, but in 8% of 331 if it had, and then after 2.0 s in 32%.
pub(super) const ROUND_OF_FOES: Duration = ms(2_000);
const HALF_SECOND: Duration = ms(500);
/// Chance that such a look comes late, and by how much at most: 27% of 2,872 recorded skills at the first look, whatever the foe did in
/// the meantime, and 44% of 745 at the second.
const LOOKS_LATE: (f32, Duration) = (0.27, ms(450));
/// A foe that uses one skill after the other does not wait for the half second so often: in 10 to 20% of 2,090 recorded cases.
pub(super) const IS_AHEAD_OF_ROUND: f32 = 0.18;
/// Chance that a foe that attacks between its skills looks at the next half second too: 5% of 2,892 recorded ones used a skill there.
const IS_AHEAD_OF_ATTACKS: f32 = 0.06;
/// Of 1,414 recorded foes that turned to somebody else and used a skill next, hardly one did so within this time.
const AFTER_TURNING: Duration = ms(800);
/// Foes only give half of their health for somebody with at least this part of it.
const UNHURT: f32 = 0.95;
/// Minions are healed all at once when so many of the party's have less than this part of their health.
// https://wiki.guildwars.com/wiki/Blood_of_the_Master#Hero_Usage and https://wiki.guildwars.com/wiki/Verata%27s_Sacrifice#Hero_Usage
const HURT_MINIONS: (usize, f32) = (2, 0.5);
/// Heroes heal a single minion with less than this part of its health while nobody in the party is hurt. Of 497 recorded uses of Mend
/// Body and Soul on minions 494 were on one with less, 92% on the one with the least of it, and 483 while the whole party had more
/// than 95%.
const HURT_MINION: f32 = 0.7;
/// Heroes do not heal minions with these. https://wiki.guildwars.com/wiki/Spirit_Light says so, and unlike other healing skills. Of
/// 278 recorded uses of Spirit Transfer none was on a minion.
const NOT_FOR_MINIONS: [SkillId; 2] = [SPIRIT_LIGHT, SkillId(962)];
/// How often a hero that has little energy gets some before it helps anybody. With an ally in need and 40 to 80% of its energy the
/// next skill of a healer was Spirit Siphon in 45 to 48% of the cases in recordings of eight maps.
const ENERGY_FIRST: f32 = 0.47;
/// The same with nobody hurt. Spirit Siphon was then 75% of the skills that came next in 863 recorded cases.
const ENERGY_FIRST_IN_HEALTH: f32 = 0.7;
/// Without a foe near, heroes only think of that right after another skill, and not always. After 67% of 473 recorded uses of Life between
/// fights Spirit Siphon came next, nearly all within half a second, and hardly ever later, although the energy was as low as with the
/// others. Simulated heroes that thought of it all the time used it after 95%.
const ENERGY_AFTER_SKILL: f32 = 0.68;
/// How often a hero that is free uses an interrupt on somebody who uses a skill, each time that it thinks. In recordings of twenty maps
/// heroes began 0.25 to 0.4 interrupts for each second that foes used a skill, as often right after it had begun as later, and
/// whether it took 0.25 or 3 s: https://wiki.guildwars.com/wiki/Hero_behavior says that they have no reaction time.
const HEROES_NOTICE: f32 = 0.09;
/// The same for its own target, the only one for whom it has the interrupts that give no energy.
const HEROES_NOTICE_TARGET: f32 = 0.22;
/// So many times as often with an interrupt that gives energy, with all of its energy and for each part of it that is missing. While Power
/// Drain was ready, recorded heroes began it for 17% of 1,253 skills that foes began near them with more than 82% of their energy, for 17%
/// of 445 with 70 to 82% and for 30% of 300 with less, and simulated ones for 25, 14 and 14% without this. For Cry of Frustration and
/// Power Spike the energy did not matter. The wiki has nothing about it.
const NOTICES_FOR_ENERGY: (f32, f32) = (0.5, 3.5);
/// The wiki also says that they are never late. But of 2,839 recorded interrupts 17% began after the skill was over, half of them because
/// somebody else had stopped it, and all of these within so much time, as often early as late.
const SAW_BEFORE: Duration = ms(650);
/// So often a hero goes by what it saw then.
const GOES_BY_BEFORE: f32 = 0.32;
/// The part of the energy below which it uses skills that only give energy. Recorded ritualists used Spirit Siphon 324 times with 80
/// to 82%, about 30 times in a minute, and 11 times with 84 to 90%.
const LITTLE_ENERGY: f32 = 0.82;
/// From so far away on heroes make a spirit again that they still are in reach of, and so often when they think of it. With foes near and
/// the last one up they made Union, Shelter and Displacement 4 to 8 times in 100 s in recordings of twenty maps while it was 2,200 to
/// 2,500 away, 17 to 26 times from there on, and never closer. The wiki does not say how far away it has to be.
const LEAVES_SPIRIT_EARLY: (f32, f32) = (2_200.0, 0.2);
/// Heroes do not use Spirit Siphon for less. https://wiki.guildwars.com/wiki/Spirit_Siphon
const LEAST_DRAINED: f32 = 6.0;
/// The part of its energy below which others give somebody energy. https://wiki.guildwars.com/wiki/Hero_behavior
const TIRED: f32 = 0.5;
/// Nobody pays with its health with less than this part of it. Made up, as the wiki says nothing about it.
const ENOUGH_TO_SACRIFICE: f32 = 0.5;

/// Whom the spirits and minions of the party attack. Before each attack they weigh all foes in reach anew, and the last one has a head
/// start. In the recordings of twenty maps spirits left a foe that still lived in 7% of 1,571 attacks when all others in reach had lost
/// less health by half or more of it, and in 70% of 487 when another one had lost more by that much. For minions it was 12 and 59%.
/// https://wiki.guildwars.com/wiki/Binding_ritual says nothing about it, and https://wiki.guildwars.com/wiki/Minion that they keep to
/// the foe that their master attacks until it dies. What the player or a necromancer attacked made no difference to 1,013 choices.
/// Like foes they go for the weakest "by health and armor rating" and the closest: https://wiki.guildwars.com/wiki/Foe
struct Liking {
    distance: f32,
    /// For each point against physical damage. With as much of everything else, minions took casters 3 times as often as warriors, and
    /// spirits 1.7 times.
    armor: f32,
    /// For each other one that attacks it already.
    company: f32,
    /// How much a foe without any health left would count, and the power of the part that is lost: with 0.5 the first wounds count most.
    wounds: (f32, f32),
    /// Has fought in the last seconds.
    fights: f32,
    /// Is the one that it has attacked last.
    stays: f32,
    /// Is a spirit of a foe. In recordings of twenty maps spirits attacked one in 7% of 2,252 attacks with a foe in reach too, and
    /// minions in 9% of 3,103. The wiki has nothing about it.
    spirit: f32,
    /// How often it attacks the last one again without a look at the others.
    goes_on: f32,
}
/// Fitted to 11,568 attacks with the last foe still in reach, and 6,831 without. Of two foes about as near they took the one that had
/// lost more in 85% of 2,714 cases, if it was 15% or more.
const OF_SPIRITS: Liking = Liking {
    distance: -0.0014,
    armor: -0.015,
    company: 0.3,
    wounds: (4.5, 0.5),
    fights: 0.0,
    stays: 0.5,
    spirit: -2.1,
    goes_on: 0.0,
};
/// Fitted to the first minion of each group that chose. 65% of 1,013 took the most wounded foe, and of two about as near 85% of 405 the
/// one that had lost more, if it was 15% or more. They choose alike because they think alike: [`THINKS_AS_OTHERS`].
const OF_MINIONS: Liking = Liking {
    distance: -0.0024,
    armor: -0.025,
    company: 0.0,
    wounds: (5.0, 0.5),
    fights: 1.0,
    stays: 0.0,
    spirit: -0.75,
    goes_on: 0.57,
};
const MOST_COMPANY: usize = 3;
/// How often a spirit or minion thinks the same of a foe as all others of its kind, and how long they do so. When two recorded minions
/// beside each other chose at the same time and another foe was as good, they took the same one in 67% of 1,313 cases, and two spirits in
/// 68% of 2,071.
const THINKS_AS_OTHERS: f32 = 0.6;
/// Two minions within 60 of each other took the same foe in 88% of 3,573 cases at the same time, and in 77% 3 s later.
pub(super) const THINK_SO_FOR: Duration = Duration::from_secs(3);

/// Skills that are ready again this soon are what foes fall back on.
const SOON_READY: Duration = ms(2_000);
/// How often foes used such a skill for each time that they used another one while both were ready. Counted on Sunqua Vale and
/// Panjiang Peninsula: 147 to 367. On Kinya Province and Minister Cho's Estate it was the same: 135 to 336.
const FALLS_BACK: f32 = 0.8;
/// The same for the first thing in a fight: a third as often as others, by the middle one of 18 such skills and of 186 others.
const FALLS_BACK_AT_FIRST: f32 = 0.35;
/// The same for preparations. Of the first three skills of foes, in 1,656 choices among several on eight maps, such a skill came 4.8
/// times as often as another one: Kindle Arrows was the first in 95% of the cases.
const PREPARES: f32 = 4.8;
/// The same for enchantments and stances for itself. How often foes take each one is with the skills, and this is for those that
/// nobody has recorded.
const STRENGTHENS_ITSELF: f32 = 2.2;
/// The same for elite skills, of 59 that were recorded.
const PREFERS_ELITES: f32 = 1.6;
/// The same for skills that do more to a target with hexes or one that is using a skill, while it is not so. Accumulated Pain was the
/// first skill in 1 of 39 cases, and the third in 56%, when two hexes were there.
const WAITS_FOR_MORE: f32 = 0.14;
/// The same for a touch while somebody stands beside the foe, and for a skill that harms those around it while somebody is there. When
/// one was ready, recorded foes of nineteen maps touched somebody in 47% of 720 choices after a skill and in 32% of 416 after an
/// attack. Without this simulated ones did so half as often.
const HARMS_WHO_IS_THERE: f32 = 3.0;
/// Chance that a foe wants a skill that harms only those around itself while nobody is there, each time that it thinks of it. Recorded foes
/// began 2 of 72 such skills with nobody near, where any of the party was within 1,500: Inferno, Aftershock, Unholy Feast, Shockwave
/// and "None Shall Pass!". That one knocks down only those who move, and somebody fell in 44 of 50 recorded uses, but in 80 of 461
/// simulated ones while anybody near was enough. The second one is for skills that take no time: foes think of them more often.
const HITS_NOBODY: (f32, f32) = (0.02, 0.003);
/// For so long after another foe has begun a skill on somebody, a foe leaves out the same skill on that one, and so often it uses it all
/// the same. The wiki has nothing about it. In recordings of 21 maps a foe did so 335 times in the first 1.75 s and simulated ones 997
/// times without this, whether the skill takes 0.75 or 3 s, and after that as often as they. Of 597 recorded Ice Spears 8 were begun
/// while another foe was using it on the same target, and of 605 simulated ones 86. On somebody else recorded foes used the same skill
/// as often as simulated ones at any time. Those who begin at the same moment do not see each other: 62 recorded ones did, and 90
/// simulated ones.
const LEAVES_IT_TO_OTHERS: (Duration, f32) = (ms(1_750), 0.25);

/// Chance that a foe thinks of a spell that is always ready, and of an attack skill, when it looks after a skill and after an attack. In
/// recordings of eight maps a foe that could use a spell like that did so next in 17% of 595 cases after a skill and in 16% of 1,736
/// after an attack. With an attack skill that recharges in up to 3 s it was 11% of 345, and 25% of 476.
const AFTER_SKILL: (f32, f32) = (0.3, 0.35);
const AFTER_ATTACK: (f32, f32) = (0.35, 0.8);
/// The same for a touch such as Vampiric Bite while somebody stands beside the foe.
const TOUCHES_AFTER_SKILL: f32 = 0.7;
const TOUCHES_AFTER_ATTACK: f32 = 0.45;

/// How much an attack counts against the skills that are ready, for a foe that did not attack before its last one: from afar and hand to
/// hand. Each skill counts as much as the foe is eager to use it.
const GOES_OVER_TO_ATTACKS: (f32, f32) = (0.24, 0.02);
/// Chance that a foe looks for another skill as soon as an attack skill is over, before it attacks again: if it attacked before that one,
/// and if not, from afar and hand to hand. Another skill came next in 8 and 17% of the recorded cases from afar and in 14 and 28% of those
/// by hand.
pub(super) const LOOKS_AFTER_ATTACK_SKILL: [(f32, f32); 2] = [(0.16, 0.32), (0.32, 0.5)];
/// Chance that it thinks of anything but attack skills then, from afar and hand to hand. With a spell or a signet ready recorded foes used
/// it next in 3.5% of 1,569 cases by hand and in 7% of 811 from afar, and a stance or a shout in 7% of 707 and 1% of 401. Without this it
/// was 10 and 10%, and 10 and 3%. The wiki has nothing about it.
const OTHERS_AFTER_ATTACK_SKILL: (f32, f32) = (0.5, 0.4);
/// Chance that a foe who fights hand to hand and attacked before its last spell, stance or shout looks for a skill at the moment when it
/// would attack again. Another skill came next in 17% of 237 recorded cases after a stance or a shout and in 28% of 513 after others,
/// more than half of them attack skills, and when it looked only every 2 s in 4 and 10%.
pub(super) const LOOKS_BEFORE_NEXT_BLOW: f32 = 0.4;

/// Chance that a foe looks for a skill and attacks once more, although a spell that takes long to recharge is ready. Fitted to how many
/// skills foes used a minute in recordings of 21 maps. That they use most of those about a second later than they could, as Vapor Blade
/// and Healing Burst, comes from looking only every 2 s.
const OVERLOOKS_SPELLS: f32 = 0.1;
/// The same while its target is out of reach of its weapon. Then recorded foes who fight hand to hand had a skill ready and began an
/// attack next in 5% of 865 cases, as Rockhide Dragons that stand far away and use one spell after the other.
const OVERLOOKS_SPELLS_OUT_OF_REACH: f32 = 0.05;
/// Chance that it then thinks of a spell that is always ready.
const FALLS_BACK_OUT_OF_REACH: f32 = 0.9;

/// Whether it is a shout like "None Shall Pass!".
fn stops_walkers(skill: &SimSkill) -> bool {
    let is_against_them = |deed: &Deed| deed.against.contains(&Against::Moving);
    skill.is_instant() && skill.aim == Aim::Own && skill.deeds.iter().any(is_against_them)
}

/// See [`HITS_NOBODY`].
fn hits_nobody(skill: &SimSkill) -> f32 {
    let (others, instants) = HITS_NOBODY;
    if skill.is_instant() { instants } else { others }
}

/// Foes notice that they can interrupt somebody at any time within so many times what the spell takes, as often early as late,
const NOTICES_WITHIN: f32 = 1.2;
/// and only in so many cases. In recordings of eighteen maps they used such skills 55 times, and without this 80 times.
const FOES_NOTICE: f32 = 0.6;

/// Heroes use these on the weakest foe in range, and not on the target of the player: with somebody weaker there than that one, 66% of
/// 767 recorded Spiritual Pains and 72% of 160 Putrid Biles were on the weakest, and 14 to 18% of the other skills.
const FOR_THE_WEAKEST: [SkillId; 2] = [SPIRITUAL_PAIN, PUTRID_BILE];
// https://wiki.guildwars.com/wiki/Spiritual_Pain: "Heroes [...] will prioritize summoned creatures if in range"
const SPIRITUAL_PAIN: SkillId = SkillId(1336);
const ACCUMULATED_PAIN: SkillId = SkillId(1052);
const OVERLOAD: SkillId = SkillId(898);
/// https://wiki.guildwars.com/wiki/Soul_Leech: "Unlike Backfire, the AI will cast until death while under the effects of this hex." In 64 s
/// with Backfire on them recorded heroes began four spells, all Remove Hex, where 18 are usual, and ten signets, skills and rituals.
const BACKFIRE: SkillId = SkillId(28);
const MALIGN_INTERVENTION: SkillId = SkillId(122);
const PAINFUL_BOND: SkillId = SkillId(1237);
/// How often they do so.
const FINDS_THE_WEAKEST: f32 = 0.85;
// https://wiki.guildwars.com/wiki/Ancestors%27_Rage: heroes only use it if more than one foe is next to the target
const ANCESTORS_RAGE: SkillId = SkillId(1246);
/// How often heroes take the most urgent skill. Else they take any one that is of use. With somebody below 80% of the health and a
/// healing spell ready, recorded healers of eighteen maps healed in 74% of 1,729 choices, and simulated ones without this in 95%.
const URGENT_FIRST: f32 = 0.6;
/// The chance for each of its skills that a hero thinks of it when it has just attacked. In recordings a mesmer with many skills went
/// on attacking after 23% of its attacks, a ritualist with few after 54%, and one with Lamentation ready still after 49%. Simulated
/// ones without this did so after 14, 28 and 10%.
const THINKS_OF_SKILL: f32 = 0.47;
/// The same for healing somebody who is hurt. Recorded healers attacked in 13 to 22% of 1,184 choices with somebody hurt and their
/// healing skills ready, and with the chance above it was 26 to 36%.
const THINKS_OF_HEALING: f32 = 0.56;
/// What heroes use all the time: Unnatural Signet, if its target has a hex or an enchantment, and Armor of Unfeeling. The wiki says that
/// they "do not take into account" what the target has: https://wiki.guildwars.com/wiki/Unnatural_Signet. But in recordings the signet was
/// 37 to 61% of what 2,094 of their skills were followed by with a hex on the target, and 23 to 42% of 876 without one.
const USUAL_SKILLS: [SkillId; 2] = [SkillId(934), SkillId(1232)];
/// The chance of `THINKS_OF_SKILL` for these. Recorded heroes used them after 47 and 49% of their attacks with the skill ready.
const THINKS_OF_USUAL_SKILL: f32 = 0.6;
/// They choose these so many times as often as another skill of use. After 52% of their skills recorded mesmers used Unnatural Signet
/// when it was ready, and without this it was 35%.
const PREFERS_USUAL_SKILLS: f32 = 2.3;
/// And shouts, which take no time. "Stand Your Ground!" was the first of 58% of 353 recorded fights and of 27% without this.
const PREFERS_SHOUTS: f32 = 10.0;
/// Others that they choose more often. A healer with somebody hurt used Spirit Transfer, which takes a quarter of a second, about as
/// often as its two other healing skills together, and without this a third of that. Rejuvenation was used 5 to 7 times in a minute with
/// somebody hurt and the last one gone, and 3 times without this. With a foe near and two minions below half, Blood of the Master was 42% of
/// what 419 recorded deeds were, and 25% without this and [`THINKS_OF_HEALING`]. Shelter was the first skill of its hero in 40% of 353 fights, and the
/// other three rituals in 7 to 15%. Spirit Light was used 15% less often with somebody to use it on than without this. Protective Was Kaolai
/// was what came next in 55% of 369 choices with it ready and nobody hurt, however many others came before, and in 38 to 44% without this
/// once another one had come before. Shatter Enchantment was used 0.29 times in a second with it ready and an enchanted foe in reach, for
/// half an hour in all, and 0.21 times without this.
const PREFERS: [(SkillId, f32); 7] = [
    // Shatter Enchantment
    (SkillId(69), 1.6),
    // Blood of the Master
    (SkillId(120), 1.9),
    (SPIRIT_LIGHT, 0.65),
    (SkillId(962), 2.0),
    (REJUVENATION, 2.5),
    (SHELTER, 3.0),
    // Protective Was Kaolai
    (SkillId(1219), 1.7),
];
const SHELTER: SkillId = SkillId(982);
/// What a hero begins without a foe in its own reach while the player fights one: how often in a second it thinks of that, and the part of
/// them that comes in the moment in which the first hero begins with a foe, see [`World::enters_combat`]. By the wiki they use Recuperation
/// "as soon as combat has been entered" and Armor of Unfeeling "indiscriminately in combat", but Shelter, Union and Displacement once they
/// "have entered combat or aggroed an enemy" themselves (<https://wiki.guildwars.com/wiki/Recuperation> and the pages of the others). In
/// recordings of twenty maps, with it ready and every foe more than 1,250 away, they began Shelter 6 times in 100 half seconds before that
/// moment and 8 times after it, but 23 times in it. For Recuperation it was 5, 7 and 14, for Armor of Unfeeling 2, 3 and 5, and for Union
/// and Displacement 1 to 2.
const BEGINS_ON_ITS_WAY: [(SkillId, f32, f32); 5] = [
    (SHELTER, 0.2, 0.17),
    (SkillId(981), 0.16, 0.08),
    (SkillId(1232), 0.08, 0.03),
    (SkillId(911), 0.04, 0.01),
    (SkillId(1249), 0.04, 0.01),
];
/// Below half of the health it is the other way around: 44% of the first heals were Spirit Light and 16% Mend Body and Soul, 100 times in
/// recordings of twenty maps, and 31 and 26% without this.
const SPIRIT_LIGHT: SkillId = SkillId(915);
const PREFERS_SPIRIT_LIGHT_BELOW: (f32, f32) = (0.5, 2.0);
/// And two that they often do not think of although they are of use. With Lamentation ready and a foe in reach it was 15% of what they did
/// next, 3,101 times, and 30% without this. https://wiki.guildwars.com/wiki/Lamentation only says that a spirit has to be near. Blood is
/// Power was used 17.5 times in a minute with somebody below half of the energy, and 20 times without this.
const THINKS_SELDOM_OF: [(SkillId, f32); 4] = [
    (SkillId(916), 0.38),
    (SkillId(119), 0.7),
    // Crude Swing and Elemental Resistance: "rarely" on their pages
    (SkillId(353), 0.1),
    (SkillId(72), 0.1),
];
/// Reviving and interrupting do not wait for that.
const AT_ONCE: u8 = 1;
/// Nor do these that often on a foe below half of its health: Signet of Lost Souls, for which
/// https://wiki.guildwars.com/wiki/Signet_of_Lost_Souls names that part, and Putrid Bile, which harms those around whoever dies with it. With
/// both ready and such a foe near, 339 recorded deeds were the signet in 37% and Putrid Bile in 33% of the cases, and with only one of them
/// ready it was that one in 53% of 1,317 and 54% of 351. Simulated it was 60 and 8%, and 59 and 32%, when only the signet did not wait, but always.
const AT_ONCE_ON_WOUNDED: (f32, f32) = (0.65, 0.4);
const PUTRID_BILE: SkillId = SkillId(2058);
/// Healing somebody comes next.
const HEALING: u8 = 2;

// Punishing Shot: "AI will use this for the damage and not the interrupt", https://wiki.guildwars.com/wiki/Punishing_Shot. Disrupting
// Stab: "The AI will use this skill to start an attack chain, without regard to its interruption effect"
const NOT_TO_INTERRUPT: [SkillId; 2] = [SkillId(409), SkillId(1025)];
// "Normal mode foe AI will only use this skill to interrupt spells", https://wiki.guildwars.com/wiki/Savage_Shot
const DISRUPTING_CHOP: SkillId = SkillId(340);
const SAVAGE_SHOT: SkillId = SkillId(426);

/// Which skills somebody thinks about.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Only {
    All,
    Interrupting,
    /// Shouts that harm only those near who move.
    Stopping,
    /// Interrupts, and what heroes use all the time.
    Usual,
    /// Shouts and stances for whoever uses them.
    AtOnce,
    /// Skills for whoever uses them that need no time before they work.
    WithoutCasting,
    /// Everything but what is kept up, what heals all minions, and shouts and stances for whoever uses them.
    WithoutRenewing,
    /// Only that.
    Renewing,
    /// See [`BEGINS_ON_ITS_WAY`].
    OnItsWay,
    /// The same in the moment in which the first hero begins with a foe.
    EntersCombat,
    /// What a foe has not weighed yet as the first thing that it does in a fight.
    First,
    /// The same for a foe that has not turned to anybody yet: only what is for itself and its allies.
    FirstForOwnSide,
    /// All of them, for a foe that uses one skill after the other, see [`GOES_OVER_TO_ATTACKS`].
    InARow,
    /// Those that are allowed: spells that take long to recharge, what is ready again soon, touches of somebody beside it, and attack
    /// skills. Without `others` nothing but attack skills.
    Some {
        spells: bool,
        falls_back: bool,
        touches: bool,
        attacks: bool,
        others: bool,
    },
}

impl Only {
    /// Without a foe in the reach of the hero itself.
    fn is_early(self) -> bool {
        matches!(self, Only::OnItsWay | Only::EntersCombat)
    }

    /// The first thing that a foe does in a fight.
    fn is_first(self) -> bool {
        matches!(self, Only::First | Only::FirstForOwnSide)
    }
}

/// The last skill of a foe.
pub(super) struct Looked {
    pub begun_at: Duration,
    pub busy: Duration,
    /// Whether it attacks after it, instead of using one skill after the other.
    pub attacks: bool,
    /// Chance that it looks for the next one as soon as it can.
    pub looks_at_once: f32,
}

/// Has not attacked yet, or so long ago that it does not go back to that target.
pub(super) fn begins_to_attack(unit: &Unit, now: Duration) -> bool {
    unit.attacked_at.is_none_or(|at| at + GOES_BACK < now)
}

/// Whether it is used on somebody of the other side.
fn is_for_others(skill: &SimSkill) -> bool {
    matches!(skill.aim, Aim::Foe | Aim::FoeMinion)
}

impl Unit {
    /// A foe does not begin its fight with a skill for itself or its allies.
    pub(super) fn leaves_out_its_side(&mut self) {
        if let Some(opening) = &mut self.opening {
            for (weighed, slot) in opening.weighed.iter_mut().zip(self.skills.iter()) {
                *weighed |= !is_for_others(&slot.skill);
            }
        }
    }

    /// Whether the last thing it did in this fight was an attack, with the weapon or a skill.
    pub(super) fn is_attacking_again(&self, now: Duration) -> bool {
        let last = self.last_used.filter(|_| self.used_skill_last);
        let is_attack = |slot: usize| self.skills[slot].skill.kind == SkillKind::Attack;
        last.is_none_or(is_attack) && self.attacked_at.is_some_and(|at| at + SAME_FIGHT > now)
    }

    /// Whether it uses skills that only give energy.
    fn has_little_energy(&self) -> bool {
        self.energy / (self.max_energy.max(1) as f32) < LITTLE_ENERGY
    }
}

/// Not that of Power Return, which the target gets.
fn gives_energy(deed: &Deed) -> bool {
    deed.to == To::Own && matches!(deed.what, Does::GainEnergy(_))
}

fn interrupts(deed: &Deed) -> bool {
    matches!(deed.what, Does::Interrupt { .. })
}

impl Unit {
    /// Whether it uses the skill only while its target uses one.
    pub(super) fn waits_to_interrupt(&self, skill: &SimSkill) -> bool {
        // Teinai's Wind only interrupts those who burn, and does something to everybody else too
        let of_the_ill = |of: &Against| matches!(of, Against::Condition(_) | Against::AnyCondition);
        let interrupts = |deed: &Deed| {
            deed.only_if == OnlyIf::Always
                && matches!(deed.what, Does::Interrupt { .. })
                && !deed.against.iter().any(of_the_ill)
        };
        // Lightning Javelin and Signet of Clumsiness stop attacks, for which heroes do not wait like that
        let of_attacks = |deed: &Deed| deed.against.contains(&Against::Attacking);
        let stops_attacks = self.is_party() && skill.deeds.iter().any(of_attacks);
        // Foes do not keep those for it that leave a condition too: Broad Head Arrow was their second skill in 20% of the cases.
        // Nor those for adrenaline: 19 of 27 recorded uses of Disrupting Chop were on somebody who used no skill
        let leaves = |deed: &Deed| match &deed.what {
            Does::Leaves(stay) => stay.condition.is_some() && deed.only_if == OnlyIf::Always,
            _ => false,
        };
        let is_for_all = self.is_foe()
            && (skill.data.adrenaline > 0
                || skill.deeds.iter().any(leaves)
                || NOT_TO_INTERRUPT.contains(&skill.data.id));
        // https://wiki.guildwars.com/wiki/Disrupting_Chop: "Heroes will use this skill on recharge"
        let is_at_once = self.is_party() && skill.data.id == DISRUPTING_CHOP;
        !is_for_all && !is_at_once && !stops_attacks && skill.deeds.iter().any(interrupts)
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
    let mut gives = stay
        .gives
        .iter()
        .chain(stay.gives_while.iter().map(|(_, it)| it));
    gives.any(|it| matches!(it, Gives::StrikeHarder(points) if *points > 0))
}

/// How much more often what helps attacks or spells goes to an ally who has begun something against a foe in the last 5 s than to
/// another one. Recorded foes chose such a one in 52 to 57% of the cases with Splinter Weapon, Nightmare Weapon and Weapon of
/// Quickening, and 31 to 37% of the others were such. "Engaged in combat" says the page of Brutal Weapon.
const FAVORS_FIGHTING: f32 = 2.4;

/// Whom a skill for an ally is of use for, whether somebody attacks that one or not: Splinter Weapon and Nightmare Weapon for whoever
/// fights with a weapon, Weapon of Quickening for whoever casts, and Wailing Weapon and what is kept up for anybody.
///
/// The pages of Splinter Weapon, Nightmare Weapon and Weapon of Quickening say so of heroes. In recordings of 25 runs foes put 75 of 79
/// Splinter Weapons on fighters and none of 137 Weapons of Quickening. The ally had been hurt within 3 s in 23 to 47% of the cases with
/// these five, but in 60 to 100% with everything else that foes use on an ally.
#[derive(Clone, Copy, PartialEq)]
enum Helps {
    /// Those with a weapon, and others if there is none of them.
    FightersFirst,
    Fighters,
    Casters,
    Anybody,
}

impl Helps {
    fn of(skill: &SimSkill) -> Option<Helps> {
        let stays = skill.deeds.iter().filter_map(|deed| match &deed.what {
            Does::Leaves(stay) if deed.to == To::Target => Some(stay),
            _ => None,
        });
        let on_hits = |stay: &Stay| {
            let mut deeds = stay.on.iter().filter(|(when, _)| *when == When::Hits);
            deeds.find_map(|(_, deed)| match deed.what {
                // 33 of 148 recorded Nightmare Weapons were on casters, 21 of them with no fighter near who had no weapon spell
                Does::StealHealth(_) => Some(Helps::FightersFirst),
                Does::Damage(..) => Some(Helps::Fighters),
                Does::Interrupt { .. } => Some(Helps::Anybody),
                _ => None,
            })
        };
        let for_spells = |stay: &Stay| {
            let mut gives = stay.gives.iter();
            gives.any(|it| matches!(it, Gives::FasterRecharge(Which::Spells, _)))
        };
        stays.into_iter().find_map(|stay| match on_hits(stay) {
            None if for_spells(stay) => Some(Helps::Casters),
            None if skill.is_kept_up => Some(Helps::Anybody),
            helps => helps,
        })
    }

    fn fits(self, unit: &Unit) -> bool {
        match self {
            Helps::Fighters | Helps::FightersFirst => is_fighter(unit),
            Helps::Casters => !is_fighter(unit),
            Helps::Anybody => true,
        }
    }
}

/// The part of a spirit's energy that it takes.
fn drains_spirit(skill: &SimSkill) -> Option<f32> {
    skill.deeds.iter().find_map(|deed| match deed.what {
        Does::DrainSpirit(percent) => Some(percent as f32 / 100.0),
        _ => None,
    })
}

fn gives_only_energy(skill: &SimSkill) -> bool {
    let is_energy = |does: &Does| matches!(does, Does::GainEnergy(_) | Does::DrainSpirit(_));
    let mut deeds = skill.deeds.iter();
    !skill.deeds.is_empty() && deeds.all(|deed| deed.to == To::Own && is_energy(&deed.what))
}

fn is_usual(skill: &SimSkill, target: Option<&Unit>) -> bool {
    let does_more = |unit: &Unit| {
        let mut staying = unit.staying.iter();
        staying.any(|it| is_hex(it) || it.kind == SkillKind::Enchantment)
    };
    USUAL_SKILLS.contains(&skill.data.id)
        && (skill.aim != Aim::Foe || target.is_some_and(does_more))
}

pub(super) fn is_hex(it: &Staying) -> bool {
    it.kind == SkillKind::Hex && it.stay.condition.is_none()
}

fn removes_hexes(does: &Does) -> bool {
    matches!(
        does,
        Does::RemoveHex | Does::RemoveHexOf(_) | Does::RemoveKind(SkillKind::Hex, _)
    )
}

/// Whether a skill hurts whoever uses it under Backfire, and does not take that away.
fn is_punished(skill: &SimSkill) -> bool {
    skill.kind.is_spell() && !skill.deeds.iter().any(|deed| removes_hexes(&deed.what))
}

/// Whether the target has to have an enchantment. For foes that is not so if the skill harms everybody: 22 of 62 recorded Chilblains were on
/// spirits and minions, see `removes_nothing_there`.
fn needs_enchantment(own: &Unit, skill: &SimSkill) -> bool {
    let harms = |deed: &Deed| {
        deed.only_if == OnlyIf::Always
            && deed.against.is_empty()
            && matches!(deed.what, Does::Damage(..))
    };
    let mut deeds = skill.deeds.iter();
    deeds.any(|deed| removes_enchantments(skill, deed))
        && !(own.is_foe() && skill.deeds.iter().any(harms))
}

/// From somebody else, and not as its price. An attack is of use all the same.
pub(super) fn removes_enchantments(skill: &SimSkill, deed: &Deed) -> bool {
    match deed.what {
        Does::RemoveEnchantment => true,
        Does::RemoveKind(SkillKind::Enchantment, _) => {
            deed.to != To::Own && skill.kind != SkillKind::Attack
        }
        _ => false,
    }
}

impl World {
    /// Whom a spirit or minion of the party attacks next, of those that it can. `among` has all that it could perhaps.
    pub(super) fn whom_summons_attack(
        &mut self,
        index: usize,
        among: &[usize],
        can: impl Fn(&Unit) -> bool,
    ) -> Option<usize> {
        let own = &self.units[index];
        let is_minion = own.minion.is_some();
        let likes = if is_minion { OF_MINIONS } else { OF_SPIRITS };
        let last = own.aim.and_then(|id| self.find(id));
        let last = last.filter(|&it| can(&self.units[it]));
        if last.is_some() && self.dice.roll() < likes.goes_on {
            return last;
        }
        let as_others = self.dice.roll() < THINKS_AS_OTHERS;
        let own = &self.units[index];
        let is_mate = |unit: &Unit| {
            let same = if is_minion {
                unit.minion.is_some()
            } else {
                unit.spirit.is_some()
            };
            same && unit.is_up() && !unit.is_against(own) && unit.id() != own.id()
        };
        let made = self.units.with(if is_minion {
            Mark::Minion
        } else {
            Mark::Spirit
        });
        let mates = made.map(|(_, unit)| unit).filter(|unit| is_mate(unit));
        let taken: Vec<_> = mates.filter_map(|unit| unit.aim).collect();
        let fights = |unit: &Unit| unit.fought_at.is_some_and(|at| at + SAME_FIGHT > self.now);
        let able = among.iter().map(|&it| (it, &self.units[it]));
        let targets: Vec<_> = able
            .filter(|(_, unit)| can(unit))
            .map(|(index, unit)| {
                let lost = (1.0 - unit.health_part()).clamp(0.0, 1.0);
                let company = taken.iter().filter(|id| **id == unit.id()).count();
                let armor = unit.armor(DamageKind::Physical, AddedArmor::default());
                let what_it_is = [
                    (fights(unit), likes.fights),
                    (last == Some(index), likes.stays),
                    (unit.spirit.is_some(), likes.spirit),
                ];
                let what_it_is = what_it_is.iter().filter(|(is, _)| *is);
                let worth = likes.distance * unit.distance_to(own)
                    + likes.armor * armor as f32
                    + likes.company * company.min(MOST_COMPANY) as f32
                    + likes.wounds.0 * math::powf(lost, likes.wounds.1)
                    + what_it_is.map(|(_, worth)| worth).sum::<f32>();
                (index, worth)
            })
            .collect();
        let chosen = if as_others {
            let of_all = targets.into_iter().map(|(it, worth)| {
                let favor = self.favor_of(it, is_minion);
                (it, worth + favor)
            });
            let best = of_all.max_by(|(_, one), (_, other)| one.total_cmp(other));
            best.map(|(it, _)| it)
        } else {
            self.one_of(&targets)
        };
        let aim = chosen.map(|it| self.units[it].id());
        if self.units[index].aim != aim {
            self.units[index].aim = aim;
        }
        chosen
    }

    /// What spirits or minions think of somebody now.
    fn favor_of(&mut self, index: usize, of_minions: bool) -> f32 {
        let kind = usize::from(of_minions);
        if self.units[index].favors[kind].until <= self.now {
            // With this, the best one is chosen as often as by `one_of`: https://en.wikipedia.org/wiki/Gumbel_distribution
            let worth = -math::ln(-math::ln(self.dice.roll().max(f32::EPSILON)));
            let until = self.now + THINK_SO_FOR;
            self.units[index].favors[kind] = Favor { until, worth };
        }
        self.units[index].favors[kind].worth
    }

    /// One that is worth 1 more than another is chosen e times as often.
    pub(super) fn one_of(&mut self, targets: &[(usize, f32)]) -> Option<usize> {
        let most = targets
            .iter()
            .fold(f32::MIN, |most, (_, worth)| most.max(*worth));
        let often = |(_, worth): &(usize, f32)| math::exp(worth - most);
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
        if self.units[index].is_busy(now) {
            return self.turns_to_another(index);
        }
        if self.has_lost_its_target(index) {
            let (one, other) = (self.dice.roll(), self.dice.roll());
            let unit = &mut self.units[index];
            unit.breaks_off_attack();
            unit.aim = None;
            unit.free_at = now + SEES_DEATH_AFTER + LOOKS_AROUND.mul_f32(one + other);
            unit.attacks_until = unit.free_at;
            return Doing::Nothing;
        }
        let unit = &self.units[index];
        if now < unit.turns_to_others_at {
            return match unit.opening {
                Some(_) => self.begins_with_its_side(index),
                None => Doing::Nothing,
            };
        }
        let aim = unit.aim.and_then(|id| self.find(id));
        let is_on_its_way = aim.is_some_and(|aim| self.units[aim].distance_to(unit) > unit.reach);
        let is_near = unit.reach <= NEAR;
        let by_reach = |(afar, near)| if is_near { near } else { afar };
        let is_left = is_on_its_way && unit.attacked == unit.aim;
        let often = if is_left && !is_near {
            LOOKS_AGAIN_WHEN_LEFT
        } else if is_left && unit.follows {
            LOOKS_AGAIN
        } else if is_left {
            LETS_GO
        } else if is_on_its_way && unit.reach > NEAR {
            LOOKS_AGAIN_TO_SHOOT
        } else if is_on_its_way {
            LOOKS_AGAIN_ON_ITS_WAY
        } else if aim.is_some_and(|aim| self.units[aim].spirit.is_some()) {
            by_reach(LOOKS_AGAIN_FROM_SPIRIT)
        } else if aim.is_some_and(|aim| self.units[aim].minion.is_some()) {
            by_reach(LOOKS_AGAIN_FROM_MINION)
        } else if !is_near && aim.is_some() {
            LOOKS_AGAIN_FROM_PARTY
        } else {
            LOOKS_AGAIN
        };
        let follows = |aim: usize| !is_near || self.units[aim].distance_to(unit) <= STILL_BESIDE;
        let goes_on = unit.used_skill_last && (!is_on_its_way || aim.is_some_and(follows));
        // https://wiki.guildwars.com/wiki/Foe: a tank can draw their focus by body blocking them
        let is_stopped = is_on_its_way && self.is_stopped_by_bodies(index);
        let unit = &self.units[index];
        // Whoever begins its fight with a skill chooses whom to attack only after it, see TO_SHOOTERS_AFTER_SKILL
        let is_just_free = unit.used_skill_last && now.saturating_sub(unit.free_at) < THINK;
        let begins = is_just_free && begins_to_attack(unit, now);
        let looks_again = self.dice.roll() < often && !goes_on || is_stopped || begins;
        if is_left && !goes_on {
            self.units[index].follows = true;
        }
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
            None => {
                let near = match is_stopped {
                    true => self.whom_foes_attack(index, self.units[index].reach),
                    false => None,
                };
                match near.or_else(|| self.whom_foes_attack(index, reach)) {
                    Some(aim) => aim,
                    None => return Doing::Nothing,
                }
            }
        };
        let id = self.units[aim].id();
        let unit = &mut self.units[index];
        let has_turned = looks_again && unit.aim.is_some_and(|last| last != id);
        unit.aim = Some(id);
        // It does not finish an attack on somebody else, and begins the new one at once
        if unit.swing.is_some_and(|swing| swing.target != id) {
            unit.breaks_off_attack();
            unit.next_hit = now;
        }
        // First it attacks whom it has turned to, unless that is only whom it will attack after its skills
        if has_turned && !begins {
            unit.attacks_until = unit.attacks_until.max(now + AFTER_TURNING);
        }
        let can_reach =
            |unit: &Unit, range| !stands || unit.agent.position.distance_to(at) <= range;
        if self.units[index].is_foe() && self.units[index].opening.is_some() {
            let first = self.wished_skill(index, Some(aim), Only::First, can_reach);
            return first.unwrap_or(Doing::Attack(id));
        }
        // It looks for a skill every 2 s, also for healing, and does not finish an attack if it uses one then
        let next = ROUND_OF_FOES + self.looks_late();
        let unit = &self.units[index];
        let decides = now >= unit.attacks_until;
        let last = unit.last_used.filter(|_| unit.used_skill_last);
        let was_attacking = unit.was_attacking;
        let used_attack = last.is_some_and(|it| unit.skills[it].skill.kind == SkillKind::Attack);
        let is_in_a_row = last.is_some() && !used_attack && !was_attacking;
        // Whoever uses one skill after the other does not begin an attack before it has looked for the next
        let or_else = match is_in_a_row && !decides {
            true => Doing::Nothing,
            false => Doing::Attack(id),
        };
        let unit = &self.units[index];
        let after_attack = last.is_none();
        let ((chance, attack_skills), touches) = match after_attack {
            true => (AFTER_ATTACK, TOUCHES_AFTER_ATTACK),
            false => (AFTER_SKILL, TOUCHES_AFTER_SKILL),
        };
        let is_out_of_reach = self.units[aim].distance_to(unit) > unit.reach;
        let (overlooks, chance) = match (is_out_of_reach, after_attack) {
            (true, _) => (OVERLOOKS_SPELLS_OUT_OF_REACH, FALLS_BACK_OUT_OF_REACH),
            (false, _) => (OVERLOOKS_SPELLS, chance),
        };
        let only = if decides && is_in_a_row && !after_attack {
            Only::InARow
        } else if decides {
            Only::Some {
                spells: self.dice.roll() >= overlooks,
                falls_back: self.dice.roll() < chance,
                touches: self.dice.roll() < touches,
                attacks: self.dice.roll() < attack_skills,
                others: !used_attack || self.dice.roll() < by_reach(OTHERS_AFTER_ATTACK_SKILL),
            }
        } else if self.can_interrupt(index) {
            Only::Interrupting
        } else if self.dice.roll() < NOTICES_WALKERS {
            Only::Stopping
        } else {
            return or_else;
        };
        if let Some(skill) = self.wished_skill(index, Some(aim), only, can_reach) {
            return skill;
        }
        if decides {
            let unit = &mut self.units[index];
            unit.attacks_until = now + next;
            unit.was_attacking = true;
        }
        or_else
    }

    /// What a foe does that came out of hiding and has not turned to the party yet.
    fn begins_with_its_side(&mut self, index: usize) -> Doing {
        let at = self.units[index].agent.position;
        let aim = self.whom_foes_attack(index, range::SPIRIT);
        let can_reach = |unit: &Unit, range| unit.agent.position.distance_to(at) <= range;
        let first = self.wished_skill(index, aim, Only::FirstForOwnSide, can_reach);
        first.unwrap_or(Doing::Nothing)
    }

    /// When a foe looks for its next skill, after one that it began then and that keeps it busy for so long.
    pub(super) fn looks_after(&mut self, last: &Looked) -> Duration {
        if self.dice.roll() < last.looks_at_once {
            return last.begun_at + last.busy;
        }
        let step = match last.attacks && self.dice.roll() >= IS_AHEAD_OF_ATTACKS {
            true => ROUND_OF_FOES,
            false => HALF_SECOND,
        };
        let steps = last.busy.as_millis().div_ceil(step.as_millis()).max(1);
        let first = step.saturating_mul(u32::try_from(steps).unwrap_or(u32::MAX));
        last.begun_at + first + self.looks_late()
    }

    fn looks_late(&mut self) -> Duration {
        let (chance, most) = LOOKS_LATE;
        match self.dice.roll() < chance {
            true => most.mul_f32(self.dice.roll()),
            false => Duration::ZERO,
        }
    }

    /// Whether the one that it attacks has died.
    fn has_lost_its_target(&self, index: usize) -> bool {
        let aim = self.units[index].aim;
        aim.is_some_and(|id| self.find(id).is_none_or(|it| !self.units[it].is_up()))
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
        let has_begun = has_begun || self.waits_for_blow(index, slot);
        if has_begun || unit.stands_still() || skill.aim != Aim::Foe {
            return doing;
        }
        let skill = skill.clone();
        let is_stopped = self.is_stopped_by_bodies(index);
        let often = if skill.range > NEAR {
            LOOKS_AGAIN_TO_SHOOT
        } else {
            LOOKS_AGAIN_ON_ITS_WAY
        };
        if self.dice.roll() >= often && !is_stopped {
            return doing;
        }
        let near = match is_stopped {
            true => self.whom_foes_choose(index, skill.range, Some(&skill)),
            false => None,
        };
        match near.or_else(|| self.whom_foes_choose(index, range::SPIRIT, Some(&skill))) {
            Some(other) if !self.is_in_vain(index, &skill, other) => {
                Doing::Use(slot, self.units[other].id())
            }
            _ => doing,
        }
    }

    fn was_hurt_lately(&self, index: usize) -> bool {
        let (lately, _) = TRAPS_WHILE_HURT;
        let hurt_at = self.units[index].hurt_at;
        hurt_at.is_some_and(|at| at + lately > self.now)
    }

    /// Whether a hero thinks now of this one: see [`BEGINS_ON_ITS_WAY`].
    fn begins_on_its_way(&mut self, index: usize, slot: usize, only: Only) -> bool {
        let skills = &self.units[index].skills;
        let id = skills[slot].skill.data.id;
        let its = BEGINS_ON_ITS_WAY.iter().find(|it| it.0 == id);
        // Only the first Shelter of a fight comes this early
        let is_ready = |it: &Slot| it.skill.kind != SkillKind::Ritual || it.ready_at <= self.now;
        let is_late = id == SHELTER && !skills.iter().all(is_ready);
        let often = its.filter(|_| !is_late).map_or(0.0, |it| match only {
            Only::OnItsWay => it.1 * THINK.as_secs_f32(),
            Only::EntersCombat => it.2,
            _ => 0.0,
        });
        self.comes_true(often)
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
                if unit.skills[slot].missing_since.is_some() {
                    self.units[index].skills[slot].missing_since = None;
                }
                continue;
            }
            if unit.waits_with(&unit.skills[slot].skill) {
                continue;
            }
            let begins = only.is_early() && self.begins_on_its_way(index, slot, only);
            let unit = &self.units[index];
            let skill = unit.skills[slot].skill.clone();
            let waits_after_shout = match aim {
                Some(_) => BETWEEN_SHOUTS.0,
                None => BETWEEN_SHOUTS.1,
            };
            let has_shouted = |at: Duration| now < at + waits_after_shout;
            if unit.is_hero() && skill.kind.is_heard() && unit.shouted_at.is_some_and(has_shouted) {
                continue;
            }
            // Foes spend time and energy on a skill too if nothing of what it does is simulated
            let is_idle = skill.deeds.is_empty() && !unit.is_foe();
            let is_left_out = match only {
                Only::All | Only::InARow => false,
                Only::Interrupting => !unit.waits_to_interrupt(&skill),
                Only::Stopping => !stops_walkers(&skill),
                Only::Usual => {
                    let target = aim.map(|it| &self.units[it]);
                    !unit.waits_to_interrupt(&skill) && !is_usual(&skill, target)
                }
                Only::AtOnce => !skill.is_instant() || skill.aim != Aim::Own,
                Only::WithoutCasting => {
                    !skill.data.activation.is_zero()
                        || skill.data.weapon != 0
                        || skill.aim != Aim::Own
                }
                Only::WithoutRenewing => {
                    let is_shout = skill.is_instant() && skill.aim == Aim::Own;
                    skill.is_kept_up || heals_all_minions(&skill) || is_shout
                }
                Only::Renewing => !(skill.is_kept_up || heals_all_minions(&skill)),
                Only::OnItsWay | Only::EntersCombat => !begins,
                Only::First => unit.opening.is_none_or(|it| it.weighed[slot]),
                Only::FirstForOwnSide => {
                    is_for_others(&skill) || unit.opening.is_none_or(|it| it.weighed[slot])
                }
                Only::Some { touches, .. } if self.can_touch_somebody(index, &skill) => !touches,
                Only::Some { falls_back, .. } if falls_back_on(&skill) => !falls_back,
                Only::Some { attacks, .. } if skill.kind == SkillKind::Attack => !attacks,
                Only::Some { spells, .. } => !spells,
            };
            let is_foe = unit.is_foe();
            let is_calm = unit.is_hero() && !self.expects_foe(index);
            let comes_and_goes = skill.is_kept_up || heals_all_minions(&skill);
            // See [`World::begins_before_it_is_there`]
            let is_early = is_calm && aim.is_some() && skill.is_instant() && !comes_and_goes;
            let is_early = is_early && skill.aim == Aim::Own && !matches!(only, Only::AtOnce);
            let is_left_out = is_left_out || is_early;
            if !is_left_out && is_calm && comes_and_goes && !self.renews_now(index, slot, &skill) {
                continue;
            }
            let is_left_out = is_left_out
                && !(is_foe
                    && matches!(only, Only::Some { .. })
                    && self.cannot_wait(index, &skill));
            let is_other = skill.kind != SkillKind::Attack;
            let is_left_out =
                is_left_out || is_other && matches!(only, Only::Some { others: false, .. });
            let has_backfire = self.units[index].has_from(BACKFIRE, None);
            let is_left_out = is_left_out || has_backfire && is_punished(&skill);
            if is_idle || is_left_out {
                continue;
            }
            let weighs_all = only.is_first() || only == Only::InARow;
            if is_foe && !weighs_all && !self.thinks_of(index, &skill) {
                continue;
            }
            if is_foe && skill.kind == SkillKind::Trap && self.was_hurt_lately(index) {
                let (_, part) = TRAPS_WHILE_HURT;
                if self.dice.roll() >= part {
                    continue;
                }
            }
            let unit = &self.units[index];
            let chooses = unit.is_foe() || unit.is_summoned();
            let aim = match aim {
                Some(_) if chooses && skill.aim == Aim::Foe => {
                    let reach = skill.range.max(range::NEARBY);
                    let last = aim.filter(|&it| self.can_be_target(index, &skill, it));
                    self.whom_foes_choose(index, reach, Some(&skill)).or(last)
                }
                // Without a foe near itself a hero seldom begins what is only for fights, see [`BEGINS_ON_ITS_WAY`]
                _ if is_calm
                    && skill.aim == Aim::Own
                    && !skill.is_instant()
                    && !only.is_early() =>
                {
                    None
                }
                _ => aim,
            };
            if let Some((urgency, target)) = self.use_for(index, &skill, aim)
                && can_reach(
                    &self.units[target],
                    self.units[index].range_for(&skill, self.units[target].id()),
                )
                && !self.would_begin_by_running_up(index, &skill, target)
                && !self.is_in_vain(index, &skill, target)
                && (!is_foe || self.is_moment_for(index, &skill, target))
                && (!is_foe
                    || !self.others_just_began(index, &skill, target)
                    || self.dice.roll() < LEAVES_IT_TO_OTHERS.1)
                && (!self.units[index].is_foe()
                    || self.harms_around_itself(index, &skill) != Some(false)
                    || self.dice.roll() < hits_nobody(&skill))
            {
                wishes.push((urgency, slot, self.units[target].id()));
            }
        }
        // Those that are as urgent as each other come in no fixed order. To foes nothing is more urgent than the rest: recorded
        // ritualists and monks took any skill that was ready, and Ancestors' Rage four times as often as if they healed first
        let usual = wishes.iter().filter(|(_, slot, target)| {
            let target = self.find(*target).map(|it| &self.units[it]);
            is_usual(&self.units[index].skills[*slot].skill, target)
        });
        let usual: Vec<_> = usual.map(|(_, slot, _)| *slot).collect();
        if !self.units[index].is_foe() {
            let unit = &self.units[index];
            let is_attacking = !unit.used_skill_last && matches!(unit.doing, Doing::Attack(_));
            if unit.is_party() {
                let skill_of = |slot: usize| &unit.skills[slot].skill;
                let spells = wishes.iter().map(|(_, slot, _)| skill_of(*slot));
                let costs = spells.filter(|it| it.kind.is_spell());
                let most = costs.map(|it| it.data.energy).max().unwrap_or(0);
                wishes.retain(|(_, slot, _)| usage::is_left_by_glyph(unit, skill_of(*slot), most));
            }
            if unit.is_party() && !only.is_early() {
                wishes.retain(|(urgency, slot, _)| {
                    let skill = &unit.skills[*slot].skill;
                    let often = match *urgency {
                        _ if !is_attacking => 1.0,
                        _ if usual.contains(slot) => THINKS_OF_USUAL_SKILL,
                        HEALING => THINKS_OF_HEALING,
                        _ if heals_all_minions(skill) => THINKS_OF_HEALING,
                        _ => THINKS_OF_SKILL,
                    };
                    let seldom = THINKS_SELDOM_OF.iter().find(|(id, _)| *id == skill.data.id);
                    let often = often * seldom.map_or(1.0, |(_, part)| *part);
                    *urgency <= AT_ONCE || self.dice.roll() < often
                });
            }
            let first = wishes.iter().map(|(urgency, ..)| *urgency).min()?;
            if first <= AT_ONCE || self.dice.roll() < URGENT_FIRST {
                wishes.retain(|(urgency, ..)| *urgency == first);
            }
        }
        let unit = &self.units[index];
        let is_dying = |id: AgentId| {
            let target = self.find(id).map(|it| &self.units[it]);
            target.is_some_and(|it| it.health_part() < PREFERS_SPIRIT_LIGHT_BELOW.0)
        };
        let often = |&(_, slot, target): &(u8, usize, AgentId)| {
            let skill = &unit.skills[slot].skill;
            let often = match () {
                () if unit.is_party() && usual.contains(&slot) => return PREFERS_USUAL_SKILLS,
                () if unit.is_party() && skill.kind.is_heard() => return PREFERS_SHOUTS,
                () if unit.is_party() && skill.data.id == SPIRIT_LIGHT && is_dying(target) => {
                    return PREFERS_SPIRIT_LIGHT_BELOW.1;
                }
                () if !unit.is_foe() => {
                    let its = PREFERS
                        .iter()
                        .find(|(id, _)| aim.is_some() && *id == skill.data.id);
                    return its.map_or(1.0, |(_, times)| *times);
                }
                () if self.can_touch_somebody(index, skill) => HARMS_WHO_IS_THERE,
                () if self.harms_around_itself(index, skill) == Some(true) => HARMS_WHO_IS_THERE,
                () if falls_back_on(skill) && only.is_first() => FALLS_BACK_AT_FIRST,
                () if falls_back_on(skill) => FALLS_BACK,
                () if skill.kind == SkillKind::Preparation => PREPARES,
                () if strengthens_itself(skill) => STRENGTHENS_ITSELF,
                () if self.could_do_more(unit, skill, target) => WAITS_FOR_MORE,
                () => 1.0,
            };
            let of_elite = if skill.is_elite { PREFERS_ELITES } else { 1.0 };
            let liking = match only {
                Only::First | Only::FirstForOwnSide => skill.first,
                Only::InARow => eagerness(unit, skill),
                _ => eagerness(unit, skill).max(1.0),
            };
            often * of_elite * liking
        };
        let often: Vec<_> = wishes.iter().map(often).collect();
        if only.is_first() {
            return self.first_of(index, &wishes, &often);
        }
        let or_attack = match only {
            Only::InARow if self.units[index].reach <= NEAR => GOES_OVER_TO_ATTACKS.1,
            Only::InARow => GOES_OVER_TO_ATTACKS.0,
            _ => 0.0,
        };
        let mut left = self.dice.roll() * (often.iter().sum::<f32>() + or_attack);
        let chosen = wishes.iter().zip(&often).find(|(_, often)| {
            left -= **often;
            left < 0.0
        });
        if left >= 0.0 && or_attack > 0.0 {
            return None;
        }
        let chosen = chosen.map(|(wish, _)| wish);
        let (_, slot, target) = *chosen.or(wishes.last())?;
        Some(Doing::Use(slot, target))
    }

    /// What a foe begins its fight with, of the skills that it could use now, and `None` for an attack. It weighs each of them only once,
    /// so what gets possible on the way to its target comes against the attack that it has in mind by then.
    fn first_of(
        &mut self,
        index: usize,
        wishes: &[(u8, usize, AgentId)],
        often: &[f32],
    ) -> Option<Doing> {
        if let Some(opening) = &mut self.units[index].opening {
            for (_, slot, _) in wishes {
                opening.weighed[*slot] = true;
            }
        }
        let mut left = self.dice.roll() * (1.0 + often.iter().sum::<f32>());
        let chosen = wishes.iter().zip(often).find(|(_, often)| {
            left -= **often;
            left < 0.0
        });
        chosen.map(|((_, slot, target), _)| Doing::Use(*slot, *target))
    }

    /// Whether somebody could heal another one now.
    pub(super) fn has_healing_ready(&self, index: usize) -> bool {
        let unit = &self.units[index];
        let mut slots = unit.skills.iter().enumerate();
        slots.any(|(slot, it)| heals_somebody(&it.skill) && unit.is_ready(slot, self.now))
    }

    /// Whether it has a skill ready that gives it nothing but energy, and could do with some.
    pub(super) fn could_get_energy(&self, index: usize) -> bool {
        let unit = &self.units[index];
        let mut slots = unit.skills.iter().enumerate();
        unit.has_little_energy()
            && slots.any(|(slot, it)| {
                let skill = &it.skill;
                gives_only_energy(skill)
                    && unit.is_ready(slot, self.now)
                    && (drains_spirit(skill).is_none() || self.can_drain_enough(index, skill))
            })
    }

    /// Whether the nearest spirit has enough energy for a skill that takes some from it.
    fn can_drain_enough(&self, index: usize, skill: &SimSkill) -> bool {
        let spirit = self.spirit_to_drain(index);
        let part = drains_spirit(skill).unwrap_or(0.0);
        spirit.is_some_and(|it| self.units[it].energy * part >= LEAST_DRAINED)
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
        let is_there = |(it, unit): (usize, &Unit)| {
            unit.can_be_hurt()
                && unit.is_against(own)
                && unit.distance_to(own) <= skill.range
                && self.can_be_target(index, skill, it)
        };
        skill.aim == Aim::Foe
            && skill.kind != SkillKind::Attack
            && skill.range <= NEAR
            && self
                .units
                .near(own.agent.position, skill.range)
                .any(is_there)
    }

    /// Whether somebody is there whom a skill harms that is only for those around whoever uses it, and somebody who moves for
    /// "None Shall Pass!". Nothing for all other skills.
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
        // "None Shall Pass!" recharges faster if it has hit somebody. All 8 recorded Grenth's Fingers were begun with somebody within 232,
        // and simulated foes began half of them far away, because it also leaves something that hands on conditions at its end. How
        // heroes use such skills is not known
        let is_besides = |deed: &Deed| match &deed.what {
            Does::RechargeBy(..) => true,
            Does::Leaves(stay) => own.is_foe() && deed.to == To::Own && stay.is_only_for_its_end(),
            _ => false,
        };
        if skill.deeds.iter().all(is_besides) {
            return None;
        }
        let deeds = skill.deeds.iter().filter(|deed| !is_besides(deed));
        let deeds: Option<Vec<_>> = deeds.map(|deed| Some((range(deed)?, deed))).collect();
        let deeds = deeds?;
        let far = deeds.iter().map(|it| it.0).fold(0.0, f32::max);
        let mut units = self.units.near(own.agent.position, far);
        Some(units.any(|(other, unit)| {
            let is_hit = |(range, deed): &(f32, &Deed)| {
                unit.distance_to(own) <= *range && self.suits(index, other, deed)
            };
            unit.can_be_hurt() && unit.is_against(own) && deeds.iter().any(is_hit)
        }))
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
    pub(super) fn use_for(
        &mut self,
        index: usize,
        skill: &SimSkill,
        aim: Option<usize>,
    ) -> Option<(u8, usize)> {
        let does = |wanted: fn(&Does) -> bool| skill.deeds.iter().any(|deed| wanted(&deed.what));
        let (any, luck) = (self.dice.roll(), self.dice.roll());
        let own = &self.units[index];
        let me = own.id();
        // 45 of 46 recorded heals of priests were on minions
        let heals_minions = own.follows_hurt();
        let within = own.helps_within();
        let is_ally = |unit: &Unit| {
            !unit.is_against(own)
                && unit.spirit.is_none()
                && (unit.is_somebody() || heals_minions && unit.minion.is_some())
                && unit.distance_to(own) <= within
        };
        let has_it = |unit: &Unit| unit.has_from(skill.data.id, None);
        // Some skills cannot be used on oneself
        let can_get = |unit: &Unit| {
            is_ally(unit) && (skill.aim != Aim::OtherAlly || unit.id() != me) && unit.is_up()
        };
        let costs_spirit = skill.deeds.iter().any(|it| it.to == To::NearestAnySpirit);
        let parts: &[_] = match own.is_foe() {
            true => &FOES_HEAL_BELOW,
            false if own.is_party() => &HEALS_BELOW,
            false => &[],
        };
        let its = parts.iter().find(|(id, _)| *id == skill.data.id);
        let is_fight = || aim.is_some() || self.is_party_in_fight();
        let (id, in_fights) = HEALS_BELOW_IN_FIGHTS;
        let below = match its {
            Some(_) if skill.data.id == id && is_fight() => in_fights,
            Some((_, below)) => *below,
            None => own.heals_below(),
        };
        let heals_whole = usage::heals_whole(skill).filter(|_| own.is_party());
        // Whoever is an ally is so close
        let near = || self.units.near(own.agent.position, within);
        let hurt = |spirits: bool| -> Vec<usize> {
            let is_hurt = |unit: &Unit| {
                let lost = unit.most_health() - unit.health;
                unit.is_up()
                    && match heals_whole {
                        Some(points) => lost >= points as f32,
                        None => unit.health_part() < below,
                    }
            };
            let is_own = |unit: &Unit| unit.spirit.as_ref().is_some_and(|it| it.master == me);
            let own_spirits = self.units.with(Mark::Spirit);
            let own_spirits = own_spirits.filter(|(_, it)| spirits && is_own(it));
            let allies = near().filter(|(_, it)| !spirits && can_get(it));
            let hurt = own_spirits.chain(allies).filter(|(_, it)| is_hurt(it));
            hurt.map(|(index, _)| index).collect()
        };

        if let Some(below) = waits_for_wounds(own, skill) {
            // It gives half of its health for it. Of 77 recorded ones 90% had more than 99%
            if does(|does| matches!(does, Does::Sacrifice(_) | Does::LosePart(_)))
                && own.health_part() < UNHURT
            {
                return None;
            }
            let its = TOO_LATE.iter().find(|(id, _)| *id == skill.data.id);
            let least = its
                .filter(|_| own.is_foe())
                .map_or(0.0, |(_, least)| *least);
            let is_for = |part: f32| part > least && part < below;
            let those = near()
                .filter(|(_, unit)| can_get(unit) && is_for(unit.health_part()) && !has_it(unit));
            let those: Vec<_> = those.map(|(target, _)| target).collect();
            return self.whom_to_heal(index, &those).map(|it| (2, it));
        }

        let of_allies = usage::rank_of_allies(skill.data.id).filter(|_| own.is_party());
        if let Some((urgency, rank)) = of_allies {
            let can_have = |unit: &Unit| {
                let has_weapon = skill.kind == SkillKind::Weapon && unit.has_weapon_spell();
                let is_free = !has_weapon || usage::replaces_weapon(skill.data.id, unit);
                let is_minion = unit.minion.is_some()
                    && usage::is_for_minions_too(skill.data.id)
                    && unit.is_up()
                    && !unit.is_against(own)
                    && unit.distance_to(own) <= within;
                (can_get(unit) || is_minion) && !has_it(unit) && is_free
            };
            let those = near().filter(|(_, unit)| can_have(unit));
            let those: Vec<_> = those.map(|(target, _)| target).collect();
            let ally = self.ally_by_rank(own, &those, rank);
            return ally.map(|it| (urgency, it));
        }

        // Those with the most conditions come first: with more on somebody else than on the player none of 22 recorded Mend Body and Soul
        // was for the player. With as many the player gets it, 154 of 160 times. Every Remove Hex was for the player, also 4 while
        // somebody else had more hexes. Else it is anybody: of 272 the first of the party got 122, the nearest 98 and the one with the
        // least health 101, where 100 are by chance
        let with_one = |wanted: fn(&Staying) -> bool, by_count: bool| {
            let count = |unit: &Unit| unit.staying.iter().filter(|it| wanted(it)).count();
            let is_for =
                |unit: &Unit| !own.is_party() || usage::removes_from(skill.data.id, own, unit);
            let all = near().filter(|(_, it)| can_get(it) && count(it) > 0 && is_for(it));
            let mut all: Vec<_> = all.map(|(target, it)| (target, count(it))).collect();
            if own.is_party() && by_count {
                let most = all.iter().map(|(_, count)| *count).max();
                all.retain(|(_, count)| Some(*count) == most);
            }
            let all: Vec<_> = all.into_iter().map(|(target, _)| target).collect();
            let chosen = match all.first() {
                Some(0) => 0,
                _ if !own.is_party() => 0,
                _ => (any * all.len() as f32) as usize,
            };
            all.get(chosen).copied()
        };
        let with_condition = || with_one(|it| it.stay.condition.is_some(), true);

        if does(|does| matches!(does, Does::Revive { .. } | Does::ReviveByAllies { .. })) {
            // In the party those who can revive others come first. Foes take the nearest: they did in 70 of 87 recorded cases with several
            let dead = near()
                .filter(|(_, unit)| is_ally(unit) && unit.agent.is_dead())
                .filter(|(_, unit)| own.may_revive(unit))
                .min_by_key(|(_, unit)| own.is_party() && !unit.can_revive());
            return Some((0, dead?.0));
        }
        if own.waits_to_interrupt(skill) {
            let is_hero = own.is_party();
            let late = match is_hero && self.dice.roll() < GOES_BY_BEFORE {
                true => SAW_BEFORE,
                false => Duration::ZERO,
            };
            let target = self.whom_to_interrupt(index, skill, aim, late)?;
            if is_hero {
                let notices = match aim == Some(target) {
                    true => HEROES_NOTICE_TARGET,
                    false => HEROES_NOTICE,
                };
                let missing = 1.0 - own.energy / own.max_energy.max(1) as f32;
                let often = match skill.deeds.iter().any(gives_energy) {
                    true => NOTICES_FOR_ENERGY.0 + NOTICES_FOR_ENERGY.1 * missing.max(0.0),
                    false => 1.0,
                };
                let notices = notices * often;
                return (self.dice.roll() < notices).then_some((1, target));
            }
            // It sees what begins while it is busy with something else too, and then is quicker
            let unit = &self.units[target];
            let (begun_at, done_at) = match (unit.cast, &unit.spirit) {
                (Some(cast), _) => (cast.begun_at, cast.done_at),
                (None, spirit) => (unit.attacked_at?, spirit.as_ref()?.shoots_until),
            };
            let within = done_at.saturating_sub(begun_at);
            let within = within.mul_f32(NOTICES_WITHIN);
            let seen_for = self.now.saturating_sub(begun_at);
            let is_just_free = self.now.saturating_sub(self.units[index].free_at) <= THINK;
            let part = if is_just_free {
                seen_for.as_secs_f32() / within.as_secs_f32().max(THINK.as_secs_f32())
            } else {
                let left = within.saturating_sub(seen_for) + THINK;
                THINK.as_secs_f32() / left.as_secs_f32()
            };
            return (self.dice.roll() < part * FOES_NOTICE).then_some((1, target));
        }
        let own_part = own.health_part();
        let is_spared = skill.spared_by_spirit && self.has_spirit_near(index);
        if skill.sacrifice > 0 && !is_spared && own_part < ENOUGH_TO_SACRIFICE {
            return None;
        }
        // https://wiki.guildwars.com/wiki/Well_spell: "Monsters with a well spell will recklessly use it without a corpse available", and
        // heroes "only if they have over 90% health"
        let can_pay = skill.without_corpse.is_some() && (own.is_foe() || own_part > 0.9);
        // Recorded Mantid Drones laid the next Well of Weariness as soon as it was ready, 4 s after the last one that lasts far longer
        let lays_again = own.is_foe() && skill.kind == SkillKind::Well;
        if skill.needs_corpse && !can_pay && self.corpse_for(index).is_none()
            || !lays_again && self.has_laid(index, skill.data.id)
        {
            return None;
        }
        if skill.aim.is_ally() {
            // https://wiki.guildwars.com/wiki/Spirit_Transfer: heroes use it within casting range of a spirit, also of the other side
            let has_spirit = self.spirit_to_drain(index).is_some();
            // Of 480 recorded uses of Spirit Transfer 2 were outside of a fight
            if costs_spirit && own.is_party() && !is_fight() {
                return None;
            }
            if !skill.heals_aside && skill.deeds.iter().any(Deed::heals_target) {
                let mut deeds = skill.deeds.iter();
                let removes = deeds.find(|deed| removes_conditions(&deed.what));
                let ill = removes
                    .filter(|deed| has_spirit || !goes_by_spirits(deed))
                    .and_then(|_| with_condition());
                // Whoever has a condition comes first: with somebody else hurt recorded Mend Body and Soul was for them 78 of 81 times.
                // Only of the three times with somebody close to death two were for that one
                let is_dying = near().any(|(_, unit)| can_get(unit) && unit.health_part() < DYING);
                if ill.is_some() && own.is_party() && !is_dying {
                    return ill.map(|target| (HEALING, target));
                }
                let (id, often) = FOR_WOUNDS_TOO;
                let is_seldom = own.is_party() && skill.data.id == id && !is_dying && is_fight();
                let thinks = !is_seldom || luck < often;
                let mut hurt = hurt(false);
                if own.is_party() {
                    let is_calm = !is_fight();
                    hurt.retain(|&it| usage::heals(skill.data.id, own, &self.units[it], is_calm));
                    let is_first = |it: usize| usage::heals_first(skill.data.id, &self.units[it]);
                    if !is_dying && hurt.iter().any(|&it| is_first(it)) {
                        hurt.retain(|&it| is_first(it));
                    }
                }
                if !hurt.is_empty() && thinks && (has_spirit || !costs_spirit) {
                    return self.whom_to_heal(index, &hurt).map(|it| (HEALING, it));
                }
                if ill.is_some() {
                    return ill.map(|target| (3, target));
                }
                return self.minion_to_heal(index, skill).map(|it| (3, it));
            }
            let mut deeds = skill.deeds.iter();
            let removes = deeds.find(|deed| removes_conditions(&deed.what));
            if let Some(deed) = removes {
                return with_condition()
                    .filter(|_| has_spirit || !goes_by_spirits(deed))
                    .map(|target| (3, target));
            }
            if does(removes_hexes) {
                // https://wiki.guildwars.com/wiki/Shatter_Hex: "The AI will prioritize targets with foes in range. The AI will only use
                // this on party members, not other allies"
                if does(|does| matches!(does, Does::Damage(..))) {
                    // Of 85 recorded ones for one of several with foes near somebody 89% were on the one with the most of them, and
                    // the player got 5 of 80 although it was hexed too
                    let foes_beside = |unit: &Unit| {
                        let near = self.units.near(unit.agent.position, range::exact::NEARBY);
                        let foes = near.filter(|(_, it)| it.can_be_hurt() && it.is_against(unit));
                        foes.filter(|(_, it)| it.distance_to(unit) <= range::exact::NEARBY)
                            .count()
                    };
                    let hexed = near().filter(|(_, unit)| {
                        let is_hexed = unit.staying.iter().any(is_hex);
                        let sees = !own.is_party() || own.noticed.hex || foes_beside(unit) > 0;
                        can_get(unit) && is_hexed && sees
                    });
                    let chosen = hexed.min_by_key(|(target, unit)| {
                        (std::cmp::Reverse(foes_beside(unit)), *target == 0)
                    });
                    return chosen.map(|(target, _)| (3, target));
                }
                let on_minion = || {
                    let mut minions = self.units.with(Mark::Minion);
                    let hexed = minions.find(|(_, unit)| {
                        let is_ours = unit.minion.is_some() && !unit.is_against(own);
                        let is_near = unit.is_up() && unit.distance_to(own) <= range::SPIRIT;
                        is_ours && is_near && unit.staying.iter().any(is_hex)
                    });
                    hexed.map(|(index, _)| index)
                };
                let member = || with_one(is_hex, false);
                let hexed = member().or_else(|| {
                    let sees = !own.is_party() || own.noticed.hexed_minion;
                    sees.then(on_minion).flatten()
                });
                return hexed.map(|target| (3, target));
            }
            let gives_energy = does(|does| {
                let gives = |it: &Gives| matches!(it, Gives::EnergyPips(pips) if *pips > 0.0);
                matches!(does, Does::GainEnergy(_))
                    || matches!(does, Does::Leaves(stay) if stay.gives.iter().any(gives))
            });
            let is_for_other = skill.deeds.iter().any(|deed| deed.to == To::Target);
            if gives_energy && is_for_other {
                let part = |unit: &Unit| unit.energy / unit.max_energy.max(1) as f32;
                let tired = near().filter(|(_, unit)| {
                    // Not one of 1,104 recorded uses of Blood is Power was for an ally outside of the party
                    let is_one_of_us = unit.is_party() || !own.is_party();
                    let is_tired = unit.max_energy > 0 && part(unit) < TIRED;
                    can_get(unit) && is_one_of_us && is_tired && !has_it(unit)
                });
                let most_tired = tired.min_by(|(_, a), (_, b)| part(a).total_cmp(&part(b)));
                // Of 219 recorded heroes that were below 70% of their health after Blood is Power, with another one tired, 18% used it
                // again at once, 65% healed somebody, and 7% and 74% of the simulated ones that healed first
                let urgency = if own.is_party() { HEALING } else { 3 };
                return most_tired.map(|(target, _)| (urgency, target));
            }
        }
        // It takes health from an own minion
        if skill.deeds.iter().any(|deed| deed.to == To::NearestMinion) {
            let minion = &self.units[self.nearest_minion(index)?];
            let heals = |deed: &Deed| {
                let is_health =
                    deed.what.gives_health() || matches!(deed.what, Does::StealHealth(_));
                deed.to == To::Own && is_health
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
        if may && heals_all_minions(skill) {
            return self.has_hurt_minions(index).then_some((5, index));
        }
        if may && drains_spirit(skill).is_some() && !self.can_drain_enough(index, skill) {
            return None;
        }
        if may && gives_only_energy(skill) {
            let is_just_free = own.used_skill_last && self.now.saturating_sub(own.free_at) < THINK;
            let is_calm = own.is_party() && aim.is_none();
            if is_calm && (!is_just_free || self.dice.roll() >= ENERGY_AFTER_SKILL) {
                return None;
            }
            let often = match self.lowest_health_around(index) < NOBODY_IS_HURT {
                true => ENERGY_FIRST,
                false => ENERGY_FIRST_IN_HEALTH,
            };
            let own = &self.units[index];
            let target = if skill.aim == Aim::Foe { aim? } else { index };
            let is_first = own.is_party() && self.dice.roll() < often;
            let urgency = if is_first { 1 } else { 5 };
            return own.has_little_energy().then_some((urgency, target));
        }
        // https://wiki.guildwars.com/wiki/%22Fall_Back!%22: heroes use it to be faster, and not if all have something else for that,
        // consumables too. It also heals those who walk. In recordings 96 of 148 were with somebody near below 80% of the health,
        // about 3 in a minute, and there were 0.1 in a minute with more. Many of the others were with somebody crippled, or just
        // after Essence of Celerity had ended
        let speeds_up = skill
            .deeds
            .iter()
            .find_map(|deed| match (&deed.what, deed.to) {
                (Does::Leaves(stay), To::Party(range) | To::Allies(range))
                    if stay.gives.iter().any(is_faster) =>
                {
                    Some(range)
                }
                _ => None,
            });
        if let Some(range) = speeds_up.filter(|_| own.is_party()) {
            let those = self
                .units
                .iter()
                .filter(|unit| unit.is_party() && unit.is_up() && unit.distance_to(own) <= range);
            let heals = skill.deeds.iter().any(heals_each_second);
            let (mut all, mut moving, mut slow, mut hurt) = (0, 0, false, false);
            for unit in those {
                all += 1;
                moving += usize::from(unit.is_moving());
                slow |= unit.speed_now() <= USUAL_SPEED;
                hurt |= unit.is_moving() && unit.health_part() < HURT_ON_THE_WAY;
            }
            let is_calm = aim.is_none();
            let often = if is_calm {
                FOR_WALKERS_BETWEEN_FIGHTS
            } else {
                FOR_WALKERS_IN_FIGHTS
            };
            let is_of_use =
                slow && 2 * moving >= all && (!is_calm || luck < FOR_WALKERS_BETWEEN_FIGHTS)
                    || heals && hurt && luck < often;
            return is_of_use.then_some((5, index));
        }
        if own.is_party() && usage::is_for_speed(skill.data.id) {
            return (own.is_moving() && !has_it(own)).then_some((5, index));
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
            return (far || !hurt(true).is_empty()).then_some((3, index));
        }
        if does(|does| matches!(does, Does::Summon(_))) {
            let waits = own.is_party() && skill.data.id == REJUVENATION;
            let needs_healing = |unit: &Unit| {
                can_get(unit)
                    && unit.health_part() < below
                    && unit.distance_to(own) <= range::exact::EARSHOT
            };
            // Then it is a healing skill like others: with somebody hurt it was 10% of what recorded healers did, and 4% after them
            if waits {
                // https://wiki.guildwars.com/wiki/Rejuvenation: "If party members move out of earshot range of the spirit and are
                // still in need of healing, the hero will recast it"
                let reach = range::exact::EARSHOT;
                let is_healed = |unit: &Unit| self.is_near_spirit_of(index, skill, unit, reach);
                let mut units = self.units.iter();
                let is_of_use = units.any(|unit| needs_healing(unit) && !is_healed(unit));
                return is_of_use.then_some((HEALING, index));
            }
            let is_left_behind = own.is_hero() && luck < LEAVES_SPIRIT_EARLY.1;
            let range = if is_left_behind {
                LEAVES_SPIRIT_EARLY.0
            } else {
                range::SPIRIT
            };
            let is_there = !own.renews(skill) && self.is_near_spirit_of(index, skill, own, range);
            return (!is_there).then_some((4, index));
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
                        Does::Heal(_) | Does::GainHealth(_) => true,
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
        if own.is_party()
            && usage::goes_to_foe(skill)
            && !has_it(own)
            && self.harms_around_itself(index, skill) == Some(false)
        {
            return Some((5, aim));
        }
        match skill.aim {
            // In recordings of three missions, Master Togo used Vengeful Weapon and Vengeful Was Khanhei only on himself, and 31 of 34 times
            // within 4 s of a hit. The wiki does not say it
            Aim::Own
                if own.is_summoned()
                    && (skill.kind == SkillKind::Weapon || protects_itself(skill)) =>
            {
                let is_hurt = own.hurt_at.is_some_and(|at| at + SAME_FIGHT > self.now);
                (is_hurt && !has_it(own)).then_some((5, index))
            }
            Aim::Own if skill.is_kept_up => {
                // With one of the party below 80% recorded heroes took up the ashes of Protective Was Kaolai before anything else in 22 of
                // 47 cases, and simulated ones that healed first in 25%
                let mut deeds = skill.deeds.iter();
                let is_healing = deeds.any(|deed| match &deed.what {
                    Does::Leaves(stay) => stay.heals_when_dropped().is_some(),
                    _ => false,
                });
                let is_urgent = is_healing && !hurt(false).is_empty();
                let urgency = if is_urgent { HEALING } else { 4 };
                (!self.has_long_enough(index, skill)).then_some((urgency, index))
            }
            // Foes use these again once they hold nothing any more. In 53 of 60 recorded cases they had begun an attack since the last time,
            // which makes them drop the ashes, and in 6 of the others these were gone after their time
            Aim::Own if own.is_foe() && skill.kind == SkillKind::Item => {
                (!own.holds_item()).then_some((5, index))
            }
            // Archer's Signet lasts longer than it recharges, and in 46% of 125 recorded deeds in the 8 s after it was ready again foes
            // used it. While it waited for the end it was 2%. The wiki has nothing about it
            Aim::Own if own.is_foe() && skill.kind == SkillKind::Signet => Some((5, index)),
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
                let is_free = |unit: &Unit| {
                    let has_weapon = is_weapon
                        && unit.has_weapon_spell()
                        && !(own.is_party() && usage::replaces_weapon(skill.data.id, unit));
                    can_get(unit) && !has_it(unit) && !has_weapon
                };
                if let Some(helps) = Helps::of(skill) {
                    let free = |helps: Helps| {
                        let fitting = near().filter(|(_, unit)| is_free(unit) && helps.fits(unit));
                        let weighed = fitting.map(|(target, unit)| {
                            let fights = unit.fought_at.is_some_and(|at| self.now - at < ms(5_000));
                            (target, if fights { FAVORS_FIGHTING } else { 1.0 })
                        });
                        weighed.collect::<Vec<(usize, f32)>>()
                    };
                    let mut fitting = free(helps);
                    if fitting.is_empty() && helps == Helps::FightersFirst {
                        fitting = free(Helps::Anybody);
                    }
                    // Not the nearest: that one got it in a quarter of the recorded cases, with two others to choose from
                    let mut left = any * fitting.iter().map(|(_, weight)| weight).sum::<f32>();
                    let chosen = fitting.iter().find(|(_, weight)| {
                        left -= weight;
                        left < 0.0
                    });
                    return chosen.or(fitting.last()).map(|(target, _)| (5, *target));
                }
                // Whoever was hurt last stands where the foes attack
                let gets_it = |unit: &Unit| {
                    let is_attacked = unit.hurt_at.is_some_and(|at| self.now - at < ms(3_000));
                    let is_hurt = !has_to_be_hurt || unit.health_part() < below;
                    is_free(unit) && is_attacked && is_hurt
                };
                let mut without = near().filter(|(_, unit)| gets_it(unit));
                // Foes use it as often as what heals at once: 58 Weapons of Warding and 75 Soothing Memories were recorded
                if has_to_be_hurt {
                    let part = |unit: &Unit| unit.health_part();
                    let most_hurt = without.min_by(|(_, a), (_, b)| part(a).total_cmp(&part(b)));
                    return most_hurt.map(|(target, _)| (2, target));
                }
                without.next().map(|(target, _)| (5, target))
            }
            Aim::DeadAlly => None,
            // https://wiki.guildwars.com/wiki/Verata's_Gaze: "They only activate this skill if their current target is a minion"
            Aim::FoeMinion if own.is_party() => {
                self.fits_aim(index, skill, aim).then_some((4, aim))
            }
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
                if needs_enchantment(&self.units[index], skill) {
                    let mut staying = target.staying.iter();
                    let is_enchanted = staying.any(|it| it.kind == SkillKind::Enchantment);
                    return is_enchanted.then_some((5, aim));
                }
                if skill.kind == SkillKind::Hex && has_it(target) {
                    return None;
                }
                let has_rank = usage::rank_of_foes(skill.data.id).is_some();
                if self.units[index].is_party()
                    && !((has_rank || is_right_for(skill, target))
                        && self.can_be_target(index, skill, aim))
                {
                    return None;
                }
                if self.units[index].is_party() && usage::comes_last(skill.data.id, target) {
                    return Some((6, aim));
                }
                let often = match only_below(skill) {
                    _ if !self.units[index].is_party() => 0.0,
                    Some(_) => AT_ONCE_ON_WOUNDED.0,
                    None if skill.data.id == PUTRID_BILE && target.health_part() < 0.5 => {
                        AT_ONCE_ON_WOUNDED.1
                    }
                    None => 0.0,
                };
                Some((if luck < often { AT_ONCE } else { 5 }, aim))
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
        // The notes on its page: "Can be used on allied spirits"
        let is_rage = own.is_party() && skill.data.id == ANCESTORS_RAGE;
        let is_ally = |unit: &Unit| {
            let is_spirit = unit.spirit.is_some();
            unit.is_up()
                && !unit.is_against(own)
                && (!is_spirit || is_rage)
                && (unit.is_somebody() || is_spirit || unit.minion.is_some() && !only_near)
                && unit.distance_to(own) <= skill.range
                && (skill.aim != Aim::OtherAlly || unit.id() != own.id())
                && !unit.has_from(skill.data.id, None)
        };
        let least = if is_rage { 2 } else { 1 };
        let foes_beside = |unit: &Unit| {
            let foes = self.units.near(unit.agent.position, range::exact::ADJACENT);
            foes.map(|(_, it)| it)
                .filter(|it| it.can_be_hurt() && it.is_against(unit))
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
        // Of 123 recorded Ancestors' Rage of heroes with several to choose from 71 were for the first of them, where 35 are by chance. So
        // members of the party come before spirits and minions, 65 of 73 times
        fitting
            .max_by_key(|&(foes, is_near, index)| {
                let is_first = is_rage.then_some(std::cmp::Reverse(index));
                (foes, is_near || is_rage, is_first)
            })
            .map(|(.., index)| index)
    }

    /// Skills that wait by the wiki until the target is as they need it: Accumulated Pain for two hexes or less than 25% of its health,
    /// Overload for somebody who uses a skill, and Painful Bond for one near a spirit of its own side.
    // The pages of these skills, and recorded foes did the same
    fn waits_for_target(&self, index: usize, skill: &SimSkill, target: usize) -> bool {
        let unit = &self.units[target];
        match skill.data.id {
            ACCUMULATED_PAIN => !has_two_hexes(unit) && unit.health_part() >= 0.25,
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

    /// Whether the target is what a foe looks for with such a skill. That a wounded one is enough for Accumulated Pain only counts for
    /// whomever it chooses anyway: 8 of 154 recorded ones were on somebody without two hexes and with less than 25% of the health.
    pub(super) fn is_as_needed(&self, index: usize, skill: &SimSkill, target: usize) -> bool {
        match skill.data.id {
            ACCUMULATED_PAIN => has_two_hexes(&self.units[target]),
            _ => !self.waits_for_target(index, skill, target),
        }
    }

    /// Whether another one of its side has just begun the same skill on the same target, see [`LEAVES_IT_TO_OTHERS`].
    fn others_just_began(&self, index: usize, skill: &SimSkill, target: usize) -> bool {
        let own = &self.units[index];
        let target = self.units[target].id();
        let is_it = |unit: &Unit| {
            let before = unit.last_cast.map(|(cast, _)| cast);
            let mut casts = unit.cast.into_iter().chain(before);
            casts.any(|cast| {
                cast.target == target
                    && cast.begun_at < self.now
                    && cast.begun_at + LEAVES_IT_TO_OTHERS.0 > self.now
                    && unit
                        .skills
                        .get(cast.slot)
                        .is_some_and(|it| it.skill.data.id == skill.data.id)
            })
        };
        let mut others = self.units.with(Mark::Casts);
        skill.aim == Aim::Foe
            && others.any(|(other, unit)| other != index && !unit.is_against(own) && is_it(unit))
    }

    /// Nothing is there that the skill needs besides its target.
    fn is_in_vain(&self, index: usize, skill: &SimSkill, target: usize) -> bool {
        let own = &self.units[index];
        let spirit = self.nearest_spirit(index).map(|it| &self.units[it]);
        let is_near = |unit: &Unit| unit.distance_to(own) <= range::exact::SPELL;
        let foe_near = |to: &Unit, far: f32| {
            let mut units = self.units.near(to.agent.position, far);
            units.any(|(_, unit)| {
                unit.can_be_hurt() && unit.is_against(own) && unit.distance_to(to) <= far
            })
        };
        // Foes sometimes do that, see [`HITS_NOBODY`]
        let hits_nobody = own.is_party()
            && target == index
            && !usage::is_for_nobody_too(skill.data.id)
            && self.harms_around_itself(index, skill) == Some(false);
        if hits_nobody
            || self.units[target].distance_to(own) < skill.not_nearer
            || self.waits_for_target(index, skill, target)
            || self.waits_by_usage(index, skill, target)
            || self.breaks_chain(index, skill, target)
            || self.spoils_chain(index, skill, target)
        {
            return true;
        }
        let brings = |deed: &Deed| matches!(deed.what, Does::Duplicate);
        skill.deeds.iter().any(|deed| match (deed.to, &deed.what) {
            (_, Does::ChangeForm) => !self.has_another_form(index),
            (To::Target, Does::GiveConditions(_)) => {
                !own.staying.iter().any(|it| it.stay.condition.is_some())
            }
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
            // The wiki says that monsters use wells recklessly without a corpse, and nothing about their place. Of 60 recorded Wells of
            // Weariness without one all had somebody of the party within 353 of the foe, who walks on while it is cast, and of 63 with one
            // all but one within 324 of the corpse
            (To::Target, Does::Place(zone))
                if skill.needs_corpse && zone.is_for == ZoneFor::Foes =>
            {
                let corpse = self.corpse_for(index).map(|it| &self.units[it]);
                !foe_near(corpse.unwrap_or(own), zone.range)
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

    /// The minion near it with the least health, if a hero heals it with this skill.
    fn minion_to_heal(&self, index: usize, skill: &SimSkill) -> Option<usize> {
        let own = &self.units[index];
        let can_be = own.noticed.hurt_minion && !NOT_FOR_MINIONS.contains(&skill.data.id);
        let minion = self.hurt_minion(index).filter(|_| can_be)?;
        (self.units[minion].distance_to(own) <= skill.range).then_some(minion)
    }

    /// Whether so many minions have little health that heroes heal all of them at once.
    pub(super) fn has_hurt_minions(&self, index: usize) -> bool {
        // By the page of Verata's Sacrifice, heroes also count the minions of others for it
        let (least, below) = HURT_MINIONS;
        let own = &self.units[index];
        let minions = self.undead_beside(index).into_iter();
        let hurt = minions.filter(|&it| {
            let minion = &self.units[it];
            // The wiki has no distance. Of 424 recorded uses hardly any were for minions that lay further behind
            minion.health_part() < below && minion.distance_to(own) <= range::SPIRIT
        });
        hurt.count() >= least
    }

    /// The one of the party's minions near it that needs healing most.
    pub(super) fn hurt_minion(&self, index: usize) -> Option<usize> {
        let own = &self.units[index];
        let player = &self.units[0];
        let minions = self.undead_beside(index).into_iter().filter(|&it| {
            let minion = &self.units[it];
            // The wiki does not say that they leave the others alone. 495 of 501 recorded minions that heroes healed were in earshot of the
            // player, and with one in reach only further away nobody did it in two hours
            let is_near = minion.distance_to(player) <= range::exact::EARSHOT || !player.is_up();
            is_near
                && minion.health_part() < HURT_MINION
                && minion.distance_to(own) <= range::exact::SPELL
        });
        let health = |it: &usize| self.units[*it].health_part();
        minions.min_by(|a, b| health(a).total_cmp(&health(b)))
    }

    /// Whether a minion or somebody else on its side, near enough to be helped, has a hex.
    pub(super) fn is_somebody_hexed(&self, index: usize, is_minion: bool) -> bool {
        let own = &self.units[index];
        self.units.iter().any(|unit| {
            let is_wanted = match is_minion {
                true => unit.minion.is_some(),
                false => unit.is_somebody(),
            };
            is_wanted
                && !unit.is_against(own)
                && unit.is_up()
                && unit.distance_to(own) <= range::SPIRIT
                && unit.staying.iter().any(is_hex)
        })
    }

    /// It does something about what it noticed, and has to look again for the next time.
    pub(super) fn forget_noticed(&mut self, index: usize, slot: usize, target: AgentId) {
        let target = self.find(target).map(|it| &self.units[it]);
        let is_minion = target.is_some_and(|it| it.minion.is_some());
        let own = &mut self.units[index];
        let skill = &own.skills[slot].skill;
        if skill.deeds.iter().any(|deed| removes_hexes(&deed.what)) {
            match is_minion {
                true => own.noticed.hexed_minion = false,
                false => own.noticed.hex = false,
            }
        }
        if is_minion && skill.aim.is_ally() {
            own.noticed.hurt_minion = false;
        }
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
        if does(Does::gives_health) {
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
        let removes = needs_enchantment(own, skill);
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
            let units = self.units.near(own.agent.position, skill.range);
            let others: Vec<_> = units
                .filter(|(_, unit)| has_none(unit))
                .map(|(it, _)| it)
                .collect();
            let place = self.dice.roll() * others.len() as f32;
            return others.get(place as usize).copied();
        }
        let is_hero = matches!(own.role, Role::Hero { .. });
        // https://wiki.guildwars.com/wiki/Hero_behavior: "For a multitude of skills that have a requirement, such as "Coward!", Signet of
        // Lost Souls and Verata's Gaze, heroes will refrain completely from using them on any other target than their locked target". So
        // were 2,525 of 2,537 recorded Signets of Lost Souls
        if let Some(percent) = only_below(skill).filter(|_| is_hero) {
            let is_below = self.units[aim].health_part() * 100.0 < percent as f32;
            return is_below.then_some(aim);
        }
        if let Some(rank) = usage::rank_of_foes(skill.data.id).filter(|_| own.is_party()) {
            let is_for_anybody = is_hex && !skill.deeds.iter().any(is_for_several);
            return self.foe_by_rank((index, aim), skill, rank, is_for_anybody);
        }
        if is_hero && FOR_THE_WEAKEST.contains(&skill.data.id) {
            return Some(self.weakest(index, skill).unwrap_or(aim));
        }
        let is_hex = is_hex && !(is_hero && skill.deeds.iter().any(is_for_several));
        if !(is_hero && is_hex || (is_hero || own.is_foe()) && removes) {
            return Some(aim);
        }
        let target = self.units[aim].id();
        let fits = |unit: &Unit| {
            (unit.has_joined_fight()
                || is_hero && unit.id() == target
                || own.is_foe() && own.fights(unit) && unit.can_be_hurt())
                && unit.spirit.is_none()
                && unit.distance_to(own) <= skill.range
                && !(is_hex && (unit.has_from(skill.data.id, None) || !is_right_for(skill, unit)))
                && !(removes
                    && !unit
                        .staying
                        .iter()
                        .any(|it| it.kind == SkillKind::Enchantment))
        };
        let units = self.units.near(own.agent.position, skill.range);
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
        let units = || self.units.near(own.agent.position, skill.range);
        let by_health = |a: &(usize, &Unit), b: &(usize, &Unit)| {
            a.1.health_part().total_cmp(&b.1.health_part())
        };
        let summoned = units().filter(|(_, it)| is_there(it) && is_summoned(it));
        let summoned = summoned.min_by(by_health);
        let summoned = summoned.filter(|_| skill.data.id == SPIRITUAL_PAIN);
        let fought = units().filter(|(_, it)| finds && is_there(it) && it.has_joined_fight());
        summoned.or(fought.min_by(by_health)).map(|(it, _)| it)
    }

    /// Heroes hardly ever interrupt others than their target: https://wiki.guildwars.com/wiki/Hero_behavior. In recordings 72 to 90%
    /// were on it with skills that only interrupt, and 38 to 51% with Power Drain, which also gives energy. Leech Signet gives energy too,
    /// but 138 of 139 were on the target. They leave attack skills alone: 2 of 154 recorded uses of Cry of Frustration were on one.
    fn whom_to_interrupt(
        &self,
        index: usize,
        skill: &SimSkill,
        aim: Option<usize>,
        late: Duration,
    ) -> Option<usize> {
        let takes_any = skill.kind.is_spell() && skill.deeds.iter().any(gives_energy);
        let aim = aim.map(|aim| self.units[aim].id());
        let now = self.now;
        let own = &self.units[index];
        // An attack strikes long before it is over. Recorded foes began Distracting Blow, which takes 0.5 s, on spells of 0.6 s, and it
        // stopped them 50 to 90 ms later. They did not think of how long an arrow flies: 8 of 17 Concussion Shots came too late
        let strikes = own.strikes_after(skill);
        let takes = strikes.unwrap_or_else(|| own.activation_of(skill));
        let only_spells = skill
            .deeds
            .iter()
            .any(|deed| matches!(deed.what, Does::Interrupt { only_spells: true }))
            || own.is_foe() && !self.hard_mode && skill.data.id == SAVAGE_SHOT;
        let mut near = self
            .units
            .near(own.agent.position, skill.range + range::ADJACENT);
        let found = near.find(|(_, unit)| {
            let cast = if own.is_party() {
                let seen = unit.last_cast.filter(|(cast, at)| {
                    let is_seen = *at + late >= now && cast.begun_at + late <= now;
                    is_seen && cast.done_at + late > now + takes
                });
                seen.map(|(cast, _)| cast)
            } else {
                unit.cast.filter(|cast| cast.done_at > now + takes)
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
        });
        // The attack of a spirit is a skill too, and 10 of 52 recorded uses of Cry of Frustration and other skills of foes that stop more
        // than spells were on one
        let shoots = |target: &usize| {
            let unit = &self.units[*target];
            let is_near = unit.distance_to(own) <= skill.range + range::ADJACENT;
            unit.shoots_as_spirit(now + takes) && own.fights(unit) && is_near
        };
        let aimed_at = aim.and_then(|aim| self.find(aim));
        let spirit = aimed_at.filter(|_| own.is_foe() && !only_spells);
        found.map(|(index, _)| index).or(spirit.filter(shoots))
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
            // https://wiki.guildwars.com/wiki/Target: "Fleshy creature (Only Malign Intervention"
            Aim::Foe => is_foe && (skill.data.id != MALIGN_INTERVENTION || unit.has_flesh()),
            Aim::Ally => unit.can_be_hurt() && !is_foe,
            Aim::OtherAlly => unit.can_be_hurt() && !is_foe && own != target,
            Aim::Spirit => unit.spirit.is_some() && unit.is_up() && !is_foe,
            Aim::DeadAlly => {
                unit.is_somebody()
                    && !self.are_foes(own, target)
                    && unit.agent.is_dead()
                    && self.units[own].may_revive(unit)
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

fn has_two_hexes(unit: &Unit) -> bool {
    let staying = unit.staying.iter();
    staying.filter(|it| it.kind == SkillKind::Hex).count() >= 2
}

/// Whether a skill heals all minions at once.
pub(super) fn heals_all_minions(skill: &SimSkill) -> bool {
    let heals = |deed: &Deed| matches!(deed.what, Does::HealUndead(_) | Does::HealMinions(_));
    skill.deeds.iter().any(heals)
}

/// Whether it is for healing somebody, and does not only do that beside something else.
fn heals_somebody(skill: &SimSkill) -> bool {
    let heals = |deed: &Deed| deed.heals_target();
    skill.aim.is_ally() && !skill.heals_aside && skill.deeds.iter().any(heals)
}

/// See [`WAITS_FOR_WOUNDS`].
fn waits_for_wounds(own: &Unit, skill: &SimSkill) -> Option<f32> {
    let mut those = WAITS_FOR_WOUNDS.iter();
    let its = those.find(|(id, ..)| *id == skill.data.id);
    its.and_then(|(_, heroes, foes)| if own.is_foe() { Some(*foes) } else { *heroes })
}

impl Unit {
    /// How near it goes to somebody for a skill. A hero goes next to a foe for what only works around itself, see
    /// [`usage::goes_to_foe`].
    pub(super) fn range_for(&self, skill: &SimSkill, target: AgentId) -> f32 {
        let goes_there = skill.aim == Aim::Own && !skill.deeds.is_empty();
        match self.is_hero() && goes_there && target != self.id() {
            true => range::exact::TOUCH,
            false => skill.range,
        }
    }

    /// The part of the health below which it heals itself or others.
    pub(super) fn heals_below(&self) -> f32 {
        if self.is_foe() { HURT_FOE } else { HURT }
    }
}

/// A preparation, enchantment or stance that whoever uses it has on itself.
fn strengthens_itself(skill: &SimSkill) -> bool {
    use SkillKind::{Enchantment, Preparation, Stance};
    skill.aim == Aim::Own && matches!(skill.kind, Enchantment | Preparation | Stance)
}

/// By its profession, or by its weapon if it has none.
pub(super) fn is_fighter(unit: &Unit) -> bool {
    use Profession::{Assassin, Dervish, Paragon, Ranger, Warrior};
    match unit.agent.primary {
        Some(own) => matches!(own, Assassin | Dervish | Paragon | Ranger | Warrior),
        None => unit.has_mastery(),
    }
}

/// Whether a hex that waits for attacks or failed spells is of use on this one. In recordings heroes used Empathy 248 times, and only
/// on warriors, rangers and assassins, although Kappas and Mantid Drones, who are elementalists and necromancers, attack hand to hand
/// too. And Mistrust 301 times, and only on necromancers, elementalists and mesmers: none on monks or ritualists.
fn is_right_for(skill: &SimSkill, target: &Unit) -> bool {
    let stays = skill.deeds.iter().filter_map(|deed| match &deed.what {
        Does::Leaves(stay) => Some(stay),
        _ => None,
    });
    let mut waits = stays.flat_map(|stay| &stay.on);
    waits.all(|(when, _)| match when {
        When::Attacks => is_fighter(target),
        When::SpellFailed => is_attacking_caster(target),
        _ => true,
    })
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
pub(super) fn goes_by_spirits(deed: &Deed) -> bool {
    deed.only_if == OnlyIf::SpiritNear || deed.count.is_some_and(|it| it.of == Per::SpiritNear)
}

/// As "Fall Back!" does with those who walk.
fn heals_each_second(deed: &Deed) -> bool {
    let Does::Leaves(stay) = &deed.what else {
        return false;
    };
    let mut on = stay.on.iter();
    on.any(|(when, deed)| *when == When::EachSecond && deed.what.gives_health())
}

fn is_faster(gives: &Gives) -> bool {
    matches!(gives, Gives::FasterMove(percent) if *percent > 0)
}
