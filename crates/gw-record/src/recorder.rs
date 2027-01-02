//! Looks at a game again and again, and writes down what has changed.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::Duration;

use gw_core::{
    Agent, AgentId, AgentKind, Allegiance, AttributeId, Command, Edge, Error, Event, FightMessage,
    FightNews, Game, HeroIndex, Instance, Item, Level, MapId, Member, ModelId, Position, Result,
    SkillId, SkillSlot, Skillbar, TitleId, Told, Trapezoid, Vanquish, Walkable, range,
};
use gw_data::{MODS, TITLES, heroes, maps};

use crate::entry::{Entry, Ground, Place, Playing, Side, Stats, What, Worn};
use crate::ground;

mod heights;
mod talks;

use heights::Climb;
use talks::Talks;

/// Time between two looks. Short, so that two hits are seldom seen as one.
pub const EVERY: Duration = Duration::from_millis(100);
/// Time between two places of somebody who only walks.
const WALKING: Duration = Duration::from_millis(200);
/// An effect that began this much later was used again.
const RENEWED: Duration = Duration::from_millis(200);
/// Time between two looks at what changes seldom or matters less.
const SELDOM: Duration = Duration::from_secs(1);
/// For a moment after a map has loaded, the ground can still be that of the map before.
const LOADED: Duration = Duration::from_secs(3);
/// How often the ground is read if something is wrong with it. That takes a while.
const TRIES: u32 = 5;
/// Foes of a kind can hold different things. The items of so many of each are read on a map: all items of the game have to be
/// looked at each time.
const OF_A_KIND: u32 = 6;
/// Others this close to the player are written at each look.
const CLOSE: f32 = range::WIDE_PLAYER_AGGRO;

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
    /// Items on the ground, and how often each was read. With [`TRIES`] it is done.
    dropped: BTreeMap<AgentId, u32>,
    vanquish: Option<Vanquish>,
    bars: BTreeMap<usize, Skillbar>,
    /// With the time at which each began.
    effects: BTreeMap<usize, BTreeMap<SkillId, Duration>>,
    target: Option<AgentId>,
    morale: BTreeMap<usize, i32>,
    worn: bool,
    /// How often the items of each hero were looked for.
    hero_tries: BTreeMap<usize, u32>,
    /// Of how many foes of each kind the items were read.
    foes_read: BTreeMap<ModelId, u32>,
    /// Where the ground of each map is written, if that is wanted.
    ground_folder: Option<PathBuf>,
    /// How often the ground of this map was read, and since when the player is seen here.
    ground_tries: u32,
    closed_planes: Vec<u32>,
    climb: Option<Climb>,
    arrived: Duration,
    fights: Fights,
    talks: Talks,
}

/// Whether the server tells about fights.
#[derive(Default)]
struct Fights {
    asked: bool,
    /// So many messages have been read.
    count: Option<u32>,
    /// There was a hit among them.
    works: bool,
    /// One after the other. With [`TRIES`] it is given up.
    failures: u32,
}

