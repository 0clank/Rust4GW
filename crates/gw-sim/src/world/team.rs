//! Teams and builds.

use gw_core::{
    AttributeId, Build, Command, Error, HeroBehaviour, HeroId, Instance, MapId, Member, Profession,
    SkillId, SkillSlot, TitleId, WeaponSet,
};

use super::act::follow_distance;
use super::{Value, World};
use crate::scenario::{Character, Effect, SimSkill};
use crate::unit::{Role, Unit, always_on};

const WRONG_PROFESSION: &str = "it is not an attribute of these professions";

/// Points that all ranks up to this one cost together.
fn cost(rank: u32) -> u32 {
    let steps = [1, 2, 3, 4, 5, 6, 7, 9, 11, 13, 16, 20];
    steps.iter().take(rank as usize).sum()
}

/// For the scenario and for tests.
impl World {
    /// What a hero of the party was told to do last.
    pub fn behaviour(&self, hero: HeroId) -> Option<HeroBehaviour> {
        let mut heroes = self.hero_characters.iter();
        let (_, character) = heroes.find(|(id, _)| *id == hero)?;
        character.behaviour
    }

    /// The title that is shown.
    pub fn title(&self) -> Option<TitleId> {
        self.title
    }

    /// The weapon set that was chosen last.
    pub fn weapon_set(&self) -> Option<WeaponSet> {
        self.weapon_set
    }
}

/// Commands.
impl World {
    /// Fails with the reason if it is not possible, also for commands that are not about teams.
    pub(super) fn change_team(&mut self, command: &Command) -> Result<(), &'static str> {
        let in_outpost = || match self.map.instance {
            Instance::Outpost => Ok(()),
            _ => Err("only possible in outposts"),
        };
        match *command {
            Command::AddHero(hero) => {
                in_outpost()?;
                self.add_hero(hero)
            }
            Command::KickHero(hero) => {
                in_outpost()?;
                let mut heroes = self.hero_characters.iter();
                let place = heroes.position(|(id, _)| *id == hero);
                self.kick(place.ok_or("the hero is not in the party")?);
                Ok(())
            }
            Command::KickAllHeroes => {
                in_outpost()?;
                while !self.hero_characters.is_empty() {
                    self.kick(0);
                }
                Ok(())
            }
            // There are no henchmen
            Command::LeaveParty => {
                in_outpost()?;
                self.units.retain(|unit| !unit.is_companion());
                Ok(())
            }
            Command::SetHeroBehaviour { hero, behaviour } => {
                self.changed(Member::Hero(hero))?.0.behaviour = Some(behaviour);
                Ok(())
            }
            Command::ToggleHeroSkill { hero, slot } => {
                let (character, unit) = self.changed(Member::Hero(hero))?;
                let disabled = &mut character.disabled[slot.index()];
                *disabled = !*disabled;
                unit.disabled = character.disabled;
                Ok(())
            }
            Command::LoadSkillbar { of, skills } => {
                in_outpost()?;
                let skills = skills.map(|id| {
                    let id = id.map_or(0, |id| id.0);
                    let mut known = self.known_skills.iter();
                    let known = known.find(|skill| skill.data.id.0 == id);
                    known.map_or_else(|| SimSkill::new(id, Effect::Nothing), SimSkill::clone)
                });
                let (character, unit) = self.changed(of)?;
                character.skills = skills.to_vec();
                unit.set_skills(&character.skills);
                Ok(())
            }
            Command::ChangeSecondProfession { of, to } => {
                in_outpost()?;
                let (character, unit) = self.changed(of)?;
                if character.primary == Some(to) {
                    return Err("it is the first profession already");
                }
                character.secondary = Some(to);
                unit.agent.secondary = Some(to);
                let professions = character.professions_now();
                character
                    .attributes
                    .retain(|(id, _)| has_attribute(&professions, *id));
                Ok(())
            }
            Command::IncreaseAttribute { of, attribute } => {
                in_outpost()?;
                let character = self.changed(of)?.0;
                if !has_attribute(&character.professions_now(), attribute) {
                    return Err(WRONG_PROFESSION);
                }
                let rank = character.rank(attribute);
                if rank == Build::MAX_RANK {
                    return Err("it has the highest rank already");
                }
                let spent: u32 = character
                    .attributes
                    .iter()
                    .map(|(_, rank)| cost(*rank))
                    .sum();
                if spent + cost(rank + 1) - cost(rank) > character.points {
                    return Err("there are not enough points");
                }
                character.set_rank(attribute, rank + 1);
                Ok(())
            }
            Command::DecreaseAttribute { of, attribute } => {
                in_outpost()?;
                let character = self.changed(of)?.0;
                let rank = character.rank(attribute);
                character.set_rank(attribute, rank.checked_sub(1).ok_or("it has rank 0")?);
                Ok(())
            }
            Command::ShowTitle(title) => {
                self.title = title;
                Ok(())
            }
            Command::ChangeWeaponSet(set) => {
                self.weapon_set = Some(set);
                Ok(())
            }
            _ => Err("it does not change the team"),
        }
    }

    /// The player has on what the title that is shown gives, and nothing of any other, and what it has eaten.
    pub(super) fn show_title_and_food(&mut self, index: usize) {
        if index != 0 {
            return;
        }
        let shown = self.title;
        let unit = &mut self.units[index];
        let titles = self.title_effects.iter();
        let titles = titles.map(|(title, skill, stay)| (skill, stay, shown == Some(*title)));
        let has = |skill: &SkillId| unit.effects.iter().any(|it| it.skill == *skill);
        let food = self.food_effects.iter();
        let food = food.map(|(skill, stay)| (skill, stay, has(skill)));
        let all: Vec<_> = titles.chain(food).collect();
        let by = unit.id();
        for (skill, stay, is_wanted) in all {
            let has = unit.staying.iter().position(|it| it.skill == *skill);
            match (has, is_wanted) {
                (None, true) => unit.staying.push(always_on(by, *skill, stay)),
                (Some(place), false) => {
                    unit.staying.remove(place);
                }
                _ => {}
            }
        }
    }

    fn add_hero(&mut self, hero: HeroId) -> Result<(), &'static str> {
        if self.hero_characters.iter().any(|(id, _)| *id == hero) {
            return Err("the hero is in the party already");
        }
        let limit = self.here().map_or(0, |map| map.party_limit);
        if self.party_size() >= limit as usize {
            return Err("the party is full");
        }
        let mut available = self.available_heroes.iter();
        let index = available
            .position(|(id, _)| *id == hero)
            .ok_or("the hero is not unlocked")?;
        let (_, character) = self.available_heroes.remove(index);
        let place = self.party_size();
        let at = self.units[0].agent.position;
        let at = at.towards((place - 1) as f32, follow_distance(place));
        let id = self.new_id();
        let unit = Unit::character(id, Role::Hero { flag: None }, at, &character);
        self.units.insert(place, unit);
        self.hero_characters.push((hero, character));
        Ok(())
    }

    /// The last heroes leave if the outpost has no room for them. Only while nobody has arrived yet.
    // TitleTour.au3: VANQUISHER_INFORMATIONS, "heroes kicked by a small outpost"
    pub(super) fn send_surplus_away(&mut self) {
        let limit = self.maps[self.place].party_limit as usize;
        let room = limit.saturating_sub(1).min(self.hero_characters.len());
        let surplus = self.hero_characters.split_off(room);
        self.available_heroes.extend(surplus);
    }

    /// `place` is counted from 0. The hero keeps its build.
    fn kick(&mut self, place: usize) {
        self.units.remove(place + 1);
        let hero = self.hero_characters.remove(place);
        self.available_heroes.push(hero);
    }

    fn changed(&mut self, of: Member) -> Result<(&mut Character, &mut Unit), &'static str> {
        match of {
            Member::Player => self
                .units
                .first_mut()
                .map(|unit| (&mut self.character, unit)),
            Member::Hero(index) => {
                let character = self.hero_characters.get_mut(index.index());
                let unit = self.units.get_mut(usize::from(index.number()));
                character.map(|(_, character)| character).zip(unit)
            }
        }
        .ok_or("there is no such hero")
    }
}

