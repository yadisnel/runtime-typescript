//! The requests that each core is answering (017 FR-007). The server says when each one starts and ends, and the report
//! of `SIGQUIT` lists them with their age.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;
use std::time::Instant;

/// A request with an answer under way.
struct Request {
    name: Rc<str>,
    start: Instant,
}

/// The requests of a core. A place that a request leaves is of the next one.
struct Table {
    places: Vec<Option<Request>>,
    free: Vec<usize>,
}

thread_local! {
    static TABLE: RefCell<Table> = const { RefCell::new(Table { places: Vec::new(), free: Vec::new() }) };
}

/// A request that this core is answering, until it is dropped.
#[derive(Debug)]
pub struct UnderWay {
    place: usize,
    name: Rc<str>,
}

impl UnderWay {
    /// Its method and its path.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl Drop for UnderWay {
    fn drop(&mut self) {
        // At the end of the thread the table may be gone, with the request.
        let _ = TABLE.try_with(|table| {
            let mut table = table.borrow_mut();
            table.places[self.place] = None;
            table.free.push(self.place);
        });
    }
}

/// Says that this core starts to answer the request `name`, its method and its path.
#[must_use]
pub fn begin(name: &str) -> UnderWay {
    let name: Rc<str> = name.into();
    let request = Some(Request { name: Rc::clone(&name), start: Instant::now() });
    let place = TABLE.with_borrow_mut(|table| {
        if let Some(place) = table.free.pop() {
            table.places[place] = request;
            return place;
        }
        table.places.push(request);
        table.places.len() - 1
    });
    UnderWay { place, name }
}

/// The requests of this core at `now`, the oldest first: how many there are, then a line for each one with its age.
#[must_use]
pub fn report(now: Instant) -> String {
    TABLE.with_borrow(|table| {
        let mut all: Vec<&Request> = table.places.iter().flatten().collect();
        all.sort_by_key(|request| request.start);
        let mut out = format!("requests under way: {}\n", all.len());
        for request in all {
            let age = now.saturating_duration_since(request.start).as_secs_f64();
            // Writing to a string cannot fail.
            let _ = writeln!(out, "    {} {age:.3} s", request.name);
        }
        out
    })
}
