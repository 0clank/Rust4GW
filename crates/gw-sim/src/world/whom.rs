//! Whom foes attack, and whom they use skills on.
//!
//! The wiki only says that foes like to attack weak targets, by health and armor, and has rules for single skills:
//! <https://wiki.guildwars.com/wiki/Foe>. How much each reason counts is fitted to 17,000 choices in recordings of 21 maps, and to what
//! simulated foes chose in the same way, until both gave the same numbers. How much a spirit or a minion is worth is fitted once more, to
//! 23,000 attacks on 27 maps.

use std::time::Duration;

use gw_core::{Profession, SkillId, range};

use super::World;
use super::choose::{
    NEAR, SAME_FIGHT, begins_to_attack, goes_by_spirits, is_fighter, removes_enchantments,
};
use super::units::Mark;
use crate::fight::{AddedArmor, Condition, DamageKind, Deed, Does, OnlyIf, SkillKind, To};
use crate::scenario::SimSkill;
use crate::unit::{REMEMBERED, Role, Unit};

/// Each of these adds to how much a target is worth, and one that is worth 1 more is chosen e times as often.
struct Worth {
    /// For each unit of the way to somebody of the party, to a spirit and to a minion. In recordings foes who shoot went by it only for
    /// spirits and minions, on both halves of the maps. The wiki only says that foes like close targets.
    way: f32,
    way_to_spirit: f32,
    way_to_minion: f32,
    /// For each point of health that somebody of the party has now, a spirit and a minion.
    health: f32,
    health_of_spirit: f32,
    health_of_minion: f32,
    /// Without any health. With half of it, it is half as much. Foes who come to a fight or use spells go by the part that somebody of
    /// the party has lost, and in 2,200 recorded choices those who turned to somebody else in a fight went by the points that were left.
    wounds: f32,
    wounds_of_spirit: f32,
    wounds_of_minion: f32,
    /// A spirit or a minion instead of somebody of the party.
    spirit: f32,
    minion: f32,
    /// Another foe near itself has gone for it within [`SAME_FIGHT`], see [`OF_COMPANY_FAR_AWAY`].
    company: f32,
    /// It is the one that this foe attacks now. Of the attacks after a skill 25 to 70% were on somebody else than the skill.
    last: f32,
    /// It is the one that its last skill was on, within [`SAME_AIM`].
    last_of_skill: f32,
    /// A minion that was raised at least [`OLD_MINION`] ago, and in part a younger one.
    old_minion: f32,
}

/// Foes go less for minions that are new. In 9,000 recorded choices with minions in reach, attacks and spells from afar and by hand, one
/// raised 50 s ago and more was taken e to e^1.6 times as often as one of 12 to 25 s at the same distance and with the same health, on both
/// halves of the maps. How often it had attacked or been attacked explains less. For spirits it is not so. The wiki has nothing about it.
const OLD_MINION: Duration = Duration::from_secs(60);
/// More of a minion for the attacks from afar of Shiro's army, the Afflicted and the Shiro'ken. In 960 recorded choices on six maps it was
/// 0.95 +- 0.15 less, whatever their level and profession, and for their spells and skills it was as for all others. The wiki has nothing
/// about it.
const OF_MINION_TO_WHO_LEAVES_THEM: f32 = -0.85;

/// To those who fight hand to hand somebody is worth less for each foe beside it but the first one. In 2,800 recorded choices it was
/// 0.8 less for an attack, 0.35 for an attack skill and 0.3 for a spell. The wiki does not say it.
const OF_EACH_MORE_BESIDE_IT: f32 = -0.8;

/// The part that whom others attack counts for if the nearest of them is further away than this from a foe that shoots or comes to a
/// fight, but not for its later spells. In 4,700 recorded choices from afar those within 300 counted twice as much as those more than 700 away.
/// The wiki has nothing about it.
const OF_COMPANY_FAR_AWAY: [(f32, f32); 2] = [(700.0, 0.5), (300.0, 0.75)];
/// The part of it if the last one went for it longer ago than [`SAME_FIGHT`], but within [`REMEMBERED`]. In 2,141 recorded choices from afar
/// that counted 0.8 times as much, and in 1,324 of skills 0.7 times, also if that other foe had turned to somebody else since then.
const OF_COMPANY_BEFORE: f32 = 0.6;
/// More of it if it is a spirit, in recorded attacks and spells alike.
const OF_COMPANY_ON_SPIRIT: f32 = 0.9;

/// Of whoever has lost a little health or more. In 5,752 recorded choices somebody of the party who had lost 2 to 7% counted for 0.7 more
/// than somebody unhurt, and one who had lost half of it for only 0.7 more than that. With minions it was 2.0 and 1.4.
/// https://wiki.guildwars.com/wiki/Foe only says that they go for the weakest.
const HURT: f32 = 0.98;
const OF_HURT: f32 = 0.8;
const OF_HURT_MINION: f32 = 0.9;

/// Of somebody of the party who does nothing: for the first attacks from afar in a fight, for all other first deeds, and for later ones.
/// Where some near a foe had attacked or used a skill in the last seconds and others not, 89% of 188 recorded first attacks from afar were
/// on one of the first, and 78% of 372 first spells, though these were 62% of those near. It is why foes went for the player that often,
/// who mostly begins. The wiki has nothing about it.
const OF_IDLE: (f32, f32, f32) = (-2.4, -1.8, -0.9);
/// So long after its last skill somebody still counts as doing something, if that was for itself or a friend.
const IS_IDLE_AFTER: Duration = Duration::from_millis(2_500);

