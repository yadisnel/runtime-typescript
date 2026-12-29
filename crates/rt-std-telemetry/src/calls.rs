//! The operations that `std/trace/` asks for (010 `contracts/api-rt-abi-calls.md`), numbered as in its `calls.ts`. None of
//! them waits.

use std::cell::RefCell;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rt_abi::calls::{Answer, Arguments, Asked, Ended, Module, finish_now};

use crate::exporter::{CoreSpans, Exporter, Options};
use crate::otlp::Encoding;
use crate::spans::{Attributes, Event, Span, Value, id};

/// The module that `rt_telemetry_module` gives.
pub static MODULE: Module = Module { start, now, stop };

/// An operation; its number is its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Takes whether the collector speaks TLS, its port, whether the body is JSON and the nanoseconds between two
    /// requests; its host and its path; how many headers there are, each one with its name and its value; and the
    /// attributes of the program.
    Configure,
    /// Takes a span: the number of its kind, its start, its end and whether an error ended it; its trace, its identifier,
    /// that of its parent, its `tracestate`, its name and the message of the error; its attributes; and how many events
    /// it has, each one with its time, its name and its attributes.
    Export,
    /// Gives how many spans of the program were lost.
    Dropped,
}

impl Operation {
    const ALL: [Self; 3] = [Self::Configure, Self::Export, Self::Dropped];
}

/// The thread of the program, and how many cores leave spans for it.
struct Program {
    exporter: Exporter,
    options: Options,
    cores: usize,
}

static PROGRAM: Mutex<Option<Program>> = Mutex::new(None);

thread_local! {
    static SPANS: RefCell<Option<CoreSpans>> = const { RefCell::new(None) };
}

fn program() -> MutexGuard<'static, Option<Program>> {
    PROGRAM.lock().unwrap_or_else(PoisonError::into_inner)
}

fn start(asked: Asked) {
    finish_now(asked.id, async { now(asked) });
}

/// The core ends. The last one waits until its spans have gone.
fn stop() {
    if SPANS.take().is_none() {
        return;
    }
    let mut program = program();
    if let Some(own) = program.as_mut() {
        own.cores -= 1;
        if own.cores == 0 {
            drop(program.take());
        }
    }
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
        Some(Operation::Configure) => configure(options(&mut given)),
        Some(Operation::Export) => {
            if let Some(span) = span(&mut given) {
                SPANS.with_borrow(|spans| spans.as_ref().map(|spans| spans.push(span)));
            }
            Ok(Answer::default())
        }
        Some(Operation::Dropped) => {
            let dropped = program().as_ref().map_or(0, |program| program.exporter.dropped());
            Ok(Answer::of_numbers(vec![dropped.cast_signed()]))
        }
        None => Err(Answer::of_texts(vec!["there is no such operation".to_owned(), "EINVAL".to_owned()])),
    }
}

/// Sets the exporter of the program, which the first core starts. The others say the same options.
fn configure(options: Options) -> Ended {
    let mut program = program();
    let own = if let Some(own) = program.as_mut() {
        if own.options != options {
            own.exporter.set_options(options.clone());
            own.options = options;
        }
        own
    } else {
        let exporter = Exporter::start(options.clone())
            .map_err(|error| Answer::of_texts(vec![error.to_string(), "EAGAIN".to_owned()]))?;
        program.insert(Program { exporter, options, cores: 0 })
    };
    SPANS.with_borrow_mut(|spans| {
        if spans.is_none() {
            own.cores += 1;
            *spans = Some(own.exporter.core());
        }
    });
    Ok(Answer::default())
}

fn options(given: &mut Arguments) -> Options {
    Options {
        is_tls: given.flag(),
        port: given.given().unwrap_or_default(),
        encoding: if given.flag() { Encoding::Json } else { Encoding::Protobuf },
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

fn span(given: &mut Arguments) -> Option<Span> {
    let kind = given.given().unwrap_or(1);
    let (start, end) = (given.given().unwrap_or_default(), given.given().unwrap_or_default());
    let has_failed = given.flag();
    let (trace, own, parent) = (given.text(), given.text(), given.text());
    let (state, name, failure) = (given.text(), given.text(), given.text());
    let attributes = attributes(given);
    let count = given.number();
    Some(Span {
        trace_id: id(&trace)?,
        span_id: id(&own)?,
        parent_id: id(&parent),
        state,
        name,
        kind,
        start,
        end,
        attributes,
        events: (0..count).map(|_| event(given)).collect(),
        failure: has_failed.then_some(failure),
    })
}
