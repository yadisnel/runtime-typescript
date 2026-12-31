//! The end of the server of a core: its connections finish what they have, and the core waits for
//! them.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;
use std::future::poll_fn;
use std::rc::Rc;
use std::task::{Poll, Waker};

use crate::waits::Waits;

thread_local! {
    /// Whether the server of this core has begun to end.
    static HAS_BEGUN: Cell<bool> = const { Cell::new(false) };
    /// The programs that wait to know it.
    static PROGRAMS: RefCell<Waits> = RefCell::default();
}

/// Waits until the server of this core begins to end.
pub async fn begun() {
    poll_fn(|context| {
        if HAS_BEGUN.get() {
            return Poll::Ready(());
        }
        PROGRAMS.with_borrow_mut(|waits| waits.wait(context));
        Poll::Pending
    })
    .await;
}

/// The connections of a core that are open.
#[derive(Default)]
pub struct Drain {
    is_on: Cell<bool>,
    /// Whether the connections end at once.
    is_cut: Cell<bool>,
    next: Cell<u64>,
    /// What wakes each one, once it has waited for something.
    open: RefCell<BTreeMap<u64, Option<Waker>>>,
    /// What waits for the last one.
    waits: RefCell<Option<Waker>>,
    /// The programs that wait to know that they finish.
    programs: RefCell<Waits>,
}

impl fmt::Debug for Drain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Drain").field("is_on", &self.is_on).field("open", &self.open()).finish_non_exhaustive()
    }
}

/// An open connection, until it is dropped.
#[derive(Debug)]
pub struct Entered {
    drain: Rc<Drain>,
    number: u64,
    waker: RefCell<Option<Waker>>,
}

impl Drain {
    /// Notes a connection.
    #[must_use]
    pub fn enter(self: &Rc<Self>) -> Entered {
        let number = self.next.replace(self.next.get() + 1);
        self.open.borrow_mut().insert(number, None);
        Entered { drain: Rc::clone(self), number, waker: RefCell::default() }
    }

    /// How many connections are open.
    #[must_use]
    pub fn open(&self) -> usize {
        self.open.borrow().len()
    }

    /// Tells the connections to finish, and the programs that wait in [`begun`].
    pub fn start(&self) {
        HAS_BEGUN.set(true);
        PROGRAMS.with_borrow_mut(Waits::wake);
        self.start_alone();
    }

    /// The same for one server of several, which only tells the programs that wait in [`Self::begun`].
    pub fn start_alone(&self) {
        self.is_on.set(true);
        self.programs.borrow_mut().wake();
        self.wake();
    }

    /// Ends the connections that are open without waiting for what they have.
    pub fn cut(&self) {
        self.is_cut.set(true);
        self.wake();
    }

    /// Waits until the connections have to finish.
    pub async fn begun(&self) {
        poll_fn(|context| {
            if self.is_on.get() {
                return Poll::Ready(());
            }
            self.programs.borrow_mut().wait(context);
            Poll::Pending
        })
        .await;
    }

    fn wake(&self) {
        // A connection that is woken may end at once, and it is no longer in the list.
        let wakers: Vec<Waker> = self.open.borrow().values().flatten().cloned().collect();
        wakers.into_iter().for_each(Waker::wake);
    }

    /// Waits until no connection is open.
    pub async fn finished(&self) {
        poll_fn(|context| {
            if self.open() == 0 {
                return Poll::Ready(());
            }
            *self.waits.borrow_mut() = Some(context.waker().clone());
            Poll::Pending
        })
        .await;
    }
}

impl Entered {
    /// Whether the connection has to end at once.
    #[must_use]
    pub fn is_cut(&self) -> bool {
        self.drain.is_cut.get()
    }

    /// Whether the connection has to finish. If not, `waker` is woken when it has to; in any case, when it has to end
    /// at once.
    pub fn has_to_finish(&self, waker: &Waker) -> bool {
        let mut own = self.waker.borrow_mut();
        if !own.as_ref().is_some_and(|own| own.will_wake(waker)) {
            *own = Some(waker.clone());
            self.drain.open.borrow_mut().insert(self.number, Some(waker.clone()));
        }
        self.drain.is_on.get()
    }
}

impl Drop for Entered {
    fn drop(&mut self) {
        self.drain.open.borrow_mut().remove(&self.number);
        if self.drain.open() == 0
            && let Some(waker) = self.drain.waits.take()
        {
            waker.wake();
        }
    }
}
