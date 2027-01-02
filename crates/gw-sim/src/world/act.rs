//! What everyone on the map does: deciding, walking, fighting, dying.

use std::collections::VecDeque;
use std::f32::consts::TAU;
use std::ops::Range;
use std::time::Duration;

use gw_core::{Agent, AgentId, FightMessage, Position, SkillId, Told, Trapezoid, math, range};

use super::bodies::{LOOKS, TOUCHING};
use super::choose::{
    IS_AHEAD_OF_ROUND, LOOKS_AFTER_ATTACK_SKILL, LOOKS_BEFORE_NEXT_BLOW, Looked, NEAR, Only,
    ROUND_OF_FOES, SAME_FIGHT, THINK_SO_FOR,
};
use super::items::{PICK_UP_RANGE, PICKS_UP, PICKS_UP_FROM};
use super::units::{Due, Mark};
use super::{Happened, TALK_RANGE, THINK, TICK, World};
use crate::fight::Gives;
use crate::fight::{Aim, Immune, SkillKind};
use crate::ground::{Ground, Place};
use crate::ms;
use crate::scenario::{Effect, SimSkill};
use crate::sides::Side;
use crate::unit::{
    ATTACK_TIME, Cast, Doing, Follows, GOAL_MOVED, Opening, Role, Stays, ToldOf, Unit, Way,
};

/// From no health to the dead bit. In recordings the bit came 0.34 s after the last hit in the middle of 2,344 deaths, and 0.27 s in the
/// first of them. They were looked at every 0.1 s.
pub(super) const FALL_TIME: Duration = ms(270);
/// A foe that begins to fight brings others, and they bring more. So far away from one of those that fight the others still hear it:
/// all up to the first number, and beyond that the fewer the further away, three of eight the second number further.
// https://guildwars.fandom.com/wiki/Aggro says that a group brings others close to it, and has no distance. In 27 recordings other groups
// took part 6 s after a fight had begun in 82% of 50 cases with up to 500 between the two groups, 77% of 57 at 500 to 750, 49% of 53 at
// 750 to 1,000, 38% of 45 at 1,000 to 1,250, 20% of 40 at 1,250 to 1,500, 4% of 50 at 1,500 to 1,750 and 2% of 159 at 1,750 to 2,500.
// Simulated ones came in 89, 80, 52, 38, 16, 6 and 4% with these numbers. Some notice the party themselves or hear it from more than one
const ALERTS: (f32, f32) = (250.0, 700.0);
/// The chance that a foe begins to fight in the same moment as the one that brings it, and what it loses for each unit between them.
// In the same recordings 65 to 70% were on their way at the first deed of the first one, at any distance up to 1,000
const COMES_AT_ONCE: (f32, f32) = (0.8, 0.0001);
/// Seconds that the others take on average, however far away they are. In eight recordings about as many of those 300 to 1,000 away
/// walked to the party within 3 s of the first deed (63 to 67%), whatever the distance.
const COMES_LATER: f32 = 2.0;
/// Foes without rules wait up to so long before they do something after a skill, and all foes after one that failed. In 957 cases of seven recordings the next skill of a foe began at
/// once in 37%, about 0.25 s later in 43%, and up to 0.5 s later in 14%. That is 0.17 s on average. Heroes with another skill to use
/// began it at once in three quarters of 1,975 cases.
const PAUSE: Duration = ms(350);
/// How long foes who go by the rules wait after a spell until they begin an attack, each as often as the others. The wiki has nothing
/// about it. Of 1,308 recorded ones 56% did it within 0.1 s, 36% about 0.15 s later and 8% later than that.
const GOES_BACK_LATE: [Duration; 10] = [
    Duration::ZERO,
    Duration::ZERO,
    Duration::ZERO,
    Duration::ZERO,
    Duration::ZERO,
    Duration::ZERO,
    ms(150),
    ms(150),
    ms(150),
    ms(330),
];
/// Foes do not use a skill again so soon that has failed. Of 410 recorded ones, whose target had died or which a hex had let fail, none
/// came earlier, and many right then. Heroes and the player try again at once. The wiki does not know this.
const FOES_TRY_AGAIN: Duration = Duration::from_secs(6);
/// Some heroes wait too, this often and up to so long. Of 37,326 recorded skills of heroes in fights of eighteen maps the next deed
/// began within 0.1 s of the usual pause after 52%, 0.1 to 0.55 s later after 30%, and simulated ones did so after 84 and 4%.
const HEROES_WAIT: f32 = 0.36;
const WAIT_OF_HEROES: Duration = ms(500);
/// The next skill of the player waits for the end of the last one. So often an attack begins by itself before it, and the skill stops it so
/// much later. After 71% of 1,900 recorded Summon Spirits there was an attack, and half of the skills after it came within 0.04 s. After
/// 83% of rituals there was none. The wiki does not say it.
const STOPS_ATTACK: (f32, Duration) = (0.7, ms(20));
/// Dead foes are gone after this time, except for bosses.
// https://wiki.guildwars.com/wiki/Corpse
pub(super) const CORPSE_TIME: Duration = ms(45_000);
/// The party recovers when nobody has hit it for this long.
const CALM_TIME: Duration = ms(5_000);
/// How often in a second a foe that fights hand to hand stops on its way to its target, for how long at least, and how much longer on
/// average. 309 recorded ones that ran for at least 1.6 s stopped 256 times in 1,017 s, for 0.2 to 0.8 s, and then most ran on in the
/// same direction. Those who attack from afar rarely did. The wiki does not know it.
const STOPS: (f32, Duration, Duration) = (0.25, ms(150), ms(200));
/// How often a foe that fights hand to hand stands beside a new target before it does something to it, for how long at least, and how much
/// longer at most. 20% of 751 recorded ones that came to their first target in a fight stood 0.3 s or more, 0.75 s on average and up to
/// 1.5 s, 21% of 399 that came to another one later, and most others began in the same moment. It did not matter who the target was, how
/// they had come, or what they began with. The wiki does not know it.
const STANDS_BESIDE: (f32, Duration, Duration) = (0.25, ms(200), ms(1_100));
/// Foes give up, and stop fleeing, when the party is this far away. Those who are called to a fight come from further: in twenty
/// recordings 42 of 326 did that stood 2,500 to 4,500 from the nearest of the party and up to 2,000 from a foe that fought already.
const GIVE_UP_RANGE: f32 = range::SPIRIT;
// Utils-Agents.au3: GetHasHex
const EFFECT_HEX: u32 = 0x800;
// GWA2_ID.au3: ID_BLIND
const BLIND: SkillId = SkillId(479);
/// This close behind another player. Made up.
const FOLLOW_RANGE: f32 = 100.0;
/// Somebody looks for a new way when the old one does not lead to the goal any more, and not more often than after this time.
const LOOK_AGAIN: Duration = ms(500);
/// The player goes no longer way than this around walls by itself, except to a point that is far away. The wiki names no limit. In the
/// recordings it set out on a way of 10,400 in Arborstone, and of 7,100 for a skill in Raisu Palace, but in Bukdek Byway it stood still
/// for seven seconds when a skill would have taken one of 15,200. So the limit is assumed to be between them.
const LONGEST_WAY_AROUND: f32 = 12_500.0;
/// To a point further away than that, the way can be this much longer than the straight line. This is assumed too.
const LONGER_THAN_STRAIGHT: f32 = 1.5;
/// A way past a corner can lead a little beside the edge of a bridge. Whoever is so near to it is still on it, and not on the ground
/// below.
const ON_THE_EDGE: f32 = 10.0;
/// The game also takes the ground below a bridge for a point of the bridge that is so close beside that ground. In the recording of Gyala
/// Hatchery it was 5 away, and in that of The Eternal Grove 33. The wiki names no distance, and from where on the game stays on the
/// bridge is not known.
const BESIDE_THE_LOWER: f32 = 35.0;
/// A command to walk does not name the plane, and the game only finds a way around walls to a bridge that is not further away. To a further
/// one the player goes straight ahead, until it stands at a wall. In the recording of The Eternal Grove (2027-01-01) it did so six times
/// beside the bridge near 5500, -2270, from 1,050 to 1,350 away from the point. In the others it went around walls to points that were up to
/// 750 away, about forty times. The wiki does not know it, so the limit is assumed to be between them.
const FINDS_A_BRIDGE: f32 = 1_000.0;
/// How far the player ran past a point at which two pieces of raised ground meet, see [`World::runs_past`], in the recording of The Eternal
/// Grove from 2027-01-01 20:53. The short ones ended at a wall or with the next command.
const RUNS_PAST: [f32; 12] = [
    56.0, 80.0, 115.0, 268.0, 289.0, 330.0, 335.0, 340.0, 1_197.0, 1_870.0, 1_980.0, 2_140.0,
];
/// Who stands further from the ground than this, does not care about it.
const OFF_THE_GROUND: f32 = 500.0;
/// Heroes fight this far from the player.
const HERO_RANGE: f32 = range::WIDE_PLAYER_AGGRO;
/// Heroes that guard the player stop fighting when it is further away, and follow it. In recordings of four maps they used a skill
/// every 5 seconds up to here, and hardly any from further away.
pub(super) const GUARDED: f32 = 1_300.0;
/// They go no further from the player than this to use a skill or to attack, except hand to hand. Of 7,277 recorded attacks and skills on
/// another foe than that of the player 11% were on one at 1,300 to 1,700 from the player, and 0.3% on one further away. The wiki has nothing
/// about it.
const STAYS_NEAR: f32 = 300.0;
/// The same to help an ally.
const STAYS_NEAR_FOR_ALLIES: f32 = 120.0;
/// For so long a hero does not think again of somebody whom it cannot reach without leaving the player. Made up.
const LEAVES_ALONE: Duration = ms(2_000);
/// How much likelier than others heroes choose a foe while the player has none: the one nearest to the player, one that another hero has
/// chosen, one that fights a hero, and one that has lost all of its health. From 592 recorded choices with the last foe of the player dead.
/// How far it was from the hero made no difference: 54% of their attacks went to the nearest one, and with that alone it was 85%. The wiki
/// only says that they turn to the target of the player: <https://wiki.guildwars.com/wiki/Hero_behavior>
const OWN_FOE_IS_NEAREST: f32 = 2.0;
const OWN_FOE_OF_ANOTHER: f32 = 4.0;
const OWN_FOE_FIGHTS_HERO: f32 = 2.0;
const OWN_FOE_IS_HURT: f32 = 3.5;
/// After the foe that a hero attacked has lost its last health, it begins something else after so long at least and at most. In 1,920 recorded
/// cases it was 0.46 s in 10% of them, 0.74 s in the middle and 1.16 s in 90% before a skill.
const HEROES_LOOK_UP: (Duration, Duration) = (ms(370), ms(1_250));
/// After a skill has failed because its target died, heroes began the next one 0.1 to 0.7 s later in 80% of 357 recorded cases.
const HEROES_REST_AFTER_FAILING: Duration = ms(700);
/// How often in a second a hero goes back to a player that stands further away than this, while a foe is in reach of the hero.
// https://wiki.guildwars.com/wiki/Hero_behavior has no number. In recordings of twenty maps those that stood on the side of the foe began
// to do so 1.4 times in 100 s at 160 to 250 from the player, 2 to 2.5 times up to 900, and 4 times beyond. A part of these ways
// has another reason, such as an ally in need
const GOES_BACK: [(f32, f32); 3] = [(160.0, 0.012), (250.0, 0.018), (900.0, 0.045)];
/// The same while the player walks. It was 19% of 938 at any distance.
const GOES_ALONG: f32 = 0.19;
/// The same without a foe in reach: 40% of 1,160 with a foe at up to 1,700, and more than half without any.
const GOES_BACK_WITHOUT_FOE: f32 = 0.4;
/// How long it takes a hero to see that the last foe in its reach is gone, at least and at most. In recordings of twenty maps 5% of 872
/// that stood away from the player went back in the half second in which the foe died, 33% of the others in the next, and 68% in the
/// one after it. The wiki has nothing about it. This counts from the last hit, [`FALL_TIME`] before the death in the recordings.
const SEES_CALM_AFTER: (Duration, Duration) = (ms(150), ms(1_650));
/// How often in a second a hero on its way to a player that stands ends it when a foe comes in reach. In recordings of twenty maps 75% of
/// 1,555 that walked near another hero with a foe in reach began in the same [`BEAT`] as that one, 16% in the next and 5% in the one after.
/// So they rest where the foe came in reach: 28% of 1,749 more than 1,150 from a foe that stood. The wiki has nothing about it.
const STOPS_FOR_FOE: f32 = 2.5;
/// How often in a second a hero on its way to the player looks whether it has a skill to use that needs no foe, up to each distance. In
/// recordings heroes used 3 to 6 of them in 100 s between fights at any distance up to 1,400, and without this 1 to 2 from 450 on.
/// More than 1,300 behind recorded ones used Blood of the Master, Life, Masochism and Spirit Siphon only 0.2 to 0.4 times in a minute, a
/// quarter as often as closer.
const HELPS_ON_ITS_WAY: [(f32, f32); 3] = [(600.0, 4.0), (GUARDED, 1.7), (f32::MAX, 0.01)];
/// How often such a hero looks for another skill as soon as one has ended, up to each distance. Otherwise it walks on first. 76% of 175
/// recorded uses of Life within 1,300 were followed by Spirit Siphon at once, 49% of 82 up to 1,600 and 23% of 31 up to 2,000. After
/// other skills it fell in the same way, and far behind nearly nobody used two in a row. The wiki has nothing about it.
const GOES_ON_WITH_SKILLS: [(f32, f32); 3] = [(1_600.0, 0.75), (2_000.0, 0.45), (f32::MAX, 0.12)];
/// The same while somebody around it has less health than this, at any distance. Of 250 that fell below it more than 16 s after a fight,
/// nearly all from Blood of the Master, half had more again after 1.0 s and nine of ten after 2.5 s, also 1,300 to 2,500 from the player.
const BADLY_HURT: f32 = 0.8;
const HELPS_THE_HURT: f32 = 0.6;
/// The same for skills that need no time before they work, such as shouts. With somebody hurt who walks, "Fall Back!" came after 2 to 3 s
/// at any distance, and Soul Twisting was used once in a minute at any distance.
const SHOUTS_ON_ITS_WAY: f32 = 0.5;
/// The same once the player fights somebody, but no foe is in reach of the hero yet, before any hero has begun with a foe and after it.
/// In recordings of twenty maps "Stand Your Ground!" was used 7 times in 100 half seconds before it and 16 times after it, with it ready
/// and every foe more than 1,250 away. The wiki does not say when.
const SHOUTS_BEFORE_IT_IS_THERE: (f32, f32) = (0.17, 0.33);
/// The part of the shouts that are ready then which comes in the moment in which the first hero begins with a foe, see
/// [`World::enters_combat`]: 37% of 178, together with those that would have come anyway.
const SHOUTS_ENTERING_COMBAT: f32 = 0.3;
/// The part of the walking heroes with a foe in reach that stops in that moment and begins what it can: if the player walked in the last
/// [`BEAT`], and if it has stood for longer. This is on top of [`STOPS_FOR_FOE`]. In recordings of twenty maps 88% of 159 stood 0.3 s later
/// in the first case, and 77% of 853 in the second. The wiki has nothing about it.
const STOPS_ENTERING_COMBAT: (f32, f32) = (0.9, 0.25);
/// Heroes enter combat again when none of them has begun with a foe for so long. After 8 to 12 s in recordings as many skills came in that
/// moment as after minutes, 34% of 35 that were ready, and after 5 to 8 s none of 13.
const COMBAT_ENDS_AFTER: Duration = Duration::from_secs(8);
/// How often in a second a hero with Shatter Hex notices that somebody has a hex, if no foe stands beside that one. In recordings it was
/// begun within 1 s for 15% of 601 such hexes, within 2 s for 28% and within 4 s for 44%, and with a foe there for 36, 52 and 66% of 149.
/// Remove Hex was as quick with a foe there as without.
const NOTICES_HEX: f32 = 0.3;
/// How often a hero with Remove Hex notices the hex of a minion. It was used 90 times on minions and 258 times on the party, and without
/// this 195 and 176 times.
const NOTICES_HEXED_MINION: f32 = 0.055;
/// The same for a minion with little health. There was one in half of the recorded time, in fights and between them, and two heroes
/// used Mend Body and Soul on it 1.6 times in a minute, no matter how much health it had left.
const NOTICES_HURT_MINION: f32 = 0.0065;
/// While nobody fights they have less to do and see it sooner, by how far they are from the player. Recorded ones within 600 did it 6 to
/// 11 times in a minute, up to 1,000 it was 2 to 4 times, and further away hardly ever.
const NOTICES_HURT_MINION_AFTER_FIGHTS: [(f32, f32); 3] =
    [(600.0, 0.13), (1_000.0, 0.04), (f32::MAX, 0.004)];
