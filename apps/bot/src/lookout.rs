//! Watches a game while a bot plays, for the map in the window: where the party is, where it has been, and which foes were seen.
//! It has a thread and a way to the game of its own, like a recording, and only reads.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use gw_core::{
    AgentId, AgentKind, Allegiance, ClientId, Error, Game, Instance, MapId, Position, Result,
    Vanquish, range,
};

use crate::landscape::Landscape;
use crate::worker::SharedClients;

/// Time between two looks.
const EVERY: Duration = Duration::from_millis(500);
/// For a moment after a map has loaded, the ground can still be that of the map before.
const LOADED: Duration = Duration::from_secs(3);
/// How often the ground is asked for on a map. That takes a while.
const TRIES: u32 = 5;
/// The way has a point after so many units.
pub const STEP: f32 = 150.;
/// A living foe that was last seen this close is gone if it is not there any more. Others are only too far away.
pub const SURELY_SEEN: f32 = range::COMPASS - 1_000.;
/// So many pictures are kept, for bots that go to the same maps again and again.
const PICTURES: usize = 4;

/// What there is to show about the map a character is on.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub map: MapId,
    pub player: Position,
    /// Cosine and sine of the direction it looks in.
    pub looks: (f32, f32),
    /// Where the heroes are.
    pub party: Vec<Position>,
    pub foes: Vec<Foe>,
    /// Where the player has been, without the time before the bot began.
    pub way: Vec<Position>,
    /// Only in hard mode.
    pub vanquish: Option<Vanquish>,
    /// How much of the ground was in sight, from 0 to 1. `None` in outposts, and as long as the ground is not known.
    pub explored: Option<f32>,
}