/// An agent as it was written last.
struct Known {
    /// Its kind, if it is a foe whose items were not read yet.
    unread_foe: Option<ModelId>,
    place: Place,
    written: Duration,
    is_dead: bool,
    skill: Option<SkillId>,
    stats: Option<Stats>,
    /// State and animation.
    moves: Option<(u32, u32)>,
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
            dropped: BTreeMap::new(),
            vanquish: None,
            bars: BTreeMap::new(),
            effects: BTreeMap::new(),
            target: None,
            morale: BTreeMap::new(),
            worn: false,
            hero_tries: BTreeMap::new(),
            foes_read: BTreeMap::new(),
            ground_folder: None,
            ground_tries: 0,
            closed_planes: Vec::new(),
            climb: None,
            arrived: now,
            fights: Fights::default(),
            talks: Talks::default(),
        };
        let start = What::Start {
            format: "Rust4GW recording".into(),
            version: 1,
            clock: clock.as_millis() as u64,
            bot: bot.map(|(name, _)| name.into()),
            file: bot.map(|(_, file)| file.into()),
            program: Some(env!("CARGO_PKG_VERSION").into()),
        };
        recorder.write(now, start)?;
        recorder.flush()?;
        Ok(recorder)
    }

    /// Writes the ground of each map that has no file in this folder yet.
    pub fn with_ground_in(mut self, folder: PathBuf) -> Self {
        self.ground_folder = Some(folder);
        self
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
            self.arrived = now;
            let what = What::Map {
                id: map.id.0,
                name: maps::display_name(map.id).map(str::to_owned),
                explorable: map.instance == Instance::Explorable,
                since: read(game.instance_time())?.map(|time| time.as_millis() as u64),
            };
            self.write(now, what)?;
        }
        let is_seldom = self.seldom.is_none_or(|last| now >= last + SELDOM);
        if is_seldom {
            self.seldom = Some(now);
            self.look_at_party(game, now)?;
        }
        // In a town there are many strangers, and only the NPCs matter
        self.look_at_agents(game, now, map.instance == Instance::Explorable, is_seldom)?;
        if map.instance == Instance::Explorable {
            self.look_at_skills(game, now)?;
            self.look_at_fights(game, now)?;
            if is_seldom {
                self.look_at_vanquish(game, now)?;
                self.look_at_worn(game, now)?;
                self.look_at_foe(game, now)?;
            }
        }
        if is_seldom {
            let is_town = map.instance != Instance::Explorable;
            self.look_at_ground(game, now, map.id, is_town)?;
            self.look_at_doors(game, now)?;
        }
        self.look_at_heights(game, now)?;
        self.look_at_talks(game, now, is_seldom)?;
        self.flush()
    }

    /// Names and dialogs of NPCs, and what they sell.
    fn look_at_talks(&mut self, game: &dyn Game, now: Duration, is_seldom: bool) -> Result<()> {
        for mut what in self.talks.look(game, now, is_seldom)? {
            // An NPC can call the player by name
            if let What::Talk { text, offers, .. } = &mut what {
                let offers = offers.iter_mut().filter_map(|offer| offer.text.as_mut());
                for text in offers.chain(text) {
                    *text = self.without_name(text);
                }
            }
            self.write(now, what)?;
        }
        Ok(())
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
            Event::DialogSent(id) => {
                self.talks.answered(now, *id);
                What::Dialog { id: id.0 }
            }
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
        self.dropped.clear();
        self.vanquish = None;
        self.bars.clear();
        self.effects.clear();
        self.target = None;
        self.morale.clear();
        self.worn = false;
        self.hero_tries.clear();
        self.foes_read.clear();
        self.ground_tries = 0;
        self.closed_planes.clear();
        self.climb = None;
        self.talks.forget();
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
            let with_runes = read(game.full_ranks(who(member)))?.unwrap_or_default();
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
                attributes: ranks(&build.attributes),
                with_runes: ranks(&with_runes),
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
        if with_others {
            self.look_at_drops(game, now, &agents)?;
        }
        let me = agents.iter().find(|agent| agent.id == player);
        let me = me.map(|me| me.position);
        let hits_are_told = self.fights.works;
        let mut places = Vec::new();
        let mut in_sight = BTreeSet::new();
        for agent in agents {
            let Some(side) = side(&agent, player) else {
                continue;
            };
            let is_own = matches!(side, Side::Me | Side::Hero);
            if !is_own && !with_others && side != Side::Npc {
                continue;
            }
            in_sight.insert(agent.id);
            let place = place(&agent);
            let is_new = !self.known.contains_key(&agent.id);
            if is_new {
                if matches!(side, Side::Npc | Side::Animal) {
                    self.talks.meets(agent.id);
                }
                if side == Side::Foe {
                    self.talks.meets_foe(agent.id, agent.model);
                }
                let seen = What::Seen {
                    agent: agent.id.0,
                    side,
                    model: agent.model.0,
                    level: agent.level,
                    profession: agent.primary.map(|it| it.name().into()),
                    secondary: agent.secondary.map(|it| it.name().into()),
                    boss: agent.is_boss(),
                };
                self.write(now, seen)?;
                places.push(place);
            }
            let known = self.known.entry(agent.id).or_insert(Known {
                unread_foe: (side == Side::Foe).then_some(agent.model),
                place,
                written: now,
                is_dead: false,
                skill: None,
                stats: None,
                moves: None,
            });
            // What matters in a fight can be over within a second
            let is_close = me.is_some_and(|me| me.distance_to(agent.position) <= CLOSE);
            let is_in_fight = place.f || known.place.f || is_close;
            // At once, but a step can wait for the next look. So can health, if the server tells about each hit
            let is_change = (place.fx, place.kd, place.f)
                != (known.place.fx, known.place.kd, known.place.f)
                || !hits_are_told && (place.h, place.hp) != (known.place.h, known.place.hp);
            let only_health = place
                == Place {
                    h: place.h,
                    hp: place.hp,
                    ..known.place
                };
            // The first hit and the last one matter at once
            let is_turn = (place.hp == 100) != (known.place.hp == 100)
                || (place.hp == 0) != (known.place.hp == 0);
            let pause = match hits_are_told && only_health {
                true => SELDOM,
                false => WALKING,
            };
            let is_due = is_change || is_turn || now >= known.written + pause;
            if known.place != place && is_due && (is_own || is_seldom || is_in_fight) {
                known.place = place;
                known.written = now;
                places.push(place);
            }
            let id = agent.id.0;
            let mut news = Vec::new();
            let stats = stats(&agent);
            if known.stats != Some(stats) {
                known.stats = Some(stats);
                news.push(What::Stats { agent: id, stats });
            }
            let moves = (agent.model_state, agent.animation);
            if with_others && (is_own || place.f) && known.moves != Some(moves) {
                known.moves = Some(moves);
                news.push(What::Moves {
                    agent: id,
                    state: moves.0,
                    animation: moves.1,
                });
            }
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

    /// Each item once. Its numbers can come a moment after the item.
    fn look_at_drops(&mut self, game: &dyn Game, now: Duration, agents: &[Agent]) -> Result<()> {
        for agent in agents.iter().filter(|agent| agent.kind == AgentKind::Item) {
            let tries = self.dropped.entry(agent.id).or_default();
            if *tries >= TRIES {
                continue;
            }
            *tries += 1;
            let Some(item) = read(game.item_on_ground(agent.id))?.flatten() else {
                continue;
            };
            *tries = TRIES;
            let dropped = What::Dropped {
                agent: agent.id.0,
                model: item.model.0,
                kind: item.kind,
                rarity: item.rarity,
                quantity: item.quantity,
                x: agent.position.x.round() as i32,
                y: agent.position.y.round() as i32,
                owner: agent.owner.map(|owner| owner.0),
                mods: worn(&item).mods,
            };
            self.write(now, dropped)?;
        }
        Ok(())
    }

    fn look_at_vanquish(&mut self, game: &dyn Game, now: Duration) -> Result<()> {
        let Some(vanquish) = read(game.vanquish())? else {
            return Ok(());
        };
        let Vanquish { killed, left } = vanquish;
        // Both are 0 where nothing is counted
        if killed + left > 0 && self.vanquish.replace(vanquish) != Some(vanquish) {
            self.write(now, What::Vanquish { killed, left })?;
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
                let points = |bar: &Skillbar| bar.slots.each_ref().map(|slot| slot.adrenaline);
                if points(&bar) != before.as_ref().map(points).unwrap_or_default() {
                    let points = points(&bar);
                    self.write(now, What::Adrenaline { member, points })?;
                }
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
                let lasts: BTreeMap<_, _> = effects
                    .iter()
                    .filter_map(|effect| Some((effect.skill, effect.duration?.as_millis() as u64)))
                    .collect();
                let effects: BTreeMap<_, _> = effects
                    .iter()
                    .map(|effect| (effect.skill, effect.began))
                    .collect();
                let before = self
                    .effects
                    .insert(member, effects.clone())
                    .unwrap_or_default();
                let skills: BTreeSet<_> = before.keys().chain(effects.keys()).collect();
                for skill in skills {
                    let was_renewed = match (before.get(skill), effects.get(skill)) {
                        (Some(before), Some(now)) => *now > *before + RENEWED,
                        _ => true,
                    };
                    if !was_renewed {
                        continue;
                    }
                    let what = What::Effect {
                        member,
                        skill: skill.0,
                        name: name(*skill),
                        on: effects.contains_key(skill),
                        lasts: lasts.get(skill).copied(),
                    };
                    self.write(now, what)?;
                }
            }
        }
        Ok(())
    }

    /// What the server says about fights. If that does not work, the recording goes on without it and says so once.
    fn look_at_fights(&mut self, game: &dyn Game, now: Duration) -> Result<()> {
        if self.fights.failures >= TRIES {
            return Ok(());
        }
        let news = match self.fight_news(game) {
            Ok(news) => news,
            Err(Error::GameClosed) => return Err(Error::GameClosed),
            Err(error) => {
                self.fights.failures += 1;
                if self.fights.failures < TRIES {
                    return Ok(());
                }
                self.fights.works = false;
                let text = format!("hits are only seen by the health: {error}");
                let level = "warning".into();
                return self.write(now, What::Message { level, text });
            }
        };
        let has_hit = |it: &FightMessage| matches!(it.what, Told::Hit { .. });
        self.fights.failures = 0;
        self.fights.count = Some(news.count);
        self.fights.works |= news.all.iter().any(has_hit);
        if news.missed > 0 {
            let messages = news.missed;
            self.write(now, What::Missed { messages })?;
        }
        // The messages from before this map name agents that are others here
        let here = read(game.instance_time())?;
        let is_here = |it: &FightMessage| here.is_none_or(|here| it.ago <= here);
        for message in news.all.into_iter().filter(is_here) {
            let id = message.id;
            let name = message.name().map(str::to_owned);
            let ago = message.ago.as_millis() as u64;
            let whole = |at: Position| (at.x.round() as i32, at.y.round() as i32);
            let told = |agent: AgentId, target: Option<AgentId>, value| What::Told {
                agent: agent.0,
                target: target.map(|target| target.0),
                name: name.clone(),
                id,
                value,
                ago,
            };
            let what = match message.what {
                Told::Hit { target, by, part } => {
                    let stats = self.known.get(&target).and_then(|known| known.stats);
                    let most = stats.map(|stats| stats.max_health).filter(|most| *most > 0);
                    let most = most.filter(|_| message.is_health());
                    What::Hit {
                        agent: target.0,
                        by: by.0,
                        name,
                        id,
                        part,
                        points: most.map(|most| (part * most as f32).round() as i32),
                        ago,
                    }
                }
                Told::Did { agent, value } => told(agent, None, value.into()),
                Told::DidTo {
                    agent,
                    target,
                    value,
                } => told(agent, Some(target), value.into()),
                Told::Number { agent, value } => told(agent, None, value.into()),
                Told::Projectile {
                    agent,
                    to,
                    kind,
                    is_attack,
                } => What::Projectile {
                    agent: agent.0,
                    x: whole(to).0,
                    y: whole(to).1,
                    kind,
                    attack: is_attack,
                    ago,
                },
                Told::EffectAt {
                    agent,
                    at,
                    plane,
                    effect,
                    more,
                } => What::EffectAt {
                    agent: agent.0,
                    x: whole(at).0,
                    y: whole(at).1,
                    p: plane,
                    effect,
                    more,
                    ago,
                },
            };
            self.write(now, what)?;
        }
        Ok(())
    }

    fn fight_news(&mut self, game: &dyn Game) -> Result<FightNews> {
        if !self.fights.asked {
            game.send(&Command::WatchFights)?;
            self.fights.asked = true;
        }
        let news = game.fight_news(self.fights.count)?;
        news.ok_or_else(|| Error::Failed("the messages of the server do not arrive".into()))
    }

    fn look_at_worn(&mut self, game: &dyn Game, now: Duration) -> Result<()> {
        let members = self.party.iter().flat_map(|(_, members)| members);
        let members: Vec<_> = members.map(|it| it.member).collect();
        for &member in &members {
            if let Some(percent) = read(game.morale(who(member)))?
                && self.morale.insert(member, percent) != Some(percent)
            {
                self.write(now, What::Morale { member, percent })?;
            }
        }
        for member in members.into_iter().filter(|member| *member > 0) {
            self.look_at_hero(game, now, member)?;
        }
        // All items have to be looked at, so only once on each map
        if !self.worn
            && let Some(items) = read(game.worn_items())?
        {
            self.worn = true;
            let items = items.iter().map(worn).collect();
            self.write(now, What::Worn { items })?;
            let mut points = BTreeMap::new();
            for (name, id) in TITLES.iter() {
                if let Some(has) = read(game.title_points(TitleId(id.0)))?.filter(|has| *has > 0) {
                    points.insert(name.to_owned(), has);
                }
            }
            self.write(now, What::Titles { points })?;
        }
        Ok(())
    }

    /// Once for each hero on a map. If nothing is found, that is written after some tries.
    fn look_at_hero(&mut self, game: &dyn Game, now: Duration, member: usize) -> Result<()> {
        let tries = self.hero_tries.entry(member).or_default();
        let Member::Hero(hero) = who(member) else {
            return Ok(());
        };
        if *tries >= TRIES {
            return Ok(());
        }
        *tries += 1;
        let found = read(game.hero_items(hero))?.unwrap_or_default();
        if found.items.is_empty() && *tries < TRIES {
            return Ok(());
        }
        *tries = TRIES;
        let what = What::HeroWorn {
            member,
            weapon: found.weapon.map(|id| id.0),
            offhand: found.offhand.map(|id| id.0),
            items: found.items.iter().map(worn).collect(),
        };
        self.write(now, what)
    }

    /// One foe at a time, because all items have to be looked at, and only in a fight, when everybody is close and has the weapon
    /// in hand.
    fn look_at_foe(&mut self, game: &dyn Game, now: Duration) -> Result<()> {
        let foes_read = &self.foes_read;
        let next = self.known.iter_mut().find_map(|(id, known)| {
            let kind = known
                .unread_foe
                .filter(|_| known.place.f && !known.is_dead)?;
            let count = foes_read.get(&kind).copied().unwrap_or_default();
            (count < OF_A_KIND).then_some((*id, kind, known))
        });
        let Some((id, kind, known)) = next else {
            return Ok(());
        };
        known.unread_foe = None;
        let Some(found) = read(game.held_items(id))? else {
            return Ok(());
        };
        let count = self.foes_read.entry(kind).or_default();
        *count += 1;
        let is_empty = found.weapon.is_none() && found.offhand.is_none() && found.items.is_empty();
        if is_empty && *count > 1 {
            return Ok(());
        }
        let what = What::FoeHolds {
            agent: id.0,
            weapon: found.weapon.map(|id| id.0),
            offhand: found.offhand.map(|id| id.0),
            items: found.items.iter().map(worn).collect(),
        };
        self.write(now, what)
    }

    /// Once for each map, and only what is complete. A mission takes the place of its outpost, which has the same number.
    fn look_at_ground(
        &mut self,
        game: &dyn Game,
        now: Duration,
        map: MapId,
        is_town: bool,
    ) -> Result<()> {
        let Some(folder) = &self.ground_folder else {
            return Ok(());
        };
        if self.ground_tries >= TRIES || now < self.arrived + LOADED {
            return Ok(());
        }
        self.ground_tries += 1;
        let is_known = |path: PathBuf| match ground::read(&path) {
            // Of a mission, or of a version of this program before there were heights
            Ok((ground, of_town)) if of_town || !is_town => {
                of_town == is_town && !ground.heights.is_empty()
            }
            _ => true,
        };
        if ground::find(folder, map.0).is_some_and(is_known) {
            self.ground_tries = TRIES;
            return Ok(());
        }
        let Some(player) = read(game.player_id())? else {
            return Ok(());
        };
        let Some(player) = read(game.agent(player))?.flatten() else {
            return Ok(());
        };
        let Some(walkable) = read(game.walkable())? else {
            return Ok(());
        };
        // Ground without the player is that of another map
        let is_here = |it: &Trapezoid| it.plane == player.plane && holds(it, player.position);
        if walkable.complete && walkable.trapezoids.iter().any(is_here) {
            self.ground_tries = TRIES;
            let name = maps::display_name(map);
            let ground = rounded(&walkable);
            // The heights take a while, and may never come
            if let Err(error) = ground::write(folder, map.0, name, is_town, &ground) {
                let text = format!("The ground of the map cannot be written: {error}");
                let level = "warning".into();
                return self.write(now, What::Message { level, text });
            }
            self.climb = Some(Climb::new(map, is_town, ground, &walkable));
        }
        Ok(())
    }

    fn look_at_doors(&mut self, game: &dyn Game, now: Duration) -> Result<()> {
        // Before that, they can be those of the last map
        if now < self.arrived + LOADED {
            return Ok(());
        }
        match read(game.closed_planes())? {
            Some(closed) if closed != self.closed_planes => {
                self.closed_planes.clone_from(&closed);
                self.write(now, What::Doors { closed })
            }
            _ => Ok(()),
        }
    }

    /// Asks for the heights of the ground that was written just now, and puts them into its file when all are there.
    fn look_at_heights(&mut self, game: &dyn Game, now: Duration) -> Result<()> {
        let Some(folder) = &self.ground_folder else {
            return Ok(());
        };
        let Some(climb) = &mut self.climb else {
            return Ok(());
        };
        let why = match climb.look(game, now) {
            Ok(false) => return Ok(()),
            Ok(true) => {
                let (map, is_town) = (climb.map, climb.is_town);
                let name = maps::display_name(map);
                let written = ground::write(folder, map.0, name, is_town, climb.finish());
                written.err().map(|error| error.to_string())
            }
            Err(Error::GameClosed) => return Err(Error::GameClosed),
            Err(error) => Some(error.to_string()),
        };
        self.climb = None;
        let Some(why) = why else {
            return Ok(());
        };
        let text = format!("The ground of the map is recorded without heights: {why}");
        let level = "warning".into();
        self.write(now, What::Message { level, text })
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

/// `None` for what does not matter in a recording, such as items.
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
        Allegiance::Animal => Some(Side::Animal),
        Allegiance::Other(_) => None,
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
        h: (agent.health * agent.max_health as f32).round() as u32,
        v: agent.speed().round() as u32,
        r: agent
            .rotation
            .1
            .atan2(agent.rotation.0)
            .to_degrees()
            .round() as i32,
        p: agent.plane,
        f: agent.is_fighting(),
    }
}

