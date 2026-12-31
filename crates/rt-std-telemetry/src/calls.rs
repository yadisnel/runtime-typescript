//! The operations that `std/trace/` asks for (`contracts/api-rt-abi-calls.md`), numbered as in its `calls.ts`. None of
//! them waits.

use std::cell::RefCell;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::LocalKey;
use std::time::Duration;

use rt_abi::calls::{Answer, Arguments, Asked, AtEnd, Ended, Module, finish_now};
use rt_std_net::link::random;

use crate::exporter::{Exporter, Item, Options, Outbox};
use crate::otlp::Encoding;
use crate::report::{Format, Report, network};
use crate::spans::{Attributes, Event, Span, Value, id};

/// The module that `rt_telemetry_module` gives.
pub static MODULE: Module = Module { start, now, stop, at_end: AtEnd::stops };

/// An operation; its number is its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Takes whether the collector speaks TLS, its port, how the body is written and the nanoseconds between two
    /// requests; its host and its path; how many headers there are, each one with its name and its value; and the
    /// attributes of the program.
    Configure,
    /// Takes a span: the number of its kind, its start, its end and whether an error ended it; the two parts of its trace,
    /// its identifier and that of its parent, 0 when it has none, each one as a number of 64 bits; its `tracestate`, its
    /// name and the message of the error; its attributes; and how many events it has, each one with its time, its name and
    /// its attributes.
    Export,
    /// Gives how many spans of the program were lost, and how many reports.
    Dropped,
    /// Takes the same as `Configure`, for the reports.
    ConfigureReports,
    /// Takes an error that nobody caught: its time; its stack, its kind, its island, the method, the path, the route and the trace of
    /// its request, and the address of its client.
    Report,
}

impl Operation {
    const ALL: [Self; 5] = [Self::Configure, Self::Export, Self::Dropped, Self::ConfigureReports, Self::Report];
}

/// A thread of the program, and how many cores leave items for it.
struct Program<T: Item> {
    exporter: Exporter<T>,
    options: Options<T::Encoding>,
    cores: usize,
}

/// What the program sends of a kind: the thread, which the first core starts, and what the current core leaves for it.
struct Signal<T: Item> {
    program: Mutex<Option<Program<T>>>,
    outbox: &'static LocalKey<RefCell<Option<Outbox<T>>>>,
}

thread_local! {
    static OWN_SPANS: RefCell<Option<Outbox<Span>>> = const { RefCell::new(None) };
    static OWN_REPORTS: RefCell<Option<Outbox<Report>>> = const { RefCell::new(None) };
}

static SPANS: Signal<Span> = Signal { program: Mutex::new(None), outbox: &OWN_SPANS };
static REPORTS: Signal<Report> = Signal { program: Mutex::new(None), outbox: &OWN_REPORTS };

impl<T: Item> Signal<T> {
    fn program(&self) -> MutexGuard<'_, Option<Program<T>>> {
        self.program.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sets the exporter of the program, which the first core starts. The others say the same options.
    fn configure(&self, options: Options<T::Encoding>) -> Ended {
        let mut program = self.program();
        let own = if let Some(own) = program.as_mut() {
            if own.options != options {
                own.exporter.set_options(options.clone());
                own.options = options;
            }
            own
        } else {
            let exporter = Exporter::start(options.clone()).map_err(|error| failed(&error, "EAGAIN"))?;
            program.insert(Program { exporter, options, cores: 0 })
        };
        self.outbox.with_borrow_mut(|outbox| {
            if outbox.is_none() {
                own.cores += 1;
                *outbox = Some(own.exporter.core());
            }
        });
        Ok(Answer::default())
    }

    /// Leaves an item for the thread, when there is one.
    fn push(&self, item: T) {
        self.outbox.with_borrow(|outbox| outbox.as_ref().map(|outbox| outbox.push(item)));
    }

    fn dropped(&self) -> i64 {
        self.program().as_ref().map_or(0, |program| program.exporter.dropped().cast_signed())
    }

    /// The core ends. The last one waits until its items have gone.
    fn leave(&self) {
        if self.outbox.take().is_none() {
            return;
        }
        let mut program = self.program();
        if let Some(own) = program.as_mut() {
            own.cores -= 1;
            if own.cores == 0 {
                drop(program.take());
            }
        }
    }
}