/// What can be read.
impl World {
    /// `index` is 0 for the player.
    pub(crate) fn read_build(&self, index: usize) -> gw_core::Result<Build> {
        let missing = || Error::Unreadable(format!("the build of hero {index}"));
        match self.late(Value::Build)? {
            Some(view) => view.builds.get(index).cloned().ok_or_else(missing)?,
            None => self.builds().nth(index).ok_or_else(missing)?,
        }
    }

    /// Of the player and the heroes. None while a map loads.
    pub(super) fn builds(&self) -> impl Iterator<Item = gw_core::Result<Build>> {
        let characters = self.hero_characters.iter().map(|(_, character)| character);
        std::iter::once(&self.character)
            .chain(characters)
            .take(self.party_size())
            .map(Character::build)
    }

    pub(crate) fn read_party_limit(&self, map: MapId) -> gw_core::Result<Option<u32>> {
        self.check(Value::PartyLimit)?;
        Ok(self.find_map(map).map(|map| map.party_limit))
    }
}

fn has_attribute(professions: &[Profession], attribute: AttributeId) -> bool {
    let mut all = professions.iter().flat_map(|one| one.attributes());
    all.any(|id| id == attribute)
}

impl Character {
    fn professions_now(&self) -> Vec<Profession> {
        self.primary.into_iter().chain(self.secondary).collect()
    }

    fn rank(&self, attribute: AttributeId) -> u32 {
        let mut attributes = self.attributes.iter();
        attributes
            .find(|(id, _)| *id == attribute)
            .map_or(0, |(_, rank)| *rank)
    }

    fn set_rank(&mut self, attribute: AttributeId, rank: u32) {
        self.attributes.retain(|(id, _)| *id != attribute);
        if rank > 0 {
            self.attributes.push((attribute, rank));
        }
    }

    fn build(&self) -> gw_core::Result<Build> {
        let missing = || Error::Unreadable("a character without a profession".to_owned());
        let mut skills = [None; 8];
        for slot in SkillSlot::all() {
            let skill = self.skills.get(slot.index());
            let id = skill.map(|skill| skill.data.id);
            skills[slot.index()] = id.filter(|id| id.0 != 0);
        }
        Ok(Build {
            primary: self.primary.ok_or_else(missing)?,
            secondary: self.secondary,
            attributes: self.attributes.clone(),
            skills,
        })
    }
}
