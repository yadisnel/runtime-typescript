//! The operations that `std/http/client/` asks for (`contracts/api-rt-abi-calls.md`), numbered as in its `calls.ts`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use rt_abi::calls::{Answer, Arguments, Asked, AtEnd, Ended, Module, Table};
use rt_std_net::link::Limit;
use rt_std_net::{ClientOptions, NetError, Staples};

use super::events::Events;
use super::policy::Policy;
use super::proxy::{Proxies, Proxy};
use super::socket::{End, Message, Socket, Target};
use super::upload::{Side, Upload};
use super::{Body, Client, Content, Options, Request};
use crate::ws::MAX_MESSAGE;

/// The module that `rt_http_client_module` gives.
pub static MODULE: Module = Module { start, now, stop, at_end: AtEnd::stops };

/// An operation; its number is its place. The comments say what each one takes and what it gives. A number that the program
/// did not give is -1 and a text is empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Takes a client; the method, the host, the path and the host that redirects; whether it is HTTPS, the port, the
    /// nanoseconds to wait, how many fields there are and the number of a body that goes in parts; the name and the value
    /// of each field; and the body that goes whole. Gives the number of the body of the answer and the status; and the
    /// reason and the name and the value of each field.
    Send,
    /// Takes a body and gives its next bytes, none at the end, after which its number is of nothing.
    Read,
    /// Takes the options, as [`options`] reads them, and gives the number of the client. This operation and the next ones
    /// never wait.
    New,
    /// Takes a body that nobody will read.
    Leave,
    /// Takes a client and gives its connections, those that no request uses, its requests and those that used a connection
    /// of another one.
    Count,
    /// Takes a client, and closes the connections that no request uses.
    CloseIdle,
    /// Takes a body and gives the number of its events, which has nothing to do with the one of the body.
    OpenEvents,
    /// Takes some events and gives whether there is another one and whether the stream has given an id; and its data,
    /// its type and that id. This operation waits.
    NextEvent,
    /// Takes some events that nobody will read.
    LeaveEvents,
    /// Takes the host, the path, `ca`, `cert`, `key` and `crl`; whether it is WSS, the port, the nanoseconds to wait, the
    /// most bytes of a message, whether to offer compression, and how many fields and protocols there are; and the name and
    /// the value of each field, and the protocols. Gives the number of the socket and whether its messages may be
    /// compressed, and the protocol. This operation and the next three wait.
    Connect,
    /// Takes a socket and gives 0 with a text, 1 with how many bytes there are and them, or 2 with the code and the reason of the end.
    NextMessage,
    /// Takes a socket, whether the message is a text, and the text or the bytes.
    SendMessage,
    /// Takes a socket, a code and a reason, and gives the code and the reason of the end.
    CloseSocket,
    /// Takes a socket and gives the bytes of the program that the system has not taken. It never waits.
    Buffered,
    /// Takes a socket that the program uses no more.
    LeaveSocket,
    /// Takes some events and gives whether the stream has given an id and the milliseconds before another connection that
    /// it asked for, and the last id. It never waits.
    LastEvent,
    /// Gives the number of the body of a request, for [`Self::Send`]. It never waits.
    OpenUpload,
    /// Takes the body of a request and its next bytes, and gives whether the server takes more. It waits until they have
    /// gone, so that a slow server stops the program.
    SendPart,
    /// Takes the body of a request that is whole, whose number is of nothing from then on. This operation waits.
    EndUpload,
    /// Takes the body of a request that will not be whole, which ends the request. It never waits.
    LeaveUpload,
}

impl Operation {
    const ALL: [Self; 20] = [
        Self::Send,
        Self::Read,
        Self::New,
        Self::Leave,
        Self::Count,
        Self::CloseIdle,
        Self::OpenEvents,
        Self::NextEvent,
        Self::LeaveEvents,
        Self::Connect,
        Self::NextMessage,
        Self::SendMessage,
        Self::CloseSocket,
        Self::Buffered,
        Self::LeaveSocket,
        Self::LastEvent,
        Self::OpenUpload,
        Self::SendPart,
        Self::EndUpload,
        Self::LeaveUpload,
    ];

