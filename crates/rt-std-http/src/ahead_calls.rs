//! The operations that `std/test/ahead.ts` asks for: what the server does with a request before the program, in a program
//! of tests, which has its files and its rules and no server. After [`crate::still_calls`] comes [`AHEAD`], and then those
//! of the requests that a rewrite sends to another server.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::io;
use std::os::unix::fs::FileExt as _;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use rt_abi::calls::{Answer, Arguments, Asked, Buffer, Ended};
use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;
use rt_std_net::link::sleep;

use crate::assets::{FileBody, ServedAssets};
use crate::client::Body;
use crate::forward::{self, Asker};
use crate::message::{HOST, SCHEME};
use crate::routing::{Found, Routing, Target};

/// Its number, after those of [`crate::still_calls`]. It takes the number of a request, which counts for nothing, its
/// method, its target, and the names and the values of its headers. Gives the status and how many bytes the body has, the
/// names and the values of the headers, and the bytes; or a status of 0 and the target that the program gets; or a status
/// of 1 when the request is for another server.
pub const AHEAD: i64 = 37;
/// Sends a request to the server that [`AHEAD`] says. It takes the same and the bytes of the body, and waits. Gives the
/// number of the body, or 0 when it is here, the status and how many bytes are here, the headers and those bytes.
pub const ELSEWHERE: i64 = 38;
/// Waits for the next bytes of the body with a number, after the one of a request. Gives how many there are, none at the
/// end, and the bytes. It fails when the body is not whole.
pub const MORE: i64 = 39;
/// Lets the body with a number go.
pub const LEAVE: i64 = 40;
/// The status that says that a request is for another server.
const IS_ELSEWHERE: i64 = 1;
/// The address of who asks in a test.
const ADDRESS: &str = "127.0.0.1";
const BAD_GATEWAY: u16 = 502;
const INTERNAL_SERVER_ERROR: u16 = 500;

/// The files of a program, and the path that they are under.
#[derive(Debug)]
pub struct Own {
    /// The files.
    pub assets: ServedAssets,
    /// The rules of the project.
    pub routing: Routing,
    /// The milliseconds that another server has to answer.
    pub request_ms: u64,
}

/// What gives the files of the program.
static GIVES: OnceLock<fn() -> Own> = OnceLock::new();

thread_local! {
    /// The files, once this core has asked for them.
    static OWN: OnceCell<Rc<Own>> = const { OnceCell::new() };
    /// The bodies of the answers of other servers.
    static BODIES: RefCell<Bodies> = RefCell::default();
}

/// Says where the files of the program are. Only the first call counts.
pub fn set_files(gives: fn() -> Own) {
    let _ = GIVES.set(gives);
}

/// The bytes of `body`.
fn read(body: &FileBody) -> io::Result<Vec<u8>> {
    let mut bytes = vec![0; usize::try_from(body.length).unwrap_or(usize::MAX)];
    body.file.read_exact_at(&mut bytes, body.first)?;
    Ok(bytes)
}

/// The answer of `own` to `request`, with the bytes of its file.
fn found(own: &Own, request: &Request) -> Option<Response> {
    let path = own.routing.without_base(&request.target)?;
    let (response, file) = own.assets.answer(path, request)?;
    let Some(file) = file else { return Some(response) };
    Some(match read(&file) {
        Ok(body) => Response { body, ..response },
        Err(error) => {
            rt_abi::console_entry::complain(&format!("error: the asset `{path}` cannot be read: {error}"));
            Response::problem(INTERNAL_SERVER_ERROR)
        }
    })
}

/// The bodies that the tests have not read, by their numbers, and the last number.
#[derive(Default)]
struct Bodies {
    open: HashMap<i64, Body>,
    last: i64,
}

/// What the program has, once somebody has said where.
fn own() -> Option<Rc<Own>> {
    let gives = GIVES.get()?;
    Some(OWN.with(|own| Rc::clone(own.get_or_init(|| Rc::new(gives())))))
}

/// The request that an operation takes.
fn request_of(given: &mut Arguments) -> Request {
    let mut request = Request::new(&given.text(), &given.text());
    let mut fields = given.texts().into_iter();
    while let (Some(name), Some(value)) = (fields.next(), fields.next()) {
        request.headers.push((name, value));
    }
    request
}