/// The part of an attack within which a hero decides for what comes next. In recordings half of the skills of mesmers after an attack
/// began within 0.8 s and three quarters within 1.4 s, and with the whole attack it was 0.95 and 1.5 s.
const MAKES_UP_MIND: f32 = 0.85;
/// Closer than this to the player nobody goes back.
const NEAR_ENOUGH: f32 = 160.0;
/// Where heroes stand, ahead of the player and left of it, turned to where it last walked, in the order in which the places are taken.
/// In recordings of twenty maps they stood exactly in such a grid, three beside each other and the player in the middle, with three, five
/// and seven heroes. The wiki only says that they have a formation: https://wiki.guildwars.com/wiki/Hero
const PLACES: [(f32, f32); 7] = [
    (100.0, 0.0),
    (100.0, -100.0),
    (100.0, 100.0),
    (0.0, 100.0),
    (0.0, -100.0),
    (-100.0, 0.0),
    (-100.0, 100.0),
];
/// Which of five and of seven heroes takes a place first, as recorded after each of the 19 times that a map had loaded. Three did it in
/// their own order. It is not known what decides it: in both, the necromancers were in front of most mesmers.
const FIRST_OF_FIVE: [usize; 5] = [2, 0, 3, 1, 4];
const FIRST_OF_SEVEN: [usize; 7] = [3, 0, 4, 2, 6, 5, 1];
/// Once the player has walked for this long, all heroes go to the same of these places. In recordings of twenty maps those who set out with
/// it made for a line 100 right of its way, for its way itself and for a line 100 left of it equally often in the first 1.6 s. After 2.2 s half
/// of them had changed to the left one, after 3 s nearly all, and 34 heroes that got there stood ahead of where the player had been.
const LEAVE_FORMATION_AFTER: Duration = ms(1_700);
const ON_LONG_WAYS: (f32, f32) = (100.0, 100.0);
/// Only after the player stood this long do heroes go to their own places again. In recordings of twenty maps 38% to 42% of those with a
/// place in the middle or on the right made for the left one when the player walked on after 0.35 to 1.05 s, and 4% for the right one. After
/// 1.6 s and more it were 10% and 21%. And once the player had stopped, half of them had changed after 1.25 s: they look once a second.
const SHORT_STOP: Duration = ms(1_000);
/// A hero that was further than this from the player goes to the player itself, until it is so close again. In recordings of twenty maps the
/// line that heroes behind a walking player made for was 100 left of its way in 65% of the cases and its way itself in 11%, as long as
/// they had stayed within 1,350. Once they had been 1,450 away it was 14 and 53%, also when they were at 450 again, and with a skill used
/// on the way. Closer than 350 it is as for the others. The wiki has nothing about it.
const LEFT_BEHIND: f32 = 1_400.0;
const IS_BACK: f32 = 350.0;
/// Heroes that stood or walked begin a skill or an attack in one common beat. In recordings of twenty maps 73% of 17,573 differences between
/// such a skill of one hero and another hero's within 4 s were whole multiples of this, to 25 ms, and 10% would be by chance. Of
/// skills right after a skill or in an attack it is 26 and 50%. The wiki has nothing about it.
const BEAT: Duration = ms(500);
/// Chance that a hero attacks after a skill although it could use another one. In recordings heroes of all professions attacked after
/// 37 to 43% of their skills. Simulated ones without this did so after 10 to 27%, and those with many skills for allies least.
const OVERLOOKS_SKILLS: f32 = 0.34;
/// The same for a hero without one, by how many of its rituals are ready while it has no spirit of them. https://wiki.guildwars.com/wiki/Union
/// says that heroes use them when they have entered combat. In recordings of twenty maps a ritualist whose Union, Shelter and
/// Displacement were all missing attacked next 5% of 214 times at the beginning of a fight and 11% of 98 times after a skill in it, with
/// two missing 20% of 741 times and with one 25% of 1,222 times. With one number for all it was 33, 37, 30 and 33%.
const RITUALISTS_OVERLOOK: [f32; 3] = [0.26, 0.22, 0.07];
/// From this part of its health on somebody counts as well.
pub(super) const NOBODY_IS_HURT: f32 = 0.9;
/// The same for a hero with a healing skill ready, by the lowest health in the party around it. In recordings of twenty maps their next
/// act was an attack 15% of 84 times below half of the health, 20% of 2,228 times below 90%, and 43% of 5,685 times with nobody hurt.
/// With one number for all it was 33, 28 and 36%.
const HEALERS_OVERLOOK: [(f32, f32); 3] = [(0.5, 0.05), (NOBODY_IS_HURT, 0.2), (f32::MAX, 0.45)];
/// The part of those times that is left while it could get energy. Recorded ritualists with Spirit Siphon ready and less than 82% of their
/// energy attacked next after 29% of 863 skills with nobody hurt, and else after 17% of 517. Without this it was 46 and 27%.
const OVERLOOKS_ENERGY: f32 = 0.45;
/// The part of those times that is left for the first deed of the first hero in a fight, and for that of the others. In recordings of twenty
/// maps 16% of 2,487 mesmers and necromancers began a fight with an attack, no matter how long ago their last skill was. Without this it was
/// 22%. Of 490 heroes that were the first one, on their way to the foes, 13% did, and with 0.75 for all of them 23%.
const OVERLOOKS_AT_FIRST: (f32, f32) = (0.45, 0.75);
/// The part of those times when it still thinks of what it uses all the time. Recorded mesmers attacked after 19% of their skills with
/// Unnatural Signet ready, and ritualists with Armor of Unfeeling too. Without this it was 27 and 29%.
const REMEMBERS_USUAL_SKILLS: f32 = 0.5;
/// A hero this close to its place stays where it is.
const IN_PLACE: f32 = 25.0;
/// Foes who fight hand to hand go on for up to so long after somebody is in range.
const WALKS_ON: Duration = ms(900);
/// Heroes walk towards a target out of range for so long before they look again whether it is in range. In recordings of twenty maps the ways
/// for skills were 173 or 346 long, with little between. That is 0.5 or 1 s, because heroes walked at 346 a second there.
const LEG_OF_HERO: Duration = ms(500);
/// This part of the ways for attacks is at least twice as long.
const LONG_LEG_FOR_ATTACK: f32 = 0.75;
/// They set out for a target further away than the range of a skill, 1,248, and hardly ever stopped more than 1,190 away.
const LEG_ENDS_WITHIN: f32 = 60.0;
/// This part of the legs that end in range is followed by another one. With it 5.5% of the ways to a foe that stands still end 380 or more inside
/// of the range, recorded 4.7%, and heroes go more than 500 ahead of a standing player as often as recorded.
const GOES_ON_IN_RANGE: f32 = 0.1;
/// The player walks to a target out of range for so long too, before the game looks again. Of 24 recorded attacks on a foe 1,250 to 1,285
/// away that both stood before, 18 began after 187 to 201, at 380 a second. The wiki has nothing about it.
const LEG_OF_PLAYER: Duration = ms(500);
/// Foes who attack or use skills from afar walk in pieces of this length and look only after each whether somebody is in range. At 380
/// in a second 82% of 99 recorded ways to somebody up to 100 too far away were 140 to 200 long, and longer ones about 365 or 555. The
/// wiki has nothing about it.
///
/// Where the way goes around a wall, a piece ends at the corner, and whoever comes that close to one walks on to it. In six recordings of
/// the bot Mantids 95 of 110 mantids stood exactly on the same corner, up to 90 further than where they had come into range, from
/// whichever side they came. With pieces of always the same length it would be about half of them.
const PIECE_OF_FOES: Duration = ms(500);
/// Up to so many in the party, and the player gets only what it would get in a party of so many. https://wiki.guildwars.com/wiki/Loot_scaling:
/// "The number of drops you get are scaled to your party size and to the speed at which enemies are killed", without numbers. In six
/// recordings of the bot Mantids with one hero 23 of 104 foes dropped something for the player, and with three heroes 30% of 812.
const SMALL_PARTY: (usize, usize) = (2, 5);
/// So far apart two fight hand to hand: recorded foes stood 104 from their target on average.
const HAND_TO_HAND: f32 = 85.0;
/// Minions without a foe stand in rows behind their master, turned to where it last walked: how far left of it they stand in each row, in
/// the order in which the places are taken, and how far it is from one row to the next. Recorded minions on their way and those that stood
/// were exactly there on nineteen maps, with nobody between: 11 of them on the first 11 places. The wiki only says that they cluster:
/// https://wiki.guildwars.com/wiki/Minion
const ROW_OF_MINIONS: [f32; 4] = [75.0, 25.0, -25.0, -75.0];
const BETWEEN_ROWS: f32 = 50.0;
/// When a foe dies, all minions that attacked it move on at the same moment, so long after its death at least and at most. In 504
/// recorded cases on sixteen maps the first of them had begun to walk to the next foe after 1.0 s in the middle, 0.2 s in 5% and 1.7 s
/// in 95%, and the others within 0.1 s of it. That includes 0.14 s for the first steps, but not [`FALL_TIME`].
const MINIONS_LOOK_AROUND: (Duration, Duration) = (ms(270), ms(1_670));
/// The same when there is no other foe near them. Then they went back to their master after 0.4 s in the middle of 531 cases.
const MINIONS_GO_BACK: (Duration, Duration) = (ms(220), ms(670));
/// How long each of them then takes at most to its next attack if the next foe is within reach. The attacks of a group began within
/// 0.9 s of each other in the middle, whenever in the attack the foe died.
const MINION_TURNS_WITHIN: Duration = ms(900);
/// How often a minion looks around once more after an attack began, at some moment before its shot leaves. It then breaks the attack off if
/// it likes another foe better: 4.4% of the recorded attacks of bone fiends on 21 maps ended like that after 0 to 0.93 s, all moments as
/// often, and nearly none between that and the next attack after 1.86 s. The wiki has nothing about it.
const LOOKS_BEFORE_SHOT: f32 = 0.72;
/// Minions walk to a foe in legs of this length and look only after each whether it is in range. On twenty maps the ways of recorded bone
/// fiends that stood before were 130, 275, 415, 490, 555, 635 or 780 long, with little between. At 288 a second, less 14 for the first
/// steps, that is 0.5, 1, 1.5, 1.75, 2, 2.25 and 2.75 s. The wiki has nothing about it.
const LEG_TO_FOE: Duration = ms(500);
/// The leg to a foe that is far away.
const LONG_LEG_TO_FOE: Duration = ms(1_750);
/// From where a foe is that far for minions: at least, and so much more at most. A long leg came first in 10% of the ways to foes 880 away,
/// 46% at 980, 70% at 1,100 and 90% at 1,320. Those who set out together agreed in 411 of 426 cases, and else the one with the longer way
/// took the long leg in 172 of 182.
const FAR_FOR_MINIONS: (f32, f32) = (860.0, 480.0);
/// A long leg does not go straight to the foe but to some point this far from it, another one for each minion. 253 recorded ones passed a
/// foe that stood still by 36, 91, 126, 179, 218, 245 and 283, by eighths of them, and points all around it would give 49, 96, 139, 177,
/// 208, 231 and 245. Short legs went straight to it. The wiki has nothing about it.
const LONG_LEG_GOES_PAST: f32 = 250.0;
/// Foes who fight hand to hand walk the same way to somebody further away than this. 25% of 113 recorded ways from 250 to 350 passed a target
/// that stood still by more than 40, but 78% of 32 from 350 to 400 and 84% of 226 from further away. The wiki has nothing about it.
const FAR_FOR_FOES: f32 = 350.0;
/// How long a foe goes to one point beside its target, at least and how much longer on average, before it takes another one. 127 recorded
/// ones that set out more than 600 away still went straight on in 87% after 0.9 s, 55% after 1.5 s, 38% after 2.2 s and 25% after 3 s,
/// unless they were there before. The wiki has nothing about it.
const FOE_GOES_BESIDE_FOR: (Duration, Duration) = (ms(700), ms(1_400));

/// A minion that follows its master walks for so long and then looks again where that one is. In recordings of twenty maps 8,600 of 22,800
/// straight ways of bone fiends behind a walking master took 1.3 to 1.6 s and hardly one took longer.
const LEG: Duration = ms(1_410);
/// It stands for so long after such a leg: 0.05 to 0.15 s after 88% of them.
const RESTS: Duration = ms(100);
/// And for up to so long when it was at its place sooner.
const RESTS_AT_PLACE: Duration = ms(400);
/// Once it has nothing to walk, it looks again after so long at least, and so much more at most. When the master of 374 of them walked off
/// that had stood for more than a second, 74% followed later than after 0.4 s, 35% than after 1 s, 19% than after 1.4 s and 5% than after
/// 2 s, each one at another moment.
const LOOKS_FOR_MASTER: (Duration, Duration) = (ms(700), ms(1_600));
/// Heroes look this often where the player is, all of them at the same moment. Between two turns of a recorded hero on its way were 1, 2 or 3 s
/// in most of 12,000 cases, and in 60% of them another one turned within 0.1 s.
const FOLLOWS_AGAIN: Duration = ms(1_000);

fn nearest_thought(at: Duration) -> Duration {
    let step = THINK.as_millis() as u64;
    ms((at.as_millis() as u64 + step / 2) / step * step)
}

impl World {
    /// It does something else from now on, or goes on.
    pub(super) fn does(&mut self, index: usize, doing: Doing) {
        if self.units[index].doing != doing {
            self.units[index].doing = doing;
        }
    }

    /// Heroes do not see all the time where to go.
    fn look_where_to_go(&mut self, index: usize) {
        let turn = self.now.as_millis() / FOLLOWS_AGAIN.as_millis();
        if self.units[index].led.is_some_and(|(last, _)| last == turn) {
            return;
        }
        let far = self.units[0].distance_to(&self.units[index]);
        let was_left_behind = self.units[index].is_left_behind;
        let is_left_behind = far > LEFT_BEHIND || was_left_behind && far > IS_BACK;
        self.units.quietly(index).is_left_behind = is_left_behind;
        let place = if is_left_behind {
            self.units[0].agent.position
        } else {
            self.beside_player(index)
        };
        self.units.quietly(index).led = Some((turn, place));
    }

    /// What a minion without a foe does. It sees only now and then where its master is.
    fn follow_master(&mut self, index: usize, master: usize) -> Doing {
        let now = self.now;
        let here = self.units[index].agent.position;
        let known = self.units[index].minion.as_ref().and_then(|it| it.follows);
        let is_at = |place: Position| here.distance_to(place) <= 1.0;
        let next = match known {
            Some(known) if now < known.looks_at => {
                if known.is_there || !is_at(known.to) {
                    known
                } else {
                    let looks_at = now + RESTS_AT_PLACE.mul_f32(self.dice.roll());
                    Follows {
                        looks_at,
                        is_there: true,
                        ..known
                    }
                }
            }
            _ => {
                let number = known.map(|it| it.number);
                let number = number.unwrap_or_else(|| self.free_place_of_minions(master));
                let to = self.place_of_minion(number, master);
                let is_there = is_at(to);
                let looks_at = if is_there {
                    let (least, more) = LOOKS_FOR_MASTER;
                    now + least + more.mul_f32(self.dice.roll())
                } else if known.is_some_and(|known| !known.is_there) {
                    self.units[index].rests_until = now + RESTS;
                    now + RESTS + LEG
                } else {
                    now + LEG
                };
                Follows {
                    number,
                    to,
                    looks_at,
                    is_there,
                }
            }
        };
        if let Some(state) = &mut self.units.quietly(index).minion {
            state.follows = Some(next);
        }
        match next.is_there {
            true => Doing::Nothing,
            false => Doing::Walk(next.to),
        }
    }

    /// A minion on its way to a foe chooses again after each leg. Returns whether it goes for another one now.
    fn looks_for_another(&mut self, index: usize) -> bool {
        let unit = &self.units[index];
        let is_pet = unit.minion.as_ref().is_some_and(|it| it.is_pet);
        let Doing::Attack(id) = unit.doing else {
            return false;
        };
        let foe = self.find(id);
        let is_there = foe.is_none_or(|it| self.units[it].distance_to(unit) <= range::NEARBY);
        if is_pet || is_there {
            return false;
        }
        // As if it had none yet
        self.units[index].aim = None;
        let chosen = self.whom_minions_attack(index);
        let other = chosen.map(|it| self.units[it].id());
        let other = other.filter(|other| *other != id);
        if let Some(other) = other {
            self.units[index].doing = Doing::Attack(other);
        }
        other.is_some()
    }

    /// Heroes and foes decide what to do next.
    pub(super) fn think(&mut self) {
        self.wake_foes();
        self.call_pets();
        self.note_aim_of_player();
        self.watch_player_walk();
        // All heroes at once, so that no two of them take the same place
        for index in 1..self.party_size() {
            let unit = &self.units[index];
            if unit.is_up() && matches!(unit.role, Role::Hero { .. }) {
                self.look_where_to_go(index);
            }
        }
        let (end, turn) = (self.units.len(), self.turn());
        let mut from = 0;
        loop {
            let next = self.units.next_mind(from, end, turn, self.now);
            self.lose_overcast(from..next.map_or(end, |index| index + 1));
            let Some(index) = next else {
                break;
            };
            from = index + 1;
            let unit = &self.units[index];
            if !unit.is_up() {
                continue;
            }
            if matches!(self.units[index].role, Role::Hero { .. }) {
                self.look_around(index);
            }
            let unit = &self.units[index];
            match self.units[index].role {
                // A skill being used is not broken off
                Role::Hero { flag } if unit.cast.is_none() => {
                    self.drop_ashes(index);
                    let flag = flag.or(self.party_flag);
                    if flag.is_none() && !self.units[index].is_busy(self.now) {
                        self.steps_back(index);
                    }
                    let doing = match self.flight(index) {
                        Some(flight) => flight,
                        None => {
                            let doing = self.hero_decision(index, flag);
                            self.goes_to_its_place_first(index, flag, doing)
                        }
                    };
                    let is_kept = self.stays_out(index, doing);
                    let doing = if is_kept { Doing::Nothing } else { doing };
                    let doing = self.waits_for_beat(index, doing);
                    let ends_leg = self.is_on_leg(index) && self.units[index].doing != doing
                        || !matches!(doing, Doing::Attack(_) | Doing::Use(..));
                    self.does(index, doing);
                    if ends_leg {
                        self.units.quietly(index).leg = None;
                    }
                    self.begins_leg(index);
                }
                Role::Foe { awake: true, .. } if unit.keeps_to_its_way() => {
                    self.fights_on_its_way(index);
                }
                Role::Foe { awake: true, .. } => self.foe_decision(index),
                Role::Foe { .. } => {
                    if !self.prepares(index) {
                        self.patrol(index);
                    }
                }
                Role::Companion { .. } => {
                    let unit = &mut self.units[index];
                    if let Role::Companion { way } = &mut unit.role
                        && unit.doing == Doing::Nothing
                        && let Some(to) = way.pop_front()
                    {
                        unit.doing = Doing::Walk(to);
                    }
                }
                Role::Summoned { .. } => self.summoned_decision(index),
                _ if self.units[index].minion.is_some() => self.minion_decision(index),
                _ => {}
            }
            if !self.units.brief(index).is_well {
                self.recover(index);
            }
        }
    }

    /// Overcast goes for all of these, whether they have something to decide or not.
    // https://wiki.guildwars.com/wiki/Overcast: a point every 3 seconds, "whether dead or alive"
    fn lose_overcast(&mut self, those: Range<usize>) {
        let all = self.units.with_among(Mark::Overcast, those);
        let has_any = all.filter(|(_, it)| it.overcast > 0.0);
        for index in has_any.map(|(index, _)| index).collect::<Vec<_>>() {
            let unit = &mut self.units[index];
            unit.overcast = (unit.overcast - THINK.as_secs_f32() / 3.0).max(0.0);
        }
    }

    /// The player goes on having a foe while it uses a skill on itself or on an ally. Heroes fight the one that it attacks
    /// (<https://wiki.guildwars.com/wiki/Verata%27s_Gaze>), and no other one because of a skill: in the second after the player had used
    /// a skill on somebody else 10 of 520 recorded attacks of heroes went there while the last one was alive, and of 353 after an attack
    /// on somebody else 96%. While it was on its way to a new foe they stayed with the last one too, see [`Self::begins_attack`].
    fn note_aim_of_player(&mut self) {
        let Some(player) = self.units.first() else {
            return;
        };
        let is_foe = |id: AgentId| {
            self.find(id)
                .is_some_and(|it| self.units[it].is_against(player))
        };
        let (Doing::Attack(id) | Doing::Use(_, id)) = player.doing else {
            return;
        };
        if !is_foe(id) {
            return;
        }
        let has_no_rules = player.fighter.is_none();
        let attacks = matches!(player.doing, Doing::Attack(_)) && !player.is_busy(self.now);
        self.units.quietly(0).aim = Some(id);
        if attacks || has_no_rules {
            self.attacked = Some(id);
        }
        if has_no_rules {
            self.followed = Some(id);
        }
    }

