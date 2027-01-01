//! `gw.world`: all maps of the game, what the character has done on them, and what is left to uncover on the world map.

use std::collections::{BTreeSet, HashSet};
use std::time::SystemTime;

use gw_api::world_map;
use gw_core::{Anchor, Completion, MAP_COUNT, MapId, Square};
use gw_data::{connections, maps, outposts};
use gw_engine::pathing::WalkMap;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use super::moves::ground;
use super::values::{Map, Point, Position};
use super::{read, with};

/// A square of the world map: column and row.
type Pair = (i32, i32);

/// Squares that a script names: a set, a list or anything else with pairs in it. In a note, a pair is a list.
#[derive(Default)]
struct Squares(HashSet<Pair>);

impl FromPyObject<'_, '_> for Squares {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        let pairs = value.try_iter()?.map(|pair| {
            let [column, row] = pair?.extract::<[i32; 2]>()?;
            Ok((column, row))
        });
        pairs.collect::<PyResult<_>>().map(Self)
    }
}

fn pairs(squares: impl IntoIterator<Item = Square>) -> HashSet<Pair> {
    let squares = squares.into_iter();
    squares.map(|square| (square.column, square.row)).collect()
}

/// What the game knows about a map, whether or not the character was ever there.
#[pyclass(frozen, module = "gw")]
pub struct Area {
    id: MapId,
    area: gw_core::AreaInfo,
}

#[pymethods]
impl Area {
    #[getter]
    fn id(&self) -> u32 {
        self.id.0
    }

    /// Such as "Mount Qinkai". None if it is not known.
    #[getter]
    fn name(&self) -> Option<&'static str> {
        maps::display_name(self.id)
    }

    /// Such as "explorable", "outpost", "city" or "mission_outpost". None if it is not known.
    #[getter]
    fn kind(&self) -> Option<&'static str> {
        self.area.kind.name()
    }

    /// Such as "prophecies". None if it is not known.
    #[getter]
    fn campaign(&self) -> Option<&'static str> {
        self.area.campaign.name()
    }

    /// Such as "cantha". None if it is not known.
    #[getter]
    fn continent(&self) -> Option<&'static str> {
        self.area.continent.name()
    }

    /// How many can be in a party. None if the game does not say.
    #[getter]
    fn party_limit(&self) -> Option<u32> {
        self.area.party_limit
    }

    #[getter]
    fn is_vanquishable(&self) -> bool {
        self.area.flags.is_vanquishable()
    }

    #[getter]
    fn is_on_world_map(&self) -> bool {
        self.area.flags.is_on_world_map()
    }

    #[getter]
    fn is_pvp(&self) -> bool {
        self.area.flags.is_pvp()
    }

    /// Left, top, right and bottom on the world map. None if it has no place there.
    #[getter]
    fn rectangle(&self) -> Option<(u32, u32, u32, u32)> {
        let place = self.area.rectangle?;
        Some((place.left, place.top, place.right, place.bottom))
    }

    /// The squares of the world map in its rectangle, whether or not they can be uncovered.
    fn squares(&self) -> HashSet<Pair> {
        let squares = self.area.rectangle.map(|place| pairs(place.squares()));
        squares.unwrap_or_default()
    }

    fn __repr__(&self) -> String {
        format!("<Area {}, {}>", self.id, self.name().unwrap_or("?"))
    }
}

/// A town or an outpost, from the list of the program.
#[pyclass(frozen, module = "gw")]
pub struct Outpost(outposts::Outpost);

#[pymethods]
impl Outpost {
    /// Of the map without a festival.
    #[getter]
    fn id(&self) -> u32 {
        self.0.id.0
    }

    /// Of the map that it is today: another one while the town is decorated for a festival.
    #[getter]
    fn id_today(&self) -> u32 {
        maps::at_festival(self.0.id, SystemTime::now()).0
    }

