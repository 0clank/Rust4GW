/// Names and IDs, sorted once by each. Several names may share an ID.
pub struct Table<T: 'static> {
    pub(crate) by_name: &'static [(&'static str, T)],
    pub(crate) by_id: &'static [(T, &'static str)],
}

impl<T: Copy + Ord> Table<T> {
    /// The ID with exactly this name.
    pub fn id(&self, name: &str) -> Option<T> {
        let index = self.by_name.binary_search_by_key(&name, |(name, _)| name);
        index.ok().map(|index| self.by_name[index].1)
    }

    /// All names of an ID, in the order of the AutoIt files. Empty if it has none.
    pub fn names(&self, id: T) -> impl Iterator<Item = &'static str> + use<T> {
        let start = self.by_id.partition_point(|(other, _)| *other < id);
        self.by_id[start..]
            .iter()
            .take_while(move |(other, _)| *other == id)
            .map(|(_, name)| *name)
    }

    /// Everything, sorted by name.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, T)> + use<T> {
        self.by_name.iter().copied()
    }
}
