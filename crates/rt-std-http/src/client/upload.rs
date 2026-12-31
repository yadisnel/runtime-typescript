//! The body of a request that a program gives a part at a time. The program writes each part to the connection of the
//! request and waits until it has gone, so that a slow server stops the program and nothing fills the memory. The answer
//! may come before the end of the body.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use rt_http_proto::http1::chunk;
use rt_std_net::NetError;
use rt_std_net::link::Link;
use rt_std_net::wait::Waiters;

use super::{broken, h2};

/// Where the parts go.
#[derive(Clone)]
pub(super) enum Place {
    Http1(Link),
    /// The connection and the stream of the request.
    Http2(Rc<h2::Shared>, u32),
}

#[derive(Default)]
struct State {
    /// The request has no connection until it is here.
    place: Option<Place>,
    /// The bytes that are left, when a field of the request said how many there are.
    left: Option<usize>,
    /// Whether the server may have some of it.
    has_begun: bool,
    /// Whether the program gave all of it and it goes to the server.
    is_whole: bool,
    /// Whether nobody takes more.
    is_over: bool,
}

/// A body on its way from the program to the server.
#[derive(Default)]
pub struct Upload {
    state: RefCell<State>,
    changes: Waiters,
}

impl fmt::Debug for Upload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.state.borrow();
        f.debug_struct("Upload")
            .field("is_whole", &state.is_whole)
            .field("is_over", &state.is_over)
            .finish_non_exhaustive()
    }
}

/// One of the two that a body needs: the program that gives it and the request that takes it. When one goes away before
/// the end of the body, the body and its request end.
#[derive(Debug)]
pub struct Side(Rc<Upload>);

impl Side {
    /// A side of `upload`.
    #[must_use]
    pub fn of(upload: &Rc<Upload>) -> Self {
        Self(Rc::clone(upload))
    }

    /// The body.
    #[must_use]
    pub fn upload(&self) -> Rc<Upload> {
        Rc::clone(&self.0)
    }
}

impl Drop for Side {
    fn drop(&mut self) {
        self.0.stop();
    }
}

/// The length that the fields of a request give to its body.
pub(super) fn length_of(headers: &[(String, String)]) -> Result<Option<usize>, NetError> {
    let mut lengths = headers.iter().filter(|(name, _)| name.eq_ignore_ascii_case("content-length"));
    let Some((_, length)) = lengths.next() else { return Ok(None) };
    let is_number = !length.is_empty() && length.bytes().all(|byte| byte.is_ascii_digit());
    match length.parse() {
        Ok(length) if is_number && lengths.next().is_none() => Ok(Some(length)),
        _ => Err(wrong_length()),
    }
}

fn wrong_length() -> NetError {
    broken("the length of the request is not that of its body")
}

impl Upload {
    /// The request has a connection. With a `length`, the body has that many bytes.
    pub(super) fn goes_to(&self, place: Place, length: Option<usize>) {
        let mut state = self.state.borrow_mut();
        (state.place, state.left, state.is_whole) = (Some(place), length, length == Some(0));
        drop(state);
        self.changes.wake();
    }

    /// Whether the request may go on another connection, for which the body waits then.
    pub(super) fn goes_again(&self) -> bool {
        let mut state = self.state.borrow_mut();
        let goes_again = !state.has_begun && !state.is_over;
        if goes_again {
            state.place = None;
        }
        goes_again
    }

    /// Whether the connection has all of it, so that another request may follow.
    pub(super) fn is_whole(&self) -> bool {
        self.state.borrow().is_whole
    }

    /// Where the parts go, once it is known; nothing when nobody takes them.
    async fn place(&self) -> Option<Place> {
        self.changes
            .until(|| {
                let mut state = self.state.borrow_mut();
                if state.is_over {
                    return Some(None);
                }
                let place = state.place.clone()?;
                state.has_begun = true;
                Some(Some(place))
            })
            .await
    }

    /// Sends the next bytes and waits until they have gone. Whether the server takes more: why it does not, the request
    /// says.
    ///
    /// # Errors
    ///
    /// `ERR_HTTP_PROTOCOL` for more bytes than the request said.
    pub async fn send(&self, part: Vec<u8>) -> Result<bool, NetError> {
        if part.is_empty() {
            return Ok(!self.state.borrow().is_over);
        }
        let Some(place) = self.place().await else { return Ok(false) };
        let left = self.state.borrow().left;
        if let Some(left) = left {
            let left = left.checked_sub(part.len()).ok_or_else(wrong_length)?;
            let mut state = self.state.borrow_mut();
            // The answer may come before the write of the last bytes ends.
            (state.left, state.is_whole) = (Some(left), left == 0);
        }
        let takes_more = match place {
            Place::Http1(link) => {
                let bytes = if left.is_some() { part } else { chunk(&part) };
                link.write(bytes).await.is_ok()
            }
            Place::Http2(shared, stream) => shared.send_part(stream, &part, false).await,
        };
        Ok(takes_more && !self.state.borrow().is_over)
    }

    /// The program gave all of the body.
    ///
    /// # Errors
    ///
    /// `ERR_HTTP_PROTOCOL` for fewer bytes than the request said.
    pub async fn finish(&self) -> Result<(), NetError> {
        let Some(place) = self.place().await else { return Ok(()) };
        let left = self.state.borrow().left;
        if left.is_some_and(|left| left > 0) {
            return Err(wrong_length());
        }
        self.state.borrow_mut().is_whole = true;
        // The request says why the server did not take the end.
        match place {
            Place::Http1(_) if left.is_some() => {}
            Place::Http1(link) => drop(link.write(chunk(&[])).await),
            Place::Http2(shared, stream) => drop(shared.send_part(stream, &[], true).await),
        }
        Ok(())
    }

    /// Nobody gives or takes more. A request whose body is not whole ends.
    fn stop(&self) {
        let mut state = self.state.borrow_mut();
        if state.is_whole || std::mem::replace(&mut state.is_over, true) {
            return;
        }
        let place = state.place.take();
        drop(state);
        self.changes.wake();
        match place {
            Some(Place::Http1(link)) => link.stop_writes(),
            Some(Place::Http2(shared, stream)) => shared.stop(stream),
            None => {}
        }
    }
}
