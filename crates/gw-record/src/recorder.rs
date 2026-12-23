//! Looks at a game again and again, and writes down what has changed.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufWriter, Write};
use std::time::Duration;

use gw_core::{
    Agent, AgentId, AgentKind, Allegiance, Error, Event, Game, HeroIndex, Instance, Level, MapId,
    Member, Result, SkillId, SkillSlot, Skillbar,
};
use gw_data::{heroes, maps};

use crate::entry::{Entry, Place, Playing, Side, What};

/// Time between two looks.
pub const EVERY: Duration = Duration::from_millis(200);
/// Time between two looks at what changes seldom or matters less.
const SELDOM: Duration = Duration::from_secs(1);

/// In the folder of the program. Git ignores it, because the files can show who plays.
pub const FOLDER: &str = "logs/recordings";

/// A recording that is being written. The name of the character is left out.
pub struct Recorder<W: Write> {
    out: BufWriter<W>,
    character: Option<String>,
    /// On the clock of the game.
    began: Duration,
    map: Option<MapId>,
    seldom: Option<Duration>,
    party: Option<(bool, Vec<Playing>)>,
    known: BTreeMap<AgentId, Known>,
    bars: BTreeMap<usize, Skillbar>,
    effects: BTreeMap<usize, BTreeSet<SkillId>>,
    target: Option<AgentId>,
}

/// An agent as it was written last.
struct Known {
    place: Place,
    is_dead: bool,
    skill: Option<SkillId>,
}

impl<W: Write> Recorder<W> {
    /// `now` is the clock of the game, and `clock` the time since 1970. `bot` is the name and the file of the bot.
    pub fn start(
        out: W,
        now: Duration,
        clock: Duration,
        bot: Option<(&str, &str)>,
        character: Option<&str>,
    ) -> Result<Self> {
        let mut recorder = Self {
            out: BufWriter::new(out),
            character: character.filter(|name| !name.is_empty()).map(str::to_owned),
            began: now,
            map: None,
            seldom: None,
            party: None,
            known: BTreeMap::new(),
            bars: BTreeMap::new(),
            effects: BTreeMap::new(),
            target: None,
        };
        let start = What::Start {
            format: "Rust4GW recording".into(),
            version: 1,
            clock: clock.as_millis() as u64,
            bot: bot.map(|(name, _)| name.into()),
            file: bot.map(|(_, file)| file.into()),
        };
        recorder.write(now, start)?;
        recorder.flush()?;
        Ok(recorder)
    }

    /// Writes what is new. What cannot be read just now is left out until the next look. Fails only if the game was closed or
    /// the file cannot be written.
    pub fn look(&mut self, game: &dyn Game) -> Result<()> {
        let now = game.now();
        let Some(map) = read(game.map())? else {
            return Ok(());
        };
        if !map.loaded || map.instance == Instance::Loading {
            // The next map can be the same again, with other agents
            self.forget();
            return Ok(());
        }
        if self.map != Some(map.id) {
            self.forget();
            self.map = Some(map.id);
            let what = What::Map {
                id: map.id.0,
                name: maps::display_name(map.id).map(str::to_owned),
                explorable: map.instance == Instance::Explorable,
            };
            self.write(now, what)?;
        }
        let is_seldom = self.seldom.is_none_or(|last| now >= last + SELDOM);
        if is_seldom {
            self.seldom = Some(now);
            self.look_at_party(game, now)?;
        }
        // In a town there are many strangers, and nothing that matters
        self.look_at_agents(game, now, map.instance == Instance::Explorable, is_seldom)?;
        if map.instance == Instance::Explorable {
            self.look_at_skills(game, now)?;
        }
        self.flush()
    }

    /// Something that the bot reports.
    pub fn hears(&mut self, now: Duration, event: &Event) -> Result<()> {
        let what = match event {
            Event::Message { level, text } => What::Message {
                level: match level {
                    Level::Debug => "debug",
                    Level::Info => "info",
                    Level::Warning => "warning",
                    Level::Error => "error",
                }
                .into(),
                text: self.without_name(text),
            },
            Event::Step {
                number,
                total,
                name,
            } => What::Step {
                number: *number,
                total: *total,
                name: name.clone(),
            },
            Event::DialogSent(id) => What::Dialog { id: id.0 },
            Event::ChestOpened => What::Chest,
            Event::Waiting => What::User { plays: true },
            Event::GoingOn => What::User { plays: false },
        };
        self.write(now, what)?;
        self.flush()
    }