    /// Foes notice those they fight, whether that is the party or other foes. In recordings foes of different camps began to fight at
    /// the same distance at which they notice the party, but only with the party in sight. Of 228 foes that came into sight there,
    /// also next to rivals, just one was hurt, and that one much closer.
    fn wake_foes(&mut self) {
        let now = self.now;
        let end = self.units.len();
        let mut from = 0;
        while let Some(index) = self.units.next(Due::Hear, from, end, now) {
            from = index + 1;
            let unit = &self.units[index];
            if unit.cast.is_none() && unit.told.iter().all(|it| it.at > now) {
                continue;
            }
            let is_told = unit.told.iter().any(|it| it.at <= now);
            if let Some(cast) = unit.cast {
                // Which it also is for those who go by [`Mark::Casts`]
                self.units.quietly(index).last_cast = Some((cast, now));
            }
            if !is_told {
                continue;
            }
            let unit = &mut self.units[index];
            let due: Vec<_> = unit.told.extract_if(.., |it| it.at <= now).collect();
            for told in due {
                unit.begins_to_fight(told.side);
                unit.called_to = Some(told.from);
            }
        }
        let party = self.units.party();
        let party: Vec<_> = party.map(|it| it.agent.position).collect();
        let is_in_sight = |unit: &Unit| {
            let at = unit.agent.position;
            party.iter().any(|it| it.distance_to(at) <= range::COMPASS)
        };
        self.units.gather();
        for index in self.units.not_calm() {
            if !self.units.may_notice(index) {
                continue;
            }
            let unit = &self.units[index];
            let Role::Foe { kind, .. } = &unit.role else {
                continue;
            };
            if !is_in_sight(unit) {
                continue;
            }
            let notices = kind.notices;
            let is_near = |other: &Unit| {
                other.is_noticed()
                    && unit.is_against(other)
                    && !unit.has_noticed(other)
                    && other.distance_to(unit) <= notices
                    && (!other.is_foe() || is_in_sight(other))
            };
            let others = self.units.near(unit.agent.position, notices);
            let near = others.filter(|(_, it)| is_near(it));
            let near: Vec<_> = near.map(|(other, _)| other).collect();
            for other in near {
                self.wake(index, other);
            }
        }
    }

    /// A foe and its group begin to fight somebody, and so do the groups close to them, and those close to these.
    // https://guildwars.fandom.com/wiki/Aggro has no distance for that. In seven recordings 52 of 67 other groups less than 1,000
    // from the first one fought within 6 s, and 16 of 43 between 1,000 and 1,400
    pub(super) fn wake(&mut self, index: usize, by: usize) {
        let (unit, by) = (&self.units[index], &self.units[by]);
        if !unit.is_foe() || !unit.is_against(by) || unit.has_noticed(by) {
            return;
        }
        let (side, at) = (by.side, unit.agent.position);
        let is_told = unit.told.iter().any(|it| it.side == side);
        self.units[index].begins_to_fight(side);
        if is_told {
            return;
        }
        let mut woken = vec![index];
        self.add_mates(&mut woken, side);
        let is_calm = |unit: &Unit| {
            matches!(unit.role, Role::Foe { awake: false, .. })
                && unit.is_up()
                && unit.side.is_against(side)
                && !unit.is_passive()
                && !unit.hears_nobody()
        };
        let calm: Vec<_> = (0..self.units.len())
            .filter(|&it| is_calm(&self.units[it]))
            .collect();
        // Those of one group hear equally well
        let mut hears: Vec<(usize, f32)> = Vec::new();
        for it in calm {
            let group = self.units[it].group();
            let mate = hears
                .iter()
                .find(|(other, _)| group.is_some() && self.units[*other].group() == group);
            let far = match mate {
                Some((_, far)) => *far,
                None => {
                    let part = (1.0 - self.dice.roll()).max(f32::EPSILON);
                    ALERTS.0 + (-math::ln(part)).sqrt() * ALERTS.1
                }
            };
            hears.push((it, far));
        }
        let mut new = 0;
        while new < woken.len() {
            let brings = &woken[new..];
            let brings: Vec<_> = brings
                .iter()
                .map(|index| &self.units[*index])
                .filter(|unit| unit.fighter.is_some() && !unit.calls_nobody())
                .collect();
            let close = hears.iter().filter(|(it, far)| {
                let mut near = brings.iter();
                !woken.contains(it) && near.any(|unit| unit.distance_to(&self.units[*it]) <= *far)
            });
            let mut close: Vec<usize> = close.map(|(it, _)| *it).collect();
            self.add_mates(&mut close, side);
            close.retain(|it| !woken.contains(it));
            new = woken.len();
            woken.extend(close);
        }
        for other in woken {
            if other != index {
                self.tell(other, side, at);
            }
        }
    }

    /// Adds the others of their groups who would fight this side.
    fn add_mates(&self, foes: &mut Vec<usize>, side: Side) {
        let groups: Vec<_> = foes.iter().map(|it| self.units[*it].group()).collect();
        for (index, unit) in self.units.iter().enumerate() {
            let own = unit.group();
            let is_mate = own.is_some()
                && groups.contains(&own)
                && unit.side.is_against(side)
                && !unit.is_passive();
            if is_mate && !foes.contains(&index) {
                foes.push(index);
            }
        }
    }

    /// A foe hears from one at this place that there is somebody to fight, and comes at once or a little later.
    fn tell(&mut self, index: usize, side: Side, from: Position) {
        let unit = &mut self.units[index];
        if unit.told.iter().any(|it| it.side == side) {
            return;
        }
        let away = unit.agent.position.distance_to(from);
        let (most, less) = COMES_AT_ONCE;
        if self.dice.roll() < most - less * away {
            unit.begins_to_fight(side);
            unit.called_to = Some(from);
            return;
        }
        let part = (1.0 - self.dice.roll()).max(f32::EPSILON);
        let wait = Duration::from_secs_f32(-math::ln(part) * COMES_LATER);
        let at = self.now + wait;
        self.units[index].told.push(ToldOf { side, at, from });
    }

    /// Any foe in earshot, and those that fight in reach of a long bow of it or of its master.
    // https://wiki.guildwars.com/wiki/Minion: they follow their master "except if a foe enters their Danger Zone or their master attacks a foe".
    // When the last foe of recorded minions had died, 71% of 1,004 set out for one that was 1,000 to 1,250 away. If all were further away,
    // 71% of 451 did so when one was that near to their master and 16% of 766 when none was, whether the master attacked it or not
    fn whom_minions_attack(&mut self, index: usize) -> Option<usize> {
        let unit = &self.units[index];
        let (side, at) = (unit.side, unit.agent.position);
        let looks_further = side.is_hostile();
        let master = unit.minion.as_ref().and_then(|it| self.find(it.master));
        let master = master.map_or(at, |it| self.units[it].agent.position);
        let near = self.units.near(at, range::SPIRIT);
        let near: Vec<_> = near.map(|(it, _)| it).collect();
        self.whom_summons_attack(index, &near, |foe| {
            let away = foe.agent.position.distance_to(at);
            let nearest = away.min(foe.agent.position.distance_to(master));
            foe.can_be_hurt()
                && side.is_against(foe.side)
                && (looks_further || foe.is_foe() || foe.is_made_by_foe())
                && away <= range::SPIRIT
                && (looks_further
                    || away <= range::EARSHOT
                    || foe.is_fought() && nearest <= range::LONGBOW)
        })
    }

    /// Once before each attack, a minion can turn to another foe.
    fn minion_turns(&mut self, index: usize, target: AgentId) -> bool {
        let state = self.units[index].minion.as_mut();
        let Some(state) = state.filter(|it| !it.is_pet) else {
            return false;
        };
        if std::mem::replace(&mut state.has_chosen, true) {
            return false;
        }
        let chosen = self.whom_minions_attack(index);
        let other = chosen.map(|it| self.units[it].id());
        let other = other.filter(|other| *other != target);
        if let Some(other) = other {
            self.units[index].doing = Doing::Attack(other);
        }
        other.is_some()
    }

    /// Notes whether and when a minion looks around before its shot leaves, see [`LOOKS_BEFORE_SHOT`].
    fn may_look_again(&mut self, index: usize) {
        if self.units[index].minion.as_ref().is_none_or(|it| it.is_pet) {
            return;
        }
        let left = self.units[index]
            .swing
            .map(|swing| swing.lands.saturating_sub(self.now));
        let looks = left.filter(|_| self.comes_true(LOOKS_BEFORE_SHOT));
        let at = looks.map(|left| self.now + left.mul_f32(self.dice.roll()));
        if let Some(state) = &mut self.units[index].minion {
            state.looks_at = at;
        }
    }

    /// Breaks off an attack that has just begun, if it likes another foe better now.
    fn looks_before_shot(&mut self, index: usize) {
        let now = self.now;
        let state = self.units[index].minion.as_mut();
        if state
            .and_then(|it| it.looks_at.take_if(|at| *at <= now))
            .is_none()
        {
            return;
        }
        let Some(swing) = self.units[index].swing else {
            return;
        };
        let chosen = self.whom_minions_attack(index);
        let other = chosen.map(|it| self.units[it].id());
        if let Some(other) = other.filter(|other| *other != swing.target) {
            self.stop_attack(index);
            let unit = &mut self.units[index];
            (unit.doing, unit.next_hit) = (Doing::Attack(other), now);
            if let Some(state) = &mut unit.minion {
                state.has_chosen = true;
            }
        }
    }

    /// Attacks foes near it, and else follows its master.
    // https://wiki.guildwars.com/wiki/Minion. While the party fought and stood still, minions without a target ran towards the nearest foe in nearly
    // all of 3,400 samples at 1,000 to 2,400 from it
    fn minion_decision(&mut self, index: usize) {
        let unit = &self.units[index];
        let Some(state) = &unit.minion else {
            return;
        };
        let (side, is_pet) = (unit.side, state.is_pet);
        let lost = unit.aim.filter(|id| {
            let last = self.find(*id);
            !is_pet && last.is_none_or(|it| !self.units[it].is_up())
        });
        if lost.is_some() {
            let unit = &mut self.units[index];
            unit.breaks_off_attack();
            (unit.aim, unit.doing) = (None, Doing::Nothing);
            unit.leg = None;
            let (least, most) = match self.whom_minions_attack(index) {
                Some(_) => MINIONS_LOOK_AROUND,
                None => MINIONS_GO_BACK,
            };
            // It chooses only when it sets out: the wounds that foes have a second after the death tell more about whom recorded ones took
            self.units[index].aim = None;
            let at = self.now + least + (most - least).mul_f32(self.dice.roll());
            let foe = lost.and_then(|id| self.find(id));
            let at = match foe {
                Some(foe) => *self.units[foe].left_at.get_or_insert(at),
                None => at,
            };
            self.units[index].next_hit = at;
        }
        self.looks_before_shot(index);
        let unit = &self.units[index];
        if !is_pet && unit.doing == Doing::Nothing && unit.next_hit > self.now {
            return;
        }
        let Some(state) = &unit.minion else {
            return;
        };
        let master = self.find(state.master).filter(|it| self.units[*it].is_up());
        if master.is_none() && !state.is_pet && !side.is_free() {
            self.free(index);
            return;
        }
        let master = master.filter(|_| !side.is_free());
        let looks_further = side.is_hostile();
        let is_against = |other: &Unit| {
            let is_foe = other.can_be_hurt() && side.is_against(other.side);
            is_foe && (looks_further || other.is_foe() || other.is_made_by_foe())
        };
        let is_close = |foe: &Unit, far: f32| is_against(foe) && foe.distance_to(unit) <= far;
        let same = match unit.doing {
            Doing::Attack(id) => Some(id),
            _ => None,
        };
        let known = same.filter(|id| {
            let foe = self.find(*id);
            foe.is_some_and(|foe| is_close(&self.units[foe], range::SPIRIT))
        });
        // It makes up its mind between two attacks, see `minion_turns`, and not on the way
        let is_on_it = known.filter(|id| {
            let foe = self.find(*id);
            !is_pet
                || unit.next_hit > self.now
                || foe.is_some_and(|foe| {
                    let reach = self.reach_to(index, foe, unit.reach);
                    !is_close(&self.units[foe], reach)
                })
        });
        // https://wiki.guildwars.com/wiki/Pet: it attacks the target of its master
        let of_master = master.filter(|_| state.is_pet).and_then(|it| {
            let (Doing::Attack(id) | Doing::Use(_, id)) = self.units[it].doing else {
                return None;
            };
            let foe = self.find(id)?;
            is_close(&self.units[foe], range::exact::SPIRIT).then_some(id)
        });
        let target = match is_on_it.or(of_master) {
            Some(id) => Some(id),
            None => {
                let chosen = self.whom_minions_attack(index);
                if chosen.is_some() && !is_pet {
                    let turns = MINION_TURNS_WITHIN.mul_f32(self.dice.roll());
                    let unit = &mut self.units[index];
                    unit.next_hit = unit.next_hit.max(self.now + turns);
                    // The part of recorded minions that turned away is of those who had attacked the last foe
                    if let Some(state) = &mut unit.minion {
                        state.has_chosen = true;
                    }
                }
                chosen.map(|foe| self.units[foe].id())
            }
        };
        let doing = match (target, master) {
            (Some(id), _) => Doing::Attack(id),
            (None, Some(master)) => self.follow_master(index, master),
            (None, None) => Doing::Nothing,
        };
        self.does(index, doing);
        let unit = self.units.quietly(index);
        if target.is_none() {
            unit.leg = None;
        } else {
            if let Some(state) = &mut unit.minion {
                state.follows = None;
            }
        }
    }

    fn foe_decision(&mut self, index: usize) {
        self.give_up(index);
        if !self.units[index].is_awake_foe() {
            self.units[index].doing = Doing::Nothing;
            self.units[index].opening = Some(Opening::default());
            return;
        }
        if let Some(place) = self.units[index].called_to {
            if !self.units[index].is_busy(self.now) {
                self.units[index].doing = Doing::Walk(place);
            }
            return;
        }
        if self.units[index].fighter.is_some() {
            self.stops_on_its_way(index);
            let doing = match self.flight(index).or_else(|| self.runs_away(index)) {
                Some(away) => away,
                None => self.foe_by_rules(index),
            };
            if doing.aims_at() != self.units[index].doing.aims_at() {
                self.units.quietly(index).leg = None;
            }
            self.does(index, doing);
            if !matches!(doing, Doing::Attack(_) | Doing::Use(..)) {
                self.units.quietly(index).walks_on = None;
            }
            return;
        }
        if let Some(away) = self.runs_away(index) {
            self.units[index].doing = away;
            return;
        }
        let own = &self.units[index];
        let nearest = self.nearest_to(index, |unit| is_followed(unit) && own.fights(unit));
        self.units[index].doing = match nearest {
            Some((_, id, _)) => Doing::Attack(id),
            None => Doing::Nothing,
        };
    }

    /// What a foe does that flees now, see `Foe::flees_below`.
    fn runs_away(&self, index: usize) -> Option<Doing> {
        let own = &self.units[index];
        let flees =
            matches!(&own.role, Role::Foe { kind, .. } if own.health_part() < kind.flees_below);
        if !flees {
            return None;
        }
        let nearest = self.nearest_to(index, |unit| is_followed(unit) && own.fights(unit));
        let at = own.agent.position;
        Some(nearest.map_or(Doing::Nothing, |(_, _, from)| {
            let angle = math::atan2(at.y - from.y, at.x - from.x);
            Doing::Walk(at.towards(angle, 500.0))
        }))
    }

    /// It does what it can do from where it is, and else goes on.
    // https://wiki.guildwars.com/wiki/Eternal_Grove: the Siege Turtles go to small hills and fire from there. In a recording they stood for
    // each shot on their way, and went on after it
    fn fights_on_its_way(&mut self, index: usize) {
        self.units[index].called_to = None;
        let before = self.units[index].doing;
        self.foe_decision(index);
        let unit = &self.units[index];
        let aim = unit.doing.aims_at().and_then(|id| self.find(id));
        let attacks_in_vain = matches!(unit.doing, Doing::Attack(_))
            && aim.is_none_or(|it| self.units[it].distance_to(unit) > unit.reach);
        if unit.is_busy(self.now) || unit.doing != Doing::Nothing && !attacks_in_vain {
            return;
        }
        match before {
            Doing::Walk(_) => self.units[index].doing = before,
            _ => {
                self.units[index].doing = Doing::Nothing;
                self.patrol(index);
            }
        }
    }

    /// See [`STOPS`].
    fn stops_on_its_way(&mut self, index: usize) {
        let unit = &self.units[index];
        let is_on_its_way = unit.reach <= NEAR
            && unit.agent.is_moving()
            && unit.rests_until <= self.now
            && matches!(unit.doing, Doing::Attack(_) | Doing::Use(..));
        let (often, least, more) = STOPS;
        if is_on_its_way && self.comes_true(often * THINK.as_secs_f32()) {
            let part = (1.0 - self.dice.roll()).max(f32::EPSILON);
            self.units[index].rests_until = self.now + least + more.mul_f32(-math::ln(part));
        }
    }

    /// A foe forgets those camps of which nobody is near any more, and all of them out of sight of the party: nothing goes on there,
    /// see [`Self::wake_foes`]. But one that has heard of a fight goes there first, from however far away it was called.
    fn give_up(&mut self, index: usize) {
        let own = &self.units[index];
        // A Siege Turtle shoots further than that
        let range = match own.keeps_to_its_way() {
            true => GIVE_UP_RANGE.max(own.reach_from_here()),
            false => GIVE_UP_RANGE,
        };
        let is_near =
            |unit: &Unit| is_followed(unit) && own.fights(unit) && own.distance_to(unit) <= range;
        let is_in_sight = self.is_in_sight_of_party(own);
        let left = match is_in_sight {
            true => {
                let near = self.units.near(own.agent.position, range);
                let near = near.map(|(_, unit)| unit).filter(|unit| is_near(unit));
                near.fold(0, |all, unit| unit.side.and(all))
            }
            false => 0,
        };
        if let Some(place) = own.called_to {
            let is_there = place.distance_to(own.agent.position) <= range::ADJACENT;
            if left == 0 && is_in_sight && !is_there {
                return;
            }
            self.units[index].called_to = None;
        }
        if !self.units[index].fights_already(left) {
            self.units[index].fights_only(left);
        }
    }

    pub(super) fn is_in_sight_of_party(&self, unit: &Unit) -> bool {
        let mut party = self.units.party();
        party.any(|it| it.distance_to(unit) <= range::COMPASS)
    }

