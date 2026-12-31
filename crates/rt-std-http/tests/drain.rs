//! The end of the server of a core.

use std::future::Future;
use std::pin::pin;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Wake, Waker};

use rt_std_http::drain::{Drain, begun};

/// Counts how often it is woken.
#[derive(Default)]
struct Count(AtomicUsize);

impl Wake for Count {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

impl Count {
    fn new() -> (Arc<Self>, Waker) {
        let count = Arc::new(Self::default());
        (Arc::clone(&count), Waker::from(count))
    }

    fn get(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

#[test]
fn each_connection_is_told_once_to_finish() {
    let drain = Rc::new(Drain::default());
    let ((first, first_waker), (other, other_waker)) = (Count::new(), Count::new());
    let (one, silent) = (drain.enter(), drain.enter());
    assert!(!one.has_to_finish(&first_waker) && !one.has_to_finish(&first_waker));
    assert!(!one.has_to_finish(&other_waker), "another task has the connection now");
    drain.start();
    assert_eq!((first.get(), other.get()), (0, 1));
    assert!(one.has_to_finish(&other_waker) && silent.has_to_finish(&first_waker));
    assert_eq!(drain.open(), 2);
    assert_eq!(format!("{drain:?}"), "Drain { is_on: Cell { value: true }, open: 2, .. }");
}

#[test]
fn a_program_knows_that_the_server_ends() {
    let (count, waker) = Count::new();
    let mut context = Context::from_waker(&waker);
    let mut waits = pin!(begun());
    assert!(waits.as_mut().poll(&mut context).is_pending());
    Rc::new(Drain::default()).start();
    assert_eq!(count.get(), 1);
    assert!(waits.poll(&mut context).is_ready());
    assert!(pin!(begun()).poll(&mut context).is_ready(), "it has begun");
}

#[test]
fn the_core_waits_for_the_last_connection() {
    let drain = Rc::new(Drain::default());
    let (count, waker) = Count::new();
    let mut context = Context::from_waker(&waker);
    let (one, other) = (drain.enter(), drain.enter());
    let mut finished = pin!(drain.finished());
    assert!(finished.as_mut().poll(&mut context).is_pending());
    drop(one);
    assert_eq!(count.get(), 0);
    assert!(finished.as_mut().poll(&mut context).is_pending());
    drop(other);
    assert_eq!(count.get(), 1);
    assert!(finished.as_mut().poll(&mut context).is_ready());
    assert!(pin!(drain.finished()).poll(&mut context).is_ready(), "nobody is there");
}

#[test]
fn one_server_of_several_ends_alone() {
    let drain = Rc::new(Drain::default());
    let (count, waker) = Count::new();
    let mut context = Context::from_waker(&waker);
    let (mut own, mut of_core) = (pin!(drain.begun()), pin!(begun()));
    assert!(own.as_mut().poll(&mut context).is_pending() && of_core.as_mut().poll(&mut context).is_pending());
    drain.start_alone();
    assert_eq!(count.get(), 1);
    assert!(own.poll(&mut context).is_ready() && of_core.poll(&mut context).is_pending());
}

#[test]
fn a_connection_that_is_cut_is_told() {
    let drain = Rc::new(Drain::default());
    let (count, waker) = Count::new();
    let one = drain.enter();
    drain.start_alone();
    assert!(one.has_to_finish(&waker) && !one.is_cut());
    drain.cut();
    assert!(one.is_cut());
    assert_eq!(count.get(), 1, "it was waiting");
}
