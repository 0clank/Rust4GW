//! An item and where it was seen, so that nothing happens to another one.

use gw_core::{BagIndex, Error, Item, Result, Session};

use crate::inventory::bags;
use crate::wait::read_patiently;

/// An item in its slot, as both were when they were read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub bag: BagIndex,
    /// Counted from 1.
    pub slot: u8,
    pub item: Item,
}

/// All items that can be read in these bags, in order.
pub fn places(session: &Session, which: impl IntoIterator<Item = BagIndex>) -> Result<Vec<Place>> {
    let mut places = Vec::new();
    for bag in bags(session, which)? {
        let index = bag.index;
        let items = bag.items.into_iter();
        places.extend(items.map(|(slot, item)| Place {
            bag: index,
            slot,
            item,
        }));
    }
    Ok(places)
}

/// What came of something that was to be done with the item in a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use = "with `Changed`, nothing was done"]
pub enum Outcome {
    Done,
    /// Something else is in the slot now, or the item is not as it was. Nothing was sent.
    Changed,
}

impl Place {
    /// What is in the slot now.
    pub fn now(&self, session: &Session) -> Result<Option<Item>> {
        read_patiently(session, || self.look(session))
    }

    /// Like [`Self::now`], with a single try.
    pub(crate) fn look(&self, session: &Session) -> Result<Option<Item>> {
        let Some(bag) = session.bag(self.bag)? else {
            return Ok(None);
        };
        let is_free = bag.free.contains(&self.slot);
        let mut items = bag.items.into_iter();
        match items.find(|(slot, _)| *slot == self.slot) {
            Some((_, item)) => Ok(Some(item)),
            None if is_free => Ok(None),
            // The game has something there, or the bag has no such slot
            None => Err(Error::Unreadable(format!(
                "slot {} of bag {}",
                self.slot,
                self.bag.number()
            ))),
        }
    }

    /// Whether this very item is still there, and in every way as it was.
    pub fn is_unchanged(&self, session: &Session) -> Result<bool> {
        Ok(self.now(session)?.as_ref() == Some(&self.item))
    }

    /// Whether some or all pieces have left the slot.
    pub(crate) fn has_shrunk(&self, session: &Session) -> Result<bool> {
        let now = self.look(session)?;
        Ok(now.is_none_or(|now| now.id != self.item.id || now.quantity < self.item.quantity))
    }
}
