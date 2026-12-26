//! A set of cells of one map.

use super::CellId;

/// Does the same as a hash set. But a search asks for each cell of the map again and again, and this only has to look at one place.
#[derive(Clone, Debug, Default)]
pub struct CellSet {
    /// By the number of the cell. Those that come after the last one are not in the set.
    has: Vec<bool>,
    count: usize,
}

impl CellSet {
    pub fn contains(&self, cell: &CellId) -> bool {
        self.has.get(cell.index()).is_some_and(|has| *has)
    }

    /// False if it was in the set already.
    pub fn insert(&mut self, cell: CellId) -> bool {
        let place = cell.index();
        if place >= self.has.len() {
            self.has.resize(place + 1, false);
        }
        let is_new = !std::mem::replace(&mut self.has[place], true);
        self.count += usize::from(is_new);
        is_new
    }

    /// False if it was not in the set.
    pub fn remove(&mut self, cell: &CellId) -> bool {
        let has = self.has.get_mut(cell.index());
        let was_there = has.is_some_and(std::mem::take);
        self.count -= usize::from(was_there);
        was_there
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn clear(&mut self) {
        self.has.clear();
        self.count = 0;
    }
}

impl Extend<CellId> for CellSet {
    fn extend<T: IntoIterator<Item = CellId>>(&mut self, cells: T) {
        for cell in cells {
            self.insert(cell);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_counts_each_cell_once() {
        let mut set = CellSet::default();
        let [one, two, far] = [0, 7, 4_000].map(CellId::new);
        set.extend([two, one, two]);
        assert!(!set.insert(one));
        assert!(set.contains(&one) && set.contains(&two) && !set.contains(&far));
        assert_eq!(set.len(), 2);
        assert!(!set.remove(&far));
        assert!(set.remove(&two) && !set.remove(&two));
        assert!(!set.contains(&two));
        assert_eq!(set.len(), 1);
        set.clear();
        assert!(set.is_empty() && !set.contains(&one));
    }
}