    pub fn end(mut self, now: Duration, result: &Result<()>) -> Result<()> {
        let error = result.as_ref().err();
        let error = error.map(|error| self.without_name(&error.to_string()));
        self.write(now, What::End { error })?;
        self.flush()
    }

    fn without_name(&self, text: &str) -> String {
        match &self.character {
            Some(name) => text.replace(name, "<character>"),
            None => text.to_owned(),
        }
    }

    fn forget(&mut self) {
        self.map = None;
        self.seldom = None;
        self.party = None;
        self.known.clear();
        self.bars.clear();
        self.effects.clear();
        self.target = None;
    }

    fn look_at_party(&mut self, game: &dyn Game, now: Duration) -> Result<()> {
        let Some(party) = read(game.party())? else {
            return Ok(());
        };
        let player = read(game.player_id())?;
        let mut members = Vec::new();
        for member in 0..=party.heroes.len().min(7) {
            let Some(build) = read(game.build(who(member)))? else {
                // Heroes of other players have none. For the others there is another look soon
                continue;
            };
            let hero = member
                .checked_sub(1)
                .and_then(|index| party.heroes.get(index));
            let names = [Some(build.primary), build.secondary];
            let attributes = build.attributes.iter().map(|(id, rank)| {
                let name = gw_data::skills::attribute_name(gw_data::AttributeId(id.0));
                (name.map_or(id.to_string(), str::to_owned), *rank)
            });
            members.push(Playing {
                member,
                agent: match hero {
                    Some(hero) => hero.agent.map(|agent| agent.0),
                    None => player.map(|agent| agent.0),
                },
                hero: hero.map(|hero| {
                    let name = heroes::by_id(hero.hero).map(|hero| hero.display_name);
                    name.map_or(hero.hero.to_string(), str::to_owned)
                }),
                professions: names.iter().flatten().map(|it| it.name().into()).collect(),
                attributes: attributes.collect(),
                skills: build
                    .skills
                    .map(|skill| skill.map_or(0, |id| id.0))
                    .to_vec(),
                skill_names: build.skills.map(|skill| skill.and_then(name)).to_vec(),
            });
        }
        let party = Some((party.hard_mode, members));
        if self.party != party {
            self.party = party;
            if let Some((hard_mode, members)) = self.party.clone() {
                self.write(now, What::Party { hard_mode, members })?;
            }
        }
        Ok(())
    }

    fn look_at_agents(
        &mut self,
        game: &dyn Game,
        now: Duration,
        with_others: bool,
        is_seldom: bool,
    ) -> Result<()> {
        let Some(player) = read(game.player_id())? else {
            return Ok(());
        };
        let Some(agents) = read(game.agents())? else {
            return Ok(());
        };
        let mut places = Vec::new();
        let mut in_sight = BTreeSet::new();
        for agent in agents {
            let Some(side) = side(&agent, player) else {
                continue;
            };
            let is_own = matches!(side, Side::Me | Side::Hero);
            if !is_own && !with_others {
                continue;
            }
            in_sight.insert(agent.id);
            let place = place(&agent);
            let is_new = !self.known.contains_key(&agent.id);
            if is_new {
                let seen = What::Seen {
                    agent: agent.id.0,
                    side,
                    model: agent.model.0,
                    level: agent.level,
                    profession: agent.primary.map(|it| it.name().into()),
                    boss: agent.is_boss(),
                };
                self.write(now, seen)?;
                places.push(place);
            }
            let known = self.known.entry(agent.id).or_insert(Known {
                place,
                is_dead: false,
                skill: None,
            });
            if known.place != place && (is_own || is_seldom) {
                known.place = place;
                places.push(place);
            }
            let id = agent.id.0;
            let mut news = Vec::new();
            if known.is_dead != agent.is_dead() {
                known.is_dead = agent.is_dead();
                news.push(match known.is_dead {
                    true => What::Died { agent: id },
                    false => What::Revived { agent: id },
                });
            }
            if known.skill != agent.skill {
                known.skill = agent.skill;
                news.extend(agent.skill.map(|skill| What::Casts {
                    agent: id,
                    skill: skill.0,
                    name: name(skill),
                }));
            }
            for what in news {
                self.write(now, what)?;
            }
        }
        if !places.is_empty() {
            self.write(now, What::Places { all: places })?;
        }
        // A bad agent is missing for a moment, so do not believe it at every look
        if is_seldom {
            let gone: Vec<_> = self.known.keys().copied().collect();
            let gone: Vec<_> = gone
                .into_iter()
                .filter(|id| !in_sight.contains(id))
                .collect();
            if !gone.is_empty() {
                self.known.retain(|id, _| in_sight.contains(id));
                let agents = gone.iter().map(|id| id.0).collect();
                self.write(now, What::Gone { agents })?;
            }
        }
        if let Some(target) = read(game.target())?
            && target != self.target
        {
            self.target = target;
            let agent = target.map(|id| id.0);
            self.write(now, What::Target { agent })?;
        }
        Ok(())
    }

