//! New levels from experience, and a party that fights by what it is at the moment.

use std::sync::Arc;

use gw_core::{AttributeId, HeroId, Item, Profession, SkillId, SkillSlot};

use super::{Happened, World};
use crate::scenario::Character;

/// Nobody gets higher.
pub(super) const HIGHEST: u8 = 20;
/// Experience for the second level, and how much more each further one takes than the one before.
// https://wiki.guildwars.com/wiki/Experience
const FIRST_LEVEL: u32 = 2_000;
const MORE_EACH: u32 = 600;
/// After level 20 a skill point takes no more than that.
const MOST_EACH: u32 = 15_000;
/// https://wiki.guildwars.com/wiki/Health
const HEALTH_OF_LEVEL: u32 = 20;

/// What the player or a hero is at the moment, to work out how it fights.
#[derive(Clone, Debug)]
pub struct Sheet {
    /// `None` for the player.
    pub hero: Option<HeroId>,
    pub level: u8,
    /// It fights as if it had level 20 and the best armor, see [`crate::Map::lifts`].
    pub is_lifted: bool,
    pub primary: Option<Profession>,
    pub secondary: Option<Profession>,
    pub ranks: Vec<(AttributeId, u32)>,
    /// In the order of the bar.
    pub skills: [Option<SkillId>; 8],
    /// What the player wears and holds. Empty for a hero.
    pub worn: Vec<Item>,
}

/// Works out how somebody fights. `None`: as before.
pub(crate) type Maker = Arc<dyn Fn(&Sheet) -> Option<Character> + Send + Sync>;

/// Experience that the next level takes, or the next skill point.
fn needed_for_next(level: u32) -> u32 {
    (FIRST_LEVEL + MORE_EACH * level.saturating_sub(1)).min(MOST_EACH)
}

/// The level that a character without any other help has with so much experience. It goes on after level 20 as if there were more, and
/// each gives a skill point.
fn level_with(experience: u32) -> u32 {
    let (mut level, mut left) = (1, experience);
    while let Some(rest) = left.checked_sub(needed_for_next(level)) {
        (level, left) = (level + 1, rest);
    }
    level
}

/// Attribute points that come with this level.
// https://wiki.guildwars.com/wiki/Attribute_point
fn points_of(level: u32) -> u32 {
    match level {
        2..=10 => 5,
        11..=15 => 10,
        16..=20 => 15,
        _ => 0,
    }
}

impl World {
    /// Gives the player the levels for experience that it has just got.
    pub(super) fn get_levels(&mut self, before: u32) {
        if self.maker.is_none() {
            return;
        }
        for level in level_with(before) + 1..=level_with(self.experience) {
            if let Some(book) = &mut self.skill_book {
                book.points += 1;
                book.earned += 1;
            }
            if level > u32::from(HIGHEST) {
                continue;
            }
            self.character.level = level as u8;
            self.character.points += points_of(level);
            if !self.is_lifted {
                self.character.health += HEALTH_OF_LEVEL;
            }
            let player = self.units.first_mut();
            if let Some(player) = player.filter(|_| !self.is_lifted) {
                player.agent.level = level as u8;
                player.change_most_by(HEALTH_OF_LEVEL as i32, 0);
            }
            self.happened(Happened::NewLevel(level as u8));
        }
    }

    /// Before the party fights somewhere: its builds, levels and gear may have changed since the last time.
    pub(super) fn make_party_anew(&mut self) {
        let Some(maker) = self.maker.clone() else {
            return;
        };
        let worn = self.read_worn_items().unwrap_or_default();
        let lifts = self.here().is_some_and(|map| map.lifts);
        self.is_lifted = lifts && self.character.level < HIGHEST;
        let player = self.character.made_anew(&maker, None, worn, self.is_lifted);
        if let Some(player) = player {
            self.character = player;
        }
        for (hero, character) in &mut self.hero_characters {
            if let Some(made) = character.made_anew(&maker, Some(*hero), Vec::new(), false) {
                *character = made;
            }
        }
    }
}

impl Character {
    fn made_anew(
        &self,
        maker: &Maker,
        hero: Option<HeroId>,
        worn: Vec<Item>,
        is_lifted: bool,
    ) -> Option<Self> {
        let mut skills = [None; 8];
        for slot in SkillSlot::all() {
            let id = self.skills.get(slot.index()).map(|skill| skill.data.id);
            skills[slot.index()] = id.filter(|id| id.0 != 0);
        }
        let made = maker(&Sheet {
            hero,
            level: self.level,
            is_lifted,
            primary: self.primary,
            secondary: self.secondary,
            ranks: self.attributes.clone(),
            skills,
            worn,
        })?;
        // What the user has decided stays as it is
        Some(Self {
            primary: self.primary,
            secondary: self.secondary,
            level: self.level,
            points: self.points,
            attributes: self.attributes.clone(),
            disabled: self.disabled,
            behaviour: self.behaviour,
            ..made
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_take_the_experience_of_the_wiki() {
        // https://wiki.guildwars.com/wiki/Experience
        for (level, experience) in [(2, 2_000), (10, 39_600), (20, 140_600), (22, 168_000)] {
            assert_eq!(level_with(experience), level);
            assert_eq!(level_with(experience - 1), level - 1);
        }
        // 15,000 each from there on
        assert_eq!(level_with(182_600 + 15_000), 24);
    }

    #[test]
    fn all_levels_together_give_the_attribute_points_of_the_wiki() {
        // https://wiki.guildwars.com/wiki/Attribute_point
        assert_eq!((2..=20).map(points_of).sum::<u32>(), 170);
    }
}
