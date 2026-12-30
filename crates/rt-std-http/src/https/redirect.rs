//! The answers on the port of plain HTTP: the proofs of the domains, and the way to HTTPS (032 `contracts/api-acme.md`).

use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;
use rt_std_net::acme::challenges::ROUTE;
use rt_std_net::acme::site::Site;

use super::HTTPS_PORT;

const OK: u16 = 200;
/// The client repeats the request there with its method and its body.
const PERMANENT_REDIRECT: u16 = 308;
const BAD_REQUEST: u16 = 400;
const NOT_FOUND: u16 = 404;

/// A host of a request without its port, and whether it had one.
fn split(host: &str) -> (&str, bool) {
    match host.rsplit_once(':') {
        // What follows the last colon of an IPv6 address between brackets is a port only after them.
        Some((name, port)) if !port.ends_with(']') => (name, true),
        _ => (host, false),
    }
}

/// What a request to the port of plain HTTP gets, when HTTPS is on `port`. A client that came without a port came to 80,
/// also when a container has another one inside, so it goes to 443.
#[must_use]
pub fn answer(request: &Request, site: &Site, port: u16) -> Response {
    let path = request.target.split('?').next().unwrap_or_default();
    if path.starts_with(ROUTE) {
        return site.answer(path).map_or_else(
            || Response::problem(NOT_FOUND),
            |proof| {
                let headers = vec![("Content-Type".to_owned(), "application/octet-stream".to_owned())];
                Response { status: OK, headers, body: proof.into_bytes() }
            },
        );
    }
    let host = request.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case("host")).map(|(_, host)| host.trim());
    let Some(host) = host.filter(|host| !host.is_empty()) else { return Response::problem(BAD_REQUEST) };
    let (name, has_port) = split(host);
    let place = if has_port && port != HTTPS_PORT { format!("{name}:{port}") } else { name.to_owned() };
    // `OPTIONS *` has no path.
    let target = if request.target.starts_with('/') { &request.target } else { "/" };
    let headers = vec![("Location".to_owned(), format!("https://{place}{target}"))];
    Response { status: PERMANENT_REDIRECT, headers, body: Vec::new() }
}