    fn of(asked: &Asked) -> Option<Self> {
        usize::try_from(asked.operation).ok().and_then(|at| Self::ALL.get(at).copied())
    }
}

/// What the program has open in a core.
#[derive(Default)]
struct Open {
    clients: Table<Client>,
    bodies: Table<Body>,
    events: Table<Events>,
    sockets: Table<Rc<Socket>>,
    uploads: Table<Side>,
}

thread_local! {
    static OPEN: RefCell<Open> = RefCell::default();
}

type Given = Result<Answer, NetError>;

fn gone() -> NetError {
    NetError {
        code: "EBADF",
        syscall: "request",
        message: "request EBADF: the client or the body is closed".to_owned(),
    }
}

fn failed(error: &NetError) -> Answer {
    Answer::of_texts(vec![error.message.clone(), error.code.to_owned(), error.syscall.to_owned()])
}

fn start(asked: Asked) {
    rt_std_net::link::answer(asked.id, serve(asked));
}

fn stop() {
    drop(OPEN.take());
}

/// Runs the operation that a call asks for.
///
/// # Errors
///
/// The message, the code and the system call of the error.
pub async fn serve(asked: Asked) -> Ended {
    let operation = Operation::of(&asked);
    let mut given = asked.arguments();
    let answer = match operation {
        Some(Operation::Send) => send(given).await,
        Some(Operation::Read) => read(given.number()).await,
        Some(Operation::NextEvent) => next_event(given.number()).await,
        Some(Operation::Connect) => connect(given).await,
        Some(Operation::NextMessage) => next_message(given.number()).await,
        Some(Operation::SendMessage) => send_message(given).await,
        Some(Operation::CloseSocket) => close_socket(given).await,
        Some(Operation::SendPart) => send_part(given).await,
        Some(Operation::EndUpload) => end_upload(given.number()).await,
        _ => Err(gone()),
    };
    answer.map_err(|error| failed(&error))
}

/// Runs an operation that never waits.
///
/// # Errors
///
/// The message, the code and the system call of the error.
pub fn now(asked: Asked) -> Ended {
    let operation = Operation::of(&asked);
    let mut given = asked.arguments();
    let answer = match operation {
        Some(Operation::New) => new(&mut given),
        Some(Operation::Leave) => {
            let body = OPEN.with_borrow_mut(|open| open.bodies.take(given.number()));
            drop(body);
            Ok(Answer::default())
        }
        Some(Operation::Count) => client(given.number()).map(|client| {
            let stats = client.stats();
            let sizes = [stats.open, stats.idle].map(|size| i64::try_from(size).unwrap_or(i64::MAX));
            let counts = [stats.requests, stats.reused].map(|count| i64::try_from(count).unwrap_or(i64::MAX));
            Answer::of_numbers([sizes, counts].concat())
        }),
        Some(Operation::CloseIdle) => client(given.number()).map(|client| {
            client.close();
            Answer::default()
        }),
        Some(Operation::OpenEvents) => open_events(given.number()),
        Some(Operation::LastEvent) => last_event(given.number()),
        Some(Operation::LeaveEvents) => {
            let events = OPEN.with_borrow_mut(|open| open.events.take(given.number()));
            drop(events);
            Ok(Answer::default())
        }
        Some(Operation::Buffered) => socket(given.number())
            .map(|socket| Answer::of_numbers(vec![i64::try_from(socket.buffered()).unwrap_or(i64::MAX)])),
        Some(Operation::LeaveSocket) => {
            let socket = OPEN.with_borrow_mut(|open| open.sockets.take(given.number()));
            drop(socket);
            Ok(Answer::default())
        }
        Some(Operation::OpenUpload) => {
            let upload = Side::of(&Rc::new(Upload::default()));
            Ok(Answer::of_numbers(vec![OPEN.with_borrow_mut(|open| open.uploads.add(upload))]))
        }
        Some(Operation::LeaveUpload) => {
            let upload = OPEN.with_borrow_mut(|open| open.uploads.take(given.number()));
            drop(upload);
            Ok(Answer::default())
        }
        _ => Err(gone()),
    };
    answer.map_err(|error| failed(&error))
}

