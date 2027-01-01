//! Skills that only one or a few kinds of creatures have, and those about minions without a master, by their names like in
//! [`super::rare_effects`].

use std::time::Duration;

use gw_core::{Profession, SkillId, range};
use gw_record::world::{Effect, Skill};
use gw_sim::fight::{
    Against, Aim, Condition, DamageKind, Deed, Does, Gives, SkillKind, Spirit, Stay, To, When,
    Which, While,
};
use gw_sim::{SimSkill, skills};

use super::effects::{self, Reader, UNTIL_REMOVED};
use super::more_effects::after;

pub const DEVOURER_SIEGE: &str = "Devourer Siege";
pub const THREE_FORGES: &str = "Weapons of Three Forges";
pub const METAMORPHOSIS: &str = "Metamorphosis";
pub const FLAME_CALL: &str = "Flame Call";
/// What Spectral Agony does to somebody with 0 to 5 infused pieces of armor: arrows, health in each second, and how much slower
/// somebody walks, attacks and casts, in percent.
// https://wiki.guildwars.com/wiki/Spectral_Agony
const AGONY: [(u32, u32, u32); 6] = [
    (30, 81, 80),
    (13, 42, 33),
    (9, 29, 23),
    (7, 22, 18),
    (5, 16, 12),
    (3, 9, 7),
];
/// The wiki says 75 feet, and that this is 900.
// https://wiki.guildwars.com/wiki/Scorpion_Wire
const WIRE: u32 = 900;
/// The Siege Turtle Attack of The Eternal Grove, the only one of these skills that was recorded.
pub const TURTLES_OF_THE_GROVE: u32 = 1186;
/// Who is as near as the first number got all of its damage in a recording of 30 shots, and who was further away than the second got none.
/// The wiki only calls it "blast area".
const BLAST_OF_TURTLES: (f32, f32) = (range::exact::AREA, 1_030.0);
/// The one of Gyala Hatchery. Nobody has recorded it, so its blast is taken for as wide as that of the other.
pub const TURTLES_OF_GYALA: u32 = 1188;
/// "250 to the target", and there is none: whoever is so close to the canister. That is the area that the game has for this skill, and that
/// of the other one is where it does all of its damage.
const TARGET_OF_SMOKE: f32 = 156.0;
/// "The knockdown area of the siege attack is huge", https://guildwars.fandom.com/wiki/Gyala_Hatchery_(mission). How huge is a guess, as is
/// the time: where it does all of its damage, and as long as nearly everything that knocks down.
const TOPPLED_BY_SMOKE: (f32, Duration) = (range::exact::AREA, Duration::from_secs(2));
/// In as many rings around it the damage falls.
const RINGS_OF_BLAST: usize = 6;
/// The wiki only has "about spirit range" for how far away they notice others. In the same recording they began to shoot as soon as a
/// Tree Singer was this close. The wiki also says that they do not attack spirits, but two of the 12 shots were for one.
pub const REACH_OF_TURTLES: f32 = 2_920.0;
/// "Takes at least 3 interrupts to stop".
// https://wiki.guildwars.com/wiki/Siege_Turtle_Attack_(The_Eternal_Grove)
pub const STOPS_TURTLES: u32 = 3;
/// Neither the wiki nor the game has a time for it. This is a guess, as long as that of other attacks at a middle rank.
const CRIPPLED_BY_GHOULS: Duration = Duration::from_secs(10);

/// Of those whose target the numbers of the game do not tell exactly.
pub fn aim_of(name: &str) -> Option<Aim> {
    Some(match name {
        "Verata's Gaze" | "Redemption of Purity" => Aim::FoeMinion,
        "Chomp" => Aim::Summoned,
        _ => return None,
    })
}

/// Each ally gets one of these weapon spells, at the rank and for the time of this one.
// https://wiki.guildwars.com/wiki/Weapons_of_Three_Forges
pub fn with_weapons(
    made: SimSkill,
    skill: &Skill,
    weapons: &[(u32, Skill)],
    rank: impl Fn(&str) -> u32,
) -> SimSkill {
    let own = skill.attribute.as_deref().map_or(0, &rank);
    let id = skill.ids.first().copied().unwrap_or_default();
    let Some(numbers) = skills::numbers(SkillId(id)) else {
        return made;
    };
    let seconds = u64::from(skills::at_rank(numbers.duration, own));
    let stays = weapons.iter().filter_map(|(id, weapon)| {
        let read = effects::read(*id, weapon, |_| own, 0.0)?;
        let stay = read.skill.leaves().next()?.clone();
        let stay = stay.lasting(Duration::from_secs(seconds));
        Some(stay.longer(effects::longer_weapons(own)))
    });
    let does = Does::LeavesOneOf(stays.collect());
    let others = To::AlliesAround(range::exact::EARSHOT);
    let deeds = [
        Deed::new(does.clone(), To::Own),
        Deed::new(does, others).against([Against::NoSpirit]),
    ];
    made.does(SkillKind::Weapon, Aim::Own, deeds)
}

