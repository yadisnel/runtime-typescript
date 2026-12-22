//! The answers of a core that are still current.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::dns::message::{Data, Type};
use crate::dns::name::Name;

/// The longest that an answer is kept, whatever its server says.
const LONGEST: Duration = Duration::from_hours(24);
/// The longest that the absence of an answer is kept (RFC 2308, section 5).
const LONGEST_ABSENCE: Duration = Duration::from_hours(1);
/// How many answers a core keeps.
pub(crate) const MOST: usize = 4096;

/// The records of a name, or none when the name has none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) records: Vec<Data>,
    pub(crate) until: Instant,
}

#[derive(Debug, Default)]
pub(crate) struct Cache(HashMap<(Name, Type), Entry>);

impl Cache {
    pub(crate) fn get(&self, name: &Name, kind: Type, now: Instant) -> Option<&Entry> {
        self.0.get(&(name.clone(), kind)).filter(|entry| entry.until > now)
    }

    /// Keeps `records` for `ttl` seconds and returns them with their end.
    pub(crate) fn put(&mut self, name: Name, kind: Type, records: Vec<Data>, ttl: u32, now: Instant) -> Entry {
        let longest = if records.is_empty() { LONGEST_ABSENCE } else { LONGEST };
        let entry = Entry { records, until: now + Duration::from_secs(ttl.into()).min(longest) };
        if ttl > 0 {
            self.make_room(now);
            self.0.insert((name, kind), entry.clone());
        }
        entry
    }

    /// Removes what is no longer current when there is no room, and half of the rest, those that end first, when that is
    /// not enough.
    fn make_room(&mut self, now: Instant) {
        if self.0.len() < MOST {
            return;
        }
        self.0.retain(|_, entry| entry.until > now);
        if self.0.len() < MOST {
            return;
        }
        let mut ends: Vec<Instant> = self.0.values().map(|entry| entry.until).collect();
        let (_, middle, _) = ends.select_nth_unstable(MOST / 2);
        let middle = *middle;
        self.0.retain(|_, entry| entry.until > middle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str) -> Name {
        Name::parse(text).expect("a name")
    }

    #[test]
    fn an_answer_lasts_what_its_server_says() {
        let (mut cache, now) = (Cache::default(), Instant::now());
        let data = vec![Data::Name(name("b"))];
        let entry = cache.put(name("a"), Type::Cname, data.clone(), 10, now);
        assert_eq!((entry.records, entry.until), (data.clone(), now + Duration::from_secs(10)));
        let found = |cache: &Cache, at| cache.get(&name("A"), Type::Cname, now + Duration::from_secs(at)).is_some();
        assert!(found(&cache, 9) && !found(&cache, 10));
        assert!(cache.get(&name("a"), Type::Ptr, now).is_none());
        assert_eq!(cache.put(name("a"), Type::Cname, data.clone(), u32::MAX, now).until, now + LONGEST);
        assert_eq!(cache.put(name("a"), Type::Cname, vec![], u32::MAX, now).until, now + LONGEST_ABSENCE);
        cache.put(name("zero"), Type::Cname, data, 0, now);
        assert!(cache.get(&name("zero"), Type::Cname, now).is_none());
    }

    #[test]
    fn the_cache_has_a_limit() {
        let (mut cache, now) = (Cache::default(), Instant::now());
        let most = u32::try_from(MOST).expect("a small number");
        for at in 0..most {
            cache.put(name(&format!("n{at}")), Type::A, vec![], 100 + at % 1000, now);
        }
        assert_eq!(cache.0.len(), MOST);
        cache.put(name("new"), Type::A, vec![], 100, now);
        assert!(cache.0.len() <= MOST / 2 + 1);
        assert!(cache.get(&name("new"), Type::A, now).is_some());
        assert!(cache.get(&name("n999"), Type::A, now).is_some(), "those that last longest stay");
        for at in 0..most {
            cache.put(name(&format!("m{at}")), Type::A, vec![], 100, now);
        }
        let later = now + Duration::from_secs(101);
        let current = cache.0.values().filter(|entry| entry.until > later).count();
        while cache.0.len() < MOST {
            cache.put(name(&format!("o{}", cache.0.len())), Type::A, vec![], 100, now);
        }
        cache.put(name("last"), Type::A, vec![], 100, later);
        assert_eq!(cache.0.len(), current + 1, "what has ended goes first");
    }
}