fn failed(error: &dyn ToString, code: &str) -> Answer {
    Answer::of_texts(vec![error.to_string(), code.to_owned()])
}

fn start(asked: Asked) {
    finish_now(asked.id, async { now(asked) });
}

fn stop() {
    SPANS.leave();
    REPORTS.leave();
}

/// Runs an operation.
///
/// # Errors
///
/// The message and the code of the error.
pub fn now(asked: Asked) -> Ended {
    let operation = usize::try_from(asked.operation).ok().and_then(|at| Operation::ALL.get(at).copied());
    let mut given = asked.arguments();
    match operation {
        Some(Operation::Configure) => {
            SPANS.configure(options(&mut given, |json| if json == 1 { Encoding::Json } else { Encoding::Protobuf }))
        }
        Some(Operation::Export) => {
            SPANS.push(span(&mut given));
            Ok(Answer::default())
        }
        Some(Operation::Dropped) => Ok(Answer::of_numbers(vec![SPANS.dropped(), REPORTS.dropped()])),
        Some(Operation::ConfigureReports) => REPORTS.configure(options(&mut given, |format| match format {
            0 => Format::Otlp(Encoding::Protobuf),
            1 => Format::Otlp(Encoding::Json),
            _ => Format::Sentry,
        })),
        Some(Operation::Report) => {
            let id = random().map_err(|error| failed(&error, "EIO"))?;
            REPORTS.push(report(id, &mut given));
            Ok(Answer::default())
        }
        None => Err(Answer::of_texts(vec!["there is no such operation".to_owned(), "EINVAL".to_owned()])),
    }
}

/// Reads where a kind of items goes; `encoding` gives how a number says that they are written.
fn options<E>(given: &mut Arguments, encoding: impl Fn(i64) -> E) -> Options<E> {
    Options {
        is_tls: given.flag(),
        port: given.given().unwrap_or_default(),
        encoding: encoding(given.number()),
        interval: Duration::from_nanos(given.given().unwrap_or(1)),
        host: given.text(),
        path: given.text(),
        headers: headers(given),
        resource: attributes(given),
    }
}

fn headers(given: &mut Arguments) -> Vec<(String, String)> {
    let count = given.number();
    (0..count).map(|_| (given.text(), given.text())).collect()
}

/// Reads how many attributes there are; and for each one its key, the kind of its value and the value.
fn attributes(given: &mut Arguments) -> Attributes {
    let count = given.number();
    let value = |given: &mut Arguments| match given.number() {
        0 => Value::Text(given.text()),
        1 => Value::Integer(given.number()),
        2 => Value::Boolean(given.flag()),
        // A float goes as its text: the parts of a call are integers, texts and bytes.
        _ => Value::Float(given.text().parse().unwrap_or(f64::NAN)),
    };
    (0..count).map(|_| (given.text(), value(given))).collect()
}

fn event(given: &mut Arguments) -> Event {
    Event { time: given.given().unwrap_or_default(), name: given.text(), attributes: attributes(given) }
}

fn span(given: &mut Arguments) -> Span {
    let kind = given.given().unwrap_or(1);
    let (start, end) = (given.given().unwrap_or_default(), given.given().unwrap_or_default());
    let has_failed = given.flag();
    let (high, low) = (given.number(), given.number());
    let (own, parent) = (given.number(), given.number());
    let (state, name, failure) = (given.text(), given.text(), given.text());
    let attributes = attributes(given);
    let count = given.number();
    Span {
        trace_id: ((u128::from(high.cast_unsigned()) << 64) | u128::from(low.cast_unsigned())).to_be_bytes(),
        span_id: own.to_be_bytes(),
        parent_id: (parent != 0).then(|| parent.to_be_bytes()),
        state,
        name,
        kind,
        start,
        end,
        attributes,
        events: (0..count).map(|_| event(given)).collect(),
        failure: has_failed.then_some(failure),
    }
}

fn report(id_of_report: [u8; 16], given: &mut Arguments) -> Report {
    Report {
        id: id_of_report,
        time: given.given().unwrap_or_default(),
        stack: given.text(),
        kind: given.text(),
        island: given.text(),
        method: given.text(),
        path: given.text(),
        route: given.text(),
        trace_id: id(&given.text()),
        client: network(&given.text()),
    }
}
