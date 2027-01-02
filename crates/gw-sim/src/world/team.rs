//! Teams and builds.

use std::sync::Arc;

use gw_core::{
    AgentId, AttributeId, Build, Command, Error, HeroBehaviour, HeroId, Instance, MapId, Member,
    PartyHenchman, Position, Profession, SkillId, SkillSlot, TitleId, WeaponSet,
};

use super::act::follow_distance;
use super::{Value, World};
use crate::fight::Stay;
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
            Command::AddHenchman(henchman) => {
                in_outpost()?;
                self.hire(henchman)
            }
            Command::KickHenchman(henchman) => {
                in_outpost()?;
                let place = self.hired().position(|it| it.agent == henchman);
                self.dismiss(place.ok_or("the henchman is not in the party")?);
                Ok(())
            }
            Command::LeaveParty => {
                in_outpost()?;
                while !self.henchmen.is_empty() {
                    self.dismiss(0);
                }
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
                    let id = id.filter(|id| match of {
                        Member::Player => self.knows(*id),
                        Member::Hero(_) => !self.lacking.contains(id),
                    });
                    let id = id.map_or(0, |id| id.0);
                    let mut known = self.known_skills.iter();
                    let known = known.find(|skill| skill.data.id.0 == id);
                    known.map_or_else(|| SimSkill::new(id, Effect::Nothing), SimSkill::clone)
                });
                let (character, unit) = self.changed(of)?;
                character.skills = skills.to_vec();
                for other in &mut character.other_sets {
                    other.skills = skills.to_vec();
                }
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

    /// What the player always has on, and whether it is so now: what the title that is shown gives, and nothing of any other, and what
    /// it has eaten.
    fn titles_and_food(&self) -> impl Iterator<Item = (SkillId, &Stay, bool)> {
        let titles = self.here().into_iter().flat_map(|map| &map.title_effects);
        let shown = self.title;
        let titles = titles.map(move |(title, skill, stay)| (*skill, stay, shown == Some(*title)));
        let effects = &self.units[0].effects;
        let food = self.food_effects.iter();
        titles.chain(food.map(|(skill, stay)| {
            let has_eaten = effects.iter().any(|it| it.skill == *skill);
            (*skill, stay, has_eaten)
        }))
    }

    /// Whether [`Self::show_title_and_food`] changes nothing.
    pub(super) fn shows_title_and_food(&self) -> bool {
        let staying = &self.units[0].staying;
        self.titles_and_food()
            .all(|(skill, _, is_wanted)| staying.iter().any(|it| it.skill == skill) == is_wanted)
    }

    /// The player has on what [`Self::titles_and_food`] says.
    pub(super) fn show_title_and_food(&mut self, index: usize) {
        if index != 0 || self.shows_title_and_food() {
            return;
        }
        let all = self.titles_and_food();
        let all: Vec<_> = all
            .map(|(skill, stay, so)| (skill, stay.clone(), so))
            .collect();
        let unit = &mut self.units[index];
        let by = unit.id();
        for (skill, stay, is_wanted) in all {
            let has = unit.staying.iter().position(|it| it.skill == skill);
            match (has, is_wanted) {
                (None, true) => unit.staying.push(always_on(by, skill, &stay)),
                (Some(place), false) => {
                    unit.staying.remove(place);
                }
                _ => {}
            }
        }
    }

    /// The player gets a hero, as from a quest, and can take it along from now on. Nothing happens if it has the hero already.
    pub fn gain_hero(&mut self, hero: HeroId, is: Character) {
        let mut all = self.hero_characters.iter().chain(&self.available_heroes);
        if all.all(|(id, _)| *id != hero) {
            self.known_skills.extend(is.skills.iter().cloned());
            self.available_heroes.push((hero, is));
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
        // The henchmen stay behind the heroes
        let place = self.commanded();
        let at = self.units[0].agent.position;
        let at = at.towards((place - 1) as f32, follow_distance(place));
        let id = self.new_id();
        let unit = Unit::character(id, Role::Hero { flag: None }, at, &character);
        self.units.insert(place, unit);
        self.hero_characters.push((hero, character));
        Ok(())
    }

    /// The last of the party leave if the outpost has no room for them. Only while nobody has arrived yet.
    // TitleTour.au3: VANQUISHER_INFORMATIONS, "heroes kicked by a small outpost"
    pub(super) fn send_surplus_away(&mut self) {
        let limit = self.maps[self.place].party_limit as usize;
        let room = limit.saturating_sub(1).min(self.hero_characters.len());
        let surplus = self.hero_characters.split_off(room);
        self.available_heroes.extend(surplus);
        let room = limit.saturating_sub(1 + self.hero_characters.len());
        self.henchmen.truncate(room);
    }

    fn hire(&mut self, henchman: AgentId) -> Result<(), &'static str> {
        if self.hired().any(|it| it.agent == henchman) {
            return Err("the henchman is in the party already");
        }
        let place = self.for_hire.iter().position(|id| *id == henchman);
        let map = self.here();
        let found = map.zip(place).and_then(|(map, place)| {
            let offered = map.henchmen.get(place)?;
            Some((offered.clone(), map.party_limit as usize))
        });
        let ((name, character), limit) = found.ok_or("there is no such henchman")?;
        if self.party_size() >= limit {
            return Err("the party is full");
        }
        let place = self.party_size();
        let at = self.units[0].agent.position;
        let at = at.towards((place - 1) as f32, follow_distance(place));
        let unit = Unit::character(henchman, Role::Hero { flag: None }, at, &character);
        self.units.insert(place, unit);
        self.henchmen.push((name, character));
        Ok(())
    }

    /// `place` is counted from 0, among the henchmen.
    fn dismiss(&mut self, place: usize) {
        self.units.remove(self.commanded() + place);
        self.henchmen.remove(place);
    }

    /// Those in the party. None while a map loads.
    pub(super) fn hired(&self) -> impl Iterator<Item = PartyHenchman> {
        let units = self.units.iter().skip(1 + self.hero_characters.len());
        let henchmen = self.henchmen.iter().zip(units);
        henchmen.map(|((_, character), unit)| PartyHenchman {
            agent: unit.id(),
            profession: character.primary,
            level: character.level.into(),
        })
    }

    /// On arrival in an outpost: whoever is not there leaves, and the others are now as they are there.
    // https://wiki.guildwars.com/wiki/Henchman
    pub(super) fn change_henchmen(&mut self) {
        let here = self.maps[self.place].henchmen.clone();
        let is_there = |(name, _): &(Arc<str>, Character)| {
            let mut here = here.iter();
            here.find(|(other, _)| other == name).cloned()
        };
        self.henchmen = self.henchmen.iter().filter_map(is_there).collect();
    }

    /// Those of the party come to a map with the player. In an outpost, the others can be hired.
    pub(super) fn bring_henchmen(&mut self, at: Position) {
        let heroes = self.hero_characters.len();
        for index in 0..self.henchmen.len() {
            let number = 1 + heroes + index;
            let id = self.id_of_member(number);
            let place = at.towards((number - 1) as f32, follow_distance(number));
            let is = &self.henchmen[index].1;
            let unit = Unit::character(id, Role::Hero { flag: None }, place, is);
            self.units.push(unit);
        }
        let offered = self.here().map_or(0, |map| map.henchmen.len());
        self.for_hire = (0..offered).map(|_| self.new_id()).collect();
        for (place, henchman) in self.henchmen.iter().enumerate() {
            let here = self.maps[self.place].henchmen.iter();
            let same = here.zip(&mut self.for_hire);
            for ((name, _), id) in same {
                if *name == henchman.0 {
                    *id = self.units[1 + heroes + place].id();
                }
            }
        }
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
            .take(self.commanded())
            .map(Character::build)
    }

    pub(crate) fn read_henchmen(&self) -> gw_core::Result<Vec<AgentId>> {
        self.check(Value::Party)?;
        self.check_loaded(None)?;
        Ok(self.for_hire.clone())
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
