//! The bodies past `limits.body` of a connection, on their way to the programs that take them.

use std::rc::Rc;
use std::task::{Context, Poll};

use super::{ARRIVING, Connection};
use crate::upload::{Arrived, BAD_REQUEST, Takes, Upload};

impl Connection {
    /// Says from when the time of the request `id` counts.
    fn count_from(&self, id: u32, since_ms: u64) {
        if let Some(asked) = self.answers.borrow().iter().find(|asked| asked.id == id) {
            asked.since_ms.set(since_ms);
        }
    }

    /// Gives the program the end of the body of the request `id`, when it waits for one.
    pub(super) fn end_upload(&self, id: u32, body: Arrived) {
        let upload = self.uploads.borrow_mut().remove(&id);
        if let Some(upload) = upload {
            self.count_from(id, self.shared.now_ms());
            upload.give(body);
            self.has_moved.set(true);
        }
    }

    /// Ends with `status` the bodies that have not come of the requests that `is_one` takes.
    pub(super) fn refuse_uploads(&self, status: u16, is_one: impl Fn(u32) -> bool) {
        let ids: Vec<u32> = self.uploads.borrow().keys().copied().filter(|&id| is_one(id)).collect();
        for id in ids {
            self.end_upload(id, Err(status));
        }
    }

    /// Whether the body of the request `id` is coming.
    pub(super) fn is_arriving(&self, id: u32) -> bool {
        self.answers.borrow().iter().any(|asked| asked.id == id && asked.since_ms.get() == ARRIVING)
    }

    /// Lets the bodies come that the programs take, and gives them the parts.
    pub(super) fn poll_uploads(&self, context: &Context<'_>) {
        let is_allowed = |(&id, upload): (&u32, &Rc<Upload>)| match upload.poll_allowed(context) {
            Poll::Ready(takes) => Some((id, takes)),
            Poll::Pending => None,
        };
        let allowed: Vec<(u32, Takes)> = self.uploads.borrow().iter().filter_map(is_allowed).collect();
        for (id, takes) in allowed {
            self.count_from(id, ARRIVING);
            let now = self.shared.now_ms();
            let found = match takes {
                Takes::Whole(max_body) => self.protocol.borrow_mut().allow(id, max_body, now),
                Takes::Parts(max_body) => self.protocol.borrow_mut().allow_parts(id, max_body, now),
            };
            self.has_moved.set(true);
            self.start(found);
        }
        self.give_parts();
        if self.has_all.get() {
            self.refuse_uploads(BAD_REQUEST, |id| self.is_arriving(id));
        }
    }

    /// Gives what has come to the programs that have taken the part before. The time of a request counts while a part waits
    /// for its program, and stops while the program waits for its client.
    fn give_parts(&self) {
        for (&id, upload) in self.uploads.borrow().iter().filter(|(_, upload)| upload.wants_part()) {
            let part = self.protocol.borrow_mut().take_part(id);
            if part.is_empty() {
                self.count_from(id, ARRIVING);
                continue;
            }
            self.count_from(id, self.shared.now_ms());
            upload.give_part(part);
            // The client may send more.
            self.has_moved.set(true);
        }
    }
}
