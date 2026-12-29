//! An alarm that a task sets again and again, for the time limits of a connection (002 FR-012).

use std::cell::RefCell;
use std::fmt;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use rt_engine::engine::core::lowres_clock::LowresClock;
use rt_engine::engine::core::timer::Timer;

#[derive(Default)]
struct State {
    has_rung: bool,
    waits: Option<Waker>,
}

/// An alarm of the current core. It rings with the precision of the coarse clock of the engine, and dropping it cancels
/// it.
pub struct Alarm {
    timer: Pin<Box<Timer<LowresClock>>>,
    state: Rc<RefCell<State>>,
}

impl fmt::Debug for Alarm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Alarm").field("is_set", &self.timer.armed()).finish_non_exhaustive()
    }
}

impl Default for Alarm {
    fn default() -> Self {
        let state = Rc::new(RefCell::new(State::default()));
        let rings = Rc::clone(&state);
        let timer = Timer::with_callback(move || {
            let waker = {
                let mut state = rings.borrow_mut();
                state.has_rung = true;
                state.waits.take()
            };
            if let Some(waker) = waker {
                waker.wake();
            }
        });
        Self { timer: Box::pin(timer), state }
    }
}

impl Alarm {
    /// Makes it ring after `limit`, and not when it was going to.
    pub fn set(&mut self, limit: Duration) {
        self.timer.as_mut().cancel();
        self.state.borrow_mut().has_rung = false;
        self.timer.as_mut().arm_in(limit);
    }

    /// Ready once, after it rings.
    pub fn poll_rung(&mut self, context: &mut Context<'_>) -> Poll<()> {
        let mut state = self.state.borrow_mut();
        if std::mem::take(&mut state.has_rung) {
            return Poll::Ready(());
        }
        state.waits = Some(context.waker().clone());
        Poll::Pending
    }
}