/// More of a spirit of a nature ritual, which works for both sides. Up to 20 mantids of Wajjun Bazaar stood beside the player and its Edge of
/// Extinction. In two recordings all 191 of their attacks were on the player, and in seven more the spirit lost no health, where one
/// attack of 25 would have been on it without this. With 3.5 less a few still turned to it, and others followed them. The wiki has nothing
/// about it.
const OF_SPIRIT_FOR_BOTH_SIDES: f32 = -6.0;

/// First targets in a fight, and all later ones, of attacks from afar.
const TO_COMING_SHOOTERS: Worth = Worth {
    way: -0.0067,
    way_to_spirit: -0.0073,
    way_to_minion: -0.0081,
    health: 0.0,
    health_of_spirit: -0.0132,
    health_of_minion: -0.0089,
    wounds: 6.07,
    wounds_of_spirit: -0.64,
    wounds_of_minion: -0.67,
    spirit: 4.98,
    minion: 5.7,
    company: 4.25,
    last: 0.0,
    last_of_skill: -1.14,
    old_minion: 1.45,
};
/// For those who leave a target that still lives. In 1,997 recorded cases 43% went for the party, 16% for spirits and 40% for minions.
const TO_SHOOTERS: Worth = Worth {
    way: -0.0018,
    way_to_spirit: -0.0036,
    way_to_minion: -0.0041,
    health: -0.0084,
    health_of_spirit: -0.0110,
    health_of_minion: -0.0072,
    wounds: -1.05,
    wounds_of_spirit: -1.78,
    wounds_of_minion: -1.41,
    spirit: 0.73,
    minion: -0.07,
    company: 2.22,
    last: 0.0,
    last_of_skill: 1.09,
    old_minion: 2.05,
};
/// After their target has died, until their next attack. In 354 recorded cases 24% went for spirits then, and with the numbers above it
/// was 17%, on both halves of the maps alike.
const TO_SHOOTERS_AFTER_DEATH: Worth = Worth {
    way: -0.0017,
    way_to_spirit: -0.0038,
    way_to_minion: -0.0034,
    health: -0.0085,
    health_of_spirit: -0.0122,
    health_of_minion: -0.0086,
    wounds: 0.59,
    wounds_of_spirit: -1.43,
    wounds_of_minion: -0.80,
    spirit: 2.62,
    minion: 1.5,
    company: 2.02,
    last: 0.0,
    last_of_skill: 0.5,
    old_minion: 1.27,
};
/// For the first attack after a skill: the target of the skill counts for more then, and the way and all others for less. Of 944
/// recorded ones from afar and 463 by hand.
const TO_SHOOTERS_AFTER_SKILL: Worth = Worth {
    way: -0.0038,
    way_to_spirit: -0.0046,
    way_to_minion: -0.0054,
    health: -0.0050,
    health_of_spirit: -0.0150,
    health_of_minion: -0.0089,
    wounds: -0.80,
    wounds_of_spirit: -2.73,
    wounds_of_minion: -2.96,
    spirit: 2.19,
    minion: 1.76,
    company: 1.58,
    last: 0.0,
    last_of_skill: 1.4,
    old_minion: 0.96,
};
/// The same for those who have to stand next to their target. At the blow it is always one of the nearest, whomever they went for. So the
/// way counts here as it did two seconds before the first blow, in 930 recorded cases, and at the moment when their last target died, in
/// 310: 42% went for the nearest one then.
const TO_COMING_FIGHTERS: Worth = Worth {
    way: -0.007,
    way_to_spirit: -0.007,
    way_to_minion: -0.007,
    health: -0.0118,
    health_of_spirit: -0.0217,
    health_of_minion: -0.0149,
    wounds: 4.52,
    wounds_of_spirit: -0.90,
    wounds_of_minion: -1.59,
    spirit: 1.13,
    minion: 1.38,
    company: 2.95,
    last: 0.0,
    last_of_skill: 0.27,
    old_minion: 0.69,
};
const TO_FIGHTERS: Worth = Worth {
    way: -0.018,
    way_to_spirit: -0.018,
    way_to_minion: -0.018,
    health: -0.0079,
    health_of_spirit: -0.0106,
    health_of_minion: -0.0106,
    wounds: 0.28,
    wounds_of_spirit: -1.89,
    wounds_of_minion: -0.12,
    spirit: -0.82,
    minion: -0.07,
    company: 1.55,
    last: 0.0,
    last_of_skill: 0.08,
    old_minion: 1.11,
};
const TO_FIGHTERS_AFTER_SKILL: Worth = Worth {
    way: -0.013,
    way_to_spirit: -0.013,
    way_to_minion: -0.013,
    health: -0.0072,
    health_of_spirit: -0.0127,
    health_of_minion: -0.0123,
    wounds: 1.26,
    wounds_of_spirit: 0.0,
    wounds_of_minion: -0.42,
    spirit: 0.6,
    minion: 0.4,
    company: 1.26,
    last: 0.0,
    last_of_skill: 1.45,
    old_minion: 0.70,
};
/// The same after their target has died, until their next attack. With a minion more than 600 nearer than anybody of the party 24% of the
/// recorded ones still did not go for minions, and with the numbers above 7%.
const TO_FIGHTERS_AFTER_DEATH: Worth = Worth {
    way: -0.003,
    way_to_spirit: -0.003,
    way_to_minion: -0.003,
    health: -0.0038,
    health_of_spirit: -0.0113,
    health_of_minion: -0.0069,
    wounds: 1.01,
    wounds_of_spirit: -0.12,
    wounds_of_minion: -0.06,
    spirit: 1.55,
    minion: 2.2,
    company: 1.19,
    last: 0.0,
    last_of_skill: 0.48,
    old_minion: 0.38,
};
/// For attack skills.
const TO_SHOTS: Worth = Worth {
    way: -0.0015,
    way_to_spirit: -0.0021,
    way_to_minion: -0.0031,
    health: -0.0055,
    health_of_spirit: -0.0140,
    health_of_minion: -0.0091,
    wounds: -0.63,
    wounds_of_spirit: -1.86,
    wounds_of_minion: -1.51,
    spirit: 1.81,
    minion: 2.21,
    company: 1.21,
    last: 0.97,
    last_of_skill: 0.3,
    old_minion: 1.67,
};
const TO_FIRST_BLOWS: Worth = Worth {
    way: -0.011,
    way_to_spirit: -0.011,
    way_to_minion: -0.011,
    health: -0.0137,
    health_of_spirit: -0.0194,
    health_of_minion: -0.0123,
    wounds: 3.49,
    wounds_of_spirit: -1.51,
    wounds_of_minion: -2.11,
    spirit: -0.64,
    minion: -0.26,
    company: 2.19,
    last: 1.13,
    last_of_skill: 0.0,
    old_minion: 1.58,
};
const TO_BLOWS: Worth = Worth {
    way: -0.017,
    way_to_spirit: -0.017,
    way_to_minion: -0.017,
    health: -0.0085,
    health_of_spirit: -0.0150,
    health_of_minion: -0.0090,
    wounds: -1.65,
    wounds_of_spirit: -3.15,
    wounds_of_minion: -2.07,
    spirit: -0.04,
    minion: -0.46,
    company: 0.29,
    last: 1.09,
    last_of_skill: 0.4,
    old_minion: 1.19,
};
/// For all other skills.
const TO_COMING_CASTERS: Worth = Worth {
    way: -0.0057,
    way_to_spirit: -0.0071,
    way_to_minion: -0.0054,
    health: -0.0068,
    health_of_spirit: -0.0103,
    health_of_minion: -0.0049,
    wounds: 0.72,
    wounds_of_spirit: 2.97,
    wounds_of_minion: 1.91,
    spirit: -0.35,
    minion: -0.86,
    company: 0.25,
    last: 0.90,
    last_of_skill: 0.47,
    old_minion: 0.06,
};
/// Of those who fight hand to hand.
const TO_COMING_CASTERS_BESIDE_THEM: Worth = Worth {
    way: -0.0026,
    way_to_spirit: -0.0058,
    way_to_minion: -0.0042,
    health: -0.0080,
    health_of_spirit: -0.0073,
    health_of_minion: -0.0044,
    wounds: 1.29,
    wounds_of_spirit: 1.10,
    wounds_of_minion: 0.55,
    spirit: -1.31,
    minion: -1.34,
    company: 1.22,
    last: 1.38,
    last_of_skill: -0.78,
    old_minion: 1.20,
};
const TO_CASTERS: Worth = Worth {
    way: -0.0048,
    way_to_spirit: -0.0051,
    way_to_minion: -0.0066,
    health: -0.0143,
    health_of_spirit: -0.0148,
    health_of_minion: -0.0082,
    wounds: -1.47,
    wounds_of_spirit: -0.08,
    wounds_of_minion: 1.02,
    spirit: -2.79,
    minion: -1.97,
    company: 0.79,
    last: 0.64,
    last_of_skill: 1.64,
    old_minion: 0.93,
};
/// Of those who fight hand to hand.
const TO_CASTERS_BESIDE_THEM: Worth = Worth {
    way: -0.0067,
    way_to_spirit: -0.0098,
    way_to_minion: -0.0064,
    health: -0.0164,
    health_of_spirit: -0.0133,
    health_of_minion: -0.0062,
    wounds: 2.12,
    wounds_of_spirit: -1.12,
    wounds_of_minion: -1.50,
    spirit: -2.45,
    minion: -4.67,
    company: 0.88,
    last: 3.22,
    last_of_skill: 1.48,
    old_minion: 0.48,
};
/// More of the one that a foe attacks if it is a spirit, for its skills. The wiki says nothing about it.
const OF_ATTACKED_SPIRIT: f32 = 1.2;
/// The same for skills that hurt everybody near the target. In 1,222 recorded choices it counted half as much for them as for others.
const OF_ATTACKED_SPIRIT_TO_AREAS: f32 = 0.2;
/// So long a foe has the target of its last skill in mind for the next one. In 3,843 recorded skills from afar that counted for more than
/// whom it attacked between them.
const SAME_AIM: Duration = Duration::from_secs(8);

