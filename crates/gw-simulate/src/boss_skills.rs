//! Skills that only Shiro Tagachi, Kuunavang and Zhu Hanuku have. Each is read as a whole. What the wiki leaves open comes from the
//! recordings of Imperial Sanctum, Unwaking Waters and Boreas Seabed.

use std::ops::Range;
use std::time::Duration;

use gw_core::{SkillId, range};
use gw_sim::SimSkill;
use gw_sim::fight::{
    Deed, Does, Each, Gives, Goes, Per, SkillKind, Spirit, Stay, To, When, Which, ZoneFor,
};

use super::effects::Reader;

const IMPOSSIBLE_ODDS: &str = "Impossible Odds";
const BATTLE_SCARS: &str = "Battle Scars";
const RIPOSTING_SHADOWS: &str = "Riposting Shadows";
const MEDITATION: &str = "Meditation of the Reaper";
const ECHOING_BANISHMENT: &str = "Echoing Banishment";
const DARK_CHAIN_LIGHTNING: &str = "Dark Chain Lightning";
const JADE_FURY: &str = "Jade Fury";
/// "Similar to Shiro's other skills, the descriptions do not mention that this skill cannot be disabled" is on the page of each.
/// Hard mode does not change them either: there he used Battle Scars again after 11.4 to 13.2 s and Riposting Shadows after 11.3 s,
/// and in normal mode after 11.2 to 13.6 s and 11.0 s.
const KEEP_RECHARGE: [&str; 5] = [
    IMPOSSIBLE_ODDS,
    BATTLE_SCARS,
    RIPOSTING_SHADOWS,
    MEDITATION,
    ECHOING_BANISHMENT,
];
/// Percent of his health. The wiki says "approximately 40" and "75", and recorded in two fights are 38 and 40, and 70 and 67.
const ODDS_AT: Range<u32> = 0..40;
const MEDITATES_AT: Range<u32> = 0..75;
/// The wiki does not say it, so it is a guess: in both fights he used it with 99 or 100% and with 71 or 72%. With 62% and less he
/// never did, although it was ready for 9 s without another of his skills.
const RIPOSTES_AT: Range<u32> = 65..101;
/// Recorded: he used it again 5.6 to 7.5 s after the last time, so as soon as it was ready, although it lasts longer.
const ODDS_AGAIN_BEFORE_END: Duration = Duration::from_secs(5);
/// Impossible Odds and Battle Scars. https://wiki.guildwars.com/wiki/Riposting_Shadows: "Shiro prefers Battle Scars".
const NO_RIPOSTES_DURING: [SkillId; 2] = [SkillId(1273), SkillId(1274)];
/// How close to him somebody has to be. The wiki says "nearby", but the game has the number of "in the area" for it, and in 24
/// recorded swings he struck up to 323 away from himself and nobody at 339.
const ODDS_REACH: f32 = range::exact::AREA;
/// https://wiki.guildwars.com/wiki/Meditation_of_the_Reaper: "absorbs the next 500 damage"
const MEDITATION_ABSORBS: u32 = 500;

/// Of Dark Chain Lightning: "10% less damage each time". Recorded blows took 300, 270, 240 and so on, so there are ten.
const LIGHTNING_FADES: u32 = 10;
const LIGHTNING_GOES_ON: Duration = Duration::from_millis(500);
const KNOCKS_DOWN: Duration = Duration::from_secs(2);
/// How far from the first one the others are, and from the target the creatures. Neither is on the wiki. It is the number of the
/// game for these skills, and of 26 recorded blows of lightning all were within 477 of the first.
const AROUND_TARGET: f32 = 468.0;

/// The number of the game for Jade Fury. In the recording it hit 19 at once, up to 1,413 away, and nobody at 1,502 and farther.
const FURY_REACH: f32 = 1_400.0;
/// Recorded: the second blow fell on the first of them 2.0 s after the spell, and then on one more every 0.5 s, in no order that could
/// be seen. Each got it once and was knocked down for 2 s.
const FURY_FALLS: Duration = Duration::from_secs(2);
const FURY_GOES_ON: Duration = Duration::from_millis(500);

/// How long after the spell the creatures of the dragon come. Recorded, the first four had the effect 0.9 s after it.
const CREATURES_COME: Duration = Duration::from_millis(900);
/// https://wiki.guildwars.com/wiki/Corrupted_Scale. The one of the spores has no page, and the same is taken for it.
const LEVEL_OF_CREATURES: u32 = 10;
/// Recorded for both kinds: 59 points were 21% of it, and 74 were 26%.
const HEALTH_OF_CREATURES: u32 = 280;
/// Their numbers in the game, from the recordings.
const CORRUPTED_SCALE: u32 = 4017;
const CORRUPTED_SPORE: u32 = 4018;
/// "1.56 times the size of the player's aggro radius"
const SCALES_REACH: f32 = 1.56 * range::exact::EARSHOT;
/// "About the same effect range as a Necromancer's well spell"
const SPORES_REACH: f32 = range::exact::AREA;

