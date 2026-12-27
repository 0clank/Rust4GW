//! A party that somebody has put together, instead of one from a recording. The build editor in `tools/website` writes these files.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use gw_core::{HeroId, MapId, SkillId, WeaponSet};
use gw_data::{maps, outposts};
use gw_engine::tactics::{Swap, Use};
use gw_record::Worn;
use gw_record::world::{self, SeenBuild};
use gw_sim::Character;
use serde::Deserialize;

use super::{Answer, Loader, profession_of};

/// The player and seven heroes.
const MOST_MEMBERS: usize = 8;
const SLOTS: usize = 8;
/// Besides the one that everybody has.
const OTHER_SETS: usize = 3;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Team {
    /// What the party has used and the player has eaten, by the effects in the table `consumable`.
    #[serde(default)]
    consumables: Vec<u32>,
    /// Effects of the player that never end, such as the blessings of priests.
    #[serde(default)]
    endless: BTreeSet<u32>,
    /// Summoning stones of the player, by the names of the items.
    #[serde(default)]
    pub stones: Vec<String>,
    /// The player first, and then the heroes.
    members: Vec<Member>,
}

/// All numbers are those that the game shows: with armor, runes, weapon and consumables.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Member {
    /// `None` for the player.
    hero: Option<u32>,
    profession: String,
    secondary: Option<String>,
    /// In the order of the bar, 0 for an empty place.
    skills: Vec<u32>,
    ranks: BTreeMap<String, u32>,
    health: u32,
    energy: u32,
    /// While it holds the ashes of a spirit instead of its weapon.
    energy_without_weapon: Option<u32>,
    bow: Option<String>,
    worn: Vec<Worn>,
    /// Only if it has a skill for one.
    pet: Option<Pet>,
    /// The weapon sets from the second one on. Only of the player: the wiki knows none of heroes.
    #[serde(default)]
    other_sets: Vec<OtherSet>,
}

/// What is different with another weapon set, and when the player takes it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OtherSet {
    ranks: BTreeMap<String, u32>,
    health: u32,
    energy: u32,
    bow: Option<String>,
    /// With its armor.
    worn: Vec<Worn>,
    uses: HashSet<Use>,
    skills: HashSet<u32>,
}

/// By the names in the tables `animal` and `evolution`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pet {
    kind: String,
    evolution: String,
}

impl Team {
    pub fn read(file: &Path) -> Answer<Self> {
        let failed = |error: &dyn std::fmt::Display| format!("{}: {error}", file.display());
        let text = std::fs::read_to_string(file).map_err(|it| failed(&it))?;
        let team: Self = serde_json::from_str(&text).map_err(|it| failed(&it))?;
        team.check().map_err(|it| failed(&it))?;
        Ok(team)
    }

    fn check(&self) -> Answer<()> {
        let heroes: Vec<_> = self.members.iter().map(|it| it.hero).collect();
        if heroes.first() != Some(&None) || heroes.iter().skip(1).any(Option::is_none) {
            return Err("the first member has to be the player, and all others heroes".into());
        }
        if heroes.len() > MOST_MEMBERS {
            return Err(format!("more than {MOST_MEMBERS} members"));
        }
        if heroes.iter().collect::<BTreeSet<_>>().len() < heroes.len() {
            return Err("the same hero is there twice".into());
        }
        for member in &self.members {
            let professions = [Some(&member.profession), member.secondary.as_ref()];
            for name in professions.into_iter().flatten() {
                profession_of(name).ok_or_else(|| format!("there is no profession {name}"))?;
            }
            if member.skills.len() > SLOTS {
                return Err(format!("a bar with more than {SLOTS} skills"));
            }
            let mut health = member.other_sets.iter().map(|it| it.health);
            if member.health == 0 || health.any(|it| it == 0) {
                return Err("somebody without health".into());
            }
            if member.other_sets.len() > if member.hero.is_none() { OTHER_SETS } else { 0 } {
                return Err("too many weapon sets".into());
            }
        }
        Ok(())
    }

    /// Refuses more people than can leave together from the outposts next to the map.
    pub fn check_size(&self, map: MapId) -> Answer<()> {
        let size = self.members.len();
        match outposts::largest_party(map) {
            Some(most) if size > most => {
                let name = maps::display_name(map).unwrap_or("this map");
                Err(format!(
                    "only {most} can go to {name}, and this party has {size}"
                ))
            }
            _ => Ok(()),
        }
    }