fn client(id: i64) -> Result<Client, NetError> {
    OPEN.with_borrow(|open| open.clients.get(id).cloned()).ok_or_else(gone)
}

fn time(given: &mut Arguments) -> Option<Duration> {
    given.given().map(Duration::from_nanos)
}

/// Options that the client cannot use.
fn wrong(what: impl std::fmt::Display) -> NetError {
    let code = "ERR_HTTP_CLIENT_CONFIG";
    NetError { code, syscall: "request", message: format!("request {code}: {what}") }
}

fn blocks(given: &mut Arguments, count: i64) -> Result<Vec<super::policy::Block>, NetError> {
    (0..count).map(|_| given.text().parse().map_err(wrong)).collect()
}

/// Reads the options: whether to use HTTP/2, the most connections with a server, the nanoseconds of an idle connection and
/// of the wait for a new one, whether the environment gives the proxies, whether private addresses are right, whether the
/// policy is strict, whether TLS 1.2 is refused, whether any certificate is accepted, what to do with the OCSP response,
/// and how many blocks are allowed and denied; and the URL of the proxy, `ca`, `cert`, `key`, `crl` and those blocks.
fn options(given: &mut Arguments) -> Result<Options, NetError> {
    let base = Options::default();
    let http2 = given.flag();
    let max_connections = given.given().unwrap_or(base.max_connections);
    let idle = time(given).unwrap_or(base.idle);
    let connect = time(given);
    let (from_environment, allow_private, is_strict) = (given.flag(), given.flag(), given.flag());
    let (only_13, is_insecure) = (given.flag(), given.flag());
    let ocsp = match given.number() {
        1 => Staples::Required,
        2 => Staples::Off,
        _ => Staples::Stapled,
    };
    let (allowed, denied) = (given.number(), given.number());
    let proxy = given.text();
    let proxies = if !proxy.is_empty() {
        Proxies::only(Proxy::parse(&proxy).map_err(wrong)?)
    } else if from_environment {
        Proxies::from_environment(|name| std::env::var(name).ok()).map_err(wrong)?
    } else {
        Proxies::default()
    };
    let (ca, cert, key, crl) = (given.text(), given.text(), given.text(), given.text());
    let tls = ClientOptions { ca, cert, key, crl, alpn: Vec::new(), only_13, is_insecure, ocsp };
    let (allow, deny) = (blocks(given, allowed)?, blocks(given, denied)?);
    let policy = Policy { allow_private, allow, deny, is_strict };
    Ok(Options { tls, http2, max_connections, idle, connect, proxies, policy })
}

fn new(given: &mut Arguments) -> Given {
    let client = Client::new(options(given)?);
    Ok(Answer::of_numbers(vec![OPEN.with_borrow_mut(|open| open.clients.add(client))]))
}