impl Reader<'_> {
    /// Reads everything that the skill does if it is one of these.
    pub fn of_bosses(&mut self, name: &str) -> Option<()> {
        let effect = |place: usize| self.skill.does.get(place);
        let points = |place: usize| effect(place).and_then(|it| self.points(it));
        let lasts = |place: usize| effect(place).and_then(|it| self.lasts(it));
        match name {
            BATTLE_SCARS => {
                let lasts = lasts(0)?;
                let steals = Deed::new(Does::StealHealth(0), To::Target).for_each(
                    Each::Points(1),
                    Per::HardestHit,
                    None,
                );
                self.does_when(To::Own, lasts, When::Hits, steals);
            }
            // "This skill causes Shiro to attack twice, rather than causing his attacks to double strike"
            IMPOSSIBLE_ODDS => {
                let lasts = lasts(1)?;
                let all = u32::MAX;
                self.does_now(Does::RemoveKind(SkillKind::Hex, all), To::Own);
                self.gives_to(To::Own, lasts, Gives::StrikesAround(ODDS_REACH));
                self.gives_to(To::Own, lasts, Gives::StrikeTwice(100));
                let passes = Deed::new(Does::GiveConditions(all), To::Target);
                self.does_when(To::Own, lasts, When::Hits, passes);
            }
            // Recorded: with each attack that hit him he stood beside whoever it was at once, also beside a spirit 979 away, and hit
            // back in the same moment
            RIPOSTING_SHADOWS => {
                let lasts = lasts(0)?;
                let renews = Deed::new(Does::Renew(lasts), To::Own);
                let steps = Deed::new(Does::StepToTarget, To::Target);
                self.does_when(To::Own, lasts, When::Struck, steps);
                let strikes = Deed::new(Does::Strike(vec![renews]), To::Target);
                self.does_when(To::Own, lasts, When::Struck, strikes);
            }
            // "While this skill is active, Shiro does not attack, move nor use any skills". It steals "from all allies within spirit
            // range". Recorded: 40 of each after 1.1 s
            MEDITATION => {
                let (lasts, points) = (lasts(0)?, points(1)?);
                for gives in [
                    Gives::Absorbs(MEDITATION_ABSORBS),
                    Gives::NoAttacks,
                    Gives::Rooted,
                    Gives::Cannot(Which::All),
                ] {
                    self.gives_to(To::Own, lasts, gives);
                }
                let all = To::FoesNear {
                    range: range::exact::SPIRIT,
                    most: None,
                };
                let steals = Deed::new(Does::StealHealth(0), all).for_each(
                    Each::Points(points),
                    Per::BegunSecondOn,
                    None,
                );
                self.does_when(To::Own, lasts, When::Ends, steals);
            }
            // "Heroes, pets, and other NPC allies will never be banished. Players will only ever be banished if the party contains more
            // than one player." There is only one in the simulation, and henchmen are played as heroes
            ECHOING_BANISHMENT => {}
            // Recorded: it ignores armor. The first one struck was not the target in three recorded ones, and the others came in no
            // order that could be seen. The wiki has the target first and then the nearest one each time
            DARK_CHAIN_LIGHTNING => {
                let points = points(0)?;
                let deeds = vec![
                    Deed::new(Does::Damage(points, None), To::Target),
                    Deed::new(Does::KnockDown(KNOCKS_DOWN), To::Target),
                ];
                let goes_on = Does::PassOn {
                    deeds,
                    more: LIGHTNING_FADES as usize - 1,
                    range: AROUND_TARGET,
                    after: LIGHTNING_GOES_ON,
                    goes: Goes::AroundFirst {
                        fades: points / LIGHTNING_FADES,
                        first: None,
                    },
                    struck: Vec::new(),
                };
                self.does_now(goes_on, To::Target);
            }
            // "All foes in the area take 50 damage, are knocked down, and then take an additional 150 damage"
            JADE_FURY => {
                let (wave, blow) = (points(0)?, points(2)?);
                let all = To::FoesNear {
                    range: FURY_REACH,
                    most: None,
                };
                self.does_now(Does::Damage(wave, None), all);
                let blows = Does::InTurn {
                    deeds: vec![
                        Deed::new(Does::Damage(blow, None), To::Target),
                        Deed::new(Does::KnockDown(KNOCKS_DOWN), To::Target),
                    ],
                    after: FURY_FALLS,
                    every: FURY_GOES_ON,
                };
                self.does_now(blows, all);
            }
            // "If Kuunavang is in casting range when this creature dies, Kuunavang is healed": she uses it on herself, so she is dead then
            "Renewing Corruption" => {
                let (lasts, points) = (lasts(0)?, points(0)?);
                let heals = Deed::new(Does::Heal(points), To::Own);
                self.does_when(To::Own, lasts, When::Dies, heals);
            }
            "Corrupted Dragon Scales" => {
                let stay = Stay::new(lasts(1)?)
                    .gives(Gives::SlowerAttack(points(1)?))
                    .gives(Gives::HealthPips(-(points(2)? as f32)));
                let creature = self.creature_of_dragon(SCALES_REACH, stay)?;
                self.creatures_come(creature.model(CORRUPTED_SCALE));
            }
            "Corrupted Dragon Spores" => {
                let stay = Stay::new(lasts(1)?)
                    .gives(Gives::SlowerCast(Which::Spells, points(1)?))
                    .gives(Gives::HealthPips(-(points(2)? as f32)));
                let creature = self.creature_of_dragon(SPORES_REACH, stay)?;
                self.creatures_come(creature.model(CORRUPTED_SPORE));
            }
            _ => return None,
        }
        Some(())
    }

    fn creature_of_dragon(&self, reaches: f32, stay: Stay) -> Option<Spirit> {
        let summons = self.skill.does.first()?;
        let creature = Spirit::new(LEVEL_OF_CREATURES, self.lasts(summons)?)
            .count(self.number(&summons.times)? as u32)
            .with_health(HEALTH_OF_CREATURES)
            .around_target(AROUND_TARGET)
            .reaches(reaches)
            .zone(ZoneFor::Foes, stay);
        Some(creature)
    }

    fn creatures_come(&mut self, creature: Spirit) {
        let comes = Deed::new(Does::Summon(creature), To::Own);
        self.does_now(Does::Later(CREATURES_COME, vec![comes]), To::Target);
    }
}

