//! A party that somebody has put together, instead of one from a recording. The build editor in `tools/build-editor` writes these files.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use gw_core::HeroId;
use gw_record::Worn;
use gw_record::world::{self, SeenBuild};
use gw_sim::Character;
use serde::Deserialize;

use super::{Answer, Loader, profession_of};

/// The player and seven heroes.
const MOST_MEMBERS: usize = 8;
const SLOTS: usize = 8;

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
            if member.health == 0 {
                return Err("somebody without health".into());
            }
        }
        Ok(())
    }

    fn builds(&self) -> impl Iterator<Item = (Option<HeroId>, SeenBuild)> {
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
                ..SeenBuild::default()
            };
            (member.hero.map(HeroId), build)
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
        for (hero, build) in team.builds() {
            let character = self.character(&build, &consumables)?;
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

    #[test]
    fn an_unknown_consumable_is_refused() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        let team = team(PLAYER, r#", "consumables": [7]"#).unwrap();
        assert!(loader.chosen_party(&team).is_err());
    }
}