async fn send(mut given: Arguments) -> Given {
    let client = client(given.number())?;
    let (method, host, path, from) = (given.text(), given.text(), given.text(), given.text());
    let (is_tls, port, limit) = (given.flag(), given.given().unwrap_or_default(), time(&mut given));
    let (fields, upload) = (given.number(), given.given::<u32>());
    let headers = (0..fields).map(|_| (given.text(), given.text())).collect();
    let body = match upload {
        Some(id) => {
            let upload = OPEN.with_borrow(|open| open.uploads.get(id.into()).map(Side::upload));
            Content::Parts(upload.ok_or_else(gone)?)
        }
        None => Content::Whole(given.data().into()),
    };
    let redirected_from = Some(from).filter(|from| !from.is_empty());
    let request = Request { method, is_tls, host, port, path, headers, body, redirected_from };
    let (head, body) = client.send(&request, limit).await?;
    let id = OPEN.with_borrow_mut(|open| open.bodies.add(body));
    let mut answer = Answer::of_numbers(vec![id, head.status.into()]);
    answer.texts.push(head.reason);
    answer.texts.extend(head.headers.into_iter().flat_map(|(name, value)| [name, value]));
    Ok(answer)
}

/// The program has no body while a part of it goes: a part that is cancelled ends the request.
async fn send_part(mut given: Arguments) -> Given {
    let id = given.number();
    let side = OPEN.with_borrow_mut(|open| open.uploads.take(id)).ok_or_else(gone)?;
    let takes_more = side.upload().send(given.data()).await?;
    OPEN.with_borrow_mut(|open| open.uploads.put_back(id, side));
    Ok(Answer::of_numbers(vec![takes_more.into()]))
}

async fn end_upload(id: i64) -> Given {
    let side = OPEN.with_borrow_mut(|open| open.uploads.take(id)).ok_or_else(gone)?;
    side.upload().finish().await?;
    Ok(Answer::default())
}

/// Gives a body back to the program when a read ends, or lets it go when the read is cancelled.
async fn read(id: i64) -> Given {
    let mut body = OPEN.with_borrow_mut(|open| open.bodies.take(id)).ok_or_else(gone)?;
    let data = body.next().await?;
    if !data.is_empty() {
        OPEN.with_borrow_mut(|open| open.bodies.put_back(id, body));
    }
    Ok(Answer::of_bytes(data))
}

fn open_events(body: i64) -> Given {
    OPEN.with_borrow_mut(|open| {
        let body = open.bodies.take(body).ok_or_else(gone)?;
        Ok(Answer::of_numbers(vec![open.events.add(Events::new(body))]))
    })
}

fn last_event(id: i64) -> Given {
    OPEN.with_borrow(|open| {
        let events = open.events.get(id).ok_or_else(gone)?;
        let retry = events.retry().and_then(|retry| i64::try_from(retry).ok()).unwrap_or(-1);
        let last = events.last_id();
        let mut answer = Answer::of_numbers(vec![last.is_some().into(), retry]);
        answer.texts.push(last.unwrap_or_default().to_owned());
        Ok(answer)
    })
}

/// Gives the events back to the program when a read ends, also at their end, or lets them go when the read is cancelled.
async fn next_event(id: i64) -> Given {
    let mut events = OPEN.with_borrow_mut(|open| open.events.take(id)).ok_or_else(gone)?;
    let event = events.next().await;
    OPEN.with_borrow_mut(|open| open.events.put_back(id, events));
    let event = event?;
    let has_id = event.as_ref().is_some_and(|event| event.id.is_some());
    let mut answer = Answer::of_numbers(vec![event.is_some().into(), has_id.into()]);
    if let Some(event) = event {
        answer.texts = vec![event.data, event.event.unwrap_or_default(), event.id.unwrap_or_default()];
    }
    Ok(answer)
}

fn socket(id: i64) -> Result<Rc<Socket>, NetError> {
    OPEN.with_borrow(|open| open.sockets.get(id).cloned()).ok_or_else(gone)
}

