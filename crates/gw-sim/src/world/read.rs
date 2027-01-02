//! What the game client can read, and how commands get in.

use std::time::Duration;

use gw_core::{
    Agent, AgentId, Command, Error, ExactDistrict, Factions, FightMessage, FightNews, HeroId,
    MapState, Party, PartyHero, Result, Skill, SkillId, Skillbar, TitleId, Vanquish, Walkable,
    WalkableMark, WeaponSet, range,
};

use super::{Happened, Value, View, World};
use crate::scenario::Map;
use crate::unit::Unit;
use crate::{Ground, ms};

impl World {
    pub(crate) fn read_ping(&self) -> Result<Duration> {
        self.check(Value::Ping)?;
        Ok(self.current_ping().max(ms(10)))
    }

    fn current_ping(&self) -> Duration {
        let more = (2 * self.ping_varies).mul_f32(self.ping_now);
        (self.ping + more).saturating_sub(self.ping_varies)
    }

    pub(crate) fn read_weapon_set(&self) -> Result<Option<WeaponSet>> {
        self.check(Value::WeaponSet)?;
        Ok(self.worn_set())
    }

    pub(crate) fn read_map(&self) -> Result<MapState> {
        let late = self.late(Value::Map)?;
        Ok(late.map_or(self.map, |view| view.map))
    }

    pub(crate) fn read_player_id(&self) -> Result<AgentId> {
        match self.late(Value::Player)? {
            Some(view) => view.player.clone(),
            None => self.player_id(),
        }
    }

    pub(crate) fn read_agent(&self, id: AgentId) -> Result<Option<Agent>> {
        Ok(match self.late(Value::Agents)? {
            Some(view) => view.agents.iter().find(|agent| agent.id == id).cloned(),
            None => self
                .find(id)
                .map(|index| &self.units[index])
                .filter(|unit| self.is_in_sight(unit))
                .map(|unit| unit.shown(self.now)),
        })
    }

    pub(crate) fn read_agents(&self) -> Result<Vec<Agent>> {
        Ok(match self.late(Value::Agents)? {
            Some(view) => view.agents.clone(),
            None => self.shown(|unit| self.is_in_sight(unit)),
        })
    }

    pub(crate) fn read_target(&self) -> Result<Option<AgentId>> {
        let late = self.late(Value::Target)?;
        self.check_loaded(late)?;
        Ok(late.map_or(self.target, |view| view.target))
    }

    pub(crate) fn read_party(&self) -> Result<Party> {
        match self.late(Value::Party)? {
            Some(view) => view.party.clone(),
            None => self.party(),
        }
    }

    pub(crate) fn read_own_heroes(&self) -> Result<Vec<HeroId>> {
        if self.closed {
            return Err(Error::GameClosed);
        }
        let all = self.hero_characters.iter().chain(&self.available_heroes);
        Ok(all.map(|(hero, _)| *hero).collect())
    }

    pub(crate) fn read_whispers(&self) -> Result<Option<u32>> {
        if self.closed {
            return Err(Error::GameClosed);
        }
        Ok(self.whispers)
    }

    pub(crate) fn read_fight_news(&self, after: Option<u32>) -> Result<Option<FightNews>> {
        if self.closed {
            return Err(Error::GameClosed);
        }
        let Some(fights) = &self.fights else {
            return Ok(None);
        };
        let count = fights.len() as u32;
        let new = fights.iter().skip(after.unwrap_or(count) as usize);
        Ok(Some(FightNews {
            count,
            missed: 0,
            all: new
                .map(|&(at, id, what)| FightMessage {
                    ago: self.now - at,
                    id,
                    what,
                })
                .collect(),
        }))
    }

    pub(crate) fn read_party_id(&self) -> Result<u32> {
        self.check(Value::Party)?;
        self.check_loaded(None)?;
        Ok(self.party_id)
    }

    pub(crate) fn read_district(&self) -> Result<ExactDistrict> {
        self.check_loaded(None)?;
        Ok(self.district)
    }

    /// `index` is 0 for the player.
    fn shown_skillbar(&self, unit: &Unit) -> Skillbar {
        unit.skillbar(self.now.saturating_sub(self.shows_ready_after))
    }