fn fields_of(headers: Vec<(String, String)>) -> Vec<String> {
    headers.into_iter().flat_map(|(name, value)| [name, value]).collect()
}

fn length_of(bytes: &[u8]) -> i64 {
    i64::try_from(bytes.len()).unwrap_or(i64::MAX)
}

/// Whether [`wait`] runs `asked`.
pub(crate) fn waits(asked: &Asked) -> bool {
    matches!(asked.operation, ELSEWHERE | MORE)
}

/// Whether [`now`] runs `asked`.
pub(crate) fn is_now(asked: &Asked) -> bool {
    matches!(asked.operation, AHEAD | LEAVE)
}

/// Runs [`ELSEWHERE`] or [`MORE`].
pub(crate) async fn wait(asked: Asked) -> Ended {
    let operation = asked.operation;
    let mut given = asked.arguments();
    // The number of the request.
    given.number();
    if operation == MORE { more(given.number()).await } else { Ok(elsewhere(given).await) }
}

/// Runs [`AHEAD`] or [`LEAVE`].
pub(crate) fn now(asked: Asked) -> Answer {
    if asked.operation == AHEAD {
        return answer(asked);
    }
    let mut given = asked.arguments();
    given.number();
    let body = BODIES.with_borrow_mut(|bodies| bodies.open.remove(&given.number()));
    drop(body);
    Answer::default()
}

/// The answer of `target` to `request`, which came with its whole body.
async fn sent(own: &Own, target: &Target, request: Request) -> Result<(Response, Body), u16> {
    let host = request.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case(HOST));
    let host = host.map(|(_, host)| host.clone()).unwrap_or_default();
    let asker = Asker { address: ADDRESS.to_owned(), scheme: SCHEME.to_owned(), host };
    let late = async {
        sleep(Duration::from_millis(own.request_ms)).await;
    };
    forward::send((target, &own.routing.denied), request, None, &asker, late).await
}

/// Runs [`ELSEWHERE`].
async fn elsewhere(mut given: Arguments) -> Answer {
    let mut request = request_of(&mut given);
    request.body = given.data();
    let sent = match own() {
        Some(own) => match own.routing.apply(&mut request, None) {
            Found::Elsewhere(target) => sent(&own, &target, request).await,
            Found::Program | Found::Answer(_) => Err(BAD_GATEWAY),
        },
        None => Err(BAD_GATEWAY),
    };
    match sent {
        Ok((response, body)) => {
            let place = BODIES.with_borrow_mut(|bodies| {
                bodies.last += 1;
                bodies.open.insert(bodies.last, body);
                bodies.last
            });
            let numbers = vec![place, response.status.into(), 0];
            Answer { numbers, texts: fields_of(response.headers), ..Answer::default() }
        }
        Err(status) => {
            let Response { headers, body, .. } = Response::problem(status);
            let numbers = vec![0, status.into(), length_of(&body)];
            Answer { numbers, texts: fields_of(headers), bytes: vec![Buffer::Outside(body)] }
        }
    }
}

/// Runs [`MORE`] for the body `place`, which nobody else reads meanwhile.
async fn more(place: i64) -> Ended {
    let mut body = BODIES.with_borrow_mut(|bodies| bodies.open.remove(&place)).ok_or_else(Answer::default)?;
    let part = body.next().await.map_err(|error| Answer::of_texts(vec![error.to_string()]))?;
    if !part.is_empty() {
        BODIES.with_borrow_mut(|bodies| bodies.open.insert(place, body));
    }
    Ok(Answer { numbers: vec![length_of(&part)], bytes: vec![Buffer::Outside(part)], ..Answer::default() })
}

/// Runs [`AHEAD`].
fn answer(asked: Asked) -> Answer {
    let Some(own) = own() else { return Answer::default() };
    let mut request = request_of(&mut asked.arguments());
    let found = found(&own, &request).map_or_else(|| own.routing.apply(&mut request, None), Found::Answer);
    let response = match found {
        Found::Answer(response) => response,
        Found::Program => {
            return Answer { numbers: vec![0, 0], texts: vec![request.target], ..Answer::default() };
        }
        Found::Elsewhere(_) => return Answer::of_numbers(vec![IS_ELSEWHERE, 0]),
    };
    let length = length_of(&response.body);
    Answer {
        numbers: vec![response.status.into(), length],
        texts: fields_of(response.headers),
        bytes: vec![Buffer::Outside(response.body)],
    }
}