    fn look_at_skills(&mut self, game: &dyn Game, now: Duration) -> Result<()> {
        let Some((_, members)) = &self.party else {
            return Ok(());
        };
        let members: Vec<_> = members.iter().map(|it| (it.member, it.agent)).collect();
        for (member, agent) in members {
            if let Some(bar) = read(game.skillbar(who(member)))? {
                let before = self.bars.insert(member, bar.clone());
                for slot in SkillSlot::all() {
                    let used = bar.slot(slot);
                    let was_ready = before.as_ref().is_some_and(|bar| {
                        bar.slot(slot).recharged && bar.slot(slot).skill == used.skill
                    });
                    if let Some(skill) = used.skill.filter(|_| was_ready && !used.recharged) {
                        let what = What::Recharges {
                            agent,
                            member,
                            slot: slot.number(),
                            skill: skill.0,
                            name: name(skill),
                        };
                        self.write(now, what)?;
                    }
                }
            }
            if let Some(effects) = read(game.effects(who(member)))? {
                let effects: BTreeSet<_> = effects.iter().map(|effect| effect.skill).collect();
                let before = self
                    .effects
                    .insert(member, effects.clone())
                    .unwrap_or_default();
                for skill in before.symmetric_difference(&effects) {
                    let what = What::Effect {
                        member,
                        skill: skill.0,
                        name: name(*skill),
                        on: effects.contains(skill),
                    };
                    self.write(now, what)?;
                }
            }
        }
        Ok(())
    }

    fn write(&mut self, now: Duration, what: What) -> Result<()> {
        let t = now.saturating_sub(self.began).as_millis() as u64;
        serde_json::to_writer(&mut self.out, &Entry { t, what }).map_err(cannot_write)?;
        self.out.write_all(b"\n").map_err(cannot_write)
    }

    /// After each look, so that a program that is closed loses nothing.
    fn flush(&mut self) -> Result<()> {
        self.out.flush().map_err(cannot_write)
    }
}

fn cannot_write(error: impl std::fmt::Display) -> Error {
    Error::Failed(format!("the recording cannot be written: {error}"))
}

/// `None` for what cannot be read just now.
pub(crate) fn read<T>(result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(Error::GameClosed) => Err(Error::GameClosed),
        Err(_) => Ok(None),
    }
}

fn who(member: usize) -> Member {
    let hero = u8::try_from(member).ok().and_then(HeroIndex::new);
    hero.map_or(Member::Player, Member::Hero)
}

fn name(skill: SkillId) -> Option<String> {
    gw_data::skills::info(skill).map(|skill| skill.name.into())
}

/// `None` for what does not matter in a recording, such as items and animals.
fn side(agent: &Agent, player: AgentId) -> Option<Side> {
    if agent.kind != AgentKind::Living {
        return None;
    }
    match agent.allegiance {
        _ if agent.id == player => Some(Side::Me),
        _ if agent.is_mine() => Some(Side::Hero),
        Allegiance::Team => Some(Side::Party),
        Allegiance::Foe => Some(Side::Foe),
        Allegiance::Spirit => Some(Side::Spirit),
        Allegiance::Minion => Some(Side::Minion),
        Allegiance::Npc => Some(Side::Npc),
        Allegiance::Animal | Allegiance::Other(_) => None,
    }
}

fn place(agent: &Agent) -> Place {
    // Somebody who is alive never shows 0
    let percent = |part: f32| (part * 100.0).ceil().clamp(0.0, 100.0) as u8;
    Place {
        a: agent.id.0,
        x: agent.position.x.round() as i32,
        y: agent.position.y.round() as i32,
        hp: percent(agent.health),
        en: agent.is_mine().then(|| percent(agent.energy)),
        fx: agent.effects,
        kd: agent.is_knocked_down(),
    }
}