    pub(crate) fn read_skillbar(&self, index: usize) -> Result<Skillbar> {
        let late = self.late(Value::Skillbar)?;
        self.check_loaded(late)?;
        let missing = || Error::Unreadable(format!("the skill bar of hero {index}"));
        match late {
            Some(view) => view.skillbars.get(index).cloned().ok_or_else(missing),
            None if index < self.commanded() => Ok(self.shown_skillbar(&self.units[index])),
            None => Err(missing()),
        }
    }

    pub(crate) fn read_skill(&self, id: SkillId) -> Result<Skill> {
        self.check(Value::Skill)?;
        std::iter::once(&self.character)
            .chain(self.hero_characters.iter().map(|(_, hero)| hero))
            .flat_map(|character| &character.skills)
            // Those of a transformation too
            .chain(&self.known_skills)
            // And those of a form that one of the party has for a while
            .chain(
                self.units
                    .iter()
                    .take(self.party_size())
                    .flat_map(|unit| unit.skills.iter().map(|slot| &*slot.skill)),
            )
            .find(|skill| skill.data.id == id && id.0 != 0)
            .map(|skill| Skill {
                energy: skill.listed_energy.unwrap_or(skill.data.energy),
                ..skill.data.clone()
            })
            .ok_or_else(|| Error::Unreadable(format!("skill {id}")))
    }

    pub(crate) fn read_vanquish(&self) -> Result<Vanquish> {
        match self.late(Value::Vanquish)? {
            Some(view) => view.vanquish.clone(),
            None => self.vanquish(),
        }
    }

    pub(crate) fn read_factions(&self) -> Result<Factions> {
        let late = self.late(Value::Factions)?;
        Ok(late.map_or(self.factions, |view| view.factions))
    }

    pub(crate) fn read_experience(&self) -> Result<u32> {
        self.check(Value::Experience)?;
        Ok(self.experience)
    }

    pub(crate) fn read_title_points(&self, title: TitleId) -> Result<u32> {
        self.check(Value::Titles)?;
        let points = self.title_points.iter().find(|(id, _)| *id == title);
        Ok(points.map_or(0, |(_, points)| *points))
    }

    pub(crate) fn read_cinematic(&self) -> Result<bool> {
        self.check(Value::Cinematic)?;
        Ok(self.cinematic.is_some())
    }

    pub(crate) fn read_walkable(&self) -> Result<Walkable> {
        let map = self.map_with_ground()?;
        let mut walkable = map.1.walkable();
        let exits = map.0.exits.iter().filter(|exit| exit.has_portal);
        let exits = exits.map(|exit| exit.at);
        walkable.exits = Some(exits.chain(map.0.closed_exits.iter().copied()).collect());
        Ok(walkable)
    }

    pub(crate) fn read_walkable_mark(&self) -> Result<WalkableMark> {
        self.map_with_ground()?;
        Ok(WalkableMark(vec![self.place as u32, self.ground_changes]))
    }

    pub(crate) fn read_closed_planes(&self) -> Result<Vec<u32>> {
        Ok(self.map_with_ground()?.1.closed().collect())
    }

    /// Each plane lies 100 over the one before and rises by 1 for each 10 to the east.
    pub(crate) fn note_heights(&mut self, points: &[(gw_core::Position, u32)]) -> Result<()> {
        self.map_with_ground()?;
        let points = points.iter().take(gw_core::MOST_HEIGHTS);
        let height =
            |(at, plane): &(gw_core::Position, u32)| Some(*plane as f32 * 100.0 + at.x / 10.0);
        self.heights = Some(points.map(height).collect());
        Ok(())
    }

    pub(crate) fn read_heights(&self) -> Result<Option<Vec<Option<f32>>>> {
        self.map_with_ground()?;
        Ok(self.heights.clone())
    }

    fn map_with_ground(&self) -> Result<(&Map, &Ground)> {
        self.check(Value::Walkable)?;
        self.check_loaded(None)?;
        let map = self.here();
        map.and_then(|map| Some((map, map.ground.as_ref()?)))
            .ok_or_else(|| Error::Unreadable("the walkable ground: this map has none".to_owned()))
    }

