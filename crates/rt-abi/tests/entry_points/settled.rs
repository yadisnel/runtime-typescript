//! A promise as a future of Rust: the runtime waits this way for the initialization of the modules (009 FR-015).

use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::task::{Context, Poll, Wake};

use rt_abi::error::{ErrorClass, new_error};
use rt_abi::header::Region;
use rt_abi::microtasks;
use rt_abi::promise::{new_promise, reject, resolve};
use rt_abi::rejection::Rejection;
use rt_abi::settled::Settled;
use rt_gc::TypeInfo;

use crate::common::Core;

/// `promise <void>`.
const PROMISE: u32 = 264;

/// Counts the times something wakes it.
struct Wakes(AtomicU32);

impl Wake for Wakes {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn poll(settled: &mut Settled, wakes: &Arc<Wakes>) -> Poll<Result<(), Rejection>> {
    Pin::new(settled).poll(&mut Context::from_waker(&wakes.clone().into()))
}

#[test]
fn rust_waits_for_a_promise() {
    let _core = Core::start();
    TypeInfo::register(PROMISE, 32, &[16, 24]);
    let wakes = Arc::new(Wakes(AtomicU32::new(0)));
    let count = || wakes.0.load(Ordering::SeqCst);
    // SAFETY: live promises of the heap, and a live error.
    unsafe {
        let promise = new_promise(PROMISE, Region::Heap).expect("memory");
        let mut settled = Settled::new(promise).expect("memory");
        assert!(poll(&mut settled, &wakes).is_pending() && poll(&mut settled, &wakes).is_pending());
        resolve(promise, std::ptr::null()).expect("no value");
        assert_eq!(count(), 0, "it wakes in a microtask");
        microtasks::run();
        assert_eq!(count(), 1, "one poll replaces the one before");
        assert!(matches!(poll(&mut settled, &wakes), Poll::Ready(Ok(()))));

        let refused = new_promise(PROMISE, Region::Heap).expect("memory");
        let mut settled = Settled::new(refused).expect("memory");
        assert!(poll(&mut settled, &wakes).is_pending());
        let error = new_error(ErrorClass::Range, "ERR_TEST", "far").expect("memory");
        reject(refused, error.as_ptr()).expect("both in the heap");
        microtasks::run();
        let Poll::Ready(Err(rejection)) = poll(&mut settled, &wakes) else { panic!("it is rejected") };
        assert!(rejection.text().starts_with("RangeError: far"), "{}", rejection.text());

        let dropped = new_promise(PROMISE, Region::Heap).expect("memory");
        let mut settled = Settled::new(dropped).expect("memory");
        assert!(poll(&mut settled, &wakes).is_pending());
        drop(settled);
        resolve(dropped, std::ptr::null()).expect("no value");
        microtasks::run();
        assert_eq!(count(), 2, "nothing wakes what does not wait any more");
    }
}