/// For each point of armor more than [`USUAL_ARMOR`], see <https://wiki.guildwars.com/wiki/Foe>. Everybody in the recorded parties had
/// about the usual armor. It does not count for spirits: they have 6 for each level, and in about 15,000 recorded choices a level more made
/// them worth 0.01 +- 0.02 less, instead of 0.18, where they had as much health.
const OF_ARMOR: f32 = -0.03;
const USUAL_ARMOR: i32 = 60;
/// More of a spirit for foes below this level who attack from afar, with the weapon or a skill. In recordings of ten maps those of level 22
/// and 23 chose spirits a third as often as those of 24 to 30, also those of one kind on different maps. For their spells it was no less
/// in 1,900 choices, and neither for their first attack after a target had died. The wiki says nothing about it.
const LOW_LEVEL: u32 = 24;
const OF_SPIRIT_TO_LOW_LEVELS: f32 = -1.35;
/// More of them for the spirits of foes. In recordings 77% of their 1,582 attacks were on the party and 10% on spirits, simulated 61 and
/// 15% with the numbers for foes and -1.7 for spirits.
const OF_SPIRIT_TO_SPIRITS: f32 = -2.9;
const OF_MINION_TO_SPIRITS: f32 = -0.75;
/// More of them for spells that hurt everybody near the target. With one of the party, a spirit and a minion within 1,250 of the foe, 27%
/// of 550 recorded ones were on the party and 55% on minions, of single ones 33 and 58%. The wiki says nothing about it.
const OF_SPIRIT_TO_AREAS: f32 = -0.2;
const OF_MINION_TO_AREAS: f32 = -1.9;
/// Allies that the game gives the party for a mission, such as Brother Mhenlo. The wiki says nothing about it. In five recordings of
/// Imperial Sanctum, Unwaking Waters and Zen Daijun foes turned to a new target 59 times with one of them within 400. By chance 21 would
/// have been such an ally, and it was 6. Shiro never attacked Mhenlo, who stood beside him for 100 s. In two recordings of Raisu Palace
/// it was 5 of 90 without [`FOR_MONKS`], and 25 by chance.
const OF_ALLY_OF_MISSION: f32 = -3.0;
/// Shroud of Silence, Diversion and Ether Feast. In two recordings of Raisu Palace, 28 of 50 were on one of two monks among the allies, and
/// none on the other two, with minions, spirits and the party in reach. By chance it would have been 2. The wiki does not say it.
const FOR_MONKS: [SkillId; 3] = [SkillId(801), SkillId(30), SkillId(40)];
const OF_MONK: f32 = 3.7;
/// More of them for spells that do more near a spirit. Of 60 recorded Spirit Burns 65% were on spirits and one on a minion.
const OF_SPIRIT_WHERE_IT_HELPS: f32 = 1.0;
const OF_MINION_WHERE_SPIRITS_HELP: f32 = -3.0;
/// More of it for all spells of ritualists, while their attacks go for spirits as often as those of others. On 16 maps with minions
/// 38% of their recorded spells were on spirits and 17% on the party, and for all other foes it is 8 and 50%.
const OF_SPIRIT_TO_RITUALISTS: f32 = 2.3;
/// Each other one next to the target, for Spirit Rift. In 128 recorded casts it went where many stood, and no other spell did.
const OF_CROWD: f32 = 2.0;
/// So much more if that is one of the party.
const OF_PARTY_IN_CROWD: f32 = 1.8;
// https://wiki.guildwars.com/wiki/Spirit_Rift
pub(super) const SPIRIT_RIFT: SkillId = SkillId(910);
/// "Heroes only use this spell against attacking foes and only if at least three of them are in the spells area of effect range",
/// https://wiki.guildwars.com/wiki/Dragon%27s_Stomp. Foes do too: with two others or more near the target it was the next deed in 154 of
/// 328 recorded cases where it was ready, and with fewer in 1 of 109.
const DRAGONS_STOMP: SkillId = SkillId(1086);
const OTHERS_FOR_STOMP: usize = 2;