    /// When the player takes which of its other weapon sets.
    pub fn swaps(&self) -> Vec<Swap> {
        let sets = self.members.iter().flat_map(|it| &it.other_sets);
        let numbers = (2..).map_while(WeaponSet::new);
        let swaps = numbers.zip(sets).map(|(set, other)| Swap {
            set,
            uses: other.uses.clone(),
            skills: other.skills.iter().map(|id| SkillId(*id)).collect(),
        });
        swaps.collect()
    }

    /// Each member, with what the player is with its other weapon sets.
    fn builds(&self) -> impl Iterator<Item = (Option<HeroId>, SeenBuild, Vec<SeenBuild>)> {
        self.members.iter().map(|member| {
            let build = SeenBuild {
                is_hero: member.hero.is_some(),
                profession: Some(member.profession.clone()),
                secondary: member.secondary.clone(),
                skills: member.skills.clone(),
                ranks: member.ranks.clone(),
                max_health: Some(member.health),
                max_energy: Some(member.energy),
                other_energy: member.energy_without_weapon,
                worn: member.worn.clone(),
                bow: member.bow.clone(),
                endless: match member.hero {
                    Some(_) => BTreeSet::new(),
                    None => self.endless.clone(),
                },
                pet: member
                    .pet
                    .as_ref()
                    .map(|it| (it.kind.clone(), it.evolution.clone())),
                ..SeenBuild::default()
            };
            let others = member.other_sets.iter().map(|other| SeenBuild {
                ranks: other.ranks.clone(),
                max_health: Some(other.health),
                max_energy: Some(other.energy),
                worn: other.worn.clone(),
                bow: other.bow.clone(),
                ..build.clone()
            });
            let others = others.collect();
            (member.hero.map(HeroId), build, others)
        })
    }
}