async fn connect(mut given: Arguments) -> Given {
    let (host, path) = (given.text(), given.text());
    let tls = ClientOptions {
        ca: given.text(),
        cert: given.text(),
        key: given.text(),
        crl: given.text(),
        ..ClientOptions::default()
    };
    let (is_tls, port) = (given.flag(), given.given().unwrap_or_default());
    let limit = Limit::after(time(&mut given));
    let max_message = given.given().unwrap_or(MAX_MESSAGE);
    let (compress, fields, protocols) = (given.flag(), given.number(), given.number());
    let headers = (0..fields).map(|_| (given.text(), given.text())).collect();
    let protocols = (0..protocols).map(|_| given.text()).collect();
    let target = Target { is_tls, host, port, path, headers, protocols, compress, tls };
    let socket = Socket::connect(&target, max_message, limit).await?;
    let protocol = socket.agreed().protocol.clone().unwrap_or_default();
    let compress = socket.agreed().compress.is_some().into();
    let id = OPEN.with_borrow_mut(|open| open.sockets.add(Rc::new(socket)));
    let mut answer = Answer::of_numbers(vec![id, compress]);
    answer.texts.push(protocol);
    Ok(answer)
}

fn ended(kind: &[i64], end: End) -> Answer {
    let mut answer = Answer::of_numbers([kind, &[end.code.into()]].concat());
    answer.texts.push(end.reason);
    answer
}

async fn next_message(id: i64) -> Given {
    Ok(match socket(id)?.next().await {
        Ok(Message::Text(text)) => Answer { numbers: vec![0], ..Answer::of_texts(vec![text]) },
        Ok(Message::Binary(data)) => {
            let answer = Answer::of_bytes(data);
            Answer { numbers: [vec![1], answer.numbers].concat(), ..answer }
        }
        Err(end) => ended(&[2], end),
    })
}

async fn send_message(mut given: Arguments) -> Given {
    let socket = socket(given.number())?;
    let message = if given.flag() { Message::Text(given.text()) } else { Message::Binary(given.data()) };
    socket.send(&message).await.map(|()| Answer::default())
}

async fn close_socket(mut given: Arguments) -> Given {
    let socket = socket(given.number())?;
    socket.close(given.given(), &given.text()).await.map(|end| ended(&[], end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(operation: Operation, numbers: Vec<i64>, texts: &[&str]) -> Asked {
        let texts = texts.iter().map(ToString::to_string).collect();
        Asked { id: 1, operation: operation as i64, numbers, texts, bytes: Vec::new() }
    }

    fn code(ended: Ended) -> String {
        ended.expect_err("a failure").texts[1].clone()
    }

    #[test]
    fn a_body_that_the_program_leaves_is_of_nothing() {
        let id = now(asked(Operation::OpenUpload, Vec::new(), &[])).expect("a body").numbers[0];
        now(asked(Operation::LeaveUpload, vec![id], &[])).expect("it had one");
        for operation in [Operation::SendPart, Operation::EndUpload] {
            let mut ended = std::pin::pin!(serve(asked(operation, vec![id], &[])));
            let mut context = std::task::Context::from_waker(std::task::Waker::noop());
            let std::task::Poll::Ready(ended) = ended.as_mut().poll(&mut context) else { panic!("it waits") };
            assert_eq!(code(ended), "EBADF");
        }
    }

    #[test]
    fn a_client_is_made_with_its_options_and_counts() {
        let numbers = vec![1, -1, -1, -1, 0, 1, 0, 0, 0, 0, 1, 0];
        let texts = ["http://proxy:3128", "", "", "", "", "10.0.0.0/8"];
        let id = now(asked(Operation::New, numbers.clone(), &texts)).expect("a client").numbers[0];
        assert_eq!(now(asked(Operation::Count, vec![id], &[])).expect("a client").numbers, [0, 0, 0, 0]);
        now(asked(Operation::CloseIdle, vec![id], &[])).expect("a client");
        for texts in [["socks://proxy", "", "", "", "", "::/0"], ["", "", "", "", "", "ten"]] {
            assert_eq!(code(now(asked(Operation::New, numbers.clone(), &texts))), "ERR_HTTP_CLIENT_CONFIG");
        }
        stop();
        assert_eq!(code(now(asked(Operation::Count, vec![id], &[]))), "EBADF");
    }
}