/// Skills that foes use more or less often on spirits and minions than others of their kind. The wiki does not say why. Those with 20
/// recorded uses or more that clearly differ.
const FOR_SUMMONED: [(SkillId, f32, f32); 13] = [
    // Binding Chains and Teinai's Prison: 84% of 98 on minions
    (SkillId(1236), 0.0, 2.5),
    (SkillId(1097), 0.0, 2.5),
    // Ether Feast: 69% of 36 on minions, and 19% on spirits
    (SkillId(40), 1.5, 2.3),
    // Spear of Light: 67% of 79 on minions
    (SkillId(1130), -0.7, 2.3),
    // Channeled Strike: 60% of 118 on spirits, and 19% on minions
    (SkillId(1225), 1.6, -1.2),
    // Blood Drinker: 84% of 71 on the party
    (SkillId(1076), -1.6, -1.5),
    // Consume Soul, which hurts everybody summoned near the target: none of 21 on the party
    (SkillId(914), 3.0, 3.0),
    // Accumulated Pain, which does more to somebody with two hexes, and spirits get none: of 137 5% on spirits and 31% on minions
    (SkillId(1052), -1.8, -0.4),
    // Vampiric Bite: 62% of 224 on minions, and 8% on spirits
    (SkillId(1077), -1.4, 0.9),
    // Vapor Blade: 87% of 349 on the party
    (SkillId(866), -1.2, -2.0),
    // Dragon's Stomp: 15% of 217 on spirits
    (DRAGONS_STOMP, -0.4, 0.0),
    // Mind Burn: 30% of 192 on minions
    (SkillId(185), 0.0, -0.5),
    // Spirit Rift, which goes by how many stand near the target: 60% of 100 on spirits
    (SPIRIT_RIFT, -2.4, 0.0),
];
/// Accumulated Pain and Painful Bond: foes look for somebody who is as the skill needs it, see [`World::is_as_needed`]. After somebody of
/// the party had got the second hex, 47 times in recordings of five maps, the next deed of a foe with Accumulated Pain ready was that one 12
/// times, always on them. When foes chose first and then dropped the skill if it did not fit, it was half as often. They do not look so
/// for somebody who uses a skill: Overload was used 10 times on all maps, and 72 times if they did.
const LOOKS_FOR: [SkillId; 2] = [SkillId(1052), SkillId(1237)];
// "The AI uses Grenth's Balance properly, prioritizing high health targets", https://wiki.guildwars.com/wiki/Grenth%27s_Balance
const GRENTHS_BALANCE: SkillId = SkillId(86);
/// So much more for each point of health it is worth then.
const OF_HEALTH_TO_BALANCE: f32 = 0.02;
/// None of 51 recorded ones was on a minion. The wiki does not say so.
const FAINTHEARTEDNESS: SkillId = SkillId(135);

