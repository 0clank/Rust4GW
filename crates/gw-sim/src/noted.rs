//! Something that seldom changes, with what was found out about it since.

use std::cell::Cell;
use std::ops::{Deref, DerefMut};

/// Whoever could change the value makes it forget the note.
#[derive(Default)]
pub(crate) struct Noted<T, N> {
    value: T,
    note: Cell<Option<N>>,
}

impl<T, N: Copy> Noted<T, N> {
    /// Finds it out only if it has changed.
    pub fn note(&self, find_out: impl FnOnce(&T) -> N) -> N {
        if let Some(note) = self.note.get() {
            return note;
        }
        let note = find_out(&self.value);
        self.note.set(Some(note));
        note
    }

    /// For changes that make no difference to the note.
    pub fn quietly(&mut self) -> &mut T {
        &mut self.value
    }
}

impl<T, N> From<T> for Noted<T, N> {
    fn from(value: T) -> Self {
        Self {
            value,
            note: Cell::new(None),
        }
    }
}

impl<T, N> Deref for Noted<T, N> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T, N> DerefMut for Noted<T, N> {
    fn deref_mut(&mut self) -> &mut T {
        self.note.set(None);
        &mut self.value
    }
}

impl<'a, T, N> IntoIterator for &'a Noted<Vec<T>, N> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.value.iter()
    }
}

impl<'a, T, N> IntoIterator for &'a mut Noted<Vec<T>, N> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}