    fn hero_decision(&mut self, index: usize, flag: Option<Position>) -> Doing {
        self.lets_go_of_enchantments(index);
        let player = &self.units[0];
        let has_rules = self.units[index].fighter.is_some();
        let is_on_leg = self.is_on_leg(index);
        if is_on_leg && matches!(self.units[index].doing, Doing::Use(..)) {
            return self.units[index].doing;
        }
        if has_rules
            && flag.is_none()
            && player.is_up()
            && player.distance_to(&self.units[index]) > GUARDED
        {
            if self.units[index].is_busy(self.now) {
                return self.units[index].doing;
            }
            return self.on_its_way(index, flag);
        }
        let goes_back = has_rules && flag.is_none() && !is_on_leg && self.goes_back(index);
        let goes_on = has_rules && (is_on_leg || self.goes_on_attacking(index));
        let skill = if !has_rules {
            None
        } else if self.units[index].is_busy(self.now) {
            self.shouts_after_skill(index);
            return self.units[index].doing;
        } else if goes_back {
            return self.on_its_way(index, flag);
        } else if let Some(skill) = self.begins_before_it_is_there(index, flag) {
            return skill;
        } else {
            let aim = self.target_of_hero(index, flag);
            // It only thinks of attacking right after a skill, and not in the middle of an attack
            let hero = &self.units[index];
            let is_after_skill = hero.used_skill_last || hero.lost_foe;
            let can_attack = aim.is_some() && is_after_skill && !hero.cannot_attack();
            let overlooks = match self.has_healing_ready(index) {
                true => {
                    let lowest = self.lowest_health_around(index);
                    let mut steps = HEALERS_OVERLOOK.iter();
                    steps
                        .find(|it| lowest < it.0)
                        .map_or(OVERLOOKS_SKILLS, |it| it.1)
                }
                false => match self.missing_spirits(index) {
                    0 => OVERLOOKS_SKILLS,
                    missing => RITUALISTS_OVERLOOK[missing.min(RITUALISTS_OVERLOOK.len()) - 1],
                },
            };
            let overlooks = match self.could_get_energy(index) {
                true => overlooks * OVERLOOKS_ENERGY,
                false => overlooks,
            };
            let last = self.units[index].fought_at;
            let overlooks = match last.is_none_or(|at| at + COMBAT_ENDS_AFTER < self.now) {
                true if self.is_in_combat() => overlooks * OVERLOOKS_AT_FIRST.1,
                true => overlooks * OVERLOOKS_AT_FIRST.0,
                false => overlooks,
            };
            let only = if goes_on {
                Only::Interrupting
            } else if can_attack && self.comes_true(overlooks) {
                match self.comes_true(REMEMBERS_USUAL_SKILLS) {
                    true => Only::Usual,
                    false => Only::Interrupting,
                }
            } else {
                Only::All
            };
            self.wish_of_hero(index, aim, only, flag)
        };
        skill.unwrap_or_else(|| {
            if goes_on {
                return self.units[index].doing;
            }
            let doing = self.simple_decision(index, flag);
            if has_rules && matches!(doing, Doing::Attack(_)) {
                // Like foes, it makes up its mind at any time in the next attack
                let part = MAKES_UP_MIND * self.dice.roll();
                let unit = &mut self.units[index];
                let when = unit.attack_time().mul_f32(part);
                unit.attacks_until = unit.next_hit.max(self.now) + when;
            }
            doing
        })
    }

    /// Whoever follows the player goes to its place first if it reaches the foe from there, and goes on with it while the player still walks
    /// towards the foe. In recordings of twenty maps 7% of the heroes that began with a foe within 5 s after a stop of the player were more
    /// than 130 nearer to it than the player. When they went straight to the foe it was 16%.
    ///
    /// Whoever has set out for a foe goes straight there. In the same recordings half of 251 such heroes walked 300 or more, and rested 115
    /// nearer to a foe that was 1,200 to 1,300 from a standing player.
    fn goes_to_its_place_first(&self, index: usize, flag: Option<Position>, doing: Doing) -> Doing {
        let (hero, player) = (&self.units[index], &self.units[0]);
        let walks = |unit: &Unit| unit.agent.velocity != (0.0, 0.0);
        let (id, range) = match doing {
            Doing::Attack(id) => (id, hero.reach),
            Doing::Use(slot, id) => (id, hero.range_for(&hero.skills[slot].skill, id)),
            _ => return doing,
        };
        let follows = walks(hero) && matches!(hero.doing, Doing::Walk(_));
        if hero.fighter.is_none() || !follows || flag.is_some() || !player.is_up() {
            return doing;
        }
        let Some(target) = self.find(id).map(|it| &self.units[it]) else {
            return doing;
        };
        let (far, of_player) = (target.distance_to(hero), target.distance_to(player));
        if target.is_party() || range <= range::NEARBY || far <= range {
            return doing;
        }
        let place = self.place_of_hero(index);
        let will_be = place.distance_to(target.agent.position) <= range;
        match will_be || walks(player) && far > of_player {
            true => Doing::Walk(place),
            false => doing,
        }
    }

    /// Whoever stood or walked begins in the beat of all heroes, see [`BEAT`].
    fn waits_for_beat(&mut self, index: usize, doing: Doing) -> Doing {
        let hero = &self.units[index];
        let was_free = matches!(hero.doing, Doing::Nothing | Doing::Walk(_));
        let is_just_free = self.now.saturating_sub(hero.free_at) < THINK;
        let begins = matches!(doing, Doing::Attack(_) | Doing::Use(..));
        // https://wiki.guildwars.com/wiki/Hero_behavior: heroes have no reaction time when they interrupt
        let interrupts = match doing {
            Doing::Use(slot, _) => hero.waits_to_interrupt(&hero.skills[slot].skill),
            _ => false,
        };
        if hero.fighter.is_none() || !was_free || is_just_free || interrupts {
            self.units.quietly(index).plan = None;
            return doing;
        }
        if !self.now.as_millis().is_multiple_of(BEAT.as_millis()) {
            if !begins {
                return doing;
            }
            let hero = self.units.quietly(index);
            hero.plan.get_or_insert(doing);
            return hero.doing;
        }
        // Whether it attacks does not go by chance, so what it decides now counts
        let plan = self.units.quietly(index).plan.take().filter(|_| !begins);
        let still_can = |plan: &Doing| matches!(plan, Doing::Use(_, id) if self.find(*id).is_some_and(|it| self.units[it].is_up()));
        plan.filter(still_can).unwrap_or(doing)
    }

    /// What a hero begins without a foe in its own reach, once the party fights: see [`Only::OnItsWay`].
    fn begins_before_it_is_there(&mut self, index: usize, flag: Option<Position>) -> Option<Doing> {
        let aim = self.target_of_hero(index, flag)?;
        // It does not count yet that the player walks to a foe
        if self.expects_foe(index) || !self.has_somebody_fought() {
            return None;
        }
        let (before, after) = SHOUTS_BEFORE_IT_IS_THERE;
        let often = if self.is_in_combat() { after } else { before };
        if self.comes_true(often * THINK.as_secs_f32()) {
            self.shouts(index, Some(aim), flag);
        }
        self.wish_of_hero(index, Some(aim), Only::OnItsWay, flag)
    }

    /// Whether the party or a foe has attacked somebody or begun to use a skill on somebody within [`SAME_FIGHT`].
    fn has_somebody_fought(&self) -> bool {
        let fought = |unit: &Unit| unit.fought_at.is_some_and(|at| at + SAME_FIGHT > self.now);
        let mut foes = self.units.with(Mark::AwakeFoe);
        self.units.party().any(fought) || foes.any(|(_, unit)| unit.is_awake_foe() && fought(unit))
    }

    pub(super) fn is_in_combat(&self) -> bool {
        self.combat
            .is_some_and(|last| last + COMBAT_ENDS_AFTER >= self.now)
    }

    /// When the first hero begins with a foe, the whole party is in combat. Those who have no foe in their own reach yet begin some skills
    /// for themselves in the same moment, however far away they are: in recordings of twenty maps 92 of 98 such skills within a quarter of
    /// a second of it came within 25 ms. Heroes use Recuperation "as soon as combat has been entered":
    /// <https://wiki.guildwars.com/wiki/Recuperation>.
    pub(super) fn enters_combat(&mut self) {
        let began = |unit: &Unit| {
            matches!(unit.role, Role::Hero { .. }) && unit.fought_at == Some(self.now)
        };
        if !self.units[..self.party_size()].iter().any(began) {
            return;
        }
        let was_in_combat = self.is_in_combat();
        self.combat = Some(self.now);
        if was_in_combat {
            return;
        }
        // They decide at the same time, so several of them can use the same shout
        let mut wishes = Vec::new();
        let player_walked = self.player_walks.is_some_and(|it| self.now < it.1 + BEAT);
        let stops = match player_walked {
            true => STOPS_ENTERING_COMBAT.0,
            false => STOPS_ENTERING_COMBAT.1,
        };
        for index in 1..self.party_size() {
            let hero = &self.units[index];
            let Role::Hero { flag } = hero.role else {
                continue;
            };
            let flag = flag.or(self.party_flag);
            if hero.fighter.is_none() || !hero.is_up() {
                continue;
            }
            if self.has_foe_in_reach(index) {
                let walks = hero.agent.velocity != (0.0, 0.0);
                if walks && flag.is_none() && self.comes_true(stops) {
                    let hero = &mut self.units[index];
                    (hero.comes_back, hero.leg, hero.doing) = (false, None, Doing::Nothing);
                    let doing = self.hero_decision(index, flag);
                    let is_near = |id: AgentId, range: f32| {
                        let target = self.find(id).map(|it| &self.units[it]);
                        target.is_some_and(|it| it.distance_to(&self.units[index]) <= range)
                    };
                    // It sets out for a foe out of reach only later
                    let can = match doing {
                        Doing::Attack(id) => is_near(id, self.units[index].reach),
                        Doing::Use(slot, id) => {
                            let skill = &self.units[index].skills[slot].skill;
                            skill.aim == Aim::Own || is_near(id, skill.range)
                        }
                        _ => false,
                    };
                    wishes.push((index, if can { doing } else { Doing::Nothing }));
                }
                continue;
            }
            if hero.is_busy(self.now) || self.expects_foe(index) {
                continue;
            }
            let aim = self.target_of_hero(index, flag);
            if aim.is_none() {
                continue;
            }
            if self.comes_true(SHOUTS_ENTERING_COMBAT) {
                let shout = self.wish_of_hero(index, aim, Only::AtOnce, flag);
                wishes.extend(shout.map(|shout| (index, shout)));
            }
            let skill = self.wish_of_hero(index, aim, Only::EntersCombat, flag);
            wishes.extend(skill.map(|skill| (index, skill)));
        }
        for (index, wish) in wishes {
            match wish {
                Doing::Use(slot, _) if self.units[index].skills[slot].skill.is_instant() => {
                    let own = self.units[index].id();
                    self.use_at_once(index, slot, own);
                }
                _ => {
                    self.does(index, wish);
                    self.act(index);
                }
            }
        }
    }

    /// What a hero does on its way to the player: without a foe it still heals, raises and renews.
    fn on_its_way(&mut self, index: usize, flag: Option<Position>) -> Doing {
        // One at a time, and a shout does not make it stop
        if self.comes_true(SHOUTS_ON_ITS_WAY * THINK.as_secs_f32())
            && !self.shouts(index, None, flag)
            && let Some(skill) = self.wish_of_hero(index, None, Only::WithoutCasting, flag)
        {
            return skill;
        }
        if let Some(skill) = self.begins_before_it_is_there(index, flag) {
            return skill;
        }
        let back = Doing::Walk(self.place_of_hero(index));
        if self.expects_foe(index) {
            return back;
        }
        if let Some(skill) = self.wish_of_hero(index, None, Only::Renewing, flag) {
            return skill;
        }
        let hero = &self.units[index];
        let far = self.units[0].distance_to(hero);
        let is_just_free = hero.used_skill_last && self.now.saturating_sub(hero.free_at) < THINK;
        let mut steps = HELPS_ON_ITS_WAY.iter();
        let often = steps.find(|it| far <= it.0).map_or(0.0, |it| it.1);
        let is_needed =
            self.lowest_health_around(index) < BADLY_HURT && self.has_healing_ready(index);
        let often = if is_needed { HELPS_THE_HURT } else { often };
        let mut steps = GOES_ON_WITH_SKILLS.iter();
        let goes_on = steps.find(|it| far <= it.0).map_or(0.0, |it| it.1);
        let goes_on = is_just_free && (far <= GUARDED || self.comes_true(goes_on));
        if !goes_on && !self.comes_true(often * THINK.as_secs_f32()) {
            return back;
        }
        let skill = self.wish_of_hero(index, None, Only::WithoutRenewing, flag);
        skill.unwrap_or(back)
    }

    /// A hero sees some things only after a while, also when it is busy.
    fn look_around(&mut self, index: usize) {
        self.chooses_own_foe(index);
        if self.has_foe_in_reach(index) {
            let (least, most) = SEES_CALM_AFTER;
            let after = least + (most - least).mul_f32(self.dice.roll());
            self.units.quietly(index).last_foe = Some((self.now, self.now + after));
        }
        let second = THINK.as_secs_f32();
        let seldom = self.dice.roll();
        if seldom < NOTICES_HEX * second {
            self.units[index].noticed.hex = self.is_somebody_hexed(index, false);
        }
        if seldom < NOTICES_HEXED_MINION * second {
            self.units[index].noticed.hexed_minion = self.is_somebody_hexed(index, true);
        }
        let often = match self.is_party_in_fight() {
            true => NOTICES_HURT_MINION,
            false => {
                let far = self.units[0].distance_to(&self.units[index]);
                let mut steps = NOTICES_HURT_MINION_AFTER_FIGHTS.iter();
                steps.find(|it| far <= it.0).map_or(0.0, |it| it.1)
            }
        };
        if self.comes_true(often * second) {
            self.units[index].noticed.hurt_minion = self.hurt_minion(index).is_some();
        }
    }

    /// Whether a foe fights the party.
    pub(super) fn is_party_in_fight(&self) -> bool {
        let mut foes = self.units.with(Mark::AwakeFoe);
        foes.any(|(_, unit)| unit.fights_party())
    }

    /// The skill that a hero uses next, on itself or on somebody whom it reaches without going far from the player or from its flag.
    fn wish_of_hero(
        &mut self,
        index: usize,
        aim: Option<usize>,
        only: Only,
        flag: Option<Position>,
    ) -> Option<Doing> {
        let player = &self.units[0];
        let (place, strays) = match flag {
            Some(flag) => (Some(flag), [0.0; 2]),
            None if player.is_up() => {
                let place = player.agent.position;
                (Some(place), [STAYS_NEAR_FOR_ALLIES, STAYS_NEAR])
            }
            None => (None, [0.0; 2]),
        };
        let own = &self.units[index];
        let (id, side, at) = (own.id(), own.side, own.agent.position);
        let too_far = own.too_far.filter(|it| self.now < it.1);
        self.wished_skill(index, aim, only, |unit, range| {
            let is_too_far = too_far.is_some_and(|it| it.0 == unit.id());
            if is_too_far && at.distance_to(unit.agent.position) > range {
                return false;
            }
            // It does not have to go anywhere for itself, or to somebody this near. Recorded heroes far behind the player healed each other
            // as soon as others
            let is_hurt = unit.side == side && unit.is_party() && unit.health_part() < BADLY_HURT;
            if unit.id() == id || is_hurt && at.distance_to(unit.agent.position) <= range {
                return true;
            }
            // Somebody who has to touch its target goes there
            let goes = flag.is_none() && range < range::NEARBY;
            let strays = strays[usize::from(unit.side != side)];
            goes || place
                .is_none_or(|place| place.distance_to(unit.agent.position) <= range + strays)
        })
    }

    /// The part of its health that the most hurt member of the party in earshot has, also this one itself.
    pub(super) fn lowest_health_around(&self, index: usize) -> f32 {
        let own = &self.units[index];
        let members = self.units.party().filter(|it| it.is_up());
        let near = members.filter(|it| it.distance_to(own) <= range::EARSHOT);
        near.map(Unit::health_part).fold(1.0, f32::min)
    }

    /// Whether a hero attacks and thinks of no skill yet but an interrupt. In recordings half of the skills of heroes that broke off an
    /// attack came more than 0.8 s after its beginning, and a tenth in the first 0.2 s.
    fn goes_on_attacking(&self, index: usize) -> bool {
        let hero = &self.units[index];
        let Doing::Attack(target) = hero.doing else {
            return false;
        };
        let target = self.find(target).map(|it| &self.units[it]);
        self.now < hero.attacks_until && target.is_some_and(|it| it.is_up())
    }

    /// Whether a hero that shoots or casts goes back to the player before it does anything else. It can come to that during a skill,
    /// and goes after it.
    fn goes_back(&mut self, index: usize) -> bool {
        let (hero, player) = (&self.units[index], &self.units[0]);
        if !player.is_up() || hero.reach <= range::NEARBY {
            return false;
        }
        let is_foe_there = self.expects_foe(index);
        let player_stands = player.agent.velocity == (0.0, 0.0);
        let away = hero.distance_to(player);
        let chance = if away <= NEAR_ENOUGH {
            0.0
        } else if !is_foe_there {
            GOES_BACK_WITHOUT_FOE
        } else if !player_stands {
            GOES_ALONG
        } else {
            let mut steps = GOES_BACK.iter().rev();
            steps.find(|(from, _)| away > *from).map_or(0.0, |it| it.1)
        };
        // The way can end further away, as at a wall
        let place = self.place_of_hero(index);
        let is_back = hero.agent.position.distance_to(place) <= IN_PLACE;
        let walks = hero.comes_back && !is_back && hero.agent.velocity != (0.0, 0.0);
        let part = THINK.as_secs_f32();
        let still_walks =
            walks && !(is_foe_there && player_stands && self.comes_true(STOPS_FOR_FOE * part));
        let begins = !walks && self.comes_true(chance * part);
        let now = self.now;
        let hero = self.units.quietly(index);
        if hero.is_busy(now) {
            hero.wants_back |= begins;
            return false;
        }
        hero.comes_back = still_walks || begins || std::mem::take(&mut hero.wants_back);
        hero.comes_back
    }

    /// Whether a hero has a foe in its reach, or has not seen yet that the last one is gone. It sees that at once when the player walks
    /// away.
    pub(super) fn expects_foe(&self, index: usize) -> bool {
        let last = self.units[index].last_foe;
        let player_walks = self.units[0].agent.velocity != (0.0, 0.0);
        last.is_some_and(|(at, gone)| self.now < gone && !(player_walks && at < self.now))
    }

    /// Whether a living foe is as close as spells reach.
    fn has_foe_in_reach(&self, index: usize) -> bool {
        let hero = &self.units[index];
        let foes = self.units.with(Mark::LivingFoe).map(|(_, it)| it);
        let mut foes = foes.filter(|it| it.is_foe() && it.is_up());
        foes.any(|it| it.distance_to(hero) <= range::exact::SPELL)
    }

