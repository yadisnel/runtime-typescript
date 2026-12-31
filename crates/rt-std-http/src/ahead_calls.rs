//! The operation that `std/test/ahead.ts` asks for: what the server does with a request before the program, in a program
//! of tests, which has its files and its rules and no server.

use std::cell::OnceCell;
use std::io;
use std::os::unix::fs::FileExt as _;
use std::sync::OnceLock;

use rt_abi::calls::{Answer, Asked, Buffer};
use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;

use crate::assets::{FileBody, ServedAssets};
use crate::routing::Routing;

/// Its number, after those of [`crate::still_calls`]. It takes the number of a request, which counts for nothing, its
/// method, its target, and the names and the values of its headers. Gives the status and how many bytes the body has, the
/// names and the values of the headers, and the bytes; or a status of 0 and the target that the program gets.
pub const AHEAD: i64 = 37;
const INTERNAL_SERVER_ERROR: u16 = 500;

/// The files of a program, and the path that they are under.
#[derive(Debug)]
pub struct Own {
    /// The files.
    pub assets: ServedAssets,
    /// The rules of the project.
    pub routing: Routing,
}

/// What gives the files of the program.
static GIVES: OnceLock<fn() -> Own> = OnceLock::new();

thread_local! {
    /// The files, once this core has asked for them.
    static OWN: OnceCell<Own> = const { OnceCell::new() };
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

/// Runs [`AHEAD`].
#[must_use]
pub fn answer(asked: Asked) -> Answer {
    let Some(source) = GIVES.get() else { return Answer::default() };
    let mut given = asked.arguments();
    let mut request = Request::new(&given.text(), &given.text());
    let mut fields = given.texts().into_iter();
    while let (Some(name), Some(value)) = (fields.next(), fields.next()) {
        request.headers.push((name, value));
    }
    let response = OWN.with(|own| {
        let own = own.get_or_init(source);
        found(own, &request).or_else(|| own.routing.apply(&mut request))
    });
    let Some(response) = response else {
        return Answer { numbers: vec![0, 0], texts: vec![request.target], ..Answer::default() };
    };
    let length = i64::try_from(response.body.len()).unwrap_or(i64::MAX);
    Answer {
        numbers: vec![response.status.into(), length],
        texts: response.headers.into_iter().flat_map(|(name, value)| [name, value]).collect(),
        bytes: vec![Buffer::Outside(response.body)],
    }
}
