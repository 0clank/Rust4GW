//! The builds that a bot file recommends, and how they are written. No GPUI in here.

use std::collections::BTreeSet;

use gw_core::{Profession, SkillId};
use gw_data::skills;
use gw_json::OwnTeam;
use gw_json::format::{Bot, HeroSetup, PartySetup, Player};
use gw_json::template::Template;

/// Of a bot, or of one of its variants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Builds {
    /// What the character can be. Empty if any will do.
    pub player: Vec<Player>,
    pub party: PartySetup,
    /// Whether the user's own team can play.
    pub own_team: OwnTeam,
}

impl Builds {
    pub fn of(bot: &Bot) -> Self {
        Self {
            player: bot.player.clone(),
            party: bot.party.clone(),
            own_team: OwnTeam::of(bot),
        }
    }

    /// The heroes for a character of this profession.
    pub fn heroes(&self, player: Option<&Player>) -> impl Iterator<Item = &HeroSetup> {
        let profession = player.and_then(|player| player.profession);
        let fits = move |hero: &&HeroSetup| hero.with.is_none() || hero.with == profession;
        self.party.heroes.iter().filter(fits)
    }

    /// All that can be seen of them, for every profession.
    pub fn skills(&self) -> BTreeSet<SkillId> {
        let player = self.player.iter().filter_map(|one| one.build.as_ref());
        let heroes = self.party.heroes.iter();
        let heroes = heroes.filter_map(|hero| hero.build.as_ref());
        let builds = player.chain(heroes);
        builds
            .flat_map(|build| build.template.skills)
            .flatten()
            .collect()
    }
}

/// `Kahmu or Melonni`, or `Any paragon`.
pub fn hero_name(hero: &HeroSetup) -> String {
    let mut names: Vec<_> = hero.heroes.iter().map(|one| one.display_name).collect();
    let any = hero
        .profession
        .map(|profession| format!("any {}", profession.name()));
    names.extend(any.as_deref());
    let names = names.join(" or ");
    let mut letters = names.chars();
    let first = letters.next().map(|letter| letter.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

pub fn profession_name(profession: Profession) -> String {
    let name = profession.name();
    name[..1].to_ascii_uppercase() + &name[1..]
}

// BotsHub-Builds.au3: BUILDS_PROFESSION_SHORT_NAMES
pub fn short_name(profession: Profession) -> &'static str {
    match profession {
        Profession::Warrior => "W",
        Profession::Ranger => "R",
        Profession::Monk => "Mo",
        Profession::Necromancer => "N",
        Profession::Mesmer => "Me",
        Profession::Elementalist => "E",
        Profession::Assassin => "A",
        Profession::Ritualist => "Rt",
        Profession::Paragon => "P",
        Profession::Dervish => "D",
    }
}

/// `Assassin / Warrior`
// BotsHub-Builds.au3: ProfessionsText
pub fn professions(template: &Template) -> String {
    let secondary = template.secondary.map(profession_name);
    let names = [Some(profession_name(template.primary)), secondary];
    names.into_iter().flatten().collect::<Vec<_>>().join(" / ")
}

/// `A/W`, or only the profession if the bot leaves the build open.
pub fn short(player: &Player) -> String {
    if let Some(build) = &player.build {
        let template = &build.template;
        let names = [Some(template.primary), template.secondary];
        let names = names.into_iter().flatten().map(short_name);
        return names.collect::<Vec<_>>().join("/");
    }
    player.profession.map_or("Any".into(), profession_name)
}

/// `12 Shadow Arts, 9 Tactics`, the highest first.
// BotsHub-Builds.au3: AttributesText
pub fn attributes(template: &Template) -> String {
    let mut attributes = template.attributes.clone();
    attributes.sort_by_key(|(_, rank)| std::cmp::Reverse(*rank));
    let texts = attributes.into_iter().map(|(id, rank)| {
        let name = skills::attribute_name(id).map(str::to_owned);
        let name = name.unwrap_or_else(|| format!("Attribute {}", id.0));
        format!("{rank} {name}")
    });
    texts.collect::<Vec<_>>().join(", ")
}

/// What to wear and to hold, one text for each line.
pub fn equipment(player: &Player) -> Vec<String> {
    let mut lines = player
        .equipment
        .as_ref()
        .map(|it| it.lines())
        .unwrap_or_default();
    let set = player
        .weapon_set
        .map(|set| format!("Starts with weapon set {set}"));
    lines.extend(set);
    lines
}

pub fn skill_name(id: SkillId) -> String {
    let info = skills::info(id);
    info.map_or_else(|| format!("Skill {id}"), |info| info.name.to_owned())
}

/// For a skill without a picture: `SF` for Shadow Form, `Ae` for Aegis.
// BotsHub-Builds.au3: SkillInitials
pub fn initials(name: &str) -> String {
    let words = name.split(|letter: char| !letter.is_ascii_alphabetic() && letter != '\'');
    let words = words.map(|word| word.trim_start_matches('\''));
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    if let [word] = words[..] {
        return word.chars().take(2).collect();
    }
    let small = ["of", "the", "a", "an", "and", "to", "in", "on", "with"];
    let words = words.into_iter().filter(|word| !small.contains(word));
    let letters = words.filter_map(|word| word.chars().next()).take(3);
    letters.map(|letter| letter.to_ascii_uppercase()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_json::template;

    #[test]
    fn a_build_is_written_as_in_the_game() {
        // JadeBrotherhood.au3: JB_HERO_SKILLBAR. The ranks are checked by hand in gw-json
        let template = template::read("OQijEqmMKODbe8O2Efjrx0bWMA").unwrap();
        assert_eq!(professions(&template), "Paragon / Ritualist");
        assert_eq!(
            attributes(&template),
            "12 Command, 10 Restoration Magic, 8 Leadership"
        );
    }

    #[test]
    fn initials_leave_out_small_words_and_signs() {
        let all = [
            ("Shadow Form", "SF"),
            ("Aegis", "Ae"),
            ("Heart of Shadow", "HS"),
            ("\"I Am Unstoppable!\"", "IAU"),
        ];
        for (name, short) in all {
            assert_eq!(initials(name), short);
        }
    }
}