    fn simple_decision(&self, index: usize, flag: Option<Position>) -> Doing {
        let hero = &self.units[index];
        let player = &self.units[0];
        let party = &self.units[..self.party_size()];
        // A flagged hero does not leave its place
        let can_reach = |unit: &Unit, reach: f32| {
            flag.is_none_or(|flag| flag.distance_to(unit.agent.position) <= reach)
        };
        let skill_for = |unit: &Unit, wanted: fn(Effect) -> bool| {
            hero.ready_skill(self.now, wanted)
                .filter(|&slot| can_reach(unit, hero.skills[slot].skill.range))
                .map(|slot| Doing::Use(slot, unit.id()))
        };

        let mut dead = party.iter().filter(|unit| unit.agent.is_dead());
        if let Some(revive) =
            dead.find_map(|unit| skill_for(unit, |effect| effect == Effect::Revive))
        {
            return revive;
        }
        let mut hurt = party
            .iter()
            .filter(|unit| unit.is_up() && unit.health_part() < 0.7);
        if let Some(heal) =
            hurt.find_map(|unit| skill_for(unit, |effect| matches!(effect, Effect::Heal(_))))
        {
            return heal;
        }

        if let Some(target) = self.target_of_hero(index, flag) {
            let target = &self.units[target];
            if let Some(harm) = skill_for(target, |effect| matches!(effect, Effect::Damage(_))) {
                return harm;
            }
            // Whoever fights hand to hand has to go to the foe
            let is_astray = hero.fighter.is_some()
                && hero.reach > range::NEARBY
                && flag.is_none()
                && player.is_up()
                && target.distance_to(player) > hero.reach + STAYS_NEAR;
            if !is_astray && can_reach(target, hero.reach) && !hero.cannot_attack() {
                return Doing::Attack(target.id());
            }
        }

        match flag {
            Some(flag) => Doing::Walk(flag),
            None if player.is_up() => {
                let place = self.place_of_hero(index);
                // With a foe in reach only [`Self::goes_back`] sends it to the player, also with ashes in its hands
                let stays = hero.fighter.is_some() && self.expects_foe(index);
                if !stays && hero.agent.position.distance_to(place) > IN_PLACE {
                    Doing::Walk(place)
                } else {
                    Doing::Nothing
                }
            }
            None => Doing::Nothing,
        }
    }

    /// Where a hero goes when it has nothing to do.
    fn place_of_hero(&self, index: usize) -> Position {
        let seen = self.units[index].led.map(|(_, place)| place);
        seen.unwrap_or_else(|| self.beside_player(index))
    }

    /// Keeps in mind for how long the player has walked.
    fn watch_player_walk(&mut self) {
        let Some(player) = self.units.first() else {
            return;
        };
        let now = self.now;
        if player.agent.velocity != (0.0, 0.0) {
            let since = self.player_walks.map_or(now, |(since, _)| since);
            self.player_walks = Some((since, now));
        } else {
            self.player_walks
                .take_if(|(_, last)| now.saturating_sub(*last) >= SHORT_STOP);
        }
    }

    /// Where a hero stands beside the player, or walks to while the player walks. If a wall is between, it goes to the place of the player:
    /// in recordings up to five heroes stood there at once, and the places of all of them were behind a wall.
    fn beside_player(&self, index: usize) -> Position {
        let ((cos, sin), _) = self.units[0].heading();
        let player = &self.units[0].agent;
        let walked = self.player_walks.map(|(since, last)| last - since);
        let (ahead, left) = if walked.is_some_and(|walked| walked >= LEAVE_FORMATION_AFTER) {
            ON_LONG_WAYS
        } else {
            PLACES[self.turn_in_formation(index) % PLACES.len()]
        };
        let place = Position::new(
            player.position.x + ahead * cos - left * sin,
            player.position.y + ahead * sin + left * cos,
        );
        if self.on_this_side(0, place).distance_to(place) < 1.0 {
            place
        } else {
            player.position
        }
    }

    /// How many other heroes take a place before this one. Those who attack or use a skill take none: in recordings the others stood closer
    /// together then.
    fn turn_in_formation(&self, index: usize) -> usize {
        let heroes = 1..self.party_size();
        let rank = |hero: usize| {
            let number = hero.saturating_sub(1);
            let first: &[usize] = match heroes.len() {
                5 => &FIRST_OF_FIVE,
                7 => &FIRST_OF_SEVEN,
                _ => &[],
            };
            first.iter().position(|&it| it == number).unwrap_or(number)
        };
        let takes_place = |hero: usize| {
            let unit = &self.units[hero];
            unit.is_up() && matches!(unit.doing, Doing::Nothing | Doing::Walk(_))
        };
        let own = rank(index);
        let others = heroes.clone().filter(|&hero| hero != index);
        others
            .filter(|&hero| takes_place(hero) && rank(hero) < own)
            .count()
    }

    /// The place itself, or the last point before the wall that is between it and somebody. The way around the wall can be long.
    fn on_this_side(&self, of: usize, place: Position) -> Position {
        let agent = &self.units[of].agent;
        let ground = self.here().and_then(|map| map.ground.as_ref());
        let last = ground.and_then(|ground| {
            let footing = self.footing.filter(|_| of == 0);
            let piece = footing.or_else(|| self.units[of].way.as_ref().map(|way| way.piece));
            let known = piece.filter(|&piece| ground.is_on(piece, agent.position));
            let known = known.map(|piece| Place {
                at: agent.position,
                piece,
            });
            let start = known.or_else(|| ground.nearest(agent.position, Some(agent.plane)))?;
            Some(ground.straight_towards(start, place).at)
        });
        last.unwrap_or(place)
    }

    /// The first place in the rows behind this master that none of its minions has. Each one keeps its place until it goes for a foe.
    fn free_place_of_minions(&self, master: usize) -> usize {
        let id = self.units[master].id();
        let all = self.units.iter().filter(|unit| unit.is_up());
        let of_same = all.filter_map(|unit| unit.minion.as_ref().filter(|it| it.master == id));
        let taken: Vec<_> = of_same
            .filter_map(|it| it.follows.map(|it| it.number))
            .collect();
        (0..=taken.len())
            .find(|number| !taken.contains(number))
            .unwrap_or_default()
    }

    /// Where the place with this number is now.
    fn place_of_minion(&self, number: usize, master: usize) -> Position {
        let leader = &self.units[master];
        let (at, ((cos, sin), _)) = (leader.agent.position, leader.heading());
        let row = number / ROW_OF_MINIONS.len() + 1;
        let left = ROW_OF_MINIONS[number % ROW_OF_MINIONS.len()];
        let behind = row as f32 * BETWEEN_ROWS;
        let place = Position::new(
            at.x - behind * cos - left * sin,
            at.y - behind * sin + left * cos,
        );
        self.on_this_side(master, place)
    }

    fn is_on_leg(&self, index: usize) -> bool {
        self.units[index].leg.is_some_and(|until| self.now < until)
    }

    /// A hero that has just decided walks on if it is not close enough yet.
    fn begins_leg(&mut self, index: usize) {
        let hero = &self.units[index];
        if hero.leg.is_none() || self.is_on_leg(index) {
            return;
        }
        let target = match hero.doing {
            Doing::Attack(id) | Doing::Use(_, id) => self.find(id),
            _ => None,
        };
        let is_near = target.map(|target| {
            let (range, enough) = match hero.doing {
                Doing::Use(slot, id) => {
                    let skill = &hero.skills[slot].skill;
                    let range = match skill.kind {
                        SkillKind::Attack => self.reach_to(index, target, skill.range),
                        _ => hero.range_for(skill, id),
                    };
                    (range, range - LEG_ENDS_WITHIN)
                }
                _ => {
                    let reach = self.reach_to(index, target, hero.reach);
                    (reach, reach)
                }
            };
            let enough = enough.max(range.min(HAND_TO_HAND));
            hero.distance_to(&self.units[target]) <= enough
        });
        let goes_on = is_near.is_some_and(|is_near| !is_near || self.comes_true(GOES_ON_IN_RANGE));
        self.units[index].leg = goes_on.then(|| self.now + self.time_of_leg(index));
    }

    /// How long a minion walks to a foe before it looks again, and how far beside the foe it walks to.
    fn leg_to_foe(&mut self, index: usize, foe: usize) -> (Duration, (f32, f32)) {
        let known = self.units[foe].far_from;
        let from = match known.filter(|(until, _)| *until > self.now) {
            Some((_, from)) => from,
            None => {
                let (least, more) = FAR_FOR_MINIONS;
                let from = least + more * math::powf(self.dice.roll(), 1.5);
                self.units[foe].far_from = Some((self.now + THINK_SO_FOR, from));
                from
            }
        };
        if self.units[index].distance_to(&self.units[foe]) <= from {
            return (LEG_TO_FOE, (0.0, 0.0));
        }
        (LONG_LEG_TO_FOE, self.point_beside(foe))
    }

    fn time_of_leg(&mut self, index: usize) -> Duration {
        if index == 0 {
            return LEG_OF_PLAYER;
        }
        let attacks = matches!(self.units[index].doing, Doing::Attack(_));
        match attacks && self.comes_true(LONG_LEG_FOR_ATTACK) {
            true => 2 * LEG_OF_HERO,
            false => LEG_OF_HERO,
        }
    }

    /// The player, heroes and minions walk in legs, see [`LEG_OF_PLAYER`], [`LEG_OF_HERO`] and [`LEG_TO_FOE`]. Returns whether somebody
    /// is there.
    fn walk_leg(&mut self, index: usize, target: usize, range: f32) -> bool {
        let is_minion = self.units[index].minion.is_some();
        let is_over = self.units[index].leg.is_some_and(|until| until <= self.now);
        // Heroes decide first, see [`Self::begins_leg`]
        if is_over && !self.units[index].is_hero() {
            self.units[index].leg = None;
            if is_minion && self.looks_for_another(index) {
                return false;
            }
        }
        let unit = &self.units[index];
        if unit.leg.is_none() {
            if unit.distance_to(&self.units[target]) <= range {
                return true;
            }
            let (time, beside) = if is_minion {
                self.leg_to_foe(index, target)
            } else {
                (self.time_of_leg(index), (0.0, 0.0))
            };
            let unit = &mut self.units[index];
            (unit.leg, unit.goes_beside) = (Some(self.now + time), beside);
        }
        let to = self.units[target].agent.position;
        let (x, y) = self.units[index].goes_beside;
        let to = Position::new(to.x + x, to.y + y);
        let from = self.units[index].agent.position;
        let is_beside = self.walk(index, to, range.min(HAND_TO_HAND));
        // Somebody can be in the way, but it is near enough
        let stands = from == self.units[index].agent.position;
        let is_there = is_beside || stands && from.distance_to(to) <= range;
        if is_there {
            self.units[index].leg = None;
        }
        is_there
    }

    /// Foes walk on for a moment when the target is in range, and up to it if they fight hand to hand.
    fn comes_closer(&mut self, index: usize, target: usize, range: f32) -> f32 {
        if self.units[index].fighter.is_none() || self.units[index].stands_still() {
            return range;
        }
        let away = self.units[index].distance_to(&self.units[target]);
        let unit = &self.units[index];
        if unit.is_foe() && unit.minion.is_none() && range > NEAR {
            return self.walks_in_pieces(index, away, range);
        }
        if away > range && self.units[index].walks_on.is_none() {
            let time = WALKS_ON.mul_f32(self.dice.roll());
            self.units[index].walks_on = Some(time.as_secs_f32() * self.units[index].speed_now());
        }
        match self.units[index].walks_on {
            Some(more) => (range - more).max(range.min(HAND_TO_HAND)),
            None => range,
        }
    }

    /// How near a foe goes to somebody this far away, whom it does something to from this range. Within a piece it does not stop.
    fn walks_in_pieces(&mut self, index: usize, away: f32, range: f32) -> f32 {
        let unit = &mut self.units[index];
        let speed = unit.speed_now();
        let left = match unit.walks_on {
            Some(left) => left - speed * TICK.as_secs_f32(),
            None => 0.0,
        };
        if left > 0.0 {
            unit.walks_on = Some(left);
            return range.min(HAND_TO_HAND);
        }
        let piece = speed * PIECE_OF_FOES.as_secs_f32();
        let at = unit.agent.position;
        let corner = unit.way.as_ref().and_then(Way::next_corner);
        let corner = corner.filter(|corner| corner.distance_to(at) <= piece);
        if away <= range && (corner.is_none() || unit.walks_on.is_none()) {
            return range;
        }
        unit.stops_at = corner;
        // To the corner it takes as many steps as it needs, and the last one is shorter
        unit.walks_on = Some(corner.map_or(left + piece, |corner| corner.distance_to(at)));
        range.min(HAND_TO_HAND)
    }

    /// The point beside its target that a foe who fights hand to hand walks to from far away, see [`FAR_FOR_FOES`]. It goes to the target
    /// itself as soon as it is as near as that point.
    fn beside_far_target(&mut self, index: usize, target: usize, range: f32) -> Option<Position> {
        let unit = &self.units[index];
        if !unit.is_foe() || unit.fighter.is_none() || unit.stands_still() || range > NEAR {
            return None;
        }
        let away = unit.distance_to(&self.units[target]);
        let is_on_leg = self.is_on_leg(index);
        let enough = match is_on_leg {
            true => LONG_LEG_GOES_PAST,
            false => FAR_FOR_FOES,
        };
        if away <= enough {
            self.units.quietly(index).leg = None;
            return None;
        }
        if !is_on_leg {
            let (least, more) = FOE_GOES_BESIDE_FOR;
            let part = (1.0 - self.dice.roll()).max(f32::EPSILON);
            let beside = self.point_beside(target);
            let unit = &mut self.units[index];
            unit.leg = Some(self.now + least + more.mul_f32(-math::ln(part)));
            unit.goes_beside = beside;
        }
        let to = self.units[target].agent.position;
        let (x, y) = self.units[index].goes_beside;
        Some(Position::new(to.x + x, to.y + y))
    }

    /// How far some point that is [`LONG_LEG_GOES_PAST`] from somebody is beside it.
    fn point_beside(&mut self, target: usize) -> (f32, f32) {
        let at = self.units[target].agent.position;
        let there = at.towards(self.dice.roll() * TAU, LONG_LEG_GOES_PAST);
        let there = self.on_this_side(target, there);
        (there.x - at.x, there.y - at.y)
    }

    /// Walks to where it can do something to the target from, and returns whether it is there.
    fn walk_into_range(&mut self, index: usize, target: usize, range: f32) -> bool {
        let unit = &self.units[index];
        let in_legs = index == 0 || unit.is_hero() || unit.minion.is_some();
        let is_there = if in_legs && unit.fighter.is_some() && !unit.stands_still() {
            self.walk_leg(index, target, range)
        } else if let Some(beside) = self.beside_far_target(index, target, range) {
            self.walk(index, beside, 0.0);
            false
        } else {
            let closer = self.comes_closer(index, target, range);
            let to = self.units[target].agent.position;
            let from = self.units[index].agent.position;
            self.walk(index, to, closer) || {
                // Somebody is in the way, but it is near enough
                let stands = from == self.units[index].agent.position;
                stands && closer < range && from.distance_to(to) <= range
            }
        };
        if is_there && self.stands_beside(index, target, range) {
            return false;
        }
        if is_there {
            self.units.quietly(index).walks_on = None;
        } else if self.leaves_player(index, target, range) {
            let unit = &self.units[target];
            self.units[index].too_far = Some((unit.id(), self.now + LEAVES_ALONE));
            self.units[index].walks_on = None;
            self.units[index].leg = None;
            self.units[index].doing = Doing::Nothing;
        }
        is_there
    }

    /// See [`STANDS_BESIDE`].
    fn stands_beside(&mut self, index: usize, target: usize, range: f32) -> bool {
        let unit = &self.units[index];
        if !unit.is_foe() || unit.fighter.is_none() || unit.reach.max(range) > NEAR {
            return false;
        }
        if unit.rests_until > self.now {
            return true;
        }
        let was_there = unit.walks_on.is_none();
        let is_new = unit.attacked != Some(self.units[target].id());
        let (often, least, more) = STANDS_BESIDE;
        if was_there || !is_new || self.dice.roll() >= often {
            return false;
        }
        let until = self.now + least + more.mul_f32(self.dice.roll());
        let unit = &mut self.units[index];
        (unit.rests_until, unit.walks_on) = (until, None);
        true
    }

    /// Whether a hero would leave the player on its way to somebody: one who is near in a straight line can stand behind a wall or on
    /// another level. In Wajjun Bazaar such a way was 24,000 long.
    fn leaves_player(&self, index: usize, target: usize, range: f32) -> bool {
        let (hero, player) = (&self.units[index], &self.units[0]);
        let Role::Hero { flag } = hero.role else {
            return false;
        };
        if hero.fighter.is_none() || flag.or(self.party_flag).is_some() || !player.is_up() {
            return false;
        }
        let to = self.units[target].agent.position;
        let way = hero.way.as_ref();
        // It can still be the way to where it wanted to go before
        let Some(way) = way.filter(|it| it.to.distance_to(to) <= GOAL_MOVED) else {
            return false;
        };
        let mut before = way
            .points
            .iter()
            .take_while(|it| it.at.distance_to(to) > range);
        way.points.is_empty() || before.any(|it| it.at.distance_to(player.agent.position) > GUARDED)
    }

    /// The foe that a hero fights.
    fn target_of_hero(&self, index: usize, flag: Option<Position>) -> Option<usize> {
        let hero = &self.units[index];
        let player = &self.units[0];
        let can_reach = |unit: &Unit, reach: f32| {
            flag.is_none_or(|flag| flag.distance_to(unit.agent.position) <= reach)
        };
        let is_free = hero.all_given().any(|it| it == Gives::OnOwnInitiative);
        let center = if player.is_up() && !is_free && !self.guards_flag(index) {
            player
        } else {
            hero
        };
        let too_far = hero.too_far.filter(|it| self.now < it.1);
        // It leaves spirits alone when the player walks somewhere else, to a place or an item: 2.8% of 564 recorded attacks then were on
        // one, and 17% without this
        let fights = matches!(player.doing, Doing::Attack(_) | Doing::Use(..));
        let goes_on = hero.fighter.is_some() && player.agent.velocity != (0.0, 0.0) && !fights;
        let is_near = |unit: &Unit| {
            (unit.is_foe() || unit.is_made_by_foe() && !(goes_on && unit.spirit.is_some()))
                && unit.is_up()
                && unit.distance_to(center) <= HERO_RANGE
                && too_far
                    .is_none_or(|it| it.0 != unit.id() || unit.distance_to(hero) <= hero.reach)
                && can_reach(unit, hero.reach.max(range::exact::SPELL))
        };
        // After 1,483 recorded skills of the player on itself or an ally heroes still attacked its last foe in 97% of the cases
        let known = self.foes_of_player().chain(hero.own_foe);
        let target = known
            .filter_map(|id| self.find(id))
            .find(|&foe| is_near(&self.units[foe]));
        // One with rules chooses for itself, see [`Self::chooses_own_foe`]
        target.or_else(|| {
            let is_one = |unit: &Unit| unit.has_joined_fight() && is_near(unit);
            let nearest = self.nearest_to(index, is_one);
            nearest.and_then(|(_, id, _)| self.find(id))
        })
    }

    /// Whom heroes take for the target of the player, the first of these that lives: the one that it attacked last, that of the last skill
    /// that it began, the called one, and whom it is about to attack.
    ///
    /// <https://wiki.guildwars.com/wiki/Priority_target> says that they "switch targets if a new priority target is called if already
    /// engaged". Recorded ones did not: bots call each new target before they do anything to it. But after a skill of the player on another
    /// foe than it had attacked 24 of 1,418 attacks of heroes were on that one, as long as the attacked one lived. After its death 604 of
    /// 728 were on the foe of the last skill, and 64 on the next foe of the player, with which it had not begun yet.
    fn foes_of_player(&self) -> impl Iterator<Item = AgentId> {
        let player = &self.units[0];
        let of_skill = player.skill_aim.map(|(id, _)| id);
        let all = [self.followed, of_skill, self.called, player.aim];
        all.into_iter().flatten()
    }

