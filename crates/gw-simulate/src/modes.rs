//! What normal mode changes. Almost all recordings are of hard mode, so for normal mode their foes get the levels that the wiki has for
//! them there, with the health, ranks and skills of those: https://wiki.guildwars.com/wiki/Hard_mode

use std::collections::BTreeSet;

use gw_core::MapId;
use gw_record::world::{self, Kind, KnownKind, MapSeen, Numbers, SeenArmor};

use super::builds::Skills;
use super::{Answer, Loader, MOST_LEVELS_OF_ARMOR, plain_name};

/// Of one foe in both modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level {
    pub normal: u8,
    pub hard: u8,
}

impl Level {
    pub fn of(self, is_hard: bool) -> u8 {
        if is_hard { self.hard } else { self.normal }
    }
}

/// The mode whose recorded groups are played: that of the run, unless the other one has more foes. In both, the same ones stand at the
/// same places. A recording that ends early shows only a few of them.
pub fn to_play(seen: &MapSeen, is_hard: bool) -> bool {
    let foes = |mode: bool| {
        let groups = seen.groups.iter().filter(|it| it.hard == mode);
        groups.map(|it| it.foes.len()).sum::<usize>()
    };
    match is_hard {
        true => foes(true) > 0 || foes(false) == 0,
        false => foes(false) == 0 || foes(false) < foes(true),
    }
}

/// The rank of any attribute of a foe that the wiki does not list: the middle one of all that it does list for foes of about this level.
/// Those that protect and heal are no lower, unlike in hard mode.
pub fn usual_rank_in_normal_mode(level: u8) -> u32 {
    match level {
        0..=2 => 4,
        3..=5 => 5,
        6..=8 => 6,
        9..=11 => 10,
        12..=14 => 11,
        15..=17 => 12,
        18..=19 => 14,
        20..=25 => 15,
        26..=29 => 16,
        _ => 17,
    }
}

/// What of the recorded armor and shield counts in normal mode. The armor of the wiki is that of normal mode, and has the shield in it.
/// Without it, the shield of hard mode gets better with the levels up to 20: https://wiki.guildwars.com/wiki/Shield. That fits those of
/// the wiki, which are 0 to 10 points below level 12 and 11 to 16 from level 20 on.
pub fn armor_in_normal_mode(
    level: u8,
    known: Option<&KnownKind>,
    seen: SeenArmor,
    shield: i32,
) -> (SeenArmor, i32) {
    let has_armor = known.is_some_and(|it| !it.armor.is_empty());
    let of_level = i32::from(level.min(MOST_LEVELS_OF_ARMOR));
    let shield = match has_armor {
        true => 0,
        false => shield * of_level / i32::from(MOST_LEVELS_OF_ARMOR),
    };
    let seen = SeenArmor {
        level: seen.level.or(Some(level)),
        lightning: None,
    };
    (seen, shield)
}

/// Takes the skills away that a kind was only seen with in hard mode, if the wiki has its skills and this one is not among those of
/// normal mode.
pub fn keep_those_of_normal_mode(
    used: &mut BTreeSet<u32>,
    stats: &[&Numbers],
    known: &KnownKind,
    build: &Skills,
) {
    if known.skills.is_empty() {
        return;
    }
    let was_seen = |id: &u32| {
        let mut normal = stats.iter().filter(|it| !it.hard);
        normal.any(|it| it.skills.contains_key(id))
    };
    let is_of_form = |name: &String| build.forms.iter().any(|(_, names)| names.contains(name));
    used.retain(|id| {
        let name = plain_name(*id);
        was_seen(id) || build.has.contains(&name) || is_of_form(&name)
    });
}

