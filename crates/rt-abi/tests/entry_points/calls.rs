//! The operations of a native module, with a module that answers when the test says (`api-rt-abi-calls.md`).

use std::cell::{Cell, RefCell};
use std::future::poll_fn;
use std::pin::pin;
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

use rt_abi::array::Array;
use rt_abi::bytes_entry::rt_bytes_resize;
use rt_abi::calls::{
    self, Answer, Asked, AtEnd, Buffer, Cancelled, Ended, Idle, Module, rt_call_bytes, rt_call_cancel, rt_call_end,
    rt_call_failed, rt_call_new, rt_call_now, rt_call_number, rt_call_put_bytes, rt_call_put_number, rt_call_put_text,
    rt_call_start, rt_call_text, rt_call_texts,
};
use rt_abi::entry::{rt_alloc_array, rt_await, rt_promise_new, rt_string_from_utf8};
use rt_abi::microtasks;
use rt_abi::object::kind;
use rt_abi::request_entry::{Exchange, Left, Received};
use rt_abi::string_object;
use rt_abi::turns::{self, Owner};
use rt_gc::{CollectKind, Heap, RootHandle, TypeInfo};

use crate::common::Core;

const HEAP: u8 = 0;
/// The type of a promise without a value.
const VOID_PROMISE: u32 = 311;
const OPERATION: i64 = 7;
/// The stack of a turn.
const ROOM: usize = 256 << 10;

static MODULE: Module = Module { start, now, stop, at_end };

/// The operations by what happens to them when their request ends; [`OPERATION`] stops.
const FOLLOWS: i64 = 1;
const FINISHES: i64 = 2;
const CLOSES: i64 = 3;

thread_local! {
    static ASKED: RefCell<Vec<Asked>> = const { RefCell::new(Vec::new()) };
    static ENDED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    static STOPS: Cell<usize> = const { Cell::new(0) };
}

fn start(asked: Asked) {
    ASKED.with_borrow_mut(|all| all.push(asked));
}

/// Gives back its arguments; it fails without any.
fn now(asked: Asked) -> Ended {
    let answer = Answer {
        numbers: asked.numbers,
        texts: asked.texts,
        bytes: asked.bytes.into_iter().map(Buffer::Outside).collect(),
    };
    if answer.numbers.is_empty() { Err(answer) } else { Ok(answer) }
}

fn at_end(asked: &Asked) -> AtEnd {
    match asked.operation {
        FOLLOWS => AtEnd::Follows,
        FINISHES => AtEnd::Finishes,
        CLOSES => AtEnd::Closes,
        _ => AtEnd::stops(asked),
    }
}

fn stop() {
    STOPS.set(STOPS.get() + 1);
}

/// Counts how many times it is woken.
#[derive(Default)]
struct Count(AtomicUsize);