    /// <https://wiki.guildwars.com/wiki/Hero>: heroes guard the area near a flag or the player. Whoever has its flag far away from the player
    /// fights there on its own, as <https://wiki.guildwars.com/wiki/Eternal_Grove> advises for the gates.
    fn guards_flag(&self, index: usize) -> bool {
        let Role::Hero { flag } = self.units[index].role else {
            return false;
        };
        let player = self.units[0].agent.position;
        let flag = flag.or(self.party_flag);
        flag.is_some_and(|flag| flag.distance_to(player) > GUARDED)
    }

    /// While the player has no living foe, heroes choose one of those that fight, and keep it until the player has a new one. Whoever guards
    /// a flag far away only follows the player if it has that foe near itself.
    fn chooses_own_foe(&mut self, index: usize) {
        let hero = &self.units[index];
        let guards_flag = self.guards_flag(index);
        let follows = |id: AgentId| {
            let foe = self.find(id).map(|it| &self.units[it]);
            foe.is_some_and(|it| it.is_up() && !(guards_flag && it.distance_to(hero) > GUARDED))
        };
        if self.foes_of_player().any(follows) {
            self.units.quietly(index).own_foe = None;
            return;
        }
        let player = if guards_flag { hero } else { &self.units[0] };
        let can_be = |foe: &Unit| {
            let comes_near = guards_flag && foe.distance_to(hero) <= range::EARSHOT;
            foe.is_foe()
                && foe.is_up()
                && (foe.has_joined_fight() || comes_near)
                && foe.distance_to(player) <= HERO_RANGE
                && foe.distance_to(hero) <= GUARDED
        };
        let has_one = hero.own_foe.and_then(|id| self.find(id));
        if has_one.is_some_and(|it| can_be(&self.units[it])) {
            return;
        }
        let heroes = self.units.party().filter(|it| it.is_hero());
        let of_others = heroes.filter(|it| it.id() != hero.id());
        let of_others: Vec<_> = of_others.filter_map(|it| it.own_foe).collect();
        let foes = self.units.with(Mark::LivingFoe).map(|(_, foe)| foe);
        let foes: Vec<_> = foes.filter(|it| can_be(it)).collect();
        let nearest = foes
            .iter()
            .map(|it| it.distance_to(player))
            .fold(f32::MAX, f32::min);
        let worth = |foe: &Unit| {
            let of_nearest = if foe.distance_to(player) <= nearest {
                OWN_FOE_IS_NEAREST
            } else {
                1.0
            };
            let of_other = if of_others.contains(&foe.id()) {
                OWN_FOE_OF_ANOTHER
            } else {
                1.0
            };
            let target = foe.aim.and_then(|id| self.find(id));
            let fights_hero = target.is_some_and(|it| self.units[it].is_hero());
            let of_fighting = if fights_hero {
                OWN_FOE_FIGHTS_HERO
            } else {
                1.0
            };
            of_nearest
                * of_other
                * of_fighting
                * math::powf(OWN_FOE_IS_HURT, 1.0 - foe.health_part())
        };
        let foes = foes.into_iter().map(|foe| (foe.id(), worth(foe)));
        let foes: Vec<_> = foes.collect();
        let mut left = self.dice.roll() * foes.iter().map(|it| it.1).sum::<f32>();
        let chosen = foes.iter().find(|(_, worth)| {
            left -= worth;
            left < 0.0
        });
        self.units.quietly(index).own_foe = chosen.or(foes.last()).map(|it| it.0);
    }

    /// An attack whose target dies before it is let go is over, and the next one can begin at once. In 362 recorded cases the player did so in
    /// 91% while the last hit had come in the first quarter of its attack, 0.3 s before the half, and in 4% of the others. A hero needs a moment
    /// until it does anything else.
    fn looks_up(&mut self, index: usize, foe: AgentId) -> bool {
        let foe = self.find(foe).map(|it| &self.units[it]);
        let is_up = foe.is_some_and(Unit::is_up);
        let fell_at = foe.and_then(|foe| foe.fell_at).unwrap_or(self.now);
        let (least, most) = HEROES_LOOK_UP;
        let unit = &self.units[index];
        if is_up || !unit.is_party() || unit.fighter.is_none() {
            return false;
        }
        let unit = &mut self.units[index];
        unit.doing = Doing::Nothing;
        let dies_at = fell_at + FALL_TIME;
        if unit.swing.take_if(|it| it.lands > dies_at).is_some() {
            unit.next_hit = dies_at;
        }
        unit.attack_ends = unit.attack_ends.min(dies_at);
        if unit.is_hero() {
            let until = fell_at + least + (most - least).mul_f32(self.dice.roll());
            unit.free_at = nearest_thought(until.max(self.now));
            unit.lost_foe = true;
        }
        true
    }

    /// The foe of the player, for a hero that is about to begin another attack on somebody else. In the first 0.2 s after the player had
    /// attacked somebody new, 96% of 94 recorded attacks of heroes went there too.
    fn turns_with_player(&mut self, index: usize) -> Option<AgentId> {
        let hero = &self.units[index];
        let Role::Hero { flag } = hero.role else {
            return None;
        };
        if hero.fighter.is_none() || hero.next_hit > self.now {
            return None;
        }
        let target = self.target_of_hero(index, flag)?;
        let reach = self.reach_to(index, target, hero.reach);
        if hero.distance_to(&self.units[target]) > reach {
            return None;
        }
        let id = self.units[target].id();
        self.does(index, Doing::Attack(id));
        Some(id)
    }