impl Loader<'_> {
    /// What was recorded of a kind, that of the mode of the run first. For hard mode, that of normal mode counts only if there is nothing
    /// else. For normal mode, where few were recorded, it all counts.
    pub(super) fn numbers_of<'k>(&self, kind: &'k Kind) -> Vec<&'k Numbers> {
        let own = |it: &&Numbers| it.hard == self.is_hard;
        let (mut own, others): (Vec<_>, Vec<_>) = kind.stats.iter().partition(own);
        if !self.is_hard || own.is_empty() {
            own.extend(others);
        }
        own
    }

    /// The levels of a foe in both modes, of which one was recorded: `true` for hard mode. Where the wiki has several for it, `number`
    /// decides.
    pub(super) fn levels(
        &self,
        map: MapId,
        known: Option<&KnownKind>,
        (level, is_hard): (u8, bool),
        number: usize,
    ) -> Answer<Level> {
        if is_hard && self.is_hard {
            let levels = known.iter().flat_map(|it| &it.levels);
            let mut levels = levels.filter(|(_, hard)| *hard == Some(level));
            let normal = match levels.next_back() {
                Some((normal, _)) => *normal,
                None => world::normal_level(self.home, level)?.unwrap_or(level),
            };
            return Ok(Level {
                normal,
                hard: level,
            });
        }
        let foe = known.map(|it| it.id);
        let recorded = (level, is_hard);
        let others = world::levels_in_other_mode(self.home, map.0, foe, recorded, self.is_mission)?;
        let other = match others.len() {
            0 => level,
            all => others[number % all],
        };
        Ok(match is_hard {
            true => Level {
                normal: other,
                hard: level,
            },
            false => Level {
                normal: level,
                hard: other,
            },
        })
    }

    /// The recorded health, or that of its level. Whoever has twice as much as others of its level in one mode, as bosses do, has it in
    /// the other one too. In hard mode, everybody gets 20 points on top for each level above 20: https://wiki.guildwars.com/wiki/Hard_mode
    pub(super) fn health(&self, own: Option<&Numbers>, level: u8) -> Answer<u32> {
        let of_level = |level: u8, is_hard: bool| -> Answer<(u32, u32)> {
            let known = world::health_of_level(self.home, level)?;
            let (health, more) = known.unwrap_or((20 * u32::from(level) + 80, 0));
            Ok((health, if is_hard { more } else { 0 }))
        };
        let (usual, more) = of_level(level, self.is_hard)?;
        let recorded = own.and_then(|it| Some((it, it.own_health()?)));
        let Some((own, health)) = recorded else {
            return Ok(usual + more);
        };
        if own.hard && self.is_hard {
            return Ok(health);
        }
        let (theirs, more_of_them) = of_level(own.level, own.hard)?;
        let times = health.saturating_sub(more_of_them) as f32 / theirs.max(1) as f32;
        Ok((times * usual as f32).round() as u32 + more)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    use gw_core::Position;
    use gw_record::world::{Group, Spawn};
    use gw_sim::{Map, Scenario};

    use super::super::builds;
    use super::*;

    fn home() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// Its level and its health. It was recorded with `level` in hard mode.
    fn one(map: u32, is_mission: bool, (model, level): (u32, u8), is_hard: bool) -> (u8, u32) {
        let home = home();
        let mut loader = Loader::new(&home).unwrap();
        loader.is_hard = is_hard;
        loader.is_mission = is_mission;
        let at = Position::new(100.0, 0.0);
        let foe = loader.foe(MapId(map), model, (level, true), at).unwrap();
        let place = Map::explorable(MapId(map), Position::default());
        let sim = Scenario::new(place.foe(foe)).start();
        let level = sim.world(|world| world.foes().remove(0).level);
        // The game does not tell the health of a foe that nobody has hurt, so neither does the simulated one
        let stats = &loader.kinds[&model].stats;
        let own = stats.iter().find(|it| it.map == map && it.hard);
        (level, loader.health(own, level).unwrap())
    }

    /// Recorded in normal mode on 2026-12-26: Afflicted in Unwaking Waters had 560, Kuunavang there 6,120 and Shiro in the Imperial
    /// Sanctum 6,300. In hard mode it was 720, 6,720 and 6,920.
    #[test]
    fn a_foe_has_the_level_and_the_health_of_the_mode() {
        for (map, foe, normal, hard) in [
            (204, (3881, 26), (24, 560), (26, 720)),
            (204, (4016, 32), (30, 6_120), (32, 6_720)),
            (226, (4174, 33), (31, 6_300), (33, 6_920)),
        ] {
            assert_eq!(one(map, true, foe, false), normal, "{foe:?}");
            assert_eq!(one(map, true, foe, true), hard, "{foe:?}");
        }
    }

    /// https://wiki.guildwars.com/wiki/Zen_Daijun has Afflicted Mesmers of level 10 (24) and Warriors of 14 (24). On
    /// https://wiki.guildwars.com/wiki/Sunqua_Vale Crimson Skull Raiders are of level 3 (22)
    #[test]
    fn the_wiki_tells_the_level_in_normal_mode_for_each_map() {
        assert_eq!(one(213, true, (3882, 24), false).0, 10);
        assert_eq!(one(213, true, (3910, 24), false).0, 14);
        assert_eq!(one(238, false, (3943, 22), false), (3, 140));
    }

    /// https://wiki.guildwars.com/wiki/Bound_Teinai has only level 24, and it was recorded with 30 in hard mode
    #[test]
    fn a_boss_has_the_only_level_that_the_wiki_knows_in_normal_mode() {
        assert_eq!(one(217, true, (4136, 30), false).0, 24);
        assert_eq!(one(217, true, (4136, 30), true).0, 30);
    }

    fn group(hard: bool, foes: usize) -> Group {
        let foe = Spawn {
            model: 1,
            name: None,
            level: 20,
            x: 0,
            y: 0,
            plane: 0,
            looks: 0,
            walking: false,
            appeared: false,
            player: None,
            wave: 0,
        };
        Group {
            number: 1,
            hard,
            x: 0.0,
            y: 0.0,
            varies: 0.0,
            seen: 1,
            of: 1,
            sizes: BTreeMap::new(),
            kinds: BTreeMap::new(),
            way: Vec::new(),
            speeds: BTreeMap::new(),
            watched: 0,
            foes: vec![foe; foes],
        }
    }

    #[test]
    fn a_map_has_the_foes_of_the_other_mode_if_its_own_were_not_all_seen() {
        let seen = |normal, hard| MapSeen {
            groups: vec![group(false, normal), group(true, hard)],
            ..MapSeen::default()
        };
        // Only the beginning was played in normal mode
        assert!(to_play(&seen(3, 20), false));
        assert!(!to_play(&seen(20, 20), false));
        assert!(to_play(&seen(20, 3), true));
        // Nobody has played it in the mode of the run
        assert!(to_play(&seen(0, 20), false));
        assert!(!to_play(&seen(20, 0), true));
    }

    /// https://wiki.guildwars.com/wiki/Corsair_Wizard and https://wiki.guildwars.com/wiki/Bladed_Veldt_Termite
    #[test]
    fn foes_have_the_skills_of_the_mode() {
        let home = home();
        let has = |name: &str, level| {
            let foe = world::known_foes(&home, name).unwrap().remove(0);
            let skills = world::skills_of_foe(&home, foe.id).unwrap();
            builds::choose(&foe, &skills, level, &[], &BTreeSet::new(), 0).has
        };
        assert!(has("Corsair Wizard", (14, false)).contains("mind wrack"));
        assert!(!has("Corsair Wizard", (3, false)).contains("mind wrack"));
        let termite = |is_hard| has("Bladed Veldt Termite", (20, is_hard));
        assert!(termite(false).contains("frenzy"));
        assert!(!termite(true).contains("frenzy"));
        let only_hard: Vec<_> = termite(true).difference(&termite(false)).cloned().collect();
        assert!(!only_hard.is_empty());
    }

    /// Of a kind that the wiki knows, a skill that was only seen in hard mode is no skill of normal mode. Of one that it does not
    /// know, nobody can say.
    #[test]
    fn a_skill_seen_in_hard_mode_needs_the_wiki_in_normal_mode() {
        let used = |hard| Numbers {
            hard,
            skills: BTreeMap::from([(153, Default::default())]),
            ..Numbers::default()
        };
        let known = |names: &[&str]| KnownKind {
            skills: names
                .iter()
                .map(|name| world::KnownSkill {
                    name: (*name).to_owned(),
                    only: None,
                })
                .collect(),
            ..KnownKind::default()
        };
        let name = plain_name(153);
        let left = |stats: &Numbers, known: &KnownKind, has: &[&str]| {
            let mut left = BTreeSet::from([153]);
            let build = Skills {
                has: has.iter().map(|it| (*it).to_owned()).collect(),
                ..Skills::default()
            };
            keep_those_of_normal_mode(&mut left, &[stats], known, &build);
            left.len()
        };
        assert_eq!(left(&used(true), &known(&["Flare"]), &["flare"]), 0);
        assert_eq!(left(&used(false), &known(&["Flare"]), &["flare"]), 1);
        assert_eq!(left(&used(true), &known(&["Flare"]), &[&name]), 1);
        assert_eq!(left(&used(true), &known(&[]), &[]), 1);
    }

    #[test]
    fn the_shield_of_hard_mode_is_worse_at_low_levels() {
        let shield = |level| armor_in_normal_mode(level, None, SeenArmor::default(), 16).1;
        assert_eq!([5, 10, 20, 24].map(shield), [4, 8, 16, 16]);
        // Hard mode has seen it with 72. That says nothing about the wiki's number for this level
        let seen = SeenArmor {
            level: None,
            lightning: Some(72),
        };
        let (seen, _) = armor_in_normal_mode(10, None, seen, 0);
        assert_eq!((seen.level, seen.lightning), (Some(10), None));
    }
}
