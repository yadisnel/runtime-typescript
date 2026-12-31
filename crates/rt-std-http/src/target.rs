//! The target of a request in the one form that the whole server reads. The paths of the runtime, the rules of the project
//! and the files are looked up by the same path that the program sees, so no other way to write it goes around them.

use rt_http_proto::http1::Request;
use rt_std_web::url::{Part, Url};

const BAD_REQUEST: u16 = 400;
const HOST: &str = "Host";
/// Its target is a host and a port, and no program sees it.
const CONNECT: &str = "CONNECT";
/// The target of `OPTIONS` for the whole server.
const ASTERISK: &str = "*";
/// What goes before a path to read it as a URL.
const ANY_HOST: &str = "http://localhost";
/// How a segment that a URL drops may begin: `.`, or `%2e`.
const DOTS: [&str; 2] = ["/.", "/%2"];

/// Gives the target of `request` the form that the program sees: a path without `.` nor `..`, with its query and without a
/// fragment. The host of a whole URL takes the place of the field `Host` (RFC 9112, section 3.2.2).
///
/// # Errors
///
/// The status of the answer to a target that is neither a path nor a URL of HTTP without credentials.
pub fn settle(request: &mut Request) -> Result<(), u16> {
    let target = &*request.target;
    if request.method == CONNECT || target == ASTERISK || is_settled(target) {
        return Ok(());
    }
    if target.starts_with('/') {
        let url = Url::parse(&format!("{ANY_HOST}{target}"), None).ok_or(BAD_REQUEST)?;
        request.target = path_of(&url);
        return Ok(());
    }
    let url = Url::parse(target, None).ok_or(BAD_REQUEST)?;
    let is_right = matches!(url.part(Part::Protocol).as_str(), "http:" | "https:")
        && url.part(Part::Username).is_empty()
        && url.part(Part::Password).is_empty();
    if !is_right {
        return Err(BAD_REQUEST);
    }
    request.target = path_of(&url);
    request.headers.retain(|(name, _)| !name.eq_ignore_ascii_case(HOST));
    request.headers.insert(0, (HOST.to_owned(), url.part(Part::Host)));
    Ok(())
}

/// Whether a URL with this path would have the same one.
fn is_settled(target: &str) -> bool {
    target.starts_with('/') && !target.contains(['\\', '#']) && !DOTS.iter().any(|dots| target.contains(dots))
}

fn path_of(url: &Url) -> String {
    url.part(Part::Pathname) + &url.part(Part::Search)
}
