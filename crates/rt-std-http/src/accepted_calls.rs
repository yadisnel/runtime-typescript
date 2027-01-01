//! The operations that `std/ws/server.ts` asks for about the `WebSockets` that the server accepts. They go on with
//! the numbers of [`crate::request::Operation`], and each one takes the number of its request and the place of the
//! WebSocket in it. Those of a request that the server has forgotten do nothing.

use std::rc::Rc;

use rt_abi::calls::{Answer, Asked, Ended};
use rt_abi::request_entry::{keep, kept};

use crate::accepted::{Accepted, Options};
use crate::client::socket::{End, Message};
use crate::ws::handshake::{Refused, accept};
use crate::ws::{Settings, Side, close};

/// The number of [`Operation::Upgrade`].
const FIRST: i64 = 25;
/// The answers of [`Operation::Next`].
const TEXT: i64 = 0;
const BYTES: i64 = 1;
const END: i64 = 2;
/// The place of a WebSocket of a request that no server knows.
const NOWHERE: i64 = -1;

const BAD_REQUEST: i64 = 400;
const UPGRADE_REQUIRED: i64 = 426;
const SWITCHING: i64 = 101;

/// An operation; its number is its place after [`FIRST`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Checks the handshake of a request. Takes also the most bytes of a message, those that may wait for the client, the
    /// milliseconds without a message, or -1, whether to compress, and how many protocols there are; the method, the
    /// protocols, and the names and the values of the headers. Gives the status of the answer and the place of the WebSocket;
    /// its protocol, or what is wrong, and the names and the values of the headers of the answer.
    Upgrade,
    /// Keeps the request until [`Self::Finish`], and does not count its time.
    Open,
    /// Gives 0 with a text, 1 with how many bytes there are and them, or 2 with the code and the reason of the end. It waits.
    Next,
    /// Takes also whether the message is a text, and the text or the bytes.
    Send,
    /// Takes also the code, or -1, and the reason. Its failure has what is wrong.
    Close,
    /// Takes also the bytes. Its failure has what is wrong.
    Ping,
    /// Gives how many bytes the client has not taken.
    Buffered,
    /// The program has nothing more to do with the WebSocket.
    Finish,
}

impl Operation {
    const ALL: [Self; 8] =
        [Self::Upgrade, Self::Open, Self::Next, Self::Send, Self::Close, Self::Ping, Self::Buffered, Self::Finish];

    fn of(asked: &Asked) -> Option<Self> {
        let place = asked.operation.checked_sub(FIRST).and_then(|place| usize::try_from(place).ok())?;
        Self::ALL.get(place).copied()
    }
}

fn number(value: usize) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn found(id: i64, place: Option<usize>) -> Option<Rc<Accepted>> {
    place.and_then(|place| kept(id, place))
}

/// The answer to a request that starts no WebSocket.
fn refusal(refused: Refused) -> Answer {
    // A 426 says what the client has to ask for (RFC 9110, section 15.5.22).
    let (status, fields) = match refused {
        Refused::NotAnUpgrade => (UPGRADE_REQUIRED, &["Upgrade", "websocket"][..]),
        Refused::Version => (UPGRADE_REQUIRED, &["Upgrade", "websocket", "Sec-WebSocket-Version", "13"][..]),
        Refused::Request(_) | Refused::Answer(_) => (BAD_REQUEST, &[][..]),
    };
    let fields = fields.iter().map(ToString::to_string);
    let texts = std::iter::once(refused.to_string()).chain(fields).collect();
    Answer { numbers: vec![status, NOWHERE], texts, ..Answer::default() }
}

fn upgrade(asked: Asked) -> Answer {
    let mut given = asked.arguments();
    let id = given.number();
    let max_message = given.given().unwrap_or(usize::MAX);
    let options = Options { max_buffered: given.given().unwrap_or(usize::MAX), idle_ms: given.given() };
    let compress = given.flag();
    let protocols = given.given().unwrap_or_default();
    let method = given.text();
    let mut texts = given.texts();
    let headers = texts.split_off(texts.len().min(protocols));
    let headers: Vec<(String, String)> =
        headers.as_chunks::<2>().0.iter().map(|[name, value]| (name.clone(), value.clone())).collect();
    let (fields, agreed) = match accept(&method, &headers, &texts, compress) {
        Ok(accepted) => accepted,
        Err(refused) => return refusal(refused),
    };
    let settings = Settings { side: Side::Server, compress: agreed.compress, max_message };
    let place = keep(id, Rc::new(Accepted::new(id, settings, options)));
    let fields = fields.into_iter().flat_map(|(name, value)| [name, value]);
    let texts = std::iter::once(agreed.protocol.unwrap_or_default()).chain(fields).collect();
    Answer { numbers: vec![SWITCHING, place.map_or(NOWHERE, number)], texts, ..Answer::default() }
}

/// The answer of [`Operation::Next`].
fn given(next: Result<Message, End>) -> Answer {
    match next {
        Ok(Message::Text(text)) => Answer { numbers: vec![TEXT], ..Answer::of_texts(vec![text]) },
        Ok(Message::Binary(data)) => {
            let answer = Answer::of_bytes(data);
            Answer { numbers: [vec![BYTES], answer.numbers].concat(), ..answer }
        }
        Err(End { code, reason }) => Answer { numbers: vec![END, code.into()], ..Answer::of_texts(vec![reason]) },
    }
}

/// Runs the operation that waits.
///
/// # Errors
///
/// An empty answer for one that does not wait.
pub async fn wait(asked: Asked) -> Ended {
    if Operation::of(&asked) != Some(Operation::Next) {
        return Err(Answer::default());
    }
    let mut arguments = asked.arguments();
    let Some(accepted) = found(arguments.number(), arguments.given()) else {
        return Ok(given(Err(End { code: close::ABNORMAL, reason: String::new() })));
    };
    Ok(given(accepted.next().await))
}

/// Runs an operation that never waits.
///
/// # Errors
///
/// What is wrong with the code or the reason of an end or with the bytes of a ping, and an empty answer for an operation
/// that waits or that there is not.
pub fn now(asked: Asked) -> Ended {
    let operation = Operation::of(&asked).filter(|&operation| operation != Operation::Next);
    let operation = operation.ok_or_else(Answer::default)?;
    if operation == Operation::Upgrade {
        return Ok(upgrade(asked));
    }
    let mut given = asked.arguments();
    let Some(accepted) = found(given.number(), given.given()) else { return Ok(Answer::default()) };
    let done = match operation {
        Operation::Open => {
            accepted.open();
            Ok(())
        }
        Operation::Send => {
            accepted.send(&if given.flag() { Message::Text(given.text()) } else { Message::Binary(given.data()) });
            Ok(())
        }
        Operation::Close => accepted.close(given.given(), &given.text()),
        Operation::Ping => accepted.ping(&given.data()),
        Operation::Buffered => return Ok(Answer::of_numbers(vec![number(accepted.buffered())])),
        Operation::Finish => {
            accepted.finish();
            Ok(())
        }
        Operation::Upgrade | Operation::Next => Ok(()),
    };
    done.map(|()| Answer::default()).map_err(|wrong| Answer::of_texts(vec![wrong.to_string()]))
}
