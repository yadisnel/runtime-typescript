//! The clock and the alarm of the timers of compiled code (019 FR-015): each core has one timer of the engine, armed for
//! the first of them.

use std::cell::RefCell;
use std::pin::Pin;

use rt_abi::timers::{Host, run_due, set_host};
use rt_engine::engine::core::timer::{Clock, SteadyClockType, SteadyTimePoint, Timer};

use crate::{CoreId, on_core_stop, spawn};

type Alarm = Pin<Box<Timer<SteadyClockType>>>;

thread_local! {
    static ALARM: RefCell<Option<Alarm>> = const { RefCell::new(None) };
}

/// Gives the timers their host, before the cores start.
pub(crate) fn install() {
    set_host(Host { now, wake_at });
    on_core_stop(stop);
}

fn now() -> i64 {
    SteadyClockType::now().0
}

/// The callbacks run in a task of their own, and each one in a turn of who set its timer.
fn ring() {
    spawn(async {
        run_due(crate::turns::run_microtasks);
    });
}

fn wake_at(time: i64) {
    ALARM.with_borrow_mut(|alarm| {
        let alarm = alarm.get_or_insert_with(|| Box::pin(Timer::with_callback(ring)));
        alarm.as_mut().rearm(SteadyTimePoint(time), None);
    });
}

/// The alarm goes before the reactor that holds it.
fn stop(_: CoreId) {
    ALARM.with_borrow_mut(Option::take);
}
