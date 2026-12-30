//! What the server knows of a request until its answer ends, for the line of the log (033 FR-010) and for the
//! metrics (FR-012).

use std::cell::OnceCell;
use std::rc::Rc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use rt_abi::log_entry;
use rt_abi::math_entry::rt_math_random;
use rt_abi::request_entry::{Exchange, Note};
use rt_abi::smp_entry::rt_core_id;
use rt_abi::trace_context;
use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;

use crate::connection::Shared;
use crate::request_log::{Finished, path_of};
use crate::traffic::{self, Open};

/// The status of a request whose client left before its answer, which nobody got. It is the one that nginx writes.
const LEFT: u16 = 499;
const HEAD: &str = "HEAD";
/// The statuses whose answers have no body (RFC 9110, section 6.4.1).
const WITHOUT_BODY: [u16; 3] = [204, 205, 304];

/// A request that has not ended.
pub(crate) struct Record {
    shared: Rc<Shared>,
    method: String,
    path: String,
    /// The trace that its headers say.
    told: Option<String>,
    since: Instant,
    /// Where its connection finds the request for the program, until it has its answer.
    exchange: Option<Rc<OnceCell<Rc<Exchange>>>>,
    status: u16,
    bytes: u64,
    /// The level of its line, when it leaves one.
    level: Option<u8>,
    route: Option<String>,
    trace: String,
    /// Its stream, in HTTP/2.
    stream: Option<Open>,
    has_ended: bool,
}

impl Record {
    pub(crate) fn new(
        request: &Request,
        shared: &Rc<Shared>,
        exchange: &Rc<OnceCell<Rc<Exchange>>>,
        stream: Option<Open>,
    ) -> Self {
        Self {
            shared: Rc::clone(shared),
            method: request.method.clone(),
            path: path_of(&request.target).to_owned(),
            told: trace_context::told(&request.headers),
            since: Instant::now(),
            exchange: Some(Rc::clone(exchange)),
            status: LEFT,
            bytes: 0,
            level: None,
            route: None,
            trace: String::new(),
            stream,
            has_ended: false,
        }
    }

    /// Takes the status of its answer, and what the program has said of its line.
    pub(crate) fn answer(&mut self, status: u16) {
        let Some(exchange) = self.exchange.take() else { return };
        let exchange = exchange.get();
        let Note { route, logged } = exchange.map(|exchange| exchange.note()).unwrap_or_default();
        let mut log = self.shared.log.borrow_mut();
        if let Some(options) = log_entry::take_changes() {
            log.change(&options);
        }
        self.status = status;
        self.level = log.level(logged, || rt_math_random());
        self.route = route;
        if self.level.is_some() {
            let own = exchange.map(|exchange| exchange.trace()).or_else(|| self.told.take());
            self.trace = own.unwrap_or_else(trace_context::begun);
        }
    }

    /// The same for an answer that has its whole body.
    pub(crate) fn answer_whole(&mut self, response: &Response) {
        self.answer(response.status);
        if self.method != HEAD && !WITHOUT_BODY.contains(&response.status) {
            self.send(response.body.len() as u64);
        }
    }

    /// Counts some bytes of the body that go to the client.
    pub(crate) fn send(&mut self, bytes: u64) {
        self.bytes += bytes;
    }

    /// Counts the request and writes its line. One without an answer is of a client that has left.
    pub(crate) fn end(&mut self) {
        self.answer(LEFT);
        if std::mem::replace(&mut self.has_ended, true) {
            return;
        }
        self.stream = None;
        let taken_micros = u32::try_from(self.since.elapsed().as_micros()).unwrap_or(u32::MAX);
        let route = self.route.as_deref();
        traffic::count(route.unwrap_or_default(), &self.method, self.status, self.bytes, taken_micros);
        let Some(level) = self.level.take() else { return };
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let finished = Finished {
            method: &self.method,
            path: &self.path,
            route,
            status: self.status,
            bytes: self.bytes,
            taken_micros,
            trace: &self.trace,
            micros: i64::try_from(now.as_micros()).unwrap_or(i64::MAX),
            core: rt_core_id(),
        };
        log_entry::write(&self.shared.log.borrow().line(level, &finished));
    }
}