    #[getter]
    fn name(&self) -> &'static str {
        self.0.name
    }

    /// "town", "outpost", or "mission" for the outpost of a mission.
    #[getter]
    fn kind(&self) -> &'static str {
        self.0.kind
    }

    /// Such as "Factions", or "Core" on the Battle Isles.
    #[getter]
    fn campaign(&self) -> &'static str {
        self.0.campaign
    }

    /// Such as "Shing Jea Island".
    #[getter]
    fn region(&self) -> &'static str {
        self.0.region
    }

    fn __repr__(&self) -> String {
        format!("<Outpost {}, {}>", self.0.id, self.0.name)
    }
}

/// The maps with which the character has done something.
fn done(what: Completion) -> PyResult<HashSet<u32>> {
    with(|play| {
        let maps = read(&play.session, |session| session.completion(what))?;
        Ok(maps.iter().map(|map| map.0).collect())
    })
}

/// As far as the player can stop beside the point it was told to go to.
const PRECISION: f32 = 150.0;

/// The nearest place that can be reached and uncovers one of these squares, and its own square. Close to the edge of the square
/// only if there is no better place in it: the player could stop beyond it.
// AutoSweep.au3: AutoSweepTilesRefresh, AutoSweepNearestUnseenReachedCell. The original walks to the first cell of the square
fn place_to_uncover(
    ground: &WalkMap,
    player: &gw_core::Agent,
    anchor: Anchor,
    left: &BTreeSet<Square>,
    skip: &HashSet<Pair>,
) -> Option<(gw_core::Position, Square)> {
    let from = ground.nearest_walkable(player.position, Some(player.plane), NEAR)?;
    let search = ground.search_from(from);
    let square_at = |at: gw_core::Position| Square::at(anchor.world(at));
    let places = || {
        let cells = search.reached().iter();
        cells.map(|&cell| {
            let at = ground.center(cell);
            (at, square_at(at))
        })
    };
    let mut is_known = HashSet::new();
    let (at, square) = places().find(|(_, square)| {
        // Many cells are in the same square
        is_known.insert(*square)
            && !skip.contains(&(square.column, square.row))
            && square.around().any(|square| left.contains(&square))
    })?;
    let is_inside = |at: gw_core::Position| {
        [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)]
            .iter()
            .all(|(x, y)| {
                let beside = gw_core::Position::new(at.x + x * PRECISION, at.y + y * PRECISION);
                square_at(beside) == square
            })
    };
    let better = places().find(|(at, other)| *other == square && is_inside(*at));
    Some(better.unwrap_or((at, square)))
}

/// How many cells around the player the ground is looked for.
// AutoSweep.au3: AutoSweepAgentCell
const NEAR: u32 = 6;

/// All maps, and the world map.
#[pymodule(submodule)]
pub mod world {
    use super::*;

    /// A map, given by its name as in the bot files or by its ID.
    #[pyfunction]
    fn area(map: Map) -> PyResult<Area> {
        let id = map.0;
        if id.0 == 0 || id.0 >= MAP_COUNT {
            return Err(PyValueError::new_err(format!("there is no map {id}")));
        }
        with(|play| {
            let area = read(&play.session, |session| session.area(id))?;
            Ok(Area { id, area })
        })
    }

    /// All maps of the game. They never change, so once is enough.
    #[pyfunction]
    fn areas() -> PyResult<Vec<Area>> {
        with(|play| {
            let areas = world_map::areas(&play.session)?.into_iter();
            Ok(areas.map(|(id, area)| Area { id, area }).collect())
        })
    }

    /// All towns and outposts by campaign and region, whether or not the character can travel there.
    #[pyfunction]
    fn outposts() -> Vec<Outpost> {
        gw_data::outposts::all()
            .iter()
            .copied()
            .map(Outpost)
            .collect()
    }

    /// IDs of the areas that the character has vanquished.
    #[pyfunction]
    fn vanquished() -> PyResult<HashSet<u32>> {
        done(Completion::Vanquished)
    }

    /// IDs of the outposts that the character can travel to.
    #[pyfunction]
    fn unlocked() -> PyResult<HashSet<u32>> {
        done(Completion::Unlocked)
    }