fn around(range: f32) -> To {
    To::FoesAround {
        range,
        with_target: true,
        most: None,
    }
}

impl Reader<'_> {
    /// `None` leaves it to the rest, which may know it.
    pub fn of_creatures(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        match (name, what) {
            ("Spectral Agony", "health_regeneration") => {
                let lasts = self.lasts(effect)?;
                let stay = |(pips, points, slower): (u32, u32, u32)| {
                    let loses = Deed::new(Does::LoseHealth(points), To::Holder);
                    Stay::new(lasts)
                        .gives(Gives::HealthPips(-(pips as f32)))
                        .gives(Gives::SlowerMove(slower))
                        .gives(Gives::SlowerAttack(slower))
                        .gives(Gives::SlowerCast(Which::All, slower))
                        .on(When::EachSecond, loses)
                };
                let stays = AGONY.into_iter().map(stay).collect();
                self.does_now(Does::LeavesByInfusion(stays), To::Target);
            }
            // The first effect has done all of it
            ("Spectral Agony", _) => {}
            ("Verata's Gaze", "heal") => {
                let heals = self.points(effect)?;
                self.does_now(Does::FreeOrTakeOver { heals }, To::Target);
            }
            // Said with the healing
            ("Verata's Gaze", "other") => {}
            ("Verata's Aura", "other") if effect.on.is_none() => {
                let area = To::FoesNear {
                    range: range::exact::AREA,
                    most: None,
                };
                let takes = Deed::new(Does::TakeOver, area).against([Against::Minion]);
                self.deeds.push(takes);
            }
            ("Verata's Aura", "other") => {
                let frees = Deed::new(Does::FreeMinions, To::Own);
                self.does_when(To::Own, self.own_time(), When::Ends, frees);
            }
            ("Call to the Torment", "summon") => {
                let lasts = self.own_time();
                self.gives_to(To::Own, lasts, Gives::Rooted);
                let duplicate = Deed::new(Does::Duplicate, To::Own);
                // Not if it dies before
                self.does_when(To::Own, lasts, When::RunsOut, duplicate);
            }
            ("Chomp", "other") => {
                self.does_now(Does::Destroy, To::Target);
            }
            ("Scorpion Wire", _) => {
                let lasts = self.while_of(effect);
                let (does, to) = match what {
                    "shadow_step" => (Does::StepToTarget, To::Own),
                    "knock_down" => (Does::KnockDown(Duration::from_secs(2)), To::Holder),
                    _ => return None,
                };
                let far = When::Apart(WIRE);
                self.does_when(To::Target, lasts, far, Deed::new(does, to));
                self.holds_back(To::Target, lasts, 1, far);
            }
            // Whoever has it has the pet already
            ("Charm Drake", _) => {}
            ("Crippling Attack", "condition") => {
                let stay = Stay::condition(Condition::Crippled, CRIPPLED_BY_GHOULS);
                self.does_now(Does::Leaves(stay), To::Target);
            }
            (DEVOURER_SIEGE, _) => {
                let around = To::FoesAround {
                    range: range::exact::NEARBY,
                    with_target: true,
                    most: None,
                };
                match what {
                    "damage" => {
                        let does = Does::Damage(self.points(effect)?, Some(DamageKind::Fire));
                        for _ in 0..self.number(&effect.times)? as u32 {
                            self.does_now(does.clone(), around);
                        }
                    }
                    "knock_down" => {
                        self.does_now(Does::KnockDown(Duration::from_secs(2)), around);
                    }
                    // Too near for it, see SimSkill::not_nearer
                    _ => {}
                }
            }
            // The wiki says that it is not interrupted more easily than others, whatever its text says
            ("Kournan Siege", "other") => {}
            ("Kournan Siege", _) => {
                let numbers = skills::numbers(SkillId(*self.skill.ids.first()?))?;
                let around = To::FoesAround {
                    range: numbers.area,
                    with_target: true,
                    most: None,
                };
                let does = match what {
                    "damage" => Does::SiegeDamage(self.points(effect)?, DamageKind::Fire),
                    _ => Does::Interrupt { only_spells: false },
                };
                let each = numbers.bonus.0.max(1);
                for second in (each..=numbers.duration.0).step_by(each as usize) {
                    let deed = Deed::new(does.clone(), around);
                    self.deeds.push(after(second.into(), deed));
                }
            }
            ("Elemental Shift", _) => {
                self.does_now(Does::ChangeForm, To::Own);
            }
            // The wiki: about 3 seconds for both. The game has them too
            ("Reform Carvings", _) => {
                self.deeds
                    .push(after(3, Deed::new(Does::ChangeForm, To::Own)));
            }
            (METAMORPHOSIS, _) => {
                self.deeds
                    .push(after(3, Deed::new(Does::BecomeOther, To::Own)));
            }
            (FLAME_CALL, _) => {
                // "May" is all that the wiki has about how often
                let calls = Deed::new(Does::CallOther, To::Own);
                let nothing = Deed::new(Does::Heal(0), To::Own);
                self.does_now(Does::OneOf(vec![calls, nothing]), To::Own);
            }
            ("Redemption of Purity", "summon") => {
                let level = self.number(&effect.level)? as u32;
                let points = self.numbers_of_game()?.bonus.0;
                let spirit = Spirit::new(level, self.lasts(effect)?);
                let spirit = spirit.attacks(Does::Damage(points, None));
                self.does_now(Does::Summon(spirit), To::Own);
            }
            ("Redemption of Purity", _) if effect.to.is_none() => {
                self.does_now(Does::Destroy, To::Target);
            }
            // Said with the spirit
            ("Redemption of Purity", _) => {}
            // See with_weapons
            (THREE_FORGES, _) => {}
            ("Yellow Snow", "remove_condition") => {
                self.does_now(Does::RemoveCondition(1, None), To::Own);
            }
            ("Yellow Snow", "condition") => {
                let disease = self.condition_of(effect, Condition::Disease)?;
                let snowball = When::Uses(Which::Named("Snowball"));
                let deed = Deed::new(disease, To::Target);
                self.does_when(To::Own, UNTIL_REMOVED, snowball, deed);
                self.holds_back(To::Own, UNTIL_REMOVED, 1, snowball);
            }
            ("Enraged", _) => {
                let below = match effect.only_if.as_deref()? {
                    "below 70% Health" => 70,
                    "additionally below 30% Health" => 30,
                    _ => return None,
                };
                let more = Gives::DealsPercent(self.points(effect)? as i32);
                let stay = self.stay(To::Own, UNTIL_REMOVED);
                *stay = stay.clone().gives_while(While::HealthBelow(below), more);
            }
            ("Fingers of Chaos", _) => {
                let lasts = self.lasts(effect)?;
                // The wiki does not say how long the conditions last, so it is as long as the stance
                let leaves = |it| Does::Leaves(Stay::condition(it, lasts));
                let (does, to, of) = match (what, effect.of.as_deref()) {
                    ("unblockable", _) => {
                        self.gives_to(To::Own, lasts, Gives::UnblockableFor(Profession::Ranger));
                        return Some(());
                    }
                    ("remove_enchantment", _) => {
                        (Does::RemoveEnchantment, To::Target, Profession::Monk)
                    }
                    ("condition", Some("Blind")) => {
                        (leaves(Condition::Blind), To::Target, Profession::Warrior)
                    }
                    ("condition", _) => {
                        (leaves(Condition::Crippled), To::Target, Profession::Warrior)
                    }
                    ("interrupt", _) => {
                        let stops = Does::Interrupt { only_spells: false };
                        (stops, To::Target, Profession::Elementalist)
                    }
                    _ => (Does::RemoveHex, To::Own, Profession::Necromancer),
                };
                let deed = Deed::new(does, to).against([Against::Character(of)]);
                self.does_when(To::Own, lasts, When::Hits, deed);
            }
            // It is "slightly larger than being adjacent", and the wiki has no number
            ("Aura of the Juggernaut", _) => {
                let second = Duration::from_secs(1);
                let pips = Gives::EnergyPips(self.points(effect)? as f32);
                let gives = Does::Leaves(Stay::new(second).gives(pips));
                let allies = To::AlliesAroundHolder(1.2 * range::exact::ADJACENT);
                let deed = Deed::new(gives, allies);
                self.does_when(To::Own, UNTIL_REMOVED, When::EachSecond, deed);
                self.gives_to(To::Own, UNTIL_REMOVED, pips);
            }
            // In a recording of The Eternal Grove it did its whole damage up to about here, and from there less and less
            ("Siege Turtle Attack", "damage") if self.skill.ids.contains(&TURTLES_OF_THE_GROVE) => {
                let points = self.points(effect)?;
                let all = Does::Damage(points, Some(DamageKind::Earth));
                self.does_now(all, around(BLAST_OF_TURTLES.0));
                self.falls_off(points);
            }
            ("Siege Turtle Attack", "damage") if self.skill.ids.contains(&TURTLES_OF_GYALA) => {
                let points = self.points(effect)?;
                let all = Does::Damage(points, Some(DamageKind::Earth));
                if effect.only_if.is_none() {
                    let (range, time) = TOPPLED_BY_SMOKE;
                    self.does_now(all, around(TARGET_OF_SMOKE));
                    self.does_now(Does::KnockDown(time), around(range));
                } else {
                    let (from, to) = (TARGET_OF_SMOKE, BLAST_OF_TURTLES.0);
                    self.does_now(all, To::FoesInRing { from, to });
                    self.falls_off(points);
                }
            }
            ("Juggernaut Toss", "knock_down") => {
                self.does_now(Does::Topple(self.lasts(effect)?), To::Target);
            }
            // Said with the fall
            ("Juggernaut Toss", "other") => {}
            // The database has 0 for it, and the game 50
            ("Snowball", "damage") => {
                let points = self.numbers_of_game()?.scale.0;
                self.does_now(Does::Damage(points, None), To::Target);
            }
            _ => return None,
        }
        Some(())
    }

    /// What the blast of a Siege Turtle does to those who are not in the middle of it.
    fn falls_off(&mut self, points: u32) {
        let (full, none) = BLAST_OF_TURTLES;
        let wide = (none - full) / RINGS_OF_BLAST as f32;
        for ring in 0..RINGS_OF_BLAST {
            let from = full + wide * ring as f32;
            let part = 1.0 - (ring as f32 + 0.5) / RINGS_OF_BLAST as f32;
            let points = (points as f32 * part).round() as u32;
            let hurts = Does::Damage(points, Some(DamageKind::Earth));
            let to = from + wide;
            self.does_now(hurts, To::FoesInRing { from, to });
        }
    }

    pub fn numbers_of_game(&self) -> Option<&'static skills::SkillNumbers> {
        skills::numbers(SkillId(*self.skill.ids.first()?))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::path::Path;

    use gw_record::world;

    use super::*;

    /// https://wiki.guildwars.com/wiki/Weapons_of_Three_Forges
    #[test]
    fn the_weapons_of_three_forges_stay_as_long_as_that_skill() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let of = |id| world::skills_by_id(&home, &[id]).unwrap().remove(0);
        let forges = of(3429);
        let splinter = (792, of(792));
        assert_eq!(splinter.1.name, "Splinter Weapon");
        let plain = effects::read(3429, &forges, |_| 15, 0.0).unwrap().skill;
        let made = with_weapons(plain, &forges, &[splinter], |_| 15);
        let shown = format!("{made:?}");
        // 20 seconds with 15 ranks, and 4% more for each of them
        assert!(shown.contains("LeavesOneOf([Stay { lasts: 32s"), "{shown}");
    }

    /// https://wiki.guildwars.com/wiki/Siege_Turtle_Attack_(The_Eternal_Grove): 80 earth damage in the blast area, and only every third
    /// interruption stops it. In a recording those far from the middle lost less
    #[test]
    fn a_siege_turtle_hurts_those_far_from_the_middle_less() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let attack = world::skills_by_id(&home, &[TURTLES_OF_THE_GROVE]).unwrap();
        let read = effects::read(TURTLES_OF_THE_GROVE, &attack[0], |_| 0, 0.0).unwrap();
        assert!(read.missing.is_empty(), "{:?}", read.missing);
        let shown = format!("{:?}", read.skill);
        let mut from = 0;
        for points in [80, 73, 60, 47, 33, 20, 7] {
            let wanted = format!("Damage({points}, Some(Earth))");
            let place = shown[from..].find(&wanted);
            from += place.unwrap_or_else(|| panic!("no {wanted} after {from}: {shown}"));
        }
        assert!(shown.contains("withstands: 3"), "{shown}");
    }

    /// https://wiki.guildwars.com/wiki/Siege_Turtle_Attack_(Fort_Aspenwood), which does the same: 250 damage to the target and 80 to others
    #[test]
    fn a_siege_turtle_of_gyala_hatchery_hurts_most_at_the_canister_and_topples() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let attack = world::skills_by_id(&home, &[TURTLES_OF_GYALA]).unwrap();
        let read = effects::read(TURTLES_OF_GYALA, &attack[0], |_| 0, 0.0).unwrap();
        assert!(read.missing.is_empty(), "{:?}", read.missing);
        let shown = format!("{:?}", read.skill);
        for wanted in [
            "Damage(250, Some(Earth))",
            "Damage(80, Some(Earth))",
            "KnockDown(2s)",
            "at_smoke: true",
        ] {
            assert!(shown.contains(wanted), "no {wanted}: {shown}");
        }
    }

    /// https://wiki.guildwars.com/wiki/Resurrect_(monster_skill)
    #[test]
    fn a_skill_of_monsters_is_not_that_of_players_with_the_same_name() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let lists = [305, 873].map(|id| world::skills_by_id(&home, &[id]).unwrap());
        let lists = lists.map(|it| it.into_iter().map(|it| it.list).collect::<Vec<_>>());
        assert_eq!(lists, [["monk"], ["monster"]]);
    }
}
