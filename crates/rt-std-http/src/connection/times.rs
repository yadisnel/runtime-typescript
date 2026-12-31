//! What a connection does with the time: the programs that are late, and the clients.

use std::task::Context;
use std::time::Duration;

use rt_abi::request_entry::Left;
use rt_http_proto::http2::Abuse;
use rt_http_proto::limits::MIN_PROGRESS;
use rt_http_proto::server::Response;
use rt_runtime::{Alarm, Stopper};

use super::{ARRIVING, Asked, Connection, GATEWAY_TIMEOUT, LINGER_MS, REQUEST_TIMEOUT};
use crate::security::Allowed;
use crate::traffic;
use crate::upload::BAD_REQUEST;

/// The part of the idle time after which a write that waits is looked at for the first time. Most of them end before.
const FIRST_LOOK: u64 = 8;

impl Connection {
    /// Answers the requests whose program is late, which goes on alone.
    fn answer_late(&self, now: u64) {
        let usual = self.shared.options.limits.request_ms;
        let is_late = |asked: &Asked| (asked.late_ms(usual) <= now).then_some(asked.id);
        let late: Vec<u32> = self.answers.borrow().iter().filter_map(is_late).collect();
        for &id in &late {
            let mut answer = Response::problem(GATEWAY_TIMEOUT);
            self.shared.options.security.protect(&mut answer, self.tls.is_some(), Allowed::Nothing);
            self.protocol.borrow_mut().respond(id, &answer);
            if let Some(asked) = self.answers.borrow_mut().iter_mut().find(|asked| asked.id == id) {
                if self.has_all.get() {
                    // The client closed its side while the program worked: the line says that it left, not that it waited.
                    asked.record.end();
                }
                asked.record.answer_whole(&answer);
            }
            self.end_upload(id, Err(BAD_REQUEST));
            self.leave(id, Left::Time);
        }
        if !late.is_empty() {
            self.take(&[]);
        }
    }

    /// When the client is late with what it reads or sends, or the program with an answer.
    fn deadline_ms(&self) -> u64 {
        let idle_ms = self.shared.options.limits.connections.timeouts.idle_ms;
        // The first look says from where to count what the client takes.
        let time = if self.taken.get().is_some() { idle_ms } else { idle_ms / FIRST_LOOK };
        let writing = self.writing_since_ms.get().map_or(u64::MAX, |since| since.saturating_add(time));
        let usual = self.shared.options.limits.request_ms;
        let answers = self.answers.borrow().iter().map(|asked| asked.late_ms(usual)).min().unwrap_or(u64::MAX);
        let ends = self.idle_end_ms().unwrap_or(u64::MAX);
        self.protocol.borrow().deadline_ms().min(writing).min(answers).min(ends)
    }

    /// When a connection without requests ends, once the server does.
    fn idle_end_ms(&self) -> Option<u64> {
        let since = self.ends_since_ms.get()?;
        self.protocol.borrow().is_idle().then(|| since.saturating_add(LINGER_MS))
    }

    /// Whether the client waits for the program: for an answer, or for more of a body whose bytes it has taken.
    fn waits_for_program(&self) -> bool {
        let protocol = self.protocol.borrow();
        self.answers.borrow().iter().any(|asked| asked.since_ms.get() != ARRIVING)
            || self.streams.borrow().keys().any(|&id| protocol.takes_more(id) == Some(true))
    }

    /// Whether the client of a write that waits takes [`MIN_PROGRESS`] bytes in each idle time. The write itself ends when
    /// the system has all of a piece, which says nothing of a client that reads it slowly.
    fn is_client_taking(&self, now: u64, stopper: &Stopper) -> bool {
        let Some(since) = self.writing_since_ms.get() else {
            return true;
        };
        let idle_ms = self.shared.options.limits.connections.timeouts.idle_ms;
        let Some(before) = self.taken.get() else {
            if since.saturating_add(idle_ms / FIRST_LOOK) <= now {
                self.taken.set(Some(stopper.acknowledged_bytes().unwrap_or(0)));
            }
            return true;
        };
        if now < since.saturating_add(idle_ms) {
            return true;
        }
        let taken = stopper.acknowledged_bytes().unwrap_or(0);
        if taken.saturating_sub(before) < MIN_PROGRESS as u64 {
            return false;
        }
        self.writing_since_ms.set(Some(now));
        self.taken.set(Some(taken));
        self.protocol.borrow_mut().touch(now);
        true
    }

    /// Ends what the client is late with. The alarm goes with the time when it rings: a later deadline does not move it.
    pub(super) fn poll_time(&self, context: &mut Context<'_>, (alarm, rings_ms): &mut (Alarm, u64), stopper: &Stopper) {
        let deadline = self.deadline_ms();
        if deadline < *rings_ms {
            alarm.set(Duration::from_millis(deadline.saturating_sub(self.shared.now_ms())));
            *rings_ms = deadline;
        }
        if alarm.poll_rung(context).is_pending() {
            return;
        }
        *rings_ms = u64::MAX;
        self.has_moved.set(true);
        let now = self.shared.now_ms();
        if !self.is_client_taking(now, stopper) {
            stopper.stop_writing();
            return;
        }
        self.answer_late(now);
        if self.idle_end_ms().is_some_and(|end| end <= now) {
            self.protocol.borrow_mut().close();
            return;
        }
        let waits = self.waits_for_program();
        if !waits && self.protocol.borrow().deadline_ms() <= now {
            self.refuse_uploads(REQUEST_TIMEOUT, |id| self.is_arriving(id));
        }
        let mut protocol = self.protocol.borrow_mut();
        if waits {
            protocol.touch(now);
        }
        let cancelled = protocol.expire(now);
        drop(protocol);
        traffic::abuse(Abuse::Stalls, cancelled.len());
        self.start(cancelled);
    }
}