    /// IDs of the missions that the character has done, or of those whose bonus it has.
    #[pyfunction]
    #[pyo3(signature = (hard_mode = false, bonus = false))]
    fn missions(hard_mode: bool, bonus: bool) -> PyResult<HashSet<u32>> {
        done(Completion::Missions {
            hard: hard_mode,
            bonus,
        })
    }

    /// The squares that can still be uncovered on the continent the player is on.
    #[pyfunction]
    fn to_uncover() -> PyResult<HashSet<Pair>> {
        with(|play| world_map::to_uncover(&play.session).map(pairs))
    }

    /// The squares that can be uncovered from the current map, also those that are already.
    #[pyfunction]
    fn squares_from_here() -> PyResult<HashSet<Pair>> {
        with(|play| {
            // Waits until the ground of this map is there
            play.ground.replace(Some(ground(play)?));
            let walkable = read(&play.session, |session| session.walkable())?;
            world_map::squares_from_here(&play.session, &walkable).map(pairs)
        })
    }

    /// The nearest place on the current map from which something is left to uncover, and the square it is in. None if there is
    /// none, or no way to it. Places in the squares of `skip` are left out.
    #[pyfunction]
    #[pyo3(name = "place_to_uncover", signature = (skip = Squares::default()))]
    fn find_place(skip: Squares) -> PyResult<Option<(Position, Pair)>> {
        with(|play| {
            let session = &play.session;
            let Some(anchor) = world_map::anchor(session)? else {
                return Ok(None);
            };
            let here = read(session, |session| session.area(session.map()?.id))?;
            let mut left = world_map::to_uncover(session)?;
            left.retain(|square| here.rectangle.is_some_and(|place| place.reaches(*square)));
            let ground = ground(play)?;
            let player = read(session, |session| session.player())?;
            let place = place_to_uncover(ground.walker.ground(), &player, anchor, &left, &skip.0);
            play.ground.replace(Some(ground));
            Ok(place.map(|(at, square)| (Position(at), (square.column, square.row))))
        })
    }

    /// Where the exits of the current map are. Where they lead is not known.
    #[pyfunction]
    fn exits() -> PyResult<Vec<Position>> {
        with(|play| {
            play.ground.replace(Some(ground(play)?));
            let exits = read(&play.session, |session| {
                let exits = session.walkable()?.exits;
                exits.ok_or_else(|| gw_core::Error::Unreadable("the exits of the map".to_owned()))
            })?;
            let mut apart: Vec<gw_core::Position> = Vec::new();
            for exit in exits {
                if apart
                    .iter()
                    .all(|other| other.distance_to(exit) >= SAME_EXIT)
                {
                    apart.push(exit);
                }
            }
            Ok(apart.into_iter().map(Position).collect())
        })
    }

    /// The exits to go through one after the other to walk from one map to another, each with its map, its place, the map behind it, and
    /// the exit there that leads back. It is the way that `gw.travel.walk_to` takes. Empty on the same map, and None if no way is known.
    #[pyfunction]
    fn way(start: Map, to: Map) -> Option<Vec<(u32, Position, u32, Position)>> {
        let exits = connections::way(start.0, None, to.0, &[])?.into_iter();
        let exits = exits.map(|exit| {
            let (at, arrive) = (Position(exit.at), Position(exit.arrive));
            (exit.from.0, at, exit.to.0, arrive)
        });
        Some(exits.collect())
    }

    /// A point of the current map as (x, y) on the world map. None if the map has no place there.
    #[pyfunction]
    fn on_world_map(at: Point) -> PyResult<Option<(f64, f64)>> {
        with(|play| {
            let anchor = world_map::anchor(&play.session)?;
            let point = anchor.map(|anchor| anchor.world(at.0));
            Ok(point.map(|point| (point.x, point.y)))
        })
    }
}

/// Exits closer than this to each other are one exit.
// Utils-Pathing.au3: PATHING_SAME_EXIT, TitleTour.au3: TitleTourLearnMap
const SAME_EXIT: f32 = 600.0;
