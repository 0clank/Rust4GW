//! The ground one can walk on, as the game keeps it.

use crate::Position;

/// The walkable ground of the current map, read by [`crate::Game::walkable`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Walkable {
    pub trapezoids: Vec<Trapezoid>,
    /// Pairs of trapezoids, by their place in the list, between which one can walk: neighbours on a plane, and portals
    /// between two planes.
    pub links: Vec<(usize, usize)>,
    /// Where the ways out to other maps are. `None` if they could not be read: then nothing keeps the player away from them.
    pub exits: Option<Vec<Position>>,
    /// False if a part could not be read, or if there are portals but none joins two planes. Both happen while a map loads.
    pub complete: bool,
}

/// A piece of ground. Its left and right sides are walls, or portals to other planes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trapezoid {
    /// The level it is on, such as the ground, a bridge or stairs. Planes can lie over each other, and one gets from one to
    /// another only through a portal.
    pub plane: u32,
    pub top: Edge,
    pub bottom: Edge,
}

/// The upper or lower side of a trapezoid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub y: f32,
    pub left: f32,
    pub right: f32,
}

/// So many points can be asked for with one [`crate::Game::ask_heights`].
pub const MOST_HEIGHTS: usize = 256;

/// Tells whether the walkable ground in memory is still the same, without reading all of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WalkableMark(pub Vec<u32>);