    pub(crate) fn receive(&mut self, command: &Command) -> Result<()> {
        if self.closed {
            return Err(Error::GameClosed);
        }
        let loss = self
            .losses
            .iter_mut()
            .find(|loss| loss.left > 0 && (loss.which)(command));
        let lost = loss.is_some();
        if let Some(loss) = loss {
            loss.left -= 1;
        } else {
            let takes = match self.commands_take {
                Some((least, most)) => least + (most - least).mul_f32(self.dice.roll()),
                None => self.current_ping(),
            };
            self.commands.push_back((self.now + takes, command.clone()));
        }
        self.happened(Happened::Received {
            command: command.clone(),
            lost,
        });
        Ok(())
    }

    pub(super) fn check(&self, value: Value) -> Result<()> {
        if self.closed {
            return Err(Error::GameClosed);
        }
        if self
            .unreadable
            .iter()
            .any(|(unreadable, until)| *unreadable == value && *until > self.now)
        {
            return Err(Error::Unreadable(format!("{value:?}")));
        }
        Ok(())
    }

    /// The view to take the value from if it is late.
    pub(super) fn late(&self, value: Value) -> Result<Option<&View>> {
        self.check(value)?;
        let Some((_, by)) = self.late.iter().find(|(late, _)| *late == value) else {
            return Ok(None);
        };
        let time = self.now.saturating_sub(*by);
        let after = self.history.partition_point(|view| view.at <= time);
        Ok(self.history.get(after.saturating_sub(1)))
    }

    pub(super) fn check_loaded(&self, view: Option<&View>) -> Result<()> {
        let map = view.map_or(self.map, |view| view.map);
        if map.loaded {
            Ok(())
        } else {
            Err(Error::NotLoaded)
        }
    }

    fn player_id(&self) -> Result<AgentId> {
        self.units.first().map(Unit::id).ok_or(Error::NotLoaded)
    }

    fn party(&self) -> Result<Party> {
        self.check_loaded(None)?;
        let heroes = self.hero_characters.iter().zip(&self.units[1..]);
        Ok(Party {
            heroes: heroes
                .map(|((hero, _), unit)| PartyHero {
                    hero: *hero,
                    agent: Some(unit.id()),
                })
                .collect(),
            players: 1 + self.units.iter().filter(|unit| unit.is_companion()).count() as u32,
            henchmen: self.hired().collect(),
            hard_mode: self.hard_mode,
            defeated: self.defeated,
        })
    }

    /// Nothing is counted outside a vanquish, and the game has 0 there.
    fn vanquish(&self) -> Result<Vanquish> {
        self.check_loaded(None)?;
        let left = self.units.iter().filter(|unit| unit.is_left_to_kill());
        Ok(Vanquish {
            killed: self.killed,
            left: if self.is_vanquish {
                left.count() as u32
            } else {
                0
            },
        })
    }

    pub(super) fn view(&self) -> View {
        let party = &self.units[..self.commanded()];
        View {
            at: self.now,
            map: self.map,
            player: self.player_id(),
            agents: self.shown(|unit| self.is_in_sight(unit)),
            target: self.target,
            party: self.party(),
            skillbars: party.iter().map(|unit| self.shown_skillbar(unit)).collect(),
            builds: self.builds().collect(),
            vanquish: self.vanquish(),
            factions: self.factions,
            bags: super::items::shown_bags(&self.bags),
            gold: self.gold,
            effects: party.iter().map(|unit| unit.effects.clone()).collect(),
            maintained: party.iter().map(|unit| unit.maintained.clone()).collect(),
        }
    }

    pub(super) fn shown(&self, which: impl Fn(&Unit) -> bool) -> Vec<Agent> {
        let units = self.units.iter().filter(|unit| which(unit));
        units.map(|unit| unit.shown(self.now)).collect()
    }

    /// The party always is, others as far as https://wiki.guildwars.com/wiki/Range says.
    fn is_in_sight(&self, unit: &Unit) -> bool {
        unit.is_party() || self.units[0].distance_to(unit) <= range::exact::PARTY
    }
}
