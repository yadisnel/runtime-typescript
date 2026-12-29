//! What a program has open in a module, by the number that it knows it by.

use std::collections::BTreeMap;

/// The open things of a kind. No number is given twice.
#[derive(Debug)]
pub struct Table<T> {
    last: i64,
    all: BTreeMap<i64, T>,
}

impl<T> Default for Table<T> {
    fn default() -> Self {
        Self { last: 0, all: BTreeMap::new() }
    }
}

impl<T> Table<T> {
    /// Keeps `value`, and gives its number.
    pub fn add(&mut self, value: T) -> i64 {
        self.last += 1;
        self.all.insert(self.last, value);
        self.last
    }

    /// The thing with a number, if it is open.
    #[must_use]
    pub fn get(&self, id: i64) -> Option<&T> {
        self.all.get(&id)
    }

    /// Takes the thing with a number, which is open no more.
    pub fn take(&mut self, id: i64) -> Option<T> {
        self.all.remove(&id)
    }

    /// Puts back what [`Table::take`] gave.
    pub fn put_back(&mut self, id: i64, value: T) {
        self.all.insert(id, value);
    }

    /// Everything that is open.
    pub fn into_values(self) -> impl Iterator<Item = T> {
        self.all.into_values()
    }
}
