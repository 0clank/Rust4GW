//! What spreads from one creature to others of its kind: Disease, and other things that are marked with [`Stay::spreads`], such as
//! Miasma. <https://wiki.guildwars.com/wiki/Disease>, and tests of players on its talk page:
//!
//! - It goes to creatures of the same kind that are adjacent, on whichever side they fight, and from those to others.
//! - It lasts as long as it did at first, not only for what is left of it.
//! - Nobody gets it who has it already, and nobody gets the same one twice, not even after a cure. A new use of a skill, also of one
//!   that only passes conditions on, is a new one.
//!
//! The recordings do not show it. How soon it spreads is not known; here it takes no time.

use gw_core::{AgentId, range};

use super::fight::By;
use super::units::Mark;
use super::{THINK, World};
use crate::fight::{Condition, Stay, Staying};
use crate::unit::{Role, Unit};

/// Players, henchmen and heroes, if nothing else is said of them.
const HUMAN: &str = "Human";
const DEMON: &str = "Demon";
const PLANT: &str = "Plant";
/// All animals that can be tamed are of one family: <https://wiki.guildwars.com/wiki/User_talk:Andrew_McLeod/Species>.
const ANIMAL: &str = "Animal";

#[derive(PartialEq)]
enum Kind<'a> {
    Named(&'a str),
    /// The wiki does not know its kind, but those with the same model are the same.
    Model(gw_core::ModelId),
}

fn kind(unit: &Unit) -> Option<Kind<'_>> {
    let named = unit.fighter.as_ref().and_then(|it| it.creature.as_deref());
    match &unit.role {
        _ if unit.spirit.is_some() => None,
        _ if unit.minion.is_some() => {
            let is_pet = unit.minion.as_ref().is_some_and(|it| it.is_pet);
            is_pet.then_some(Kind::Named(ANIMAL))
        }
        Role::Foe { .. } | Role::Summoned { .. } => {
            Some(named.map_or(Kind::Model(unit.agent.model), Kind::Named))
        }
        _ if unit.is_party() || unit.is_companion() => Some(Kind::Named(named.unwrap_or(HUMAN))),
        _ => None,
    }
}

pub(super) fn is_demon(unit: &Unit) -> bool {
    kind(unit) == Some(Kind::Named(DEMON))
}

pub(super) fn is_plant(unit: &Unit) -> bool {
    kind(unit) == Some(Kind::Named(PLANT))
}

/// Two whose kind is not known are not alike.
pub(super) fn is_of_same_kind(one: &Unit, other: &Unit) -> bool {
    kind(one).is_some_and(|it| kind(other).as_ref() == Some(&it))
}

pub(super) fn spreads(stay: &Stay) -> bool {
    stay.spreads || stay.condition == Some(Condition::Disease)
}

/// Something that goes from one to another.
struct Passed {
    outbreak: u32,
    maker: AgentId,
    from: AgentId,
    to: AgentId,
    staying: Staying,
}

impl World {
    pub(super) fn spread(&mut self) {
        if !self.now.as_millis().is_multiple_of(THINK.as_millis()) {
            return;
        }
        if !self.units.is_there(Mark::Spreads) {
            return;
        }
        let mut passed = Vec::new();
        for index in 0..self.units.len() {
            if !self.units[index].staying.iter().any(|it| spreads(&it.stay)) {
                continue;
            }
            self.name_outbreaks(index);
            let carrier = &self.units[index];
            let Some(own_kind) = kind(carrier).filter(|_| carrier.is_up()) else {
                continue;
            };
            let near: Vec<&Unit> = self
                .units
                .iter()
                .filter(|it| {
                    it.is_up()
                        && it.distance_to(carrier) <= range::exact::ADJACENT
                        && kind(it).as_ref() == Some(&own_kind)
                })
                .collect();
            for staying in &carrier.staying {
                let Some(outbreak) = staying.outbreak else {
                    continue;
                };
                let can_get = |unit: &&&Unit| {
                    let has_it = |it: &Staying| match staying.stay.condition {
                        None => it.skill == staying.skill && it.stay.condition.is_none(),
                        condition => it.stay.condition == condition,
                    };
                    !unit.caught.contains(&outbreak) && !unit.staying.iter().any(has_it)
                };
                passed.extend(near.iter().filter(can_get).map(|unit| Passed {
                    outbreak,
                    maker: staying.by,
                    from: carrier.id(),
                    to: unit.id(),
                    staying: staying.clone(),
                }));
            }
        }
        for it in passed {
            self.pass_on(&it);
        }
    }

    /// Tells what has come anew from what was passed on.
    fn name_outbreaks(&mut self, index: usize) {
        let unit = &mut self.units[index];
        let new = unit.staying.iter_mut().filter(|it| spreads(&it.stay));
        for staying in new.filter(|it| it.outbreak.is_none()) {
            staying.outbreak = Some(self.next_outbreak);
            unit.caught.push(self.next_outbreak);
            self.next_outbreak += 1;
        }
    }

    fn pass_on(&mut self, it: &Passed) {
        let Some(target) = self.find(it.to) else {
            return;
        };
        // From two sides at once it comes only once
        if self.units[target].caught.contains(&it.outbreak) {
            return;
        }
        // Whoever has brought it may be gone
        let Some(index) = self.find(it.maker).or_else(|| self.find(it.from)) else {
            return;
        };
        let by = By {
            index,
            cause: (it.staying.skill, it.staying.kind),
            holder: None,
        };
        if self.leave_passed_on(by, target, &it.staying.stay, it.outbreak) {
            self.units[target].caught.push(it.outbreak);
        }
    }
}
