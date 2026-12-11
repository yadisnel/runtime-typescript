//! Dropping a long chain of deleters runs every action once, outermost first, without
//! recursion: before, each link dropped the next one from inside its own drop, so a chain of a
//! receive buffer full of packets overflowed the 128 KiB stack of an engine thread in a build
//! without optimization and corrupted the heap below it (found in `cov3_net_tcp_test`).
#![cfg(target_os = "linux")]

use std::cell::RefCell;
use std::rc::Rc;

use rt_engine::engine::core::deleter::{Deleter, make_deleter_with};

/// Far deeper than any stack can hold one frame per link.
const LINKS: usize = 1_000_000;

#[test]
fn a_million_links_drop_in_order_without_recursion() {
    let order = Rc::new(RefCell::new(Vec::with_capacity(LINKS)));
    let mut chain = Deleter::new();
    for id in 0..LINKS {
        let order = Rc::clone(&order);
        chain = make_deleter_with(chain, move || order.borrow_mut().push(id));
    }
    drop(chain);
    let order = order.borrow();
    assert_eq!(order.len(), LINKS);
    assert!(order.iter().rev().enumerate().all(|(i, id)| i == *id), "outermost link first");
}

#[test]
fn a_shared_link_runs_once_when_its_last_share_drops() {
    let runs = Rc::new(RefCell::new(0));
    let r = Rc::clone(&runs);
    let mut inner = make_deleter_with(Deleter::new(), move || *r.borrow_mut() += 1);
    let share = inner.share();
    let outer = make_deleter_with(inner, || {});
    drop(outer);
    assert_eq!(*runs.borrow(), 0, "the other share keeps it alive");
    drop(share);
    assert_eq!(*runs.borrow(), 1);
}

#[test]
fn test_builds_put_a_guard_page_under_engine_thread_stacks() {
    assert!(
        cfg!(engine_thread_stack_guards),
        "an overflow must fault on the guard, not corrupt the heap"
    );
}