impl Seen {
    pub fn killed(&self) -> usize {
        match self.vanquish {
            Some(vanquish) => vanquish.killed as usize,
            None => self.foes.iter().filter(|foe| foe.is_dead).count(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foe {
    /// Where it was seen last.
    pub at: Position,
    pub is_dead: bool,
    pub is_boss: bool,
}

#[derive(Debug)]
pub enum MapNews {
    /// `None` if nobody knows the ground.
    Ground(Option<Arc<Landscape>>),
    Seen(Box<Seen>),
    /// There will be nothing more, because of this.
    Failed(String),
}

/// The last pictures, for all clients, each with whether it is of an outpost.
pub type Pictures = Arc<Mutex<VecDeque<(bool, Arc<Landscape>)>>>;

/// Looks at one game again and again.
pub struct Lookout {
    /// The folder of the program.
    home: PathBuf,
    pictures: Pictures,
    map: Option<(MapId, Instance)>,
    /// On the clock of the game.
    arrived: Duration,
    tries: u32,
    ground: Option<Arc<Landscape>>,
    foes: BTreeMap<AgentId, Foe>,
    way: Vec<Position>,
    /// The squares of the ground that were in sight.
    explored: HashSet<usize>,
    last: Option<Seen>,
}

impl Lookout {
    pub fn new(home: PathBuf, pictures: Pictures) -> Self {
        Self {
            home,
            pictures,
            map: None,
            arrived: Duration::ZERO,
            tries: 0,
            ground: None,
            foes: BTreeMap::new(),
            way: Vec::new(),
            explored: HashSet::new(),
            last: None,
        }
    }

    /// What is new. What cannot be read just now is left out until the next look, and fails only if the game was closed.
    pub fn look(&mut self, game: &dyn Game) -> Result<Vec<MapNews>> {
        let mut news = Vec::new();
        let Some(map) = read(game.map())?.filter(|map| map.loaded) else {
            return Ok(news);
        };
        let Some(player) = read(game.player_id())? else {
            return Ok(news);
        };
        let Some(agents) = read(game.agents())? else {
            return Ok(news);
        };
        let Some(player) = agents.iter().find(|agent| agent.id == player) else {
            return Ok(news);
        };
        let now = game.now();
        // The same map again is a new one if nobody is where they were
        let jumped = self
            .way
            .last()
            .is_some_and(|last| last.distance_to(player.position) > range::COMPASS);
        if self.map != Some((map.id, map.instance)) || jumped {
            self.map = Some((map.id, map.instance));
            self.arrived = now;
            self.tries = 0;
            self.ground = None;
            self.foes.clear();
            self.way.clear();
            self.explored.clear();
            news.push(MapNews::Ground(None));
        }
        let at = player.position;
        if self.ground.is_none() && self.tries < TRIES {
            let is_outpost = map.instance != Instance::Explorable;
            self.ground = self.find_ground(game, map.id, is_outpost, at, now)?;
            if self.ground.is_some() {
                news.push(MapNews::Ground(self.ground.clone()));
            }
        }
        if self
            .way
            .last()
            .is_none_or(|last| last.distance_to(at) >= STEP)
        {
            self.way.push(at);
        }

        let foes = agents.iter().filter(|agent| {
            agent.kind == AgentKind::Living
                && agent.allegiance == Allegiance::Foe
                && !agent.is_spirit()
        });
        let there: BTreeMap<_, _> = foes
            .map(|foe| {
                let seen = Foe {
                    at: foe.position,
                    is_dead: foe.is_dead(),
                    is_boss: foe.is_boss(),
                };
                (foe.id, seen)
            })
            .collect();
        // The bodies of the dead go away, and still count
        self.foes.retain(|id, foe| {
            foe.is_dead || there.contains_key(id) || foe.at.distance_to(at) > SURELY_SEEN
        });
        self.foes.extend(there);

        let is_out = map.instance == Instance::Explorable;
        let explored = self.ground.as_ref().filter(|_| is_out).map(|ground| {
            let squares = ground.squares();
            let in_sight = squares.iter().enumerate();
            let in_sight = in_sight.filter(|(_, it)| it.distance_to(at) < range::COMPASS);
            self.explored.extend(in_sight.map(|(place, _)| place));
            self.explored.len() as f32 / squares.len().max(1) as f32
        });
        let vanquish = match is_out {
            true => read(game.vanquish())?.filter(|it| it.killed + it.left > 0),
            false => None,
        };
        let heroes = read(game.party())?.unwrap_or_default().heroes;
        let heroes: HashSet<_> = heroes.iter().filter_map(|hero| hero.agent).collect();
        let party = agents.iter().filter(|agent| heroes.contains(&agent.id));
        let seen = Seen {
            map: map.id,
            player: at,
            looks: player.rotation,
            party: party.map(|hero| hero.position).collect(),
            foes: self.foes.values().copied().collect(),
            way: self.way.clone(),
            vanquish,
            explored,
        };
        if self.last.as_ref() != Some(&seen) {
            self.last = Some(seen.clone());
            news.push(MapNews::Seen(Box::new(seen)));
        }
        Ok(news)
    }

    /// From the files that come with the program, or else what the game has loaded.
    fn find_ground(
        &mut self,
        game: &dyn Game,
        map: MapId,
        is_outpost: bool,
        at: Position,
        now: Duration,
    ) -> Result<Option<Arc<Landscape>>> {
        let fits = |(of_outpost, picture): &&(bool, Arc<Landscape>)| {
            let on_it = |square: &Position| square.distance_to(at) < 1_000.;
            // A mission has the number of its outpost, and can have another ground
            (picture.map, *of_outpost) == (map, is_outpost) && picture.squares().iter().any(on_it)
        };
        // Whatever happened to another thread, the pictures in there are whole
        let kept = self.pictures.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, picture)) = kept.iter().find(fits) {
            return Ok(Some(picture.clone()));
        }
        drop(kept);
        let known = match self.tries {
            0 => Landscape::known(&self.home, map, is_outpost, &[at]),
            _ => None,
        };
        let picture = match known {
            Some(picture) => picture,
            None => {
                self.tries = self.tries.max(1);
                if now < self.arrived + LOADED {
                    return Ok(None);
                }
                self.tries += 1;
                let ground = read(game.walkable())?.filter(|ground| ground.complete);
                let picture = ground.and_then(|it| Landscape::loaded(map, &it, &[at]));
                let Some(picture) = picture else {
                    return Ok(None);
                };
                picture
            }
        };
        let picture = Arc::new(picture);
        let mut kept = self.pictures.lock().unwrap_or_else(PoisonError::into_inner);
        kept.push_front((is_outpost, picture.clone()));
        kept.truncate(PICTURES);
        Ok(Some(picture))
    }
}

/// Watches until the result is dropped. The bot plays all the same if this does not work.
pub fn watch(
    clients: SharedClients,
    client: ClientId,
    mut lookout: Lookout,
    say: impl Fn(MapNews) + Send + 'static,
) -> Option<Sender<()>> {
    let (end, ended) = mpsc::channel();
    let watch = move || {
        let mut look = || -> Result<()> {
            let game = clients.open(client)?;
            loop {
                lookout.look(&*game)?.into_iter().for_each(&say);
                if ended.recv_timeout(EVERY) != Err(RecvTimeoutError::Timeout) {
                    // How it looks at the end stays in the window
                    lookout.look(&*game)?.into_iter().for_each(&say);
                    return Ok(());
                }
            }
        };
        match look() {
            // The bot says it
            Ok(()) | Err(Error::GameClosed) => {}
            Err(error) => say(MapNews::Failed(error.to_string())),
        }
    };
    let started = thread::Builder::new().name("map".into()).spawn(watch);
    started.is_ok().then_some(end)
}

/// `None` for what cannot be read just now.
fn read<T>(result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(Error::GameClosed) => Err(Error::GameClosed),
        Err(_) => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use gw_sim::{Foe as SimFoe, Ground, Map, Scenario, Sim, ms};

    use super::*;

    const AREA: MapId = MapId(200);
    const START: Position = Position::new(6_000., 1_000.);

    /// 20,000 wide and 2,000 high, with a foe 3,000 east of where the player arrives. Nothing in `world` belongs to it.
    fn game() -> Sim {
        let line = "#".repeat(100);
        let foe = SimFoe::at(9_000., 1_000.).damage(0);
        let area = Map::explorable(AREA, START)
            .ground(Ground::drawn(&[line.as_str(); 10]))
            .foe(foe.boss());
        let town = Map::outpost(MapId(1), Position::new(0., 0.));
        Scenario::new(area).map(town).start()
    }

    fn lookout() -> Lookout {
        Lookout::new(PathBuf::from("no such folder"), Pictures::default())
    }

    /// What the window shows after this look.
    fn look(lookout: &mut Lookout, game: &Sim) -> Seen {
        lookout.look(game).unwrap();
        lookout.last.clone().unwrap()
    }

    fn put(game: &Sim, x: f32) {
        game.world(|world| world.put_player(Position::new(x, 1_000.)));
    }

    fn foe(game: &Sim) -> AgentId {
        game.world(|world| world.foes()[0].id)
    }

    #[test]
    fn a_foe_out_of_sight_stays_where_it_was() {
        let (game, mut lookout) = (game(), lookout());
        let near = look(&mut lookout, &game);
        assert_eq!(near.foes.len(), 1);
        assert!(near.foes[0].is_boss && !near.foes[0].is_dead);
        assert_eq!((near.player, near.killed()), (START, 0));

        // 7,000 away, and the compass reaches 5,000
        put(&game, 2_000.);
        let far = look(&mut lookout, &game);
        assert_eq!(far.foes, near.foes);
        assert_eq!(far.way, [START, Position::new(2_000., 1_000.)]);
    }

    #[test]
    fn a_killed_foe_counts_also_from_far_away() {
        let (game, mut lookout) = (game(), lookout());
        look(&mut lookout, &game);
        let foe = foe(&game);
        game.world(|world| world.kill(foe));
        game.sleep(ms(500));
        assert!(look(&mut lookout, &game).foes[0].is_dead);
        put(&game, 2_000.);
        assert_eq!(look(&mut lookout, &game).killed(), 1);
    }

    #[test]
    fn a_living_foe_that_went_away_is_not_shown_where_it_was() {
        let (game, mut lookout) = (game(), lookout());
        look(&mut lookout, &game);
        let foe = foe(&game);
        game.world(|world| world.put(foe, Position::new(19_000., 1_000.)));
        assert_eq!(look(&mut lookout, &game).foes, []);
    }

    #[test]
    fn asks_the_game_for_ground_that_no_file_has_and_counts_what_was_seen() {
        let (game, mut lookout) = (game(), lookout());
        // The ground can still be that of the map before
        assert_eq!(look(&mut lookout, &game).explored, None);
        game.sleep(LOADED);
        let news = lookout.look(&game).unwrap();
        let is_ground = |news: &MapNews| matches!(news, MapNews::Ground(Some(_)));
        assert!(news.iter().any(is_ground));
        // From 1,000 to 11,000 of 20,000, in steps of 400
        let share = |seen: Seen| seen.explored.unwrap();
        let first = share(look(&mut lookout, &game));
        assert!((0.48..=0.52).contains(&first), "{first}");
        put(&game, 10_000.);
        // Now up to 15,000
        let second = share(look(&mut lookout, &game));
        assert!((0.68..=0.72).contains(&second), "{second}");
    }

    #[test]
    fn another_map_begins_empty() {
        let (game, mut lookout) = (game(), lookout());
        look(&mut lookout, &game);
        game.world(|world| world.change_map(MapId(1)));
        game.sleep(ms(20_000));
        let seen = look(&mut lookout, &game);
        assert_eq!((seen.map, seen.foes.len()), (MapId(1), 0));
        assert_eq!(seen.way, [seen.player]);
    }

    #[test]
    fn the_same_map_again_begins_empty() {
        let (game, mut lookout) = (game(), lookout());
        look(&mut lookout, &game);
        // Nobody walks so far between two looks
        put(&game, 15_000.);
        assert_eq!(look(&mut lookout, &game).way.len(), 1);
    }

    #[test]
    fn what_cannot_be_read_is_left_out_and_a_closed_game_ends_it() {
        let (game, mut lookout) = (game(), lookout());
        let before = look(&mut lookout, &game);
        game.world(|world| world.unreadable(gw_sim::Value::Agents, ms(1_000)));
        assert!(lookout.look(&game).unwrap().is_empty());
        assert_eq!(lookout.last, Some(before));
        game.world(|world| world.close_client());
        assert!(matches!(lookout.look(&game), Err(Error::GameClosed)));
    }
}