/// Whom foes heal: how much each of these is worth. In 711 recorded choices of foes with somebody else hurt it was not always the weakest,
/// and themselves much more often than any other. It was so for each of seven skills and on both halves of the maps. The wiki does not
/// say whom they heal.
const OF_LOST_HEALTH: f32 = 4.0;
const OF_WEAKEST: f32 = 1.5;
const OF_ITSELF: f32 = 2.1;
/// For each unit of the way.
const OF_WAY_TO_ALLY: f32 = -0.0008;

/// Whom foes use a skill on by its page in the wiki, where that is not everybody.
#[derive(Clone, Copy, PartialEq)]
enum Only {
    /// Who holds a weapon that is no wand and no staff.
    WithMartialWeapon,
    /// Who holds one, and in hard mode only somebody whose first profession fights with them.
    Fighters,
    /// In hard mode only those, and else everybody.
    FightersInHardMode,
    /// In normal mode who holds a wand or a staff.
    WithWandInNormalMode,
    /// Who holds a wand or a staff and is no mesmer.
    WithWandAndNoMesmer,
    /// Who lies on the ground, in hard mode.
    DownInHardMode,
    /// Who has less than two thirds of the health.
    Wounded,
}

/// Minions count as fighters: of 53 recorded Throw Dirts 45 were on them, 8 on spirits, and none on somebody of the party, who all held
/// wands and staves.
fn only_on(skill: SkillId) -> Option<Only> {
    Some(match skill.0 {
        // Eruption, Signet of Midnight, Blurred Vision
        167 | 58 | 235 => Only::WithMartialWeapon,
        // Throw Dirt, Blinding Flash
        424 | 220 => Only::Fighters,
        // Empathy
        26 => Only::FightersInHardMode,
        // Chaos Storm
        77 => Only::WithWandInNormalMode,
        // Backfire. The page says it of normal mode, but in recordings of hard mode it was so for all 26 too. Those of three kinds of foe
        // on two maps were on ritualists, necromancers and the player, though 45% of all skills went to mesmers, who held wands as well
        28 => Only::WithWandAndNoMesmer,
        // Belly Smash
        350 => Only::DownInHardMode,
        // Illusion of Pain
        879 => Only::Wounded,
        _ => return None,
    })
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

/// The conditions that it leaves, if it does nothing else.
fn only_conditions(skill: &SimSkill) -> Option<Vec<Condition>> {
    let of = |deed: &Deed| match &deed.what {
        Does::Leaves(stay) => stay.condition,
        _ => None,
    };
    let all = skill.deeds.iter().filter(|deed| deed.to != To::Own).map(of);
    let all: Option<Vec<_>> = all.collect();
    all.filter(|it| !it.is_empty())
}

/// https://wiki.guildwars.com/wiki/Spirit, https://wiki.guildwars.com/wiki/Fleshy_creature
fn can_suffer(unit: &Unit, condition: Condition) -> bool {
    let has_flesh = unit.has_flesh();
    match condition {
        Condition::Burning => true,
        _ if unit.spirit.is_some() => false,
        Condition::Bleeding | Condition::Poison | Condition::Disease => has_flesh,
        _ => true,
    }
}

impl World {
    /// Whether a foe thinks of using the skill on it.
    pub(super) fn can_be_target(&self, index: usize, skill: &SimSkill, target: usize) -> bool {
        let (own, unit) = (&self.units[index], &self.units[target]);
        let is_summoned = unit.spirit.is_some() || unit.minion.is_some();
        if skill.data.id == DRAGONS_STOMP {
            let is_attacking = unit.fought_at.is_some_and(|at| at + SAME_FIGHT > self.now);
            let others = self.others_beside(own, unit, range::exact::NEARBY);
            if others < OTHERS_FOR_STOMP || own.is_party() && !is_attacking {
                return false;
            }
        }
        // https://wiki.guildwars.com/wiki/Spirit: hex and enchantment spells cannot target it
        if unit.spirit.is_some() && matches!(skill.kind, SkillKind::Hex | SkillKind::Enchantment) {
            return false;
        }
        if !own.is_foe() {
            return true;
        }
        if skill.kind == SkillKind::Hex && unit.has_from(skill.data.id, None) {
            return false;
        }
        // None of 77 recorded Broad Head Arrows was on a spirit or a minion, which use no spells. Quivering Blade, which only does it
        // to who moves, was on both
        let only_stops_spells = skill.deeds.iter().any(|deed| {
            deed.only_if == OnlyIf::Always
                && deed.against.is_empty()
                && matches!(&deed.what, Does::Leaves(stay) if stay.condition == Some(Condition::Dazed))
        });
        if is_summoned && (only_stops_spells || skill.data.id == FAINTHEARTEDNESS) {
            return false;
        }
        if self.removes_nothing_there(own, skill, unit) {
            return false;
        }
        let has_weapon = unit.has_mastery() || unit.minion.is_some();
        let is_fighter = is_fighter(unit) || unit.minion.is_some();
        let is_hard = self.hard_mode;
        if let Some(only) = only_on(skill.data.id) {
            // https://wiki.guildwars.com/wiki/Throw_Dirt, https://wiki.guildwars.com/wiki/Signet_of_Midnight: also on spirits
            let is_spirit = unit.spirit.is_some();
            let is_mesmer = unit.agent.primary == Some(Profession::Mesmer);
            return match only {
                Only::WithMartialWeapon => is_spirit || has_weapon,
                Only::Fighters => is_spirit || has_weapon && (is_fighter || !is_hard),
                Only::FightersInHardMode => !is_hard || has_weapon && is_fighter,
                Only::WithWandInNormalMode => is_hard || !has_weapon && !is_spirit,
                Only::WithWandAndNoMesmer => !has_weapon && !is_spirit && !is_mesmer,
                Only::DownInHardMode => !is_hard || unit.agent.is_knocked_down(),
                Only::Wounded => unit.health_part() < 2.0 / 3.0,
            };
        }
        let gives_conditions = |deed: &Deed| matches!(deed.what, Does::GiveConditions(_));
        if unit.spirit.is_some() && skill.deeds.iter().any(gives_conditions) {
            return false;
        }
        // None of 44 recorded Barbed Signets was on a spirit or a minion, and none of 52 Plague Touches and Weaken Armors on a spirit
        only_conditions(skill).is_none_or(|all| all.into_iter().any(|it| can_suffer(unit, it)))
    }

    /// Whether it has not attacked or used a skill for a while.
    fn is_idle(&self, unit: &Unit) -> bool {
        let lately = |at: Duration, within| at + within > self.now;
        let has_cast = unit
            .last_cast
            .as_ref()
            .is_some_and(|(_, at)| lately(*at, IS_IDLE_AFTER));
        let has_fought = unit.fought_at.is_some_and(|at| lately(at, SAME_FIGHT));
        unit.cast.is_none() && !has_cast && !has_fought
    }

    /// How many others that the one would hurt too stand within this range of the target.
    pub(super) fn others_beside(&self, own: &Unit, target: &Unit, range: f32) -> usize {
        self.those_beside(own, target, range, |_| true)
    }

    fn those_beside(
        &self,
        own: &Unit,
        target: &Unit,
        range: f32,
        counts: impl Fn(&Unit) -> bool,
    ) -> usize {
        let is_there = |it: &Unit| {
            own.fights(it)
                && it.is_up()
                && it.id() != target.id()
                && it.distance_to(target) <= range
                && counts(it)
        };
        let near = self.units.near(target.agent.position, range);
        near.filter(|(_, it)| is_there(it)).count()
    }

    /// Whether the skill removes enchantments from everybody around the target, and nobody there has one. "AI will only use this skill on
    /// an enchanted foe", https://wiki.guildwars.com/wiki/Chilblains. Recorded foes used it on others too, but always with somebody
    /// enchanted in its area: it was the next deed in 45 of 71 such cases, and in none of 47 without.
    fn removes_nothing_there(&self, own: &Unit, skill: &SimSkill, target: &Unit) -> bool {
        let around = skill.deeds.iter().find_map(|deed| match deed.to {
            To::FoesAround { range, .. } if removes_enchantments(skill, deed) => Some(range),
            _ => None,
        });
        around.is_some_and(|range| {
            let is_enchanted = |it: &Unit| {
                let mut staying = it.staying.iter();
                staying.any(|it| it.kind == SkillKind::Enchantment)
            };
            let mut near = self.units.near(target.agent.position, range);
            !near.any(|(_, it)| {
                own.fights(it) && it.is_up() && it.distance_to(target) <= range && is_enchanted(it)
            })
        })
    }

    /// One of those who are hurt.
    pub(super) fn whom_to_heal(&mut self, index: usize, those: &[usize]) -> Option<usize> {
        let part = |it: &usize| self.units[*it].health_part();
        let weakest = those.iter().min_by(|a, b| part(a).total_cmp(&part(b)));
        let weakest = *weakest?;
        let own = &self.units[index];
        if !own.is_foe() {
            return Some(weakest);
        }
        let worth = |&it: &usize| {
            let unit = &self.units[it];
            let of_weakest = if it == weakest { OF_WEAKEST } else { 0.0 };
            let of_itself = if it == index { OF_ITSELF } else { 0.0 };
            let of_lost = OF_LOST_HEALTH * (1.0 - unit.health_part());
            (
                it,
                of_lost + of_weakest + of_itself + OF_WAY_TO_ALLY * unit.distance_to(own),
            )
        };
        let those: Vec<_> = those.iter().map(worth).collect();
        self.one_of(&those)
    }

    /// Chooses among those in range, as foes did in recordings.
    pub(super) fn whom_foes_attack(&mut self, index: usize, reach: f32) -> Option<usize> {
        self.whom_foes_choose(index, reach, None)
    }

    /// The target of a foe's attacks, or of this skill. Each skill has its own, and the attacks go on with theirs.
    pub(super) fn whom_foes_choose(
        &mut self,
        index: usize,
        reach: f32,
        skill: Option<&SimSkill>,
    ) -> Option<usize> {
        let own = &self.units[index];
        let is_near = own.reach <= NEAR;
        // One that has not fought yet runs past others to its first target
        let comes = own.fought_at.is_none_or(|at| at + SAME_FIGHT < self.now);
        let is_first = begins_to_attack(own, self.now);
        let attacked = own.attacked.and_then(|id| self.find(id));
        let is_alive = |it: usize| self.units[it].is_up();
        let has_lost_it = own.attacked.is_some() && !attacked.is_some_and(is_alive);
        let of = match (skill.map(|it| it.kind), is_near, comes) {
            (None, false, true) => TO_COMING_SHOOTERS,
            (None, false, false) if has_lost_it => TO_SHOOTERS_AFTER_DEATH,
            (None, false, false) if is_first => TO_SHOOTERS_AFTER_SKILL,
            (None, false, false) => TO_SHOOTERS,
            (None, true, true) => TO_COMING_FIGHTERS,
            (None, true, false) if has_lost_it => TO_FIGHTERS_AFTER_DEATH,
            (None, true, false) if is_first => TO_FIGHTERS_AFTER_SKILL,
            (None, true, false) => TO_FIGHTERS,
            (Some(SkillKind::Attack), false, _) => TO_SHOTS,
            (Some(SkillKind::Attack), true, true) => TO_FIRST_BLOWS,
            (Some(SkillKind::Attack), true, false) => TO_BLOWS,
            (Some(_), false, true) => TO_COMING_CASTERS,
            (Some(_), true, true) => TO_COMING_CASTERS_BESIDE_THEM,
            (Some(_), false, false) => TO_CASTERS,
            (Some(_), true, false) => TO_CASTERS_BESIDE_THEM,
        };
        let mut of_spirit = of.spirit;
        let mut of_minion = of.minion;
        if !is_near && own.level() < LOW_LEVEL && own.is_foe() {
            of_spirit += match skill.map(|it| it.kind) {
                None if has_lost_it => 0.0,
                None | Some(SkillKind::Attack) => OF_SPIRIT_TO_LOW_LEVELS,
                Some(_) => 0.0,
            };
        }
        let leaves_minions = matches!(&own.role, Role::Foe { kind, .. } if kind.leaves_minions);
        if leaves_minions && !is_near && skill.is_none() {
            of_minion += OF_MINION_TO_WHO_LEAVES_THEM;
        }
        if own.spirit.is_some() {
            of_spirit += OF_SPIRIT_TO_SPIRITS;
            of_minion += OF_MINION_TO_SPIRITS;
        }
        let mut likes_crowds = false;
        let mut of_attacked_spirit = OF_ATTACKED_SPIRIT;
        let likes_monks = skill.is_some_and(|it| FOR_MONKS.contains(&it.data.id));
        let likes_health = skill.is_some_and(|it| it.data.id == GRENTHS_BALANCE);
        if let Some(skill) = skill {
            likes_crowds = skill.data.id == SPIRIT_RIFT;
            if hits_area(skill) {
                of_spirit += OF_SPIRIT_TO_AREAS;
                of_minion += OF_MINION_TO_AREAS;
                of_attacked_spirit = OF_ATTACKED_SPIRIT_TO_AREAS;
            }
            if skill.kind.is_spell() && own.agent.primary == Some(Profession::Ritualist) {
                of_spirit += OF_SPIRIT_TO_RITUALISTS;
            }
            if skill.deeds.iter().any(goes_by_spirits) {
                of_spirit += OF_SPIRIT_WHERE_IT_HELPS;
                of_minion += OF_MINION_WHERE_SPIRITS_HELP;
            }
            let single = FOR_SUMMONED.iter().find(|(id, ..)| *id == skill.data.id);
            if let Some((_, spirit, minion)) = single {
                of_spirit += spirit;
                of_minion += minion;
            }
        }
        let of_last = if likes_crowds { 0.0 } else { of.last };
        let is_shot = skill.is_none_or(|it| it.kind == SkillKind::Attack);
        let (to_shooters, to_comers, later) = OF_IDLE;
        let of_idle = match comes {
            true if is_shot && !is_near => to_shooters,
            true => to_comers,
            false => later,
        };
        let is_no_attack = skill.is_some_and(|it| it.kind != SkillKind::Attack);
        let last_of_skill = own.skill_aim.filter(|(_, at)| *at + SAME_AIM > self.now);
        let last_of_skill = last_of_skill.map(|(id, _)| id).filter(|_| !likes_crowds);
        // Others go nearer
        let flies = |other| match own.spirit.is_some() {
            true => self.flies_to(index, other, reach),
            false => reach,
        };
        let is_target = |other: usize, unit: &Unit| {
            own.fights(unit)
                && (!own.is_summoned() || own.may_fight(unit))
                && unit.can_be_hurt()
                && unit.distance_to(own) <= flies(other)
                && skill.is_none_or(|skill| self.can_be_target(index, skill, other))
        };
        let allies = self.units.with(Mark::AwakeFoe);
        let allies = allies.filter(|(other, unit)| {
            *other != index && unit.is_awake_foe() && !unit.is_against(own)
        });
        let allies: Vec<_> = allies.map(|(_, unit)| unit).collect();
        let attacks = |unit: &&&Unit| unit.fought_at.is_some_and(|at| at + SAME_FIGHT > self.now);
        let goes_by_way = comes || !is_near && !is_no_attack;
        // How much it counts that others attack this one
        let company = |target: &Unit| {
            let went_for = |unit: &Unit, within: Duration| {
                let mut all = unit.went_for.iter();
                all.any(|(id, at)| *id == target.id() && *at + within > self.now)
            };
            let nearest = |within| {
                let those = allies.iter().filter(|unit| went_for(unit, within));
                those.map(|unit| unit.distance_to(own)).reduce(f32::min)
            };
            let (nearest, when) = match nearest(SAME_FIGHT) {
                Some(way) => (way, 1.0),
                None => (nearest(REMEMBERED)?, OF_COMPANY_BEFORE),
            };
            let mut parts = OF_COMPANY_FAR_AWAY.iter();
            let part = parts.find(|(from, _)| goes_by_way && nearest > *from);
            let of_spirit = target.spirit.as_ref().map_or(0.0, |_| OF_COMPANY_ON_SPIRIT);
            Some((of.company + of_spirit) * part.map_or(1.0, |(_, part)| *part) * when)
        };
        let beside = |id| {
            let fights_it = |unit: &&&Unit| unit.reach <= NEAR && unit.aim == Some(id);
            match is_near {
                true => allies.iter().filter(attacks).filter(fights_it).count(),
                false => 0,
            }
        };
        let worth = |(index, unit): (usize, &Unit)| {
            let armor = unit.armor(DamageKind::Physical, AddedArmor::default()) - USUAL_ARMOR;
            let of_way = match () {
                () if unit.spirit.is_some() => of.way_to_spirit,
                () if unit.minion.is_some() => of.way_to_minion,
                () => of.way,
            };
            let is_summoned = unit.spirit.is_some() || unit.minion.is_some();
            let (of_health, of_wounds) = match () {
                () if unit.spirit.is_some() => (of.health_of_spirit, of.wounds_of_spirit),
                () if unit.minion.is_some() => (of.health_of_minion, of.wounds_of_minion),
                () => (of.health, of.wounds),
            };
            let mut worth = of_way * unit.distance_to(own)
                + of_health * unit.health
                + of_wounds * (1.0 - unit.health_part());
            if unit.spirit.is_none() {
                worth += OF_ARMOR * armor as f32;
            }
            if let Some(spirit) = &unit.spirit {
                worth += of_spirit;
                if spirit.is.is_for_both_sides() {
                    worth += OF_SPIRIT_FOR_BOTH_SIDES;
                }
            } else if let Some(minion) = &unit.minion {
                let age = self.now.saturating_sub(minion.born).min(OLD_MINION);
                let part = match minion.is_pet {
                    // Nobody was recorded with a pet, so it counts like a minion of a middle age
                    true => 0.5,
                    false => age.as_secs_f32() / OLD_MINION.as_secs_f32(),
                };
                worth += of_minion + of.old_minion * part;
            }
            if !is_summoned && self.is_idle(unit) {
                worth += of_idle;
            }
            if likes_monks && unit.agent.primary == Some(Profession::Monk) {
                worth += OF_MONK;
            } else if unit.is_ally_of_mission() {
                worth += OF_ALLY_OF_MISSION;
            }
            worth += company(unit).unwrap_or(0.0);
            if unit.health_part() < HURT {
                let is_minion = unit.minion.is_some();
                worth += if is_minion { OF_HURT_MINION } else { OF_HURT };
            }
            worth += OF_EACH_MORE_BESIDE_IT * beside(unit.id()).saturating_sub(1) as f32;
            if own.aim == Some(unit.id()) {
                worth += of_last;
                if is_no_attack && unit.spirit.is_some() {
                    worth += of_attacked_spirit;
                }
            }
            if last_of_skill == Some(unit.id()) {
                worth += of.last_of_skill;
            }
            if likes_health {
                worth += OF_HEALTH_TO_BALANCE * unit.health;
            }
            if likes_crowds {
                let near = range::exact::ADJACENT;
                let others = self.others_beside(own, unit, near);
                worth += OF_CROWD * others as f32;
                let of_party = self.those_beside(own, unit, near, Unit::is_party);
                worth += OF_PARTY_IN_CROWD * of_party as f32;
            }
            (index, worth)
        };
        let looks_for = skill.filter(|it| LOOKS_FOR.contains(&it.data.id));
        let is_as_needed =
            |other: usize| looks_for.is_none_or(|it| self.is_as_needed(index, it, other));
        let near = || {
            // What a spirit shoots from a hill flies further
            let far = if own.spirit.is_some() { 2.0 } else { 1.0 };
            let units = self.units.near(own.agent.position, reach * far);
            units.filter(|(other, unit)| is_target(*other, unit))
        };
        let finds = looks_for.is_some() && near().any(|(other, _)| is_as_needed(other));
        let targets: Vec<_> = near()
            .filter(|(other, _)| !finds || is_as_needed(*other))
            .map(worth)
            .collect();
        self.one_of(&targets)
    }
}