impl Loader<'_> {
    /// From now on, all consumables are those of this party.
    pub fn chosen_party(&mut self, team: &Team) -> Answer<(Character, Vec<(HeroId, Character)>)> {
        let known = world::consumables(self.home)?;
        for effect in &team.consumables {
            if !known.iter().any(|it| it.effect == *effect) {
                return Err(format!(
                    "the database has no consumable with the effect {effect}"
                ));
            }
        }
        self.used.clone_from(&team.consumables);
        self.is_chosen = true;
        let consumables = self.used()?;
        let (mut player, mut heroes) = (None, Vec::new());
        for (hero, build, others) in team.builds() {
            let mut character = self.character(&build, &consumables)?;
            for other in &others {
                character = character.weapon_set(self.character(other, &consumables)?);
            }
            match hero {
                Some(hero) => heroes.push((hero, character)),
                None => player = Some(character),
            }
        }
        Ok((player.ok_or("a party without a player")?, heroes))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const PLAYER: &str = r#"{"profession": "necromancer", "secondary": "ritualist", "skills": [2139, 0, 119],
        "ranks": {"Soul Reaping": 13, "Death Magic": 15}, "health": 600, "energy": 52, "worn": []}"#;

    fn team(members: &str, more: &str) -> Answer<Team> {
        let text = format!(r#"{{"members": [{members}]{more}}}"#);
        let team: Team = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        team.check().map(|()| team)
    }

    fn hero(id: u32) -> String {
        PLAYER.replacen('{', &format!(r#"{{"hero": {id}, "#), 1)
    }

    fn made(team: &Team) -> (String, Vec<(HeroId, String)>) {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        let (player, heroes) = loader.chosen_party(team).unwrap();
        let heroes = heroes.into_iter().map(|(id, it)| (id, format!("{it:?}")));
        (format!("{player:?}"), heroes.collect())
    }

    #[test]
    fn a_party_that_cannot_be_is_refused() {
        let (one, other) = (hero(1), hero(2));
        assert!(team(&format!("{PLAYER}, {one}, {other}"), "").is_ok());
        let wrong = [
            String::new(),
            one.clone(),
            format!("{PLAYER}, {PLAYER}"),
            format!("{PLAYER}, {one}, {one}"),
            PLAYER.replace("ritualist", "monkey"),
            PLAYER.replace("[2139, 0, 119]", "[1, 2, 3, 4, 5, 6, 7, 8, 9]"),
            PLAYER.replace("600", "0"),
            PLAYER.replace("health", "healht"),
        ];
        for members in wrong {
            assert!(team(&members, "").is_err(), "{members}");
        }
    }

    #[test]
    fn no_more_go_to_a_map_than_can_leave_the_outpost_next_to_it() {
        let of = |heroes: u32| {
            let heroes = (1..=heroes).map(hero).collect::<Vec<_>>().join(", ");
            team(&format!("{PLAYER}, {heroes}"), "").unwrap()
        };
        // Tsumei Village next to Panjiang Peninsula has parties of 4, and Cavalon next to Archipelagos has 8
        assert_eq!(of(3).check_size(MapId(235)), Ok(()));
        assert_eq!(
            of(4).check_size(MapId(235)),
            Err("only 4 can go to Panjiang Peninsula, and this party has 5".to_owned())
        );
        assert_eq!(of(7).check_size(MapId(198)), Ok(()));
    }

    /// Masochism gives 2 ranks while it lasts. Those of a recording have them already, and those that somebody has chosen do not.
    #[test]
    fn enchantments_take_nothing_off_the_chosen_ranks() {
        let (player, _) = made(&team(PLAYER, "").unwrap());
        assert!(player.contains("\"Death Magic\": 15"), "{player}");
        assert!(player.contains("\"Soul Reaping\": 13"), "{player}");
    }

    /// Without consumables nothing is taken off for them. The player gets what a Golden Egg gives back when it eats, and a hero has none.
    #[test]
    fn only_the_chosen_consumables_count() {
        let heroes = format!("{PLAYER}, {}", hero(9));
        let (player, _) = made(&team(&heroes, "").unwrap());
        assert!(player.contains(" health: 600,"), "{player}");
        // Pahnai Salad has 20 health
        let (player, heroes) = made(&team(&heroes, r#", "consumables": [1682, 1934]"#).unwrap());
        assert!(player.contains(" health: 580,"), "{player}");
        assert!(player.contains("\"Death Magic\": 14"), "{player}");
        let (id, hero) = &heroes[0];
        assert_eq!(*id, HeroId(9));
        assert!(hero.contains(" health: 600,"), "{hero}");
        assert!(hero.contains("\"Death Magic\": 15"), "{hero}");
    }

    /// A set with a weapon that takes 5 energy and gives 30 health and ranks in Soul Reaping.
    const SET: &str = r#""ranks": {"Soul Reaping": 14, "Death Magic": 15}, "health": 630, "energy": 47, "worn": [], "uses": ["danger", "low_energy"], "skills": [119]"#;

    #[test]
    fn the_player_has_other_weapon_sets_and_heroes_have_none() {
        let with =
            |who: &str, sets: &str| who.replacen('{', &format!(r#"{{"other_sets": [{sets}], "#), 1);
        let set = format!("{{{SET}}}");
        let own = team(&with(PLAYER, &format!("{set}, {set}")), "").unwrap();
        let swaps = own.swaps();
        let numbers: Vec<_> = swaps.iter().map(|it| it.set.number()).collect();
        assert_eq!(numbers, [2, 3]);
        assert_eq!(swaps[0].uses, HashSet::from([Use::Danger, Use::LowEnergy]));
        assert_eq!(swaps[0].skills, HashSet::from([SkillId(119)]));
        let (player, _) = made(&own);
        for part in [
            " health: 600, energy: 52,",
            " health: 630, energy: 47,",
            "\"Soul Reaping\": 13",
            "\"Soul Reaping\": 14",
        ] {
            assert!(player.contains(part), "{part}: {player}");
        }

        let five = [set.as_str(); 4].join(", ");
        assert!(
            team(&with(PLAYER, &five), "").is_err(),
            "there are only four"
        );
        let hero = with(&hero(1), &set);
        assert!(team(&format!("{PLAYER}, {hero}"), "").is_err());
        let wrong = set.replace("danger", "dinner");
        assert!(team(&with(PLAYER, &wrong), "").is_err());
    }

    #[test]
    fn the_pet_is_the_chosen_one() {
        let charms = PLAYER.replace("[2139, 0, 119]", "[411]");
        let pet = r#"{"pet": {"kind": "Moa Bird", "evolution": "Dire"}, "#;
        let (player, _) = made(&team(&charms.replacen('{', pet, 1), "").unwrap());
        let (_, pet) = player.split_once(" pet: Some(").unwrap();
        assert!(pet.contains(" weapon: (20, 32),"), "{pet}");
        assert!(pet.contains(" weapon_kind: Piercing,"), "{pet}");
    }

    #[test]
    fn an_unknown_consumable_is_refused() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        let team = team(PLAYER, r#", "consumables": [7]"#).unwrap();
        assert!(loader.chosen_party(&team).is_err());
    }
}