fn ranks(ranks: &[(AttributeId, u32)]) -> BTreeMap<String, u32> {
    let named = ranks.iter().map(|(id, rank)| {
        let name = gw_data::skills::attribute_name(gw_data::AttributeId(id.0));
        (name.map_or(id.to_string(), str::to_owned), *rank)
    });
    named.collect()
}

/// Whether a point is on the piece, or within a step of it.
fn holds(piece: &Trapezoid, at: Position) -> bool {
    const STEP: f32 = 50.0;
    let (top, bottom) = (piece.top, piece.bottom);
    let part = ((at.y - bottom.y) / (top.y - bottom.y).max(1.0)).clamp(0.0, 1.0);
    let side = |bottom: f32, top: f32| bottom + (top - bottom) * part;
    (bottom.y - STEP..=top.y + STEP).contains(&at.y)
        && (side(bottom.left, top.left) - STEP..=side(bottom.right, top.right) + STEP)
            .contains(&at.x)
}

pub(crate) fn rounded(walkable: &Walkable) -> Ground {
    let edge = |it: Edge| [it.y, it.left, it.right].map(|it| it.round() as i32);
    let pieces = walkable.trapezoids.iter();
    let exits = walkable.exits.iter().flatten();
    Ground {
        pieces: pieces
            .map(|it| (it.plane, edge(it.top), edge(it.bottom)))
            .collect(),
        links: walkable.links.clone(),
        exits: exits
            .map(|it| (it.x.round() as i32, it.y.round() as i32))
            .collect(),
        heights: Vec::new(),
    }
}

