//! Who and what is to be seen on the map, for whoever draws a run.

use gw_core::Agent;

use super::{Who, World, who};
use crate::Ground;
use crate::unit::{Role, Unit};

/// Somebody on the map, or a body.
#[derive(Clone, Debug)]
pub struct Figure {
    pub agent: Agent,
    /// `None` for people who never fight.
    pub side: Option<Who>,
    /// What a mission calls it, or how people introduce themselves.
    pub name: Option<String>,
}

fn figure(unit: &Unit, agent: Agent) -> Option<Figure> {
    let (side, own_name) = match &unit.role {
        Role::Npc { name, .. } => (None, name.clone()),
        _ if unit.is_somebody() || unit.spirit.is_some() || unit.minion.is_some() => {
            (Some(who(unit)), None)
        }
        // Items, chests, braziers and the like
        _ => return None,
    };
    let name = own_name.or_else(|| unit.names[0].as_deref().map(str::to_owned));
    Some(Figure { agent, side, name })
}

impl World {
    /// Everybody on the map, also the dead, those out of sight, and people who only talk.
    pub fn figures(&self) -> Vec<Figure> {
        let figures = self.units.iter();
        let figures = figures.filter_map(|unit| figure(unit, unit.shown(self.now)));
        figures.collect()
    }

    /// The planes of the [`Ground::door`]s of this map that are closed.
    pub fn closed_doors(&self) -> Vec<u32> {
        let ground = self.here().and_then(|map| map.ground.as_ref());
        ground.map_or_else(Vec::new, |ground| Ground::closed(ground).collect())
    }
}
