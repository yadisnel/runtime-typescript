//! What a development build answers when a request fails (005 FR-016): the message and the stack, as a page for a browser
//! and as a problem document for the rest.

use rt_abi::request_entry::Failure;
use rt_http_proto::server::Response;
use rt_http_proto::server1::reason_phrase;

use crate::message::{document, problem};

const HTML: &str = "text/html";
/// The only script of the page is the client of `rt dev`, which reloads it once the program is right (041).
const POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; script-src 'self'; connect-src 'self'";
const STYLE: &str = ":root{color-scheme:light dark}body{font:16px/1.5 system-ui,sans-serif;max-width:60rem;\
                     margin:3rem auto;padding:0 1.5rem}h1{font-size:1.25rem}p{margin:.25rem 0}\
                     pre{font:13px/1.6 ui-monospace,monospace;overflow-x:auto;padding:1rem;border:1px solid;border-radius:8px}";

/// The answer of a development build to a request that ended with `failure`, for a client whose `Accept` is `accept`. An
/// error that is only of the client has the answer of any build.
#[must_use]
pub fn answer(failure: Failure, accept: &str) -> Response {
    if failure.stack.is_empty() {
        return problem(failure);
    }
    let (status, stack) = (failure.status, failure.stack.clone());
    let mut answer = problem(failure);
    let is_page =
        accept.split(',').any(|kind| kind.trim().get(..HTML.len()).is_some_and(|k| k.eq_ignore_ascii_case(HTML)));
    if is_page {
        answer.body = page(status, &stack).into_bytes();
        // The problem has its type first.
        answer.headers[0].1 = format!("{HTML}; charset=utf-8");
        answer.headers.push(("Content-Security-Policy".to_owned(), POLICY.to_owned()));
    } else {
        let (error, calls) = parts(&stack);
        answer.body = document(status, &[("detail", error), ("stack", calls)]);
    }
    answer
}

/// The first line of a stack is the error, and the others are its calls.
fn parts(stack: &str) -> (&str, &str) {
    stack
        .split_once("\n    at ")
        .map_or((stack, ""), |(error, _)| (error, stack[error.len()..].trim_start_matches('\n')))
}

fn page(status: u16, stack: &str) -> String {
    let (error, calls) = parts(stack);
    let title = format!("{status} {}", reason_phrase(status));
    format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"viewport\" \
         content=\"width=device-width\"><title>{title}</title><style>{STYLE}</style><p>{title}</p><h1>{}</h1><pre>{}</pre>",
        escaped(error),
        escaped(calls)
    )
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