fn digits(mods: &[u8]) -> String {
    mods.iter().map(|byte| format!("{byte:02X}")).collect()
}

/// As a recording has it.
pub fn worn(item: &Item) -> Worn {
    let digits = digits(&item.mods);
    // The numbers come before the two bytes that say what they are.
    // Utils-Storage.au3: GetItemMaxDmg, GetItemMinDmg, GWA2.au3: GetItemReq
    let (mods, _) = item.mods.as_chunks::<4>();
    let find = |kind: [u8; 2]| {
        let mut mods = mods.iter();
        mods.find_map(|&[one, two, high, low]| ([high, low] == kind).then_some((one, two)))
    };
    // Each modifier has 8 digits, and an upgrade begins with one
    let starts = || (0..mods.len()).filter_map(|place| digits.get(8 * place..));
    let upgrades = MODS
        .iter()
        .filter(|(_, wanted)| wanted.0.len() >= 8 && starts().any(|it| it.starts_with(wanted.0)));
    Worn {
        model: item.model.0,
        kind: item.kind,
        sets: item.equipped,
        damage: find([0xA8, 0xA7]),
        shield: find([0xB8, 0xA7]).map(|(_, armor)| armor),
        needs: find([0x98, 0x27]).map_or(0, |(rank, _)| rank),
        customised: item.is_customised,
        upgrades: upgrades
            .map(|(name, _)| name.trim_start_matches("STRUCT_").to_owned())
            .collect(),
        mods: digits,
    }
}

fn stats(agent: &Agent) -> Stats {
    // Rounding, so that a number that only trembles is not written again and again
    let hundredths = |number: f32| (number * 100.0).round() / 100.0;
    let thousandths = |number: f32| (number * 1000.0).round() / 1000.0;
    Stats {
        max_health: agent.max_health,
        max_energy: agent.max_energy,
        attack_time: thousandths(agent.attack_time),
        attack_factor: hundredths(agent.attack_factor),
        weapon: agent.weapon_type,
        health_regeneration: thousandths(agent.health_regeneration),
        energy_regeneration: thousandths(agent.energy_regeneration),
        overcast: hundredths(agent.overcast),
    }
}