/// When they use it, and what cannot be done to it.
pub fn limits(name: &str, mut skill: SimSkill) -> SimSkill {
    if KEEP_RECHARGE.contains(&name) {
        skill = skill.keeps_recharge();
    }
    match name {
        IMPOSSIBLE_ODDS => skill
            .at_health(ODDS_AT)
            .renewed_before_end(ODDS_AGAIN_BEFORE_END),
        RIPOSTING_SHADOWS => skill.at_health(RIPOSTES_AT).not_during(NO_RIPOSTES_DURING),
        MEDITATION => skill.at_health(MEDITATES_AT),
        // Recorded: nobody was struck with a weapon too
        DARK_CHAIN_LIGHTNING => skill.without_weapon(),
        _ => skill,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use gw_record::world;

    use crate::{effects, id_of};

    /// Numbers of the wiki, by the name of the skill. What is recorded says so.
    #[test]
    fn skills_of_bosses_do_what_the_wiki_says() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for (name, parts) in [
            (
                "Battle Scars",
                vec![
                    "lasts: 7s",
                    "(Hits, Deed { what: StealHealth(0)",
                    "HardestHit",
                ],
            ),
            (
                "Impossible Odds",
                vec![
                    "RemoveKind(Hex,",
                    "lasts: 10s",
                    "StrikesAround(322.0)",
                    "StrikeTwice(100)",
                    "GiveConditions(",
                    // He waits for "approximately 40%"
                    "at_health: 0.0..0.4,",
                ],
            ),
            (
                "Riposting Shadows",
                vec![
                    "lasts: 20s",
                    "(Struck, Deed { what: StepToTarget",
                    "(Struck, Deed { what: Strike([Deed { what: Renew(20s)",
                ],
            ),
            (
                "Meditation of the Reaper",
                vec![
                    "lasts: 30s",
                    "Absorbs(500), NoAttacks, Rooted, Cannot(All)",
                    "(Ends, Deed { what: StealHealth(0)",
                    "Points(20), of: BegunSecondOn",
                    "at_health: 0.0..0.75,",
                ],
            ),
            // It only takes players away, and there is a single one
            ("Echoing Banishment", vec!["deeds: []"]),
            (
                "Dark Chain Lightning",
                vec!["Damage(300,", "KnockDown(2s)", "fades: 30", "more: 9"],
            ),
            (
                "Jade Fury",
                vec![
                    "Damage(50, None), to: FoesNear { range: 1400.0",
                    "Damage(150,",
                    "KnockDown(2s)",
                    "after: 2s, every: 500ms",
                ],
            ),
            (
                "Renewing Corruption",
                vec!["lasts: 20s", "(Dies, Deed { what: Heal(500)"],
            ),
            (
                "Corrupted Dragon Scales",
                vec!["count: 6", "SlowerAttack(50), HealthPips(-10.0)"],
            ),
            (
                "Corrupted Dragon Spores",
                vec!["count: 6", "SlowerCast(Spells, 100), HealthPips(-2.0)"],
            ),
        ] {
            let known = world::skills_by_name(&home, name).unwrap().remove(0);
            let read = effects::read(id_of(&known).unwrap(), &known, |_| 0, 0.0).unwrap();
            let skill = format!("{:?}", read.skill);
            for part in parts {
                assert!(skill.contains(part), "{name}: {part} is not in {skill}");
            }
            assert!(read.missing.is_empty(), "{name}: {:?}", read.missing);
        }
    }
}
