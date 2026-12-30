//! The errors of the promises that nobody awaits (005 FR-015), for a program that asks for them, as one with
//! `onRequestError` (053 FR-009). It waits with a call that nothing counts as work, and asks again after each one.

use std::cell::RefCell;
use std::collections::VecDeque;

use crate::calls::{self, Answer};
use crate::request_entry;
use crate::turns::Owner;

/// The most errors that wait for the program. Those that come while so many wait are only in the log.
pub const MOST: usize = 1_000;

#[derive(Debug, Default)]
struct Strays {
    /// The call of the program that waits for the next one.
    waits: Option<i64>,
    has_asked: bool,
    queue: VecDeque<Vec<String>>,
}

thread_local! {
    static STRAYS: RefCell<Strays> = RefCell::default();
}

/// Ends the call `id`, which has started, with the next error: its stack, and the method, the URL, the address of the
/// client, the pattern of the route and the trace of its request, which are empty when it is of none.
pub fn listen(id: i64) {
    calls::set_aside(id);
    let next = STRAYS.with_borrow_mut(|strays| {
        strays.has_asked = true;
        let next = strays.queue.pop_front();
        strays.waits = next.is_none().then_some(id);
        next
    });
    if let Some(texts) = next {
        calls::finish(id, Ok(Answer::of_texts(texts)));
    }
}

/// Gives the program the error with the stack `stack`, of the code of `owner`, when it has asked for them.
pub fn tell(owner: Owner, stack: &str) {
    if !STRAYS.with_borrow(|strays| strays.has_asked) {
        return;
    }
    let texts: Vec<String> = [stack.to_owned()].into_iter().chain(request_entry::facts_of(owner)).collect();
    let id = STRAYS.with_borrow_mut(|strays| {
        let id = strays.waits.take();
        if id.is_none() && strays.queue.len() < MOST {
            strays.queue.push_back(texts.clone());
        }
        id
    });
    if let Some(id) = id {
        calls::finish(id, Ok(Answer::of_texts(texts)));
    }
}

pub(crate) fn stop() {
    STRAYS.take();
}