    /// The nearest such unit: how far, which, and where.
    fn nearest_to(
        &self,
        index: usize,
        which: impl Fn(&Unit) -> bool,
    ) -> Option<(f32, AgentId, Position)> {
        let from = &self.units[index];
        self.units
            .iter()
            .filter(|unit| which(unit))
            .map(|unit| (from.distance_to(unit), unit.id(), unit.agent.position))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Health and energy come back, for the time between two thoughts.
    fn recover(&mut self, index: usize) {
        if self.units[index].fighter.is_some() {
            self.recover_by_rules(index, CALM_TIME);
            return;
        }
        let now = self.now;
        let seconds = THINK.as_secs_f32();
        let unit = &mut self.units[index];
        let most = unit.max_health as f32;
        let healed = match &unit.role {
            Role::Foe { kind, .. } => kind.heals,
            _ if unit.hurt_at.is_none_or(|at| now - at >= CALM_TIME) => most * 0.05,
            _ => 0.0,
        };
        unit.health = most.min(unit.health + healed * seconds);
        // Four arrows of energy, a third of a point each
        unit.energy = (unit.max_energy as f32).min(unit.energy + 4.0 / 3.0 * seconds);
    }

    /// Everybody goes on with what they are doing.
    pub(super) fn act_all(&mut self) {
        let now = self.now;
        self.units.prepare_strides();
        let end = self.units.len();
        let mut from = 0;
        while let Some(index) = self.units.next_act(from, end, now, LOOKS) {
            from = index + 1;
            self.act(index);
        }
    }

    fn act(&mut self, index: usize) {
        let was_moving = self.units.halts(index);
        self.go_on(index);
        self.units.has_acted(index, was_moving);
        if index > 0
            && let Some(unit) = self.units.get(index)
            && let Doing::Walk(to) = unit.doing
            && unit.is_moving()
        {
            self.may_go_straight_on(index, to);
        }
    }

    fn go_on(&mut self, index: usize) {
        let now = self.now;
        let unit = &self.units[index];
        if !unit.is_up() {
            return;
        }
        if let Some(cast) = unit.cast {
            let at = self.find(cast.target).filter(|&it| self.units[it].is_up());
            let at = at.map_or(cast.at, |it| self.units[it].agent.position);
            let cast = Cast { at, ..cast };
            self.units.quietly(index).cast = Some(cast);
            if cast.done_at <= now {
                self.finish_cast(index, cast);
            }
            return;
        }
        if unit.free_at > now {
            return;
        }
        match unit.doing {
            Doing::Nothing => {}
            Doing::Walk(to) => {
                if self.walk(index, to, 1.0) || self.is_at_the_end(index) {
                    let on = if index == 0 { self.runs_past(to) } else { None };
                    self.units[index].doing = on.map_or(Doing::Nothing, Doing::Walk);
                }
            }
            Doing::Attack(id) => {
                if self.looks_up(index, id) {
                    return;
                }
                let id = self.turns_with_player(index).unwrap_or(id);
                let Some(target) = self.find(id).filter(|&target| self.units[target].is_up())
                else {
                    self.units[index].doing = Doing::Nothing;
                    return;
                };
                let unit = &self.units[index];
                let (reach, damage) = (unit.reach, unit.damage);
                let reach = self.reach_to(index, target, reach);
                if self.walk_into_range(index, target, reach) && self.units[index].next_hit <= now {
                    if self.minion_turns(index, id) {
                        return;
                    }
                    if let Some(state) = &mut self.units[index].minion {
                        state.has_chosen = false;
                    }
                    if self.units[index].fighter.is_some() {
                        self.swing(index, target);
                        self.may_look_again(index);
                        return;
                    }
                    self.units[index].next_hit = now + ATTACK_TIME;
                    self.units[index].agent.attack_time = ATTACK_TIME.as_secs_f32();
                    self.units[index].agent.attack_factor = 1.0;
                    self.units[index].gain_adrenaline(self.now);
                    self.hurt(target, index, damage);
                }
            }
            Doing::Use(slot, id) => {
                if self.attacks_between_skills(index) {
                    return;
                }
                let target = self.find(id).filter(|&target| {
                    let unit = &self.units[index];
                    unit.is_ready(slot, now) && self.works(index, &unit.skills[slot].skill, target)
                });
                let Some(target) = target else {
                    self.units[index].doing = Doing::Nothing;
                    return;
                };
                let skill = &self.units[index].skills[slot].skill;
                let reach = match skill.kind {
                    SkillKind::Attack => self.reach_to(index, target, skill.range),
                    _ => self.units[index].range_for(skill, id),
                };
                if self.walk_into_range(index, target, reach) && !self.waits_for_blow(index, slot) {
                    self.begin_cast(index, slot, id);
                }
            }
            Doing::TalkTo(id) => {
                let Some(npc) = self.find(id) else {
                    return;
                };
                if self.walk(index, self.units[npc].agent.position, TALK_RANGE) {
                    self.units[index].doing = Doing::Nothing;
                    self.talking_to = Some(id);
                    self.open_dialog(npc);
                    self.goals.talks_to(&self.units[npc]);
                    self.minds_player(npc);
                    self.happened(Happened::DialogOpened(id));
                }
            }
            Doing::Follow(id) => {
                if let Some(other) = self.find(id) {
                    self.walk(index, self.units[other].agent.position, FOLLOW_RANGE);
                }
            }
            Doing::PickUp(id) | Doing::GoTo(id) => {
                let doing = self.units[index].doing;
                let Some(object) = self.find(id) else {
                    self.units[index].doing = Doing::Nothing;
                    return;
                };
                let (at, range) = match doing {
                    Doing::PickUp(_) => (self.units[object].agent.position, PICK_UP_RANGE),
                    _ => (self.units[object].agent.position, TALK_RANGE),
                };
                let from = self.units[index].agent.position;
                let is_there = self.walk(index, at, range);
                let can_reach_it = matches!(doing, Doing::PickUp(_))
                    && self.is_blocked
                    && self.units[index].agent.position == from
                    && from.distance_to(at) <= PICKS_UP_FROM;
                if is_there || can_reach_it {
                    self.units[index].doing = Doing::Nothing;
                    match doing {
                        Doing::PickUp(_) => {
                            self.units[index].doing = Doing::BendDown(id, self.now + PICKS_UP);
                        }
                        _ => {
                            self.in_front_of = Some(id);
                            self.use_in_front();
                        }
                    }
                }
            }
            Doing::BendDown(id, until) => {
                if until <= self.now {
                    self.units[index].doing = Doing::Nothing;
                    self.pick_up(id);
                }
            }
        }
    }

    /// Whether an attack skill has to wait until the last attack is over, because that has landed already.
    // https://wiki.guildwars.com/wiki/Attack_speed: attacks hit halfway through, and "the second half of that duration can be bypassed by
    // activating an attack skill with an activation time". Of 2,005 attack skills that recorded foes used after an attack 34% began in the
    // first 40% of its time, 17% in the next 40%, and 34% around its end
    pub(super) fn waits_for_blow(&self, index: usize, slot: usize) -> bool {
        let unit = &self.units[index];
        let skill = &unit.skills[slot].skill;
        skill.kind == SkillKind::Attack
            && skill.data.activation.is_zero()
            && unit.fighter.is_some()
            && unit.swing.is_none()
            && !unit.used_skill_last
            && unit.next_hit > self.now
    }

    /// After a skill the player goes on attacking by itself, also when the next skill has been sent already. That one then stops the attack
    /// before it does anything.
    fn attacks_between_skills(&mut self, index: usize) -> bool {
        let unit = &self.units[index];
        let is_just_free = unit.used_skill_last && self.now < unit.free_at + TICK;
        if !matches!(unit.role, Role::Player) || unit.fighter.is_none() || !is_just_free {
            return false;
        }
        let Some(last) = unit.last_used.map(|slot| &unit.skills[slot].skill) else {
            return false;
        };
        let next = self.next_foe.filter(|_| last.kind != SkillKind::Ritual);
        let Some(target) = next.and_then(|id| self.reaches_with_weapon(index, id)) else {
            return false;
        };
        let (part, delay) = STOPS_ATTACK;
        if self.dice.roll() >= part {
            return false;
        }
        self.swing(index, target);
        self.attacked = Some(self.units[target].id());
        let unit = &mut self.units[index];
        unit.free_at = self.now + delay;
        unit.next_hit = unit.free_at;
        true
    }

    /// The place of somebody whom it can attack without a step.
    fn reaches_with_weapon(&self, index: usize, id: AgentId) -> Option<usize> {
        let unit = &self.units[index];
        let target = self.find(id).filter(|&it| self.units[it].can_be_hurt())?;
        let reach = self.reach_to(index, target, unit.reach);
        (unit.distance_to(&self.units[target]) <= reach).then_some(target)
    }

    /// The foe that the player goes on attacking after a skill: the one that it attacked before, also if the skill was for somebody else. In
    /// recordings 209 of 210 attacks after a skill on somebody else went there while that one lived, and began right after the skill. If it
    /// had died during the skill, no attack began before the next command. Without one before it is the target of the skill.
    fn foe_after_skill(&self, cast: Cast, is_for_foe: bool) -> Option<AgentId> {
        let last = self.attacked.and_then(|id| self.find(id));
        let last = last.map(|it| &self.units[it]);
        match last.filter(|it| it.is_foe()) {
            Some(last) if last.is_up() => Some(last.id()),
            Some(last) if last.fell_at.is_some_and(|at| at >= cast.begun_at) => None,
            _ if is_for_foe => Some(cast.target),
            _ => self.units[0].aim,
        }
    }

    /// Whether the one that a skill is for has died. The skill then fails, but only at its usual end: 824 recorded ones of the player, heroes
    /// and foes stopped within 0.03 s of it, up to 1.3 s after the last hit. In recordings 616 of 8,704 skills on foes ended like
    /// that, and none of them had to recharge. No recorded skill on an ally was finished after its death either.
    /// https://wiki.guildwars.com/wiki/Fail
    fn has_lost_target(&self, index: usize, cast: Cast) -> bool {
        let unit = &self.units[index];
        let skill = unit.skills.get(cast.slot).map(|slot| &*slot.skill);
        let needs_it = |skill: &SimSkill| {
            matches!(skill.aim, Aim::Foe | Aim::Ally | Aim::OtherAlly)
                && !skill.deeds.is_empty()
                && !skill.is_for_place
        };
        unit.fighter.is_some()
            && skill.is_some_and(needs_it)
            && self
                .find(cast.target)
                .is_none_or(|it| !self.units[it].is_up())
    }

    /// The skill does nothing. What it cost is lost, but it does not have to recharge, and nobody has to wait after it.
    // https://wiki.guildwars.com/wiki/Fail
    pub(super) fn fail(&mut self, index: usize, cast: Cast) {
        let now = self.now;
        let unit = &mut self.units[index];
        unit.stop_cast();
        if unit.doing == Doing::Use(cast.slot, cast.target) {
            unit.doing = Doing::Nothing;
        }
        let is_foe = unit.is_foe();
        let by = unit.id();
        if unit.is_hero() && unit.fighter.is_some() {
            let wait = HEROES_REST_AFTER_FAILING.mul_f32(self.dice.roll());
            unit.free_at = nearest_thought(now + wait);
        }
        if index == 0 && unit.fighter.is_some() && unit.doing == Doing::Nothing {
            // It goes on with the foe that it attacked before, if the skill was for another one
            let last = self.attacked.and_then(|id| self.find(id));
            if let Some(last) = last.filter(|&it| self.units[it].is_foe() && self.units[it].is_up())
            {
                self.units[0].doing = Doing::Attack(self.units[last].id());
            }
        }
        let Some(slot) = self.units[index].skills.get_mut(cast.slot) else {
            return;
        };
        let skill = slot.skill.data.id;
        if is_foe {
            slot.ready_at = slot.ready_at.max(now + FOES_TRY_AGAIN);
            self.units[index].free_at = now + PAUSE.mul_f32(self.dice.roll());
        }
        self.happened(Happened::SkillFailed {
            by,
            skill,
            target: cast.target,
        });
    }

    /// Whether something on it lets the skill fail that it uses now.
    fn makes_it_fail(&mut self, index: usize, cast: Cast) -> bool {
        let slot = self.units[index].skills.get(cast.slot);
        let is_spell = slot.is_some_and(|slot| slot.skill.kind.is_spell());
        let target = self.find(cast.target).filter(|_| is_spell);
        target.is_some_and(|target| self.fails_spell(index, target))
    }

    pub(super) fn begin_cast(&mut self, index: usize, slot: usize, target: AgentId) {
        let halves = self.units[index].skills[slot].skill.halves.0;
        let is_half = self.happens(halves);
        let on = self.find(target).map(|it| &self.units[it]);
        let on_place = on.map(|it| it.agent.position);
        let usual = self.units[index].activation_on(&self.units[index].skills[slot].skill, on);
        let unit = &mut self.units[index];
        let cost = unit.cost_of(slot);
        let used = &unit.skills[slot].skill;
        let used_kind = used.kind;
        let skill = &used.data;
        let time = if let Some(time) = unit.strikes_after(used) {
            time
        } else if skill.activation.is_zero() && skill.weapon != 0 {
            unit.attack_time()
        } else if is_half {
            unit.half_activation_of(used).min(usual)
        } else {
            usual
        };
        // An attack that has not landed yet is lost, but not by a shout or a stance. In recordings 62% of the attacks of heroes landed
        // during which they used one, and 41% of the others
        if !time.is_zero() {
            (unit.swing, unit.attack_ends) = (None, Duration::ZERO);
        }
        // Recorded times are the exact ones, such as 0.6 s
        let time = ms((time.as_secs_f64() * 1_000.0).round() as u64);
        let cast = Cast {
            slot,
            target,
            at: on_place.unwrap_or(unit.agent.position),
            begun_at: self.now,
            done_at: self.now + time,
        };
        let id = skill.id;
        unit.energy -= cost as f32;
        unit.was_attacking = unit.is_attacking_again(self.now);
        (unit.last_cost, unit.last_used) = (cost, Some(slot));
        unit.overcast += unit.overcast_of(slot) as f32;
        unit.skills[slot].adrenaline = 0;
        if unit.fighter.is_some() && unit.skills[slot].skill.data.adrenaline > 0 {
            // The others lose a strike: https://wiki.guildwars.com/wiki/Adrenaline
            for other in &mut unit.skills {
                other.adrenaline = other.adrenaline.saturating_sub(25);
            }
        }
        unit.used_skill_last = true;
        if used_kind.is_heard() {
            unit.shouted_at = Some(self.now);
        }
        if unit.is_foe() {
            // Also after one that is stopped
            unit.attacks_until = self.now + ROUND_OF_FOES;
        }
        if unit.is_awake_foe() {
            unit.opening = None;
        }
        unit.lost_foe = false;
        let used = &unit.skills[slot].skill;
        let (aim, kind) = (used.aim, used.kind);
        if aim == Aim::Foe {
            if kind != SkillKind::Attack {
                unit.skill_aim = Some((target, self.now));
                unit.goes_for(target, self.now);
            }
            // https://wiki.guildwars.com/wiki/Health_regeneration: all but shouts end what comes back by itself, and spells and signets do that
            // for the target too, also if they are stopped later
            let is_shout = kind.is_heard();
            let is_aimed = kind.is_spell() || kind == SkillKind::Signet;
            unit.fought_at = Some(self.now);
            if !is_shout {
                unit.stir(self.now);
            }
            if is_aimed
                && let Some(on) = self.find(target)
                && self.are_foes(index, on)
            {
                self.units[on].stirred_at = Some(self.now);
            }
        }
        self.turns_after(index, slot, target);
        self.forget_noticed(index, slot, target);
        let unit = &mut self.units[index];
        unit.agent.skill = Some(id);
        unit.agent.model_state = Agent::STATES_CASTING[0];
        unit.cast = Some(cast);
        let exposed = unit.skills[slot].skill.exposed;
        let by = unit.id();
        self.happened(Happened::SkillBegun {
            by,
            skill: id,
            target,
        });
        self.happened(Happened::Paid {
            by,
            skill: id,
            energy: cost,
        });
        // Of 913 recorded failures of spells, 617 came at once. In the others the hex came during the spell
        if self.makes_it_fail(index, cast) {
            self.fail(index, cast);
            return;
        }
        if exposed != 0 {
            self.expose(index, id, exposed, time);
        }
        let unit = &self.units[index];
        if unit.fighter.is_some() && unit.skills[slot].skill.kind == SkillKind::Attack {
            self.begins_attack(index);
            // Something has stopped it
            if self.units[index].cast.is_none() {
                return;
            }
        }
        if time.is_zero() {
            self.finish_cast(index, cast);
        }
    }

    /// Somebody uses a stance or a shout. What it is doing goes on, also another skill.
    pub(super) fn use_at_once(&mut self, index: usize, slot: usize, target: AgentId) {
        let unit = &self.units[index];
        let (doing, cast, free_at) = (unit.doing, unit.cast, unit.free_at);
        let (skill, state) = (unit.agent.skill, unit.agent.model_state);
        self.begin_cast(index, slot, target);
        let unit = &mut self.units[index];
        (unit.doing, unit.cast, unit.free_at) = (doing, cast, free_at);
        (unit.agent.skill, unit.agent.model_state) = (skill, state);
    }

    /// A shout or a stance does not have to wait for the aftercast of the last skill.
    ///
    /// <https://wiki.guildwars.com/wiki/Shout>: "they can be used during the activation of another skill". Heroes did not do that, but in
    /// recordings half of their shouts after Putrid Bile came 0.2 to 0.4 s after its end, and its aftercast lasts 0.75 s.
    fn shouts_after_skill(&mut self, index: usize) {
        let hero = &self.units[index];
        let is_after_skill = hero.cast.is_none()
            && hero.free_at > self.now
            && hero.used_skill_last
            && !matches!(hero.doing, Doing::Use(..));
        if !is_after_skill {
            return;
        }
        let Role::Hero { flag } = hero.role else {
            return;
        };
        let aim = self.target_of_hero(index, flag);
        self.shouts(index, aim, flag);
    }

    /// A hero uses a shout or a stance, if it has one to use, and goes on with what it does. Whether it had one.
    fn shouts(&mut self, index: usize, aim: Option<usize>, flag: Option<Position>) -> bool {
        let wish = self.wish_of_hero(index, aim, Only::AtOnce, flag);
        let Some(Doing::Use(slot, _)) = wish else {
            return false;
        };
        let own = self.units[index].id();
        self.use_at_once(index, slot, own);
        true
    }

    /// After a skill of a foe: when it looks for the next one, and when it attacks again.
    fn goes_on_as_foe(&mut self, index: usize, cast: Cast, is_attack: bool) {
        let unit = &self.units[index];
        let is_first = usize::from(!unit.was_attacking);
        let looks_at_once = match (is_attack, unit.was_attacking) {
            (true, _) if unit.reach <= NEAR => LOOKS_AFTER_ATTACK_SKILL[is_first].1,
            (true, _) => LOOKS_AFTER_ATTACK_SKILL[is_first].0,
            (false, false) => IS_AHEAD_OF_ROUND,
            (false, true) => 0.0,
        };
        let looks_at = self.looks_after(&Looked {
            begun_at: cast.begun_at,
            busy: unit.free_at.saturating_sub(cast.begun_at),
            attacks: is_attack || self.units[index].was_attacking,
            looks_at_once,
        });
        let place = (self.dice.roll() * GOES_BACK_LATE.len() as f32) as usize;
        let late = GOES_BACK_LATE[place.min(GOES_BACK_LATE.len() - 1)];
        let is_ahead = self.dice.roll() < LOOKS_BEFORE_NEXT_BLOW;
        let unit = &mut self.units[index];
        unit.attacks_until = looks_at;
        if !is_attack {
            unit.next_hit = unit.next_hit.max(unit.free_at + late);
            if is_ahead && unit.was_attacking && unit.reach <= NEAR {
                let before = unit.next_hit.saturating_sub(THINK);
                unit.attacks_until = looks_at.min(before.max(unit.free_at));
            }
        }
    }

    fn finish_cast(&mut self, index: usize, cast: Cast) {
        if self.has_lost_target(index, cast) || self.makes_it_fail(index, cast) {
            self.fail(index, cast);
            return;
        }
        let now = self.now;
        let halves = self.units[index].skills[cast.slot].skill.halves.1;
        let by_skills = self.units[index].halves_recharge(cast.slot);
        let by_staff = self.units[index].halves_fire_magic(cast.slot);
        let is_half = self.happens(halves) || self.happens(by_skills) || by_staff;
        let unit = &mut self.units[index];
        unit.stop_cast();
        let recharge = unit.recharge_in(cast.slot, if is_half { 0.5 } else { 1.0 });
        let waits = !matches!(unit.role, Role::Player);
        let is_foe = unit.is_foe();
        let has_rules = unit.fighter.is_some();
        let skill = &unit.skills[cast.slot].skill;
        let is_attack = unit.fighter.is_some() && skill.kind == SkillKind::Attack;
        let rest = if is_attack {
            unit.rest_of_attack(skill)
        } else {
            skill.data.aftercast
        };
        let slot = &mut unit.skills[cast.slot];
        // It can have been stolen or disabled in the meantime
        slot.ready_at = slot.ready_at.max(now + recharge);
        unit.free_at = now + rest;
        if is_attack {
            unit.attack_ends = unit.free_at;
        }
        // A shout in between does not end it
        unit.poses_until = unit.poses_until.max(now + slot.skill.pose());
        if index == 0 && has_rules && now > cast.begun_at {
            // The attack that the skill has broken off does not have to end first. With a foe within 900, 82% of 330 recorded Summon Spirits
            // were followed by one at the end of the aftercast
            unit.next_hit = unit.next_hit.min(unit.free_at);
        }
        if is_foe && !has_rules && slot.skill.data.aftercast > Duration::ZERO {
            unit.free_at += PAUSE.mul_f32(self.dice.roll());
        }
        let is_hero = matches!(unit.role, Role::Hero { .. }) && unit.fighter.is_some();
        if is_hero && !is_attack && self.dice.roll() < HEROES_WAIT {
            unit.free_at += WAIT_OF_HEROES.mul_f32(self.dice.roll());
        }
        if is_hero {
            // Heroes only think ten times in a second. The nearest of these moments is as often too early as too late, and with the next
            // one after it they rested 0.05 s longer than recorded
            unit.free_at = nearest_thought(unit.free_at);
        }
        let mut used = SimSkill::clone(&slot.skill);
        if let Some((percent, deeds)) = used.sometimes.take()
            && self.happens(percent)
        {
            used.deeds = deeds;
        }
        let (skill, effect) = (used.data.id, used.effect);
        if is_foe && has_rules {
            self.goes_on_as_foe(index, cast, is_attack);
        }
        if index == 0 && has_rules {
            self.next_foe = self.foe_after_skill(cast, used.aim == Aim::Foe);
        }
        let next_foe = self.next_foe;
        // After a skill for itself or without a target the player goes on attacking too, but does not walk for it
        let goes_on = next_foe
            .filter(|_| used.kind != SkillKind::Ritual && index == 0 && has_rules)
            .filter(|_| next_foe == self.attacked)
            .filter(|&id| self.reaches_with_weapon(index, id).is_some());
        let breaks_chain = has_rules
            && self
                .find(cast.target)
                .is_some_and(|target| self.breaks_chain(index, &used, target));
        let unit = &mut self.units[index];
        // Unless it was told to do something else in the meantime
        if unit.doing == Doing::Use(cast.slot, cast.target) {
            unit.doing = match effect {
                // Foes and heroes decide anew, and perhaps use the next skill without an attack before it
                _ if waits && unit.fighter.is_some() => Doing::Nothing,
                _ if used.aim == Aim::Foe && index == 0 && has_rules => {
                    next_foe.map_or(Doing::Nothing, Doing::Attack)
                }
                Effect::Damage(_) => Doing::Attack(cast.target),
                _ if used.aim == Aim::Foe => Doing::Attack(cast.target),
                _ => goes_on.map_or(Doing::Nothing, Doing::Attack),
            };
        }
        let by = unit.id();
        self.happened(Happened::SkillUsed {
            by,
            skill,
            target: cast.target,
        });
        self.has_used(index, skill);

        if used.sacrifice > 0 && !(used.spared_by_spirit && self.has_spirit_near(index)) {
            self.sacrifice(index, used.sacrifice);
        }
        if breaks_chain && used.kind == SkillKind::Attack {
            // It costs energy, but does not have to recharge
            self.units[index].skills[cast.slot].ready_at = now;
        }
        if breaks_chain || !self.units[index].is_up() {
            return;
        }
        let target = self.find(cast.target);
        self.copy_used(index, cast.slot);
        self.after_skill(index, &used, target);
        self.repeat_heard(index, &used);
        if let Some(time) = used.lasts {
            self.affect(index, skill, time);
        }
        if let Some(kind) = used.summons {
            self.add_spirit(self.units[index].agent.position, kind);
        }
        if used.at_smoke {
            self.shoot_to(index, cast.at, &used);
            return;
        }
        let target = self.find(cast.target);
        if used.is_for_place && !target.is_some_and(|it| self.units[it].is_up()) {
            self.perform_at(index, cast.at, &used);
            return;
        }
        let Some(target) = target.filter(|&target| self.works(index, &used, target)) else {
            return;
        };
        // What flies wakes when it comes down
        if used.aim == Aim::Foe && !self.units[index].is_shot(&used) {
            self.wake(target, index);
        }
        if self.is_kept_off(index, &used, target) || self.touches_nothing(index, &used, target) {
            return;
        }
        if !used.deeds.is_empty() {
            self.perform_or_shoot(index, target, used);
            return;
        }
        let at = self.units[target].agent.position;
        if let Some((gives, needs)) = used.strike {
            let is_blind = self.units[index]
                .effects
                .iter()
                .any(|effect| effect.skill == BLIND);
            let foe = &mut self.units[target];
            let is_blocked = matches!(&foe.role, Role::Foe { kind, .. } if kind.blocks);
            let is_missing = needs.is_some() && foe.agent.last_strike != needs;
            if is_blind || is_blocked || is_missing {
                return;
            }
            foe.agent.last_strike = Some(gives);
        }
        if used.jumps {
            let plane = self.units[target].agent.plane;
            let own = &mut self.units[index].agent;
            (own.position, own.plane) = (at, plane);
            self.find_footing();
        }
        if used.hexes {
            self.units[target].agent.effects |= EFFECT_HEX;
        }
        if used.maintained {
            self.maintain(index, skill, target);
        }
        match effect {
            Effect::Damage(points) if used.around > 0.0 => {
                for other in 0..self.units.len() {
                    let unit = &self.units[other];
                    let is_near = unit.agent.position.distance_to(at) <= used.around;
                    if is_near && fits(effect, unit) {
                        self.hurt(other, index, points);
                    }
                }
            }
            Effect::Nothing => {}
            Effect::Damage(points) => self.hurt(target, index, points),
            Effect::Heal(points) => {
                let unit = &mut self.units[target];
                unit.health = (unit.max_health as f32).min(unit.health + points as f32);
            }
            Effect::Revive => self.revive(target),
        }
    }

    pub(super) fn revive(&mut self, index: usize) {
        let unit = &mut self.units[index];
        unit.fell_at = None;
        (unit.toll.revived_at, unit.toll.has_grace) = (Some(self.now), true);
        // Recorded: only the usual arrows for 5 to 7 s after a resurrection
        unit.stir(self.now);
        unit.agent.effects &= !Agent::EFFECT_DEAD;
        unit.health = unit.max_health as f32 / 2.0;
        unit.energy = (unit.max_energy as f32 / 2.0).min(unit.most_energy());
        unit.get_always();
        let id = unit.id();
        self.happened(Happened::Revived(id));
        self.begin_here(index);
    }

    /// One step towards a point. True if it is not further away than `within`.
    fn walk(&mut self, index: usize, to: Position, within: f32) -> bool {
        let unit = &self.units[index];
        let from = unit.agent.position;
        let left = from.distance_to(to);
        if left <= within {
            return true;
        }
        let is_on_its_way = unit.keeps_to_its_way() && matches!(unit.doing, Doing::Walk(_));
        let stands = unit.stands_still() && !is_on_its_way && !unit.flees();
        if stands || unit.rests_until > self.now {
            return false;
        }
        if index > 0 && self.walk_around(index, to) {
            return false;
        }
        if index == 0 && self.is_player_at_the_end(to) {
            self.player_is_blocked();
            return false;
        }
        if index == 0 && self.is_player_on_its_way(to) && self.walk_player_around(to) {
            return false;
        }
        let unit = &self.units[index];
        let (cos, sin) = ((to.x - from.x) / left, (to.y - from.y) / left);
        let speed = unit.speed_now();
        let step = (speed * TICK.as_secs_f32()).min(left);
        let mut next = Position::new(from.x + step * cos, from.y + step * sin);
        let mut velocity = (speed * cos, speed * sin);
        self.units.quietly(index).agent.rotation = (cos, sin);
        let is_free = |world: &Self, at| {
            index > 0 || world.next_footing(at).is_ok() && !world.is_in_the_way(from, at)
        };
        let beside = self.step_past_bodies(index, next, to, is_free);
        if let Some(beside) = beside.filter(|beside| *beside != next) {
            next = beside;
            let (x, y) = ((next.x - from.x) / step, (next.y - from.y) / step);
            velocity = (speed * x, speed * y);
            self.units[index].agent.rotation = (x, y);
        }
        let mut footing = if index == 0 {
            self.next_footing(next)
        } else {
            Ok(None)
        };
        if footing.is_err()
            && let Some((along, found, part)) =
                self.along_the_wall(from, to, (step * cos, step * sin))
        {
            (next, footing) = (along, Ok(Some(found)));
            velocity = (velocity.0 * part, velocity.1 * part);
        }
        let ground = self.here().and_then(|map| map.ground.as_ref());
        let is_shown = ground.is_some_and(Ground::shows_ways);
        if footing.is_err() && beside.is_some() && is_shown && !self.is_blocked {
            let way = self.look_for_way(index, to);
            self.units[index].way = way.filter(|way| is_short_enough(way, from));
            if self.is_player_on_its_way(to) && self.walk_player_around(to) {
                return false;
            }
        }
        // Along the wall can be somebody too
        let is_stopped = beside.is_none() || self.is_body_in_the_way(index, next);
        if is_stopped && index > 0 {
            return false;
        }
        if footing.is_err() || is_stopped || (index == 0 && self.is_in_the_way(from, next)) {
            self.player_is_blocked();
            return false;
        }
        let agent = &mut self.units.quietly(index).agent;
        agent.position = next;
        agent.velocity = velocity;
        if let Ok(Some((footing, plane))) = footing {
            agent.plane = plane;
            self.footing = Some(footing);
        }
        self.units.has_moved(index);
        if index == 0
            && let Some((_, place)) = &self.block
            && place.distance_to(next) >= range::NEARBY
        {
            self.block = None;
        }
        false
    }

    /// Whether somebody cannot get nearer to the goal.
    fn is_at_the_end(&self, index: usize) -> bool {
        let way = self.units[index].way.as_ref();
        index > 0 && way.is_some_and(|way| way.points.is_empty())
    }

    /// Whether the player is going around a wall to get to this point.
    fn is_player_on_its_way(&self, to: Position) -> bool {
        let way = self.units[0].way.as_ref();
        way.is_some_and(|way| way.to == to && !way.points.is_empty())
    }

    /// A command to walk to a point does not name its plane. Where ground lies below a bridge, the game leads the player to the lower
    /// one, even if that is a long way. The wiki does not know it. In the recording of Arborstone from 2027-01-01 the player stood on the
    /// bridge near 8200, 5800, was sent 1,500 further along it, turned round and walked 6,000 towards the ground below, which is a way
    /// of 10,400. In that of Sunqua Vale it did so at the bridge near -8500, 4400. In that of Gyala Hatchery the point near 9731, -12881
    /// had nothing below, but lay 5 beside the lower ground, and the game took that too.
    pub(super) fn player_goes_to_the_lowest_ground(&mut self, to: Position) {
        if self.is_player_on_its_way(to) {
            return;
        }
        if let Some(way) = self.way_below(to) {
            self.units[0].way = Some(way);
        }
    }

    /// Where the player goes on to from a point that it has reached. `None` if it stops there, as nearly always.
    ///
    /// The bot for The Eternal Grove waited at 7136, 7510 up on the roots of a tree, exactly where two pieces of the ground meet. In the
    /// recording from 2027-01-01 20:53 the player ran through that point ten times out of ten, past it and back again, for minutes. It did
    /// stop at points within a piece of raised ground, as at 4524, -5660 in Minister Cho's Estate. The wiki does not know it.
    fn runs_past(&mut self, to: Position) -> Option<Position> {
        if let Some((point, end)) = self.past.take()
            && end == to
        {
            return Some(point);
        }
        let (plane, (cos, sin)) = (self.units[0].agent.plane, self.units[0].agent.rotation);
        let meets = |ground: &Ground, edge: fn(&Trapezoid) -> f32| {
            ground.find(to, |it| it.plane == plane && edge(it) == to.y)
        };
        let ground = self.here()?.ground.as_ref().filter(|_| plane != 0)?;
        let piece = meets(ground, |it| it.top.y)?;
        meets(ground, |it| it.bottom.y)?;

        let far = (self.dice.roll() * RUNS_PAST.len() as f32) as usize;
        let far = RUNS_PAST.get(far)?;
        let beyond = Position::new(to.x + far * cos, to.y + far * sin);
        let ground = self.here()?.ground.as_ref()?;
        let end = ground.straight_towards(Place { at: to, piece }, beyond).at;
        self.past = Some((to, end));
        Some(end)
    }

    /// Whether a point is on a bridge, without ground below, on which the player does not stand yet, and too far away for the game to find
    /// it, see [`FINDS_A_BRIDGE`].
    fn is_on_a_far_bridge(&self, to: Position) -> bool {
        let player = &self.units[0].agent;
        let Some(ground) = self.here().and_then(|map| map.ground.as_ref()) else {
            return false;
        };
        player.position.distance_to(to) > FINDS_A_BRIDGE
            && ground.find(to, |_| true).is_some()
            && ground
                .find(to, |piece| [0, player.plane].contains(&piece.plane))
                .is_none()
    }

    /// The way of the player to the ground below a bridge, if it does not get there in a straight line.
    fn way_below(&self, to: Position) -> Option<Way> {
        let ground = self.here()?.ground.as_ref()?;
        ground.find(to, |piece| piece.plane != 0)?;
        let around = (0..8_u8).map(|eighth| {
            let angle = f32::from(eighth) * std::f32::consts::FRAC_PI_4;
            to.towards(angle, BESIDE_THE_LOWER)
        });
        let mut close = std::iter::once(to).chain(around);
        let below = close.find(|&at| ground.find(at, |piece| piece.plane == 0).is_some())?;
        let player = &self.units[0].agent;
        let start = ground.nearest(player.position, Some(player.plane))?;
        let end = ground.straight_towards(start, below);
        let is_straight = end.at == below && ground.plane_of(end.piece) == 0;
        if is_straight || !ground.shows_ways() {
            return None;
        }
        self.look_for_way(0, below)
            .filter(|way| !way.points.is_empty() && is_short_enough(way, player.position))
            .map(|way| Way { to, ..way })
    }

    /// Whether the player stands where the ground is nearest to this point, which is off the ground. It gets no nearer then.
    fn is_player_at_the_end(&mut self, to: Position) -> bool {
        let at = self.units[0].agent.position;
        let ends_here = |way: &Way| way.to == to && way.end != to && way.end.distance_to(at) < 1.0;
        if !self.units[0].way.as_ref().is_some_and(ends_here) {
            return false;
        }
        let Some(way) = self.units[0].way.take() else {
            return false;
        };
        let is_late = self.now >= way.looked_at + LOOK_AGAIN;
        // A door can have opened
        self.units[0].way = match is_late {
            true => self
                .look_for_way(0, to)
                .filter(|way| is_short_enough(way, at)),
            false => Some(way),
        };
        self.units[0].way.as_ref().is_some_and(ends_here)
    }

    fn player_is_blocked(&mut self) {
        if !self.is_blocked {
            self.is_blocked = true;
            self.happened(Happened::Blocked(self.units[0].agent.position));
        }
    }

    /// The game client finds ways around walls by itself: <https://wiki.guildwars.com/wiki/Movement_controls>. In the recording of
    /// Wajjun Bazaar the player got stuck once in an hour, and 35 times in a simulated run without it. False if something that
    /// stands there stops the player.
    fn walk_player_around(&mut self, to: Position) -> bool {
        let old = self.units[0].agent.clone();
        if !self.walk_around(0, to) {
            return false;
        }
        let at = self.units[0].agent.position;
        if at == old.position || self.is_in_the_way(old.position, at) {
            self.units[0].agent = old;
            self.units[0].way = None;
            return false;
        }
        self.footing = self.units[0].way.as_ref().map(|way| way.piece);
        self.block
            .take_if(|(_, place)| place.distance_to(at) >= range::NEARBY);
        true
    }

    /// One step of a hero or foe on its way around walls. False if there is no ground here.
    fn walk_around(&mut self, index: usize, to: Position) -> bool {
        let now = self.now;
        let from = self.units[index].agent.position;
        let old = self.units.quietly(index).way.take();
        let old = old.filter(|way| {
            let is_late = now >= way.looked_at + LOOK_AGAIN;
            !is_late || way.leads_on_to(to)
        });
        let Some(mut way) = old.or_else(|| self.look_for_way(index, to)) else {
            return false;
        };
        let speed = self.units[index].speed_now();
        way.speed = speed;
        let mut left = speed * TICK.as_secs_f32();
        let mut at = from;
        let piece = way.piece;
        while left > 0.0
            && let Some(&next) = way.points.front()
        {
            let far = at.distance_to(next.at);
            if far <= left {
                left -= far;
                (at, way.piece) = (next.at, next.piece);
                way.points.pop_front();
                let unit = self.units.quietly(index);
                if unit.walks_on.is_some() && unit.stops_at.take_if(|it| *it == at).is_some() {
                    // The next step decides anew
                    unit.walks_on = Some(0.0);
                    left = 0.0;
                }
                continue;
            }
            let part = left / far;
            let last = at;
            at.x += (next.at.x - at.x) * part;
            at.y += (next.at.y - at.y) * part;
            left = 0.0;
            let ground = self.here().and_then(|map| map.ground.as_ref());
            let next = ground.and_then(|ground| ground.step(way.piece, last, at));
            way.piece = next.unwrap_or(way.piece);
        }
        // Not a point that somebody stands on, unless it is the last one
        let is_beyond = |place: &&Place| place.at.distance_to(from) > 2.0 * TOUCHING;
        let goal = way.points.iter().find(is_beyond).map_or(to, |it| it.at);
        let is_ground = |world: &Self, at| {
            let ground = world.here().and_then(|map| map.ground.as_ref());
            ground.is_none_or(|ground| ground.step(piece, from, at).is_some())
        };
        match self.step_past_bodies(index, at, goal, is_ground) {
            Some(next) if next == at => {}
            beside => {
                way.is_left = true;
                at = beside.unwrap_or(from);
                let ground = self.here().and_then(|map| map.ground.as_ref());
                let next = ground.and_then(|ground| ground.step(piece, from, at));
                way.piece = next.unwrap_or(piece);
            }
        }
        let ground = self.here().and_then(|map| map.ground.as_ref());
        let plane = ground.map(|ground| ground.plane_of(way.piece));
        let agent = &mut self.units.quietly(index).agent;
        agent.plane = plane.unwrap_or(agent.plane);
        agent.position = at;
        let gone = from.distance_to(at);
        if gone > 0.0 {
            let (cos, sin) = ((at.x - from.x) / gone, (at.y - from.y) / gone);
            agent.rotation = (cos, sin);
            agent.velocity = (speed * cos, speed * sin);
        }
        self.units.quietly(index).way = Some(way);
        self.units.has_moved(index);
        true
    }

    /// A point close to this one that somebody can walk to from where it is, and its plane.
    pub(super) fn spot_near(
        &self,
        index: usize,
        to: Position,
        far: f32,
    ) -> Option<(Position, u32)> {
        let ground = self.here()?.ground.as_ref()?;
        let agent = &self.units[index].agent;
        let start = ground.nearest(agent.position, Some(agent.plane))?;
        let end = ground.nearest(to, None)?;
        let is_close = end.at.distance_to(agent.position) <= far;
        ground.way(start, end).filter(|_| is_close)?;
        Some((end.at, ground.plane_of(end.piece)))
    }

    fn look_for_way(&self, index: usize, to: Position) -> Option<Way> {
        let ground = self.here()?.ground.as_ref()?;
        let agent = &self.units[index].agent;
        let start = ground
            .nearest(agent.position, Some(agent.plane))
            .filter(|place| place.at.distance_to(agent.position) <= ON_THE_EDGE)
            .or_else(|| ground.nearest(agent.position, None))?;
        if start.at.distance_to(agent.position) > OFF_THE_GROUND {
            return None;
        }
        // Planes lie over each other: whoever stands there says which one it is, but not if the player only goes to that point
        let mut others = self.units.near(to, 0.0).map(|(_, unit)| &unit.agent);
        let is_just_a_point = index == 0 && matches!(self.units[0].doing, Doing::Walk(_));
        if is_just_a_point && self.is_on_a_far_bridge(to) {
            return None;
        }
        let there = others.find(|other| !is_just_a_point && other.position == to);
        // Where nobody stands, a hero wants to be beside the player, and a minion or somebody who goes along beside whom it follows
        let leader = match (&self.units[index].role, &self.units[index].minion) {
            (Role::Hero { .. }, _) => self.units.first(),
            (
                Role::Summoned {
                    stays: Stays::With(leader, ..),
                    ..
                },
                _,
            ) => self.find(*leader).map(|it| &self.units[it]),
            (_, Some(minion)) => self.find(minion.master).map(|it| &self.units[it]),
            _ => None,
        };
        let known = there.or_else(|| leader.map(|unit| &unit.agent));
        let end = known
            .and_then(|other| ground.nearest(to, Some(other.plane)))
            .filter(|place| ground.is_on(place.piece, to))
            .or_else(|| ground.nearest(to, None))?;
        let mut points = VecDeque::from(ground.way(start, end).unwrap_or_default());
        if start.at != agent.position && !points.is_empty() {
            points.push_front(start);
        }
        Some(Way {
            to,
            end: end.at,
            points,
            piece: start.piece,
            looked_at: self.now,
            is_left: false,
            speed: 0.0,
        })
    }

    /// Where the player gets to when a wall is in the way of a step but does not face it, and how much of the step is left. As in the
    /// recording of Kinya Province, where the player went around the corner at -9200, 2040.
    fn along_the_wall(
        &self,
        from: Position,
        to: Position,
        (x, y): (f32, f32),
    ) -> Option<(Position, (usize, u32), f32)> {
        let most = match self.is_on_a_far_bridge(to) {
            true => MOST_TOWARDS_A_BRIDGE,
            false => f32::INFINITY,
        };
        let mut slides = SLIDES.iter().filter(|degrees| degrees.abs() <= most);
        slides.find_map(|degrees| {
            let (sin, cos) = math::sin_cos(degrees.to_radians());
            let (left, up) = (x * cos - y * sin, x * sin + y * cos);
            let next = Position::new(from.x + left * cos, from.y + up * cos);
            let footing = self.next_footing(next).ok()??;
            Some((next, footing, cos))
        })
    }

    /// The piece of ground, with its plane, on which a step of the player ends. `None` off the ground, an error at a wall.
    fn next_footing(&self, next: Position) -> Result<Option<(usize, u32)>, AtWall> {
        let map = self.here();
        let Some(ground) = map.and_then(|map| map.ground.as_ref()) else {
            return Ok(None);
        };
        let place = match self.footing {
            Some(footing) => {
                let start = self.units[0].agent.position;
                Some(ground.step(footing, start, next).ok_or(AtWall)?)
            }
            None => ground.find(next, |_| true),
        };
        Ok(place.map(|place| (place, ground.plane_of(place))))
    }

    /// Whether an obstacle keeps the player from this step. Walking out of one is always possible.
    fn is_in_the_way(&self, from: Position, next: Position) -> bool {
        let obstacles = self.here().map(|map| &map.obstacles);
        obstacles
            .into_iter()
            .flatten()
            .chain(self.block.iter().map(|(obstacle, _)| obstacle))
            .any(|obstacle| {
                let distance = obstacle.center.distance_to(next);
                distance < obstacle.radius && distance < obstacle.center.distance_to(from)
            })
    }

    /// Whether somebody can use a skill on this one.
    pub(super) fn works(&self, index: usize, skill: &SimSkill, target: usize) -> bool {
        match skill.deeds.is_empty() {
            true => works_on(skill, &self.units[target]),
            false => self.fits_aim(index, skill, target),
        }
    }

    /// The server says something about a fight, if somebody listens.
    pub fn tells(&mut self, id: u32, what: Told) {
        let now = self.now;
        if let Some(fights) = &mut self.fights {
            fights.push((now, id, what));
        }
    }

    fn hurt(&mut self, index: usize, by: usize, points: u32) {
        let now = self.now;
        let attacker = by;
        let by = self.units[by].id();
        let unit = &mut self.units[index];
        if unit.is_immune(Immune::Damage) {
            return;
        }
        if let Some(fights) = &mut self.fights {
            let what = Told::Hit {
                target: unit.id(),
                by,
                part: -(points as f32) / unit.max_health as f32,
            };
            fights.push((now, FightMessage::DAMAGE, what));
        }
        unit.health -= points as f32;
        unit.hurt_at = Some(now);
        unit.stir(now);
        unit.gain_adrenaline(now);
        // Now the game knows it
        unit.agent.max_health = unit.max_health;
        if unit.health <= 0.0 {
            self.fell(index);
        }
        self.wake(index, attacker);
    }

    /// Its health is 0. The dead bit comes a moment later.
    pub(super) fn fell(&mut self, index: usize) {
        let now = self.now;
        if self.units.get(index).is_some_and(|unit| unit.is_deathless) {
            self.units[index].health = 1.0;
            return;
        }
        if let Some(unit) = self.units.get_mut(index).filter(|unit| unit.is_up()) {
            unit.health = 0.0;
            unit.fell_at = Some(now);
            unit.left_at = None;
            unit.leaves_corpse = unit.is_of_flesh();
            let corpses = unit.minion.as_ref().map_or(1, |it| it.corpses);
            unit.more_corpses = corpses.saturating_sub(1);
            unit.toll.dies_free |= unit.is_doomed();
            self.dies(index);
            self.charge_spears(self.units[index].agent.position);
            self.end_at_death(index);
            self.end_hexes_of(index);
            self.mourn(index);
            let unit = &mut self.units[index];
            unit.staying.clear();
            let eaten = std::mem::take(&mut unit.ends_with_death);
            unit.effects.retain(|effect| !eaten.contains(&effect.skill));
            unit.wound = 0.0;
            unit.show_staying();
            unit.stop();
            unit.is_drained_by_death();
        }
    }

    /// Sets the dead bit, and takes away foes that have been dead for long.
    pub(super) fn bury(&mut self) {
        if self.units.is_time(Due::Go, self.now) {
            self.bury_fallen();
        }
        if self.target.is_some_and(|id| self.find(id).is_none()) {
            self.target = None;
        }
    }

    fn bury_fallen(&mut self) {
        let now = self.now;
        let members = self.units.iter().filter(|unit| unit.is_party()).count();
        for index in 0..self.units.len() {
            let unit = &self.units[index];
            if unit.fell_at.is_none_or(|at| now - at < FALL_TIME) || unit.agent.is_dead() {
                continue;
            }
            let unit = &mut self.units[index];
            unit.agent.effects |= Agent::EFFECT_DEAD;
            let id = unit.id();
            let is_first_death = unit.toll.revived_at.is_none() && !unit.has_returned();
            if unit.is_foe() && self.is_vanquish && is_first_death {
                self.killed += 1;
            }
            let (mut drops, may_drop) = match &mut unit.role {
                Role::Foe { kind, .. } => (
                    std::mem::take(&mut kind.drops),
                    std::mem::take(&mut kind.may_drop),
                ),
                _ => Default::default(),
            };
            if !may_drop.is_empty() {
                let shares = match members <= SMALL_PARTY.0 {
                    true => SMALL_PARTY.1,
                    false => members,
                };
                let mut roll = self.dice.roll() * shares as f32;
                let chosen = may_drop.into_iter().find(|(chance, _)| {
                    roll -= chance;
                    roll < 0.0
                });
                drops.extend(chosen.map(|(_, stuff)| stuff));
            }
            if is_first_death && unit.is_foe() {
                drops.extend(self.left_for_quests(index));
            }
            let unit = &self.units[index];
            let at = unit.agent.position;
            let unit_is_boss = matches!(&unit.role, Role::Foe { kind, .. } if kind.boss);
            // SoO.au3: PickUpTorch "again in case of death"
            self.lay_down(index);
            // Revived ones give nothing any more
            if unit_is_boss && is_first_death {
                self.rejoice();
            }
            self.worsen_morale(index);
            self.becomes_ghost(index);
            self.share_experience(index);
            if is_first_death {
                self.earn_faction(index);
            }
            self.end_maintained(|by, buff| by == id || buff.target == id);
            self.happened(Happened::Died(id));
            self.rises_later(index);
            self.returns_later(index);
            self.explode(index);
            self.reap(index);
            let me = self.units[0].id();
            let is_earned = self.is_earned(index);
            for stuff in drops.into_iter().filter(|_| is_earned) {
                self.drop_stuff(at, stuff, Some(me));
            }
        }
        self.units
            .retain(|unit| !unit.agent.is_dead() || !unit.leaves_nothing());
        self.units.retain(|unit| {
            unit.stays_dead() || unit.fell_at.is_none_or(|at| now - at < CORPSE_TIME)
        });
    }
}

/// Whether the player goes this way around walls by itself.
fn is_short_enough(way: &Way, from: Position) -> bool {
    let straight = from.distance_to(way.to);
    way.length_from(from) <= LONGEST_WAY_AROUND.max(LONGER_THAN_STRAIGHT * straight)
}

/// Foes give up without one of these. Minions alone do not keep them.
fn is_followed(unit: &Unit) -> bool {
    unit.is_up() && unit.is_somebody()
}

struct AtWall;

/// Degrees beside its direction in which the player tries to go on at a wall.
const SLIDES: [f32; 10] = [
    15.0, -15.0, 30.0, -30.0, 45.0, -45.0, 60.0, -60.0, 75.0, -75.0,
];
/// On the way to a far bridge. In the recording of The Eternal Grove the player stood still at walls that were 53 to 96 degrees beside its
/// direction.
const MOST_TOWARDS_A_BRIDGE: f32 = 45.0;

/// Whether a skill can be used on the target. One that hurts all around needs no foe.
pub(super) fn works_on(skill: &SimSkill, target: &Unit) -> bool {
    fits(skill.effect, target) || skill.around > 0.0 && target.is_party()
}

/// Whether a skill with this effect works on the target.
fn fits(effect: Effect, target: &Unit) -> bool {
    match effect {
        Effect::Nothing => true,
        Effect::Damage(_) => target.is_foe() && target.is_up(),
        Effect::Heal(_) => target.is_party() && target.is_up(),
        Effect::Revive => target.is_party() && target.agent.is_dead(),
    }
}

/// Heroes stay at different distances, so that they do not all stand in one place.
pub(super) fn follow_distance(hero: usize) -> f32 {
    100.0 + 30.0 * hero as f32
}