impl Wake for Count {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

fn start_calls() -> Core {
    let core = Core::start();
    TypeInfo::register(VOID_PROMISE, 32, &[16, 24]);
    core
}

fn live(pointer: *mut u8) -> NonNull<u8> {
    NonNull::new(pointer).expect("an object")
}

fn string(text: &str) -> *mut u8 {
    // SAFETY: the bytes of a text.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) }
}

fn array(data: &[u8]) -> *mut u8 {
    let length = i64::try_from(data.len()).expect("a length");
    // SAFETY: a type of the runtime, and a live array with that room.
    unsafe {
        let made = rt_alloc_array(kind::ARRAY, kind::RAW, 1, length, HEAP);
        rt_bytes_resize(made, length);
        rt_abi::bytes::bytes_of(live(made)).copy_from_slice(data);
        made
    }
}

fn new_call() -> i64 {
    new_call_of(OPERATION)
}

fn new_call_of(operation: i64) -> i64 {
    // SAFETY: the address of the module.
    unsafe { rt_call_new(MODULE.address(), operation) }
}

/// Notes the end of the call that settles the promise `promise`.
extern "C-unwind" fn ended(promise: *mut u8) {
    ENDED.with_borrow_mut(|ended| ended.push(promise.addr()));
}

/// Starts the call `id`, whose promise the table alone keeps, and gives its address.
fn started(id: i64) -> usize {
    // SAFETY: a promise without a value, which waits for itself; nothing collects before the table has it.
    unsafe {
        let promise = rt_promise_new(VOID_PROMISE, HEAP);
        let _root: RootHandle = Heap::root(live(promise));
        rt_await(promise, promise, ended);
        rt_call_start(promise, id);
        promise.addr()
    }
}

/// The promises that settled since the last time.
fn take_ended() -> Vec<usize> {
    microtasks::run();
    ENDED.with_borrow_mut(std::mem::take)
}

fn text_at(id: i64, place: i64) -> String {
    // SAFETY: any number is a call, and the string is live.
    let text = unsafe { string_object::bytes(live(rt_call_text(id, place, HEAP))) };
    String::from_utf8(text.to_vec()).expect("a text")
}

fn bytes_at(id: i64, place: i64) -> Vec<u8> {
    // SAFETY: any number is a call, and the array is live.
    unsafe { rt_abi::bytes::bytes_of(live(rt_call_bytes(id, place, HEAP))) }.to_vec()
}

fn text_count(id: i64) -> i64 {
    // SAFETY: any number is a call, and the array is live.
    unsafe { live(rt_call_texts(id, HEAP)).cast::<Array>().as_ref() }.length
}

#[test]
fn an_operation_gets_its_arguments_in_order() {
    let _core = start_calls();
    let id = new_call();
    rt_call_put_number(id, 3);
    rt_call_put_number(id, -1);
    // SAFETY: live strings and a live array.
    unsafe {
        rt_call_put_text(id, string("é"));
        rt_call_put_text(id, string(""));
        rt_call_put_bytes(id, array(b"abcdef"), 1, 4);
    }
    started(id);
    let asked = ASKED.take().pop().expect("an operation");
    assert_eq!((asked.id, asked.operation), (id, OPERATION));
    let mut given = asked.arguments();
    assert_eq!((given.number(), given.given::<u32>(), given.number(), given.flag()), (3, None, 0, false));
    assert_eq!((given.text(), given.texts(), given.text()), ("é".to_owned(), vec![String::new()], String::new()));
    assert_eq!((given.data(), given.data()), (b"bcd".to_vec(), Vec::new()));
}

#[test]
fn the_program_reads_the_answer_after_its_promise() {
    let _core = start_calls();
    let id = new_call();
    let promise = started(id);
    Heap::collect(CollectKind::Major);
    assert_eq!(take_ended(), []);
    let answer = Answer {
        numbers: vec![4, 5],
        texts: vec!["a".to_owned(), "b".to_owned()],
        bytes: vec![Buffer::Outside(b"xyz".to_vec()), Buffer::Array(Heap::root(live(array(b"in the heap"))))],
    };
    assert!(calls::finish(id, Ok(answer)));
    Heap::collect(CollectKind::Major);
    assert_eq!(take_ended(), [promise]);
    assert_eq!((rt_call_failed(id), rt_call_number(id, 0), rt_call_number(id, 1)), (0, 4, 5));
    assert_eq!((rt_call_number(id, 2), rt_call_number(id, -1)), (0, 0));
    assert_eq!(
        (text_at(id, 0), text_at(id, 1), text_at(id, 2), text_count(id)),
        ("a".into(), "b".into(), String::new(), 2)
    );
    assert_eq!((bytes_at(id, 0), bytes_at(id, 1), bytes_at(id, 2)), (b"xyz".to_vec(), b"in the heap".to_vec(), vec![]));
    assert_eq!((bytes_at(id, 0), bytes_at(id, 1)), (vec![], vec![]), "bytes are given once");
    rt_call_end(id);
    assert_eq!((rt_call_number(id, 0), text_at(id, 0), text_count(id)), (0, String::new(), 0));
}

#[test]
fn an_operation_that_never_waits_answers_at_once() {
    let _core = start_calls();
    let id = new_call();
    rt_call_put_number(id, 9);
    rt_call_now(id);
    assert_eq!((rt_call_failed(id), rt_call_number(id, 0)), (0, 9));
    rt_call_end(id);
    let id = new_call();
    // SAFETY: a live string.
    unsafe { rt_call_put_text(id, string("why")) };
    rt_call_now(id);
    assert_eq!((rt_call_failed(id), text_at(id, 0)), (1, "why".to_owned()));
}

#[test]
fn a_cancelled_call_fails_and_its_operation_stops() {
    let _core = start_calls();
    let id = new_call();
    let promise = started(id);
    let count = Arc::new(Count::default());
    let waker = Waker::from(Arc::clone(&count));
    let mut cancelled = pin!(Cancelled(id));
    assert_eq!(cancelled.as_mut().poll(&mut Context::from_waker(&waker)), Poll::Pending);
    rt_call_cancel(id);
    assert_eq!(count.0.load(Ordering::Relaxed), 1);
    assert_eq!(cancelled.poll(&mut Context::from_waker(&waker)), Poll::Ready(()));
    assert_eq!((take_ended(), rt_call_failed(id), text_count(id)), (vec![promise], 1, 0));
    assert!(!calls::finish(id, Ok(Answer::default())), "a late answer");
    rt_call_cancel(id);
    assert_eq!(take_ended(), [], "the promise settles once");
}

#[test]
fn an_operation_that_would_end_after_its_call_is_dropped_before() {
    let _core = start_calls();
    let mut context = Context::from_waker(Waker::noop());
    let (id, runs) = (new_call(), Cell::new(0));
    started(id);
    let operation = poll_fn(|_| {
        runs.set(runs.get() + 1);
        if runs.get() == 1 { Poll::Pending } else { Poll::Ready(Ok(Answer::default())) }
    });
    let mut running = pin!(calls::unless_cancelled(id, operation));
    assert!(running.as_mut().poll(&mut context).is_pending());
    rt_call_cancel(id);
    assert!(matches!(running.poll(&mut context), Poll::Ready(None)));
    assert_eq!(runs.get(), 1);
    let id = new_call();
    started(id);
    let answer = std::future::ready(Ok(Answer::of_numbers(vec![1])));
    let given = pin!(calls::unless_cancelled(id, answer)).poll(&mut context);
    assert!(matches!(given, Poll::Ready(Some(Ok(answer))) if answer.numbers == [1]));
}

#[test]
fn an_operation_without_a_core_ends_when_it_can() {
    thread_local! {
        static IS_OPEN: Cell<bool> = const { Cell::new(false) };
    }
    let _core = start_calls();
    let operation = |number| {
        poll_fn(move |_| if IS_OPEN.get() { Poll::Ready(Ok(Answer::of_numbers(vec![number]))) } else { Poll::Pending })
    };
    let [first, second, last] = [(); 3].map(|()| new_call());
    let [one, two, three] = [first, second, last].map(started);
    calls::finish_later(first, operation(1));
    calls::finish_later(second, operation(2));
    assert!(!calls::go_on());
    rt_call_cancel(second);
    assert_eq!(take_ended(), [two]);
    IS_OPEN.set(true);
    assert!(calls::go_on() && !calls::go_on());
    assert_eq!((take_ended(), rt_call_number(first, 0)), (vec![one], 1));
    calls::finish_later(last, operation(3));
    assert_eq!((take_ended(), rt_call_number(last, 0)), (vec![three], 3));
}

#[test]
fn the_calls_of_a_request_end_with_it() {
    let _core = start_calls();
    let request = Owner::request();
    let kept = new_call();
    let promise = started(kept);
    let gone = turns::run(request, ROOM, || {
        let gone = new_call();
        started(gone);
        gone
    });
    calls::end_of(request);
    assert!(!calls::finish(gone, Ok(Answer::default())));
    assert!(calls::finish(kept, Ok(Answer::default())));
    assert_eq!(take_ended(), [promise]);
}

/// Starts a call of `operation` in the code of `owner`.
fn started_by(owner: Owner, operation: i64) -> i64 {
    turns::run(owner, ROOM, || {
        let id = new_call_of(operation);
        started(id);
        id
    })
}

/// Polls the operation of the call `id`, which never ends by itself, and ends the call as a core does.
fn step(id: i64) {
    let operation = pin!(calls::unless_cancelled(id, std::future::pending()));
    if let Poll::Ready(Some(ended)) = operation.poll(&mut Context::from_waker(Waker::noop())) {
        calls::finish(id, ended);
    }
}

/// Whether the call `id` failed, and why.
fn failure(id: i64) -> (u8, i64) {
    (rt_call_failed(id), rt_call_number(id, 0))
}

#[test]
fn nobody_waits_for_a_request_and_only_what_follows_it_stops() {
    let _core = start_calls();
    let owner = Owner::request();
    let exchange = Exchange::new(Received::default(), owner);
    let [stops, follows, finishes, closes] =
        [OPERATION, FOLLOWS, FINISHES, CLOSES].map(|operation| started_by(owner, operation));
    let of_another = started_by(Owner::request(), FOLLOWS);
    exchange.leave(Left::Client);
    exchange.leave(Left::Time);
    let all = [stops, follows, finishes, closes, of_another];
    all.into_iter().for_each(step);
    assert_eq!(all.map(failure), [(0, 0), (1, 1), (0, 0), (0, 0), (0, 0)]);
    let undoes = started_by(owner, FOLLOWS);
    step(undoes);
    assert_eq!(failure(undoes), (0, 0), "what starts later runs");
}

#[test]
fn a_request_that_ends_waits_for_what_the_program_gives_back() {
    let _core = start_calls();
    let owner = Owner::request();
    let exchange = Exchange::new(Received::default(), owner);
    let [follows, closes] = [FOLLOWS, CLOSES].map(|operation| started_by(owner, operation));
    let count = Arc::new(Count::default());
    let waker = Waker::from(Arc::clone(&count));
    let mut context = Context::from_waker(&waker);
    let is_late = Cell::new(false);
    let grace = poll_fn(|_| if is_late.get() { Poll::Ready(()) } else { Poll::Pending });
    let mut settled = pin!(exchange.settle(grace));
    assert!(settled.as_mut().poll(&mut context).is_pending());
    step(follows);
    assert_eq!(failure(follows), (1, 3));
    assert!(count.0.load(Ordering::Relaxed) > 0, "the end of an operation wakes who waits");
    let undoes = started_by(owner, FOLLOWS);
    assert!(settled.as_mut().poll(&mut context).is_pending());
    is_late.set(true);
    assert!(settled.as_mut().poll(&mut context).is_pending());
    step(undoes);
    assert_eq!(failure(undoes), (1, 3), "it had its time");
    let [refused, last] = [FINISHES, CLOSES].map(|operation| started_by(owner, operation));
    assert_eq!((failure(refused), failure(last)), ((1, 3), (0, 0)));
    assert!(calls::finish(last, Ok(Answer::default())));
    assert!(settled.as_mut().poll(&mut context).is_pending());
    assert!(calls::finish(closes, Ok(Answer::default())));
    microtasks::run();
    assert!(settled.poll(&mut context).is_ready());
}

thread_local! {
    static UNDOES: Cell<i64> = const { Cell::new(0) };
}

/// What the program does after an operation that stopped: it starts another one.
extern "C-unwind" fn undo(_: *mut u8) {
    let call = new_call_of(FOLLOWS);
    started(call);
    UNDOES.set(call);
}

#[test]
fn a_request_that_ends_waits_for_the_code_that_an_operation_lets_go_on() {
    let _core = start_calls();
    let owner = Owner::request();
    let exchange = Exchange::new(Received::default(), owner);
    let count = Arc::new(Count::default());
    let waker = Waker::from(Arc::clone(&count));
    let mut context = Context::from_waker(&waker);
    let mut settled = pin!(exchange.settle(std::future::pending()));
    turns::run(owner, ROOM, || {
        microtasks::enqueue_function(undo);
        assert!(settled.as_mut().poll(&mut context).is_pending(), "its code has not run yet");
    });
    assert!(count.0.load(Ordering::Relaxed) > 0, "the end of its code wakes who waits");
    assert!(settled.as_mut().poll(&mut context).is_pending());
    assert!(calls::finish(UNDOES.get(), Ok(Answer::default())));
    microtasks::run();
    assert!(settled.poll(&mut context).is_ready());
}

#[test]
fn the_end_of_a_request_asks_nothing_of_the_others() {
    const REQUESTS: usize = 20_000;
    let _core = start_calls();
    let counts = [Arc::new(Count::default()), Arc::new(Count::default())];
    let [one, other] = [Owner::request(), Owner::request()];
    let [first, second] = [one, other].map(|owner| started_by(owner, FINISHES));
    let wakers = counts.each_ref().map(|count| Waker::from(Arc::clone(count)));
    let [mut waits, mut stays] = [one, other].map(|owner| Box::pin(calls::settled(owner)));
    assert!(waits.as_mut().poll(&mut Context::from_waker(&wakers[0])).is_pending());
    assert!(stays.as_mut().poll(&mut Context::from_waker(&wakers[1])).is_pending());
    assert!(calls::finish(first, Ok(Answer::default())));
    microtasks::run();
    assert_eq!(counts.map(|count| count.0.load(Ordering::Relaxed)), [1, 0]);
    assert!(waits.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_ready());

    let owners: Vec<Owner> = std::iter::repeat_with(Owner::request).take(REQUESTS).collect();
    let all: Vec<i64> = owners.iter().map(|owner| started_by(*owner, FOLLOWS)).collect();
    let start = Instant::now();
    for owner in &owners {
        calls::leave(*owner, Left::Client);
        calls::end_of(*owner);
    }
    // With a look at every operation of the core, they take 400 million steps.
    assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
    assert!(all.iter().all(|id| !calls::finish(*id, Ok(Answer::default()))));
    assert!(calls::finish(second, Ok(Answer::default())), "another request goes on");
}

#[test]
fn a_request_without_operations_ends_at_once() {
    let _core = start_calls();
    let kept = new_call_of(FOLLOWS);
    started(kept);
    let exchange = Exchange::new(Received::default(), Owner::request());
    let settled = pin!(exchange.settle(std::future::pending()));
    assert!(settled.poll(&mut Context::from_waker(Waker::noop())).is_ready());
    calls::leave(Owner::CORE, Left::Client);
    step(kept);
    assert_eq!(failure(kept), (0, 0), "the core has no client that leaves");
}

#[test]
fn a_core_is_idle_without_operations() {
    let _core = start_calls();
    let mut context = Context::from_waker(Waker::noop());
    let mut idle = pin!(Idle);
    let (one, other) = (new_call(), new_call());
    assert_eq!(idle.as_mut().poll(&mut context), Poll::Ready(()), "calls that have not started");
    started(one);
    started(other);
    assert_eq!(idle.as_mut().poll(&mut context), Poll::Pending);
    calls::finish(one, Ok(Answer::default()));
    assert_eq!(idle.as_mut().poll(&mut context), Poll::Pending);
    rt_call_end(other);
    assert_eq!(idle.as_mut().poll(&mut context), Poll::Ready(()));
}

#[test]
fn a_module_stops_with_its_core() {
    let core = start_calls();
    let id = new_call();
    started(id);
    new_call();
    drop(core);
    assert_eq!(STOPS.get(), 1);
    assert!(!calls::finish(id, Ok(Answer::default())));
}
